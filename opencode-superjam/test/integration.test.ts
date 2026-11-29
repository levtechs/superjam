import test from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtemp, realpath, rm } from "node:fs/promises";
import { join, resolve, sep } from "node:path";
import { tmpdir } from "node:os";
import { Jam, locateSj } from "../src/backend/jam";
import { run } from "../src/backend/process";
import { feedText, type Settings } from "../src/model";
import { Browser, findChrome } from "./browser";

// These run against the real `sj` (from $SUPERJAM_PLUGIN_SJ, $SJ_BIN, the repo's debug build or the PATH) in a
// fresh temporary session folder. Nothing here plays sound: audio is only written to files and decoded.
const sj = locateSj(process.env.SUPERJAM_PLUGIN_SJ ?? "");
const skip = sj ? false : "sj was not found: build it with `cargo build -p sj`";

async function freshSession(name: string) {
  return realpath(await mkdtemp(join(tmpdir(), `superjam-${name}-`)));
}

/** What the agent does, through the same command line it would use. */
async function agent(session: string, tool: string, args: Record<string, unknown> = {}) {
  const out = await run(sj, ["call", "--json", tool, JSON.stringify(args)], { env: { ...process.env, SJ_SESSION: session }, timeout: 120_000, okOutput: true });
  const answer = JSON.parse(out);
  assert.ok(answer.ok, answer.text);
  return answer;
}

test("backend: a draft from a recipe, tried, kept, and the feed follows", { skip, timeout: 180_000 }, async () => {
  const session = await freshSession("backend");
  const settings: Settings = { sj, session };
  const jam = new Jam(() => settings);
  try {
    const empty = await jam.state();
    assert.equal(empty.problem, "", empty.fix);
    assert.equal(empty.timeline?.kind, "loop");
    assert.equal(empty.drafts.length, 0);
    assert.match(empty.hint, /Ask the agent/);

    const made = await agent(session, "create_block", { recipe: "transient-shaper" });
    const block = made.data.block as string;
    const drafted = await jam.state();
    assert.equal(drafted.drafts.length, 1);
    assert.equal(drafted.drafts[0].block, block);
    assert.ok(drafted.newestIsDraft, "Before/After is offered for the newest draft");
    const drums = drafted.timeline!.lanes.find((l) => l.id === "drums")!;
    assert.ok(drums.sounds.some((s) => s.block === block && s.draft), "the draft sits on the drums lane");
    const madeLine = drafted.feed.map(feedText).find((t) => t.startsWith("Made "));
    assert.ok(madeLine, `feed says what was made: ${drafted.feed.map(feedText).join(" / ")}`);
    assert.ok(drafted.picture, "the newest before/after picture is shown");
    assert.ok(resolve(drafted.picture!.path).startsWith(resolve(session, "renders") + sep));
    assert.match(await jam.picture(drafted.picture!.path), /^data:image\/png;base64,/);
    await assert.rejects(jam.picture(join(session, "state.json")), /Not a SuperJam picture/);

    // Try the strength before deciding.
    await jam.act("set_slider", { block, value: 0.2 });
    assert.ok(Math.abs((await jam.state()).drafts[0].slider - 0.2) < 1e-6);

    // Listening writes a file and hands back a small preview; it never plays here.
    const now = await jam.listen(undefined);
    assert.match(now.audio, /^data:audio\/wav;base64,/);
    assert.ok(now.seconds > 4 && now.seconds < 30, `loop length ${now.seconds}`);
    const before = await jam.listen(block);
    assert.equal(before.label, "before");
    assert.ok(Math.abs((await jam.state()).drafts[0].slider - 0.2) < 1e-6, "Before puts the strength back afterwards");

    const feedBefore = (await jam.state()).feed.map(feedText);
    await jam.act("accept", { block });
    const kept = await jam.state();
    assert.equal(kept.drafts.length, 0);
    assert.ok(!kept.timeline!.lanes.find((l) => l.id === "drums")!.sounds.find((s) => s.block === block)!.draft);
    const feedAfter = kept.feed.map(feedText);
    assert.notDeepEqual(feedAfter, feedBefore);
    assert.equal(feedAfter.at(-1), "You kept Punch", "a keep made in the panel names the sound");
    assert.ok(!feedAfter.some((t) => /looked at the session|recorded/i.test(t)), `the panel's own reads stay out of the feed: ${feedAfter.join(" / ")}`);

    await assert.rejects(jam.act("remove_block", { block }), /does not use/);
  } finally {
    await rm(session, { recursive: true, force: true });
  }
});

test("backend: a song shows sections and parts", { skip, timeout: 180_000 }, async (t) => {
  const tools = await run(sj, ["tools"], { timeout: 30_000 });
  if (!/get_song_events/.test(tools)) { t.skip("this sj has no song tools yet"); return; }
  const session = await freshSession("song");
  const jam = new Jam(() => ({ sj, session }));
  try {
    await jam.state();
    await agent(session, "set_song", { title: "Test Song", key: "E minor", style: "rock" });
    await agent(session, "set_section", { section: "verse", bars: 4, tempo: 110, meter: "4/4", chords: "Em | C | G | D" });
    await agent(session, "set_section", { section: "chorus", bars: 4, tempo: 110, meter: "4/4", chords: "C | G | D | Em" });
    await agent(session, "set_bass", { section: "verse", style: "root8" });
    await agent(session, "set_part", { section: "chorus", part: "keys", instrument: "keys", notes: "1.1 E4 1/2; 1.3 G4 1/2" });
    const state = await jam.state();
    assert.equal(state.timeline?.kind, "song");
    assert.deepEqual(state.timeline!.sections.map((s) => s.label), ["Verse", "Chorus"]);
    assert.equal(state.timeline!.bars, 8);
    const bass = state.timeline!.lanes.find((l) => l.id === "bass")!;
    assert.ok(bass.hits.length > 0, "the bass notes come from sj's own performance of the song");
    assert.ok(state.unheard > 0, "the new parts are marked until the person listens");
    const listen = await jam.listen(undefined);
    assert.ok(listen.seconds > 8, `the whole song is exported (${listen.seconds} s)`);
    jam.markHeard();
    assert.equal((await jam.state()).unheard, 0);
  } finally {
    await rm(session, { recursive: true, force: true });
  }
});

test("panel in a browser: see the draft, keep it, see the feed change", { skip: skip || (!findChrome() && "Chrome was not found"), timeout: 180_000 }, async () => {
  const session = await freshSession("panel");
  await agent(session, "create_block", { recipe: "transient-shaper" });
  const port = 4400 + Math.floor(Math.random() * 400);
  const server = spawn(join(import.meta.dirname, "..", "node_modules", ".bin", "tsx"), ["dev/server.ts"], {
    cwd: join(import.meta.dirname, ".."),
    env: { ...process.env, SUPERJAM_DEMO_SESSION: session, SUPERJAM_PLUGIN_SJ: sj, PORT: String(port) },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let log = "";
  server.stdout!.on("data", (d) => { log += d; });
  server.stderr!.on("data", (d) => { log += d; });
  let browser: Browser | undefined;
  try {
    for (let i = 0; i < 100 && !log.includes("SuperJam UI demo"); i++) await new Promise((r) => setTimeout(r, 100));
    assert.ok(log.includes("SuperJam UI demo"), log);
    browser = await Browser.open(`http://127.0.0.1:${port}/`);
    await browser.until(`document.querySelector(".sj-draft")`, "the draft card");
    const card = await browser.eval<string>(`document.querySelector(".sj-draft").textContent`);
    assert.match(card, /Keep/);
    assert.match(card, /Discard/);
    assert.match(card, /Strength/);
    assert.ok(await browser.eval(`!!document.querySelector('[data-testid="timeline"] .sj-chip.draft')`), "the draft is marked on the timeline");
    const feedBefore = await browser.eval<string>(`document.querySelector('[data-testid="activity"]').textContent`);
    assert.match(feedBefore, /Made /);
    const words = await browser.eval<string>(`document.body.innerText`);
    assert.doesNotMatch(words, /compressor|LUFS|manifest|wasm|\btarget\b/i);

    assert.ok(await browser.click("Keep", `document.querySelector(".sj-draft")`));
    await browser.until(`!document.querySelector(".sj-draft")`, "the draft to go away");
    await browser.until(`document.querySelector('[data-testid="activity"]').textContent.includes("You kept Punch")`, "the feed to show the keep");
    assert.ok(await browser.eval(`!document.querySelector('[data-testid="timeline"] .sj-chip.draft')`));
    // The decision really reached sj, as the person.
    const state = await agent(session, "get_state");
    const entry = Object.values(state.data.chains as Record<string, { draft: boolean }[]>).flat()[0];
    assert.equal(entry.draft, false);
  } finally {
    await browser?.close();
    server.kill("SIGTERM");
    await rm(session, { recursive: true, force: true });
  }
});
