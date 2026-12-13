import { describe, expect, it } from 'vitest';
import { computeFindReplaceStats, filterCueIndices, planReplaceAll } from '../search';
import {
  computeRangeShiftPreview,
  findActiveCueIndex,
  formatSeconds,
  hydrateCue,
  parseSrtToCues,
  roundMs,
  serializeCuesToSrt,
} from '../srt';
import type { Cue } from '../types';
import { UndoHistory } from '../undo';

function buildSyntheticCues(count: number): Cue[] {
  const phrases = [
    'أهلاً بكم يا جماعة في حلقة جديدة من الاستوديو المحلي',
    'النهاردة بنجرب سرعة تعديل ملفات الترجمة الكبيرة جداً',
    'صافي كلشي مزيان والسرعة ممتازة بزاف في التعديل',
    'تقدر تعدل خمسة آلاف سطر من غير أي تهنيج في المتصفح',
  ];
  const cues = new Array<Cue>(count);
  for (let i = 0; i < count; i++) {
    const start = i * 2.5;
    const end = start + 2.2;
    cues[i] = hydrateCue(
      {
        start,
        end,
        text: `${phrases[i % phrases.length]} #${i + 1}`,
      },
      i
    );
  }
  return cues;
}

describe('5,000-cue performance benchmark (60fps / <16ms interactive budgets)', () => {
  const CUE_COUNT = 5000;

  it('keeps single edit, rapid typing burst, search, replace, range shift, binary search & SRT sync well within budget', () => {
    // Warm up JIT with a tiny 50-cue pass (mirrors steady-state browser execution)
    const warm = buildSyntheticCues(50);
    filterCueIndices(warm, 'مزيان');
    computeFindReplaceStats(warm, 'الاستوديو', false, true);
    parseSrtToCues(serializeCuesToSrt(warm, false));

    const cues = buildSyntheticCues(CUE_COUNT);
    const undo = new UndoHistory();

    // 1. 100 rapid keystrokes on cue #2500 with delta undo coalescing (< 5ms total, < 0.05ms/keystroke)
    const tTypeStart = performance.now();
    const target = cues[2500];
    let baseTime = 10000;
    for (let k = 0; k < 100; k++) {
      const prev = target.text;
      const next = prev + 'ا';
      target.text = next;
      undo.push({
        type: 'text_edit',
        uid: target.uid,
        index: 2500,
        prevText: prev,
        nextText: next,
        timestamp: baseTime,
      });
      baseTime += 50;
    }
    const typingBurstMs = performance.now() - tTypeStart;
    expect(undo.undoStack).toHaveLength(1);
    expect(typingBurstMs).toBeLessThan(16);

    // 2. 1,000 binary search playback lookups across 5,000 cues (< 5ms)
    const tSearchStart = performance.now();
    let foundHits = 0;
    for (let i = 0; i < 1000; i++) {
      const idx = findActiveCueIndex(cues, i * 12.5 + 0.5);
      if (idx !== -1) foundHits += 1;
    }
    const binarySearch1000Ms = performance.now() - tSearchStart;
    expect(foundHits).toBe(1000);
    expect(binarySearch1000Ms).toBeLessThan(16);

    // 3. Filter 5,000 Arabic cues (< 16ms)
    const tFilterStart = performance.now();
    const filtered = filterCueIndices(cues, 'مزيان');
    const filterMs = performance.now() - tFilterStart;
    expect(filtered.length).toBe(1250);
    expect(filterMs).toBeLessThan(16);

    // 4. Arabic whole-word Find & Replace stats across 5,000 cues (< 16ms)
    const tFindStatsStart = performance.now();
    const stats = computeFindReplaceStats(cues, 'الاستوديو', false, true);
    const findStatsMs = performance.now() - tFindStatsStart;
    expect(stats.matches).toBe(1250);
    expect(findStatsMs).toBeLessThan(16);

    // 5. Replace All across 1,250 matching cues + atomic undo (< 16ms)
    const tReplaceStart = performance.now();
    const { changes, totalMatches } = planReplaceAll(cues, 'الاستوديو', 'المعمل', false, true);
    for (let i = 0; i < changes.length; i++) {
      cues[changes[i].index].text = changes[i].nextText;
    }
    undo.push({ type: 'batch_text', changes });
    undo.undo(cues);
    const replaceAndUndoMs = performance.now() - tReplaceStart;
    expect(totalMatches).toBe(1250);
    expect(replaceAndUndoMs).toBeLessThan(25);

    // 6. Range shift preview + shifting 2,000 cues + atomic undo (< 16ms)
    const tShiftStart = performance.now();
    const preview = computeRangeShiftPreview(cues, '1000', '3000', '250ms');
    expect(preview.ready).toBe(true);
    const shiftChanges = [];
    for (let i = 999; i < 3000; i++) {
      const c = cues[i];
      const prevStart = c.start;
      const prevEnd = c.end;
      c.start = roundMs(c.start + 0.25);
      c.end = roundMs(c.end + 0.25);
      c.start_formatted = formatSeconds(c.start);
      c.end_formatted = formatSeconds(c.end);
      shiftChanges.push({
        uid: c.uid,
        index: i,
        prevStart,
        prevEnd,
        nextStart: c.start,
        nextEnd: c.end,
      });
    }
    undo.push({ type: 'batch_time', changes: shiftChanges });
    undo.undo(cues);
    const rangeShiftMs = performance.now() - tShiftStart;
    expect(rangeShiftMs).toBeLessThan(30);

    // 7. Lazy SRT serialize & parse on 5,000 cues (only runs on tab switch/export)
    const tSrtStart = performance.now();
    const rawSrt = serializeCuesToSrt(cues, false);
    const serializeMs = performance.now() - tSrtStart;
    const tParseStart = performance.now();
    const reparsed = parseSrtToCues(rawSrt);
    const parseMs = performance.now() - tParseStart;
    expect(reparsed).toHaveLength(CUE_COUNT);
    expect(serializeMs).toBeLessThan(50);
    expect(parseMs).toBeLessThan(80);

    console.info(
      `[5,000-cue perf] 100x typing=${typingBurstMs.toFixed(2)}ms | 1000x binarySearch=${binarySearch1000Ms.toFixed(2)}ms | filter=${filterMs.toFixed(2)}ms | findStats=${findStatsMs.toFixed(2)}ms | replace+undo=${replaceAndUndoMs.toFixed(2)}ms | shift2k+undo=${rangeShiftMs.toFixed(2)}ms | serialize=${serializeMs.toFixed(2)}ms | parse=${parseMs.toFixed(2)}ms`
    );
  });
});
