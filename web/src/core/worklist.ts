// LOOK-01: the sidebar's one work list: what needs you, what works, what is ready to review, what is done.
import type { AgentInfo } from "../api/client";
import type { Project, Task } from "../api/types";
import { ageSeconds, shortAge } from "./liveness";

export interface WorkRow {
  kind: "task" | "chat";
  id: string;
  title: string;
  project: string;
  detail: string;
  tone: "attn" | "muted" | "bad"; // orange only for what needs you
  time: string;
  lines?: { added: number; removed: number };
  task?: Task;
}

export interface WorkList {
  needs: WorkRow[];
  working: WorkRow[];
  waiting: WorkRow[]; // queued: nothing runs yet
  review: WorkRow[];
  done: WorkRow[];
}

/** "Running tests on Desktop": the place only when there is something that happens there. */
const withPlace = (step: string, place: string | null | undefined, otherwise: string): string =>
  step ? (place ? `${plain(step)} on ${place}` : plain(step)) : otherwise;

/** Steps carry commands in backticks; a row is one line of plain text. */
const plain = (step: string): string => step.replace(/`/g, "");

const newest = (a: Task, b: Task): number => (b.updatedAt ?? "").localeCompare(a.updatedAt ?? "");

function changedLines(t: Task): WorkRow["lines"] {
  let lines: WorkRow["lines"];
  for (const e of t.events) if (e.kind === "diff") lines = { added: (lines?.added ?? 0) + e.added, removed: (lines?.removed ?? 0) + e.removed };
  return lines;
}

/** REVIEW-01: finished, with changes in its own copy that the user did not call good yet. */
/** The task a chat belongs to. Older tasks with the same title can share one chat: then the running one, else the newest. */
export const taskOfChat = (tasks: readonly Task[], chatId: string | null | undefined): Task | undefined => {
  const when = (t: Task): string => (t.activeRun ? "1" : "0") + (t.lastActivity ?? t.updatedAt ?? "");
  return chatId ? tasks.filter((t) => t.chatId === chatId).sort((a, b) => when(b).localeCompare(when(a)))[0] : undefined;
};

export const toReview = (t: Task): boolean => t.state === "in_review" || (t.state === "done" && !!t.branch && !t.reviewedAt);

/** A card of this task waits for the user. */
export const asksYou = (t: Task, agents: readonly AgentInfo[]): boolean => agents.some((a) => a.kind === "task" && a.id === t.id && a.state === "approval");

export function workList(tasks: readonly Task[], projects: readonly Project[], agents: readonly AgentInfo[], showArchived: boolean, now = Date.now()): WorkList {
  const byProject = new Map(projects.map((p) => [p.id, p]));
  const asking = new Map(agents.filter((a) => a.kind === "task" && a.state === "approval").map((a) => [a.id, a]));
  const since = new Map(agents.filter((a) => a.kind === "task").map((a) => [a.id, a.since]));
  const age = (iso: string | null | undefined): string => {
    const s = ageSeconds(iso, now);
    return Number.isFinite(s) ? shortAge(s) : "";
  };
  const shown = tasks.filter((t) => t.kind !== "goal" && t.kind !== "milestone" && (showArchived || !byProject.get(t.projectId)?.archivedAt));
  const needsYou = (t: Task): boolean => t.state === "needs_input" || t.state === "waiting_resources" || asking.has(t.id);
  const row = (t: Task, detail: string, tone: WorkRow["tone"], time: string): WorkRow => ({
    kind: "task", id: t.id, title: t.title, project: byProject.get(t.projectId)?.name ?? "", detail, tone, time, lines: changedLines(t), task: t,
  });
  const chat = (a: AgentInfo): WorkRow => {
    const asks = a.state === "approval";
    return {
      kind: "chat", id: a.chatId ?? a.id, title: a.title, project: a.project ?? "", time: age(a.since), tone: asks ? "attn" : "muted",
      detail: asks ? plain(a.step || "Waiting for you") : withPlace(a.step ?? "", a.machine, "Thinking"),
    };
  };
  const chats = agents.filter((a) => a.kind === "chat");
  const free = shown.filter((t) => !needsYou(t));
  const inState = (...states: Task["state"][]): Task[] => free.filter((t) => states.includes(t.state)).sort(newest);

  return {
    needs: [
      ...chats.filter((a) => a.state === "approval").map(chat),
      ...shown.filter(needsYou).sort(newest).map((t) => row(t, plain(asking.get(t.id)?.step || t.question?.text || t.step || "Waiting for you"), "attn", age(t.updatedAt))),
    ],
    working: [
      ...chats.filter((a) => a.state !== "approval").map(chat),
      ...inState("running")
        .sort((a, b) => Number(!!b.activeRun) - Number(!!a.activeRun))
        .map((t) => row(t, withPlace(t.step, t.runner, "In progress"), "muted", age(since.get(t.id) ?? t.updatedAt))),
    ],
    waiting: inState("queued").sort((a, b) => (a.position ?? 0) - (b.position ?? 0)).map((t) => row(t, t.step, "muted", "")),
    review: free.filter(toReview).sort(newest).map((t) => row(t, t.step || "Ready to look at", "muted", age(t.updatedAt))),
    done: [
      ...inState("failed").map((t) => row(t, t.step ? `Failed: ${t.step}` : "Failed", "bad", age(t.updatedAt))),
      ...inState("done").filter((t) => !toReview(t)).map((t) => row(t, "Done", "muted", age(t.updatedAt))),
    ],
  };
}
