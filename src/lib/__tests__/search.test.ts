import { describe, expect, it } from 'vitest';
import { computeFindReplaceStats, filterCueIndices, planReplaceAll } from '../search';
import { hydrateCue } from '../srt';

describe('Arabic-aware Find & Replace and cue filtering', () => {
  const cues = [
    hydrateCue({ start: 0, end: 2, text: 'مرحبا يا جماعة، مرحبا بكم في القاهرة' }, 0),
    hydrateCue({ start: 2, end: 4, text: 'ترحيب ومرحباين غير مطابقة لكلمة كاملة' }, 1),
    hydrateCue({ start: 4, end: 6, text: 'Hello world and hello $1 regex (test)' }, 2),
  ];

  it('counts matches with Arabic-aware whole-word boundaries', () => {
    const partial = computeFindReplaceStats(cues, 'مرحبا', false, false);
    expect(partial).toEqual({ matches: 3, cues: 2 });

    const whole = computeFindReplaceStats(cues, 'مرحبا', false, true);
    expect(whole).toEqual({ matches: 2, cues: 1 });
  });

  it('honors case-sensitivity and escapes regex metacharacters + literal replacement', () => {
    const insensitive = computeFindReplaceStats(cues, 'hello', false, false);
    expect(insensitive).toEqual({ matches: 2, cues: 1 });

    const sensitive = computeFindReplaceStats(cues, 'Hello', true, false);
    expect(sensitive).toEqual({ matches: 1, cues: 1 });

    const plan = planReplaceAll(cues, '(test)', '$1_literal', false, false);
    expect(plan.totalMatches).toBe(1);
    expect(plan.changes[0].nextText).toBe('Hello world and hello $1 regex $1_literal');
  });

  it('filters cue indices case-insensitively', () => {
    expect(filterCueIndices(cues, '')).toEqual([0, 1, 2]);
    expect(filterCueIndices(cues, 'القاهرة')).toEqual([0]);
    expect(filterCueIndices(cues, 'HELLO')).toEqual([2]);
  });
});
