//! SRT, VTT, TXT, and YouTube Arabic Subtitle Formatting utilities.
//!
//! Handles standard timecodes, word-level cue splitting with Arabic pause/punctuation
//! awareness, Unicode RLM (U+200F) bidi embedding, non-overlapping normalization, and
//! collision-safe versioned export paths.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const RLM: char = '\u{200F}';
const SENTENCE_END_PUNCT: &[char] = &['.', '؟', '?', '!', '؛'];
const CLAUSE_PUNCT: &[char] = &['،', ','];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubtitleCue {
    pub id: usize,
    pub start: f64,
    pub end: f64,
    pub text: String,
    #[serde(default)]
    pub start_formatted: String,
    #[serde(default)]
    pub end_formatted: String,
    #[serde(default)]
    pub duration: f64,
}

impl SubtitleCue {
    pub fn new(id: usize, start: f64, end: f64, text: impl Into<String>) -> Self {
        let start = round3(start.max(0.0));
        let end = round3(end.max(start));
        Self {
            id,
            start,
            end,
            text: text.into(),
            start_formatted: format_timestamp_srt(start),
            end_formatted: format_timestamp_srt(end),
            duration: round2((end - start).max(0.0)),
        }
    }

    pub fn refresh_formatted(&mut self) {
        self.start = round3(self.start.max(0.0));
        self.end = round3(self.end.max(self.start));
        self.start_formatted = format_timestamp_srt(self.start);
        self.end_formatted = format_timestamp_srt(self.end);
        self.duration = round2((self.end - self.start).max(0.0));
    }
}

#[derive(Debug, Clone)]
pub struct WordTimestamp {
    pub word: String,
    pub start: f64,
    pub end: f64,
}

#[inline]
fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

#[inline]
fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn split_time_components(seconds: f64) -> (u64, u64, u64, u64) {
    let total_ms = (seconds.max(0.0) * 1000.0).round() as u64;
    let millis = total_ms % 1000;
    let total_secs = total_ms / 1000;
    let secs = total_secs % 60;
    let total_mins = total_secs / 60;
    let mins = total_mins % 60;
    let hrs = total_mins / 60;
    (hrs, mins, secs, millis)
}

pub fn format_timestamp_srt(seconds: f64) -> String {
    let (h, m, s, ms) = split_time_components(seconds);
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}

pub fn format_timestamp_vtt(seconds: f64) -> String {
    let (h, m, s, ms) = split_time_components(seconds);
    format!("{h:02}:{m:02}:{s:02}.{ms:03}")
}

pub fn parse_timestamp(ts: &str) -> f64 {
    let normalized = ts.trim().replace(',', ".");
    let parts: Vec<&str> = normalized.split(':').collect();
    match parts.as_slice() {
        [h, m, s] => {
            let h = h.parse::<f64>().unwrap_or(0.0);
            let m = m.parse::<f64>().unwrap_or(0.0);
            let s = s.parse::<f64>().unwrap_or(0.0);
            (h * 3600.0 + m * 60.0 + s).max(0.0)
        }
        [m, s] => {
            let m = m.parse::<f64>().unwrap_or(0.0);
            let s = s.parse::<f64>().unwrap_or(0.0);
            (m * 60.0 + s).max(0.0)
        }
        [s] => s.parse::<f64>().unwrap_or(0.0).max(0.0),
        _ => 0.0,
    }
}

fn ends_with_any(s: &str, chars: &[char]) -> bool {
    s.chars().last().is_some_and(|c| chars.contains(&c))
}

/// Split a segment into YouTube-friendly subtitle cues using word-level timestamps when
/// available, or proportional character-based splitting otherwise.
pub fn split_long_segment(
    start: f64,
    end: f64,
    text: &str,
    max_chars_per_line: usize,
    max_duration: f64,
    words: Option<&[WordTimestamp]>,
    pause_threshold: f64,
) -> Vec<SubtitleCue> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let max_chars = max_chars_per_line.clamp(15, 120);
    let max_dur = max_duration.clamp(1.5, 20.0);
    let duration = (end - start).max(0.1);

    // 1. Word-level timestamp splitting (preferred for YouTube accuracy)
    if let Some(word_list) = words {
        let extracted: Vec<(&str, f64, f64)> = word_list
            .iter()
            .filter_map(|w| {
                let wt = w.word.trim();
                if wt.is_empty() {
                    None
                } else {
                    Some((wt, w.start.max(0.0), w.end.max(w.start.max(0.0))))
                }
            })
            .collect();

        if !extracted.is_empty() {
            let mut cues: Vec<SubtitleCue> = Vec::new();
            let mut chunk_words: Vec<&str> = Vec::new();
            let mut chunk_len: usize = 0;
            let mut chunk_start = extracted[0].1;
            let mut chunk_end = extracted[0].2;

            for &(w_text, w_start, w_end) in &extracted {
                let w_chars = w_text.chars().count();
                let added_len = w_chars + usize::from(!chunk_words.is_empty());
                let potential_len = chunk_len + added_len;
                let potential_dur = w_end - chunk_start;
                let pause_gap = if chunk_words.is_empty() {
                    0.0
                } else {
                    w_start - chunk_end
                };
                let prev_word = chunk_words.last().copied().unwrap_or("");

                let exceeds_chars = !chunk_words.is_empty() && potential_len > max_chars;
                let exceeds_dur = !chunk_words.is_empty() && potential_dur > max_dur;
                let natural_pause_break = chunk_words.len() >= 2
                    && pause_gap >= pause_threshold
                    && (chunk_len as f64) >= (max_chars as f64) * 0.35;
                let punct_break = !chunk_words.is_empty()
                    && (ends_with_any(prev_word, SENTENCE_END_PUNCT)
                        || (ends_with_any(prev_word, CLAUSE_PUNCT)
                            && (chunk_len as f64) >= (max_chars as f64) * 0.5));

                if exceeds_chars || exceeds_dur || natural_pause_break || punct_break {
                    cues.push(SubtitleCue::new(
                        cues.len() + 1,
                        chunk_start,
                        chunk_end.max(chunk_start + 0.2),
                        chunk_words.join(" "),
                    ));
                    chunk_words.clear();
                    chunk_words.push(w_text);
                    chunk_len = w_chars;
                    chunk_start = w_start;
                    chunk_end = w_end;
                } else {
                    chunk_words.push(w_text);
                    chunk_len = potential_len;
                    chunk_end = chunk_end.max(w_end);
                }
            }

            if !chunk_words.is_empty() {
                cues.push(SubtitleCue::new(
                    cues.len() + 1,
                    chunk_start,
                    chunk_end.max(chunk_start + 0.2),
                    chunk_words.join(" "),
                ));
            }
            return cues;
        }
    }

    // 2. Proportional character-based fallback
    let char_count = trimmed.chars().count();
    if char_count <= max_chars && duration <= max_dur {
        return vec![SubtitleCue::new(1, start, end, trimmed)];
    }

    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.is_empty() {
        return Vec::new();
    }

    let min_chunks_for_dur = (duration / max_dur.max(0.5)).ceil().max(1.0) as usize;
    let effective_max_chars = if min_chunks_for_dur > 1 {
        let target = ((char_count as f64) / (min_chunks_for_dur as f64)).ceil() as usize;
        max_chars.min(target.max(10))
    } else {
        max_chars
    };

    let mut text_chunks: Vec<String> = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    let mut current_len: usize = 0;

    for word in tokens {
        let w_len = word.chars().count();
        let added = w_len + usize::from(!current.is_empty());
        if !current.is_empty() && current_len + added > effective_max_chars {
            text_chunks.push(current.join(" "));
            current.clear();
            current.push(word);
            current_len = w_len;
        } else {
            current.push(word);
            current_len += added;
        }
    }
    if !current.is_empty() {
        text_chunks.push(current.join(" "));
    }

    let total_chars: usize = text_chunks.iter().map(|c| c.chars().count()).sum::<usize>().max(1);
    let mut cues = Vec::with_capacity(text_chunks.len());
    let mut cursor = start;
    let last_idx = text_chunks.len().saturating_sub(1);

    for (i, chunk) in text_chunks.into_iter().enumerate() {
        let chunk_end = if i == last_idx {
            end
        } else {
            let ratio = (chunk.chars().count() as f64) / (total_chars as f64);
            (cursor + duration * ratio).min(end)
        };
        cues.push(SubtitleCue::new(
            i + 1,
            cursor,
            chunk_end.max(cursor + 0.05),
            chunk,
        ));
        cursor = chunk_end;
    }

    cues
}

/// Normalize cues for YouTube: sequential 1-based numbering, minimum display duration where room
/// permits, and strictly non-overlapping timestamps.
pub fn normalize_cues_for_youtube(
    cues: &[SubtitleCue],
    min_duration: f64,
    enforce_no_overlap: bool,
) -> Vec<SubtitleCue> {
    if cues.is_empty() {
        return Vec::new();
    }

    let mut normalized: Vec<SubtitleCue> = Vec::with_capacity(cues.len());
    for cue in cues {
        let text = cue.text.trim();
        if text.is_empty() {
            continue;
        }
        let start = cue.start.max(0.0);
        let end = cue.end.max(start + 0.1);
        normalized.push(SubtitleCue::new(normalized.len() + 1, start, end, text));
    }

    for i in 0..normalized.len() {
        let next_start = normalized.get(i + 1).map(|c| c.start);

        if normalized[i].end - normalized[i].start < min_duration {
            let target_end = normalized[i].start + min_duration;
            if let Some(ns) = next_start {
                let capped = target_end.min((ns - 0.02).max(normalized[i].start + 0.1));
                normalized[i].end = round3(capped);
            } else {
                normalized[i].end = round3(target_end);
            }
        }

        if enforce_no_overlap {
            if let Some(ns) = next_start {
                if normalized[i].end > ns {
                    if ns > normalized[i].start + 0.1 {
                        normalized[i].end = round3(ns - 0.01);
                    } else {
                        let shifted = round3(normalized[i].end + 0.01);
                        normalized[i + 1].start = shifted;
                        if normalized[i + 1].end <= shifted {
                            normalized[i + 1].end = round3(shifted + min_duration);
                        }
                    }
                }
            }
        }

        normalized[i].id = i + 1;
        normalized[i].refresh_formatted();
    }

    normalized
}

fn apply_rtl_mark(text: &str, use_rtl_mark: bool) -> String {
    let cleaned = text.trim();
    if !use_rtl_mark || cleaned.is_empty() {
        return cleaned.to_string();
    }
    cleaned
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            if line.starts_with(RLM) {
                line.to_string()
            } else {
                format!("{RLM}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn cues_to_srt(cues: &[SubtitleCue], use_rtl_mark: bool) -> String {
    if cues.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(cues.len() * 64);
    for (i, cue) in cues.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let s = format_timestamp_srt(cue.start);
        let e = format_timestamp_srt(cue.end);
        let body = apply_rtl_mark(&cue.text, use_rtl_mark);
        out.push_str(&format!("{}\n{} --> {}\n{}\n", i + 1, s, e, body));
    }
    out
}

pub fn cues_to_vtt(cues: &[SubtitleCue], use_rtl_mark: bool) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for (i, cue) in cues.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let s = format_timestamp_vtt(cue.start);
        let e = format_timestamp_vtt(cue.end);
        let body = apply_rtl_mark(&cue.text, use_rtl_mark);
        out.push_str(&format!("{}\n{} --> {}\n{}\n", i + 1, s, e, body));
    }
    out
}

pub fn cues_to_txt(cues: &[SubtitleCue]) -> String {
    let lines: Vec<String> = cues
        .iter()
        .map(|c| c.text.trim().replace(RLM, ""))
        .filter(|s| !s.is_empty())
        .collect();
    if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    }
}

pub fn parse_srt(srt_text: &str) -> Vec<SubtitleCue> {
    let cleaned = srt_text.trim_start_matches('\u{FEFF}').trim();
    if cleaned.is_empty() {
        return Vec::new();
    }

    let mut cues = Vec::new();
    let mut current_block: Vec<&str> = Vec::new();

    let flush_block = |block: &[&str], out: &mut Vec<SubtitleCue>| {
        if block.is_empty() {
            return;
        }
        // Find the timing line containing "-->" within the first 3 lines
        let mut timing_idx = None;
        for (idx, line) in block.iter().take(3).enumerate() {
            if line.contains("-->") {
                timing_idx = Some(idx);
                break;
            }
        }
        let Some(t_idx) = timing_idx else { return };
        let timing_line = block[t_idx];
        let Some((lhs, rhs)) = timing_line.split_once("-->") else {
            return;
        };
        let start = parse_timestamp(lhs.trim());
        // VTT may have cue settings after the end timestamp, take first whitespace token
        let end_token = rhs.trim().split_whitespace().next().unwrap_or("");
        let end = parse_timestamp(end_token);
        let text = block[t_idx + 1..]
            .join("\n")
            .trim()
            .replace(RLM, "");

        out.push(SubtitleCue::new(out.len() + 1, start, end, text));
    };

    for line in cleaned.lines() {
        if line.trim().is_empty() {
            flush_block(&current_block, &mut cues);
            current_block.clear();
        } else {
            current_block.push(line);
        }
    }
    flush_block(&current_block, &mut cues);

    cues
}

/// If `dest_path` already exists and `overwrite` is false, returns a non-colliding
/// versioned path like `video_v2.srt`, `video_v3.srt`, etc.
pub fn resolve_versioned_path(dest_path: &Path, overwrite: bool) -> PathBuf {
    if overwrite || !dest_path.exists() {
        return dest_path.to_path_buf();
    }

    let parent = dest_path.parent().unwrap_or_else(|| Path::new("."));
    let stem = dest_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitles");
    let ext = dest_path.extension().and_then(|s| s.to_str()).unwrap_or("srt");

    // Strip existing _vN suffix if present
    let base_stem = strip_version_suffix(stem);
    let mut version = 2u32;
    loop {
        let candidate = parent.join(format!("{base_stem}_v{version}.{ext}"));
        if !candidate.exists() {
            return candidate;
        }
        version += 1;
    }
}

fn strip_version_suffix(stem: &str) -> &str {
    if let Some(pos) = stem.rfind("_v") {
        let tail = &stem[pos + 2..];
        if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) {
            return &stem[..pos];
        }
    }
    stem
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_timestamps_without_rollover_bugs() {
        assert_eq!(format_timestamp_srt(0.0), "00:00:00,000");
        assert_eq!(format_timestamp_srt(59.9999), "00:01:00,000");
        assert_eq!(format_timestamp_vtt(3661.25), "01:01:01.250");
        assert!((parse_timestamp("01:01:01,250") - 3661.25).abs() < 1e-6);
    }

    #[test]
    fn splits_arabic_words_at_pause_and_punctuation() {
        let words = vec![
            WordTimestamp { word: "السلام".into(), start: 0.0, end: 0.4 },
            WordTimestamp { word: "عليكم".into(), start: 0.45, end: 0.9 },
            WordTimestamp { word: "ورحمة".into(), start: 0.95, end: 1.4 },
            WordTimestamp { word: "الله.".into(), start: 1.45, end: 1.9 },
            WordTimestamp { word: "كي".into(), start: 2.5, end: 2.8 },
            WordTimestamp { word: "دايرين".into(), start: 2.85, end: 3.4 },
            WordTimestamp { word: "بزاف".into(), start: 3.45, end: 3.9 },
        ];
        let cues = split_long_segment(0.0, 3.9, "السلام عليكم ورحمة الله. كي دايرين بزاف", 42, 5.0, Some(&words), 0.45);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].text, "السلام عليكم ورحمة الله.");
        assert_eq!(cues[1].text, "كي دايرين بزاف");
    }

    #[test]
    fn normalizes_overlaps_for_youtube() {
        let raw = vec![
            SubtitleCue::new(1, 0.0, 3.0, "السطر الأول"),
            SubtitleCue::new(2, 2.5, 4.0, "السطر الثاني"),
            SubtitleCue::new(3, 4.0, 4.2, "قصير"),
        ];
        let norm = normalize_cues_for_youtube(&raw, 0.8, true);
        assert_eq!(norm.len(), 3);
        assert!(norm[0].end <= norm[1].start);
        assert!((norm[2].end - norm[2].start) >= 0.8 - 1e-6);
    }

    #[test]
    fn embeds_rlm_and_roundtrips_srt() {
        let cues = vec![SubtitleCue::new(1, 1.0, 3.5, "مرحبا YouTube!")];
        let srt = cues_to_srt(&cues, true);
        assert!(srt.contains(&format!("{RLM}مرحبا YouTube!")));
        let parsed = parse_srt(&srt);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].text, "مرحبا YouTube!");
    }

    #[test]
    fn resolves_versioned_paths_safely() {
        let tmp = std::env::temp_dir().join(format!("subcraft_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let p = tmp.join("video.srt");
        std::fs::write(&p, "test").unwrap();
        let v2 = resolve_versioned_path(&p, false);
        assert_eq!(v2.file_name().unwrap(), "video_v2.srt");
        std::fs::write(&v2, "test2").unwrap();
        let v3 = resolve_versioned_path(&v2, false);
        assert_eq!(v3.file_name().unwrap(), "video_v3.srt");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
