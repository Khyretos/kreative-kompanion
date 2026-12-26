// Right pane: tasks for this project (or all), grouped by what they need.
import { html, type SafeHtml } from "../core/html";
import { clock, relTime } from "../core/time";
import { paneProject, type AppState } from "../state";
import type { Effort, ProjectOverview, Task, TaskEvent, TaskState } from "../api/types";
import { renderOverview, accessCount, type SectionName } from "./overview";
import { icon } from "./icons";
import { matchTask } from "../core/fuzzy";
import { parseDescription } from "./taskdesc";
import { renderProjectPanel } from "./projectpanel";
import { renderRoute } from "./routeline";
import { hasTree, renderTree, treeFields, treeLinks } from "./tasktree";

/** Thumbnail URLs for attached assets (set by main.ts from the Assets API). */
let thumb: (a: { id: number; pv: number }) => string = () => "";
export function setAssetThumbs(fn: (a: { id: number; pv: number }) => string): void {
  thumb = fn;
}

/** EF-01: the effort levels, as the composer chip names them. */
export const EFFORT_LABELS: Record<Effort, string> = { auto: "Auto", low: "Low", medium: "Medium", high: "High" } as const;

/** PROJ-OVERVIEW: sections open on a desktop and closed on a phone; Settings starts closed, Access when it has more than 3 items. */
function openByDefault(sec: SectionName, o: ProjectOverview | undefined): boolean {
  if (sec === "settings" || window.matchMedia("(max-width: 760px)").matches) return false;
  return sec !== "access" || (accessCount(o) ?? 0) <= 3;
}

const labels: Record<TaskState, string> = {
  queued: "Queued",
  waiting_resources: "Needs resources",
  running: "Running",
  needs_input: "Needs you",
  in_review: "In review",
  done: "Done",
  failed: "Failed",
};
export const stateLabel = (s: TaskState) => labels[s];

const groups: { title: string; states: TaskState[] }[] = [
  { title: "Waiting for you", states: ["needs_input", "waiting_resources"] },
  { title: "Running", states: ["running", "in_review"] },
  { title: "Up next", states: ["queued"] },
  { title: "Finished", states: ["done", "failed"] },
];

function question(t: Task): SafeHtml {
  if (!t.question) return html``;
  return html`
    <div class="question">
      <p>${t.question.text}</p>
      ${t.question.action ? html`
        <dl class="action">
          <div><dt>Computer</dt><dd>${t.question.action.machine}</dd></div>
          <div><dt>Folder</dt><dd><code>${t.question.action.cwd}</code></dd></div>
          ${t.question.action.command ? html`<div class="cmd"><dt>Command</dt><dd><pre>${t.question.action.command}</pre></dd></div>` : ""}
          ${t.question.action.network?.length ? html`<div><dt>Network</dt><dd>${t.question.action.network.join(", ")}</dd></div>` : ""}
        </dl>` : ""}
      <div class="options">${t.question.options.map((o) => html`
        <button class="btn ${o.recommended ? "primary" : ""}" data-action="answer" data-task="${t.id}" data-option="${o.id}">
          ${o.label}${o.detail ? html` <small>${o.detail}</small>` : ""}
        </button>`)}</div>
    </div>`;
}

function card(t: Task, showProject: string | undefined): SafeHtml {
  const pct = Math.round(t.progress * 100);
  // Within one project, cards can be dragged to change the order.
  return html`
    <li class="task s-${t.state}" ${showProject ? "" : html`draggable="true" data-drag-id="${t.id}"`}>
      <button class="task-main" data-action="open-task" data-id="${t.id}">
        <span class="task-top">
          <span class="chip state">${stateLabel(t.state)}</span>
          ${showProject ? html`<span class="muted small">${showProject}</span>` : ""}
        </span>
        <span class="task-title">${t.title}</span>
        ${t.state === "running" || t.state === "in_review" ? html`
          <span class="progress" role="progressbar" aria-valuenow="${pct}" aria-valuemin="0" aria-valuemax="100" aria-label="Progress">
            <span style="width:${pct}%"></span>
          </span>` : ""}
        <span class="task-step">${t.scheduledFor && t.state === "queued" ? `Starts ${relTime(t.scheduledFor)}` : t.step}</span>
        <span class="task-meta">${icon("spark")} ${t.model} · ${EFFORT_LABELS[t.effort ?? "auto"]}${t.runner ? html` · ${icon("pc")} ${t.runner}` : ""}</span>
      </button>
      ${question(t)}
    </li>`;
}

function eventRow(e: TaskEvent): SafeHtml {
  const time = html`<time datetime="${e.at}">${clock(e.at)}</time>`;
  switch (e.kind) {
    case "step":
      return html`<li class="ev step">${time}<span>${e.text}</span></li>`;
    case "tool":
      return html`<li class="ev tool ${e.ok ? "ok" : "bad"}">${time}<span><code>${e.tool}</code> ${e.detail}
        <span class="chip ${e.ok ? "good" : "bad"}">${e.ok ? "ok" : "failed"}</span></span></li>`;
    case "diff":
      return html`<li class="ev diff">${time}<span><code>${e.file}</code>
        <span class="add">+${e.added}</span> <span class="del">−${e.removed}</span></span></li>`;
    case "review":
      return html`<li class="ev review ${e.verdict}">${time}<span><strong>${e.model} review:</strong>
        <span class="chip ${e.verdict === "pass" ? "good" : "bad"}">${e.verdict}</span> ${e.note}</span></li>`;
    case "lesson":
      return html`<li class="ev lesson">${time}<span><strong>Lesson saved</strong> to <code>${e.skill}</code>: ${e.note}</span></li>`;
    case "call": {
      const c = e.call;
      return html`<li class="ev call">${time}<details>
        <summary><strong>${c.model}</strong> <span class="muted">(${c.role})</span>
          <span class="call-why">${c.reason}</span>
          <span class="call-meta">${c.tokensIn.toLocaleString()} in · ${c.tokensOut.toLocaleString()} out · ${(c.ms / 1000).toFixed(1)} s ·
            ${c.costEur > 0 ? `€${c.costEur.toFixed(3)}` : "local"}${c.energyWh ? ` · ${c.energyWh} Wh` : ""}</span></summary>
        <div class="call-body">
          <h5 class="label">System</h5><pre>${c.request.system}</pre>
          <h5 class="label">Context it was given</h5><ul class="ctx">${c.request.context.map((x) => html`<li><code>${x}</code></li>`)}</ul>
          <h5 class="label">Request</h5><pre>${c.request.prompt}</pre>
          <h5 class="label">Response</h5><pre>${c.response}</pre>
        </div></details></li>`;
    }
    case "screenshot":
      return html`<li class="ev shot">${time}<span>
        <span class="shot-box" role="img" aria-label="${e.caption}">${icon("image")}<small>Screenshot</small></span>
        ${e.caption}</span></li>`;
  }
}

/** Add or change a task: title, description (markdown), state. */
function editor(t: Task | undefined, projectId: string, s: AppState): SafeHtml {
  const project = s.projects.find((p) => p.id === projectId);
  const state = t?.state ?? "queued";
  const d = parseDescription(t?.description ?? "");
  return html`
    <div class="pane-head">
      <button class="icon-btn" data-action="cancel-task-edit" aria-label="Cancel">${icon("back")}</button>
      <h2>${t ? "Edit task" : "New task"}</h2>
    </div>
    <form class="task-editor" id="task-editor" data-id="${t?.id ?? ""}" data-project="${projectId}">
      <span class="eyebrow">${project?.name ?? ""}</span>
      <div class="field">
        <label for="task-title">Title</label>
        <input id="task-title" name="title" value="${t?.title ?? ""}" maxlength="200" required>
      </div>
      <div class="field">
        <label for="task-goal">Goal</label>
        <textarea id="task-goal" name="goal" rows="2" required placeholder="What this task achieves">${d.goal}</textarea>
      </div>
      <div class="field">
        <label for="task-steps">Steps</label>
        <textarea id="task-steps" name="steps" rows="4" aria-describedby="task-steps-hint">${d.steps}</textarea>
        <p class="hint" id="task-steps-hint">One step per line; they are numbered for you.</p>
      </div>
      <div class="field">
        <label for="task-done">Done when</label>
        <textarea id="task-done" name="done" rows="2" required placeholder="How you can tell it is finished">${d.done}</textarea>
      </div>
      <details class="task-notes" ${d.notes ? "open" : ""}>
        <summary>More (Markdown)</summary>
        <textarea id="task-notes" name="notes" rows="6" aria-label="More (Markdown)">${d.notes}</textarea>
      </details>
      ${treeFields(t, s.tasks.filter((x) => x.projectId === projectId))}
      <div class="field">
        <label for="task-state">State</label>
        <select id="task-state" name="state">${(Object.keys(labels) as TaskState[]).map((k) =>
          html`<option value="${k}" ${k === state ? "selected" : ""}>${labels[k]}</option>`)}</select>
      </div>
      <p class="error small" id="task-msg" role="alert"></p>
      <div class="row">
        <button class="btn primary" type="submit">${t ? "Save" : "Add task"}</button>
        <button class="btn" type="button" data-action="cancel-task-edit">Cancel</button>
      </div>
    </form>`;
}

/** W2: run the task by itself on a paired computer, in a folder, checked by a command. */
/** Every known computer for the Run form; one that can't run steps now is shown disabled with
 *  the reason (never hidden). This server's own entry has no runner unless one is paired. */
function folderStatus(r: { state: "ok" | "nogrant" | "missing" | "notfolder" | "noanswer"; path: string; folders?: string[]; files?: number; message?: string }): SafeHtml {
  if (r.state === "ok") return html`<span class="good small" role="status">Found: ${String(r.folders?.length ?? 0)} folders, ${String(r.files ?? 0)} files</span>`;
  if (r.state === "nogrant") return html`<span class="muted small" role="status">${r.message ?? "Found"}</span>`;
  return html`<span class="bad small" role="alert">${r.message ?? "Not found"}</span>`;
}

export function runTargets(s: AppState): { id: string; name: string; why: string }[] {
  const paired = s.machines.filter((m) => m.id !== "server");
  return [
    ...paired.map((m) => ({ id: m.id, name: m.name, why: m.online ? "" : "offline" })),
    ...s.machines.filter((m) => m.id === "server" && !paired.some((p) => p.name === m.name))
      .map((m) => ({ id: m.id, name: m.name, why: "no runner: pair it in Devices" })),
  ];
}

function runForm(t: Task, s: AppState): SafeHtml {
  const targets = runTargets(s);
  const machines = targets.filter((m) => !m.why);
  if (t.state === "running" || t.state === "done" || targets.length === 0 || !t.description) return html``;
  // A programming project's repo is the default computer and folder.
  const project = s.projects.find((p) => p.id === t.projectId);
  const repo = project?.type === "programming" ? project : undefined;
  const rc = s.runCheck?.taskId === t.id ? s.runCheck : undefined;
  return html`
    <form class="task-run" data-id="${t.id}">
      <h4 class="label">Run it on a computer</h4>
      <label>Computer <select name="machine">${targets.map((m) => html`<option value="${m.id}" ${m.why ? "disabled" : ""}
        ${!m.why && m.id === (rc?.machine || repo?.repoMachineId) ? "selected" : ""}>${m.name}${m.why ? ` (${m.why})` : ""}</option>`)}</select></label>
      ${machines.length === 0 ? html`<p class="warn small">No computer can run steps right now: pair one in Devices, or wait until it is online.</p>` : ""}
      <label>Folder <input name="folder" value="${rc?.path ?? repo?.repoFolder ?? ""}" placeholder="/home/you/projects/app" required autocomplete="off"></label>
      <div class="folder-check">
        <button class="btn small" type="button" data-action="folder-browse" data-id="${t.id}">Browse</button>
        ${rc?.busy ? html`<span class="muted small" role="status">Checking on the computer…</span>`
          : rc?.result ? folderStatus(rc.result) : ""}
      </div>
      ${rc?.result?.state === "ok" && rc.result.folders ? html`
        <ul class="folder-list" aria-label="Folders in ${rc.result.path}">
          ${rc.result.path !== "/" ? html`<li><button class="link" type="button" data-action="folder-open" data-id="${t.id}"
            data-path="${rc.result.path.replace(/\/[^/]*$/, "") || "/"}">.. (up)</button></li>` : ""}
          ${rc.result.folders.map((f) => html`<li><button class="link" type="button" data-action="folder-open" data-id="${t.id}"
            data-path="${`${rc.result!.path === "/" ? "" : rc.result!.path}/${f}`}">${f}/</button></li>`)}
        </ul>` : ""}
      <label>Check <input name="check" placeholder="cargo test (optional)"></label>
      <label>Effort <select name="effort">${(Object.keys(EFFORT_LABELS) as Effort[]).map((e) => html`<option value="${e}"
        ${e === (t.effort ?? "auto") ? "selected" : ""}>${EFFORT_LABELS[e]}</option>`)}</select></label>
      <label><input type="checkbox" name="tests_may_change"> This task may change tests</label>
      <p class="muted small">Off: test files and the check's own files are protected; the run can't pass by changing them.</p>
      <label><input type="checkbox" name="shield" checked> Keep commands inside the task's own copy</label>
      <p class="muted small">On, for Linux: commands can write only in that copy, and can't see your other files or logins. Turn it off when a command needs them.</p>
      <label><input type="checkbox" name="review_unasked"> The reviewer may read this task's changes without asking</label>
      <p class="muted small">Only for this task. It only reads what changed; everything else still asks you first.</p>
      <p class="muted small">Kompanion plans, works step by step and reviews the result (up to 3 rounds; 1 at Low). Steps your grants allow run by themselves; anything else asks you first. Progress shows in the task's own chat.</p>
      <button class="btn primary small" type="submit">Start</button>
    </form>`;
}

/** The task's W2 runs: status, and per run "Copy run ID" and "Export report" (a JSON file). */
function runsList(t: Task, s: AppState): SafeHtml {
  const runs = s.taskRuns?.taskId === t.id ? s.taskRuns.runs : [];
  if (!runs.length) return html``;
  return html`
    <section class="task-runs" aria-label="Runs">
      <h4 class="label">Runs</h4>
      <ul>${runs.slice(0, 5).map((r) => html`
        <li>
          <span class="chip state s-${r.status}">${r.status.replace("_", " ")}</span>
          <span class="muted small">${relTime(r.startedAt)}${r.effort ? ` · ${EFFORT_LABELS[r.effort as Effort] ?? r.effort}${r.effortPicked ? " (Auto picked)" : ""}` : ""}${r.step ? ` · ${r.step}` : ""}</span>
          <button class="btn small" type="button" data-action="copy-text" data-text="${r.id}">Copy run ID</button>
          <a class="btn small" href="/api/runs/${encodeURIComponent(r.id)}/report?download=1" download>Export report</a>
        </li>`)}
      </ul>
    </section>`;
}

/** TEN-05: what the task cost, Coder (local model) versus Claude, in output tokens. */
function costBox(t: Task, s: AppState): SafeHtml {
  const c = s.taskCosts?.taskId === t.id ? s.taskCosts.cost : null;
  if (!c) return html``;
  const k = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n));
  return html`
    <section class="task-costs" aria-label="Cost">
      <h4 class="label">Cost</h4>
      <p>Coder wrote ${k(c.coder.output)} tokens (${c.coder.lines} lines, ${Math.round(c.coder.gpu_seconds)} s on the GPU); Claude ${k(c.claude.output)}.
        Coder's share: <strong>${Math.round(c.output_share_coder * 100)} %</strong>.</p>
    </section>`;
}

function detail(t: Task, s: AppState): SafeHtml {
  const project = s.projects.find((p) => p.id === t.projectId);
  const pct = Math.round(t.progress * 100);
  const siblings = s.tasks.filter((x) => x.projectId === t.projectId).sort((a, b) => (a.position ?? 0) - (b.position ?? 0));
  const i = siblings.findIndex((x) => x.id === t.id);
  return html`
    <div class="pane-head">
      <button class="icon-btn" data-action="close-task" aria-label="Back to tasks">${icon("back")}</button>
      <span class="section-head">Task</span>
    </div>
    <div class="task-detail">
      <span class="eyebrow">${project?.name ?? ""}${t.source?.startsWith("windshift:")
        ? html` · <span class="chip" title="Changes here are written to Windshift">Windshift ${t.source.slice(10)}</span>` : ""}</span>
      <h2 class="detail-title">${t.title}</h2>
      ${s.section === "chat" && t.chatId && t.chatId === s.activeChatId ? "" : renderRoute(t, s.taskCosts?.taskId === t.id ? s.taskCosts.cost : null, s.agents)}
      ${treeLinks(t, s.tasks.filter((x) => x.projectId === t.projectId))}
      <div class="task-actions">
        <button class="btn small" data-action="edit-task" data-id="${t.id}">${icon("edit")} Edit</button>
        <button class="btn small" data-action="move-task" data-id="${t.id}" data-dir="-1" ${i <= 0 ? "disabled" : ""} aria-label="Move up">↑</button>
        <button class="btn small" data-action="move-task" data-id="${t.id}" data-dir="1" ${i < 0 || i >= siblings.length - 1 ? "disabled" : ""} aria-label="Move down">↓</button>
        ${t.state !== "done" ? html`<button class="btn small" data-action="close-task-done" data-id="${t.id}">Mark done</button>` : ""}
        ${t.state === "running" ? html`<button class="btn small danger" data-action="task-stop" data-id="${t.id}">Stop task</button>` : ""}
        <button class="btn small danger" data-action="delete-task" data-id="${t.id}">${icon("trash")} Delete</button>
      </div>
      ${runsList(t, s)}
      ${costBox(t, s)}
      ${t.description ? html`<div class="task-desc md" data-md-task="${t.id}"></div>`
        : html`<p class="warn">This task has no description yet. <button class="link" data-action="edit-task" data-id="${t.id}">Write one</button>: goal, steps, done when.</p>`}
      <div class="detail-state">
        <span class="chip state s-${t.state}">${stateLabel(t.state)}</span>
        <span class="muted">${pct}% · ${t.step}</span>
      </div>
      ${runForm(t, s)}
      <dl class="facts">
        <div><dt>Model</dt><dd>${t.model || "set by its role"} <span class="muted">(${t.role})</span></dd></div>
        ${t.runner ? html`<div><dt>Computer</dt><dd>${t.runner}</dd></div>` : ""}
        ${t.workspace ? html`<div><dt>Workspace</dt><dd>${t.workspace}</dd></div>` : ""}
      </dl>
      ${question(t)}
      <h4 class="label">Timeline</h4>
      ${t.events.length ? html`<ol class="timeline">${[...t.events].reverse().map(eventRow)}</ol>`
        : html`<p class="muted">${s.taskRuns?.taskId === t.id && s.taskRuns.runs.length ? "Nothing else to tell. The runs are listed above." : "Nothing has happened yet."}</p>`}
    </div>`;
}

export function paneTabs(s: AppState): SafeHtml {
  const attention = s.tasks.filter((t) => t.state === "needs_input" || t.state === "waiting_resources").length;
  return html`
    <div class="tabs" role="tablist" aria-label="Side panel">
      <button role="tab" data-action="tab" data-tab="tasks" aria-selected="${s.rightTab === "tasks"}">Tasks
        ${attention ? html`<span class="badge attn">${attention}</span>` : ""}</button>
      <button role="tab" data-action="tab" data-tab="activity" aria-selected="${s.rightTab === "activity"}">Activity</button>
      <button role="tab" data-action="tab" data-tab="facts" aria-selected="${s.rightTab === "facts"}">Facts</button>
      <button role="tab" data-action="tab" data-tab="agents" aria-selected="${s.rightTab === "agents"}">Agents
        ${s.agents.length ? html`<span class="badge run" aria-label="${String(s.agents.length)} running">${String(s.agents.length)}</span>` : ""}</button>
    </div>`;
}

export function renderTasks(s: AppState): SafeHtml {
  const project = paneProject(s);
  if (s.editingTaskId) {
    const t = s.tasks.find((x) => x.id === s.editingTaskId);
    const projectId = t?.projectId ?? project?.id;
    if (projectId) return editor(t, projectId, s);
  }
  const open = s.openTaskId ? s.tasks.find((t) => t.id === s.openTaskId) : undefined;
  if (open) return detail(open, s);

  const scope = project && s.taskScope === "project" ? "project" : "all";
  // PROJ-ARCHIVE: "All" leaves out the tasks of archived projects unless "Show archived" is on.
  const listed = (t: Task) => s.showArchived || !s.projects.find((p) => p.id === t.projectId)?.archivedAt;
  const list = scope === "project" ? s.tasks.filter((t) => t.projectId === project!.id) : s.tasks.filter(listed);
  const shown = s.taskFilter.trim() ? list.filter((t) => matchTask(s.taskFilter, t, stateLabel(t.state))) : list;
  const search = html`<div class="search-input">
      ${icon("search")}
      <label class="sr-only" for="task-filter">Search tasks</label>
      <input type="search" id="task-filter" value="${s.taskFilter}" placeholder="Search tasks" autocomplete="off" title="Matches title, description and status">
      ${s.taskFilter ? html`<button type="button" class="icon-btn search-clear" data-action="clear-task-filter" aria-label="Clear the search">${icon("close")}</button>` : ""}
    </div>`;
  const projectName = (t: Task) => (scope === "all" ? s.projects.find((p) => p.id === t.projectId)?.name : undefined);

  return html`
    <div class="pane-head">
      ${paneTabs(s)}
      <div class="seg" role="group" aria-label="Show tasks for">
        <button data-action="scope" data-scope="project" aria-pressed="${scope === "project"}" ${project ? "" : "disabled"}>Project</button>
        <button data-action="scope" data-scope="all" aria-pressed="${scope === "all"}">All</button>
      </div>
      <button class="icon-btn only-narrow" data-action="pane" data-pane="main" aria-label="Close tasks">${icon("close")}</button>
    </div>
    <div class="task-groups">
      ${scope === "project" ? html`
        ${renderOverview({
          project: project!,
          o: s.overviews[project!.id],
          editing: s.overviewEditing === project!.id,
          more: s.overviewMore.has(project!.id),
          activityAll: s.overviewActivityAll.has(project!.id),
          preview: s.overviewPreview !== undefined,
          memberError: s.memberError?.projectId === project!.id ? s.memberError.text : "",
          open: (sec) => s.overviewOpen[`${project!.id}:${sec}`] ?? openByDefault(sec, s.overviews[project!.id]),
        }, renderProjectPanel(project!, {
          machines: s.machines.filter((m) => m.id !== "server").map((m) => ({ id: m.id, name: m.name })),
          assets: s.projectAssets[project!.id],
          dev: s.devSettings[project!.id],
          pick: s.assetPick.project === project!.id ? s.assetPick : { q: "", items: [], busy: false },
          thumb,
        }))}
        <div class="project-bar">
          ${search}
          ${!project!.role || project!.role === "owner" ? html`<button class="btn small" data-action="new-task">${icon("plus")} Add task</button>` : ""}
          ${project!.kind === "windshift" ? html`
            <span class="chip" title="Edits here are written to Windshift and Windshift changes come back">Synced with Windshift</span>
            <button class="btn small" data-action="make-internal" data-id="${project!.id}">Stop syncing</button>` : ""}
        </div>` : ""}
      ${scope === "project" ? "" : html`<div class="project-bar">${search}</div>`}
      ${scope === "project" && !s.taskFilter.trim() && hasTree(list) ? renderTree(list) : ""}
      ${list.length > 0 && shown.length === 0 ? html`<p class="muted pad">No task matches "${s.taskFilter}".</p>` : ""}
      ${list.length === 0 ? html`<p class="muted pad">No tasks yet. Ask the orchestrator for something and its tasks show up here.</p>` : ""}
      ${groups.map((g) => {
        const items = shown.filter((t) => g.states.includes(t.state))
          .sort((a, b) => (a.projectId === b.projectId ? (a.position ?? 0) - (b.position ?? 0) : 0));
        if (!items.length) return "";
        return html`
          <details class="group" data-group="${g.title}" ${s.collapsedGroups.has(g.title) ? "" : "open"}>
            <summary class="label" data-action="task-group-toggle" data-group="${g.title}">${g.title} <span class="count">${items.length}</span></summary>
            <ul class="tasks">${items.map((t) => card(t, projectName(t)))}</ul>
          </details>`;
      })}
    </div>`;
}
