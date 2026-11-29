import { spawn } from "node:child_process";
import { cp, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { locateSj } from "../src/backend/jam";
import { run } from "../src/backend/process";
import { Browser, sleep } from "../test/browser";

// Takes the screenshots in docs/images from real session folders made with `sj call`.
// Chrome runs headless with its audio muted, and nothing presses Play.
//   npx tsx dev/shoot.ts [song-session-folder]
// Without a song folder, a short song is written with the song tools.
const sj = locateSj(process.env.SUPERJAM_PLUGIN_SJ ?? "");
if (!sj) throw new Error("sj was not found");
const here = join(import.meta.dirname, "..");
const out = join(here, "docs", "images");
await mkdir(out, { recursive: true });
const work = await mkdtemp(join(tmpdir(), "superjam-shots-"));

const call = async (session: string, tool: string, args: object = {}, as = "agent") => {
  const text = await run(sj, ["call", "--json", "--as", as, tool, JSON.stringify(args)], { env: { ...process.env, SJ_SESSION: session }, timeout: 120_000, okOutput: true });
  const answer = JSON.parse(text);
  if (!answer.ok) throw new Error(`${tool}: ${answer.text}`);
  return answer;
};

const shoot = async (name: string, session: string, opts: { sj?: string; width?: number; height?: number; prepare?: (b: Browser) => Promise<void> } = {}) => {
  const port = 4800 + Math.floor(Math.random() * 300);
  const server = spawn(join(here, "node_modules", ".bin", "tsx"), ["dev/server.ts"], {
    cwd: here,
    env: { ...process.env, SUPERJAM_DEMO_SESSION: session, SUPERJAM_PLUGIN_SJ: opts.sj ?? sj, PORT: String(port) },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let log = "";
  server.stdout!.on("data", (d) => { log += d; });
  server.stderr!.on("data", (d) => { log += d; });
  let browser: Browser | undefined;
  try {
    for (let i = 0; i < 150 && !log.includes("SuperJam UI demo"); i++) await sleep(100);
    browser = await Browser.open(`http://127.0.0.1:${port}/`, opts.width ?? 760, opts.height ?? 900);
    await browser.until(`document.querySelector(".sj-bar")`, "the panel");
    await sleep(1500);
    await opts.prepare?.(browser);
    await writeFile(join(out, `${name}.png`), await browser.screenshot(true));
    console.log(`wrote ${name}.png`);
  } finally {
    await browser?.close();
    server.kill("SIGTERM");
  }
};

try {
  // 1. A brand-new session: nothing made yet.
  const empty = join(work, "empty");
  await mkdir(empty);
  await shoot("empty", empty);

  // 2. The loop, with two sounds waiting for a decision and one already kept.
  const loop = join(work, "loop");
  await mkdir(loop);
  const air = await call(loop, "create_block", { recipe: "air", target: "master" });
  await call(loop, "accept", { block: air.data?.block ?? air.data?.id }, "human").catch(() => undefined);
  await call(loop, "create_block", { recipe: "amp-crunch", target: "guitar" });
  await call(loop, "create_block", { recipe: "transient-shaper" });
  await shoot("loop-drafts", loop);

  // 3. A song.
  const given = process.argv[2];
  const song = join(work, "song");
  if (given) await cp(given, song, { recursive: true });
  else {
    await mkdir(song);
    await call(song, "set_song", { title: "Late Bus", key: "E minor", style: "rock" });
  }
  // The agent changes the bridge's bass while the panel is open, so the change is marked.
  await shoot("song", song, {
    height: 1000,
    prepare: async (b) => {
      if (!given) return;
      await call(song, "set_bass", { section: "bridge", style: "halftime" });
      await b.until(`document.querySelector('[data-testid="unheard"]')`, "the change to be marked");
      await sleep(500);
    },
  });

  // 4. sj cannot be found.
  await shoot("no-sj", empty, { sj: "/nowhere/sj", height: 500 });
} finally {
  await rm(work, { recursive: true, force: true });
}
