import { describe, expect, it } from 'vitest';
import { formatSeconds, hydrateCue, makeCueUid } from '../srt';
import { cloneCueShallow, UndoHistory } from '../undo';

describe('Lightweight delta Undo/Redo history', () => {
  it('coalesces rapid typing on the same cue and breaks on blur or cue switch', () => {
    const cues = [
      hydrateCue({ start: 0, end: 2, text: 'hello' }, 0),
      hydrateCue({ start: 2, end: 4, text: 'world' }, 1),
    ];
    const history = new UndoHistory();

    // Rapid typing within 650ms window coalesces into a single undo entry
    cues[0].text = 'hello!';
    history.push({
      type: 'text_edit',
      uid: cues[0].uid,
      index: 0,
      prevText: 'hello',
      nextText: 'hello!',
      timestamp: 1000,
    });

    cues[0].text = 'hello!!';
    history.push({
      type: 'text_edit',
      uid: cues[0].uid,
      index: 0,
      prevText: 'hello!',
      nextText: 'hello!!',
      timestamp: 1200,
    });

    expect(history.undoStack).toHaveLength(1);

    // Explicit blur breaks coalescing
    history.breakCoalescing();
    cues[0].text = 'hello!!!';
    history.push({
      type: 'text_edit',
      uid: cues[0].uid,
      index: 0,
      prevText: 'hello!!',
      nextText: 'hello!!!',
      timestamp: 1300,
    });
    expect(history.undoStack).toHaveLength(2);

    history.undo(cues);
    expect(cues[0].text).toBe('hello!!');
    history.undo(cues);
    expect(cues[0].text).toBe('hello');

    history.redo(cues);
    expect(cues[0].text).toBe('hello!!');
    history.redo(cues);
    expect(cues[0].text).toBe('hello!!!');
  });

  it('undoes and redoes split/delete splices while keeping stable UIDs & 1-based IDs', () => {
    const cues = [
      hydrateCue({ start: 0, end: 4, text: 'first second' }, 0),
      hydrateCue({ start: 4, end: 6, text: 'third' }, 1),
    ];
    const originalSecondUid = cues[1].uid;
    const history = new UndoHistory();

    // Simulate splitting cue 0 into two cues
    const removed = [cloneCueShallow(cues[0])];
    cues[0].end = 2;
    cues[0].end_formatted = formatSeconds(2);
    cues[0].text = 'first';
    const newCue = {
      uid: makeCueUid(),
      id: 2,
      start: 2,
      end: 4,
      start_formatted: formatSeconds(2),
      end_formatted: formatSeconds(4),
      text: 'second',
    };
    cues.splice(1, 0, newCue);
    cues[2].id = 3;

    history.push({
      type: 'splice',
      index: 0,
      removed,
      inserted: [cloneCueShallow(cues[0]), cloneCueShallow(newCue)],
    });

    expect(cues).toHaveLength(3);
    expect(cues[2].uid).toBe(originalSecondUid);
    expect(cues[2].id).toBe(3);

    history.undo(cues);
    expect(cues).toHaveLength(2);
    expect(cues[0].text).toBe('first second');
    expect(cues[1].uid).toBe(originalSecondUid);
    expect(cues[1].id).toBe(2);

    history.redo(cues);
    expect(cues).toHaveLength(3);
    expect(cues[1].text).toBe('second');
    expect(cues[2].id).toBe(3);
  });

  it('undoes and redoes batch_time shifts atomically', () => {
    const cues = [
      hydrateCue({ start: 1, end: 2, text: 'a' }, 0),
      hydrateCue({ start: 3, end: 4, text: 'b' }, 1),
    ];
    const history = new UndoHistory();

    history.push({
      type: 'batch_time',
      changes: [
        { uid: cues[0].uid, index: 0, prevStart: 1, prevEnd: 2, nextStart: 2, nextEnd: 3 },
        { uid: cues[1].uid, index: 1, prevStart: 3, prevEnd: 4, nextStart: 4, nextEnd: 5 },
      ],
    });
    cues[0].start = 2;
    cues[0].end = 3;
    cues[1].start = 4;
    cues[1].end = 5;

    history.undo(cues);
    expect(cues[0].start).toBe(1);
    expect(cues[1].end).toBe(4);
    expect(cues[0].start_formatted).toBe('00:00:01,000');

    history.redo(cues);
    expect(cues[0].start).toBe(2);
    expect(cues[1].end).toBe(5);
  });
});
