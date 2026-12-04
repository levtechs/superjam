# Brief: copy a guitar tone from a reference recording

Repository `/Users/lev/code/superjam` (Rust workspace; read `docs/plan.md` sections 1, 2 and 10,
`crates/sj/guide/guide.md`, `docs/test-results.md` first). The owner is asleep: no questions, no sound
played, no commits, no downloads that are not free and openly licensed, nothing outside this repository
and `~/Library/Application Support/superjam/`. Other workers are editing `app/` and parts of `crates/sj`;
you own a new crate `crates/tone` and a new file `crates/sj/src/tone_tools.rs`, and may make small additive
edits to `crates/sj/src/{lib,tools,guide}.rs`, `crates/sj/guide/`, the root `Cargo.toml` and
`crates/sj/Cargo.toml` (re-read each file right before you edit it; someone else may have changed it).
Do not edit anything under `app/`, `crates/pedal`, `crates/render`, `crates/song`.

## What the owner asked for

"reference song idea is good, ie i should be able to clone eddie van halen's guitar tone with this
ideally." He plays electric guitar straight into the computer (dry, no amp), owns no plugins and will not
buy any; everything is made in the app as a *block*: a small Faust program compiled to wasm, with one
strength slider (0 is exactly his dry sound) and at most two options. The agent has no ears: it works from
measurements. So the job is a tool an agent calls:

    match_tone { reference: "/path/to/clip.wav", target: "guitar", name?: "Brown sound" }

which listens to a reference clip of a guitar tone by measurement, builds a block on the target that makes
the owner's dry guitar sound as close to it as this design can get, installs it as a draft like
`create_block` does (same checks, same manifest rules, same before/after picture), and says in plain words
what it matched, how close it got and what it could not match.

## How (a starting design; improve it if measurements say so)

1. Describe the reference: long-term spectrum in third-octave bands at matched loudness, how distorted it
   is (harmonic density, flatness between partials, crest factor), how long notes ring (compression and
   sustain), low-end tightness, width. The dry guitar and the reference play different notes, so compare
   long-term statistics, never waveforms.
2. A block template in Faust with a few meaningful parameters: input high-pass and pre-emphasis, one or two
   drive stages (symmetric and asymmetric clipping, bias), a tone stack, a speaker section built from
   filters (low cut, resonance bump, presence peak, steep high cut), then a correcting equaliser of about
   10 to 14 fixed bands. All of it brought in by one `mix`-style control so slider 0 is his dry sound
   (the check forces this; read "Contract" in the guide and `crates/sj/recipes/amp-crunch.*`).
3. Fit: a derivative-free search over the template's parameters, running the block offline on his dry
   guitar (`render::run_block`, `render::measure`), minimising a distance on the measurements above;
   finish with a closed-form fit of the correcting equaliser to the remaining spectrum difference (limit
   each band to about ±12 dB so it cannot fake a tone by brute force). Keep the whole call under about a
   minute on this laptop (Apple M2); say how long it took.
4. The slider runs from dry (0) to the matched tone (100%). Options: "gain" (less or more drive around the
   fitted value) and "brightness". Loudness matched across the slider like other blocks.
5. Also add `describe_tone { file }`: the same description in plain words and numbers, for an agent that
   wants to reason about a reference or about the owner's current sound.

## Test it honestly (this is Test A experiment 7 in the plan)

- Make references you know the truth of: dry riffs (the simulated guitarist in `analyze::sim`, the plucked
  riff in `render::sources::guitar_riff`, and the owner's own takes in
  `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/*.media/*.wav` if they are dry) played through HIDDEN amp chains that are
  NOT your template: at least four characters (clean and chimey, edge-of-breakup crunch, a hot-rodded
  Marshall-style "brown sound", scooped high-gain), built differently from the template (other clipping
  shapes, `tubes.lib` or `wdmodels.lib` stages, comb-filter speaker colouring, a different order). Use a
  different riff for the reference than for the dry guitar being matched.
- Report per character: distance before and after (third-octave spectrum in dB RMS, distortion measure,
  sustain), on a held-out riff neither the reference nor the fit saw. Compare with two baselines: the
  `amp-crunch` recipe at its default, and equaliser-only matching (what commercial "tone match" does).
- State a pass mark before you look (suggested: on the held-out riff the spectrum distance falls by at
  least 60% and ends under 2.5 dB RMS for at least three of four characters, and the distortion measure
  lands within 25% of the reference) and report plainly whether it passed.
- Try the hard cases and report them as limits, do not hide them: a reference that is a full band mix
  (drums and bass in it), a reference with reverb or delay, a very short clip, a reference in a different
  register than the dry guitar.
- Leave listening files: for each character the reference, the dry guitar, the match, and the two
  baselines, level-matched, in `~/Library/Application Support/superjam/testdata/tone-match/listen/` with a
  short `README.md` saying what to listen for. Nobody will have heard them; say so.

## Deliver

`crates/tone` with tests (`cargo test -p tone` passes and is fast), the two tools wired into `sj` and tried
through `./target/debug/sj call`, a "Guitar tone" topic in the guide telling an agent when and how to use
them (and that a real recording of a famous player is the owner's to supply: you ship none), and
`docs/tone-results.md`: what was built, the numbers, the pass mark, the limits, what to try next (for
example captured amp models and speaker impulse responses), every external piece and its licence.
Use `cargo build` (not `cargo check`). If the workspace does not build because of someone else's
half-finished edit, wait a minute and retry. Stop by 06:15 local time whatever state you are in, with the
results file saying what is finished. Tell your parent when half-way and when done:
`~/.claude/skills/opencode-subagents/oc.sh --tell "..."` (one or two sentences).
