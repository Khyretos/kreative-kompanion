import { loadVoicePrefs } from "./core/voice";
import { Store } from "./core/store";
import type { NotificationPrefs, AdminSettings, ThemeChoice, DaySummary, MachineStats, Chat, Effort, FactsView, Message, ModelProvider, Project, RoleAssignment, Server, Task, ChatContext } from "./api/types";

export interface AppState {
  server?: Server;
  userName?: string; // signed-in user
  isAdmin: boolean;
  solo: boolean; // SOLO-01: this server has no accounts
  isAdult: boolean; // STU-01c: the adult-content right (Studio ratings)
  mcpInfo: Record<string, string>; // UI-02: description per tool server
  mcpServers: string[]; // CHAT-01: tool servers a chat can turn on
  draftMcp?: string[]; // CHAT-01: tools picked before a new chat exists
  draftOverseer?: boolean; // OVR-01: Overseer picked before a new chat exists
  draftAutoRun?: boolean; // AUTO-01: automatic mode picked before a new chat exists
  maxUploadMb: number; // CHAT-09: the largest attachment in MB (0 = no limit), saved per user
  maxSteps: number; // AUTO-01: tool steps one request may take (0 = no limit, else 1-100), saved per user
  explain: import("./api/types").ExplainPrefs; // CMD-01: "Explain running actions", saved per user
  mcpOwn?: { servers: import("./api/types").McpServer[]; http: boolean; secretDirs: string[] }; // MCP-ADD: the user's own MCP servers
  customProviders?: { providers: import("./api/types").CustomProvider[]; secretDirs: string[] }; // PROV-UI: admins only
  providerForm?: import("./api/types").ProviderDraft; // PROV-UI: the provider being added or changed
  providerFormError?: string;
  newProjectOpen?: boolean; // PROV-UI: the sidebar's New project form
  newProjectError?: string;
  overseer: import("./api/types").OverseerPrefs; // OVR-01
  toolsMenuOpen?: boolean;
  about?: { version: string; sourceUrl: string }; // Settings, About: this Kompanion's version and where its source is (AGPL)
  machineName?: string; // HOST-01: the server's own computer, for "This server's computer" in Pair
  grants: Record<string, import("./views/access").GrantView[]>; // per paired machine
  accessHistory: import("./views/access").AccessEvent[];
  logoVersion?: string | null;
  notifications?: NotificationPrefs; // loaded when Settings opens
  windshiftWarning?: string | null;
  windshift?: string; // "connected" | "not configured" (set in the server's compose file only)
  features: import("./api/types").Features; // areas on in the server's [features]
  theme: ThemeChoice;
  machinesRefresh: number; // seconds between Machines updates; 1 = live
  gpuOpen: Set<string>; // GPU panels expanded (this session)
  gpuPins: string[]; // pinned GPU bars, saved per user
  pcMachineId?: string; // the computer picked in the composer: answers may use its tools
  pcActions: import("./api/client").PcAction[]; // approval cards of the open chat
  lessons: import("./api/client").Lesson[]; // lessons proposed in the open chat (the project thread)
  pairing?: { code: string; expiresAt: string; name: string }; // the one-line install command, until done
  admin?: { settings: AdminSettings; smtpPasswordSet: boolean; smtpFromEnv?: import("./api/types").SmtpFromEnv | null }; // loaded when an admin opens settings
  webPush?: "on" | "off" | "denied" | "unsupported"; // NOTIFY: push in this browser
  tasksOverviewOpen?: boolean; // TASK-OVERVIEW: the running-tasks panel
  tasksOverviewFilter?: "running" | "needs" | "done" | "all"; // COMPACT-UI: which list it shows
  tasksOverviewTaskId?: string; // the task whose live trace the panel shows
  tasksOverviewTrace?: import("./api/types").RunTrace;
  tasksOverviewTraceError?: string;
  projects: Project[];
  chats: Chat[];
  activeChatId?: string;
  messages: Message[]; // messages of the active chat
  tasks: Task[];
  providers: ModelProvider[];
  roles: RoleAssignment[];
  machines: MachineStats[];
  today?: DaySummary;
  rightTab: "tasks" | "activity" | "facts" | "agents";
  devicesTab: "machines" | "access"; // LOOK-01: the Devices page: the computers, or what may be done on them
  agents: import("./api/client").AgentInfo[]; // AGENTS-01: what is working now
  activity: import("./views/activity").ActivityItem[];
  activityFilter: import("./views/activity").ActivityFilter;
  openTaskId?: string; // task shown in detail
  taskScope: "project" | "all";
  pane: "main" | "left" | "right"; // which pane is visible on a phone
  section: "chat" | "changes" | "devices" | "assets" | "capabilities" | "studio" | "settings"; // what the middle of the screen shows
  studioTypes?: import("./views/studio").StudioType[]; // STU-01, loaded when the Studio opens
  studioRuns?: import("./views/studio").StudioRun[];
  studioPicked: string[]; // STU-D1: runs selected for "Delete N"
  studioHidden: string[]; // STU-D1: deleted, waiting out the 10-second Undo
  studioSent: Record<string, string[]>; // STU-02b: run id -> project names it was sent to (this session)
  studioForm: import("./views/studio").StudioForm;
  capabilities?: import("./views/capabilities").Capabilities; // loaded when the Capabilities section opens
  knowledge?: import("./views/knowledge").KCollection[]; // CHAT-03b: loaded with the Capabilities section
  knowledgeUploads: Record<string, import("./views/knowledge").KUpload[]>; // files going up, by collection id
  gpuTimeline?: import("./views/gputimeline").TlGpu[]; // M6-04, loaded with Capabilities
  gpuRange: 1 | 24;
  navCollapsed: Set<string>; // NAV-FOLD: sidebar sections the user closed ("pinned", "projects", "chats") or, for the work list, opened ("work-done", "work-waiting", "work-all-…"), remembered on this device
  reactions: import("./api/types").Reactions; // MSG-REACT: the open chat's emoji reactions, by message id
  editingTitle?: boolean; // the open chat's title is being edited in the header
  expandedProjects: Set<string>; // projects open in the sidebar
  allTasksShown: Set<string>; // projects whose sidebar task list shows every task ("N more" pressed)
  voice?: { enabled: boolean; voices: { id: string; label: string }[] }; // what the server offers (W4)
  voicePrefs: import("./core/voice").VoicePrefs; // per device
  recording: "idle" | "recording" | "transcribing"; // the microphone button
  micDevices: import("./core/voice").MicDevice[]; // VOICE-02: microphones to pick from in Settings
  speaking: boolean; // a reply is being read aloud
  runCheck?: { taskId: string; machine: string; path: string; busy: boolean; result?: { state: "ok" | "nogrant" | "missing" | "notfolder" | "noanswer"; path: string; folders?: string[]; files?: number; message?: string } }; // the Run form's folder check
  taskRuns?: { taskId: string; runs: { id: string; startedAt: string; endedAt: string | null; status: string; step: string | null; effort?: string | null; effortPicked?: boolean }[] }; // the open task's W2 runs (report, run id)
  taskCosts?: { taskId: string; cost: import("./api/types").CostLine | null }; // TEN-05, the open task's cost line
  weeklyCosts?: import("./api/types").WeeklyCosts; // TEN-05, shown on the Activity tab
  cardStyle?: import("./core/cardtypes").CardStyle; // card colours and labels per action type (Settings)
  projectAssets: Record<string, import("./views/projectpanel").ProjectAsset[]>; // game projects, loaded when shown
  devSettings: Record<string, import("./api/types").DevSettingsView>; // KG-10, loaded when a game or programming project shows
  overviews: Record<string, import("./api/types").ProjectOverview>; // PROJ-OVERVIEW: loaded when a project's Tasks pane shows
  overviewEditing?: string; // project whose overview edit form is open
  memberError?: { projectId: string; text: string }; // PROJECT-SHARING: why the members row's add form was refused
  overviewMore: Set<string>; // projects whose About shows in full
  overviewActivityAll: Set<string>; // projects whose Recent activity shows 10 entries
  overviewPreview?: string; // the About preview in the edit form (undefined: no preview)
  overviewOpen: Record<string, boolean>; // "projectId:section" -> expanded, over the default
  taskFilter: string; // the task list's live search
  collapsedGroups: Set<string>; // task list groups the user closed ("Finished"), remembered on this device
  assetPick: { project: string; q: string; items: import("./views/projectpanel").PickResult[]; busy: boolean }; // the picker
  activeProjectId?: string; // project picked in the sidebar (tasks pane, new chats)
  paneProjectId?: string; // PROJ-OVERVIEW: the project the Tasks pane shows after a sidebar click; cleared when a chat opens
  chatMenuId?: string; // chat whose options menu is open
  projectMenuId?: string; // PROJ-ARCHIVE: project whose options menu is open
  showArchived?: boolean; // PROJ-ARCHIVE: archived projects shown in the sidebar, remembered on this device
  movingChatId?: string; // chat whose "Move to project" list is open
  effortMenuOpen?: boolean; // the composer's effort menu (EF-01)
  effortModelsOpen?: boolean; // EFF-02: the model list inside that menu
  facts?: FactsView; // FACTS: the Facts tab's list (for factsKey)
  factsKey?: string; // "chat:<id>" or "project:<id>": what `facts` was loaded for
  factsQuery: string; // the Facts tab's search
  editingFactId?: string; // the fact being edited in place
  factsHidden: string[]; // deleted facts waiting for Undo
  chatContext?: ChatContext; // CTX-01: the open chat's context meter
  contextOpen?: boolean; // CTX-01: the meter's details are open
  compacting?: boolean; // CTX-01: "Summarise now" is running
  contextSummaryOpen?: boolean; // CTX-01: the summary in the meter's details is open (kept across re-renders)
  draftEffort?: Effort; // effort picked before the chat exists
  renamingChatId?: string; // chat being renamed in place
  editingTaskId?: string; // task open in the editor ("new" for a new one)
}

export const store = new Store<AppState>({
  projects: [],
  knowledgeUploads: {},
  chats: [],
  messages: [],
  tasks: [],
  providers: [],
  roles: [],
  machines: [],
  rightTab: "tasks",
  devicesTab: "machines",
  agents: [],
  taskScope: "project",
  studioPicked: [],
  studioHidden: [],
  studioSent: {},
  mcpInfo: {},
  mcpServers: [],
  overseer: { name: "Overseer", interject: false },
  maxSteps: 10,
  maxUploadMb: 0,
  explain: { on: false, verbose: false },
  pane: "main",
  section: "chat",
  studioForm: { type: "", size: "", count: 1, busy: false },
  gpuRange: 1,
  navCollapsed: (() => { try { return new Set<string>(JSON.parse(localStorage.getItem("kk-nav-collapsed") ?? "[]")); } catch { return new Set<string>(); } })(),
  reactions: {},
  expandedProjects: new Set(),
  allTasksShown: new Set(),
  taskFilter: "",
  pcMachineId: loadPcChoice(undefined),
  showArchived: (() => { try { return localStorage.getItem("kk-show-archived") === "1"; } catch { return false; } })(),
  collapsedGroups: (() => { try { return new Set<string>(JSON.parse(localStorage.getItem("kk-task-groups") ?? "[]")); } catch { return new Set<string>(); } })(),
  voicePrefs: loadVoicePrefs(),
  recording: "idle",
  micDevices: [],
  speaking: false,
  projectAssets: {},
  devSettings: {},
  overviews: {},
  overviewMore: new Set(),
  overviewActivityAll: new Set(),
  overviewOpen: {},
  assetPick: { project: "", q: "", items: [], busy: false },
  isAdmin: false,
  solo: false,
  isAdult: false,
  theme: "system",
  machinesRefresh: 5,
  features: { assets: true, gpus: true, voice: true, windshift: true },
  grants: {},
  pcActions: [],
  lessons: [],
  factsQuery: "",
  factsHidden: [],
  activity: [],
  activityFilter: {},
  accessHistory: [],
  gpuOpen: new Set(),
  gpuPins: [],
});

/**
 * The computer picked in the composer is kept per chat in this browser (kk-pc-chats), plus the
 * last one picked (kk-pc-last) for a new chat, so a reload does not drop it.
 */
export function loadPcChoice(chatId: string | undefined): string | undefined {
  try {
    if (!chatId) return localStorage.getItem("kk-pc-last") || undefined;
    const map = JSON.parse(localStorage.getItem("kk-pc-chats") ?? "{}") as Record<string, string>;
    return map[chatId] || undefined;
  } catch { return undefined; }
}

export function savePcChoice(chatId: string | undefined, machineId: string | undefined): void {
  try {
    if (machineId) localStorage.setItem("kk-pc-last", machineId); else localStorage.removeItem("kk-pc-last");
    if (!chatId) return;
    const map = JSON.parse(localStorage.getItem("kk-pc-chats") ?? "{}") as Record<string, string>;
    if (machineId) map[chatId] = machineId; else delete map[chatId];
    localStorage.setItem("kk-pc-chats", JSON.stringify(map));
  } catch { /* private window: this tab only */ }
}

export function activeChat(s: AppState): Chat | undefined {
  return s.chats.find((c) => c.id === s.activeChatId);
}

export function activeProject(s: AppState): Project | undefined {
  const chat = activeChat(s);
  const id = chat?.projectId ?? s.activeProjectId;
  return id ? s.projects.find((p) => p.id === id) : undefined;
}

/** The project the Tasks pane shows: the one picked in the sidebar last, else the active one. */
export function paneProject(s: AppState): Project | undefined {
  const picked = s.paneProjectId ? s.projects.find((p) => p.id === s.paneProjectId) : undefined;
  return picked ?? activeProject(s);
}
