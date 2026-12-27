// Shapes shared with the Kompanion server. Later these are generated from the
// Rust `protocol` crate so both sides always agree.

export type Role = "orchestrator" | "worker" | "reviewer" | "overseer";

export interface ModelProvider {
  id: string;
  name: string; // "Ollama on this PC"
  kind: "openai-compatible" | "anthropic";
  baseUrl: string;
  /** PC-MODELS: the paired computer whose Ollama this is (baseUrl is then empty). */
  machineId?: string | null;
  local: boolean;
  models: ModelInfo[];
  error?: string; // set when the server couldn't reach it
}

export interface ModelInfo {
  id: string; // "qwen3.5-9b"
  // CTX-02: the context size in use and where it came from (null: not known, 8,192 is assumed).
  contextTokens?: number | null;
  contextSource?: "manual" | "learned" | "provider" | "detected" | "known" | null;
  contextManual?: number | null; // set by an admin in Settings
  contextDetected?: number | null; // what the server said
  contextFrom?: string | null; // and which of its answers
  contextLearned?: number | null; // the limit a server named when it refused a prompt
  // VISION-01: whether it can see pictures, and how that is known (the admin's word, a test picture, or its name).
  picturesSees?: boolean;
  picturesSource?: "manual" | "detected" | "guess";
  picturesManual?: boolean | null; // set by an admin in Settings (null: automatic)
  picturesNote?: string | null; // what the model answered to the test picture
  tokensPerSecond?: number;
  toolCalls?: boolean;
  jsonSchema?: boolean;
}

/** CTX-02: the size fields of one model, as the server answers a change. */
export type ContextInfo = Pick<ModelInfo, "id" | "contextTokens" | "contextSource" | "contextManual" | "contextDetected" | "contextFrom" | "contextLearned">;

/** VISION-01: the picture fields of one model, as the server answers a change. */
export type PicturesInfo = Pick<ModelInfo, "id" | "picturesSees" | "picturesSource" | "picturesManual" | "picturesNote">;

export interface RoleAssignment {
  role: Role;
  providerId: string;
  modelId: string;
  /** EF-01: the role's default effort when a task is at Auto ("auto" lets Auto pick). */
  effort?: Effort;
}

export interface Project {
  id: string;
  name: string;
  description: string;
  updatedAt: string; // ISO
  kind?: "internal" | "windshift";
  /** chat (default), game (library assets attached) or programming (a repo folder on a computer). */
  type?: "chat" | "game" | "programming";
  repoFolder?: string | null;
  repoMachineId?: string | null;
  overseer?: boolean; // OVR-01b: the Overseer answers every chat of this project
  autoRun?: boolean; // every chat of this project runs its steps without asking
  archivedAt?: string | null; // PROJ-ARCHIVE: when it was archived; absent or null = active
  role?: "owner" | "editor" | "viewer"; // PROJECT-SHARING: your role in this project; absent = owner
  ownerName?: string; // PROJECT-SHARING: who owns it (shown as "shared by" when it is not you)
}

/** PROJECT-SHARING: a person the owner shared a project with. */
export interface ProjectMember {
  userId: string;
  name: string;
  role: "viewer" | "editor";
  you: boolean;
}

/** PROJ-OVERVIEW: a link on a project's overview (repo web page, live site, docs). */
export interface ProjectLink {
  label: string;
  url: string;
}

/** PATCH /api/projects/{id}/settings: every field is optional. */
export interface ProjectSettingsChange {
  type?: Project["type"];
  repoFolder?: string;
  repoMachineId?: string;
  overseer?: boolean;
  autoRun?: boolean;
  archived?: boolean;
  name?: string; // 1-80 characters
  description?: string; // one line, at most 200 characters
  about?: string; // markdown, at most 20,000 bytes
  links?: ProjectLink[]; // at most 10, http or https
}

/** PROJ-OVERVIEW: GET /api/projects/{id}/overview. A part that failed is null, with its reason in `errors`. */
export interface ProjectOverview {
  id: string;
  name: string;
  description: string;
  about: string;
  type: "chat" | "game" | "programming";
  kind: "internal" | "windshift";
  source: string | null;
  links: ProjectLink[];
  createdAt: string | null;
  updatedAt: string;
  archivedAt: string | null;
  owner: string;
  role: "owner" | "editor" | "viewer"; // your role in this project
  members: ProjectMember[]; // the people it is shared with (the owner is `owner`)
  where: {
    machine: { id: string; name: string; online: boolean; os: string | null } | null;
    folder: string | null;
    git: { remote: string; branch: string; at: string } | null;
    gitState: "none" | "unknown" | "known" | "reading";
  } | null;
  access: {
    grants: { target: string; rights: string[]; expires: string | null }[];
    mcp: { server: string; tool: string; expires: string }[];
    knowledge: { id: string; name: string }[];
    assets: number;
    commands: { kind: "build" | "test" | "run" | "deploy"; command: string; last: { ok: boolean; at: string; summary: string } | null; fromHere: boolean }[];
  } | null;
  progress: {
    done: number;
    total: number;
    running: number;
    needsYou: number;
    inReview: number;
    goals: { title: string; done: number; total: number }[];
    next: { id: string; title: string; ready: boolean }[];
    lastMerged: { title: string; pr: string } | null;
  } | null;
  activity: { what: string; at: string; who: string }[] | null;
  ai: { model: string; runs: number; tokens: number; minutes: number }[] | null;
  automation: { scheduler: { enabled: boolean; budget: { minutes: number | null; rounds: number | null; tokens: number | null } }; overseer: boolean };
  errors: Record<string, string>;
}

/** KG-10: repo commands for any project type. */
export interface DevSettings {
  preset: string; // "", "software" or "game"
  engine: string;
  build: string;
  test: string;
  run: string;
  deploy: string;
  screenshots: string;
  last: Record<string, { ok: boolean; at: string; summary: string }>;
}
export interface DevSettingsView { settings: DevSettings; presets: DevSettings[]; repoMachineId: string | null; repoFolder: string | null }

export interface Chat {
  id: string;
  title: string;
  projectId?: string; // undefined = loose chat
  updatedAt: string;
  pinned?: boolean;
  thread?: boolean; // the project's thread: task runs post their updates here
  effort?: Effort; // EF-01: stored per chat, used for its answers
  mcp?: string[]; // CHAT-01: the tool servers this chat may use
  overseer?: boolean; // OVR-01: the Overseer answers in this chat
  autoRun?: boolean; // this chat runs its steps without asking
  machineId?: string; // PC-SYNC: the computer picked for this chat ("" = none), the same on every device
}

/** FACTS: one remembered fact, per project or per chat. `kind` is only a label. */
export type FactKind = "text" | "path" | "url" | "location" | "other";
export interface Fact {
  id: string;
  projectId: string | null;
  chatId: string | null;
  key: string;
  value: string;
  kind: FactKind;
  source: "user" | "assistant";
  createdAt: string;
  updatedAt: string;
  lastUsedAt: string | null;
  flaggedAt: string | null; // a check found it may be out of date
}

/** FACTS: what the Facts tab shows: the chat's project facts and its own, or a project's. */
export interface FactsView {
  projectId: string | null;
  chatId: string | null;
  project?: Fact[];
  chat?: Fact[];
  canEditProject?: boolean;
  canEditChat?: boolean;
}

/** CTX-01: how full a chat's context is (the latest model call), and the summary of its older part. */
export interface ChatContext {
  chatId: string;
  used: number | null; // tokens the latest call read and wrote; null before the first answer
  window: number | null; // the model's context size; null when unknown
  model: string | null;
  summary: { messages: number; at: string; text: string } | null;
}

/** How hard the model works on an answer (EF-01). Auto resolves to Medium on the server. */
export type Effort = "auto" | "low" | "medium" | "high";

export interface Message {
  id: string;
  chatId: string;
  author: "user" | "orchestrator";
  text: string;
  at: string;
  streaming?: boolean;
  taskIds?: string[]; // tasks this message created
}

/** MSG-REACT: one emoji on a message: how many gave it, and whether the signed-in user did. */
export interface Reaction {
  emoji: string;
  count: number;
  mine: boolean;
}

/** Reactions by message id (a message without any has no entry). */
export type Reactions = Record<string, Reaction[]>;

export type TaskState =
  | "queued"
  | "waiting_resources"
  | "running"
  | "needs_input"
  | "in_review"
  | "done"
  | "failed";

/** A hit of the global search (Ctrl+K). The snippet marks the matched words with \u0002 … \u0003. */
export interface SearchResult {
  kind: "task" | "chat" | "message" | "project" | "setting";
  id: string;
  parent: string | null; // task: its project; message: its chat
  title: string;
  snippet: string;
}

/** KG-01: what a task is in the project's tree. */
export type TaskKind = "goal" | "milestone" | "task";

/** KG-01: the tree fields a new or changed task can carry (parentId "" = top level). */
export interface TaskTreeChange { kind?: TaskKind; parentId?: string; dependsOn?: string[] }

export interface Task {
  id: string;
  projectId: string;
  title: string;
  state: TaskState;
  progress: number; // 0..1
  step: string; // what it is doing right now
  updatedAt?: string; // when the task last changed
  activeRun?: boolean; // COMPACT-UI: a Kompanion run of it is going now
  lastActivity?: string | null; // its newest sign of life (run start/end, a call or step of a running run)
  role: Role;
  model: string; // display name of the model doing it
  runner?: string; // "my-laptop (Linux)"
  workspace?: string; // "container: rust-1.83, 4 cores, 8 GB"
  scheduledFor?: string;
  description?: string; // markdown: goal, steps, done when
  position?: number;
  source?: string | null; // "windshift:SRV-12" for synced tasks
  effort?: Effort; // EF-01: inherited from the chat it was made in; the Start form can change it
  kind?: TaskKind; // KG-01: goal > milestone > task (default task)
  parentId?: string | null; // KG-01: the goal, milestone or task this one belongs to
  dependsOn?: string[]; // KG-01: tasks that must be done first (same project)
  chatId?: string | null; // LOOK-01: the task's own chat (made when Kompanion first ran it)
  branch?: string | null; // TREE-01: the branch of its own copy; none when it worked in the user's folder
  reviewedAt?: string | null; // REVIEW-01: when the user said its changes are fine
  tests?: "passed" | "failed" | "none" | "check" | null; // TESTS-01: what really ran (check: its own check command); none given: not known
  events: TaskEvent[];
  question?: TaskQuestion;
}

/** REVIEW-01: what a task changed in its copy. needsAllow: Kompanion has no rights on the folder now, so no patch. */
export interface TaskChanges {
  branch: string;
  folder: string;
  running: boolean;
  review?: import("../views/changes").Review | null; // what the reviewer said in its newest round
  needsAllow?: boolean;
  patch?: string;
  cut?: number; // files left out because the patch is too big
  copy?: boolean; // false: the copy was removed, the patch is that of the branch
  open?: number; // files with work that is not committed
  commits?: number;
  prUrl?: string | null; // its pull request, once there is one
  ship?: import("../views/changes").ShipTarget | null; // where it can go; none from a runner before 0.6.9
  points?: import("../views/changes").SavedPoint[]; // newest first; none from a runner before 0.6.8
  comments: import("../views/changes").ReviewComment[];
}

export type TaskEvent =
  | { kind: "step"; at: string; text: string }
  | { kind: "tool"; at: string; tool: string; detail: string; ok: boolean }
  | { kind: "diff"; at: string; file: string; added: number; removed: number }
  | { kind: "review"; at: string; model: string; verdict: "pass" | "fail"; note: string }
  | { kind: "lesson"; at: string; skill: string; note: string }
  | { kind: "screenshot"; at: string; caption: string }
  | { kind: "call"; at: string; call: ModelCall };

/** One request to a model, stored in full so you can see exactly what it was asked. */
export interface ModelCall {
  id: string;
  role: Role;
  model: string;
  provider: string;
  reason: string; // why the orchestrator made this call
  request: { system: string; context: string[]; prompt: string };
  response: string;
  tokensIn: number;
  tokensOut: number;
  ms: number;
  costEur: number; // 0 for local models
  energyWh?: number; // local models: measured on the GPU
}

/** Live stats a runner (or the server) reports every few seconds. */
export interface MachineStats {
  id: string;
  /** HOST-01: the paired runner on the server's own computer (one card with the server's stats). */
  isServer?: boolean;
  name: string;
  os: string;
  /** The paired computer's runner version (null before 0.4.5), and the newest the server ships. */
  runnerVersion?: string | null;
  runnerLatest?: string | null;
  /** PC-MODELS: the version of the Ollama that runs there. */
  ollama?: string | null;
  online: boolean;
  cpu: number; // 0..1
  ramUsedGb: number;
  ramTotalGb: number;
  gpus: GpuStats[];
  kompanionShare: number; // share of CPU used by Kompanion workspaces, 0..1
  busy?: string; // "Steam is running"
  history: number[]; // recent total power draw in W (or CPU share 0..1 when historyKind is "cpu"), oldest first
  historyKind?: "watts" | "cpu";
  sampledAt?: string; // ISO time of the newest sample
  powerHistory?: number[]; // total GPU power in W, oldest first
  diskUsedGb?: number;
  diskTotalGb?: number;
  cpuCount?: number;
}

export interface GpuStats {
  name: string;
  pciSlot?: string;
  driver?: string;
  load: number | null; // 0..1
  vramUsedGb: number | null;
  vramTotalGb: number | null;
  watts: number | null;
  tempC: number | null;
  coreMhz?: number | null;
  memMhz?: number | null;
  fanRpm?: number | null;
  coreMaxMhz?: number | null;
  powerCapW?: number | null;
  engines?: { name: string; busy: number }[];
  /** The engine and VRAM numbers are last-known values, a few seconds old. */
  stale?: boolean;
  use: string; // what it is used for, e.g. "AI: OVMS (Qwen)"
}

export interface DaySummary {
  tasks: number;
  localTokens: number;
  cloudTokens: number;
  cloudCostEur: number;
  energyKwh: number;
}

export interface TaskQuestion {
  kind: "resources" | "approval" | "choice";
  text: string;
  /** For approvals: exactly what will run, where, and what it touches. */
  action?: { machine: string; cwd: string; command?: string; diff?: string; network?: string[] };
  options: { id: string; label: string; detail?: string; recommended?: boolean }[];
}

export interface Server {
  url: string;
  name: string;
  version: string;
  discovered?: boolean; // found on the local network
  demo?: boolean; // example data, not a real server
}

/** OVR-01: the user's Overseer settings. */
export interface OverseerPrefs { name: string; interject: boolean }

export interface ServerStatus {
  name: string;
  version: string;
  sourceUrl?: string; // where the source of this Kompanion is (AGPL)
  setupNeeded: boolean;
  solo?: boolean; // SOLO-01: no accounts here; without a user the request came from another computer
  firstStart?: boolean; // SOLO-01: this admin has not picked a model yet
  user: string | null;
  admin?: boolean;
  adult?: boolean; // STU-01c: may use the questionable and explicit Studio ratings
  mcp?: string[]; // CHAT-01: [[mcp]] tool servers a chat can turn on
  mcpInfo?: Record<string, string>; // UI-02: their one-line descriptions
  overseer?: OverseerPrefs | null; // OVR-01: the Overseer's name and whether it may add context to running tasks
  maxUploadMb?: number; // CHAT-09: the largest attachment in MB (0 = no limit)
  maxSteps?: number; // AUTO-01: tool steps one request may take (0 = no limit, else 1-100)
  explain?: ExplainPrefs | null; // CMD-01: "Explain running actions" on step cards
  machineName?: string | null; // HOST-01: the server's own computer ([machine_name] in kompanion.toml)
  theme?: ThemeChoice;
  machinesRefresh?: number; // seconds; 1 = live
  gpuPins?: string[];
  cardStyle?: import("../core/cardtypes").CardStyle;
  windshift?: "connected" | "not configured";
  windshiftWarning?: string | null;
  logoVersion?: string | null; // set when an admin uploaded a logo
  /** Areas switched on in the server's [features]; absent on older servers (all on). */
  features?: Features;
  /** How people can sign in; absent on older servers (password only). */
  signIn?: { password: boolean; oidc: string | null };
}

/** The server's [features] switches (TEN-02). */
export interface Features { assets: boolean; gpus: boolean; voice: boolean; windshift: boolean }
export const ALL_FEATURES: Features = { assets: true, gpus: true, voice: true, windshift: true };

export type ThemeChoice = "system" | "light" | "dark";

export interface AdminSettings {
  appName: string;
  smtpHost: string;
  smtpPort: number;
  smtpTls: "starttls" | "tls" | "none";
  smtpUser: string;
  smtpFrom: string;
  smtpReplyTo: string;
  colorBrand: string;
  colorLinkDark: string;
  colorLinkLight: string;
  colorAccent: string;
}

export interface NotificationPrefs {
  email: string;
  onNeedsInput: boolean;
  onFailed: boolean;
  onDone: boolean;
  dailySummary: boolean;
  /** NOTIFY: a step waits for approval; channels; quiet hours ("HH:MM", both or neither). */
  onApproval?: boolean;
  mailOn?: boolean;
  pushOn?: boolean;
  quietFrom?: string;
  quietTo?: string;
  tzOffset?: number; // minutes east of UTC, from this device's clock
}

/** NOTIFY: the mail server the server's environment sets (KOMPANION_SMTP_*); never its password. */
export interface SmtpFromEnv {
  host: string;
  port: number;
  tls: string;
  user: string;
  from: string;
}

/** TEN-05: one task's cost line (Coder versus Claude tokens), from tools/qwen/summary.py. */
export interface CostLine {
  coder: { jobs: number; output: number; prompt: number; gpu_seconds: number; lines: number };
  claude: { answers: number; output: number; input: number; cache_read: number; cache_write: number };
  output_share_coder: number;
}
/** TEN-05: totals of the last 7 days. */
export interface WeeklyCosts { tasks: number; coderOutput: number; claudeOutput: number; coderShare: number }

/** CMD-01: "Explain running actions": on, compact or verbose, and the model (none = the chat's). */
export interface ExplainPrefs {
  on: boolean;
  verbose: boolean;
  providerId?: string | null;
  modelId?: string | null;
}

/** TASK-OVERVIEW: one model call of a run, as its trace shows it (masked, shortened). */
export interface TraceCall {
  kind: "call";
  id: string;
  at: string;
  role: string;
  provider: string;
  model: string;
  tokensIn: number | null;
  tokensOut: number | null;
  ms: number;
  error: string | null;
  reason: string;
  prompt: string;
  response: string;
}

/** TASK-OVERVIEW: a run's calls and steps in order, and what it is doing now. */
export interface RunTrace {
  run: { id: string; taskId: string; title: string; project: string | null; status: string; startedAt: string; endedAt: string | null };
  nowDoing: string;
  items: (TraceCall | (import("./client").PcAction & { kind: "step" }))[];
}
/** PROV-UI: a provider an admin added in Settings (never its key; `hasKey` says one was found). */
export interface CustomProvider {
  id: string;
  name: string;
  kind: "openai-compatible" | "anthropic";
  baseUrl: string;
  local: boolean;
  apiKeyEnv: string | null;
  apiKeyFile: string | null;
  maxTokens: number | null;
  contextWindow: number | null;
  hasKey: boolean;
  machineId?: string | null; // PC-MODELS
}

/** PROV-UI: the provider form's fields as typed (numbers as text); no id = a new provider. */
export interface ProviderDraft {
  id?: string;
  name: string;
  kind: "openai-compatible" | "anthropic";
  baseUrl: string;
  local: boolean;
  keySource: "env" | "file" | "none";
  apiKeyEnv: string;
  apiKeyFile: string;
  maxTokens: string;
  contextWindow: string;
}

/** PROV-UI: what the provider form sends. */
export interface ProviderInput {
  name: string;
  kind: string;
  baseUrl: string;
  local: boolean;
  apiKeyEnv: string | null;
  apiKeyFile: string | null;
  maxTokens: number | null;
  contextWindow: number | null;
}

/** PROV-UI: a new project from the sidebar. */
export type ProjectType = "chat" | "game" | "programming";

/** MCP-ADD: an MCP server the user added in the app: an address, or a program on one of their computers. */
export interface McpServer {
  id: string;
  name: string;
  description: string | null;
  kind: "http" | "program";
  enabled: boolean;
  url: string;
  tokenEnv: string | null;
  tokenFile: string | null;
  machineId: string | null;
  machineName: string | null;
  command: string;
  folder: string | null;
  envFile: string | null;
}
/** What the form holds; `confirmed` is the exact command the user allowed. */
export interface McpDraft {
  id?: string;
  name: string;
  description: string;
  kind: "http" | "program";
  url: string;
  tokenEnv: string;
  tokenFile: string;
  machineId: string;
  command: string;
  folder: string;
  envFile: string;
  enabled: boolean;
  confirmed?: string;
}
/** The command as the computer will run it, for the user to read before it is allowed. */
export interface McpConfirm { command: string; machine: string; folder: string | null; envFile: string | null }
