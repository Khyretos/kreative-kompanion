import { html, type SafeHtml } from "../core/html";
import { icon } from "./icons";
import { fromTool, renderOutput, splitExit } from "../core/output";
import { kindOf, styleOf } from "../core/cardtypes";
import { fa } from "./faicons";
import { currentCardStyle, KIND_ICON } from "./conversation";

export interface ActivityItem {
  at: string;
  kind: string;
  state?: string;
  text: string;
  machineId: string;
  machine: string;
  chatId?: string;
  chat?: string;
  id?: string;
  tool?: Record<string, unknown>;
  result?: string | null;
  grant?: string | null;
  target?: string;
  detail?: string;
}

export interface ActivityFilter {
  machine?: string;
  chat?: string;
  failedOnly?: boolean;
}

const STATE: Record<string, string> = {
  done: "done",
  failed: "failed",
  refused: "not allowed",
  denied: "declined",
  pending: "waiting",
  approved: "running",
  always: "running",
  granting: "running",
  running: "running",
};

/** Steps the user opened stay open across re-draws (a card is closed until it is clicked). */
export const openActs = new Set<string>();

export function stepKey(it: ActivityItem): string {
  return it.id ?? `${it.at}|${it.text}`;
}

/** The first line of a step's output (without the exit line) and how many lines follow it. */
export function peekOf(result: string | null | undefined): { line: string; more: number } {
  if (!result) return { line: "", more: 0 };
  const lines = splitExit(result).body.split("\n").map((l) => l.trim()).filter(Boolean);
  return { line: lines[0] ?? "", more: Math.max(0, lines.length - 1) };
}

export function ago(iso: string, now = Date.now()): string {
  const diff = now - Date.parse(iso);
  const mins = Math.floor(diff / 60000);
  if (mins < 1) return "just now";
  if (mins < 60) return `${mins} min ago`;
  const hours = Math.floor(mins / 60);
  if (hours < 24) return `${hours} h ago`;
  return new Date(iso).toLocaleDateString();
}

function dayLabel(iso: string): string {
  const d = new Date(iso);
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  const yesterday = new Date(today);
  yesterday.setDate(yesterday.getDate() - 1);

  if (d.getTime() === today.getTime()) return "Today";
  if (d.getTime() === yesterday.getTime()) return "Yesterday";
  return d.toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" });
}

export function card(it: ActivityItem): SafeHtml {
  const stateClass = it.state ?? "";
  const stateText = STATE[it.state ?? ""] ?? it.state;
  const timeTitle = new Date(it.at).toLocaleString();

  if (it.kind === "step") {
    // ACTIVITY-CARD: the same layout as a fact: a header (the kind's plain icon, what it did, its state), a dark body (the
    // first line of the output while closed, all of it when opened) and a footer (kind, computer, when).
    const key = stepKey(it);
    const kind = kindOf(it.tool);
    const look = styleOf(kind, currentCardStyle());
    const open = openActs.has(key);
    const peek = peekOf(it.result);
    return html`<div class="act-step ${stateClass}${open ? " is-open" : ""}" data-id="${key}">
      <details class="act-card" ${open ? "open" : ""}>
        <summary data-action="act-toggle" data-id="${key}" title="${it.text}">
          <span class="act-head">
            <span class="act-ico" style="--kind:${look.color}">${fa(KIND_ICON[kind])}</span>
            <span class="act-text">${it.text}</span>
            <span class="chip ${stateClass}">${stateText}</span>
          </span>
        </summary>
        ${it.grant ? html`<p class="act-grant muted small">${icon("pin")} ${it.grant}</p>` : ""}
        ${it.result ? renderOutput(fromTool(it.tool, it.result, it.machine)) : html`<p class="act-none">No output.</p>`}
      </details>
      <div class="act-peek" data-action="act-toggle" data-id="${key}">${peek.line
        ? html`<span class="act-peek-line">${peek.line}</span>${peek.more ? html`<span class="act-more">+${peek.more} ${peek.more === 1 ? "line" : "lines"}</span>` : ""}`
        : html`<span class="act-peek-line act-none">No output.</span>`}</div>
      <div class="act-foot">
        <span class="chip act-kind">${look.label}</span>
        <span class="act-foot-meta">${it.machine} · <time datetime="${it.at}" title="${timeTitle}">${ago(it.at)}</time></span>
      </div>
    </div>`;
  }

  const actionText =
    it.kind === "grant" ? "Allowed" : it.kind === "revoke" ? "Removed" : "Refused";
  const mainText = it.target ?? it.text;

  // A grant, a removed grant or a refusal is the same card as a step: header (icon, what, chip), dark body (the detail; for
  // a refusal the tool that was refused), footer (kind, computer, when). It is a note, so it does not fold.
  const kindLabel = it.kind === "grant" ? "Grant" : it.kind === "revoke" ? "Revoked" : "Refused";
  return html`<div class="act-step act-note ${it.kind}" data-id="${stepKey(it)}">
    <div class="act-note-head">
      <span class="act-head">
        <span class="act-ico">${icon("pin")}</span>
        <span class="act-text">${actionText} ${mainText}</span>
        <span class="chip ${it.kind}">${actionText}</span>
      </span>
    </div>
    <div class="act-peek act-static"><span class="act-peek-line${it.detail ? "" : " act-none"}">${it.detail ?? "No details."}</span></div>
    <div class="act-foot">
      <span class="chip act-kind">${kindLabel}</span>
      <span class="act-foot-meta">${it.machine} · <time datetime="${it.at}" title="${timeTitle}">${ago(it.at)}</time></span>
    </div>
  </div>`;
}

export function renderActivity(items: ActivityItem[], filter: ActivityFilter, weekly?: import("../api/types").WeeklyCosts): SafeHtml {
  const week = weekly && weekly.tasks
    ? html`<section class="activity-costs act-week" aria-label="Last 7 days">
        <h4 class="act-week-head">Last 7 days</h4>
        <dl class="act-week-stats">
          <div><dt>Coder</dt><dd>${weekly.coderOutput.toLocaleString("en")} tokens</dd></div>
          <div><dt>Claude</dt><dd>${weekly.claudeOutput.toLocaleString("en")} tokens</dd></div>
          <div><dt>Tasks</dt><dd>${weekly.tasks}</dd></div>
          <div><dt>Coder's share</dt><dd class="act-share">${Math.round(weekly.coderShare * 100)} %</dd></div>
        </dl>
      </section>`
    : html``;
  const machines = Array.from(new Set(items.map((i) => i.machine))).sort();
  const chats = Array.from(new Set(items.filter((i) => i.chatId).map((i) => i.chatId))).sort();

  const filtered = items.filter((item) => {
    if (filter.machine && item.machine !== filter.machine) return false;
    if (filter.chat && item.chatId !== filter.chat) return false;
    if (filter.failedOnly) {
      const isFailedState = ["failed", "refused", "denied"].includes(item.state ?? "");
      const isRefusedKind = item.kind === "refused";
      if (!isFailedState && !isRefusedKind) return false;
    }
    return true;
  });

  if (filtered.length === 0) {
    return html`<p class="muted pad">Nothing here yet.</p>`;
  }

  const groupedByDay = groupByDay(filtered);

  return html`
    <div class="activity-pane">
    ${week}
    <div class="act-filters">
      <select id="activity-machine" class="small-select" aria-label="Computer">
        <option value="">All computers</option>
        ${machines.map((m) => html`<option value="${m}">${m}</option>`)}
      </select>
      <select id="activity-chat" class="small-select" aria-label="Chat">
        <option value="">All chats</option>
        ${chats.map((c) => html`<option value="${c}">${c}</option>`)}
      </select>
      <label class="act-toggle">
        <input type="checkbox" id="activity-failed" ${filter.failedOnly ? "checked" : ""}> Failed only
      </label>
    </div>
    ${groupedByDay.map((dayGroup) => {
      const dayItems = dayGroup.items;
      const dayChats = Array.from(new Set(dayItems.filter((i) => i.chatId).map((i) => i.chatId))).sort();
      const nonChatItems = dayItems.filter((i) => !i.chatId);

      return html`
        <section class="act-day">
          <h4 class="act-day-head">${dayLabel(dayGroup.day)}</h4>
          ${dayChats.map((chatId) => {
            const chatItems = dayItems.filter((i) => i.chatId === chatId);
            const firstItem = chatItems[0];
            return html`
              <details class="act-chat" open>
                <summary>
                  <button class="linklike" data-action="open-chat" data-id="${chatId}">
                    ${firstItem.chat || "Chat"}
                  </button>
                  <span class="muted small">${chatItems.length} step(s) on ${firstItem.machine}</span>
                </summary>
                ${chatItems.map(card)}
              </details>
            `;
          })}
          ${nonChatItems.map(card)}
        </section>
      `;
    })}
    </div>
  `;
}

export function groupByDay(items: ActivityItem[]): { day: string; items: ActivityItem[] }[] {
  const map = new Map<string, ActivityItem[]>();
  for (const item of items) {
    const label = dayLabel(item.at);
    if (!map.has(label)) {
      map.set(label, []);
    }
    map.get(label)!.push(item);
  }
  return Array.from(map.entries()).map(([day, list]) => ({ day, items: list }));
}
