import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// MSG-REACT: the click's immediate effect, core/reactions.ts.
const out = await build({
  entryPoints: [new URL("../src/core/reactions.ts", import.meta.url).pathname],
  bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent",
});
const { toggleLocal, withList } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);

test("a new emoji is added as yours, in the order given", () => {
  const a = toggleLocal([], "👍");
  assert.deepEqual(a, [{ emoji: "👍", count: 1, mine: true }]);
  assert.deepEqual(toggleLocal(a, "🎉").map((r: { emoji: string }) => r.emoji), ["👍", "🎉"]);
});

test("an emoji others gave joins their count, and taking it back leaves theirs", () => {
  const others = [{ emoji: "👍", count: 2, mine: false }];
  const mine = toggleLocal(others, "👍");
  assert.deepEqual(mine, [{ emoji: "👍", count: 3, mine: true }]);
  assert.deepEqual(toggleLocal(mine, "👍"), [{ emoji: "👍", count: 2, mine: false }]);
});

test("taking back your only reaction removes the emoji, and the list does not change in place", () => {
  const only = [{ emoji: "❤️", count: 1, mine: true }];
  const copy = structuredClone(only);
  assert.deepEqual(toggleLocal(only, "❤️"), []);
  assert.deepEqual(only, copy);
});

test("a message left without reactions has no entry", () => {
  const all = { m1: [{ emoji: "👍", count: 1, mine: true }], m2: [{ emoji: "🎉", count: 1, mine: false }] };
  assert.deepEqual(Object.keys(withList(all, "m1", [])), ["m2"]);
  assert.deepEqual(Object.keys(withList(all, "m3", [{ emoji: "👀", count: 1, mine: true }])).sort(), ["m1", "m2", "m3"]);
});
