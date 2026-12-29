// DRAFTS: the message you were writing, kept for each chat on its own. Switching chats swaps the box's
// text; coming back (even after a reload) puts it back. A new chat that has no id yet shares one draft.
// Stored on this device only (localStorage), never sent anywhere.

const PREFIX = "kk-draft:";
const MAX_CHARS = 100_000;
export const NEW_CHAT = "new";

/** The draft's key: the chat's id, or "new" before the chat exists. */
export const draftKey = (chatId: string | undefined): string => chatId || NEW_CHAT;

export function loadDraft(key: string): string {
  try { return localStorage.getItem(PREFIX + key) ?? ""; } catch { return ""; }
}

/** Keeps `text` for `key`; an empty text removes the draft. */
export function saveDraft(key: string, text: string): void {
  try {
    if (text.trim()) localStorage.setItem(PREFIX + key, text.slice(0, MAX_CHARS));
    else localStorage.removeItem(PREFIX + key);
  } catch { /* storage full or private mode: the draft lives only while this page stays open */ }
}

/** Drops the drafts of chats that no longer exist (a deleted chat's text would sit here forever). */
export function pruneDrafts(chatIds: Iterable<string>): void {
  try {
    const keep = new Set([...chatIds].map((id) => PREFIX + id).concat(PREFIX + NEW_CHAT));
    for (let i = localStorage.length - 1; i >= 0; i--) {
      const k = localStorage.key(i);
      if (k?.startsWith(PREFIX) && !keep.has(k)) localStorage.removeItem(k);
    }
  } catch { /* nothing to prune */ }
}
