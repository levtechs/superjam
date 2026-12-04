// Which SuperJam projects a session works on, read from its tool calls: project folders (`Name.sj`) named in a
// tool's input or result, `SJ_SESSION=` and `--session`, and calls that work on the project the SuperJam window
// has open (SuperJam's own tools, or `sj call` / `sj run` with no folder named). The server reads calls as they
// happen; the panel reads a chat's earlier messages with the same code, so nothing here needs Node.

export interface Mention { path: string; t: number }

/** Stands for the project the SuperJam window has open, for calls that name no folder. */
export const OPEN = "superjam:open";

const MAX_TEXT = 24_000;

const isAbsolute = (p: string) => p.startsWith("/");
const fromHome = (p: string) => p === "~" || p.startsWith("~/");

/** `rel` inside folder `base`; absolute and `~` paths stay as they are, and so does everything without a base. */
export function against(base: string | undefined, rel: string): string {
  if (!rel || isAbsolute(rel) || fromHome(rel) || !base || !(isAbsolute(base) || fromHome(base))) return rel;
  const home = fromHome(base);
  const parts: string[] = [];
  for (const part of `${home ? base.slice(1) : base}/${rel}`.split("/")) {
    if (!part || part === ".") continue;
    if (part === "..") parts.pop();
    else parts.push(part);
  }
  const path = `/${parts.join("/")}`;
  return home ? `~${path === "/" ? "" : path}` : path;
}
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
  // `$S/x.sj` with `$S` unknown names no folder we can find.
  if (/^https?:/i.test(p) || /[*{}$\0\n]/.test(p)) return "";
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
    const value = m[1] ?? m[2] ?? m[3];
    // Not a usage line's placeholder: `[--session DIR]`, `--session <folder>`.
    if (!/^[A-Z][A-Z_]*\]?$|[[\]<>]/.test(value)) add(value);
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

/** Shell text split into its commands at unquoted `;`, `&&`, `||`, `|` and line ends. */
function shellCommands(text: string): string[] {
  const out: string[] = [];
  let start = 0;
  let quote = "";
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quote) {
      if (c === quote) quote = "";
      else if (c === "\\" && quote === '"') i++;
      continue;
    }
    if (c === "\\") i++;
    else if (c === "'" || c === '"') quote = c;
    else if (c === ";" || c === "\n" || c === "|" || (c === "&" && text[i + 1] === "&")) {
      out.push(text.slice(start, i));
      if ((c === "&" || c === "|") && text[i + 1] === c) i++;
      start = i + 1;
    }
  }
  out.push(text.slice(start));
  return out;
}

/** The first word of a shell command, unquoted, and what follows it. */
function shellWord(text: string): { word: string; rest: string } {
  let i = 0;
  while (i < text.length && /\s/.test(text[i])) i++;
  let word = "";
  let quote = "";
  for (; i < text.length; i++) {
    const c = text[i];
    if (c === "\\" && quote !== "'" && i + 1 < text.length) word += text[++i];
    else if (quote) { if (c === quote) quote = ""; else word += c; }
    else if (c === "'" || c === '"') quote = c;
    else if (/\s/.test(c)) break;
    else word += c;
  }
  return { word, rest: text.slice(i) };
}

/**
 * Project folders a shell command names, each against the folder the command is in at that point: it follows
 * `cd`, `$PWD`, `$HOME` and the command's own variables, so `cd /a; export SJ_SESSION="$PWD/Late Bus.sj"`
 * names `/a/Late Bus.sj`.
 */
export function shellPaths(text: string, workdir?: string): string[] {
  let cwd = workdir ?? "";
  const vars = new Map<string, string>([["HOME", "~"]]);
  const found = new Set<string>();
  for (const raw of shellCommands(text.slice(0, MAX_TEXT))) {
    if (cwd) vars.set("PWD", cwd);
    const command = raw.replace(/\$(?:\{([A-Za-z_]\w*)\}|([A-Za-z_]\w*))/g, (whole, a?: string, b?: string) => {
      const value = vars.get((a ?? b)!);
      return value === undefined ? whole : value.replace(/ /g, "\\ ");
    });
    for (const p of pathsInText(command)) found.add(against(cwd, p));
    const { word, rest } = shellWord(command);
    if (word === "cd" || word === "pushd") {
      const target = shellWord(rest).word;
      if (!target || target === "~") cwd = "~";
      else if (target !== "-" && !target.includes("$")) cwd = against(cwd, target);
      continue;
    }
    const assign = command.match(/^\s*(?:export\s+)?([A-Za-z_]\w*)=/);
    if (assign) {
      const value = shellWord(command.slice(assign[0].length)).word;
      if (value && !value.includes("$")) vars.set(assign[1], value);
    }
  }
  return [...found];
}

const COMMAND_KEY = /^(?:command|cmd)$/i;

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
      else for (const p of COMMAND_KEY.test(key) ? shellPaths(item, workdir) : pathsInText(item)) paths.add(p);
    } else if (Array.isArray(item)) item.slice(0, 50).forEach((v) => visit(v, depth + 1));
    else if (item && typeof item === "object") {
      for (const [k, v] of Object.entries(item).slice(0, 50)) if (!/token|password|secret|authorization|base64/i.test(k)) visit(v, depth + 1, k);
    }
  };
  visit(value, 0);
  return [...new Set([...paths].map((p) => against(workdir, p)))].slice(0, 20);
}

/** The folder a call ran in: its own `workdir`, else the session's. */
export function workdirOf(input: unknown, directory?: string): string | undefined {
  const given = input && typeof input === "object" ? (input as Record<string, unknown>).workdir : undefined;
  if (typeof given === "string" && given) return against(directory, given);
  return directory || undefined;
}

/** A call naming many projects lists them (`ls`, a search); one that works on a project names one or two. */
export const fewPaths = (paths: string[]) => (paths.length > 3 ? [] : paths);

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
  const record = input && typeof input === "object" ? (input as Record<string, unknown>) : {};
  // Code Mode: `tools.superjam.get_state(...)`, `tools["superjam"].render_song(...)`.
  if (typeof record.code === "string" && /\btools\s*(?:\.\s*superjam\b|\[\s*["'`]superjam["'`]\s*\])/.test(record.code)) return true;
  const command = record.command;
  if (typeof command !== "string") return false;
  return /(?:^|[\s;&|(/])sj\s+(?:call|run)\b/.test(command) && !/SJ_SESSION=|--session\b/.test(command);
}

/**
 * Projects named in a chat's earlier messages, as opencode lists them (`message.list`), in any order and over
 * several pages. A chat that names its folders is followed by them; calls on the window's project count only
 * when the chat named none, since the window may have opened another project since.
 */
export class History {
  private named = new Map<string, number>();
  private open = 0;

  constructor(private directory?: string) {}

  /** Whether some page named a folder: pages come newest first, so older ones cannot name a newer one. */
  get found(): boolean { return this.named.size > 0; }

  add(messages: readonly unknown[]): void {
    for (const raw of messages) {
      if (!raw || typeof raw !== "object") continue;
      const m = raw as Record<string, any>;
      const created = Number(m.time?.created) || 0;
      if (m.type === "assistant" && Array.isArray(m.content)) {
        for (const item of m.content) {
          if (!item || item.type !== "tool" || !item.state || typeof item.state !== "object") continue;
          const state = item.state;
          const asked = Number(item.time?.created) || created;
          const done = Math.max(Number(item.time?.completed) || asked, asked + 1);
          const workdir = workdirOf(state.input, this.directory);
          this.note(projectPaths(state.input, workdir), asked);
          if (state.status !== "completed") continue;
          this.note(projectPaths([state.content, state.metadata], workdir), done);
          if (worksOnOpenProject(String(item.name ?? ""), state.input)) this.open = Math.max(this.open, done);
        }
      } else if (m.type === "shell" && typeof m.command === "string") {
        this.note(projectPaths({ command: m.command }, this.directory), created);
        this.note(projectPaths(m.output?.output ?? "", this.directory), Number(m.time?.completed) || created + 1);
      } else if (m.type === "user" && typeof m.text === "string") {
        this.note(projectPaths(m.text, this.directory), created);
      }
    }
  }

  /** Adds what another chat named (a subagent's, or the chat this one was forked from). */
  absorb(other: History): void {
    for (const [path, t] of other.named) this.named.set(path, Math.max(this.named.get(path) ?? 0, t));
    this.open = Math.max(this.open, other.open);
  }

  mentions(): Mention[] {
    const list = [...this.named].map(([path, t]) => ({ path, t }));
    if (!list.length && this.open) list.push({ path: OPEN, t: this.open });
    return list.sort((a, b) => a.t - b.t).slice(-20);
  }

  private note(paths: string[], t: number): void {
    for (const path of fewPaths(paths)) this.named.set(path, Math.max(this.named.get(path) ?? 0, t));
  }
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
