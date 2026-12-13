import { roundMs } from './srt';
import type { Cue } from './types';
import type { TimeEditChange } from './undo';

export const MAX_RECOMMENDED_CPS = 20;
export const WARN_CPS = 17;
export const MIN_RECOMMENDED_DURATION = 0.8;

export interface CueQcMetrics {
  charCount: number;
  duration: number;
  cps: number;
  isTooLong: boolean;
  isTooFast: boolean;
  isWarnFast: boolean;
  isTooShort: boolean;
  hasOverlap: boolean;
  hasAnyIssue: boolean;
}

export interface QcSummary {
  totalIssues: number;
  overlapCount: number;
  tooFastCount: number;
  tooLongCount: number;
  tooShortCount: number;
  issueIndexSet: Set<number>;
}

/**
 * Evaluate subtitle quality control metrics for a single cue.
 */
export function evaluateCueQc(
  cue: Cue,
  nextCue: Cue | undefined,
  maxChars: number,
  maxCps = MAX_RECOMMENDED_CPS
): CueQcMetrics {
  const trimmed = cue.text.trim();
  const charCount = trimmed.length;
  const duration = Math.max(0, cue.end - cue.start);
  const cps = duration > 0.05 ? charCount / duration : charCount > 0 ? 99 : 0;
  const isTooLong = charCount > maxChars;
  const isTooFast = cps > maxCps;
  const isWarnFast = !isTooFast && cps > WARN_CPS;
  const isTooShort = duration < MIN_RECOMMENDED_DURATION - 1e-6;
  const hasOverlap = Boolean(nextCue && cue.end > nextCue.start + 0.001);
  const hasAnyIssue = isTooLong || isTooFast || isTooShort || hasOverlap;

  return {
    charCount,
    duration,
    cps,
    isTooLong,
    isTooFast,
    isWarnFast,
    isTooShort,
    hasOverlap,
    hasAnyIssue,
  };
}

/**
 * Fast O(n) QC summary across 5,000+ cues.
 */
export function summarizeQc(cues: readonly Cue[], maxChars: number): QcSummary {
  let overlapCount = 0;
  let tooFastCount = 0;
  let tooLongCount = 0;
  let tooShortCount = 0;
  const issueIndexSet = new Set<number>();

  for (let i = 0; i < cues.length; i++) {
    const m = evaluateCueQc(cues[i], cues[i + 1], maxChars);
    if (m.hasOverlap) overlapCount += 1;
    if (m.isTooFast) tooFastCount += 1;
    if (m.isTooLong) tooLongCount += 1;
    if (m.isTooShort) tooShortCount += 1;
    if (m.hasAnyIssue) issueIndexSet.add(i);
  }

  return {
    totalIssues: issueIndexSet.size,
    overlapCount,
    tooFastCount,
    tooLongCount,
    tooShortCount,
    issueIndexSet,
  };
}

/**
 * Plan deterministic non-overlapping timing fixes across all cues as a batch Undo change list.
 */
export function planFixOverlaps(cues: readonly Cue[], gapSec = 0.01): TimeEditChange[] {
  if (cues.length < 2) return [];
  const changes: TimeEditChange[] = [];
  const workingStarts = cues.map((c) => c.start);
  const workingEnds = cues.map((c) => c.end);

  for (let i = 0; i < cues.length - 1; i++) {
    const curStart = workingStarts[i];
    let curEnd = workingEnds[i];
    let nextStart = workingStarts[i + 1];
    let nextEnd = workingEnds[i + 1];

    if (curEnd > nextStart) {
      if (nextStart > curStart + 0.15) {
        curEnd = roundMs(nextStart - gapSec);
        workingEnds[i] = curEnd;
      } else {
        nextStart = roundMs(curEnd + gapSec);
        workingStarts[i + 1] = nextStart;
        if (nextEnd <= nextStart + 0.2) {
          nextEnd = roundMs(nextStart + MIN_RECOMMENDED_DURATION);
          workingEnds[i + 1] = nextEnd;
        }
      }
    }
  }

  for (let i = 0; i < cues.length; i++) {
    const c = cues[i];
    if (
      Math.abs(workingStarts[i] - c.start) > 1e-4 ||
      Math.abs(workingEnds[i] - c.end) > 1e-4
    ) {
      changes.push({
        uid: c.uid,
        index: i,
        prevStart: c.start,
        prevEnd: c.end,
        nextStart: workingStarts[i],
        nextEnd: workingEnds[i],
      });
    }
  }

  return changes;
}
