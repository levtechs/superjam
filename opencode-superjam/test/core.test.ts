import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile, chmod, mkdir } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import {
  barAt, draftsOf, feedOf, feedText, fingerprint, loopTimeline, markChanges, percent, secondsAt, songEvents, songTimeline,
  triedTo, type LogLine, type Song, type StateData,
} from "../src/model";
import { exportedPath, locateSj, tidySettings } from "../src/backend/jam";
import { previewWav, readWav } from "../src/backend/wav";

const LOOP_TEXT = "Loop: 4 bars at 117 bpm (8.2 s).\nDrums: a real drummer's rock groove (52 hits) played on a sampled kit, one bus per drum. Guitar: a dry direct-input riff in E minor, not yet through any amp. Keys: electric piano chords, Em7 Cmaj7 G D.";

const STATE: StateData = {
  bpm: 117, beats: 16, seconds: 8.2, rev: 3,
  chains: {
    kick: [{ block: "punch", by: "agent", draft: true, name: "Punch", slider: 0.5, version: 1,
      manifest: { name: "Punch", description: "Makes the kick hit harder.", target: "kick",
        slider: { bipolar: true, default: 0.5, label: "Punch", neg_label: "softer", pos_label: "harder" } } } as any],
    guitar: [{ block: "crunch", by: "human", draft: false, name: "Crunch", slider: 0.3, version: 2, manifest: { name: "Crunch" } } as any],
  },
};

const SONG: Song = {
  title: "Late Bus", key: "E minor", style: "rock", rev: 4,
  sections: [
    { id: "verse", bars: 8, tempo: 120, meter: [4, 4], chords: "Em | C | G | D", bass: { style: "root8" } as any },
    { id: "bridge", bars: 4, tempo: 90, meter: [6, 8], chords: "Am | Em" },
  ],
  order: ["verse", "bridge", "verse"],
};

test("the loop timeline speaks plainly and carries the drafts", () => {
  const timeline = loopTimeline(LOOP_TEXT, STATE);
  assert.equal(timeline.kind, "loop");
  assert.equal(timeline.bars, 4);
  const lanes = Object.fromEntries(timeline.lanes.map((l) => [l.id, l]));
  assert.ok(lanes.drums && lanes.guitar && lanes.keys);
  const all = timeline.lanes.flatMap((l) => l.spans.map((s) => s.text)).join(" | ");
  assert.doesNotMatch(all, /direct-input|bus|hits\)|sampled/);
  assert.deepEqual(lanes.drums.sounds.map((s) => [s.name, s.draft]), [["Punch", true]]);
  assert.deepEqual(lanes.guitar.sounds.map((s) => [s.name, s.draft]), [["Crunch", false]]);
  assert.deepEqual(timeline.chords.map((c) => c.name), ["Em7", "Cmaj7", "G", "D"]);
});

test("drafts: only the agent's undecided blocks, with strength in words", () => {
  const drafts = draftsOf(STATE);
  assert.equal(drafts.length, 1);
  assert.equal(drafts[0].block, "punch");
  assert.equal(percent(0.5), "+50%");
  assert.equal(percent(-0.25), "−25%");
});

test("the song timeline places sections with their own tempo and metre", () => {
  const timeline = songTimeline(SONG, []);
  assert.equal(timeline.kind, "song");
  assert.deepEqual(timeline.sections.map((s) => [s.label, s.start, s.bars]), [["Verse 1", 0, 8], ["Bridge", 8, 4], ["Verse 2", 12, 8]]);
  // 8 bars of 4/4 at 120 = 16 s; 4 bars of 6/8 at 90 (quarter-note beats) = 4 * 3 * 60/90 = 8 s.
  assert.ok(Math.abs(timeline.sections[1].startS - 16) < 1e-6);
  assert.ok(Math.abs(timeline.sections[2].startS - 24) < 1e-6);
  assert.ok(Math.abs(barAt(timeline, 20) - 10) < 1e-6, "halfway through the bridge is bar 10");
  assert.ok(Math.abs(secondsAt(timeline, 10) - 20) < 1e-6);
  const bass = timeline.lanes.find((l) => l.id === "bass")!;
  assert.equal(bass.spans[0].text, "steady root notes");
});

test("sj's performed events land on the right bars and lanes", () => {
  const placed = songEvents({
    rev: 4, sections: [
      { id: "verse", nth: 0, start_s: 0, dur_s: 16, start_bar: 0, bars: 8, tempo: 120, meter: [4, 4] },
      { id: "bridge", nth: 0, start_s: 16, dur_s: 8, start_bar: 8, bars: 4, tempo: 90, meter: [6, 8] },
    ],
    lanes: { kick: [{ t_s: 2, dur_s: 0.1, key: 36, vel: 100 }], bass: [{ t_s: 20, dur_s: 0.5, key: 40, vel: 90 }] },
  } as any);
  const kick = placed.find((p) => p.lane === "drums")!;
  assert.equal(kick.hits[0].drum, "kick");
  assert.ok(Math.abs(kick.hits[0].at - 1) < 1e-6, "2 s at 120 bpm 4/4 is the start of bar 2");
  const bass = placed.find((p) => p.lane === "bass")!;
  assert.ok(Math.abs(bass.hits[0].at - 10) < 1e-6);
});

test("changes since the person last listened are marked, and cleared after", () => {
  const before = fingerprint(SONG, STATE);
  const changed: Song = { ...SONG, rev: 5, sections: [{ ...SONG.sections[0], chords: "Em | C | G | B7" }, SONG.sections[1]] };
  const newState: StateData = { ...STATE, chains: { ...STATE.chains, bass: [{ block: "warm", by: "agent", draft: true, name: "Warm", slider: 0.5, version: 1, manifest: {} } as any] } };
  const timeline = songTimeline(changed, []);
  const count = markChanges(timeline, fingerprint(changed, newState), before);
  assert.ok(count >= 2);
  assert.ok(timeline.sections.filter((s) => s.changed).length === 2, "both verses changed, the bridge did not");
  assert.ok(!timeline.sections[1].changed);
  const again = songTimeline(changed, []);
  assert.equal(markChanges(again, fingerprint(changed, newState), fingerprint(changed, newState)), 0);
});

test("the feed: plain words, the panel's own reads hidden, retries counted", () => {
  const lines: LogLine[] = [
    { t: 1, by: "agent", call: "get_state" },
    { t: 2, by: "agent", call: "search_library", query: "punchy kick" },
    { t: 3, by: "agent", tool: "create_block", block: "punch", target: "kick", ok: false, stage: "check" },
    { t: 4, by: "agent", tool: "create_block", block: "punch", target: "kick", ok: true, stage: "ok" },
    { t: 5, by: "agent", call: "create_block" },
    { t: 6, by: "human", call: "get_state" },
    { t: 7, by: "human", call: "export_wav" },
    { t: 8, by: "human", call: "accept" },
    { t: 9, by: "agent", call: "set_drums", error: true },
  ];
  const feed = feedOf(lines, { punch: { name: "Punch", target: "kick" } });
  const texts = feed.map(feedText);
  assert.deepEqual(texts, [
    "Looked for ideas: “punchy kick”",
    "Made Punch for the kick (took 2 tries)",
    "You kept a sound",
    "Tried to change the drums in a section, but it did not work",
  ]);
  assert.ok(feed[3].failed);
  for (const text of texts) assert.doesNotMatch(text, /compressor|LUFS|manifest|wasm|target/i);

  // A failed step the agent then got right is folded in; the agent's reads of the song are not news;
  // a keep made in this panel is named.
  const later = feedOf([
    ...lines,
    { t: 10, by: "agent", call: "get_song_events" },
    { t: 11, by: "agent", call: "set_drums" },
    { t: 12, by: "human", call: "reject" },
  ], { punch: { name: "Punch", target: "kick" } }, [{ t: 8, call: "accept", name: "Punch" }, { t: 12, call: "reject", name: "Air" }]).map(feedText);
  assert.deepEqual(later.slice(2), ["You kept Punch", "Changed the drums in a section (took 2 tries)", "You discarded Air"]);
  assert.equal(triedTo("you moved a strength slider"), "you tried to move a strength slider, but it did not work");
});

test("finding sj: setting, then $SJ_BIN, then PATH", async () => {
  const dir = await mkdtemp(join(tmpdir(), "superjam-locate-"));
  try {
    const fake = join(dir, "sj");
    await writeFile(fake, "#!/bin/sh\n");
    await chmod(fake, 0o755);
    assert.equal(locateSj(fake, { PATH: "" }), fake);
    assert.equal(locateSj("", { SJ_BIN: fake, PATH: "" }), fake);
    assert.equal(locateSj("relative/sj", { SJ_BIN: fake, PATH: "" }), fake, "a relative setting is ignored");
    assert.equal(locateSj(join(dir, "missing"), { SJ_BIN: fake, PATH: dir }), "", "a wrong full path is reported, not replaced");
    assert.equal(locateSj(dir, { SJ_BIN: fake, PATH: "" }), "", "a folder is never the program");
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("audio paths must stay in the session folder", () => {
  assert.equal(exportedPath({ ok: true, text: "Wrote one pass of master (8.2 s) to /s/renders/a.wav", data: null, pictures: [] }, "/s"), "/s/renders/a.wav");
  assert.equal(exportedPath({ ok: true, text: "Wrote it", data: { path: "/s/renders/b.wav" }, pictures: [] }, "/s"), "/s/renders/b.wav");
  assert.throws(() => exportedPath({ ok: true, text: "Wrote it to /etc/x.wav", data: null, pictures: [] }, "/s"));
});

test("the preview wav is a small mono copy of a 24-bit stereo file", () => {
  const rate = 48_000, frames = 4800;
  const data = Buffer.alloc(frames * 2 * 3);
  for (let i = 0; i < frames; i++) {
    const v = Math.round(Math.sin(i / 10) * 0.5 * 8388607);
    for (let c = 0; c < 2; c++) data.writeIntLE(v, (i * 2 + c) * 3, 3);
  }
  const header = Buffer.alloc(44);
  header.write("RIFF", 0); header.writeUInt32LE(36 + data.length, 4); header.write("WAVE", 8);
  header.write("fmt ", 12); header.writeUInt32LE(16, 16); header.writeUInt16LE(1, 20); header.writeUInt16LE(2, 22);
  header.writeUInt32LE(rate, 24); header.writeUInt32LE(rate * 6, 28); header.writeUInt16LE(6, 32); header.writeUInt16LE(24, 34);
  header.write("data", 36); header.writeUInt32LE(data.length, 40);
  const pcm = readWav(Buffer.concat([header, data]));
  assert.equal(pcm.channels, 2);
  assert.equal(pcm.frames, frames);
  assert.ok(Math.abs(Math.max(...pcm.samples[0]) - 0.5) < 0.01);
  const small = readWav(previewWav(pcm, 24_000));
  assert.equal(small.channels, 1);
  assert.equal(small.rate, 24_000);
  assert.equal(small.frames, frames / 2);
});

test("settings: a project in the program field, and a folder that holds one project", async () => {
  const dir = await mkdtemp(join(tmpdir(), "superjam-settings-"));
  try {
    const project = join(dir, "Happy Remix.sj");
    await mkdir(project);
    await mkdir(join(dir, "work"));
    // What a person typed: the project as the program, its parent folder as the project.
    assert.deepEqual(tidySettings({ sj: project, session: dir + "/" }), { sj: "", session: project });
    assert.deepEqual(tidySettings({ sj: "", session: dir }), { sj: "", session: project }, "the one project in the folder");
    assert.deepEqual(tidySettings({ sj: " ", session: ` ${project} ` }), { sj: "", session: project }, "spaces trimmed");
    await mkdir(join(dir, "Other.sj"));
    assert.deepEqual(tidySettings({ sj: "", session: dir }), { sj: "", session: dir }, "two projects: left for the person to pick");
    const plain = join(dir, "work");
    assert.deepEqual(tidySettings({ sj: plain, session: project }), { sj: "", session: project }, "a plain folder is not the program");
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
