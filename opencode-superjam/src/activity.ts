// Which SuperJam projects a session works on, read from its tool calls: project folders (`Name.sj`) named in a
// tool's input or result, `SJ_SESSION=` and `--session`, and calls that work on the project the SuperJam window
// has open (SuperJam's own tools, or `sj call` / `sj run` with no folder named).

import { isAbsolute, join } from "node:path";

export interface Mention { path: string; t: number }

const MAX_TEXT = 24_000;
const SHELL_JUNK = /&&|\|\||[;|`<>]|\$\(|\s-{1,2}\w|=/;

/** The project part of a path: everything up to and including `.sj`. */
function trimToProject(path: string): string {
  const match = path.match(/^(.*?\.sj)(?:[\\/]|$)/i);
  return match ? match[1] : "";
}

/** The start of the last path in a stretch of shell text ("cd /x && SJ_SESSION=/a/b.sj" gives "/a/b.sj"). */
function lastPath(text: string): string {
  let start = -1;
  for (const m of text.matchAll(/(?:^|[\s=:(])((?:~|\.{1,2})?\/)/g)) start = m.index! + m[0].length - m[1].length;
  if (start >= 0) return text.slice(start);
  const tokens = text.trim().split(/\s+/);
  return tokens[tokens.length - 1] ?? "";
}

function clean(path: string): string {
  let p = path.trim().replace(/\\ /g, " ");
  if (/^file:\/\//i.test(p)) {
    p = p.replace(/^file:\/\//i, "");
    try { p = decodeURIComponent(p); } catch { /* Not escaped after all. */ }
  }
  if (/^https?:/i.test(p) || /[*{}\0\n]/.test(p)) return "";
  p = trimToProject(p) || p;
  return p.length > 1 && p.length < 1_024 ? p : "";
}

/** Project folders named in one string. */
export function pathsInText(text: string): string[] {
  const found: string[] = [];
  const add = (raw: string | undefined) => { const p = raw ? clean(raw) : ""; if (p) found.push(p); };
  text = text.slice(0, MAX_TEXT).replace(/https?:\/\/[^\s"'<>]+/gi, "");
  // A whole field that is a path: {filePath: "/a/Blue Hour Ferry.sj/song.json"}, {path: "My song.sj"}.
  const whole = text.trim();
  const pathLike = /^(?:file:\/\/|~\/|\.{1,2}\/|\/)/i.test(whole) || !/\s/.test(whole.replace(/\\ /g, ""));
  if (whole.length < 1_024 && pathLike && !whole.includes("\n") && !SHELL_JUNK.test(whole) && /\.sj(?:[\\/][^\n]*)?$/i.test(whole)) {
    add(whole);
    return found;
  }
  // Stretches already read as one path, so a later pass does not read "Bus.sj" out of "Late Bus.sj".
  const taken: [number, number][] = [];
  const free = (at: number) => !taken.some(([a, b]) => at >= a && at < b);
  // SJ_SESSION=... and --session ..., which may name a folder without `.sj`.
  for (const m of text.matchAll(/(?:\bSJ_SESSION=|--session[ =])(?:"([^"\n]+)"|'([^'\n]+)'|((?:\\ |[^\s;&|)])+))/g)) {
    add(m[1] ?? m[2] ?? m[3]);
    taken.push([m.index!, m.index! + m[0].length]);
  }
  // Quoted paths (they may hold spaces).
  for (const m of text.matchAll(/(["'])((?:(?!\1)[^\n])*?\.sj)(?=[\\/]|\1)/gi)) {
    if (!free(m.index!)) continue;
    const inner = m[2];
    add(SHELL_JUNK.test(inner) || /\s(?:~|\.{0,2})\//.test(inner) ? lastPath(inner) : inner);
    taken.push([m.index!, m.index! + m[0].length]);
  }
  // Bare tokens, with escaped spaces.
  for (const m of text.matchAll(/(?:^|[\s=:(,])((?:~|\.{1,2})?\/?(?:\\ |[^\s"'<>`|;=(),])*\.sj)(?=[\\/\s"'`;|),:]|\.(?:\s|$)|$)/gim)) {
    if (free(m.index! + m[0].length - m[1].length)) add(m[1]);
  }
  return [...new Set(found)];
}

// Fields that hold one path, whole: {filePath: "Projects/Late Bus.sj/song.json"} names "Projects/Late Bus.sj".
const PATH_KEY = /^(?:file_?path|path|file|filename|dir|directory|folder|workdir|cwd|project|session)$/i;
const SESSION_KEY = /^SJ_SESSION$/;

/** The project a field that holds one path names, or "". */
function pathInField(key: string, text: string): string {
  const value = text.trim();
  if (!value || value.length >= 1_024 || value.includes("\n")) return "";
  if (SESSION_KEY.test(key)) return clean(value);
  if (!PATH_KEY.test(key) || !/\.sj(?:[\\/]|$)/i.test(value)) return "";
  return clean(value.replace(/^(["'])(.*)\1$/, "$2"));
}

/** Project folders named anywhere in a tool's input or result. */
export function projectPaths(value: unknown, workdir?: string): string[] {
  const paths = new Set<string>();
  let budget = 120_000;
  const visit = (item: unknown, depth: number, key = ""): void => {
    if (depth > 8 || budget <= 0) return;
    if (typeof item === "string") {
      budget -= Math.min(item.length, MAX_TEXT);
      const whole = key ? pathInField(key, item) : "";
      if (whole) paths.add(whole);
      else for (const p of pathsInText(item)) paths.add(p);
    } else if (Array.isArray(item)) item.slice(0, 50).forEach((v) => visit(v, depth + 1));
    else if (item && typeof item === "object") {
      for (const [k, v] of Object.entries(item).slice(0, 50)) if (!/token|password|secret|authorization|base64/i.test(k)) visit(v, depth + 1, k);
    }
  };
  visit(value, 0);
  const base = workdir && isAbsolute(workdir) ? workdir : "";
  return [...paths].map((p) => (base && !isAbsolute(p) && !p.startsWith("~") ? join(base, p) : p)).slice(0, 20);
}

/** The text of a tool's result, as opencode hands it to the hook. */
export function resultText(result: unknown): string {
  if (typeof result === "string") return result;
  if (!result || typeof result !== "object") return "";
  const record = result as Record<string, unknown>;
  if (typeof record.output === "string") return record.output;
  if (typeof record.content === "string") return record.content;
  if (Array.isArray(record.content)) return record.content.map((c) => (c && typeof c === "object" && "text" in c ? String(c.text) : "")).join("\n");
  return "";
}

/**
 * The call works on the project the SuperJam window has open: one of SuperJam's own tools (the agent's MCP
 * server follows the window unless the plugin names a folder), or `sj call` / `sj run` naming no folder.
 */
export function worksOnOpenProject(tool: string, input: unknown): boolean {
  if (/^superjam[_.]/i.test(tool)) return true;
  const command = input && typeof input === "object" ? (input as Record<string, unknown>).command : undefined;
  if (typeof command !== "string") return false;
  return /(?:^|[\s;&|(/])sj\s+(?:call|run)\b/.test(command) && !/SJ_SESSION=|--session\b/.test(command);
}

/** Per session, the projects it named, newest last. Subagents' sessions count for their parent. */
export class ProjectLog {
  private sessions = new Map<string, Mention[]>();
  private parents = new Map<string, string>();

  parent(sessionID: string, parentID: string): void {
    this.parents.set(sessionID, parentID);
    if (this.parents.size > 400) this.parents.delete(this.parents.keys().next().value!);
  }

  note(sessionID: string, paths: string[], t = Date.now()): void {
    if (!paths.length) return;
    const list = (this.sessions.get(sessionID) ?? []).filter((m) => !paths.includes(m.path));
    for (const path of paths) list.push({ path, t });
    this.sessions.delete(sessionID);
    this.sessions.set(sessionID, list.slice(-40));
    if (this.sessions.size > 100) this.sessions.delete(this.sessions.keys().next().value!);
  }

  list(sessionID: string): Mention[] {
    const included = new Set([sessionID]);
    for (let depth = 0; depth < 16; depth++) {
      let changed = false;
      for (const [child, parent] of this.parents) if (included.has(parent) && !included.has(child)) { included.add(child); changed = true; }
      if (!changed) break;
    }
    const newest = new Map<string, number>();
    for (const id of included) for (const m of this.sessions.get(id) ?? []) newest.set(m.path, Math.max(newest.get(m.path) ?? 0, m.t));
    return [...newest].map(([path, t]) => ({ path, t })).sort((a, b) => a.t - b.t).slice(-40);
  }
}
