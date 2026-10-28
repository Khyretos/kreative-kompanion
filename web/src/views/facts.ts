// FACTS: the Facts tab: what Kompanion remembers for this chat's project and for this chat.
// Add, edit in place and delete (with Undo); search over names and values; flagged facts first.
import { html, type SafeHtml } from "../core/html";
import { relTime } from "../core/time";
import { highlightHtml } from "../core/codeblocks";
import { markdownHtml } from "../core/markdown";
import { peekOf, shapeLabel, shapeOf, type Shape } from "../core/factformat";
import { styleOf, textOn, type CardKind } from "../core/cardtypes";
import type { Fact, FactKind, FactsView } from "../api/types";
import { currentCardStyle } from "./conversation";
import { fa } from "./faicons";
import { icon } from "./icons";

export const KINDS: { id: FactKind; label: string }[] = [
  { id: "text", label: "Text" },
  { id: "path", label: "Path" },
  { id: "url", label: "Link" },
  { id: "location", label: "Place" },
  { id: "other", label: "Other" },
];

export interface FactsUi {
  view?: FactsView;
  projectName?: string;
  query: string;
  editingId?: string;
  hidden: string[]; // deleted, waiting for Undo
}

function matches(f: Fact, q: string): boolean {
  if (!q) return true;
  const hay = `${f.key}\n${f.value}`.toLowerCase();
  return q.toLowerCase().split(/\s+/).filter(Boolean).every((w) => hay.includes(w));
}

function kindSelect(name: string, current: FactKind, id: string): SafeHtml {
  return html`<select name="${name}" id="${id}" aria-label="Kind">${KINDS.map((k) => html`<option value="${k.id}" ${k.id === current ? "selected" : ""}>${k.label}</option>`)}</select>`;
}

/** Facts the user opened (a card is closed until it is clicked; a re-draw keeps what was opened). */
export const openFacts = new Set<string>();

/** The icon and the colour of a card by the kind of fact; the colours are the command cards' own. */
const KIND_LOOK: Record<FactKind, { icon: string; card: CardKind }> = {
  text: { icon: "comment", card: "read" },
  path: { icon: "folder", card: "edit" },
  url: { icon: "globe", card: "network" },
  location: { icon: "thumbtack", card: "system" },
  other: { icon: "box", card: "git" },
};

/** The whole value, drawn as what it is: a link, a path, highlighted code, Markdown or plain words. */
function bodyView(f: Fact, shape: Shape): SafeHtml {
  switch (shape.type) {
    case "link": return html`<a class="fact-full" href="${shape.url}" target="_blank" rel="noopener noreferrer">${shape.url}</a>`;
    case "path": return html`<code class="fact-full fact-code">${f.value}</code>`;
    case "code": return html`<pre class="fact-full fact-code hljs"><code>${highlightHtml(shape.text, shape.lang)}</code></pre>`;
    case "markdown": return html`<div class="fact-full fact-md">${markdownHtml(f.value)}</div>`;
    default: return html`<div class="fact-full fact-plain">${f.value}</div>`;
  }
}

/** The first line, shown while the card is closed (a link stays a link you can click). */
function peekView(f: Fact, shape: Shape): SafeHtml {
  const { line, more } = peekOf(f.value, shape);
  const rest = more ? html`<span class="fact-more">+${more} ${more === 1 ? "line" : "lines"}</span>` : "";
  if (shape.type === "link") return html`<a class="fact-value" href="${shape.url}" target="_blank" rel="noopener noreferrer">${shape.url}</a>`;
  const mono = shape.type === "code" || shape.type === "path";
  return html`<span class="fact-value${mono ? " mono" : ""}">${line}</span>${rest}`;
}

function row(f: Fact, canEdit: boolean, editing: boolean): SafeHtml {
  if (editing) {
    return html`<li class="fact editing"><form class="fact-edit" data-id="${f.id}">
      <label class="sr-only" for="fact-key-${f.id}">Name</label>
      <input name="key" id="fact-key-${f.id}" value="${f.key}" maxlength="80" required>
      <label class="sr-only" for="fact-value-${f.id}">Value</label>
      <textarea name="value" id="fact-value-${f.id}" rows="6" maxlength="2000" required spellcheck="false">${f.value}</textarea>
      <div class="fact-actions">${kindSelect("kind", f.kind, `fact-kind-${f.id}`)}
        <button class="btn small primary" type="submit">Save</button>
        <button class="btn small" type="button" data-action="fact-cancel">Cancel</button></div>
    </form></li>`;
  }
  const who = f.source === "user" ? "you" : "Kompanion";
  const kind = KINDS.find((k) => k.id === f.kind)?.label ?? f.kind;
  const shape = shapeOf(f.value, f.kind);
  const look = KIND_LOOK[f.kind] ?? KIND_LOOK.other;
  const color = styleOf(look.card, currentCardStyle()).color;
  // "Other" says nothing about the contents: its icon follows what the value is (a command or code, a document).
  const glyph = f.kind !== "other" ? look.icon : shape.type === "code" ? "terminal" : shape.type === "markdown" ? "file-lines" : look.icon;
  const open = openFacts.has(f.id);
  return html`<li class="fact fact-card${f.flaggedAt ? " flagged" : ""}${open ? " is-open" : ""}" data-id="${f.id}">
    <details class="fact-details" ${open ? "open" : ""}>
      <summary data-action="fact-toggle" data-id="${f.id}" title="${f.key}">
        <span class="fact-head">
          <span class="fact-ico" style="--kind:${color};--kind-fg:${textOn(color)}">${fa(glyph)}</span>
          <span class="fact-key">${f.key}</span>
          <span class="fact-tags">
            ${f.flaggedAt ? html`<span class="fact-alert" aria-hidden="true" title="May be out of date">${icon("alert")}</span>` : ""}
            ${canEdit ? html`<span class="fact-buttons">
              <button class="icon-btn" type="button" data-action="fact-edit" data-id="${f.id}" aria-label="Edit ${f.key}" title="Edit">${icon("edit")}</button>
              <button class="icon-btn" type="button" data-action="fact-delete" data-id="${f.id}" aria-label="Delete ${f.key}" title="Delete">${icon("trash")}</button>
            </span>` : ""}
          </span>
        </span>
      </summary>
      ${bodyView(f, shape)}
    </details>
    <div class="fact-peek" data-action="fact-toggle" data-id="${f.id}">${peekView(f, shape)}</div>
    <div class="fact-foot">
      <span class="fact-meta">${f.flaggedAt ? html`<span class="fact-flag" title="A step found this path missing: check it and edit it">${icon("alert")} May be out of date</span>` : ""}
        <span class="chip fact-kind">${kind}</span> Set by ${who} · ${relTime(f.updatedAt)}</span>
      <span class="fact-foot-tools"><span class="fact-shape">${shapeLabel(shape)}</span>
        <button class="icon-btn fact-copy" type="button" data-action="fact-copy" data-id="${f.id}" aria-label="Copy ${f.key}" title="Copy">${icon("copy")}</button></span>
    </div>
  </li>`;
}

function group(title: string, scope: "project" | "chat", list: Fact[] | undefined, canEdit: boolean, ui: FactsUi, hint: string): SafeHtml {
  if (!list) return html``;
  const shown = list.filter((f) => !ui.hidden.includes(f.id) && matches(f, ui.query));
  const total = list.filter((f) => !ui.hidden.includes(f.id)).length;
  const sid = `${scope}`;
  return html`<section class="facts-group" data-scope="${scope}" aria-labelledby="facts-h-${sid}">
    <h3 id="facts-h-${sid}">${title} <span class="count">${total}</span></h3>
    <p class="facts-hint">${hint}</p>
    ${canEdit ? html`<form class="fact-add" data-scope="${scope}">
      <label class="sr-only" for="fact-add-key-${sid}">Name</label>
      <input name="key" id="fact-add-key-${sid}" placeholder="Name, e.g. Deploy command" maxlength="80" required>
      <label class="sr-only" for="fact-add-value-${sid}">Value</label>
      <input name="value" id="fact-add-value-${sid}" placeholder="Value: a note, path, link, place…" maxlength="2000" required>
      <div class="fact-actions">${kindSelect("kind", "text", `fact-add-kind-${sid}`)}<button class="btn small primary" type="submit">${icon("plus")} Add</button></div>
    </form>` : html`<p class="facts-hint">You can read these facts; the owner or an editor changes them.</p>`}
    ${shown.length ? html`<ul class="facts-list">${shown.map((f) => row(f, canEdit, ui.editingId === f.id))}</ul>`
      : html`<p class="facts-empty">${ui.query && total ? "No fact matches your search." : "No facts yet."}</p>`}
  </section>`;
}

export function renderFacts(ui: FactsUi): SafeHtml {
  const v = ui.view;
  if (!v) return html`<p class="facts-empty">Open a chat or pick a project to see what Kompanion remembers for it.</p>`;
  return html`<div class="facts-pane">
    <p class="facts-intro">Kompanion reads these in every answer and saves its own. Never put passwords or tokens here: write where they live.</p>
    <label class="sr-only" for="facts-q">Search facts</label>
    <input type="search" id="facts-q" class="facts-search" placeholder="Search facts" value="${ui.query}">
    ${v.project ? group(ui.projectName ? `Project · ${ui.projectName}` : "Project", "project", v.project, !!v.canEditProject, ui, "Every chat in this project sees these.") : ""}
    ${v.chat ? group("This chat", "chat", v.chat, !!v.canEditChat, ui, "Only this chat sees these.") : ""}
  </div>`;
}
