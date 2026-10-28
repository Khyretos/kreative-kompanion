import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// ZOOM-01: the zoom steps, core/zoom.ts (the pure part).
const out = await build({
  entryPoints: [new URL("../src/core/zoom.ts", import.meta.url).pathname],
  bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent",
});
const { nextStep, clean, STEPS } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);

test("Ctrl+plus and Ctrl+minus walk the steps from 100%", () => {
  assert.equal(nextStep(1, 1), 1.15);
  assert.equal(nextStep(1, -1), 0.85);
  assert.equal(nextStep(nextStep(1, 1), 1), 1.3);
});

test("the ends of the list stay the ends", () => {
  assert.equal(nextStep(STEPS.at(-1), 1), STEPS.at(-1));
  assert.equal(nextStep(STEPS[0], -1), STEPS[0]);
});

test("a value between steps goes to the neighbour in the direction asked", () => {
  assert.equal(nextStep(1.2, 1), 1.3);
  assert.equal(nextStep(1.2, -1), 1);
});

test("a saved value that is not a sane zoom falls back to 100%", () => {
  for (const bad of [null, undefined, "", "abc", "0", "-1", "9", NaN, Infinity]) assert.equal(clean(bad), 1, String(bad));
  assert.equal(clean("1.3"), 1.3);
  assert.equal(clean(0.75), 0.75);
});
