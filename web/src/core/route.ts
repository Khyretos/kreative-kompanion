// LOOK-01: a task's route: Plan, Code, Tests, Review, You; only what the task itself says.
// TESTS-01: "Tests" is done only when tests (or the task's own check) really passed; "skip" is for none, or not known.
import type { Task } from "../api/types";
import { toReview } from "./worklist";

export type StopState = "todo" | "now" | "done" | "failed" | "skip" | "you";

export interface Stop {
  id: "plan" | "code" | "checks" | "review" | "you";
  label: string;
  state: StopState;
  detail: string;
}

const STOPS = [
  { id: "plan", label: "Plan", past: "planned" },
  { id: "code", label: "Code", past: "coded" },
  { id: "checks", label: "Tests", past: "" },
  { id: "review", label: "Review", past: "reviewed" },
  { id: "you", label: "You", past: "" },
] as const;
const YOU = 4;

/** Which stop the task is at: its step when the server's own words say it, else its progress (steps fill 0 to 0.8). */
function stage(t: Task): number {
  if (/^(planning|checking the folder)/i.test(t.step)) return 0;
  if (/^step \d+\/\d+/i.test(t.step)) return 1;
  if (t.state === "running" && /^review\b/i.test(t.step)) return 3;
  if (t.state === "needs_input" && t.progress >= 0.95) return YOU; // the review is behind it: it passed
  return t.progress >= 0.85 ? 3 : t.progress >= 0.8 ? 2 : t.progress > 0 ? 1 : 0;
}

function stopState(t: Task, i: number, at: number): StopState {
  if (toReview(t)) return i === YOU ? "you" : "done";
  switch (t.state) {
    case "done": return "done";
    case "queued": return "todo";
    case "needs_input":
    case "waiting_resources": return i === YOU ? "you" : i < at ? "done" : "todo";
    default: return i < at ? "done" : i > at ? "todo" : t.state === "failed" ? "failed" : "now";
  }
}

function stopDetail(t: Task, id: Stop["id"], state: StopState): string {
  if (id === "code" && state !== "todo") return t.runner ? `${t.model} on ${t.runner}` : t.model;
  if (id === "review") {
    const last = t.events.filter((e) => e.kind === "review").at(-1);
    if (last) return `${last.model}: ${last.verdict}`;
    const round = state === "now" ? /round (\d+)/i.exec(t.step) : null;
    return round ? `Round ${round[1]}` : "";
  }
  if (id !== "you" || state !== "you") return "";
  if (toReview(t)) return t.branch ? "Look at the changes" : "Look and merge";
  if (t.state !== "needs_input") return "Say when it may run";
  if (t.tests === "failed") return "Look at the failing test";
  // Its work is there and it asked nothing: there is no question to answer.
  return !t.question && t.progress >= 0.8 ? "Look at the changes" : "Answer the question";
}

const TESTS = { passed: "Tests passed", check: "Check passed", failed: "Tests failed", none: "No tests ran" };
/** The stop once the tests are behind the task: what is known about them, and nothing more. */
function testsState(t: Task, state: StopState): StopState {
  if (t.tests === "failed" && state !== "now") return "failed";
  if (state !== "done") return state;
  return t.tests === "passed" || t.tests === "check" ? "done" : "skip";
}

/** `asks`: a card of this task waits for the user. Then it is the user's turn, wherever the task is. */
export function routeOf(t: Task, asks = false): Stop[] {
  const at = stage(t);
  return STOPS.map(({ id, label }, i) => {
    if (asks && i === YOU && t.state === "running") return { id, label, state: "you", detail: "Answer the card" };
    const state = id === "checks" ? testsState(t, stopState(t, i, at)) : stopState(t, i, at);
    const known = id === "checks" && ["done", "failed", "skip"].includes(state) && t.tests ? TESTS[t.tests] : "";
    return { id, label, state, detail: known || stopDetail(t, id, state) };
  });
}

/** The route in one or two sentences, for a screen reader and the phone. */
export function routeText(stops: Stop[]): string {
  if (stops.every((s) => s.state === "todo")) return "Not started yet.";
  const past = STOPS.filter((s, i) => s.past && stops[i].state === "done").map((s) => s.past).join(", ");
  const tests = stops.find((s) => s.id === "checks")!;
  const here = stops.find((s) => s.state === "now" || (s.state === "failed" && !(s === tests && s.detail)));
  const last = stops[YOU].state === "you" ? "Your turn."
    : stops[YOU].state === "done" ? "Done."
    : here ? `${here.state === "now" ? "Now" : "Failed at"}: ${here.label}.` : "";
  return [past && `${past[0].toUpperCase()}${past.slice(1)}.`, tests.detail && `${tests.detail}.`, last].filter(Boolean).join(" ");
}
