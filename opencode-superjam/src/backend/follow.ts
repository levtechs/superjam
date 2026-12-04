// One session's panel in the main process: which project it follows, the song as it is now, and the song made
// into sound for the panel to play.

import { spawn } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { mkdir, mkdtemp, readdir, readFile, rename, rm, stat, writeFile } from "node:fs/promises";
import { homedir, tmpdir } from "node:os";
import { isAbsolute, join, resolve } from "node:path";
import { OPEN } from "../activity";
import { emptyStatus, hasBand, songView } from "../song";
import type { Events, RawSong, Status } from "../song";
import { currentProject, isFile, isProject, locateApp, projectName, sjCall } from "./sj";
import { run } from "./process";
import { previewWav, readWav } from "./wav";

export interface Scope { key: string; serverID: string; sessionID: string; directory: string }
export interface Binding { project: string; t: number }
export interface Mention { path: string; t: number }

export interface FollowOptions {
  /** The `sj` program, "" when SuperJam is not on this Mac. */
  sj: string;
  /** Where made-up sound is kept. */
  cache?: string;
  signal?: AbortSignal;
  pollMs?: number;
  /** The panel connected itself to a project: remember it for the session. */
  onBind?: (binding: Binding) => void;
}

export const digest = (text: string) => createHash("sha256").update(text).digest("hex").slice(0, 16);

export const errorText = (cause: unknown) => (cause instanceof Error ? cause.message : String(cause)).replace(/^Error: /, "");

/** A path a tool named, as a folder on this Mac. */
export function resolvePath(path: string, directory: string): string {
  let p = path.trim().replace(/^file:\/\//i, "");
  if (p === "~" || p.startsWith("~/")) p = join(homedir(), p.slice(1));
  return isAbsolute(p) ? resolve(p) : resolve(directory || homedir(), p);
}

const defaultCache = () => process.platform === "darwin" ? join(homedir(), "Library", "Caches", "opencode-superjam") : join(tmpdir(), "opencode-superjam");

async function stampOf(project: string): Promise<string> {
  const parts = await Promise.all(["song.json", "state.json"].map(async (name) => {
    try {
      const info = await stat(join(project, name));
      return `${info.mtimeMs}:${info.size}`;
    } catch {
      return "-";
    }
  }));
  return parts.join("|");
}

export class Follow {
  status: Status;
  private binding: Binding;
  private pending: Mention[] = [];
  private stamp = "";
  private timer?: ReturnType<typeof setInterval>;
  private refreshing?: Promise<void>;
  private again = false;
  private scratch?: Promise<string>;
  private controller = new AbortController();
  private closed = false;

  constructor(readonly scope: Scope, binding: Binding, private options: FollowOptions, private changed: () => void = () => {}) {
    this.binding = { ...binding };
    this.status = emptyStatus(!!options.sj);
    options.signal?.addEventListener("abort", () => this.controller.abort(), { once: true });
  }

  get project(): string { return this.binding.project; }

  start(): void {
    if (this.timer || this.closed) return;
    this.timer = setInterval(() => void this.refresh(), this.options.pollMs ?? 1_000);
    this.timer.unref?.();
    void this.refresh();
  }

  async close(): Promise<void> {
    this.closed = true;
    clearInterval(this.timer);
    this.controller.abort();
    await this.refreshing?.catch(() => {});
    const scratch = await this.scratch?.catch(() => "");
    if (scratch) await rm(scratch, { recursive: true, force: true }).catch(() => {});
  }

  /** Projects the session's tools named. The newest one that is a project (now or once it is made) is followed. */
  discover(mentions: readonly Mention[]): void {
    const fresh = mentions
      .filter((m) => m.t > this.binding.t && m.path)
      .map((m) => ({ path: m.path === OPEN ? currentProject() : resolvePath(m.path, this.scope.directory), t: m.t }))
      .filter((m) => m.path);
    if (!fresh.length) return;
    const byPath = new Map(this.pending.map((m) => [m.path, m.t]));
    for (const m of fresh) byPath.set(m.path, Math.max(byPath.get(m.path) ?? 0, m.t));
    this.pending = [...byPath].map(([path, t]) => ({ path, t })).sort((a, b) => a.t - b.t).slice(-20);
    if (this.adopt()) void this.refresh();
  }

  /** Follows the newest project named; folders named that are not projects yet wait until they are. */
  private adopt(): boolean {
    for (let i = this.pending.length - 1; i >= 0; i--) {
      const mention = this.pending[i];
      if (!isProject(mention.path)) continue;
      this.pending = this.pending.slice(i + 1);
      const moved = mention.path !== this.binding.project;
      this.binding = { project: mention.path, t: mention.t };
      this.options.onBind?.({ ...this.binding });
      return moved;
    }
    return false;
  }

  refresh(): Promise<void> {
    if (this.refreshing) {
      this.again = true;
      return this.refreshing;
    }
    this.refreshing = this.read().finally(() => {
      this.refreshing = undefined;
      if (this.again && !this.closed) {
        this.again = false;
        void this.refresh();
      }
    });
    return this.refreshing;
  }

  private async read(): Promise<void> {
    if (this.closed) return;
    if (this.pending.length) this.adopt();
    const project = this.binding.project;
    if (!project) {
      if (this.status.project) {
        this.status = emptyStatus(!!this.options.sj);
        this.stamp = "";
        this.changed();
      }
      return;
    }
    const stamp = await stampOf(project);
    if (stamp === this.stamp && this.status.project === project) return;
    const moved = this.status.project !== project;
    let raw: RawSong | null = null;
    try {
      raw = JSON.parse(await readFile(join(project, "song.json"), "utf8")) as RawSong;
    } catch (cause) {
      // Half-written by SuperJam this very moment: read it again on the next look.
      if ((cause as NodeJS.ErrnoException).code !== "ENOENT") return;
    }
    let events: Events | undefined;
    if (raw && hasBand(raw) && this.options.sj) {
      try {
        events = await this.bandOf(raw);
      } catch {
        // The band's notes are a nicety: the parts and tracks still show.
      }
    }
    if (this.closed || project !== this.binding.project) return;
    const missing = !isProject(project);
    this.stamp = stamp;
    this.status = {
      project,
      name: projectName(project),
      song: raw ? songView(raw, events) : null,
      changed: moved ? 0 : Date.now(),
      version: stamp,
      problem: missing ? "This project's folder is gone." : "",
      found: !!this.options.sj,
    };
    this.changed();
  }

  /**
   * The band's notes as SuperJam reads them. Asked of a copy of song.json in a folder of the panel's own, never of
   * the person's project: a call on a project writes to it (its log, what was seen, its upkeep). The copy leaves out
   * the recorded takes, whose files it doesn't have; the panel places takes from song.json itself.
   */
  private async bandOf(raw: RawSong): Promise<Events> {
    this.scratch ??= mkdtemp(join(tmpdir(), "superjam-panel-"));
    const dir = await this.scratch;
    const copy = join(dir, "song.sj");
    await mkdir(copy, { recursive: true });
    const bare = { ...raw, sections: (raw.sections ?? []).map((s) => ({ ...s, takes: [] })) };
    await writeFile(join(copy, "song.json"), JSON.stringify(bare));
    const answer = await sjCall(this.options.sj, copy, "get_song_events", {}, {
      signal: this.controller.signal, timeout: 20_000, env: { SJ_CACHE: join(dir, "cache") },
    });
    return answer.data as Events;
  }

  /** The song as it is now, made into sound: `{ audio, seconds, version, project }` as JSON. */
  async listen(): Promise<string> {
    if (!this.binding.project || !this.status.song) throw new Error("There is no song to play yet.");
    if (!this.options.sj) throw new Error("SuperJam isn't installed on this Mac, so the song can't be played here.");
    await this.refresh();
    // One reading of the project and its version, so the sound is labelled with the song it was made from.
    const { project, version, song } = this.status;
    if (!project || !song || project !== this.binding.project) throw new Error("There is no song to play yet.");
    const key = digest(`${project}\n${version}`);
    let job = renders.get(key);
    if (!job || job.stopped) {
      job = new Render(this.options.sj, project, key, this.options.cache ?? defaultCache());
      renders.set(key, job);
      const made = job;
      const forget = () => { if (renders.get(key) === made) renders.delete(key); };
      made.done.then(forget, forget);
    }
    const answer = await job.wait(this.controller.signal);
    return JSON.stringify({ ...answer, version, project });
  }

  /** Opens the project in the SuperJam window. */
  async open(): Promise<void> {
    const project = this.binding.project;
    if (!project) throw new Error("There is no project to open yet.");
    const app = locateApp(this.options.sj);
    if (app.bundle) {
      const running = await run("/usr/bin/pgrep", ["-f", `${app.bundle}/Contents/MacOS/superjam`]).then(() => true, () => false);
      // The window opens the project it is started with; a window already open on another project keeps it.
      if (running && currentProject() === project) await run("/usr/bin/open", ["-a", app.bundle]);
      else await run("/usr/bin/open", [...(running ? ["-n"] : []), "-a", app.bundle, "--args", project]);
      return;
    }
    if (app.binary) {
      await new Promise<void>((done, fail) => {
        const child = spawn(app.binary!, [project], { detached: true, stdio: "ignore" });
        child.once("error", fail);
        child.once("spawn", () => { child.unref(); done(); });
      });
      return;
    }
    throw new Error("SuperJam isn't installed on this Mac.");
  }
}

interface Sound { audio: string; seconds: number }

/** Renders under way, shared by every panel: two panels on the same song wait for one render. */
const renders = new Map<string, Render>();

/** One version of one song made into sound. Stops when every panel waiting for it has gone. */
class Render {
  readonly done: Promise<Sound>;
  private controller = new AbortController();
  private waiting = 0;

  constructor(sj: string, project: string, key: string, cache: string) {
    this.done = this.make(sj, project, key, cache);
    this.done.catch(() => {});
  }

  /** Every panel that wanted it went away, so it was stopped. */
  get stopped(): boolean { return this.controller.signal.aborted; }

  async wait(signal: AbortSignal): Promise<Sound> {
    if (signal.aborted) throw new Error("Stopped.");
    this.waiting++;
    const leave = () => { if (--this.waiting <= 0) this.controller.abort(); };
    signal.addEventListener("abort", leave, { once: true });
    try {
      return await this.done;
    } finally {
      if (!signal.aborted) {
        signal.removeEventListener("abort", leave);
        this.waiting--;
      }
    }
  }

  private async make(sj: string, project: string, key: string, cache: string): Promise<Sound> {
    const signal = this.controller.signal;
    await mkdir(cache, { recursive: true });
    const m4a = join(cache, `${key}.m4a`);
    if (isFile(m4a)) {
      void prune(cache, key);
      return { audio: `data:audio/mp4;base64,${(await readFile(m4a)).toString("base64")}`, seconds: 0 };
    }
    // Made under names of its own, so nothing ever reads half a file; the finished sound is moved into place.
    const tag = `${key}.${process.pid}-${randomBytes(4).toString("hex")}.part`;
    const wav = join(cache, `${tag}.wav`);
    const aac = join(cache, `${tag}.m4a`);
    try {
      // One render at a time on this Mac: sj waits for any other render to finish before it starts.
      const answer = await sjCall(sj, project, "export_song_wav", { path: wav }, { signal, timeout: 15 * 60_000 });
      const seconds = Number(answer.data?.len_s) || 0;
      try {
        await run("/usr/bin/afconvert", ["-f", "m4af", "-d", "aac", "-b", "192000", wav, aac], { signal, timeout: 120_000 });
      } catch (cause) {
        if (signal.aborted) throw cause;
        // No AAC on this Mac: send a smaller WAV instead.
        const bytes = previewWav(readWav(await readFile(wav)), 32_000);
        return { audio: `data:audio/wav;base64,${Buffer.from(bytes).toString("base64")}`, seconds };
      }
      await rename(aac, m4a);
      void prune(cache, key);
      return { audio: `data:audio/mp4;base64,${(await readFile(m4a)).toString("base64")}`, seconds };
    } finally {
      await Promise.all([rm(wav, { force: true }), rm(aac, { force: true })]);
    }
  }
}

/** Keeps the cache to the current render and the five newest others, and clears leftovers of renders cut short. */
async function prune(cache: string, keep: string): Promise<void> {
  try {
    const now = Date.now();
    const dated = await Promise.all((await readdir(cache)).map(async (n) => ({ n, t: (await stat(join(cache, n))).mtimeMs })));
    const stale = dated.filter(({ n, t }) => n.endsWith(".part.wav") || n.endsWith(".part.m4a") ? now - t > 3_600_000 : false);
    const done = dated.filter(({ n }) => /^[0-9a-f]{16}\.m4a$/.test(n) && !n.startsWith(keep)).sort((a, b) => b.t - a.t);
    await Promise.all([...stale, ...done.slice(5)].map(({ n }) => rm(join(cache, n), { force: true })));
  } catch {
    // A cache that can't be tidied is still a cache.
  }
}
