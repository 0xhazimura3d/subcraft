import type { Cue } from './types';

const WORD_CHAR_RE = /[\p{L}\p{N}_]/u;

export function escapeRegexLiteral(str: string): string {
  return String(str).replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

export function compileFindRegex(query: string, caseSensitive: boolean): RegExp | null {
  if (!query) return null;
  const flags = 'g' + (caseSensitive ? '' : 'i');
  const escaped = escapeRegexLiteral(query);
  try {
    return new RegExp(escaped, flags + 'u');
  } catch {
    return new RegExp(escaped, flags);
  }
}

export function isWholeWordMatch(text: string, start: number, end: number): boolean {
  const before = start > 0 ? text.charAt(start - 1) : '';
  const after = end < text.length ? text.charAt(end) : '';
  return !WORD_CHAR_RE.test(before) && !WORD_CHAR_RE.test(after);
}

export interface MatchRange {
  start: number;
  end: number;
}

export function findMatchRangesWithRegex(
  text: string,
  re: RegExp,
  wholeWord: boolean
): MatchRange[] {
  if (!text) return [];
  re.lastIndex = 0;
  const ranges: MatchRange[] = [];
  let m: RegExpExecArray | null;
  while ((m = re.exec(text)) !== null) {
    const start = m.index;
    const end = start + m[0].length;
    if (!wholeWord || isWholeWordMatch(text, start, end)) {
      ranges.push({ start, end });
    }
    if (m[0].length === 0) re.lastIndex += 1;
  }
  return ranges;
}

export interface FindReplaceStats {
  matches: number;
  cues: number;
}

export function computeFindReplaceStats(
  cues: readonly Cue[],
  query: string,
  caseSensitive: boolean,
  wholeWord: boolean
): FindReplaceStats {
  const re = compileFindRegex(query, caseSensitive);
  if (!re) return { matches: 0, cues: 0 };

  let matches = 0;
  let matchedCues = 0;
  for (let i = 0; i < cues.length; i++) {
    const text = cues[i].text;
    if (!text) continue;
    const ranges = findMatchRangesWithRegex(text, re, wholeWord);
    if (ranges.length > 0) {
      matches += ranges.length;
      matchedCues += 1;
    }
  }
  return { matches, cues: matchedCues };
}

export interface TextReplaceChange {
  uid: string;
  index: number;
  prevText: string;
  nextText: string;
}

export function planReplaceAll(
  cues: readonly Cue[],
  query: string,
  replacement: string,
  caseSensitive: boolean,
  wholeWord: boolean
): { changes: TextReplaceChange[]; totalMatches: number; touchedCues: number } {
  const re = compileFindRegex(query, caseSensitive);
  if (!re) return { changes: [], totalMatches: 0, touchedCues: 0 };

  const changes: TextReplaceChange[] = [];
  let totalMatches = 0;

  for (let i = 0; i < cues.length; i++) {
    const cue = cues[i];
    const ranges = findMatchRangesWithRegex(cue.text, re, wholeWord);
    if (ranges.length === 0) continue;

    let rebuilt = '';
    let cursor = 0;
    for (let j = 0; j < ranges.length; j++) {
      const r = ranges[j];
      rebuilt += cue.text.slice(cursor, r.start) + replacement;
      cursor = r.end;
    }
    rebuilt += cue.text.slice(cursor);

    changes.push({
      uid: cue.uid,
      index: i,
      prevText: cue.text,
      nextText: rebuilt,
    });
    totalMatches += ranges.length;
  }

  return { changes, totalMatches, touchedCues: changes.length };
}

export function filterCueIndices(cues: readonly Cue[], query: string): number[] {
  const q = query.trim().toLowerCase();
  if (!q) {
    const all = new Array<number>(cues.length);
    for (let i = 0; i < cues.length; i++) all[i] = i;
    return all;
  }
  const matched: number[] = [];
  for (let i = 0; i < cues.length; i++) {
    if (cues[i].text.toLowerCase().includes(q)) {
      matched.push(i);
    }
  }
  return matched;
}
