// AGENTS-01: the Agents tab: what is working now (chat answers and running tasks), each with what it
// is doing and a Stop button. The number on the tab is how many there are.
import { html, type SafeHtml } from "../core/html";
import type { AgentInfo } from "../api/client";
import { icon } from "./icons";
import { fa } from "./faicons";
import { elapsedText } from "./conversation";

const STATE: Record<AgentInfo["state"], string> = {
  working: "Working",
  approval: "Waiting for you",
  stopping: "Stopping…",
};

/** When this page first saw each agent "stopping" (agent id -> ms): after a while the card offers "Check again". */
const stoppingSince = new Map<string, number>();
const SLOW_MS = 20_000;

function card(a: AgentInfo): SafeHtml {
  const stopping = a.state === "stopping";
  const slow = stopping && Date.now() - (stoppingSince.get(a.id) ?? Date.now()) > SLOW_MS;
  const where = [a.project, a.machine].filter(Boolean).join(" · ");
  return html`<li class="agent-card state-${a.state}" data-kind="${a.kind}" data-id="${a.id}">
    <div class="agent-top">
      <span class="agent-kind">${icon(a.kind === "task" ? "tasks" : "chat")}${a.kind === "task" ? "Task" : "Chat"}</span>
      <span class="chip agent-state">${STATE[a.state]}</span>
      <span class="elapsed muted small" data-since="${a.since}" title="Running for">${elapsedText(a.since)}</span>
    </div>
    <div class="agent-title">${a.chatId
      ? html`<button class="linklike" type="button" data-action="open-chat" data-id="${a.chatId}">${a.title}</button>`
      : html`<span>${a.title}</span>`}</div>
    ${where ? html`<div class="muted small agent-where">${where}</div>` : ""}
    <div class="agent-step small ${a.step ? "" : "muted"}">${a.step || "Thinking…"}</div>
    ${a.queued ? html`<div class="muted small agent-queued">One more message waits for this answer.</div>` : ""}
    ${stopping ? html`
      <div class="agent-actions stopping">
        <span class="agent-stopping" role="status">${fa("spinner")} Stopping…</span>
        ${slow ? html`<button class="btn small" type="button" data-action="agents-refresh">Check again</button>` : ""}
      </div>
      <div class="muted small agent-stopping-note">It ends after the step it is on${slow ? ". Still waiting: a long command or a slow answer can take a while" : ""}.</div>`
    : html`<div class="agent-actions">
      <button class="btn small danger" type="button" data-action="agent-stop" data-kind="${a.kind}" data-id="${a.id}">${icon("close")} Stop</button>
    </div>`}
  </li>`;
}

export function renderAgents(list: AgentInfo[]): SafeHtml {
  for (const a of list) if (a.state === "stopping") { if (!stoppingSince.has(a.id)) stoppingSince.set(a.id, Date.now()); } else stoppingSince.delete(a.id);
  for (const id of [...stoppingSince.keys()]) if (!list.some((a) => a.id === id)) stoppingSince.delete(id);
  if (list.length === 0) {
    return html`<div class="agents-pane"><p class="muted pad agents-empty">Nothing is running. When a chat answers or a task works, it shows here with a Stop button.</p></div>`;
  }
  const stoppable = list.filter((a) => a.state !== "stopping").length;
  return html`<div class="agents-pane">
    <div class="agents-head">
      <span class="small muted">${String(list.length)} working now</span>
      ${stoppable > 1 ? html`<button class="btn small danger" type="button" data-action="agent-stop-all">Stop all</button>` : ""}
    </div>
    <ul class="agents-list">${list.map(card)}</ul>
  </div>`;
}
