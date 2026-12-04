// Finding SuperJam on this Mac: the `sj` program, the app, the folder of the project the window has open.

import { existsSync, readFileSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { basename, delimiter, dirname, isAbsolute, join } from "node:path";
import { run } from "./process.ts";

export const APP = "/Applications/SuperJam.app";
export const APP_SJ = `${APP}/Contents/MacOS/sj`;
export const DEV_SJ = "/Users/lev/code/superjam/target/debug/sj";

/** Setting, then $SJ_BIN, then the installed app, then the repo's debug build, then `sj` on the PATH. */
export function locateSj(setting: string, env: NodeJS.ProcessEnv = process.env): string {
  const chosen = setting.trim();
  // A full path the person chose is final: if it is wrong, say so rather than quietly using another sj.
  if (chosen && isAbsolute(chosen)) return isFile(chosen) ? chosen : "";
  for (const candidate of [env.SJ_BIN?.trim() ?? "", APP_SJ, DEV_SJ]) {
    if (candidate && isAbsolute(candidate) && isFile(candidate)) return candidate;
  }
  for (const dir of (env.PATH ?? "").split(delimiter)) {
    if (dir && isFile(join(dir, "sj"))) return join(dir, "sj");
  }
  return "";
}

/** The window that goes with an `sj`: the app bundle it sits in, or the `superjam` built next to it. */
export function locateApp(sj: string): { bundle?: string; binary?: string } {
  const bundle = sj.match(/^(.*\.app)\/Contents\/MacOS\/sj$/)?.[1];
  if (bundle) return { bundle };
  const binary = sj ? join(dirname(sj), "superjam") : "";
  if (binary && isFile(binary)) return { binary };
  return existsSync(APP) ? { bundle: APP } : {};
}

export function isFile(path: string): boolean {
  try { return statSync(path).isFile(); } catch { return false; }
}

export function isDir(path: string): boolean {
  try { return statSync(path).isDirectory(); } catch { return false; }
}

/** A SuperJam project: a folder sj has written a song or a state into. */
export function isProject(dir: string): boolean {
  return isDir(dir) && (isFile(join(dir, "song.json")) || isFile(join(dir, "state.json")));
}

/** A project's name as the window shows it: the folder's name without `.sj`. */
export function projectName(dir: string): string {
  return basename(dir.replace(/[\\/]+$/, "")).replace(/\.sj$/i, "");
}

/** SuperJam's own folder (`SJ_PROJECTS`, else `SJ_DATA`, else Application Support), as `sj` works it out. */
export function superjamHome(env: NodeJS.ProcessEnv = process.env): string {
  const given = env.SJ_PROJECTS?.trim() || env.SJ_DATA?.trim();
  return given || join(homedir(), "Library", "Application Support", "superjam");
}

/** The project the SuperJam window has open (the folder `sj` works on when none is named), if any. */
export function currentProject(env: NodeJS.ProcessEnv = process.env): string {
  const home = superjamHome(env);
  let text = "";
  try { text = readFileSync(join(home, "current"), "utf8").trim(); } catch { return ""; }
  if (!text) return "";
  if (isAbsolute(text) && isDir(text)) return text;
  // A note from before the projects folder moved: the same project in today's folder.
  const here = join(home, "projects", basename(text));
  return isDir(here) ? here : "";
}

export interface SjAnswer { ok: boolean; text: string; data: any }

/**
 * Calls one SuperJam tool on a project. As "window": these are the person's own view's calls, which SuperJam
 * leaves out of the agent's activity.
 */
export async function sjCall(sj: string, project: string, tool: string, args: object, options: { signal?: AbortSignal; timeout?: number; env?: Record<string, string> } = {}): Promise<SjAnswer> {
  const out = await run(sj, ["call", "--json", "--session", project, "--as", "window", tool, JSON.stringify(args)], {
    signal: options.signal, timeout: options.timeout ?? 30_000, okOutput: true,
    env: options.env ? { ...process.env, ...options.env } : undefined,
  });
  const answer = JSON.parse(out) as SjAnswer;
  if (!answer.ok) throw new Error(answer.text || `SuperJam could not ${tool.replace(/_/g, " ")}`);
  return answer;
}
