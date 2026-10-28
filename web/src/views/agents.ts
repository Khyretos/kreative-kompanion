// AGENTS-01: the Agents tab: what is working now (chat answers and running tasks), each with what it
// is doing and a Stop button. The number on the tab is how many there are.
import { html, type SafeHtml } from "../core/html";
import type { AgentInfo } from "../api/client";
import { icon } from "./icons";
import { elapsedText } from "./conversation";

const STATE: Record<AgentInfo["state"], string> = {
  working: "Working",
  approval: "Waiting for you",
  stopping: "Stopping…",
};

function card(a: AgentInfo): SafeHtml {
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
    <div class="agent-actions">
      <button class="btn small danger" type="button" data-action="agent-stop" data-kind="${a.kind}" data-id="${a.id}" ${a.state === "stopping" ? "disabled" : ""}>${icon("close")} ${a.state === "stopping" ? "Stopping…" : "Stop"}</button>
    </div>
  </li>`;
}

export function renderAgents(list: AgentInfo[]): SafeHtml {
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
