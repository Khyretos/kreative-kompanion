// MCP-ADD: adding, changing, checking and removing the user's own MCP servers. The form stands in a dialog, so the live
// updates of the page behind it never touch what is being typed.
import type { KompanionApi } from "./api/client";
import type { McpConfirm, McpDraft } from "./api/types";
import { $, mount } from "./core/html";
import { toastError, toastOk } from "./core/toast";
import { store } from "./state";
import { draftOfServer, emptyDraft, renderMcpConfirm, renderMcpForm } from "./views/mcpform";

let api: KompanionApi;
const words = (e: unknown): string => (e instanceof Error ? e.message : String(e));
const refocus = (selector: string) => requestAnimationFrame(() => document.querySelector<HTMLElement>(`#caps ${selector}`)?.focus());

/** Reads the servers and their state again; the names in a chat's Tools menu come along. */
async function refresh(): Promise<void> {
  const [mcpOwn, capabilities, status] = await Promise.all([api.mcpServers(), api.getCapabilities(), api.status()]);
  store.set({ mcpOwn, capabilities, mcpServers: status.mcp ?? [], mcpInfo: status.mcpInfo ?? {} });
}

function open(draft: McpDraft, from: string): void {
  const d = document.createElement("dialog");
  d.className = "perm-dialog mcp-dialog";
  d.setAttribute("aria-labelledby", "mcp-form-h");
  let now = draft;
  let confirm: McpConfirm | undefined;
  let error: string | undefined;
  let busy = false;
  let saved = false;

  const draw = (focus?: string) => {
    const s = store.get();
    const own = s.mcpOwn;
    const machines = s.machines.map((m) => ({ id: m.id, name: m.name, online: m.online }));
    mount(d, confirm ? renderMcpConfirm(confirm, busy, error) : renderMcpForm({ draft: now, machines, http: !!own?.http, secretDirs: own?.secretDirs ?? [], error, busy }));
    if (focus) d.querySelector<HTMLElement>(focus)?.focus();
  };
  const read = (): McpDraft => {
    const form = d.querySelector<HTMLFormElement>("#mcp-form");
    if (!form) return now;
    const typed = Object.fromEntries([...new FormData(form)].map(([k, v]) => [k, String(v)])) as Partial<McpDraft>;
    return { ...now, ...typed };
  };
  const save = async (confirmed?: string) => {
    if (busy) return;
    now = { ...read(), confirmed };
    busy = true;
    error = undefined;
    draw();
    try {
      const answer = await api.saveMcpServer(now);
      busy = false;
      if ("confirm" in answer) {
        // Also when the computer would get another command than the one just allowed: it is shown again.
        confirm = answer.confirm;
        return draw('[data-mcp="back"]');
      }
      saved = true;
      d.close();
      toastOk(now.id ? `${answer.name} is saved.` : `${answer.name} is added. Turn it on in a chat with Tools.`);
      await refresh();
      refocus(`[data-action="mcp-edit"][data-id="${CSS.escape(answer.id)}"]`);
    } catch (e) {
      busy = false;
      error = words(e);
      draw(confirm ? '[data-mcp="allow"]' : '[type="submit"]');
    }
  };

  d.addEventListener("submit", (ev) => { ev.preventDefault(); void save(); });
  d.addEventListener("change", (ev) => {
    if ((ev.target as HTMLInputElement).name !== "kind") return;
    now = read();
    error = undefined;
    draw(`[name="kind"][value="${now.kind}"]`);
  });
  d.addEventListener("click", (ev) => {
    const what = (ev.target as HTMLElement).closest<HTMLElement>("[data-mcp]")?.dataset.mcp;
    if (what === "cancel") d.close();
    if (what === "back") { confirm = undefined; error = undefined; draw("#mcp-command"); }
    if (what === "allow") void save(confirm?.command);
  });
  d.addEventListener("close", () => { d.remove(); if (!saved) refocus(from); });
  draw();
  $("body").append(d);
  d.showModal();
  d.querySelector<HTMLElement>("#mcp-name")?.focus();
}

export function setupMcp(a: KompanionApi): void {
  api = a;
}

export function loadMcpOwn(): void {
  api.mcpServers().then((mcpOwn) => { if (JSON.stringify(mcpOwn) !== JSON.stringify(store.get().mcpOwn)) store.set({ mcpOwn }); }, () => undefined);
}

const own = (el: HTMLElement) => store.get().mcpOwn?.servers.find((x) => x.id === el.dataset.id);

export const mcpActions: Record<string, (el: HTMLElement) => void | Promise<void>> = {
  "mcp-add": () => open(emptyDraft(store.get().machines, !!store.get().mcpOwn?.http), '[data-action="mcp-add"]'),
  "mcp-edit": (el) => {
    const m = own(el);
    if (m) open(draftOfServer(m), `[data-action="mcp-edit"][data-id="${CSS.escape(m.id)}"]`);
  },
  "mcp-switch": async (el) => {
    const m = own(el);
    if (!m) return;
    try {
      await api.saveMcpServer({ ...draftOfServer(m), enabled: !m.enabled });
      await refresh();
    } catch (e) { toastError(words(e)); }
  },
  "mcp-check": async (el) => {
    const m = own(el);
    if (!m) return;
    try {
      const { tools } = await api.checkMcpServer(m.id);
      toastOk(`${m.name} answers: ${tools} ${tools === 1 ? "tool" : "tools"}.`);
    } catch (e) { toastError(words(e)); }
    await refresh();
  },
  "mcp-remove": async (el) => {
    const m = own(el);
    if (!m || !window.confirm(m.kind === "program" ? `Remove ${m.name}? ${m.machineName ?? "The computer"} may then no longer run it.` : `Remove ${m.name}?`)) return;
    try {
      await api.deleteMcpServer(m.id);
      await refresh();
      refocus('[data-action="mcp-add"]');
    } catch (e) { toastError(words(e)); }
  },
};
