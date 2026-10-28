import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// FONTS: which Nerd Fonts glyph a file name gets, views/nerd.ts (written by tools/gen-fonts.py).
const out = await build({
  entryPoints: [new URL("../src/views/nerd.ts", import.meta.url).pathname],
  bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent",
});
const { fileGlyph, NF } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);

test("a known extension has its own glyph, upper or lower case, in any folder", () => {
  assert.notEqual(fileGlyph("a.rs"), fileGlyph("a.py"));
  assert.equal(fileGlyph("a.RS"), fileGlyph("a.rs"));
  assert.equal(fileGlyph("/home/me/src/proc.rs"), fileGlyph("proc.rs"));
  assert.equal(fileGlyph("C:\\work\\main.ts"), fileGlyph("main.ts"));
  assert.notEqual(fileGlyph("a.rs"), NF.file);
});

test("whole names win over the extension: Dockerfile, .gitignore, Cargo.lock", () => {
  assert.notEqual(fileGlyph("deploy/Dockerfile"), NF.file);
  assert.notEqual(fileGlyph(".gitignore"), NF.file);
  assert.equal(fileGlyph("Cargo.lock"), fileGlyph("yarn.lock"));
});

test("an unknown extension, or none, is a plain file", () => {
  assert.equal(fileGlyph("a.qqqq"), NF.file);
  assert.equal(fileGlyph("README"), NF.file);
  assert.equal(fileGlyph(""), NF.file);
});

test("a glyph is one private-use character", () => {
  for (const g of Object.values(NF) as string[]) {
    assert.equal([...g].length, 1);
    assert.ok((g.codePointAt(0) ?? 0) >= 0xe000);
  }
});
