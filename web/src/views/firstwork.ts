// SOLO-01: steps 2 and 3 of the first start: a folder it may work in, and the first task.
import { html, type SafeHtml } from "../core/html";

export interface Folders {
  path: string;
  parent: string | null;
  folders: { name: string; path: string }[];
  more: boolean;
}

export interface FirstWork {
  step: "folder" | "task";
  command: string; // the install line; "" while it is being made
  machines: { id: string; name: string }[]; // the connected computers
  machineId: string;
  folder: string;
  busy: boolean;
  error: string;
  os: "linux" | "windows"; // what runs on the computer to connect
  noWindows: boolean; // this server has no program for Windows PCs
  browse: Folders | null; // the open folder list
}

const off = (s: FirstWork) => (s.busy ? "disabled" : "");

function system(s: FirstWork): SafeHtml {
  const systems = [["linux", "Linux"], ["windows", "Windows"]];
  return html`<fieldset class="first-group first-os"><legend>What runs on that computer?</legend>
    ${systems.map(([id, name]) => html`<label class="first-model"><input type="radio" name="os" value="${id}" ${id === s.os ? "checked" : ""}><span>${name}</span></label>`)}
  </fieldset>`;
}

function line(s: FirstWork): SafeHtml {
  if (s.os === "windows" && s.noWindows) {
    return html`<p>This Kompanion server has no program for Windows PCs, so there is no line to run. Use a Linux computer, or update the server.</p>`;
  }
  if (s.command === "") {
    return html`<p class="hint" role="status">Making the install line…</p>`;
  }
  const where = s.os === "windows"
    ? "Open PowerShell on that computer, not as administrator, and run this line."
    : "Run this line in a terminal on that computer, as your normal user.";
  return html`
    <p>${where}</p>
    <div class="first-line">
      <input id="first-line" readonly value="${s.command}" aria-label="Install command">
      <button class="btn" type="button" id="first-copy">Copy</button>
    </div>
  `;
}

function install(s: FirstWork): SafeHtml {
  return html`
    ${system(s)}
    ${line(s)}
    <p class="hint">A Mac can't run jobs yet.</p>
    ${s.command ? html`<p class="hint" role="status">Waiting for the computer…</p>` : ""}
  `;
}

function place(s: FirstWork): SafeHtml {
  if (s.machines.length === 1) {
    const m = s.machines[0];
    return html`<p><strong>${m.name}</strong> is connected.</p>`;
  }
  return html`
    <label for="first-machine">Computer</label>
    <select id="first-machine" name="machine">
      ${s.machines.map((m) => html`<option value="${m.id}" ${m.id === s.machineId ? "selected" : ""}>${m.name}</option>`)}
    </select>
  `;
}

function folderStep(s: FirstWork): SafeHtml {
  return html`
    <p class="first-step">Step 2 of 3</p>
    <h1>May it work on a computer?</h1>
    <p class="muted">It reads and changes files only in the folder you choose, for 30 days, and asks before it runs a command. You can take that back in Devices.</p>
    ${s.machines.length ? html`
      ${place(s)}
      <label for="first-folder">Folder</label>
      <div class="first-line">
        <input id="first-folder" name="folder" value="${s.folder}" placeholder="/home/you/projects/app" required autocomplete="off" spellcheck="false">
        <button class="btn" type="button" id="first-browse" aria-expanded="${s.browse ? "true" : "false"}" ${off(s)}>Browse</button>
      </div>
      ${s.browse ? folders(s, s.browse) : ""}
    ` : install(s)}
  `;
}

function folders(s: FirstWork, b: Folders): SafeHtml {
  const upText = b.parent === "/" && !b.path.startsWith("/") ? "All drives" : `Up to ${b.parent}`;
  return html`<div class="first-folders" role="group" aria-label="Folders in ${b.path}">
    ${b.parent !== null ? html`<button class="first-dir up" type="button" data-dir="${b.parent}" ${off(s)}>${upText}</button>` : ""}
    ${b.folders.map((f) => html`<button class="first-dir" type="button" data-dir="${f.path}" ${off(s)}>${f.name}</button>`)}
    ${b.folders.length === 0 ? html`<p class="hint">No folders in here.</p>` : ""}
    ${b.more ? html`<p class="hint">Only the first ${b.folders.length} are shown. Type the folder to get to another one.</p>` : ""}
  </div>`;
}

function taskStep(s: FirstWork): SafeHtml {
  return html`
    <p class="first-step">Step 3 of 3</p>
    <h1>What should it do first?</h1>
    <p class="muted">It works in <code>${s.folder}</code>, in its own copy when the folder uses git.</p>
    <label for="first-task">First task</label>
    <textarea id="first-task" name="task" rows="4" required placeholder="Write a README that says what this project does and how to start it."></textarea>
  `;
}

export function firstWork(s: FirstWork): SafeHtml {
  return html`
    <main class="connect">
      <form class="connect-card first-start" id="first-work">
        ${s.step === "folder" ? folderStep(s) : taskStep(s)}
        ${s.error ? html`<p class="error" role="alert">${s.error}</p>` : ""}
        <div class="first-buttons">
          ${s.step === "task"
            ? html`<button class="btn primary" type="submit" id="first-go" ${off(s)}>Start</button>`
            : ""}
          ${s.step === "folder" && s.machines.length > 0
            ? html`<button class="btn primary" type="submit" id="first-allow" ${off(s)}>Allow this folder</button>`
            : ""}
          <button class="btn" type="button" id="first-skip" ${off(s)}>Skip for now</button>
        </div>
      </form>
    </main>
  `;
}
