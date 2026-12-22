// SOLO-01: steps 2 and 3 of the first start: a folder on a connected computer, then the first task there.
import { $, mount } from "./core/html";
import type { KompanionApi } from "./api/client";
import { firstWork, type FirstWork } from "./views/firstwork";

const HOURS = 30 * 24;
const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** The first line as the title, all of it as the goal, in the form a task needs. */
export function firstTask(text: string): { title: string; description: string } {
  const t = text.trim(), line = t.split("\n")[0].trim().replace(/\.$/, "");
  return { title: line.length > 80 ? `${line.slice(0, 79).trimEnd()}…` : line, description: `**Goal:** ${t}\n\n**Done when:** the goal is reached and nothing else changed.` };
}

/** What to run on the computer: one line for its own shell. */
export function installLine(os: FirstWork["os"], server: string, code: string): string {
  return os === "windows" ? `& ([scriptblock]::Create((irm ${server}/install.ps1))) ${code}` : `curl -fsSL ${server}/install.sh | sh -s -- ${code}`;
}

/** The folder as typed, without marks at the end; nothing when it is not a whole path, or a whole disk. */
export function wholeFolder(typed: string): string | undefined {
  const t = typed.trim(), path = t.replace(/[\\/]+$/, "");
  return /^(\/|[A-Za-z]:[\\/])[^\\/]/.test(path) ? path : undefined;
}

/** `done` gets the id of the task that was started, or nothing when the user skips. */
export function showFirstWork(root: HTMLElement, api: KompanionApi, done: (taskId?: string) => void): void {
  let s: FirstWork = { step: "folder", command: "", machines: [], machineId: "", folder: "", busy: false, error: "", os: "linux", noWindows: false, browse: null };
  let code = "";
  let open = true;
  let made: { project: string; task?: string } | undefined; // kept, so pressing Start again after an error makes nothing twice
  const typed = (sel: string) => root.querySelector<HTMLInputElement | HTMLTextAreaElement>(sel);
  /** Draws, and keeps what is typed and where the keyboard is. */
  const set = (more: Partial<FirstWork>) => {
    const at = document.activeElement?.id, task = typed("#first-task")?.value ?? "";
    s = { ...s, folder: typed("#first-folder")?.value ?? s.folder, ...more };
    mount(root, firstWork(s));
    const area = typed("#first-task");
    if (area) area.value = task;
    if (at) root.querySelector<HTMLElement>(`#${CSS.escape(at)}`)?.focus();
  };
  const problem = (e: unknown) => set({ busy: false, error: e instanceof Error ? e.message : String(e) });
  const leave = (task?: string) => { open = false; done(task); };

  const connected = async () => (await api.listMachines()).filter((m) => m.online && m.runnerVersion).map((m) => ({ id: m.id, name: m.name }));
  /** Until a computer is there: the install line, and a look every 2 seconds. */
  const wait = async () => {
    let until = 0;
    while (open && !s.machines.length) {
      try {
        const machines = await connected();
        if (!open) return;
        if (machines.length) {
          set({ machines, machineId: machines[0].id, error: "" });
          root.querySelector<HTMLElement>("#first-folder")?.focus();
          return;
        }
        if (Date.now() > until) {
          const p = await api.pairCode("");
          until = Date.parse(p.expiresAt) - 30_000; // the line works once, for a while
          code = p.code;
          const noWindows = !(await api.hasWindowsRunner());
          if (open) set({ command: installLine(s.os, location.origin, code), noWindows, error: "" });
        }
      } catch (e) { if (open) problem(e); }
      await pause(2000);
    }
  };

  /** Read and write in this folder. Commands are not in it, so Kompanion asks before it runs one. */
  const allow = async () => {
    const path = wholeFolder(s.folder);
    if (!path) return set({ error: "Use a whole path, like /home/you/projects/app or C:\\Users\\you\\app." });
    set({ busy: true, error: "", folder: path });
    try {
      let there = await api.checkFolder(s.machineId, path);
      if (there.state === "nogrant") {
        await api.addGrant(s.machineId, path, ["read", "write"], HOURS);
        for (let i = 0; i < 20 && there.state === "nogrant"; i++) { await pause(1000); there = await api.checkFolder(s.machineId, path); }
        if (there.state === "nogrant") throw new Error("The computer did not take the permission over yet. Try again.");
      }
      if (there.state !== "ok") throw new Error(there.message ?? "That folder can't be used.");
      if (!open) return;
      set({ step: "task", busy: false, folder: path, browse: null });
      root.querySelector<HTMLElement>("#first-task")?.focus();
    } catch (e) { if (open) problem(e); }
  };

  /** Opens a folder in the list and puts it in the box, so what is allowed is what is shown. */
  const look = async (path: string, from: string) => {
    set({ busy: true, error: "" });
    try {
      const browse = await api.browseFolders(s.machineId, path);
      if (!open) return;
      set({ busy: false, browse });
      typed("#first-folder")!.value = s.folder = browse.path;
      // The list is new: the keyboard stays in it, on the button that goes on from here.
      if (from) root.querySelector<HTMLElement>(".first-dir")?.focus(); else root.querySelector<HTMLElement>("#first-browse")?.focus();
    } catch (e) { if (open) { problem(e); root.querySelector<HTMLElement>("#first-browse")?.focus(); } }
  };

  const begin = async (text: string) => {
    if (!text.trim()) return;
    set({ busy: true, error: "" });
    try {
      if (!made) {
        const name = s.folder.split(/[\\/]/).pop()!;
        made = { project: (await api.createProject({ name })).id };
      }
      await api.setProjectSettings(made.project, { repoFolder: s.folder, repoMachineId: s.machineId });
      made.task ??= (await api.createTask({ projectId: made.project, ...firstTask(text) })).id;
      await api.updateTask(made.task, firstTask(text));
      await api.startTask(made.task, s.machineId, s.folder, "");
      if (open) leave(made.task);
    } catch (e) { if (open) problem(e); }
  };

  root.addEventListener("change", (ev) => {
    const el = ev.target as HTMLSelectElement;
    if (el.id === "first-machine") set({ machineId: el.value, browse: null });
    if (el.name === "os") {
      const os = el.value as FirstWork["os"];
      set({ os, command: code && installLine(os, location.origin, code) });
      root.querySelector<HTMLElement>("[name=os]:checked")?.focus();
    }
  });
  root.addEventListener("click", (ev) => {
    const b = (ev.target as HTMLElement).closest("button");
    if (b?.id === "first-skip") leave();
    if (b?.id === "first-browse") { if (s.browse) set({ browse: null }); else { set({}); void look(wholeFolder(s.folder) ?? "", ""); } }
    if (b?.dataset.dir) void look(b.dataset.dir, "list");
    if (b?.id === "first-copy") void navigator.clipboard.writeText(s.command).then(() => { b.textContent = "Copied"; }, () => typed("#first-line")?.select());
  });
  root.addEventListener("submit", (ev) => {
    ev.preventDefault();
    if (s.busy) return;
    if (s.step === "folder") { set({}); if (s.machines.length) void allow(); } else void begin(typed("#first-task")?.value ?? "");
  });
  set({});
  $("h1", root).focus?.();
  void wait();
}
