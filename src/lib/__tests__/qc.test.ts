import { describe, expect, it } from 'vitest';
import { evaluateCueQc, planFixOverlaps, summarizeQc } from '../qc';
import { hydrateCue } from '../srt';

describe('Subtitle QC Engine', () => {
  it('detects CPS, long line, short duration, and overlaps accurately', () => {
    const cues = [
      hydrateCue({ start: 0.0, end: 2.0, text: 'مرحبا بكم في هذا الفيديو الرائع' }, 0), // 31 chars / 2s = 15.5 CPS -> ok
      hydrateCue({ start: 1.5, end: 2.1, text: 'هذا نص سريع جداً يتجاوز عشرين حرف في الثانية الواحدة' }, 1), // overlap on #1 + too long + too fast + too short
    ];

    const m0 = evaluateCueQc(cues[0], cues[1], 42);
    expect(m0.hasOverlap).toBe(true);
    expect(m0.isTooFast).toBe(false);
    expect(m0.isTooLong).toBe(false);

    const m1 = evaluateCueQc(cues[1], undefined, 42);
    expect(m1.isTooLong).toBe(true);
    expect(m1.isTooFast).toBe(true);
    expect(m1.isTooShort).toBe(true);

    const summary = summarizeQc(cues, 42);
    expect(summary.overlapCount).toBe(1);
    expect(summary.tooFastCount).toBe(1);
    expect(summary.tooLongCount).toBe(1);
    expect(summary.tooShortCount).toBe(1);
    expect(summary.totalIssues).toBe(2);
  });

  it('plans non-overlapping batch fixes cleanly', () => {
    const cues = [
      hydrateCue({ start: 0.0, end: 3.0, text: 'أول' }, 0),
      hydrateCue({ start: 2.4, end: 4.0, text: 'ثاني' }, 1),
      hydrateCue({ start: 4.1, end: 6.0, text: 'ثالث' }, 2),
    ];

    const changes = planFixOverlaps(cues);
    expect(changes.length).toBe(1);
    expect(changes[0].index).toBe(0);
    expect(changes[0].nextEnd).toBeCloseTo(2.39, 3);
  });
});
