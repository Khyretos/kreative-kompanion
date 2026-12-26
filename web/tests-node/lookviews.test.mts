import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// LOOK-01: the work list and the route line as HTML (views/worklist.ts, views/routeline.ts).
async function load(file: string) {
  const out = await build({ entryPoints: [new URL(`../src/views/${file}.ts`, import.meta.url).pathname], bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent" });
  return import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);
}
const { renderWorkList, WORK_SHOWN } = await load("worklist");
const { renderRoute } = await load("routeline");
const flat = (h: { value: string }) => h.value.replace(/\s+/g, " ").replace(/> </g, "><");

const row = (id: string, more: object = {}) => ({ kind: "task", id, title: `T-${id}`, project: "engine", detail: `D-${id}`, tone: "muted", time: "4 min", ...more });
const work = (more: object = {}) => ({ needs: [], working: [], waiting: [], review: [], done: [], ...more });
const none = { taskId: undefined, chatId: undefined, toggled: new Set<string>() };

test("groups come in one order and only when they hold something", () => {
  const h = flat(renderWorkList(work({ needs: [row("a", { tone: "attn" })], working: [row("b")], review: [row("c")], done: [row("d")] }), none));
  const at = ["Needs you", "Working", "Ready to review", "Done"].map((x) => h.indexOf(x));
  assert.deepEqual([...at].sort((a, b) => a - b), at);
  assert.ok(at.every((i) => i >= 0));
  assert.ok(!h.includes("waiting to start"));
  const only = flat(renderWorkList(work({ working: [row("b")] }), none));
  assert.ok(!only.includes("Needs you") && !only.includes("Ready to review") && !only.includes(">Done"));
});

test("a row: project and time, title, detail, and what a click opens", () => {
  const h = flat(renderWorkList(work({ working: [row("b"), row("c9", { kind: "chat", project: "" })] }), none));
  assert.match(h, /<button class="work-row" type="button" data-action="open-task" data-id="b"/);
  assert.match(h, /<button class="work-row" type="button" data-action="open-chat" data-id="c9"/);
  assert.match(h, /<span class="work-project">engine<\/span><span class="work-time">4 min<\/span>/);
  assert.match(h, /<span class="work-title item-title">T-b<\/span>/);
  assert.match(h, /<span class="work-detail item-detail muted">D-b<\/span>/);
});

test("needs you is the only orange group", () => {
  const h = flat(renderWorkList(work({ needs: [row("a", { tone: "attn" })], working: [row("b")] }), none));
  assert.match(h, /<h2 class="section-head attn">Needs you <span class="count">1<\/span><\/h2>/);
  assert.match(h, /<h2 class="section-head">Working <span class="count">1<\/span><\/h2>/);
  assert.equal(h.match(/work-detail item-detail attn/g)?.length, 1);
});

test("the open task or chat is marked, and nothing else", () => {
  const w = work({ working: [row("b"), row("c1", { kind: "chat" })], review: [row("c")] });
  const one = flat(renderWorkList(w, { ...none, taskId: "c" }));
  assert.equal(one.match(/aria-current="true"/g)?.length, 1);
  assert.match(one, /data-id="c" aria-current="true"/);
  assert.match(flat(renderWorkList(w, { ...none, chatId: "c1" })), /data-id="c1" aria-current="true"/);
  assert.equal(flat(renderWorkList(w, none)).includes("aria-current"), false);
  const both = flat(renderWorkList(w, { ...none, taskId: "c", chatId: "c1" }));
  assert.equal(both.match(/aria-current="true"/g)?.length, 1, "an open task wins over the chat behind it");
  assert.match(both, /data-id="c" aria-current="true"/);
});

test("waiting and done are folded until asked for", () => {
  const w = work({ waiting: [row("q")], done: [row("f", { tone: "bad", detail: "Failed: x" }), row("d")] });
  const h = flat(renderWorkList(w, none));
  assert.match(h, /<button class="work-fold" type="button" data-action="nav-fold" data-section="work-waiting" aria-expanded="false">/);
  assert.match(h, /<button class="work-fold" type="button" data-action="nav-fold" data-section="work-done" aria-expanded="false">/);
  assert.ok(h.includes("1 waiting to start") && h.includes("1 failed"));
  assert.ok(!h.includes("T-q") && !h.includes("T-d"));
  const open = flat(renderWorkList(w, { ...none, toggled: new Set(["work-done"]) }));
  assert.ok(open.includes("T-d") && !open.includes("T-q"));
  assert.match(open, /data-section="work-done" aria-expanded="true"/);
  assert.match(open, /work-detail item-detail bad/);
});

test("long groups show the first ones and a button for the rest", () => {
  const many = Array.from({ length: WORK_SHOWN + 3 }, (_, i) => row(`w${i}`));
  const h = flat(renderWorkList(work({ working: many, needs: many.map((r) => ({ ...r, id: `n${r.id}`, title: `N-${r.id}`, tone: "attn" })) }), none));
  assert.equal(h.match(/T-w\d+</g)?.length, WORK_SHOWN);
  assert.equal(h.match(/N-w\d+</g)?.length, WORK_SHOWN + 3, "what needs you is never cut");
  assert.match(h, /data-action="nav-fold" data-section="work-all-working" aria-expanded="false">3 more</);
  const all = flat(renderWorkList(work({ working: many }), { ...none, toggled: new Set(["work-all-working"]) }));
  assert.equal(all.match(/T-w\d+</g)?.length, WORK_SHOWN + 3);
  assert.match(all, /aria-expanded="true">Show fewer</);
});

test("changed lines, an empty list, and text from outside is escaped", () => {
  const h = flat(renderWorkList(work({ review: [row("c", { lines: { added: 142, removed: 3 }, title: "<b>x</b>" })] }), none));
  assert.match(h, /<span class="lines"><span class="add">\+142<\/span><span class="del">-3<\/span><\/span>/);
  assert.ok(!h.includes("4 min"), "the lines take the place of the time");
  assert.ok(h.includes("&lt;b&gt;x"));
  assert.ok(flat(renderWorkList(work(), none)).includes("Nothing to do yet"));
});

const task = (state: string, more: object = {}) => ({ id: "t", projectId: "p", title: "T", state, step: "", progress: 0.9, role: "worker", model: "Qwen", events: [], ...more });

test("the route: a sentence, five stops, one of them current", () => {
  const h = flat(renderRoute(task("in_review", { tests: "passed" }), null, []));
  assert.match(h, /^<section class="route" aria-label="Route of this task">/);
  assert.match(h, /<p class="route-text">Planned, coded, reviewed. Tests passed. <strong class="attn">Your turn.<\/strong><\/p>/);
  assert.equal(h.match(/<li class="route-stop s-done"/g)?.length, 4);
  assert.match(h, /<li class="route-stop s-you" aria-current="step">/);
  assert.equal(h.match(/aria-current/g)?.length, 1);
  assert.match(h, /<span class="route-name">You<\/span><span class="route-detail">Look and merge<\/span>/);
  assert.ok(!h.includes("route-cost"));
  const running = flat(renderRoute(task("running", { step: "Step 1/2: x", progress: 0.1 }), null, []));
  assert.match(running, /<li class="route-stop s-now" aria-current="step">/);
  assert.ok(!running.includes("attn"));
  assert.match(running, /<p class="route-text">Planned. Now: Code.<\/p>/);
  // A card of this very task waits: one current stop, and it is yours.
  const asks = (id: string) => flat(renderRoute(task("running", { step: "Step 1/2: x", progress: 0.1 }), null, [{ kind: "task", id, state: "approval" }]));
  const own = asks(task("running").id);
  assert.match(own, /<li class="route-stop s-you" aria-current="step">.*Answer the card/);
  assert.equal(own.match(/aria-current/g)?.length, 1);
  assert.equal(asks("another task"), running);
});

test("the token split shows only when it is known", () => {
  const cost = { coder: { jobs: 1, output: 41000, prompt: 0, gpu_seconds: 1, lines: 1 }, claude: { answers: 1, output: 6000, input: 0, cache_read: 0, cache_write: 0 }, output_share_coder: 0.87 };
  assert.match(flat(renderRoute(task("done"), cost, [])), /<p class="route-cost">41k tokens on your own card, 6k in the cloud<\/p>/);
  assert.ok(!flat(renderRoute(task("done"), { ...cost, coder: { ...cost.coder, output: 0 }, claude: { ...cost.claude, output: 0 } }, [])).includes("route-cost"));
});
