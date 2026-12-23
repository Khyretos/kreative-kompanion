// SOLO-01: the first start screen, drawn from what the server found.
import { build } from "esbuild";
import { test } from "node:test";
import assert from "node:assert/strict";

const out = await build({ entryPoints: ["src/views/firststart.ts"], bundle: true, format: "esm", write: false, platform: "node" });
const { firstStart } = await import("data:text/javascript;base64," + Buffer.from(out.outputFiles[0].text).toString("base64"));
const draw = (s: object): string => String(firstStart({ servers: null, picked: "", busy: false, error: "", ...s }));
const count = (text: string, part: string): number => text.split(part).length - 1;
const servers = [
  { id: "ollama", name: "Ollama on this PC", models: ["qwen3.5:9b", "gemma4:12b"] },
  { id: "lm-studio", name: "LM Studio on this PC", models: ["phi <4>"] },
];

test("while it looks, it says so and offers only the way past it", () => {
  const h = draw({});
  assert.match(h, /<h1>Pick a model<\/h1>/);
  assert.match(h, /role="status"[^>]*>Looking for models on this computer/);
  assert.equal(count(h, 'type="radio"'), 0);
  assert.equal(count(h, 'id="first-use"'), 0);
  assert.equal(count(h, 'id="first-skip"'), 1);
});

test("each server is a group of radio buttons, and one is picked", () => {
  const h = draw({ servers, picked: "lm-studio::phi <4>" });
  assert.equal(count(h, "<fieldset"), 2);
  assert.match(h, /<legend>Ollama on this PC<\/legend>/);
  assert.equal(count(h, 'type="radio"'), 3);
  assert.equal(count(h, 'name="first-model"'), 3);
  assert.match(h, /value="ollama::qwen3.5:9b"/);
  assert.match(h, /value="lm-studio::phi &lt;4&gt;"\s+checked/);
  assert.equal(count(h, " checked"), 1);
  assert.doesNotMatch(h, /phi <4>/);
  assert.match(h, /id="first-use"[^>]*>Use this model</);
  assert.doesNotMatch(h, /id="first-use"[^>]*disabled/);
});

test("nothing picked, or busy: the button waits", () => {
  assert.match(draw({ servers }), /id="first-use"[^>]*disabled/);
  const h = draw({ servers, picked: "ollama::gemma4:12b", busy: true });
  assert.match(h, /id="first-use"[^>]*disabled/);
  assert.match(h, /id="first-skip"[^>]*disabled/);
});

test("nothing found: how to get a model, and a button to look again", () => {
  const h = draw({ servers: [] });
  assert.match(h, /No models found on this computer/);
  assert.match(h, /href="https:\/\/ollama.com\/download"[^>]*rel="noopener"/);
  assert.match(h, /<code>ollama pull qwen3.5:9b<\/code>/);
  assert.match(h, /id="first-again"[^>]*>Look again</);
  assert.equal(count(h, 'id="first-use"'), 0);
});

test("a server without models says so; an error is an alert", () => {
  const h = draw({ servers: [{ id: "ollama", name: "Ollama on this PC", models: [] }], error: "It went <wrong>" });
  assert.match(h, /Ollama on this PC runs, but has no models yet/);
  assert.match(h, /<code>ollama pull qwen3.5:9b<\/code>/);
  assert.equal(count(h, "<fieldset"), 0);
  assert.match(h, /role="alert"[^>]*>It went &lt;wrong&gt;</);
});
