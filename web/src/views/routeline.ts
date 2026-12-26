// LOOK-01: the route of a task as a line with five stops.
import { html, type SafeHtml } from "../core/html";
import { routeOf, routeText, type Stop } from "../core/route";
import { asksYou, toReview } from "../core/worklist";
import type { AgentInfo } from "../api/client";
import type { CostLine, Task } from "../api/types";
import { icon } from "./icons";

export function renderRoute(t: Task, cost: CostLine | null, agents: readonly AgentInfo[]): SafeHtml {
  const stops = routeOf(t, asksYou(t, agents));
  const here = stops.find((s) => s.state === "you") ?? stops.find((s) => s.state === "now");
  const text = routeText(stops);

  const sentence = text.endsWith("Your turn.")
    ? html`<p class="route-text">${text.slice(0, -"Your turn.".length)}<strong class="attn">Your turn.</strong></p>`
    : html`<p class="route-text">${text}</p>`;

  const sign = (s: Stop) => {
    switch (s.state) {
      case "done": return icon("check");
      case "failed": return icon("close");
      case "you": return icon("chevron-right");
      default: return "";
    }
  };

  const stopItem = (s: Stop) => {
    if (s === here) {
      return html`<li class="route-stop s-${s.state}" aria-current="step">
        <span class="route-dot">${sign(s)}</span>
        <span class="route-name">${s.label}</span>
        <span class="route-detail">${s.detail}</span>
      </li>`;
    }
    return html`<li class="route-stop s-${s.state}">
      <span class="route-dot">${sign(s)}</span>
      <span class="route-name">${s.label}</span>
      <span class="route-detail">${s.detail}</span>
    </li>`;
  };

  const k = (n: number): string => n >= 1000 ? `${Math.round(n / 1000)}k` : String(n);

  const costLine = cost && (cost.coder.output + cost.claude.output) > 0
    ? html`<p class="route-cost">${k(cost.coder.output)} tokens on your own card, ${k(cost.claude.output)} in the cloud</p>`
    : null;

  // REVIEW-01: the way to the changes; only a task with its own copy has them.
  const look = t.branch ? html`<p class="route-look"><button class="btn small ${toReview(t) ? "primary" : ""}" type="button" data-action="open-changes" data-id="${t.id}">${icon("diff")} See the changes</button></p>` : null;

  return html`<section class="route" aria-label="Route of this task">${sentence}<ol class="route-stops">${stops.map(stopItem)}</ol>${look}${costLine}</section>`;
}
