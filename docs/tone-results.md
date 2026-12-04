# Tone match: results (Test A, experiment 7)

Written 2026-11-29, overnight, by an agent with no ears. **Nobody has listened to any of this.** Every claim
below is a measurement.

## Verdict

**The pre-stated pass mark was not met.** On the held-out riff, the spectrum target (fall of at least 60%
and under 2.5 dB RMS) was met for **1 of 4** characters (brown) against the 3 required. The distortion
target (within 25%) was met for **2 of 4** (crunch, brown). Every match cut the spectrum distance by
59–86%, and three of the four missed the 2.5 dB line by 0.27–0.39 dB.

On the owner's own guitar (the same guitar on the reference and the dry side), the distortion measure lands
within 1–16% in all four characters, and the spectrum ends at 1.95–3.98 dB.

The main reason for the misses is measurable and is not the search: **what is played changes the
measurements**. The true hidden chain itself, judged the way the fit judges it (its output on the fit's dry
riff against the reference), is 1.4–3.2 dB off in spectrum and 32–55% off in distortion. Matching
long-term statistics across different riffs has a floor, and the pass mark sits near it.

## What was built

- **`crates/tone`**
  - `describe.rs`: the tone description.
    - Long-term third-octave spectrum (25 bands from 50 Hz; scored 60 Hz to 10.5 kHz), normalised to matched loudness.
    - Distortion measure: median spectral flatness between partials, 200 Hz to 5 kHz, on 4096-point frames.
    - Dynamics: the 95th percentile of active frame level minus the median.
    - Decay: the level 250 ms after an attack.
    - Also: centroid, low end (lows against low mids), presence, top end, frame crest and kurtosis.
    - Plain-word characterisation: clean, crunchy, heavily distorted, and so on.
  - `template.rs`: the block template, in Faust.
    - Input high-pass and mid pre-emphasis.
    - Two drive stages: the first is asymmetric with a bias, so it makes even harmonics; the second is symmetric.
    - Speaker section: a low cut, a steep high cut (Butterworth, order 4 or 8) and a treble shelf.
    - A 12-band correcting equaliser (70 Hz to 10 kHz, ±12 dB).
    - Linear sections are emitted as literal `fi.tf2` coefficients, so the Rust model of the filters is exactly what Faust runs.
    - The wet amp comes in through `mix`; at slider 0 the output is the dry signal exactly (measured maximum error 0).
  - `fit.rs`: the fit.
    - Each try runs the nonlinear core offline in the real compiled Faust (compiled once, with runtime sliders).
    - The speaker and equaliser are then fitted in the frequency domain, on cached frame spectra:
      - grid over low cut, high cut and order;
      - then a treble shelf;
      - then a closed-form least-squares (Gauss-Newton) equaliser clamped to ±12 dB.
    - Search over drive: a 5×3 grid, then Nelder-Mead from the best two.
    - Cost: spectrum dB RMS after the equaliser, plus a weighted distortion log-ratio (with a steep extra penalty beyond 20%), plus small dynamics and decay terms.
    - About 150 trial runs, **5–11 s per call** on the M2. Through `sj`, 7–10 s wall time, including the compile and checks.
  - `src/bin/tone_experiment.rs`: the experiment below.
  - 7 unit tests; `cargo test -p tone` runs them in 0.01 s.
- **`crates/sj/src/tone_tools.rs`**: two tools, `match_tone` and `describe_tone`. They are wired into `tools.rs` with additive lines, and `lib.rs` has `pub mod tone_tools;`.
  - **`match_tone {reference, from_s?, to_s?, target?, name?, dry?}`**
    - By default it fits on the target's current sound in the song.
    - It installs through `create_block`, so it gets the same checks, manifest rules, before/after picture and loudness compensation.
    - Slider: mix reaches 1 at 30%, and drive rises 12 dB from 0% to 100%.
    - Options: `gain` (±12 dB of drive) and `brightness` (±8 dB treble shelf).
    - The intent is chosen from the measurements, with a retry without intent if the check rejects it.
    - The answer has the description of reference, dry and match; what was built; how close it got; the time; and a "Not matched" list. It also warns if `dry` was given while blocks already sit ahead in the chain.
  - **`describe_tone {file | target, from_s?, to_s?}`**: the same description, in words and numbers.
- **Guide**: a new topic, `sj guide "Guitar tone"`. It covers when and how to use the two tools, how to choose a passage, the limits, and that the owner supplies the reference recording; none is shipped.
- **Tried through `./target/debug/sj call`** in a test session (`~/Library/Application Support/superjam/testdata/tone-match/session`):
  - `describe_tone` on a file, on a target, and on a missing file (it gives a clean error).
  - `match_tone` on the session guitar: 12.9 → 2.1 dB spectrum, but distortion still 86% off, because that session riff is single notes and mutes against a chord reference.
  - `match_tone` with `dry` (13.2 → 2.4 dB, distortion 0%).
  - Every block passed all of `create_block`'s checks.

## The experiment

How to reproduce it:

```
cargo build --release -p tone --bin tone_experiment
./target/release/tone_experiment
```

It writes `results.json` and the listening files to `~/Library/Application Support/superjam/testdata/tone-match/`.

**Riffs** (sim guitarist from `analyze::sim`):
- Reference: power-chord riff, E minor, 100 bpm.
- Fit (dry side): quarter-note strums, D major, 120 bpm.
- Held-out: eighth-note strums, G major, 92 bpm.

Each is about 12 s long.

**Hidden chains.** They are built differently from the template: other clipping shapes, `tubes.lib` stages, `tonestacks.lib` stacks, comb-filter speaker colouring, elliptic low-passes, and a different order.
- clean-chimey: AC30 stack, cubic soft clip, open-back comb speaker, resonant low-pass.
- crunch: 12AX7, Bassman stack, 6V6, closed-back comb speaker, elliptic low-pass.
- brown: mid boost, three cascaded 12AX7 stages, JCM800 stack, 4x12 speaker.
- scooped: tight high-pass, hard clip, arctangent stage, Mesa stack, a −12 dB mid scoop, big speaker.

**Scoring.** Everything is scored on the held-out riff, against the held-out riff through the hidden chain:
- spectrum: third-octave dB RMS after removing the level difference;
- distortion: relative error of the flatness measure;
- dynamics and decay: differences in dB.

**Pass mark.** It was fixed in code before the first results: spectrum falls at least 60% *and* ends under 2.5 dB for at least 3 of 4 characters; distortion within 25%.

### Results on the held-out riff (full run, 160 evaluations allowed)

In each column, the first figure is the spectrum distance in dB RMS and the second is the distortion error.

| character | dry | **match** | amp-crunch default | EQ-only (25 bands, ±24 dB) | pass (spectrum / distortion) |
|---|---|---|---|---|---|
| clean-chimey | 7.02 / 13% | **2.89 / 60%** | 12.36 / 312% | 2.52 / 4% | no / no |
| crunch | 13.67 / 80% | **2.86 / 22%** | 6.68 / 26% | 6.87 / 79% | no / yes |
| brown | 16.44 / 94% | **2.29 / 22%** | 9.44 / 76% | 6.49 / 95% | yes / yes |
| scooped | 14.20 / 86% | **2.77 / 34%** | 13.45 / 51% | 4.15 / 91% | no / no |

Dynamics difference (match minus truth): −0.8, +2.1, +0.2 and +2.2 dB. Decay difference: −1.8, +5.1, +1.1 and +3.0 dB. The dry guitar was −1.7 to +5.6 dB off in dynamics and −3.9 to +9.4 dB off in decay.

Readings:
- The match beats both baselines on every distorted character. Equaliser-only matching gets nowhere on distortion, which stays 79–95% off.
- On the clean character, equaliser-only matching is better: 2.52 dB and 4%, against 2.89 dB and 60%. The fit chose slight drive and overshot a reference that is barely distorted (0.019).

**Content floor.** This is the hidden chain itself, scored the fit's way: its output on the fit's dry riff against the reference.

| character | spectrum dB | distortion error |
|---|---|---|
| clean-chimey | 3.17 | 36% |
| crunch | 2.00 | 32% |
| brown | 1.36 | 42% |
| scooped | 1.40 | 55% |

The fit reaches a lower cost than the truth on all four, so on these inputs the objective's minimum is not the true chain. Better search cannot fix this; better *statistics* (less content-dependent) or matching what is played could.

### Owner's guitar

The hidden chains were run on his own dry takes from `lupe/projects/rocky-groove.media`, which look dry: no top above about 5 kHz and no compression.
- Reference: the first half of take 2 through the hidden chain.
- Fit: take 1.
- Scored: the second half of take 2.

| character | dry | **match** | amp-crunch | EQ-only |
|---|---|---|---|---|
| clean-chimey | 7.06 / 83% | **2.56 / 1%** | 7.49 / 65% | 1.24 / 17% |
| crunch | 5.20 / 75% | **3.98 / 6%** | 3.32 / 49% | 1.71 / 28% |
| brown | 8.96 / 96% | **2.91 / 2%** | 6.64 / 91% | 2.14 / 48% |
| scooped | 17.38 / 96% | **1.95 / 16%** | 16.80 / 92% | 3.02 / 3% |

Readings:
- Distortion matches well here because the playing is alike.
- Equaliser-only matching wins on spectrum for three of four characters. With the same guitar and the same playing, much of a tone's spectrum *is* a filter. It still misses distortion by 17–48% on three of them.
- The match's decay on brown is 6.3 dB off, so its notes ring differently from the target's.

Extra cases:
- Brown with the reference played by the sim guitarist, fitted on his take: 8.26 dB / 38%.
- The same fit scored on a take from another session (jam-5): 8.84 dB / 2%.

A reference played on a very different guitar, or in a very different style, moves the spectrum by several dB on its own.

### Hard cases (all on the brown sound; they are limits, not passes)

| case | match spectrum / distortion | what happens |
|---|---|---|
| Full band mix (drums and bass around the guitar) | 14.58 / 36% | It copies the band's spectrum; 4 equaliser bands sit at the limit, and the "Not matched" list says so. **Unusable: pick a guitar-alone passage.** |
| Reverb + delay on the reference | 2.42 / 31% | Spectrum fine; the distortion reads low (the smearing fills the gaps, then the fit under-drives: 15.6 dB of drive against 49 dB on the clean reference). |
| 2 s clip | 2.95 / 9% | Works. |
| 1 s clip | 2.71 / 17% | Works. Very short clips carry less content mismatch, but the statistics are noisier; one run is no proof. |
| Lead-line reference (single notes), chord riff on the dry side | 6.38 / 96% | **Fails.** A single note through high gain reads almost clean (flatness 0.001 against 0.22 for chords), so the fit builds a clean amp. |
| Single-note plucked dry riff, chord reference | 3.66 / 14% | Works moderately. |

## Tuning disclosure

The cost weights, the speaker grid and the treble shelf were tuned while looking at these same test results; there was no separate tuning set. Treat the numbers as optimistic.

A stronger equaliser regularisation was tried in a quick 60-evaluation run (`TONE_EQ_RIDGE`, default 0). With ridge 0.5:
- clean improved to 1.26 dB;
- brown worsened to 2.81 dB and scooped to 3.50 dB.

It was left at 0.

## What to try next

1. **Content-robust statistics.** Compare per-note-type statistics (chords with chords, single notes with single notes, using `analyze`'s onset and polyphony reading), or ask the owner to play roughly what the reference plays. This attacks the measured floor directly.
2. **Captured amp models.** A small neural or Wiener-Hammerstein model of a real amp, trained from openly licensed dry/wet pairs, would give a richer nonlinear core than two clipping stages.
3. **Speaker impulse responses.** The matcher would choose among a set of openly licensed cabinet IRs (convolution) instead of filter-built speakers. Each candidate needs its licence checked.
4. **Source separation** for band-mix references, to get a guitar-alone estimate before matching.
5. **Dynamics.** Add a compressor stage to the template so dynamics and decay can be matched, not just tolerated.
6. Better clean-tone handling: when the reference reads clean, try equaliser-only matching as a candidate too and keep whichever measures closer.

## External pieces and licences

No downloads were made. Everything used was already in the repository:
- **Faust standard libraries** (`tools/faust/libs/`, GRAME and contributors, LGPL-2.1-or-later with per-function exceptions noted in each library; `filters.lib` functions carry their own, mostly MIT-style STK, licences).
- **`tubes.lib`** (Guitarix tube tables, part of the Faust library distribution; the file itself declares no separate licence, so it falls under the Faust libraries' LGPL with the Faust exception; used only in the *hidden test chains*, not in the shipped block).
- **`tonestacks.lib`** (Guitarix project, LGPL-2.1-or-later; used only in the hidden test chains).
- **`reverbs.lib`** `mono_freeverb` (Faust libraries, LGPL with the Faust exception; only in the reverb hard case).

The shipped block template uses only `stdfaust.lib` basics and literal `fi.tf2` biquads. The owner's takes were read from `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/` and not copied into the repository. Only derived listening files went to `~/Library/Application Support/superjam/testdata/tone-match/listen/`.

## Files

- Code: `crates/tone/`, `crates/sj/src/tone_tools.rs`.
- Small additive edits: root `Cargo.toml` (workspace member), `crates/sj/Cargo.toml` (dependency), `crates/sj/src/lib.rs`, `crates/sj/src/tools.rs`, `crates/sj/guide/guide.md` (new "Guitar tone" topic).
- Data: `~/Library/Application Support/superjam/testdata/tone-match/results.json`.
- Listening files, with a README: `.../tone-match/listen/`. Nobody has heard them.
