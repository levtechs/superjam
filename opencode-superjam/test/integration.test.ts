import test, { after } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { cp, mkdtemp, readdir, realpath, rm, stat, writeFile } from "node:fs/promises";
import { existsSync, mkdtempSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, relative } from "node:path";
import { Follow } from "../src/backend/follow";
import { locateSj } from "../src/backend/sj";
import { Browser, findChrome, sleep } from "./browser";

// These run against the real `sj` (from $SUPERJAM_PLUGIN_SJ, $SJ_BIN, the app or the repo's debug build) on a
// copy of one of SuperJam's demo songs. Nothing plays sound. Making a song into sound is heavy, so it only runs
// with SUPERJAM_TEST_RENDER=1, and never next to another render (sj itself waits for one to finish).
const sj = locateSj(process.env.SUPERJAM_PLUGIN_SJ ?? "");
const demos = join(homedir(), "Library", "Application Support", "superjam", "projects");
const demo = existsSync(demos) ? (await readdir(demos)).find((n) => n.startsWith("Demo - Rise") && n.endsWith(".sj")) : undefined;
const skip = !sj ? "sj was not found: build it with `cargo build -p sj`" : !demo ? "SuperJam's demo songs are not installed" : false;

// sj keeps what it renders in a cache of its own: point it into a scratch folder that goes when the tests end, so
// test songs never fill the person's real cache (the panel's server and its sj calls inherit this).
const scratch = mkdtempSync(join(tmpdir(), "superjam-it-cache-"));
process.env.SJ_CACHE = join(scratch, "sj");
after(() => rm(scratch, { recursive: true, force: true }));

/** Every file in a folder with its size and time, to tell whether anything was written there. */
async function snapshot(dir: string): Promise<string> {
  const lines: string[] = [];
  const walk = async (d: string): Promise<void> => {
    for (const entry of await readdir(d, { withFileTypes: true })) {
      const p = join(d, entry.name);
      if (entry.isDirectory()) await walk(p);
      else { const s = await stat(p); lines.push(`${relative(dir, p)} ${s.size} ${s.mtimeMs}`); }
    }
  };
  await walk(dir);
  return lines.sort().join("\n");
}

/** Ten seconds of silence: what the panel plays in the test, in a Chrome that is muted besides. */
function silence(): Buffer {
  const rate = 8_000, frames = rate * 10;
  const wav = Buffer.alloc(44 + frames * 2);
  wav.write("RIFF", 0); wav.writeUInt32LE(36 + frames * 2, 4); wav.write("WAVE", 8);
  wav.write("fmt ", 12); wav.writeUInt32LE(16, 16); wav.writeUInt16LE(1, 20); wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(rate, 24); wav.writeUInt32LE(rate * 2, 28); wav.writeUInt16LE(2, 32); wav.writeUInt16LE(16, 34);
  wav.write("data", 36); wav.writeUInt32LE(frames * 2, 40);
  return wav;
}

async function copyOfDemo(): Promise<{ root: string; project: string }> {
  const root = await realpath(await mkdtemp(join(tmpdir(), "superjam-it-")));
  const project = join(root, "Rise.sj");
  await cp(join(demos, demo!), project, { recursive: true });
  return { root, project };
}

test("follows a real song: parts, the band's rows and the free tracks", { skip, timeout: 120_000 }, async () => {
  const { root, project } = await copyOfDemo();
  const follow = new Follow({ key: "k", serverID: "s", sessionID: "x", directory: root }, { project: "", t: 0 }, { sj, cache: join(root, "cache") });
  try {
    const before = await snapshot(project);
    follow.discover([{ path: project, t: Date.now() }]);
    await follow.refresh();
    const { status } = follow;
    // Showing a song writes nothing into its project: no log line, no "seen" file, no upkeep.
    assert.equal(await snapshot(project), before);
    assert.equal(status.problem, "");
    assert.equal(status.found, true);
    assert.equal(status.name, "Rise");
    const song = status.song!;
    assert.ok(song.parts.length > 1, "parts");
    assert.ok(song.end_s > 10, "length");
    assert.ok(song.rows.length > 1, "rows");
    assert.ok(song.rows.some((r) => r.notes.length > 0), "notes");
    for (const part of song.parts) assert.ok(part.dur_s > 0 && part.tempo > 0, part.name);

    if (process.env.SUPERJAM_TEST_RENDER === "1") {
      const answer = JSON.parse(await follow.listen()) as { audio: string; version: string; project: string };
      assert.match(answer.audio, /^data:audio\/(mp4|wav);base64,/);
      assert.equal(answer.version, status.version);
      assert.equal(answer.project, project);
      assert.ok(answer.audio.length > 100_000);
    }
  } finally {
    await follow.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("panel: empty until the session names a project, then shows its song", { skip: skip || (!findChrome() && "Chrome was not found"), timeout: 120_000 }, async () => {
  const { root, project } = await copyOfDemo();
  await writeFile(join(root, "silence.wav"), silence());
  const port = 4600 + Math.floor(Math.random() * 300);
  const here = join(import.meta.dirname, "..");
  const server = spawn(join(here, "node_modules", ".bin", "tsx"), ["dev/server.ts"], {
    cwd: here,
    env: {
      ...process.env, SUPERJAM_PLUGIN_SJ: sj, SUPERJAM_DEMO_PROJECT: "", SUPERJAM_DEMO_CACHE: join(root, "cache"),
      SUPERJAM_DEMO_SOUND: join(root, "silence.wav"), PORT: String(port),
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let log = "";
  server.stdout!.on("data", (d) => { log += d; });
  server.stderr!.on("data", (d) => { log += d; });
  let browser: Browser | undefined;
  try {
    for (let i = 0; i < 150 && !log.includes("panel preview"); i++) await sleep(100);
    assert.match(log, /panel preview/, log);
    browser = await Browser.open(`http://127.0.0.1:${port}/`, 760, 700);
    await browser.until(`document.querySelector(".sj .nothing h2")?.textContent === "No song yet"`, "the empty project");
    assert.match(await browser.eval<string>(`document.querySelector(".sj .status").textContent`), /Waiting for your agent/);

    // The agent names the project in a tool call.
    await fetch(`http://127.0.0.1:${port}/api/mention`, { method: "POST", body: JSON.stringify({ path: project }) });
    await browser.until(`document.querySelectorAll(".sj .row-name").length > 1`, "the song's rows", 30_000);
    assert.equal(await browser.eval(`document.querySelector(".sj .project").textContent`), "Rise");
    assert.ok(await browser.eval<number>(`document.querySelectorAll(".sj .part").length`) > 1);
    assert.equal(await browser.eval(`!!document.querySelector(".sj .nothing")`), false);

    // Clicking the song moves the playhead and the clock, without playing anything.
    await browser.eval(`(() => {
      const hit = document.querySelector(".sj .hit"); const r = hit.getBoundingClientRect();
      const at = { clientX: r.left + r.width / 2, clientY: r.top + 70, button: 0, pointerId: 1, bubbles: true };
      hit.setPointerCapture = () => {};
      hit.dispatchEvent(new PointerEvent("pointerdown", at));
      hit.dispatchEvent(new PointerEvent("pointerup", at));
    })()`);
    await browser.until(`document.querySelector(".sj .clock").textContent.includes("bar ") && !document.querySelector(".sj .clock").textContent.endsWith("0:00")`, "the playhead to move");

    // Play (silence, muted): the first sound made must not restart the panel's following or drop the sound.
    const watches = async () => (await (await fetch(`http://127.0.0.1:${port}/api/watches`, { method: "POST", body: "{}" })).json() as { value: number }).value;
    const started = await watches();
    await browser.eval(`document.querySelector('.sj button[title^="Back to the start"]').click()`);
    await browser.eval(`document.querySelector('.sj button[title^="Play the song"]').click()`);
    await browser.until(`!!document.querySelector('.sj button[title^="Stop"]')`, "the song to play");
    await sleep(1_500);
    assert.ok(await browser.eval<boolean>(`!!document.querySelector('.sj button[title^="Stop"]')`), "still playing");
    assert.equal(await browser.eval(`!!document.querySelector(".sj .status.bad")`), false, await browser.eval<string>(`document.querySelector(".sj .status").textContent`));
    assert.notEqual(await browser.eval<string>(`document.querySelector(".sj .clock").textContent.trim().slice(-4)`), "0:00");
    assert.equal(await watches(), started, "following was restarted");
    await browser.eval(`document.querySelector('.sj button[title^="Stop"]').click()`);
  } finally {
    await browser?.close();
    server.kill("SIGTERM");
    await rm(root, { recursive: true, force: true });
  }
});
