// MCP-ADD: the form for an MCP server (an address, or a program on one of the user's computers), and the page that shows
// the exact command before a computer may run it.
import { html, type SafeHtml } from "../core/html";
import type { McpConfirm, McpDraft, McpServer } from "../api/types";

export interface McpMachine { id: string; name: string; online: boolean }

export interface McpFormView {
  draft: McpDraft;
  machines: McpMachine[];
  http: boolean;
  secretDirs: string[];
  error?: string;
  busy: boolean;
}

export function emptyDraft(machines: McpMachine[], http: boolean): McpDraft {
  const online = machines.find((m) => m.online);
  const machineId = online ? online.id : machines[0]?.id ?? "";
  return {
    kind: machines.length > 0 || !http ? "program" : "http",
    machineId,
    enabled: true,
    name: "",
    description: "",
    url: "",
    tokenEnv: "",
    tokenFile: "",
    command: "",
    folder: "",
    envFile: "",
  };
}

export function draftOfServer(s: McpServer): McpDraft {
  return {
    id: s.id,
    name: s.name ?? "",
    description: s.description ?? "",
    kind: s.kind,
    url: s.url ?? "",
    tokenEnv: s.tokenEnv ?? "",
    tokenFile: s.tokenFile ?? "",
    machineId: s.machineId ?? "",
    command: s.command ?? "",
    folder: s.folder ?? "",
    envFile: s.envFile ?? "",
    enabled: s.enabled,
  };
}

export function renderMcpForm(v: McpFormView): SafeHtml {
  const title = v.draft.id ? `Change ${v.draft.name}` : "Add an MCP server";
  const hasComputers = v.machines.length > 0;
  const disabledSubmit = v.busy || (!hasComputers && v.draft.kind === "program");
  const submitText = v.busy ? "Checking…" : v.draft.kind === "program" ? "Next" : v.draft.id ? "Save" : "Add";

  return html`
    <form class="provider-form mcp-form" id="mcp-form" aria-labelledby="mcp-form-h" novalidate>
      <h2 id="mcp-form-h">${title}</h2>
      <p class="muted small">An MCP server gives your models more tools.</p>

      ${v.http
        ? html`<fieldset class="checks"><legend>Where does it run?</legend>
            <label><input type="radio" name="kind" value="program" ${v.draft.kind === "program" ? "checked" : ""}> A program on one of my computers</label>
            <label><input type="radio" name="kind" value="http" ${v.draft.kind === "http" ? "checked" : ""}> At an address</label>
          </fieldset>`
        : html`<input type="hidden" name="kind" value="program">
          <p class="muted small">An admin can add a server by its address.</p>`}

      <div class="field">
        <label for="mcp-name">Name</label>
        <input id="mcp-name" name="name" value="${v.draft.name}" maxlength="40" required spellcheck="false" autocomplete="off">
      </div>

      <div class="field">
        <label for="mcp-description">What is it for? (optional)</label>
        <input id="mcp-description" name="description" value="${v.draft.description}" maxlength="200" spellcheck="false" autocomplete="off">
      </div>

      ${v.draft.kind === "program"
        ? html`
            ${!hasComputers
              ? html`<p class="error small">Pair a computer in Devices first.</p>`
              : html`
                  <div class="field">
                    <label for="mcp-machine">Computer</label>
                    <select id="mcp-machine" name="machineId">
                      ${v.machines.map(
                        (m) => html`<option value="${m.id}" ${m.id === v.draft.machineId ? "selected" : ""}>${m.online ? m.name : `${m.name} (off)`}</option>`
                      )}
                    </select>
                  </div>`}

            <div class="field">
              <label for="mcp-command">Command</label>
              <input id="mcp-command" name="command" value="${v.draft.command}" placeholder="npx -y @playwright/mcp@latest" spellcheck="false" autocomplete="off">
              <small class="muted">You see the exact command before anything runs. It runs without a shell.</small>
            </div>

            <div class="field">
              <label for="mcp-folder">Folder to run in (optional)</label>
              <input id="mcp-folder" name="folder" value="${v.draft.folder}" placeholder="/home/you/project" spellcheck="false" autocomplete="off">
            </div>

            <div class="field">
              <label for="mcp-env-file">File with its keys (optional)</label>
              <input id="mcp-env-file" name="envFile" value="${v.draft.envFile}" placeholder="/home/you/.config/my-server.env" spellcheck="false" autocomplete="off">
              <small class="muted">Lines like NAME=value. The file stays on that computer; Kompanion never reads it out.</small>
            </div>
          `
        : html`
            <div class="field">
              <label for="mcp-url">Address</label>
              <input id="mcp-url" name="url" value="${v.draft.url}" placeholder="https://example.com/mcp" inputmode="url" spellcheck="false" autocomplete="off">
            </div>

            <p class="muted small">Does it need a key? Say where the server finds it. Fill in one of these; the key itself is never typed here.</p>

            <div class="field">
              <label for="mcp-token-env">Environment variable (optional)</label>
              <input id="mcp-token-env" name="tokenEnv" value="${v.draft.tokenEnv}" placeholder="DOCS_TOKEN" spellcheck="false" autocomplete="off">
            </div>

            <div class="field">
              <label for="mcp-token-file">Or a secret file (optional)</label>
              <input id="mcp-token-file" name="tokenFile" value="${v.draft.tokenFile}" spellcheck="false" autocomplete="off">
              <small class="muted">In ${v.secretDirs.join(" or ")}</small>
            </div>
          `}

      ${v.error ? html`<p class="error small" role="alert">${v.error}</p>` : ""}

      <div class="form-buttons">
        <button class="btn" type="button" data-mcp="cancel">Cancel</button>
        <button class="btn primary" type="submit" ${disabledSubmit ? "disabled" : ""}>${submitText}</button>
      </div>
    </form>
  `;
}

export function renderMcpConfirm(c: McpConfirm, busy: boolean, error?: string): SafeHtml {
  const allowText = busy ? `Waiting for ${c.machine}…` : "Allow and save";

  return html`
    <div class="provider-form mcp-form" aria-labelledby="mcp-form-h">
      <h2 id="mcp-form-h">Let ${c.machine} run this command?</h2>
      <pre class="mcp-command" tabindex="0">${c.command}</pre>
      ${c.folder ? html`<p class="small">Folder: <code>${c.folder}</code></p>` : ""}
      ${c.envFile ? html`<p class="small">Its keys come from: <code>${c.envFile}</code></p>` : ""}
      <p class="small">It can do everything you can do on that computer, so only allow a program you trust.</p>
      ${error ? html`<p class="error small" role="alert">${error}</p>` : ""}
      <div class="form-buttons">
        <button class="btn" type="button" data-mcp="back">Back</button>
        <button class="btn primary" type="button" data-mcp="allow" ${busy ? "disabled" : ""}>${allowText}</button>
      </div>
    </div>
  `;
}
