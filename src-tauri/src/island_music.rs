//! Nimovay's Tauri adapter for the GPL-3.0 MotlySCL and ytm-rs backends.
use crate::island_ytm::{
    extract_youtube_url_target, is_safe_ytm_art_host, is_safe_ytm_page_host,
    youtube_video_id, YtmClient, YTM_TRACK_ID_FLAG,
};
use crate::motly::{
    api::SoundCloudClient,
    audio::{
        engine::{AudioEngine, PlayTrackRequest, PlaybackSnapshot},
        eq::EqParams,
    },
    models::{AppEvent, Track, User},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};
use tauri::{Emitter, Manager};

static MUSIC: OnceLock<Arc<Music>> = OnceLock::new();
static LAST_INTERNAL_ACTIVE_MS: AtomicU64 = AtomicU64::new(0);

fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis().min(u128::from(u64::MAX)) as u64)
        .unwrap_or(0)
}

pub(crate) fn mark_internal_media_active() {
    LAST_INTERNAL_ACTIVE_MS.store(now_epoch_ms(), Ordering::Release);
}

fn default_source_mode() -> String {
    "auto".to_string()
}

pub(crate) struct InternalMediaCandidate {
    pub info: crate::MediaInfo,
    pub has_session: bool,
    pub playing: bool,
    pub last_active_ms: u64,
    pub mode: String,
}

/// Pure source arbiter for the notch / widgets media bar:
/// - `"island"`: always use Nimovay Music.
/// - `"system"`: always use Windows SMTC (Chrome, Spotify, Apple Music, ...).
/// - `"auto"`: pick whichever source is actively playing; if both or neither play, pick the most recently activated.
pub(crate) fn select_active_media_source(
    mode: &str,
    internal_has: bool,
    internal_playing: bool,
    internal_ms: u64,
    system_has: bool,
    system_playing: bool,
    system_ms: u64,
) -> bool {
    match mode {
        "island" => true,
        "system" => false,
        _ => {
            if internal_playing && !system_playing {
                true
            } else if system_playing && !internal_playing {
                false
            } else if internal_playing && system_playing {
                internal_ms >= system_ms
            } else if internal_has && !system_has {
                true
            } else if !internal_has && system_has {
                false
            } else if internal_has && system_has {
                internal_ms >= system_ms
            } else {
                false
            }
        }
    }
}

pub(crate) fn on_power_wake() {
    static LAST_WAKE: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let mut last = LAST_WAKE.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(2)) {
        return;
    }
    *last = Some(std::time::Instant::now());
    drop(last);
    if let Some(music) = MUSIC.get() {
        let engine = music.engine.lock().ok().and_then(|slot| slot.clone());
        if let Some(engine) = engine {
            music.persist_current_position();
            engine.reconnect_after_wake();
        }
    }
}

fn current_playback_event(event: u64, selected: u64, engine: u64) -> bool {
    // Device reload and uncached seeks allocate a fresh generation internally.
    // Accept that current generation, while rejecting queued events from old songs.
    event >= selected && event == engine
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Library {
    #[serde(default)]
    recent: Vec<Track>,
    #[serde(default)]
    favorites: Vec<Track>,
    #[serde(default)]
    playlists: Vec<LocalPlaylist>,
    #[serde(default)]
    prefer_island: bool,
    #[serde(default = "default_source_mode")]
    source_mode: String,
    #[serde(default)]
    eq_enabled: bool,
    #[serde(default)]
    eq_gains: [f32; 10],
    #[serde(default)]
    last_track_id: Option<u64>,
    #[serde(default)]
    last_position_secs: f64,
    #[serde(default)]
    resume_positions: HashMap<u64, f64>,
}
#[derive(Clone, Serialize, Deserialize)]
struct LocalPlaylist {
    id: String,
    title: String,
    tracks: Vec<Track>,
}
#[derive(Default, Serialize, Deserialize)]
struct Account {
    #[serde(default)]
    session_id: Option<String>,
    #[serde(default)]
    api_host: Option<String>,
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    user: Option<User>,
    #[serde(default)]
    ytm_session: Option<crate::island_ytm::YtmSession>,
}

fn non_empty_trimmed(val: Option<&str>) -> Option<String> {
    val.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}
#[derive(Default)]
struct Data {
    library: Library,
    account: Account,
    catalog: HashMap<u64, Track>,
    queue: Vec<Track>,
    index: Option<usize>,
    generation: u64,
    auth_generation: u64,
    auth_busy: bool,
    auth_cancel: Arc<AtomicBool>,
    ytm_auth_generation: u64,
    ytm_auth_busy: bool,
    ytm_auth_cancel: Arc<AtomicBool>,
    loading: bool,
    ended: bool,
    error: String,
    quality: String,
    volume: f32,
    repeat: bool,
    shuffle: bool,
    pending_resume_seek: Option<(u64, f64)>,
}
pub struct Music {
    app: tauri::AppHandle,
    dir: PathBuf,
    client: SoundCloudClient,
    ytm: Arc<YtmClient>,
    data: Mutex<Data>,
    engine: Mutex<Option<Arc<AudioEngine>>>,
    tx: crossbeam_channel::Sender<AppEvent>,
    eq: Arc<EqParams>,
    rt: tokio::runtime::Handle,
    network: tokio::sync::Semaphore,
    likes_cursors: Mutex<HashMap<(u64, usize), String>>,
    ytm_search_cursors: Mutex<HashMap<String, String>>,
    ytm_likes_cursors: Mutex<HashMap<usize, String>>,
}

fn find_track(d: &Data, id: u64) -> Option<&Track> {
    d.catalog.get(&id)
        .or_else(|| d.queue.iter().find(|t| t.id == id))
        .or_else(|| d.library.recent.iter().find(|t| t.id == id))
        .or_else(|| d.library.favorites.iter().find(|t| t.id == id))
        .or_else(|| d.library.playlists.iter().flat_map(|p| &p.tracks).find(|t| t.id == id))
}

fn record_resume_position(lib: &mut Library, track_id: u64, pos_secs: f64, duration_secs: f64) -> bool {
    if !pos_secs.is_finite() || pos_secs < 3.0 {
        return false;
    }
    if duration_secs.is_finite() && duration_secs > 15.0 && pos_secs >= duration_secs - 5.0 {
        return clear_resume_position(lib, track_id);
    }
    let clamped = if duration_secs.is_finite() && duration_secs > 1.0 {
        pos_secs.min((duration_secs - 1.0).max(3.0))
    } else {
        pos_secs
    };
    let rounded = (clamped * 100.0).round() / 100.0;
    let prev = lib.resume_positions.get(&track_id).copied();
    let changed = prev.is_none_or(|p| (p - rounded).abs() >= 0.25)
        || lib.last_track_id != Some(track_id)
        || (lib.last_position_secs - rounded).abs() >= 0.25;
    lib.resume_positions.insert(track_id, rounded);
    lib.last_track_id = Some(track_id);
    lib.last_position_secs = rounded;
    if lib.resume_positions.len() > 100 {
        let keep: std::collections::HashSet<u64> = lib
            .recent
            .iter()
            .take(100)
            .map(|t| t.id)
            .chain(std::iter::once(track_id))
            .collect();
        lib.resume_positions.retain(|id, _| keep.contains(id));
    }
    changed
}

fn rename_local_playlist(lib: &mut Library, payload: &str) -> Result<(), String> {
    let (id, raw_title) = payload
        .split_once('|')
        .ok_or("Thiếu mã hoặc tên playlist mới")?;
    let title: String = raw_title.trim().chars().take(80).collect();
    if title.is_empty() {
        return Err("Hãy đặt tên playlist".into());
    }
    let p = lib
        .playlists
        .iter_mut()
        .find(|p| p.id == id.trim())
        .ok_or("Playlist không còn tồn tại")?;
    p.title = title;
    Ok(())
}

fn delete_local_playlist(lib: &mut Library, id: &str) -> Result<(), String> {
    let before = lib.playlists.len();
    lib.playlists.retain(|p| p.id != id.trim());
    if lib.playlists.len() == before {
        return Err("Playlist không còn tồn tại".into());
    }
    Ok(())
}

fn remove_local_playlist_track(lib: &mut Library, id: &str, track_id: u64) -> Result<(), String> {
    let p = lib
        .playlists
        .iter_mut()
        .find(|p| p.id == id.trim())
        .ok_or("Playlist không còn tồn tại")?;
    p.tracks.retain(|t| t.id != track_id);
    Ok(())
}

fn clear_resume_position(lib: &mut Library, track_id: u64) -> bool {
    let removed = lib.resume_positions.remove(&track_id).is_some();
    let cleared_last = if lib.last_track_id == Some(track_id) && lib.last_position_secs != 0.0 {
        lib.last_position_secs = 0.0;
        true
    } else {
        false
    };
    removed || cleared_last
}

fn shuffle_remaining_queue(queue: &mut Vec<Track>, current_index: Option<usize>, seed: u64) {
    if queue.len() <= 1 {
        return;
    }
    let start = match current_index {
        Some(i) if i + 1 < queue.len() => i + 1,
        Some(_) => return,
        None => 0,
    };
    let tail = &mut queue[start..];
    if tail.len() <= 1 {
        return;
    }
    let mut state = seed ^ 0x9E37_79B9_7F4A_7C15;
    for i in (1..tail.len()).rev() {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = ((state >> 32) as usize) % (i + 1);
        tail.swap(i, j);
    }
}

fn build_play_queue(d: &Data, chosen: u64, wanted: &[u64]) -> Result<(Vec<Track>, usize), String> {
    let selected = find_track(d, chosen).cloned().ok_or("Bài hát không còn trong danh sách, hãy tải lại")?;
    if wanted.len() > 200 { return Err("Chọn tối đa 200 bài một lần".into()); }
    let mut seen = std::collections::HashSet::new();
    let mut queue: Vec<Track> = wanted.iter().filter(|id| seen.insert(**id))
        .filter_map(|id| find_track(d, *id).cloned()).collect();
    let index = if let Some(index) = queue.iter().position(|t| t.id == chosen) { index } else {
        if queue.len() == 200 { queue.pop(); }
        queue.push(selected);
        queue.len() - 1
    };
    Ok((queue, index))
}

fn public_track(t: &Track) -> Value {
    let vid = youtube_video_id(t);
    json!({"id":t.id,"title":t.title,"artist":t.artist,"artist_id":t.artist_id,"duration_ms":t.duration_ms,
        "artwork_url":safe_art(t.artwork_url.as_deref()),"permalink_url":t.permalink_url,
        "is_go_plus":t.is_go_plus,"liked":t.liked,
        "provider":if vid.is_some() { "youtube" } else { "soundcloud" },
        "video_id":vid})
}
fn public_tracks(rows: &[Track]) -> Vec<Value> {
    rows.iter().map(public_track).collect()
}
fn safe_art(raw: Option<&str>) -> Option<String> {
    let u = url::Url::parse(raw?).ok()?;
    let host = u.host_str()?;
    (u.scheme() == "https"
        && (host == "sndcdn.com" || host.ends_with(".sndcdn.com") || is_safe_ytm_art_host(host)))
    .then(|| u.to_string())
}
fn allowed(window: &tauri::Window, write: bool) -> Result<(), String> {
    crate::ensure_window_allowed(
        window.label(),
        if write {
            &["music"]
        } else {
            &["music", "main", "notch_*", "settings", "desktop_widgets*"]
        },
    )
}
fn read_json<T: serde::de::DeserializeOwned + Default>(path: PathBuf) -> T {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn should_restart_on_toggle(ended: bool, snapshot: &PlaybackSnapshot) -> bool {
    ended || !snapshot.has_track
}

impl Music {
    fn get(app: tauri::AppHandle) -> Result<Arc<Self>, String> {
        if let Some(m) = MUSIC.get() {
            return Ok(m.clone());
        }
        let dir = crate::data_base_dir();
        let library: Library = read_json(dir.join("music_library.json"));
        let eq = Arc::new(EqParams::default());
        eq.set(library.eq_enabled, &library.eq_gains, true);
        let account = std::fs::read_to_string(dir.join("music_account.dat"))
            .ok()
            .and_then(|s| crate::dpapi_decrypt_text(&s).ok())
            .and_then(|s| serde_json::from_str::<Account>(&s).ok())
            .unwrap_or_default();
        let client = SoundCloudClient::new(account.token.clone(), None)?;
        let ytm = Arc::new(YtmClient::new(dir.clone())?);
        let (tx, rx) = crossbeam_channel::unbounded();
        let m = Arc::new(Self {
            app,
            dir,
            client,
            ytm,
            data: Mutex::new(Data {
                library,
                account,
                catalog: HashMap::new(),
                queue: Vec::new(),
                index: None,
                generation: 0,
                auth_generation: 0,
                auth_busy: false,
                auth_cancel: Arc::new(AtomicBool::new(false)),
                ytm_auth_generation: 0,
                ytm_auth_busy: false,
                ytm_auth_cancel: Arc::new(AtomicBool::new(false)),
                loading: false,
                ended: false,
                error: String::new(),
                quality: String::new(),
                volume: 0.7,
                repeat: false,
                shuffle: false,
                pending_resume_seek: None,
            }),
            engine: Mutex::new(None),
            tx,
            eq,
            rt: tauri::async_runtime::handle().inner().clone(),
            network: tokio::sync::Semaphore::new(3),
            likes_cursors: Mutex::new(HashMap::new()),
            ytm_search_cursors: Mutex::new(HashMap::new()),
            ytm_likes_cursors: Mutex::new(HashMap::new()),
        });
        if MUSIC.set(m.clone()).is_err() {
            return Ok(MUSIC.get().unwrap().clone());
        }
        let worker = m.clone();
        std::thread::Builder::new()
            .name("island-music-events".into())
            .spawn(move || {
                let (sid, api_host, token, user, ytm_sess) = {
                    let d = worker.data.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        d.account.session_id.clone(),
                        d.account.api_host.clone(),
                        d.account.token.clone(),
                        d.account.user.clone(),
                        d.account.ytm_session.clone(),
                    )
                };
                worker.rt.block_on(async {
                    worker.client.set_oauth_session_id(sid).await;
                    worker.client.set_oauth_api_host(api_host).await;
                    worker.client.set_oauth_token(token).await;
                    worker.client.set_user_id(user.map(|u| u.id)).await;
                    worker.ytm.set_session(ytm_sess).await;
                });
                while let Ok(event) = rx.recv() {
                    worker.on_event(event);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(m)
    }
    fn engine(&self) -> Arc<AudioEngine> {
        let mut slot = self.engine.lock().unwrap_or_else(|e| e.into_inner());
        slot.get_or_insert_with(|| {
            let app_for_repaint = self.app.clone();
            Arc::new(AudioEngine::new(
                self.rt.clone(),
                self.dir.join("music_cache"),
                0.7,
                1.0,
                None,
                self.eq.clone(),
                self.tx.clone(),
                Arc::new(AtomicBool::new(false)),
                Arc::new(move || {
                    if let Some(m) = MUSIC.get() {
                        m.emit();
                    } else {
                        crate::emit_to_allowed_windows(
                            &app_for_repaint,
                            &["main", "notch_*", "desktop_widgets", "desktop_widgets_*"],
                            "island-media-updated",
                            json!({"internal":true}),
                        );
                    }
                }),
            ))
        })
        .clone()
    }
    fn save_library(&self, d: &Data) -> Result<(), String> {
        crate::atomic_write_file(
            &self.dir.join("music_library.json"),
            &serde_json::to_vec(&d.library).map_err(|e| e.to_string())?,
        )
    }
    fn commit_library(&self, d: &mut Data, previous: Library) -> Result<(), String> {
        if let Err(error) = self.save_library(d) {
            d.library = previous;
            return Err(error);
        }
        Ok(())
    }
    fn save_account(&self, d: &Data) -> Result<(), String> {
        let text = serde_json::to_string(&d.account).map_err(|e| e.to_string())?;
        let encrypted = crate::dpapi_encrypt_text(&text)?;
        crate::atomic_write_file(&self.dir.join("music_account.dat"), encrypted.as_bytes())
    }
    fn remember(&self, tracks: &[Track]) {
        let mut d = self.data.lock().unwrap_or_else(|e| e.into_inner());
        if d.catalog.len() + tracks.len() > 2000 {
            d.catalog.clear();
        }
        for t in tracks {
            d.catalog.insert(t.id, t.clone());
        }
    }
    fn snapshot(&self, full: bool) -> Value {
        self.snapshot_with_library(full, true)
    }

    // Heartbeats only need transport state. Do not serialize thousands of library
    // tracks (or clone artwork URLs) to refresh the playback position.
    fn snapshot_with_library(&self, full: bool, collections: bool) -> Value {
        let playback = self
            .engine
            .lock()
            .unwrap()
            .as_ref()
            .map(|e| e.snapshot())
            .unwrap_or_default();
        let d = self.data.lock().unwrap_or_else(|e| e.into_inner());
        let current = d.index.and_then(|i| d.queue.get(i));
        let mut state = json!({"current":current.map(public_track),"index":d.index,
            "playing":playback.is_playing,"position":playback.position_secs,"duration":playback.duration_secs,
            "loading":d.loading,"error":d.error,"quality":d.quality,"volume":d.volume,"repeat":d.repeat,"shuffle":d.shuffle,
            "last_track_id":d.library.last_track_id,"last_position_secs":d.library.last_position_secs,
            "resume_positions":d.library.resume_positions,
            "source": match d.library.source_mode.as_str() {
                "island" => "island",
                "system" => "system",
                _ => "auto",
            },
            "auth_busy":d.auth_busy,
            "ytm_auth_busy":d.ytm_auth_busy,
            "user":d.account.user.as_ref().map(|u|json!({"id":u.id,"username":u.username,"is_go_plus":u.is_go_plus})),
            "ytm_user":d.account.ytm_session.as_ref().map(|s|json!({"name":s.user.name,"avatar_url":safe_art(s.user.avatar_url.as_deref())})),
            "eq_enabled":d.library.eq_enabled,"eq_gains":d.library.eq_gains});
        if collections {
            state["queue"] = json!(public_tracks(&d.queue));
            state["favorites"] = json!(public_tracks(&d.library.favorites));
        }
        if full {
            state["recent"] = json!(public_tracks(&d.library.recent));
            state["playlists"] = json!(
                d.library
                    .playlists
                    .iter()
                    .map(|p| json!({"id":p.id,"title":p.title,"tracks":public_tracks(&p.tracks)}))
                    .collect::<Vec<_>>()
            );
        }
        state
    }
    fn emit(&self) {
        // Only this view consumes the queue/library. Closed music windows should
        // cost neither JSON serialization nor delivery to every desktop WebView.
        if self.app.get_webview_window("music").is_some() {
            let _ = self.app.emit_to("music", "island-music-state", self.snapshot(false));
        }
        crate::emit_to_allowed_windows(
            &self.app,
            &["main", "notch_*", "desktop_widgets", "desktop_widgets_*"],
            "island-media-updated",
            json!({"internal":true}),
        );
    }
    fn persist_current_position(&self) {
        let playback = self
            .engine
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|e| e.snapshot()))
            .unwrap_or_default();
        if !playback.is_playing && playback.position_secs < 3.0 {
            return;
        }
        if let Ok(mut d) = self.data.lock() {
            if let Some(track) = d.index.and_then(|i| d.queue.get(i)) {
                let id = track.id;
                let dur = if playback.duration_secs > 0.0 {
                    playback.duration_secs
                } else {
                    track.duration_ms as f64 / 1000.0
                };
                if record_resume_position(&mut d.library, id, playback.position_secs, dur) {
                    let _ = self.save_library(&d);
                }
            }
        }
    }
    fn play_index(&self, index: usize) -> Result<(), String> {
        self.play_index_with_resume(index, false)
    }
    fn play_index_with_resume(&self, index: usize, resume: bool) -> Result<(), String> {
        self.persist_current_position();
        let engine = self.engine();
        {
            let mut d = self.data.lock().unwrap_or_else(|e| e.into_inner());
            let track = d.queue.get(index).cloned().ok_or("Hàng đợi đã thay đổi")?;
            let resume_pos = if resume {
                d.library
                    .resume_positions
                    .get(&track.id)
                    .copied()
                    .filter(|p| p.is_finite() && *p >= 3.0)
            } else {
                None
            };
            let ytm_vid = youtube_video_id(&track).map(str::to_owned);
            engine.set_volume(d.volume);
            d.generation = engine.play_track(
                self.client.clone(),
                PlayTrackRequest {
                    track_id: track.id,
                    duration_hint_ms: track.duration_ms,
                    prefer_hq: true,
                    cache_limit_mb: 128,
                    ytm_video_id: ytm_vid,
                    ytm_client: Some(self.ytm.clone()),
                },
            );
            d.index = Some(index);
            d.loading = true;
            d.ended = false;
            d.error.clear();
            d.quality.clear();
            d.pending_resume_seek = resume_pos.map(|p| (d.generation, p));
            d.library.prefer_island = d.library.source_mode == "island";
            if d.library.source_mode != "system" {
                mark_internal_media_active();
            }
            d.library.last_track_id = Some(track.id);
            d.library.last_position_secs = resume_pos.unwrap_or(0.0);
            d.library.recent.retain(|t| t.id != track.id);
            d.library.recent.insert(0, track);
            d.library.recent.truncate(100);
            if let Err(e) = self.save_library(&d) {
                d.error = format!("Nhạc vẫn phát nhưng chưa lưu lịch sử: {e}");
            }
        }
        let emit_src = self
            .data
            .lock()
            .map(|d| d.library.source_mode.clone())
            .unwrap_or_else(|_| "auto".to_string());
        crate::emit_to_allowed_windows(
            &self.app,
            &["main", "notch_*", "desktop_widgets", "desktop_widgets_*"],
            "island-music-source",
            json!({"source": emit_src}),
        );
        self.emit();
        Ok(())
    }
    fn toggle(&self) -> Result<(), String> {
        let engine = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let snapshot = engine.as_ref().map(|e| e.snapshot()).unwrap_or_default();
        let restart = {
            let d = self.data.lock().unwrap_or_else(|e| e.into_inner());
            if should_restart_on_toggle(d.ended, &snapshot) {
                d.index
            } else {
                None
            }
        };
        if let Some(index) = restart {
            self.play_index(index)?;
        } else if let Some(engine) = engine {
            let now_playing = engine.toggle_pause();
            if now_playing {
                mark_internal_media_active();
            }
            if !now_playing && snapshot.is_playing {
                self.persist_current_position();
            } else if !now_playing && !snapshot.is_playing {
                let resume = self
                    .data
                    .lock()
                    .ok()
                    .and_then(|d| {
                        let id = d.index.and_then(|i| d.queue.get(i)).map(|t| t.id)?;
                        Some((d.index?, d.library.resume_positions.contains_key(&id)))
                    });
                if let Some((index, has_pos)) = resume {
                    self.play_index_with_resume(index, has_pos)?;
                }
            }
            crate::emit_to_allowed_windows(
                &self.app,
                &["main", "notch_*", "desktop_widgets", "desktop_widgets_*"],
                "island-music-source",
                json!({"source": if now_playing { "island" } else { "auto" }}),
            );
        }
        Ok(())
    }
    fn step(&self, delta: isize) -> Result<(), String> {
        let target = {
            let mut d = self.data.lock().unwrap_or_else(|e| e.into_inner());
            let i = d.index.ok_or("Chưa có bài đang phát")?;
            if delta < 0 {
                i.saturating_sub(1)
            } else if i + 1 < d.queue.len() {
                i + 1
            } else if d.repeat {
                0
            } else {
                d.ended = true;
                drop(d);
                let eng = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if let Some(e) = eng {
                    e.pause();
                }
                self.emit();
                return Ok(());
            }
        };
        self.play_index(target)
    }
    fn on_event(&self, event: AppEvent) {
        let generation = match &event {
            AppEvent::TrackBuffering { generation, .. }
            | AppEvent::TrackLoadReady { generation, .. }
            | AppEvent::TrackLoadFailed { generation, .. } => Some(*generation),
            _ => None,
        };
        if let Some(generation) = generation {
            let current = self.engine.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
                .map(|e| e.playback_generation()).unwrap_or(0);
            let mut d = self.data.lock().unwrap_or_else(|e| e.into_inner());
            if !current_playback_event(generation, d.generation, current) {
                return;
            }
            d.generation = generation;
            if let Some((pending, _)) = &mut d.pending_resume_seek {
                *pending = generation;
            }
        }
        match event {
            AppEvent::AudioEnded => {
                if let Ok(mut d) = self.data.lock() {
                    if let Some(id) = d.index.and_then(|i| d.queue.get(i)).map(|t| t.id) {
                        if clear_resume_position(&mut d.library, id) {
                            let _ = self.save_library(&d);
                        }
                    }
                }
                let _ = self.step(1);
                return;
            }
            AppEvent::TrackBuffering {
                generation,
                buffering,
            } => {
                let mut d = self.data.lock().unwrap_or_else(|e| e.into_inner());
                if generation != d.generation {
                    return;
                }
                d.loading = buffering;
            }
            AppEvent::TrackLoadReady {
                generation,
                quality,
            } => {
                let pending_seek = {
                    let mut d = self.data.lock().unwrap_or_else(|e| e.into_inner());
                    if generation != d.generation {
                        return;
                    }
                    d.loading = false;
                    d.quality = quality.badge().into();
                    if matches!(d.pending_resume_seek, Some((gen_id, _)) if gen_id == generation) {
                        d.pending_resume_seek.take().map(|(_, pos)| pos)
                    } else {
                        None
                    }
                };
                if let Some(pos) = pending_seek {
                    let eng = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    if let Some(e) = eng {
                        e.seek_async(self.client.clone(), pos);
                    }
                }
            }
            AppEvent::TrackLoadFailed { generation, error } => {
                let mut d = self.data.lock().unwrap_or_else(|e| e.into_inner());
                if generation != d.generation {
                    return;
                }
                d.loading = false;
                d.error = error;
            }
            AppEvent::OAuthLoginUrlReady { flow_gen, .. } => {
                if self.data.lock().unwrap_or_else(|e| e.into_inner()).auth_generation != flow_gen {
                    return;
                }
            }
            AppEvent::OAuthSessionCompleted {
                session_id,
                api_host,
                user,
                flow_gen,
            } => {
                let mut d = self.data.lock().unwrap_or_else(|e| e.into_inner());
                if d.auth_generation != flow_gen || !d.auth_busy {
                    return;
                }
                self.rt.block_on(async {
                    self.client.set_oauth_session_id(Some(session_id.clone())).await;
                    self.client.set_oauth_api_host(Some(api_host.clone())).await;
                    self.client.set_oauth_token(None).await;
                    self.client.set_user_id(Some(user.id)).await;
                });
                d.account.session_id = Some(session_id);
                d.account.api_host = Some(api_host);
                d.account.token = None;
                d.account.user = Some(user);
                d.auth_busy = false;
                d.error.clear();
                if let Err(e) = self.save_account(&d) {
                    d.error = format!("Đã đăng nhập nhưng chưa lưu được phiên: {e}");
                }
            }
            AppEvent::AuthFailed(error) => {
                let mut d = self.data.lock().unwrap_or_else(|e| e.into_inner());
                if !d.auth_busy {
                    return;
                }
                d.auth_busy = false;
                d.error = error;
            }
            _ => return,
        }
        self.emit();
    }
}

#[tauri::command]
pub async fn music_state(
    window: tauri::Window,
    app: tauri::AppHandle,
    full: Option<bool>,
) -> Result<Value, String> {
    allowed(&window, false)?;
    let full = full.unwrap_or(true);
    Ok(Music::get(app)?.snapshot_with_library(full, full))
}

#[tauri::command]
pub async fn music_login(
    window: tauri::Window,
    app: tauri::AppHandle,
    mode: Option<String>,
    manual_token: Option<String>,
) -> Result<(), String> {
    allowed(&window, true)?;
    let login_mode = mode.as_deref().unwrap_or("motly");
    if !matches!(login_mode, "motly" | "default" | "ytm_webview" | "ytm_cookie") {
        return Err("Chế độ đăng nhập không hợp lệ".into());
    }
    let m = Music::get(app.clone())?;

    if matches!(login_mode, "ytm_webview" | "ytm_cookie") {
        let manual_cookie = if login_mode == "ytm_cookie" {
            let raw = non_empty_trimmed(manual_token.as_deref()).ok_or_else(|| {
                "Hãy dán Cookie từ music.youtube.com (có SAPISID) trước khi kết nối.".to_string()
            })?;
            Some(crate::island_ytm::parse_ytm_cookie_input(&raw)?)
        } else {
            None
        };
        let (ytm_cancel, ytm_gen) = {
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            if d.ytm_auth_busy {
                return Err(
                    "Đang chờ đăng nhập YouTube Music. Hãy hoàn tất hoặc hủy phiên trước.".into(),
                );
            }
            d.ytm_auth_generation += 1;
            d.ytm_auth_busy = true;
            d.error.clear();
            d.ytm_auth_cancel = Arc::new(AtomicBool::new(false));
            (d.ytm_auth_cancel.clone(), d.ytm_auth_generation)
        };
        m.emit();
        let music_handle = m.clone();
        tauri::async_runtime::spawn(async move {
            let cookie_res: Result<String, Option<String>> = if let Some(c) = manual_cookie {
                Ok(c)
            } else {
                match crate::island_web_login::spawn_web_login_helper(
                    crate::island_web_login::WebLoginSite::YouTube,
                    ytm_cancel.clone(),
                    180,
                )
                .await
                {
                    Ok(crate::island_web_login::WebLoginOutcome::Cookie(c)) => Ok(c),
                    Ok(crate::island_web_login::WebLoginOutcome::Cancelled) => {
                        if ytm_cancel.load(Ordering::Acquire) {
                            Err(None)
                        } else {
                            Err(Some("Đã đóng cửa sổ đăng nhập YouTube Music".into()))
                        }
                    }
                    Ok(crate::island_web_login::WebLoginOutcome::Token(_)) => {
                        Err(Some("Không lấy được cookie phiên YouTube Music".into()))
                    }
                    Ok(crate::island_web_login::WebLoginOutcome::Failed(err)) | Err(err) => {
                        Err(if ytm_cancel.load(Ordering::Acquire) {
                            None
                        } else {
                            Some(err)
                        })
                    }
                }
            };

            let cookie_str = match cookie_res {
                Ok(c) => c,
                Err(maybe_err) => {
                    let mut d = music_handle.data.lock().unwrap_or_else(|e| e.into_inner());
                    if d.ytm_auth_generation == ytm_gen && d.ytm_auth_busy {
                        d.ytm_auth_busy = false;
                        if let Some(err) = maybe_err {
                            d.error = err;
                        }
                    }
                    drop(d);
                    music_handle.emit();
                    return;
                }
            };

            if ytm_cancel.load(Ordering::Acquire) {
                return;
            }

            match music_handle.ytm.verify_cookie_and_fetch_session(&cookie_str).await {
                Ok(session) => {
                    let commit_session = {
                        let mut d = music_handle.data.lock().unwrap_or_else(|e| e.into_inner());
                        if d.ytm_auth_generation != ytm_gen || !d.ytm_auth_busy {
                            None
                        } else {
                            d.ytm_auth_busy = false;
                            d.error.clear();
                            d.account.ytm_session = Some(session.clone());
                            if let Err(e) = music_handle.save_account(&d) {
                                d.error = format!("Đã đăng nhập YouTube nhưng chưa lưu được phiên: {e}");
                            }
                            Some(session)
                        }
                    };
                    if let Some(sess) = commit_session {
                        music_handle.ytm.set_session(Some(sess)).await;
                        music_handle.ytm_likes_cursors.lock().unwrap_or_else(|e| e.into_inner()).clear();
                        music_handle.emit();
                    }
                }
                Err(err) => {
                    let mut d = music_handle.data.lock().unwrap_or_else(|e| e.into_inner());
                    if d.ytm_auth_generation == ytm_gen && d.ytm_auth_busy {
                        d.ytm_auth_busy = false;
                        d.error = err;
                    }
                    drop(d);
                    music_handle.emit();
                }
            }
        });
        return Ok(());
    }

    let (cancel, generation) = {
        let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
        if d.auth_busy {
            return Err("Đang chờ đăng nhập. Hãy hoàn tất hoặc hủy phiên trước.".into());
        }
        d.auth_generation += 1;
        d.auth_busy = true;
        d.error.clear();
        d.auth_cancel = Arc::new(AtomicBool::new(false));
        (d.auth_cancel.clone(), d.auth_generation)
    };
    m.emit();
    let (auth_tx, auth_rx) = crossbeam_channel::unbounded();
    let forward = m.clone();
    std::thread::spawn(move || {
        while let Ok(event) = auth_rx.recv() {
            if forward.data.lock().unwrap_or_else(|e| e.into_inner()).auth_generation == generation {
                let _ = forward.tx.send(event);
            }
        }
    });
    let http = m.client.http_client();
    tauri::async_runtime::spawn(async move {
        crate::motly::api::oauth_login::run_browser_oauth_flow(
            http,
            crate::motly::api::oauth_login::OAuthLoginMode::PrimaryWithFallback,
            cancel,
            generation,
            auth_tx,
            Arc::new(|| {}),
        )
        .await;
    });
    Ok(())
}

#[tauri::command]
pub async fn music_disconnect(
    window: tauri::Window,
    app: tauri::AppHandle,
    provider: Option<String>,
) -> Result<(), String> {
    allowed(&window, true)?;
    let m = Music::get(app.clone())?;
    if provider.as_deref() == Some("youtube") {
        {
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            d.ytm_auth_cancel.store(true, Ordering::Release);
            d.ytm_auth_generation += 1;
            d.ytm_auth_busy = false;
            d.account.ytm_session = None;
            d.error.clear();
            m.save_account(&d)?;
        }
        m.ytm_likes_cursors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        m.ytm.set_session(None).await;
        m.emit();
        return Ok(());
    }
    let (old_sid, old_host) = {
        let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
        d.auth_cancel.store(true, Ordering::Release);
        d.auth_generation += 1;
        d.auth_busy = false;
        let old_sid = d.account.session_id.take();
        let old_host = d.account.api_host.take();
        d.account.token = None;
        d.account.user = None;
        m.save_account(&d)?;
        (old_sid, old_host)
    };
    m.client.set_oauth_session_id(None).await;
    m.client.set_oauth_api_host(None).await;
    m.client.set_oauth_token(None).await;
    m.client.set_user_id(None).await;
    if let Some(sid) = old_sid {
        let http = m.client.http_client();
        tauri::async_runtime::spawn(async move {
            SoundCloudClient::logout_remote_session(http, sid, old_host).await;
        });
    }
    let eng = m.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(e) = eng {
        e.stop();
    }
    {
        let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
        d.loading = false;
        d.error.clear();
    }
    m.emit();
    Ok(())
}

#[tauri::command]
pub async fn music_catalog(
    window: tauri::Window,
    app: tauri::AppHandle,
    section: String,
    query: Option<String>,
    offset: Option<usize>,
    playlist_id: Option<u64>,
) -> Result<Value, String> {
    allowed(&window, true)?;
    let m = Music::get(app)?;
    let _permit = m
        .network
        .try_acquire()
        .map_err(|_| "Đang tải nhiều yêu cầu. Hãy đợi một chút rồi thử lại.")?;
    let user_id = m.data.lock().unwrap_or_else(|e| e.into_inner()).account.user.as_ref().map(|u| u.id);
    let previous_session = m.data.lock().unwrap_or_else(|e| e.into_inner()).account.session_id.clone();
    let result:Result<Value,String> = async { match section.as_str(){
        "discover"=>{
            let mood = query.as_deref().unwrap_or("lofi chill");
            let mood = match mood { "lofi chill" | "vietnam indie" | "chill electronic" | "piano ambient" => mood, _ => "lofi chill" };
            let (tracks, _) = m.client.search_tracks(mood,24,0).await?;
            m.remember(&tracks);
            Ok(json!({"tracks":public_tracks(&tracks),"has_more":false,"editorial":true}))
        },
        "discover_playlists"=>{
            let mood = query.as_deref().unwrap_or("lofi chill").trim();
            if mood.len()>512{return Err("Từ khóa quá dài".into());}
            let (playlists, has_more) = m.client.search_playlists(mood, 12, offset.unwrap_or(0).min(300)).await?;
            for p in &playlists { m.remember(&p.tracks); }
            Ok(json!({
                "playlists": playlists.iter().map(|p| json!({
                    "id": p.id,
                    "title": p.title,
                    "creator": p.creator,
                    "track_count": p.track_count,
                    "artwork_url": safe_art(p.artwork_url.as_deref())
                })).collect::<Vec<_>>(),
                "has_more": has_more
            }))
        },
        "related"=>{
            let seed_id = playlist_id
                .filter(|id| *id > 0)
                .or_else(|| query.as_deref().and_then(|q| q.trim().parse::<u64>().ok()).filter(|id| *id > 0))
                .ok_or("Thiếu bài hát gốc để gợi ý")?;
            let tracks = m.client.fetch_related_tracks(seed_id, 16).await?;
            m.remember(&tracks);
            Ok(json!({"section": "related", "tracks": public_tracks(&tracks), "seed_id": seed_id}))
        },
        "trending"=>{
            let tracks = m.client.fetch_trending_charts(16).await?;
            m.remember(&tracks);
            Ok(json!({"section": "trending", "tracks": public_tracks(&tracks)}))
        },
        "discover_artists"=>{
            let q = query.as_deref().unwrap_or("vietnam indie").trim();
            if q.len()>512{return Err("Từ khóa quá dài".into());}
            let (artists, _) = m.client.search_users(q, 12, 0).await?;
            Ok(json!({
                "artists": artists.iter().map(|a| json!({
                    "id": a.id,
                    "username": a.username,
                    "avatar_url": safe_art(a.avatar_url.as_deref()),
                    "followers_count": a.followers_count,
                    "track_count": a.track_count,
                    "verified": a.verified
                })).collect::<Vec<_>>()
            }))
        },
        "search"=>{
            let query=query.unwrap_or_default();if query.trim().len()>512{return Err("Từ khóa quá dài".into());}
            let (tracks,more)=m.client.search_tracks(query.trim(),30,offset.unwrap_or(0).min(3000)).await?;
            m.remember(&tracks);Ok(json!({"tracks":public_tracks(&tracks),"has_more":more}))
        },
        "likes"=>{
            let id=user_id.ok_or("Đăng nhập SoundCloud để xem bài yêu thích")?;
            let offset=offset.unwrap_or(0);
            let cursor=if offset==0 { None } else { Some(m.likes_cursors.lock().unwrap_or_else(|e| e.into_inner()).get(&(id,offset)).cloned().ok_or("Danh sách đã thay đổi, hãy tải lại từ đầu")?) };
            let (tracks,next)=m.client.fetch_likes(id,cursor.as_deref()).await?;
            {
                let mut cursors=m.likes_cursors.lock().unwrap_or_else(|e| e.into_inner());
                if offset==0 { cursors.retain(|(user,_),_|*user!=id); }
                if cursors.len()>100 { cursors.clear(); }
                if let Some(ref href)=next { if !tracks.is_empty() { cursors.insert((id,offset+tracks.len()),href.clone()); } }
            }
            m.remember(&tracks);Ok(json!({"tracks":public_tracks(&tracks),"has_more":next.is_some()&&!tracks.is_empty()}))
        },
        "playlists"=>{
            let id=user_id.ok_or("Đăng nhập SoundCloud để xem playlist")?;
            let playlists=m.client.fetch_playlists(id).await?;
            for p in &playlists{m.remember(&p.tracks);}
            Ok(json!({"playlists":playlists.iter().map(|p|json!({"id":p.id,"title":p.title,"creator":p.creator,"track_count":p.track_count,"artwork_url":safe_art(p.artwork_url.as_deref())})).collect::<Vec<_>>()}))
        },
        "artist"=>{
            let id=playlist_id.filter(|id|*id>0).ok_or("Thiếu nghệ sĩ")?;
            let profile=m.client.fetch_user_profile(id).await?;
            let tracks=m.client.fetch_user_top_tracks(id).await?;
            m.remember(&tracks);
            Ok(json!({"artist":{"id":profile.id,"username":profile.username,"description":profile.description,
                "city":profile.city,"avatar_url":safe_art(profile.avatar_url.as_deref()),"verified":profile.verified,
                "followers_count":profile.followers_count,"track_count":profile.track_count},"tracks":public_tracks(&tracks)}))
        },
        "playlist"=>{let tracks=m.client.fetch_playlist_tracks(playlist_id.ok_or("Thiếu playlist")?).await?;m.remember(&tracks);Ok(json!({"tracks":public_tracks(&tracks)}))},
        "resolve"=>{
            let raw=query.unwrap_or_default();
            if extract_youtube_url_target(raw.trim()).is_some() {
                let tracks = m.ytm.resolve_url(raw.trim()).await?;
                m.remember(&tracks);
                return Ok(json!({"tracks": public_tracks(&tracks), "provider": "youtube"}));
            }
            let u=url::Url::parse(raw.trim()).map_err(|_|"Link SoundCloud hoặc YouTube không hợp lệ")?;
            if u.scheme()!="https"||u.host_str()!=Some("soundcloud.com"){return Err("Hãy dán link https://soundcloud.com/... hoặc https://music.youtube.com/...".into());}
            let target=format!("{}/resolve?url={}",crate::motly::api::SC_API_V2,urlencoding::encode(u.as_str()));
            let value:Value=m.client.api_request_json(reqwest::Method::GET,&target).await?;
            if value["kind"]=="playlist"{let id=value["id"].as_u64().ok_or("Playlist thiếu ID")?;let tracks=m.client.fetch_playlist_tracks(id).await?;m.remember(&tracks);return Ok(json!({"tracks":public_tracks(&tracks)}));}
            // Search returns the canonical public DTO and handles artist/title normalization upstream.
            let id=value["id"].as_u64().ok_or("Link này không phải bài hát hoặc playlist")?;
            let dto:crate::motly::api::catalog::RawTrackDto=serde_json::from_value(value).map_err(|e|e.to_string())?;
            let track=crate::motly::api::catalog::map_raw_track(dto,false).ok_or("Không đọc được bài hát")?;
            debug_assert_eq!(track.id,id);m.remember(std::slice::from_ref(&track));Ok(json!({"tracks":[public_track(&track)]}))
        },
        "ytm_discover"=>{
            let mood = query.as_deref().unwrap_or("trending_vn").trim();
            if mood.len() > 128 { return Err("Từ khóa quá dài".into()); }
            let tracks = m.ytm.discover(mood).await?;
            m.remember(&tracks);
            Ok(json!({"tracks": public_tracks(&tracks), "has_more": false, "provider": "youtube"}))
        },
        "ytm_trending"=>{
            let tracks = m.ytm.trending().await?;
            m.remember(&tracks);
            Ok(json!({"section": "ytm_trending", "tracks": public_tracks(&tracks), "provider": "youtube"}))
        },
        "ytm_search" | "ytm_search_videos"=>{
            let q = query.unwrap_or_default();
            let trimmed = q.trim();
            if trimmed.is_empty() { return Err("Hãy nhập từ khóa tìm kiếm".into()); }
            if trimmed.len() > 512 { return Err("Từ khóa quá dài".into()); }
            let off = offset.unwrap_or(0);
            let cursor_key = format!("{}|{}", section, trimmed.to_lowercase());
            let token = if off == 0 {
                None
            } else {
                m.ytm_search_cursors.lock().unwrap_or_else(|e| e.into_inner()).get(&cursor_key).cloned()
            };
            let (tracks, next) = if section == "ytm_search_videos" {
                m.ytm.search_videos(trimmed, token.as_deref()).await?
            } else {
                m.ytm.search_songs(trimmed, token.as_deref()).await?
            };
            {
                let mut cursors = m.ytm_search_cursors.lock().unwrap_or_else(|e| e.into_inner());
                if cursors.len() > 64 { cursors.clear(); }
                if let Some(ref tok) = next {
                    cursors.insert(cursor_key, tok.clone());
                } else {
                    cursors.remove(&cursor_key);
                }
            }
            m.remember(&tracks);
            Ok(json!({"tracks": public_tracks(&tracks), "has_more": next.is_some() && !tracks.is_empty(), "provider": "youtube"}))
        },
        "ytm_related"=>{
            let vid = query.as_deref().unwrap_or("").trim();
            let tracks = m.ytm.related(vid).await?;
            m.remember(&tracks);
            Ok(json!({"section": "ytm_related", "tracks": public_tracks(&tracks), "provider": "youtube"}))
        },
        "ytm_resolve"=>{
            let raw = query.unwrap_or_default();
            let tracks = m.ytm.resolve_url(raw.trim()).await?;
            m.remember(&tracks);
            Ok(json!({"tracks": public_tracks(&tracks), "provider": "youtube"}))
        },
        "ytm_likes"=>{
            let off = offset.unwrap_or(0);
            let cursor = if off == 0 {
                None
            } else {
                Some(
                    m.ytm_likes_cursors
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get(&off)
                        .cloned()
                        .ok_or("Danh sách yêu thích YouTube đã thay đổi, hãy tải lại từ đầu")?,
                )
            };
            let (tracks, next) = m.ytm.fetch_liked_tracks(cursor.as_deref()).await?;
            {
                let mut cursors = m.ytm_likes_cursors.lock().unwrap_or_else(|e| e.into_inner());
                if off == 0 {
                    cursors.clear();
                }
                if cursors.len() > 64 {
                    cursors.clear();
                }
                if let Some(ref tok) = next {
                    if !tracks.is_empty() {
                        cursors.insert(off + tracks.len(), tok.clone());
                    }
                }
            }
            m.remember(&tracks);
            Ok(json!({"tracks": public_tracks(&tracks), "has_more": next.is_some() && !tracks.is_empty(), "provider": "youtube"}))
        },
        "ytm_playlists"=>{
            let playlists = m.ytm.fetch_library_playlists().await?;
            Ok(json!({
                "playlists": playlists.iter().map(|p| json!({
                    "id": p.id,
                    "title": p.title,
                    "creator": p.creator,
                    "track_count": p.track_count,
                    "artwork_url": safe_art(p.artwork_url.as_deref()),
                    "provider": "youtube"
                })).collect::<Vec<_>>(),
                "provider": "youtube"
            }))
        },
        "ytm_playlist"=>{
            let pid = query.unwrap_or_default();
            if pid.trim().is_empty() {
                return Err("Thiếu mã playlist YouTube".into());
            }
            let tracks = m.ytm.fetch_playlist_tracks(pid.trim()).await?;
            m.remember(&tracks);
            Ok(json!({"tracks": public_tracks(&tracks), "provider": "youtube"}))
        },
        "ytm_history"=>{
            let tracks = m.ytm.fetch_history_tracks().await?;
            m.remember(&tracks);
            Ok(json!({"tracks": public_tracks(&tracks), "provider": "youtube"}))
        },
        _=>Err("Mục nhạc không hợp lệ".into())
    } }.await;
    if section.starts_with("ytm_") {
        if result
            .as_ref()
            .err()
            .is_some_and(|e| e.to_lowercase().contains("hết hạn"))
        {
            let cleared = {
                let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
                if d.account.ytm_session.is_some() {
                    d.account.ytm_session = None;
                    d.error = "Phiên YouTube Music đã hết hạn. Hãy kết nối lại.".into();
                    let _ = m.save_account(&d);
                    true
                } else {
                    false
                }
            };
            if cleared {
                m.ytm_likes_cursors
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clear();
                m.ytm.set_session(None).await;
                m.emit();
            }
        }
    } else if result
        .as_ref()
        .err()
        .is_some_and(|e| e.contains("401"))
    {
        let cleared = {
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            if previous_session.is_some() && d.account.session_id == previous_session {
                d.account.session_id = None;
                d.account.api_host = None;
                d.account.token = None;
                d.account.user = None;
                d.error =
                    "Phiên SoundCloud đã hết hạn. Hãy đăng nhập lại; hàng đợi vẫn được giữ.".into();
                let _ = m.save_account(&d);
                true
            } else {
                false
            }
        };
        if cleared {
            m.client.set_oauth_session_id(None).await;
            m.client.set_oauth_api_host(None).await;
            m.client.set_oauth_token(None).await;
            m.client.set_user_id(None).await;
            m.emit();
        }
    }
    result
}

#[tauri::command]
pub async fn music_action(
    window: tauri::Window,
    app: tauri::AppHandle,
    action: String,
    track_id: Option<u64>,
    ids: Option<Vec<u64>>,
    value: Option<f64>,
    name: Option<String>,
) -> Result<Value, String> {
    allowed(&window, false)?;
    let m = Music::get(app)?;
    if !["play_pause", "prev", "next", "seek", "source"].contains(&action.as_str()) {
        allowed(&window, true)?;
    }
    // Catalog pages are bounded in memory. A still-visible song can outlive
    // that cache, so recover its canonical metadata before applying the action.
    if ["play", "enqueue", "play_next", "favorite", "add_playlist"].contains(&action.as_str()) {
        if let Some(id) = track_id {
            let missing = find_track(&m.data.lock().unwrap_or_else(|e| e.into_inner()), id).is_none();
            if missing {
                if id >= YTM_TRACK_ID_FLAG {
                    return Err("Bài hát YouTube không còn trong bộ nhớ đệm, hãy tìm lại".into());
                }
                let _permit = m.network.try_acquire()
                    .map_err(|_| "Đang tải nhạc, hãy đợi một chút rồi thử lại")?;
                let target = format!("{}/tracks/{}?access=playable,preview,blocked", crate::motly::api::SC_API_V2, id);
                let dto: crate::motly::api::catalog::RawTrackDto = m.client.api_request_json(reqwest::Method::GET, &target).await?;
                let track = crate::motly::api::catalog::map_raw_track(dto, false).ok_or("Bài hát không còn khả dụng")?;
                m.remember(std::slice::from_ref(&track));
            }
        }
    }
    match action.as_str() {
        "play" | "enqueue" | "play_next" => {
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            let resolve = |id: &u64| {
                d.catalog
                    .get(id)
                    .or_else(|| d.queue.iter().find(|t| t.id == *id))
                    .or_else(|| d.library.recent.iter().find(|t| t.id == *id))
                    .or_else(|| d.library.favorites.iter().find(|t| t.id == *id))
                    .or_else(|| {
                        d.library
                            .playlists
                            .iter()
                            .flat_map(|p| &p.tracks)
                            .find(|t| t.id == *id)
                    })
                    .cloned()
                    .ok_or_else(|| "Bài hát không còn trong danh sách, hãy tìm lại".to_string())
            };
            if action != "play" {
                let track = resolve(&track_id.ok_or("Thiếu bài hát")?)?;
                if d.queue.len() >= 200 {
                    return Err("Hàng đợi tối đa 200 bài".into());
                }
                if action == "play_next" {
                    let position = d.index.map(|i| i + 1).unwrap_or(0).min(d.queue.len());
                    d.queue.insert(position, track);
                } else {
                    d.queue.push(track);
                }
                drop(d);
            } else {
                let chosen = track_id.ok_or("Thiếu bài hát")?;
                let wanted = ids.unwrap_or_else(|| vec![chosen]);
                if wanted.len() > 200 {
                    return Err("Chọn tối đa 200 bài một lần".into());
                }
                let resume = name.as_deref() == Some("resume");
                let (queue, index) = build_play_queue(&d, chosen, &wanted)?;
                d.queue = queue;
                drop(d);
                m.play_index_with_resume(index, resume)?;
            }
        }
        "play_index" => {
            let n = value.ok_or("Thiếu vị trí")?;
            if !n.is_finite() || n < 0.0 {
                return Err("Vị trí không hợp lệ".into());
            }
            m.play_index(n as usize)?;
        }
        "play_pause" => m.toggle()?,
        "prev" => m.step(-1)?,
        "next" => m.step(1)?,
        "seek" => {
            let p = value.ok_or("Thiếu vị trí tua")?;
            if !p.is_finite() || p < 0.0 {
                return Err("Vị trí tua không hợp lệ".into());
            }
            if let Ok(mut d) = m.data.lock() {
                if let Some(track) = d.index.and_then(|i| d.queue.get(i)).cloned() {
                    let dur = track.duration_ms as f64 / 1000.0;
                    if record_resume_position(&mut d.library, track.id, p, dur) {
                        let _ = m.save_library(&d);
                    }
                }
            }
            let eng = m.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(e) = eng {
                e.seek_async(m.client.clone(), p);
            }
        }
        "volume" => {
            let v = value
                .filter(|v| v.is_finite())
                .ok_or("Âm lượng không hợp lệ")?
                .clamp(0.0, 1.0) as f32;
            m.data.lock().unwrap_or_else(|e| e.into_inner()).volume = v;
            let eng = m.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(e) = eng {
                e.set_volume(v);
            }
        }
        "repeat" => {
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            d.repeat = !d.repeat;
        }
        "shuffle" => {
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            d.shuffle = !d.shuffle;
            if d.shuffle {
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|x| x.as_nanos() as u64)
                    .unwrap_or(42);
                let cur_idx = d.index;
                shuffle_remaining_queue(&mut d.queue, cur_idx, seed);
            }
        }
        "source" => {
            let src = name.unwrap_or_default();
            if !matches!(src.as_str(), "auto" | "island" | "system") {
                return Err("Nguồn nhạc không hợp lệ".into());
            }
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            let previous = d.library.clone();
            d.library.source_mode = src.clone();
            d.library.prefer_island = src == "island";
            m.commit_library(&mut d, previous)?;
            if src == "island" {
                mark_internal_media_active();
            }
        }
        "favorite" => {
            let id = track_id.ok_or("Thiếu bài hát")?;
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            let previous = d.library.clone();
            if d.library.favorites.iter().any(|t| t.id == id) {
                d.library.favorites.retain(|t| t.id != id);
            } else {
                let t = find_track(&d, id).cloned()
                    .ok_or("Không tìm thấy bài hát")?;
                if d.library.favorites.len() >= 500 {
                    return Err("Yêu thích tối đa 500 bài".into());
                }
                d.library.favorites.push(t);
            }
            m.commit_library(&mut d, previous)?;
        }
        "new_playlist" => {
            let title = name
                .unwrap_or_default()
                .trim()
                .chars()
                .take(80)
                .collect::<String>();
            if title.is_empty() {
                return Err("Hãy đặt tên playlist".into());
            }
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            let previous = d.library.clone();
            if d.library.playlists.len() >= 30 {
                return Err("Tối đa 30 playlist trên Nimovay".into());
            }
            d.library.playlists.push(LocalPlaylist {
                id: crate::base64url_no_pad(&crate::csprng_bytes(12)?),
                title,
                tracks: vec![],
            });
            m.commit_library(&mut d, previous)?;
        }
        "add_playlist" => {
            let id = track_id.ok_or("Thiếu bài hát")?;
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            let previous = d.library.clone();
            let t = d
                .catalog
                .get(&id)
                .or_else(|| d.queue.iter().find(|t| t.id == id))
                .or_else(|| d.library.recent.iter().find(|t| t.id == id))
                .or_else(|| d.library.favorites.iter().find(|t| t.id == id))
                .cloned()
                .ok_or("Không tìm thấy bài hát")?;
            let p = d
                .library
                .playlists
                .iter_mut()
                .find(|p| Some(&p.id) == name.as_ref())
                .ok_or("Playlist không còn tồn tại")?;
            if !p.tracks.iter().any(|t| t.id == id) {
                if p.tracks.len() >= 200 {
                    return Err("Playlist tối đa 200 bài".into());
                }
                p.tracks.push(t);
            }
            m.commit_library(&mut d, previous)?;
        }
        "add_playlist_bulk" => {
            let wanted = ids.unwrap_or_default();
            if wanted.is_empty() {
                return Err("Chưa có bài hát nào để thêm vào playlist".into());
            }
            if wanted.len() > 200 {
                return Err("Chọn tối đa 200 bài một lần".into());
            }
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            let previous = d.library.clone();
            let resolved: Vec<Track> = wanted
                .iter()
                .filter_map(|id| find_track(&d, *id).cloned())
                .collect();
            let p = d
                .library
                .playlists
                .iter_mut()
                .find(|p| Some(&p.id) == name.as_ref())
                .ok_or("Playlist không còn tồn tại")?;
            for t in resolved {
                if p.tracks.len() >= 200 {
                    break;
                }
                if !p.tracks.iter().any(|existing| existing.id == t.id) {
                    p.tracks.push(t);
                }
            }
            m.commit_library(&mut d, previous)?;
        }
        "rename_playlist" => {
            let payload = name.as_deref().unwrap_or("");
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            let previous = d.library.clone();
            rename_local_playlist(&mut d.library, payload)?;
            m.commit_library(&mut d, previous)?;
        }
        "delete_playlist" => {
            let pid = name.as_deref().unwrap_or("");
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            let previous = d.library.clone();
            delete_local_playlist(&mut d.library, pid)?;
            m.commit_library(&mut d, previous)?;
        }
        "remove_playlist_track" => {
            let pid = name.as_deref().unwrap_or("");
            let tid = track_id.ok_or("Thiếu bài hát cần xóa")?;
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            let previous = d.library.clone();
            remove_local_playlist_track(&mut d.library, pid, tid)?;
            m.commit_library(&mut d, previous)?;
        }
        "remove_queue" => {
            let index = value
                .filter(|v| v.is_finite() && *v >= 0.0)
                .ok_or("Thiếu vị trí")? as usize;
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            if index >= d.queue.len() {
                return Err("Hàng đợi đã thay đổi".into());
            }
            if d.index == Some(index) {
                return Err("Hãy chuyển bài trước khi xóa bài đang phát".into());
            }
            d.queue.remove(index);
            if let Some(cur) = d.index {
                if index < cur {
                    d.index = Some(cur - 1);
                }
            }
        }
        "clear_cache" => {
            let eng = m.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(e) = eng {
                e.clear_cache()?;
            }
        }
        _ => return Err("Thao tác nhạc không hợp lệ".into()),
    }
    if action == "source" {
        crate::emit_to_allowed_windows(
            &m.app,
            &["main", "notch_*", "desktop_widgets", "desktop_widgets_*"],
            "island-music-source",
            json!({"source":m.snapshot(false)["source"]}),
        );
    }
    m.emit();
    Ok(m.snapshot(true))
}

#[tauri::command]
pub async fn music_like_soundcloud(
    window: tauri::Window,
    app: tauri::AppHandle,
    track_id: u64,
    liked: bool,
) -> Result<(), String> {
    allowed(&window, true)?;
    let m = Music::get(app)?;
    let user = m
        .data
        .lock()
        .unwrap()
        .account
        .user
        .as_ref()
        .map(|u| u.id)
        .ok_or("Cần đăng nhập SoundCloud")?;
    m.client.set_track_liked(user, track_id, liked).await
}

#[tauri::command]
pub async fn music_like_youtube(
    window: tauri::Window,
    app: tauri::AppHandle,
    video_id: String,
    liked: bool,
) -> Result<(), String> {
    allowed(&window, true)?;
    let m = Music::get(app)?;
    if m
        .data
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .account
        .ytm_session
        .is_none()
    {
        return Err("Cần đăng nhập YouTube Music".into());
    }
    m.ytm.set_track_liked(&video_id, liked).await
}

#[tauri::command]
pub async fn music_ytm_playlist_mutate(
    window: tauri::Window,
    app: tauri::AppHandle,
    op: String,
    playlist_id: Option<String>,
    title: Option<String>,
    video_ids: Option<Vec<String>>,
) -> Result<Value, String> {
    allowed(&window, true)?;
    let m = Music::get(app)?;
    let _permit = m
        .network
        .try_acquire()
        .map_err(|_| "Đang tải nhiều yêu cầu. Hãy đợi một chút rồi thử lại.")?;
    if m.data
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .account
        .ytm_session
        .is_none()
    {
        return Err("Cần đăng nhập YouTube Music".into());
    }
    let vids = video_ids.unwrap_or_default();
    let result: Result<Value, String> = match op.as_str() {
        "create" => {
            let pid = m
                .ytm
                .create_playlist(title.as_deref().unwrap_or(""), &vids)
                .await?;
            Ok(json!({ "ok": true, "playlist_id": pid }))
        }
        "add" => {
            let pid = playlist_id.as_deref().unwrap_or("");
            m.ytm.add_videos_to_playlist(pid, &vids).await?;
            Ok(json!({ "ok": true }))
        }
        "remove" => {
            let pid = playlist_id.as_deref().unwrap_or("");
            let vid = vids
                .first()
                .map(String::as_str)
                .ok_or("Thiếu bài hát cần xóa khỏi playlist")?;
            m.ytm.remove_video_from_playlist(pid, vid).await?;
            Ok(json!({ "ok": true }))
        }
        _ => Err("Thao tác playlist YouTube không hợp lệ".into()),
    };
    if result
        .as_ref()
        .err()
        .is_some_and(|e| e.to_lowercase().contains("hết hạn"))
    {
        let cleared = {
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            if d.account.ytm_session.is_some() {
                d.account.ytm_session = None;
                d.error = "Phiên YouTube Music đã hết hạn. Hãy kết nối lại.".into();
                let _ = m.save_account(&d);
                true
            } else {
                false
            }
        };
        if cleared {
            m.ytm_likes_cursors
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
            m.ytm.set_session(None).await;
            m.emit();
        }
    }
    result
}

pub(crate) fn internal_media_candidate(
    known: Option<&str>,
    include_thumb: bool,
) -> Option<InternalMediaCandidate> {
    let m = MUSIC.get()?;
    let (playback, raw_peak) = m
        .engine
        .lock()
        .ok()?
        .as_ref()
        .map(|e| (e.snapshot(), e.current_peak()))
        .unwrap_or_default();
    let d = m.data.lock().ok()?;
    let mode = match d.library.source_mode.as_str() {
        "island" => "island".to_string(),
        "system" => "system".to_string(),
        _ => "auto".to_string(),
    };
    let last_active_ms = LAST_INTERNAL_ACTIVE_MS.load(Ordering::Acquire);
    let Some(t) = d.index.and_then(|i| d.queue.get(i)) else {
        return Some(InternalMediaCandidate {
            info: crate::MediaInfo::default(),
            has_session: false,
            playing: false,
            last_active_ms,
            mode,
        });
    };
    let thumb = if include_thumb && known != Some(format!("{}|{}", t.title, t.artist).as_str()) {
        safe_art(t.artwork_url.as_deref()).unwrap_or_default()
    } else {
        String::new()
    };
    let active_playing = playback.is_playing || (d.loading && !d.ended && d.error.is_empty());
    let info = crate::MediaInfo {
        has_session: true,
        playing: playback.is_playing,
        title: t.title.clone(),
        artist: t.artist.clone(),
        album: String::new(),
        source_app: "Nimovay Music".into(),
        position_secs: playback.position_secs,
        duration_secs: if playback.duration_secs > 0.0 {
            playback.duration_secs
        } else {
            t.duration_ms as f64 / 1000.0
        },
        thumbnail_b64: thumb,
        audio_peak: if playback.is_playing {
            raw_peak.clamp(0.0, 1.0)
        } else {
            0.0
        },
        shuffle: d.shuffle,
        can_shuffle: true,
        video_id: youtube_video_id(t).unwrap_or_default().to_string(),
        ..Default::default()
    };
    Some(InternalMediaCandidate {
        info,
        has_session: true,
        playing: active_playing,
        last_active_ms,
        mode,
    })
}

pub fn transport_internal(action: &str, value: Option<f64>) -> Result<bool, String> {
    let Some(m) = MUSIC.get() else {
        return Ok(false);
    };
    let result = match action {
        "next" => m.step(1),
        "prev" => m.step(-1),
        "play_pause" => m.toggle(),
        "shuffle" => {
            let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
            d.shuffle = !d.shuffle;
            if d.shuffle {
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|x| x.as_nanos() as u64)
                    .unwrap_or(42);
                let cur_idx = d.index;
                shuffle_remaining_queue(&mut d.queue, cur_idx, seed);
            }
            Ok(())
        }
        "seek" => {
            if let Some(v) = value.filter(|v| v.is_finite() && *v >= 0.0) {
                if let Ok(mut d) = m.data.lock() {
                    if let Some(track) = d.index.and_then(|i| d.queue.get(i)).cloned() {
                        let dur = track.duration_ms as f64 / 1000.0;
                        if record_resume_position(&mut d.library, track.id, v, dur) {
                            let _ = m.save_library(&d);
                        }
                    }
                }
                let eng = m.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if let Some(e) = eng {
                    e.seek_async(m.client.clone(), v);
                }
            }
            Ok(())
        }
        _ => Err("Lệnh nhạc không hợp lệ".into()),
    };
    m.emit();
    result.map(|_| true)
}

#[tauri::command]
pub async fn open_music_window(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    crate::ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    if let Some(w) = app_handle.get_webview_window("music") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    let w = tauri::WebviewWindowBuilder::new(
        &app_handle,
        "music",
        tauri::WebviewUrl::App("music.html".into()),
    )
    .title("Âm nhạc · Nimovay")
    .inner_size(1120.0, 740.0)
    .min_inner_size(800.0, 580.0)
    .decorations(false)
    .resizable(true)
    .center()
    .build()
    .map_err(|e| e.to_string())?;
    crate::apply_island_icon(&w);
    crate::apply_webview_low_memory(&w);
    Ok(())
}

pub fn shutdown_music() {
    if let Some(m) = MUSIC.get() {
        m.persist_current_position();
        if let Ok(mut d) = m.data.lock() {
            d.auth_cancel.store(true, Ordering::Release);
            d.auth_busy = false;
            d.ytm_auth_cancel.store(true, Ordering::Release);
            d.ytm_auth_busy = false;
        }
        let eng = m.engine.lock().ok().and_then(|g| g.clone());
        if let Some(e) = eng {
            e.shutdown_audio();
        }
    }
}

pub(crate) fn ytm_client() -> Option<Arc<YtmClient>> {
    MUSIC.get().map(|m| m.ytm.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_events_accept_device_recovery_but_reject_stale_selection() {
        assert!(current_playback_event(8, 7, 8), "reconnect/seek completion must clear loading");
        assert!(current_playback_event(8, 8, 8));
        assert!(!current_playback_event(7, 7, 8), "old completion after reconnect");
        assert!(!current_playback_event(8, 9, 9), "old song after user selected another");
        assert!(!current_playback_event(10, 9, 9), "never accept an unissued generation");
    }
    fn queue_track(id: u64) -> Track {
        serde_json::from_value(json!({"id":id,"urn":format!("soundcloud:tracks:{id}"),"title":format!("Track {id}"),"artist":"Test","duration_ms":8000,"artwork_url":null,"permalink_url":null,"is_go_plus":false,"liked":false})).unwrap()
    }
    #[test]
    fn play_selection_beyond_first_200_and_stale_queue_entries() {
        let mut d=Data::default();
        d.library.favorites=(1..=500).map(queue_track).collect();
        let (queue,index)=build_play_queue(&d,450,&(1..=200).collect::<Vec<_>>()).unwrap();
        assert_eq!(queue.len(),200); assert_eq!(queue[index].id,450);
        let (queue,index)=build_play_queue(&d,450,&[9999,1,1,450]).unwrap();
        assert_eq!(queue.iter().map(|t|t.id).collect::<Vec<_>>(),vec![1,450]); assert_eq!(index,1);
        assert!(build_play_queue(&d,9999,&[1,2]).is_err());
        assert!(build_play_queue(&d,1,&(1..=201).collect::<Vec<_>>()).is_err());
    }
    #[test]
    fn playlist_only_tracks_support_play_and_favorite_resolution() {
        let mut d=Data::default();
        d.library.playlists.push(LocalPlaylist{id:"local".into(),title:"Test".into(),tracks:vec![queue_track(7)]});
        assert_eq!(find_track(&d,7).unwrap().id,7);
        let (queue,index)=build_play_queue(&d,7,&[]).unwrap();
        assert_eq!(queue[index].id,7);
    }
    #[test]
    fn public_track_serialization_excludes_private_authorization() {
        let raw=json!({"id":1,"urn":"soundcloud:tracks:1","title":"Test","artist":"Artist","duration_ms":8000,"artwork_url":null,"permalink_url":"https://soundcloud.com/artist/track","track_authorization":"private-session-sentinel","is_go_plus":false,"liked":false});
        let track:Track=serde_json::from_value(raw).unwrap();
        let public=public_track(&track).to_string();
        assert!(!public.contains("private-session-sentinel"));assert!(!public.contains("track_authorization"));
        assert!(public.contains("Artist"));
    }
    #[test]
    #[ignore = "Streams one public SoundCloud track briefly with output volume zero"]
    fn live_public_soundcloud_stream_muted() {
        use std::time::{Duration, Instant};
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _enter = rt.enter();
        let client = SoundCloudClient::new(None, None).unwrap();
        let (tracks, _) = rt
            .block_on(client.search_tracks("lofi chill", 3, 0))
            .unwrap();
        let track = tracks
            .into_iter()
            .find(|t| !t.is_go_plus)
            .expect("Need a public non-Go+ test track");
        let temp = std::env::temp_dir().join(format!("island_music_public_{}", std::process::id()));
        let (tx, rx) = crossbeam_channel::unbounded();
        let engine = AudioEngine::new(
            rt.handle().clone(),
            temp.clone(),
            0.0,
            1.0,
            None,
            Arc::new(EqParams::default()),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(|| {}),
        );
        engine.play_track(
            client,
            PlayTrackRequest {
                track_id: track.id,
                duration_hint_ms: track.duration_ms,
                prefer_hq: false,
                cache_limit_mb: 16,
                ytm_video_id: None,
                ytm_client: None,
            },
        );
        let deadline = Instant::now() + Duration::from_secs(25);
        let mut quality = String::new();
        while Instant::now() < deadline {
            while let Ok(event) = rx.try_recv() {
                match event {
                    AppEvent::TrackLoadFailed { error, .. } => panic!("{error}"),
                    AppEvent::TrackLoadReady { quality: q, .. } => quality = q.badge().into(),
                    _ => {}
                }
            }
            if engine.snapshot().is_playing && engine.snapshot().position_secs > 0.3 {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let snapshot = engine.snapshot();
        engine.pause();
        engine.stop();
        assert!(snapshot.is_playing, "Public streaming did not start");
        assert!(snapshot.position_secs > 0.0);
        println!(
            "LIVE_PUBLIC_STREAM track_id={} position={:.2} duration={:.2} quality={} muted=true",
            track.id, snapshot.position_secs, snapshot.duration_secs, quality
        );
        std::thread::sleep(Duration::from_millis(300));
        let _ = std::fs::remove_dir_all(temp);
    }
    #[test]
    #[ignore = "Reads the public SoundCloud search API; requires internet but no account"]
    fn live_public_soundcloud_search() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let (tracks, more) = rt
            .block_on(async {
                let client = SoundCloudClient::new(None, None).unwrap();
                client.search_tracks("lofi", 3, 0).await
            })
            .expect("Public SoundCloud search must return tracks");
        assert!(!tracks.is_empty());
        println!(
            "LIVE_PUBLIC_SEARCH tracks={} has_more={}",
            tracks.len(),
            more
        );
        for t in tracks {
            assert!(!t.title.is_empty());
            assert!(t.id > 0);
        }
    }
    #[test]
    #[ignore = "Initializes a real audio output and plays a silent cached MP3 with volume zero"]
    fn live_cached_audio_play_pause_seek_without_network() {
        use std::time::{Duration, Instant};
        let fixture = std::env::var("ISLAND_TEST_MP3")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/silent-test.mp3")
            });
        assert!(fixture.is_file(), "Set ISLAND_TEST_MP3 or provide src-tauri/tests/fixtures/silent-test.mp3");
        let temp = std::env::temp_dir().join(format!("island_music_native_{}", std::process::id()));
        let cache = crate::motly::audio::cache::AudioCache::new(temp.clone());
        std::fs::copy(&fixture, cache.track_path(77)).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _enter = rt.enter();
        let client = SoundCloudClient::new(None, None).unwrap();
        let (tx, rx) = crossbeam_channel::unbounded();
        let engine = AudioEngine::new(
            rt.handle().clone(),
            temp.clone(),
            0.0,
            1.0,
            None,
            Arc::new(EqParams::default()),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(|| {}),
        );
        engine.play_track(
            client.clone(),
            PlayTrackRequest {
                track_id: 77,
                duration_hint_ms: 8000,
                prefer_hq: false,
                cache_limit_mb: 16,
                ytm_video_id: None,
                ytm_client: None,
            },
        );
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline {
            if let Ok(AppEvent::TrackLoadFailed { error, .. }) = rx.try_recv() {
                panic!("{error}");
            }
            if engine.snapshot().is_playing && engine.snapshot().position_secs > 0.2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let before = engine.snapshot();
        assert!(before.is_playing);
        assert!(before.position_secs > 0.0);
        assert!(before.duration_secs > 7.0);
        engine.pause();
        std::thread::sleep(Duration::from_millis(100));
        assert!(!engine.snapshot().is_playing);
        engine.seek_async(client, 2.0);
        std::thread::sleep(Duration::from_millis(600));
        engine.play();
        std::thread::sleep(Duration::from_millis(600));
        let after = engine.snapshot();
        assert!(after.is_playing);
        assert!(after.position_secs >= 2.0);
        engine.stop();
        assert!(!engine.snapshot().has_track);
        println!(
            "LIVE_NATIVE_AUDIO duration={:.2} seek_position={:.2} volume=0 cache_only=true",
            before.duration_secs, after.position_secs
        );
        let _ = std::fs::remove_dir_all(temp);
    }
    #[test]
    fn artwork_and_public_metadata_do_not_expose_auth() {
        assert!(safe_art(Some("https://i1.sndcdn.com/art.jpg")).is_some());
        assert!(safe_art(Some("https://lh3.googleusercontent.com/abc=w544-h544-l90-rj")).is_some());
        assert!(safe_art(Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg")).is_some());
        for u in [
            "http://i1.sndcdn.com/a",
            "https://evil.example/a",
            "https://i1.sndcdn.com.evil.test/a",
            "file:///C:/secret",
        ] {
            assert!(safe_art(Some(u)).is_none());
        }
    }

    #[test]
    fn toggle_resumes_from_paused_suspended_without_restarting_zero() {
        assert!(!should_restart_on_toggle(
            false,
            &PlaybackSnapshot {
                has_track: true,
                is_playing: false,
                position_secs: 42.0,
                duration_secs: 180.0,
            }
        ));
        assert!(should_restart_on_toggle(
            true,
            &PlaybackSnapshot {
                has_track: true,
                is_playing: false,
                position_secs: 42.0,
                duration_secs: 180.0,
            }
        ));
        assert!(should_restart_on_toggle(
            false,
            &PlaybackSnapshot {
                has_track: false,
                is_playing: false,
                position_secs: 0.0,
                duration_secs: 0.0,
            }
        ));
    }

    #[test]
    fn shuffle_preserves_current_track_and_library_resume_defaults() {
        let mut queue = (1..=8).map(queue_track).collect::<Vec<_>>();
        shuffle_remaining_queue(&mut queue, Some(2), 12345);
        assert_eq!(queue[0].id, 1);
        assert_eq!(queue[1].id, 2);
        assert_eq!(queue[2].id, 3);
        let mut tail_ids = queue[3..].iter().map(|t| t.id).collect::<Vec<_>>();
        tail_ids.sort();
        assert_eq!(tail_ids, vec![4, 5, 6, 7, 8]);

        let legacy_lib: Library = serde_json::from_str(r#"{"prefer_island":true}"#).unwrap();
        assert_eq!(legacy_lib.last_track_id, None);
        assert_eq!(legacy_lib.last_position_secs, 0.0);
        assert_eq!(legacy_lib.source_mode, "auto");
        assert!(legacy_lib.resume_positions.is_empty());
    }

    #[test]
    fn auto_source_selection_switches_between_nimovay_and_system_media() {
        // Playing source always wins over paused source in "auto" mode.
        assert!(select_active_media_source("auto", true, true, 100, true, false, 999));
        assert!(!select_active_media_source("auto", true, false, 999, true, true, 100));
        // When both play simultaneously, the more recently activated one wins.
        assert!(select_active_media_source("auto", true, true, 500, true, true, 400));
        assert!(!select_active_media_source("auto", true, true, 400, true, true, 500));
        // When neither plays, whichever has an active session wins, or latest timestamp if both do.
        assert!(!select_active_media_source("auto", false, false, 0, true, false, 200));
        assert!(select_active_media_source("auto", true, false, 200, false, false, 0));
        // Explicit locks override automatic switching.
        assert!(select_active_media_source("island", false, false, 0, true, true, 999));
        assert!(!select_active_media_source("system", true, true, 999, false, false, 0));
    }

    #[test]
    fn resume_positions_persist_two_tracks_independently_across_restart() {
        let dir = std::env::temp_dir().join(format!("island_music_resume_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lib_path = dir.join("music_library.json");

        let mut lib = Library::default();
        lib.recent = vec![queue_track(202), queue_track(101)];
        assert!(record_resume_position(&mut lib, 101, 47.5, 210.0));
        assert!(record_resume_position(&mut lib, 202, 118.25, 240.0));
        // Short snippet (< 3s) does not erase saved progress for either track.
        assert!(!record_resume_position(&mut lib, 101, 1.5, 210.0));

        crate::atomic_write_file(&lib_path, &serde_json::to_vec(&lib).unwrap()).unwrap();

        // Simulated restart reads Library back from disk cleanly.
        let reloaded: Library = read_json(lib_path.clone());
        assert_eq!(reloaded.resume_positions.get(&101).copied(), Some(47.5));
        assert_eq!(reloaded.resume_positions.get(&202).copied(), Some(118.25));

        // Resuming track 101 keeps track 202 intact; finishing track 101 clears only track 101.
        let mut after_resume = reloaded.clone();
        assert!(record_resume_position(&mut after_resume, 101, 208.0, 210.0));
        assert_eq!(after_resume.resume_positions.get(&101), None);
        assert_eq!(after_resume.resume_positions.get(&202).copied(), Some(118.25));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn account_deserializes_legacy_and_motly_session_formats() {
        let legacy: Account = serde_json::from_str(r#"{"token":"2-123-456-tok"}"#).unwrap();
        assert_eq!(legacy.token.as_deref(), Some("2-123-456-tok"));
        assert_eq!(legacy.session_id, None);

        let motly: Account = serde_json::from_str(
            r#"{"session_id":"sid_motly_1","api_host":"https://motlysuana.org","user":{"id":7,"username":"duy","is_go_plus":false}}"#,
        )
        .unwrap();
        assert_eq!(motly.session_id.as_deref(), Some("sid_motly_1"));
        assert_eq!(motly.api_host.as_deref(), Some("https://motlysuana.org"));
        assert_eq!(motly.user.as_ref().map(|u| u.username.as_str()), Some("duy"));
    }

    #[test]
    fn ytm_ui_snapshot_never_exposes_session_cookies() {
        let sess = crate::island_ytm::YtmSession {
            cookie: "SAPISID=super_secret_sapisid_99; SID=secret_sid_99".into(),
            session_index: 0,
            page_id: Some("brand_page_1".into()),
            visitor_data: Some("Cgt_visitor".into()),
            user: crate::island_ytm::YtmUser {
                name: "Duy Channel".into(),
                avatar_url: Some("https://lh3.googleusercontent.com/avatar=w544-h544-l90-rj".into()),
            },
        };
        let ui_json = json!({
            "ytm_user": {
                "name": sess.user.name,
                "avatar_url": safe_art(sess.user.avatar_url.as_deref()),
            }
        })
        .to_string();
        assert!(ui_json.contains("Duy Channel"));
        assert!(!ui_json.contains("super_secret_sapisid_99"));
        assert!(!ui_json.contains("secret_sid_99"));
    }

    #[test]
    fn local_playlist_rename_remove_and_delete_helpers_work() {
        let mut lib = Library::default();
        lib.playlists.push(LocalPlaylist {
            id: "pl_1".into(),
            title: "Old Name".into(),
            tracks: vec![queue_track(10), queue_track(20)],
        });
        rename_local_playlist(&mut lib, "pl_1|  New Liquid Mix  ").unwrap();
        assert_eq!(lib.playlists[0].title, "New Liquid Mix");
        assert!(rename_local_playlist(&mut lib, "pl_1|   ").is_err());

        remove_local_playlist_track(&mut lib, "pl_1", 10).unwrap();
        assert_eq!(lib.playlists[0].tracks.len(), 1);
        assert_eq!(lib.playlists[0].tracks[0].id, 20);

        delete_local_playlist(&mut lib, "pl_1").unwrap();
        assert!(lib.playlists.is_empty());
        assert!(delete_local_playlist(&mut lib, "pl_1").is_err());
    }
}

#[tauri::command]
pub async fn music_open_track(window: tauri::Window, url: String) -> Result<(), String> {
    allowed(&window, true)?;
    let parsed = url::Url::parse(&url).map_err(|_| "Link không hợp lệ")?;
    let host = parsed.host_str().unwrap_or("");
    if parsed.scheme() != "https" || (host != "soundcloud.com" && !is_safe_ytm_page_host(host)) {
        return Err("Chỉ mở link SoundCloud hoặc YouTube Music".into());
    }
    webbrowser::open(parsed.as_str()).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn music_set_eq(
    window: tauri::Window,
    app: tauri::AppHandle,
    enabled: bool,
    gains: Vec<f32>,
) -> Result<Value, String> {
    allowed(&window, true)?;
    if gains.len() != 10 || gains.iter().any(|n| !n.is_finite() || n.abs() > 12.0) {
        return Err("EQ cần 10 dải trong khoảng -12 đến +12 dB".into());
    }
    let m = Music::get(app)?;
    let mut bands = [0.0; 10];
    bands.copy_from_slice(&gains);
    {
        let mut d = m.data.lock().unwrap_or_else(|e| e.into_inner());
        let previous = d.library.clone();
        d.library.eq_enabled = enabled;
        d.library.eq_gains = bands;
        m.commit_library(&mut d, previous)?;
    }
    m.eq.set(enabled, &bands, true);
    m.emit();
    Ok(m.snapshot(true))
}
