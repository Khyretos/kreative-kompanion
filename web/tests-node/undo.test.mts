import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// UNDO-01: the message box's own undo list, core/undo.ts (the pure part).
const out = await build({
  entryPoints: [new URL("../src/core/undo.ts", import.meta.url).pathname],
  bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent",
});
const { UndoStack } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);

const snap = (v: string) => ({ v, a: v.length, b: v.length });

test("typing in one go is one step, and Undo goes back to what was there before", () => {
  const u = new UndoStack(snap(""));
  u.record(snap("h"), "type", 0, true);
  u.record(snap("he"), "type", 100, true);
  u.record(snap("hel"), "type", 200, true);
  assert.equal(u.undo()?.v, "", "the whole burst goes in one Undo");
  assert.equal(u.canUndo, false);
  assert.equal(u.redo()?.v, "hel");
});

test("a pause, a different kind of edit or a word break starts a new step", () => {
  const u = new UndoStack(snap(""));
  u.record(snap("one"), "type", 0, true);
  u.record(snap("one two"), "type", 5000, true); // a pause
  u.record(snap("one tw"), "delete", 5100, true); // another kind
  u.record(snap("one tw "), "type", 5200, false); // a space ends the word
  assert.deepEqual([u.undo()?.v, u.undo()?.v, u.undo()?.v, u.undo()?.v], ["one tw", "one two", "one", ""]);
});

test("a selection deleted in one go is one step and Undo brings all of it back", () => {
  const u = new UndoStack(snap("hello brave new world"));
  u.record(snap(""), "delete", 10, false);
  assert.equal(u.undo()?.v, "hello brave new world");
  assert.equal(u.redo()?.v, "");
});

test("a new edit after Undo ends the redo list", () => {
  const u = new UndoStack(snap(""));
  u.record(snap("a"), "other", 0, false);
  u.record(snap("ab"), "other", 1, false);
  u.undo();
  assert.equal(u.canRedo, true);
  u.record(snap("ac"), "other", 2, false);
  assert.equal(u.canRedo, false);
  assert.equal(u.undo()?.v, "a");
});

test("only the caret moving keeps the same state, with the new caret", () => {
  const u = new UndoStack(snap("abc"));
  u.record({ v: "abc", a: 1, b: 1 }, "other", 0, false);
  assert.equal(u.canUndo, false);
  assert.equal(u.current.a, 1);
});

test("reset starts over, and the list is capped", () => {
  const u = new UndoStack(snap(""));
  u.record(snap("x"), "other", 0, false);
  u.reset(snap("draft"));
  assert.equal(u.canUndo, false);
  assert.equal(u.current.v, "draft");
  for (let i = 0; i < 500; i++) u.record(snap(`s${i}`), "other", i, false);
  let steps = 0;
  while (u.undo()) steps++;
  assert.ok(steps <= 200 && steps >= 150, `kept ${steps} steps`);
});
