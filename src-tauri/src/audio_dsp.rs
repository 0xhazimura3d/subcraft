//! Pure-Rust audio enhancement DSP chain used before Whisper transcription
//! and for standalone enhanced-audio export.
//!
//! Pipeline (per channel): RBJ high-pass filter → optional adaptive 7-band EQ
//! → spectral-gate denoise (`rustfft`, Hann 75% overlap-add) → stereo-linked
//! feed-forward compressor, then ITU-R BS.1770-4 gated integrated-LUFS
//! normalization + -1 dBFS peak limiter across all channels.

use rustfft::num_complex::Complex;
use rustfft::FftPlanner;
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
use std::time::Instant;

/// Tonal target preset for adaptive podcast EQ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EnhanceStyle {
    Warm,
    #[default]
    Balanced,
    Crisp,
}

/// Tunable parameters for the enhancement chain.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EnhanceParams {
    /// RBJ high-pass cutoff in Hz (60–120 typical for speech).
    pub hpf_hz: f32,
    /// Spectral-gate denoise strength, 0.0 (off) ..= 1.0 (aggressive).
    pub denoise_strength: f32,
    /// Loudness normalization target in LUFS (YouTube-style speech: -16).
    pub target_lufs: f32,
    /// Enable the feed-forward compressor stage before normalization.
    pub compressor: bool,
    /// Enable adaptive 7-band spectral analysis + parametric EQ (HPF/mud/presence/air).
    pub adaptive_eq: bool,
    /// Tonal target used when `adaptive_eq` is enabled.
    pub style: EnhanceStyle,
}

impl Default for EnhanceParams {
    fn default() -> Self {
        Self {
            hpf_hz: 80.0,
            denoise_strength: 0.55,
            target_lufs: -16.0,
            compressor: true,
            adaptive_eq: false,
            style: EnhanceStyle::Balanced,
        }
    }
}

/// RMS energy (dBFS) across 7 spoken-word frequency bands.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BandLevels {
    pub sub_db: f64,
    pub low_db: f64,
    pub mud_db: f64,
    pub mid_db: f64,
    pub upper_mid_db: f64,
    pub presence_db: f64,
    pub air_db: f64,
}

/// Adaptive EQ filter gains computed from `BandLevels`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdaptiveEqPlan {
    pub style: EnhanceStyle,
    pub hpf_hz: f32,
    pub low_cut_db: f32,
    pub mud_cut_db: f32,
    pub upper_mid_boost_db: f32,
    pub presence_boost_db: f32,
    pub air_boost_db: f32,
}

/// Measurements produced by one `enhance_in_place` run (dB values floored at
/// -120 so the report is always JSON-serializable).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnhanceReport {
    pub input_lufs: f64,
    pub output_lufs: f64,
    pub peak_db: f64,
    pub elapsed_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adaptive_eq_plan: Option<AdaptiveEqPlan>,
}

fn sanitize_db(v: f64) -> f64 {
    if v.is_finite() {
        v.max(-120.0)
    } else {
        -120.0
    }
}

// -----------------------------------------------------------------------------
// Biquad filter (Direct Form I in f64) + RBJ / BS.1770 coefficients
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl Biquad {
    fn new(b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> Self {
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let x64 = x as f64;
        let y = self.b0 * x64 + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x64;
        self.y2 = self.y1;
        self.y1 = y;
        y as f32
    }

    /// RBJ cookbook high-pass (Q = 1/√2 → maximally flat).
    fn highpass(fs: f32, f0: f32, q: f32) -> Self {
        let w0 = 2.0 * std::f64::consts::PI * (f0 as f64) / (fs as f64);
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / (2.0 * q as f64);
        let b0 = (1.0 + cos_w0) / 2.0;
        let b1 = -(1.0 + cos_w0);
        let b2 = b0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        Self::new(b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0)
    }

    /// RBJ cookbook peaking EQ filter.
    fn peaking_eq(fs: f32, f0: f32, q: f32, gain_db: f32) -> Self {
        let a = 10f64.powf(gain_db as f64 / 40.0);
        let w0 = 2.0 * std::f64::consts::PI * (f0 as f64) / (fs as f64);
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / (2.0 * q as f64);
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        Self::new(b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0)
    }

    /// RBJ cookbook high-shelf filter.
    fn high_shelf(fs: f32, f0: f32, q: f32, gain_db: f32) -> Self {
        let a = 10f64.powf(gain_db as f64 / 40.0);
        let w0 = 2.0 * std::f64::consts::PI * (f0 as f64) / (fs as f64);
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / (2.0 * q as f64);
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self::new(b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0)
    }

    /// ITU-R BS.1770-4 stage 1: +4 dB high shelf at ~1681 Hz.
    fn k_weight_shelf(fs: f32) -> Self {
        const F0: f64 = 1681.974450955533;
        const G_DB: f64 = 3.999843853973347;
        const Q: f64 = 0.7071752369554196;
        let k = (std::f64::consts::PI * F0 / fs as f64).tan();
        let vh = 10f64.powf(G_DB / 20.0);
        let vb = vh.powf(0.4996667741545416);
        let a0 = 1.0 + k / Q + k * k;
        let b0 = (vh + vb * k / Q + k * k) / a0;
        let b1 = 2.0 * (k * k - vh) / a0;
        let b2 = (vh - vb * k / Q + k * k) / a0;
        let a1 = 2.0 * (k * k - 1.0) / a0;
        let a2 = (1.0 - k / Q + k * k) / a0;
        Self::new(b0, b1, b2, a1, a2)
    }

    /// ITU-R BS.1770-4 stage 2: RLB high-pass at ~38 Hz.
    fn k_weight_highpass(fs: f32) -> Self {
        const F0: f64 = 38.13547087602444;
        const Q: f64 = 0.5003270373238773;
        let k = (std::f64::consts::PI * F0 / fs as f64).tan();
        let a0 = 1.0 + k / Q + k * k;
        let b0 = 1.0;
        let b1 = -2.0;
        let b2 = 1.0;
        let a1 = 2.0 * (k * k - 1.0) / a0;
        let a2 = (1.0 - k / Q + k * k) / a0;
        // b-coefficients still need normalization; a1/a2 already include it.
        Self::new(b0 / a0, b1 / a0, b2 / a0, a1, a2)
    }
}

fn filter_in_place(samples: &mut [f32], mut biquad: Biquad) {
    for s in samples.iter_mut() {
        *s = biquad.process(*s);
    }
}

// -----------------------------------------------------------------------------
// Spectral-gate denoise
// -----------------------------------------------------------------------------

const DENOISE_FRAME: usize = 2048;
const DENOISE_HOP: usize = 512;

/// Stationary-noise spectral gate: build a noise magnitude profile from the
/// quietest frames of the signal, then subtract it bin-wise with fast-attack /
/// slow-release scale smoothing and zero-padded Hann 75% overlap-add
/// reconstruction (constant window-power sum across the entire signal).
fn spectral_gate(samples: &[f32], strength: f32) -> Vec<f32> {
    let n = samples.len();
    if n < DENOISE_FRAME || !strength.is_finite() || strength <= 0.0 {
        return samples.to_vec();
    }

    let frame = DENOISE_FRAME;
    let hop = DENOISE_HOP;

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(frame);
    let ifft = planner.plan_fft_inverse(frame);

    let hann: Vec<f32> = (0..frame)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / frame as f32).cos())
        .collect();

    // Estimate noise profile strictly from interior frames (before zero-padding)
    // so edge padding is never mistaken for the noise floor.
    let profile_starts: Vec<usize> = (0..=n - frame).step_by(hop).collect();
    if profile_starts.is_empty() {
        return samples.to_vec();
    }

    let rms: Vec<f32> = profile_starts
        .iter()
        .map(|&s| {
            let seg = &samples[s..s + frame];
            let sum_sq: f32 = seg
                .iter()
                .map(|&x| if x.is_finite() { x * x } else { 0.0 })
                .sum();
            (sum_sq / frame as f32).sqrt()
        })
        .collect();
    let mut order: Vec<usize> = (0..rms.len()).collect();
    order.sort_by(|a, b| rms[*a].total_cmp(&rms[*b]));
    // Only frames within 2.5× of the quietest frame enter the noise profile —
    // this keeps soft speech frames out of the profile when pauses exist.
    let quietest = rms[order[0]];
    let thresh = quietest * 2.5 + 1e-6;
    let quiet: Vec<usize> = order.into_iter().filter(|&i| rms[i] <= thresh).collect();
    if quiet.is_empty() {
        return samples.to_vec();
    }

    // Activity guard: when the quietest frames are nearly as loud as the
    // average frame (stationary input with no pauses), back off moderately
    // so continuous tonal audio is not overly mangled while stationary noise
    // still sees strong attenuation.
    let overall_rms = rms.iter().sum::<f32>() / rms.len().max(1) as f32;
    let quiet_rms = quiet.iter().map(|&i| rms[i]).sum::<f32>() / quiet.len() as f32;
    let activity = if overall_rms > 1e-9 {
        quiet_rms / overall_rms
    } else {
        0.0
    };
    let strength = if activity > 0.6 {
        strength * 0.75
    } else {
        strength
    };

    let mut noise_mag = vec![0f32; frame / 2 + 1];
    let mut buf = vec![Complex::new(0f32, 0f32); frame];
    for &fi in &quiet {
        let s = profile_starts[fi];
        for i in 0..frame {
            let x = samples[s + i];
            buf[i] = Complex::new(if x.is_finite() { x } else { 0.0 } * hann[i], 0.0);
        }
        fft.process(&mut buf);
        for (k, m) in noise_mag.iter_mut().enumerate() {
            *m += buf[k].norm();
        }
    }
    for m in noise_mag.iter_mut() {
        *m /= quiet.len() as f32;
    }

    // If the "noise" profile is essentially digital silence, nothing to remove.
    let profile_energy: f64 = noise_mag.iter().map(|&m| m as f64).sum();
    if !profile_energy.is_finite() || profile_energy < 1e-6 {
        return samples.to_vec();
    }

    // Zero-pad both ends by `frame` so every sample in `pad..pad + n` receives
    // complete 4× Hann² overlap (wsum == 1.5), eliminating STFT edge spikes.
    let pad = frame;
    let padded_len = n + 2 * pad;
    let mut padded = vec![0f32; padded_len];
    for (dst, &src) in padded[pad..pad + n].iter_mut().zip(samples.iter()) {
        *dst = if src.is_finite() { src } else { 0.0 };
    }

    let mut out = vec![0f32; padded_len];
    let mut wsum = vec![0f32; padded_len];
    let mut prev_scale = vec![1f32; frame / 2 + 1];

    let mut s = 0usize;
    while s + frame <= padded_len {
        for i in 0..frame {
            buf[i] = Complex::new(padded[s + i] * hann[i], 0.0);
        }
        fft.process(&mut buf);

        for k in 0..=frame / 2 {
            let mag = buf[k].norm();
            if mag <= 1e-12 {
                continue;
            }
            let sub = strength * noise_mag[k] * 1.2;
            let instant = if mag > sub { (mag - sub) / mag } else { 0.0 };
            // Fast attack (cut immediately), slow release (avoid noise pumping).
            if instant < prev_scale[k] {
                prev_scale[k] = instant;
            } else {
                prev_scale[k] += 0.25 * (instant - prev_scale[k]);
            }
            buf[k] *= prev_scale[k];
            if k > 0 && k < frame / 2 {
                buf[frame - k] = buf[k].conj();
            }
        }

        ifft.process(&mut buf);
        for i in 0..frame {
            out[s + i] += buf[i].re * hann[i];
            wsum[s + i] += hann[i] * hann[i];
        }
        s += hop;
    }

    // rustfft's inverse FFT is unnormalized (scales by N); the accumulated
    // Hann² window sum (1.5 everywhere in pad..pad + n) completes WOLA.
    let n_f = frame as f32;
    let mut result = vec![0f32; n];
    for (i, dst) in result.iter_mut().enumerate() {
        let p = pad + i;
        if wsum[p] > 1e-3 {
            *dst = out[p] / (wsum[p] * n_f);
        } else {
            *dst = padded[p];
        }
    }
    result
}

// -----------------------------------------------------------------------------
// Feed-forward compressor (stereo-linked) & peak limiter
// -----------------------------------------------------------------------------

fn compress_channels_in_place(channels: &mut [Vec<f32>], fs: u32) {
    const THR_DB: f32 = -22.0;
    const RATIO: f32 = 2.5;
    const ATTACK_SECS: f32 = 0.010;
    const RELEASE_SECS: f32 = 0.180;
    let Some(frames) = channels.first().map(|c| c.len()) else {
        return;
    };
    let fs = fs.max(1) as f32;
    let a_att = (-1.0 / (ATTACK_SECS * fs)).exp();
    let a_rel = (-1.0 / (RELEASE_SECS * fs)).exp();

    let mut env = 0f32;
    for f in 0..frames {
        let abs = channels
            .iter()
            .fold(0f32, |m, c| m.max(c[f].abs()));
        env = if abs > env {
            a_att * env + (1.0 - a_att) * abs
        } else {
            a_rel * env + (1.0 - a_rel) * abs
        };
        let env_db = 20.0 * env.max(1e-9).log10();
        let gain = if env_db > THR_DB {
            let gain_db = (THR_DB - env_db) * (1.0 - 1.0 / RATIO);
            10f32.powf(gain_db / 20.0)
        } else {
            1.0
        };
        for c in channels.iter_mut() {
            c[f] *= gain;
        }
    }
}

#[cfg(test)]
fn compress_in_place(samples: &mut [f32], fs: u32) {
    let mut chans = vec![samples.to_vec()];
    compress_channels_in_place(&mut chans, fs);
    samples.copy_from_slice(&chans[0]);
}

/// Instantaneous-attack, smooth-release peak limiter across interleaved
/// channels so transient spikes never force the entire recording down.
fn limit_peaks_in_place(interleaved: &mut [f32], sample_rate: u32, channels: u16, ceiling: f32) {
    const RELEASE_SECS: f32 = 0.060;
    let ch = channels.max(1) as usize;
    let frames = interleaved.len() / ch;
    let fs = sample_rate.max(1) as f32;
    let a_rel = (-1.0 / (RELEASE_SECS * fs)).exp();

    let mut gain = 1.0f32;
    for f in 0..frames {
        let base = f * ch;
        let frame_peak = interleaved[base..base + ch]
            .iter()
            .fold(0f32, |m, &s| m.max(s.abs()));
        let target_gain = if frame_peak > ceiling {
            ceiling / frame_peak
        } else {
            1.0
        };
        if target_gain < gain {
            gain = target_gain;
        } else {
            gain = a_rel * gain + (1.0 - a_rel) * target_gain;
        }
        for s in &mut interleaved[base..base + ch] {
            *s = (*s * gain).clamp(-ceiling, ceiling);
        }
    }
}

// -----------------------------------------------------------------------------
// ITU-R BS.1770-4 gated integrated loudness
// -----------------------------------------------------------------------------

fn bs1770_channel_weight(channel_idx: usize, total_channels: usize) -> f64 {
    if total_channels == 6 {
        // Standard 5.1 layout: L, R, C, LFE (excluded), Ls (+1.5 dB), Rs (+1.5 dB)
        match channel_idx {
            3 => 0.0,
            4 | 5 => 1.41,
            _ => 1.0,
        }
    } else {
        1.0
    }
}

/// Gated integrated loudness (LUFS) of interleaved audio. Returns
/// `f64::NEG_INFINITY` for silence or clips shorter than one 400 ms block;
/// callers should treat non-finite results as "too quiet to normalize".
pub fn integrated_lufs(interleaved: &[f32], sample_rate: u32, channels: u16) -> f64 {
    let ch = channels.max(1) as usize;
    let fs = sample_rate.max(1) as usize;
    let block = ((fs * 4) / 10).max(1); // 400 ms
    let step = (fs / 10).max(1); // 100 ms (75% overlap)
    if interleaved.len() < ch || (interleaved.len() / ch) < block {
        return f64::NEG_INFINITY; // shorter than one 400 ms block
    }

    // K-weight each channel independently.
    let frames = interleaved.len() / ch;
    let mut powers = Vec::with_capacity(ch);
    for c in 0..ch {
        let mut mono: Vec<f32> = (0..frames).map(|f| interleaved[f * ch + c]).collect();
        filter_in_place(&mut mono, Biquad::k_weight_shelf(sample_rate as f32));
        filter_in_place(&mut mono, Biquad::k_weight_highpass(sample_rate as f32));
        powers.push(mono);
    }

    let mut block_powers: Vec<f64> = Vec::new();
    let mut start = 0usize;
    while start + block <= frames {
        let mut mean_power = 0f64;
        for (c, p) in powers.iter().enumerate() {
            let weight = bs1770_channel_weight(c, ch);
            if weight == 0.0 {
                continue;
            }
            let seg = &p[start..start + block];
            let ms = seg.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>() / block as f64;
            mean_power += weight * ms;
        }
        if mean_power > 0.0 {
            block_powers.push(mean_power);
        }
        start += step;
    }
    if block_powers.is_empty() {
        return f64::NEG_INFINITY;
    }

    // Absolute gate at -70 LUFS: -0.691 + 10*log10(P) > -70.0
    let abs_threshold = 10f64.powf((-70.0 + 0.691) / 10.0);
    let abs: Vec<f64> = block_powers
        .into_iter()
        .filter(|&p| p > abs_threshold)
        .collect();
    if abs.is_empty() {
        return f64::NEG_INFINITY;
    }

    // Relative gate: threshold = (ungated mean loudness of abs-gated blocks) - 10 LU.
    let mean_power_abs = abs.iter().sum::<f64>() / abs.len() as f64;
    let rel_threshold = mean_power_abs * 0.1; // -10 dB in linear power
    let gated: Vec<f64> = abs.into_iter().filter(|&p| p > rel_threshold).collect();
    if gated.is_empty() {
        return f64::NEG_INFINITY;
    }

    let mean_power = gated.iter().sum::<f64>() / gated.len() as f64;
    -0.691 + 10.0 * mean_power.log10()
}

// -----------------------------------------------------------------------------
// Adaptive 7-band spectral analysis & parametric EQ
// -----------------------------------------------------------------------------

const ANALYSIS_FRAME: usize = 2048;

/// Measure average RMS energy (dBFS) in 7 spoken-word frequency bands using a
/// single FFT pass over Hann-windowed frames.
pub fn measure_band_rms_db(interleaved: &[f32], sample_rate: u32, channels: u16) -> BandLevels {
    let ch = channels.max(1) as usize;
    let frames = interleaved.len() / ch;
    let fs = sample_rate.max(1) as f64;
    let fft_len = ANALYSIS_FRAME;

    if frames < fft_len {
        return BandLevels {
            sub_db: -120.0,
            low_db: -120.0,
            mud_db: -120.0,
            mid_db: -120.0,
            upper_mid_db: -120.0,
            presence_db: -120.0,
            air_db: -120.0,
        };
    }

    // Downmix to mono for spectral balance estimation.
    let mono: Vec<f32> = (0..frames)
        .map(|f| {
            let mut sum = 0f32;
            for c in 0..ch {
                sum += interleaved[f * ch + c];
            }
            sum / ch as f32
        })
        .collect();

    let hann: Vec<f32> = (0..fft_len)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / fft_len as f32).cos())
        .collect();
    let window_power: f64 = hann.iter().map(|&w| (w as f64) * (w as f64)).sum();

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(fft_len);
    let mut buf = vec![Complex::new(0f32, 0f32); fft_len];

    // Accumulate Parseval-normalized power across 7 bands.
    let mut band_power = [0f64; 7];
    let hop = fft_len; // non-overlapping frames are fast and accurate for global averages
    let mut count = 0usize;
    let mut start = 0usize;
    while start + fft_len <= frames {
        for i in 0..fft_len {
            buf[i] = Complex::new(mono[start + i] * hann[i], 0.0);
        }
        fft.process(&mut buf);

        for (k, bin) in buf.iter().enumerate().take(fft_len / 2).skip(1) {
            let freq = k as f64 * fs / fft_len as f64;
            let p = (bin.norm_sqr() as f64) * 2.0 / (fft_len as f64 * window_power);
            let idx = if freq < 80.0 {
                0
            } else if freq < 160.0 {
                1
            } else if freq < 400.0 {
                2
            } else if freq < 1000.0 {
                3
            } else if freq < 2500.0 {
                4
            } else if freq < 6000.0 {
                5
            } else if freq < 12000.0 {
                6
            } else {
                continue;
            };
            band_power[idx] += p;
        }
        count += 1;
        start += hop;
    }

    let to_db = |p: f64| -> f64 {
        let mean = p / count.max(1) as f64;
        sanitize_db(10.0 * mean.max(1e-24).log10())
    };

    BandLevels {
        sub_db: to_db(band_power[0]),
        low_db: to_db(band_power[1]),
        mud_db: to_db(band_power[2]),
        mid_db: to_db(band_power[3]),
        upper_mid_db: to_db(band_power[4]),
        presence_db: to_db(band_power[5]),
        air_db: to_db(band_power[6]),
    }
}

/// Compute clamped adaptive EQ filter gains from measured 7-band levels.
pub fn compute_adaptive_eq_plan(
    bands: &BandLevels,
    style: EnhanceStyle,
    base_hpf_hz: f32,
) -> AdaptiveEqPlan {
    let safe_base_hpf = if base_hpf_hz.is_finite() {
        base_hpf_hz.clamp(20.0, 500.0)
    } else {
        80.0
    };

    // Silence or clips shorter than one analysis frame report -120 dB across
    // all bands — return a flat plan instead of computing relative 0 dB deltas.
    if !bands.mud_db.is_finite() || bands.mud_db <= -100.0 {
        return AdaptiveEqPlan {
            style,
            hpf_hz: safe_base_hpf,
            low_cut_db: 0.0,
            mud_cut_db: 0.0,
            upper_mid_boost_db: 0.0,
            presence_boost_db: 0.0,
            air_boost_db: 0.0,
        };
    }

    let (mud_bias, pres_bias, air_bias, hpf_cap) = match style {
        EnhanceStyle::Warm => (0.0f32, -1.5f32, -1.0f32, 95.0f32),
        EnhanceStyle::Balanced => (0.0f32, 0.0f32, 0.0f32, 110.0f32),
        EnhanceStyle::Crisp => (-1.0f32, 2.0f32, 1.5f32, 115.0f32),
    };

    let mud = bands.mud_db;
    let sub_rel = (bands.sub_db - mud) as f32;
    let low_rel = (bands.low_db - mud) as f32;
    let mid_rel = (bands.mid_db - mud) as f32;
    let upper_mid_rel = (bands.upper_mid_db - mud) as f32;
    let pres_rel = (bands.presence_db - mud) as f32;
    let air_rel = (bands.air_db - mud) as f32;

    let hpf_hz = if sub_rel > -10.5 {
        110.0f32.min(hpf_cap).max(safe_base_hpf)
    } else if sub_rel > -14.0 {
        95.0f32.min(hpf_cap).max(safe_base_hpf)
    } else {
        safe_base_hpf
    };

    let low_cut_db = if low_rel > -2.5 {
        ((-(low_rel + 2.5) * 1.1).clamp(-3.5, 0.0) * 10.0).round() / 10.0
    } else {
        0.0
    };

    let mud_excess = -mid_rel;
    let mud_cut_db = if mud_excess > 1.2 {
        ((-(mud_excess - 1.0) * 1.3 + mud_bias).clamp(-8.0, 0.0) * 10.0).round() / 10.0
    } else {
        0.0
    };

    let upper_mid_boost_db = if upper_mid_rel < -9.5 {
        (((-upper_mid_rel - 9.0) * 0.45).clamp(0.0, 3.0) * 10.0).round() / 10.0
    } else {
        0.0
    };

    let pres_deficit = (-pres_rel - 14.0).max(0.0);
    let presence_boost_db =
        ((pres_deficit * 0.52 + pres_bias).clamp(0.0, 7.5) * 10.0).round() / 10.0;

    let air_boost_db = if air_rel > -45.0 {
        ((1.0 + air_bias).clamp(0.0, 3.0) * 10.0).round() / 10.0
    } else {
        0.0
    };

    AdaptiveEqPlan {
        style,
        hpf_hz,
        low_cut_db,
        mud_cut_db,
        upper_mid_boost_db,
        presence_boost_db,
        air_boost_db,
    }
}

/// Zero out any band gains whose filter frequency exceeds `0.9 * nyquist`
/// so the reported plan matches the filters actually applied at `fs`.
fn clamp_plan_to_nyquist(plan: &mut AdaptiveEqPlan, fs: f32) {
    let limit = fs * 0.45;
    if 120.0 >= limit {
        plan.low_cut_db = 0.0;
    }
    if 250.0 >= limit {
        plan.mud_cut_db = 0.0;
    }
    if 1600.0 >= limit {
        plan.upper_mid_boost_db = 0.0;
    }
    if 3400.0 >= limit {
        plan.presence_boost_db = 0.0;
    }
    if 7500.0 >= limit {
        plan.air_boost_db = 0.0;
    }
}

fn apply_adaptive_eq(samples: &mut [f32], fs: f32, plan: &AdaptiveEqPlan) {
    let nyquist = fs * 0.5;
    if plan.low_cut_db < -0.2 && 120.0 < nyquist * 0.9 {
        filter_in_place(samples, Biquad::peaking_eq(fs, 120.0, 1.2, plan.low_cut_db));
    }
    if plan.mud_cut_db < -0.2 && 250.0 < nyquist * 0.9 {
        filter_in_place(samples, Biquad::peaking_eq(fs, 250.0, 1.0, plan.mud_cut_db));
    }
    if plan.upper_mid_boost_db > 0.2 && 1600.0 < nyquist * 0.9 {
        filter_in_place(
            samples,
            Biquad::peaking_eq(fs, 1600.0, 1.1, plan.upper_mid_boost_db),
        );
    }
    if plan.presence_boost_db > 0.2 && 3400.0 < nyquist * 0.9 {
        filter_in_place(
            samples,
            Biquad::peaking_eq(fs, 3400.0, 0.85, plan.presence_boost_db),
        );
    }
    if plan.air_boost_db > 0.2 && 7500.0 < nyquist * 0.9 {
        filter_in_place(
            samples,
            Biquad::high_shelf(
                fs,
                7500.0,
                std::f32::consts::FRAC_1_SQRT_2,
                plan.air_boost_db,
            ),
        );
    }
}

// -----------------------------------------------------------------------------
// Full enhancement chain
// -----------------------------------------------------------------------------

/// Run the enhancement chain in place over interleaved PCM.
///
/// Order: high-pass → (optional adaptive EQ) → spectral denoise → (optional
/// pre-leveled stereo-linked compressor) → loudness normalization to
/// `params.target_lufs` → -1 dBFS smooth peak limiter.
pub fn enhance_in_place(
    interleaved: &mut [f32],
    sample_rate: u32,
    channels: u16,
    params: &EnhanceParams,
) -> Result<EnhanceReport, String> {
    if interleaved.is_empty() {
        return Err("الصوت فارغ".into());
    }
    if !(8_000..=384_000).contains(&sample_rate) {
        return Err(format!("معدل عينة غير مدعوم: {sample_rate}"));
    }
    let ch = channels.max(1) as usize;
    if !interleaved.len().is_multiple_of(ch) {
        return Err("عدد العينات غير قابل للقسمة على عدد القنوات".into());
    }

    // Sanitize any non-finite input samples so downstream filters/FFTs cannot NaN.
    for s in interleaved.iter_mut() {
        if !s.is_finite() {
            *s = 0.0;
        }
    }

    let defaults = EnhanceParams::default();
    let safe_hpf = if params.hpf_hz.is_finite() {
        params.hpf_hz.clamp(20.0, 500.0)
    } else {
        defaults.hpf_hz
    };
    let strength = if params.denoise_strength.is_finite() {
        params.denoise_strength.clamp(0.0, 1.0)
    } else {
        defaults.denoise_strength
    };
    let target_lufs = if params.target_lufs.is_finite() {
        params.target_lufs.clamp(-36.0, -6.0) as f64
    } else {
        defaults.target_lufs as f64
    };

    let t0 = Instant::now();
    let input_lufs = integrated_lufs(interleaved, sample_rate, channels);

    let adaptive_eq_plan = if params.adaptive_eq {
        let bands = measure_band_rms_db(interleaved, sample_rate, channels);
        let mut plan = compute_adaptive_eq_plan(&bands, params.style, safe_hpf);
        clamp_plan_to_nyquist(&mut plan, sample_rate as f32);
        Some(plan)
    } else {
        None
    };

    // --- Per-channel: HPF → (adaptive EQ) → denoise ---
    let frames = interleaved.len() / ch;
    let mut channels_buf: Vec<Vec<f32>> = (0..ch)
        .map(|c| (0..frames).map(|f| interleaved[f * ch + c]).collect())
        .collect();

    let hpf = adaptive_eq_plan
        .as_ref()
        .map(|p| p.hpf_hz)
        .unwrap_or(safe_hpf)
        .clamp(20.0, 500.0);
    for chan in channels_buf.iter_mut() {
        filter_in_place(
            chan,
            Biquad::highpass(sample_rate as f32, hpf, std::f32::consts::FRAC_1_SQRT_2),
        );
        if let Some(ref plan) = adaptive_eq_plan {
            apply_adaptive_eq(chan, sample_rate as f32, plan);
        }
        if strength > 0.001 && chan.len() >= DENOISE_FRAME {
            let gated = spectral_gate(chan, strength);
            chan.copy_from_slice(&gated);
        }
    }

    // --- Stereo-linked compressor (pre-leveled to target_lufs so quiet/loud
    //     recordings hit the -22 dBFS threshold consistently) ---
    if params.compressor {
        for f in 0..frames {
            for (c, chan) in channels_buf.iter().enumerate() {
                interleaved[f * ch + c] = chan[f];
            }
        }
        let pre_lufs = integrated_lufs(interleaved, sample_rate, channels);
        if pre_lufs.is_finite() && pre_lufs > -70.0 {
            let pre_gain_db = (target_lufs - pre_lufs).clamp(-24.0, 24.0);
            let pre_gain = 10f64.powf(pre_gain_db / 20.0) as f32;
            for chan in channels_buf.iter_mut() {
                for s in chan.iter_mut() {
                    *s *= pre_gain;
                }
            }
        }
        compress_channels_in_place(&mut channels_buf, sample_rate);
    }

    for f in 0..frames {
        for (c, chan) in channels_buf.iter().enumerate() {
            interleaved[f * ch + c] = chan[f];
        }
    }
    drop(channels_buf);

    // --- Loudness normalization ---
    let cur = integrated_lufs(interleaved, sample_rate, channels);
    if cur.is_finite() && cur > -70.0 {
        let gain_db = (target_lufs - cur).clamp(-30.0, 36.0);
        let gain = 10f64.powf(gain_db / 20.0);
        if gain.is_finite() && gain > 0.0 {
            for s in interleaved.iter_mut() {
                *s = (*s as f64 * gain) as f32;
            }
        }
    }

    // --- Smooth peak limiter at -1 dBFS ---
    let ceiling = 0.891_250_9f32; // -1 dBFS
    limit_peaks_in_place(interleaved, sample_rate, channels, ceiling);

    let output_lufs = integrated_lufs(interleaved, sample_rate, channels);
    let final_peak = interleaved.iter().fold(0f32, |m, s| m.max(s.abs()));
    Ok(EnhanceReport {
        input_lufs: sanitize_db(input_lufs),
        output_lufs: sanitize_db(output_lufs),
        peak_db: sanitize_db(20.0 * (final_peak as f64).max(1e-12).log10()),
        elapsed_ms: t0.elapsed().as_millis() as u64,
        adaptive_eq_plan,
    })
}

// -----------------------------------------------------------------------------
// Tests
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic LCG noise in [-1, 1) — no external rand dependency.
    fn lcg_noise(state: &mut u32) -> f32 {
        *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((*state >> 8) as f32 / (1u32 << 24) as f32) * 2.0 - 1.0
    }

    fn sine(freq: f32, amp: f32, len: usize, fs: u32) -> Vec<f32> {
        (0..len)
            .map(|i| amp * (2.0 * PI * freq * i as f32 / fs as f32).sin())
            .collect()
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|x| x * x).sum::<f32>() / samples.len().max(1) as f32).sqrt()
    }

    /// RMS ignoring the first `skip` samples (filter transient).
    fn steady_rms(samples: &[f32], skip: usize) -> f32 {
        if samples.len() <= skip + 1 {
            return 0.0;
        }
        rms(&samples[skip..])
    }

    #[test]
    fn highpass_attenuates_rumble_and_passes_speech_band() {
        let fs = 16_000u32;
        let len = fs as usize; // 1 s
        let mut low = sine(40.0, 0.5, len, fs);
        let mut mid = sine(1_000.0, 0.5, len, fs);
        let in_rms = rms(&low);

        filter_in_place(&mut low, Biquad::highpass(fs as f32, 80.0, 0.707_106_77));
        filter_in_place(&mut mid, Biquad::highpass(fs as f32, 80.0, 0.707_106_77));

        let low_out = steady_rms(&low, 4_000);
        let mid_out = steady_rms(&mid, 4_000);
        // 40 Hz is >1 octave below cutoff → at least 10 dB down.
        assert!(
            low_out < in_rms * 0.32,
            "40Hz RMS {low_out} should be <32% of input {in_rms}"
        );
        // 1 kHz speech band passes essentially untouched (sine amp 0.5 → RMS ~0.354).
        assert!(
            mid_out > 0.32 && mid_out < 0.38,
            "1kHz RMS {mid_out} should stay near 0.354"
        );
    }

    #[test]
    fn denoise_reduces_stationary_noise_floor() {
        let fs = 16_000u32;
        let len = fs as usize * 2;
        let mut state = 0xDECA_FBADu32;
        let noise: Vec<f32> = (0..len).map(|_| 0.1 * lcg_noise(&mut state)).collect();
        let in_rms = rms(&noise);

        let out = spectral_gate(&noise, 0.8);
        assert_eq!(out.len(), noise.len());
        let out_rms = steady_rms(&out, 2_048);
        assert!(
            out_rms < in_rms * 0.5,
            "noise RMS {out_rms} should be <50% of input {in_rms}"
        );
        assert!(out.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn denoise_preserves_speech_across_pauses() {
        let fs = 16_000u32;
        // 300 ms tone + 400 ms quiet noise floor + 300 ms tone (speech-like).
        let mut state = 0xABCD_0123u32;
        let mut sig = sine(1_000.0, 0.4, fs as usize * 3 / 10, fs);
        for _ in 0..fs as usize * 4 / 10 {
            sig.push(0.005 * lcg_noise(&mut state));
        }
        sig.extend(sine(1_000.0, 0.4, fs as usize * 3 / 10, fs));

        let in_tone_rms = rms(&sig[..fs as usize * 3 / 10]);
        let out = spectral_gate(&sig, 0.8);
        assert_eq!(out.len(), sig.len());
        let out_tone_rms = steady_rms(&out[..fs as usize * 3 / 10], 2_048);
        // Noise profile comes from the pause → the tone must survive intact.
        assert!(
            out_tone_rms > in_tone_rms * 0.85,
            "tone RMS {out_tone_rms} should retain >85% of input {in_tone_rms}"
        );
        assert!(out.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn sine_loudness_is_close_to_theoretical_value() {
        let fs = 48_000u32;
        let sig = sine(1_000.0, 0.5, fs as usize, fs);
        let lufs = integrated_lufs(&sig, fs, 1);
        // Theory: 1 kHz sine amp 0.5 has RMS 0.3536, K-shelf adds ~+0.65 dB →
        // RMS ~0.3812, power ~0.1453 → -0.691 + 10·log10(0.1453) ≈ -9.07 LUFS.
        assert!(
            (lufs - (-9.07)).abs() < 0.3,
            "1kHz sine loudness {lufs} LUFS should be within 0.3 LU of -9.07"
        );
    }

    #[test]
    fn silence_reports_non_finite_loudness() {
        let fs = 16_000u32;
        let silence = vec![0f32; fs as usize];
        let lufs = integrated_lufs(&silence, fs, 1);
        assert!(!lufs.is_finite());
    }

    #[test]
    fn normalization_reaches_target_loudness() {
        let fs = 16_000u32;
        let len = fs as usize * 3;
        let mut state = 0x1234_5678u32;
        // Speech-like: alternating tone bursts at different levels + noise.
        let mut sig = Vec::with_capacity(len);
        for i in 0..len {
            let t = i as f32 / fs as f32;
            let env = if (t % 1.0) < 0.5 { 0.5 } else { 0.05 };
            let burst = (2.0 * PI * 300.0 * t).sin() + 0.5 * (2.0 * PI * 900.0 * t).sin();
            sig.push(env * burst * 0.5 + 0.01 * lcg_noise(&mut state));
        }

        let params = EnhanceParams {
            denoise_strength: 0.0,
            compressor: false,
            ..EnhanceParams::default()
        };
        let mut processed = sig.clone();
        let report = enhance_in_place(&mut processed, fs, 1, &params).unwrap();

        assert_eq!(processed.len(), sig.len());
        assert!(
            (report.output_lufs - (-16.0)).abs() < 1.5,
            "output LUFS {} should be near -16",
            report.output_lufs
        );
        assert!(
            report.peak_db <= -0.9,
            "peak {} dBFS should respect the -1 dBFS ceiling",
            report.peak_db
        );
        assert!(processed.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn compressor_reduces_crest_factor_of_loud_passage() {
        let fs = 16_000u32;
        // 1 s of -6 dBFS tone followed by 1 s of -35 dBFS tone.
        let mut sig = sine(500.0, 0.5, fs as usize, fs);
        sig.extend(sine(500.0, 0.0178, fs as usize, fs));

        // Measure the quiet passage after the compressor's 180 ms release has
        // fully settled (skip the first 750 ms of the second half).
        let quiet_start = fs as usize + 12_000;
        let loud_before = steady_rms(&sig[..fs as usize], 2_000);
        let quiet_before = steady_rms(&sig[quiet_start..], 0);

        let mut compressed = sig.clone();
        compress_in_place(&mut compressed, fs);

        let loud_after = steady_rms(&compressed[..fs as usize], 2_000);
        let quiet_after = steady_rms(&compressed[quiet_start..], 0);

        let ratio_before = 20.0 * (loud_before / quiet_before).log10();
        let ratio_after = 20.0 * (loud_after / quiet_after).log10();
        assert!(
            ratio_after < ratio_before - 4.0,
            "crest factor should drop by ≥4 dB: {ratio_before} → {ratio_after}"
        );
        // Quiet passage must pass through untouched (below threshold).
        assert!(
            (quiet_after - quiet_before).abs() < quiet_before * 0.05,
            "quiet passage should not be gain-processed"
        );
    }

    #[test]
    fn enhance_handles_stereo_input_and_rejects_bad_input() {
        let fs = 16_000u32;
        let len = fs as usize;
        // Interleaved stereo: L = 440 Hz, R = 880 Hz.
        let mut stereo = Vec::with_capacity(len * 2);
        for i in 0..len {
            stereo.push(0.3 * (2.0 * PI * 440.0 * i as f32 / fs as f32).sin());
            stereo.push(0.2 * (2.0 * PI * 880.0 * i as f32 / fs as f32).sin());
        }
        let params = EnhanceParams {
            denoise_strength: 0.3,
            ..EnhanceParams::default()
        };
        let report = enhance_in_place(&mut stereo, fs, 2, &params).unwrap();
        assert_eq!(stereo.len(), len * 2);
        assert!(stereo.iter().all(|x| x.is_finite()));
        assert!(report.output_lufs.is_finite());

        let mut empty: Vec<f32> = Vec::new();
        assert!(enhance_in_place(&mut empty, fs, 1, &params).is_err());
        let mut ok = vec![0.1f32; 100];
        assert!(enhance_in_place(&mut ok, 100, 1, &params).is_err());
    }

    #[test]
    fn spectral_gate_has_no_edge_spikes() {
        let fs = 16_000u32;
        let len = fs as usize * 2;
        let mut state = 0xCAFE_BABEu32;
        let noise: Vec<f32> = (0..len).map(|_| 0.1 * lcg_noise(&mut state)).collect();
        let out = spectral_gate(&noise, 0.8);
        let max_abs = out.iter().fold(0f32, |m, &x| m.max(x.abs()));
        assert!(
            max_abs < 0.15,
            "denoised output peak {max_abs} should stay below input envelope (no edge spikes)"
        );
    }

    #[test]
    fn adaptive_eq_returns_flat_plan_for_silence() {
        let fs = 16_000u32;
        let silence = vec![0f32; fs as usize];
        let bands = measure_band_rms_db(&silence, fs, 1);
        let plan = compute_adaptive_eq_plan(&bands, EnhanceStyle::Crisp, 90.0);
        assert_eq!(plan.hpf_hz, 90.0);
        assert_eq!(plan.low_cut_db, 0.0);
        assert_eq!(plan.mud_cut_db, 0.0);
        assert_eq!(plan.presence_boost_db, 0.0);
        assert_eq!(plan.air_boost_db, 0.0);
    }

    #[test]
    fn limiter_preserves_loudness_despite_single_transient_spike() {
        let fs = 16_000u32;
        let mut sig = sine(500.0, 0.2, fs as usize * 2, fs);
        // Inject a single loud transient spike.
        sig[fs as usize] = 4.0;
        let params = EnhanceParams {
            denoise_strength: 0.0,
            compressor: false,
            target_lufs: -16.0,
            ..EnhanceParams::default()
        };
        let report = enhance_in_place(&mut sig, fs, 1, &params).unwrap();
        assert!(report.peak_db <= -0.95, "peak {} exceeded ceiling", report.peak_db);
        assert!(
            (report.output_lufs - (-16.0)).abs() < 1.0,
            "single spike should not drag track loudness away from -16 LUFS, got {}",
            report.output_lufs
        );
    }

    #[test]
    fn integrated_lufs_does_not_hang_on_tiny_sample_rate() {
        let sig = vec![0.1f32; 16];
        let lufs = integrated_lufs(&sig, 5, 1);
        assert!(lufs.is_finite() || lufs == f64::NEG_INFINITY);
    }

    #[test]
    fn default_params_are_serializable_camel_case() {
        let p = EnhanceParams::default();
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("hpfHz"));
        assert!(json.contains("denoiseStrength"));
        assert!(json.contains("targetLufs"));
        assert!(json.contains("compressor"));
        // Missing fields deserialize to defaults (older frontends).
        let parsed: EnhanceParams = serde_json::from_str("{}").unwrap();
        assert_eq!(parsed.target_lufs, -16.0);
        assert!(parsed.compressor);
        assert!(!parsed.adaptive_eq);
        assert_eq!(parsed.style, EnhanceStyle::Balanced);
    }

    #[test]
    fn adaptive_eq_plan_cuts_mud_and_boosts_presence() {
        let muddy = BandLevels {
            sub_db: -25.7,
            low_db: -16.9,
            mud_db: -15.2,
            mid_db: -19.9,
            upper_mid_db: -28.4,
            presence_db: -41.2,
            air_db: -56.4,
        };
        let plan = compute_adaptive_eq_plan(&muddy, EnhanceStyle::Balanced, 80.0);
        assert!(plan.hpf_hz >= 95.0, "expected raised HPF, got {}", plan.hpf_hz);
        assert!(plan.mud_cut_db < -3.0, "expected mud cut, got {}", plan.mud_cut_db);
        assert!(
            plan.presence_boost_db > 4.0,
            "expected presence boost, got {}",
            plan.presence_boost_db
        );
        assert!(plan.air_boost_db > 0.0, "expected air boost, got {}", plan.air_boost_db);
    }

    #[test]
    fn peaking_eq_attenuates_mud_and_boosts_presence() {
        let fs = 48_000u32;
        let len = fs as usize;
        let mut mud = sine(250.0, 0.5, len, fs);
        let mut pres = sine(3_400.0, 0.2, len, fs);
        let mud_in = steady_rms(&mud, 4_000);
        let pres_in = steady_rms(&pres, 4_000);

        filter_in_place(&mut mud, Biquad::peaking_eq(fs as f32, 250.0, 1.0, -6.0));
        filter_in_place(&mut pres, Biquad::peaking_eq(fs as f32, 3_400.0, 0.85, 6.0));

        let mud_out = steady_rms(&mud, 4_000);
        let pres_out = steady_rms(&pres, 4_000);
        assert!(mud_out < mud_in * 0.6, "250 Hz should be cut: {mud_in} -> {mud_out}");
        assert!(pres_out > pres_in * 1.7, "3.4 kHz should be boosted: {pres_in} -> {pres_out}");
    }

    #[test]
    fn band_analysis_detects_mud_dominant_signal() {
        let fs = 48_000u32;
        let len = fs as usize;
        let sig: Vec<f32> = (0..len)
            .map(|i| {
                let t = i as f32 / fs as f32;
                0.5 * (2.0 * PI * 250.0 * t).sin() + 0.05 * (2.0 * PI * 3_500.0 * t).sin()
            })
            .collect();
        let bands = measure_band_rms_db(&sig, fs, 1);
        assert!(
            bands.mud_db > bands.presence_db + 15.0,
            "mud {} dB should dominate presence {} dB",
            bands.mud_db,
            bands.presence_db
        );
    }

    #[test]
    fn enhance_with_adaptive_eq_improves_muddy_signal() {
        let fs = 48_000u32;
        let len = fs as usize;
        let mut sig: Vec<f32> = (0..len)
            .map(|i| {
                let t = i as f32 / fs as f32;
                0.5 * (2.0 * PI * 250.0 * t).sin()
                    + 0.15 * (2.0 * PI * 700.0 * t).sin()
                    + 0.03 * (2.0 * PI * 3_500.0 * t).sin()
            })
            .collect();

        let before = measure_band_rms_db(&sig, fs, 1);
        let params = EnhanceParams {
            denoise_strength: 0.0,
            compressor: false,
            adaptive_eq: true,
            style: EnhanceStyle::Balanced,
            ..EnhanceParams::default()
        };
        let report = enhance_in_place(&mut sig, fs, 1, &params).unwrap();
        let after = measure_band_rms_db(&sig, fs, 1);

        assert!(report.adaptive_eq_plan.is_some());
        assert!(report.peak_db <= -0.9, "peak {} exceeded ceiling", report.peak_db);
        let before_gap = before.mud_db - before.presence_db;
        let after_gap = after.mud_db - after.presence_db;
        assert!(
            after_gap < before_gap - 5.0,
            "mud-to-presence gap should shrink by >5 dB: {before_gap:.1} -> {after_gap:.1}"
        );
    }
}
