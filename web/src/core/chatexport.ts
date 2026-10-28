// EXPORT-01: the file the Export button in a chat's header saves: the conversation itself (every message with its
// author, time and reactions) and the run report (the steps and model calls), as JSON. The old button saved only
// the report through a plain link, which says nothing about the messages and which a webview does not follow.
import type { Message, Reactions } from "../api/types";

export interface ExportInput {
  chat: { id: string; title: string; project?: string };
  messages: Message[];
  reactions: Reactions;
  /** The run report from the server; null when it could not be read (the messages are still exported). */
  report: unknown;
  now: Date;
}

/** The file name: the title as a short slug and the day, e.g. "my-chat-2026-10-28.json". */
export function exportName(title: string, now: Date): string {
  const slug = title.toLowerCase().normalize("NFKD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 40).replace(/-+$/, "");
  return `${slug || "chat"}-${now.toISOString().slice(0, 10)}.json`;
}

export function buildExport(i: ExportInput): Record<string, unknown> {
  return {
    exportedAt: i.now.toISOString(),
    chat: { id: i.chat.id, title: i.chat.title, ...(i.chat.project ? { project: i.chat.project } : {}) },
    messages: i.messages.map((m) => ({
      id: m.id,
      author: m.author,
      at: m.at,
      text: m.text,
      ...(i.reactions[m.id]?.length ? { reactions: i.reactions[m.id]!.map((r) => ({ emoji: r.emoji, count: r.count })) } : {}),
    })),
    report: i.report ?? { note: "The steps and model calls could not be read from the server." },
  };
}
