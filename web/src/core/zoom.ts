// ZOOM-01: the size of everything in the app, for people who find the text small. Ctrl + scroll and Ctrl + plus /
// minus / 0 (Cmd on a Mac) change it in steps, and Settings > Appearance has the same three buttons. The stylesheet
// sizes everything in rem, so one number on the page's root scales text, icons and spacing together. It is the app's
// own zoom (a webview such as the desktop app has none), kept on this device.
import { toastOk } from "./toast";

const KEY = "kk-zoom";
const NOTE_KEY = "kk-zoom-note";
/** The sizes Ctrl+plus and Ctrl+minus walk through (1 = 100%). */
export const STEPS = [0.75, 0.85, 1, 1.15, 1.3, 1.5, 1.75, 2];

/** The step after `current` in a direction (+1 bigger, -1 smaller); the end of the list stays the end. */
export function nextStep(current: number, dir: 1 | -1): number {
  let nearest = 0;
  STEPS.forEach((s, i) => { if (Math.abs(s - current) < Math.abs(STEPS[nearest]! - current)) nearest = i; });
  return STEPS[Math.max(0, Math.min(STEPS.length - 1, nearest + dir))]!;
}

/** A saved value as a safe zoom: a number inside the range, else 1. */
export function clean(raw: unknown): number {
  const n = typeof raw === "string" ? Number(raw) : typeof raw === "number" ? raw : NaN;
  return Number.isFinite(n) && n >= STEPS[0]! && n <= STEPS[STEPS.length - 1]! ? n : 1;
}

/** Whether zooming says the new size in a note (on unless turned off in Settings > Appearance). */
export function getZoomNote(): boolean {
  try { return localStorage.getItem(NOTE_KEY) !== "off"; } catch { return true; }
}

export function setZoomNote(on: boolean): void {
  try { if (on) localStorage.removeItem(NOTE_KEY); else localStorage.setItem(NOTE_KEY, "off"); } catch { /* private window: this tab only */ }
}

let current = 1;

export const zoomLevel = (): number => current;

function apply(f: number): void {
  current = f;
  document.documentElement.style.fontSize = f === 1 ? "" : `${Math.round(f * 100)}%`;
  const out = document.getElementById("zoom-value");
  if (out) out.textContent = `${Math.round(f * 100)}%`;
}

/** Sets the zoom, remembers it and says so in a short toast (`say` false: just apply it). */
export function setZoom(f: number, say = true): void {
  apply(f);
  try { if (f === 1) localStorage.removeItem(KEY); else localStorage.setItem(KEY, String(f)); } catch { /* private window: this tab only */ }
  if (say && getZoomNote()) toastOk(`Text size ${Math.round(f * 100)}%`, 1800);
}

export function zoomBy(dir: 1 | -1): void {
  setZoom(nextStep(current, dir));
}

/** Applies the saved zoom and listens for the keys and the wheel. Call once, at start. */
export function initZoom(): void {
  try { apply(clean(localStorage.getItem(KEY))); } catch { apply(1); }
  window.addEventListener("keydown", (ev) => {
    if (!(ev.ctrlKey || ev.metaKey) || ev.altKey) return;
    if (ev.key === "+" || ev.key === "=") { ev.preventDefault(); zoomBy(1); }
    else if (ev.key === "-" || ev.key === "_") { ev.preventDefault(); zoomBy(-1); }
    else if (ev.key === "0") { ev.preventDefault(); setZoom(1); }
  });
  // A mouse wheel notch is one step; a trackpad pinch (a stream of small ctrl+wheel events) adds up to one step per 60.
  let sum = 0;
  let lastWheel = 0;
  window.addEventListener("wheel", (ev) => {
    if (!(ev.ctrlKey || ev.metaKey)) return;
    ev.preventDefault();
    if (ev.timeStamp - lastWheel > 400) sum = 0; // a pause: the next turn starts fresh
    lastWheel = ev.timeStamp;
    sum += ev.deltaY * (ev.deltaMode === 1 ? 33 : ev.deltaMode === 2 ? 800 : 1); // lines (Firefox) and pages to pixels
    if (Math.abs(sum) < 60) return;
    zoomBy(sum < 0 ? 1 : -1);
    sum = 0;
  }, { passive: false });
}
