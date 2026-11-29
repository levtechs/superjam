# Bass from guitar: results

Work is in `crates/bass`, plus the member line in the root `Cargo.toml`. Nobody has listened to any of it.
Every judgement below comes from measurements. Listening files are in
`~/Library/Application Support/superjam/testdata/bass-from-guitar/listen/`, and their README explains them.

## Which way to use when

| situation | use | why |
|---|---|---|
| playing live, hearing it while playing | **way 1, live** (`bass-octave` block) | the only way with no lookahead. It is 98% on the right octave and the first sound has no delay, but the bass body comes in 20–30 ms after each pick on slow lines. |
| a recorded take, keep the player's feel | **way 2, shifted** | the timing is exactly the player's, 95–100% right octave, and the tone is closer to a bass than way 1's |
| a recorded take, it should sound like a real bass | **way 3, replayed** | by far the closest to a real bass (spectrum distance 1–2 dB), but it only works as well as the note reading. A misread note is a wrong note, and slides and feel are approximations. |

On a recording, the order is: way 3 if the reading is clean (simple lines at moderate speed), way 2
otherwise. Way 1 is for live playing only.

## API

- `bass::live::{DSP, MANIFEST, compile_block, run}`: the live block. The files are
  `crates/bass/recipes/bass-octave.dsp` and `bass-octave.json`.
  - Id `bass-octave`, target guitar.
  - The slider is `mix`, from 0 (dry) to 1, default 1.
  - The two option knobs are `tone` (darker to brighter) and `pluck` (how much pick thump), each 0..1 with
    default 0.5.
  - Intent: `bass_db` goes up.
- `bass::from_take(samples, rate, &Options) -> Take`:
  - `notes`: the notes as read, at guitar pitch, with start, length, velocity and the flags slid and dead.
  - `bass_notes`: the notes as played on the bass.
  - `shifted`: way 2 as a Stem, the same length as the input.
  - `replayed`: way 3 as a Stem, through `inst::load("bass")`, which is Growlybass with a synth fallback.
  - `Options` has: an optional `grid` to tighten starts in way 3 only, `shape` (the way-2 tone settings),
    `instrument`, `seed` and `skip_replay`.
- `bass-eval` binary (`./target/debug/bass-eval`) runs all the measurements:
  - Modes: `lines`, `owner`, `all`, `live`, `tone`, `readdbg`, `probe`.
  - `--listen` writes the listening files.
- Tests: `cargo test -p bass` has 4 end-to-end tests (reading, dead notes, way 2's octave, way 1's octave and
  its dry sound at slider 0). All pass. The live test needs `node` for the Faust build.

## How each way works

- **Way 1, live (Faust)**:
  - Pitch: a bank of 73 AMDF lags, half a semitone apart, covers 65–520 Hz. The guitar is lowpassed at 600 Hz
    first. The smallest lag under 0.35 × the mean difference gives the period, and it must hold steady for
    2 ms before it counts.
  - Sub-octave: a Schmitt trigger on the guitar cycle drives a flip-flop with a refractory gate (no second
    flip within 0.7 period). This halves the frequency without guessing. The flip-flop folds the
    fundamental (odd harmonics), and a normalised copy of the guitar adds the even ones.
  - Shaping: a pluck envelope, a lowpass that closes after each onset, a growl peak at 800 Hz, a cut at
    1.7 kHz and a gentle compressor.
  - Until the tracker is sure, the output is the guitar's own lowpassed thump, so the note start is never
    silent and never a wrong-octave burst.
- **Way 2, shifted (offline Rust)**:
  - Pitch: YIN tracking.
  - Shift: 2× resample down, then PSOLA time-compression by 2 with pitch-synchronous marks. This keeps the
    timing and drops the pitch an octave.
  - Shaping: a pitch-tracked boost of the new fundamental (+9 dB), a pluck envelope and a closing lowpass.
    A third-octave EQ table was fitted to the measured difference from Growlybass.
- **Way 3, replayed**:
  - Reading: onsets and YIN give notes. Slides are detected as pitch glides inside one pluck. A dead note is a
    short note whose level falls more than 15 dB within 55 ms.
  - Each note is folded into the bass's range, an octave below the guitar.
  - Playback is on Growlybass. Slides are resampled bends between the chained notes, and dead notes play
    35 ms long at 0.7 velocity.

## Numbers

### Test material

- There are 8 simulated bass-style lines (my own Karplus-Strong in `testline.rs`, because `analyze::sim` has
  no slides or mutes):
  - roots-quarters-90, walking-120, eighths-riff-140, sixteenths-110, slides-80, dead-notes-100,
    high-position-100, octaves-70.
  - Timing jitter is 8 ms.
- Owner takes: of all the takes in `lupe/projects`, a periodicity scan found only three single-note
  sections; the rest are chords:
  - `bassa.media/track-3-take-1.wav` 0–6.7 s
  - `jam-4.media/track-2-take-1.wav` 0.3–2.2 s
  - `jam-7.media/track-2-take-1.wav` 0–11.8 s
- The reference bass is Growlybass playing the true notes.

### Note reading (simulated lines)

- Precision 0.94–1.00, recall 0.97–1.00, F1 0.97–1.00 on every line.
- Start error 0.4–1.3 ms, except on slides-80 (15.5 ms). On slides the reader marks a slid note's start
  where the glide begins, about 70 ms before the truth, which marks where it lands. This is a definition
  difference, not a bug.
- Octave errors: 1 note in all lines, on sixteenths.
- Dead notes found 12/12, with 0 plain notes read as dead.
- Slides found 4/8, with 0 false slides. The missed slides are short ones that read as two plucks, and they
  still play the right notes.
- The owner takes have no truth, so their reading has no score.

### Pitch, per way (share of note time on the right octave)

The measuring tool itself scores only 81–100% on the reference bass, worst on high-position. So read
differences of a few percent as noise.

| line | live | old recipe | shifted | replayed | reference |
|---|---|---|---|---|---|
| roots-quarters-90 | 98 | 75 | 100 | 100 | 100 |
| walking-120 | 99 | 96 | 100 | 98 | 96 |
| eighths-riff-140 | 98 | 86 | 99 | 88 | 95 |
| sixteenths-110 | 96 | 78 | 95 | 84 | 89 |
| slides-80 | 96 | 81 | 99 | 98 | 97 |
| dead-notes-100 | 100 | 82 | 100 | 95 | 100 |
| high-position-100 | 100 | 96 | 100 | 84 | 81 |
| octaves-70 | 96 | 73 | 100 | 97 | 99 |

- Way 1 averages 97.7% right, 0.2% octave up and 2.0% unclear across the lines. Warble is 0.1–1.2 cents.
- The old recipe is 73–96% right.

Owner takes (the targets are the reader's notes, so way 3 scores 100% by construction):

| take | live | old recipe | shifted |
|---|---|---|---|
| bassa (6.7 s, 68 notes, about 10 notes/s, quiet) | 50 (37 unclear) | 30 | 76 |
| jam4-line | 99 | 45 | 95 |
| jam7-lead (high lead, partly noisy) | 82 (3 up, 13 unclear) | 93 | 93 |

### Live delay and cost (way 1)

- Lookahead: none, so the first sound arrives at 0 ms.
- Delay of the bass body, the onset of the wet signal at −20 dB from its 50% point:
  - about 0–3 ms on fast lines (eighths, sixteenths, dead notes) and on the owner takes (0–5 ms).
  - 14–30 ms on slow lines with long notes (walking 23, slides 30, octaves 23, high-position 14).
- Lock time (until the right octave holds): 10–35 ms.
- For comparison, the old recipe has 3–34 ms delay, and Lupe's bassify has 8.5–31.5 ms grain delay.
- App check (`sj call create_block` with the recipe): all checks passed, no warnings.
  - Cost 3.2–3.7% of a core.
  - `bass_db` goes from −14.66 to +2.76 across the slider.
  - Level is +5.8 dB at 100% before host matching.

### "Sounds like a bass" (distance from Growlybass on the same notes)

Spectrum distance is the rms difference over third-octave bands across the note, in dB; lower is closer.

| line | live | old recipe | shifted | replayed |
|---|---|---|---|---|
| roots-quarters-90 | 4.5 | 11.6 | 3.3 | 1.1 |
| walking-120 | 4.3 | 14.1 | 3.0 | 1.0 |
| eighths-riff-140 | 4.4 | 13.1 | 2.6 | 1.4 |
| sixteenths-110 | 4.4 | 13.4 | 2.8 | 1.1 |
| slides-80 | 4.6 | 13.1 | 2.6 | 1.2 |
| dead-notes-100 | 3.6 | 12.1 | 2.4 | 1.1 |
| high-position-100 | 5.1 | 13.7 | 4.4 | 2.1 |
| octaves-70 | 3.7 | 12.3 | 2.3 | 1.1 |

Envelope and fundamental share (medians over notes; reference values in brackets):

- The reference: attack 19 ms, level at 100 ms −13.2 dB, level at 300 ms −16.2 dB, fundamental share
  −9.5 dB, centroid 670 Hz early → 352 Hz late. Harmonics 2–8 relative to the fundamental:
  +5 0 −2 −13 −13 −12 −14 dB.
- Way 2, shifted: attack 13 ms, −10.5 / −16.4 dB, fundamental −10.3 dB, centroid 618 → 227 Hz.
  - The late part of each note is too dark.
  - Third-octave rms difference is 2.0 dB, down from 5.9 dB before calibration.
- Way 1, live: level at 100 ms −10.1 dB, at 300 ms −15.3 dB, centroid about 551 → 323 Hz. Harmonics
  +4 −3 −4 −9 −5 −15 −7. Third-octave rms difference is 3.7 dB.
  - About +6 dB too much at 40 Hz, and 7–9 dB too little at 4–5 kHz.
  - Its measured attack is 36–78 ms longer than the reference's. This is mostly the 20–30 ms before the body
    comes in, plus the pluck envelope; the metric overstates it, and I did not find out why.
- The old recipe: 12–14 dB from the reference. It is far too dark and has too little fundamental
  (−5.5 to −12.6 dB below the reference).

**The honest summary**:
- Way 3 is closest by a wide margin, 1–2 dB.
- Way 2 comes next at 2.3–4.4 dB, then way 1 at 3.6–5.1 dB. Both are much closer than the old recipe at
  12–14 dB.
- Way 1 and way 2 still sound like a processed guitar in the late part of each note and at the attack.
  Way 1 also has the body delay.

## Decisions

- Way 1 uses a period-counting flip-flop (a classic analog octave divider) plus a tracked lag bank, not a
  granular or PSOLA shifter. Any shifter needs a window of 1–2 bass periods, which is 25–50 ms, and that is
  the delay we want to avoid. The divider adds no delay once it is locked; the cost is the 10–35 ms it takes
  to lock. Until it locks, the guitar's own thump plays, so there are no wrong-octave bursts.
- Way 1's gate is set for correctness over speed:
  - A faster pluck decay (PUNCH 0.8, 0.05 s) matched the bass's decay better, but dropped the right octave to
    90%, so I kept 0.6 / 0.1 s.
  - The absolute gates were lowered so quiet takes (bassa peaks at 0.04) still track.
- I replaced the GPL library's `ba.parallelMin` with an own `minof` recursion, so the recipe uses only
  permissive code.
- Way 2's shaping was calibrated against Growlybass on the simulated lines: a third-octave EQ table fitted
  as −0.75× the measured difference, clamped to ±9 dB. I did not check it against other bass samples, so it
  may be overfitted to Growlybass and the simulated guitar.
- Way 3 plays the notes as read and as timed by default (no grid). It has a grid option. Slides are bends,
  not separate notes.
- Slid-note starts are counted where the glide begins.
- Owner-take scoring uses the reader's notes as targets, because there is no truth.

## Not done or not verified

- **Nobody has listened.** All quality claims are measurements against one sampled bass (Growlybass). Real
  guitars, pickups and a real bass may differ.
- The simulated guitar is Karplus-Strong. On the owner takes, way 1 is much weaker on the fast, quiet
  `bassa` take: 50% right, 37% unclear. It needs about 30 ms to lock, but bassa's notes are about 70 ms
  long, and the 60 ms pitch window of the measuring tool is too long for them. Very fast playing is a known
  limit of way 1.
- I have not tested way 1 in the running app with a real guitar. It passed the app's offline checks only.
- Chords are not handled by any way. All three ways assume single notes.
- Way 3's slide detection finds 4/8 slides.
- The listening files cover 7 sets. The drums line is only for walking-120.
- Requests for other crates (I worked around each one inside `crates/bass`):
  - `analyze::sim`: make `pluck` public, and add slides and mutes.
  - `analyze::dsp::Biquad`: add public low-shelf, bandpass and retune.
  - `analyze::notes::PitchParams::default()` has min_hz 70, which is too high for bass output. I used 33 Hz in
    my own measurement.
