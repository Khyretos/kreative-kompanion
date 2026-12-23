import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// LOOK-01: the one work list of the sidebar, core/worklist.ts.
const out = await build({
  entryPoints: [new URL("../src/core/worklist.ts", import.meta.url).pathname],
  bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent",
});
const { taskOfChat, workList } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);

const NOW = Date.parse("2026-12-22T12:00:00Z");
const projects = [{ id: "p1", name: "engine" }, { id: "p2", name: "old", archivedAt: "2026-01-01T00:00:00Z" }];
const task = (id: string, state: string, more: object = {}) => ({ id, projectId: "p1", title: `Task ${id}`, state, progress: 0, step: "", role: "worker", model: "m", events: [], ...more });
const ids = (rows: { id: string }[]) => rows.map((r) => r.id);
const list = (tasks: object[], agents: object[] = [], archived = false) => workList(tasks, projects, agents, archived, NOW);

test("every state has one place", () => {
  const w = list([task("a", "needs_input"), task("b", "waiting_resources"), task("c", "running"), task("d", "queued"), task("e", "in_review"), task("f", "done"), task("g", "failed")]);
  assert.deepEqual(ids(w.needs).sort(), ["a", "b"]);
  assert.deepEqual(ids(w.working), ["c"]);
  assert.deepEqual(ids(w.waiting), ["d"]);
  assert.deepEqual(ids(w.review), ["e"]);
  assert.deepEqual(ids(w.done), ["g", "f"], "a failed task comes before the finished ones");
});

test("finished in its own copy waits for your look, and moves to finished after it", () => {
  const w = list([task("a", "done", { branch: "kompanion/a" }), task("b", "done", { branch: "kompanion/b", reviewedAt: "2026-12-22T10:00:00Z" }), task("c", "done")]);
  assert.deepEqual(ids(w.review), ["a"]);
  assert.deepEqual(ids(w.done).sort(), ["b", "c"]);
});

test("archived projects and plan containers stay out", () => {
  const tasks = [task("a", "running", { projectId: "p2" }), task("b", "running", { kind: "goal" }), task("c", "running", { kind: "milestone" }), task("d", "running", { kind: "task" })];
  assert.deepEqual(ids(list(tasks).working), ["d"]);
  assert.deepEqual(ids(list(tasks, [], true).working).sort(), ["a", "d"]);
});

test("a row says what it is about", () => {
  const w = list([
    task("a", "needs_input", { step: "waits", question: { kind: "choice", text: "Which mode?", options: [] } }),
    task("b", "waiting_resources", { step: "Needs the GPU" }),
    task("c", "needs_input"),
    task("d", "running", { step: "Running tests", runner: "Desktop", activeRun: true }),
    task("e", "running"),
    task("f", "in_review"),
    task("g", "failed", { step: "the build broke" }),
    task("h", "done", { step: "whatever" }),
  ]);
  const d = Object.fromEntries([...w.needs, ...w.working, ...w.review, ...w.done].map((r: { id: string; detail: string }) => [r.id, r.detail]));
  assert.deepEqual(d, { a: "Which mode?", b: "Needs the GPU", c: "Waiting for you", d: "Running tests on Desktop", e: "In progress", f: "Ready to look at", g: "Failed: the build broke", h: "Done" });
  assert.equal(w.needs[0].project, "engine");
  assert.equal(w.needs.every((r: { tone: string }) => r.tone === "attn"), true, "only what needs you is orange");
  assert.equal(w.done[0].tone, "bad");
  assert.equal(w.working[0].tone, "muted");
});

test("chats that answer or ask are work too", () => {
  const agents = [
    { kind: "chat", id: "c1", chatId: "c1", title: "Chat one", project: "engine", machine: "Desktop", since: "2026-12-22T11:56:00Z", state: "working", step: "Read `a.rs`", queued: false },
    { kind: "chat", id: "c2", chatId: "c2", title: "Chat two", project: null, machine: null, since: "2026-12-22T11:59:30Z", state: "approval", step: "Run ls", queued: false },
    { kind: "task", id: "t1", chatId: "c3", title: "Task t1", project: "engine", machine: "Desktop", since: "2026-12-22T11:00:00Z", state: "approval", step: "Edit x", queued: false },
  ];
  const w = list([task("t1", "running", { activeRun: true, step: "Step 1/2: x" })], agents);
  assert.deepEqual(ids(w.working), ["c1"], "a task whose step waits for a yes is not working");
  assert.deepEqual(ids(w.needs).sort(), ["c2", "t1"]);
  const c1 = w.working[0];
  assert.deepEqual([c1.kind, c1.detail, c1.time, c1.project], ["chat", "Read a.rs on Desktop", "4 min", "engine"]);
  const t1 = w.needs.find((r: { id: string }) => r.id === "t1");
  assert.deepEqual([t1.kind, t1.detail], ["task", "Edit x"]);
  assert.equal(w.needs.find((r: { id: string }) => r.id === "c2").project, "");
});

test("newest first, running now before left over, waiting in the project's order", () => {
  const at = (m: number) => new Date(NOW - m * 60_000).toISOString();
  const w = list([
    task("a", "done", { updatedAt: at(90) }), task("b", "done", { updatedAt: at(5) }),
    task("c", "running", { updatedAt: at(1) }), task("d", "running", { updatedAt: at(50), activeRun: true }),
    task("e", "queued", { position: 2 }), task("f", "queued", { position: 1 }),
  ]);
  assert.deepEqual(ids(w.done), ["b", "a"]);
  assert.deepEqual(ids(w.working), ["d", "c"]);
  assert.deepEqual(ids(w.waiting), ["f", "e"]);
  assert.equal(w.done[0].time, "5 min");
  assert.equal(w.waiting[0].time, "");
});

test("changed lines are counted only when they are known", () => {
  const w = list([
    task("a", "in_review", { events: [{ kind: "diff", at: "", file: "x", added: 128, removed: 0 }, { kind: "step", at: "", text: "s" }, { kind: "diff", at: "", file: "y", added: 14, removed: 3 }] }),
    task("b", "in_review"),
  ]);
  const by = Object.fromEntries(w.review.map((r: { id: string }) => [r.id, r]));
  assert.deepEqual(by.a.lines, { added: 142, removed: 3 });
  assert.equal(by.b.lines, undefined);
});

test("the input is not changed", () => {
  const tasks = Object.freeze([Object.freeze(task("a", "done")), Object.freeze(task("b", "failed"))]) as object[];
  assert.deepEqual(ids(list(tasks).done), ["b", "a"]);
});

test("tasks that share a chat: it shows the running one, else the newest", () => {
  const old = task("a", "needs_input", { chatId: "c", lastActivity: "2026-12-22T09:00:00Z" });
  const now = task("b", "done", { chatId: "c", lastActivity: "2026-12-22T10:00:00Z" });
  assert.equal(taskOfChat([old, now], "c")?.id, "b");
  assert.equal(taskOfChat([{ ...old, activeRun: true }, now], "c")?.id, "a");
  assert.equal(taskOfChat([old, now], "other"), undefined);
  assert.equal(taskOfChat([task("x", "queued", { chatId: null })], null), undefined);
});
