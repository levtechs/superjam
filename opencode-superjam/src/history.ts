// What a chat worked on before the panel was opened: the server half only sees tool calls made while it runs,
// so the panel reads the chat's earlier messages once (and its subagents', and those of the chat it was forked
// from) and follows the newest project they name.

import { History } from "./activity";
import type { Mention } from "./activity";

interface Options { signal?: AbortSignal }
interface Page { data: readonly unknown[]; cursor?: { next?: string | null } }
interface SessionInfo { id: string; fork?: { sessionID: string }; location?: { directory?: string }; time?: { created?: number } }

/** The part of opencode's client the scan uses. */
export interface HistoryClient {
  message: { list(input: { sessionID: string; limit?: number; order?: "asc" | "desc"; cursor?: string }, options?: Options): Promise<Page> };
  session: {
    get(input: { sessionID: string }, options?: Options): Promise<SessionInfo>;
    list(input: { parentID?: string; limit?: number; order?: "asc" | "desc" }, options?: Options): Promise<{ data: readonly SessionInfo[] }>;
  };
}

const PAGE = 100;
const MAX_MESSAGES = 1_500;
const MAX_CHILDREN = 12;

const createdAt = (message: unknown) => Number((message as { time?: { created?: number } })?.time?.created) || 0;

/** One chat's messages, newest first, until a page names a project: older pages cannot name a newer one. */
async function scan(client: HistoryClient, sessionID: string, directory: string | undefined, options: Options & { before?: number; max?: number }): Promise<History> {
  const history = new History(directory);
  const seen = new Set<string>();
  let cursor: string | undefined;
  for (let read = 0; read < (options.max ?? MAX_MESSAGES);) {
    const page = await client.message.list(cursor ? { sessionID, limit: PAGE, cursor } : { sessionID, limit: PAGE, order: "desc" }, { signal: options.signal });
    const fresh = page.data.filter((message) => {
      const id = (message as { id?: string })?.id;
      if (!id) return true;
      if (seen.has(id)) return false;
      seen.add(id);
      return true;
    });
    if (!fresh.length) break;
    const before = options.before;
    history.add(before ? fresh.filter((message) => createdAt(message) <= before) : fresh);
    read += fresh.length;
    if (history.found) break;
    cursor = page.cursor?.next ?? undefined;
    if (!cursor) break;
  }
  return history;
}

/** The projects a chat named before now, as mentions the panel's project follower takes. */
export async function earlierMentions(client: HistoryClient, sessionID: string, directory: string, options: Options = {}): Promise<Mention[]> {
  const history = await scan(client, sessionID, directory, options);
  const extra = await Promise.allSettled([
    // Subagents' chats: their work counts for the chat that started them.
    client.session.list({ parentID: sessionID, limit: MAX_CHILDREN, order: "desc" }, options).then(async (children) => {
      for (const child of children.data.slice(0, MAX_CHILDREN)) {
        history.absorb(await scan(client, child.id, child.location?.directory || directory, { ...options, max: 400 }));
      }
    }),
    // A forked chat goes on from another one's messages.
    client.session.get({ sessionID }, options).then(async (info) => {
      if (!info.fork?.sessionID) return;
      history.absorb(await scan(client, info.fork.sessionID, directory, { ...options, before: info.time?.created }));
    }),
  ]);
  if (options.signal?.aborted) throw options.signal.reason ?? new Error("stopped");
  for (const result of extra) if (result.status === "rejected") console.warn("[superjam] could not read part of the chat's history:", result.reason);
  return history.mentions();
}

/** Newest time per project over several lists. */
export function mergeMentions(...lists: readonly (readonly Mention[])[]): Mention[] {
  const newest = new Map<string, number>();
  for (const list of lists) for (const m of list) newest.set(m.path, Math.max(newest.get(m.path) ?? 0, m.t));
  return [...newest].map(([path, t]) => ({ path, t })).sort((a, b) => a.t - b.t);
}
