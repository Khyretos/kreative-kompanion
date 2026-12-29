// TOAST: the one place that shows short messages ("Saved", an error, "Archived x · Undo").
// They sit in the bottom-right corner (the top on a phone), away from the message box, slide in and
// out, close with their × (or Esc when focused), and wait while the pointer or focus is on them.
// A toast with the same `key` replaces the one before it, so repeated saves do not pile up.
import { fragment, html } from "./html";
import { icon } from "../views/icons";

export type ToastKind = "info" | "success" | "error";
export type ToastClose = "timeout" | "dismiss" | "action" | "replaced";

export interface ToastOptions {
  kind?: ToastKind;
  /** A button next to the text ("Undo"); the toast closes after it runs. */
  action?: { label: string; run: () => void };
  /** How long it stays in milliseconds; 0 stays until closed. Default 6 s, errors 9 s. */
  ms?: number;
  /** An extra class (tests and styles hook on it). */
  className?: string;
  /** A toast with this key replaces the one still showing. */
  key?: string;
  onClose?: (why: ToastClose) => void;
}

export interface ToastHandle {
  el: HTMLElement;
  close(): void;
}

const ICON: Record<ToastKind, string> = { info: "fa-circle-info", success: "fa-circle-check", error: "fa-triangle-exclamation" };
const MAX_SHOWN = 4;

interface Live { el: HTMLElement; key?: string; close(why: ToastClose, instant?: boolean): void }
const live: Live[] = [];

const reduced = () => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;

function host(): HTMLElement {
  let h = document.getElementById("toasts");
  if (!h) {
    h = document.createElement("div");
    h.id = "toasts";
    h.className = "toasts";
    h.setAttribute("role", "region");
    h.setAttribute("aria-label", "Notifications");
    h.addEventListener("keydown", (ev) => {
      if (ev.key !== "Escape") return;
      const t = live.find((x) => x.el.contains(ev.target as Node));
      if (t) { ev.preventDefault(); t.close("dismiss"); }
    });
    document.body.append(h);
  }
  return h;
}

export function toast(message: string, opts: ToastOptions = {}): ToastHandle {
  const kind = opts.kind ?? "info";
  const ms = opts.ms ?? (kind === "error" ? 9_000 : 6_000);
  if (opts.key) for (const t of [...live]) if (t.key === opts.key) t.close("replaced", true);

  const el = fragment(html`<div class="toast toast-${kind} ${opts.className ?? ""}" role="${kind === "error" ? "alert" : "status"}">
    <span class="toast-icon">${icon(ICON[kind])}</span>
    <span class="toast-text"></span>
    ${opts.action ? html`<button type="button" class="btn small toast-action"></button>` : ""}
    <button type="button" class="icon-btn toast-close" aria-label="Dismiss" title="Dismiss">${icon("close")}</button>
    ${ms > 0 ? html`<span class="toast-bar"></span>` : ""}
  </div>`);
  (el.querySelector(".toast-text") as HTMLElement).textContent = message;
  const actionBtn = el.querySelector<HTMLButtonElement>(".toast-action");
  if (actionBtn && opts.action) actionBtn.textContent = opts.action.label;
  const bar = el.querySelector<HTMLElement>(".toast-bar");
  if (bar) bar.style.animationDuration = `${ms}ms`;

  let closed = false;
  let timer: number | undefined;
  let remaining = ms;
  let startedAt = 0;
  const run = () => {
    if (ms <= 0 || closed || timer !== undefined) return;
    startedAt = performance.now();
    timer = window.setTimeout(() => entry.close("timeout"), Math.max(remaining, 0));
    el.classList.remove("paused");
  };
  const hold = () => {
    if (timer === undefined) return;
    clearTimeout(timer);
    timer = undefined;
    remaining -= performance.now() - startedAt;
    el.classList.add("paused");
  };
  const entry: Live = {
    el,
    key: opts.key,
    close(why, instant = false) {
      if (closed) return;
      closed = true;
      clearTimeout(timer);
      const at = live.indexOf(entry);
      if (at >= 0) live.splice(at, 1);
      let done = false;
      const finish = () => {
        if (done) return;
        done = true;
        el.remove();
        opts.onClose?.(why);
      };
      if (instant || reduced()) { finish(); return; }
      el.classList.add("leaving");
      el.addEventListener("animationend", (ev) => { if (ev.target === el) finish(); });
      window.setTimeout(finish, 400); // if the animation never reports (a hidden tab)
    },
  };
  actionBtn?.addEventListener("click", () => { opts.action?.run(); entry.close("action"); });
  el.querySelector(".toast-close")?.addEventListener("click", () => entry.close("dismiss"));
  el.addEventListener("mouseenter", hold);
  el.addEventListener("mouseleave", run);
  el.addEventListener("focusin", hold);
  el.addEventListener("focusout", run);

  host().append(el);
  live.push(entry);
  while (live.length > MAX_SHOWN) live[0].close("replaced");
  run();
  return { el, close: () => entry.close("dismiss") };
}

/** "<what> saved": the confirmation after a setting is stored. One at a time, short. */
export function saved(what = "Settings"): ToastHandle {
  return toast(`${what} saved`, { kind: "success", ms: 2_400, key: "saved" });
}
