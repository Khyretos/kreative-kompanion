// MSG-REACT: what a click on an emoji does to the list at once, before the server answers (the server's list then
// replaces it). Your own reaction is given, or taken back when you had given it; the others' counts stay.
import type { Reaction, Reactions } from "../api/types";

export function toggleLocal(list: Reaction[], emoji: string): Reaction[] {
  const i = list.findIndex((r) => r.emoji === emoji);
  if (i < 0) return [...list, { emoji, count: 1, mine: true }];
  const r = list[i]!;
  if (!r.mine) return list.map((x, k) => (k === i ? { ...x, count: x.count + 1, mine: true } : x));
  return r.count > 1 ? list.map((x, k) => (k === i ? { ...x, count: x.count - 1, mine: false } : x)) : list.filter((_, k) => k !== i);
}

/** The chat's reactions with one message's list replaced (a message left without any has no entry). */
export function withList(all: Reactions, messageId: string, list: Reaction[]): Reactions {
  const { [messageId]: _old, ...rest } = all;
  return list.length ? { ...rest, [messageId]: list } : rest;
}
