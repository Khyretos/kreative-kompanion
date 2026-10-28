import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// EXPORT-01: the chat export file, core/chatexport.ts.
const out = await build({
  entryPoints: [new URL("../src/core/chatexport.ts", import.meta.url).pathname],
  bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent",
});
const { exportName, buildExport } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);

const day = new Date("2026-10-28T15:00:00Z");

test("the file is named after the chat and the day, safe for any file system", () => {
  assert.equal(exportName("My chat: Blender scene!", day), "my-chat-blender-scene-2026-10-28.json");
  assert.equal(exportName("Café déjà vu", day), "cafe-deja-vu-2026-10-28.json");
  assert.equal(exportName("???", day), "chat-2026-10-28.json");
  assert.equal(exportName("x".repeat(100), day).length, 40 + "-2026-10-28.json".length);
  assert.ok(!exportName("../../etc/passwd", day).includes("/"));
});

test("the export holds the messages, their reactions and the report", () => {
  const f = buildExport({
    chat: { id: "c1", title: "Plan", project: "Shop" },
    messages: [
      { id: "m1", chatId: "c1", author: "user", text: "hello", at: "t1" },
      { id: "m2", chatId: "c1", author: "orchestrator", text: "hi **there**", at: "t2" },
    ],
    reactions: { m2: [{ emoji: "👍", count: 2, mine: true }] },
    report: { runs: [] },
    now: day,
  });
  assert.equal(f.exportedAt, "2026-10-28T15:00:00.000Z");
  assert.deepEqual(f.chat, { id: "c1", title: "Plan", project: "Shop" });
  assert.deepEqual(f.messages[0], { id: "m1", author: "user", at: "t1", text: "hello" });
  assert.deepEqual(f.messages[1].reactions, [{ emoji: "👍", count: 2 }], "who reacted is not exported, only the counts");
  assert.deepEqual(f.report, { runs: [] });
});

test("a report that could not be read is said so, and the messages are still there", () => {
  const f = buildExport({ chat: { id: "c", title: "t" }, messages: [{ id: "m", chatId: "c", author: "user", text: "x", at: "t" }], reactions: {}, report: null, now: day });
  assert.equal(f.messages.length, 1);
  assert.match(f.report.note, /could not be read/);
  assert.equal("project" in f.chat, false);
});
