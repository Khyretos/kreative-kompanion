export function initResize(shell: HTMLElement): void {
  type Side = "left" | "right";
  const MIN = 260;

  const storageKey = "kk.layout";
  type Layout = { left?: number; right?: number; leftCollapsed?: boolean; rightCollapsed?: boolean };
  let layout: Layout = {};

  function load(): void {
    try {
      const raw = localStorage.getItem(storageKey);
      if (!raw) return;
      layout = JSON.parse(raw);
    } catch {
      // ignore parse errors
    }
  }

  function save(): void {
    try {
      localStorage.setItem(storageKey, JSON.stringify(layout));
    } catch {
      // ignore
    }
  }

  const panel = (side: Side): HTMLElement | null => shell.querySelector<HTMLElement>(side === "left" ? "#left" : "#right");
  const width = (side: Side): number => (shell.hasAttribute(`data-${side}-collapsed`) ? 0 : Math.round(panel(side)?.getBoundingClientRect().width ?? 0));

  // While a handle is dragged the other panel does not change: its width is measured once, at the start, not on every
  // move (a layout read after every style write made the whole window lay out twice per move, which felt sluggish).
  let otherWidth: number | undefined;

  function clamp(side: Side, px: number): number {
    const other: Side = side === "left" ? "right" : "left";
    const max = Math.min(Math.round(window.innerWidth * 0.45), window.innerWidth - (otherWidth ?? width(other)) - 420);
    return Math.round(Math.max(MIN, Math.min(max, px)));
  }

  /** Sets a panel's width. `settle` (default) also saves it and updates the handle's values; a drag passes false and settles at its end. */
  function setWidth(side: Side, px: number, settle = true): void {
    const w = clamp(side, px);
    const prop = `--${side}-size`;
    shell.style.setProperty(prop, `${w}px`);
    layout[side] = w;
    if (!settle) return;
    save();
    updateAriaValues(side);
  }

  function setCollapsed(side: Side, on: boolean): void {
    const attr = `data-${side}-collapsed`;
    const prop = `--${side}-size`;
    if (on) {
      shell.setAttribute(attr, "true");
      shell.style.setProperty(prop, "0px");
    } else {
      shell.removeAttribute(attr);
      shell.style.removeProperty(prop);
    }
    layout[`${side}Collapsed`] = on;
    save();
    updateCollapseBtn(side);
  }

  function makeHandle(side: Side): HTMLDivElement {
    const el = document.createElement("div");
    el.className = "resize-handle";
    el.dataset.side = side;
    el.setAttribute("role", "separator");
    el.setAttribute("aria-orientation", "vertical");
    el.setAttribute("tabindex", "0");
    el.setAttribute("aria-label", side === "left" ? "Resize the projects panel" : "Resize the tasks panel");
    return el;
  }

  function makeCollapse(side: Side): HTMLButtonElement {
    const el = document.createElement("button");
    el.type = "button";
    el.className = "collapse-btn";
    el.dataset.side = side;
    el.setAttribute("aria-expanded", "true");
    const textOpen = side === "left" ? "‹" : "›";
    const labelHide = side === "left" ? "Hide the projects panel" : "Hide the tasks panel";
    el.textContent = textOpen;
    el.setAttribute("aria-label", labelHide);
    return el;
  }

  function updateAriaValues(side: Side): void {
    const handle = shell.querySelector<HTMLDivElement>(`.resize-handle[data-side='${side}']`);
    if (!handle) return;
    const rect = handle.getBoundingClientRect();
    const min = MIN;
    const max = Math.round(window.innerWidth * 0.45);
    const now = side === "left"
      ? Math.round(rect.left)
      : Math.round(shell.offsetWidth - rect.right);
    handle.setAttribute("aria-valuemin", String(min));
    handle.setAttribute("aria-valuemax", String(max));
    handle.setAttribute("aria-valuenow", String(now));
  }

  function updateCollapseBtn(side: Side): void {
    const btn = shell.querySelector<HTMLButtonElement>(`.collapse-btn[data-side='${side}']`);
    if (!btn) return;
    const isCollapsed = shell.hasAttribute(`data-${side}-collapsed`);
    const textOpen = side === "left" ? "‹" : "›";
    const textClosed = side === "left" ? "›" : "‹";
    const labelHide = side === "left" ? "Hide the projects panel" : "Hide the tasks panel";
    const labelShow = side === "left" ? "Show the projects panel" : "Show the tasks panel";
    btn.textContent = isCollapsed ? textClosed : textOpen;
    btn.setAttribute("aria-expanded", String(!isCollapsed));
    btn.setAttribute("aria-label", isCollapsed ? labelShow : labelHide);
  }

  function applySavedLayout(): void {
    if (!layout.left && !layout.right && !layout.leftCollapsed && !layout.rightCollapsed) return;
    if (typeof layout.left === "number") setWidth("left", layout.left);
    if (typeof layout.right === "number") setWidth("right", layout.right);
    if (typeof layout.leftCollapsed === "boolean") setCollapsed("left", layout.leftCollapsed);
    if (typeof layout.rightCollapsed === "boolean") setCollapsed("right", layout.rightCollapsed);
  }

  function handlePointerDown(e: PointerEvent): void {
    const handle = e.currentTarget as HTMLElement;
    const side = handle.dataset.side as Side;
    if (e.button !== 0) return;
    e.preventDefault();
    const startX = e.clientX;
    const startWidth = width(side);
    otherWidth = width(side === "left" ? "right" : "left");
    shell.classList.add("dragging");
    try { handle.setPointerCapture(e.pointerId); } catch { /* not supported: window listeners still work */ }
    // One layout per frame, however many pointer events the device sends.
    let want: number | undefined;
    let frame = 0;
    const apply = (): void => {
      frame = 0;
      if (want !== undefined) setWidth(side, want, false);
      want = undefined;
    };
    const move = (ev: PointerEvent): void => {
      const dx = ev.clientX - startX;
      want = side === "left" ? startWidth + dx : startWidth - dx;
      if (!frame) frame = requestAnimationFrame(apply);
    };
    const up = (): void => {
      if (frame) cancelAnimationFrame(frame);
      apply();
      otherWidth = undefined;
      shell.classList.remove("dragging");
      save();
      updateAriaValues(side);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  }

  function handleKeyDown(e: KeyboardEvent): void {
    const handle = e.target as HTMLDivElement;
    if (!handle.classList.contains("resize-handle")) return;
    const side = handle.dataset.side as Side;
    const step = e.shiftKey ? 64 : 16;

    if (e.key === "ArrowRight" && side === "left") {
      e.preventDefault();
      setWidth("left", width("left") + step);
    } else if (e.key === "ArrowLeft" && side === "left") {
      e.preventDefault();
      setWidth("left", width("left") - step);
    } else if (e.key === "ArrowLeft" && side === "right") {
      e.preventDefault();
      setWidth("right", width("right") + step);
    } else if (e.key === "ArrowRight" && side === "right") {
      e.preventDefault();
      setWidth("right", width("right") - step);
    } else if (e.key === "Home") {
      e.preventDefault();
      setWidth(side, MIN);
    } else if (e.key === "End") {
      e.preventDefault();
      setWidth(side, Math.round(window.innerWidth * 0.45));
    } else if (e.key === "Enter") {
      e.preventDefault();
      setCollapsed(side, !shell.hasAttribute(`data-${side}-collapsed`));
    }
    updateAriaValues(side);
    save();
  }

  function handleDblClick(e: MouseEvent): void {
    const handle = e.target as HTMLDivElement;
    if (handle.classList.contains("resize-handle")) {
      const side = handle.dataset.side as Side;
      shell.style.removeProperty(`--${side}-size`);
      delete layout[side];
      save();
      updateAriaValues(side);
    }
  }

  function handleCollapseClick(e: MouseEvent): void {
    const btn = e.target as HTMLButtonElement;
    if (btn.classList.contains("collapse-btn")) {
      const side = btn.dataset.side as Side;
      setCollapsed(side, !shell.hasAttribute(`data-${side}-collapsed`));
    }
  }

  // Opening a task from the sidebar shows the right panel even when it was collapsed.
  shell.addEventListener("kk-expand", (e) => {
    const side = (e as CustomEvent<Side>).detail;
    if (shell.hasAttribute(`data-${side}-collapsed`)) setCollapsed(side, false);
  });

  load();

  const handles = [makeHandle("left"), makeHandle("right")];
  const buttons = [makeCollapse("left"), makeCollapse("right")];

  shell.appendChild(handles[0]);
  shell.appendChild(buttons[0]);
  shell.appendChild(handles[1]);
  shell.appendChild(buttons[1]);

  handles.forEach((h) => {
    h.addEventListener("pointerdown", handlePointerDown);
    h.addEventListener("keydown", handleKeyDown);
    h.addEventListener("dblclick", handleDblClick);
  });

  buttons.forEach((b) => {
    b.addEventListener("click", handleCollapseClick);
  });

  applySavedLayout();

  window.addEventListener("resize", () => {
    if (!layout.left && !layout.right) return;
    if (typeof layout.left === "number" && !shell.hasAttribute("data-left-collapsed")) setWidth("left", layout.left);
    if (typeof layout.right === "number" && !shell.hasAttribute("data-right-collapsed")) setWidth("right", layout.right);
  });
}
