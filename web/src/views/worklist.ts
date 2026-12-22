// LOOK-01: the sidebar's work list: Needs you, Working, Ready to review, Done.
import { html, type SafeHtml } from "../core/html";
import type { WorkList, WorkRow } from "../core/worklist";
import { icon } from "./icons";

export const WORK_SHOWN = 20;
export interface WorkView { taskId: string | undefined; chatId: string | undefined; toggled: ReadonlySet<string> }

function row(r: WorkRow, v: WorkView, taskOpen: boolean): SafeHtml {
  const current = r.kind === "task" ? r.id === v.taskId : !taskOpen && r.id === v.chatId;
  const side = r.lines
    ? html`<span class="lines"><span class="add">+${r.lines.added}</span> <span class="del">-${r.lines.removed}</span></span>`
    : r.time
      ? html`<span class="work-time">${r.time}</span>`
      : "";

  return html`<li><button class="work-row" type="button" data-action="${r.kind === "task" ? "open-task" : "open-chat"}" data-id="${r.id}" ${current ? html`aria-current="true"` : ""}>
      <span class="work-top"><span class="work-project">${r.project || "Chat"}</span>${side}</span>
      <span class="work-title item-title">${r.title}</span>
      ${r.detail ? html`<span class="work-detail item-detail ${r.tone}">${r.detail}</span>` : ""}
    </button></li>`;
}

function rows(id: string, list: WorkRow[], v: WorkView, taskOpen: boolean): SafeHtml {
  const more = id === "needs" ? 0 : list.length - WORK_SHOWN; // what needs you is never cut
  const all = v.toggled.has(`work-all-${id}`);
  return html`<ul class="work-list">${(more > 0 && !all ? list.slice(0, WORK_SHOWN) : list).map((r) => row(r, v, taskOpen))}
    ${more > 0 ? html`<li><button class="work-more" type="button" data-action="nav-fold" data-section="work-all-${id}" aria-expanded="${all ? "true" : "false"}">${all ? "Show fewer" : `${more} more`}</button></li>` : ""}</ul>`;
}

function group(id: string, title: string, list: WorkRow[], v: WorkView, taskOpen: boolean, cls = ""): SafeHtml {
  if (list.length === 0) return html``;
  return html`<section class="work-group"><h2 class="section-head${cls}">${title} <span class="count">${list.length}</span></h2>${rows(id, list, v, taskOpen)}</section>`;
}

function fold(id: string, label: SafeHtml, list: WorkRow[], v: WorkView, taskOpen: boolean): SafeHtml {
  if (list.length === 0) return html``;
  const open = v.toggled.has(`work-${id}`);
  return html`<section class="work-group"><h2 class="section-head"><button class="work-fold" type="button" data-action="nav-fold" data-section="work-${id}" aria-expanded="${open ? "true" : "false"}">${label}${icon(open ? "chevron-down" : "chevron-right")}</button></h2>${open ? rows(id, list, v, taskOpen) : ""}</section>`;
}

export function renderWorkList(w: WorkList, v: WorkView): SafeHtml {
  const lists = [w.needs, w.working, w.waiting, w.review, w.done];
  // A task's chat can be a row of its own: the open task is the one that is marked.
  const taskOpen = lists.some((l) => l.some((r) => r.kind === "task" && r.id === v.taskId));
  const failed = w.done.filter((r) => r.tone === "bad").length;

  if (lists.every((l) => l.length === 0)) {
    return html`<div class="work"><p class="muted small work-empty">Nothing to do yet. Start a chat and hand over a task.</p></div>`;
  }

  return html`<div class="work">
    ${group("needs", "Needs you", w.needs, v, taskOpen, " attn")}
    ${group("working", "Working", w.working, v, taskOpen)}
    ${fold("waiting", html`<span>${w.waiting.length} waiting to start</span>`, w.waiting, v, taskOpen)}
    ${group("review", "Ready to review", w.review, v, taskOpen)}
    ${fold("done", html`<span>Done <span class="count">${w.done.length}</span></span>${failed ? html`<span class="work-failed">${failed} failed</span>` : ""}`, w.done, v, taskOpen)}
  </div>`;
}
