import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// The state icon on the right of a step card (core/cardtypes.ts): one glyph per state, a tick only for done.
const out = await build({
  entryPoints: [new URL("../src/core/cardtypes.ts", import.meta.url).pathname],
  bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent",
});
const { statusIcon } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);

test("every state a step can have has its own icon, and only done is a tick", () => {
  const by: Record<string, string> = {
    pending: "hourglass-half", approved: "spinner", always: "spinner", granting: "spinner", running: "spinner",
    denied: "ban", refused: "ban", failed: "circle-xmark", stopped: "circle-xmark", done: "circle-check",
  };
  for (const [state, icon] of Object.entries(by)) assert.equal(statusIcon(state), icon, state);
});

test("a state this version does not know gets a neutral icon, never a success tick", () => {
  for (const state of ["", "queued", "something-new", "DONE"]) assert.equal(statusIcon(state), "circle-info", state);
});
