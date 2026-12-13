import { formatSeconds } from './srt';
import type { Cue } from './types';

export interface TextEditChange {
  uid: string;
  index: number;
  prevText: string;
  nextText: string;
}

export interface TimeEditChange {
  uid: string;
  index: number;
  prevStart: number;
  prevEnd: number;
  nextStart: number;
  nextEnd: number;
}

export type UndoCommand =
  | {
      type: 'text_edit';
      uid: string;
      index: number;
      prevText: string;
      nextText: string;
      timestamp: number;
    }
  | {
      type: 'time_edit';
      uid: string;
      index: number;
      prevStart: number;
      prevEnd: number;
      nextStart: number;
      nextEnd: number;
    }
  | {
      type: 'splice';
      index: number;
      removed: Cue[];
      inserted: Cue[];
    }
  | {
      type: 'batch_text';
      changes: TextEditChange[];
    }
  | {
      type: 'batch_time';
      changes: TimeEditChange[];
    }
  | {
      type: 'replace_all';
      prevCues: Cue[];
      nextCues: Cue[];
    };

export const TEXT_COALESCE_WINDOW_MS = 650;
export const MAX_UNDO_DEPTH = 100;

export function cloneCueShallow(c: Cue): Cue {
  return {
    uid: c.uid,
    id: c.id,
    start: c.start,
    end: c.end,
    start_formatted: c.start_formatted,
    end_formatted: c.end_formatted,
    text: c.text,
  };
}

export class UndoHistory {
  undoStack: UndoCommand[] = [];
  redoStack: UndoCommand[] = [];
  private coalescingBroken = false;

  get canUndo(): boolean {
    return this.undoStack.length > 0;
  }

  get canRedo(): boolean {
    return this.redoStack.length > 0;
  }

  clear(): void {
    this.undoStack = [];
    this.redoStack = [];
    this.coalescingBroken = false;
  }

  /** Call on blur / focus switch so the next edit in the same cue starts a fresh undo step. */
  breakCoalescing(): void {
    this.coalescingBroken = true;
  }

  push(cmd: UndoCommand): void {
    if (cmd.type === 'text_edit' && !this.coalescingBroken && this.undoStack.length > 0) {
      const top = this.undoStack[this.undoStack.length - 1];
      if (
        top.type === 'text_edit' &&
        top.uid === cmd.uid &&
        cmd.timestamp - top.timestamp <= TEXT_COALESCE_WINDOW_MS
      ) {
        top.nextText = cmd.nextText;
        top.timestamp = cmd.timestamp;
        this.redoStack = [];
        return;
      }
    }

    this.coalescingBroken = false;
    this.undoStack.push(cmd);
    if (this.undoStack.length > MAX_UNDO_DEPTH) {
      this.undoStack.shift();
    }
    this.redoStack = [];
  }

  /** Applies the inverse of the top undo command in-place on `cues`. Returns true if applied. */
  undo(cues: Cue[]): { applied: boolean; replacedAll?: Cue[]; structureChanged?: boolean; focusUid?: string } {
    const cmd = this.undoStack.pop();
    if (!cmd) return { applied: false };
    this.coalescingBroken = true;
    this.redoStack.push(cmd);
    return applyCommand(cues, cmd, 'undo');
  }

  /** Re-applies the top redo command in-place on `cues`. Returns true if applied. */
  redo(cues: Cue[]): { applied: boolean; replacedAll?: Cue[]; structureChanged?: boolean; focusUid?: string } {
    const cmd = this.redoStack.pop();
    if (!cmd) return { applied: false };
    this.coalescingBroken = true;
    this.undoStack.push(cmd);
    return applyCommand(cues, cmd, 'redo');
  }
}

function findCueIndex(cues: Cue[], uid: string, hintIndex: number): number {
  if (hintIndex >= 0 && hintIndex < cues.length && cues[hintIndex].uid === uid) {
    return hintIndex;
  }
  return cues.findIndex((c) => c.uid === uid);
}

function syncDisplayIds(cues: Cue[], startFrom = 0): void {
  for (let i = startFrom; i < cues.length; i++) {
    cues[i].id = i + 1;
  }
}

function applyCommand(
  cues: Cue[],
  cmd: UndoCommand,
  direction: 'undo' | 'redo'
): { applied: boolean; replacedAll?: Cue[]; structureChanged?: boolean; focusUid?: string } {
  const isUndo = direction === 'undo';

  switch (cmd.type) {
    case 'text_edit': {
      const idx = findCueIndex(cues, cmd.uid, cmd.index);
      if (idx === -1) return { applied: false };
      cues[idx].text = isUndo ? cmd.prevText : cmd.nextText;
      return { applied: true, focusUid: cmd.uid };
    }

    case 'time_edit': {
      const idx = findCueIndex(cues, cmd.uid, cmd.index);
      if (idx === -1) return { applied: false };
      const start = isUndo ? cmd.prevStart : cmd.nextStart;
      const end = isUndo ? cmd.prevEnd : cmd.nextEnd;
      cues[idx].start = start;
      cues[idx].end = end;
      cues[idx].start_formatted = formatSeconds(start);
      cues[idx].end_formatted = formatSeconds(end);
      return { applied: true, focusUid: cmd.uid };
    }

    case 'splice': {
      if (isUndo) {
        cues.splice(cmd.index, cmd.inserted.length, ...cmd.removed.map(cloneCueShallow));
      } else {
        cues.splice(cmd.index, cmd.removed.length, ...cmd.inserted.map(cloneCueShallow));
      }
      syncDisplayIds(cues, cmd.index);
      const focusTarget = cues[Math.min(cmd.index, cues.length - 1)];
      return { applied: true, structureChanged: true, focusUid: focusTarget?.uid };
    }

    case 'batch_text': {
      for (let i = 0; i < cmd.changes.length; i++) {
        const ch = cmd.changes[i];
        const idx = findCueIndex(cues, ch.uid, ch.index);
        if (idx !== -1) {
          cues[idx].text = isUndo ? ch.prevText : ch.nextText;
        }
      }
      return { applied: true };
    }

    case 'batch_time': {
      for (let i = 0; i < cmd.changes.length; i++) {
        const ch = cmd.changes[i];
        const idx = findCueIndex(cues, ch.uid, ch.index);
        if (idx !== -1) {
          const start = isUndo ? ch.prevStart : ch.nextStart;
          const end = isUndo ? ch.prevEnd : ch.nextEnd;
          cues[idx].start = start;
          cues[idx].end = end;
          cues[idx].start_formatted = formatSeconds(start);
          cues[idx].end_formatted = formatSeconds(end);
        }
      }
      return { applied: true };
    }

    case 'replace_all': {
      const next = (isUndo ? cmd.prevCues : cmd.nextCues).map(cloneCueShallow);
      syncDisplayIds(next, 0);
      return { applied: true, replacedAll: next, focusUid: next[0]?.uid };
    }
  }
}
