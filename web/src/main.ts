import { showElsewhere, showSignIn } from "./views/signin";
import { showFirstStart } from "./firststartpage";
import { showFirstWork } from "./firstworkpage";
import { HttpApi } from "./api/http";
import { $, html, html as h, morph, mount, onAction, restoreBusy, busyWhile, swUrl } from "./core/html";
import { attachLiveMarkdown } from "./core/livemd";
import { attachUndo } from "./core/undo";
import { initZoom, setZoom, setZoomNote, zoomBy } from "./core/zoom";
import { buildExport, exportName } from "./core/chatexport";
import { toggleLocal, withList } from "./core/reactions";
import { closeMenu, openMenu, PICKER, QUICK, type MenuItem } from "./views/msgmenu";
import { initResize } from "./core/resize";
import { MockApi } from "./api/mock";
import type { KompanionApi, ServerEvent } from "./api/client";
import type { AdminSettings, Effort, Project, ProjectSettingsChange, Role, Server, TaskKind, TaskState, ThemeChoice, SearchResult } from "./api/types";
import { parseLinks } from "./views/overview";
import { openSearch } from "./views/search";
import { renderAgents } from "./views/agents";
import { icon } from "./views/icons";
import { mountToast, toastError, toastOk } from "./core/toast";
import { renderMarkdown } from "./core/markdown";
import * as deskNotify from "./core/desknotify";
import * as webPush from "./core/webpush";
import { saveText, onCodeAction, setCodeTheme, applyCodeTheme, applyLigatures, setLigatures } from "./core/codeblocks";
import { onMediaAction } from "./core/media";
import { paneProject, store, loadPcChoice, savePcChoice, type AppState } from "./state";
import { showConnect } from "./views/connect";
import { renderBottomBar, renderSidebar } from "./views/sidebar";
import { renderDevices } from "./views/devices";
import { changesActions, changesMaybeStale, changesTask, openChanges, setupChanges } from "./changespage";
import { renderRoute } from "./views/routeline";
import { backStep } from "./back";
import { accept as acceptFiles, release as releaseFiles, renderPending, type Pending } from "./views/attach";
import type { Attached } from "./core/attachments";
import { lang, t } from "./core/i18n";
import { draftOf, PRESETS, providersSection } from "./views/providerform";
import { autoRunChip, composer, effortChip, effortChipKey, overseerChip, overseerOn, setAssistantName, toolsChip, webChip, elapsedText, fillMessage, flashMessage, groupChoice, messageViews, openSteps, renderEmpty, renderHeader, renderMessage, setCardStyle as setStepCardStyle, setExplainOn, explanations, openExplains, fillExplain, messageText, setEditingMessage, stepArtifact, type MessageView } from "./views/conversation";
import { openArtifact } from "./views/artifactpane";
import { KeyedList } from "./core/keyed";
import { paneTabs, renderTasks, setAssetThumbs } from "./views/tasks";
import { openFacts, renderFacts } from "./views/facts";
import { filterDeps, setDep } from "./views/deppicker";
import { composeDescription } from "./views/taskdesc";
import { REFRESH_STEPS, markUpdating, unmarkUpdating } from "./views/machines";
import { confirmPermanent, grantFromForm, type GrantView } from "./views/access";
import { renderPcActions, renderPcPicker } from "./views/pcactions";
import { renderLessons } from "./views/lessons";
import { AssetsView } from "./views/assets";
import { HttpAssets, type AssetsApi } from "./api/assets";
import { MockAssets } from "./api/assets-mock";
import { openActs, renderActivity } from "./views/activity";
import { loadMcpOwn, mcpActions, setupMcp } from "./mcpdialog";
import { renderCapabilities, type GpuModeName } from "./views/capabilities";
import { renderKnowledge } from "./views/knowledge";
import { renderStudioMake, renderStudioLibrary } from "./views/studio";

// STU-01: the Studio prompt lives here, not in the state, so typing doesn't re-render the form.
let studioPrompt = "";
let effortKey = ""; // EFF-02: what the effort chip last showed (effortChipKey)
type AppStateFilter = NonNullable<import("./state").AppState["tasksOverviewFilter"]>;
let trayKey = ""; // TASK-OVERVIEW: the running tasks the desktop tray last got
let studioLyrics = ""; // STU-02: music lyrics and the audio length, kept the same way
let studioSeconds = "";
let studioRating = ""; // STU-01c: the picked rating ("" = the first one offered)
let studioFace: File | undefined; // STU-01d: the face photo (a re-render empties the file input)
let studioFaceWeight = "";
let studioNegative = ""; // STU-N1: the Leave out words, kept like the prompt
let studioHelmet = ""; // STU-C3: the helmet description (empty: no helmet pair)
const studioSides: Record<string, "on" | "off"> = {}; // STU-C3: which side each helmet pair shows
import { ALL_FEATURES } from "./api/types";
import { openLightbox } from "./core/lightbox";
import { matchSlash, renderSlash, typingSlash, type SlashCommand } from "./core/slash";
import { listMics, Reader, Recorder, saveVoicePrefs, type VoicePrefs } from "./core/voice";

// NAV-01: a page (Studio, Assets, Capabilities, Settings) puts one entry in the browser history, so
// back (browser, phone gesture, Android app) returns to the chat. navEntry: that entry is there;
// skipPop: the next popstate is our own history.back() after the chat was opened another way.
let navEntry = false;
let skipPop = false;
// Unsaved edits on the Settings page: leaving asks first (what the old Settings window did).
let settingsDirty = false;
let assetsView: AssetsView | undefined;
let assetsApi: AssetsApi | undefined; // shared by the Assets section and game projects' asset picker

/** Shows a grant change at once, marked pending until the computer confirms it. */
function markGrant(machineId: string, target: string, pending: "add" | "revoke", g?: Partial<GrantView>): void {
  const grants = { ...store.get().grants };
  const list = (grants[machineId] ?? []).filter((x) => x.target !== target || pending === "revoke");
  grants[machineId] = pending === "revoke"
    ? list.map((x) => (x.target === target ? { ...x, pending } : x))
    : [...list, { target, rights: [], grantedBy: store.get().userName ?? "you", grantedAt: new Date().toISOString(), expires: null, ...g, pending }];
  store.set({ grants });
}

let savePrefs: ReturnType<typeof setTimeout> | undefined;
import { renderSettings, webPushRow } from "./views/settings";
import { counts as taskCounts, openTrace, renderTasksOverview } from "./views/taskoverview";
import { pageHead } from "./views/pagehead";
import { modal } from "./core/modal";
import { doneChip as overseerDoneChip, markDone as markOverseerDone } from "./core/overseer";
import { taskOfChat } from "./core/worklist";
import { openSkillSheet } from "./views/skillsheet";


declare const __DEMO__: boolean;

let api: KompanionApi;
let root = $("#app");

/** Served by a Kompanion server: use it. Opened as a file, or with ?demo: demo mode. */
async function boot(): Promise<void> {
  const demo = !location.protocol.startsWith("http") || new URLSearchParams(location.search).has("demo");
  if (!demo) {
    // Never fall back to example data on a real server: retry, then say so.
    const http = new HttpApi();
    for (let attempt = 1; ; attempt++) {
      try {
        const status = await http.status();
        api = http;
        const server = { url: location.origin, name: location.hostname, version: status.version };
        if (status.user) return enter(server, !!status.firstStart);
        if (status.solo) return showElsewhere(root);
        return showSignIn(root, api, status, () => fresh().then(async () => enter(server, !!(await http.status()).firstStart)));
      } catch {
        if (attempt >= 3) return showUnreachable(root, () => void boot());
        await new Promise((r) => setTimeout(r, 1500));
      }
    }
  }
  document.body.classList.add("demo");
  api = new MockApi();
  showConnect(root, api, (server) => enter(server, new URLSearchParams(location.search).has("first")));
}

/** SOLO-01: an admin picks a model first, once. */
async function enter(server: Server, first: boolean): Promise<void> {
  if (!first) return start(server);
  showFirstStart(await fresh(), api, async (picked) => {
    if (!picked) return start(server);
    // Then a folder and the first task; the app opens on that task.
    showFirstWork(await fresh(), api, (task) => {
      if (task) history.replaceState(null, "", `#task=${encodeURIComponent(task)}`);
      void start(server);
    });
  });
}

function showUnreachable(el: HTMLElement, retry: () => void): void {
  mount(el, html`
    <main class="connect">
      <div class="connect-card">
        <h1>Kreative Kompanion</h1>
        <p class="error" role="alert">Can't reach the Kompanion server right now. It may be restarting.</p>
        <button class="btn primary" type="button" id="retry">Try again</button>
      </div>
    </main>`);
  $("#retry", el).addEventListener("click", retry, { once: true });
}

/** Replace #app with a clean element (drops the previous screen's listeners). */
async function fresh(): Promise<HTMLElement> {
  const el = root.cloneNode(false) as HTMLElement;
  root.replaceWith(el);
  root = el;
  return el;
}

initZoom(); // ZOOM-01: the saved size is on before the first screen is drawn
boot();

async function start(server: Server): Promise<void> {
  // Apps 2: the service worker makes the app installable and opens it offline. HTTPS only
  // (not the dev server or the demo preview); a failure never matters.
  if ("serviceWorker" in navigator && location.protocol === "https:" && !__DEMO__) {
    navigator.serviceWorker.register(swUrl()).catch(() => undefined);
  }
  const shellRoot = await fresh();

  mount(shellRoot, html`
    <div class="shell" data-pane="main">
      <aside class="pane left" id="left" aria-label="Projects and chats"></aside>
      <main class="pane center">
        <header class="conv-head" id="conv-head"></header>
        <div class="tasks-overview-slot" id="tasks-overview-slot"></div>
        <div class="route-slot" id="route-slot"></div>
        <div class="messages" id="messages">
          <div class="empty-slot" id="empty-slot"></div>
          <div class="msg-list" id="msg-list" role="log" aria-live="polite"></div>
        </div>
        <div class="composer-wrap"><div id="lessons"></div><div id="pc-actions"></div>${composer()}</div>
      </main>
      <section class="pane changes-pane" id="changes" aria-label="Changes"></section>
      <section class="pane devices-pane" id="devices" aria-label="Devices"></section>
      <section class="pane assets-pane" id="assets" aria-label="Library"></section>
      <section class="pane caps-pane" id="caps" aria-label="Models and tools"></section>
      <section class="pane studio-pane" id="studio" aria-label="Studio"></section>
      <aside class="pane right" id="right" aria-label="Tasks"></aside>
      <div class="scrim" data-action="pane" data-pane="main"></div>
      <section class="pane settings-pane" id="settings" aria-label="Settings"></section>
      <nav class="bottom-bar" id="bottom-bar" aria-label="Main"></nav>
    </div>`);

  const [projects, chats, tasks, providers, roles, machines, today, status] = await Promise.all([
    api.listProjects(), api.listChats(), api.listTasks(), api.listProviders(), api.listRoles(),
    api.listMachines(), api.today(), api.status(),
  ]);
  store.set({
    server: { ...server, name: status.name || server.name }, projects, chats, tasks, providers, roles, machines, today,
    userName: status.user ?? undefined, solo: !!status.solo, isAdmin: !!status.admin, isAdult: !!status.adult, machineName: status.machineName ?? undefined, about: status.sourceUrl ? { version: status.version, sourceUrl: status.sourceUrl } : undefined, mcpServers: status.mcp ?? [], mcpInfo: status.mcpInfo ?? {}, theme: status.theme ?? "system", overseer: status.overseer ?? { name: "Overseer", interject: false }, maxSteps: status.maxSteps ?? 10, maxUploadMb: status.maxUploadMb ?? 0, explain: status.explain ?? { on: false, verbose: false },
    machinesRefresh: status.machinesRefresh ?? 5, gpuPins: status.gpuPins ?? [], cardStyle: status.cardStyle ?? {}, windshift: status.windshift, windshiftWarning: status.windshiftWarning, features: { ...ALL_FEATURES, ...(status.features ?? {}) }, logoVersion: status.logoVersion,
  });
  setStepCardStyle(status.cardStyle ?? {});
  setExplainOn(!!status.explain?.on);
  applyTheme(status.theme ?? "system");
  applyCodeTheme();
  applyLigatures();
  api.voiceInfo().then((voice) => store.set({ voice }), () => store.set({ voice: { enabled: false, voices: [] } }));
  wire(shellRoot);
  setupChanges(api, $("#changes"));
  setupMcp(api);
  void loadAgents();
  await openChat(chats[0]?.id);
  await followHash();
  window.addEventListener("hashchange", () => void followHash());
}

/** Links in mails and in the project thread: #task=<id> opens that task's detail, #chat=<id> that chat, #settings=roles that part of Settings. */
async function followHash(): Promise<void> {
  const [, kind, id, msg] = /^#(task|chat|settings)=([\w-]+)(?:&msg=([\w-]+))?$/.exec(location.hash) ?? [];
  if (!id) return;
  history.replaceState(null, "", location.pathname + location.search);
  if (kind === "settings") {
    const title = SETTINGS_SECTIONS.find((x) => x.toLowerCase().replace(/ /g, "-") === id);
    if (title) await goTo({ kind: "setting", id, title, parent: null, snippet: "" });
  } else if (kind === "task" && store.get().tasks.some((t) => t.id === id)) {
    await showTask(id);
  } else if (kind === "chat" && msg) {
    await jumpToMessage(id, msg);
  } else if (kind === "chat") {
    await openChat(id);
  }
}

/** Opens a chat scrolled to one message, which lights up briefly (search hits, notification links). */
async function jumpToMessage(chatId: string | undefined, msgId: string): Promise<void> {
  flashMessage(msgId);
  await openChat(chatId);
  whenShown(() => {
    const el = document.getElementById(`msg-${msgId}`);
    if (el) {
      el.scrollIntoView({ block: "center" });
      el.classList.add("search-hit");
      setTimeout(() => { flashMessage(undefined); document.getElementById(`msg-${msgId}`)?.classList.remove("search-hit"); }, 2500);
      return true;
    }
    return false;
  });
}

/** Settings sections the global search finds by name (their headings in Settings). */
const SETTINGS_SECTIONS = ["Appearance", "General", "Mail", "Logo", "Colours", "Notifications", "Connections", "Roles", "Voice", "Card colours", "Connected models"];

/** Runs `f` on the next frames until it returns true (at most 40 frames): the item appears after a render or a load. */
function whenShown(f: () => boolean, tries = 40): void {
  if (!f() && tries > 0) requestAnimationFrame(() => whenShown(f, tries - 1));
}

function openSearchPalette(opener?: HTMLElement | null): void {
  openSearch({ search: (q) => api.search(q), settings: SETTINGS_SECTIONS, go: (r) => void goTo(r) }, opener);
}

/** Opens a search hit: the exact task, chat, message, project or Settings section. */
async function goTo(r: SearchResult): Promise<void> {
  switch (r.kind) {
    case "task":
      await showTask(r.id);
      return;
    case "chat":
      await openChat(r.id);
      return;
    case "message":
      await jumpToMessage(r.parent ?? undefined, r.id);
      return;
    case "project": {
      const expanded = new Set(store.get().expandedProjects);
      expanded.add(r.id);
      store.set({ expandedProjects: expanded, activeProjectId: r.id, taskScope: "project", section: "chat", pane: "left" });
      whenShown(() => {
        const el = document.querySelector<HTMLElement>(`[data-action="project"][data-id="${CSS.escape(r.id)}"]`);
        if (el) {
          el.scrollIntoView({ block: "nearest" });
          el.focus();
          return true;
        }
        return false;
      });
      return;
    }
    case "setting": {
      if (store.get().section !== "settings") {
        document.querySelector<HTMLElement>('[data-action="settings"]')?.click();
      }
      const heading = () => [...document.querySelectorAll<HTMLElement>("#settings h3")].find((x) => x.textContent.trim() === r.title);
      // Settings draws itself again when its data comes in, which moves the heading: back to it, until the user does something.
      const still = new AbortController();
      for (const act of ["wheel", "pointerdown", "keydown", "touchstart"]) addEventListener(act, () => still.abort(), { signal: still.signal, passive: true });
      for (const ms of [150, 400, 900]) setTimeout(() => { if (!still.signal.aborted) heading()?.scrollIntoView({ block: "start" }); }, ms);
      setTimeout(() => still.abort(), 1000);
      whenShown(() => {
        const h = heading();
        if (h) {
          h.scrollIntoView({ block: "start" });
          h.classList.add("search-hit");
          setTimeout(() => h.classList.remove("search-hit"), 2500);
          return true;
        }
        return false;
      });
      return;
    }
  }
}

/** The chat a task has of its own (made when Kompanion first ran it), when it is still there. */
const taskChat = (s: AppState, id: string | undefined): string | undefined => {
  const chatId = s.tasks.find((t) => t.id === id)?.chatId;
  return chatId && s.chats.some((c) => c.id === chatId) ? chatId : undefined;
};

/** LOOK-01: opens a task from anywhere: its own chat in the middle (when it has one) and its detail in the
 *  side panel, which opens even when it was collapsed. A phone shows the chat, else the detail. */
async function showTask(id: string | undefined): Promise<void> {
  const own = taskChat(store.get(), id);
  if (own && own !== store.get().activeChatId) await openChat(own);
  store.set({ openTaskId: id, rightTab: "tasks", pane: own ? "main" : "right", section: "chat" });
  $(".shell").dispatchEvent(new CustomEvent("kk-expand", { detail: "right" }));
}

/** Opens a task from outside the task list (a notification click). */
const openTaskById = (id: string): void => void showTask(id).catch(showError);

/** PC-SYNC: the chat's computer as the server keeps it (the same on every device), else this browser's last pick. */
function chatPc(chatId: string | undefined): string | undefined {
  const s = store.get();
  const saved = chatId ? s.chats.find((c) => c.id === chatId)?.machineId : undefined;
  if (saved !== undefined && (saved === "" || !s.machines.length || s.machines.some((m) => m.id === saved))) return saved || undefined;
  return loadPcChoice(chatId);
}

async function openChat(chatId?: string): Promise<void> {
  const messages = chatId ? await api.listMessages(chatId) : [];
  // The computer picked for this chat comes back; a new chat starts from the last pick.
  swapDraft?.(chatId ?? "");
  closeMenu();
  store.set({ activeChatId: chatId, messages, reactions: {}, editingTitle: false, openTaskId: undefined, pane: "main", section: "chat", paneProjectId: undefined, pcMachineId: chatPc(chatId), chatContext: undefined, contextOpen: false });
  // MSG-REACT: the emoji on this chat's messages arrive a moment after the messages.
  if (chatId) void api.reactions(chatId).then((reactions) => { if (store.get().activeChatId === chatId) store.set({ reactions }); }).catch(() => undefined);
  if (chatId) void api.chatContext(chatId).then((c) => { if (store.get().activeChatId === chatId) store.set({ chatContext: c }); }).catch(() => undefined);
  const prompt = document.getElementById("prompt") as HTMLTextAreaElement | null;
  if (prompt && window.matchMedia("(pointer: fine)").matches) prompt.focus();
  store.set({ pcActions: chatId ? await api.listActions(chatId).catch(() => []) : [] });
  store.set({ lessons: chatId ? await api.listLessons(chatId).catch(() => []) : [] });
}

/** LOOK-01: the Devices page, on its computers or on what may be done on them. */
function showDevices(tab: AppState["devicesTab"]): void {
  store.set({ section: "devices", devicesTab: tab, pane: "main", chatMenuId: undefined });
  if (tab === "access") void loadAccess();
}

let messageList: KeyedList<MessageView> | undefined;

let firstRender = true;
let lastPcKey = "";
let lastHeader = "";
let lastRoute = "";

/** True when any of these state fields changed since the last render. */
const changed = (s: AppState, prev: AppState, keys: (keyof AppState)[]) => firstRender || keys.some((k) => s[k] !== prev[k]);

/** Form fields the user changed (marked data-edited on input/change) that the template doesn't
 *  know about yet: "form class|form data-id|name" -> value. */
function editedFields(root: HTMLElement): Map<string, string> {
  const out = new Map<string, string>();
  for (const f of root.querySelectorAll<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>("form input[name], form textarea[name], form select[name]")) {
    if (f instanceof HTMLInputElement && (f.type === "checkbox" || f.type === "radio" || f.type === "file")) continue;
    if (f.dataset.edited) out.set(`${f.form?.className}|${f.form?.dataset.id ?? ""}|${f.name}`, f.value);
  }
  return out;
}

/** Re-mounts a pane but keeps its scroll position and the focused field. */
function remount(el: HTMLElement, content: ReturnType<typeof renderSidebar>): void {
  const scrollers = [el, ...el.querySelectorAll<HTMLElement>(".nav, .task-groups, .task-detail, .sheet")];
  const tops = scrollers.map((x) => x.scrollTop);
  const focused = el.contains(document.activeElement) ? document.activeElement as HTMLInputElement : null;
  const focusId = focused?.id ?? "";
  const focusKey = !focusId && focused?.form && focused.name ? `${focused.form.className}|${focused.form.dataset.id ?? ""}|${focused.name}` : "";
  // Typing in a field that re-renders (the asset picker) must not move the caret.
  const caret = focused && typeof focused.selectionStart === "number" ? [focused.selectionStart, focused.selectionEnd ?? focused.selectionStart] : null;
  const edited = editedFields(el);
  morph(el, content);
  // Put back what the user typed (it is not in the state the template renders from).
  for (const f of el.querySelectorAll<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>("form input[name], form textarea[name], form select[name]")) {
    const v = edited.get(`${f.form?.className}|${f.form?.dataset.id ?? ""}|${f.name}`);
    if (v !== undefined) { f.value = v; f.dataset.edited = "1"; }
  }
  const after = [el, ...el.querySelectorAll<HTMLElement>(".nav, .task-groups, .task-detail, .sheet")];
  after.forEach((x, i) => { if (tops[i]) x.scrollTop = tops[i]; });
  if (focusId || focusKey) {
    const f = (focusId ? document.getElementById(focusId)
      : [...el.querySelectorAll<HTMLInputElement>("form [name]")].find((x) => `${x.form?.className}|${x.form?.dataset.id ?? ""}|${x.name}` === focusKey)) as HTMLInputElement | null;
    // preventScroll: focus() would scroll the field into view and undo the restored position on every live update.
    f?.focus({ preventScroll: true });
    if (f && caret) try { f.setSelectionRange(caret[0], caret[1]); } catch { /* not a text field */ }
  }
}

// Each pane re-renders only when the state it shows changes, so live machine
// stats (every second on "Live") never rebuild Settings, a task being edited,
// or the sidebar.
function render(s: AppState, prev: AppState): void {
  const shell = $(".shell");
  shell.dataset.pane = s.pane;
  shell.dataset.section = s.section;
  if (s.section === "assets" && (s.section !== prev.section || firstRender)) assetsView?.show();
  if (s.section !== prev.section || firstRender) watchCapabilities(s.section === "capabilities");
  if (s.section === "capabilities" && changed(s, prev, ["capabilities", "section", "gpuTimeline", "gpuRange", "features", "knowledge", "knowledgeUploads", "projects", "mcpOwn"])) remount($("#caps"), renderCapabilities(s.capabilities, s.gpuTimeline, s.gpuRange, s.features.gpus, renderKnowledge(s.knowledge, s.projects, s.knowledgeUploads), s.mcpOwn?.servers));
  if (s.section === "devices" && changed(s, prev, ["section", "devicesTab", "machines", "today", "machinesRefresh", "tasks", "pairing", "gpuOpen", "gpuPins", "cardStyle", "grants", "accessHistory"])) remount($("#devices"), renderDevices(s));
  if (s.section === "changes" && changed(s, prev, ["tasks", "projects"])) {
    const at = (x: AppState) => x.tasks.find((t) => t.id === changesTask())?.state;
    changesMaybeStale(at(s), at(prev));
  }
  if (changed(s, prev, ["section", "features"])) mount($("#bottom-bar"), renderBottomBar(s));
  if (s.section === "studio") {
    // The form and the library render apart, so a finished image doesn't touch what is being typed.
    if (s.section !== prev.section || firstRender) mount($("#studio"), h`<div class="studio">
      ${pageHead("Studio", "Describe it, pick a type and a size; Kompanion picks the GPU.")}
      <div id="studio-make"></div><div id="studio-lib"></div></div>`);
    if (changed(s, prev, ["studioTypes", "studioForm", "section"]) || firstRender) mount($("#studio-make"), renderStudioMake(s.studioTypes, s.studioForm, studioPrompt, studioLyrics, studioSeconds, studioRating, s.isAdult, studioFace?.name ?? "", studioFaceWeight, studioNegative, studioHelmet));
    if (changed(s, prev, ["studioTypes", "studioRuns", "section", "projects", "studioSent", "studioPicked", "studioHidden"]) || (!s.studioRuns && changed(s, prev, ["studioForm"])) || firstRender) mount($("#studio-lib"), renderStudioLibrary(s.studioTypes, s.studioRuns, s.projects, s.studioSent, s.studioPicked, s.studioHidden, studioSides, !!s.studioForm.error));
  }

  if (changed(s, prev, ["chats", "projects", "tasks", "activeChatId", "activeProjectId", "expandedProjects",
    "chatMenuId", "movingChatId", "renamingChatId", "server", "userName", "logoVersion", "section", "allTasksShown", "openTaskId",
    "projectMenuId", "showArchived", "newProjectOpen", "newProjectError", "navCollapsed", "agents", "features"])) {
    remount($("#left"), renderSidebar(s));
    const menu = document.querySelector<HTMLElement>(".chat-row.menu-open .menu, .project.menu-open .menu");
    if (menu) placeMenu(menu);
  }
  if (s.renamingChatId && s.renamingChatId !== prev.renamingChatId) {
    const input = document.querySelector<HTMLInputElement>("form.rename input");
    input?.focus();
    input?.select();
  }
  // CTX-01: the context meter lives in the header too.
  // (A title being edited keeps its field: a message or a context update must not redraw it under the cursor.)
  if (changed(s, prev, ["chats", "projects", "activeChatId", "activeProjectId", "messages", "roles", "tasks", "chatContext", "contextOpen", "compacting", "contextSummaryOpen", "tasksOverviewOpen", "editingTitle"]) && !(s.editingTitle && prev.editingTitle && s.activeChatId === prev.activeChatId)) {
    // Only a header that looks different is drawn again: a running task's progress tick changes
    // "tasks" every second or so, and replacing the same header each time redrew the meter mid-read.
    const head = renderHeader(s);
    if (head.value !== lastHeader) {
      lastHeader = head.value;
      // The chip keeps focus when the header is drawn again (it has an id; mount does not keep it).
      const chipFocused = document.activeElement?.id === "ov-chip";
      mount($("#conv-head"), head);
      if (chipFocused) document.getElementById("ov-chip")?.focus();
    }
  }
  // LOOK-01: the route of the task this chat belongs to.
  if (changed(s, prev, ["tasks", "activeChatId", "taskCosts", "agents"])) {
    const own = taskOfChat(s.tasks, s.activeChatId);
    const line = own ? renderRoute(own, s.taskCosts?.taskId === own.id ? s.taskCosts.cost : null, s.agents) : h``;
    if (line.value !== lastRoute) { lastRoute = line.value; mount($("#route-slot"), line); }
  }
  if (s.editingTitle && !prev.editingTitle) {
    const input = document.querySelector<HTMLInputElement>("#conv-head form.title-edit input");
    input?.focus();
    input?.select();
  }
  // TASK-OVERVIEW: the desktop app's tray follows the running tasks (count, badge, menu).
  const tauriCore = (window as { __TAURI__?: { core?: { invoke(cmd: string, args: unknown): Promise<unknown> } } }).__TAURI__?.core;
  if (tauriCore && (firstRender || changed(s, prev, ["tasks", "projects"]))) {
    const running = taskCounts(s).active.map((x) => ({ id: x.id, title: x.title, step: x.step ?? "" }));
    const key = JSON.stringify(running);
    if (key !== trayKey) {
      trayKey = key;
      tauriCore.invoke("running_tasks", { tasks: running }).catch(() => undefined);
    }
  }
  // TASK-OVERVIEW: the running-tasks panel under the top bar.
  if (firstRender || changed(s, prev, ["tasksOverviewOpen", "tasksOverviewFilter", "tasksOverviewTaskId", "tasksOverviewTrace", "tasksOverviewTraceError", "tasks", "projects", "pcActions"])) {
    remount($("#tasks-overview-slot"), renderTasksOverview(s));
  }
  if (firstRender || changed(s, prev, ["chats", "activeChatId", "draftOverseer", "overseer", "projects", "activeProjectId"])) {
    // OVR-01: the Overseer chip, and its name on the answers of an Overseer chat (its own switch or its project's).
    setAssistantName(overseerOn(s) ? s.overseer.name : "Kompanion");
    mount($("#overseer-slot"), overseerChip(s));
  }
  if (firstRender || changed(s, prev, ["chats", "activeChatId", "draftAutoRun", "maxSteps", "projects", "activeProjectId"])) {
    mount($("#autorun-slot"), autoRunChip(s)); // AUTO-01
  }
  if (firstRender || changed(s, prev, ["chats", "activeChatId", "roles", "providers", "effortMenuOpen", "effortModelsOpen", "draftEffort", "draftOverseer", "projects", "activeProjectId"])) {
    // A re-mount (or closing the menu) drops focus inside the chip: give it back.
    const hadFocus = !!document.activeElement?.closest(".effort") || (prev.effortMenuOpen && !s.effortMenuOpen && document.activeElement === document.body);
    const key = effortChipKey(s);
    // (An empty slot: the composer around it was drawn again.)
    if (firstRender || key !== effortKey || !$("#effort-slot").firstElementChild) mount($("#effort-slot"), effortChip(s));
    effortKey = key;
    if (s.effortMenuOpen && !prev.effortMenuOpen) document.querySelector<HTMLElement>('.effort-menu [aria-checked="true"]')?.focus();
    else if (hadFocus && !s.effortMenuOpen) document.querySelector<HTMLElement>(".effort-chip")?.focus();
  }
  // CHAT-01: the Tools chip (MCP servers this chat may use).
  if (firstRender || changed(s, prev, ["chats", "activeChatId", "mcpServers", "draftMcp", "toolsMenuOpen"])) {
    mount($("#web-slot"), webChip(s));
    mount($("#tools-slot"), toolsChip(s));
  }
  // Machine stats tick every second on "Live": only re-mount the picker and the cards
  // when the list of computers or the cards really changed (a re-mount on every tick
  // closed the dropdown and made the chat jump).
  const pcKey = s.machines.filter((m) => m.id !== "server").map((m) => `${m.id}:${m.name}:${m.online}`).join("|");
  if (firstRender || pcKey !== lastPcKey || s.pcMachineId !== prev.pcMachineId) {
    mount($("#pc-slot"), renderPcPicker(s.machines.filter((m) => m.id !== "server"), s.pcMachineId));
  }
  if (firstRender || s.lessons !== prev.lessons) mount($("#lessons"), renderLessons(s.lessons));
  applyComposerAccess(s);
  if (firstRender || s.pcActions !== prev.pcActions || pcKey !== lastPcKey || s.cardStyle !== prev.cardStyle) {
    const box = $("#messages");
    const atBottom = box.scrollHeight - box.scrollTop - box.clientHeight < 80;
    mount($("#pc-actions"), renderPcActions(s.pcActions.filter((a) => a.state === "pending"), Object.fromEntries(s.machines.map((m) => [m.id, m.name])), s.cardStyle));
    if (atBottom) box.scrollTop = box.scrollHeight;
  }
  lastPcKey = pcKey;
  const rightKeys: (keyof AppState)[] = s.rightTab === "tasks"
    ? ["rightTab", "section", "tasks", "projects", "openTaskId", "editingTaskId", "taskScope", "activeProjectId", "activeChatId", "chats", "projectAssets", "devSettings", "assetPick", "runCheck", "taskRuns", "taskCosts", "taskFilter", "collapsedGroups", "machines", "showArchived", "overviews", "overviewEditing", "overviewMore", "overviewActivityAll", "overviewPreview", "overviewOpen", "overviewOpen", "memberError", "paneProjectId", "agents"]
    : s.rightTab === "activity" ? ["rightTab", "activity", "activityFilter", "weeklyCosts"]
    : s.rightTab === "facts" ? ["rightTab", "facts", "factsKey", "factsQuery", "editingFactId", "factsHidden", "projects", "activeChatId", "paneProjectId"]
    : ["rightTab", "agents", "tasks"];
  // Never rebuild the task editor under the user's hands; only when it opens or closes.
  const editing = s.rightTab === "tasks" && s.editingTaskId && s.editingTaskId === prev.editingTaskId && !firstRender;
  // The open task's W2 runs (for its report): loaded when it opens and when tasks change.
  if (s.openTaskId && (s.openTaskId !== prev.openTaskId || s.tasks !== prev.tasks)) {
    const id = s.openTaskId;
    api.taskRuns(id).then((runs) => { if (store.get().openTaskId === id) store.set({ taskRuns: { taskId: id, runs } }); }, () => undefined);
    api.taskCosts(id).then((cost) => { if (store.get().openTaskId === id) store.set({ taskCosts: { taskId: id, cost } }); }, () => undefined);
  }
  const shownProject = s.rightTab === "tasks" && s.taskScope === "project" ? paneProject(s) : undefined;
  if (shownProject?.type === "game" && !(shownProject.id in s.projectAssets)) void loadProjectAssets(shownProject.id);
  if ((shownProject?.type === "game" || shownProject?.type === "programming") && !(shownProject.id in s.devSettings)) void loadDevSettings(shownProject.id);
  if (shownProject && !(shownProject.id in s.overviews) && !overviewFailed.has(shownProject.id)) void loadOverview(shownProject.id);
  // FACTS: load the list for what the Facts tab shows (the open chat, else the project in the pane).
  if (s.rightTab === "facts") {
    const key = factsKey(s);
    if (key !== s.factsKey && key !== factsLoading) void loadFacts(key);
  }
  if (!editing && changed(s, prev, rightKeys)) {
    remount($("#right"), s.rightTab === "tasks" ? renderTasks(s) : s.rightTab === "facts" ? h`
      <div class="pane-head">${paneTabs(s)}
        <button class="icon-btn only-narrow" data-action="pane" data-pane="main" aria-label="Close">✕</button></div>
      ${renderFacts({ view: s.factsKey === factsKey(s) ? s.facts : undefined, projectName: s.projects.find((p) => p.id === s.facts?.projectId)?.name, query: s.factsQuery, editingId: s.editingFactId, hidden: s.factsHidden })}` : s.rightTab === "activity" ? h`
      <div class="pane-head">${paneTabs(s)}
        <button class="icon-btn only-narrow" data-action="pane" data-pane="main" aria-label="Close">✕</button></div>
      ${renderActivity(s.activity, s.activityFilter, s.weeklyCosts)}` : h`
      <div class="pane-head">${paneTabs(s)}
        <button class="icon-btn only-narrow" data-action="pane" data-pane="main" aria-label="Close">✕</button></div>
      ${renderAgents(s.agents)}`);
    showSelectedTab();
    // Task descriptions are markdown, rendered sanitised after mounting.
    for (const el of document.querySelectorAll<HTMLElement>("[data-md-task]")) {
      const t = s.tasks.find((x) => x.id === el.dataset.mdTask);
      if (t?.description) el.replaceChildren(renderMarkdown(t.description));
    }
    // PROJ-OVERVIEW: the About text and the edit form's preview are markdown, rendered sanitised after mounting.
    for (const el of document.querySelectorAll<HTMLElement>("[data-md-about]")) {
      const o = s.overviews[el.dataset.mdAbout ?? ""];
      if (o?.about) el.replaceChildren(renderMarkdown(o.about));
    }
    for (const el of document.querySelectorAll<HTMLElement>("[data-md-preview]")) el.replaceChildren(renderMarkdown(s.overviewPreview ?? ""));
  }

  if (changed(s, prev, ["messages", "activeChatId", "activeProjectId", "projects", "tasks", "pcActions", "reactions"])) {
    const box = $("#messages");
    const nearBottom = box.scrollHeight - box.scrollTop - box.clientHeight < 80;
    if (s.activeChatId !== prev.activeChatId) messageList?.clear();
    messageList ??= new KeyedList<MessageView>($("#msg-list"), renderMessage, fillMessage);
    messageList.update(messageViews(s));
    const empty = $("#empty-slot");
    if (s.messages.length === 0) mount(empty, renderEmpty(s));
    else empty.replaceChildren();
    if (nearBottom || s.activeChatId !== prev.activeChatId) box.scrollTop = box.scrollHeight;
  }

  if (changed(s, prev, ["voice", "voicePrefs", "recording", "speaking"])) {
    const mic = document.getElementById("voice-mic") as HTMLButtonElement | null;
    if (mic) {
      mic.hidden = !(s.voice?.enabled && s.voicePrefs.input && Recorder.supported());
      mic.setAttribute("aria-pressed", String(s.recording === "recording"));
      mic.setAttribute("aria-busy", String(s.recording === "transcribing"));
      mic.disabled = s.recording === "transcribing";
      mic.setAttribute("aria-label", s.recording === "recording" ? "Stop and write it down" : "Speak");
    }
    const status = document.getElementById("voice-status");
    if (status) status.textContent = s.recording === "recording" ? "Listening…" : s.recording === "transcribing" ? "Writing it down…" : "";
    const stop = document.getElementById("voice-stop");
    if (stop) stop.hidden = !s.speaking;
  }
  if (s.section !== prev.section && !firstRender) navHistory(s.section, prev.section);
  const settings = $("#settings");
  if (s.section === "settings" && s.section !== prev.section) settingsDirty = false;
  // NOTIFY: whether this browser gets push, read on entering Settings.
  if (s.section === "settings" && prev.section !== "settings" && s.webPush === undefined) {
    if (api instanceof MockApi) store.set({ webPush: "off" });
    else void webPush.state().then((w) => store.set({ webPush: w }), () => store.set({ webPush: "unsupported" }));
  }
  // PROV-UI: an admin's own providers (with where their keys are) load on entering Settings.
  if (s.section === "settings" && prev.section !== "settings" && s.isAdmin && !s.customProviders) void loadCustomProviders();
  const settingsRedrawn = s.section === "settings" && changed(s, prev, ["section", "providers", "roles", "admin", "theme", "isAdmin", "notifications", "windshift", "logoVersion", "voice", "voicePrefs", "micDevices", "cardStyle", "overseer", "explain"]);
  // VOICE-02: the microphone list, when the browser already lets us read their names.
  if (s.section === "settings" && prev.section !== "settings") void listMics(false).then((micDevices) => { if (micDevices.some((d) => !/^Microphone \d+$/.test(d.label))) store.set({ micDevices }); }, () => undefined);
  if (settingsRedrawn) remount(settings, renderSettings(s));
  // PROV-UI: the providers part draws on its own, so its list and form never redraw the rest of the page;
  // the list arriving late does not redraw an open form someone is typing in (closing it shows the list).
  const slot = document.getElementById("providers-slot");
  const listOnly = changed(s, prev, ["customProviders"]) && !changed(s, prev, ["providerForm", "providerFormError"]);
  // PC-MODELS: the machines change every second; only which of them have Ollama matters here.
  const withOllama = (x: AppState) => x.machines.filter((m) => m.online && m.ollama).map((m) => m.id).join();
  const offers = s.machines !== prev.machines && !s.providerForm && withOllama(s) !== withOllama(prev);
  if (slot && s.section === "settings" && (settingsRedrawn || offers || changed(s, prev, ["providerForm", "providerFormError"]) || (listOnly && !s.providerForm))) remount(slot, providersSection(s));
  // NOTIFY: the push row draws on its own (after the page, which may have just been drawn).
  const pushSlot = document.getElementById("webpush-slot");
  if (pushSlot && s.section === "settings" && (!pushSlot.firstElementChild || changed(s, prev, ["webPush"]))) remount(pushSlot, webPushRow(s));
  firstRender = false;
  restoreBusy(shell);
}

/** NAV-01: opening a page from the chat adds one history entry (moving between pages keeps it);
 *  going back to the chat any other way takes it off again, so back never stops on a dead step. */
function navHistory(section: AppState["section"], prev: AppState["section"]): void {
  if (section !== "chat" && !navEntry) {
    history.pushState({ kkPage: true }, "");
    navEntry = true;
  } else if (section === "chat" && prev !== "chat" && navEntry) {
    navEntry = false;
    skipPop = true;
    history.back();
  }
}

/** True when Settings may close: nothing unsaved, or the user says to drop it. */
function leaveSettingsOk(): boolean {
  if (settingsDirty && !confirm("Leave Settings without saving your changes?")) return false;
  settingsDirty = false;
  return true;
}

/** BUG-05: a chat's options menu near the bottom of the sidebar opens upward, and the list scrolls
 *  so the whole menu shows above the Assets/Studio/Settings footer. */
function placeMenu(menu: HTMLElement): void {
  const nav = menu.closest<HTMLElement>(".nav");
  const row = menu.parentElement;
  if (!nav || !row) return;
  const box = nav.getBoundingClientRect();
  const m = menu.getBoundingClientRect();
  if (m.bottom > box.bottom && row.getBoundingClientRect().top - box.top >= m.height) menu.classList.add("up");
  menu.scrollIntoView({ block: "nearest" });
}

function applyEvent(ev: ServerEvent): void {
  const s = store.get();
  if (ev.type === "task") {
    const exists = s.tasks.some((t) => t.id === ev.task.id);
    // Apps 1: a desktop notification when one of my tasks needs me, failed or is done.
    deskNotify.onTaskUpdate(s.tasks.find((t) => t.id === ev.task.id), ev.task, openTaskById);
    if (ev.task.id === s.tasksOverviewTaskId) traceChanged();
    store.set({ tasks: exists ? s.tasks.map((t) => (t.id === ev.task.id ? ev.task : t)) : [ev.task, ...s.tasks] });
    // Attach new tasks to the message that created them.
    if (!exists) {
      const last = [...s.messages].reverse().find((m) => m.author === "orchestrator");
      if (last) store.set({ messages: store.get().messages.map((m) => (m.id === last.id ? { ...m, taskIds: [ev.task.id] } : m)) });
    }
  } else if (ev.type === "changed") {
    if (ev.what === "trace" || ev.what === "actions") traceChanged();
    refetch(ev.what);
  } else if (ev.type === "notify" && ev.state === "waits for your approval") {
    // NOTIFY: an approval waiting in another chat (or while away): this device's notification.
    deskNotify.onApproval(ev.title, ev.url, (hash) => { location.hash = hash; });
  } else if (ev.type === "resync") {
    reload();
  } else if (ev.type === "machines") {
    store.set({ machines: ev.machines });
  } else if (ev.type === "context" && ev.usage.chatId === s.activeChatId) {
    store.set({ chatContext: ev.usage });
  } else if (ev.type === "message" && ev.message.chatId === s.activeChatId) {
    store.set({ messages: [...s.messages, ev.message] });
  } else if (ev.type === "message-delta" && ev.chatId === s.activeChatId) {
    store.set({
      messages: s.messages.map((m) =>
        m.id === ev.messageId ? { ...m, text: m.text + ev.text, streaming: !ev.done } : m),
    });
    if (ev.done) readAloud(store.get().messages.find((m) => m.id === ev.messageId)?.text ?? "");
  }
}

/** CMD-01: asks for a step's explanation once and fills every open body for it. */
const explainLoading = new Set<string>();
function loadExplain(id: string): void {
  const fill = () => document.querySelectorAll<HTMLElement>(`[data-explain-body="${CSS.escape(id)}"]`).forEach(fillExplain);
  fill();
  if (explanations.has(id) || explainLoading.has(id)) return;
  explainLoading.add(id);
  api.explainStep(id, lang()).then(
    (r) => explanations.set(id, { text: r.text }),
    (e) => explanations.set(id, { error: e instanceof Error ? e.message : String(e) }),
  ).finally(() => { explainLoading.delete(id); fill(); });
}

/** TASK-OVERVIEW: the trace of a task's running (else latest) run, for the panel's drill-down. */
let traceRun: { taskId: string; runId: string } | undefined;
async function loadTrace(taskId: string): Promise<void> {
  try {
    if (traceRun?.taskId !== taskId) {
      const runs = await api.taskRuns(taskId);
      const run = runs.find((r) => r.status === "running") ?? runs[0];
      if (!run) {
        if (store.get().tasksOverviewTaskId === taskId) store.set({ tasksOverviewTraceError: t("ovEmpty") });
        return;
      }
      traceRun = { taskId, runId: run.id };
    }
    const trace = await api.runTrace(traceRun.runId);
    if (store.get().tasksOverviewTaskId === taskId) store.set({ tasksOverviewTrace: trace, tasksOverviewTraceError: undefined });
  } catch (e) {
    if (store.get().tasksOverviewTaskId === taskId) store.set({ tasksOverviewTraceError: e instanceof Error ? e.message : String(e) });
  }
}

/** Live: a step, a model call or the task changed while its trace is open: read it again
 *  (at most every half second). */
let traceTimer: ReturnType<typeof setTimeout> | undefined;
function traceChanged(): void {
  const id = store.get().tasksOverviewTaskId;
  if (!id || traceTimer) return;
  traceTimer = setTimeout(() => { traceTimer = undefined; void loadTrace(id); }, 500);
}

/** Focuses an element once a coming render has drawn it (waits a few frames, focuses it once),
 *  unless the user has moved on to another field in the meantime. */
function focusSoon(selector: string): void {
  const from = document.activeElement;
  let frames = 0;
  const tick = () => {
    const now = document.activeElement;
    // The same field drawn again (same id) is not a move.
    const same = now === from || (!!now?.id && now.id === (from as HTMLElement | null)?.id);
    if (now && !same && now !== document.body && now.matches("input, textarea, select")) return;
    const el = document.querySelector<HTMLElement>(selector);
    if (el) el.focus();
    else if (++frames < 8) requestAnimationFrame(tick);
  };
  requestAnimationFrame(() => requestAnimationFrame(tick));
}

/** PROV-UI: the providers added in Settings (admins only; the list is empty for others). */
async function loadCustomProviders(): Promise<void> {
  if (!store.get().isAdmin) return;
  try {
    store.set({ customProviders: await api.listCustomProviders() });
  } catch (e) {
    showError(e);
  }
}

/** PROV-UI: after a provider changed: every list of models follows, without a reload. */
async function refreshProviders(): Promise<void> {
  const [providers] = await Promise.all([api.listProviders(), loadCustomProviders()]);
  store.set({ providers });
}

/** CTX-02: a model's new size fields, into the providers list without a reload. */
function applyContext(providerId: string, info: import("./api/types").ContextInfo | import("./api/types").PicturesInfo): void {
  const providers = store.get().providers.map((p) => p.id !== providerId ? p : { ...p, models: p.models.map((m) => m.id === info.id ? { ...m, ...info } : m) });
  store.set({ providers });
}

/** PROV-UI: the provider form's fields, as typed. */
function readProviderForm(f: HTMLFormElement): import("./api/types").ProviderDraft {
  const v = (n: string) => (f.elements.namedItem(n) as HTMLInputElement | null)?.value ?? "";
  const keySource = ((f.querySelector<HTMLInputElement>('input[name="keySource"]:checked')?.value) ?? "none") as "env" | "file" | "none";
  return {
    id: store.get().providerForm?.id,
    name: v("name"), kind: v("kind") === "anthropic" ? "anthropic" : "openai-compatible", baseUrl: v("baseUrl"),
    local: !!(f.elements.namedItem("local") as HTMLInputElement | null)?.checked, keySource,
    apiKeyEnv: v("apiKeyEnv") || store.get().providerForm?.apiKeyEnv || "", apiKeyFile: v("apiKeyFile") || store.get().providerForm?.apiKeyFile || "",
    maxTokens: v("maxTokens"), contextWindow: v("contextWindow"),
  };
}

/** MSG-ACT: the messages drawn again (an edit form opened or closed). */
function redrawMessages(): void {
  messageList?.clear();
  store.set({ messages: [...store.get().messages] });
}

/** MSG-ACT: the user's message answered again, with new text when given. What followed it leaves at
 *  once (the server sends the chat back as it is now); the new answer streams in as usual. */
function resendMessage(messageId: string, text?: string): void {
  const s = store.get();
  const chatId = s.activeChatId;
  if (!chatId) return;
  const before = s.messages;
  const i = before.findIndex((m) => m.id === messageId);
  if (i < 0) return;
  setEditingMessage(undefined);
  const kept = before.slice(0, i + 1).map((m) => (m.id === messageId && text !== undefined ? { ...m, text: editedText(m.text, text) } : m));
  messageList?.clear();
  store.set({ messages: kept });
  api.resend(chatId, messageId, text, s.pcMachineId).then(
    (list) => {
      if (store.get().activeChatId !== chatId) return;
      const writing = store.get().messages.filter((m) => m.streaming && !list.some((x) => x.id === m.id));
      store.set({ messages: [...list, ...writing] });
    },
    (e) => { messageList?.clear(); store.set({ messages: before }); showError(e); },
  );
}

/** The edited words with the files that were sent with the message. */
function editedText(old: string, text: string): string {
  const files = old.split("\n\n:::files\n")[1];
  return text.trim() + (files ? `\n\n:::files\n${files}` : "");
}

// CMD-01: explain settings change what step cards offer: draw the steps again (as card colours do).
function setExplain(p: import("./api/types").ExplainPrefs): void {
  setExplainOn(p.on);
  messageList?.clear();
  store.set({ explain: p, messages: [...store.get().messages] });
}

// Card colours (item 7): applied at once (steps re-render), saved for this user, rolled back on error.
function setCards(style: import("./core/cardtypes").CardStyle): void {
  const before = store.get().cardStyle;
  setStepCardStyle(style);
  messageList?.clear();
  store.set({ cardStyle: style, messages: [...store.get().messages] });
  api.setCardStyle(style).catch((e) => {
    setStepCardStyle(before);
    messageList?.clear();
    store.set({ cardStyle: before, messages: [...store.get().messages] });
    showError(e);
  });
}


// The Run form checks the folder on the chosen computer (exists? which folders?) when the
// computer or folder changes, when browsing, and once more before Start.
let checkGen = 0;
let folderTyping = 0;
async function folderCheck(taskId: string, machine: string, path: string) {
  const gen = ++checkGen;
  const clean = path.trim().replace(/\/+$/, "") || "/";
  store.set({ runCheck: { taskId, machine, path: clean, busy: true } });
  try {
    const result = await api.checkFolder(machine, clean);
    if (gen === checkGen) store.set({ runCheck: { taskId, machine, path: clean, busy: false, result } });
    return result;
  } catch (e) {
    if (gen === checkGen) store.set({ runCheck: { taskId, machine, path: clean, busy: false } });
    showError(e);
    return undefined;
  }
}

function runFields(id: string): { machine: string; folder: string } {
  const form = document.querySelector<HTMLFormElement>(`form.task-run[data-id="${CSS.escape(id)}"]`);
  const f = form ? new FormData(form) : undefined;
  return { machine: String(f?.get("machine") ?? ""), folder: String(f?.get("folder") ?? "") };
}

// W4 voice. Push-to-talk: a short click starts and a second click stops; holding the
// button records until it is let go. The text lands in the message box to edit, never
// sent by itself.
const recorder = new Recorder();
const reader = new Reader((text) => api.speak(text, store.get().voicePrefs.voice), (speaking) => store.set({ speaking }));
let pressAt = 0;
let startedByPress = false;
let starting: Promise<void> | undefined;
let releaseAt = 0;

async function startRecording(): Promise<void> {
  if (store.get().recording !== "idle") return;
  reader.stop(); // don't record our own voice
  store.set({ recording: "recording" });
  try {
    starting = recorder.start(store.get().voicePrefs.mic);
    await starting;
  } catch (e) {
    store.set({ recording: "idle" });
    showError(new Error(`The microphone is not available: ${e instanceof Error ? e.message : String(e)}`));
  }
}

async function stopRecording(): Promise<void> {
  if (store.get().recording !== "recording") return;
  store.set({ recording: "transcribing" });
  try {
    await starting?.catch(() => undefined);
    const audio = await recorder.stop();
    const text = audio.size ? (await api.transcribe(audio, store.get().voicePrefs.lang)).trim() : "";
    // VOICE-02: silence (a wrong or muted microphone) used to do nothing at all.
    if (!text) throw new Error("Nothing was heard. Check the microphone under Settings, Voice.");
    const box = document.getElementById("prompt") as HTMLTextAreaElement | null;
    if (box) {
      box.value = box.value.trim() ? `${box.value.trimEnd()} ${text}` : text;
      box.dispatchEvent(new Event("input", { bubbles: true })); // grow the box
      box.focus();
      if (store.get().voicePrefs.autoSend) box.form?.requestSubmit();
    }
  } catch (e) {
    showError(e);
  } finally {
    store.set({ recording: "idle" });
  }
}

function readAloud(text: string): void {
  const s = store.get();
  // No Dutch reading voice yet: Dutch stays text only (Settings says so).
  if (!s.voice?.enabled || !s.voicePrefs.readAloud || s.voicePrefs.lang === "nl" || !text.trim()) return;
  reader.read(text);
}

function setVoicePrefs(change: Partial<VoicePrefs>): void {
  const voicePrefs = { ...store.get().voicePrefs, ...change };
  saveVoicePrefs(voicePrefs);
  store.set({ voicePrefs });
  if (!voicePrefs.readAloud) reader.stop();
}

// PROJ-OVERVIEW: a project's overview loads when its Tasks pane shows it, and again on "projects" and "tasks" events.
// A failed load is not retried by every render, only by the next event. An event during a load
// loads once more afterwards, so a quick series of changes never leaves an old overview.
const overviewLoads = new Set<string>();
const overviewAgain = new Set<string>();
const overviewFailed = new Set<string>();
async function loadOverview(projectId: string): Promise<void> {
  if (overviewLoads.has(projectId)) {
    overviewAgain.add(projectId);
    return;
  }
  overviewLoads.add(projectId);
  try {
    const o = await api.getOverview(projectId);
    overviewFailed.delete(projectId);
    store.set({ overviews: { ...store.get().overviews, [projectId]: o } });
  } catch (e) {
    overviewFailed.add(projectId);
    showError(e);
  } finally {
    overviewLoads.delete(projectId);
    if (overviewAgain.delete(projectId)) void loadOverview(projectId);
  }
}

// KG-10: build/test/run settings of a game or programming project; reloaded on "projects" events (results arrive that way).
const devLoads = new Set<string>();
async function loadDevSettings(projectId: string): Promise<void> {
  if (devLoads.has(projectId)) return;
  devLoads.add(projectId);
  try {
    store.set({ devSettings: { ...store.get().devSettings, [projectId]: await api.getDevSettings(projectId) } });
  } catch (e) {
    showError(e);
  } finally {
    devLoads.delete(projectId);
  }
}

// Game projects: their attached assets load when the panel first shows, and again on
// "project-assets" events. One load at a time per project.
const assetLoads = new Set<string>();
async function loadProjectAssets(projectId: string): Promise<void> {
  if (assetLoads.has(projectId)) return;
  assetLoads.add(projectId);
  try {
    const list = await api.projectAssets(projectId);
    store.set({ projectAssets: { ...store.get().projectAssets, [projectId]: list } });
  } catch (e) {
    // Shown once; an empty list stops render() from asking again on every change.
    if (!(projectId in store.get().projectAssets)) store.set({ projectAssets: { ...store.get().projectAssets, [projectId]: [] } });
    showError(e);
  } finally {
    assetLoads.delete(projectId);
  }
}

// The asset picker: search the library as you type (250 ms after the last key); an
// answer for an older query is dropped.
let pickTimer: number | undefined;
let pickGen = 0;
function pickSearch(project: string, q: string): void {
  window.clearTimeout(pickTimer);
  const gen = ++pickGen;
  store.set({ assetPick: { project, q, items: q.trim() ? store.get().assetPick.items : [], busy: !!q.trim() } });
  if (!q.trim()) return;
  pickTimer = window.setTimeout(async () => {
    try {
      const r = await assetsApi!.list({ q: q.trim() }, 0, 8);
      if (gen !== pickGen) return;
      store.set({ assetPick: { project, q, busy: false, items: r.items.filter((a) => !a.meta).map((a) => ({
        id: a.id, name: a.name, category: a.category, pack: a.pack, preview: a.preview, pv: a.pv })) } });
    } catch (e) {
      if (gen === pickGen) store.set({ assetPick: { ...store.get().assetPick, busy: false } });
      showError(e);
    }
  }, 250);
}

// The Capabilities section loads when it opens, then every 30 s (model status) and on
// changes to computers or grants, until it is left.
let capsTimer: number | undefined;
// CHAT-03b: the user's knowledge collections, loaded with the Capabilities section.
function loadKnowledge(): void {
  api.knowledge().then((k) => store.set({ knowledge: k.collections }), showError);
}

function loadCapabilities(): void {
  api.getCapabilities().then((capabilities) => store.set({ capabilities }), showError);
  loadMcpOwn();
  loadKnowledge();
  api.gpuTimeline(store.get().gpuRange).then((gpuTimeline) => store.set({ gpuTimeline }), () => undefined);
}
function watchCapabilities(on: boolean): void {
  window.clearInterval(capsTimer);
  capsTimer = undefined;
  if (!on) return;
  loadCapabilities();
  capsTimer = window.setInterval(loadCapabilities, 30_000);
}

// Running steps show how long they run, updated every second without re-rendering.
function tickElapsed(): void {
  const now = Date.now();
  for (const el of document.querySelectorAll<HTMLElement>(".elapsed[data-since]")) {
    const text = elapsedText(el.dataset.since ?? "", now);
    if (text) el.textContent = text;
  }
}
window.setInterval(tickElapsed, 1000);

let refetchTimers = new Map<string, number>();
function refetch(what: string): void {
  if (refetchTimers.has(what)) return;
  refetchTimers.set(what, window.setTimeout(async () => {
    refetchTimers.delete(what);
    const s = store.get();
    try {
      if (what === "agents" || what === "tasks") void loadAgents();
      if (what === "tasks") store.set({ tasks: await api.listTasks() });
      else if (what === "projects") store.set({ projects: await api.listProjects(), tasks: await api.listTasks() });
      else if (what === "chats") {
        const chats = await api.listChats();
        store.set({ chats });
        // PC-SYNC: another device picked a different computer for the open chat.
        const id = store.get().activeChatId;
        const saved = id ? chats.find((c) => c.id === id)?.machineId : undefined;
        if (saved !== undefined && (saved || undefined) !== store.get().pcMachineId) store.set({ pcMachineId: chatPc(id) });
      }
      // MSG-ACT: a message was edited or answers were removed (another tab, or someone in a shared chat).
      else if (what === "messages" && s.activeChatId) {
        const chatId = s.activeChatId;
        const list = await api.listMessages(chatId);
        // An answer being written is not stored yet: keep it.
        const writing = store.get().messages.filter((m) => m.streaming && !list.some((x) => x.id === m.id));
        if (store.get().activeChatId === chatId) store.set({ messages: [...list, ...writing] });
      }
      else if (what === "reactions" && s.activeChatId) {
        const chatId = s.activeChatId;
        const reactions = await api.reactions(chatId);
        if (store.get().activeChatId === chatId && JSON.stringify(reactions) !== JSON.stringify(store.get().reactions)) store.set({ reactions });
      }
      else if (what === "machines") store.set({ machines: await api.listMachines() });
      else if (what === "lessons" && s.activeChatId) store.set({ lessons: await api.listLessons(s.activeChatId) });
      else if (what === "facts" && s.factsKey) await loadFacts(s.factsKey, true);
      else if (what === "access") {
        await loadAccess();
        // The project panels count and list this computer's grants too.
        overviewFailed.clear();
        for (const id of Object.keys(store.get().overviews)) void loadOverview(id);
      }
      if ((what === "access" || what === "machines" || what === "gpus" || what === "mcp") && store.get().section === "capabilities") loadCapabilities();
      if (what === "studio") store.set({ studioRuns: await api.studioMine() });
      if (what === "projects") {
        for (const id of Object.keys(store.get().devSettings)) void loadDevSettings(id);
        overviewFailed.clear();
        for (const id of Object.keys(store.get().overviews)) void loadOverview(id);
      }
      if (what === "tasks") {
        overviewFailed.clear();
        for (const id of Object.keys(store.get().overviews)) void loadOverview(id);
      }
      if (what === "project-assets") for (const id of Object.keys(store.get().projectAssets)) void loadProjectAssets(id);
      if ((what === "access" || what === "actions") && s.rightTab === "activity") {
        // Only a real change draws the tab again (as with the chat's steps below).
        const activity = await api.listActivity();
        if (JSON.stringify(activity) !== JSON.stringify(store.get().activity)) store.set({ activity });
      }
      else if (what === "actions" && s.activeChatId) {
        // Only a real change replaces the list: equal data as new objects would
        // re-render the chat and close a step the user just opened.
        const pcActions = await api.listActions(s.activeChatId);
        if (JSON.stringify(pcActions) !== JSON.stringify(store.get().pcActions)) store.set({ pcActions });
      }
      else if (what === "settings" && s.section === "settings") {
        store.set({ notifications: await api.getNotifications(), roles: await api.listRoles() });
        if (s.isAdmin) store.set({ admin: await api.getAdmin() });
      }
    } catch { /* the next event or a resync tries again */ }
  }, 250));
}

async function reload(): Promise<void> {
  const s = store.get();
  const [chats, tasks, messages] = await Promise.all([
    api.listChats(), api.listTasks(), s.activeChatId ? api.listMessages(s.activeChatId) : Promise.resolve([]),
  ]);
  store.set({ chats, tasks, messages });
}

/** A chat that is deleted or archived keeps no unsent text. */
function forgetDraft(id: string): void {
  try { localStorage.removeItem(`kk-draft:${id}`); } catch { /* storage off */ }
}

/** DRAFT-PER-CHAT: set by the composer; call it with the id of the chat about to open ("" for a new one). */
let swapDraft: ((key: string) => void) | undefined;

function wire(shell: HTMLElement): void {
  initResize($(".shell"));
  assetsApi = api instanceof MockApi ? new MockAssets() : new HttpAssets(api);
  const assets = assetsApi;
  setAssetThumbs((a) => assets.previewUrl(a, "t"));
  assetsView = new AssetsView($("#assets"), assetsApi, () => store.get().isAdmin);
  const settingsPage = $("#settings");
  settingsPage.addEventListener("input", (ev) => { if ((ev.target as Element).closest("form")) settingsDirty = true; });
  settingsPage.addEventListener("submit", () => { settingsDirty = false; });
  // Leaving Settings by the sidebar or a link: ask first when a form has unsaved edits.
  // IMG-VIEW: a picture in an answer opens large too.
  shell.addEventListener("click", (ev) => {
    const img = (ev.target as HTMLElement).closest<HTMLImageElement>(".msg .body figure.media img");
    if (img) openLightbox(img.src, img.alt || "picture");
  });
  shell.addEventListener("click", (ev) => {
    const t = (ev.target as HTMLElement).closest<HTMLElement>("[data-action], a[href]");
    if (!t || store.get().section !== "settings" || t.closest("#settings") || t.dataset.action === "pane" || t.dataset.action === "search") return;
    if (!leaveSettingsOk()) { ev.preventDefault(); ev.stopImmediatePropagation(); }
  }, true);
  window.addEventListener("popstate", () => {
    if (skipPop) { skipPop = false; return; }
    navEntry = false;
    const s = store.get();
    if (s.section === "chat") return;
    if (s.section === "settings" && !leaveSettingsOk()) { history.pushState({ kkPage: true }, ""); navEntry = true; return; }
    store.set({ section: "chat", pane: "main", chatMenuId: undefined, movingChatId: undefined });
  });
  // BUG-05: the Android app asks the page first when back is pressed (MainActivity.onBackPressed):
  // close a menu or panel, then go back to the chat, and only then may the app close.
  (window as { kompanionBack?: () => boolean }).kompanionBack = () => {
    const step = backStep(store.get());
    if (!step) return false;
    if (step.section === "chat" && store.get().section === "settings" && !leaveSettingsOk()) return true;
    store.set(step);
    return true;
  };
  store.subscribe(render);
  store.flush();
  api.onEvent(applyEvent);

  onAction(shell, {
    "desk-notify-test": async () => { const msg = document.getElementById("desk-notify-msg"); const r = await deskNotify.sendTest((left) => { if (msg) msg.textContent = `Switch to another app now: the test notification comes in ${left}...`; }); if (msg) msg.textContent = r.detail; },
    "code-copy": (el) => onCodeAction(el),
    "code-wrap": (el) => onCodeAction(el),
    "code-download": (el) => onCodeAction(el),
    // ARTIFACTS: a code block or a step's file in the side pane.
    "code-open": (el) => {
      const block = el.closest<HTMLElement>(".codeblock");
      const text = block?.querySelector("code")?.textContent ?? "";
      const lang = block?.dataset.lang ?? "text";
      openArtifact({ title: lang, lang, text }, el);
    },
    "artifact-step": (el) => {
      const a = stepArtifact(el.dataset.id ?? "");
      if (a) openArtifact(a, el);
    },
    "media-copy": (el) => void onMediaAction(el),
    "media-download": (el) => void onMediaAction(el),
    "open-chat": (el) => openChat(el.dataset.id),
    // The project thread: created on first use, then opened like any chat.
    "open-thread": async (el) => {
      const chatId = await api.openThread(el.dataset.project ?? "");
      if (!store.get().chats.some((c) => c.id === chatId)) store.set({ chats: await api.listChats() });
      await openChat(chatId);
    },
    devices: () => showDevices(store.get().devicesTab),
    "open-changes": (el) => openChanges(el.dataset.id ?? ""),
    ...changesActions,
    ...mcpActions,
    // LOOK-01: the phone's Work button: the work list, from any page.
    work: () => store.set({ section: "chat", pane: "left", chatMenuId: undefined }),
    assets: () => store.set({ section: "assets", pane: "main", chatMenuId: undefined }),
    capabilities: () => store.set({ section: "capabilities", pane: "main", chatMenuId: undefined }),
    // STU-01: the Studio section; the first type and its first size are picked.
    studio: async () => {
      store.set({ section: "studio", pane: "main", chatMenuId: undefined, studioForm: { ...store.get().studioForm, error: undefined } });
      const loaded = await Promise.all([api.studioTypes(), api.studioMine()]).catch((e: unknown) => {
        store.set({ studioForm: { ...store.get().studioForm, error: `Studio could not be loaded: ${e instanceof Error ? e.message : String(e)}` } });
        return undefined;
      });
      if (!loaded) return;
      const [types, runs] = loaded;
      const f = store.get().studioForm;
      const t = types.find((x) => x.name === f.type) ?? types[0];
      store.set({ studioTypes: types, studioRuns: runs, studioForm: { ...f, type: t?.name ?? "", size: t?.sizes.includes(f.size) ? f.size : (t?.sizes[0] ?? "square") } });
    },
    "studio-type": (el) => {
      const t = store.get().studioTypes?.find((x) => x.name === el.dataset.type);
      if (t) {
        studioSeconds = t.seconds ? String(t.seconds.default) : "";
        store.set({ studioForm: { ...store.get().studioForm, type: t.name, size: t.sizes[0] ?? "square", error: undefined } });
      }
    },
    "studio-face-clear": () => { studioFace = undefined; store.set({ studioForm: { ...store.get().studioForm } }); },
    // STU-02b: a finished Studio result becomes an asset of the chosen project.
    "studio-send": async (el) => {
      const run = el.dataset.run ?? "";
      const project = el.dataset.project ?? "";
      const name = store.get().projects.find((p) => p.id === project)?.name ?? project;
      try {
        await api.studioToAssets(run, project);
      } catch (e) {
        showError(e);
        return;
      }
      const sent = { ...store.get().studioSent };
      sent[run] = [...new Set([...(sent[run] ?? []), name])];
      store.set({ studioSent: sent });
    },
    // STU-D1: delete one, the picked ones, or every failed one; each waits 10 s for Undo.
    "studio-pick": (el) => {
      const run = el.dataset.run ?? "";
      const picked = store.get().studioPicked;
      store.set({ studioPicked: picked.includes(run) ? picked.filter((x) => x !== run) : [...picked, run] });
    },
    "studio-pick-clear": () => store.set({ studioPicked: [] }),
    "studio-delete": (el) => studioDeleteLater([el.dataset.run ?? ""]),
    "studio-delete-picked": () => studioDeleteLater(store.get().studioPicked),
    "studio-clear-failed": () => {
      const { studioRuns, studioHidden } = store.get();
      studioDeleteLater((studioRuns ?? []).filter((r) => r.state === "failed" && !studioHidden.includes(r.id)).map((r) => r.id));
    },
    // STU-C3: a helmet pair's toggle flips which run its card shows (no re-render).
    "studio-side": (el) => {
      const pair = el.dataset.pair ?? "";
      const side = el.dataset.side === "off" ? "off" : "on";
      studioSides[pair] = side;
      const card = el.closest<HTMLElement>(".studio-pair");
      if (card) card.dataset.side = side;
      el.parentElement?.querySelectorAll("button").forEach((b) => b.setAttribute("aria-pressed", String(b === el)));
    },
    "studio-size": (el) => store.set({ studioForm: { ...store.get().studioForm, size: el.dataset.size ?? "square" } }),
    // Load the 3D viewer module only when clicked and open the model URL.
    "studio-3d": (el) => {
      const src = el.dataset.src ?? "";
      const name = el.dataset.name ?? "model.glb";
      if (!src) return;
      void import("./viewers").then(({ openModelUrl }) => openModelUrl(src, name, () => el.focus()));
    },
    // A finished image, large, in a dialog that closes on Escape or a click.
    "studio-open": (el) => {
      const d = document.createElement("dialog");
      d.className = "studio-lightbox";
      const img = document.createElement("img");
      img.src = el.dataset.src ?? "";
      img.alt = el.querySelector("img")?.alt ?? "";
      d.append(img);
      d.addEventListener("click", () => d.close());
      d.addEventListener("close", () => d.remove());
      document.body.append(d);
      d.showModal();
    },
    // A skill, read-only, in a sheet that closes on an outside click, × or Escape (lesson 15).
    "open-skill": (el) => {
      const ref = { id: el.dataset.id ?? "", layer: el.dataset.layer ?? "kompanion", file: el.dataset.file ?? "" };
      openSkillSheet(api, ref, el, showError, () => api.getCapabilities().then((capabilities) => store.set({ capabilities }), showError)).catch(showError);
    },
    "new-chat": (el) => {
      swapDraft?.("");
      store.set({
        activeChatId: undefined, messages: [], pane: "main", chatMenuId: undefined, section: "chat",
        activeProjectId: el.dataset.project ?? undefined, pcMachineId: loadPcChoice(undefined),
      });
    },
    project: (el) => {
      const id = el.dataset.id ?? "";
      const s = store.get();
      const expanded = new Set(s.expandedProjects);
      // First click selects and opens; clicking the selected project closes it.
      if (s.activeProjectId === id && expanded.has(id)) expanded.delete(id);
      else expanded.add(id);
      store.set({
        expandedProjects: expanded,
        activeProjectId: id,
        taskScope: "project",
        paneProjectId: id,
        rightTab: "tasks",
        openTaskId: undefined,
        editingTaskId: undefined,
        // A phone shows the Tasks pane on the Overview; a wider screen keeps its panes.
        ...(window.matchMedia("(max-width: 760px)").matches ? { pane: "right" as const } : {}),
      });
      whenShown(() => {
        const g = document.querySelector<HTMLElement>("#right .task-groups");
        if (!g) return false;
        g.scrollTop = 0;
        return true;
      });
    },
    "gpu-toggle": (el) => {
      const open = new Set(store.get().gpuOpen);
      const k = el.dataset.gpu ?? "";
      if (open.has(k)) open.delete(k); else open.add(k);
      store.set({ gpuOpen: open });
    },
    "gpu-pin": (el) => {
      const pin = el.dataset.pin ?? "";
      const now = store.get().gpuPins;
      const gpuPins = now.includes(pin) ? now.filter((p) => p !== pin) : [...now, pin];
      store.set({ gpuPins });
      api.setGpuPins(gpuPins).catch(showError);
    },
    "pair-done": () => store.set({ pairing: undefined }),
    // Image output: a lightbox that closes on an outside click, × or Escape (lesson 15).
    lightbox: (el) => {
      const box = document.createElement("div");
      box.className = "lightbox";
      box.setAttribute("role", "dialog");
      box.setAttribute("aria-modal", "true");
      const img = document.createElement("img");
      img.src = el.dataset.src ?? "";
      img.alt = "";
      const close = document.createElement("button");
      close.className = "icon-btn";
      close.setAttribute("aria-label", "Close");
      close.textContent = "×";
      box.append(img, close);
      document.body.append(box);
      const m = modal(box, () => { box.remove(); document.removeEventListener("keydown", esc); });
      const esc = (ev: KeyboardEvent) => { if (ev.key === "Escape") m.requestClose(); };
      document.addEventListener("keydown", esc);
      close.addEventListener("click", () => m.requestClose());
      m.open(el);
    },
    // Steps open and close through this action (not the native toggle), so the
    // choice is recorded before any re-render can replace the element.
    // Step groups remember the user's choice, recorded before any re-render (as steps do).
    "group-toggle": (el) => {
      const id = el.dataset.id ?? "";
      const d = el.closest("details");
      const open = !(d ? d.open : groupChoice.get(id));
      groupChoice.set(id, open);
      if (d) d.open = open;
    },
    // CMD-01: "Explain command" is written on the first open (then kept); a retry asks again.
    // COMPACT-UI: the Explain link in a step's header: shows (or hides) the explanation under it and
    // opens the card; the click is the opt-in, the first one writes it, later ones read it back.
    "explain-toggle": (el) => {
      const id = el.dataset.id ?? "";
      const open = !openExplains.has(id);
      if (open) openExplains.add(id); else openExplains.delete(id);
      el.setAttribute("aria-expanded", open ? "true" : "false");
      const card = el.closest<HTMLDetailsElement>("details.step-card");
      if (card && open) { card.open = true; openSteps.add(id); }
      card?.querySelector<HTMLElement>("[data-explain-body]")?.toggleAttribute("hidden", !open);
      if (open) loadExplain(id);
    },
    "explain-retry": (el) => {
      explanations.delete(el.dataset.id ?? "");
      loadExplain(el.dataset.id ?? "");
    },
    // MSG-ACT: Copy the message's words; Edit and resend; Regenerate the newest answer.
    "msg-copy": (el) => {
      const m = store.get().messages.find((x) => x.id === el.dataset.id);
      if (!m) return;
      void navigator.clipboard.writeText(messageText(m)).then(() => {
        el.classList.add("done");
        el.setAttribute("title", t("msgCopied"));
        setTimeout(() => { el.classList.remove("done"); el.setAttribute("title", t("msgCopy")); }, 1500);
      }, showError);
    },
    "msg-edit": (el) => {
      const m = store.get().messages.find((x) => x.id === el.dataset.id);
      if (!m) return;
      setEditingMessage({ id: m.id, draft: messageText(m) });
      redrawMessages();
      requestAnimationFrame(() => {
        const box = document.querySelector<HTMLTextAreaElement>(`#msg-edit-${CSS.escape(m.id)}`);
        if (!box) return;
        box.style.height = `${Math.min(box.scrollHeight + 2, 320)}px`;
        box.focus();
        box.setSelectionRange(box.value.length, box.value.length);
      });
    },
    "msg-edit-cancel": (el) => {
      setEditingMessage(undefined);
      redrawMessages();
      requestAnimationFrame(() => document.querySelector<HTMLElement>(`#msg-${CSS.escape(el.dataset.id ?? "")} [data-action="msg-edit"]`)?.focus());
    },
    "msg-regen": (el) => {
      const list = store.get().messages;
      const i = list.findIndex((x) => x.id === el.dataset.id);
      const asked = list.slice(0, i).reverse().find((x) => x.author === "user");
      if (asked) resendMessage(asked.id);
    },
    // MSG-REACT: give a reaction, or take yours back. The list changes at once; the server's answer then replaces it.
    "msg-react": (el) => {
      const chatId = store.get().activeChatId, id = el.dataset.id ?? "", emoji = el.dataset.emoji ?? "";
      if (!chatId || !id || !emoji) return;
      const before = store.get().reactions;
      store.set({ reactions: withList(before, id, toggleLocal(before[id] ?? [], emoji)) });
      return api.react(chatId, id, emoji).then((reactions) => { if (store.get().activeChatId === chatId) store.set({ reactions }); }, (e) => { store.set({ reactions: before }); showError(e); });
    },
    // MSG-MENU: the smiley opens the picker, "…" the menu with the quick reactions and the other actions.
    "msg-react-pick": (el) => {
      const id = el.dataset.id ?? "";
      openMenu(shell, el, { label: t("msgReact"), emoji: { messageId: id, list: PICKER, mine: myReactions(id) } });
    },
    "msg-more": (el) => {
      const s = store.get();
      const m = s.messages.find((x) => x.id === el.dataset.id);
      if (!m) return;
      const readOnly = !!document.getElementById("msg-list")?.classList.contains("read-only");
      const last = s.messages.at(-1)?.id === m.id && m.author !== "user";
      const data = { id: m.id };
      const items: MenuItem[] = [
        { label: t("msgCopy"), icon: "copy", action: "msg-copy-plain", data },
        { label: t("msgCopyMd"), icon: "braces", action: "msg-copy-md", data },
        { label: t("msgQuote"), icon: "reply", action: "msg-quote", data },
        { label: t("msgLink"), icon: "link", action: "msg-link", data },
        ...(m.author === "user" && !readOnly ? [{ label: t("msgEdit"), icon: "edit", action: "msg-edit", data }] : []),
        ...(last && !readOnly ? [{ label: t("msgRegen"), icon: "redo", action: "msg-regen", data }] : []),
      ];
      openMenu(shell, el, { label: t("msgMore"), emoji: { messageId: m.id, list: QUICK, mine: myReactions(m.id) }, items });
    },
    "msg-copy-plain": (el) => {
      const m = store.get().messages.find((x) => x.id === el.dataset.id);
      if (!m) return;
      const shown = document.querySelector<HTMLElement>(`#msg-${CSS.escape(m.id)} .body`)?.innerText.trim();
      copyNote(shown || messageText(m));
    },
    "msg-copy-md": (el) => {
      const m = store.get().messages.find((x) => x.id === el.dataset.id);
      if (m) copyNote(messageText(m));
    },
    "msg-link": (el) => {
      const chatId = store.get().activeChatId;
      if (chatId) copyNote(`${location.origin}${location.pathname}#chat=${chatId}&msg=${el.dataset.id ?? ""}`);
    },
    "msg-quote": (el) => {
      const m = store.get().messages.find((x) => x.id === el.dataset.id);
      const box = document.getElementById("prompt") as HTMLTextAreaElement | null;
      if (!m || !box) return;
      const words = messageText(m);
      const quoted = (words.length > 1500 ? `${words.slice(0, 1500)}…` : words).split("\n").map((l) => `> ${l}`).join("\n");
      box.value = `${quoted}\n\n${box.value}`;
      box.dispatchEvent(new Event("input", { bubbles: true }));
      box.focus();
      box.setSelectionRange(box.value.length, box.value.length);
    },
    // MSG-MENU: a picture's menu (react to its message, open it large, copy it, save it).
    "pic-menu": (el) => {
      const mid = el.closest<HTMLElement>(".msg")?.id.replace(/^msg-/, "") ?? "";
      const src = el.dataset.src ?? "", name = el.dataset.name ?? "picture";
      openMenu(shell, el, {
        label: t("picMore"),
        emoji: mid ? { messageId: mid, list: QUICK, mine: myReactions(mid) } : undefined,
        items: [
          { label: t("picOpen"), icon: "expand", action: "img-open", data: { src, name } },
          { label: t("picCopy"), icon: "copy", action: "media-copy", data: { src } },
          { label: t("picSave"), icon: "download", action: "media-download", data: { src, name } },
        ],
      });
    },
    // TASK-OVERVIEW: open or close the panel; a running task's live trace; back to the list.
    "tasks-overview-toggle": () => {
      const open = !store.get().tasksOverviewOpen;
      store.set({ tasksOverviewOpen: open, tasksOverviewTaskId: undefined, tasksOverviewTrace: undefined, tasksOverviewTraceError: undefined });
      if (!open) requestAnimationFrame(() => document.getElementById("ov-chip")?.focus());
    },
    "tasks-overview-open": (el) => {
      const id = el.dataset.id ?? "";
      store.set({ tasksOverviewTaskId: id, tasksOverviewTrace: undefined, tasksOverviewTraceError: undefined });
      void loadTrace(id);
      requestAnimationFrame(() => document.getElementById("ov-back")?.focus());
    },
    // COMPACT-UI: a filter chip picks the list; a task that is not running here opens in the Tasks pane.
    "tasks-overview-filter": (el) => {
      store.set({ tasksOverviewFilter: el.dataset.filter as AppStateFilter, tasksOverviewTaskId: undefined, tasksOverviewTrace: undefined });
      requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-action="tasks-overview-filter"][data-filter="${el.dataset.filter}"]`)?.focus());
    },
    "tasks-overview-task": (el) => {
      store.set({ tasksOverviewOpen: false });
      return showTask(el.dataset.id);
    },
    "tasks-overview-back": () => {
      const id = store.get().tasksOverviewTaskId;
      store.set({ tasksOverviewTaskId: undefined, tasksOverviewTrace: undefined, tasksOverviewTraceError: undefined });
      requestAnimationFrame(() => document.getElementById(`ov-row-${id}`)?.focus());
    },
    // NOTIFY: push in this browser, on or off (the demo has no service worker: it only flips).
    "web-push-toggle": async () => {
      const on = store.get().webPush === "on";
      try {
        const next = api instanceof MockApi ? (on ? "off" : "on") : on ? await webPush.turnOff(api) : await webPush.turnOn(api);
        store.set({ webPush: next });
      } catch (e) {
        showError(e);
      }
    },
    // PROV-UI: add, change and remove model providers (admins), in Settings.
    "add-provider": () => {
      const preset = PRESETS[0].draft;
      store.set({ providerForm: { ...preset }, providerFormError: undefined });
      if (!store.get().customProviders) void loadCustomProviders();
      focusSoon("#prov-preset");
    },
    "provider-edit": (el) => {
      const p = store.get().customProviders?.providers.find((x) => x.id === el.dataset.id);
      if (!p) return;
      store.set({ providerForm: draftOf(p), providerFormError: undefined });
      focusSoon("#prov-name");
    },
    "provider-cancel": () => {
      const id = store.get().providerForm?.id;
      store.set({ providerForm: undefined, providerFormError: undefined });
      focusSoon(id ? `[data-action="provider-edit"][data-id="${CSS.escape(id)}"]` : '[data-action="add-provider"]');
    },
    // CTX-02: ask a model's server for its context size now.
    "ctx-detect": (el) => {
      const [providerId, modelId] = [el.dataset.provider ?? "", el.dataset.model ?? ""];
      return api.detectContextSize(providerId, modelId).then((r) => {
        applyContext(providerId, r);
        if (!r.found) showError(t("mctxNoneFound", { model: modelId }));
      }, showError);
    },
    // VISION-01: show a model two test pictures now.
    "vis-test": (el) => {
      const [providerId, modelId] = [el.dataset.provider ?? "", el.dataset.model ?? ""];
      el.setAttribute("aria-busy", "true");
      return api.testPictures(providerId, modelId).then((r) => {
        applyContext(providerId, r);
        if (!r.found) showError(t("visNone", { model: modelId }));
      }, showError).finally(() => el.removeAttribute("aria-busy"));
    },
    // PC-MODELS: use the models of Ollama on this paired computer.
    "pc-models": (el) => {
      const name = store.get().machines.find((m) => m.id === el.dataset.id)?.name ?? "";
      return api.addComputerModels(el.dataset.id ?? "").then(async () => { await refreshProviders(); toastOk(t("provPcAdded", { name })); }, showError);
    },
    "provider-remove": (el) => {
      const id = el.dataset.id ?? "";
      const name = store.get().providers.find((p) => p.id === id)?.name ?? id;
      if (!confirm(t("provRemoveAsk", { name }))) return;
      return api.deleteProvider(id).then(refreshProviders, showError);
    },
    // PROV-UI: the sidebar's New project form.
    "export-chat": () => exportChat(),
    "title-edit": () => store.set({ editingTitle: true }),
    // ZOOM-01: Settings > Appearance, Text size.
    "zoom-in": () => zoomBy(1),
    "zoom-out": () => zoomBy(-1),
    "zoom-reset": () => setZoom(1),
    // NAV-FOLD: a sidebar section folds and unfolds; the choice is kept on this device.
    "nav-fold": (el) => {
      const id = el.dataset.section ?? "";
      const folded = new Set(store.get().navCollapsed);
      if (folded.has(id)) folded.delete(id); else folded.add(id);
      try { localStorage.setItem("kk-nav-collapsed", JSON.stringify([...folded])); } catch { /* private window: this tab only */ }
      store.set({ navCollapsed: folded });
    },
    "new-project": () => {
      // A form in a folded Projects section would open unseen: unfold it first.
      const folded = new Set(store.get().navCollapsed);
      const wasFolded = folded.delete("projects");
      if (wasFolded) try { localStorage.setItem("kk-nav-collapsed", JSON.stringify([...folded])); } catch { /* this tab only */ }
      store.set({ newProjectOpen: wasFolded || !store.get().newProjectOpen, newProjectError: undefined, ...(wasFolded ? { navCollapsed: folded } : {}) });
      focusSoon("#new-project-name");
    },
    "new-project-cancel": () => {
      store.set({ newProjectOpen: false, newProjectError: undefined });
      focusSoon('[data-action="new-project"]');
    },
    // TASK-OVERVIEW: a call card or its prompt/answer, opened or closed; kept while the trace redraws.
    "trace-toggle": (el) => {
      const key = el.dataset.key ?? "";
      const d = el.closest("details");
      const open = !(d ? d.open : openTrace.has(key));
      if (open) openTrace.add(key); else openTrace.delete(key);
      if (d) d.open = open;
    },
    "step-toggle": (el) => {
      const id = el.dataset.id ?? "";
      const d = el.closest("details");
      const open = !(d ? d.open : openSteps.has(id));
      if (open) openSteps.add(id); else openSteps.delete(id);
      if (d) d.open = open;
    },
    "lesson-accept": (el) => {
      const id = el.dataset.id ?? "";
      const layer = (document.getElementById(`lesson-layer-${id}`) as HTMLSelectElement | null)?.value as "general" | "private" | undefined;
      const text = (document.getElementById(`lesson-${id}`) as HTMLTextAreaElement | null)?.value.trim();
      const before = store.get().lessons;
      store.set({ lessons: before.map((l) => (l.id === id ? { ...l, state: "accepted" as const, text: text || l.text, layer: layer ?? l.layer } : l)) });
      return api.decideLesson(id, "accept", text, layer).catch((e) => { store.set({ lessons: before }); showError(e); });
    },
    "lesson-dismiss": (el) => {
      const id = el.dataset.id ?? "";
      const before = store.get().lessons;
      store.set({ lessons: before.map((l) => (l.id === id ? { ...l, state: "dismissed" as const } : l)) });
      return api.decideLesson(id, "dismiss").catch((e) => { store.set({ lessons: before }); showError(e); });
    },
    "pc-decide": (el) => {
      const id = el.dataset.id ?? "";
      const decision = el.dataset.decision as "approve" | "always" | "deny";
      const before = store.get().pcActions;
      store.set({ pcActions: before.map((a) => (a.id === id ? { ...a, state: decision === "deny" ? "denied" : decision === "always" ? "always" : "approved" } : a)) });
      return api.decideAction(id, decision).catch((e) => { store.set({ pcActions: before }); showError(e); });
    },
    "save-text": (el) => saveText(el.dataset.text ?? "", `${(el.dataset.name ?? "output").replace(/[^\w.-]+/g, "_").slice(0, 50)}.${el.dataset.kind === "json" ? "json" : el.dataset.kind === "diff" ? "diff" : "txt"}`),
    "copy-text": (el) => navigator.clipboard.writeText(el.dataset.text ?? "").then(
      () => { el.textContent = "Copied"; setTimeout(() => { el.textContent = "Copy"; }, 1500); }, showError),
    unpair: (el) => {
      const m = store.get().machines.find((x) => x.id === el.dataset.id);
      if (!m || !confirm(`Unpair ${m.name}? Its runner stops being accepted.`)) return;
      return api.unpairMachine(m.id).then(() => api.listMachines()).then((machines) => store.set({ machines }), showError);
    },
    // RUNNER-SYNC: queue a runner self-update; the card shows "Updating…" until the runner reports the new version.
    "update-runner": (el) => {
      const id = el.dataset.id ?? "";
      markUpdating(id);
      store.set({ machines: [...store.get().machines] });
      return api.updateRunner(id).catch((e) => { unmarkUpdating(id); store.set({ machines: [...store.get().machines] }); showError(e); });
    },
    // HOST-01: pair the server's own computer under its machine name, so its runner merges into the server card.
    "pair-host": (el) => {
      const name = store.get().machineName ?? "";
      void busyWhile(el.closest("form") as HTMLFormElement, api.pairCode(name).then((r) => store.set({ pairing: { ...r, name } }), showError));
    },
    "new-task": () => store.set({ editingTaskId: "new" }),
    "edit-task": (el) => store.set({ editingTaskId: el.dataset.id }),
    "cancel-task-edit": () => store.set({ editingTaskId: undefined }),
    "dep-add": (el) => setDep(el.closest(".dep-picker") as HTMLElement, el.dataset.id ?? "", true),
    "dep-remove": (el) => setDep(el.closest(".dep-picker") as HTMLElement, el.dataset.id ?? "", false),
    "close-task-done": (el) => saveTask(el.dataset.id ?? "", { state: "done" }),
    "delete-task": (el) => {
      const t = store.get().tasks.find((x) => x.id === el.dataset.id);
      if (!t || !confirm(`Delete "${t.title}"?${t.source?.startsWith("windshift:") ? " It is closed in Windshift too." : ""}`)) return;
      const before = store.get().tasks;
      // KG-01: like the server, its subtasks move up to its parent and it leaves every dependency list.
      store.set({ tasks: before.filter((x) => x.id !== t.id).map((x) => ({ ...x,
        parentId: x.parentId === t.id ? t.parentId ?? null : x.parentId,
        dependsOn: x.dependsOn?.filter((d) => d !== t.id) })), openTaskId: undefined });
      return api.deleteTask(t.id).catch((e) => { store.set({ tasks: before }); showError(e); });
    },
    "move-task": (el) => moveTask(el.dataset.id ?? "", Number(el.dataset.dir)),
    "make-internal": (el) => {
      if (!confirm("Stop syncing this project with Windshift? Everything stays here as an internal project.")) return;
      const id = el.dataset.id ?? "";
      return api.makeProjectInternal(id).then(() => store.set({
        projects: store.get().projects.map((p) => (p.id === id ? { ...p, kind: "internal" } : p)),
      }), showError);
    },
    "chat-move-open": (el) => store.set({ movingChatId: el.dataset.id }),
    "chat-move": (el) => {
      store.set({ movingChatId: undefined });
      changeChat(el.dataset.id ?? "", { projectId: el.dataset.project ?? "" });
    },
    "effort-menu": () => store.set({ effortMenuOpen: !store.get().effortMenuOpen, effortModelsOpen: false }),
    // EFF-02: the model on top of the effort menu opens the model list; a pick sets that role's model.
    "effort-models": () => {
      store.set({ effortModelsOpen: !store.get().effortModelsOpen });
      requestAnimationFrame(() => {
        const q = (sel: string) => document.querySelector<HTMLElement>(sel);
        (store.get().effortModelsOpen ? q('.effort-models [aria-checked="true"]') ?? q(".effort-models button") : q(".effort-model"))?.focus();
      });
    },
    "effort-model": (el) => {
      const { role, provider, model } = el.dataset;
      const current = store.get().roles.find((r) => r.role === role);
      if (!role || !provider || !model) return;
      const roles = store.get().roles.map((r) => (r.role === role ? { ...r, providerId: provider, modelId: model } : r));
      // Shown at once; the server's list replaces it (or the old one comes back on an error).
      store.set({ roles, effortModelsOpen: false });
      requestAnimationFrame(() => document.querySelector<HTMLElement>(".effort-model")?.focus());
      api.setRole({ role: role as Role, providerId: provider, modelId: model, effort: current?.effort ?? "auto" })
        .then(() => api.listRoles(), (e) => { showError(e); return api.listRoles(); })
        .then((r) => store.set({ roles: r }), () => undefined);
    },
    // CHAT-01: the Tools menu: turn an MCP server on or off for this chat (or for the chat about to be made).
    "tools-menu": () => store.set({ toolsMenuOpen: !store.get().toolsMenuOpen }),
    // FACTS: the Facts tab, from the chat header, and its rows.
    "open-facts": () => {
      store.set({ rightTab: "facts", pane: "right", openTaskId: undefined });
      $(".shell").dispatchEvent(new CustomEvent("kk-expand", { detail: "right" }));
    },
    // FACT-CARD: a card opens and closes (its first line, or the whole value formatted); what was opened is kept across re-draws.
    "fact-toggle": (el) => {
      const id = el.dataset.id ?? "";
      const d = el.closest("li.fact-card")?.querySelector("details");
      const open = !(d ? d.open : openFacts.has(id));
      if (open) openFacts.add(id); else openFacts.delete(id);
      if (d) d.open = open;
      el.closest("li.fact-card")?.classList.toggle("is-open", open);
    },
    // ACTIVITY-CARD: a step opens and closes like a fact; what was opened is kept across re-draws.
    "act-toggle": (el) => {
      const id = el.dataset.id ?? "";
      const card = el.closest<HTMLElement>(".act-step");
      const d = card?.querySelector("details");
      const open = !(d ? d.open : openActs.has(id));
      if (open) openActs.add(id); else openActs.delete(id);
      if (d) d.open = open;
      card?.classList.toggle("is-open", open);
    },
    "fact-copy": (el) => {
      const f = [...(store.get().facts?.project ?? []), ...(store.get().facts?.chat ?? [])].find((x) => x.id === el.dataset.id);
      if (f) copyNote(f.value);
    },
    "fact-edit": (el) => store.set({ editingFactId: el.dataset.id }),
    "fact-cancel": () => store.set({ editingFactId: undefined }),
    "fact-delete": (el) => factDeleteLater(el.dataset.id ?? ""),
    "context-toggle": () => store.set({ contextOpen: !store.get().contextOpen }),
    "context-compact": () => {
      const id = store.get().activeChatId;
      if (!id || store.get().compacting) return;
      store.set({ compacting: true });
      api.compactChat(id)
        .then((c) => { if (store.get().activeChatId === id) store.set({ chatContext: c }); })
        .catch(showError)
        .finally(() => store.set({ compacting: false }));
    },
    "mcp-toggle": (el) => {
      const name = el.dataset.name ?? "";
      const s = store.get();
      const chat = s.chats.find((c) => c.id === s.activeChatId);
      const now = (chat ? chat.mcp : s.draftMcp) ?? [];
      const next = now.includes(name) ? now.filter((n) => n !== name) : [...now, name];
      if (!chat) {
        store.set({ draftMcp: next });
        return;
      }
      store.set({ chats: s.chats.map((c) => (c.id === chat.id ? { ...c, mcp: next } : c)) });
      return api.updateChat(chat.id, { mcp: next }).catch(showError);
    },
    // OVR-01: the Overseer answers this chat (or the chat about to be made).
    "overseer-toggle": () => {
      const s = store.get();
      const chat = s.chats.find((c) => c.id === s.activeChatId);
      if (!chat) {
        store.set({ draftOverseer: !s.draftOverseer });
        return;
      }
      const overseer = !chat.overseer;
      store.set({ chats: s.chats.map((c) => (c.id === chat.id ? { ...c, overseer } : c)) });
      return api.updateChat(chat.id, { overseer }).catch(showError);
    },
    // AUTO-01: automatic mode for this chat (or the chat about to be made).
    "autorun-toggle": () => {
      const s = store.get();
      const chat = s.chats.find((c) => c.id === s.activeChatId);
      if (!chat) {
        store.set({ draftAutoRun: !s.draftAutoRun });
        return;
      }
      const autoRun = !chat.autoRun;
      store.set({ chats: s.chats.map((c) => (c.id === chat.id ? { ...c, autoRun } : c)) });
      return api.updateChat(chat.id, { autoRun }).catch(showError);
    },
    "overseer-create": async (el) => {
      try {
        await api.overseerTasks(JSON.parse(el.dataset.json ?? "{}"));
      } catch (e) {
        showError(e);
        return;
      }
      markOverseerDone(el.dataset.key ?? "");
      el.replaceWith(overseerDoneChip("Created"));
      const [projects, tasks] = await Promise.all([api.listProjects(), api.listTasks()]);
      store.set({ projects, tasks });
    },
    "overseer-interject": async (el) => {
      try {
        await api.interject(el.dataset.task ?? "", el.dataset.text ?? "");
      } catch (e) {
        showError(e);
        return;
      }
      markOverseerDone(el.dataset.key ?? "");
      el.replaceWith(overseerDoneChip("Added to the task"));
    },
    "effort-set": (el) => {
      const effort = el.dataset.effort as Effort;
      const chatId = store.get().activeChatId;
      store.set({ effortMenuOpen: false });
      if (chatId) void changeChat(chatId, { effort });
      else store.set({ draftEffort: effort });
    },
    "chat-menu": (el) => store.set({ chatMenuId: store.get().chatMenuId === el.dataset.id ? undefined : el.dataset.id }),
    "chat-pin": (el) => {
      const c = store.get().chats.find((x) => x.id === el.dataset.id);
      if (c) changeChat(c.id, { pinned: !c.pinned });
    },
    "chat-rename": (el) => store.set({ renamingChatId: el.dataset.id, chatMenuId: undefined }),
    "chat-archive": (el) => changeChat(el.dataset.id ?? "", { archived: true }),
    "chat-delete": (el) => {
      const c = store.get().chats.find((x) => x.id === el.dataset.id);
      if (c && confirm(`Delete "${c.title}" and its messages? This can't be undone.`)) removeChat(c.id);
      else store.set({ chatMenuId: undefined });
    },
    "overview-edit": (el) => {
      store.set({ overviewEditing: el.dataset.id, overviewPreview: undefined });
      if (el.dataset.focus) {
        whenShown(() => {
          const f = document.querySelector<HTMLElement>(`form.overview-edit [name="${el.dataset.focus}"]`);
          f?.focus();
          return !!f;
        });
      }
    },
    "overview-cancel": () => store.set({ overviewEditing: undefined, overviewPreview: undefined }),
    "overview-more": (el) => {
      const id = el.dataset.id ?? "";
      const m = new Set(store.get().overviewMore);
      if (m.has(id)) m.delete(id);
      else m.add(id);
      store.set({ overviewMore: m });
    },
    "overview-activity-more": (el) => {
      const id = el.dataset.id ?? "";
      const m = new Set(store.get().overviewActivityAll);
      if (m.has(id)) m.delete(id);
      else m.add(id);
      store.set({ overviewActivityAll: m });
    },
    "overview-sec": (el) => {
      const section = el.closest<HTMLElement>("section.overview") ?? null;
      const id = section?.dataset.id ?? "";
      const sec = el.dataset.sec ?? "";
      const key = `${id}:${sec}`;
      const open = el.getAttribute("aria-expanded") === "true";
      store.set({ overviewOpen: { ...store.get().overviewOpen, [key]: !open } });
    },
    "overview-preview": (el) => {
      const ta = el.closest("form")?.querySelector<HTMLTextAreaElement>('[name="about"]');
      store.set({ overviewPreview: store.get().overviewPreview === undefined ? (ta?.value ?? "") : undefined });
    },
    "copy-folder": (el) => {
      void navigator.clipboard?.writeText(el.dataset.folder ?? "").catch(showError);
    },
    "project-menu": (el) => store.set({ projectMenuId: store.get().projectMenuId === el.dataset.id ? undefined : el.dataset.id }),
    "project-archive": (el) => archiveProject(el.dataset.id ?? "", true),
    "project-unarchive": (el) => archiveProject(el.dataset.id ?? "", false),
    "member-remove": (el) => removeMember(el.dataset.id ?? "", el.dataset.user ?? ""),
    "archived-toggle": () => {
      const on = !store.get().showArchived;
      try { localStorage.setItem("kk-show-archived", on ? "1" : "0"); } catch { /* private window: this tab only */ }
      store.set({ showArchived: on });
    },
    search: (el) => openSearchPalette(el),
    // Opens the task detail from anywhere (sidebar, chat, task list): back to the chat
    // section, Tasks tab, and the right panel shown even when it was collapsed.
    "open-task": (el) => showTask(el.dataset.id),
    "dev-run": (el) => {
      const project = el.dataset.project ?? "", kind = (el.dataset.kind ?? "test") as "build" | "test" | "run";
      (el as HTMLButtonElement).disabled = true;
      return api.runDevCommand(project, kind).catch(showError);
    },
    "attach-asset": (el) => {
      const project = el.dataset.project ?? "", id = Number(el.dataset.id);
      const s = store.get();
      const hit = s.assetPick.items.find((a) => a.id === id);
      const before = s.projectAssets[project] ?? [];
      if (!hit || before.some((a) => a.id === id)) return;
      store.set({ projectAssets: { ...s.projectAssets, [project]: [{ ...hit, missing: false }, ...before] } });
      return api.attachAsset(project, id).catch((e) => {
        store.set({ projectAssets: { ...store.get().projectAssets, [project]: before } });
        showError(e);
      });
    },
    "detach-asset": (el) => {
      const project = el.dataset.project ?? "", id = Number(el.dataset.id);
      const before = store.get().projectAssets[project] ?? [];
      store.set({ projectAssets: { ...store.get().projectAssets, [project]: before.filter((a) => a.id !== id) } });
      return api.detachAsset(project, id).catch((e) => {
        store.set({ projectAssets: { ...store.get().projectAssets, [project]: before } });
        showError(e);
      });
    },
    "mic-list": () => listMics(true).then((micDevices) => store.set({ micDevices }), (e) => showError(new Error(`The microphone is not available: ${e instanceof Error ? e.message : String(e)}`))),
    "img-open": (el) => openLightbox(el.dataset.src ?? "", el.dataset.name ?? ""),
    "voice-mic": () => {
      if (startedByPress) {
        startedByPress = false;
        if (releaseAt - pressAt > 400) void stopRecording(); // held: let go stops
        return; // short click: keep listening until the next click
      }
      if (store.get().recording === "recording") void stopRecording(); else void startRecording();
    },
    "voice-stop": () => reader.stop(),
    "stop-chat": () => {
      const id = store.get().activeChatId;
      if (id) void api.stopChat(id).catch(showError);
    },
    "card-reset": () => setCards({}),
    // Task list groups open and close by click; the choice is kept on this device.
    "task-group-toggle": (el) => {
      const g = el.dataset.group ?? "";
      const collapsed = new Set(store.get().collapsedGroups);
      if (collapsed.has(g)) collapsed.delete(g); else collapsed.add(g);
      try { localStorage.setItem("kk-task-groups", JSON.stringify([...collapsed])); } catch { /* not saved */ }
      store.set({ collapsedGroups: collapsed });
    },
    // Stop a running step on the computer (Esc never stops anything).
    "step-stop": (el) => {
      el.setAttribute("disabled", "");
      el.textContent = "Stopping…";
      return api.stopAction(el.dataset.id ?? "").catch((e) => { el.removeAttribute("disabled"); el.textContent = "Stop"; showError(e); });
    },
    "task-stop": (el) => {
      const id = el.dataset.id ?? "";
      if (!confirm("Stop this task? The running step is stopped too.")) return;
      el.setAttribute("disabled", "");
      return api.stopTask(id).catch((e) => { el.removeAttribute("disabled"); showError(e); });
    },
    "folder-browse": (el) => {
      const id = el.dataset.id ?? "";
      const { machine, folder } = runFields(id);
      return folderCheck(id, machine, folder.trim() || "/home");
    },
    "folder-open": (el) => {
      const id = el.dataset.id ?? "";
      return folderCheck(id, runFields(id).machine, el.dataset.path ?? "/");
    },
    "project-more": (el) => {
      const all = new Set(store.get().allTasksShown);
      const id = el.dataset.id ?? "";
      if (all.has(id)) all.delete(id); else all.add(id);
      store.set({ allTasksShown: all });
    },
    tab: (el) => {
      if (el.dataset.tab === "machines" || el.dataset.tab === "access") return showDevices(el.dataset.tab);
      store.set({ rightTab: el.dataset.tab as AppState["rightTab"], openTaskId: undefined });
      // The list and the week's costs arrive in one update: each on its own drew the whole tab again
      // while its cards were being read or clicked.
      if (el.dataset.tab === "activity") {
        void Promise.all([api.listActivity(), api.weeklyCosts().catch(() => store.get().weeklyCosts)])
          .then(([activity, weeklyCosts]) => store.set({ activity, weeklyCosts }), showError);
      }
      if (el.dataset.tab === "agents") void loadAgents();
    },
    // AGENTS-01: Stop one agent (a chat's answer, or a task), or all of them.
    "agent-stop": (el) => {
      const id = el.dataset.id ?? "";
      el.setAttribute("disabled", "");
      return (el.dataset.kind === "task" ? api.stopTask(id) : api.stopChat(id)).then(() => loadAgents(), (e) => { el.removeAttribute("disabled"); showError(e); });
    },
    "agents-refresh": () => loadAgents(),
    "agent-stop-all": () => {
      const running = store.get().agents.filter((a) => a.state !== "stopping");
      return Promise.all(running.map((a) => (a.kind === "task" ? api.stopTask(a.id) : api.stopChat(a.id)).catch(showError))).then(() => loadAgents());
    },
    "grant-revoke": (el) => {
      const target = el.dataset.target ?? "";
      const machineId = el.dataset.machine ?? "";
      if (!confirm(`Revoke access to ${target}? The computer applies it at its next report.`)) return;
      markGrant(machineId, target, "revoke");
      return api.revokeGrant(machineId, target).catch((e) => { showError(e); void loadAccess(); });
    },
    "kn-delete": (el) => {
      if (!confirm(`Delete the collection ${el.dataset.name ?? ""}? Its documents are removed from Kompanion.`)) return;
      return api.deleteKnowledge(el.dataset.id ?? "").then(loadKnowledge, showError);
    },
    "kn-browse": (el) => void import("./views/knowledge-reader").then((m) => m.openKnowledgeReader(api, el.dataset.id ?? "", el.dataset.name ?? "", showError)),
    "kn-doc-delete": (el) => api.deleteKnowledgeDoc(el.dataset.id ?? "", Number(el.dataset.doc)).then(loadKnowledge, showError),
    "grant-renew": async (el) => {
      const machineId = el.dataset.machine ?? "";
      const target = el.dataset.target ?? "";
      const hours = el.dataset.hours ? Number(el.dataset.hours) : null;
      el.closest("details")?.removeAttribute("open");
      if (hours === null && !(await confirmPermanent())) return;
      return api.renewGrant(machineId, target, hours).catch((e) => { showError(e); void loadAccess(); });
    },
    "clear-task-filter": () => {
      store.set({ taskFilter: "" });
      document.getElementById("task-filter")?.focus();
    },
    "close-task": () => store.set({ openTaskId: undefined }),
    "studio-target": (el) => api.setStudioTarget(el.dataset.target ?? "").then(loadCapabilities, showError),
    "gpu-mode": (el) => api.setGpuMode(el.dataset.machine ?? "", el.dataset.mode as GpuModeName).then(loadCapabilities, showError),
    "gpu-range": (el) => {
      const gpuRange = el.dataset.hours === "24" ? 24 : 1;
      store.set({ gpuRange, gpuTimeline: undefined });
      return api.gpuTimeline(gpuRange).then((gpuTimeline) => store.set({ gpuTimeline }), showError);
    },
    scope: (el) => store.set({ taskScope: el.dataset.scope as AppState["taskScope"] }),
    pane: (el) => store.set({ pane: el.dataset.pane as AppState["pane"] }),
    answer: (el) => api.answer(el.dataset.task ?? "", el.dataset.option ?? "").catch(showError),
    settings: () => {
      store.set({ section: "settings", pane: "main", chatMenuId: undefined });
      api.getNotifications().then((notifications) => store.set({ notifications }), showError);
      if (store.get().isAdmin) api.getAdmin().then((admin) => store.set({ admin }), showError);
    },
    "remove-logo": () => {
      if (!confirm("Go back to the built-in logo?")) return;
      return api.removeLogo().then(() => store.set({ logoVersion: null }), showError);
    },
    "test-mail": () => {
      const to = (document.getElementById("test-to") as HTMLInputElement | null)?.value.trim() ?? "";
      if (!to) return adminMessage("Fill in an address to send the test to.", true);
      adminMessage("Sending…");
      api.testMail(to).then(() => adminMessage(`Test mail sent to ${to}.`), (e) => adminMessage(String(e.message ?? e), true));
    },
    // Ends this app's session, and the Keycloak session too after single sign-on.
    logout: () => api.logout().then((sso) => location.replace(sso ?? "/"), showError),
  });

  shell.addEventListener("pointerdown", (ev) => {
    if ((ev.target as HTMLElement).closest("#voice-mic") && ev.button === 0 && store.get().recording === "idle") {
      pressAt = Date.now();
      startedByPress = true;
      void startRecording();
    }
  });
  shell.addEventListener("pointerup", (ev) => {
    if ((ev.target as HTMLElement).closest("#voice-mic")) releaseAt = Date.now();
  });
  shell.addEventListener("change", async (ev) => {
    // SAVED-TOAST: a Settings control that saves at once says so (the forms with a Save button say it themselves).
    const changed = ev.target as HTMLElement;
    if (changed.closest?.("#settings") && !changed.closest("form") && changed.id !== "desk-notify" && (changed as HTMLInputElement).type !== "file") toastOk("Saved");
    // PROV-UI: a preset fills the provider form; the key's place changes which field shows.
    const picked = ev.target as HTMLInputElement;
    if (picked.id === "prov-preset" || (picked.name === "keySource" && picked.closest("#provider-form"))) {
      const form = picked.closest("form") as HTMLFormElement;
      const draft = readProviderForm(form);
      const preset = picked.id === "prov-preset" ? PRESETS.find((p) => p.id === picked.value)?.draft : undefined;
      store.set({ providerForm: preset ? { ...preset } : { ...draft, keySource: picked.value as "env" | "file" | "none" }, providerFormError: undefined });
      focusSoon(preset ? "#prov-name" : `#provider-form input[name="keySource"][value="${CSS.escape(picked.value)}"]`);
      return;
    }
    const fid = (ev.target as HTMLElement).id;
    if (fid === "code-theme") { setCodeTheme((ev.target as HTMLSelectElement).value); return; }
    if (fid === "code-ligatures") { setLigatures((ev.target as HTMLInputElement).checked); return; }
    if (fid === "zoom-note") { setZoomNote((ev.target as HTMLInputElement).checked); return; }
    if (fid === "desk-notify") {
      const box = ev.target as HTMLInputElement;
      const r = await deskNotify.enable(box.checked);
      box.checked = r === "on";
      const msg = document.getElementById("desk-notify-msg");
      if (msg) msg.textContent = r === "on" ? "On for this device." : r === "off" ? "Off for this device." : "Notifications are blocked: allow them for this site in the browser's settings.";
      return;
    }
    const runField = (ev.target as HTMLElement).closest("form.task-run") as HTMLFormElement | null;
    if (runField && ["machine", "folder"].includes((ev.target as HTMLInputElement).name)) {
      const id = runField.dataset.id ?? "";
      const { machine, folder } = runFields(id);
      if (folder.trim()) void folderCheck(id, machine, folder);
      return;
    }
    const target = ev.target as HTMLInputElement;
    if (target.classList.contains("kn-file")) {
      const id = target.dataset.id ?? "";
      const files = [...(target.files ?? [])];
      target.value = "";
      const setUp = (list: import("./views/knowledge").KUpload[]) => store.set({ knowledgeUploads: { ...store.get().knowledgeUploads, [id]: list } });
      let list: import("./views/knowledge").KUpload[] = files.map((f) => ({ name: f.name, pct: 0 }));
      setUp(list);
      for (const [i, f] of files.entries()) {
        try {
          await api.uploadKnowledge(id, f, (pct) => { list = list.map((u, j) => (j === i ? { ...u, pct } : u)); setUp(list); });
          list = list.map((u, j) => (j === i ? { ...u, pct: 100 } : u));
        } catch (e) {
          list = list.map((u, j) => (j === i ? { ...u, error: e instanceof Error ? e.message : String(e) } : u));
        }
        setUp(list);
      }
      // Finished uploads leave the list; refused ones stay with their reason.
      setUp(list.filter((u) => u.error));
      loadKnowledge();
      return;
    }
    if (target.classList.contains("kn-project")) {
      const id = target.dataset.id ?? "";
      const ids = [...document.querySelectorAll<HTMLInputElement>("input.kn-project")].filter((b) => b.dataset.id === id && b.checked).map((b) => b.value);
      store.set({ knowledge: store.get().knowledge?.map((c) => (c.id === id ? { ...c, projects: ids } : c)) });
      api.setKnowledgeProjects(id, ids).then(loadKnowledge, showError);
      return;
    }
    const cardInput = ev.target as HTMLInputElement;
    if (cardInput.classList.contains("card-label") || cardInput.classList.contains("card-color")) {
      const style: import("./core/cardtypes").CardStyle = {};
      for (const k of ["read", "edit", "run", "network", "system", "git"] as const) {
        const label = (document.getElementById(`card-label-${k}`) as HTMLInputElement | null)?.value.trim() ?? "";
        const color = (document.getElementById(`card-color-${k}`) as HTMLInputElement | null)?.value ?? "";
        if (label && /^#[0-9a-f]{6}$/i.test(color)) style[k] = { label: label.slice(0, 30), color };
      }
      setCards(style);
      return;
    }
    if (fid === "voice-input" || fid === "voice-read" || fid === "voice-autosend") {
      setVoicePrefs({ [fid === "voice-input" ? "input" : fid === "voice-read" ? "readAloud" : "autoSend"]: (ev.target as HTMLInputElement).checked });
      return;
    }
    if (fid === "voice-mic-device") { setVoicePrefs({ mic: (ev.target as HTMLSelectElement).value }); return; }
    if (fid === "voice-voice" || fid === "voice-lang") {
      const v = (ev.target as HTMLSelectElement).value;
      setVoicePrefs(fid === "voice-voice" ? { voice: v } : { lang: v as VoicePrefs["lang"] });
      return;
    }
    // KG-01: a goal has no parent.
    if (fid === "task-kind") {
      const parent = document.getElementById("task-parent") as HTMLSelectElement | null;
      if (parent) parent.disabled = (ev.target as HTMLSelectElement).value === "goal";
      return;
    }
    // OVR-01b: the Overseer answers every chat of this project.
    // KG-10: choosing a preset fills the fields (the user still saves).
    if (fid === "dev-preset") {
      const form = (ev.target as HTMLElement).closest("form.project-dev") as HTMLFormElement | null;
      const view = form ? store.get().devSettings[form.dataset.id ?? ""] : undefined;
      const preset = view?.presets.find((x) => x.preset === (ev.target as HTMLSelectElement).value);
      if (form && preset) for (const k of ["engine", "build", "test", "run", "deploy", "screenshots"] as const) (form.elements.namedItem(k) as HTMLInputElement).value = preset[k];
      return;
    }
    if (fid === "project-overseer") {
      const box = ev.target as HTMLInputElement;
      const id = box.dataset.id ?? "", overseer = box.checked;
      const before = store.get().projects;
      store.set({ projects: before.map((p) => (p.id === id ? { ...p, overseer } : p)) });
      api.setProjectSettings(id, { overseer }).catch((e) => { store.set({ projects: before }); showError(e); });
      return;
    }
    if (fid === "project-autorun") {
      const box = ev.target as HTMLInputElement;
      const id = box.dataset.id ?? "", autoRun = box.checked;
      const before = store.get().projects;
      store.set({ projects: before.map((p) => (p.id === id ? { ...p, autoRun } : p)) });
      api.setProjectSettings(id, { autoRun }).catch((e) => { store.set({ projects: before }); showError(e); });
      return;
    }
    if (fid === "project-type") {
      const sel = ev.target as HTMLSelectElement;
      const id = sel.dataset.id ?? "", type = sel.value as NonNullable<Project["type"]>;
      const before = store.get().projects;
      store.set({ projects: before.map((p) => (p.id === id ? { ...p, type } : p)) });
      api.setProjectSettings(id, { type }).catch((e) => { store.set({ projects: before }); showError(e); });
      return;
    }
    if (fid === "activity-failed") {
      store.set({ activityFilter: { ...store.get().activityFilter, failedOnly: (ev.target as HTMLInputElement).checked } });
      return;
    }
    if (fid === "activity-machine" || fid === "activity-chat") {
      const v = (ev.target as HTMLSelectElement).value || undefined;
      store.set({ activityFilter: { ...store.get().activityFilter, [fid === "activity-machine" ? "machine" : "chat"]: v } });
      return;
    }
    // AUTO-01: the default number of steps per request (Settings).
    // CMD-01: "Explain running actions" (Settings): saved at once, step cards follow without a reload.
    if (fid === "explain-on" || fid === "explain-model" || (ev.target as HTMLInputElement).name === "explain-mode") {
      const before = store.get().explain;
      const el = ev.target as HTMLInputElement;
      const next = { ...before };
      if (fid === "explain-on") next.on = el.checked;
      else if (fid === "explain-model") [next.providerId, next.modelId] = el.value ? el.value.split("::") : [null, null];
      else next.verbose = el.value === "verbose";
      setExplain(next);
      api.setExplainPrefs(next).catch((e) => { setExplain(before); showError(e); });
      return;
    }
    if (fid === "max-steps") {
      // 0 means no limit; an empty or bad value falls back to 10.
      const raw = Number((ev.target as HTMLInputElement).value);
      const n = Number.isFinite(raw) && String((ev.target as HTMLInputElement).value).trim() !== "" ? Math.min(100, Math.max(0, Math.round(raw))) : 10;
      (ev.target as HTMLInputElement).value = String(n);
      api.setMaxSteps(n).then(() => store.set({ maxSteps: n }), showError);
      return;
    }
    // VISION-01: a model's picture setting chosen in Settings.
    if ((ev.target as HTMLElement).classList.contains("vis-select")) {
      const select = ev.target as HTMLSelectElement;
      const [providerId, modelId] = [select.dataset.provider ?? "", select.dataset.model ?? ""];
      const sees = select.value === "yes" ? true : select.value === "no" ? false : null;
      api.setPictures(providerId, modelId, sees).then((r) => applyContext(providerId, r), showError);
      return;
    }
    // CTX-02: a model's context size typed in Settings (empty: automatic).
    if ((ev.target as HTMLElement).classList.contains("ctx-input")) {
      const input = ev.target as HTMLInputElement;
      const [providerId, modelId] = [input.dataset.provider ?? "", input.dataset.model ?? ""];
      const was = store.get().providers.find((p) => p.id === providerId)?.models.find((m) => m.id === modelId)?.contextManual ?? null;
      const raw = Number(input.value);
      const tokens = input.value.trim() === "" ? null : Math.round(raw);
      if (tokens !== null && (!Number.isFinite(raw) || tokens < 1_000 || tokens > 10_000_000)) {
        input.value = was === null ? "" : String(was);
        showError(t("mctxBad"));
        return;
      }
      api.setContextSize(providerId, modelId, tokens).then((r) => applyContext(providerId, r), showError);
      return;
    }
    if (fid === "max-upload-mb") {
      // 0 means no limit; an empty or bad value means no limit too.
      const input = ev.target as HTMLInputElement;
      const raw = Number(input.value);
      const n = Number.isFinite(raw) && input.value.trim() !== "" ? Math.min(1_048_576, Math.max(0, Math.round(raw))) : 0;
      input.value = String(n);
      api.setMaxUploadMb(n).then(() => store.set({ maxUploadMb: n }), showError);
      return;
    }
    // OVR-01: the Overseer's name and permission (Settings).
    if (fid === "overseer-name" || fid === "overseer-interject") {
      const input = ev.target as HTMLInputElement;
      const change = fid === "overseer-name" ? { overseerName: input.value } : { overseerInterject: input.checked };
      api.setOverseer(change).then(() => api.status()).then((st) => { if (st.overseer) store.set({ overseer: st.overseer }); }, showError);
      return;
    }
    if ((ev.target as HTMLElement).id === "pc-machine") {
      const picked = (ev.target as HTMLSelectElement).value || undefined;
      store.set({ pcMachineId: picked });
      const chatId = store.get().activeChatId;
      savePcChoice(chatId, picked);
      if (chatId) {
        store.set({ chats: store.get().chats.map((c) => (c.id === chatId ? { ...c, machineId: picked ?? "" } : c)) });
        api.updateChat(chatId, { machineId: picked ?? "" }).catch(showError);
      }
      return;
    }
    const radio = ev.target as HTMLInputElement;
    if (radio.id === "logo-file" && radio.files?.[0]) {
      const file = radio.files[0];
      adminMessage("Uploading…");
      api.uploadLogo(file).then(() => api.status()).then((st) => {
        store.set({ logoVersion: st.logoVersion });
        adminMessage("Logo saved.");
      }, (e) => adminMessage(e instanceof Error ? e.message : String(e), true));
      return;
    }
    if (radio.name === "theme") {
      const theme = radio.value as ThemeChoice;
      applyTheme(theme);
      store.set({ theme });
      api.setTheme(theme).catch(showError);
      return;
    }
    const sel = ev.target as HTMLSelectElement;
    const roleOf = (role?: string) => store.get().roles.find((r) => r.role === role);
    if (sel.dataset.roleEffort) {
      const current = roleOf(sel.dataset.roleEffort);
      if (!current) return;
      await api.setRole({ ...current, effort: sel.value as Effort });
      store.set({ roles: await api.listRoles() });
      return;
    }
    if (!sel.dataset.role || !sel.value) return;
    const [providerId, modelId] = sel.value.split("::");
    await api.setRole({ role: sel.dataset.role as Role, providerId, modelId, effort: roleOf(sel.dataset.role)?.effort ?? "auto" });
    store.set({ roles: await api.listRoles() });
  });

  // Ctrl+K (Cmd+K on a Mac) opens the global search from anywhere.
  document.addEventListener("keydown", (ev) => {
    if ((ev.ctrlKey || ev.metaKey) && !ev.altKey && ev.key.toLowerCase() === "k") {
      ev.preventDefault();
      openSearchPalette(document.activeElement as HTMLElement | null);
    }
  });
  // TASK-FORM: Enter in the Depends on search picks the first match instead of submitting the form.
  shell.addEventListener("keydown", (ev) => {
    const el = ev.target as HTMLElement;
    if (ev.key !== "Enter" || el.id !== "dep-search") return;
    ev.preventDefault();
    const first = el.closest(".dep-picker")?.querySelector<HTMLElement>(".dep-option:not([hidden])");
    if (first) first.click();
  });
  // STU-UI1: arrow keys, Home and End move the Studio type selection (a radiogroup).
  shell.addEventListener("keydown", (ev) => {
    const card = (ev.target as HTMLElement).closest<HTMLElement>('.studio-types [role="radio"]');
    if (!card || !card.parentElement) return;
    const cards = [...card.parentElement.querySelectorAll<HTMLElement>('[role="radio"]')];
    const i = cards.indexOf(card);
    const moves: Record<string, number> = { ArrowRight: i + 1, ArrowDown: i + 1, ArrowLeft: i - 1, ArrowUp: i - 1, Home: 0, End: cards.length - 1 };
    if (!(ev.key in moves)) return;
    ev.preventDefault();
    const next = cards[(moves[ev.key] + cards.length) % cards.length];
    next.click();
    // The store re-renders on the next animation frame; focus the new card after that.
    requestAnimationFrame(() => document.querySelector<HTMLElement>(`.studio-types [role="radio"][data-type="${next.dataset.type}"]`)?.focus({ preventScroll: true }));
  });
  document.addEventListener("keydown", (ev) => {
    if (ev.key !== "Escape") return;
    const s = store.get();
    // TASK-OVERVIEW: Escape leaves a task's trace, then closes the panel.
    if (s.tasksOverviewOpen) {
      const back = s.tasksOverviewTaskId;
      store.set(back ? { tasksOverviewTaskId: undefined, tasksOverviewTrace: undefined, tasksOverviewTraceError: undefined } : { tasksOverviewOpen: false });
      requestAnimationFrame(() => document.getElementById(back ? `ov-row-${back}` : "ov-chip")?.focus());
      return;
    }
    if (s.effortMenuOpen) {
      store.set({ effortMenuOpen: false });
      return;
    }
    if (s.toolsMenuOpen) {
      store.set({ toolsMenuOpen: false });
      return;
    }
    if (s.contextOpen) {
      store.set({ contextOpen: false });
      // The chip is mounted again on the next frame: focus it after that.
      requestAnimationFrame(() => document.querySelector<HTMLElement>(".ctx-chip")?.focus());
      return;
    }
    if (s.editingTitle) {
      store.set({ editingTitle: false });
      requestAnimationFrame(() => document.querySelector<HTMLElement>(".title-edit-btn")?.focus());
      return;
    }
    if (s.renamingChatId || s.chatMenuId) store.set({ renamingChatId: undefined, chatMenuId: undefined });
    else if (s.section === "settings" && leaveSettingsOk()) store.set({ section: "chat", pane: "main" });
  });
  // TASK-OVERVIEW: on a phone, pulling the top bar down opens the panel and pushing it up closes it.
  let pullY: number | undefined;
  shell.addEventListener("touchstart", (ev) => {
    const target = ev.target as HTMLElement;
    pullY = target.closest("#conv-head, .tasks-overview .tov-head, .tasks-overview .tov-handle") ? ev.touches[0]?.clientY : undefined;
  }, { passive: true });
  shell.addEventListener("touchmove", (ev) => {
    if (pullY === undefined) return;
    const dy = (ev.touches[0]?.clientY ?? pullY) - pullY;
    const open = !!store.get().tasksOverviewOpen;
    if (!open && dy > 48) { pullY = undefined; store.set({ tasksOverviewOpen: true }); }
    else if (open && dy < -48) { pullY = undefined; store.set({ tasksOverviewOpen: false, tasksOverviewTaskId: undefined, tasksOverviewTrace: undefined }); }
  }, { passive: true });
  shell.addEventListener("touchend", () => { pullY = undefined; }, { passive: true });
  // A click anywhere outside an open chat menu closes it.
  document.addEventListener("click", (ev) => {
    const t = ev.target as HTMLElement;
    // A click that re-rendered the menu (the model row) leaves its target detached, and a re-mount
    // between press and release lands the click on the slot: neither is outside.
    if (store.get().effortMenuOpen && t.isConnected && !t.closest(".effort, #effort-slot")) store.set({ effortMenuOpen: false });
    if (store.get().toolsMenuOpen && !t.closest(".tools")) store.set({ toolsMenuOpen: false });
    if (store.get().contextOpen && !t.closest(".ctx-meter")) store.set({ contextOpen: false });
    // TASK-OVERVIEW: a click outside the panel (and its chip) closes it; a redrawn target is inside.
    if (store.get().tasksOverviewOpen && t.isConnected && !t.closest(".tasks-overview, .tov-chip, #tasks-overview-slot")) store.set({ tasksOverviewOpen: false, tasksOverviewTaskId: undefined, tasksOverviewTrace: undefined });
    if (store.get().chatMenuId && !t.closest(".menu, .chat-more")) store.set({ chatMenuId: undefined, movingChatId: undefined });
    if (store.get().projectMenuId && !t.closest(".menu, .project-more")) store.set({ projectMenuId: undefined });
  });
  // Rename in place: Enter saves, leaving the field saves too.
  const saveRename = (form: HTMLFormElement) => {
    const id = form.dataset.id ?? "";
    const title = (form.elements.namedItem("title") as HTMLInputElement).value.trim();
    store.set({ renamingChatId: undefined });
    const c = store.get().chats.find((x) => x.id === id);
    if (c && title && title !== c.title) changeChat(id, { title });
  };
  // The header's title field: Enter or leaving it saves, Escape (below) puts it back.
  const saveTitle = (form: HTMLFormElement) => {
    const id = form.dataset.id ?? "";
    const title = (form.elements.namedItem("title") as HTMLInputElement).value.trim();
    store.set({ editingTitle: false });
    const c = store.get().chats.find((x) => x.id === id);
    if (c && title && title !== c.title) changeChat(id, { title });
    requestAnimationFrame(() => document.querySelector<HTMLElement>(".title-edit-btn")?.focus());
  };
  // PROV-UI: the provider form (Settings) and the New project form (sidebar).
  shell.addEventListener("submit", (ev) => {
    const f = ev.target as HTMLFormElement;
    if (f.id === "provider-form") {
      ev.preventDefault();
      const d = readProviderForm(f);
      const num = (x: string) => (x.trim() ? Number(x) : null);
      const input = {
        name: d.name, kind: d.kind, baseUrl: d.baseUrl, local: d.local,
        apiKeyEnv: d.keySource === "env" ? d.apiKeyEnv.trim() || null : null,
        apiKeyFile: d.keySource === "file" ? d.apiKeyFile.trim() || null : null,
        maxTokens: num(d.maxTokens), contextWindow: num(d.contextWindow),
      };
      const saving = d.id ? api.updateProvider(d.id, input) : api.addProvider(input);
      saving.then(
        async (p) => {
          store.set({ providerForm: undefined, providerFormError: undefined });
          await refreshProviders();
          focusSoon(`[data-provider="${CSS.escape(p.id)}"] [data-action="provider-edit"]`);
        },
        (e) => store.set({ providerForm: d, providerFormError: e instanceof Error ? e.message : String(e) }),
      );
      return;
    }
    if (f.id === "new-project-form") {
      ev.preventDefault();
      const name = (f.elements.namedItem("name") as HTMLInputElement).value;
      const ptype = (f.elements.namedItem("ptype") as HTMLSelectElement).value as import("./api/types").ProjectType;
      api.createProject({ name, ptype }).then(
        async (p) => {
          const projects = await api.listProjects();
          const expanded = new Set(store.get().expandedProjects);
          expanded.add(p.id);
          store.set({ projects, newProjectOpen: false, newProjectError: undefined, activeProjectId: p.id, expandedProjects: expanded, taskScope: "project", paneProjectId: p.id, rightTab: "tasks" });
          focusSoon(`[data-action="project"][data-id="${CSS.escape(p.id)}"]`);
        },
        (e) => store.set({ newProjectError: e instanceof Error ? e.message : String(e) }),
      );
    }
  });
  // MSG-ACT: the edit form under a message: Send (or Enter) resends it, Escape cancels, and the
  // draft survives a re-render (an answer streaming in elsewhere in the chat).
  shell.addEventListener("submit", (ev) => {
    const f = (ev.target as HTMLElement).closest("form.msg-edit") as HTMLFormElement | null;
    if (!f) return;
    ev.preventDefault();
    const text = f.querySelector<HTMLTextAreaElement>(".msg-edit-text")?.value.trim() ?? "";
    if (text) resendMessage(f.dataset.id ?? "", text);
  });
  shell.addEventListener("input", (ev) => {
    const box = ev.target as HTMLElement;
    if (!box.classList.contains("msg-edit-text")) return;
    const id = box.closest<HTMLElement>("form.msg-edit")?.dataset.id;
    if (id) setEditingMessage({ id, draft: (box as HTMLTextAreaElement).value });
  });
  shell.addEventListener("keydown", (ev) => {
    const box = ev.target as HTMLElement;
    if (!box.classList.contains("msg-edit-text")) return;
    if (ev.key === "Enter" && !ev.shiftKey && !ev.isComposing) {
      ev.preventDefault();
      box.closest("form")?.requestSubmit();
    } else if (ev.key === "Escape") {
      ev.preventDefault();
      ev.stopPropagation();
      box.closest("form")?.querySelector<HTMLElement>('[data-action="msg-edit-cancel"]')?.click();
    }
  });
  shell.addEventListener("submit", (ev) => {
    // FACTS: add a fact, or save one edited in place.
    const factForm = (ev.target as HTMLElement).closest("form.fact-add, form.fact-edit") as HTMLFormElement | null;
    if (factForm) {
      ev.preventDefault();
      void submitFact(factForm);
      return;
    }
    // CHAT-03b: create a new knowledge collection.
    const knForm = (ev.target as HTMLElement).closest("form.kn-new") as HTMLFormElement | null;
    if (knForm) {
      ev.preventDefault();
      const input = knForm.elements.namedItem("name") as HTMLInputElement;
      const name = input.value.trim();
      if (!name) return;
      api.createKnowledge(name).then(() => { input.value = ""; loadKnowledge(); }, showError);
      return;
    }
    // STU-01: make 1 or 4 images of the chosen type and size.
    const studioForm = (ev.target as HTMLElement).closest("form.studio-form") as HTMLFormElement | null;
    if (studioForm) {
      ev.preventDefault();
      const f = store.get().studioForm;
      const prompt = studioPrompt.trim();
      const four = studioForm.elements.namedItem("four") as HTMLInputElement | null;
      const count = four?.checked ? 4 : 1;
      if (!prompt) { store.set({ studioForm: { ...f, count, error: "Describe what to make." } }); return; }
      const chosen = store.get().studioTypes?.find((t) => t.name === f.type);
      store.set({ studioForm: { ...f, count, busy: true, error: undefined } });
      const made = chosen?.audio
        ? api.studioAudio(chosen.audio, prompt, studioLyrics, Number(studioSeconds) || chosen.seconds?.default || 4)
        : api.studioMake(f.type, prompt, f.size, count, chosen?.ratings?.length ? (studioForm.elements.namedItem("rating") as HTMLSelectElement | null)?.value : undefined, chosen?.face && studioFace ? { file: studioFace, weight: Number(studioFaceWeight || "0.85") } : undefined, chosen?.negative !== undefined ? studioNegative.trim() : undefined, chosen?.helmet && studioHelmet.trim() ? { helmet_desc: studioHelmet.trim() } : undefined);
      void made
        .then(async () => store.set({ studioRuns: await api.studioMine(), studioForm: { ...store.get().studioForm, busy: false } }))
        .catch((e: unknown) => store.set({ studioForm: { ...store.get().studioForm, busy: false, error: e instanceof Error ? e.message : String(e) } }));
      return;
    }
    // PROJ-OVERVIEW: the overview's edit form, saved optimistically (no reload); a refused change is put back.
    const ovForm = (ev.target as HTMLElement).closest("form.overview-edit") as HTMLFormElement | null;
    if (ovForm) {
      ev.preventDefault();
      const id = ovForm.dataset.id ?? "";
      const data = new FormData(ovForm);
      const s = store.get();
      const before = s.overviews[id], beforeProjects = s.projects;
      const synced = before?.kind === "windshift";
      const change: ProjectSettingsChange = { about: String(data.get("about") ?? "").trim(), links: parseLinks(String(data.get("links") ?? "")) };
      if (!synced) {
        change.name = String(data.get("name") ?? "").trim();
        change.description = String(data.get("description") ?? "").trim();
      }
      store.set({
        overviewEditing: undefined, overviewPreview: undefined,
        overviews: before ? { ...s.overviews, [id]: { ...before, about: change.about ?? "", links: change.links ?? [], name: change.name ?? before.name, description: change.description ?? before.description } } : s.overviews,
        projects: synced ? s.projects : s.projects.map((p) => (p.id === id ? { ...p, name: change.name ?? p.name, description: change.description ?? p.description } : p)),
      });
      api.setProjectSettings(id, change).catch((e: unknown) => {
        store.set({ projects: beforeProjects, overviews: before ? { ...store.get().overviews, [id]: before } : store.get().overviews });
        showError(e);
      });
      return;
    }
    // PROJECT-SHARING: the members row's add form; a refusal ("No user with that name.") shows under the field and nothing reloads.
    const memberForm = (ev.target as HTMLElement).closest("form.member-add") as HTMLFormElement | null;
    if (memberForm) {
      ev.preventDefault();
      const data = new FormData(memberForm);
      const name = String(data.get("member") ?? "").trim();
      const role = String(data.get("role") ?? "viewer") === "editor" ? "editor" : "viewer";
      const id = memberForm.dataset.id ?? "";
      store.set({ memberError: undefined });
      api.addMember(id, name, role).then(() => { memberForm.reset(); void loadOverview(id); }, (e: unknown) => store.set({ memberError: { projectId: id, text: e instanceof Error ? e.message : String(e) } }));
      return;
    }
    const devForm = (ev.target as HTMLElement).closest("form.project-dev") as HTMLFormElement | null;
    if (devForm) {
      ev.preventDefault();
      const id = devForm.dataset.id ?? "";
      const data = new FormData(devForm);
      const get = (k: string): string => String(data.get(k) ?? "").trim();
      const settings = { preset: get("preset"), engine: get("engine"), build: get("build"), test: get("test"), run: get("run"), deploy: get("deploy"), screenshots: get("screenshots") };
      void busyWhile(devForm, api.putDevSettings(id, settings)).then(() => loadDevSettings(id), showError);
      return;
    }
    const repoForm = (ev.target as HTMLElement).closest("form.project-repo") as HTMLFormElement | null;
    if (repoForm) {
      ev.preventDefault();
      const id = repoForm.dataset.id ?? "";
      const data = new FormData(repoForm);
      const repoFolder = String(data.get("folder") ?? "").trim(), repoMachineId = String(data.get("machine") ?? "");
      const before = store.get().projects;
      void busyWhile(repoForm, api.setProjectSettings(id, { repoFolder, repoMachineId })).then(
        () => store.set({ projects: store.get().projects.map((p) => (p.id === id
          ? { ...p, repoFolder: repoFolder.replace(/\/+$/, "") || null, repoMachineId: repoMachineId || null } : p)) }),
        (e) => { store.set({ projects: before }); showError(e); });
      return;
    }
    // ACC-02: renew or grant again, with the rights and time as picked in the form.
    const renewForm = (ev.target as HTMLElement).closest("form.grant-renew-form") as HTMLFormElement | null;
    if (renewForm) {
      ev.preventDefault();
      const { rights, expiresHours } = grantFromForm(renewForm);
      const machineId = renewForm.dataset.machine ?? "";
      const target = renewForm.dataset.target ?? "";
      if (!rights.length) { showError(new Error("Pick at least one right, or revoke the grant.")); return; }
      void (async () => {
        if (expiresHours === undefined && !(await confirmPermanent())) return;
        renewForm.closest("details")?.removeAttribute("open");
        markGrant(machineId, target, "add", { rights });
        api.renewGrant(machineId, target, expiresHours ?? null, rights).catch((e) => { showError(e); void loadAccess(); });
      })();
      return;
    }
    const grantForm = (ev.target as HTMLElement).closest("form.grant-add") as HTMLFormElement | null;
    if (grantForm) {
      ev.preventDefault();
      const g = grantFromForm(grantForm);
      const machineId = grantForm.dataset.machine ?? "";
      void (async () => {
        if (g.expiresHours === undefined && !(await confirmPermanent())) return;
        markGrant(machineId, g.target, "add", { rights: g.rights });
        grantForm.reset();
        api.addGrant(machineId, g.target, g.rights, g.expiresHours).catch((e) => { showError(e); void loadAccess(); });
      })();
      return;
    }
    const pairForm = (ev.target as HTMLElement).closest("#pair-form") as HTMLFormElement | null;
    if (pairForm) {
      ev.preventDefault();
      const name = String(new FormData(pairForm).get("name") ?? "").trim();
      void busyWhile(pairForm, api.pairCode(name).then((r) => store.set({ pairing: { ...r, name } }), showError));
      return;
    }
    const runForm = (ev.target as HTMLElement).closest("form.task-run") as HTMLFormElement | null;
    if (runForm) {
      ev.preventDefault();
      const f = new FormData(runForm);
      const id = runForm.dataset.id ?? "";
      const t = store.get().tasks.find((x) => x.id === id);
      const machine = String(f.get("machine") ?? ""), folder = String(f.get("folder") ?? "").trim();
      // Never start in a folder the computer doesn't have.
      const ok = (r?: { state: string }) => r?.state === "ok" || r?.state === "nogrant";
      const rc = store.get().runCheck;
      const known = rc?.taskId === id && rc.machine === machine && rc.path === (folder.replace(/\/+$/, "") || "/") ? rc.result : undefined;
      void busyWhile(runForm, (ok(known) ? Promise.resolve(known) : folderCheck(id, machine, folder)).then((r) => {
        if (!ok(r)) throw new Error(r?.message ?? "That folder could not be checked.");
        return api.startTask(id, machine, folder, String(f.get("check") ?? "").trim(), f.get("tests_may_change") === "on", (String(f.get("effort") ?? "") || undefined) as Effort | undefined, f.get("shield") === "on", f.get("review_unasked") === "on");
      })
        .then(async () => {
          // Open the task's own chat, where the plan, the steps and the review show.
          const chats = await api.listChats();
          store.set({ chats, tasks: store.get().tasks.map((x) => (x.id === id ? { ...x, state: "running" as const } : x)) });
          const chat = chats.find((c) => c.title === `Task: ${t?.title ?? ""}`);
          if (chat) await openChat(chat.id);
        }, showError));
      return;
    }
    const taskForm = (ev.target as HTMLElement).closest("#task-editor") as HTMLFormElement | null;
    if (taskForm) { ev.preventDefault(); void busyWhile(taskForm, submitTask(taskForm)); return; }
    const nf = (ev.target as HTMLElement).closest("#notify-form") as HTMLFormElement | null;
    if (nf) {
      ev.preventDefault();
      const f = new FormData(nf);
      const p = { email: String(f.get("email") ?? "").trim(), onNeedsInput: f.has("onNeedsInput"), onFailed: f.has("onFailed"),
        onDone: f.has("onDone"), dailySummary: f.has("dailySummary"),
        // NOTIFY: approvals, channels and quiet hours; the time zone is this device's.
        onApproval: f.has("onApproval"), mailOn: f.has("mailOn"), pushOn: f.has("pushOn"),
        quietFrom: String(f.get("quietFrom") ?? ""), quietTo: String(f.get("quietTo") ?? ""), tzOffset: -new Date().getTimezoneOffset() };
      const msg = nf.querySelector("#notify-msg");
      void busyWhile(nf, api.setNotifications(p).then(() => { if (msg) msg.textContent = "Saved."; },
        (e) => { if (msg) msg.textContent = e instanceof Error ? e.message : String(e); }));
      return;
    }
    const admin = (ev.target as HTMLElement).closest("#admin-form") as HTMLFormElement | null;
    if (admin) { ev.preventDefault(); void busyWhile(admin, saveAdmin(admin)); return; }
    const form = (ev.target as HTMLElement).closest("form.rename") as HTMLFormElement | null;
    if (form) { ev.preventDefault(); saveRename(form); }
    const titleForm = (ev.target as HTMLElement).closest("form.title-edit") as HTMLFormElement | null;
    if (titleForm) { ev.preventDefault(); saveTitle(titleForm); }
  });
  shell.addEventListener("focusout", (ev) => {
    const form = (ev.target as HTMLElement).closest("form.rename") as HTMLFormElement | null;
    if (form && store.get().renamingChatId) saveRename(form);
    const titleForm = (ev.target as HTMLElement).closest("form.title-edit") as HTMLFormElement | null;
    if (titleForm && store.get().editingTitle) saveTitle(titleForm);
  });
  // The title in the header: double-click it to rename the chat.
  shell.addEventListener("dblclick", (ev) => {
    if ((ev.target as HTMLElement).closest("#conv-head .title-row h1") && store.get().activeChatId) store.set({ editingTitle: true });
  });
  // Drag a task card onto another to put it there (project view only).
  let dragId = "";
  shell.addEventListener("dragstart", (ev) => {
    const li = (ev.target as HTMLElement).closest<HTMLElement>("[data-drag-id]");
    if (!li) return;
    dragId = li.dataset.dragId ?? "";
    ev.dataTransfer?.setData("text/plain", dragId);
    li.classList.add("dragging");
  });
  shell.addEventListener("dragover", (ev) => {
    if (dragId && (ev.target as HTMLElement).closest("[data-drag-id]")) ev.preventDefault();
  });
  shell.addEventListener("dragend", () => {
    dragId = "";
    shell.querySelectorAll(".dragging").forEach((x) => x.classList.remove("dragging"));
  });
  shell.addEventListener("drop", (ev) => {
    const target = (ev.target as HTMLElement).closest<HTMLElement>("[data-drag-id]")?.dataset.dragId;
    if (!dragId || !target || target === dragId) return;
    ev.preventDefault();
    const s = store.get();
    const moved = s.tasks.find((t) => t.id === dragId);
    if (!moved) return;
    const ids = s.tasks.filter((t) => t.projectId === moved.projectId)
      .sort((a, b) => (a.position ?? 0) - (b.position ?? 0)).map((t) => t.id).filter((id) => id !== dragId);
    ids.splice(ids.indexOf(target), 0, dragId);
    api.reorderTasks(moved.projectId, ids).then(() => {
      const pos = new Map(ids.map((x, k) => [x, k]));
      store.set({ tasks: store.get().tasks.map((t) => (pos.has(t.id) ? { ...t, position: pos.get(t.id) } : t)) });
    }, showError);
  });

  // Devices page: poll at the chosen rate, or on "Live" let the server push
  // over the event stream (renewing the 15 s watch). Nothing while hidden.
  let lastPoll = 0, lastWatch = 0;
  setInterval(() => {
    const s = store.get();
    if (document.hidden) return;
    const now = Date.now();
    if (s.section !== "devices" || s.devicesTab !== "machines") {
      // Other tabs (the Run form lists computers): keep who is online current every 20 s,
      // re-rendering only when that changes. Before, a list loaded during a server restart
      // said "offline" until the page was reloaded.
      if (now - lastPoll < 20_000) return;
      lastPoll = now;
      api.listMachines().then((machines) => {
        const sig = (ms: typeof machines) => ms.map((m) => `${m.id}:${m.name}:${m.online}`).join("|");
        if (sig(machines) !== sig(store.get().machines)) store.set({ machines });
      }).catch(() => {});
      return;
    }
    if (s.machinesRefresh === 1) {
      if (now - lastWatch > 10_000) { lastWatch = now; api.watchMachines().catch(() => {}); }
    } else if (now - lastPoll >= s.machinesRefresh * 1000) {
      lastPoll = now;
      api.listMachines().then((machines) => store.set({ machines })).catch(() => {});
    }
  }, 1000);
  // Fields the user touched keep their value across live re-renders (see remount).
  const markEdited = (ev: Event) => {
    const f = ev.target as HTMLElement;
    if (f.closest("form") && (f.matches("input[name], textarea[name], select[name]"))) f.dataset.edited = "1";
  };
  shell.addEventListener("input", markEdited, true);
  // CTX-01: the summary in the meter's details stays open or closed when the top bar re-renders.
  shell.addEventListener("toggle", (ev) => {
    const d = ev.target as HTMLDetailsElement;
    if (d.classList?.contains("ctx-sum") && d.open !== !!store.get().contextSummaryOpen) store.set({ contextSummaryOpen: d.open });
  }, true);
  shell.addEventListener("change", markEdited, true);
  // A submitted form shows what was saved from then on.
  shell.addEventListener("submit", (ev) => {
    for (const f of (ev.target as HTMLFormElement).querySelectorAll<HTMLElement>("[data-edited]")) delete f.dataset.edited;
  }, true);
  shell.addEventListener("input", (ev) => {
    const el = ev.target as HTMLInputElement;
    // The Run form checks a typed folder after a short pause too, not only when the field is left.
    const runForm = el.name === "folder" ? el.closest<HTMLFormElement>("form.task-run") : null;
    if (runForm) {
      const id = runForm.dataset.id ?? "";
      window.clearTimeout(folderTyping);
      folderTyping = window.setTimeout(() => { const { machine, folder } = runFields(id); if (folder.trim()) void folderCheck(id, machine, folder); }, 400);
      return;
    }
    if (el.id === "task-filter") { store.set({ taskFilter: el.value }); return; }
    if (el.id === "facts-q") { store.set({ factsQuery: el.value }); return; }
    if (el.id === "dep-search") { filterDeps(el.closest(".dep-picker") as HTMLElement, el.value); return; }
    if (el.id === "studio-prompt") { studioPrompt = el.value; return; }
    if (el.id === "studio-lyrics") { studioLyrics = el.value; return; }
    if (el.id === "studio-negative") { studioNegative = el.value; return; }
    if (el.id === "studio-helmet") { studioHelmet = el.value; return; }
    if (el.id === "studio-seconds") { studioSeconds = el.value; return; }
    if (el.id === "studio-rating") { studioRating = el.value; return; }
    if (el.id === "studio-face") { studioFace = el.files?.[0]; store.set({ studioForm: { ...store.get().studioForm } }); return; }
    if (el.id === "studio-face-weight") { studioFaceWeight = el.value; return; }
    if (el.name === "four" && el.closest(".studio-form")) { store.set({ studioForm: { ...store.get().studioForm, count: el.checked ? 4 : 1 } }); return; }
    if (el.id === "asset-pick-q") { pickSearch(el.dataset.project ?? "", el.value); return; }
    if (el.id !== "machines-refresh") return;
    const seconds = REFRESH_STEPS[Number(el.value)] ?? 5;
    lastPoll = 0; lastWatch = 0; // apply at once
    store.set({ machinesRefresh: seconds });
    clearTimeout(savePrefs);
    savePrefs = setTimeout(() => api.setMachinesRefresh(seconds).catch(showError), 400);
  });

  const form = $("#composer");
  const prompt = $("#prompt") as HTMLTextAreaElement;
  // CHAT-08: files chosen for the next message (kept in memory until Send, then uploaded to the chat).
  let pending: Pending[] = [];
  const drawPending = () => mount($("#attach-row"), renderPending(pending));
  const addPicked = (files: File[]) => {
    const { added, refused } = acceptFiles(pending, files, store.get().maxUploadMb);
    pending = [...pending, ...added];
    drawPending();
    if (refused.length) showError(new Error(refused.join("\n")));
  };
  const submit = async () => {
    const text = prompt.value.trim();
    if (!text && pending.length === 0) return;
    const files = pending;
    prompt.value = "";
    undo.reset();
    pending = [];
    drawPending();
    autosize();
    let chatId = store.get().activeChatId;
    let effort: Effort | undefined;
    if (!chatId) {
      const label = text || files[0].file.name;
      // The server keeps 120 characters; the header shows one line with an ellipsis and the full title on hover.
      const one = label.replace(/\s+/g, " ").trim();
      const title = one.length > 120 ? one.slice(0, 118) + "…" : one;
      const chat = await api.createChat(title, store.get().activeProjectId);
      effort = store.get().draftEffort;
      // CHAT-01: tools picked before the chat existed.
      const mcp = store.get().draftMcp;
      if (mcp?.length) await api.updateChat(chat.id, { mcp }).catch(showError);
      // OVR-01: the Overseer picked before the chat existed.
      const overseer = !!store.get().draftOverseer;
      if (overseer) await api.updateChat(chat.id, { overseer }).catch(showError);
      // AUTO-01: automatic mode picked before the chat existed.
      const autoRun = !!store.get().draftAutoRun;
      if (autoRun) await api.updateChat(chat.id, { autoRun }).catch(showError);
      draftKey = chat.id; // what is typed while the chat is created stays in the box
      store.set({ chats: [{ ...chat, effort, mcp, overseer, autoRun }, ...store.get().chats], activeChatId: chat.id, draftEffort: undefined, draftMcp: undefined, draftOverseer: undefined, draftAutoRun: undefined });
      chatId = chat.id;
      savePcChoice(chatId, store.get().pcMachineId);
      const pc = store.get().pcMachineId;
      if (pc) await api.updateChat(chat.id, { machineId: pc }).catch(showError);
    }
    let attached: Attached[] = [];
    try {
      for (const p of files) attached.push(await api.attach(chatId, p.file));
    } catch (e) {
      // Give the files and the text back: nothing was sent.
      pending = files;
      prompt.value = text;
      undo.reset();
      drawPending();
      autosize();
      showError(e);
      return;
    }
    releaseFiles(files);
    await api.send(chatId, text, store.get().pcMachineId, effort, attached).catch(showError);
  };
  // INPUT-SPEED: the height is measured on an off-screen copy of the text. Setting the box to "auto" and back on
  // every key made the browser lay out the whole message list twice per keystroke (slow, and the caret lagged).
  const probe = document.createElement("div");
  probe.className = "lm-probe";
  probe.setAttribute("aria-hidden", "true");
  prompt.parentElement!.append(probe);
  const autosize = () => {
    probe.style.width = `${prompt.clientWidth}px`;
    probe.textContent = prompt.value.endsWith("\n") || prompt.value === "" ? `${prompt.value} ` : prompt.value;
    const h = `${Math.min(probe.scrollHeight, 200)}px`;
    if (prompt.style.height !== h) prompt.style.height = h;
    syncMirror();
  };
  const syncMirror = attachLiveMarkdown(prompt);
  // UNDO-01: Ctrl+Z / Ctrl+Y work in the message box whatever else wrote to it (draft, dictation, slash command).
  const undo = attachUndo(prompt, () => prompt.dispatchEvent(new Event("input", { bubbles: true })));
  form.addEventListener("submit", (ev) => { ev.preventDefault(); submit(); });
  prompt.addEventListener("input", autosize);
  // DRAFT-PER-CHAT: every chat keeps its own unsent text and files; changing chat swaps them.
  // The text also survives a reload (localStorage); files stay in memory only.
  const drafts = new Map<string, { text: string; files: Pending[] }>();
  const draftSlot = (key: string) => `kk-draft:${key}`;
  let draftKey = store.get().activeChatId ?? "";
  const stashDraft = () => {
    if (prompt.value || pending.length) drafts.set(draftKey, { text: prompt.value, files: pending });
    else drafts.delete(draftKey);
    try {
      if (prompt.value) localStorage.setItem(draftSlot(draftKey), prompt.value);
      else localStorage.removeItem(draftSlot(draftKey));
    } catch { /* storage off or full: the in-memory draft still works */ }
  };
  const loadDraft = () => {
    const d = drafts.get(draftKey);
    let text = d?.text ?? "";
    if (!d) { try { text = localStorage.getItem(draftSlot(draftKey)) ?? ""; } catch { /* off */ } }
    drafts.delete(draftKey);
    try { localStorage.removeItem(draftSlot(draftKey)); } catch { /* off */ }
    prompt.value = text;
    pending = d?.files ?? [];
    drawPending();
    prompt.dispatchEvent(new Event("input", { bubbles: true }));
    undo.reset(); // a chat's draft starts a fresh undo list
  };
  // The swap runs at once where the open chat changes (swapDraft), so text typed right after a switch lands in the
  // right chat; the store listener below only catches a change that came some other way.
  swapDraft = (key: string) => {
    if (key === draftKey) return;
    stashDraft();
    draftKey = key;
    loadDraft();
  };
  store.subscribe((st) => swapDraft?.(st.activeChatId ?? ""));
  window.addEventListener("pagehide", stashDraft);
  if (prompt.value === "") loadDraft();
  // SLASH: the command menu over the message box.
  const slashMenu = $("#slash-menu");
  let slashList: SlashCommand[] = [];
  let slashActive = 0;
  const slashDraw = () => {
    const open = typingSlash(prompt.value);
    slashMenu.hidden = !open;
    if (!open) return;
    slashList = matchSlash(slashCommands(), prompt.value);
    slashActive = Math.min(slashActive, Math.max(0, slashList.length - 1));
    mount(slashMenu, renderSlash(slashList, slashActive));
    slashMenu.querySelector<HTMLElement>('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  };
  const slashPick = (c: SlashCommand | undefined) => {
    if (!c) return;
    slashMenu.hidden = true;
    if (c.fill !== undefined) {
      prompt.value = c.fill;
      prompt.dispatchEvent(new Event("input", { bubbles: true }));
      prompt.focus();
      return;
    }
    prompt.value = "";
    prompt.dispatchEvent(new Event("input", { bubbles: true }));
    c.run?.();
  };
  prompt.addEventListener("input", () => { slashActive = 0; slashDraw(); });
  slashMenu.addEventListener("mousedown", (ev) => ev.preventDefault()); // keep the caret in the box
  slashMenu.addEventListener("click", (ev) => {
    const b = (ev.target as HTMLElement).closest<HTMLElement>(".slash-item");
    if (b) slashPick(slashList[Number(b.dataset.idx)]);
  });
  prompt.addEventListener("blur", () => { slashMenu.hidden = true; });
  prompt.addEventListener("keydown", (ev) => {
    if (!slashMenu.hidden && slashList.length) {
      if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
        ev.preventDefault();
        slashActive = (slashActive + (ev.key === "ArrowDown" ? 1 : slashList.length - 1)) % slashList.length;
        slashDraw();
        return;
      }
      if ((ev.key === "Enter" && !ev.shiftKey && !ev.isComposing) || ev.key === "Tab") {
        ev.preventDefault();
        slashPick(slashList[slashActive]);
        return;
      }
    }
    if (!slashMenu.hidden && ev.key === "Escape") { ev.preventDefault(); slashMenu.hidden = true; return; }
    if (ev.key === "Enter" && !ev.shiftKey && !ev.isComposing) { ev.preventDefault(); submit(); }
  });
  // CHAT-08: the paperclip, pasted files and files dropped on the composer.
  const input = $("#attach-input") as HTMLInputElement;
  // ATTACH-MENU: files, a photo (phone camera), a screenshot or the clipboard.
  const camera = $("#attach-camera") as HTMLInputElement;
  const attachBtn = $("#attach-btn");
  const attachMenu = $("#attach-menu");
  if (!navigator.mediaDevices?.getDisplayMedia) attachMenu.querySelector<HTMLElement>('[data-attach="screenshot"]')!.hidden = true;
  if (!navigator.clipboard?.read) attachMenu.querySelector<HTMLElement>('[data-attach="clipboard"]')!.hidden = true;
  const menuOpen = (open: boolean) => {
    attachMenu.hidden = !open;
    attachBtn.setAttribute("aria-expanded", String(open));
    if (open) attachMenu.querySelector<HTMLElement>("button:not([hidden])")?.focus();
  };
  attachBtn.addEventListener("click", () => menuOpen(attachMenu.hidden !== false));
  document.addEventListener("click", (ev) => { if (!attachMenu.hidden && !(ev.target as HTMLElement).closest(".attach-wrap")) menuOpen(false); });
  attachMenu.addEventListener("keydown", (ev) => {
    const items = [...attachMenu.querySelectorAll<HTMLElement>("button:not([hidden])")];
    const i = items.indexOf(document.activeElement as HTMLElement);
    if (ev.key === "Escape") { menuOpen(false); attachBtn.focus(); }
    else if (ev.key === "ArrowDown" || ev.key === "ArrowUp") { ev.preventDefault(); items[(i + (ev.key === "ArrowDown" ? 1 : items.length - 1)) % items.length]?.focus(); }
  });
  attachMenu.addEventListener("click", (ev) => {
    const kind = (ev.target as HTMLElement).closest<HTMLElement>("[data-attach]")?.dataset.attach;
    if (!kind) return;
    menuOpen(false);
    if (kind === "files") input.click();
    else if (kind === "camera") camera.click();
    else if (kind === "screenshot") void screenshot().then((f) => { if (f) addPicked([f]); }, (e) => { if ((e as Error).name !== "NotAllowedError") showError(e); });
    else if (kind === "clipboard") void fromClipboard().then(({ files, text }) => {
      if (files.length) addPicked(files);
      if (text) addText(text);
      if (!files.length && !text) showError(new Error("The clipboard is empty, or holds nothing that can be attached."));
    }, () => showError(new Error("The browser did not allow reading the clipboard. Paste with Ctrl+V instead.")));
    prompt.focus();
  });
  camera.addEventListener("change", () => { addPicked([...(camera.files ?? [])]); camera.value = ""; });
  // PASTE-LOG: long pasted text (logs, tracebacks) becomes an attached text file, as in Claude's apps,
  // so the message stays short and the text reaches the model exactly as it was.
  const addText = (text: string) => {
    if (text.length < LONG_PASTE && text.split("\n").length < LONG_PASTE_LINES) {
      prompt.setRangeText(text, prompt.selectionStart, prompt.selectionEnd, "end");
      prompt.dispatchEvent(new Event("input", { bubbles: true }));
      return;
    }
    const n = pending.filter((p) => p.file.name.startsWith("pasted-text")).length + 1;
    addPicked([new File([text], `pasted-text-${n}.txt`, { type: "text/plain" })]);
  };
  input.addEventListener("change", () => { addPicked([...(input.files ?? [])]); input.value = ""; });
  $("#attach-row").addEventListener("click", (ev) => {
    const x = (ev.target as HTMLElement).closest<HTMLElement>('[data-action="attach-remove"]');
    if (!x) return;
    const [gone] = pending.splice(Number(x.dataset.idx), 1);
    if (gone) releaseFiles([gone]);
    drawPending();
    prompt.focus();
  });
  prompt.addEventListener("paste", (ev) => {
    const files = [...(ev.clipboardData?.files ?? [])];
    if (files.length === 0) {
      const text = ev.clipboardData?.getData("text/plain") ?? "";
      if (text.length < LONG_PASTE && text.split("\n").length < LONG_PASTE_LINES) return; // short text pastes as usual
      ev.preventDefault();
      addText(text);
      return;
    }
    ev.preventDefault();
    addPicked(files);
  });
  // DROP-ANYWHERE: a file dragged over the window shows a dashed drop square with an upload icon;
  // dropping it anywhere attaches it (the browser would otherwise open the file and leave the chat).
  const hasFiles = (ev: DragEvent) => !!ev.dataTransfer && [...ev.dataTransfer.types].includes("Files");
  const overlay = document.createElement("div");
  overlay.className = "drop-overlay";
  overlay.hidden = true;
  overlay.setAttribute("aria-hidden", "true");
  mount(overlay, html`<div class="drop-box">${icon("upload")}<span>Drop files to attach</span></div>`);
  document.body.append(overlay);
  let dragDepth = 0;
  const hideDrop = () => { dragDepth = 0; overlay.hidden = true; };
  // A native file input handles its own drops (e.g. a logo picker): leave those alone.
  const ownDrop = (ev: DragEvent) => !!(ev.target as HTMLElement | null)?.closest?.('input[type="file"]');
  document.addEventListener("dragenter", (ev) => { if (hasFiles(ev) && !ownDrop(ev)) { dragDepth++; overlay.hidden = false; } });
  document.addEventListener("dragover", (ev) => { if (hasFiles(ev) && !ownDrop(ev)) ev.preventDefault(); });
  document.addEventListener("dragleave", (ev) => { if (hasFiles(ev) && --dragDepth <= 0) hideDrop(); });
  document.addEventListener("dragend", hideDrop);
  document.addEventListener("drop", (ev) => {
    if (!hasFiles(ev) || ownDrop(ev)) return;
    ev.preventDefault();
    hideDrop();
    addPicked([...(ev.dataTransfer?.files ?? [])]);
  });
}

/** "system" follows the device; otherwise force light or dark. */
function applyTheme(theme: ThemeChoice): void {
  if (theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
}

function adminMessage(text: string, error = false): void {
  const el = document.getElementById("admin-msg");
  if (!el) return;
  el.textContent = text;
  el.classList.toggle("error", error);
}

async function saveAdmin(form: HTMLFormElement): Promise<void> {
  const f = new FormData(form);
  const v = (k: string) => String(f.get(k) ?? "").trim();
  const settings: AdminSettings = {
    appName: v("appName"), smtpHost: v("smtpHost"), smtpPort: Number(v("smtpPort")) || 587,
    smtpTls: v("smtpTls") as AdminSettings["smtpTls"], smtpUser: v("smtpUser"), smtpFrom: v("smtpFrom"), smtpReplyTo: v("smtpReplyTo"),
    colorBrand: v("colorBrand"), colorLinkDark: v("colorLinkDark"), colorLinkLight: v("colorLinkLight"), colorAccent: v("colorAccent"),
  };
  adminMessage("Saving…");
  try {
    const saved = await api.saveAdmin(settings);
    const s = store.get();
    store.set({ admin: { settings: saved, smtpPasswordSet: s.admin?.smtpPasswordSet ?? false } });
    if (s.server) store.set({ server: { ...s.server, name: saved.appName } });
    // Reload the colours from the server.
    const link = document.getElementById("theme-css") as HTMLLinkElement | null;
    if (link) link.href = `api/theme.css?v=${Date.now()}`;
    requestAnimationFrame(() => adminMessage("Saved."));
    toastOk("Settings saved");
  } catch (e) {
    adminMessage(e instanceof Error ? e.message : String(e), true);
  }
}

async function saveTask(id: string, change: { title?: string; description?: string; state?: TaskState }): Promise<void> {
  const before = store.get().tasks;
  store.set({ tasks: before.map((x) => (x.id === id ? { ...x, ...change } : x)), editingTaskId: undefined, openTaskId: id });
  try {
    const t = await api.updateTask(id, change);
    store.set({ tasks: store.get().tasks.map((x) => (x.id === id ? { ...x, ...t } : x)) });
  } catch (e) {
    store.set({ tasks: before });
    showError(e);
  }
}

async function submitTask(form: HTMLFormElement): Promise<void> {
  const f = new FormData(form);
  const title = String(f.get("title") ?? "").trim();
  const description = composeDescription({ goal: String(f.get("goal") ?? ""), steps: String(f.get("steps") ?? ""),
    done: String(f.get("done") ?? ""), notes: String(f.get("notes") ?? "") });
  const state = String(f.get("state") ?? "queued") as TaskState;
  // KG-01: the tree fields (a goal has no parent; "" = top level).
  const kind = String(f.get("kind") ?? "task") as TaskKind;
  const tree = { kind, parentId: kind === "goal" ? "" : String(f.get("parent") ?? ""), dependsOn: f.getAll("deps").map(String) };
  const msg = form.querySelector("#task-msg");
  try {
    if (form.dataset.id) {
      const t = await api.updateTask(form.dataset.id, { title, description, state, ...tree });
      store.set({ tasks: store.get().tasks.map((x) => (x.id === t.id ? { ...x, ...t } : x)), editingTaskId: undefined, openTaskId: t.id });
    } else {
      const t = await api.createTask({ projectId: form.dataset.project ?? "", title, description, state, chatId: store.get().activeChatId, ...tree });
      store.set({ tasks: [...store.get().tasks, t], editingTaskId: undefined, openTaskId: t.id });
    }
  } catch (e) {
    if (msg) msg.textContent = e instanceof Error ? e.message : String(e);
  }
}

async function moveTask(id: string, dir: number): Promise<void> {
  const s = store.get();
  const t = s.tasks.find((x) => x.id === id);
  if (!t) return;
  const ids = s.tasks.filter((x) => x.projectId === t.projectId)
    .sort((a, b) => (a.position ?? 0) - (b.position ?? 0)).map((x) => x.id);
  const i = ids.indexOf(id), j = i + dir;
  if (i < 0 || j < 0 || j >= ids.length) return;
  [ids[i], ids[j]] = [ids[j], ids[i]];
  const before = s.tasks;
  const pos = new Map(ids.map((x, k) => [x, k]));
  store.set({ tasks: before.map((x) => (pos.has(x.id) ? { ...x, position: pos.get(x.id) } : x)) });
  try {
    await api.reorderTasks(t.projectId, ids);
  } catch (e) {
    store.set({ tasks: before });
    showError(e);
  }
}

/** Grants per paired machine and the access history. */
async function loadAccess(): Promise<void> {
  try {
    const machines = store.get().machines.filter((m) => m.id !== "server");
    const lists = await Promise.all(machines.map((m) => api.listGrants(m.id)));
    const grants = Object.fromEntries(machines.map((m, i) => [m.id, lists[i]]));
    store.set({ grants, accessHistory: await api.accessHistory() });
  } catch (e) { showError(e); }
}

// PROJECT-SHARING: the owner removes a member, a member leaves. The member chip (or, for the person leaving, the whole project) goes at once; a refused change is put back.
async function removeMember(projectId: string, userId: string): Promise<void> {
  const s = store.get();
  const before = { projects: s.projects, overviews: s.overviews, activeProjectId: s.activeProjectId };
  const o = s.overviews[projectId];
  const leaving = o?.members.find((m) => m.userId === userId)?.you ?? false;
  if (leaving) {
    store.set({ projects: s.projects.filter((p) => p.id !== projectId), activeProjectId: s.activeProjectId === projectId ? undefined : s.activeProjectId });
  } else if (o) {
    store.set({ overviews: { ...s.overviews, [projectId]: { ...o, members: o.members.filter((m) => m.userId !== userId) } } });
  }
  try {
    await api.removeMember(projectId, userId);
  } catch (e) {
    store.set(before);
    showError(e);
  }
}

// PROJECT-SHARING: in a chat of a project shared with you the composer is read-only (the server refuses writes anyway).
function applyComposerAccess(s: AppState): void {
  const chat = s.chats.find((c) => c.id === s.activeChatId);
  const project = chat?.projectId ? s.projects.find((p) => p.id === chat.projectId) : undefined;
  const readOnly = !!project && !!project.role && project.role !== "owner";
  const form = document.getElementById("composer");
  const prompt = document.getElementById("prompt") as HTMLTextAreaElement | null;
  if (!form || !prompt) return;
  prompt.disabled = readOnly;
  form.classList.toggle("read-only", readOnly);
  document.getElementById("msg-list")?.classList.toggle("read-only", readOnly); // MSG-ACT: no Edit or Regenerate
  const note = form.querySelector<HTMLElement>(".composer-readonly");
  if (note) note.hidden = !readOnly;
  const stopBtn = document.getElementById("stop-chat");
  // STOP-01: Stop shows whenever the chat is working: a reply streaming, a step running or waiting for approval,
  // or the last message is still the user's (the model is thinking). Before, only a streaming reply showed it.
  const working = s.messages.some((m) => m.streaming)
    || s.pcActions.some((a) => a.state === "pending" || a.state === "granting" || a.state === "running")
    || (s.messages.length > 0 && s.messages[s.messages.length - 1].author === "user");
  if (stopBtn) stopBtn.hidden = !working;
}

// PROJ-ARCHIVE: the project leaves (or rejoins) the list in the same frame, then the server is told;
// on an error it comes back and a toast says why. Archiving shows "Archived <name> · Undo" for about 6 s.
let archiveToast: HTMLElement | undefined;
async function archiveProject(id: string, on: boolean): Promise<void> {
  const before = store.get().projects;
  const p = before.find((x) => x.id === id);
  if (!p) return;
  archiveToast?.remove();
  store.set({ projectMenuId: undefined, projects: before.map((x) => x.id === id ? { ...x, archivedAt: on ? (x.archivedAt ?? new Date().toISOString()) : null } : x) });
  if (on) {
    const toast = document.createElement("div");
    toast.className = "toast project-undo";
    toast.setAttribute("role", "status");
    const text = document.createElement("span");
    text.textContent = `Archived ${p.name}`;
    const undo = document.createElement("button");
    undo.type = "button";
    undo.className = "btn small";
    undo.textContent = "Undo";
    undo.addEventListener("click", () => void archiveProject(id, false));
    toast.append(text, undo);
    mountToast(toast);
    archiveToast = toast;
    setTimeout(() => {
      toast.remove();
      if (archiveToast === toast) archiveToast = undefined;
    }, 6000);
  }
  try {
    await api.setProjectSettings(id, { archived: on });
  } catch (e) {
    archiveToast?.remove();
    archiveToast = undefined;
    store.set({ projects: store.get().projects.map((x) => x.id === id ? { ...x, archivedAt: p.archivedAt } : x) });
    showError(e);
  }
}

/** The emoji you gave a message. */
const myReactions = (messageId: string): string[] => (store.get().reactions[messageId] ?? []).filter((r) => r.mine).map((r) => r.emoji);

/** Puts text on the clipboard and says so. */
function copyNote(text: string): void {
  void navigator.clipboard.writeText(text).then(() => toastOk(t("msgCopied"), 1500), showError);
}

// EXPORT-01: saves the open chat (its messages, reactions and the run report) as a JSON file. A webview may not follow a
// download, so the toast that confirms it also offers the same JSON on the clipboard.
async function exportChat(): Promise<void> {
  const s = store.get();
  const chat = s.chats.find((c) => c.id === s.activeChatId);
  if (!chat) return;
  const report = await api.chatReport(chat.id).catch(() => null);
  const now = new Date();
  const json = JSON.stringify(buildExport({
    chat: { id: chat.id, title: chat.title, project: s.projects.find((p) => p.id === chat.projectId)?.name },
    messages: s.messages, reactions: s.reactions, report, now,
  }), null, 2);
  const name = exportName(chat.title, now);
  saveText(json, name, "application/json");
  const toast = document.createElement("div");
  toast.className = "toast ok export-toast";
  toast.setAttribute("role", "status");
  const text = document.createElement("span");
  text.textContent = `${t("exported")}: ${name}`;
  const copy = document.createElement("button");
  copy.type = "button";
  copy.className = "btn small";
  copy.textContent = "Copy JSON";
  copy.title = "Nothing in your downloads? Put the same JSON on the clipboard.";
  copy.addEventListener("click", () => void navigator.clipboard.writeText(json).then(() => { copy.textContent = "Copied"; }, showError));
  toast.append(text, copy);
  mountToast(toast);
  setTimeout(() => toast.remove(), 9000);
}

async function changeChat(id: string, change: { title?: string; pinned?: boolean; archived?: boolean; projectId?: string; effort?: Effort }): Promise<void> {
  const before = store.get().chats;
  store.set({
    chatMenuId: undefined,
    chats: before.flatMap((c) => (c.id !== id ? [c] : change.archived ? [] : [{ ...c, ...change }])),
  });
  if (change.archived && store.get().activeChatId === id) { swapDraft?.(""); forgetDraft(id); store.set({ activeChatId: undefined, messages: [] }); }
  try {
    await api.updateChat(id, change);
  } catch (e) {
    store.set({ chats: before });
    showError(e);
  }
}

async function removeChat(id: string): Promise<void> {
  const before = store.get().chats;
  store.set({ chatMenuId: undefined, chats: before.filter((c) => c.id !== id) });
  if (store.get().activeChatId === id) { swapDraft?.(""); forgetDraft(id); store.set({ activeChatId: undefined, messages: [] }); }
  try {
    await api.deleteChat(id);
  } catch (e) {
    store.set({ chats: before });
    showError(e);
  }
}

// AGENTS-01: the agents working now. Loaded at the start, on every "agents" or "tasks" change, and every 5 s
// (a missed event, and the time on each card); the number on the tab follows.
async function loadAgents(): Promise<void> {
  try {
    const agents = await api.listAgents();
    // A card that is "stopping" is drawn again on every check, so it can offer "Check again" once it has waited a while.
    if (JSON.stringify(agents) !== JSON.stringify(store.get().agents) || agents.some((a) => a.state === "stopping")) store.set({ agents });
  } catch { /* the next change or the timer tries again */ }
}
window.setInterval(() => { if (document.visibilityState === "visible" && store.get().server) void loadAgents(); }, 5000);

// On a phone the right pane's tab row scrolls sideways: keep the selected tab in view, also when
// the window gets narrower (a phone turned, a desktop window resized) without a re-render.
function showSelectedTab(): void {
  const tabRow = document.querySelector<HTMLElement>("#right .pane-head > .tabs");
  const selected = tabRow?.querySelector<HTMLElement>('[aria-selected="true"]');
  if (!tabRow || !selected || tabRow.scrollWidth <= tabRow.clientWidth) return;
  const [row, tab] = [tabRow.getBoundingClientRect(), selected.getBoundingClientRect()];
  if (tab.right > row.right) tabRow.scrollLeft += tab.right - row.right;
  else if (tab.left < row.left) tabRow.scrollLeft -= row.left - tab.left;
}
window.addEventListener("resize", showSelectedTab, { passive: true });

// FACTS: what the Facts tab shows: the open chat (with its project's facts), else the pane's project.
function factsKey(s: AppState): string | undefined {
  if (s.activeChatId) return `chat:${s.activeChatId}`;
  const p = paneProject(s);
  return p ? `project:${p.id}` : undefined;
}
let factsLoading: string | undefined;
async function loadFacts(key: string | undefined, quiet = false): Promise<void> {
  if (!key) {
    store.set({ facts: undefined, factsKey: undefined });
    return;
  }
  factsLoading = key;
  const [kind, id] = [key.slice(0, key.indexOf(":")), key.slice(key.indexOf(":") + 1)];
  try {
    const facts = await api.listFacts(kind === "chat" ? { chatId: id } : { projectId: id });
    if (factsKey(store.get()) === key) store.set({ facts, factsKey: key });
  } catch (e) {
    // Marked as loaded (empty), so a failing list is not asked for again on every render.
    if (factsKey(store.get()) === key) store.set({ facts: undefined, factsKey: key });
    if (!quiet) showError(e);
  } finally {
    if (factsLoading === key) factsLoading = undefined;
  }
}
async function submitFact(form: HTMLFormElement): Promise<void> {
  const field = (n: string) => (form.elements.namedItem(n) as HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement).value;
  const kind = field("kind") as import("./api/types").FactKind;
  const s = store.get();
  const button = form.querySelector<HTMLButtonElement>('button[type="submit"]');
  if (button) button.disabled = true;
  try {
    if (form.classList.contains("fact-edit")) {
      await api.updateFact(form.dataset.id ?? "", { key: field("key"), value: field("value"), kind });
      store.set({ editingFactId: undefined });
    } else {
      const scope = form.dataset.scope === "project" ? "project" : "chat";
      await api.addFact({ scope, projectId: s.facts?.projectId ?? undefined, chatId: s.facts?.chatId ?? undefined, key: field("key"), value: field("value"), kind });
      form.reset();
      for (const f of form.querySelectorAll<HTMLElement>("[data-edited]")) delete f.dataset.edited;
    }
    // Shown at once; the "changed" event refreshes other tabs and people.
    await loadFacts(factsKey(store.get()), true);
  } catch (e) {
    showError(e);
  } finally {
    if (button) button.disabled = false;
  }
}
// FACTS: a deleted fact disappears at once and is deleted for real after 6 s unless Undo is pressed.
let factPending: { id: string; timer: number; toast: HTMLElement } | undefined;
function factDeleteLater(id: string): void {
  if (!id) return;
  factFlush();
  const f = [...(store.get().facts?.project ?? []), ...(store.get().facts?.chat ?? [])].find((x) => x.id === id);
  store.set({ factsHidden: [...store.get().factsHidden, id] });
  const toast = document.createElement("div");
  toast.className = "toast fact-undo";
  toast.setAttribute("role", "status");
  const text = document.createElement("span");
  text.textContent = `Deleted "${f?.key ?? "fact"}".`;
  const undo = document.createElement("button");
  undo.type = "button";
  undo.className = "btn small";
  undo.textContent = "Undo";
  undo.addEventListener("click", () => {
    if (factPending?.toast !== toast) return;
    clearTimeout(factPending.timer);
    factPending = undefined;
    toast.remove();
    store.set({ factsHidden: store.get().factsHidden.filter((x) => x !== id) });
  });
  toast.append(text, undo);
  mountToast(toast);
  factPending = { id, toast, timer: window.setTimeout(factFlush, 6_000) };
}
function factFlush(): void {
  const p = factPending;
  if (!p) return;
  factPending = undefined;
  clearTimeout(p.timer);
  p.toast.remove();
  api.deleteFact(p.id)
    .then(() => loadFacts(factsKey(store.get()), true))
    .catch((e) => {
      store.set({ factsHidden: store.get().factsHidden.filter((x) => x !== p.id) });
      showError(e);
    });
}
window.addEventListener("pagehide", factFlush);

// STU-D1: hide the runs at once, delete them for real after 10 seconds unless Undo is pressed.
// Leaving the page sends the pending delete right away.
let studioPending: { ids: string[]; timer: number; toast: HTMLElement } | undefined;
function studioDeleteLater(ids: string[]): void {
  ids = ids.filter(Boolean);
  if (!ids.length) return;
  studioFlush();
  store.set({ studioHidden: [...store.get().studioHidden, ...ids], studioPicked: [] });
  const toast = document.createElement("div");
  toast.className = "toast studio-undo";
  toast.setAttribute("role", "status");
  const text = document.createElement("span");
  text.textContent = ids.length === 1 ? "Result deleted." : `${ids.length} results deleted.`;
  const undo = document.createElement("button");
  undo.type = "button";
  undo.className = "btn small";
  undo.textContent = "Undo";
  undo.addEventListener("click", () => {
    if (studioPending?.toast !== toast) return;
    clearTimeout(studioPending.timer);
    studioPending = undefined;
    toast.remove();
    store.set({ studioHidden: store.get().studioHidden.filter((x) => !ids.includes(x)) });
  });
  toast.append(text, undo);
  mountToast(toast);
  studioPending = { ids, toast, timer: window.setTimeout(studioFlush, 10_000) };
}
function studioFlush(): void {
  const p = studioPending;
  if (!p) return;
  studioPending = undefined;
  clearTimeout(p.timer);
  p.toast.remove();
  api.studioDelete(p.ids)
    .then(async (r) => {
      if (r.skipped.length) showError(new Error(r.skipped.length === 1 ? "One result could not be deleted: it is still being made." : `${r.skipped.length} results could not be deleted: they are still being made.`));
      store.set({ studioRuns: await api.studioMine(), studioHidden: store.get().studioHidden.filter((x) => !p.ids.includes(x)) });
    })
    .catch((e) => {
      store.set({ studioHidden: store.get().studioHidden.filter((x) => !p.ids.includes(x)) });
      showError(e);
    });
}
window.addEventListener("pagehide", studioFlush);

function showError(e: unknown): void {
  toastError(e instanceof Error ? e.message : String(e));
}

/** PASTE-LOG: a paste this long (characters or lines) goes in as a text file. */
const LONG_PASTE = 2500;
const LONG_PASTE_LINES = 40;

/** ATTACH-MENU: one frame of a window or screen the user picks, as a PNG. */
async function screenshot(): Promise<File | undefined> {
  const stream = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: false });
  try {
    const video = document.createElement("video");
    video.muted = true;
    video.srcObject = stream;
    await video.play();
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    const canvas = document.createElement("canvas");
    canvas.width = video.videoWidth;
    canvas.height = video.videoHeight;
    canvas.getContext("2d")?.drawImage(video, 0, 0);
    const blob = await new Promise<Blob | null>((r) => canvas.toBlob(r, "image/png"));
    const stamp = new Date().toISOString().slice(0, 19).replace(/[:T]/g, "-");
    return blob ? new File([blob], `screenshot-${stamp}.png`, { type: "image/png" }) : undefined;
  } finally {
    stream.getTracks().forEach((t) => t.stop());
  }
}

/** ATTACH-MENU: pictures and text on the clipboard (the browser asks for permission once). */
async function fromClipboard(): Promise<{ files: File[]; text: string }> {
  const files: File[] = [];
  let text = "";
  for (const item of await navigator.clipboard.read()) {
    const pic = item.types.find((t) => /^image\/(png|jpeg|webp)$/.test(t));
    if (pic) {
      const blob = await item.getType(pic);
      files.push(new File([blob], `clipboard-${files.length + 1}.${pic === "image/jpeg" ? "jpg" : pic.slice(6)}`, { type: pic }));
    } else if (item.types.includes("text/plain")) {
      text += await (await item.getType("text/plain")).text();
    }
  }
  return { files, text };
}

/** SLASH: runs an existing button's action, as if it was clicked (same code, same checks). */
function act(action: string, data: Record<string, string> = {}): void {
  const b = document.createElement("button");
  b.type = "button";
  b.hidden = true;
  b.dataset.action = action;
  Object.assign(b.dataset, data);
  $(".shell").append(b);
  b.click();
  b.remove();
}

/** SLASH: the commands, built for this moment (the computers paired now, this chat's switches). */
function slashCommands(): SlashCommand[] {
  const s = store.get();
  const chat = s.chats.find((c) => c.id === s.activeChatId);
  const pick = (id: string) => {
    const sel = document.getElementById("pc-machine") as HTMLSelectElement | null;
    if (!sel) return;
    sel.value = id;
    sel.dispatchEvent(new Event("change", { bubbles: true }));
  };
  const on = (v: boolean | undefined) => (v ? "on, switch it off" : "off, switch it on");
  const list: SlashCommand[] = [
    { name: "new", hint: "Start a new chat", run: () => act("new-chat", s.activeProjectId ? { project: s.activeProjectId } : {}) },
    ...s.machines.filter((m) => m.id !== "server").map((m) => ({ name: `computer ${m.name.toLowerCase()}`, hint: `Work on ${m.name}${m.online ? "" : " (offline)"}`, run: () => pick(m.id) })),
    { name: "computer none", hint: "Just chat, no computer", run: () => pick("") },
    ...(["auto", "low", "medium", "high"] as const).map((e) => ({ name: `effort ${e}`, hint: `How hard the models work: ${e}`, run: () => act("effort-set", { effort: e }) })),
    { name: "auto", hint: `Automatic mode (steps run without asking) is ${on(chat ? chat.autoRun : s.draftAutoRun)}`, run: () => act("autorun-toggle") },
    { name: "overseer", hint: `The Overseer in this chat is ${on(chat ? chat.overseer : s.draftOverseer)}`, run: () => act("overseer-toggle") },
    ...(s.mcpServers.includes("Web") ? [{ name: "web", hint: `Web search is ${on(((chat ? chat.mcp : s.draftMcp) ?? []).includes("Web"))}`, run: () => act("mcp-toggle", { name: "Web" }) }] : []),
    { name: "attach", hint: "Add files or pictures", run: () => (document.getElementById("attach-input") as HTMLInputElement | null)?.click() },
    { name: "screenshot", hint: "Attach a screenshot of a window or screen", run: () => document.querySelector<HTMLElement>('#attach-menu [data-attach="screenshot"]')?.click() },
    { name: "voice", hint: "Start recording (click the microphone to stop)", run: () => document.getElementById("voice-mic")?.click() },
    { name: "compact", hint: "Summarise the chat so far to free context", run: () => act("context-compact") },
    { name: "facts", hint: "Open the facts this chat remembers", run: () => act("open-facts") },
    { name: "tasks", hint: "Open the Tasks pane", run: () => act("tab", { tab: "tasks" }) },
    { name: "access", hint: "Open what Kompanion may do on your computers", run: () => act("tab", { tab: "access" }) },
    { name: "stop", hint: "Stop the reply being written", run: () => act("stop-chat") },
    { name: "plan", hint: "Ask for a step-by-step plan first", fill: "Make a step-by-step plan first, wait for my OK, then do it: " },
    { name: "fix", hint: "Find and fix a bug", fill: "Find the cause of this and fix it, then check the fix works: " },
    { name: "review", hint: "Review code or a change", fill: "Review this for bugs, security and simplifications; list the findings first: " },
    { name: "explain", hint: "Explain something simply", fill: "Explain simply, with an example: " },
    { name: "summarize", hint: "Summarise the chat so far in a few lines", fill: "Summarise this chat so far in a few lines: what was decided and what is still open." },
  ];
  return list;
}
