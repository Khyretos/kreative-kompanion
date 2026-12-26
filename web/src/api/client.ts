// The app talks to a Kompanion server only through this interface.
// `MockApi` implements it for the draft; `HttpApi` (next milestone) will call
// the real server over HTTPS + server-sent events.
import type { NotificationPrefs, TaskState, AdminSettings, ThemeChoice, DaySummary, MachineStats, ServerStatus, Chat, Fact, FactKind, FactsView, Message, Project, RoleAssignment, ModelProvider, SearchResult, Server, Task, ChatContext } from "./types";

/** A lesson a task run's reviewer proposed in the project thread (SK-02). */
export interface Lesson {
  id: string;
  chatId: string;
  /** The skill card it would go into, e.g. "worker/rust/SKILL". */
  card: string;
  text: string;
  /** The review finding it comes from. */
  finding: string;
  /** general (for any project, published to kompas-skills) or private (this setup only). */
  layer: "general" | "private";
  /** The model that proposed it. */
  proposedBy: string;
  state: "proposed" | "accepted" | "dismissed";
  createdAt: string;
}

/** A step Kompanion wants to run on a paired computer (F6), waiting for approval. */
/** AGENTS-01: one agent working now: a chat answering, or a task running. */
export interface AgentInfo {
  kind: "chat" | "task";
  /** The chat's id (kind chat) or the task's id (kind task): what Stop is sent to. */
  id: string;
  /** The chat to open: the chat itself, or the task's own chat. */
  chatId?: string | null;
  title: string;
  project?: string | null;
  machine?: string | null;
  since: string;
  /** working, approval (a step waits for the user) or stopping. */
  state: "working" | "approval" | "stopping";
  /** What it is doing now: the step it is on. */
  step?: string | null;
  /** Another message of the chat waits for this answer to end. */
  queued: boolean;
}

export interface PcAction {
  id: string;
  machineId: string;
  summary: string;
  state: "pending" | "approved" | "always" | "granting" | "running" | "denied" | "done" | "failed" | "refused" | "stopped";
  /** The grant the step needs, e.g. "packages + root (asks for the password on the PC)". */
  needs?: string | null;
  /** The runner tool call: `{ "tool": "shell", "cwd": .., "command": .. }` and so on. */
  tool?: Record<string, unknown>;
  result: string | null;
  createdAt: string;
  /** When it started running (approved, or created for automatic steps). */
  startedAt?: string;
  /** CMD-01: when it ended (done, failed, stopped…), for the time on its card. */
  endedAt?: string | null;
}

export interface KompanionApi {
  discover(): Promise<Server[]>;
  connect(url: string): Promise<Server>;
  status(): Promise<ServerStatus>;
  setup(code: string, name: string, password: string): Promise<void>;
  login(name: string, password: string): Promise<void>;
  /** SOLO-01: the model servers found on the server's computer, and the model for every role (nothing = skip). */
  firstStart(): Promise<import("../views/firststart").FoundServer[]>;
  pickFirstModel(pick?: { server: string; model: string }): Promise<void>;
  /** Signs out; returns the provider's sign-out page when single sign-on was used. */
  logout(): Promise<string | null>;
  setTheme(theme: ThemeChoice): Promise<void>;
  setMachinesRefresh(seconds: number): Promise<void>;
  setGpuPins(pins: string[]): Promise<void>;
  /** Card colours and labels per action type (item 7), saved for this user. */
  setCardStyle(style: import("../core/cardtypes").CardStyle): Promise<void>;
  getNotifications(): Promise<NotificationPrefs>;
  setNotifications(p: NotificationPrefs): Promise<void>;
  /** Keeps the live machine feed on for about 15 s. */
  watchMachines(): Promise<void>;
  /** Pairs a PC; the token is returned only this once. */
  pairMachine(name: string): Promise<{ id: string; name: string; token: string }>;
  /** A one-time code for the one-line runner install (15 minutes). */
  pairCode(name: string): Promise<{ code: string; expiresAt: string }>;
  unpairMachine(id: string): Promise<void>;
  /** RUNNER-SYNC: queue a self-update of the machine's runner (owner only). */
  updateRunner(id: string): Promise<void>;
  listGrants(machineId: string): Promise<import("../views/access").GrantView[]>;
  addGrant(machineId: string, target: string, rights: string[], expiresHours?: number): Promise<void>;
  revokeGrant(machineId: string, target: string): Promise<void>;
  /** ACC-01: same target and rights, a new expiry (null: permanent). */
  renewGrant(machineId: string, target: string, expiresHours: number | null, rights?: string[]): Promise<void>;
  accessHistory(): Promise<import("../views/access").AccessEvent[]>;
  getAdmin(): Promise<{ settings: AdminSettings; smtpPasswordSet: boolean; smtpFromEnv?: import("./types").SmtpFromEnv | null }>;
  /** NOTIFY: Web Push for this browser (the server's public key, subscribe, unsubscribe). */
  webPushKey(): Promise<{ key: string }>;
  /** TASK-OVERVIEW: a run's model calls and steps, masked, with what it is doing now. */
  runTrace(runId: string): Promise<import("./types").RunTrace>;
  webPushSubscribe(sub: { endpoint: string; keys: { p256dh: string; auth: string }; device: string }): Promise<void>;
  webPushUnsubscribe(endpoint: string): Promise<void>;
  saveAdmin(settings: AdminSettings): Promise<AdminSettings>;
  testMail(to: string): Promise<void>;
  uploadLogo(file: File): Promise<void>;
  removeLogo(): Promise<void>;

  listProjects(): Promise<Project[]>;
  /** A project's type, and for programming projects its repo folder and computer ("" clears). */
  setProjectSettings(projectId: string, change: import("./types").ProjectSettingsChange): Promise<void>;
  /** PROJ-OVERVIEW: everything the project's Overview shows, in one request. */
  getOverview(projectId: string): Promise<import("./types").ProjectOverview>;
  /** PROJECT-SHARING: the owner shares the project with a user by name; a refused name rejects with the server's message. */
  addMember(projectId: string, name: string, role: "viewer" | "editor"): Promise<void>;
  /** The owner removes a member, a member leaves. */
  removeMember(projectId: string, userId: string): Promise<void>;
  /** Library assets attached to a game project. */
  getDevSettings(projectId: string): Promise<import("./types").DevSettingsView>;
  putDevSettings(projectId: string, s: Omit<import("./types").DevSettings, "last">): Promise<void>;
  runDevCommand(projectId: string, kind: "build" | "test" | "run"): Promise<void>;
  projectAssets(projectId: string): Promise<import("../views/projectpanel").ProjectAsset[]>;
  attachAsset(projectId: string, assetId: number): Promise<void>;
  detachAsset(projectId: string, assetId: number): Promise<void>;
  listChats(): Promise<Chat[]>;
  listMessages(chatId: string): Promise<Message[]>;
  /** FACTS: the chat's facts (with its project's) or a project's. */
  listFacts(where: { chatId?: string; projectId?: string }): Promise<FactsView>;
  addFact(f: { scope: "project" | "chat"; projectId?: string; chatId?: string; key: string; value: string; kind?: FactKind }): Promise<Fact>;
  updateFact(id: string, change: { key?: string; value?: string; kind?: FactKind }): Promise<Fact>;
  deleteFact(id: string): Promise<void>;
  /** CTX-01: the context meter's numbers and the chat's summary. */
  chatContext(chatId: string): Promise<ChatContext>;
  /** CTX-01: summarise all but the newest two messages now. */
  compactChat(chatId: string): Promise<ChatContext>;
  /** Global search over the user's tasks, chats, messages and projects. */
  search(q: string): Promise<SearchResult[]>;
  listTasks(projectId?: string): Promise<Task[]>;
  listProviders(): Promise<ModelProvider[]>;
  listMachines(): Promise<MachineStats[]>;
  today(): Promise<DaySummary>;
  listRoles(projectId?: string): Promise<RoleAssignment[]>;
  setRole(assignment: RoleAssignment, projectId?: string): Promise<void>;

  createChat(title: string, projectId?: string): Promise<Chat>;
  /** The project's thread chat (created on first use); returns its chat id. */
  openThread(projectId: string): Promise<string>;
  updateChat(chatId: string, change: { title?: string; pinned?: boolean; archived?: boolean; projectId?: string; effort?: import("./types").Effort; mcp?: string[]; overseer?: boolean; autoRun?: boolean; machineId?: string }): Promise<void>;
  deleteChat(chatId: string): Promise<void>;
  /** OVR-01: the Overseer's name ("" = default) and whether it may add context to running tasks. */
  setOverseer(change: { overseerName?: string; overseerInterject?: boolean }): Promise<void>;
  setMaxSteps(maxSteps: number): Promise<void>;
  setMaxUploadMb(maxUploadMb: number): Promise<void>;
  /** CTX-02 (admins): a model's context size by hand; null goes back to automatic. */
  setContextSize(providerId: string, modelId: string, tokens: number | null): Promise<import("./types").ContextInfo>;
  /** CTX-02 (admins): ask the server now; `found` says whether it answered with a size. */
  detectContextSize(providerId: string, modelId: string): Promise<import("./types").ContextInfo & { found: boolean }>;
  /** VISION-01 (admins): says a model sees pictures (true), is text only (false), or goes back to automatic (null). */
  setPictures(providerId: string, modelId: string, sees: boolean | null): Promise<import("./types").PicturesInfo>;
  /** VISION-01 (admins): shows the model two test pictures now and keeps what it did with them. */
  testPictures(providerId: string, modelId: string): Promise<import("./types").PicturesInfo & { found: boolean }>;
  /** CMD-01: the "Explain running actions" settings, and a step's explanation (made on first ask). */
  setExplainPrefs(p: import("./types").ExplainPrefs): Promise<void>;
  /** PROV-UI: providers added in Settings (admins), and a new project. */
  listCustomProviders(): Promise<{ providers: import("./types").CustomProvider[]; secretDirs: string[] }>;
  addProvider(p: import("./types").ProviderInput): Promise<import("./types").CustomProvider>;
  updateProvider(id: string, p: import("./types").ProviderInput): Promise<import("./types").CustomProvider>;
  deleteProvider(id: string): Promise<void>;
  /** PC-MODELS: use the models of Ollama on a paired computer. */
  addComputerModels(machineId: string): Promise<import("./types").CustomProvider>;
  /** MCP-ADD: the user's own MCP servers; `http`: this user may add one by its address. */
  mcpServers(): Promise<{ servers: import("./types").McpServer[]; http: boolean; secretDirs: string[] }>;
  /** Adds one, or changes the one with the draft's id. `confirm`: nothing is saved yet, the user has to read that command first. */
  saveMcpServer(d: import("./types").McpDraft): Promise<import("./types").McpServer | { confirm: import("./types").McpConfirm }>;
  deleteMcpServer(id: string): Promise<void>;
  /** Asks it for its tools now. */
  checkMcpServer(id: string): Promise<{ tools: number }>;
  createProject(p: { name: string; description?: string; ptype?: import("./types").ProjectType }): Promise<{ id: string; name: string }>;
  explainStep(id: string, lang: string): Promise<{ text: string; cached: boolean; model: string }>;
  /** OVR-01: creates proposed tasks, and their project when it is new. */
  overseerTasks(b: { project: string; projectId: string | null; tasks: { title: string; description: string }[] }): Promise<{ projectId: string }>;
  /** OVR-01: adds context to a running task (read before its next step). */
  interject(taskId: string, text: string): Promise<void>;
  createTask(t: { projectId: string; title: string; description: string; state?: TaskState; chatId?: string; effort?: import("./types").Effort } & import("./types").TaskTreeChange): Promise<Task>;
  updateTask(id: string, change: { title?: string; description?: string; state?: TaskState; effort?: import("./types").Effort } & import("./types").TaskTreeChange): Promise<Task>;
  deleteTask(id: string): Promise<void>;
  reorderTasks(projectId: string, ids: string[]): Promise<void>;
  makeProjectInternal(projectId: string): Promise<void>;
  /** Sends a message; the reply streams back through `onEvent`. */
  /** With `machineId`, the answer may use that computer's tools (each step needs approval). */
  send(chatId: string, text: string, machineId?: string, effort?: import("./types").Effort, attachments?: import("../core/attachments").Attached[]): Promise<void>;
  /** MSG-ACT: answers the user's message again (regenerate), or with new text (edit and resend);
   *  what followed it is removed. Returns the chat's messages as they are now. */
  resend(chatId: string, messageId: string, text?: string, machineId?: string): Promise<Message[]>;
  /** MSG-REACT: the emoji reactions on a chat's messages. */
  reactions(chatId: string): Promise<import("./types").Reactions>;
  /** MSG-REACT: gives a reaction, or takes it back when it was already given. Returns the chat's reactions as they are now. */
  react(chatId: string, messageId: string, emoji: string): Promise<import("./types").Reactions>;
  /** EXPORT: the chat's steps and model calls (the run report), for the export file. */
  chatReport(chatId: string): Promise<unknown>;
  /** CHAT-08: uploads one file to a chat; the server keeps the picture, or the text of the document. */
  attach(chatId: string, file: File): Promise<import("../core/attachments").Attached>;
  listActions(chatId: string): Promise<PcAction[]>;
  /** The lessons proposed in a chat (the project thread), oldest first. */
  listLessons(chatId: string): Promise<Lesson[]>;
  /** W2: run a task by itself on a computer, in a folder, checked by a command. */
  startTask(id: string, machineId: string, folder: string, check: string, testsMayChange?: boolean, effort?: import("./types").Effort, shield?: boolean, reviewUnasked?: boolean): Promise<void>;
  /** Stops a running step: the computer kills the command and what it started. */
  stopAction(id: string): Promise<void>;
  /** Stops a running W2 task (and its running step). */
  stopTask(id: string): Promise<void>;
  /** REVIEW-01: what a task changed; `allow` gives the rights for this one step. */
  taskChanges(id: string, allow: boolean): Promise<import("./types").TaskChanges>;
  addTaskComment(id: string, c: import("../views/changes").CommentPlace & { body: string }): Promise<Pick<import("./types").TaskChanges, "comments">>;
  deleteTaskComment(id: string, comment: string): Promise<Pick<import("./types").TaskChanges, "comments">>;
  /** The open comments go to the worker: into the running run, or as a new one. */
  sendTaskComments(id: string): Promise<void>;
  reviewedTask(id: string): Promise<void>;
  /** `force`: the user read that work which is not committed goes away, and said yes. */
  removeTaskCopy(id: string, force: boolean, allow: boolean): Promise<{ needsAllow?: boolean; text?: string }>;
  /** UNDO-01: the copy's files go back to a saved point; what is there now is saved first. */
  restoreTaskCopy(id: string, point: string, allow: boolean): Promise<{ needsAllow?: boolean; text?: string }>;
  /** SHIP-01: commits the task's work; with `pr` its branch is pushed and gets a pull request. */
  shipTask(id: string, title: string, body: string, pr: boolean, allow: boolean): Promise<import("../views/changes").ShipSaid>;
  /** Stops the reply a chat is working on (the plain-chat loop checks the flag before each step). */
  stopChat(id: string): Promise<void>;
  /** AGENTS-01: the agents working now (chat answers and running tasks). */
  listAgents(): Promise<AgentInfo[]>;
  /** A task's W2 runs, newest first (their ids open the report: /api/runs/<id>/report). */
  taskRuns(taskId: string): Promise<{ id: string; startedAt: string; endedAt: string | null; status: string; step: string | null; effort?: string | null; effortPicked?: boolean }[]>;
  /** Get cost lines for a task. */
  taskCosts(taskId: string): Promise<import("./types").CostLine | null>;
  /** Get weekly costs summary. */
  weeklyCosts(): Promise<import("./types").WeeklyCosts>;
  /** Does this folder exist on that computer, and which folders are in it (needs a read grant)? */
  /** SOLO-01: the names of the folders in one folder of the user's computer ("" is the home folder); needs no grant. */
  browseFolders(machineId: string, path: string): Promise<import("../views/firstwork").Folders>;
  /** SOLO-01: this server has the program for Windows PCs. */
  hasWindowsRunner(): Promise<boolean>;
  checkFolder(machineId: string, path: string): Promise<{ state: "ok" | "nogrant" | "missing" | "notfolder" | "noanswer"; path: string; folders?: string[]; files?: number; message?: string }>;
  listActivity(): Promise<import("../views/activity").ActivityItem[]>;
  /** What Kompanion can use right now (W3): models, computers, tools, MCP servers, indexes, skills. */
  getCapabilities(): Promise<import("../views/capabilities").Capabilities>;
  /** CHAT-03b: the user's knowledge collections, uploads into them, links to projects. */
  knowledge(): Promise<{ collections: import("../views/knowledge").KCollection[] }>;
  createKnowledge(name: string): Promise<{ id: string; name: string }>;
  deleteKnowledge(id: string): Promise<void>;
  setKnowledgeProjects(id: string, projects: string[]): Promise<void>;
  /** Sends one file; onProgress gets 0-100 while it goes up. */
  uploadKnowledge(id: string, file: File, onProgress: (pct: number) => void): Promise<{ id: number; name: string; chunks: number }>;
  deleteKnowledgeDoc(id: string, doc: number): Promise<void>;
  /** KNOW-01: a page (50) of a collection's documents, optionally filtered by name, and one document's text. */
  knowledgeDocs(id: string, q: string, offset: number): Promise<{ documents: import("../views/knowledge").KDoc[]; total: number }>;
  knowledgeDoc(id: string, doc: number): Promise<{ id: number; name: string; text: string }>;
  /** GPU-01: Studio, Gaming or Auto for a computer with studio apps (admins). */
  setGpuMode(machine: string, mode: import("../views/capabilities").GpuModeName): Promise<void>;
  /** GPU-03: where the studio runs: "auto", a GPU id or "off" (admins). */
  setStudioTarget(target: string): Promise<void>;
  /** STU-01: the image types (workflows with a [studio] section), sorted by their order. */
  studioTypes(): Promise<import("../views/studio").StudioType[]>;
  /** STU-01: make 1 or 4 images; returns the run ids. */
  studioMake(type: string, prompt: string, size: string, count: 1 | 4, rating?: string, face?: { file: File; weight: number }, negative?: string, params?: Record<string, string>): Promise<{ ids: string[] }>;
  /** STU-02: music or a sound effect; returns the run id. */
  studioAudio(kind: "music" | "sfx", prompt: string, lyrics: string, seconds: number): Promise<{ ids: string[] }>;
  /** STU-01: the signed-in user's runs, newest first. */
  studioMine(): Promise<import("../views/studio").StudioRun[]>;
  /** STU-02b: file n of a finished run becomes an asset of the project. */
  studioDelete(ids: string[], failed?: boolean): Promise<{ deleted: string[]; skipped: string[]; keptFiles: number }>;
  studioToAssets(runId: string, project: string, n?: number): Promise<{ assetId: number; project: string; name: string }>;
  /** M6-04: per GPU, samples, jobs and events of the last 1 or 24 hours. */
  gpuTimeline(hours: 1 | 24): Promise<import("../views/gputimeline").TlGpu[]>;
  /** One skill's SKILL.md, read-only. */
  getSkill(id: string, layer?: string): Promise<{ id: string; text: string; layer?: string }>;
  /** SK-03: a skill file's commits in its layer's repo, newest first. */
  skillHistory(layer: string, file: string): Promise<{ commits: import("../views/capabilities").SkillCommit[] }>;
  /** SK-03: saves a skill file as a commit in its layer's repo. */
  saveSkill(layer: string, file: string, text: string, message: string): Promise<{ commit: string }>;
  /** SK-03: moves one lesson line between the general and private layers (a commit in each repo). */
  moveLesson(from: string, to: string, file: string, line: string): Promise<{ to: string; from: string }>;
  /** W4: whether the server offers voice, and its voices. */
  voiceInfo(): Promise<{ enabled: boolean; voices: { id: string; label: string }[] }>;
  /** Speech to text: a recording from the microphone; lang "" lets Whisper detect it. */
  transcribe(audio: Blob, lang: string): Promise<string>;
  /** Text to speech: one or a few sentences as WAV audio. */
  speak(text: string, voice: string): Promise<Blob>;
  decideAction(id: string, decision: "approve" | "always" | "deny"): Promise<void>;
  /** Accept (with the text as edited) or dismiss a proposed lesson. */
  decideLesson(id: string, decision: "accept" | "dismiss", text?: string, layer?: "general" | "private"): Promise<void>;
  answer(taskId: string, optionId: string): Promise<void>;

  /** Live updates: streamed tokens, task progress, new messages. A "resync"
   * event means some updates were missed and lists should be reloaded. */
  onEvent(listener: (ev: ServerEvent) => void): () => void;
}

export type ServerEvent =
  | { type: "message"; message: Message }
  | { type: "message-delta"; messageId: string; chatId: string; text: string; done: boolean }
  | { type: "context"; usage: ChatContext } // CTX-01
  | { type: "task"; task: Task }
  | { type: "machines"; machines: MachineStats[] }
  | { type: "changed"; what: "tasks" | "projects" | "chats" | "machines" | "access" | "settings" | "actions" | "lessons" | "project-assets" | "gpus" | "studio" | "facts" | "messages" | "trace" | "agents" | "reactions" | "mcp"; machineId?: string }
  | { type: "assets"; scan?: unknown; previews?: unknown } // Assets section news (api/assets.ts)
  | { type: "notify"; title: string; state: string; url: string } // for the phone app; the web app shows approvals (NOTIFY)
  | { type: "resync" };

