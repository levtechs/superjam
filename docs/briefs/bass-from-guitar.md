# Brief: a bass made from the owner's guitar (`crates/bass`)

You are building one part of SuperJam, a jam-first music app where an agent does the sound-engineering and
the human plays and decides. Read `docs/plan.md` (section 2b above all, then 1, 5, 6) and `docs/status.md`.
The owner is asleep: nobody can answer questions, so decide and write down what you decided. Work until it
is done and measured; quality matters more than finishing early.

## Why
The owner wrote: "i don't own a bass, so we'll need to redesign a solution to the lupe "bassify" pedal, ie
make a bass sound that is derived from my guitar so that it sounds as close to real bass as possible."
They play electric guitar into the computer. Their old app has a crude octave-down pedal
(`/Users/lev/code/lupe/src`, read-only, search for bassify) that they are not happy with.

## What to build, three ways to get a bass from a guitar line
1. Live: a low-delay octave-down for playing a bass line in real time, as a Faust program in the form of the
   app's effect blocks. Read `crates/sj/guide/guide.md` and the recipe `crates/sj/recipes/octave-bass.dsp`
   (the first attempt) and build blocks with `./target/debug/sj call create_block ...` in a session of your
   own (`SJ_SESSION=<your folder>`). It must track single notes without warbling, glitches at note starts or
   octave jumps, keep the delay low enough to play (say how many ms), and sound like a bass string, not a
   guitar slowed down: think about what differs (longer scale, thicker strings, pickup and body, how the
   attack and the sustain behave) and shape for it.
2. Recorded, shifted: take a recorded single-note guitar line and produce the same performance an octave
   lower offline, where delay does not matter and quality can be higher (pitch-synchronous methods, proper
   formant and envelope handling), then the same bass shaping.
3. Recorded, replayed: read the notes out of the take (`crates/analyze`: `notes.rs`, `onset.rs`) with the
   player's timing, loudness, note lengths and, if you can, slides and dead notes, and play them on the
   sampled bass (`inst::load("bass")`, below). Optionally tightened to a grid by an amount.

`crates/inst` is being built right now by another worker. Its API is fixed:
```rust
pub struct Note { pub start_s: f64, pub dur_s: f64, pub key: u8, pub vel: u8 }
pub trait Instrument: Send + Sync {
    fn name(&self) -> &str;
    fn range(&self) -> (u8, u8);
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem;
}
pub fn load(name: &str) -> anyhow::Result<Box<dyn Instrument>>;
```
Start with ways 1 and 2 and the note reading; wire the sampled bass in when `crates/inst` builds (check with
`cargo build -p inst`). The sampled bass is Growlybass (CC0), which that worker downloads to
`~/Library/Application Support/superjam/instruments/growlybass`; you may read its samples as the reference
for what a real bass sounds like.

## Measure it (nobody can listen tonight)
- Test material: guitar lines with known notes. `crates/analyze/src/sim.rs` has a simulated guitar; make
  bass-style single-note lines at several tempos, with fast notes, slides, muted notes and low and high
  positions. Also the owner's own takes in `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/*.media/*.wav` (read-only; some are
  chords, find the single-note parts).
- Note reading: how many notes are found with the right pitch and start (precision, recall), octave errors.
- Live: delay in ms, share of time on the wrong octave or warbling, behaviour at note starts.
- "Sounds like a bass": compare each way's output with the sampled bass playing the same notes, with
  measurable things (spectrum shape over time, how the attack and decay behave, how much of the level is in
  the fundamental). Say honestly which way is closest and where each falls short.
- Render listening examples for the owner (the same line as dry guitar, way 1, way 2, way 3, and the real
  sampled bass playing it) to `~/Library/Application Support/superjam/testdata/bass-from-guitar/listen/` with a
  short README, loudness matched, and a line with drums if you have time (`crates/kit`).

## Deliver
- `crates/bass` with a small API: the live block (Faust program and manifest as files in
  `crates/bass/recipes/`, passing the app's checks), and `from_take(samples, rate, options)` giving the notes,
  the shifted stem and the replayed stem.
- `docs/bass-results.md`: what works, the numbers, which way to use when, what you decided, what is not done
  or not verified.

## Rules
- Your files: `crates/bass/**`, a new member in the root `Cargo.toml`, your results doc. Do not edit other
  crates; if you need a change in one, work around it and write the request in your results.
- Other workers build in the same `target/` folder: use `cargo build -p bass`, `cargo test -p bass`, expect to
  wait for the lock, never `cargo clean`.
- Never play sound, never open a window, never commit, never push, download nothing.
- Rust 1.95, edition 2024, pure Rust, permissive licences only for new dependencies.
- Tell the lead at the half-way point and when you finish
  (`~/.claude/skills/opencode-subagents/oc.sh --tell "..."`), in one or two sentences each.
