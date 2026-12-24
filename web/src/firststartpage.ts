// SOLO-01: the first start: shows the models the server finds on this computer until one is picked, or it is skipped.
import { $, mount } from "./core/html";
import type { KompanionApi } from "./api/client";
import { firstStart, type FirstStartState } from "./views/firststart";

export function showFirstStart(root: HTMLElement, api: KompanionApi, done: (picked: boolean) => void): void {
  let s: FirstStartState = { servers: null, picked: "", busy: false, error: "" };
  /** Draws, and keeps the keyboard where it was. */
  const set = (more: Partial<FirstStartState>) => {
    const at = document.activeElement as HTMLInputElement | null;
    const value = at?.name === "first-model" ? at.value : "";
    const id = at?.id ?? "";
    s = { ...s, ...more };
    mount(root, firstStart(s));
    const back = value ? [...root.querySelectorAll<HTMLInputElement>('input[name="first-model"]')].find((i) => i.value === value) : id ? root.querySelector<HTMLElement>(`#${CSS.escape(id)}`) : null;
    back?.focus();
  };
  const problem = (e: unknown) => set({ busy: false, error: e instanceof Error ? e.message : String(e) });

  const look = async () => {
    set({ servers: null, picked: "", busy: true, error: "" });
    try {
      const servers = await api.firstStart();
      const first = servers.find((x) => x.models.length);
      set({ servers, picked: first ? `${first.id}::${first.models[0]}` : "", busy: false });
    } catch (e) {
      set({ servers: [] });
      problem(e);
    }
  };
  const finish = async (pick?: { server: string; model: string }) => {
    set({ busy: true, error: "" });
    try {
      await api.pickFirstModel(pick);
      done(!!pick);
    } catch (e) { problem(e); }
  };

  root.addEventListener("change", (ev) => {
    const el = ev.target as HTMLInputElement;
    if (el.name === "first-model") set({ picked: el.value });
  });
  root.addEventListener("click", (ev) => {
    const id = (ev.target as HTMLElement).closest("button")?.id;
    if (id === "first-again") void look();
    if (id === "first-skip") void finish();
  });
  root.addEventListener("submit", (ev) => {
    ev.preventDefault();
    const at = s.picked.indexOf("::");
    if (at > 0 && !s.busy) void finish({ server: s.picked.slice(0, at), model: s.picked.slice(at + 2) });
  });
  void look().then(() => { if (document.activeElement === document.body) $("h1", root).focus?.(); });
}
