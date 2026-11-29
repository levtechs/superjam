# Brief: fix what the song-writing agents tripped over, and add recording tools

Three agents wrote whole songs through `sj call` tonight. Their notes list the tool problems they hit:
`~/Library/Application Support/superjam/songs/funk/out/notes.md`, `…/bossa/out/notes.md` (and `…/rise/out/notes.md`
when it appears; read it when it does). Read the "Tool problems" sections first. Fix them, most useful first.
You own, for this job: `crates/sj/src/{tools,song_tools,main,guide}.rs` and `crates/sj/guide/`, `crates/song`,
`crates/inst`, and `crates/render/src/check.rs`. Do not edit `app/`, `crates/jam`, `crates/render/src/mix.rs`,
`crates/pedal`, `opencode-superjam/`, `docs/video/`. No commits, no sound, no permission prompts.
Another worker reads tool output through `sj call --json` (the opencode plugin): keep names and data fields
stable, only add.

Already fixed by the lead (do not redo): a one-channel block on a part with stereo width is now run once per
side (the sound decides, `render::sources::same_both_sides`), and a width change at slider 0 fails the check.

## Fixes, in this order

1. A level per part that works. `level_db` on drums, bass and each part of a section, applied to what the part
   plays (written notes too), shown by `get_song`. Show `vel`, `busier`, `simpler`, `follow_kick`,
   `octave_jumps` back as well. `vel` on a part with written notes must either scale them or say clearly that it
   does not.
2. `render_song`'s per-part levels must be what is heard (after the part's chain and mixer level) and say so.
   A part with no notes in a section reads "silent (no notes)"; a drum lane the groove does not use reads
   "not used by this groove".
3. Smaller answers. A `set_*` call prints one line of what changed and the changed section only, not the whole
   song. `sj call … | head` must exit quietly (no panic on a closed pipe; that is in `main.rs`).
4. Seeing the arrangement as text. `get_song {section, grid: true}` (or a new small tool): per bar, a sixteenth
   grid with one row per lane (kick, snare, hats, bass, guitar, keys, lead, takes) so an agent can check that a
   riff sits with the kick without rendering. `get_song_events` text must say the events are in the data and
   need `--json` on the command line.
5. Messages that help. `create_block` on a target that is silent in the current loop says what to do
   (`set_song_loop` with a section where it plays). Check failures say the pass mark and a likely cause where
   one is known (a compressor whose level falls but crest does not: attack too slow or make-up gain lifting
   the hits; "barely changes" on a send effect: the wet level is too low at the ends). Written notes that are
   out of range or unreadable are named, and the answer echoes the first few as understood.
6. `set_option` accepts the option's id, its label or the Faust control name. `export_song_wav` and
   `export_wav` take an optional `path`. `accept`'s text: the human decides; call it yourself only when your
   instructions say to.
7. `find_grooves` understands more words (syncopated, driving, laid back, busy, sparse, shuffle, straight):
   map them to what the index already measures.
8. If time is left: two more built-in instruments in `crates/inst`, synthesized, no downloads: a nylon or
   steel acoustic guitar (plucked string with a body) and a soft voice-like lead (formants, a little breath).
   List them in `get_song_options`.

## New: tools for recordings (`crates/sj/src/jam_tools.rs`, wired like `song_tools.rs`)

The owner wants an agent to be able to take a rough recording and make it sit on the beat. The work is done
in `crates/jam` (read `crates/jam/src/lib.rs`; do not edit it) and `crates/bass`:

- `jam::keep(audio, rate, rough: (f64, f64), &jam::Options, session_dir) -> Result<jam::Take>`: cuts the
  phrase on bar lines, finds tempo, key and chords, tightens the timing, keeps the cleanest pass when the
  same thing was played several times, and writes `takes/<id>.wav` (a loop of whole bars) and
  `takes/<id>-played.wav`. `Options { genre, known_bpm, tighten, beats_per_bar, bar_line, best_pass }`.
  `Take::says()` is a plain sentence. Errors are already in plain words.
- `jam::band_for(&take, genre, n)`: drummers' grooves and bass styles that fit the way it was played.
- `bass::from_take(samples, rate, &bass::Options) -> bass::Take` with `shifted` and `replayed` stems: a bass
  line made from a guitar take (see `docs/bass-results.md`).

Tools to add (names can be better, keep them few):
- `read_recording {file, from_s?, to_s?}`: phrases found (start, end, loudness), tempo with the other
  candidates, key, chords by bar, whether it is a single line. No files written. A picture helps: the
  waveform with phrases and beat lines drawn (reuse `render::canvas`).
- `keep_phrase {file, from_s?, to_s?, known_bpm?, tighten?, best_pass?, genre?}`: runs `jam::keep`, answers with
  `take.says()`, the take's file to give to `set_take`, and the grooves and bass styles that fit.
  With `section` and `lane` it also places the take there (like `set_take`, looped).
- `bass_from_take {take | file, way?: "replayed" | "shifted"}`: writes a bass WAV into `takes/` and says which
  way was used and why; with `section` it places it on the bass lane.
Add a short "Recordings" topic to the guide. Test each through `./target/debug/sj call` on a simulated
guitarist (`analyze::sim`, see `crates/jam/tests/jam.rs` for how to make one) saved as a WAV.

## Done means

`cargo build -p sj`, `cargo test -p song -p inst -p sj -p render` pass; each fix tried through `sj call`;
`docs/song-results.md` gets a short "Fixes after the first songs" section saying what changed and what was
left. Tell your parent when half-way and when done (`oc.sh --tell`). Stop by 05:30 local time at the latest.
