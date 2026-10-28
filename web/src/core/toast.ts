// Toasts: one stack in the corner (bottom right, top on a phone), each with a close button and a short slide.
// Nothing here blocks the page: the stack itself takes no clicks, only the toasts do.
import { mount } from "./html";
import { fa } from "../views/faicons";

const REDUCED = () => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

function stack(): HTMLElement {
  let el = document.getElementById("toasts");
  if (!el) {
    el = document.createElement("div");
    el.id = "toasts";
    el.className = "toasts";
    document.body.append(el);
  }
  return el;
}

/** Put a toast element (built by the caller) in the stack, with a close button and an exit animation on remove(). */
export function mountToast(toast: HTMLElement): void {
  const close = document.createElement("button");
  close.type = "button";
  close.className = "toast-x";
  close.setAttribute("aria-label", "Dismiss");
  close.textContent = "×";
  const gone = toast.remove.bind(toast);
  let leaving = false;
  toast.remove = () => {
    if (leaving) return;
    leaving = true;
    if (REDUCED()) { gone(); return; }
    toast.classList.add("leaving");
    setTimeout(gone, 180);
  };
  close.addEventListener("click", () => toast.remove());
  toast.append(close);
  stack().append(toast);
}

/** The status icon at the start of a toast. */
function glyph(name: string): HTMLElement {
  const g = document.createElement("span");
  g.className = "toast-ico";
  mount(g, fa(name));
  return g;
}

let lastOk: HTMLElement | undefined;

/** A short "done" note (for example "Saved"); a new one replaces the one still showing. */
export function toastOk(text: string, ms = 2500): void {
  lastOk?.remove();
  const toast = document.createElement("div");
  toast.className = "toast ok";
  toast.setAttribute("role", "status");
  toast.append(glyph("circle-check"));
  const span = document.createElement("span");
  span.textContent = text;
  toast.append(span);
  mountToast(toast);
  lastOk = toast;
  setTimeout(() => { toast.remove(); if (lastOk === toast) lastOk = undefined; }, ms);
}

/** An error note: stays 8 seconds, or until it is closed. */
export function toastError(text: string): void {
  const toast = document.createElement("div");
  toast.className = "toast error";
  toast.setAttribute("role", "alert");
  toast.append(glyph("triangle-exclamation"));
  const span = document.createElement("span");
  span.textContent = text;
  toast.append(span);
  mountToast(toast);
  setTimeout(() => toast.remove(), 8000);
}
