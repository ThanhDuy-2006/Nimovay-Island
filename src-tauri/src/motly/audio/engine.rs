use std::collections::BTreeSet;
use std::fs::File;
use std::io::Read;
use std::num::{NonZeroU16, NonZeroU32};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait};
use crossbeam_channel::Sender as CbSender;
use rodio::mixer::Mixer;
use rodio::stream::{DeviceSinkBuilder, MixerDeviceSink};
use rodio::Player;

use crate::island_ytm::YtmClient;
use crate::motly::api::SoundCloudClient;
use crate::motly::audio::cache::{
    get_live, is_stream_waiting, register_live, AudioCache, DiskStreamSink, GrowingReader,
    LiveDownload,
};
use crate::motly::audio::decode::{create_player_from_reader, is_ogg_opus};
use crate::motly::audio::eq::{EqParams, Gains};
use crate::motly::audio::headless::BgAction;
use crate::motly::models::{AppEvent, StreamQuality};

const STREAM_START_BYTES: u64 = 128 * 1024;
const STREAM_SEEK_START_BYTES: u64 = 72 * 1024;
const STREAM_RETRY_STEP_BYTES: u64 = 96 * 1024;
const SEEK_COALESCE_MS: u64 = 25;
const DEVICE_RETRY_MIN_MS: u64 = 400;
const DEVICE_RETRY_MAX_MS: u64 = 16_000;
const DEVICE_INIT_WAIT_MS: u64 = 8_000;
const WATCHER_INTERVAL_MS: u64 = 450;
const WATCHER_IDLE_INTERVAL_MS: u64 = 1_000;
const IDLE_PAUSED_SUSPEND_SECS: u64 = 20;
const IDLE_STOPPED_SUSPEND_SECS: u64 = 8;
const STALL_THRESHOLD_MS: u64 = 3_200;
const STALL_COOLDOWN_MS: u64 = 8_000;
const ENDED_SUPPRESS_MS: u64 = 1_400;

enum AudioThreadCmd {
    Reconnect,
    SwitchDevice(Option<String>),
    Suspend,
    Resume,
}

#[derive(Debug, Clone, Default)]
pub struct PlaybackSnapshot {
    pub has_track: bool,
    pub is_playing: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
}

pub struct PlayTrackRequest {
    pub track_id: u64,
    pub duration_hint_ms: u64,
    pub prefer_hq: bool,
    pub cache_limit_mb: u64,
    pub ytm_video_id: Option<String>,
    pub ytm_client: Option<Arc<YtmClient>>,
}

#[derive(Clone)]
struct ActiveSource {
    track_id: u64,
    cached_path: Option<PathBuf>,
    duration_secs: f64,
    base_offset_secs: f64,
    last_wall_pos_secs: f64,
    prefer_hq: bool,
    cache_limit_mb: u64,
    client: Option<SoundCloudClient>,
    ytm_video_id: Option<String>,
    ytm_client: Option<Arc<YtmClient>>,
    live: Option<Arc<LiveDownload>>,
}

fn lock_unpoisoned<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Computes updated song position given wall-clock playback elapsed delta and active playback speed.
pub fn advance_song_position(
    cur_song_secs: f64,
    last_wall_secs: f64,
    new_wall_secs: f64,
    speed: f32,
) -> f64 {
    let delta_wall = (new_wall_secs - last_wall_secs).max(0.0);
    (cur_song_secs + delta_wall * f64::from(speed.max(0.01))).max(0.0)
}

/// Detects cached 30-second preview snippets masquerading as full tracks when the full length is known.
pub fn is_poisoned_preview_cache(
    fallback_duration_secs: f64,
    decoded_duration_secs: Option<f64>,
) -> bool {
    fallback_duration_secs >= 50.0
        && decoded_duration_secs.is_some_and(|d| d > 0.0 && d <= 34.0)
}

/// Lists available OS audio output device names for the Settings device selector.
pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    let Ok(devices) = host.output_devices() else {
        return Vec::new();
    };
    let mut names = BTreeSet::new();
    for dev in devices {
        if let Ok(desc) = dev.description() {
            let name = desc.name().trim().to_string();
            if !name.is_empty() {
                names.insert(name);
            }
        }
    }
    names.into_iter().collect()
}

/// Streaming low-RAM audio engine backed by `rodio` + `cpal` + lock-free 10-band EQ.
///
/// Architectural guarantees:
/// - Never calls `rodio::Player::try_seek()` (eliminating the real-time audio callback deadlock);
///   all seeks decode/position synchronously on `spawn_blocking` *before* `Player::append`.
/// - Never holds `self.player` Mutex across blocking I/O or waits.
/// - Drops stale WASAPI sinks asynchronously and auto-recovers output streams with backoff.
#[derive(Clone)]
pub struct AudioEngine {
    rt: tokio::runtime::Handle,
    player: Arc<Mutex<Option<Player>>>,
    mixer: Arc<Mutex<Mixer>>,
    volume: Arc<Mutex<f32>>,
    speed: Arc<Mutex<f32>>,
    selected_device: Arc<Mutex<Option<String>>>,
    eq_params: Arc<EqParams>,
    active: Arc<Mutex<Option<ActiveSource>>>,
    position_secs: Arc<Mutex<f64>>,
    pending_seek: Arc<Mutex<Option<(u64, Instant)>>>,
    has_track: Arc<AtomicBool>,
    ended_notified: Arc<AtomicBool>,
    suppress_ended_until_ms: Arc<AtomicU64>,
    device_ready: Arc<AtomicBool>,
    device_error: Arc<AtomicBool>,
    device_reconnected: Arc<AtomicBool>,
    sink_suspended: Arc<AtomicBool>,
    paused_suspended: Arc<AtomicBool>,
    suspend_queued: Arc<AtomicBool>,
    resume_in_flight: Arc<AtomicBool>,
    resume_desired_paused: Arc<AtomicBool>,
    watcher_wake: Arc<(Mutex<u64>, Condvar)>,
    idle_paused_ms: Arc<AtomicU64>,
    idle_stopped_ms: Arc<AtomicU64>,
    watcher_idle_ms: Arc<AtomicU64>,
    load_gen: Arc<AtomicU64>,
    loading_gen: Arc<AtomicU64>,
    seek_gen: Arc<AtomicU64>,
    audio_tx: Sender<AudioThreadCmd>,
    bg_tx: Arc<Mutex<Option<CbSender<BgAction>>>>,
    window_hidden: Arc<AtomicBool>,
    event_tx: CbSender<AppEvent>,
    repaint_notify: Arc<dyn Fn() + Send + Sync>,
    pub cache: AudioCache,
}

fn wake_watcher_pair(pair: &(Mutex<u64>, Condvar)) {
    let mut seq = lock_unpoisoned(&pair.0);
    *seq = seq.wrapping_add(1);
    pair.1.notify_all();
}

fn create_silent_mixer() -> Mixer {
    let (silent_mixer, _silent_out) = rodio::mixer::mixer(
        NonZeroU16::new(2).unwrap(),
        NonZeroU32::new(48_000).unwrap(),
    );
    silent_mixer
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn drop_sink_detached(sink: Option<MixerDeviceSink>) {
    if let Some(s) = sink {
        let _ = std::thread::Builder::new()
            .name("audio-sink-drop".into())
            .spawn(move || drop(s));
    }
}

fn open_device_sink_resilient(
    preferred_name: Option<&str>,
    reconnect_tx: &Sender<AudioThreadCmd>,
    error_flag: &Arc<AtomicBool>,
) -> Result<MixerDeviceSink, String> {
    let make_cb = || {
        let sent = Arc::new(AtomicBool::new(false));
        let tx = reconnect_tx.clone();
        let err_flag = error_flag.clone();
        move |_err: cpal::StreamError| {
            err_flag.store(true, Ordering::Release);
            if !sent.swap(true, Ordering::AcqRel) {
                let _ = tx.send(AudioThreadCmd::Reconnect);
            }
        }
    };

    if let Some(target_name) = preferred_name.filter(|s| !s.trim().is_empty()) {
        let host = cpal::default_host();
        if let Ok(mut devs) = host.output_devices() {
            if let Some(dev) = devs.find(|d| {
                d.description()
                    .ok()
                    .is_some_and(|desc| desc.name() == target_name)
            }) {
                if let Ok(mut sink) = DeviceSinkBuilder::from_device(dev)
                    .and_then(|b| b.with_error_callback(make_cb()).open_sink_or_fallback())
                {
                    sink.log_on_drop(false);
                    return Ok(sink);
                }
            }
        }
    }

    if let Ok(mut sink) = DeviceSinkBuilder::from_default_device()
        .and_then(|b| b.with_error_callback(make_cb()).open_sink_or_fallback())
    {
        sink.log_on_drop(false);
        return Ok(sink);
    }

    let host = cpal::default_host();
    if let Ok(devs) = host.output_devices() {
        for dev in devs {
            let is_null = dev
                .description()
                .map(|d| d.driver().is_some_and(|drv| drv == "null"))
                .unwrap_or(false);
            if is_null {
                continue;
            }
            if let Ok(mut sink) = DeviceSinkBuilder::from_device(dev)
                .and_then(|b| b.with_error_callback(make_cb()).open_sink_or_fallback())
            {
                sink.log_on_drop(false);
                return Ok(sink);
            }
        }
    }

    Err("No usable audio output device available".to_string())
}

impl AudioEngine {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rt: tokio::runtime::Handle,
        cache_dir: PathBuf,
        initial_volume: f32,
        initial_speed: f32,
        initial_device: Option<String>,
        eq_params: Arc<EqParams>,
        event_tx: CbSender<AppEvent>,
        window_hidden: Arc<AtomicBool>,
        repaint_notify: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<AudioThreadCmd>();
        let device_ready = Arc::new(AtomicBool::new(false));
        let device_error = Arc::new(AtomicBool::new(false));
        let device_reconnected = Arc::new(AtomicBool::new(false));
        let sink_suspended = Arc::new(AtomicBool::new(false));
        let paused_suspended = Arc::new(AtomicBool::new(false));
        let suspend_queued = Arc::new(AtomicBool::new(false));
        let resume_in_flight = Arc::new(AtomicBool::new(false));
        let resume_desired_paused = Arc::new(AtomicBool::new(false));
        let watcher_wake = Arc::new((Mutex::new(0u64), Condvar::new()));
        let idle_paused_ms = Arc::new(AtomicU64::new(IDLE_PAUSED_SUSPEND_SECS * 1000));
        let idle_stopped_ms = Arc::new(AtomicU64::new(IDLE_STOPPED_SUSPEND_SECS * 1000));
        let watcher_idle_ms = Arc::new(AtomicU64::new(WATCHER_IDLE_INTERVAL_MS));

        let shared_mixer = Arc::new(Mutex::new(create_silent_mixer()));
        let selected_device = Arc::new(Mutex::new(initial_device.clone()));

        let mixer_thread = shared_mixer.clone();
        let ready_thread = device_ready.clone();
        let err_thread = device_error.clone();
        let reconn_thread = device_reconnected.clone();
        let sink_suspended_thread = sink_suspended.clone();
        let suspend_queued_thread = suspend_queued.clone();
        let watcher_wake_thread = watcher_wake.clone();
        let tx_thread = cmd_tx.clone();
        let dev_thread = selected_device.clone();

        let _ = std::thread::Builder::new()
            .name("audio-output".into())
            .spawn(move || {
                let mut sink: Option<MixerDeviceSink> = None;
                let mut start_suspended = false;
                let mut retry_ms = DEVICE_RETRY_MIN_MS;
                loop {
                    let wanted = lock_unpoisoned(&dev_thread).clone();
                    match open_device_sink_resilient(wanted.as_deref(), &tx_thread, &err_thread) {
                        Ok(s) => {
                            sink = Some(s);
                            break;
                        }
                        Err(_) => {
                            err_thread.store(true, Ordering::Release);
                            match cmd_rx.recv_timeout(Duration::from_millis(retry_ms)) {
                                Ok(AudioThreadCmd::Suspend) => {
                                    *lock_unpoisoned(&mixer_thread) = create_silent_mixer();
                                    ready_thread.store(false, Ordering::Release);
                                    err_thread.store(false, Ordering::Release);
                                    reconn_thread.store(false, Ordering::Release);
                                    sink_suspended_thread.store(true, Ordering::Release);
                                    suspend_queued_thread.store(false, Ordering::Release);
                                    wake_watcher_pair(&watcher_wake_thread);
                                    start_suspended = true;
                                    break;
                                }
                                Ok(AudioThreadCmd::SwitchDevice(new_dev)) => {
                                    *lock_unpoisoned(&dev_thread) = new_dev;
                                    retry_ms = DEVICE_RETRY_MIN_MS;
                                }
                                Ok(AudioThreadCmd::Resume) | Ok(AudioThreadCmd::Reconnect) => {
                                    retry_ms = DEVICE_RETRY_MIN_MS;
                                }
                                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                                    retry_ms = (retry_ms * 2).min(DEVICE_RETRY_MAX_MS);
                                }
                                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                            }
                        }
                    }
                }
                if !start_suspended {
                    if let Some(ref s) = sink {
                        *lock_unpoisoned(&mixer_thread) = s.mixer().clone();
                    }
                    err_thread.store(false, Ordering::Release);
                    sink_suspended_thread.store(false, Ordering::Release);
                    ready_thread.store(true, Ordering::Release);
                    // First output initialization has no old player to migrate.
                    reconn_thread.store(false, Ordering::Release);
                    wake_watcher_pair(&watcher_wake_thread);
                }

                let mut last_reconnect = Instant::now() - Duration::from_secs(10);

                while let Ok(cmd) = cmd_rx.recv() {
                    let (wanted, is_reconnect, mark_reconnected) = match cmd {
                        AudioThreadCmd::Suspend => {
                            drop_sink_detached(sink.take());
                            *lock_unpoisoned(&mixer_thread) = create_silent_mixer();
                            ready_thread.store(false, Ordering::Release);
                            err_thread.store(false, Ordering::Release);
                            reconn_thread.store(false, Ordering::Release);
                            sink_suspended_thread.store(true, Ordering::Release);
                            suspend_queued_thread.store(false, Ordering::Release);
                            wake_watcher_pair(&watcher_wake_thread);
                            continue;
                        }
                        AudioThreadCmd::Resume => {
                            if sink.is_some() {
                                err_thread.store(false, Ordering::Release);
                                sink_suspended_thread.store(false, Ordering::Release);
                                ready_thread.store(true, Ordering::Release);
                                wake_watcher_pair(&watcher_wake_thread);
                                continue;
                            }
                            (lock_unpoisoned(&dev_thread).clone(), false, false)
                        }
                        AudioThreadCmd::Reconnect => {
                            if last_reconnect.elapsed() < Duration::from_millis(450)
                                && !err_thread.load(Ordering::Acquire)
                                && sink.is_some()
                            {
                                ready_thread.store(true, Ordering::Release);
                                wake_watcher_pair(&watcher_wake_thread);
                                continue;
                            }
                            last_reconnect = Instant::now();
                            (lock_unpoisoned(&dev_thread).clone(), true, true)
                        }
                        AudioThreadCmd::SwitchDevice(new_dev) => {
                            *lock_unpoisoned(&dev_thread) = new_dev.clone();
                            (new_dev, false, true)
                        }
                    };

                    // Drop old sink asynchronously first so a hung WASAPI driver can't wedge us.
                    ready_thread.store(false, Ordering::Release);
                    drop_sink_detached(sink.take());
                    if is_reconnect {
                        std::thread::sleep(Duration::from_millis(120));
                    }

                    let mut opened = None;
                    for delay in [0u64, 200, 450, 900, 1600] {
                        if delay > 0 {
                            std::thread::sleep(Duration::from_millis(delay));
                        }
                        if let Ok(new_sink) =
                            open_device_sink_resilient(wanted.as_deref(), &tx_thread, &err_thread)
                        {
                            opened = Some(new_sink);
                            break;
                        }
                    }

                    if let Some(new_sink) = opened {
                        *lock_unpoisoned(&mixer_thread) = new_sink.mixer().clone();
                        sink = Some(new_sink);
                        err_thread.store(false, Ordering::Release);
                        sink_suspended_thread.store(false, Ordering::Release);
                        ready_thread.store(true, Ordering::Release);
                        if mark_reconnected {
                            reconn_thread.store(true, Ordering::Release);
                        }
                        wake_watcher_pair(&watcher_wake_thread);
                    } else {
                        err_thread.store(true, Ordering::Release);
                        sink_suspended_thread.store(false, Ordering::Release);
                        ready_thread.store(false, Ordering::Release);
                        wake_watcher_pair(&watcher_wake_thread);
                    }
                }
            });

        let engine = Self {
            rt,
            player: Arc::new(Mutex::new(None)),
            mixer: shared_mixer,
            volume: Arc::new(Mutex::new(initial_volume.clamp(0.0, 1.0))),
            speed: Arc::new(Mutex::new(initial_speed.clamp(0.5, 2.0))),
            selected_device,
            eq_params,
            active: Arc::new(Mutex::new(None)),
            position_secs: Arc::new(Mutex::new(0.0)),
            pending_seek: Arc::new(Mutex::new(None)),
            has_track: Arc::new(AtomicBool::new(false)),
            ended_notified: Arc::new(AtomicBool::new(false)),
            suppress_ended_until_ms: Arc::new(AtomicU64::new(0)),
            device_ready,
            device_error,
            device_reconnected,
            sink_suspended,
            paused_suspended,
            suspend_queued,
            resume_in_flight,
            resume_desired_paused,
            watcher_wake,
            idle_paused_ms,
            idle_stopped_ms,
            watcher_idle_ms,
            load_gen: Arc::new(AtomicU64::new(0)),
            loading_gen: Arc::new(AtomicU64::new(0)),
            seek_gen: Arc::new(AtomicU64::new(0)),
            audio_tx: cmd_tx,
            bg_tx: Arc::new(Mutex::new(None)),
            window_hidden,
            event_tx,
            repaint_notify,
            cache: AudioCache::new(cache_dir),
        };

        engine.spawn_watcher();
        engine
    }

    pub fn attach_headless_tx(&self, tx: CbSender<BgAction>) {
        *lock_unpoisoned(&self.bg_tx) = Some(tx);
    }

    fn abort_active_live(&self) {
        if let Some(ref mut act) = *lock_unpoisoned(&self.active) {
            if let Some(live) = act.live.take() {
                live.abort();
            }
        }
    }

    fn wake_watcher(&self) {
        wake_watcher_pair(&self.watcher_wake);
    }

    pub fn is_output_suspended(&self) -> bool {
        self.sink_suspended.load(Ordering::Acquire)
    }

    #[cfg(test)]
    pub fn set_idle_suspend_thresholds_for_test(
        &self,
        paused_suspend: Duration,
        stopped_suspend: Duration,
        idle_poll: Duration,
    ) {
        self.idle_paused_ms
            .store(paused_suspend.as_millis().max(1) as u64, Ordering::Release);
        self.idle_stopped_ms
            .store(stopped_suspend.as_millis().max(1) as u64, Ordering::Release);
        self.watcher_idle_ms
            .store(idle_poll.as_millis().max(1) as u64, Ordering::Release);
        self.wake_watcher();
    }

    fn try_suspend_paused(&self) -> bool {
        let sgen_now = self.seek_gen.load(Ordering::Acquire);
        let lgen_now = self.load_gen.load(Ordering::Acquire);
        let drop_old = {
            let active_g = lock_unpoisoned(&self.active);
            let mut player_g = lock_unpoisoned(&self.player);
            let still_ok = self.has_track.load(Ordering::Acquire)
                && self.loading_gen.load(Ordering::Acquire) == 0
                && self.seek_gen.load(Ordering::Acquire) == sgen_now
                && self.load_gen.load(Ordering::Acquire) == lgen_now
                && !self.sink_suspended.load(Ordering::Acquire)
                && !self.suspend_queued.load(Ordering::Acquire)
                && active_g.as_ref().is_some_and(|a| a.live.is_none())
                && player_g.as_ref().is_some_and(|p| p.is_paused())
                && lock_unpoisoned(&self.pending_seek).is_none();
            if still_ok {
                self.paused_suspended.store(true, Ordering::Release);
                self.suspend_queued.store(true, Ordering::Release);
                player_g.take()
            } else {
                None
            }
        };
        if let Some(old) = drop_old {
            old.stop();
            drop(old);
            let _ = self.audio_tx.send(AudioThreadCmd::Suspend);
            return true;
        }
        false
    }

    fn spawn_watcher(&self) {
        enum WatcherWait {
            Playing,
            Idle,
            IdleOrSuspended,
        }

        let engine = self.clone();
        let _ = std::thread::Builder::new()
            .name("audio-watcher".into())
            .spawn(move || {
                let mut last_pos_ms = 0u64;
                let mut last_progress = Instant::now();
                let mut stall_cooldown = Instant::now();
                let mut idle_since: Option<Instant> = None;

                loop {
                    let observed_seq = *lock_unpoisoned(&engine.watcher_wake.0);

                    if engine.device_reconnected.load(Ordering::Acquire)
                        && engine.loading_gen.load(Ordering::Acquire) == 0
                        && !engine.resume_in_flight.load(Ordering::Acquire)
                        && !engine.paused_suspended.load(Ordering::Acquire)
                        && engine.device_reconnected.swap(false, Ordering::AcqRel)
                    {
                        engine.reload_on_current_device();
                    }

                    let wait_mode = if !engine.has_track.load(Ordering::Acquire) {
                        last_pos_ms = 0;
                        last_progress = Instant::now();
                        if engine.loading_gen.load(Ordering::Acquire) == 0
                            && lock_unpoisoned(&engine.pending_seek).is_none()
                            && !engine.sink_suspended.load(Ordering::Acquire)
                            && !engine.suspend_queued.load(Ordering::Acquire)
                        {
                            let since = idle_since.get_or_insert_with(Instant::now);
                            let limit = Duration::from_millis(
                                engine.idle_stopped_ms.load(Ordering::Relaxed),
                            );
                            if since.elapsed() >= limit
                                && !engine.has_track.load(Ordering::Acquire)
                                && engine.loading_gen.load(Ordering::Acquire) == 0
                                && !engine.sink_suspended.load(Ordering::Acquire)
                            {
                                engine.suspend_queued.store(true, Ordering::Release);
                                let _ = engine.audio_tx.send(AudioThreadCmd::Suspend);
                                idle_since = None;
                            }
                        } else {
                            idle_since = None;
                        }
                        WatcherWait::IdleOrSuspended
                    } else if engine.loading_gen.load(Ordering::Acquire) != 0 {
                        last_progress = Instant::now();
                        idle_since = None;
                        WatcherWait::Idle
                    } else if engine.paused_suspended.load(Ordering::Acquire) {
                        last_progress = Instant::now();
                        idle_since = None;
                        WatcherWait::IdleOrSuspended
                    } else if lock_unpoisoned(&engine.pending_seek)
                        .as_ref()
                        .is_some_and(|(_, at)| at.elapsed() < Duration::from_millis(900))
                    {
                        last_progress = Instant::now();
                        idle_since = None;
                        WatcherWait::Playing
                    } else {
                        let snapshot = {
                            let guard = lock_unpoisoned(&engine.player);
                            match guard.as_ref() {
                                None => None,
                                Some(p) if p.empty() => Some((true, 0.0, !p.is_paused())),
                                Some(p) => Some((false, p.get_pos().as_secs_f64(), !p.is_paused())),
                            }
                        };

                        match snapshot {
                            None => {
                                idle_since = None;
                                WatcherWait::IdleOrSuspended
                            }
                            Some((true, _, playing)) => {
                                let suppressed = now_ms()
                                    < engine.suppress_ended_until_ms.load(Ordering::Relaxed);
                                if !engine.device_error.load(Ordering::Acquire)
                                    && !suppressed
                                    && !engine.ended_notified.swap(true, Ordering::Relaxed)
                                {
                                    if engine.window_hidden.load(Ordering::Acquire) {
                                        if let Some(ref tx) = *lock_unpoisoned(&engine.bg_tx) {
                                            let _ = tx.send(BgAction::AudioEnded);
                                        }
                                    } else {
                                        let _ = engine.event_tx.send(AppEvent::AudioEnded);
                                        (engine.repaint_notify)();
                                    }
                                    idle_since = None;
                                    WatcherWait::Idle
                                } else if !playing {
                                    let no_pending_seek =
                                        lock_unpoisoned(&engine.pending_seek).is_none();
                                    let no_live = lock_unpoisoned(&engine.active)
                                        .as_ref()
                                        .is_some_and(|a| a.live.is_none());
                                    if no_pending_seek
                                        && no_live
                                        && !engine.sink_suspended.load(Ordering::Acquire)
                                        && !engine.suspend_queued.load(Ordering::Acquire)
                                    {
                                        let since = idle_since.get_or_insert_with(Instant::now);
                                        let limit = Duration::from_millis(
                                            engine.idle_paused_ms.load(Ordering::Relaxed),
                                        );
                                        if since.elapsed() >= limit && engine.try_suspend_paused() {
                                            idle_since = None;
                                        }
                                    } else {
                                        idle_since = None;
                                    }
                                    WatcherWait::IdleOrSuspended
                                } else {
                                    idle_since = None;
                                    WatcherWait::Idle
                                }
                            }
                            Some((false, wall_secs, playing)) => {
                                let speed = *lock_unpoisoned(&engine.speed);
                                let updated_song_secs = {
                                    let cur_song = *lock_unpoisoned(&engine.position_secs);
                                    let (last_wall, dur) = {
                                        let mut active = lock_unpoisoned(&engine.active);
                                        if let Some(ref mut act) = *active {
                                            let prev_wall = act.last_wall_pos_secs;
                                            act.last_wall_pos_secs = wall_secs;
                                            (prev_wall, act.duration_secs)
                                        } else {
                                            (wall_secs, 0.0)
                                        }
                                    };
                                    let next_pos = advance_song_position(
                                        cur_song, last_wall, wall_secs, speed,
                                    );
                                    let clamped = if dur > 0.0 {
                                        next_pos.min(dur)
                                    } else {
                                        next_pos
                                    };
                                    *lock_unpoisoned(&engine.position_secs) = clamped;
                                    clamped
                                };

                                let pos_ms = (updated_song_secs * 1000.0) as u64;
                                let now = Instant::now();
                                if !playing {
                                    last_pos_ms = pos_ms;
                                    last_progress = now;
                                    let no_pending_seek =
                                        lock_unpoisoned(&engine.pending_seek).is_none();
                                    let no_live = lock_unpoisoned(&engine.active)
                                        .as_ref()
                                        .is_some_and(|a| a.live.is_none());
                                    if no_pending_seek
                                        && no_live
                                        && !engine.sink_suspended.load(Ordering::Acquire)
                                        && !engine.suspend_queued.load(Ordering::Acquire)
                                    {
                                        let since = idle_since.get_or_insert_with(Instant::now);
                                        let limit = Duration::from_millis(
                                            engine.idle_paused_ms.load(Ordering::Relaxed),
                                        );
                                        if since.elapsed() >= limit && engine.try_suspend_paused() {
                                            idle_since = None;
                                        }
                                    } else {
                                        idle_since = None;
                                    }
                                    WatcherWait::IdleOrSuspended
                                } else {
                                    idle_since = None;
                                    if pos_ms > last_pos_ms
                                        || pos_ms < last_pos_ms.saturating_sub(500)
                                    {
                                        last_pos_ms = pos_ms;
                                        last_progress = now;
                                    } else if now < stall_cooldown || is_stream_waiting() {
                                        last_progress = now;
                                    } else if now.duration_since(last_progress).as_millis() as u64
                                        > STALL_THRESHOLD_MS
                                    {
                                        let _ = engine.audio_tx.send(AudioThreadCmd::Reconnect);
                                        stall_cooldown =
                                            now + Duration::from_millis(STALL_COOLDOWN_MS);
                                        last_progress = now;
                                    }
                                    WatcherWait::Playing
                                }
                            }
                        }
                    };

                    let (lock, cv) = &*engine.watcher_wake;
                    let mut seq_guard = lock_unpoisoned(lock);
                    if *seq_guard == observed_seq {
                        match wait_mode {
                            WatcherWait::Playing => {
                                let (g, _) = cv
                                    .wait_timeout(
                                        seq_guard,
                                        Duration::from_millis(WATCHER_INTERVAL_MS),
                                    )
                                    .unwrap_or_else(|e| e.into_inner());
                                seq_guard = g;
                            }
                            WatcherWait::Idle => {
                                let dur = Duration::from_millis(
                                    engine.watcher_idle_ms.load(Ordering::Relaxed),
                                );
                                let (g, _) = cv
                                    .wait_timeout(seq_guard, dur)
                                    .unwrap_or_else(|e| e.into_inner());
                                seq_guard = g;
                            }
                            WatcherWait::IdleOrSuspended => {
                                if engine.sink_suspended.load(Ordering::Acquire)
                                    && !engine.resume_in_flight.load(Ordering::Acquire)
                                {
                                    while *seq_guard == observed_seq
                                        && engine.sink_suspended.load(Ordering::Acquire)
                                        && !engine.resume_in_flight.load(Ordering::Acquire)
                                    {
                                        seq_guard =
                                            cv.wait(seq_guard).unwrap_or_else(|e| e.into_inner());
                                    }
                                } else {
                                    let dur = Duration::from_millis(
                                        engine.watcher_idle_ms.load(Ordering::Relaxed),
                                    );
                                    let (g, _) = cv
                                        .wait_timeout(seq_guard, dur)
                                        .unwrap_or_else(|e| e.into_inner());
                                    seq_guard = g;
                                }
                            }
                        }
                    }
                    drop(seq_guard);
                }
            });
    }

    async fn ensure_output_ready(&self) -> bool {
        if self.sink_suspended.load(Ordering::Acquire)
            || self.suspend_queued.load(Ordering::Acquire)
        {
            self.device_ready.store(false, Ordering::Release);
            let _ = self.audio_tx.send(AudioThreadCmd::Resume);
        } else if self.device_error.load(Ordering::Acquire) {
            let _ = self.audio_tx.send(AudioThreadCmd::Reconnect);
        }
        let deadline = Instant::now() + Duration::from_millis(DEVICE_INIT_WAIT_MS);
        while (!self.device_ready.load(Ordering::Acquire)
            || self.device_error.load(Ordering::Acquire)
            || self.sink_suspended.load(Ordering::Acquire))
            && Instant::now() < deadline
        {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        self.device_ready.load(Ordering::Acquire)
            && !self.device_error.load(Ordering::Acquire)
            && !self.sink_suspended.load(Ordering::Acquire)
    }

    pub fn playback_generation(&self) -> u64 {
        self.load_gen.load(Ordering::Acquire)
    }

    pub fn reconnect_after_wake(&self) {
        // Do not open an idle/suspended output merely because a monitor wakes.
        if self.has_track.load(Ordering::Acquire) || self.loading_gen.load(Ordering::Acquire) != 0 {
            self.device_ready.store(false, Ordering::Release);
            let _ = self.audio_tx.send(AudioThreadCmd::Reconnect);
            self.wake_watcher();
        }
    }

    fn fail_output_load(&self, generation: u64) {
        if self.playback_generation() != generation {
            return;
        }
        self.clear_loading_if(generation);
        let _ = self.event_tx.send(AppEvent::TrackLoadFailed {
            generation,
            error: "Chưa kết nối lại được thiết bị âm thanh. Kiểm tra loa/tai nghe rồi nhấn Phát để thử lại.".into(),
        });
        (self.repaint_notify)();
    }

    fn suppress_ended(&self) {
        self.suppress_ended_until_ms
            .store(now_ms() + ENDED_SUPPRESS_MS, Ordering::Relaxed);
    }

    fn clear_loading_if(&self, generation: u64) {
        let _ = self
            .loading_gen
            .compare_exchange(generation, 0, Ordering::Release, Ordering::Relaxed);
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_player(
        &self,
        generation: u64,
        new_player: Player,
        meta: ActiveSource,
        initial_pos_secs: f64,
    ) {
        self.suppress_ended();
        self.abort_active_live();
        self.clear_loading_if(generation);
        {
            let mut guard = lock_unpoisoned(&self.player);
            if let Some(old) = guard.take() {
                old.stop();
            }
            *guard = Some(new_player);
        }
        *lock_unpoisoned(&self.active) = Some(meta);
        *lock_unpoisoned(&self.position_secs) = initial_pos_secs;
        self.has_track.store(true, Ordering::Relaxed);
        self.ended_notified.store(false, Ordering::Relaxed);
        self.wake_watcher();
    }

    fn install_rebuilt_cached_player(
        &self,
        path: &PathBuf,
        new_player: Player,
        applied_seek: f64,
    ) {
        self.suppress_ended();
        if let Some(ref mut act) = *lock_unpoisoned(&self.active) {
            act.cached_path = Some(path.clone());
            act.base_offset_secs = applied_seek;
            act.last_wall_pos_secs = 0.0;
        }
        *lock_unpoisoned(&self.position_secs) = applied_seek;
        let old = {
            let mut guard = lock_unpoisoned(&self.player);
            let old = guard.take();
            if self.resume_desired_paused.load(Ordering::Acquire) {
                new_player.pause();
            }
            *guard = Some(new_player);
            old
        };
        if let Some(old) = old {
            old.stop();
        }
        self.paused_suspended.store(false, Ordering::Release);
        self.ended_notified.store(false, Ordering::Relaxed);
    }

    fn spawn_resume_from_suspended(&self) {
        if self.resume_in_flight.swap(true, Ordering::AcqRel) {
            return;
        }
        let resume_load_gen = self.load_gen.load(Ordering::Acquire);
        let eng = self.clone();
        self.rt.spawn(async move {
            if !eng.ensure_output_ready().await {
                eng.resume_in_flight.store(false, Ordering::Release);
                eng.fail_output_load(resume_load_gen);
                return;
            }
            if eng.load_gen.load(Ordering::Acquire) != resume_load_gen
                || !eng.has_track.load(Ordering::Acquire)
            {
                eng.resume_in_flight.store(false, Ordering::Release);
                return;
            }
            let src_snapshot = lock_unpoisoned(&eng.active).clone();
            let Some(src_snapshot) = src_snapshot else {
                eng.resume_in_flight.store(false, Ordering::Release);
                return;
            };
            let resume_pos = *lock_unpoisoned(&eng.position_secs);
            let start_paused = eng.resume_desired_paused.load(Ordering::Acquire);
            let speed = *lock_unpoisoned(&eng.speed);
            let resolved_cache = src_snapshot
                .cached_path
                .clone()
                .or_else(|| eng.cache.resolve_valid_cached(src_snapshot.track_id));

            if let Some(path) = resolved_cache {
                let eng_c = eng.clone();
                let path_c = path.clone();
                let built = tokio::task::spawn_blocking(move || {
                    eng_c.build_player_from_file_at_offset(&path_c, start_paused, speed, resume_pos)
                })
                .await
                .map_err(|e| format!("Audio resume join failed: {e}"))
                .and_then(|r| r);

                if eng.load_gen.load(Ordering::Acquire) != resume_load_gen
                    || !eng.has_track.load(Ordering::Acquire)
                {
                    if let Ok((p, _, _)) = built {
                        p.stop();
                    }
                    eng.resume_in_flight.store(false, Ordering::Release);
                    return;
                }

                if let Ok((new_player, _, applied_seek)) = built {
                    eng.install_rebuilt_cached_player(&path, new_player, applied_seek);
                    eng.resume_in_flight.store(false, Ordering::Release);
                    eng.wake_watcher();
                    (eng.repaint_notify)();
                    return;
                }
            }

            let Some(client) = src_snapshot.client.clone() else {
                eng.resume_in_flight.store(false, Ordering::Release);
                return;
            };
            let generation = eng.load_gen.fetch_add(1, Ordering::AcqRel) + 1;
            eng.loading_gen.store(generation, Ordering::Release);
            let _ = eng.event_tx.send(AppEvent::TrackBuffering { generation, buffering: true });
            eng.abort_active_live();
            if let Some(old) = lock_unpoisoned(&eng.player).take() {
                old.stop();
            }
            eng.resume_in_flight.store(false, Ordering::Release);
            eng.wake_watcher();
            eng.stream_from_offset_pipeline(
                client,
                src_snapshot.ytm_client.clone(),
                src_snapshot.ytm_video_id.clone(),
                src_snapshot.track_id,
                resume_pos,
                src_snapshot.duration_secs,
                src_snapshot.prefer_hq,
                src_snapshot.cache_limit_mb,
                eng.resume_desired_paused.load(Ordering::Acquire),
                generation,
            )
            .await;
        });
    }

    fn reload_on_current_device(&self) {
        let expected_generation = self.playback_generation();
        if self.loading_gen.load(Ordering::Acquire) != 0 {
            return;
        }
        let (src_snapshot, resume_pos, was_paused) = {
            let active = lock_unpoisoned(&self.active);
            let Some(ref src) = *active else {
                return;
            };
            let paused = lock_unpoisoned(&self.player)
                .as_ref()
                .map(|pl| pl.is_paused())
                .unwrap_or_else(|| self.paused_suspended.load(Ordering::Acquire));
            let pos = *lock_unpoisoned(&self.position_secs);
            (src.clone(), pos, paused)
        };

        let speed = *lock_unpoisoned(&self.speed);
        if let Some(ref path) = src_snapshot.cached_path {
            if let Ok((new_player, _, applied_seek)) =
                self.build_player_from_file_at_offset(path, was_paused, speed, resume_pos)
            {
                if self.playback_generation() != expected_generation {
                    new_player.stop();
                    return;
                }
                self.resume_desired_paused.store(was_paused, Ordering::Release);
                self.install_rebuilt_cached_player(path, new_player, applied_seek);
                return;
            }
        }

        // Uncached live-streaming track: spawn async recovery stream from `resume_pos`.
        let Some(client) = src_snapshot.client.clone() else {
            return;
        };
        let generation = expected_generation + 1;
        if self.load_gen.compare_exchange(expected_generation, generation, Ordering::AcqRel, Ordering::Acquire).is_err() {
            return;
        }
        self.loading_gen.store(generation, Ordering::Release);
        let _ = self.event_tx.send(AppEvent::TrackBuffering { generation, buffering: true });
        self.paused_suspended.store(false, Ordering::Release);
        self.abort_active_live();
        if let Some(old) = lock_unpoisoned(&self.player).take() {
            old.stop();
        }
        let eng = self.clone();
        self.rt.spawn(async move {
            eng.stream_from_offset_pipeline(
                client,
                src_snapshot.ytm_client.clone(),
                src_snapshot.ytm_video_id.clone(),
                src_snapshot.track_id,
                resume_pos,
                src_snapshot.duration_secs,
                src_snapshot.prefer_hq,
                src_snapshot.cache_limit_mb,
                was_paused,
                generation,
            )
            .await;
        });
    }

    fn build_player_from_file_at_offset(
        &self,
        path: &PathBuf,
        start_paused: bool,
        target_speed: f32,
        initial_seek_secs: f64,
    ) -> Result<(Player, Option<f64>, f64), String> {
        let mut file =
            File::open(path).map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
        let byte_len = file.metadata().map(|m| m.len()).unwrap_or(0);
        let mut head = [0u8; 64];
        let n = file.read(&mut head).unwrap_or(0);
        drop(file);

        let opus = is_ogg_opus(&head[..n]);
        let file =
            File::open(path).map_err(|e| format!("Failed to reopen {}: {e}", path.display()))?;
        let mixer = lock_unpoisoned(&self.mixer).clone();
        let vol = *lock_unpoisoned(&self.volume);
        create_player_from_reader(
            file,
            byte_len,
            true,
            opus,
            &mixer,
            vol,
            target_speed,
            initial_seek_secs,
            self.eq_params.clone(),
            start_paused,
        )
    }

    pub fn set_output_device(&self, device_name: Option<String>) {
        let _ = self.audio_tx.send(AudioThreadCmd::SwitchDevice(device_name));
        self.wake_watcher();
    }

    pub fn set_speed(&self, speed: f32) {
        let clamped = speed.clamp(0.5, 2.0);
        *lock_unpoisoned(&self.speed) = clamped;
        if let Some(ref p) = *lock_unpoisoned(&self.player) {
            p.set_speed(clamped);
        }
    }

    pub fn set_eq(&self, enabled: bool, gains: &Gains, no_clip: bool) {
        self.eq_params.set(enabled, gains, no_clip);
    }

    pub fn eq_active(&self) -> bool {
        self.eq_params.is_active()
    }

    pub fn current_peak(&self) -> f32 {
        self.eq_params.peak()
    }

    pub fn active_track_id(&self) -> Option<u64> {
        lock_unpoisoned(&self.active).as_ref().map(|a| a.track_id)
    }

    pub fn cache_stats(&self) -> (u64, usize) {
        self.cache.stats()
    }

    pub fn clear_cache(&self) -> Result<usize, String> {
        self.cache.clear(self.active_track_id())
    }

    #[allow(dead_code)]
    pub fn selected_device(&self) -> Option<String> {
        lock_unpoisoned(&self.selected_device).clone()
    }

    /// Plays a track by ID cleanly from `0.0s` (cached file first, else streaming `.part`).
    pub fn play_track(&self, client: SoundCloudClient, req: PlayTrackRequest) -> u64 {
        let generation = self.load_gen.fetch_add(1, Ordering::AcqRel) + 1;
        self.loading_gen.store(generation, Ordering::Release);
        self.paused_suspended.store(false, Ordering::Release);
        self.resume_in_flight.store(false, Ordering::Release);
        self.resume_desired_paused.store(false, Ordering::Release);
        self.seek_gen.fetch_add(1, Ordering::AcqRel);
        *lock_unpoisoned(&self.pending_seek) = None;
        self.abort_active_live();
        // Never retain the previous song's source/position while a different
        // selection loads: device recovery must not resurrect that old source.
        if let Some(old) = lock_unpoisoned(&self.player).take() {
            old.stop();
        }
        *lock_unpoisoned(&self.active) = None;
        *lock_unpoisoned(&self.position_secs) = 0.0;
        self.has_track.store(false, Ordering::Release);
        self.wake_watcher();

        let engine = self.clone();
        let fallback_duration = (req.duration_hint_ms as f64) / 1000.0;

        self.rt.spawn(async move {
            if !engine.ensure_output_ready().await {
                engine.fail_output_load(generation);
                return;
            }

            // 1. Fast cached path (opens File via 64 KB BufReader, zero full-track RAM).
            if let Some(cached) = engine.cache.resolve_valid_cached(req.track_id) {
                let engine_clone = engine.clone();
                let path_clone = cached.clone();
                let speed = *lock_unpoisoned(&engine.speed);
                let res = tokio::task::spawn_blocking(move || {
                    engine_clone.build_player_from_file_at_offset(&path_clone, false, speed, 0.0)
                })
                .await
                .map_err(|e| format!("Audio decode join failed: {e}"))
                .and_then(|r| r);

                if engine.load_gen.load(Ordering::Acquire) != generation {
                    if let Ok((p, _, _)) = res {
                        p.stop();
                    }
                    return;
                }
                match res {
                    Ok((player, decoded_dur, _)) => {
                        if is_poisoned_preview_cache(fallback_duration, decoded_dur) {
                            player.stop();
                            let _ = std::fs::remove_file(&cached);
                            let _ = std::fs::remove_file(engine.cache.quality_path(req.track_id));
                        } else {
                            let dur = decoded_dur.unwrap_or(fallback_duration).max(fallback_duration);
                            let quality = engine.cache.read_quality(req.track_id);
                            engine.commit_player(
                                generation,
                                player,
                                ActiveSource {
                                    track_id: req.track_id,
                                    cached_path: Some(cached),
                                    duration_secs: dur,
                                    base_offset_secs: 0.0,
                                    last_wall_pos_secs: 0.0,
                                    prefer_hq: req.prefer_hq,
                                    cache_limit_mb: req.cache_limit_mb,
                                    client: Some(client),
                                    ytm_video_id: req.ytm_video_id.clone(),
                                    ytm_client: req.ytm_client.clone(),
                                    live: None,
                                },
                                0.0,
                            );
                            let _ = engine
                                .event_tx
                                .send(AppEvent::TrackLoadReady { generation, quality });
                            (engine.repaint_notify)();
                            return;
                        }
                    }
                    Err(_) => {
                        let _ = std::fs::remove_file(&cached);
                        let _ = std::fs::remove_file(engine.cache.quality_path(req.track_id));
                    }
                }
            }

            // 2. Streaming download from 0.0s with full-track disk caching.
            engine
                .stream_from_offset_pipeline(
                    client,
                    req.ytm_client,
                    req.ytm_video_id,
                    req.track_id,
                    0.0,
                    fallback_duration,
                    req.prefer_hq,
                    req.cache_limit_mb,
                    false,
                    generation,
                )
                .await;
        });

        generation
    }

    /// Zero-deadlock asynchronous seek from ANY thread:
    /// seeks on `spawn_blocking` pre-append (cached) or streams from HLS/Range offset (uncached).
    pub fn seek_async(&self, client: SoundCloudClient, target_secs: f64) {
        if !target_secs.is_finite() {
            return;
        }
        let Some((src, was_paused)) = ({
            let active = lock_unpoisoned(&self.active);
            let paused = lock_unpoisoned(&self.player)
                .as_ref()
                .map(|p| p.is_paused())
                .unwrap_or_else(|| self.paused_suspended.load(Ordering::Acquire));
            active.as_ref().map(|a| (a.clone(), paused))
        }) else {
            return;
        };

        let clamped = target_secs.clamp(0.0, src.duration_secs.max(target_secs));
        if self.paused_suspended.load(Ordering::Acquire) {
            self.suppress_ended();
            *lock_unpoisoned(&self.position_secs) = clamped;
            if let Some(ref mut act) = *lock_unpoisoned(&self.active) {
                act.base_offset_secs = clamped;
                act.last_wall_pos_secs = 0.0;
            }
            self.ended_notified.store(false, Ordering::Relaxed);
            (self.repaint_notify)();
            return;
        }

        let sgen = self.seek_gen.fetch_add(1, Ordering::AcqRel) + 1;
        self.suppress_ended();
        *lock_unpoisoned(&self.pending_seek) = Some((sgen, Instant::now()));
        *lock_unpoisoned(&self.position_secs) = clamped;
        self.ended_notified.store(false, Ordering::Relaxed);
        self.wake_watcher();

        let engine = self.clone();
        self.rt.spawn(async move {
            tokio::time::sleep(Duration::from_millis(SEEK_COALESCE_MS)).await;
            if engine.seek_gen.load(Ordering::Acquire) != sgen {
                return;
            }

            if !engine.ensure_output_ready().await {
                engine.clear_pending_seek(sgen);
                engine.fail_output_load(engine.playback_generation());
                return;
            }
            if engine.seek_gen.load(Ordering::Acquire) != sgen {
                return;
            }

            // Path A: Full file cached on disk -> seek pre-append on blocking pool (never Player::try_seek!).
            let mut resolved_cache = src
                .cached_path
                .clone()
                .or_else(|| engine.cache.resolve_valid_cached(src.track_id));
            if resolved_cache.is_none() && src.ytm_video_id.is_some() {
                let wait_until = Instant::now() + Duration::from_secs(5);
                while Instant::now() < wait_until {
                    if engine.seek_gen.load(Ordering::Acquire) != sgen {
                        return;
                    }
                    if let Some(p) = engine.cache.resolve_valid_cached(src.track_id) {
                        resolved_cache = Some(p);
                        break;
                    }
                    if get_live(src.track_id).is_none() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(60)).await;
                }
            }
            if let Some(path) = resolved_cache {
                let eng = engine.clone();
                let path_c = path.clone();
                let target_speed = *lock_unpoisoned(&engine.speed);
                let built = tokio::task::spawn_blocking(move || {
                    eng.build_player_from_file_at_offset(&path_c, was_paused, target_speed, clamped)
                })
                .await
                .map_err(|e| format!("Cached seek join error: {e}"))
                .and_then(|r| r);

                if engine.seek_gen.load(Ordering::Acquire) != sgen {
                    if let Ok((p, _, _)) = built {
                        p.stop();
                    }
                    return;
                }

                if let Ok((new_player, _dur, applied_seek)) = built {
                    let generation = engine.load_gen.load(Ordering::Acquire);
                    engine.commit_player(
                        generation,
                        new_player,
                        ActiveSource {
                            track_id: src.track_id,
                            cached_path: Some(path),
                            duration_secs: src.duration_secs,
                            base_offset_secs: applied_seek,
                            last_wall_pos_secs: 0.0,
                            prefer_hq: src.prefer_hq,
                            cache_limit_mb: src.cache_limit_mb,
                            client: Some(client),
                            ytm_video_id: src.ytm_video_id.clone(),
                            ytm_client: src.ytm_client.clone(),
                            live: None,
                        },
                        applied_seek,
                    );
                    engine.clear_pending_seek(sgen);
                    (engine.repaint_notify)();
                    return;
                }
            }

            // Path B: Uncached live track -> abort previous stream cleanly and open at target offset.
            let generation = engine.load_gen.fetch_add(1, Ordering::AcqRel) + 1;
            engine.loading_gen.store(generation, Ordering::Release);
            engine.abort_active_live();
            if let Some(old) = lock_unpoisoned(&engine.player).take() {
                old.stop();
            }

            let _ = engine.event_tx.send(AppEvent::TrackBuffering {
                generation,
                buffering: true,
            });
            (engine.repaint_notify)();

            engine
                .stream_from_offset_pipeline(
                    client,
                    src.ytm_client.clone(),
                    src.ytm_video_id.clone(),
                    src.track_id,
                    clamped,
                    src.duration_secs,
                    src.prefer_hq,
                    src.cache_limit_mb,
                    was_paused,
                    generation,
                )
                .await;
            engine.clear_pending_seek(sgen);
        });
    }

    fn clear_pending_seek(&self, sgen: u64) {
        let mut g = lock_unpoisoned(&self.pending_seek);
        if g.is_some_and(|(id, _)| id == sgen) {
            *g = None;
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn stream_from_offset_pipeline(
        &self,
        client: SoundCloudClient,
        ytm_client: Option<Arc<YtmClient>>,
        ytm_video_id: Option<String>,
        track_id: u64,
        start_offset_secs: f64,
        fallback_duration: f64,
        prefer_hq: bool,
        cache_limit_mb: u64,
        start_paused: bool,
        generation: u64,
    ) {
        let seeking_mid = start_offset_secs > 0.5;
        let is_ytm = ytm_video_id.is_some();
        let part_path = if seeking_mid && !is_ytm {
            self.cache.seek_part_path(track_id, generation)
        } else {
            self.cache.part_path(track_id, generation)
        };
        let final_path = self.cache.track_path(track_id);

        let live_guard = register_live(track_id, part_path.clone());
        let live_ref = live_guard.live.clone();
        let sink = match DiskStreamSink::create(part_path.clone(), live_ref.clone()) {
            Ok(s) => Arc::new(s),
            Err(err) => {
                self.clear_loading_if(generation);
                let _ = self
                    .event_tx
                    .send(AppEvent::TrackLoadFailed { generation, error: err });
                (self.repaint_notify)();
                return;
            }
        };

        let dl_client = client.clone();
        let dl_ytm_client = ytm_client.clone();
        let dl_ytm_vid = ytm_video_id.clone();
        let dl_sink = sink.clone();
        let dl_final = final_path.clone();
        let dl_part = part_path.clone();
        let dl_task = tokio::spawn(async move {
            let res = match (dl_ytm_vid, dl_ytm_client) {
                (Some(vid), Some(yc)) => yc.stream_to_sink(&vid, dl_sink.as_ref()).await,
                (Some(_), None) => Err("Thiếu bộ tải YouTube Music".to_string()),
                _ => {
                    dl_client
                        .stream_track_from_offset(
                            track_id,
                            prefer_hq,
                            start_offset_secs,
                            fallback_duration,
                            dl_sink.as_ref(),
                        )
                        .await
                }
            };
            match res {
                Ok(outcome) => {
                    live_guard.complete();
                    if outcome.is_complete_from_zero {
                        dl_sink.finalize_to(&dl_final)?;
                    }
                    Ok(outcome)
                }
                Err(e) => {
                    drop(live_guard);
                    let _ = std::fs::remove_file(&dl_part);
                    Err(e)
                }
            }
        });

        let mut next_probe_bytes = if seeking_mid {
            STREAM_SEEK_START_BYTES
        } else {
            STREAM_START_BYTES
        };

        let mut stream_started = false;
        let allow_early_probe = !(is_ytm && seeking_mid);
        let load_started = Instant::now();
        let mut active_quality = if is_ytm {
            StreamQuality::Hq160
        } else if prefer_hq {
            StreamQuality::Hq256
        } else {
            StreamQuality::Standard
        };

        loop {
            if !stream_started && load_started.elapsed() >= Duration::from_secs(45) {
                live_ref.abort();
                dl_task.abort();
                self.clear_loading_if(generation);
                if self.playback_generation() == generation {
                    let _ = self.event_tx.send(AppEvent::TrackLoadFailed {
                        generation,
                        error: "Tải nhạc quá lâu. Kiểm tra kết nối mạng rồi nhấn Phát để thử lại.".into(),
                    });
                    (self.repaint_notify)();
                }
                return;
            }
            if self.load_gen.load(Ordering::Acquire) != generation || live_ref.is_aborted() {
                live_ref.abort();
                dl_task.abort();
                self.clear_loading_if(generation);
                let _ = std::fs::remove_file(&part_path);
                return;
            }

            if allow_early_probe {
            if let Some(live) = get_live(track_id) {
                if Arc::ptr_eq(&live, &live_ref) {
                    let written = live.written();
                    let total = live.total();
                    let ready = written >= next_probe_bytes
                        || (!live.is_running() && written > 0)
                        || (total > 0 && written >= total);
                    if ready {
                        let origin_secs = live.start_offset_secs();
                        let live_for_decode = live.clone();
                        let engine_for_decode = self.clone();
                        let built = tokio::time::timeout(
                            Duration::from_secs(45).saturating_sub(load_started.elapsed()),
                            tokio::task::spawn_blocking(move || {
                            let mut head = [0u8; 64];
                            let n = File::open(&live_for_decode.part_path)
                                .and_then(|mut f| f.read(&mut head))
                                .map_err(|e| format!("Open live stream failed: {e}"))?;
                            let opus = is_ogg_opus(&head[..n]);
                            let total = live_for_decode.total();
                            let reader = GrowingReader::open(live_for_decode)
                                .map_err(|e| format!("GrowingReader failed: {e}"))?;
                            let mixer = lock_unpoisoned(&engine_for_decode.mixer).clone();
                            let vol = *lock_unpoisoned(&engine_for_decode.volume);
                            let speed = *lock_unpoisoned(&engine_for_decode.speed);
                            create_player_from_reader(
                                reader,
                                total,
                                false,
                                opus,
                                &mixer,
                                vol,
                                speed,
                                0.0,
                                engine_for_decode.eq_params.clone(),
                                start_paused,
                            )
                        }))
                        .await
                        .map_err(|_| "Live decode timed out".to_string())
                        .and_then(|r| r.map_err(|e| format!("Live decode task error: {e}")))
                        .and_then(|r| r);

                        if self.load_gen.load(Ordering::Acquire) != generation
                            || live_ref.is_aborted()
                        {
                            if let Ok((p, _, _)) = built {
                                p.stop();
                            }
                            live_ref.abort();
                            dl_task.abort();
                            self.clear_loading_if(generation);
                            let _ = std::fs::remove_file(&part_path);
                            return;
                        }

                        match built {
                            Ok((player, decoded_dur, _)) => {
                                let is_preview = live_ref.is_preview();
                                if is_preview {
                                    active_quality = StreamQuality::Preview;
                                }
                                let live_dur = live_ref.resolved_duration_secs().unwrap_or(0.0);
                                let dur = if is_preview {
                                    decoded_dur
                                        .or_else(|| live_ref.resolved_duration_secs())
                                        .unwrap_or(30.0)
                                } else {
                                    fallback_duration
                                        .max(decoded_dur.unwrap_or(0.0))
                                        .max(live_dur)
                                };
                                self.commit_player(
                                    generation,
                                    player,
                                    ActiveSource {
                                        track_id,
                                        cached_path: None,
                                        duration_secs: dur,
                                        base_offset_secs: origin_secs,
                                        last_wall_pos_secs: 0.0,
                                        prefer_hq,
                                        cache_limit_mb,
                                        client: Some(client.clone()),
                                        ytm_video_id: ytm_video_id.clone(),
                                        ytm_client: ytm_client.clone(),
                                        live: Some(live_ref.clone()),
                                    },
                                    origin_secs,
                                );
                                let _ = self.event_tx.send(AppEvent::TrackLoadReady {
                                    generation,
                                    quality: active_quality,
                                });
                                (self.repaint_notify)();
                                stream_started = true;
                                break;
                            }
                            Err(_) => {
                                // Retry after receiving additional bytes (covers late moov atoms).
                                next_probe_bytes = written.saturating_add(STREAM_RETRY_STEP_BYTES);
                            }
                        }
                    }
                }
            }
            }

            if dl_task.is_finished() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }

        match dl_task.await {
            Ok(Ok(outcome)) => {
                if self.load_gen.load(Ordering::Acquire) != generation {
                    let _ = std::fs::remove_file(&part_path);
                    return;
                }
                active_quality = outcome.quality;
                if outcome.is_complete_from_zero {
                    self.cache.write_quality(track_id, outcome.quality);
                }

                if stream_started {
                    let resolved_dur = outcome
                        .resolved_duration_secs
                        .unwrap_or(0.0)
                        .max(live_ref.resolved_duration_secs().unwrap_or(0.0));
                    if let Some(ref mut act) = *lock_unpoisoned(&self.active) {
                        if act.track_id == track_id {
                            if outcome.quality.is_preview() {
                                act.duration_secs = if resolved_dur > 1.0 { resolved_dur } else { 30.0 };
                            } else {
                                if outcome.is_complete_from_zero {
                                    act.cached_path = Some(final_path.clone());
                                }
                                if resolved_dur > act.duration_secs {
                                    act.duration_secs = resolved_dur;
                                }
                            }
                            act.live = None;
                        }
                    }
                    let _ = self.event_tx.send(AppEvent::TrackLoadReady {
                        generation,
                        quality: active_quality,
                    });
                    (self.repaint_notify)();
                    if !outcome.is_complete_from_zero {
                        // Do not leave orphaned seek part once player finishes or re-opens.
                    }
                } else {
                    let decode_path = if outcome.is_complete_from_zero {
                        final_path.clone()
                    } else {
                        part_path.clone()
                    };
                    let seek_to = if outcome.is_complete_from_zero && seeking_mid {
                        start_offset_secs
                    } else {
                        0.0
                    };
                    let origin = if outcome.is_complete_from_zero {
                        seek_to
                    } else {
                        live_ref.start_offset_secs()
                    };
                    let engine_clone = self.clone();
                    let speed = *lock_unpoisoned(&self.speed);
                    let built = tokio::task::spawn_blocking(move || {
                        engine_clone.build_player_from_file_at_offset(
                            &decode_path,
                            start_paused,
                            speed,
                            seek_to,
                        )
                    })
                    .await
                    .map_err(|e| format!("Audio decode join failed: {e}"))
                    .and_then(|r| r);

                    if self.load_gen.load(Ordering::Acquire) != generation {
                        if let Ok((p, _, _)) = built {
                            p.stop();
                        }
                        if !outcome.is_complete_from_zero {
                            let _ = std::fs::remove_file(&part_path);
                        }
                        return;
                    }

                    match built {
                        Ok((player, decoded_dur, _)) => {
                            let dur = if outcome.quality.is_preview() {
                                decoded_dur
                                    .or(outcome.resolved_duration_secs)
                                    .or_else(|| live_ref.resolved_duration_secs())
                                    .unwrap_or(30.0)
                            } else {
                                decoded_dur
                                    .unwrap_or(fallback_duration)
                                    .max(fallback_duration)
                                    .max(outcome.resolved_duration_secs.unwrap_or(0.0))
                                    .max(live_ref.resolved_duration_secs().unwrap_or(0.0))
                            };
                            self.commit_player(
                                generation,
                                player,
                                ActiveSource {
                                    track_id,
                                    cached_path: outcome.is_complete_from_zero.then_some(final_path),
                                    duration_secs: dur,
                                    base_offset_secs: origin,
                                    last_wall_pos_secs: 0.0,
                                    prefer_hq,
                                    cache_limit_mb,
                                    client: Some(client),
                                    ytm_video_id,
                                    ytm_client,
                                    live: None,
                                },
                                origin,
                            );
                            let _ = self.event_tx.send(AppEvent::TrackLoadReady {
                                generation,
                                quality: active_quality,
                            });
                        }
                        Err(e) => {
                            self.clear_loading_if(generation);
                            let _ = self.event_tx.send(AppEvent::TrackLoadFailed {
                                generation,
                                error: e,
                            });
                        }
                    }
                    if !outcome.is_complete_from_zero {
                        let _ = std::fs::remove_file(&part_path);
                    }
                    (self.repaint_notify)();
                }

                if outcome.is_complete_from_zero {
                    let cache = self.cache.clone();
                    tokio::task::spawn_blocking(move || {
                        cache.enforce_limit(cache_limit_mb, Some(track_id));
                    });
                }
            }
            Ok(Err(err)) => {
                self.clear_loading_if(generation);
                let _ = std::fs::remove_file(&part_path);
                if self.load_gen.load(Ordering::Acquire) == generation && !stream_started {
                    let _ = self.event_tx.send(AppEvent::TrackLoadFailed {
                        generation,
                        error: err,
                    });
                    (self.repaint_notify)();
                }
            }
            Err(err) => {
                self.clear_loading_if(generation);
                let _ = std::fs::remove_file(&part_path);
                if self.load_gen.load(Ordering::Acquire) == generation && !stream_started {
                    let _ = self.event_tx.send(AppEvent::TrackLoadFailed {
                        generation,
                        error: format!("Download task failed: {err}"),
                    });
                    (self.repaint_notify)();
                }
            }
        }
    }

    pub fn play(&self) {
        self.resume_desired_paused.store(false, Ordering::Release);
        let need_resume = {
            let guard = lock_unpoisoned(&self.player);
            if let Some(ref p) = *guard {
                if self.device_error.load(Ordering::Acquire) {
                    let _ = self.audio_tx.send(AudioThreadCmd::Reconnect);
                }
                p.play();
                false
            } else {
                self.paused_suspended.swap(false, Ordering::AcqRel)
                    || (self.has_track.load(Ordering::Acquire)
                        && self.loading_gen.load(Ordering::Acquire) == 0)
            }
        };
        if need_resume {
            self.paused_suspended.store(false, Ordering::Release);
            self.spawn_resume_from_suspended();
        }
        self.wake_watcher();
    }

    pub fn pause(&self) {
        self.resume_desired_paused.store(true, Ordering::Release);
        if let Some(ref p) = *lock_unpoisoned(&self.player) {
            p.pause();
        }
        self.eq_params.reset_peak();
        self.wake_watcher();
    }

    pub fn toggle_pause(&self) -> bool {
        let (result, need_resume) = {
            let guard = lock_unpoisoned(&self.player);
            if let Some(ref p) = *guard {
                if p.is_paused() {
                    self.resume_desired_paused.store(false, Ordering::Release);
                    if self.device_error.load(Ordering::Acquire) {
                        let _ = self.audio_tx.send(AudioThreadCmd::Reconnect);
                    }
                    p.play();
                    (true, false)
                } else {
                    self.resume_desired_paused.store(true, Ordering::Release);
                    p.pause();
                    self.eq_params.reset_peak();
                    (false, false)
                }
            } else if self.has_track.load(Ordering::Acquire)
                && (self.paused_suspended.load(Ordering::Acquire)
                    || self.loading_gen.load(Ordering::Acquire) == 0)
            {
                let has_active = lock_unpoisoned(&self.active).is_some();
                if !has_active {
                    (false, false)
                } else if self.resume_in_flight.load(Ordering::Acquire) {
                    let next_paused = !self.resume_desired_paused.load(Ordering::Acquire);
                    self.resume_desired_paused.store(next_paused, Ordering::Release);
                    (!next_paused, false)
                } else {
                    self.resume_desired_paused.store(false, Ordering::Release);
                    self.paused_suspended.store(false, Ordering::Release);
                    (true, true)
                }
            } else {
                (false, false)
            }
        };
        if need_resume {
            self.spawn_resume_from_suspended();
        }
        self.wake_watcher();
        result
    }

    pub fn stop(&self) {
        self.has_track.store(false, Ordering::Relaxed);
        self.paused_suspended.store(false, Ordering::Release);
        self.resume_in_flight.store(false, Ordering::Release);
        self.resume_desired_paused.store(false, Ordering::Release);
        self.load_gen.fetch_add(1, Ordering::AcqRel);
        self.loading_gen.store(0, Ordering::Release);
        self.seek_gen.fetch_add(1, Ordering::AcqRel);
        *lock_unpoisoned(&self.pending_seek) = None;
        self.abort_active_live();
        if let Some(old) = lock_unpoisoned(&self.player).take() {
            old.stop();
        }
        *lock_unpoisoned(&self.active) = None;
        *lock_unpoisoned(&self.position_secs) = 0.0;
        self.eq_params.reset_peak();
        self.wake_watcher();
    }

    pub fn shutdown_audio(&self) {
        self.stop();
        let _ = self.audio_tx.send(AudioThreadCmd::Suspend);
    }

    pub fn set_volume(&self, vol: f32) {
        let clamped = vol.clamp(0.0, 1.0);
        *lock_unpoisoned(&self.volume) = clamped;
        if let Some(ref p) = *lock_unpoisoned(&self.player) {
            p.set_volume(clamped);
        }
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        let has_track = self.has_track.load(Ordering::Relaxed);
        if !has_track {
            return PlaybackSnapshot::default();
        }
        let is_playing = lock_unpoisoned(&self.player)
            .as_ref()
            .map(|p| !p.is_paused() && !p.empty())
            .unwrap_or(false);
        let position_secs = *lock_unpoisoned(&self.position_secs);
        let duration_secs = lock_unpoisoned(&self.active)
            .as_ref()
            .map(|a| a.duration_secs)
            .unwrap_or(0.0);

        PlaybackSnapshot {
            has_track,
            is_playing,
            position_secs,
            duration_secs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_and_offset_position_math_stays_exact() {
        let pos = advance_song_position(120.0, 0.0, 4.0, 1.5);
        assert!((pos - 126.0).abs() < 1e-6);

        let flat = advance_song_position(45.0, 10.0, 9.8, 1.0);
        assert!((flat - 45.0).abs() < 1e-6);
    }

    #[test]
    fn poisoned_preview_cache_detection_protects_fmp4_and_genuine_short_tracks() {
        assert!(is_poisoned_preview_cache(201.6, Some(30.02)));
        assert!(!is_poisoned_preview_cache(201.6, None));
        assert!(!is_poisoned_preview_cache(28.0, Some(28.0)));
        assert!(!is_poisoned_preview_cache(201.6, Some(201.6)));
    }

    fn write_test_silent_mp3(dest: &std::path::Path) {
        // 160 silent MPEG-1 Layer III frames (128 kbps, 44.1 kHz, 417 bytes/frame ~ 4.18s)
        let mut frame = [0u8; 417];
        frame[0] = 0xFF;
        frame[1] = 0xFB;
        frame[2] = 0x90;
        frame[3] = 0x00;
        let mut buf = Vec::with_capacity(frame.len() * 160);
        for _ in 0..160 {
            buf.extend_from_slice(&frame);
        }
        std::fs::write(dest, buf).unwrap();
    }

    #[test]
    fn reconnect_during_new_selection_does_not_resurrect_old_song_or_cancel_load() {
        let temp = std::env::temp_dir().join(format!("nimovay_reconnect_selection_{}", std::process::id()));
        let cache = AudioCache::new(temp.clone());
        write_test_silent_mp3(&cache.track_path(801));
        write_test_silent_mp3(&cache.track_path(802));
        let rt = tokio::runtime::Runtime::new().unwrap();
        let client = SoundCloudClient::new(None, None).unwrap();
        let (tx, rx) = crossbeam_channel::unbounded();
        let engine = AudioEngine::new(
            rt.handle().clone(), temp.clone(), 0.0, 1.0, None,
            Arc::new(EqParams::default()), tx, Arc::new(AtomicBool::new(false)), Arc::new(|| {}),
        );
        let request = |track_id| PlayTrackRequest { track_id, duration_hint_ms: 8000, prefer_hq: false, cache_limit_mb: 16, ytm_video_id: None, ytm_client: None };
        let first = engine.play_track(client.clone(), request(801));
        let wait_ready = |generation| {
            let deadline = Instant::now() + Duration::from_secs(8);
            while Instant::now() < deadline {
                match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(AppEvent::TrackLoadReady { generation: got, .. }) if got == generation => return,
                    Ok(AppEvent::TrackLoadFailed { error, .. }) => panic!("{error}"),
                    _ => {}
                }
            }
            panic!("selection {generation} never finished loading");
        };
        wait_ready(first);
        engine.pause();
        *lock_unpoisoned(&engine.position_secs) = 2.5;
        engine.device_ready.store(false, Ordering::Release);
        let second = engine.play_track(client, request(802));
        engine.device_reconnected.store(true, Ordering::Release);
        engine.wake_watcher();
        std::thread::sleep(Duration::from_millis(80));
        assert_eq!(engine.playback_generation(), second);
        assert_eq!(engine.snapshot().position_secs, 0.0);
        assert!(lock_unpoisoned(&engine.active).is_none());
        engine.device_ready.store(true, Ordering::Release);
        wait_ready(second);
        assert_eq!(lock_unpoisoned(&engine.active).as_ref().unwrap().track_id, 802);
        assert_eq!(engine.loading_gen.load(Ordering::Acquire), 0);
        engine.shutdown_audio();
    }

    #[test]
    fn idle_suspend_seek_while_suspended_and_resume_preserve_state() {
        let temp = std::env::temp_dir().join(format!(
            "island_engine_suspend_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp);
        let cache = AudioCache::new(temp.clone());
        write_test_silent_mp3(&cache.track_path(901));

        let rt = tokio::runtime::Runtime::new().unwrap();
        let _enter = rt.enter();
        let client = SoundCloudClient::new(None, None).unwrap();
        let (tx, _rx) = crossbeam_channel::unbounded();
        let eq = Arc::new(EqParams::default());
        let repaints = Arc::new(AtomicU64::new(0));
        let repaints_cb = repaints.clone();
        let engine = AudioEngine::new(
            rt.handle().clone(),
            temp.clone(),
            0.5,
            1.0,
            Some("TestInitialDevice".to_string()),
            eq.clone(),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(move || {
                repaints_cb.fetch_add(1, Ordering::Relaxed);
            }),
        );

        let init_deadline = Instant::now() + Duration::from_secs(3);
        while !engine.device_ready.load(Ordering::Acquire) && Instant::now() < init_deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(engine.device_ready.load(Ordering::Acquire));

        engine.set_idle_suspend_thresholds_for_test(
            Duration::from_millis(80),
            Duration::from_millis(50),
            Duration::from_millis(15),
        );

        // 1. Stopped idle suspend when no track is loaded.
        let stop_idle_deadline = Instant::now() + Duration::from_secs(2);
        while !engine.is_output_suspended() && Instant::now() < stop_idle_deadline {
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(engine.is_output_suspended());

        // 2. Play track wakes output, configure volume/speed/EQ, then pause and wait for paused suspend.
        engine.play_track(
            client.clone(),
            PlayTrackRequest {
                track_id: 901,
                duration_hint_ms: 4000,
                prefer_hq: false,
                cache_limit_mb: 16,
                ytm_video_id: None,
                ytm_client: None,
            },
        );
        let play_deadline = Instant::now() + Duration::from_secs(5);
        while (!engine.snapshot().is_playing || engine.is_output_suspended())
            && Instant::now() < play_deadline
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(engine.snapshot().is_playing);
        assert!(!engine.is_output_suspended());

        engine.set_volume(0.0);
        engine.set_speed(1.35);
        let gains = [2.5, -1.0, 0.0, 1.5, 0.0, 0.0, 0.0, 0.0, 1.0, -2.0];
        engine.set_eq(true, &gains, true);
        engine.pause();
        std::thread::sleep(Duration::from_millis(30));
        assert!(!engine.snapshot().is_playing);

        let paused_susp_deadline = Instant::now() + Duration::from_secs(3);
        while !engine.is_output_suspended() && Instant::now() < paused_susp_deadline {
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(engine.is_output_suspended());
        assert!(engine.paused_suspended.load(Ordering::Acquire));
        assert!(engine.snapshot().has_track);
        assert!(!engine.snapshot().is_playing);

        // 3. Seeking while paused-suspended updates position immediately without waking WASAPI.
        let before_repaints = repaints.load(Ordering::Relaxed);
        engine.seek_async(client, 2.25);
        assert!(engine.is_output_suspended());
        assert!((engine.snapshot().position_secs - 2.25).abs() < 0.05);
        assert!(repaints.load(Ordering::Relaxed) > before_repaints);

        // 4. Resume via toggle_pause() wakes WASAPI, rebuilds Player at saved position, preserves state.
        assert!(engine.toggle_pause());
        let resume_deadline = Instant::now() + Duration::from_secs(4);
        while (engine.is_output_suspended() || !engine.snapshot().is_playing)
            && Instant::now() < resume_deadline
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!engine.is_output_suspended());
        assert!(!engine.paused_suspended.load(Ordering::Acquire));
        let resumed = engine.snapshot();
        assert!(resumed.has_track);
        assert!(resumed.is_playing);
        assert!(
            resumed.position_secs >= 2.1,
            "expected resume near 2.25s, got {}",
            resumed.position_secs
        );
        assert!((*lock_unpoisoned(&engine.volume) - 0.0).abs() < 1e-6);
        assert!((*lock_unpoisoned(&engine.speed) - 1.35).abs() < 1e-6);
        assert!(engine.eq_active());
        assert!(Arc::ptr_eq(&engine.eq_params, &eq));
        assert_eq!(engine.selected_device().as_deref(), Some("TestInitialDevice"));

        // 5. Stopping returns output to idle-suspended state.
        engine.stop();
        assert!(!engine.snapshot().has_track);
        let re_susp_deadline = Instant::now() + Duration::from_secs(2);
        while !engine.is_output_suspended() && Instant::now() < re_susp_deadline {
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(engine.is_output_suspended());

        let _ = std::fs::remove_dir_all(&temp);
    }
}
