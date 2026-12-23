import { describe, expect, it } from 'vitest';
import {
  computeRangeShiftPreview,
  findActiveCueIndex,
  findFirstVisibleCueIndex,
  formatPlayerTime,
  formatSeconds,
  hydrateCue,
  parseDeltaSeconds,
  parseSrtToCues,
  parseTime,
  resolveRangeBounds,
  serializeCuesToSrt,
} from '../srt';

describe('SRT formatting, parsing, binary search & range shift', () => {
  it('formats and parses timestamps accurately', () => {
    expect(formatSeconds(0)).toBe('00:00:00,000');
    expect(formatSeconds(3723.456)).toBe('01:02:03,456');
    expect(parseTime('01:02:03,456')).toBeCloseTo(3723.456, 3);
    expect(parseTime('00:00:12.500')).toBeCloseTo(12.5, 3);
    expect(formatPlayerTime(65)).toBe('01:05');
    expect(formatPlayerTime(3661)).toBe('01:01:01');
  });

  it('round-trips multi-line Arabic SRT cues with and without RLM', () => {
    const cues = [
      hydrateCue({ start: 0.5, end: 2.25, text: 'أهلاً بكم في الفيديو\nالنهاردة هنتكلم عن الأداء' }, 0),
      hydrateCue({ start: 2.5, end: 5.0, text: 'صافي كلشي مزيان!' }, 1),
    ];

    const srtPlain = serializeCuesToSrt(cues, false);
    expect(srtPlain).toContain('00:00:00,500 --> 00:00:02,250');

    const srtRtl = serializeCuesToSrt(cues, true);
    expect(srtRtl).toContain('\u200fأهلاً بكم في الفيديو\n\u200fالنهاردة هنتكلم عن الأداء');

    // Parsing strips RLM cleanly and preserves CRLF/BOM inputs
    const parsed = parseSrtToCues('\uFEFF' + srtRtl.replace(/\n/g, '\r\n'));
    expect(parsed).toHaveLength(2);
    expect(parsed[0].text).toBe('أهلاً بكم في الفيديو\nالنهاردة هنتكلم عن الأداء');
    expect(parsed[1].start).toBeCloseTo(2.5, 3);
    expect(parsed[1].end).toBeCloseTo(5.0, 3);
    expect(parsed[0].uid).not.toBe(parsed[1].uid);
  });

  it('finds active cues via O(log n) binary search including slight overlaps', () => {
    const cues = [
      hydrateCue({ start: 1.0, end: 3.0, text: 'one' }, 0),
      hydrateCue({ start: 2.8, end: 5.0, text: 'two' }, 1),
      hydrateCue({ start: 6.0, end: 8.0, text: 'three' }, 2),
      hydrateCue({ start: 10.0, end: 12.0, text: 'four' }, 3),
    ];

    expect(findActiveCueIndex(cues, 0.2)).toBe(-1);
    expect(findActiveCueIndex(cues, 1.5)).toBe(0);
    expect(findActiveCueIndex(cues, 2.9)).toBe(1);
    expect(findActiveCueIndex(cues, 5.5)).toBe(-1);
    expect(findActiveCueIndex(cues, 7.0)).toBe(2);
    expect(findActiveCueIndex(cues, 12.0)).toBe(3);
    expect(findActiveCueIndex(cues, 15.0)).toBe(-1);

    // Visible-window lower bound includes cues overlapping windowStart
    expect(findFirstVisibleCueIndex(cues, 0)).toBe(0);
    expect(findFirstVisibleCueIndex(cues, 2.5)).toBe(0);
    expect(findFirstVisibleCueIndex(cues, 2.9)).toBe(0);
    expect(findFirstVisibleCueIndex(cues, 5.5)).toBe(1);
    expect(findFirstVisibleCueIndex(cues, 7.0)).toBe(2);
    expect(findFirstVisibleCueIndex(cues, 20.0)).toBe(3);
  });

  it('parses delta strings and computes range bounds & overlap warnings', () => {
    expect(parseDeltaSeconds('500ms')).toBe(0.5);
    expect(parseDeltaSeconds('-0.25s')).toBe(-0.25);
    expect(parseDeltaSeconds('0')).toBeNull();
    expect(parseDeltaSeconds('abc')).toBeNull();

    expect(resolveRangeBounds(100, '', '')).toBeNull();
    expect(resolveRangeBounds(100, '10', '')).toEqual({ from: 10, to: 100, count: 91 });
    expect(resolveRangeBounds(100, '20', '10')).toEqual({ from: 10, to: 20, count: 11 });

    const cues = [
      hydrateCue({ start: 0, end: 2, text: 'a' }, 0),
      hydrateCue({ start: 2.5, end: 4, text: 'b' }, 1),
      hydrateCue({ start: 4.5, end: 6, text: 'c' }, 2),
    ];

    const preview = computeRangeShiftPreview(cues, '2', '2', '-1s');
    expect(preview.ready).toBe(true);
    if (preview.ready) {
      expect(preview.overlap).toBe(true);
      expect(preview.before).toBe(2.5);
      expect(preview.after).toBe(1.5);
    }

    const safePreview = computeRangeShiftPreview(cues, '2', '2', '200ms');
    expect(safePreview.ready).toBe(true);
    if (safePreview.ready) {
      expect(safePreview.overlap).toBe(false);
    }
  });
});
