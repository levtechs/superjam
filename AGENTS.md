# AGENTS.md

Notes for an agent changing this repository. For using SuperJam as a musician's agent, the guide is
`sj guide` (source: `crates/sj/guide/guide.md`), not this file.

## Commands

- `cargo build -p app -p sj` builds the window (`target/debug/superjam`) and the agent side (`target/debug/sj`).
  Use `cargo build` for verification, not `cargo check`.
- `cargo test --workspace --no-fail-fast` runs everything (about 3 minutes). `cargo test -p app --no-fail-fast`
  runs the window tests alone.
- `./target/debug/sj check` says whether the drum kit, grooves, bass samples, Node and the Faust compiler are
  found. `./target/debug/sj tools` lists the tools.
- `cd opencode-superjam && npm run check && npm test && npm run build` for the plugin.
- Rust 1.95. wasmtime resolves to 48 for that reason (newer ones need a newer Rust); `Cargo.lock` pins it.
- Incremental builds and most debug info are off in `Cargo.toml` on purpose: the build folder once filled the
  disk. If `target/` grows past a few GB, stale copies in `target/debug/deps` are the cause.

## One heavy process at a time: the Mac has 16 GB

Several `sj` renders at once (parallel `&` loops, two agents rendering the same song, an old and a new binary
A/B'd side by side) took 12-30 GB together and caused a kernel panic, a frozen Mac that needed a hard reset, and
macOS killing 70 services. So:
- Never run `sj call render_song`, `export_song_wav`, `measure_tracks`, `sj run` or a render example in parallel,
  in background `&` loops, or next to another agent's render. Compare two builds one after the other.
- `sj` itself now waits for another render on the machine to finish (`song::guard::heavy`, a file lock in the
  cache folder) and quits with a message past a third of the Mac's memory (`song::guard::watch`; `SJ_MAX_MEM_GB`).
  Don't work around either; if a render hits the limit, that is a bug to fix.
- Measuring memory: one process, `/usr/bin/time -l` ("peak memory footprint"), `SJ_TIMES=1 SJ_MEM=1`.
- No heavy builds or tests in parallel with renders either (`cargo test` of the whole workspace is heavy).
- To wait for someone else's run, anchor the pattern so it cannot match your own shell command (which contains
  the pattern text): `while pgrep -f '^(\./)?target/debug/examples/drive ' >/dev/null; do sleep 5; done`.
  An unanchored `pgrep -f "examples/drive|..."` matches itself and waits forever.

## Disk: the Mac has little free space

SuperJam work once added about 15 GB a day. Keep what you leave behind small:
- Test copies of songs go in `target/tmp/<your job>/` with `SJ_CACHE` pointing inside it. Delete the folder when
  your job is done, and never leave copies of the big Happy or jazz projects behind after a review round.
- Tests make their projects in the temporary folder. A project's render cache records its project
  (`project.txt`), and `song::cache::prune` removes the caches of projects that are gone, or of temporary projects
  unused for an hour. Don't point tests at the real cache with big songs.
- `tools/install.py` removes `target/release` after installing (pass `--keep-build` to keep it) and the
  superseded test and program binaries in `target/debug/deps`.
- Never `cargo clean` while someone else is building; ask the lead.

## Never play sound, never open the microphone, in tests or scripts

Tests open the window with `Options { audio: false, .. }`; the window then drives the engine itself and a
stand-in player (`Options.input_wav`, `St::sim_set`) takes the place of live input. `app/examples/soundcard.rs`
opens the real output but sends zeros. Opening an input device raises the macOS microphone prompt.

## Shape

- `app/src/engine.rs` is the sound-card callback (`Core::fill`). It must not allocate, lock or block. The
  window talks to it through a lock-free queue (`Msg`) and atomics (`Shared`); a replaced mixer is handed back
  to be dropped off the audio thread.
- `app/src/builder.rs` is one background thread that owns the project (`sj::ctx::Ctx`). It polls the project
  folder, rebuilds the mixer when something changed (by the person or by an agent), and runs the person's
  actions by calling the same tools an agent uses, as `human`. Slow work goes here, never in the window code.
- `app/src/ui.rs` holds the window state (`St`), the top bar, Blocks, Mixer and Agents panels. Every other
  panel has its own file under `app/src/ui/` (`jam.rs`, `song.rs`, `drums.rs`, `takes.rs`, `playit.rs`,
  `remote.rs`). Keep it that way: a new panel gets a new file.
- `crates/sj/src/tools.rs` (sounds, mix, loop, transport), `song_tools.rs`, `jam_tools.rs`, `tone_tools.rs`
  hold the tools. `mcp.rs` is the stdio server. The window and `sj` share a project only through its folder.
- A project is a folder `Name.sj`: `state.json` (blocks, mix, loop; written under a file lock with a revision
  number), `song.json` and `song-<rev>.json` (the song and its versions), `accepted-song.json` (what the person
  last kept), `ideas.json`, `takes/`, `blocks/<id>/v<N>/`, `log.jsonl`, `renders/`, `exports/`.
  `~/Library/Application Support/superjam/current` names the project the window has open; `sj` follows it.
- Data outside the repo lives in `~/Library/Application Support/superjam` (`SJ_DATA` overrides it,
  `SJ_PROJECTS` moves the projects and settings; tests set both to scratch folders).

## Rules that are easy to break

- **Who did it.** A change made as `human` is kept at once. A change by anyone else is a draft: a block has
  `accepted` unset until the person keeps it, and a song change leaves `accepted-song.json` behind. When window
  code saves the song directly, call `song::draft::after_change(.., "human")` or the person's own action shows
  up as an agent's draft.
- **Slider at zero is the dry sound, exactly.** `pedal::BlockRt` hard-bypasses at 0, and `render::check`
  refuses a block that is not neutral there. Do not weaken either.
- **A block must pass `render::check` before it is installed.** The agent cannot hear; the checks and the
  measurements are all it has. Loosening a check to make a block install hides a bad sound from the person.
- **Words on screen are for a guitarist with no studio vocabulary.** No Hz, dB, ms, "bus", "LUFS", tool names
  or ids in status lines, cards or the Agents panel. Say what happened in a sentence ("Kept your guitar take on
  "intro": 8 bars."). Many rounds of simulated first-time users were spent on this; `docs/reviews/fix-list.md`
  is the record.
- **Everything a person does should be undoable or say that it is not.** Use `St::call_undo` for changes to the
  song or a chain.
- **Tempo of free playing is the weakest reading** (`docs/test-b-results.md`). Prefer a known tempo (the loop
  that was playing) and keep offering the other readings.
- Fonts lack some glyphs (`→`, `⋯`, `＋`). Use ASCII or painted shapes.
- Licences: check `docs/licences.md` before adding a dependency, a sample set or a Faust library function.
  Several functions in `compressors.lib` and `reverbs.lib` are GPL; `Manifest::validate`
  (`crates/pedal/src/manifest.rs`) warns on them.

## Checking window changes without eyes on the screen

`cargo run -q -p app --example drive -- SCRIPT --projects DIR --out DIR` drives the real window from a text
script (`look`, `click LABEL`, `click-at X Y`, `tab NAME`, `key K`, `play STYLE BPM BARS`, `drop FILE`,
`agent TOOL {json}`, `wait N`, `shot NAME`) and prints the status line after each step. Look at the pictures
it writes; a passing script is not proof that the screen reads well. `docs/briefs/new-user-review.md` and the
later review briefs describe the runner and how a simulated first-time user was briefed.

## Toaster

SuperJam's only work on toaster so far is the launch video: `docs/video/README.md` says where it lives and how to
re-render it. For the machine itself, read `~/TOASTER.md` first.

## State of the repository

Built in one night as a test of `docs/plan.md`. `docs/morning-report.md` says what works, what was only
measured and never heard, and what is missing. `docs/status.md` is the hour-by-hour log.
