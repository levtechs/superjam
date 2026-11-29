# Horns: trumpet and saxophone

For the jazzy bossa where trumpet, guitar and saxophone trade solos. Built 2026-11-29 to
`docs/briefs/horns.md`. **No one has heard these.** Everything below was measured.

## What there is

| name (`inst::load`) | aliases | range | what it is |
|---|---|---|---|
| `trumpet` | | E3-D6 (52-86) | bright jazz trumpet |
| `flugelhorn` | `horn` | E3-D6 | the trumpet, darker and softer: steeper harmonics, opens less with loudness, slower attack |
| `sax` | `tenor-sax`, `saxophone`, `tenor` | Ab2-E5 (44-76) | tenor saxophone |
| `alto-sax` | `alto` | Db3-Ab5 (49-80) | brighter, higher sax |

`inst::list()` (and so `get_song_options`) lists `trumpet` and `sax`; the descriptions name the other two.
Any note part (`set_part` on guitar, keys or lead) can use them; the guide's Songs topic says so. Notes outside
the range get the existing `notes_echo` warning and are clamped into range when played.

Code: `crates/inst/src/trumpet.rs` (the horn voice and the trumpet/flugelhorn settings), `crates/inst/src/sax.rs`
(tenor and alto settings on the same voice), two lines each in `crates/inst/src/lib.rs`. Tests:
`crates/inst/tests/horns.rs`.

## How it is made

One monophonic voice, four settings (`Spec`):

- **Source.** A sum of up to 48 harmonics (sine recurrence), none above 0.45 of the rate or 16 kHz, faded in
  near that top so a glide cannot switch one on with a click. Alias-free by construction.
- **Lip / reed non-linearity**, modelled by its effect rather than simulated: harmonic `h` falls off by
  `exp(-k h)` with `k` going from `k_soft` to `k_loud` as the note is blown harder, plus an upper roll-off that
  rises with loudness. The result is renormalised to the note's level, so loudness changes the colour and the
  level separately. Soft notes are dark and round, loud ones brassy.
- **Bloom.** Every attack starts darker and opens over 35-50 ms (upper harmonics build later, as on a real
  horn); the release darkens as it fades.
- **Body.** Trumpet: a broad lift around 1.25 kHz and 2.9 kHz, a bell that weakens the fundamental of low notes.
  Tenor: a strong lift around 480 Hz (the low-mid body) and 1.7 kHz, gentler roll-off. Alto: the same shifted up.
- **Pitch gestures.** A scoop up into each note (trumpet up to 0.7 semitone, sax 1.0, settling in 22/35 ms;
  less when played hard, and a third of that on slurred notes), delayed vibrato (after 0.35/0.30 s, ramping in
  over about half a second, ~5.5/5.1 Hz, rate varied per phrase), a fall-off at the end of a short detached last
  note (trumpet up to 0.9 semitone, sax 0.4).
- **Breath.** A burst at each onset, a little air all along (riding on the waveform so it fuses with the tone),
  and for the sax air that lingers after a note (between notes). Soft notes are relatively breathier.
- **Growl.** Sax only: a 28-36 Hz rough flutter on notes above about velocity 85, deeper the harder.
- **Legato.** Notes that touch (gap under 30 ms in the written notes, decided before the timing spread so the
  spread cannot break a slur) are one breath: the phase runs on, the pitch slurs in 10-16 ms. A repeated key
  inside a slur gets a soft tongue dip instead of a restart. Chords play their top note.
- **Per-note variation** from `seed`: timing and velocity spread (`humanize`), scoop depths, fall depth,
  vibrato rate and phase, growl rate. Same seed, same output.

## Measured (tests in `crates/inst/tests/horns.rs`, all pass)

- Pitch within 10 cents at five keys across each range, for all four settings (power-weighted mean frequency
  around the fundamental over 0.7 s of a held note, vibrato included).
- Same seed gives identical output, a different seed a different one.
- Louder is brighter: spectral centroid at velocity 115 over velocity 35, three keys each:

  | | low | mid | high |
  |---|---|---|---|
  | trumpet | 727 -> 1465 Hz | 1092 -> 2055 | 1604 -> 2896 |
  | flugelhorn | 511 -> 698 | 759 -> 1020 | 1192 -> 1547 |
  | sax | 754 -> 962 | 934 -> 1319 | 1262 -> 1928 |
  | alto-sax | 905 -> 1229 | 1129 -> 1643 | 1551 -> 2373 |

  and loud is more than twice the level of soft. The low tenor note is the narrowest margin (1.28x against a
  1.25x threshold): its soft centroid is held up by the breath noise.
- No NaN, no peak at or above 1.0 at 22.05, 44.1, 48 and 96 kHz with keys 0-127, velocity 1 and 127, a 4 ms
  note, a chord, a note before 0 and one past the end.
- No clicks at joins: in a slurred line with steps, a repeat, a leap of a ninth and jumps to the range edges,
  the largest sample-to-sample step within 35 ms of each join is under 1.35x the largest inside the notes on
  either side; the same for a fresh attack.
- No aliasing: on the top note of each range, loud, power between harmonics is under -30 dB of the total.
- The existing `every_instrument_sounds_and_is_deterministic` covers them too (listed instruments).

Levels against `lead` on the same phrase (RMS, full scale): trumpet soft 0.054 / loud 0.136, tenor 0.053 /
0.135, lead 0.065 / 0.109. So the horns have a wider dynamic range than the lead and sit about 2 dB above it
when loud. Peaks are higher (crest factor ~12 dB, loud trumpet peak 0.53, tenor 0.60): the harmonics are in
sine phase, which makes the peaky waveform a brass tone has, but it gives the song limiter more to do.

## Honest limits

- Not heard. Whether a listener says "trumpet" and "tenor sax" untold is the open question. Additive synthesis
  with a loudness-dependent spectrum is the textbook brass model and the measurements are in the right places,
  but such synths can sound like a good organ or a 1990s keyboard horn: clean, steady, too perfect. The most
  likely faults, in order: the attack lacks the chaotic transient of a real lip/reed start (only noise and a
  scoop stand in for it); the sax may sound more like a "warm synth lead" than a reed because there is no reed
  beating or bore turbulence beyond filtered noise; the trumpet's bell lift may be too strong (nasal) at loud.
- The click test compares steps at a join with steps inside notes; a bright note has large steps of its own,
  so a small click could hide in that margin. The phase is continuous by construction, which is the real
  guarantee.
- No articulation controls (no staccato/tongue choice, no shakes, doits or growl on demand); they follow from
  note lengths and velocities only. Falls only happen on short notes that end a phrase.
- Monophonic: two horns playing together need two lanes (lead and keys, say).
- Cost: about 48 sine-recurrence steps per sample on low notes; a minute of horn renders in well under a second
  in an optimised build.

## Listening files

`~/Library/Application Support/superjam/testdata/horns/` (regenerate with
`cargo test -p inst --test horns -- --ignored --nocapture`); `README.md` there says what to listen for.
