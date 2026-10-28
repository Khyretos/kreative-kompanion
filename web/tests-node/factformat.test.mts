import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// FACT-CARD: how a fact's value is shown, core/factformat.ts.
const out = await build({
  entryPoints: [new URL("../src/core/factformat.ts", import.meta.url).pathname],
  bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent",
});
const { shapeOf, shapeLabel, peekOf, guessLang } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);

const type = (v: string, kind = "text") => shapeOf(v, kind).type;
const lang = (v: string, kind = "other") => { const s = shapeOf(v, kind); return s.type === "code" ? s.lang : s.type; };

test("a link, a path and a place keep their own look", () => {
  assert.deepEqual(shapeOf("https://kk-engine.kreative-kompas.com/docs", "url"), { type: "link", url: "https://kk-engine.kreative-kompas.com/docs" });
  assert.equal(type("https://example.com/a?b=1", "text"), "link", "a bare address is a link whatever its kind");
  assert.equal(type("/home/kees/projects/kk-engine", "path"), "path");
  assert.equal(type("Tonight 01:00, the A770 is free", "location"), "path");
  assert.equal(type("see https://example.com for more", "text"), "plain", "an address inside words is not a link");
});

test("a fenced block is code in the language it names, or in the one it looks like", () => {
  assert.deepEqual(shapeOf("```python\nimport bpy\nbpy.ops.mesh.primitive_monkey_add()\n```", "other"), { type: "code", lang: "python", text: "import bpy\nbpy.ops.mesh.primitive_monkey_add()" });
  assert.equal(lang("```\nSELECT id FROM chats WHERE user_id = 1;\n```"), "sql");
  assert.equal(lang("```\nno idea what this is\n```"), "text");
  // Fences inside other text are Markdown.
  assert.equal(type("Run this:\n```bash\nls\n```\nthen that."), "markdown");
});

test("code with no fence is found by what it looks like", () => {
  assert.equal(lang('{"fps": 24, "res": [1920, 1080]}'), "json");
  assert.equal(lang("[1, 2, 3]"), "json");
  assert.equal(lang("{not json}"), "plain");
  assert.equal(lang("cmake --build build -j8"), "bash");
  assert.equal(lang("git status"), "bash");
  assert.equal(lang("docker compose up -d --no-deps kompanion\ndocker logs -f kompanion"), "bash");
  assert.equal(lang("# rebuild\ncd /srv/app\n  && make"), "bash", "comments and continuation lines belong to the script");
  assert.equal(lang("services:\n  web:\n    image: nginx\n    ports:\n      - 80:80"), "yaml");
  assert.equal(lang("[server]\nport = 8080\nhost = \"0.0.0.0\""), "toml");
  assert.equal(lang("port = 8080\nhost = 1"), "toml");
  assert.equal(lang("SELECT * FROM tasks WHERE state = 'running'"), "sql");
  assert.equal(lang("def total(xs):\n    return sum(xs)"), "python");
  assert.equal(lang("pub fn main() {\n    println!(\"hi\");\n}"), "rust");
  assert.equal(lang("const f = (x: number) => x * 2;"), "typescript");
  assert.equal(lang("const f = (x) => x * 2;"), "javascript");
  assert.equal(lang("<div class=\"a\"><p>hi</p></div>"), "html");
  assert.equal(lang("a { color: red; margin: 0; }"), "css");
  assert.equal(lang("FROM node:22\nRUN npm ci\nCMD [\"node\", \"x.js\"]"), "dockerfile");
  assert.equal(lang("diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b"), "diff");
});

test("words are words, even when they start like a command or contain a colon", () => {
  for (const words of [
    "--vk-validation is off in release builds, on in debug.",
    "Tonight 01:00, when the A770 is free",
    "git is the tool we use for this project",
    "go home",
    "docker is slow on this machine today",
    "Note: remember to ask Kees",
    "one\ntwo\nthree",
  ]) assert.equal(type(words), "plain", words);
});

test("Markdown is told by its marks, and a list is not shell", () => {
  assert.equal(type("## Cycles\n- samples: **128**\n- denoise: on\n\nSee [docs](https://docs.blender.org)"), "markdown");
  assert.equal(type("- git status\n- git push"), "markdown");
  assert.equal(type("Use `cargo test` before pushing"), "markdown");
  assert.equal(type("> a quote"), "markdown");
  assert.equal(type("| a | b |\n|---|---|\n| 1 | 2 |"), "markdown");
  assert.equal(type("# Title only"), "markdown");
});

test("the closed card shows the first line that says something, with the marks off, and how many lines follow", () => {
  assert.deepEqual(peekOf("## Cycles\n- samples: **128**\n- denoise: on", shapeOf("## Cycles\n- samples: **128**\n- denoise: on", "text")), { line: "Cycles", more: 2 });
  const code = shapeOf("```bash\n\nls -la\npwd\n```", "other");
  assert.deepEqual(peekOf("```bash\n\nls -la\npwd\n```", code), { line: "ls -la", more: 1 });
  assert.deepEqual(peekOf("one line", shapeOf("one line", "text")), { line: "one line", more: 0 });
  const md = "See [the docs](https://x.org) for `build` **steps**";
  assert.equal(peekOf(md, shapeOf(md, "text")).line, "See the docs for build steps");
  assert.deepEqual(peekOf("", { type: "plain" }), { line: "", more: 0 });
});

test("the footer names each shape", () => {
  assert.equal(shapeLabel(shapeOf("https://a.org", "url")), "Link");
  assert.equal(shapeLabel(shapeOf("/a/b", "path")), "Path");
  assert.equal(shapeLabel(shapeOf("git status", "other")), "bash");
  assert.equal(shapeLabel(shapeOf("```\nxyz\n```", "other")), "Code");
  assert.equal(shapeLabel(shapeOf("**b**", "text")), "Markdown");
  assert.equal(shapeLabel(shapeOf("hello", "text")), "Text");
  assert.equal(guessLang(""), null);
});
