// REVIEW-01: the changes of one task: its files, their lines, and the user's comments on them.

import { html, type SafeHtml } from "../core/html";
import { icon } from "./icons";
import type { DiffFile, DiffLine } from "../core/diff";
import { placeNotes, type PlacedNote, type ReviewNote } from "../core/notes";

export const BIG_FILE = 400;

export interface ReviewComment {
  id: string;
  file: string;
  side: "old" | "new";
  line: number;
  quote: string;
  body: string;
  state: "open" | "sent" | "done";
  createdAt: string;
}

export interface CommentPlace {
  file: string;
  side: "old" | "new";
  line: number;
  quote: string;
}

/** UNDO-01: the copy as it was at some moment; `at` in seconds. */
export interface SavedPoint { id: string; label: string; at: number }

/** SHIP-01: where a pull request would go; `site` and `repo` are null for a remote without pull requests. */
export interface ShipTarget { remote: string; base: string; site: string | null; repo: string | null }
/** What happened when the work was sent. `link`: the pull request, or the page to make it by hand (`made` false). */
export interface ShipSaid { needsAllow?: boolean; committed: boolean; pushed: boolean; made: boolean; link: string | null; why: string | null }

/** In `toggled` for the list of saved points: no file has an empty name. */
export const POINTS_FOLD = "";

/** The reviewer's newest round. */
export interface Review { round: number; ok: boolean; notes: ReviewNote[] }

export interface ChangesView {
  taskId: string;
  title: string;
  project: string;
  running: boolean;
  toReview: boolean;
  load: "loading" | "ready" | "allow" | "error";
  error?: string;
  files: DiffFile[];
  cut: number;
  copy: boolean;
  open: number;
  branch: string;
  folder: string;
  points: SavedPoint[];
  ship?: ShipTarget | null; // undefined: the runner cannot do it; null: the project has no remote
  shipping?: boolean; // the form is open
  said?: ShipSaid;
  prUrl?: string | null;
  comments: ReviewComment[];
  review?: Review | null;
  draft?: CommentPlace;
  toggled: ReadonlySet<string>;
  busy: boolean;
}

// (Claude rewrote the drawing below after three failed model drafts: SafeHtml joined as text, lines away from their piece.)
const plural = (n: number, one: string, many = one + "s"): string => `${n} ${n === 1 ? one : many}`;
const sideOf = (l: DiffLine): "old" | "new" => (l.kind === "del" ? "old" : "new");
const numberOf = (l: DiffLine): number => (l.kind === "del" ? l.old : l.new) ?? 0;
const where = (side: "old" | "new", line: number): string => (side === "old" ? `old line ${line}` : `line ${line}`);
const off = (busy: boolean) => (busy ? html`disabled` : "");

/** Long files and removed ones start closed; a click turns that around. */
function isOpen(f: DiffFile, v: ChangesView): boolean {
  const starts = f.kind !== "removed" && f.hunks.reduce((n, h) => n + h.lines.length, 0) <= BIG_FILE;
  return v.toggled.has(f.path) ? !starts : starts;
}

const counts = (added: number, removed: number): SafeHtml => html`<span class="lines"><span class="add">+${added}</span> <span class="del">-${removed}</span></span>`;

const CHIPS = { added: "New", removed: "Removed", renamed: "Renamed", changed: "" };
const chip = (f: DiffFile) => (CHIPS[f.kind] ? html`<span class="chip">${CHIPS[f.kind]}</span>` : "");

const STATES = { open: "Not sent yet", sent: "The worker has it", done: "Handled" };
/** The worker had it, and was stopped or gave up: it can be sent again. */
const unfinished = (v: ChangesView, c: ReviewComment): boolean => c.state === "sent" && !v.running;
const commentBox = (v: ChangesView, c: ReviewComment): SafeHtml => html`<article class="chg-note s-${c.state}"><p class="chg-body">${c.body}</p>
  <footer class="item-detail"><span>${unfinished(v, c) ? "The worker stopped before this was done" : STATES[c.state]}</span>${c.state === "open" ? html`<button class="link" type="button" data-action="chg-delete" data-id="${c.id}">Delete</button>` : ""}</footer></article>`;

/** What the reviewer said in its newest round, each note with the line it is about when that was found. */
const placedOf = new WeakMap<ChangesView, PlacedNote[]>(); // asked for every line, worked out once
function reviewNotes(v: ChangesView): PlacedNote[] {
  const all = placedOf.get(v) ?? placeNotes(v.files, v.review?.notes ?? []);
  placedOf.set(v, all);
  return all;
}
/** A note with a line becomes the user's own comment with one press. (Its place in the list is its name.) */
const reviewBox = (v: ChangesView, n: PlacedNote, i: number): SafeHtml => {
  const taken = v.comments.some((c) => c.file === n.file && c.side === n.side && c.line === n.line && c.body === n.text);
  return html`<article class="chg-note by-reviewer"><h3 class="chg-by">${icon("eye")} Reviewer</h3>${n.file && !n.line ? html`<p class="item-detail"><code>${n.file}</code></p>` : ""}<p class="chg-body">${n.text}</p>
  ${n.line && !v.running && v.copy && !taken ? html`<footer class="item-detail"><button class="btn small" type="button" data-action="chg-take" data-note="${i}" ${off(v.busy)}>Make it my comment</button></footer>` : ""}</article>`;
};

function review(v: ChangesView): SafeHtml | "" {
  const all = reviewNotes(v);
  if (!v.review || !all.length) return "";
  const loose = all.map((n, i) => ({ n, i })).filter(({ n }) => !n.line), placed = all.length - loose.length;
  const how = v.running ? "The worker is on it." : v.review.ok ? "The reviewer said yes, with a remark." : "The worker did not get these done.";
  const there = placed ? ` ${plural(placed, "note stands", "notes stand")} on ${placed === 1 ? "its line" : "their lines"} below.` : "";
  return html`<section class="chg-review"><h2 class="section-head">Review, round ${v.review.round}</h2><p class="muted">${how}${there}</p>${loose.map(({ n, i }) => reviewBox(v, n, i))}</section>`;
}

const form = (d: CommentPlace): SafeHtml => html`<form class="chg-form" data-form="chg-comment">
  <label for="chg-text">Comment on ${where(d.side, d.line)}</label>
  <textarea id="chg-text" name="body" rows="3" required placeholder="What should change here?"></textarea>
  <div class="chg-form-actions"><button class="btn primary small" type="submit">Add comment</button><button class="btn small" type="button" data-action="chg-cancel">Cancel</button></div></form>`;

function lineRow(f: DiffFile, l: DiffLine, first: boolean, v: ChangesView): SafeHtml {
  const n = numberOf(l), side = sideOf(l);
  const here = (p: { file?: string; side?: string; line?: number }): boolean => p.file === f.path && p.side === side && p.line === n;
  return html`<div class="chg-line ${l.kind}" data-side="${side}" data-line="${n}"><button class="chg-no" type="button" data-action="chg-comment" tabindex="${first ? "0" : "-1"}" aria-label="Comment on ${where(side, n)}">${n}</button><span class="chg-sign" aria-hidden="true">${l.kind === "add" ? "+" : l.kind === "del" ? "-" : ""}</span><code>${l.text}</code></div>
    ${reviewNotes(v).map((r, i) => (here(r) ? reviewBox(v, r, i) : ""))}${v.comments.filter(here).map((c) => commentBox(v, c))}${v.draft && here(v.draft) ? form(v.draft) : ""}`;
}

function fileBox(f: DiffFile, v: ChangesView): SafeHtml {
  const open = isOpen(f, v);
  const lines = () => f.binary ? html`<p class="muted chg-empty">Not a text file, so there are no lines to show.</p>`
    : !f.hunks.length ? html`<p class="muted chg-empty">No lines changed.</p>`
    : f.hunks.map((h) => html`<p class="chg-hunk">Line ${h.lines[0]?.new ?? h.lines[0]?.old ?? 0} <span>${h.heading}</span></p>${h.lines.map((l, i) => lineRow(f, l, i === 0, v))}`);
  return html`<details class="chg-file" data-file="${f.path}"${open ? html` open` : ""}>
    <summary><h2 class="chg-path item-title">${f.path}</h2>${chip(f)}${f.oldPath ? html`<span class="item-detail">was <code>${f.oldPath}</code></span>` : ""}${counts(f.added, f.removed)}</summary>
    ${open ? lines() : ""}</details>`;
}

function fileLink(f: DiffFile, v: ChangesView): SafeHtml {
  const n = v.comments.filter((c) => c.file === f.path).length + reviewNotes(v).filter((r) => r.file === f.path && r.line).length;
  return html`<button class="chg-item" type="button" data-action="chg-goto" data-file="${f.path}"><span class="chg-name">${f.path}</span>${chip(f)}${n ? html`<span class="count" title="${plural(n, "comment")}">${n}</span>` : ""}${counts(f.added, f.removed)}</button>`;
}

function buttons(v: ChangesView): SafeHtml {
  const open = v.comments.filter((c) => c.state === "open" || unfinished(v, c)).length;
  const main = !v.shipping && !open;
  return html`<div class="chg-actions">
    ${open ? html`<button class="${v.shipping ? "btn" : "btn primary"}" type="button" data-action="chg-send" ${off(v.busy)}>${icon("send")} Send ${plural(open, "comment")}</button>` : ""}
    ${v.toReview ? html`<button class="${main ? "btn primary" : "btn"}" type="button" data-action="chg-good" ${off(v.busy)}>${icon("check")} Looks good</button>` : ""}
    ${canShip(v) ? html`<button class="btn" type="button" data-action="chg-ship" aria-expanded="${v.shipping ? "true" : "false"}" ${off(v.busy)}>${icon("diff")} ${v.prUrl ? "Send again" : v.ship ? "Pull request" : "Commit"}</button>` : ""}
    ${!v.running && v.copy ? html`<button class="btn danger" type="button" data-action="chg-remove" ${off(v.busy)}>${icon("trash")} Remove the copy</button>` : ""}</div>`;
}

const canShip = (v: ChangesView): boolean => v.ship !== undefined && !v.running && v.copy && v.files.length > 0;
const web = (url: string | null | undefined): url is string => !!url && /^https?:\/\//.test(url);

function shipForm(v: ChangesView): SafeHtml {
  const t = v.ship;
  const place = !t ? html`This project has no remote, so the work is only committed.`
    : t.site ? html`Only the branch <code>${v.branch}</code> goes to <strong>${t.site.replace(/^https?:\/\//, "")}/${t.repo}</strong>, as a pull request into <code>${t.base}</code>.`
    : html`Only the branch <code>${v.branch}</code> goes to <strong>${t.remote}</strong>.`;
  const send = v.prUrl ? "Commit and send" : t?.site ? "Commit and make pull request" : "Commit and send the branch";
  return html`<form class="chg-shipform" data-form="chg-ship"><p>${place} Everything on this page is committed.</p>
    <label for="chg-title">Title</label><input id="chg-title" name="title" value="${v.title}" required maxlength="200" autocomplete="off">
    <label for="chg-body">Description (optional)</label><textarea id="chg-body" name="body" rows="3"></textarea>
    <div class="chg-form-actions">${t ? html`<button class="btn primary small" type="submit" name="pr" value="1" ${off(v.busy)}>${send}</button><button class="btn small" type="submit" name="pr" value="" ${off(v.busy)}>Only commit</button>`
      : html`<button class="btn primary small" type="submit" name="pr" value="" ${off(v.busy)}>Commit</button>`}<button class="btn small" type="button" data-action="chg-ship">Cancel</button></div></form>`;
}

/** The way to the pull request, or what went wrong on the way there. */
function shipNote(v: ChangesView): SafeHtml | "" {
  const s = v.said;
  if (s?.why && s.pushed) return html`<p class="chg-said" role="status">The branch is sent, but the pull request is not made: ${s.why}. ${web(s.link) ? html`<a href="${s.link}" target="_blank" rel="noopener">Make it on the site</a>` : ""}</p>`;
  if (s?.why) return html`<p class="chg-said" role="alert">The work is committed, but not sent: ${s.why}.</p>`;
  return web(v.prUrl) ? html`<p class="chg-said"><a href="${v.prUrl}" target="_blank" rel="noopener">Open the pull request</a></p>` : "";
}

function savedPoints(v: ChangesView): SafeHtml | "" {
  if (v.running || !v.copy || !v.points.length) return "";
  const open = v.toggled.has(POINTS_FOLD);
  const at = (p: SavedPoint): string => new Date(p.at * 1000).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
  return html`<details class="chg-points"${open ? html` open` : ""}><summary><h2 class="section-head">Saved points</h2><span class="count">${v.points.length}</span></summary>
    ${open ? html`<ul>${v.points.map((p) => html`<li><span class="chg-label">${p.label}</span><span class="item-detail">${at(p)}</span><button class="btn small" type="button" data-action="chg-back" data-id="${p.id}" aria-label="Go back to ${p.label}" ${off(v.busy)}>Go back</button></li>`)}</ul>` : ""}</details>`;
}

function ready(v: ChangesView): SafeHtml {
  const sum = (key: "added" | "removed"): number => v.files.reduce((n, f) => n + f[key], 0);
  const lost = v.comments.filter((c) => !v.files.some((f) => f.path === c.file && f.hunks.some((h) => h.lines.some((l) => sideOf(l) === c.side && numberOf(l) === c.line))));
  return html`<p class="chg-sum">${plural(v.files.length, "file")} ${counts(sum("added"), sum("removed"))} on the branch <code>${v.branch}</code>${v.files.length ? ". Press a line number to comment on that line." : ""}</p>
    ${v.running ? html`<p class="muted" role="status">The task is still working, so this can change.</p>` : ""}
    ${shipNote(v)}
    ${v.shipping && canShip(v) ? shipForm(v) : ""}
    ${savedPoints(v)}
    ${review(v)}
    ${v.files.length ? "" : html`<p class="muted">This task changed no files.</p>`}
    ${v.files.length > 1 ? html`<nav class="chg-list" aria-label="Changed files">${v.files.map((f) => fileLink(f, v))}</nav>` : ""}
    ${v.files.map((f) => fileBox(f, v))}
    ${v.cut > 0 ? html`<p class="muted">${plural(v.cut, "more file", "more files")} ${v.cut === 1 ? "is" : "are"} not shown, because there is too much to send. They are in the copy.</p>` : ""}
    ${lost.length ? html`<section class="chg-lost"><h2 class="section-head">Comments on lines that are gone</h2>${lost.map((c) => html`<p class="item-detail">${c.file}, ${where(c.side, c.line)}</p>${commentBox(v, c)}`)}</section>` : ""}`;
}

function content(v: ChangesView): SafeHtml {
  if (v.load === "loading") return html`<p class="muted" role="status">Reading the changes from the computer…</p>`;
  if (v.load === "allow") return html`<div class="chg-ask"><p>To show the changes, Kompanion runs Git in <code>${v.folder}</code>. It has no right to run commands there without asking.</p><button class="btn primary" type="button" data-action="chg-allow">Allow it once</button></div>`;
  if (v.load === "error") return html`<div class="chg-ask" role="alert"><p>${v.error ?? "Something went wrong."}</p><button class="btn" type="button" data-action="chg-reload">Try again</button></div>`;
  return ready(v);
}

export function renderChanges(v: ChangesView): SafeHtml {
  return html`<div class="changes"><header class="chg-head"><button class="icon-btn" type="button" data-action="changes-close" aria-label="Back to the task">${icon("back")}</button>
    <div class="chg-title"><h1 class="page-title">Changes</h1><p class="muted">${v.project} / <strong>${v.title}</strong></p></div>
    ${v.load === "ready" ? buttons(v) : ""}</header>${content(v)}</div>`;
}
