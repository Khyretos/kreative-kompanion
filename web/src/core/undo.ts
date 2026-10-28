// UNDO-01: undo and redo for the message box that do not depend on the browser's own undo list. That list is cut
// whenever a script writes the field (a draft that comes back, a dictation, a slash command, a long paste turned
// into a file) and some webviews (the desktop app's) do not bind Ctrl+Z at all. The box keeps its own list of
// states instead: every edit is a state, typing in one go is one state, and Ctrl+Z / Ctrl+Y walk through them.

export interface Snap {
  /** The whole text. */
  v: string;
  /** Where the selection was after the edit. */
  a: number;
  b: number;
}

/** What the next edit may join: typing letters one after another is one undo step, a deleted selection or a paste is its own. */
export type Kind = "type" | "delete" | "other";

const MAX = 200;

export class UndoStack {
  private states: Snap[];
  private at = 0;
  private lastKind: Kind | undefined;
  private lastTime = 0;

  constructor(first: Snap) {
    this.states = [first];
  }

  /** The state the box is in now, as far as this list knows. */
  get current(): Snap {
    return this.states[this.at]!;
  }

  get canUndo(): boolean {
    return this.at > 0;
  }

  get canRedo(): boolean {
    return this.at < this.states.length - 1;
  }

  /** Starts over from `first` (a draft was loaded, the message was sent). */
  reset(first: Snap): void {
    this.states = [first];
    this.at = 0;
    this.lastKind = undefined;
  }

  /**
   * An edit happened: the box now holds `snap`. `join` is true when it continues what the last edit started
   * (same kind, a moment later, no word break), so a burst of typing is one step.
   */
  record(snap: Snap, kind: Kind, now: number, join: boolean): void {
    if (snap.v === this.current.v) {
      // Same text: only the caret moved. Keep it with the state so Undo lands where the user was.
      this.states[this.at] = { ...this.current, a: snap.a, b: snap.b };
      return;
    }
    this.states.length = this.at + 1; // a new edit ends the redo list
    const same = join && kind !== "other" && kind === this.lastKind && now - this.lastTime < 1000 && this.at > 0;
    if (same) this.states[this.at] = snap;
    else {
      this.states.push(snap);
      this.at = this.states.length - 1;
      if (this.states.length > MAX) {
        this.states.shift();
        this.at--;
      }
    }
    this.lastKind = kind;
    this.lastTime = now;
  }

  undo(): Snap | undefined {
    if (!this.canUndo) return undefined;
    this.at--;
    this.lastKind = undefined;
    return this.current;
  }

  redo(): Snap | undefined {
    if (!this.canRedo) return undefined;
    this.at++;
    this.lastKind = undefined;
    return this.current;
  }
}

const snapOf = (ta: HTMLTextAreaElement): Snap => ({ v: ta.value, a: ta.selectionStart, b: ta.selectionEnd });

/** Which kind of edit an InputEvent was (programmatic input events have no type: another kind). */
function kindOf(inputType: string): Kind {
  if (inputType === "insertText" || inputType === "insertCompositionText") return "type";
  if (inputType === "deleteContentBackward" || inputType === "deleteContentForward") return "delete";
  return "other";
}

/**
 * Gives a textarea its own undo and redo (Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z, and Cmd on a Mac; also the browser's own
 * "undo" from a context menu or a phone). `after` runs once a state is put back, to redraw what depends on the text.
 * Returns `reset`: call it when the text is replaced as a whole (a draft loaded, the message sent).
 */
export function attachUndo(ta: HTMLTextAreaElement, after: () => void): { reset: () => void } {
  const stack = new UndoStack(snapOf(ta));
  let joinable = true; // false when the selection was not collapsed before the edit (typing over it is its own step)
  let applying = false;

  const put = (s: Snap | undefined): void => {
    if (!s) return;
    applying = true; // the input event `after` sends is not a new edit
    try {
      ta.value = s.v;
      ta.setSelectionRange(s.a, s.b);
      after();
    } finally {
      applying = false;
    }
  };

  ta.addEventListener("beforeinput", (ev) => {
    const type = (ev as InputEvent).inputType;
    if (type === "historyUndo") { ev.preventDefault(); put(stack.undo()); return; }
    if (type === "historyRedo") { ev.preventDefault(); put(stack.redo()); return; }
    joinable = ta.selectionStart === ta.selectionEnd && !/^\s$/.test((ev as InputEvent).data ?? "");
  });
  ta.addEventListener("input", (ev) => {
    if (applying) return;
    stack.record(snapOf(ta), kindOf((ev as InputEvent).inputType ?? ""), Date.now(), joinable);
    joinable = true;
  });
  ta.addEventListener("keydown", (ev) => {
    if (!(ev.ctrlKey || ev.metaKey) || ev.altKey || ev.isComposing) return;
    const k = ev.key.toLowerCase();
    if (k === "z" && !ev.shiftKey) { ev.preventDefault(); put(stack.undo()); }
    else if (k === "y" || (k === "z" && ev.shiftKey)) { ev.preventDefault(); put(stack.redo()); }
  });
  return { reset: () => stack.reset(snapOf(ta)) };
}
