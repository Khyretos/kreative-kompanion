// MSG-MENU: the small menus that open from a message or a picture: the "…" menu (quick reactions and the actions
// below them), the reaction picker (the smiley) and a picture's menu. One menu at a time, drawn next to its button
// with `position: fixed` so no scrolling box clips it. Items are buttons with a `data-action`, so the page's own
// click handling runs them (the menu sits inside the app's root for that); the menu closes after the click.
import { mount } from "../core/html";
import { icon } from "./icons";

/** The reactions at the top of the "…" menu. */
export const QUICK = ["🦦", "👍", "❤️", "🎉", "👀", "🚀"];
/** The reaction picker: the quick ones, then more. */
export const PICKER = [...QUICK, "😄", "😮", "😢", "🙏", "💯", "🔥", "✅", "❌", "🤔", "👎"];

export interface MenuItem {
  label: string;
  /** A name from views/icons.ts. */
  icon?: string;
  action: string;
  data?: Record<string, string>;
}

export interface MenuSpec {
  /** Names the menu for screen readers. */
  label: string;
  /** Emoji buttons on top (`mine`: the ones you already gave, shown pressed). */
  emoji?: { messageId: string; list: string[]; mine: string[] };
  items?: MenuItem[];
}

let current: { pop: HTMLElement; anchor: HTMLElement; off: () => void } | undefined;

/** True while a menu is open (so Escape can close it before anything else). */
export const menuOpen = (): boolean => !!current;

export function closeMenu(refocus = false): void {
  if (!current) return;
  const { pop, anchor, off } = current;
  current = undefined;
  off();
  pop.remove();
  anchor.setAttribute("aria-expanded", "false");
  anchor.closest(".msg")?.classList.remove("menu-open");
  if (refocus && anchor.isConnected) anchor.focus();
}

function button(cls: string, label: string, action: string, data: Record<string, string> = {}): HTMLButtonElement {
  const b = document.createElement("button");
  b.type = "button";
  b.className = cls;
  b.setAttribute("role", "menuitem");
  b.dataset.action = action;
  for (const [k, v] of Object.entries(data)) b.dataset[k] = v;
  b.setAttribute("aria-label", label);
  return b;
}

/** Puts the menu beside its button: under it and right-aligned, or above it when there is no room below. */
function place(pop: HTMLElement, anchor: HTMLElement): void {
  const a = anchor.getBoundingClientRect();
  const w = pop.offsetWidth, h = pop.offsetHeight;
  const vw = document.documentElement.clientWidth, vh = document.documentElement.clientHeight;
  const left = Math.max(8, Math.min(vw - w - 8, a.right - w));
  let top = a.bottom + 6;
  if (top + h > vh - 8) top = Math.max(8, a.top - h - 6);
  pop.style.left = `${left}px`;
  pop.style.top = `${top}px`;
}

/** Opens a menu from `anchor` inside `root` (the app's root element); a second call for the same button closes it. */
export function openMenu(root: HTMLElement, anchor: HTMLElement, spec: MenuSpec): void {
  const same = current?.anchor === anchor;
  closeMenu();
  if (same) return;
  const pop = document.createElement("div");
  pop.className = "pop-menu";
  pop.setAttribute("role", "menu");
  pop.setAttribute("aria-label", spec.label);
  if (spec.emoji) {
    const row = document.createElement("div");
    row.className = spec.emoji.list.length > 6 ? "pop-emoji grid" : "pop-emoji";
    for (const e of spec.emoji.list) {
      const b = button(`pop-emoji-btn${spec.emoji.mine.includes(e) ? " mine" : ""}`, `React with ${e}`, "msg-react", { id: spec.emoji.messageId, emoji: e });
      b.setAttribute("aria-pressed", String(spec.emoji.mine.includes(e)));
      b.textContent = e;
      row.append(b);
    }
    pop.append(row);
  }
  if (spec.emoji && spec.items?.length) pop.append(Object.assign(document.createElement("hr"), { className: "pop-sep" }));
  for (const it of spec.items ?? []) {
    const b = button("pop-item", it.label, it.action, it.data);
    const ico = document.createElement("span");
    ico.className = "pop-ico";
    if (it.icon) mount(ico, icon(it.icon));
    const text = document.createElement("span");
    text.textContent = it.label;
    b.append(ico, text);
    pop.append(b);
  }
  root.append(pop);
  anchor.setAttribute("aria-expanded", "true");
  anchor.closest(".msg")?.classList.add("menu-open");
  place(pop, anchor);

  const items = (): HTMLElement[] => [...pop.querySelectorAll<HTMLElement>('[role="menuitem"]')];
  const onDown = (ev: Event): void => {
    const t = ev.target as Node;
    if (!pop.contains(t) && !anchor.contains(t)) closeMenu();
  };
  const onKey = (ev: KeyboardEvent): void => {
    if (ev.key === "Escape") { ev.preventDefault(); ev.stopPropagation(); closeMenu(true); return; }
    const all = items();
    const i = all.indexOf(document.activeElement as HTMLElement);
    const step = ev.key === "ArrowDown" || ev.key === "ArrowRight" ? 1 : ev.key === "ArrowUp" || ev.key === "ArrowLeft" ? -1 : 0;
    if (step) { ev.preventDefault(); all[(i + step + all.length) % all.length]?.focus(); }
    else if (ev.key === "Tab") closeMenu();
  };
  const onAway = (): void => closeMenu();
  const onClick = (): void => { setTimeout(() => closeMenu(), 0); }; // after the page's own handler has run the action
  document.addEventListener("pointerdown", onDown, true);
  document.addEventListener("keydown", onKey, true);
  window.addEventListener("resize", onAway);
  document.addEventListener("scroll", onAway, true);
  pop.addEventListener("click", onClick);
  current = { pop, anchor, off: () => {
    document.removeEventListener("pointerdown", onDown, true);
    document.removeEventListener("keydown", onKey, true);
    window.removeEventListener("resize", onAway);
    document.removeEventListener("scroll", onAway, true);
  } };
  items()[0]?.focus({ preventScroll: true });
}
