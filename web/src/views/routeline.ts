// LOOK-01: the route of a task as a line with five stops.
import { html, type SafeHtml } from "../core/html";
import { routeOf, routeText, type Stop } from "../core/route";
import type { CostLine, Task } from "../api/types";
import { icon } from "./icons";

export function renderRoute(t: Task, cost: CostLine | null): SafeHtml {
  const stops = routeOf(t);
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
    if (s.state === "now" || s.state === "you") {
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

  return html`<section class="route" aria-label="Route of this task">${sentence}<ol class="route-stops">${stops.map(stopItem)}</ol>${costLine}</section>`;
}
