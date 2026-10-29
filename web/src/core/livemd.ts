// CHAT-07: live markdown styling for the composer. A transparent-text textarea sits over a
// mirror that paints the same text with markdown styling, so the raw markdown stays the value
// that is sent and keyboard, IME, paste and mobile behaviour are the browser's own. Styling
// never changes glyph widths (colour, tint, underline only), or the caret would drift.
// Built with DOM nodes, not innerHTML (the app enforces Trusted Types).

import { mount } from "./html";
import { highlightHtml } from "./codeblocks";

type Kid = Node | string;

/** Code as nodes with the highlighter's colour spans (the same one sent messages use); plain text when the language is unknown. */
function codeNodes(text: string, lang: string): Node[] {
  const t = document.createElement("template");
  mount(t, highlightHtml(text, lang));
  return [...t.content.childNodes];
}

/** Longer than this (characters) the mirror shows the text without markdown styling. */
const BIG = 8000;

const span = (cls: string, ...kids: Kid[]): HTMLSpanElement => {
  const s = document.createElement("span");
  s.className = cls;
  s.append(...kids);
  return s;
};

/** Inline spans on one line: code, bold, strike, italic, links. */
function inline(line: string): Kid[] {
  const out: Kid[] = [];
  const re = /(`[^`\n]+`)|(\*\*[^*\n]+\*\*|__[^_\n]+__)|(~~[^~\n]+~~)|(\*[^*\s][^*\n]*\*|_[^_\s][^_\n]*_)|(\[[^\]\n]*\]\([^)\n]*\))/g;
  let last = 0;
  for (let m = re.exec(line); m; m = re.exec(line)) {
    out.push(line.slice(last, m.index));
    const cls = m[1] ? "lm-code" : m[2] ? "lm-b" : m[3] ? "lm-s" : m[4] ? "lm-i" : "lm-link";
    out.push(span(cls, m[0]));
    last = m.index + m[0].length;
  }
  out.push(line.slice(last));
  return out;
}

function block(line: string, inTable: boolean): Kid[] {
  let m = /^(\s{0,3}#{1,6}\s)(.*)$/.exec(line);
  if (m) return [span("lm-h", span("lm-mark", m[1]!), ...inline(m[2]!))];
  m = /^(\s*>\s?)(.*)$/.exec(line);
  if (m) return [span("lm-quote", span("lm-mark", m[1]!), ...inline(m[2]!))];
  // A list item: a bullet is drawn as a real dot over the typed character (which keeps its width, so the caret
  // stays put); a number stays as typed. Both in the list colour.
  m = /^(\s*)([-*+]|\d+[.)])(\s(?:\[[ xX]\]\s)?)(.*)$/.exec(line);
  if (m) return [span("lm-li", m[1]!, /^[-*+]$/.test(m[2]!) ? span(m[2] === "-" ? "lm-dot dash" : "lm-dot", m[2]!) : m[2]!, m[3]!), ...inline(m[4]!)];
  if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) return [span("lm-mark", line)];
  if (inTable || /^\s*\|.*\|\s*$/.test(line)) {
    const kids: Kid[] = [];
    line.split("|").forEach((c, i) => {
      if (i) kids.push(span("lm-mark", "|"));
      if (/^[\s:-]+$/.test(c)) kids.push(span("lm-mark", c));
      else kids.push(...inline(c));
    });
    return [span("lm-row", ...kids)];
  }
  return inline(line);
}

/** Nodes for the mirror: the same text as `src`, newlines kept. */
export function liveMarkdown(src: string): DocumentFragment {
  const lines = src.split("\n");
  const frag = document.createDocumentFragment();
  const closes = (l: string) => /^\s*(```|~~~)\s*$/.test(l);
  let i = 0;
  while (i < lines.length) {
    const line = lines[i]!;
    if (i) frag.append("\n");
    const open = /^\s*(?:```|~~~)\s*([\w+#-]*)/.exec(line);
    if (open) {
      // A fenced block: the fence lines, and the code between them coloured for the language named on the first.
      frag.append(span("lm-fence", line));
      let j = i + 1;
      while (j < lines.length && !closes(lines[j]!)) j++;
      if (j > i + 1) frag.append("\n", span("lm-fence lm-code-body", ...codeNodes(lines.slice(i + 1, j).join("\n"), (open[1] ?? "").toLowerCase())));
      if (j < lines.length) frag.append("\n", span("lm-fence", lines[j]!));
      i = j + 1;
      continue;
    }
    const inTable = /^\s*\|/.test(line) || (i > 0 && /^\s*\|/.test(lines[i - 1] ?? "") && line.includes("|"));
    frag.append(...block(line, inTable));
    i++;
  }
  // A trailing newline needs a visible last line so the mirror grows with the textarea.
  if (src.endsWith("\n")) frag.append(" ");
  return frag;
}

/** Puts a mirror behind the textarea; returns a function that re-syncs it (call after setting .value). */
export function attachLiveMarkdown(ta: HTMLTextAreaElement): () => void {
  // A phone keyboard composes text in place and the transparent-text mirror made typing slow and laggy there:
  // on a touch screen the box stays a plain textarea (no styling, nothing to keep in sync).
  if (typeof matchMedia === "function" && matchMedia("(pointer: coarse)").matches) return () => {};
  const wrap = ta.parentElement!;
  const mirror = document.createElement("div");
  mirror.className = "lm-mirror";
  mirror.setAttribute("aria-hidden", "true");
  wrap.insertBefore(mirror, ta);
  wrap.classList.add("lm-wrap");
  // Only a changed text is painted again (the input, autosize and resize paths all call this), and a very
  // long text is shown plain: styling it on every key is what made typing slow.
  let last: string | undefined;
  const sync = () => {
    const v = ta.value;
    if (v !== last) {
      last = v;
      mirror.replaceChildren(v.length > BIG ? document.createTextNode(v.endsWith("\n") ? `${v} ` : v) : liveMarkdown(v));
    }
    const w = `${ta.clientWidth}px`; // a scrollbar narrows the text; wrap the same
    const h = `${ta.clientHeight}px`;
    if (mirror.style.width !== w) mirror.style.width = w;
    if (mirror.style.height !== h) mirror.style.height = h;
    mirror.scrollTop = ta.scrollTop;
  };
  ta.addEventListener("input", sync);
  ta.addEventListener("scroll", () => { mirror.scrollTop = ta.scrollTop; });
  new ResizeObserver(sync).observe(ta);
  sync();
  return sync;
}
