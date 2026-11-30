# Brief: make the built-in guitar and bass sound real

You work in `/Users/lev/code/superjam` (Rust workspace). Do not commit. Never play sound. About 4 GB of disk is
free: no extra target folders; downloads only if small (under 300 MB) and freely licensed (CC0, CC-BY, MIT,
public domain; note the licence in `docs/licences.md`). The Mac is busy: build only the crates you need.
Another worker is speeding up renders and may touch `crates/inst/src/{trumpet,sax}.rs` and `util.rs`: do not edit
those; you own `crates/inst/src/{guitar,acoustic,bass}.rs` and new files you add in `crates/inst/src/`.

## What the owner said
"The guitar doesn't sound like a guitar. The bass sound can be improved to sound more like a real bass. Drums
actually sound pretty good." He heard the demo "Demo - Tres Vozes (horns trade solos)" (nylon guitar, bass,
horns, drums) and the other demos (electric guitar, acoustic, bass).

## What exists
`crates/inst`: `trait Instrument { name, range, render(notes, rate, total_s, seed) -> kit::Stem }`, `load(name)`,
`list()`. `bass` plays the Growlybass samples (CC0, `~/Library/Application Support/superjam/instruments/
growlybass`) with a fundamental lift (`docs/sound-quality.md`); `guitar`, `acoustic` (and nylon) are synthesized.
Drums use the Naked Drums samples through `crates/kit` (an SFZ player you can reuse for sampled instruments).

## What to do
1. Listen-free judging is weak, so use measurements against real references: find freely licensed recordings or
   sample sets of real electric/nylon/steel guitar and electric/upright bass (single notes and chords), and
   compare spectra, attack, decay, pick noise and body resonance with what the instruments render.
2. Make them real: prefer good free sample sets played through `kit`'s SFZ player (round robins, velocity layers,
   release noise) where they exist; otherwise improve the physical models (Karplus-Strong with body impulse
   response, pick position, string damping, fret noise, strumming with per-string timing). Bass: real finger or
   pick attack, string growl, right decay, consistent low end.
3. Keep the API, the note ranges and determinism (same seed, same audio). Render time must stay reasonable
   (no slower than 2x now for a 3-minute song).
4. Tests in `crates/inst/tests/` (pitch, no clipping, determinism, speed), `cargo test -p inst -p song` pass,
   `cargo build -p app -p sj` builds.

## Hand in
`docs/real-guitar-bass.md` (before/after measures against the references, what changed, licences) and listening
files with a README in `~/Library/Application Support/superjam/testdata/real-guitar-bass/` (before and after of
each instrument, plus the Tres Vozes head section before and after). Report with
`~/.claude/skills/opencode-subagents/oc.sh --tell "..."` when done. Stop within about 2 hours.
