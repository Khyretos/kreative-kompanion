// REVIEW-01: the reviewer quotes a line; this finds it in the changes.
import { test } from "node:test";
import assert from "node:assert/strict";
import { placeNotes } from "../src/core/notes.ts";
import { parsePatch } from "../src/core/diff.ts";

const files = parsePatch(`diff --git a/src/a.py b/src/a.py
--- a/src/a.py
+++ b/src/a.py
@@ -1,4 +1,5 @@
 def total(prices):
-    return 0
+    x = 1
+    return sum(prices)
 
 same = 1
diff --git a/src/b.py b/src/b.py
--- a/src/b.py
+++ b/src/b.py
@@ -7,2 +7,3 @@
 same = 1
+    x = 1
 end = 2
`);
const place = (n: object) => { const { file, side, line } = placeNotes(files, [{ text: "t", ...n }])[0]; return [file, side, line]; };

test("a quoted line is found in its file, on the new side first", () => {
  assert.deepEqual(place({ file: "src/a.py", quote: "return sum(prices)" }), ["src/a.py", "new", 3]);
  assert.deepEqual(place({ file: "src/a.py", quote: "same = 1" }), ["src/a.py", "new", 5]);
  assert.deepEqual(place({ file: "src/a.py", quote: "return 0" }), ["src/a.py", "old", 2]);
});

test("spaces and a copied plus or minus do not matter", () => {
  assert.deepEqual(place({ file: "src/a.py", quote: "+    return   sum(prices) " }), ["src/a.py", "new", 3]);
  assert.deepEqual(place({ file: "src/a.py", quote: "-    return 0" }), ["src/a.py", "old", 2]);
});

test("the file may be written shorter or longer", () => {
  assert.deepEqual(place({ file: "b.py", quote: "end = 2" }), ["src/b.py", "new", 9]);
  assert.deepEqual(place({ file: "/home/ada/app/src/b.py", quote: "end = 2" }), ["src/b.py", "new", 9]);
  assert.deepEqual(place({ file: "xb.py", quote: "end = 2" }), ["xb.py", undefined, undefined]);
});

test("without a file the line must stand in one place only", () => {
  assert.deepEqual(place({ quote: "end = 2" }), ["src/b.py", "new", 9]);
  assert.deepEqual(place({ quote: "x = 1" }), [undefined, undefined, undefined]);
});

test("what cannot be found keeps its file and its text, in the same order", () => {
  assert.deepEqual(place({ file: "src/a.py", quote: "never there" }), ["src/a.py", undefined, undefined]);
  assert.deepEqual(place({ file: "src/a.py", quote: "" }), ["src/a.py", undefined, undefined]);
  assert.deepEqual(place({ file: "src/a.py" }), ["src/a.py", undefined, undefined]);
  assert.deepEqual(place({}), [undefined, undefined, undefined]);
  assert.deepEqual(placeNotes(files, [{ text: "one" }, { text: "two", file: "b.py", quote: "end = 2" }]).map((n) => n.text), ["one", "two"]);
  assert.deepEqual(placeNotes([], [{ text: "one", quote: "end = 2" }]).map((n) => n.line), [undefined]);
});

test("a line that stands in the file more than once is not guessed", () => {
  const twice = parsePatch("diff --git a/c.rs b/c.rs\n--- a/c.rs\n+++ b/c.rs\n@@ -1,3 +1,5 @@\n fn a() {\n+    Ok(())\n }\n+    Ok(())\n+    Err(1)\n }\n");
  const at = (quote: string) => placeNotes(twice, [{ text: "t", file: "c.rs", quote }])[0];
  assert.deepEqual([at("Ok(())").file, at("Ok(())").line], ["c.rs", undefined]);
  assert.equal(at("Err(1)").line, 5);
});
