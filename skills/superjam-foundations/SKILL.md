---
name: superjam-foundations
description: The base for driving SuperJam, a jam-first music app, as an agent. Covers connecting (the MCP server or the `sj` command), which project folder you are working on and how to keep experiments out of the person's projects, the draft-and-keep contract with the person, the 49 tools grouped by job with the guide topic to read for each, how to work from numbers and pictures since you cannot hear, and the traps earlier agents hit. Use it before any SuperJam work (writing or arranging a song, effect blocks, guitar tone, turning a recording into a song, mixing, exporting), and load it first from any more specific superjam-* skill.
---

# SuperJam foundations

SuperJam is for one person with a guitar. They play ideas; the app keeps them (takes and ideas), builds a band
around them (real drummers' recorded grooves, a sampled bass, comping and written parts on built-in
instruments) and turns them into a song they export. The person plays and decides by ear. You are the band's
arranger and sound engineer, and **you cannot hear**: every tool that makes sound answers with numbers and a
picture.

The manual is `sj guide` (topics below). It is kept up to date with the tools, so read the topic for your job
instead of guessing. This skill covers what the manual does not: how to get in, whose project you are touching,
the rules of working with the person, and where the traps are.

> **Before your first write, know whose project it is.** The MCP tools (`superjam_*`, `tools.superjam.*`) work on
> the project the person's SuperJam window has open. Unless your task is to change the person's song with them, do
> not write through them. Use `sj call` with `SJ_SESSION` set to a folder of your own (section 2). Check before
> your first change: `sj path`, or the first `get_state` / `get_song`. A song that already has sections you did
> not write means you are in someone's project. Stop. A test agent wrote 14 versions into the person's demo song
> this way.

## 1. Getting in

The same 49 tools come two ways:

- **MCP**: `sj mcp [--session DIR] [--as NAME]`. In opencode, the `opencode-superjam` plugin registers it with
  no `--session`, so it always works on the window's open project. The tools show up as `superjam_<tool>` (in
  opencode Code Mode as `tools.superjam.<tool>`), and pictures arrive as images.
- **Command line**: `sj call TOOL '{json}'` prints the answer. Pictures are saved as PNG files and their paths
  printed: open them with your file reader, because they are half the answer. `sj call --json TOOL '{..}'` prints
  one object (`ok`, `text`, `data`, `pictures`). Other commands: `sj tools` (every tool with its argument
  schema), `sj guide [TOPIC]`, `sj path` (the project folder in use), `sj check` (is everything installed).

`sj` on the PATH is `~/.local/bin/sj`, which runs the installed app's copy. Inside the repo
(`/Users/lev/code/superjam`), `cargo build -p sj` makes `target/debug/sj`.

## 2. Whose project you are touching

The project folder is chosen in this order: `--session DIR`, then `$SJ_SESSION`, then the project the SuperJam
window has open (`sj path` prints it). When the window switches projects, the next answer says so.

- **Working on the person's song with them**: use the open project (no `SJ_SESSION`). Their window plays your
  changes within a moment.
- **Anything else** (experiments, tests, demos, a song of your own, a production run nobody is listening to):
  point `SJ_SESSION` at a new folder of your own (it is created on the first call) and work through
  `sj call`, or copy a project folder and point at the copy. Set it on every command (`export SJ_SESSION=...`
  does not carry between separate shell calls in most agent harnesses). The first answer in a new folder says
  there is no song yet. Everything under `~/Library/Application Support/superjam/projects/` belongs to the person,
  the "Demo - ..." projects included.

A project is a folder `Name.sj`: `state.json` (blocks, mix, loop), `song.json` and `song-<rev>.json` (every
version), `accepted-song.json` (what the person last kept), `ideas.json`, `takes/` (their recordings),
`blocks/`, `renders/`, `exports/`, `log.jsonl`. Read these if you need to, but change things only through
tools. The window and other agents watch the folder, and a hand edit skips the checks and the undo history.

## 3. The rules of working with the person

- **Everything you change is a draft.** A new or revised block plays at once but stays unkept, and a song change
  leaves the person's last kept version in place. They keep or reject it by listening. Call `accept`,
  `accept_song` or `accept_instrument` only when the person asks you to, or your task says so (for example a solo
  production run with nobody to listen).
- **Going back**: `undo_song` steps the song back one version, `reject_song` returns to the kept version,
  `reject` takes back a block draft. Undo never deletes the WAVs in `takes/`.
- **Never make sound and never open the microphone.** No `afplay`, no opening audio files. Use `transport` only
  when the person asks you to press Play, because it plays on their speakers.
- **Several agents on one project**: pass `as` with a short name of your own in every call. Each name is then
  told what the person and the other names changed since its last call. Without `as`, every agent is "agent" and
  none of them sees the others.
- **Talk like a guitarist, not an engineer.** The person has never used a recording program. When you write to
  them, leave out Hz, dB, ms, LUFS, bus, sidechain, tool names and ids. Say what changed and what to listen for in
  two or three sentences, for example: "The chorus drums now open up on the ride cymbal. Listen for the lift at
  0:42."
- **Passing the checks means safe and pointed the right way, not good.** Say so. The person's ears decide.

## 4. First moves, every time

1. `get_state`: the loop, every chain and block, drafts, and what others changed since you last looked.
2. `get_song`: facts, order, every section's chords and parts. Add `section` and `grid: true` to get a sixteenth
   grid of one section, which shows whether a riff sits with the kick.
3. Before you call a tool for the first time, read its argument names: `sj tools | grep -A3 '^NAME'`. These names
   are easy to guess wrong: `find_grooves` takes `words`, and `set_mix` takes `level_db`.
4. Read the guide topic for your job, once and properly. Before writing parts, also call `get_song_options` for
   the instruments, comping patterns, bass styles and drum edits.

## 5. Jobs, guide topics and tools

| Job | `sj guide` topic | Tools |
|---|---|---|
| Write or arrange a song | Songs | `set_song`, `set_section` (`copy_from`), `find_grooves`, `set_drums`, `set_bass`, `set_part`, `remove_from_song`, `set_tempo`, `set_key`, `render_song`, `undo_song` |
| Turn the person's recording into a song | Recordings | `read_recording`, `keep_phrase`, `bass_from_take`, `set_take` |
| An effect (a "block": one small Faust program, one slider) | Workflow, then Contract, Manifest, Checks, Measurements, Faust essentials, Words to signal | `search_library`, `get_faust_doc`, `create_block`, `revise_block`, `render_and_measure`, `probe_block`, `set_slider`, `set_option`, `move_block`, `remove_block` |
| Guitar tone like a record | Guitar tone | `describe_tone`, `match_tone` |
| A new instrument sound | Making instruments | `list_instruments`, `create_instrument`, `revise_instrument`, `audition_instrument` |
| Mix and export | Songs ("Reading the render", "Levels") | `set_mix`, `render_song`, `export_song_wav`, `export_wav` |
| Check notes without audio | Songs | `get_song` with `grid`, `get_song_events` (use `--json` on the command line) |
| Hand a part to the person to play | Songs | `part_for_playing` |
| The practice loop, when there is no song | Workflow | `set_loop`, `set_song_loop` (makes one song section the loop that blocks are checked on) |

## 6. Working without ears

Work in rounds: change, render, read, fix. `render_song` takes about a second for every 20 s of song. It returns
the loudness of each section, each part's level, the balance against pink noise, warnings, the WAV path and a
picture. Open the picture (on the command line, read the PNG path it prints). It is a spectrogram with the section borders, one lane per part showing where it actually
plays, and a loudness bar per section. Look at the picture every round: the lanes catch parts that play where
they should not, or do not play where they should. The guide's "Reading the render" says what the numbers
should look like (for example, choruses louder than verses, a steady low end, some width).

For one block, `render_and_measure` compares it off and on at matched loudness, and `probe_block` runs it on
test signals. When an answer ends with "Next:", that is the tool's suggestion for the next step; follow it
unless you have a reason not to.

## 7. Traps (checked against the current build, 2026-11-30)

- **A relative `path` in `export_song_wav` or `export_wav` is relative to the project folder**, not to your
  working folder. Give an absolute path.
- **Blocks are checked on what is playing now**: the practice loop, or the song section `set_song_loop`
  picked. If the block's part is silent there, the check refuses or uses a stand-in. Point the loop at a section
  where that part plays first.
- **`level_db` on `set_drums`, `set_bass` and `set_part` sets this section's level** for that part; `set_mix`
  sets the part's level for the whole song. `vel` is how hard the part is played and changes the tone more than
  the level.
- **A new section starts empty.** `set_section` gives it chords and bars. Each section then needs its own
  `set_drums`, `set_bass` and `set_part` calls (or `copy_from` an existing section).
- **`intensity` and `vel` hardly change loudness.** To make a chorus louder than the verse, use `level_db` per
  section, then check each section's loudness in `render_song`. The guide's target is a chorus 2 to 4 LU above
  the verse.
- **Grooves come from `find_grooves`** (ids like `drummer3/session1/24`). Pick one within about 10 bpm of the
  section's tempo.
- **`export_song_wav` brings the song up to -16 LUFS**, so the exported file is louder than the render's
  numbers. A ringing ending adds a few seconds after the last bar.
- **Command-line JSON**: put the whole argument in single quotes. For Faust code or anything long, build the
  JSON in a file with a script and pass `"$(cat args.json)"`. Hand-escaping quotes inside Faust code is where
  calls break.
- **`find_grooves` names the words it did not understand.** Rephrase with a style, a tempo and a feel
  (`'rock 120 driving'`, `'half time ballad 70'`).
- **Most answers end with "Song draft pending ... The human decides"**. That is normal; it is not a request to
  `accept_song`.
- **Renders are big** (about 30 MB for a 2-minute WAV) and pile up in `renders/`. In a project of your own,
  delete old ones when you are done with them.

## 8. Reporting

To the person: plain words, as in section 3. To whoever gave you the task: also list every tool that was
confusing, missing, slow or wrong, each with the call that showed it. The owner fixes tools from those lists.

Skills built on this one (for example a sound-engineer, an arranger or a remix skill) assume everything here and
only add their own job.
