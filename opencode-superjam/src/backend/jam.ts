// The panel's view of one SuperJam session folder. Reads through `sj call --json get_state` and the files sj
// writes; acts only through `sj call --json --as human TOOL` with a short list of tools a person would use.

import { existsSync, readdirSync, statSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { delimiter, isAbsolute, join, resolve, sep } from "node:path";
import { run } from "./process.ts";
import { previewWav, readWav } from "./wav.ts";
import {
  draftsOf, errorText, feedOf, fingerprint, loopTimeline, markChanges, soundsOf, songEvents, songTimeline,
  where, type Decided, type Heard, type SongEventsData, type JamState, type LogLine, type Picture, type Settings, type Song, type StateData,
} from "../model.ts";

export const APP_SJ = "/Applications/SuperJam.app/Contents/MacOS/sj";
export const DEV_SJ = "/Users/lev/code/superjam/target/debug/sj";

/** Setting, then $SJ_BIN, then the installed app, then the repo's debug build, then `sj` on the PATH. */
export function locateSj(setting: string, env: NodeJS.ProcessEnv = process.env): string {
  const chosen = setting.trim();
  // A full path the person chose is final: if it is wrong, say so rather than quietly using another sj.
  if (chosen && isAbsolute(chosen)) return isFile(chosen) ? chosen : "";
  const candidates = [env.SJ_BIN?.trim() ?? "", APP_SJ, DEV_SJ];
  for (const candidate of candidates) if (candidate && isAbsolute(candidate) && existsSync(candidate)) return candidate;
  for (const dir of (env.PATH ?? "").split(delimiter)) {
    if (!dir) continue;
    const file = join(dir, "sj");
    if (existsSync(file)) return file;
  }
  return "";
}

function isFile(path: string): boolean {
  try { return statSync(path).isFile(); } catch { return false; }
}

function isDir(path: string): boolean {
  try { return statSync(path).isDirectory(); } catch { return false; }
}

/** A SuperJam project: a folder named `*.sj`, or an older session folder sj has already written. */
export function isProject(dir: string): boolean {
  return dir.replace(/[\\/]+$/, "").endsWith(".sj") || ["state.json", "song.json", "log.jsonl"].some((f) => existsSync(join(dir, f)));
}

/**
 * The settings as the person meant them. A project put in the program field moves to the project field (a
 * folder is never the program), and a folder that holds exactly one project means that project.
 */
export function tidySettings(next: Settings): Settings {
  let sj = next.sj.trim();
  let session = next.session.trim();
  if (sj && isDir(sj)) {
    if (isProject(sj) && (!session || !isProject(session))) session = sj;
    sj = "";
  }
  if (session && isDir(session) && !isProject(session)) {
    const inside = readdirSync(session).filter((name) => name.endsWith(".sj") && isDir(join(session, name)));
    if (inside.length === 1) session = join(session, inside[0]);
  }
  return { sj, session };
}

export interface SjAnswer { ok: boolean; text: string; data: any; pictures: { caption: string; path: string }[] }

/** Tools the panel may call, always as the human. */
export const PANEL_TOOLS = new Set(["accept", "reject", "set_slider"]);

export interface Listen { audio: string; seconds: number; label: string }

export class Jam {
  private stamp = "";
  private cached: JamState | undefined;
  private version = 0;
  private sessionDir = "";
  private sessionAt = 0;
  private heard: Heard | null = null;
  private decided: Decided[] = [];
  private quiet: [number, number][] = [];
  private busy = Promise.resolve();
  private picturesSeen = new Map<string, Picture>();
  private eventsKey = "";
  private events: SongEventsData | null = null;

  constructor(private readonly settings: () => Settings, private readonly env: NodeJS.ProcessEnv = process.env) {}

  get sj() { return locateSj(this.settings().sj, this.env); }

  private childEnv(): NodeJS.ProcessEnv {
    const session = this.settings().session.trim();
    return session ? { ...this.env, SJ_SESSION: session } : this.env;
  }

  async call(tool: string, args: Record<string, unknown> = {}, as?: string): Promise<SjAnswer> {
    const sj = this.sj;
    if (!sj) throw new Error("SuperJam's sj program was not found");
    const flags = ["call", "--json", ...(as ? ["--as", as] : []), tool, JSON.stringify(args)];
    const out = await run(sj, flags, { env: this.childEnv(), timeout: 120_000, okOutput: true });
    try {
      return JSON.parse(out) as SjAnswer;
    } catch {
      throw new Error(`sj answered something unexpected: ${out.slice(0, 200)}`);
    }
  }

  async session(): Promise<string> {
    const set = this.settings().session.trim() || this.env.SJ_SESSION?.trim();
    if (set) return resolve(set);
    // SuperJam's window can switch to another project at any time, and `sj` then follows it; ask again every
    // few seconds so the panel follows too.
    if (!this.sessionDir || Date.now() - this.sessionAt > 3000) {
      this.sessionDir = (await run(this.sj, ["path"], { env: this.childEnv(), timeout: 10_000 })).trim();
      this.sessionAt = Date.now();
    }
    return this.sessionDir;
  }

  /** Cheap: stats three files. Returns true when something the panel shows may have changed. */
  private async changed(): Promise<boolean> {
    const dir = await this.session();
    const part = (name: string) => {
      try {
        const s = statSync(join(dir, name));
        return `${s.mtimeMs}:${s.size}`;
      } catch {
        return "-";
      }
    };
    const stamp = [dir, this.sj, part("state.json"), part("log.jsonl"), part("song.json")].join("|");
    if (stamp === this.stamp && this.cached) return false;
    this.stamp = stamp;
    return true;
  }

  /** The panel's whole picture of the session. */
  async state(): Promise<JamState> {
    const sj = this.sj;
    const chosen = this.settings().sj.trim();
    if (!sj && chosen && isDir(chosen)) return this.problem("", "That is a folder, not the SuperJam program.",
      `The program field says “${chosen}”. Clear it: SuperJam finds its program by itself. To work on a project, put it in the Project field.`);
    const project = this.settings().session.trim();
    if (project && isDir(project) && !isProject(project)) return this.problem(sj, "That folder is not a SuperJam project.",
      `“${project}” has no project in it. In the settings, give a folder whose name ends in .sj (like “My song.sj”), or leave Project blank to follow the project open in SuperJam.`);
    if (!sj && chosen && isAbsolute(chosen)) return this.problem("", "The SuperJam program (sj) was not found.",
      `This panel's settings point to “${chosen}”, which does not exist. Fix the path there, or clear it to look in the usual places.`);
    if (!sj) return this.problem("", "The SuperJam program (sj) was not found.",
      `Build it with “cargo build -p sj” in the SuperJam folder, or put its full path in this panel's settings (or $SJ_BIN).`);
    try {
      if (!(await this.changed())) return this.cached!;
      const dir = await this.session();
      const answer = await this.call("get_state", {}, "human");
      if (!answer.ok) return this.problem(sj, "SuperJam could not open its session.", answer.text);
      const data = (answer.data ?? {}) as StateData;
      const song = await this.readSong(dir);
      const sounds = soundsOf(data);
      const isSong = !!(song && song.sections?.length && song.order?.length);
      const events = isSong ? await this.songEvents(song!) : null;
      const timeline = isSong ? songTimeline(song!, sounds, events ? songEvents(events) : []) : loopTimeline(answer.text, data);
      if (events?.sections?.length === timeline.sections.length) {
        // sj's own placement is the truth for the playhead (it knows about the ending).
        events.sections.forEach((s, i) => { timeline.sections[i].startS = s.start_s; timeline.sections[i].seconds = s.dur_s; });
        timeline.seconds = Math.max(timeline.seconds, (events as any).total_s ?? 0);
      }
      const print = fingerprint(song, data);
      if (!this.heard) this.heard = print;
      const unheard = markChanges(timeline, print, this.heard);
      const lines = await this.readLog(dir);
      const names: Record<string, { name: string; target: string }> = {};
      for (const sound of sounds) names[sound.block] = { name: sound.name, target: sound.target };
      const blocks = await this.blockNames(dir);
      for (const [id, info] of Object.entries(blocks)) names[id] ??= info;
      const drafts = draftsOf(data);
      const feed = feedOf(lines.filter((line) => !this.isQuiet(line)), names, this.decided);
      const picture = this.newestPicture(answer, lines, dir);
      const newestBuild = [...lines].reverse().find((line) => line.stage !== undefined && line.ok);
      const newestIsDraft = drafts.length > 0 && (!newestBuild || drafts.some((d) => d.block === newestBuild.block));
      // Our own reads append to log.jsonl; take the stamp after them so they do not trigger another read.
      this.stamp = "";
      await this.changed();
      this.cached = {
        version: ++this.version, sj, session: dir, problem: "", fix: "", rev: data.rev ?? 0, songRev: song?.rev ?? 0,
        timeline, drafts, feed, picture, newestIsDraft, unheard, canPlay: true, playNote: "",
        hint: timeline.kind === "loop"
          ? "No song yet. Ask the agent to “write a song from this loop: verse, chorus, verse, chorus”, or to change a sound."
          : "",
      };
      return this.cached;
    } catch (cause) {
      this.stamp = "";
      return this.problem(sj, "SuperJam did not answer.", errorText(cause));
    }
  }

  private problem(sj: string, problem: string, fix: string): JamState {
    this.stamp = "";
    return {
      version: ++this.version, sj, session: this.sessionDir, problem, fix, rev: 0, songRev: 0, timeline: null, drafts: [],
      feed: [], picture: null, newestIsDraft: false, unheard: 0, canPlay: false, playNote: "", hint: "",
    };
  }

  /** The notes and hits the band will play, from sj (cached per song version). Null when this sj has no song tools. */
  private async songEvents(song: Song): Promise<SongEventsData | null> {
    const key = `${this.sj}|${song.rev ?? 0}|${JSON.stringify(song).length}`;
    if (this.eventsKey === key) return this.events;
    this.eventsKey = key;
    this.events = null;
    try {
      const answer = await this.call("get_song_events", {}, "human");
      if (answer.ok && answer.data) this.events = answer.data as SongEventsData;
    } catch {
      // Older sj without song tools: the timeline uses the written notes only.
    }
    return this.events;
  }

  private async readSong(dir: string): Promise<Song | null> {
    try {
      return JSON.parse(await readFile(join(dir, "song.json"), "utf8")) as Song;
    } catch {
      return null;
    }
  }

  private async readLog(dir: string): Promise<LogLine[]> {
    let text = "";
    try {
      text = await readFile(join(dir, "log.jsonl"), "utf8");
    } catch {
      return [];
    }
    const rows = text.split("\n").slice(-600);
    const lines: LogLine[] = [];
    for (const row of rows) {
      if (!row.trim()) continue;
      try {
        lines.push(JSON.parse(row));
      } catch {
        // A line being written right now; it will be whole next time.
      }
    }
    return lines;
  }

  /** Names of every block ever made, so the feed can name removed ones too. */
  private async blockNames(dir: string): Promise<Record<string, { name: string; target: string }>> {
    try {
      const state = JSON.parse(await readFile(join(dir, "state.json"), "utf8"));
      const result: Record<string, { name: string; target: string }> = {};
      for (const [id, info] of Object.entries<any>(state.blocks ?? {})) result[id] = { name: info.name ?? id, target: info.target ?? "" };
      return result;
    } catch {
      return {};
    }
  }

  private newestPicture(answer: SjAnswer, lines: LogLine[], dir: string): Picture | null {
    for (const picture of answer.pictures ?? []) this.remember(picture.path, picture.caption, dir);
    let best: Picture | null = null;
    for (const picture of this.picturesSeen.values()) if (picture.path.startsWith(dir) && (!best || picture.t > best.t)) best = picture;
    // Pictures tools made are named `<tool>-<epoch ms>-<n>.png` in renders/.
    try {
      const renders = join(dir, "renders");
      for (const name of readdirSync(renders)) {
        const match = name.match(/^(.+)-(\d{12,})-\d+\.png$/);
        if (!match) continue;
        const t = Number(match[2]);
        if (!best || t > best.t) best = { path: join(renders, name), caption: this.picturesSeen.get(join(renders, name))?.caption ?? captionFor(match[1], lines, t), t };
      }
    } catch {
      // No renders yet.
    }
    return best;
  }

  private remember(path: string, caption: string, dir: string) {
    const match = path.match(/-(\d{12,})-\d+\.png$/);
    this.picturesSeen.set(path, { path, caption, t: match ? Number(match[1]) : Date.now() });
    void dir;
  }

  private isQuiet(line: LogLine) {
    return this.quiet.some(([from, to]) => line.t >= from && line.t <= to && line.by === "human");
  }

  /** The person heard what the timeline shows now: clear the "changed" marks. */
  markHeard() {
    if (!this.cached) return;
    this.stamp = "";
    this.heard = null;
  }

  async act(tool: string, args: Record<string, unknown>): Promise<string> {
    if (!PANEL_TOOLS.has(tool)) throw new Error(`The panel does not use ${tool}`);
    return this.serial(async () => {
      const name = this.cached?.drafts.find((d) => d.block === args.block)?.name;
      const t = Date.now();
      const answer = await this.call(tool, args, "human");
      this.stamp = "";
      if (name && answer.ok && (tool === "accept" || tool === "reject")) this.decided = [...this.decided.slice(-20), { t, call: tool, name }];
      if (!answer.ok) throw new Error(answer.text);
      return answer.text;
    });
  }

  /** Audio of what the timeline shows. `before` plays the newest draft switched off. */
  async listen(before: string | undefined): Promise<Listen> {
    return this.serial(async () => {
      const dir = await this.session();
      let restore: number | undefined;
      const start = Date.now();
      if (before) {
        const draft = this.cached?.drafts.find((d) => d.block === before);
        if (!draft) throw new Error("That draft is gone");
        restore = draft.slider;
        await this.mustCall("set_slider", { block: before, value: 0 });
      }
      let path: string;
      try {
        const name = before ? "panel-before" : "panel-now";
        const answer = this.cached?.timeline?.kind === "song"
          ? await this.mustCall("export_song_wav", { name })
          : await this.mustCall("export_wav", { name });
        path = exportedPath(answer, dir);
      } finally {
        if (before && restore !== undefined) await this.mustCall("set_slider", { block: before, value: restore });
        if (before) this.quiet.push([start - 5, Date.now() + 5]);
        this.quiet = this.quiet.slice(-50);
        this.stamp = "";
      }
      const pcm = readWav(await readFile(path));
      const audio = `data:audio/wav;base64,${Buffer.from(previewWav(pcm)).toString("base64")}`;
      return { audio, seconds: pcm.frames / pcm.rate, label: before ? "before" : "now" };
    });
  }

  private async mustCall(tool: string, args: Record<string, unknown>) {
    const answer = await this.call(tool, args, "human");
    if (!answer.ok) throw new Error(answer.text);
    return answer;
  }

  /** A picture from the session's renders folder, as a data URL. Nothing outside that folder. */
  async picture(path: string): Promise<string> {
    const dir = resolve(await this.session(), "renders");
    const file = resolve(path);
    if (!file.startsWith(dir + sep) || !file.endsWith(".png")) throw new Error("Not a SuperJam picture");
    return `data:image/png;base64,${(await readFile(file)).toString("base64")}`;
  }

  private serial<T>(work: () => Promise<T>): Promise<T> {
    const next = this.busy.then(work, work);
    this.busy = next.then(() => undefined, () => undefined);
    return next;
  }
}

/** export_wav answers "Wrote one pass of master (8.2 s) to /path/x.wav"; newer builds may put it in data.path. */
export function exportedPath(answer: SjAnswer, dir: string): string {
  const fromData = typeof answer.data?.path === "string" ? answer.data.path : "";
  const fromText = answer.text.match(/ to (\/.+?\.wav)\b/)?.[1] ?? "";
  const path = fromData || fromText;
  if (!path || !resolve(path).startsWith(resolve(dir) + sep)) throw new Error("SuperJam did not say where it wrote the audio");
  return path;
}

function captionFor(tool: string, lines: LogLine[], t: number): string {
  const line = [...lines].reverse().find((l) => l.stage !== undefined && Math.abs(l.t - t) < 30_000);
  const what = tool === "create_block" ? "a new sound" : tool === "revise_block" ? "a changed sound" : "the sound";
  return line?.target ? `Before and after ${what} on ${where(line.target)}` : `Before and after ${what}`;
}
