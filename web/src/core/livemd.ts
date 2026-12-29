// CHAT-07: live markdown styling for the composer. A transparent-text textarea sits over a
// mirror that paints the same text with markdown styling, so the raw markdown stays the value
// that is sent and keyboard, IME, paste and mobile behaviour are the browser's own. Styling
// never changes glyph widths (colour, tint, underline only), or the caret would drift.
// Built with DOM nodes, not innerHTML (the app enforces Trusted Types).

type Kid = Node | string;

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
  m = /^(\s*(?:[-*+]|\d+[.)])\s(?:\[[ xX]\]\s)?)(.*)$/.exec(line);
  if (m) return [span("lm-li", m[1]!), ...inline(m[2]!)];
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

/** What a line is for the renderer: inside a code fence, a fence marker, a table row or plain. It depends on the
 *  lines above, so it is worked out for all lines (cheap string tests) and a line is redrawn only when its text
 *  or its kind changed. */
function kinds(lines: string[]): string[] {
  let fence = false;
  return lines.map((line, i) => {
    if (/^\s*(```|~~~)/.test(line)) { fence = !fence; return "F"; }
    if (fence) return "C";
    return /^\s*\|/.test(line) || (i > 0 && /^\s*\|/.test(lines[i - 1] ?? "") && line.includes("|")) ? "T" : "N";
  });
}

function lineNodes(line: string, kind: string): Kid[] {
  if (kind === "F" || kind === "C") return [span("lm-fence", line)];
  return block(line, kind === "T");
}

/** Puts a mirror behind the textarea; returns a function that re-syncs it (call after setting .value).
 *  Typing redraws only the line you are on, and the mirror takes the textarea's exact box (its edges, not a
 *  rounded pixel width), so the text wraps where the textarea wraps, also on a fractional or scaled screen. */
export function attachLiveMarkdown(ta: HTMLTextAreaElement): () => void {
  const wrap = ta.parentElement!;
  const mirror = document.createElement("div");
  mirror.className = "lm-mirror";
  mirror.setAttribute("aria-hidden", "true");
  wrap.insertBefore(mirror, ta);
  wrap.classList.add("lm-wrap");
  let rows: { key: string; el: HTMLElement }[] = [];
  let lastValue: string | undefined;
  const drawText = () => {
    const lines = ta.value.split("\n");
    const ks = kinds(lines);
    const last = lines.length - 1;
    const next: typeof rows = [];
    lines.forEach((line, i) => {
      // A trailing newline needs a visible last line so the mirror grows with the textarea.
      const tail = i < last ? "\n" : line === "" && last > 0 ? " " : "";
      const key = `${ks[i]}${tail}${line}`;
      const old = rows[i];
      if (old && old.key === key) { next.push(old); return; }
      const el = span("lm-line", ...lineNodes(line, ks[i]!), tail);
      if (old) old.el.replaceWith(el); else mirror.append(el);
      next.push({ key, el });
    });
    for (const gone of rows.slice(lines.length)) gone.el.remove();
    rows = next;
  };
  let edges = "";
  const sync = () => {
    if (ta.value !== lastValue) { lastValue = ta.value; drawText(); }
    // Right and bottom edges leave room for the textarea's scrollbar (the only difference between its box and its text area).
    const e = `${ta.offsetWidth - ta.clientWidth}|${ta.offsetHeight - ta.clientHeight}`;
    if (e !== edges) {
      edges = e;
      mirror.style.right = `${ta.offsetWidth - ta.clientWidth}px`;
      mirror.style.bottom = `${ta.offsetHeight - ta.clientHeight}px`;
    }
    if (mirror.scrollTop !== ta.scrollTop) mirror.scrollTop = ta.scrollTop;
  };
  ta.addEventListener("input", sync);
  ta.addEventListener("scroll", () => { mirror.scrollTop = ta.scrollTop; });
  new ResizeObserver(sync).observe(ta);
  sync();
  return sync;
}
