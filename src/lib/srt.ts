import type { Cue, RangeBounds, RangeShiftPreview, SerializedCue } from './types';

let uidSeq = 0;

export function makeCueUid(): string {
  uidSeq += 1;
  return `c_${uidSeq.toString(36)}`;
}

export function formatSeconds(sec: number): string {
  const totalMs = Math.round(Math.max(0, Number(sec) || 0) * 1000);
  const ms = totalMs % 1000;
  const totalSecs = (totalMs - ms) / 1000;
  const s = totalSecs % 60;
  const totalMins = (totalSecs - s) / 60;
  const m = totalMins % 60;
  const h = (totalMins - m) / 60;
  const hh = h < 10 ? `0${h}` : `${h}`;
  const mm = m < 10 ? `0${m}` : `${m}`;
  const ss = s < 10 ? `0${s}` : `${s}`;
  const mmm = ms < 10 ? `00${ms}` : ms < 100 ? `0${ms}` : `${ms}`;
  return `${hh}:${mm}:${ss},${mmm}`;
}

export function parseTime(str: string): number {
  const clean = String(str || '').trim().replace(',', '.');
  const p = clean.split(':');
  if (p.length === 3) {
    const h = parseFloat(p[0]) || 0;
    const m = parseFloat(p[1]) || 0;
    const s = parseFloat(p[2]) || 0;
    return Math.max(0, h * 3600 + m * 60 + s);
  }
  return 0;
}

export function formatPlayerTime(sec: number): string {
  const totalSecs = Math.max(0, Math.floor(Number(sec) || 0));
  const s = totalSecs % 60;
  const m = Math.floor(totalSecs / 60) % 60;
  const h = Math.floor(totalSecs / 3600);
  const pad = (n: number) => String(n).padStart(2, '0');
  return h > 0 ? `${pad(h)}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

export function formatBytes(bytes: number): string {
  if (!bytes) return '0 B';
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB'];
  const i = Math.min(sizes.length - 1, Math.floor(Math.log(bytes) / Math.log(k)));
  return `${parseFloat((bytes / Math.pow(k, i)).toFixed(2))} ${sizes[i]}`;
}

export function hydrateCue(raw: Partial<SerializedCue> & { start: number; end: number; text: string }, index: number): Cue {
  const start = Number(raw.start) || 0;
  const end = Number(raw.end) || 0;
  return {
    uid: makeCueUid(),
    id: index + 1,
    start,
    end,
    start_formatted: raw.start_formatted || formatSeconds(start),
    end_formatted: raw.end_formatted || formatSeconds(end),
    text: String(raw.text ?? ''),
  };
}

export function serializeCuesForStorage(cues: readonly Cue[]): SerializedCue[] {
  const out = new Array<SerializedCue>(cues.length);
  for (let i = 0; i < cues.length; i++) {
    const c = cues[i];
    out[i] = {
      id: i + 1,
      start: c.start,
      end: c.end,
      start_formatted: c.start_formatted || formatSeconds(c.start),
      end_formatted: c.end_formatted || formatSeconds(c.end),
      text: c.text,
    };
  }
  return out;
}

/**
 * Fast O(n) SRT serialization using pre-sized array join.
 * Generates 5,000 cues in ~1–2ms.
 */
export function serializeCuesToSrt(cues: readonly Cue[], useRtlMark = false): string {
  if (cues.length === 0) return '';
  const parts = new Array<string>(cues.length);
  const rlm = useRtlMark ? '\u200f' : '';

  for (let i = 0; i < cues.length; i++) {
    const c = cues[i];
    const s = c.start_formatted || formatSeconds(c.start);
    const e = c.end_formatted || formatSeconds(c.end);
    let body = c.text.trim();
    if (rlm) {
      body = body
        .split('\n')
        .map((line) => rlm + line.trim())
        .join('\n');
    }
    parts[i] = `${i + 1}\n${s} --> ${e}\n${body}`;
  }
  return parts.join('\n\n');
}

const SRT_TIMING_RE = /^(\d{1,2}:\d{2}:\d{2}[,.]\d{1,3})\s*-->\s*(\d{1,2}:\d{2}:\d{2}[,.]\d{1,3})/;

/**
 * Fast line-based SRT parser (handles CRLF, BOM, optional numeric indices, and multi-line cues).
 * Parses 5,000 cues in ~3–5ms without regex backtracking across huge strings.
 */
export function parseSrtToCues(rawText: string): Cue[] {
  const cleaned = rawText.replace(/^\uFEFF/, '').trim();
  if (!cleaned) return [];

  const blocks = cleaned.split(/\r?\n[ \t]*\r?\n+/);
  const parsed: Cue[] = [];

  for (let i = 0; i < blocks.length; i++) {
    const block = blocks[i].trim();
    if (!block) continue;

    const lines = block.split(/\r?\n/);
    let timingLineIdx = -1;
    let timingMatch: RegExpExecArray | null = null;

    // Usually line 1 (after cue number), or line 0 if index was omitted
    const maxProbe = Math.min(lines.length, 3);
    for (let j = 0; j < maxProbe; j++) {
      const m = SRT_TIMING_RE.exec(lines[j].trim());
      if (m) {
        timingLineIdx = j;
        timingMatch = m;
        break;
      }
    }

    if (!timingMatch || timingLineIdx === -1) continue;

    const start = parseTime(timingMatch[1]);
    const end = parseTime(timingMatch[2]);
    const text = lines
      .slice(timingLineIdx + 1)
      .join('\n')
      .trim()
      .replace(/\u200f/g, '');

    parsed.push({
      uid: makeCueUid(),
      id: parsed.length + 1,
      start,
      end,
      start_formatted: formatSeconds(start),
      end_formatted: formatSeconds(end),
      text,
    });
  }

  return parsed;
}

/**
 * O(log n) binary search for the cue containing `timeSec` (start <= timeSec <= end).
 * Falls back to a small neighborhood scan around the pivot in case adjacent cues slightly overlap.
 */
export function findActiveCueIndex(cues: readonly Cue[], timeSec: number): number {
  const n = cues.length;
  if (n === 0) return -1;

  let lo = 0;
  let hi = n - 1;
  let candidate = -1;

  while (lo <= hi) {
    const mid = (lo + hi) >>> 1;
    if (cues[mid].start <= timeSec) {
      candidate = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }

  if (candidate === -1) return -1;

  if (timeSec <= cues[candidate].end) {
    return candidate;
  }

  // Handle minor overlapping cues immediately preceding the candidate
  const scanBack = Math.max(0, candidate - 4);
  for (let i = candidate - 1; i >= scanBack; i--) {
    if (timeSec >= cues[i].start && timeSec <= cues[i].end) {
      return i;
    }
  }

  return -1;
}

/**
 * O(log n) lower bound for the first cue that could intersect `[windowStart, +inf)`.
 * Steps back a few cues to remain safe if adjacent cues slightly overlap.
 */
export function findFirstVisibleCueIndex(cues: readonly Cue[], windowStart: number): number {
  const n = cues.length;
  if (n === 0) return 0;

  let lo = 0;
  let hi = n;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (cues[mid].start < windowStart) {
      lo = mid + 1;
    } else {
      hi = mid;
    }
  }

  // Step back slightly to include cues that started before windowStart and extend into it
  let idx = Math.max(0, lo - 1);
  let steps = 0;
  while (idx > 0 && steps < 8 && cues[idx - 1].end >= windowStart) {
    idx -= 1;
    steps += 1;
  }
  return idx;
}

export function roundMs(sec: number): number {
  return Math.round(sec * 1000) / 1000;
}

export function parseDeltaSeconds(value: unknown): number | null {
  if (value === null || value === undefined) return null;
  const raw = String(value).trim().toLowerCase().replace(',', '.');
  if (!raw) return null;
  const m = raw.match(/^([+-]?(?:\d+(?:\.\d+)?|\.\d+))\s*(ms|s)?$/);
  if (!m) return null;
  let secs = parseFloat(m[1]);
  if (!Number.isFinite(secs)) return null;
  if (m[2] === 'ms') secs /= 1000;
  if (Math.abs(secs) < 1e-9) return null;
  return roundMs(secs);
}

export function resolveRangeBounds(
  totalCues: number,
  rangeFrom: string | number,
  rangeTo: string | number
): RangeBounds | null {
  if (totalCues <= 0) return null;

  const parseId = (v: string | number): number | 'empty' | null => {
    const s = String(v ?? '').trim();
    if (s === '') return 'empty';
    const n = Math.round(Number(s));
    if (!Number.isFinite(n)) return null;
    return Math.min(totalCues, Math.max(1, n));
  };

  let from = parseId(rangeFrom);
  let to = parseId(rangeTo);
  if (from === null || to === null) return null;
  if (from === 'empty' && to === 'empty') return null;
  if (from === 'empty') from = 1;
  if (to === 'empty') to = totalCues;
  if (from > to) {
    const t = from;
    from = to;
    to = t;
  }
  return { from, to, count: to - from + 1 };
}

export function computeRangeShiftPreview(
  cues: readonly Cue[],
  rangeFrom: string | number,
  rangeTo: string | number,
  rangeDelta: string
): RangeShiftPreview {
  const delta = parseDeltaSeconds(rangeDelta);
  const bounds = resolveRangeBounds(cues.length, rangeFrom, rangeTo);
  if (!bounds) {
    return { ready: false, error: cues.length ? 'invalid-range' : 'no-cues' };
  }
  if (delta === null) {
    return { ready: false, error: 'invalid-delta', bounds };
  }

  const first = cues[bounds.from - 1];
  const last = cues[bounds.to - 1];
  if (!first || !last) {
    return { ready: false, error: 'invalid-range' };
  }

  const newStart = Math.max(0, roundMs(first.start + delta));
  const prev = bounds.from > 1 ? cues[bounds.from - 2] : undefined;
  const next = bounds.to < cues.length ? cues[bounds.to] : undefined;

  let overlap = false;
  if (delta > 0 && next && newStart >= 0) {
    overlap = last.end + delta > next.start;
  } else if (delta < 0 && prev) {
    overlap = first.start + delta < prev.end;
  }

  return {
    ready: true,
    bounds,
    delta,
    before: first.start,
    after: newStart,
    overlap,
  };
}
