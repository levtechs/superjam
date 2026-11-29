# Brief: instruments and whole songs (`crates/inst`, `crates/song`, song tools in `crates/sj`)

You are building one part of SuperJam, a jam-first music app where an agent does the sound-engineering and
arranging and the human plays and decides. Read `docs/plan.md` (sections 3, 4b, 7, 9, 10) and `docs/status.md`
first, then `docs/band-results.md`. The owner is asleep: nobody can answer questions, so decide and write
down what you decided. Work until it is done and tested; quality matters more than finishing early.

## Why
The owner wrote: "would be very cool if you can create some songs yourself/generate an agent to do it through
mcp". By morning an agent must be able to write a complete song (sections, chords, drums, bass, keys, guitar,
lead), hear nothing, and still get a render that sounds like a human band, using only tools. The owner's
taste: mainly rock, some jazz and bossa; a live-band sound, not sequenced or synthetic. Drums must "sound as
human and real as possible, not ai or sequenced".

## What exists (read the code, do not re-invent)
- `crates/kit`: SFZ loader (`sfz.rs`) and the drum player on the Naked Drums kit (`player.rs`: `Kit::naked_drums`,
  `render_loop(hits, bpm, beats, seed)` gives one stereo stem per microphone bus at 44.1 kHz with tails wrapped
  for looping; you will need a straight, non-looping render as well: add it in `player.rs` without changing
  what exists).
- `crates/band`: groove index over 1,150 real-drummer performances, follow-me and word search, the human-feel
  model (`feel.rs`: flatten / humanize with tightness, dynamics, feel), drum tab text in both directions,
  one-step edits (half time, fills, ...), bass styles (`bass.rs`: `generate_with_kick`, `parse_chord`, `suggest`).
- `crates/render`: `sources.rs` (`SOURCES` = kick, snare, hats, toms, overheads, room, bass, guitar, keys, lead;
  `Loops { rate, frames, bpm, beats, tracks (one stereo stem per source), about }`; private synths for a plucked
  guitar and an FM electric piano that you may copy out of), `mix.rs` (`Setup`, `render(&loops, &setup, tap,
  passes, limit)` runs every source through its block chain, the drum group and the master), `measure.rs`,
  `picture.rs` and `canvas.rs` (pictures for the agent), all at 48 kHz (`render::RATE`).
- `crates/pedal`: effect blocks. `crates/sj`: the session folder, `ctx.rs`, `tools.rs` (17 tools about blocks),
  `mcp.rs`, `main.rs` (`sj call TOOL '{json}'`, `sj mcp`). Try `./target/debug/sj tools` and `sj call get_guide`.

## What to build
1. `crates/inst`: pitched instruments. This API is fixed because another worker codes against it:
   ```rust
   pub struct Note { pub start_s: f64, pub dur_s: f64, pub key: u8, pub vel: u8 }
   pub trait Instrument: Send + Sync {
       fn name(&self) -> &str;
       fn range(&self) -> (u8, u8);
       fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem;
   }
   pub fn load(name: &str) -> anyhow::Result<Box<dyn Instrument>>;   // "bass", "keys", "guitar", "lead", ...
   pub fn list() -> Vec<(String, String)>;                            // name, one-line description
   ```
   - `bass`: a sampled electric bass. Download Growlybass (CC0) with
     `git clone --depth 1 https://github.com/sfzinstruments/karoryfer.growlybass` into
     `~/Library/Application Support/superjam/instruments/growlybass` (about 160 MB; this one download is
     approved, download nothing else). Play its SFZ through the `kit` loader: velocity layers, round robins,
     pitch from key centre, release, note-off, and no machine-gun repeats. Add what the loader lacks to
     `crates/kit/src/sfz.rs` without changing existing behaviour. If the download fails, fall back to a synth
     bass and say so. Publish the first working `bass` as early as you can: the other worker is waiting for it.
   - `keys` (electric piano), `organ`, `guitar` (clean plucked, strummed chords must sound like strums: staggered
     strings, up and down strokes), `lead` (a singing lead for melodies): synthesised in code. They will be
     shaped later by effect blocks, so give dry, honest sounds. Human timing and loudness spread on every
     instrument, deterministic for a seed.
2. `crates/song`: the song.
   - Model, saved as JSON in the session folder: a song has a title, key, style word, seed, a list of sections
     and an order (a list of section ids, repeats allowed). A section has bars, tempo, meter, chords by bar and
     beat, and parts: drums (a groove from the `band` index by id or by words, or a drum tab; plus edits, fills,
     feel controls and an intensity), bass (a `band` bass style with options, or written notes), and note parts
     for guitar, keys and lead (written notes, or a comping pattern over the chords: strummed eighths, held
     chords, arpeggio, ...). Time is in whole ticks (960 per quarter note), never floating beats. Sections may
     differ in tempo and meter.
   - Render: every part to a stem per source, straight through the song with tails ringing across section
     borders, crashes or fills where a drummer would put them when the part asks for it, then `render::mix`
     with the session's block chains. Deterministic for a seed. A 3-minute song should render in well under a
     minute.
   - Keep every saved version (`song-<rev>.json`) so a step can be undone.
3. Song tools, in a new file `crates/sj/src/song_tools.rs`, wired into `tools.rs` with the fewest added lines
   (the lead is not editing `tools.rs`, `ctx.rs`, `session.rs` or `lib.rs` tonight, only `main.rs`). Follow the
   style of the existing tools: plain-language descriptions, every answer says what changed and what to do
   next, errors say how to fix the call. At least: read the song (sections, order, chords, parts and each
   drum part as tab), set song facts and order, create or change a section, find grooves by words, set drums,
   set bass, set a note part, remove things, undo, and render the song or some sections. The render answer
   gives measurements per section and one picture the agent can read: the whole song's spectrogram with section
   borders and a lane per part showing where it plays. Also write the WAV into the session's `renders/` folder.
   Add a "Songs" topic to the guide (`crates/sj/guide/guide.md`) that teaches an agent how to write a song
   that sounds like a band: arrangement shapes, how drums, bass and chords lock together, when to use fills,
   how to vary sections, what to check in the render.
   Also make it possible to choose one section of the song as "the loop" that blocks are built and checked
   against (extend `LoopCfg` and `ctx.rs` for that, keeping what exists working).
4. Prove it: write one complete song yourself through `sj call` only (verse, chorus, bridge, about 2 to 3
   minutes, rock), render it, read the picture and the numbers, fix what they show. Then tests: same seed gives
   the same audio, section borders land on the right sample, no clipping, drums are off the grid by human
   amounts, bass follows the chord roots, a tempo change is honoured.

## Rules
- Your files: `crates/inst/**`, `crates/song/**`, `crates/sj/src/song_tools.rs`, the guide topic, additive edits
  to `crates/kit/src/{sfz,player}.rs`, minimal wiring in `crates/sj/src/{lib,tools,ctx,session}.rs` and
  `crates/sj/Cargo.toml`, new members in the root `Cargo.toml`. Do not edit `crates/render`, `crates/pedal`,
  `crates/band`, `crates/analyze`, `crates/capture`, `crates/bass` or `app`. If you need something from them,
  work around it and write the request in your results.
- Other workers build in the same `target/` folder at the same time: use `cargo build -p <crate>` and
  `cargo test -p <crate>`, expect to wait for the lock, never `cargo clean`.
- Never play sound, never open a window, never commit, never push. Set `SJ_SESSION` to a folder of your own
  for experiments so you do not touch the default session.
- Rust 1.95, edition 2024, no new heavy dependencies; pure Rust.
- Write `docs/song-results.md`: what works, measured numbers, what you decided, what is not done or not
  verified. Tell the lead when the `bass` instrument works, at the half-way point, and when you finish
  (`~/.claude/skills/opencode-subagents/oc.sh --tell "..."`), in one or two sentences each.
