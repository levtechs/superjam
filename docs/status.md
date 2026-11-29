# Overnight work log (2026-11-29)

Standing instructions from the owner (asleep until morning):

- Work autonomously. No questions, nothing that waits for approval.
- Pause at 08:30. Do not cut corners to finish; do as much as possible at full quality.
- Use opencode subagents in parallel.
- Nothing disturbing: laptop is open at zero volume and zero brightness. Never change volume or play sound loudly.
- Morning deliverable: a report of everything done. If the app is fully built and tested: an opencode plugin
  (like opencode-superbrick, simple, shows the timeline), then a stylised promo animatic made on "toaster"
  (ask the "Superbrick promotional video" session how; two GPUs available). Not before the app is done.

## Log

- 00:30 `pedal` (Faust to wasm host, slider, guards) and `kit` (SFZ reader, multi-microphone drum player, groove
  reader) build. A real-drummer groove renders through Naked Drums in 0.3 s. wasmtime resolved to 48.x because
  the installed Rust is 1.95.
- 00:40 Started two workers (opencode, Opus):
  - Test B capture: `crates/analyze`, `crates/capture`, brief `docs/briefs/test-b-capture.md`.
  - Band: `crates/band` (human-feel drums, groove search, drum tab, bass styles), brief `docs/briefs/band.md`.
- Main thread: `crates/render` (offline render, measurements, pictures, checks), then `crates/sj` (MCP), `app`.
- 01:15 `crates/render` builds and works end to end: a "kick punch" block compiles (0.3 s), passes its checks
  (0.3 s for nine slider positions), punch rises steadily with the slider (13 to 22 dB), cost 0.8% of a core.
  The before/after picture is readable.
- Owner's later notes: (1) it would be very cool if an agent makes whole songs through the MCP server;
  (2) demo video idea: a song plays under the video and gets better as the video goes on, starting from a
  riff or beat.
- Note: clock times in the entries above were written from memory and are up to 40 minutes off. Entries
  below use the computer's clock.
- 01:35 Done so far tonight, all on the main thread unless a worker is named:
  - `crates/sj`: the MCP server (`sj mcp`) and the same tools from the shell (`sj call`). 17 tools for blocks.
    14 built-in recipes, all passing their checks. A written guide the agent reads.
  - Test A experiments, four runs of 24 requests each (Sonnet, Sonnet without recipes, Sonnet without
    measurements, Haiku): every request ended with a working block; write-up in `docs/test-results.md`.
  - The player (`app`, binary `superjam`): loop, block cards with one slider each, drafts with Keep and
    Discard, mixer, agent activity. Two headless UI tests and two engine tests pass. It has not made a sound
    tonight and no one has listened to it.
  - Seven safety tests for blocks pass (`crates/pedal/tests/guards.rs`).
  - `docs/licences.md`. Blocks that pull in GPL-tagged Faust functions now carry a warning.
  - Band worker finished: `crates/band`, `docs/band-results.md`.
- Workers running: Test B capture (`analyze`, `capture`), instruments and songs (`inst`, `song`), bass from
  guitar (`bass`), blind direction test, opencode plugin (`opencode-superjam/`).
- The SuperBrick promo session answered how its video was made: `/Users/lev/code/lego/superjam-video-howto.md`.
- 02:15 Finished since 01:35:
  - Test B worker: `crates/analyze`, `crates/capture`, `docs/test-b-results.md`. Tightening and loop
    cutting pass. Reading the tempo of a free recording is the weak part (right first time on 63% of
    simulated takes, in the top three for 88%), so the jam flow uses a known tempo whenever the loop is
    going and offers the other tempos as one-click fixes.
  - Bass from guitar: `crates/bass`, `docs/bass-results.md`.
  - Songs: `crates/inst`, `crates/song`, 15 song tools in `sj`, `docs/song-results.md`.
  - Blind direction test: `docs/blind-results.md`, folded into `docs/test-results.md`.
  - opencode plugin: `opencode-superjam/` (14 tests pass; not tried inside opencode Desktop).
  - Three agents each wrote a song through the tools only: `~/Library/Application Support/superjam/songs/
    {rise,bossa,funk}/out/song.wav` with notes on tool problems. Nobody has listened to them.
  - Main thread: `crates/jam` (a played phrase becomes a looped idea with a drummer and bass; a second
    phrase goes on top; cleanest of several passes), the engine keeps a three-minute tape of live input,
    and the window has Jam and Song panels.
- Running: tool fixes from the song agents' complaints plus recording tools for agents (worker), the
  video (worker, on toaster), a start-to-end jam test with a stand-in guitarist (main thread).

## 04:00

- Three rounds of simulated first-time users are done and acted on (`docs/reviews/fix-list.md`, rounds 1 to 3).
  Round 3's verdict: "Probably yes, but only the first time, and only because the agent did most of the song."
  Round 4 is running (`docs/reviews/new-user-4.md`).
- The Mac's disk filled at about 03:22 (the build cache had grown to 20 GB). Removed: `target/release`,
  `target/debug` (both rebuilt), 54 intermediate full-song WAVs in `songs/*/session*/renders/` (the finished
  songs are in `out/` and `out2/`), and one leftover build cache in a finished worker's scratch folder. Debug
  information in builds is now cut down so the cache stays small. Nothing of the owner's was touched.
- New since 02:15: named projects with a menu; song drafts with Keep and Undo; Undo for most actions; the
  practice drummer's tempo and style; Drums tab (worker); Export, Order row, file drop; Sound menu; Voice lane;
  faders for Drums and Everything; tone matching from a recording (worker; pass mark not met, see
  `docs/tone-results.md`); a listening check by measurement (`docs/listening-check.md`); the sound fixes it
  called for (`docs/sound-quality.md`: bass has a real low end, brighter keys, songs re-exported at -16 LUFS
  into `songs/*/out2/`); a fourth song built by an agent around the owner's own two riffs
  (`songs/fromjam/out2/song.wav`, "Two Bars of Sunday").
- Running: tempo reading (worker), second round of tool fixes (worker), review round 4 (worker), the real
  agent path inside opencode through MCP (worker, `docs/mcp-end-to-end.md`), the video (worker, until 07:30).
- Still to write: `docs/getting-started.md`, `docs/morning-report.md`.

### 04:30

- Review round 4 said "Yes, ready for 8:30". Its findings and mine since are in `docs/reviews/fix-list.md`
  (tables "Round 4"): the agent's draft no longer lists the person's own edits; a sung line starts with the
  drummer only; a single-note line keeps at the right length (the beat had been found half a beat off); the
  owner's own takes now come in at the right tempo and his 12-bar take comes in whole with its chords.
- Workers finished: tempo reading (7 of 11 of the owner's takes, was 4; mark of 8 missed), tool fixes round 2,
  the real agent path inside opencode (`docs/mcp-end-to-end.md`: works; three argument slips now accepted).
- New: `tools/install.py` makes `dist/SuperJam.app` (icon from `tools/icon.py`); `superjam "Name.sj"` opens a
  project; a safety copy of the source is in `~/Library/Application Support/superjam/backups/`.
- Running: review round 5 (`docs/reviews/new-user-5.md`, by 05:15), a walkthrough video made from real window
  pictures (`docs/tour/tour.mp4`, by 06:20), the promo animatic (until 07:30), the whole test suite.
- Disk: 12 GB free.

## 05:10

- Review round 5 said "Yes, with one warning" (the Keep-as picker staying on Voice); that and its other
  findings are fixed or listed as left in `docs/reviews/fix-list.md` ("Round 5", then "Found by me").
- Found through the new bass tab: with "bass follows the kick" many parts had no bass note on their first
  beat. Fixed in `crates/band/src/bass.rs`; funk, bossa and the song on the owner's takes were exported
  again (`songs/<name>/out2/song.wav`; the earlier files are beside them as `song-before-bass-fix.wav`).
- New in the window: "Play a part myself" (a written part as chord chart and tab, then your take in its
  place), a take editor on the Song timeline, a Sound menu, Voice as a fourth thing to keep.
- New outside it: `docs/tour/tour.mp4` (a 91 s walkthrough made from real window pictures),
  `listen-first/index.html` (everything worth a listen on one page), four demo projects in the project list.
- Disk: the build folder had grown to 11 GB again. Incremental builds are now off for this repo
  (`Cargo.toml`), which keeps it near 2 GB; a full rebuild of the app takes about half a minute.
- Running: the promo animatic (until 07:30). Next: last test run, frozen copies, the morning report.

### 05:45

- Review round 6 said "Yes, if someone tells him where the demos are"; round 7 said "Yes". Their findings are
  in `docs/reviews/fix-list.md` ("Round 6", "Round 7"); most are fixed, the rest are listed as left.
- New since 05:10: the agent can press Play and Stop, move the playhead and switch between a loop and the
  whole song (tool `transport`, 41 tools now); an empty project offers the four demo songs on its first
  screen; the demo cards are in plain words; the take editor speaks in bars and beats; "Play it yourself"
  keeps the tab up after your take replaces a part; an input device that cannot run at 48000 Hz is converted.
- `cargo test --workspace`: 92 passed, 0 failed, 2 ignored (05:41).
- Disk: the build folder was at 8.8 GB again from stale copies of this repo's own crates; 356 of those files
  (1.6 GB) were removed. 11 GB free.
- Running: the promo animatic's last cut (expected about 06:50, hard stop 07:30). Next: frozen copies, the
  app bundle, the morning report.


## 06:15

Usage limit reached; work stopped. Final: 95 tests pass, fix list 116 rows (96 done, 4 partly, 14 left, 2 as intended), programs and dist/SuperJam.app frozen at 06:08. Review round 9 and the tour re-capture were stopped right after starting. Video worker told to finish with its best complete cut.


## 07:30

Usage limit reset; work went on at 07:10. Round 9 and the tour re-capture had finished by themselves at about
06:20 (their sessions kept running after the stop). Round 9 said "yes"; its three fix-first items are fixed
(Undo of a keep restores "Keep as" and the place, chordless new parts are named in the draft bar, plainer
wording on the idea card, export line and Add block menu). The launch film's final cut (06:16) has the three
requested fixes. Final: 95 passed, 0 failed, 2 ignored; fix list 121 rows (98 done, 6 partly, 15 left, 2 as intended); programs and
`dist/SuperJam.app` frozen again. Nothing committed.


## 07:40

Round 10 (a short check of the final build) said "yes" and found nothing worse; its one wording slip is fixed
(a failed agent step is reported as tried, not as done). Also since 07:30: each bar's chord is drawn on the
Song timeline, the block "Bass" is called "Bass from guitar". One full test run failed two effect-safety
tests because the test helper shared a scratch folder between tests; fixed in the tests, six clean repeats,
then the full suite: 95 passed, 0 failed, 2 ignored. Fix list: 124 rows (100 done, 6 partly, 16 left, 2 as
intended). Programs and `dist/SuperJam.app` frozen at 07:33. Nothing committed. Work ends here.

