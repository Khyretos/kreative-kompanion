// REVIEW-01: the changes screen: opens it, loads the patch, and does what its buttons say.
import type { KompanionApi } from "./api/client";
import type { TaskChanges } from "./api/types";
import { parsePatch, type DiffFile } from "./core/diff";
import { placeNotes } from "./core/notes";
import { mount } from "./core/html";
import { store } from "./state";
import { toastError, toastOk } from "./core/toast";
import { POINTS_FOLD, renderChanges, type ChangesView, type CommentPlace, type ShipSaid } from "./views/changes";
import { toReview } from "./core/worklist";

interface Page {
  taskId: string;
  load: ChangesView["load"];
  error?: string;
  data?: TaskChanges;
  files: DiffFile[];
  draft?: CommentPlace;
  shipping?: boolean;
  said?: ShipSaid;
  toggled: Set<string>;
  busy: boolean;
}

let api: KompanionApi;
let root: HTMLElement;
let page: Page | undefined;
let drawn = ""; // the HTML on the screen now
let asked = 0; // only the newest answer counts

export function setupChanges(a: KompanionApi, el: HTMLElement): void {
  api = a;
  root = el;
  root.addEventListener("submit", (ev) => {
    const form = ev.target as HTMLFormElement;
    if (!form.dataset.form?.startsWith("chg-")) return;
    ev.preventDefault();
    const of = (name: string) => String(new FormData(form).get(name) ?? "");
    if (form.dataset.form === "chg-comment") void addComment(of("body"));
    else void ship(of("title"), of("body"), (ev.submitter as HTMLButtonElement | null)?.value === "1");
  });
  // Ctrl+Enter sends the comment, Escape closes the box; the arrow keys walk over the line numbers.
  root.addEventListener("keydown", (ev) => {
    const el = ev.target as HTMLElement;
    if (el.id === "chg-text") {
      if (ev.key === "Enter" && (ev.ctrlKey || ev.metaKey)) { ev.preventDefault(); (el as HTMLTextAreaElement).form?.requestSubmit(); }
      if (ev.key === "Escape") { ev.preventDefault(); ev.stopPropagation(); cancel(); }
      return;
    }
    if (!el.classList.contains("chg-no") || (ev.key !== "ArrowDown" && ev.key !== "ArrowUp")) return;
    const all = [...root.querySelectorAll<HTMLElement>(".chg-no")];
    const next = all[all.indexOf(el) + (ev.key === "ArrowDown" ? 1 : -1)];
    if (next) { ev.preventDefault(); next.focus(); }
  });
  // A file that is opened by its own head draws its lines then.
  root.addEventListener("click", (ev) => {
    const head = (ev.target as HTMLElement).closest("summary");
    const points = head?.closest(".chg-points");
    const path = points ? POINTS_FOLD : head?.closest<HTMLElement>(".chg-file")?.dataset.file;
    if (!page || path === undefined) return;
    ev.preventDefault();
    if (!page.toggled.delete(path)) page.toggled.add(path);
    draw();
    (points ? root.querySelector(".chg-points") : fileBox(path))?.querySelector("summary")?.focus();
  });
}

const fileBox = (path: string): HTMLElement | null => root.querySelector<HTMLElement>(`.chg-file[data-file="${CSS.escape(path)}"]`);

export function openChanges(taskId: string): void {
  page = { taskId, load: "loading", files: [], toggled: new Set(), busy: false };
  store.set({ section: "changes", pane: "main", openTaskId: taskId, chatMenuId: undefined });
  root.scrollTop = 0;
  draw();
  void load(false);
}

/** The task moved on (a run started or ended): what is on the screen is read again, quietly. */
export function changesMaybeStale(taskState: string | undefined, before: string | undefined): void {
  if (page && store.get().section === "changes" && page.load === "ready" && taskState !== before) void load(false);
  else if (page && store.get().section === "changes") draw();
}

export const changesTask = (): string | undefined => page?.taskId;

async function load(allow: boolean): Promise<void> {
  if (!page) return;
  const mine = ++asked;
  const at = page.taskId;
  try {
    const data = await api.taskChanges(at, allow);
    if (mine !== asked || !page || page.taskId !== at) return;
    page = { ...page, data, load: data.needsAllow ? "allow" : "ready", error: undefined, files: parsePatch(data.patch ?? "") };
  } catch (e) {
    if (mine !== asked || !page || page.taskId !== at) return;
    page = { ...page, load: "error", error: e instanceof Error ? e.message : String(e) };
  }
  draw();
}

function draw(): void {
  if (!page || store.get().section !== "changes") return;
  const s = store.get();
  const t = s.tasks.find((x) => x.id === page!.taskId);
  const d = page.data;
  type Field = HTMLTextAreaElement | HTMLInputElement;
  const typed = [...root.querySelectorAll<Field>("textarea[id], input[id]")].map((el) => ({ id: el.id, value: el.value, from: el.selectionStart, to: el.selectionEnd, focused: document.activeElement === el }));
  const html = renderChanges({
    taskId: page.taskId, title: t?.title ?? "", project: s.projects.find((p) => p.id === t?.projectId)?.name ?? "",
    running: t?.state === "running", toReview: !!t && toReview(t), load: page.load, error: page.error, files: page.files,
    cut: d?.cut ?? 0, copy: d?.copy ?? false, open: d?.open ?? 0, branch: d?.branch ?? t?.branch ?? "", folder: d?.folder ?? "",
    ship: d?.ship, shipping: page.shipping, said: page.said, prUrl: d?.prUrl,
    points: d?.points ?? [], comments: d?.comments ?? [], review: d?.review, draft: page.draft, toggled: page.toggled, busy: page.busy,
  });
  if (html.value === drawn && root.childElementCount) return; // a live update that changes nothing here
  drawn = html.value;
  const top = root.scrollTop;
  const back = focusPath();
  mount(root, html);
  root.scrollTop = top;
  if (back) root.querySelector<HTMLElement>(back)?.focus({ preventScroll: true });
  for (const t of typed) {
    const again = root.querySelector<Field>(`#${t.id}`);
    if (!again) continue;
    again.value = t.value;
    again.setSelectionRange(t.from, t.to);
    if (t.focused) again.focus({ preventScroll: true });
  }
}

async function addComment(body: string): Promise<void> {
  if (!page?.draft || !body.trim()) return;
  try {
    const { comments } = await api.addTaskComment(page.taskId, { ...page.draft, body });
    if (!page?.data) return;
    const at = page.draft;
    page = { ...page, draft: undefined, data: { ...page.data, comments } };
    // The box goes away with its text, so nothing of it is carried over; the focus goes back to the line.
    root.querySelector("#chg-text")?.remove();
    draw();
    if (at) focusLine(at);
  } catch (e) { toastError(e instanceof Error ? e.message : String(e)); }
}

/** What has the focus now, as a selector that finds it again after a redraw. */
function focusPath(): string | undefined {
  const el = document.activeElement as HTMLElement | null;
  if (!el || !root.contains(el) || el.matches("input, textarea")) return undefined;
  const { action, id, file: to } = el.dataset;
  const file = el.closest<HTMLElement>(".chg-file")?.dataset.file;
  const row = el.closest<HTMLElement>(".chg-line")?.dataset;
  const at = file === undefined ? "" : `.chg-file[data-file="${CSS.escape(file)}"] `;
  if (row) return `${at}.chg-line[data-side="${row.side}"][data-line="${row.line}"] .chg-no`;
  if (el.matches("summary")) return file === undefined ? ".chg-points summary" : `${at}summary`;
  return action && `${at}[data-action="${action}"]${id ? `[data-id="${CSS.escape(id)}"]` : ""}${to ? `[data-file="${CSS.escape(to)}"]` : ""}`;
}

function focusLine(p: CommentPlace): void {
  fileBox(p.file)?.querySelector<HTMLElement>(`.chg-line[data-side="${p.side}"][data-line="${p.line}"] .chg-no`)?.focus();
}

function cancel(): void {
  const at = page?.draft;
  const text = root.querySelector<HTMLTextAreaElement>("#chg-text")?.value.trim();
  if (!page || !at || (text && !confirm("Throw away this comment?"))) return;
  page = { ...page, draft: undefined };
  draw();
  focusLine(at);
}

/** One button at a time: the others wait until it is done. */
async function busy(work: () => Promise<void>): Promise<void> {
  if (!page || page.busy) return;
  page = { ...page, busy: true };
  draw();
  try { await work(); } catch (e) { toastError(e instanceof Error ? e.message : String(e)); }
  if (page) { page = { ...page, busy: false }; draw(); }
}

async function removeCopy(): Promise<void> {
  const d = page?.data;
  if (!page || !d) return;
  const n = d.open ?? 0;
  const files = `${n} file${n === 1 ? "" : "s"}`;
  const text = n > 0
    ? `${files} in this copy ${n === 1 ? "has" : "have"} work that is not committed. If you remove the copy, that work and the saved points are gone and cannot be brought back.\n\nRemove it anyway?`
    : `Remove the copy? The branch ${d.branch} stays, with everything that is committed. The saved points go away.`;
  if (!confirm(text)) return;
  const id = page.taskId;
  await busy(async () => {
    let r = await api.removeTaskCopy(id, n > 0, false);
    // The rights ended since the screen was read; the click on Remove is the yes for this one step.
    if (r.needsAllow) r = await api.removeTaskCopy(id, n > 0, true);
    toastOk("The copy is removed. The branch stays.");
    await load(false);
  });
}

/** The place on the form is the yes: it names the branch, the repo and the branch it goes into. */
async function ship(title: string, body: string, pr: boolean): Promise<void> {
  if (!page || !title.trim()) return;
  const id = page.taskId;
  await busy(async () => {
    let r = await api.shipTask(id, title, body, pr, false);
    if (r.needsAllow) r = await api.shipTask(id, title, body, pr, true); // the click is the yes for this one step
    // Another task may be open by now: the answer belongs to the one that was sent.
    if (page?.taskId === id) page = { ...page, shipping: false, said: r };
    toastOk(r.made ? "The pull request is ready." : r.pushed ? "The branch is sent." : "The work is committed.");
    await load(false);
  });
}

async function goBack(point: string): Promise<void> {
  const p = page?.data?.points?.find((x) => x.id === point);
  if (!page || !p) return;
  if (!confirm(`Put the files of this task back to "${p.label}"?\n\nWhat is there now is saved as a point too, so you can return to it. The branch and your own folder stay as they are.`)) return;
  const id = page.taskId;
  await busy(async () => {
    let r = await api.restoreTaskCopy(id, point, false);
    if (r.needsAllow) r = await api.restoreTaskCopy(id, point, true); // the click is the yes for this one step
    toastOk(`The files are back to "${p.label}".`);
    await load(false);
  });
}

export const changesActions: Record<string, (el: HTMLElement) => void | Promise<void>> = {
  "changes-close": () => { page = undefined; store.set({ section: "chat", pane: "main" }); },
  "chg-reload": () => { if (page) { page = { ...page, load: "loading" }; draw(); void load(false); } },
  "chg-allow": () => { if (page) { page = { ...page, load: "loading" }; draw(); void load(true); } },
  "chg-goto": (el) => {
    const path = el.dataset.file ?? "";
    const box = fileBox(path);
    if (!page || !box) return;
    if (!box.hasAttribute("open")) { if (!page.toggled.delete(path)) page.toggled.add(path); draw(); }
    const now = fileBox(path);
    now?.scrollIntoView({ block: "start" });
    now?.querySelector("summary")?.focus({ preventScroll: true });
  },
  "chg-comment": (el) => {
    const row = el.closest<HTMLElement>(".chg-line");
    const file = el.closest<HTMLElement>(".chg-file")?.dataset.file;
    if (!page || !row || !file) return;
    page = { ...page, draft: { file, side: row.dataset.side === "old" ? "old" : "new", line: Number(row.dataset.line), quote: row.querySelector("code")?.textContent ?? "" } };
    draw();
    root.querySelector<HTMLTextAreaElement>("#chg-text")?.focus();
  },
  "chg-cancel": () => cancel(),
  "chg-delete": async (el) => {
    if (!page?.data) return;
    try {
      const { comments } = await api.deleteTaskComment(page.taskId, el.dataset.id ?? "");
      if (page?.data) { page = { ...page, data: { ...page.data, comments } }; draw(); }
    } catch (e) { toastError(e instanceof Error ? e.message : String(e)); }
  },
  "chg-take": (el) => busy(async () => {
    const p = page!, notes = p.data?.review?.notes ?? [], i = Number(el.dataset.note), n = placeNotes(p.files, notes)[i];
    if (!n?.file || !n.side || !n.line) return;
    const { comments } = await api.addTaskComment(p.taskId, { file: n.file, side: n.side, line: n.line, quote: notes[i].quote ?? "", body: n.text });
    if (page?.data) page = { ...page, data: { ...page.data, comments } };
  }),
  "chg-send": () => busy(async () => {
    await api.sendTaskComments(page!.taskId);
    toastOk("The worker has your comments.");
    await load(false);
  }),
  "chg-good": () => busy(async () => {
    await api.reviewedTask(page!.taskId);
    toastOk("Marked as good.");
  }),
  "chg-remove": () => removeCopy(),
  "chg-ship": () => {
    if (!page) return;
    page = { ...page, shipping: !page.shipping };
    draw();
    root.querySelector<HTMLElement>(page.shipping ? "#chg-title" : '.chg-actions [data-action="chg-ship"]')?.focus();
  },
  "chg-back": (el) => goBack(el.dataset.id ?? ""),
};
