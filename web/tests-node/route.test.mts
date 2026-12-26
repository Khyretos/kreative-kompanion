import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// LOOK-01: the route of a task (Plan, Code, Checks, Review, You), core/route.ts.
const out = await build({
  entryPoints: [new URL("../src/core/route.ts", import.meta.url).pathname],
  bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent",
});
const { routeOf, routeText } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);

const task = (state: string, step = "", progress = 0, more: object = {}) => ({ id: "t", projectId: "p", title: "T", state, step, progress, role: "worker", model: "Qwen", events: [], ...more });
const states = (t: object) => routeOf(t).map((s: { state: string }) => s.state).join(" ");

test("five stops, always in the same order", () => {
  assert.deepEqual(routeOf(task("queued")).map((s: { id: string }) => s.id), ["plan", "code", "checks", "review", "you"]);
  assert.deepEqual(routeOf(task("queued")).map((s: { label: string }) => s.label), ["Plan", "Code", "Tests", "Review", "You"]);
});

test("a task that waits to start has done nothing", () => assert.equal(states(task("queued")), "todo todo todo todo todo"));

test("a running task is where its step says", () => {
  assert.equal(states(task("running", "checking the folder")), "now todo todo todo todo");
  assert.equal(states(task("running", "planning")), "now todo todo todo todo");
  assert.equal(states(task("running", "Step 2/5: add the flag", 0.16)), "done now todo todo todo");
  assert.equal(states(task("running", "review, round 1", 0.85, { tests: "passed" })), "done done done now todo");
});

test("a running task without a known step goes by its progress", () => {
  assert.equal(states(task("running", "", 0)), "now todo todo todo todo");
  assert.equal(states(task("running", "Building in the container", 0.62)), "done now todo todo todo");
  assert.equal(states(task("running", "", 0.8)), "done done now todo todo");
  assert.equal(states(task("running", "", 0.9)), "done done skip now todo");
});

test("it is your turn when it asks or is ready", () => {
  assert.equal(states(task("in_review", "", 0.9, { tests: "passed" })), "done done done done you");
  assert.equal(states(task("needs_input", "which one?", 0.3)), "done todo todo todo you");
  assert.equal(states(task("waiting_resources", "Needs the GPU", 0)), "todo todo todo todo you");
  assert.equal(states(task("needs_input", "the test `test_x` fails", 0.85, { tests: "failed" })), "done done failed todo you");
});

test("finished in its own copy: your turn, until you said it is good", () => {
  const t = (more: object) => task("done", "", 1, { branch: "kompanion/x", tests: "passed", ...more });
  assert.equal(states(t({})), "done done done done you");
  assert.equal(routeOf(t({}))[4].detail, "Look at the changes");
  assert.equal(states(t({ reviewedAt: "2026-12-22T10:00:00Z" })), "done done done done done");
});

test("done is done everywhere, failed shows where", () => {
  assert.equal(states(task("done", "", 1, { tests: "check" })), "done done done done done");
  assert.equal(states(task("failed", "the build broke", 0.4)), "done failed todo todo todo");
  assert.equal(states(task("failed", "", 0)), "failed todo todo todo todo");
});

test("details say only what is known", () => {
  const d = (t: object) => Object.fromEntries(routeOf(t).map((s: { id: string; detail: string }) => [s.id, s.detail]));
  assert.deepEqual(d(task("queued")), { plan: "", code: "", checks: "", review: "", you: "" });
  assert.deepEqual(d(task("running", "Step 1/2: x", 0.1, { runner: "Desktop" })), { plan: "", code: "Qwen on Desktop", checks: "", review: "", you: "" });
  assert.equal(d(task("running", "Step 1/2: x", 0.1)).code, "Qwen");
  assert.equal(d(task("running", "review, round 2", 0.85)).review, "Round 2");
  assert.equal(d(task("in_review")).you, "Look and merge");
  assert.equal(d(task("needs_input")).you, "Answer the question");
  assert.equal(d(task("waiting_resources")).you, "Say when it may run");
  assert.equal(d(task("in_review", "", 0.9, { events: [
    { kind: "review", at: "", model: "DeepSeek", verdict: "fail", note: "a" }, { kind: "review", at: "", model: "DeepSeek", verdict: "pass", note: "b" }] })).review, "DeepSeek: pass");
});

test("TESTS-01: a passed review shows as done when the task still needs you, and no question is made up", () => {
  const t = (progress: number, more: object = {}) => task("needs_input", "the task may not change tests", progress, { tests: "none", branch: "kompanion/x", ...more });
  assert.equal(states(t(0.95)), "done done skip done you");
  assert.equal(routeText(routeOf(t(0.95))), "Planned, coded, reviewed. No tests ran. Your turn.");
  assert.equal(states(t(0.85)), "done done skip todo you", "a review that did not pass is not done");
  for (const p of [0.85, 0.95]) assert.equal(routeOf(t(p))[4].detail, "Look at the changes");
  assert.equal(routeOf(t(0.95, { question: { text: "Which one?" } }))[4].detail, "Answer the question");
  assert.equal(states(task("running", "", 0.95)), "done done skip now todo", "a running task is not past its review");
});

test("one sentence for a screen reader and the phone", () => {
  assert.equal(routeText(routeOf(task("in_review", "", 0.9, { tests: "passed" }))), "Planned, coded, reviewed. Tests passed. Your turn.");
  assert.equal(routeText(routeOf(task("running", "Step 1/2: x", 0.1))), "Planned. Now: Code.");
  assert.equal(routeText(routeOf(task("queued"))), "Not started yet.");
  assert.equal(routeText(routeOf(task("done"))), "Planned, coded, reviewed. Done.");
  assert.equal(routeText(routeOf(task("failed", "", 0.4))), "Planned. Failed at: Code.");
});

test("TESTS-01: it never says checked when no test ran, and says what happened", () => {
  const seen = (tests: unknown, state = "done", step = "", progress = 1) => { const r = routeOf(task(state, step, progress, { tests, branch: "kompanion/x" })); return [r[2].state, r[2].detail, routeText(r)]; };
  assert.deepEqual(seen("none"), ["skip", "No tests ran", "Planned, coded, reviewed. No tests ran. Your turn."]);
  assert.deepEqual(seen("passed"), ["done", "Tests passed", "Planned, coded, reviewed. Tests passed. Your turn."]);
  assert.deepEqual(seen("check"), ["done", "Check passed", "Planned, coded, reviewed. Check passed. Your turn."]);
  assert.deepEqual(seen(null), ["skip", "", "Planned, coded, reviewed. Your turn."], "a task from before this was kept: nothing is claimed");
  assert.deepEqual(seen("failed", "needs_input", "the test `test_x` fails", 0.85), ["failed", "Tests failed", "Planned, coded. Tests failed. Your turn."]);
  assert.equal(routeOf(task("needs_input", "the test `test_x` fails", 0.85, { tests: "failed" }))[4].detail, "Look at the failing test");
  assert.deepEqual(seen(null, "running", "running its tests", 0.82), ["now", "", "Planned, coded. Now: Tests."]);
});

test("while a card waits it is the user's turn, and the tests keep quiet until they had their chance", () => {
  const t = task("running", "running the check", 0.82, { tests: "none", branch: "b" });
  const asked = routeOf(t, true);
  assert.equal(asked.map((s: { state: string }) => s.state).join(" "), "done done now todo you");
  assert.equal(asked[4].detail, "Answer the card");
  assert.equal(asked[2].detail, "");
  assert.equal(routeText(asked), "Planned, coded. Your turn.");
  // After the answer the task goes on by itself; a card in the first step asks just as well.
  assert.equal(states(t), "done done now todo todo");
  assert.equal(routeText(routeOf(task("running", "Step 1/2: x", 0.1), true)), "Planned. Your turn.");
  // A task that ended keeps its own words.
  assert.equal(routeOf(task("needs_input", "check could not run", 0.85, { branch: "b" }), true)[4].detail, "Look at the changes");
});
