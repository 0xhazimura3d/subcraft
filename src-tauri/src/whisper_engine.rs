//! Pure Rust Whisper transcription engine powered by `whisper-rs` (`whisper.cpp`).
//!
//! Features:
//! - Single-model RAM slot with explicit `unload_model()` and idle auto-unload watchdog
//! - AVX2/FMA CPU thread tuning + Speed/Quality presets (`draft` / `balanced` / `accurate`)
//! - Native Silero VAD GGML integration (silence filtering & anti-hallucination)
//! - Arabic dialect prompt priming + extra vocabulary
//! - Real-time segment streaming + Arabic UTF-8 BPE token-to-word timestamp alignment
//! - Zero-leak cooperative cancellation via `AtomicBool` abort trampoline

use crate::audio_dsp::{enhance_in_place, EnhanceParams};
use crate::dialects::{build_prompt_with_keywords, get_dialect};
use crate::logs::LogStore;
use crate::media::decode_to_16k_mono_f32;
use crate::models::{find_catalog_entry, model_file_path, VAD_MODEL_ID};
use crate::srt::{normalize_cues_for_youtube, split_long_segment, SubtitleCue, WordTimestamp};
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::path::Path;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use whisper_rs::{
    FullParams, SamplingStrategy, SegmentCallbackData, WhisperContext, WhisperContextParameters,
    WhisperVadParams,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscribeOptions {
    pub file_path: String,
    pub dialect_id: String,
    pub model_id: String,
    #[serde(default)]
    pub custom_prompt: String,
    #[serde(default)]
    pub extra_keywords: String,
    #[serde(default = "default_preset")]
    pub preset: String, // "draft" | "balanced" | "accurate"
    #[serde(default = "default_max_chars")]
    pub max_chars: usize,
    #[serde(default = "default_max_duration")]
    pub max_duration: f64,
    #[serde(default)]
    pub cpu_threads: Option<usize>,
    #[serde(default = "default_true")]
    pub use_vad: bool,
    /// Optional audio-enhancement chain (HPF → denoise → compressor → LUFS)
    /// applied to the decoded PCM before Whisper sees it.
    #[serde(default)]
    pub enhance: Option<EnhanceParams>,
}

fn default_preset() -> String {
    "balanced".into()
}
fn default_max_chars() -> usize {
    42
}
fn default_max_duration() -> f64 {
    5.0
}
fn default_true() -> bool {
    true
}

/// whisper.cpp/ggml is compiled for a portable AVX2 baseline (see
/// `.cargo/config.toml`): SSE4.2/AVX/AVX2/FMA/F16C/BMI2 enabled, AVX-512
/// disabled. Loading the model on an older CPU would execute unsupported
/// instructions and crash with SIGILL, so check first and return a clear error.
#[cfg(target_arch = "x86_64")]
fn check_cpu_supports_whisper() -> Result<(), String> {
    let required = [
        ("SSE4.2", std::arch::is_x86_feature_detected!("sse4.2")),
        ("AVX", std::arch::is_x86_feature_detected!("avx")),
        ("AVX2", std::arch::is_x86_feature_detected!("avx2")),
        ("FMA", std::arch::is_x86_feature_detected!("fma")),
        ("F16C", std::arch::is_x86_feature_detected!("f16c")),
        ("BMI2", std::arch::is_x86_feature_detected!("bmi2")),
    ];
    let mut missing = Vec::new();
    for (name, supported) in required {
        if !supported {
            missing.push(name);
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "معالج هذا الجهاز لا يدعم التعليمات المطلوبة لتشغيل Whisper (المفقود: {}). \
         يتطلب SubCraft معالج Intel Haswell (2013) أو أحدث أو AMD Excavator (2015) أو أحدث \
         (AVX2 + FMA + F16C + BMI2 + SSE4.2).",
        missing.join(", ")
    ))
}

#[cfg(not(target_arch = "x86_64"))]
fn check_cpu_supports_whisper() -> Result<(), String> {
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TranscribeEvent {
    Status {
        stage: String,
        progress: f64,
        message: String,
    },
    Info {
        duration: f64,
        progress: f64,
        message: String,
    },
    CueBatch {
        cues: Vec<SubtitleCue>,
        progress: f64,
        rtf: f64,
    },
    Done {
        result: TranscriptionResult,
    },
    Cancelled {
        cues: Vec<SubtitleCue>,
        message: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionResult {
    pub model_id: String,
    pub dialect_id: String,
    pub preset: String,
    pub duration: f64,
    pub elapsed_seconds: f64,
    pub rtf: f64,
    pub cues: Vec<SubtitleCue>,
    pub total_cues: usize,
    pub cancelled: bool,
}

struct LoadedModel {
    model_id: String,
    model_name: String,
    ctx: Arc<WhisperContext>,
    last_used: Instant,
}

pub struct WhisperEngine {
    loaded: Mutex<Option<LoadedModel>>,
    busy: AtomicBool,
    cancel_flag: Arc<AtomicBool>,
    last_rtf: Mutex<Option<f64>>,
    auto_unload_minutes: Mutex<u64>,
}

impl Default for WhisperEngine {
    fn default() -> Self {
        whisper_rs::install_logging_hooks();
        Self {
            loaded: Mutex::new(None),
            busy: AtomicBool::new(false),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            last_rtf: Mutex::new(None),
            auto_unload_minutes: Mutex::new(5),
        }
    }
}

unsafe extern "C" fn abort_trampoline(user_data: *mut c_void) -> bool {
    if user_data.is_null() {
        return false;
    }
    let flag = &*(user_data as *const AtomicBool);
    flag.load(Ordering::Relaxed)
}

impl WhisperEngine {
    pub fn loaded_model_info(&self) -> (Option<String>, Option<String>) {
        if let Ok(guard) = self.loaded.lock() {
            if let Some(m) = guard.as_ref() {
                return (Some(m.model_id.clone()), Some(m.model_name.clone()));
            }
        }
        (None, None)
    }

    pub fn last_rtf(&self) -> Option<f64> {
        self.last_rtf.lock().ok().and_then(|g| *g)
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    pub fn set_auto_unload_minutes(&self, minutes: u64) {
        if let Ok(mut g) = self.auto_unload_minutes.lock() {
            *g = minutes;
        }
    }

    pub fn request_cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    pub fn unload_model(&self, logs: &LogStore) -> bool {
        if self.is_busy() {
            logs.log(
                "Whisper",
                "WARN",
                "Cannot unload model while transcription is running",
            );
            return false;
        }
        if let Ok(mut guard) = self.loaded.lock() {
            if let Some(prev) = guard.take() {
                drop(prev);
                logs.log("Whisper", "INFO", "Unloaded Whisper model from RAM cleanly");
                return true;
            }
        }
        false
    }

    /// Called periodically by the idle watchdog to free RAM after inactivity.
    pub fn check_idle_unload(&self, logs: &LogStore) {
        let timeout_mins = self.auto_unload_minutes.lock().map(|g| *g).unwrap_or(5);
        if timeout_mins == 0 || self.is_busy() {
            return;
        }
        let should_unload = self
            .loaded
            .lock()
            .ok()
            .and_then(|g| {
                g.as_ref()
                    .map(|m| m.last_used.elapsed() >= Duration::from_secs(timeout_mins * 60))
            })
            .unwrap_or(false);

        if should_unload {
            if let Ok(mut guard) = self.loaded.lock() {
                if let Some(prev) = guard.take() {
                    logs.log(
                        "Whisper",
                        "INFO",
                        format!(
                            "Auto-unloaded '{}' after {} min idle to free RAM",
                            prev.model_id, timeout_mins
                        ),
                    );
                }
            }
        }
    }

    fn get_or_load_context(
        &self,
        model_id: &str,
        models_dir: &Path,
        logs: &LogStore,
    ) -> Result<Arc<WhisperContext>, String> {
        check_cpu_supports_whisper()?;
        {
            let mut guard = self.loaded.lock().map_err(|e| e.to_string())?;
            if let Some(existing) = guard.as_mut() {
                if existing.model_id == model_id {
                    existing.last_used = Instant::now();
                    logs.log(
                        "Whisper",
                        "INFO",
                        format!("Reusing loaded GGML model '{model_id}' from RAM"),
                    );
                    return Ok(Arc::clone(&existing.ctx));
                }
                // Drop old model BEFORE loading the new one to prevent peak RAM spikes on 8 GB machines!
                logs.log(
                    "Whisper",
                    "INFO",
                    format!(
                        "Unloading previous model '{}' before loading '{model_id}'",
                        existing.model_id
                    ),
                );
                *guard = None;
            }
        }

        let entry =
            find_catalog_entry(model_id).ok_or_else(|| format!("نموذج غير معروف: {model_id}"))?;
        let path = model_file_path(models_dir, &entry);
        if !path.is_file() {
            return Err(format!(
                "النموذج '{}' غير محمّل محلياً بعد. افتح مدير النماذج لتنزيله أولاً.",
                entry.name_en
            ));
        }

        let t0 = Instant::now();
        logs.log(
            "Whisper",
            "INFO",
            format!(
                "Loading GGML model '{}' from {}...",
                model_id,
                path.display()
            ),
        );

        let mut ctx_params = WhisperContextParameters::default();
        ctx_params.use_gpu(cfg!(feature = "vulkan"));
        let ctx = WhisperContext::new_with_params(&path, ctx_params)
            .map_err(|e| format!("فشل تحميل نموذج Whisper: {e}"))?;
        let ctx = Arc::new(ctx);

        logs.log(
            "Whisper",
            "SUCCESS",
            format!(
                "Loaded GGML model '{model_id}' in {:.2}s",
                t0.elapsed().as_secs_f64()
            ),
        );

        if let Ok(mut guard) = self.loaded.lock() {
            *guard = Some(LoadedModel {
                model_id: model_id.to_string(),
                model_name: entry.name_en,
                ctx: Arc::clone(&ctx),
                last_used: Instant::now(),
            });
        }

        Ok(ctx)
    }

    pub fn transcribe_blocking<F>(
        &self,
        opts: &TranscribeOptions,
        models_dir: &Path,
        logs: &LogStore,
        mut emit: F,
    ) -> Result<TranscriptionResult, String>
    where
        F: FnMut(TranscribeEvent) + Send + 'static,
    {
        if self
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err("يوجد عملية تفريغ قيد التشغيل حالياً".into());
        }

        struct BusyGuard<'a>(&'a AtomicBool);
        impl Drop for BusyGuard<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }
        let _busy_guard = BusyGuard(&self.busy);
        self.cancel_flag.store(false, Ordering::SeqCst);

        let t_start = Instant::now();
        let media_path = Path::new(&opts.file_path);

        emit(TranscribeEvent::Status {
            stage: "decode".into(),
            progress: 4.0,
            message: "جاري استخراج الصوت (16kHz أحادي مباشرة إلى الذاكرة)...".into(),
        });
        logs.log(
            "Media",
            "INFO",
            format!("Decoding '{}' to 16kHz mono f32 PCM...", opts.file_path),
        );

        let mut pcm = decode_to_16k_mono_f32(media_path)?;
        if pcm.is_empty() {
            return Err("الملف الصوتي فارغ أو لا يحتوي على مسار صوتي قابل للقراءة".into());
        }
        let audio_duration = pcm.len() as f64 / 16000.0;

        if self.cancel_flag.load(Ordering::Relaxed) {
            emit(TranscribeEvent::Cancelled {
                cues: Vec::new(),
                message: "تم إلغاء التفريغ".into(),
            });
            return Ok(TranscriptionResult {
                model_id: opts.model_id.clone(),
                dialect_id: opts.dialect_id.clone(),
                preset: opts.preset.clone(),
                duration: audio_duration,
                elapsed_seconds: t_start.elapsed().as_secs_f64(),
                rtf: 0.0,
                cues: Vec::new(),
                total_cues: 0,
                cancelled: true,
            });
        }

        if let Some(enhance_params) = &opts.enhance {
            emit(TranscribeEvent::Status {
                stage: "enhance".into(),
                progress: 8.0,
                message:
                    "جاري تحسين جودة الصوت (ترشيح عالي التردد + تنقية الضوضاء + موازنة الصوت)..."
                        .into(),
            });
            match enhance_in_place(&mut pcm, 16000, 1, enhance_params) {
                Ok(report) => logs.log(
                    "DSP",
                    "INFO",
                    format!(
                        "Enhanced audio before transcription: LUFS {:.1} → {:.1}, peak {:.1} dBFS ({} ms)",
                        report.input_lufs, report.output_lufs, report.peak_db, report.elapsed_ms
                    ),
                ),
                Err(e) => logs.log("DSP", "WARN", format!("Audio enhancement skipped: {e}")),
            };

            if self.cancel_flag.load(Ordering::Relaxed) {
                emit(TranscribeEvent::Cancelled {
                    cues: Vec::new(),
                    message: "تم إلغاء التفريغ".into(),
                });
                return Ok(TranscriptionResult {
                    model_id: opts.model_id.clone(),
                    dialect_id: opts.dialect_id.clone(),
                    preset: opts.preset.clone(),
                    duration: audio_duration,
                    elapsed_seconds: t_start.elapsed().as_secs_f64(),
                    rtf: 0.0,
                    cues: Vec::new(),
                    total_cues: 0,
                    cancelled: true,
                });
            }
        }

        emit(TranscribeEvent::Status {
            stage: "model".into(),
            progress: 12.0,
            message: format!("تجهيز نموذج Whisper ({}) في الذاكرة...", opts.model_id),
        });

        let ctx = self.get_or_load_context(&opts.model_id, models_dir, logs)?;
        let mut state = ctx
            .create_state()
            .map_err(|e| format!("فشل تهيئة حالة Whisper: {e}"))?;

        let prompt =
            build_prompt_with_keywords(&opts.dialect_id, &opts.custom_prompt, &opts.extra_keywords);
        let dialect = get_dialect(&opts.dialect_id);

        let physical = num_cpus::get_physical().max(1);
        let default_threads = physical.min(4);
        let n_threads = opts
            .cpu_threads
            .unwrap_or(default_threads)
            .clamp(1, num_cpus::get().max(1)) as i32;

        let strategy = match opts.preset.as_str() {
            "draft" => SamplingStrategy::Greedy { best_of: 1 },
            "accurate" => SamplingStrategy::BeamSearch {
                beam_size: 5,
                patience: -1.0,
            },
            _ => SamplingStrategy::BeamSearch {
                beam_size: 2,
                patience: -1.0,
            },
        };

        let mut params = FullParams::new(strategy);
        params.set_n_threads(n_threads);
        params.set_language(Some("ar"));
        params.set_translate(false);
        params.set_token_timestamps(true);
        params.set_split_on_word(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        if !prompt.is_empty() {
            params.set_initial_prompt(&prompt);
        }

        // Enable native Silero VAD if available on disk and enabled by user
        let vad_entry = find_catalog_entry(VAD_MODEL_ID);
        let vad_path_str: Option<String> = if opts.use_vad {
            vad_entry.and_then(|e| {
                let p = model_file_path(models_dir, &e);
                if p.is_file() {
                    Some(p.to_string_lossy().to_string())
                } else {
                    None
                }
            })
        } else {
            None
        };
        if let Some(ref vp) = vad_path_str {
            params.set_vad_model_path(Some(vp));
            let mut vad_params = WhisperVadParams::new();
            vad_params.set_threshold(0.5);
            vad_params.set_min_speech_duration(250);
            vad_params.set_min_silence_duration(450);
            vad_params.set_speech_pad(80);
            params.set_vad_params(vad_params);
            params.enable_vad(true);
            logs.log(
                "Whisper",
                "INFO",
                "Native Silero VAD enabled (min_silence=450ms)",
            );
        } else if opts.use_vad {
            logs.log(
                "Whisper",
                "WARN",
                "Silero VAD model not downloaded yet — running without VAD (download in Model Manager for best silence handling)",
            );
        }

        logs.log(
            "Dialect",
            "INFO",
            format!(
                "Priming '{}' ({}) | preset='{}' | threads={} | audio={:.1}s",
                dialect.name_en, opts.dialect_id, opts.preset, n_threads, audio_duration
            ),
        );

        emit(TranscribeEvent::Info {
            duration: (audio_duration * 100.0).round() / 100.0,
            progress: 18.0,
            message: format!(
                "بدأ التفريغ المحلي بـ {} ({:.1} ثانية)...",
                opts.model_id, audio_duration
            ),
        });

        // Wire zero-leak C abort callback pointing to our Arc<AtomicBool>
        let cancel_ptr = Arc::as_ptr(&self.cancel_flag) as *mut c_void;
        unsafe {
            params.set_abort_callback(Some(abort_trampoline));
            params.set_abort_callback_user_data(cancel_ptr);
        }

        // Stream live segments as Whisper decodes them
        let emitter = Arc::new(Mutex::new(emit));
        let emitter_cb = Arc::clone(&emitter);
        let max_chars = opts.max_chars;
        let max_dur = opts.max_duration;
        let mut live_next_id = 1usize;
        let mut live_last_end = 0.0f64;
        let infer_start = Instant::now();

        params.set_segment_callback_safe_lossy(move |seg: SegmentCallbackData| {
            let text = seg.text.trim();
            if text.is_empty() {
                return;
            }
            let s0 = (seg.start_timestamp as f64) / 100.0;
            let s1 = (seg.end_timestamp as f64) / 100.0;
            let split = split_long_segment(s0, s1, text, max_chars, max_dur, None, 0.45);
            let mut batch = Vec::with_capacity(split.len());
            for sc in split {
                let cs = sc.start.max(live_last_end);
                let ce = sc.end.max(cs + 0.8);
                let cue = SubtitleCue::new(live_next_id, cs, ce, sc.text.trim());
                live_next_id += 1;
                live_last_end = cue.end;
                batch.push(cue);
            }
            let pct = if audio_duration > 0.0 {
                (18.0 + (s1 / audio_duration) * 78.0).clamp(18.0, 96.0)
            } else {
                50.0
            };
            let elapsed = infer_start.elapsed().as_secs_f64().max(0.05);
            let rtf = ((s1 / elapsed) * 100.0).round() / 100.0;
            if let Ok(mut f) = emitter_cb.lock() {
                f(TranscribeEvent::CueBatch {
                    cues: batch,
                    progress: (pct * 10.0).round() / 10.0,
                    rtf,
                });
            }
        });

        // Execute Whisper inference
        let full_res = state.full(params, &pcm);
        let was_cancelled = self.cancel_flag.load(Ordering::Relaxed);

        if let Err(err) = full_res {
            if !was_cancelled {
                let msg = format!("خطأ أثناء التفريغ في whisper.cpp: {err}");
                logs.log("Whisper", "ERROR", &msg);
                if let Ok(mut f) = emitter.lock() {
                    f(TranscribeEvent::Error {
                        message: msg.clone(),
                    });
                }
                return Err(msg);
            }
        }

        // Extract final cues with full UTF-8 BPE word-level timestamp alignment from state
        let mut raw_cues: Vec<SubtitleCue> = Vec::new();
        for seg in state.as_iter() {
            let text = seg
                .to_str_lossy()
                .map(|c| c.trim().to_string())
                .unwrap_or_default();
            if text.is_empty() {
                continue;
            }
            let seg_start = (seg.start_timestamp() as f64) / 100.0;
            let seg_end = (seg.end_timestamp() as f64) / 100.0;
            let words = extract_words_from_segment(&seg, seg_start, seg_end);
            let word_slice = if words.is_empty() {
                None
            } else {
                Some(words.as_slice())
            };
            let split = split_long_segment(
                seg_start,
                seg_end,
                &text,
                opts.max_chars,
                opts.max_duration,
                word_slice,
                0.45,
            );
            raw_cues.extend(split);
        }

        let final_cues = normalize_cues_for_youtube(&raw_cues, 0.8, true);
        let elapsed = ((t_start.elapsed().as_secs_f64()) * 100.0).round() / 100.0;
        let rtf = if elapsed > 0.01 && audio_duration > 0.0 {
            ((audio_duration / elapsed) * 100.0).round() / 100.0
        } else {
            0.0
        };

        if let Ok(mut r) = self.last_rtf.lock() {
            *r = Some(rtf);
        }
        if let Ok(mut guard) = self.loaded.lock() {
            if let Some(m) = guard.as_mut() {
                m.last_used = Instant::now();
            }
        }

        let result = TranscriptionResult {
            model_id: opts.model_id.clone(),
            dialect_id: opts.dialect_id.clone(),
            preset: opts.preset.clone(),
            duration: (audio_duration * 100.0).round() / 100.0,
            elapsed_seconds: elapsed,
            rtf,
            total_cues: final_cues.len(),
            cues: final_cues.clone(),
            cancelled: was_cancelled,
        };

        if was_cancelled {
            logs.log(
                "Whisper",
                "WARN",
                format!(
                    "Transcription cancelled by user — kept {} cues ({:.1}s elapsed)",
                    result.total_cues, elapsed
                ),
            );
            if let Ok(mut f) = emitter.lock() {
                f(TranscribeEvent::Cancelled {
                    cues: final_cues,
                    message: format!("تم إيقاف التفريغ والاحتفاظ بـ {} سطر", result.total_cues),
                });
            }
        } else {
            logs.log(
                "Whisper",
                "SUCCESS",
                format!(
                    "Finished in {:.2}s (audio={:.1}s, speed={:.2}x realtime, cues={})",
                    elapsed, audio_duration, rtf, result.total_cues
                ),
            );
            if let Ok(mut f) = emitter.lock() {
                f(TranscribeEvent::Done {
                    result: result.clone(),
                });
            }
        }

        Ok(result)
    }
}

/// Reassemble multi-byte Arabic BPE tokens into clean UTF-8 words with exact Whisper token timestamps.
fn extract_words_from_segment(
    seg: &whisper_rs::WhisperSegment<'_>,
    seg_start: f64,
    seg_end: f64,
) -> Vec<WordTimestamp> {
    let n = seg.n_tokens();
    let mut words: Vec<WordTimestamp> = Vec::new();
    let mut cur_bytes: Vec<u8> = Vec::new();
    let mut cur_start: Option<f64> = None;
    let mut cur_end: f64 = seg_start;

    let flush_word =
        |bytes: &mut Vec<u8>, start: &mut Option<f64>, end: f64, out: &mut Vec<WordTimestamp>| {
            if bytes.is_empty() {
                return;
            }
            let s = String::from_utf8_lossy(bytes).trim().to_string();
            bytes.clear();
            if !s.is_empty() {
                let st = start.unwrap_or(seg_start).clamp(0.0, seg_end);
                let en = end.max(st + 0.04);
                out.push(WordTimestamp {
                    word: s,
                    start: st,
                    end: en,
                });
            }
            *start = None;
        };

    for idx in 0..n {
        let Some(tok) = seg.get_token(idx) else {
            continue;
        };
        let data = tok.token_data();
        // Skip special Whisper control/timestamp tokens (id >= 50257 in multilingual Whisper)
        if data.id >= 50257 {
            continue;
        }
        let Ok(raw) = tok.to_bytes() else {
            continue;
        };
        if raw.is_empty() {
            continue;
        }
        // Ignore bracketed special tokens like [_BEG_], [_TT_100]
        if raw.starts_with(b"[") && raw.ends_with(b"]") {
            continue;
        }

        let t0 = if data.t0 >= 0 {
            (data.t0 as f64) / 100.0
        } else {
            seg_start
        };
        let t1 = if data.t1 >= 0 {
            (data.t1 as f64) / 100.0
        } else {
            t0 + 0.1
        };

        // Whisper prefixes new words with ASCII space (0x20)
        if raw[0] == b' ' || raw[0] == b'\n' || raw[0] == b'\t' {
            flush_word(&mut cur_bytes, &mut cur_start, cur_end, &mut words);
            let rest = &raw[1..];
            if !rest.is_empty() {
                cur_start = Some(t0);
                cur_end = t1;
                cur_bytes.extend_from_slice(rest);
            }
        } else {
            if cur_start.is_none() {
                cur_start = Some(t0);
            }
            cur_end = cur_end.max(t1);
            cur_bytes.extend_from_slice(raw);
        }
    }

    flush_word(&mut cur_bytes, &mut cur_start, cur_end, &mut words);
    words
}
