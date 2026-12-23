// REVIEW-01: the reviewer quotes a line of the changes; this finds where it stands. (Claude rewrote this after three failed model drafts.)
import type { DiffFile, DiffLine } from "./diff";

export interface ReviewNote { text: string; file?: string; quote?: string }
export interface PlacedNote { text: string; file?: string; side?: "old" | "new"; line?: number }

const plain = (s: string): string => s.replace(/\s+/g, " ").trim();
const sameFile = (path: string, said: string): boolean => path === said || path.endsWith(`/${said}`) || said.endsWith(`/${path}`);

/** What the task added counts first, then what it left alone, then what it took away. More than one: nobody can tell which. */
function find(f: DiffFile, wanted: string): DiffLine[] {
  const same = f.hunks.flatMap((h) => h.lines).filter((l) => plain(l.text) === wanted);
  return (["add", "same", "del"] as const).map((k) => same.filter((l) => l.kind === k)).find((l) => l.length) ?? [];
}

function look(files: DiffFile[], quote: string): { f: DiffFile; l: DiffLine }[] {
  const wanted = plain(quote);
  if (!wanted) return [];
  const hits = files.flatMap((f) => find(f, wanted).map((l) => ({ f, l })));
  return hits.length || !/^[+-]/.test(wanted) ? hits : look(files, wanted.slice(1)); // copied with its plus or minus
}

export function placeNotes(files: DiffFile[], notes: ReviewNote[]): PlacedNote[] {
  return notes.map(({ text, file, quote }) => {
    const exact = files.filter((x) => x.path === file);
    const named = !file ? files : exact.length ? exact : files.filter((x) => sameFile(x.path, file)); // "mod.rs" can be more than one
    const hits = look(named, quote ?? "");
    if (hits.length !== 1) return { text, file: file && named.length === 1 ? named[0].path : file };
    const [{ f: at, l }] = hits;
    return l.kind === "del" ? { text, file: at.path, side: "old", line: l.old ?? 0 } : { text, file: at.path, side: "new", line: l.new ?? 0 };
  });
}
