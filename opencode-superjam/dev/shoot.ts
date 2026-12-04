import { spawn } from "node:child_process";
import { cp, mkdir, mkdtemp, readdir, rm, writeFile } from "node:fs/promises";
import { homedir, tmpdir } from "node:os";
import { basename, join } from "node:path";
import { locateSj } from "../src/backend/sj";
import { Browser, sleep } from "../test/browser";

// Takes the screenshots in docs/images from copies of real SuperJam projects. Chrome runs headless and muted, and
// nothing presses Play.
//   npx tsx dev/shoot.ts [Song.sj ...]
// Without arguments it uses SuperJam's demo songs "Rise" and "Last Tram to Lapa".
const sj = locateSj(process.env.SUPERJAM_PLUGIN_SJ ?? "");
if (!sj) throw new Error("sj was not found");
const here = join(import.meta.dirname, "..");
const out = process.env.SHOOT_OUT || join(here, "docs", "images");
await mkdir(out, { recursive: true });
const work = await mkdtemp(join(tmpdir(), "superjam-shots-"));
const demos = join(homedir(), "Library", "Application Support", "superjam", "projects");

const shoot = async (name: string, project: string, opts: { width?: number; height?: number; seek?: number } = {}) => {
  const port = 4800 + Math.floor(Math.random() * 300);
  const server = spawn(join(here, "node_modules", ".bin", "tsx"), ["dev/server.ts"], {
    cwd: here,
    // sj's own cache goes in the scratch folder too, so the copies leave nothing behind.
    env: { ...process.env, SUPERJAM_DEMO_PROJECT: project, SUPERJAM_PLUGIN_SJ: sj, SUPERJAM_DEMO_CACHE: join(work, "cache"), SJ_CACHE: join(work, "sj-cache"), PORT: String(port) },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let log = "";
  server.stdout!.on("data", (d) => { log += d; });
  server.stderr!.on("data", (d) => { log += d; });
  let browser: Browser | undefined;
  try {
    for (let i = 0; i < 150 && !log.includes("panel preview"); i++) await sleep(100);
    browser = await Browser.open(`http://127.0.0.1:${port}/`, opts.width ?? 760, opts.height ?? 520);
    // A song's shot waits for that song's rows; the empty panel shows first while it loads.
    await browser.until(project ? `document.querySelector(".sj .row-name") && document.querySelector(".sj .hit")` : `document.querySelector(".sj .nothing")`, "the panel", 30_000);
    await sleep(600);
    if (opts.seek) {
      await browser.eval(`(() => {
        const hit = document.querySelector(".sj .hit"); const r = hit.getBoundingClientRect();
        const at = { clientX: r.left + r.width * ${opts.seek}, clientY: r.top + 70, button: 0, pointerId: 1, bubbles: true };
        hit.setPointerCapture = () => {};
        hit.dispatchEvent(new PointerEvent("pointerdown", at));
        hit.dispatchEvent(new PointerEvent("pointerup", at));
      })()`);
      await sleep(200);
    }
    await writeFile(join(out, `${name}.png`), await browser.screenshot(false));
    console.log(`wrote ${name}.png`);
  } finally {
    await browser?.close();
    server.kill("SIGTERM");
  }
};

const copy = async (from: string) => {
  const to = join(work, basename(from).replace(/^Demo - /, ""));
  await cp(from, to, { recursive: true });
  return to;
};

try {
  const given = process.argv.slice(2);
  const songs = given.length ? given : (await readdir(demos)).filter((n) => /^Demo - (Rise|Last Tram)/.test(n)).map((n) => join(demos, n));
  await shoot("empty", "");
  for (const [i, song] of songs.entries()) {
    const project = await copy(song);
    const name = basename(project, ".sj").toLowerCase().replace(/[^a-z0-9]+/g, "-");
    await shoot(name, project, { seek: 0.3 });
    if (i === 0) await shoot(`${name}-narrow`, project, { width: 400, height: 520, seek: 0.3 });
  }
} finally {
  await rm(work, { recursive: true, force: true });
}
