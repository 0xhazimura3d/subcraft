//! Media probing, zero-temp-file 16kHz PCM decoding (system ffmpeg pipe + symphonia fallback),
//! and compact binary waveform peak extraction & caching.

use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::UNIX_EPOCH;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn apply_hidden_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub const PEAKS_MAGIC: &[u8; 4] = b"SCPK";
pub const PEAKS_VERSION: u16 = 1;
pub const DEFAULT_PEAKS_PER_SEC: u16 = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaProbeInfo {
    pub file_path: String,
    pub filename: String,
    pub duration: f64,
    pub duration_formatted: String,
    pub size_bytes: u64,
    pub sample_rate: u32,
    pub channels: u32,
    pub codec_name: String,
    pub has_video: bool,
    pub width: u32,
    pub height: u32,
}

pub fn format_duration(seconds: f64) -> String {
    let secs = seconds.max(0.0).round() as u64;
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn find_binary(name: &str) -> Option<PathBuf> {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
            #[cfg(windows)]
            {
                let exe = dir.join(format!("{name}.exe"));
                if exe.is_file() {
                    return Some(exe);
                }
            }
        }
    }
    for extra in ["/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"] {
        let candidate = Path::new(extra).join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn probe_media(path: &Path) -> Result<MediaProbeInfo, String> {
    if !path.exists() {
        return Err(format!("الملف غير موجود: {}", path.display()));
    }
    let filename = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("media")
        .to_string();
    let size_bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    if let Some(ffprobe) = find_binary("ffprobe") {
        let mut cmd = Command::new(ffprobe);
        apply_hidden_window(&mut cmd);
        if let Ok(output) = cmd
            .args([
                "-v",
                "quiet",
                "-print_format",
                "json",
                "-show_format",
                "-show_streams",
            ])
            .arg(path)
            .output()
        {
            if output.status.success() {
                if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
                    let duration = val
                        .get("format")
                        .and_then(|f| f.get("duration"))
                        .and_then(|d| d.as_str())
                        .and_then(|s| s.parse::<f64>().ok())
                        .unwrap_or(0.0);

                    let mut sample_rate = 0u32;
                    let mut channels = 0u32;
                    let mut codec_name = String::from("unknown");
                    let mut has_video = false;
                    let mut width = 0u32;
                    let mut height = 0u32;

                    if let Some(streams) = val.get("streams").and_then(|s| s.as_array()) {
                        for st in streams {
                            let ctype = st.get("codec_type").and_then(|v| v.as_str()).unwrap_or("");
                            if ctype == "audio" && sample_rate == 0 {
                                sample_rate = st
                                    .get("sample_rate")
                                    .and_then(|v| v.as_str())
                                    .and_then(|s| s.parse::<u32>().ok())
                                    .unwrap_or(0);
                                channels =
                                    st.get("channels").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                                codec_name = st
                                    .get("codec_name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("unknown")
                                    .to_string();
                            } else if ctype == "video" {
                                // Ignore attached album art / MJPEG cover images on MP3/M4A
                                let disp = st
                                    .get("disposition")
                                    .and_then(|d| d.get("attached_pic"))
                                    .and_then(|v| v.as_i64())
                                    .unwrap_or(0);
                                if disp == 0 {
                                    has_video = true;
                                    width = st.get("width").and_then(|v| v.as_u64()).unwrap_or(0)
                                        as u32;
                                    height = st.get("height").and_then(|v| v.as_u64()).unwrap_or(0)
                                        as u32;
                                }
                            }
                        }
                    }

                    return Ok(MediaProbeInfo {
                        file_path: path.to_string_lossy().to_string(),
                        filename,
                        duration: (duration * 100.0).round() / 100.0,
                        duration_formatted: format_duration(duration),
                        size_bytes,
                        sample_rate,
                        channels,
                        codec_name,
                        has_video,
                        width,
                        height,
                    });
                }
            }
        }
    }

    // Symphonia fallback for audio-only files when ffprobe isn't present
    probe_with_symphonia(path, filename, size_bytes)
}

fn probe_with_symphonia(
    path: &Path,
    filename: String,
    size_bytes: u64,
) -> Result<MediaProbeInfo, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("تعذر فحص الملف الصوتي: {e}"))?;

    let track = probed
        .format
        .default_track()
        .ok_or_else(|| "لم يتم العثور على مسار صوتي داخل الملف".to_string())?;
    let cp = &track.codec_params;
    let sample_rate = cp.sample_rate.unwrap_or(0);
    let channels = cp.channels.map(|c| c.count() as u32).unwrap_or(1);
    let duration = match (cp.n_frames, cp.sample_rate) {
        (Some(frames), Some(sr)) if sr > 0 => frames as f64 / sr as f64,
        _ => 0.0,
    };

    Ok(MediaProbeInfo {
        file_path: path.to_string_lossy().to_string(),
        filename,
        duration: (duration * 100.0).round() / 100.0,
        duration_formatted: format_duration(duration),
        size_bytes,
        sample_rate,
        channels,
        codec_name: format!("{:?}", cp.codec),
        has_video: false,
        width: 0,
        height: 0,
    })
}

/// Decode any audio or video file to 16kHz mono f32 PCM samples directly in memory
/// (zero temporary WAV files on disk) via system ffmpeg stdout pipe, with Symphonia fallback.
pub fn decode_to_16k_mono_f32(path: &Path) -> Result<Vec<f32>, String> {
    if !path.exists() {
        return Err(format!("الملف غير موجود: {}", path.display()));
    }

    if let Some(ffmpeg) = find_binary("ffmpeg") {
        let mut cmd = Command::new(ffmpeg);
        apply_hidden_window(&mut cmd);
        let mut child = cmd
            .args(["-v", "error", "-i"])
            .arg(path)
            .args([
                "-vn",
                "-f",
                "f32le",
                "-acodec",
                "pcm_f32le",
                "-ar",
                "16000",
                "-ac",
                "1",
                "pipe:1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("تعذر تشغيل ffmpeg: {e}"))?;

        let mut stdout = child.stdout.take().ok_or("ffmpeg stdout unavailable")?;
        let mut raw_bytes = Vec::with_capacity(16000 * 4 * 30);
        stdout
            .read_to_end(&mut raw_bytes)
            .map_err(|e| format!("فشل قراءة تدفق الصوت من ffmpeg: {e}"))?;

        let status = child
            .wait_with_output()
            .map_err(|e| format!("خطأ في إنهاء ffmpeg: {e}"))?;

        if status.status.success() && raw_bytes.len() >= 4 {
            let sample_count = raw_bytes.len() / 4;
            let mut samples = Vec::with_capacity(sample_count);
            for chunk in raw_bytes.chunks_exact(4) {
                samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
            }
            return Ok(samples);
        }

        let stderr_msg = String::from_utf8_lossy(&status.stderr);
        if let Ok(fallback) = decode_with_symphonia_16k(path) {
            return Ok(fallback);
        }
        return Err(format!(
            "فشل تحويل الملف الصوتي عبر ffmpeg: {}",
            stderr_msg.trim()
        ));
    }

    decode_with_symphonia_16k(path)
}

/// PCM decoded at the file's native sample rate and channel count
/// (interleaved f32). Used by the enhancement-export command.
pub struct NativePcm {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    pub channels: u16,
}

fn f32_bytes_to_vec(raw_bytes: Vec<u8>) -> Vec<f32> {
    let sample_count = raw_bytes.len() / 4;
    let mut samples = Vec::with_capacity(sample_count);
    for chunk in raw_bytes.chunks_exact(4) {
        samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    samples
}

/// Decode any audio or video file to interleaved f32 PCM at its native
/// sample rate / channel count (system ffmpeg stdout pipe, Symphonia fallback).
pub fn decode_to_native_pcm(path: &Path) -> Result<NativePcm, String> {
    if !path.exists() {
        return Err(format!("الملف غير موجود: {}", path.display()));
    }

    let probed = probe_media(path).ok();
    let probed_rate = probed.as_ref().map(|p| p.sample_rate).unwrap_or(0);
    let probed_channels = probed.as_ref().map(|p| p.channels).unwrap_or(0);

    let mut ffmpeg_err: Option<String> = None;
    if probed_rate > 0 && probed_channels > 0 {
        if let Some(ffmpeg) = find_binary("ffmpeg") {
            let channels_u16 = probed_channels.min(u16::MAX as u32) as u16;
            let rate_s = probed_rate.to_string();
            let ch_s = channels_u16.to_string();

            let mut cmd = Command::new(ffmpeg);
            apply_hidden_window(&mut cmd);
            let mut child = cmd
                .args(["-v", "error", "-i"])
                .arg(path)
                .args([
                    "-map",
                    "0:a:0",
                    "-vn",
                    "-f",
                    "f32le",
                    "-acodec",
                    "pcm_f32le",
                    "-ar",
                    &rate_s,
                    "-ac",
                    &ch_s,
                    "pipe:1",
                ])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("تعذر تشغيل ffmpeg: {e}"))?;

            let mut stdout = child.stdout.take().ok_or("ffmpeg stdout unavailable")?;
            let stderr_handle = child.stderr.take().map(|mut err_pipe| {
                std::thread::spawn(move || {
                    let mut buf = Vec::new();
                    let _ = err_pipe.read_to_end(&mut buf);
                    buf
                })
            });

            let mut raw_bytes = Vec::new();
            let read_res = stdout.read_to_end(&mut raw_bytes);
            let exit_status = child
                .wait()
                .map_err(|e| format!("خطأ في إنهاء ffmpeg: {e}"))?;
            let stderr_bytes = stderr_handle
                .and_then(|h| h.join().ok())
                .unwrap_or_default();

            if read_res.is_ok() && exit_status.success() && raw_bytes.len() >= 4 {
                let mut samples = f32_bytes_to_vec(raw_bytes);
                let ch = channels_u16.max(1) as usize;
                let aligned_len = (samples.len() / ch) * ch;
                samples.truncate(aligned_len);
                if !samples.is_empty() {
                    return Ok(NativePcm {
                        samples,
                        sample_rate: probed_rate,
                        channels: channels_u16,
                    });
                }
            }

            let msg = String::from_utf8_lossy(&stderr_bytes).trim().to_string();
            if !msg.is_empty() {
                ffmpeg_err = Some(msg);
            }
        }
    }

    match decode_with_symphonia_native(path) {
        Ok(pcm) => Ok(pcm),
        Err(sym_err) => {
            if let Some(ff_msg) = ffmpeg_err {
                Err(format!(
                    "فشل تحويل الملف الصوتي عبر ffmpeg: {ff_msg} (fallback: {sym_err})"
                ))
            } else {
                Err(sym_err)
            }
        }
    }
}

fn decode_with_symphonia_native(path: &Path) -> Result<NativePcm, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let mut probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Symphonia probe failed: {e}"))?;

    let track = probed
        .format
        .tracks()
        .iter()
        .find(|t| {
            t.codec_params.codec != CODEC_TYPE_NULL && t.codec_params.sample_rate.is_some()
        })
        .or_else(|| probed.format.default_track())
        .ok_or_else(|| "No audio track found".to_string())?;
    let track_id = track.id;
    let mut src_rate = track.codec_params.sample_rate.unwrap_or(16000);
    let mut channels = track
        .codec_params
        .channels
        .map(|c| c.count())
        .unwrap_or(1)
        .max(1);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Symphonia decoder error: {e}"))?;

    let mut interleaved = Vec::new();
    let mut sample_buf: Option<(SampleBuffer<f32>, usize, usize)> = None;
    let mut saw_decoded = false;

    loop {
        let packet = match probed.format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => continue,
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                let decoded_ch = spec.channels.count().max(1);
                if !saw_decoded {
                    if spec.rate > 0 {
                        src_rate = spec.rate;
                    }
                    channels = decoded_ch;
                    saw_decoded = true;
                } else if decoded_ch != channels {
                    // Skip mid-stream channel-layout anomalies to preserve framing.
                    continue;
                }

                let cap = decoded.capacity();
                let needs_realloc = match &sample_buf {
                    Some((_, buf_cap, buf_ch)) => cap > *buf_cap || decoded_ch != *buf_ch,
                    None => true,
                };
                if needs_realloc {
                    sample_buf = Some((SampleBuffer::<f32>::new(cap as u64, spec), cap, decoded_ch));
                }
                let (buf, _, _) = sample_buf.as_mut().unwrap();
                buf.copy_interleaved_ref(decoded);
                interleaved.extend_from_slice(buf.samples());
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }

    let aligned_len = (interleaved.len() / channels) * channels;
    interleaved.truncate(aligned_len);

    Ok(NativePcm {
        samples: interleaved,
        sample_rate: src_rate,
        channels: channels.min(u16::MAX as usize) as u16,
    })
}

fn decode_with_symphonia_16k(path: &Path) -> Result<Vec<f32>, String> {
    let native = decode_with_symphonia_native(path)?;
    let channels = native.channels.max(1) as usize;

    let mono = if channels == 1 {
        native.samples
    } else {
        native
            .samples
            .chunks_exact(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect()
    };

    if native.sample_rate == 16000 || mono.is_empty() {
        return Ok(mono);
    }

    // Fast linear resampler to 16kHz
    let ratio = native.sample_rate as f64 / 16000.0;
    let out_len = ((mono.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = i as f64 * ratio;
        let idx = src_pos.floor() as usize;
        let frac = (src_pos - idx as f64) as f32;
        let a = mono[idx.min(mono.len() - 1)];
        let b = mono[(idx + 1).min(mono.len() - 1)];
        out.push(a + (b - a) * frac);
    }
    Ok(out)
}

/// Compute compact binary waveform peaks (`SWPK` header + interleaved `(min_i8, max_i8)` pairs)
/// at `peaks_per_sec` resolution (default 100 buckets/sec).
pub fn compute_peaks_bytes(samples_16k: &[f32], peaks_per_sec: u16) -> Vec<u8> {
    let pps = peaks_per_sec.clamp(20, 400);
    let duration = samples_16k.len() as f64 / 16000.0;
    let samples_per_bucket = (16000.0 / pps as f64).max(1.0);
    let num_buckets = ((samples_16k.len() as f64) / samples_per_bucket).ceil() as usize;

    // Header: 4B magic + 2B version + 2B peaks_per_sec + 8B duration_f64 = 16 bytes
    let mut out = Vec::with_capacity(16 + num_buckets * 2);
    out.extend_from_slice(PEAKS_MAGIC);
    out.extend_from_slice(&PEAKS_VERSION.to_le_bytes());
    out.extend_from_slice(&pps.to_le_bytes());
    out.extend_from_slice(&duration.to_le_bytes());

    for b in 0..num_buckets {
        let start = ((b as f64) * samples_per_bucket) as usize;
        let end = (((b + 1) as f64) * samples_per_bucket).ceil() as usize;
        let end = end.min(samples_16k.len());
        if start >= end {
            out.push(0);
            out.push(0);
            continue;
        }
        let mut mn = 0.0f32;
        let mut mx = 0.0f32;
        for &s in &samples_16k[start..end] {
            if s < mn {
                mn = s;
            }
            if s > mx {
                mx = s;
            }
        }
        let mn_i8 = (mn.clamp(-1.0, 1.0) * 127.0).round() as i8;
        let mx_i8 = (mx.clamp(-1.0, 1.0) * 127.0).round() as i8;
        out.push(mn_i8 as u8);
        out.push(mx_i8 as u8);
    }

    out
}

fn peaks_cache_file(path: &Path, peaks_dir: &Path, peaks_per_sec: u16) -> PathBuf {
    let meta = std::fs::metadata(path).ok();
    let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut hasher = DefaultHasher::new();
    path.to_string_lossy().hash(&mut hasher);
    len.hash(&mut hasher);
    mtime.hash(&mut hasher);
    peaks_per_sec.hash(&mut hasher);
    let key = hasher.finish();
    peaks_dir.join(format!("{key:016x}.peaks"))
}

/// Extract or load cached binary waveform peaks for a local media file.
pub fn extract_or_load_peaks(
    path: &Path,
    peaks_dir: &Path,
    peaks_per_sec: u16,
) -> Result<Vec<u8>, String> {
    let _ = std::fs::create_dir_all(peaks_dir);
    let cache_path = peaks_cache_file(path, peaks_dir, peaks_per_sec);
    if cache_path.is_file() {
        if let Ok(bytes) = std::fs::read(&cache_path) {
            if bytes.len() >= 16 && &bytes[0..4] == PEAKS_MAGIC {
                return Ok(bytes);
            }
        }
    }

    let samples = decode_to_16k_mono_f32(path)?;
    let bytes = compute_peaks_bytes(&samples, peaks_per_sec);
    let _ = std::fs::write(&cache_path, &bytes);
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_valid_peaks_binary_header_and_amplitudes() {
        // 1 second of 16kHz sine wave at 0.5 amplitude
        let samples: Vec<f32> = (0..16000)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 16000.0).sin())
            .collect();
        let bytes = compute_peaks_bytes(&samples, 100);
        assert_eq!(&bytes[0..4], PEAKS_MAGIC);
        let ver = u16::from_le_bytes([bytes[4], bytes[5]]);
        let pps = u16::from_le_bytes([bytes[6], bytes[7]]);
        let dur = f64::from_le_bytes(bytes[8..16].try_into().unwrap());
        assert_eq!(ver, PEAKS_VERSION);
        assert_eq!(pps, 100);
        assert!((dur - 1.0).abs() < 1e-6);
        assert_eq!(bytes.len(), 16 + 100 * 2);
        let max_val = bytes[17] as i8;
        assert!(max_val >= 60 && max_val <= 66, "unexpected peak: {max_val}");
    }

    #[test]
    fn decodes_and_caches_bundled_sample_wav() {
        let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("assets/samples/egyptian_sample.wav");
        if !sample.exists() {
            return;
        }
        let info = probe_media(&sample).unwrap();
        assert!(info.duration > 0.5);
        assert!(!info.has_video);

        let tmp_dir = std::env::temp_dir().join(format!("subcraft_peaks_{}", uuid::Uuid::new_v4()));
        let peaks = extract_or_load_peaks(&sample, &tmp_dir, 100).unwrap();
        assert!(peaks.len() > 16);
        assert_eq!(&peaks[0..4], PEAKS_MAGIC);
        // Second call hits cache
        let cached = extract_or_load_peaks(&sample, &tmp_dir, 100).unwrap();
        assert_eq!(peaks, cached);
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
