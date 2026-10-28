// FACT-CARD: how a fact's value is shown. A fact is saved exactly as it was typed, so its shape is read from the text:
// a link, a path, a piece of code (fenced or bare, with its language), Markdown, or plain words. Pure functions, no DOM.
import type { FactKind } from "../api/types";

export type Shape =
  | { type: "link"; url: string }
  | { type: "path" }
  | { type: "code"; lang: string; text: string }
  | { type: "markdown" }
  | { type: "plain" };

/** One fenced block that is the whole value: ```lang ... ``` */
const WHOLE_FENCE = /^```([\w+#.-]*)[ \t]*\n([\s\S]*?)\n?```$/;

/** The first word of a shell command line. */
const SHELL_START = /^(?:\$\s+|sudo\s|(?:git|docker|docker-compose|cargo|npm|npx|pnpm|yarn|ssh|scp|rsync|cd|ls|cat|curl|wget|python3?|node|make|cmake|ctest|systemctl|journalctl|apt|apt-get|pacman|paru|chmod|chown|mkdir|rm|cp|mv|export|echo|grep|sed|awk|find|tar|kubectl|helm|psql|sqlite3|brew|pip3?|go|rustup|flatpak|tmux|source|ln|kill|ps|df|du|ping)\b)/;

/** The tools whose short form ("git status", "docker ps", "npm test") is taken for a command with no flag or path. */
const SHORT = /^(?:git|docker|docker-compose|cargo|npm|npx|pnpm|yarn|make|cmake|ctest|systemctl|journalctl|kubectl|helm|ssh|cd|ls|pip3?|python3?|node|brew|apt|pacman|paru)\s+\S+/;

/** A line that is a command: it starts like one and has a flag, a path or an operator, or is a short use of a known tool
 *  (prose that happens to begin with "go" or "git" does not). */
function command(line: string): boolean {
  const s = line.trim();
  if (!SHELL_START.test(s)) return false;
  if (/\s-{1,2}\w|[/|&;$=~<>]/.test(s)) return true;
  return /^\S+(\s+\S+){1,2}$/.test(s) && SHORT.test(s);
}

/** The language of a piece of code with no fence, or null when it reads as words. */
export function guessLang(text: string): string | null {
  const t = text.trim();
  if (!t) return null;
  const lines = t.split("\n").filter((l) => l.trim());
  if (/^(diff --git |--- .+\n\+\+\+ |@@ .+ @@)/m.test(t)) return "diff";
  if (/^FROM\s+\S+/m.test(t) && /^(RUN|COPY|CMD|ENTRYPOINT|WORKDIR|ENV)\s/m.test(t)) return "dockerfile";
  if (/^\s*(select|insert\s+into|update|delete\s+from|create\s+(table|index|view)|alter\s+table|drop\s+table|with\s+\w+\s+as)\b/i.test(t) && /\b(from|into|set|table|values|where|as)\b/i.test(t)) return "sql";
  if (/^<\?xml/.test(t) || /^<([a-z][\w-]*)(\s[^>]*)?>[\s\S]*<\/\1>\s*$/i.test(t)) return "html";
  // A script or one command: every line is a command, a continuation (indented, && or |) or a comment, and one is a command.
  if (lines.some(command) && lines.every((l) => command(l) || /^\s/.test(l) || /^(#|&&|\|)/.test(l.trim()))) return "bash";
  const keys = lines.filter((l) => /^\s*[\w.-]+:(\s|$)/.test(l)).length;
  if (keys >= 2 && lines.every((l) => /^([\w.-]+:(\s|$)|\s+\S|-\s|#)/.test(l))) return "yaml";
  const assigns = lines.filter((l) => /^[\w."-]+\s*=\s*\S/.test(l)).length;
  const others = lines.filter((l) => !l.startsWith("#") && !/^\[[\w.-]+\]\s*$/.test(l) && !/^[\w."-]+\s*=\s*\S/.test(l)).length;
  if (assigns >= 1 && others === 0 && (assigns >= 2 || /^\[[\w.-]+\]\s*$/m.test(t))) return "toml";
  if (/^\s*(fn |pub fn |let mut |impl |use [\w:]+;|struct \w+|enum \w+)/m.test(t) && /[;{}]/.test(t)) return "rust";
  if (/^\s*(def |class \w+[(:]|import \w+|from \w+ import |print\()/m.test(t) && !/[;{]\s*$/m.test(t)) return "python";
  if (/(=>|\bconst |\blet |\bfunction\b|\bimport .* from |\bexport (default |const |function |interface ))/.test(t) && /[;{}()]/.test(t)) {
    return /(: (string|number|boolean)\b|\binterface \w|<\w+>\()/.test(t) ? "typescript" : "javascript";
  }
  if (/^[^{}]*\{[^}]*:[^}]*;[^}]*\}/m.test(t)) return "css";
  return null;
}

const MARKDOWN = [
  /^#{1,6}\s+\S/m, // heading
  /^\s*>\s+\S/m, // quote
  /^\s*([-*+]|\d+[.)])\s+\S/m, // list
  /\*\*[^*\n]+\*\*/, // bold
  /\[[^\]\n]+\]\([^)\s]+\)/, // link
  /`[^`\n]+`/, // inline code
  /^\s*\|.+\|\s*$/m, // table row
  /^```/m, // fence
  /^\s*---+\s*$/m, // rule
];

export const looksMarkdown = (text: string): boolean => MARKDOWN.some((re) => re.test(text));

function json(text: string): boolean {
  const t = text.trim();
  if (!/^[{[]/.test(t)) return false;
  try {
    JSON.parse(t);
    return true;
  } catch {
    return false;
  }
}

/** What a fact's value is: decided by its kind first (a link, a place), then by what the text looks like. */
export function shapeOf(value: string, kind: FactKind): Shape {
  const t = value.trim();
  if (/^https?:\/\/\S+$/i.test(t) && (kind === "url" || !t.includes("\n"))) return { type: "link", url: t };
  if ((kind === "path" || kind === "location") && !t.includes("\n")) return { type: "path" };
  const fence = WHOLE_FENCE.exec(t);
  if (fence) return { type: "code", lang: fence[1] || guessLang(fence[2]) || "text", text: fence[2] };
  if (json(t)) return { type: "code", lang: "json", text: t };
  if (!/^```/m.test(t)) {
    const lang = guessLang(t);
    if (lang) return { type: "code", lang, text: t };
  }
  return looksMarkdown(t) ? { type: "markdown" } : { type: "plain" };
}

/** The name shown in a fact's footer for its shape. */
export function shapeLabel(shape: Shape): string {
  switch (shape.type) {
    case "link": return "Link";
    case "path": return "Path";
    case "code": return shape.lang === "text" ? "Code" : shape.lang;
    case "markdown": return "Markdown";
    default: return "Text";
  }
}

/** The line shown while a card is closed: the first line that says something, without Markdown marks, and how many lines
 *  follow it. */
export function peekOf(value: string, shape: Shape): { line: string; more: number } {
  const body = shape.type === "code" ? shape.text : value;
  const lines = body.split("\n").map((l) => l.trim()).filter((l) => l && !/^```/.test(l));
  let line = lines[0] ?? "";
  if (shape.type === "markdown") {
    line = line.replace(/^(#{1,6}|>|[-*+]|\d+[.)])\s+/, "").replace(/\*\*|__|`/g, "").replace(/\[([^\]]+)\]\([^)]*\)/g, "$1");
  }
  return { line, more: Math.max(0, lines.length - 1) };
}
