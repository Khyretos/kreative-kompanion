// REVIEW-01: git's patch as files, pieces and numbered lines. (Claude wrote this after three failed model drafts.)
export interface DiffLine { kind: "add" | "del" | "same"; old: number | null; new: number | null; text: string }
export interface Hunk { heading: string; lines: DiffLine[] }
export interface DiffFile { path: string; oldPath?: string; kind: "changed" | "added" | "removed" | "renamed"; binary: boolean; added: number; removed: number; hunks: Hunk[] }

const ESCAPES: Record<string, number> = { t: 9, n: 10, r: 13, a: 7, b: 8, v: 11, f: 12, '"': 34, "\\": 92 };

/** A file name the way git writes it: strange ones stand in quotes, with their bytes escaped. */
function name(raw: string): string {
  const s = raw.replace(/\t$/, "");
  if (s.length < 2 || !s.startsWith('"') || !s.endsWith('"')) return s;
  const bytes: number[] = [];
  for (const [part] of s.slice(1, -1).matchAll(/\\[0-7]{3}|\\.|[^\\]+/g)) {
    if (!part.startsWith("\\")) bytes.push(...new TextEncoder().encode(part));
    else bytes.push(part.length === 4 ? parseInt(part.slice(1), 8) : ESCAPES[part[1]] ?? part.charCodeAt(1));
  }
  return new TextDecoder().decode(new Uint8Array(bytes));
}

export function parsePatch(patch: string): DiffFile[] {
  const files: DiffFile[] = [];
  let file: DiffFile | undefined;
  let hunk: Hunk | undefined;
  let oldNo = 0, newNo = 0, oldLeft = 0, newLeft = 0;

  const rows = patch.split("\n");
  if (rows.at(-1) === "") rows.pop();
  for (const row of rows) {
    // Inside a piece git says how many lines follow: a line there can look like any header.
    if (file && hunk && (oldLeft > 0 || newLeft > 0)) {
      const text = row.slice(1).replace(/\r$/, "");
      if (row.startsWith("+")) { hunk.lines.push({ kind: "add", old: null, new: newNo++, text }); newLeft--; file.added++; }
      else if (row.startsWith("-")) { hunk.lines.push({ kind: "del", old: oldNo++, new: null, text }); oldLeft--; file.removed++; }
      else if (!row.startsWith("\\")) { hunk.lines.push({ kind: "same", old: oldNo++, new: newNo++, text }); oldLeft--; newLeft--; }
      continue;
    }
    if (row.startsWith("diff --git ")) {
      // "a/X b/X": the same name twice. Only for files without the lines below (empty ones, pictures).
      const both = row.slice("diff --git ".length);
      file = { path: name(both.slice((both.length + 1) / 2)).slice(2), kind: "changed", binary: false, added: 0, removed: 0, hunks: [] };
      files.push(file);
      hunk = undefined;
      continue;
    }
    if (!file) continue;
    const at = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@ ?(.*)$/.exec(row);
    if (at) {
      [oldNo, oldLeft, newNo, newLeft] = [at[1], at[2] ?? "1", at[3], at[4] ?? "1"].map(Number);
      hunk = { heading: at[5].trim(), lines: [] };
      file.hunks.push(hunk);
    } else if (row.startsWith("new file mode")) file.kind = "added";
    else if (row.startsWith("deleted file mode")) file.kind = "removed";
    else if (row.startsWith("rename from ")) { file.oldPath = name(row.slice(12)); file.kind = "renamed"; }
    else if (row.startsWith("rename to ")) file.path = name(row.slice(10));
    else if (row.startsWith("--- ") && file.kind === "removed") file.path = name(row.slice(4)).slice(2);
    else if (row.startsWith("+++ ") && file.kind !== "removed") file.path = name(row.slice(4)).slice(2);
    else if (row.startsWith("Binary files ") || row === "GIT binary patch") file.binary = true;
  }
  return files;
}
