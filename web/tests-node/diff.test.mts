import test from "node:test";
import assert from "node:assert/strict";
import { parsePatch } from "../src/core/diff.ts";

// REVIEW-01: git's patch as files, pieces and numbered lines, core/diff.ts.
const lines = (f: { hunks: { lines: { kind: string; old: number | null; new: number | null; text: string }[] }[] }, i = 0) =>
  f.hunks[i].lines.map((l) => `${l.kind} ${l.old ?? "-"} ${l.new ?? "-"} ${l.text}`);

test("a changed file: numbers on both sides, counts, the heading of the piece", () => {
  const [f, ...rest] = parsePatch(`diff --git a/src/a.ts b/src/a.ts
index 1111111..2222222 100644
--- a/src/a.ts
+++ b/src/a.ts
@@ -10,4 +10,5 @@ function run() {
 one
-two
+2
+two and a half
 three
\u0020
@@ -40 +41 @@
-x
+y
`);
  assert.equal(rest.length, 0);
  assert.deepEqual({ path: f.path, kind: f.kind, binary: f.binary, added: f.added, removed: f.removed }, { path: "src/a.ts", kind: "changed", binary: false, added: 3, removed: 2 });
  assert.equal(f.hunks[0].heading, "function run() {");
  assert.deepEqual(lines(f), ["same 10 10 one", "del 11 - two", "add - 11 2", "add - 12 two and a half", "same 12 13 three", "same 13 14 "]);
  assert.equal(f.hunks[1].heading, "");
  assert.deepEqual(lines(f, 1), ["del 40 - x", "add - 41 y"]);
});

test("lines that look like headers inside a piece are lines", () => {
  const [f, g] = parsePatch(`diff --git a/q.sql b/q.sql
index 1..2 100644
--- a/q.sql
+++ b/q.sql
@@ -1,2 +1,2 @@
--- old comment
-diff --git a/x b/x
+++ new
+@@ -1 +1 @@
diff --git a/z.txt b/z.txt
index 1..2 100644
--- a/z.txt
+++ b/z.txt
@@ -1 +1 @@
-a
+b
`);
  assert.deepEqual(lines(f), ["del 1 - -- old comment", "del 2 - diff --git a/x b/x", "add - 1 ++ new", "add - 2 @@ -1 +1 @@"]);
  assert.equal(g.path, "z.txt");
});

test("new, removed, renamed, binary and empty files", () => {
  const files = parsePatch(`diff --git a/new file.md b/new file.md
new file mode 100644
index 0000000..1111111
--- /dev/null
+++ b/new file.md\t
@@ -0,0 +1 @@
+hello
\\ No newline at end of file
diff --git a/gone.txt b/gone.txt
deleted file mode 100644
index 1111111..0000000
--- a/gone.txt
+++ /dev/null
@@ -1 +0,0 @@
-bye
diff --git a/old/name.ts b/new/name.ts
similarity index 100%
rename from old/name.ts
rename to new/name.ts
diff --git a/art/hero.png b/art/hero.png
new file mode 100644
index 0000000..2222222
Binary files /dev/null and b/art/hero.png differ
diff --git a/empty dir/.keep b/empty dir/.keep
new file mode 100644
index 0000000..e69de29
diff --git "a/caf\\303\\251 \\"x\\".txt" "b/caf\\303\\251 \\"x\\".txt"
index 1..2 100644
--- "a/caf\\303\\251 \\"x\\".txt"
+++ "b/caf\\303\\251 \\"x\\".txt"
@@ -1 +1 @@
-a
+b
`);
  assert.deepEqual(files.map((f) => [f.path, f.kind, f.binary, f.added, f.removed, f.oldPath ?? ""]), [
    ["new file.md", "added", false, 1, 0, ""],
    ["gone.txt", "removed", false, 0, 1, ""],
    ["new/name.ts", "renamed", false, 0, 0, "old/name.ts"],
    ["art/hero.png", "added", true, 0, 0, ""],
    ["empty dir/.keep", "added", false, 0, 0, ""],
    ['café "x".txt', "changed", false, 1, 1, ""],
  ]);
  assert.deepEqual(lines(files[0]), ["add - 1 hello"]);
});

test("nothing, and a patch that was cut off in the middle", () => {
  assert.deepEqual(parsePatch(""), []);
  const [f] = parsePatch("diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,3 +1,3 @@\n one\n+tw");
  assert.deepEqual(lines(f), ["same 1 1 one", "add - 2 tw"]);
});

test("a carriage return at the end of a line does not show", () => {
  const [f] = parsePatch("diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-a\r\n+b\r\n");
  assert.deepEqual(lines(f), ["del 1 - a", "add - 1 b"]);
});
