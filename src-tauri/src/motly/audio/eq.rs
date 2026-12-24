//! 10-band pure-Rust RBJ biquad graphic equalizer wrapping any `rodio::Source`.
//!
//! Uses lock-free atomics (`EqParams`) so adjusting sliders in the UI takes effect
//! immediately on the audio output thread with zero mutex contention, click-free
//! gain gliding, optional auto-headroom anti-clipping, and full bypass when flat/off.

use std::f64::consts::PI;
use std::num::NonZero;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rodio::source::SeekError;
use rodio::Source;

/// Octave-spaced center frequencies in Hz.
pub const BANDS: [f32; 10] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Compact frequency labels for UI columns.
pub const BAND_LABELS: [&str; 10] = [
    "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

pub const MAX_DB: f32 = 12.0;

pub type Gains = [f32; 10];

/// Built-in equalizer presets.
pub const PRESETS: [(&str, Gains); 8] = [
    ("Flat", [0.0; 10]),
    ("Bass Boost", [6.0, 5.0, 3.5, 2.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Vocal", [-2.0, -2.0, -1.0, 0.0, 2.5, 3.5, 3.0, 2.0, 0.0, -1.0]),
    ("Electronic", [5.0, 4.0, 1.0, 0.0, -2.0, 0.0, 1.5, 2.5, 4.0, 5.0]),
    ("Rock", [4.0, 3.0, 1.5, 0.0, -1.0, -0.5, 1.5, 2.5, 3.5, 4.0]),
    ("Pop", [-1.0, 1.5, 2.5, 3.0, 2.0, 0.0, -1.0, -0.5, 1.5, 1.5]),
    ("Acoustic", [3.0, 2.5, 2.0, 1.0, 1.0, 1.0, 2.0, 3.0, 2.0, 1.5]),
    ("Late Night", [4.5, 3.5, 1.5, 0.0, 0.0, 0.0, 0.0, 1.0, 2.5, 3.5]),
];

pub fn preset_name(gains: &Gains) -> Option<&'static str> {
    PRESETS
        .iter()
        .find(|(_, g)| {
            g.iter()
                .zip(gains.iter())
                .all(|(a, b)| (a - b).abs() < 0.05)
        })
        .map(|(n, _)| *n)
}

const Q: f64 = 1.15;
const BLOCK_FRAMES: u32 = 64;
const GLIDE_ALPHA: f32 = 0.08;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Coefs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

const IDENTITY: Coefs = Coefs {
    b0: 1.0,
    b1: 0.0,
    b2: 0.0,
    a1: 0.0,
    a2: 0.0,
};

fn bands_at(rate: f64) -> usize {
    BANDS.iter().filter(|f| (**f as f64) < rate * 0.45).count()
}

/// Robert Bristow-Johnson peaking EQ biquad filter.
fn design(i: usize, db: f32, rate: f64) -> Coefs {
    if i >= bands_at(rate) || db.abs() < 0.001 {
        return IDENTITY;
    }
    let a = 10f64.powf(db as f64 / 40.0);
    let w0 = 2.0 * PI * BANDS[i] as f64 / rate;
    let (sin, cos) = w0.sin_cos();
    let alpha = sin * ((2.0 * Q).recip().asinh() * w0 / sin).sinh();
    let a0 = 1.0 + alpha / a;
    Coefs {
        b0: (1.0 + alpha * a) / a0,
        b1: -2.0 * cos / a0,
        b2: (1.0 - alpha * a) / a0,
        a1: -2.0 * cos / a0,
        a2: (1.0 - alpha / a) / a0,
    }
}

fn phi(f: f64, rate: f64) -> f64 {
    let s = (PI * f / rate).sin();
    4.0 * s * s
}

impl Coefs {
    fn power(&self, phi: f64) -> f64 {
        let half = |b0: f64, b1: f64, b2: f64| {
            (b0 + b1 + b2).powi(2)
                - phi * (b0 * b1 + b1 * b2 + 4.0 * b0 * b2)
                + phi * phi * b0 * b2
        };
        half(self.b0, self.b1, self.b2) / half(1.0, self.a1, self.a2)
    }
}

/// Evaluates the combined frequency response curve in dB at frequency `f` Hz (48 kHz reference).
pub fn response_db(gains: &Gains, f: f32) -> f32 {
    let rate = 48_000.0;
    let p = phi(f.clamp(15.0, 22_000.0) as f64, rate);
    let mut prod = 1.0f64;
    for (i, &db) in gains.iter().enumerate() {
        if db.abs() > 0.001 {
            prod *= design(i, db, rate).power(p);
        }
    }
    (10.0 * prod.max(1e-12).log10()) as f32
}

/// Computes automatic pre-attenuation (dB <= 0) so boosted bands stay below 0 dBFS.
fn headroom_db(gains: &Gains, rate: f64) -> f32 {
    let coefs: [Coefs; 10] = std::array::from_fn(|i| design(i, gains[i], rate));
    let mut peak = 0.0f64;
    for k in 0..=80 {
        let f = 20.0 * (rate * 0.45 / 20.0).powf(k as f64 / 80.0);
        let p = phi(f, rate);
        let prod: f64 = coefs.iter().map(|c| c.power(p)).product();
        let db = 10.0 * prod.max(1e-12).log10();
        if db > peak {
            peak = db;
        }
    }
    if peak > 0.05 {
        -(peak as f32 + 0.25)
    } else {
        0.0
    }
}

/// Lock-free atomic EQ parameters shared between UI and audio decoding threads.
pub struct EqParams {
    enabled: AtomicBool,
    no_clip: AtomicBool,
    gains: [AtomicU32; 10],
    version: AtomicU32,
    peak_bits: AtomicU32,
}

impl Default for EqParams {
    fn default() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            no_clip: AtomicBool::new(true),
            gains: std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits())),
            version: AtomicU32::new(0),
            peak_bits: AtomicU32::new(0.0f32.to_bits()),
        }
    }
}

impl EqParams {
    pub fn store_peak(&self, peak: f32) {
        let clamped = if peak.is_finite() {
            peak.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.peak_bits.store(clamped.to_bits(), Ordering::Relaxed);
    }

    pub fn peak(&self) -> f32 {
        let val = f32::from_bits(self.peak_bits.load(Ordering::Relaxed));
        if val.is_finite() {
            val.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn reset_peak(&self) {
        self.peak_bits
            .store(0.0f32.to_bits(), Ordering::Relaxed);
    }

    pub fn set(&self, enabled: bool, gains: &Gains, no_clip: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
        self.no_clip.store(no_clip, Ordering::Relaxed);
        for (slot, &g) in self.gains.iter().zip(gains.iter()) {
            let clean = if g.is_finite() {
                g.clamp(-MAX_DB, MAX_DB)
            } else {
                0.0
            };
            slot.store(clean.to_bits(), Ordering::Relaxed);
        }
        self.version.fetch_add(1, Ordering::Release);
    }

    pub fn is_active(&self) -> bool {
        if !self.enabled.load(Ordering::Relaxed) {
            return false;
        }
        self.gains
            .iter()
            .any(|g| f32::from_bits(g.load(Ordering::Relaxed)).abs() > 0.05)
    }

    fn read_snapshot(&self) -> (u32, Gains, bool) {
        let ver = self.version.load(Ordering::Acquire);
        let on = self.enabled.load(Ordering::Relaxed);
        let no_clip = self.no_clip.load(Ordering::Relaxed);
        let gains = if on {
            std::array::from_fn(|i| f32::from_bits(self.gains[i].load(Ordering::Relaxed)))
        } else {
            [0.0; 10]
        };
        (ver, gains, no_clip)
    }
}

struct EqFilter {
    params: Arc<EqParams>,
    rate: f64,
    seen_ver: u32,
    target_gains: Gains,
    cur_gains: Gains,
    target_pre: f32,
    cur_pre: f32,
    pre_linear: f64,
    coefs: [Coefs; 10],
    state: Vec<[[f64; 2]; 10]>,
    frame: u32,
    active: bool,
    peak_acc: f32,
    peak_count: u32,
    pub_peak: f32,
}

impl EqFilter {
    fn new(params: Arc<EqParams>, rate: u32, channels: u16) -> Self {
        let rate_f = rate.max(8_000) as f64;
        let (ver, gains, no_clip) = params.read_snapshot();
        let pre = if no_clip {
            headroom_db(&gains, rate_f)
        } else {
            0.0
        };
        let coefs = std::array::from_fn(|i| design(i, gains[i], rate_f));
        let active = gains.iter().any(|g| g.abs() > 0.001) || pre.abs() > 0.001;
        Self {
            params,
            rate: rate_f,
            seen_ver: ver,
            target_gains: gains,
            cur_gains: gains,
            target_pre: pre,
            cur_pre: pre,
            pre_linear: 10f64.powf(pre as f64 / 20.0),
            coefs,
            state: vec![[[0.0; 2]; 10]; channels.max(1) as usize],
            frame: 0,
            active,
            peak_acc: 0.0,
            peak_count: 0,
            pub_peak: 0.0,
        }
    }

    fn update_block(&mut self) {
        let ver = self.params.version.load(Ordering::Acquire);
        if ver != self.seen_ver {
            let (new_ver, gains, no_clip) = self.params.read_snapshot();
            self.seen_ver = new_ver;
            self.target_gains = gains;
            self.target_pre = if no_clip {
                headroom_db(&gains, self.rate)
            } else {
                0.0
            };
            self.active = true;
        }

        if !self.active {
            return;
        }

        let mut moving = false;
        for i in 0..10 {
            let diff = self.target_gains[i] - self.cur_gains[i];
            if diff.abs() > 0.01 {
                self.cur_gains[i] += diff * GLIDE_ALPHA;
                self.coefs[i] = design(i, self.cur_gains[i], self.rate);
                moving = true;
            } else if self.cur_gains[i] != self.target_gains[i] {
                self.cur_gains[i] = self.target_gains[i];
                self.coefs[i] = design(i, self.cur_gains[i], self.rate);
            }
        }

        let pre_diff = self.target_pre - self.cur_pre;
        if pre_diff.abs() > 0.01 {
            self.cur_pre += pre_diff * GLIDE_ALPHA;
            self.pre_linear = 10f64.powf(self.cur_pre as f64 / 20.0);
            moving = true;
        } else if self.cur_pre != self.target_pre {
            self.cur_pre = self.target_pre;
            self.pre_linear = 10f64.powf(self.cur_pre as f64 / 20.0);
        }

        // Flush denormals and check if flat filters have rung out so we can bypass completely.
        let mut ringing = false;
        for d in self.state.iter_mut().flatten().flatten() {
            if d.abs() < 1e-20 {
                *d = 0.0;
            }
            if d.abs() > 1e-9 {
                ringing = true;
            }
        }

        if !moving
            && !ringing
            && self.cur_pre == 0.0
            && self.cur_gains.iter().all(|g| *g == 0.0)
        {
            self.active = false;
            self.pre_linear = 1.0;
            self.state.fill([[0.0; 2]; 10]);
        }
    }

    #[inline]
    fn push_peak(&mut self, sample: f32) {
        let mag = sample.abs().min(1.0);
        if mag > self.peak_acc {
            self.peak_acc = mag;
        }
        self.peak_count = self.peak_count.wrapping_add(1);
        if self.peak_count >= 1024 {
            self.pub_peak = if self.peak_acc >= self.pub_peak {
                self.peak_acc
            } else {
                (self.pub_peak * 0.72).max(self.peak_acc)
            };
            self.params.store_peak(self.pub_peak);
            self.peak_acc = 0.0;
            self.peak_count = 0;
        }
    }

    #[inline]
    fn process(&mut self, sample: f32, channel: usize) -> f32 {
        if !sample.is_finite() {
            if let Some(state) = self.state.get_mut(channel) {
                *state = [[0.0; 2]; 10];
            }
            self.push_peak(0.0);
            return 0.0;
        }
        if channel == 0 {
            if self.frame.is_multiple_of(BLOCK_FRAMES) {
                self.update_block();
            }
            self.frame = self.frame.wrapping_add(1);
        }
        if !self.active {
            self.push_peak(sample);
            return sample;
        }
        let Some(state) = self.state.get_mut(channel) else {
            self.push_peak(sample);
            return sample;
        };
        let mut x = sample as f64 * self.pre_linear;
        for ((c, d), &g) in self.coefs.iter().zip(state.iter_mut()).zip(&self.cur_gains) {
            if g == 0.0 && d[0] == 0.0 && d[1] == 0.0 {
                continue;
            }
            let y = c.b0 * x + d[0];
            d[0] = c.b1 * x - c.a1 * y + d[1];
            d[1] = c.b2 * x - c.a2 * y;
            x = y;
        }
        let y = x as f32;
        if !y.is_finite() {
            *state = [[0.0; 2]; 10];
            self.push_peak(0.0);
            return 0.0;
        }
        self.push_peak(y);
        y
    }

    fn reset_state(&mut self) {
        self.state.fill([[0.0; 2]; 10]);
        self.peak_acc = 0.0;
        self.peak_count = 0;
        self.pub_peak = 0.0;
        self.params.reset_peak();
    }
}

/// `rodio::Source` wrapper applying the lock-free 10-band graphic equalizer per channel.
pub struct EqSource<S: Source> {
    inner: S,
    eq: EqFilter,
    channels: usize,
    ch_idx: usize,
}

impl<S: Source> EqSource<S> {
    pub fn new(inner: S, params: Arc<EqParams>) -> Self {
        let channels = inner.channels().get();
        let rate = inner.sample_rate().get();
        let eq = EqFilter::new(params, rate, channels);
        Self {
            inner,
            eq,
            channels: channels.max(1) as usize,
            ch_idx: 0,
        }
    }
}

impl<S: Source> Iterator for EqSource<S> {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        let s = self.inner.next()?;
        let ch = self.ch_idx;
        self.ch_idx += 1;
        if self.ch_idx >= self.channels {
            self.ch_idx = 0;
        }
        Some(self.eq.process(s, ch))
    }
}

impl<S: Source> Source for EqSource<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }

    fn channels(&self) -> NonZero<u16> {
        self.inner.channels()
    }

    fn sample_rate(&self) -> NonZero<u32> {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let res = self.inner.try_seek(pos);
        if res.is_ok() {
            self.ch_idx = 0;
            self.eq.reset_state();
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine_gain_db(eq: &mut EqFilter, freq_hz: f64, rate: f64) -> f64 {
        let n = rate as usize;
        let mut peak = 0.0f64;
        for k in 0..n {
            let s = (2.0 * PI * freq_hz * k as f64 / rate).sin() as f32 * 0.25;
            let y = eq.process(s, 0) as f64;
            if k > n / 2 {
                peak = peak.max(y.abs());
            }
        }
        20.0 * (peak / 0.25).log10()
    }

    #[test]
    fn flat_or_disabled_bypasses_bit_exact() {
        let params = Arc::new(EqParams::default());
        let mut eq = EqFilter::new(params.clone(), 48_000, 2);
        assert!(!eq.active);
        assert_eq!(eq.process(0.375, 0), 0.375);
        assert_eq!(eq.process(-0.125, 1), -0.125);
    }

    #[test]
    fn peaking_band_boosts_center_frequency_and_leaves_distant_band_flat() {
        let params = Arc::new(EqParams::default());
        let mut gains = [0.0; 10];
        gains[5] = 6.0; // 1 kHz
        params.set(true, &gains, false);
        let mut eq = EqFilter::new(params, 48_000, 1);

        let at_1k = sine_gain_db(&mut eq, 1000.0, 48_000.0);
        let at_62 = sine_gain_db(&mut eq, 62.5, 48_000.0);
        assert!((at_1k - 6.0).abs() < 0.35, "expected ~+6 dB at 1kHz, got {at_1k}");
        assert!(at_62.abs() < 0.35, "expected ~0 dB at 62.5Hz, got {at_62}");
    }

    #[test]
    fn auto_headroom_prevents_clipping_on_bass_boost() {
        let params = Arc::new(EqParams::default());
        params.set(true, &PRESETS[1].1, true);
        let mut eq = EqFilter::new(params, 48_000, 1);
        let mut peak = 0.0f32;
        for k in 0..48_000 {
            let s = (2.0 * PI * 31.25 * k as f64 / 48_000.0).sin() as f32;
            let y = eq.process(s, 0).abs();
            if k > 8_000 {
                peak = peak.max(y);
            }
        }
        assert!(peak <= 1.0, "auto-headroom must prevent clipping, peak={peak}");
    }

    #[test]
    fn nan_sample_resets_filter_state_cleanly() {
        let params = Arc::new(EqParams::default());
        params.set(true, &PRESETS[1].1, true);
        let mut eq = EqFilter::new(params, 48_000, 2);
        assert_eq!(eq.process(f32::NAN, 0), 0.0);
        assert!((0..512).all(|k| eq.process((k as f32 * 0.05).sin(), 0).is_finite()));

        // Disabled EQ must also sanitize NaN/Inf before samples reach rodio MixerSource.
        let flat_params = Arc::new(EqParams::default());
        let mut bypassed = EqFilter::new(flat_params, 48_000, 2);
        assert_eq!(bypassed.process(f32::NAN, 0), 0.0);
        assert_eq!(bypassed.process(f32::INFINITY, 1), 0.0);
    }

    #[test]
    fn peak_meter_tracks_sine_resets_on_silence_and_measures_overhead() {
        let params = Arc::new(EqParams::default());
        let mut eq = EqFilter::new(params.clone(), 48_000, 2);
        assert_eq!(params.peak(), 0.0);
        for k in 0..2048 {
            let s = (2.0 * PI * 440.0 * k as f64 / 48_000.0).sin() as f32 * 0.6;
            let _ = eq.process(s, k % 2);
        }
        let active_peak = params.peak();
        assert!(active_peak > 0.4 && active_peak <= 0.65, "unexpected peak: {active_peak}");

        for k in 0..16_384 {
            let _ = eq.process(0.0, k % 2);
        }
        assert!(params.peak() < 0.08, "expected decayed silence peak, got {}", params.peak());
        eq.reset_state();
        assert_eq!(params.peak(), 0.0);

        // Benchmark 1.000s of 48kHz stereo audio (96,000 samples) using black_box to block DCE.
        const SAMPLES_1S_STEREO: usize = 96_000;
        let buf: Vec<f32> = (0..SAMPLES_1S_STEREO)
            .map(|k| {
                let t = (k / 2) as f64 / 48_000.0;
                ((2.0 * PI * 220.0 * t).sin() * 0.35 + (2.0 * PI * 1000.0 * t).sin() * 0.25) as f32
            })
            .collect();

        let mut sink_base = 0.0f32;
        for _ in 0..5 {
            for (idx, &s) in std::hint::black_box(&buf).iter().enumerate() {
                if (idx & 1) == 0 {
                    sink_base += std::hint::black_box(s);
                }
            }
        }
        let mut base_ns = Vec::with_capacity(40);
        for _ in 0..40 {
            let t0 = std::time::Instant::now();
            let mut sum = 0.0f32;
            for (idx, &s) in std::hint::black_box(&buf).iter().enumerate() {
                sum += std::hint::black_box(s) * if (idx & 1) == 0 { 1.0 } else { 0.5 };
            }
            sink_base += std::hint::black_box(sum);
            base_ns.push(t0.elapsed().as_nanos());
        }
        base_ns.sort_unstable();

        let mut bypass_ns = Vec::with_capacity(40);
        let mut sink_bypass = 0.0f32;
        for _ in 0..5 {
            let mut sum = 0.0f32;
            for (idx, &s) in std::hint::black_box(&buf).iter().enumerate() {
                sum += eq.process(std::hint::black_box(s), idx & 1);
            }
            sink_bypass += std::hint::black_box(sum);
        }
        for _ in 0..40 {
            let t0 = std::time::Instant::now();
            let mut sum = 0.0f32;
            for (idx, &s) in std::hint::black_box(&buf).iter().enumerate() {
                sum += eq.process(std::hint::black_box(s), idx & 1);
            }
            sink_bypass += std::hint::black_box(sum);
            bypass_ns.push(t0.elapsed().as_nanos());
        }
        bypass_ns.sort_unstable();

        let eq_params = Arc::new(EqParams::default());
        eq_params.set(true, &PRESETS[1].1, true);
        let mut active_eq = EqFilter::new(eq_params.clone(), 48_000, 2);
        let mut active_ns = Vec::with_capacity(40);
        let mut sink_active = 0.0f32;
        for _ in 0..5 {
            let mut sum = 0.0f32;
            for (idx, &s) in std::hint::black_box(&buf).iter().enumerate() {
                sum += active_eq.process(std::hint::black_box(s), idx & 1);
            }
            sink_active += std::hint::black_box(sum);
        }
        for _ in 0..40 {
            let t0 = std::time::Instant::now();
            let mut sum = 0.0f32;
            for (idx, &s) in std::hint::black_box(&buf).iter().enumerate() {
                sum += active_eq.process(std::hint::black_box(s), idx & 1);
            }
            sink_active += std::hint::black_box(sum);
            active_ns.push(t0.elapsed().as_nanos());
        }
        active_ns.sort_unstable();

        assert!(sink_base.is_finite() && sink_bypass.is_finite() && sink_active.is_finite());
        let b_med = base_ns[20] as f64 / 1000.0;
        let bp_med = bypass_ns[20] as f64 / 1000.0;
        let bp_p95 = bypass_ns[38] as f64 / 1000.0;
        let ac_med = active_ns[20] as f64 / 1000.0;
        let ac_p95 = active_ns[38] as f64 / 1000.0;
        let delta = (bp_med - b_med).max(0.0);
        println!(
            "MEASURED_1S_48KHZ_STEREO baseline_med_us={:.1} bypass_plus_peak_med_us={:.1} (p95={:.1}, delta_us={:.1}, budget_pct={:.4}%) active_eq_plus_peak_med_us={:.1} (p95={:.1}, budget_pct={:.4}%) peak={:.3}",
            b_med,
            bp_med,
            bp_p95,
            delta,
            (delta / 1_000_000.0) * 100.0,
            ac_med,
            ac_p95,
            (ac_med / 1_000_000.0) * 100.0,
            params.peak()
        );
    }
}
