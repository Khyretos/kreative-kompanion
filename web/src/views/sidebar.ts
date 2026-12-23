// Left pane: the work list (LOOK-01), pinned chats, projects (expandable, with their chats and
// tasks), loose chats, and the app's other pages. Each chat has a menu: pin, rename, archive, delete.
import { t } from "../core/i18n";
import { html, type SafeHtml } from "../core/html";
import { relTime } from "../core/time";
import type { AppState } from "../state";
import type { Chat, Project, Task } from "../api/types";
import { icon } from "./icons";
import { logoUrl } from "../core/logo";
import { workList } from "../core/worklist";
import { renderWorkList } from "./worklist";

const TASKS_SHOWN = 6;

export function renderSidebar(s: AppState): SafeHtml {
  const chatRow = (c: Chat, showProject = false) => {
    const active = c.id === s.activeChatId && s.section === "chat";
    const menuOpen = s.chatMenuId === c.id;
    const main = s.renamingChatId === c.id
      ? html`<form class="rename" data-id="${c.id}">
          <input name="title" value="${c.title}" aria-label="Chat title" maxlength="120" required autofocus></form>`
      : html`<button class="nav-item" data-action="open-chat" data-id="${c.id}" ${active ? html`aria-current="page"` : ""}>
          <span class="nav-title">${c.title}</span>
          ${showProject && c.projectId ? html`<span class="chip project-badge">${s.projects.find((p) => p.id === c.projectId)?.name ?? ""}</span>` : ""}
          <span class="nav-meta">${relTime(c.updatedAt)}</span>
        </button>`;
    return html`
      <li class="chat-row ${active ? "active" : ""} ${menuOpen ? "menu-open" : ""}">
        ${main}
        <button class="icon-btn chat-more" data-action="chat-menu" data-id="${c.id}" aria-label="Options for ${c.title}"
          aria-haspopup="menu" aria-expanded="${menuOpen ? "true" : "false"}">${icon("more")}</button>
        ${menuOpen ? html`
          <div class="menu" role="menu">
            <button role="menuitem" data-action="chat-pin" data-id="${c.id}">${icon("pin")} ${c.pinned ? "Unpin" : "Pin"}</button>
            <button role="menuitem" data-action="chat-rename" data-id="${c.id}">${icon("edit")} Rename</button>
            ${s.movingChatId === c.id ? html`
              <div class="submenu" role="group" aria-label="Move to project">
                ${s.projects.filter((p) => s.showArchived || !p.archivedAt).map((p) => html`<button role="menuitem" data-action="chat-move" data-id="${c.id}" data-project="${p.id}"
                  ${p.id === c.projectId ? "disabled" : ""}>${icon("folder")} ${p.name}</button>`)}
                ${c.projectId ? html`<button role="menuitem" data-action="chat-move" data-id="${c.id}" data-project="">No project</button>` : ""}
              </div>` : html`<button role="menuitem" data-action="chat-move-open" data-id="${c.id}">${icon("folder")} Move to project…</button>`}
            <button role="menuitem" data-action="chat-archive" data-id="${c.id}">${icon("archive")} Archive</button>
            <button role="menuitem" class="danger" data-action="chat-delete" data-id="${c.id}">${icon("trash")} Delete</button>
          </div>` : ""}
      </li>`;
  };

  const tasksOf = (projectId: string) =>
    s.tasks.filter((t) => t.projectId === projectId).sort((a, b) => (a.position ?? 0) - (b.position ?? 0));
  const needsYou = (ts: Task[]) => ts.filter((t) => t.state === "needs_input" || t.state === "waiting_resources").length;
  const running = (ts: Task[]) => ts.filter((t) => t.state === "running" || t.state === "in_review").length;

  const pinned = s.chats.filter((c) => c.pinned);
  // PROJ-ARCHIVE: archived projects are hidden unless "Show archived" is on; then they come last.
  const newest = (a: Project, b: Project) => b.updatedAt.localeCompare(a.updatedAt);
  // With another page open (Devices, Settings), only that page is marked: nothing in the lists below it.
  const inChat = s.section === "chat";
  const here = (id: string): boolean => inChat && s.activeProjectId === id;
  const active = s.projects.filter((p) => !p.archivedAt).sort(newest);
  const archived = s.projects.filter((p) => p.archivedAt).sort(newest);
  // The Chats list shows every chat (project chats with a badge), newest first.
  const loose = s.chats.filter((c) => !c.pinned);

  // NAV-FOLD: a section header is a button that folds its list; the choice is remembered on this device.
  const closed = (id: string) => s.navCollapsed.has(id);
  const fold = (id: string, ico: string, label: string, count: number) => html`
    <h2 class="label"><button class="nav-fold" type="button" data-action="nav-fold" data-section="${id}" aria-expanded="${closed(id) ? "false" : "true"}">
      ${icon(closed(id) ? "chevron-right" : "chevron-down")}${icon(ico)}<span>${label}</span>${closed(id) && count ? html`<span class="nav-count">${count}</span>` : ""}</button></h2>`;

  const projectRow = (p: Project) => {
          const ts = tasksOf(p.id);
          const n = needsYou(ts), r = running(ts);
          const open = s.expandedProjects.has(p.id);
          // Unfinished tasks first, then the rest, keeping their order.
          const shown = [...ts.filter((t) => t.state !== "done"), ...ts.filter((t) => t.state === "done")];
          const done = ts.length - shown.filter((t) => t.state !== "done").length;
          const thread = s.chats.find((c) => c.projectId === p.id && c.thread);
          return html`
          <li class="project ${open ? "open" : ""} ${p.archivedAt ? "archived" : ""} ${s.projectMenuId === p.id ? "menu-open" : ""}">
            <div class="project-row">
              <button class="project-head ${here(p.id) ? "active" : ""}" data-action="project" data-id="${p.id}" ${here(p.id) ? html`aria-current="true"` : ""}
                aria-expanded="${open ? "true" : "false"}" title="${p.description}">
                ${icon(open ? "chevron-down" : "chevron-right")}${icon("folder")}<span class="project-name">${p.name}</span>${p.role && p.role !== "owner" ? html`<span class="chip shared-chip">shared by ${p.ownerName ?? "someone"}</span>` : ""}${p.archivedAt ? html`<span class="chip archived-chip">Archived</span>` : ""}
                ${n ? html`<span class="badge attn" title="${n} waiting for you">${n}</span>` : ""}
                ${r ? html`<span class="badge run" title="${r} running">${r}</span>` : ""}
                ${ts.length ? html`<span class="nav-meta">${done}/${ts.length}</span>` : ""}
              </button>
              <button class="icon-btn project-more" data-action="project-menu" data-id="${p.id}" aria-label="Options for ${p.name}"
                aria-haspopup="menu" aria-expanded="${s.projectMenuId === p.id ? "true" : "false"}">${icon("more")}</button>
              ${s.projectMenuId === p.id ? html`
                <div class="menu" role="menu">
                  ${p.archivedAt
                    ? html`<button role="menuitem" data-action="project-unarchive" data-id="${p.id}">${icon("archive")} Unarchive</button>`
                    : html`<button role="menuitem" data-action="project-archive" data-id="${p.id}">${icon("archive")} Archive project</button>`}
                </div>` : ""}
            </div>
            ${open ? html`
              <ul>
                <li><button class="nav-item thread-row ${inChat && thread && s.activeChatId === thread.id ? "active" : ""}" data-action="open-thread" data-project="${p.id}"
                  ${inChat && thread && s.activeChatId === thread.id ? html`aria-current="page"` : ""}>${icon("spark")}<span class="nav-title">Project thread</span></button></li>
                ${s.chats.filter((c) => c.projectId === p.id && !c.pinned && !c.thread).map((c) => chatRow(c))}
                ${shown.slice(0, s.allTasksShown.has(p.id) ? undefined : TASKS_SHOWN).map((t) => html`
                  <li class="task-line state-${t.state}">
                    <button class="nav-item ${inChat && s.openTaskId === t.id ? "active" : ""}" data-action="open-task" data-id="${t.id}" ${inChat && s.openTaskId === t.id ? html`aria-current="true"` : ""} title="${t.title}">
                      <span class="task-dot" aria-hidden="true"></span><span class="nav-title">${t.title}</span>
                    </button>
                  </li>`)}
                ${shown.length > TASKS_SHOWN ? html`
                  <li class="more"><button class="nav-item" data-action="project-more" data-id="${p.id}"
                    aria-expanded="${String(s.allTasksShown.has(p.id))}">
                    ${s.allTasksShown.has(p.id) ? "Show fewer" : `${shown.length - TASKS_SHOWN} more`}</button></li>` : ""}
                <li><button class="nav-item new-in-project" data-action="new-chat" data-project="${p.id}">${icon("plus")} New chat here</button></li>
              </ul>` : ""}
          </li>`;
  };

  // The app's other pages; the open one is marked like every selected row.
  const page = (id: AppState["section"], ico: string, label: string) => html`
      <button class="nav-item page-link ${s.section === id ? "active" : ""}" data-action="${id}" ${s.section === id ? html`aria-current="page"` : ""}>${icon(ico)} ${label}</button>`;

  return html`
    <div class="pane-head">
      <div class="server" title="${s.server?.url ?? ""}">
        <img class="server-logo" src="${logoUrl(s.logoVersion)}" alt="" width="28" height="28">
        <strong class="server-name">${s.server?.name ?? ""}</strong>
        <h1 class="page-title only-phone">Work</h1>
      </div>
      <button class="icon-btn only-phone" data-action="pane" data-pane="main" aria-label="Close">${icon("close")}</button>
    </div>
    <div class="find-row">
      <button class="search-field" data-action="search" aria-keyshortcuts="Control+K">${icon("search")}<span>Search</span><kbd>Ctrl K</kbd></button>
      <button class="btn primary new-chat" data-action="new-chat" aria-label="New chat" title="New chat">${icon("plus")}</button>
    </div>
    <nav class="nav" aria-label="Work, projects and chats">
      ${renderWorkList(workList(s.tasks, s.projects, s.agents, !!s.showArchived), { taskId: s.section === "chat" || s.section === "changes" ? s.openTaskId : undefined, chatId: s.section === "chat" ? s.activeChatId : undefined, toggled: s.navCollapsed })}
      ${pinned.length ? html`
        <div class="nav-head">${fold("pinned", "pin", "Pinned", pinned.length)}</div>
        ${closed("pinned") ? "" : html`<ul class="loose">${pinned.map((c) => chatRow(c))}</ul>`}` : ""}
      <div class="nav-head">
        ${fold("projects", "folder", "Projects", active.length)}
        <button class="icon-btn new-project-btn" id="new-project-btn" type="button" data-action="new-project" aria-expanded="${s.newProjectOpen ? "true" : "false"}" aria-label="${t("projNew")}" title="${t("projNew")}">${icon("plus")}</button>
      </div>
      ${closed("projects") ? "" : html`
      ${s.newProjectOpen ? html`<form class="new-project" id="new-project-form" aria-label="${t("projNew")}">
        <label class="sr-only" for="new-project-name">${t("projName")}</label>
        <input id="new-project-name" name="name" maxlength="80" required placeholder="${t("projName")}" autocomplete="off">
        <label class="sr-only" for="new-project-type">${t("projType")}</label>
        <select id="new-project-type" name="ptype">
          <option value="chat">${t("projTypeChat")}</option>
          <option value="game">${t("projTypeGame")}</option>
          <option value="programming">${t("projTypeProgramming")}</option>
        </select>
        ${s.newProjectError ? html`<p class="error small" role="alert">${s.newProjectError}</p>` : ""}
        <div class="form-buttons">
          <button class="btn small" type="button" data-action="new-project-cancel">${t("msgCancel")}</button>
          <button class="btn small primary" type="submit">${t("projCreate")}</button>
        </div>
      </form>` : ""}
      <ul class="projects">
        ${active.map(projectRow)}
      </ul>
      ${archived.length ? html`
        <button class="nav-item archived-toggle" data-action="archived-toggle" aria-expanded="${s.showArchived ? "true" : "false"}">
          ${icon(s.showArchived ? "chevron-down" : "chevron-right")}${icon("archive")}<span class="nav-title">Archived</span><span class="nav-meta">${archived.length}</span></button>
        ${s.showArchived ? html`<ul class="projects archived-list">${archived.map(projectRow)}</ul>` : ""}` : ""}`}
      <div class="nav-head">${fold("chats", "chat", "Chats", loose.length)}</div>
      ${closed("chats") ? "" : html`<ul class="loose">${loose.map((c) => chatRow(c, true))}</ul>`}
    </nav>
    <div class="account">
      ${page("devices", "pc", "Devices")}
      ${page("capabilities", "box", "Models and tools")}
      ${s.features.gpus ? page("studio", "image", "Studio") : ""}
      ${s.features.assets ? page("assets", "library", "Library") : ""}
      ${page("settings", "gear", "Settings")}
      <div class="user-row">
        <span class="avatar" aria-hidden="true">${(s.userName ?? "?").slice(0, 1).toUpperCase()}</span>
        <span class="nav-title">${s.userName ?? ""}</span>
        ${s.solo ? "" : html`<button class="btn small" data-action="logout">${icon("logout")} Sign out</button>`}
      </div>
    </div>`;
}

/** LOOK-01: the phone's bottom bar: the work list and the three pages used most. */
export function renderBottomBar(s: AppState): SafeHtml {
  const work = s.section === "chat" || s.section === "changes"; // the changes belong to a task in the list
  const tab = (on: boolean, ico: string, label: string, target: SafeHtml) =>
    html`<button type="button" ${target} ${on ? html`aria-current="page"` : ""}>${icon(ico)}<span>${label}</span></button>`;
  return html`
    ${tab(work, "tasks", "Work", html`data-action="work"`)}
    ${tab(s.section === "devices", "pc", "Devices", html`data-action="devices"`)}
    ${s.features.gpus ? tab(s.section === "studio", "image", "Studio", html`data-action="studio"`) : ""}
    ${tab(s.section === "settings", "gear", "Settings", html`data-action="settings"`)}`;
}
