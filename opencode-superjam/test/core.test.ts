import test from "node:test";
import assert from "node:assert/strict";
import { mkdir, mkdtemp, realpath, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { pathsInText, projectPaths, ProjectLog, worksOnOpenProject } from "../src/activity";
import { chordsOf, clock, partTitle, placeParts, songView, takeClips, trackColour, type RawSong, type Status } from "../src/song";
import { Follow, resolvePath } from "../src/backend/follow";

test("finds the project folders a tool call names", () => {
  const cases: [string, string[]][] = [
    ["/Users/me/songs/Late Bus.sj/song.json", ["/Users/me/songs/Late Bus.sj"]],
    ["cd ~/songs && SJ_SESSION=~/songs/Rise.sj sj run song.py", ["~/songs/Rise.sj"]],
    ['SJ_SESSION="/Users/me/My Songs/Blue Hour.sj" sj run song.py', ["/Users/me/My Songs/Blue Hour.sj"]],
    ["sj call --session /tmp/a/Night.sj get_state '{}'", ["/tmp/a/Night.sj"]],
    ["ls /Users/me/Blue\\ Hour\\ Ferry.sj/exports", ["/Users/me/Blue Hour Ferry.sj"]],
    ["Made the song in ./Late.sj. Play it from the window.", ["./Late.sj"]],
    ["SJ_SESSION=/tmp/work/scratch sj run x.py", ["/tmp/work/scratch"]],
    ["https://example.com/thing.sj/x and nothing else", []],
    ["cargo build -p sj && ./target/debug/sj tools", []],
  ];
  for (const [text, want] of cases) assert.deepEqual(pathsInText(text), want, text);
});

test("finds paths in nested tool input and joins relative ones to the working folder", () => {
  const input = { command: "sj run song.py", workdir: "/w", env: { SJ_SESSION: "Song.sj" } };
  assert.deepEqual(projectPaths({ filePath: "/a/Ferry.sj/song.json" }), ["/a/Ferry.sj"]);
  assert.deepEqual(projectPaths(input, "/w"), ["/w/Song.sj"]);
  assert.deepEqual(projectPaths({ token: "/secret/Hidden.sj" }), []);
  // A field that holds one path is read whole, spaces and all.
  assert.deepEqual(projectPaths({ filePath: "Projects/Late Bus.sj/song.json" }, "/w"), ["/w/Projects/Late Bus.sj"]);
  assert.deepEqual(projectPaths({ path: "My Songs/Late Bus.sj" }, "/w"), ["/w/My Songs/Late Bus.sj"]);
  assert.deepEqual(projectPaths({ filePath: "file:///Users/me/Late%20Bus.sj/song.json" }), ["/Users/me/Late Bus.sj"]);
  assert.deepEqual(projectPaths({ env: { SJ_SESSION: "/a/Late Bus" } }), ["/a/Late Bus"]);
  assert.deepEqual(projectPaths({ filePath: "/a/notes.txt" }), []);
});

test("knows which calls work on the project the window has open", () => {
  assert.ok(worksOnOpenProject("superjam_get_state", {}));
  assert.ok(worksOnOpenProject("bash", { command: "sj call get_state '{}'" }));
  assert.ok(worksOnOpenProject("bash", { command: "cd x && ~/bin/sj run song.py" }));
  assert.ok(!worksOnOpenProject("bash", { command: "SJ_SESSION=/a.sj sj run song.py" }));
  assert.ok(!worksOnOpenProject("bash", { command: "ls sj" }));
  assert.ok(!worksOnOpenProject("read", { filePath: "/x" }));
});

test("a session's projects include its subagents', newest last", () => {
  const log = new ProjectLog();
  log.parent("child", "main");
  log.parent("grandchild", "child");
  log.note("main", ["/a.sj"], 1);
  log.note("grandchild", ["/b.sj"], 3);
  log.note("other", ["/c.sj"], 4);
  log.note("main", ["/a.sj"], 2);
  assert.deepEqual(log.list("main"), [{ path: "/a.sj", t: 2 }, { path: "/b.sj", t: 3 }]);
  assert.deepEqual(log.list("child"), [{ path: "/b.sj", t: 3 }]);
});

test("names and colours match the window", () => {
  assert.equal(partTitle("a"), "Idea A");
  assert.equal(partTitle("drumsin"), "Drums in");
  assert.equal(partTitle("big_chorus"), "Big chorus");
  assert.equal(trackColour({ name: "x", color: "#AABBCC" }), "#aabbcc");
  assert.equal(trackColour({ name: "Bass", role: "bass", parts: { v: [{ kind: "notes", id: "bass-v" }] } }), "#a87cff");
  // The window's own hash: h = 7; h = h * 31 + byte; PALETTE[h % 8].
  const h = ((7 * 31 + 80) * 31 + 97) * 31 + 100; // "Pad"
  assert.equal(trackColour({ name: "Pad" }), ["#6eaaff", "#78d296", "#e696dc", "#f0c85a", "#8cdce6", "#fa8c78", "#b4a0fa", "#c8dc6e"][h % 8]);
  assert.equal(clock(125.9), "2:05");
});

test("reads a part's chords one per bar", () => {
  assert.deepEqual(chordsOf("Em | % | C . . D | G G", 6), ["Em", "Em", "C D", "G", "Em", "Em"]);
  assert.deepEqual(chordsOf("", 2), ["", ""]);
  assert.deepEqual(chordsOf("% | A", 2), ["", "A"]);
});

test("lays a song out in seconds, with its tracks' notes and recordings", () => {
  const song: RawSong = {
    title: "Late Bus",
    sections: [
      { id: "intro", bars: 2, tempo: 120, meter: [4, 4], chords: "Em | C" },
      { id: "verse", bars: 4, tempo: 120, meter: [4, 4], chords: "Em" },
    ],
    order: ["intro", "verse"],
    ending: "cut",
    tracks: [
      { id: "t1", name: "Keys", parts: { intro: [{ kind: "notes", id: "k", notes: [[0, 960, 60, 100], [960, 960, 67, 64]] }], verse: [{ kind: "notes", id: "k2", notes: [[0, 1920, 64, 127]] }] } },
      { id: "t2", name: "Beat", mute: true, parts: { verse: [{ kind: "notes", id: "d", notes: [[0, 120, "kick", 127], [960, 120, "snare", 100], [480, 60, "hat", 80]] }] } },
      { id: "t3", name: "Voice", parts: { verse: [{ kind: "audio", id: "take-1", at: 1920, len_s: 2 }] } },
    ],
  };
  const view = songView(song);
  assert.equal(view.title, "Late Bus");
  assert.deepEqual(view.parts.map((p) => [p.name, p.start_s, p.dur_s, p.start_bar]), [["Intro", 0, 4, 0], ["Verse", 4, 8, 2]]);
  assert.deepEqual(view.parts[0].chords, ["Em", "C"]);
  assert.deepEqual(view.parts[1].chords, ["Em", "Em", "Em", "Em"]);
  assert.equal(view.end_s, 12);
  const [keys, beat, voice] = view.rows;
  assert.deepEqual(keys.notes.slice(0, 4), [0, 0.5, 1, 100 / 127]);
  assert.equal(keys.notes[4], 0.5);
  assert.equal(keys.notes[8], 4);
  assert.equal(beat.kind, "hits");
  assert.equal(beat.quiet, true);
  assert.equal(beat.lanes, 3);
  // Hats above the snare above the kick, as the window stacks a kit.
  const lanes = Object.fromEntries([0, 1, 2].map((i) => [beat.notes[i * 4], beat.notes[i * 4 + 2]]));
  assert.ok(lanes[4.25] < lanes[4.5] && lanes[4.5] < lanes[4]);
  assert.deepEqual(voice.clips, [5, 7]);
  assert.equal(songView({ title: "untitled" }).title, "");
});

test("places the person's recorded takes from song.json, in every place their part plays", () => {
  const song: RawSong = {
    sections: [
      { id: "intro", bars: 2, tempo: 120, meter: [4, 4], takes: [{ lane: "guitar", at_bar: 1, len_bars: 1 }] },
      { id: "verse", bars: 4, tempo: 120, meter: [4, 4], takes: [{ lane: "voice", at_bar: 2 }] },
    ],
    order: ["intro", "verse", "intro"],
  };
  assert.deepEqual(Object.fromEntries(takeClips(song, placeParts(song))), { guitar: [2, 4, 14, 16], voice: [8, 12] });
  // With the band's notes read, a lane with only takes still gets its row.
  const view = songView(song, { lanes: { guitar: [{ t_s: 0, dur_s: 1, key: 52, vel: 90 }] } });
  assert.deepEqual(view.rows.map((r) => [r.id, r.clips]), [["band:guitar", [2, 4, 14, 16]], ["band:voice", [8, 12]]]);
});

test("the panel follows the newest project the session names, once it is one", async () => {
  const root = await realpath(await mkdtemp(join(tmpdir(), "superjam-follow-")));
  const bound: string[] = [];
  const follow = new Follow({ key: "k", serverID: "s", sessionID: "x", directory: root }, { project: "", t: 0 }, { sj: "", onBind: (b) => bound.push(b.project) });
  try {
    await follow.refresh();
    assert.equal(follow.status.project, "");
    assert.equal(follow.status.song, null);

    // Named before it exists: waits.
    follow.discover([{ path: "Late.sj", t: 10 }]);
    await follow.refresh();
    assert.equal(follow.status.project, "");

    await mkdir(join(root, "Late.sj"));
    await writeFile(join(root, "Late.sj", "song.json"), JSON.stringify({ title: "Late", sections: [{ id: "a", bars: 4 }], order: ["a"] }));
    await follow.refresh();
    assert.equal(follow.status.project, join(root, "Late.sj"));
    assert.equal(follow.status.name, "Late");
    assert.equal((follow.status as Status).song?.parts[0].name, "Idea A");
    assert.equal(follow.status.found, false);

    // An older mention does not take it back; a newer project does.
    await mkdir(join(root, "Other.sj"));
    await writeFile(join(root, "Other.sj", "state.json"), "{}");
    follow.discover([{ path: join(root, "Other.sj"), t: 5 }]);
    await follow.refresh();
    assert.equal(follow.status.name, "Late");
    follow.discover([{ path: join(root, "Other.sj"), t: 20 }]);
    await follow.refresh();
    assert.equal(follow.status.name, "Other");
    assert.equal(follow.status.song, null);
    assert.deepEqual(bound, [join(root, "Late.sj"), join(root, "Other.sj")]);

    await assert.rejects(follow.listen(), /no song/);
    assert.equal(resolvePath("~/x.sj", "/w").endsWith("/x.sj"), true);
    assert.equal(resolvePath("x.sj", "/w"), "/w/x.sj");
  } finally {
    await follow.close();
    await rm(root, { recursive: true, force: true });
  }
});
