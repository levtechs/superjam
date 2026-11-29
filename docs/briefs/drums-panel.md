# Brief: the Drums panel of the SuperJam window

You are adding one panel to an existing Rust desktop app (egui 0.36, `app/` in this workspace). The owner
is asleep; nobody can answer questions, approve prompts or listen. Never play sound, never open a sound
card, never start the real app binary (use the headless tests). Do not commit.

## Why

The owner is a guitarist with no production experience. About the drum sequencer of his old app he said:
"the existing groove library is pretty limited, and its hard to do stuff to the groove once it is put in
... whole experience needs to be quicker ... it feels very much like an MVP", he wants to "start from real
grooves" and "tap it in", and "i want the drums to sound as human and real as possible, not ai or
sequenced". In SuperJam the drummer of an idea or song section is a real drummer's recorded groove (1,150
of them in `crates/band`) or a written drum tab, both played through a human-feel model and a multi-mic
sampled kit. Today the window can only pick one of four suggested grooves (chips on the idea card in the
Jam panel). Everything else can only be done by the agent through the `set_drums` tool. Your panel gives
the person the same power, fast and without jargon.

## Read first

- `app/src/ui.rs` (window, tabs, `St`, toolbar; panels are child modules), `app/src/ui/jam.rs` and
  `app/src/ui/song.rs` (the two existing child panels: copy their style), `app/src/builder.rs` (background
  thread, `View`, jobs and events), `app/src/widgets.rs` (colours, small widgets).
- `app/tests/jam.rs` and `app/tests/ui.rs` (headless tests with `egui_kittest`, screenshots to
  `target/shots/`), `app/examples/drive.rs`.
- `crates/band/src/{pattern,tab,edit,feel,follow,index}.rs`, `docs/band-results.md`.
- `crates/song/src/model.rs` (`DrumPart`), `crates/song/src/perform.rs` (how a section's drums become
  hits: groove or tab, edits, fills, feel), `crates/sj/src/song_tools.rs` (`set_drums`, `find_grooves`,
  `undo_song`: arguments and returned data), `docs/song-results.md`.

## What to build

`app/src/ui/drums.rs`, a child module of `ui` like `jam.rs`, shown as a tab "Drums" next to Jam, Song and
Loop. It works on the idea or song section that is looping (`View.section`). When nothing of the song is
looping it says in one or two plain sentences what to do (keep a phrase in Jam, or click a section in Song).

1. **The grid.** The section's drum pattern as it will be played, one row per drum in the person's words
   (Crash, Ride, Hi-hat, Toms, Snare, Kick; open hi-hat, ghost notes and accents visible as shapes or
   brightness inside those rows, not as extra rows), one column per grid step, bars and beats marked, the
   playhead moving across it while the loop plays. Click an empty cell: a hit appears. Click a hit: it
   cycles normal, loud, soft (ghost), gone (or a better scheme you find quicker to use; say which). The
   person must never have to read or type drum tab. Hits that came from the recorded drummer keep their
   exact timing and loudness; hits added by hand must not sound machine-made: give them timing and
   loudness from the feel model or from neighbouring hits of the same drum (find out what
   `song::perform` does with a tab that has feel lines for some hits and make sure hand-added hits get
   human feel; `band::tab::to_tab(&pattern, true)` writes feel lines).
2. **Start from a real groove.** A search field ("describe the beat: rock driving, half time, shuffle,
   bossa ...") that runs `find_grooves` and shows the results as chips with style and tempo; clicking one
   sets it. Show which groove is playing now in plain words ("a rock groove recorded at 118 bpm" rather
   than an id).
3. **One-click changes**, as buttons with plain names and a hint each: half time, double time, ride
   instead of hi-hat, simpler, busier, swing, softer, add a fill (where: at the end, every 4 bars, none),
   crash at the start. And two or three sliders in his words for intensity, tightness and feel (read
   `band::feel::Controls` to name them truthfully, for example "How hard", "Loose - Tight",
   "Laid back - Pushing").
4. **Tap it in.** A "Tap a beat" switch: while the loop plays, F is the kick, J the snare, H the hi-hat
   (show the keys on screen); each tap lands on the nearest grid step at the time it was tapped, shows at
   once in the grid, and is heard from the next time round. "Clear this drum" per row. K and Space keep
   their meaning (keep phrase, play/stop), so do not use them.
5. **Undo.** Every change is one step that the Undo button takes back (`undo_song`).

Every change goes through the tools as the human, the way the other panels do it (`St::call("set_drums",
json)`), so the agent sees the same state, the change is undoable, and the background thread re-renders
the loop. Show a change in the grid at once and send it after a short pause when several clicks follow
each other, so clicking feels instant. If the view needs more data (the section's pattern after edits),
build it in the background thread and put it on `View`; never do slow work in the draw call.

## Rules

- Files you own: `app/src/ui/drums.rs`, `app/tests/drums.rs`. In `app/src/ui.rs` and `app/src/builder.rs`
  make only small additive edits (module line, tab, dispatch, a field on `View`, a job). The lead is
  editing those two files and `ui/jam.rs`, `ui/song.rs` at the same time: re-read a file right before
  each edit, keep edits small, and if the workspace does not build because of a file you do not own, wait
  a minute and try again.
- Do not edit `crates/sj`, `crates/song`, `crates/inst`, `crates/render` (another worker owns them until
  05:30). Additive helpers in `crates/band` are fine. If you need a tool to return something it does not,
  first see whether you can compute it in the app from `song` and `band` directly; if not, ask the lead:
  `~/.claude/skills/opencode-subagents/oc.sh --tell "..."`.
- Build with `cargo build -p app`, test with `cargo test -p app --test drums` (and make sure
  `cargo test -p app` still passes at the end). Tests open the window with `Options { audio: false, .. }`.
- Plain words on screen. No jargon (no "velocity", "quantize", "MIDI", "humanize", "tab"). Fonts lack some
  glyphs: use ASCII or painted shapes.
- Look at your screenshots (read the PNG files) and fix what looks wrong: cut-off text, cramped rows,
  unreadable hits, a grid too small to click. It has to look good at 1280 x 800.

## Done means

- `app/tests/drums.rs` passes: a phrase is kept (as in `tests/jam.rs`), the Drums panel shows that idea's
  groove; a click adds a hit and it is in `song.json` and in the rendered loop's events; a one-click change
  changes the pattern; a searched groove can be set; tapping F and J while the loop plays adds kick and
  snare hits on the right steps; Undo takes the last change back. Screenshots `target/shots/20-drums-*.png`.
- A short `docs/drums-panel.md`: what it does, what you checked, what is not done, and anything about
  the feel of hand-added hits that a person should listen for.
- Stop by 05:00 at the latest. Report in a few sentences, and say plainly what does not work.
