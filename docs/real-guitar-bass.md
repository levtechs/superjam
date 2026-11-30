# Real guitar and bass

Brief: `docs/briefs/real-guitar-bass.md`. The owner heard the demos and said the guitar did not sound like a
guitar and the bass could sound more like a real bass. Nothing here was listened to: every judgement below
is a measurement against recordings of real instruments. The before and after listening files are in
`~/Library/Application Support/superjam/testdata/real-guitar-bass/` (see the README there).

## What changed

| Instrument | Before | After |
|---|---|---|
| `guitar` (electric) | Karplus-Strong synth through a 4.2 kHz pickup roll-off | **Samples**: FreePats Electric Guitar FSBS clean (a Fender, bridge pickup, clean amp, CC0): two loudness layers, four takes per note, a key centre every 2-4 semitones. Falls back to the synth (improved, below) when the samples are missing. |
| `nylon-guitar` | the acoustic synth with nylon settings | **Samples**: FreePats Spanish Classical Guitar (CC0), one take per key or two. To keep repeated notes from being identical, a note also borrows the neighbouring sample (at most 3 semitones away) played at its pitch, with a ±0.8 dB scatter. Falls back to the synth. |
| `acoustic-guitar` (steel) | synth | **Better synth**: no free steel-string sample set was found (the FreePats steel set is GPL), so the string model was fixed, see below. |
| `bass` | Growlybass samples with the fundamental lift | The same samples, now with the tone rolled back and the string sustaining (below). FreePats Finger Bass YR (CC0) was used as the reference but not played: it has 12 single-take samples, one octave, against Growlybass's four layers and four takes over the whole range. |

The strumming stays the same for all three guitars (`guitar::strum`: down and up strokes, a stagger per
string, faster when harder, accents shaded per stroke direction). The sampled guitars play every string as a
sample through it.

### New code

- `crates/inst/src/sampled.rs`:
  - `Bank`, a general SFZ sample player on top of `kit::Sfz`. It reads WAV and FLAC (via `claxon`, already
    in the workspace) mixed to mono, and keeps at most 7 s of each sample, with a fade, to save memory.
    It picks velocity layers and round robins, borrows the nearest region outside the mapped keys, and has
    a release.
  - Tuning: each sample's pitch is measured once, when it is first used. Anything more than 5 cents off is
    corrected, because several FreePats takes are 8 to 21 cents out (FSBS A2 +21, the soft A2 −16, nylon
    C#4 +18).
  - `sampled::Guitar` is the sampled electric and nylon guitar. A held string is damped in 0.14 s
    (electric) or 0.22 s (nylon) when the note ends, and a soft knee above 0.8 rounds off the hardest
    six-string strokes instead of clipping.
  - The electric gets a band EQ: cut below 100 Hz, −10 dB at 160 Hz, +4 dB at 700 Hz, +16 dB at
    4.8 kHz. The FSBS samples were recorded through an amp and cabinet simulation, so they have almost
    nothing above 5 kHz (4-8 kHz sits about 30 dB under 2-4 kHz). Played raw they made the rock mix in
    `song/tests/balance.rs` fail (+5.8 dB at 125 Hz, −4.6 dB at 4 kHz against pink). The old synth was
    much brighter and had filled 500 Hz-4 kHz. With the EQ that test passes, but only just at 4 kHz
    (about −4.2 against a 4.25 limit). The test was not changed.
- `lib.rs` `load()`: "guitar" and "nylon-guitar" use the samples when
  `instruments/freepats-electric-guitar-FSBS-clean` and `instruments/freepats-spanish-classical-guitar`
  are installed, and the synths otherwise. The names, ranges (40-88) and API are unchanged.
- `guitar.rs` `pluck_with`, the string model (used by the steel guitar and the fallbacks):
  - The fractional delay is now an all-pass. It used to be a linear interpolation, which acts as a
    low-pass on every trip round the loop: at 82 Hz a 2 kHz harmonic lost about 45 dB a second that way,
    so the string went dull at once (that was most of the "doesn't sound like a guitar").
  - The excitation is a triangle with its peak at the pick point, as a real string pulled aside by a pick
    is, plus a little scrape noise. The old one was white noise, which made the attack hiss and left the
    fundamental weak.
  - The loop loss is gentler, and the ring time is `7.5 s × (110/f)^0.6`.
- `acoustic.rs`: ring factors retuned to the new model (steel 1.0, nylon fallback 0.8).
- `bass.rs` `tone()`:
  - A two-stage low-pass at 2.5 kHz (plus 20 Hz per semitone above E1), then one at 1.8x that. This is
    the tone knob rolled back: the samples were recorded direct with every knob open. At 1.3 kHz it
    matched the finger bass reference better, but the bass then vanished from the 1-2 kHz range where
    it is heard in a band, so it was opened up again.
  - While a note is held its level rises 4 dB a second, at most 7 dB, so it sustains the way a real bass
    does. The release keeps the level it reached.
  - The whole bass is 2 dB down to leave room for that.
  - The fundamental lift is unchanged.
- `inst/examples/render_one.rs`: new patterns `notes`, `bassnotes` (each with a `:soft` version), single
  notes for measuring.
- `song/examples/section_wav.rs` renders one section of a song's band, bass and guitar to WAV (used for the
  Tres Vozes head).
- `crates/inst/tests/real_strings.rs` checks:
  - pitch: all three guitars on eight keys and the bass on six, within 20 cents;
  - no clipping on six-string chords at full force, four to a beat (peak < 0.98);
  - same seed, same audio, from two separately loaded instruments;
  - a 3-minute part renders in under 60 s in a debug build.

## Measurements

Single held notes (E2 A2 E3 A3 E4 A4 E5 for guitars, E1 A1 D2 G2 for the bass), `render_one ... notes`,
velocity 105. Measured over each note:
- decay is the slope of the level from 0.3 to 1.5 s;
- drop is the fall in level over the first second;
- c-ratio is the brightness (spectral centroid) over the first 40 ms divided by the brightness at
  0.3-1.0 s;
- fundamental is its level against the strongest harmonic, 0 meaning it leads.

The references:
- electric: the FSBS samples played raw;
- nylon: the Spanish classical samples raw;
- steel: GuitarSet solo recordings (CC BY 4.0, testing only);
- bass: FreePats Finger Bass YR.

| | decay dB/s | drop in 1 s, dB | c-ratio | early brightness | fundamental (low strings) |
|---|---|---|---|---|---|
| **Electric, reference** | −2 to −15 | 5 to 18 | about 1 to 1.5 | 200-550 Hz on the low strings | about −2.5 dB |
| before | −17 to −46 | 26 to 60 | 2.3 to 4.9 | 1.8-3.3 kHz | −14 to −17 dB |
| after, raw samples | −1.5 to −15 | 4 to 15 | 0.9 to 1.5 | 0.2-2.1 kHz | −2.5 to −5 dB |
| after, with the band EQ (as shipped) | −3 to −16 | 4 to 17 | 1.0 to 2.2 | 0.8-2.5 kHz | E2 −1, A2-A3 −11 to −14 (the 160 Hz cut) |
| **Nylon, reference** | −6 to −25 (top string −35) | | about 1 to 1.5 | | |
| before | −15 to −47 | 18 to 53 | 2.2 to 6.2 | 1.5-2.6 kHz | −8 to 0 dB |
| after | −8 to −36 | 13 to 34 | 0.6 to 1.4 (one 3.6) | 0.24-0.94 kHz | E2 −18 (the sample's own), rest 0 |
| **Steel, reference (GuitarSet)** | −6 to −25 | 5 to 18 | about 1 to 1.5 | | |
| before | −15 to −31 | 20 to 44 | 3.4 to 5.1 | 2.9-4.4 kHz | −10 to 0 dB |
| after | −7 to −24 | 9 to 25 | 0.9 to 1.4 | 0.4-1.7 kHz | 0 dB on every string |
| **Bass, reference (YR finger)** | −0.5 to −4.5 | 7 to 10 | | about 100 Hz | |
| before | −6 to −8 | 10 to 23 | 2.4 to 6.6 | 0.2-1.5 kHz; soft 80-1540 Hz | |
| after (tone at 2.5 kHz, as shipped) | −2 to −4 | 7 to 19 | 1.7 to 3.5 | 0.14-0.8 kHz; soft 80-620 Hz | |

Notes on the table:
- The electric and nylon "after" rows are the reference recordings themselves, played through the
  strummer. They match by construction, and the small differences come from the release, the strumming
  and the tuning correction.
- The bass attack is about half as bright as before, and the notes are more even (soft notes 80-620 Hz,
  where they were 80-1540). On held notes it decays like a finger bass. It is still brighter than the
  finger reference: that was traded for being heard in a band (see the tone note above). The 1 s drop on A1 and D2 (15 to 18 dB) is still above the reference: it
  is the attack transient of those Growlybass samples.
- The E1 note takes 70 ms to reach its peak, as before. That comes from the narrow fundamental lift.
  Widening it (Q 1.2) failed the existing no-click test, so it was left alone.

Timing:

| Render (debug build) | before | after |
|---|---|---|
| Tres Vozes head, 31 s, whole band | 3.1 s | 4.5 s (1.4x), then 1.5 s on the final tree |
| 3 minutes of chords: electric / nylon / steel | | 1.6 s / 0.5 s / 1.3 s |
| 3 minutes of bass | | 0.5 s |

The before binary was built from the code as it was when this work started. The 4.5 s was measured on
the same tree with only these changes, and the 1.5 s after the other worker's render speed-ups landed.
Either way it is within the brief's 2x. A sample is decoded once, on first use, and kept (at most 7 s
of each).

## Levels

- The electric's hardest chords peak at 0.97 and no longer clip (the old synth peaked at 1.13). Its
  strummed parts are about 2 dB louder on average than before, and single-note lines about 8 dB louder,
  because the strings now ring instead of dying in half a second. The rock balance test sets the level.
- In the Tres Vozes head the nylon guitar stem averages 2.5 dB under the old one (−39 against −36.5 dB
  RMS). It is also far less bright, so it may read as quieter in the mix. That is the first thing to
  listen for. The bass stem is 1.6 dB under.

## Not done or not checked

- Nobody listened. The files are there for the owner.
- No free steel-string sample set exists that we can use, so the acoustic guitar is still synthesized.
  It is a better string, but there is no body impulse response (the body is the same set of peak filters).
- `sj check` does not yet say whether the two guitar sample folders are installed. Without them the old
  synths (now improved) play under the same names, so nothing breaks, but the sound is different. Installing
  them: get `electric-guitar-FSBS-clean` and `spanish-classical-guitar` from github.com/freepats, put them
  in `~/Library/Application Support/superjam/instruments/` under the folder names above.
- There are no release noises (a finger sliding off the string): the SFZ files map none, so none play.
- The electric EQ is tuned to one rock test mix, not by ear. If the electric sounds harsh or thin in a
  quiet song, the 4.8 kHz peak and the 160 Hz cut in `sampled.rs` (`Guitar::electric`) are the controls.
