# Band crate results (human-feel drums, groove search, bass styles)

Crate: `crates/band`. Build with `cargo build -p band`; `cargo test -p band` runs 11 tests (2 unit, 9 integration), all passing.
All numbers below come from release builds on this machine, measured 2026-11-29 with the examples in `crates/band/examples/`:

| example | what it does |
|---|---|
| `index [--rebuild]` | builds or loads the groove index and prints the timings |
| `fit` | fits the feel model on the train split and writes `crates/band/data/feel-model.json` (compiled into the crate) and `cache/feel-model.json` |
| `check [--render N]` | runs flatten, jitter and humanize on the held-out test split, prints the comparison tables, and renders the listening trios |
| `measure` | runs the follow-me phrases, word search, the tab round trip, and the timings |

Data used: the Groove MIDI Dataset (CC BY 4.0), read-only from `~/Library/Application Support/lupe/patterns/core-grooves/groove/`.

## What was built

| module | contents |
|---|---|
| `pattern` | `Pattern {bpm, meter, beats, grid, hits: Vec<DrumHit{beat,key,vel}>}` in kit keys; `Inst` (kick, snare, hat, ride, tom, crash, pedal); `best_grid` (16ths or triplets); `fill_bars`; `flatten`. `to_kit_hits()` feeds `kit::Kit::render_loop`. |
| `midi` | `read_gmd(path) -> Pattern`: reads a whole GMD file, any meter (kit's `load_gmd` handles 4/4 excerpts only). |
| `dataset` | `read_info(dir) -> Vec<Entry>` (style, sub-style, bpm, beat or fill, meter, split) and the default paths. |
| `index` | `Index::load_or_build(groove_dir, cache_dir) -> (Index, LoadReport)`. Per file it keeps a `FileInfo` with style, tempo, meter, grid, kick/snare/hat step profiles, density, swing, mean loudness, ghost share, ride share, tom rate, half-time share, fill share and a suggested loop start. Per bar it keeps a `BarInfo` with kick/snare/hat/ride/tom/crash masks on a 16th grid, velocities, density, swing, loudness, fill flag, half-time flag and the per-limb lean in ms. Also `Index::load_pattern(i)` and `describe(p)`. |
| `feel` | `FeelModel::fit / builtin() / style(name) / humanize / jitter`; `humanize(flat, style, &Controls, seed)`; `Controls {tightness, dynamics, feel}`. |
| `stats` | `groove_stats(p, grid)` and `compare(orig, x)`: the statistics used for the check. |
| `follow` | `Phrase {bpm, beats_per_bar, onsets: Vec<(beat, strength)>, genre: Option<String>}`; `follow(ix, phrase, n) -> Vec<Candidate>`; `search_words(ix, "busy funk 100", n) -> (Vec<Candidate>, unknown_words)`; `distance(a, b)`; `score`; `style_priors`. |
| `tab` | `to_tab(p, keep_feel) -> String`, `from_tab(&str) -> Pattern`. |
| `edit` | `half_time`, `double_time`, `hats_to_ride`, `simpler`, `busier`, `swing`, `add_fill`, `softer`, and `apply(p, "half time", seed)` by name. |
| `bass` | styles stored as JSON (`crates/band/data/bass-styles.json`); `builtin_styles()`, `styles_from_json`, `parse_chord("F#m7/C#")`, `generate(style, chords, bpm, bpb, bars, &BassOptions, seed)`, `generate_with_kick(..., Some(&drums), seed)`, `suggest(styles, bpm, &FeelHint) -> top 3`. |

### Human feel model (how it works)

- **Fitted on:** the 897 train-split files.
- **Hits:** each hit is matched to its nearest grid cell. Ornament hits (flams and grace notes: more than 0.3 cell off the grid, or a same-limb neighbour within half a cell) are left out of the drift and cross-limb statistics.
- **Tables per style** (rock, funk, jazz, …, then sub-styles with enough hits, plus "all"), per instrument and per position in the bar:
  - mean timing offset, in ms;
  - mean velocity;
  - velocity spread.
- **Timing residual:** modelled as the sum of three parts, each split out of the residual variance:
  - a shared "band clock" that drifts slowly. It is an AR(1) process per beat; phi = 0.64 per beat for "all", 0.74 for jazz and 0.55 for funk.
  - a per-limb slow component;
  - white noise.

  This gives the measured relationships between neighbouring hits, and between limbs (kick and hat share the clock).
- **Loudness:** a shared, slowly varying "intensity" (AR(1), phi 0.92 per beat), plus per-hit noise, plus a crescendo inside fill bars (fill slope fitted per style).
- **Controls:**
  - Tightness scales the timing spread (0 loose to 1 tight).
  - Dynamics scales the loudness spread and accents.
  - Feel (−1 to 1) moves the kit behind (+) or ahead (−) of the beat, per instrument: at ±1 the snare moves 12 ms, the toms 8 ms, the kick 6 ms, and the hats 3 ms. A laid-back drummer drags the backbeat and keeps the hats steady.
- **Deterministic per seed.** It uses a splitmix RNG and a hash per hit, so it works on any pattern, including hand-written or AI-written tabs (tested in `humanize_works_on_hand_written_and_is_deterministic`).

## Pass mark 1: re-humanized vs flattened, held-out data

**Set:** the 71 beat grooves of at least 8 bars in the test split. The model never saw them, and the test split also has separate drummer sessions.

**Method:** for each groove, compute the statistic on the original, on `flatten`, on `jitter` (a naive baseline: Gaussian timing and loudness noise with the same overall spread, no structure) and on `humanize` (the default controls, the groove's own style). The table shows the mean absolute difference from the original; lower is better.

| statistic (mean abs error vs original) | flat | jitter (naive) | humanized | humanized vs flat |
|---|---|---|---|---|
| timing spread per instrument (ms) | 22.0 | 7.3 | **6.9** | 69% lower |
| drift: bar-to-bar wander (ms) | 11.9 | 4.9 | **3.3** | 72% lower |
| drift: lag-1 correlation of neighbouring residuals | 0.396 | 0.407 | **0.233** | 41% lower |
| cross-limb residual correlation | 0.561 | 0.594 | **0.259** | 54% lower |
| loudness spread per instrument (velocity) | 22.3 | 8.6 | **7.3** | 67% lower |
| loudness by position in bar (velocity) | 16.1 | 17.1 | **15.0** | 7% lower |
| lean per instrument (ms) | 12.4 | 12.4 | 12.3 | 1% lower (no real gain) |
| timing offset by position in bar (ms) | 16.4 | 16.8 | 16.8 | **3% worse** |

Mean raw statistics on the same set, for orientation:

| | original | humanized | naive jitter |
|---|---|---|---|
| hat lag-1 correlation | 0.66 | 0.60 | 0.01 |
| kick–hat cross correlation | 0.64 | 0.49 | −0.01 |
| hat timing sd (ms) | 17.7 | 15.6 | 14.9 |
| kick timing sd (ms) | 22.1 | 17.9 | 16.5 |
| snare timing sd (ms) | 26.0 | 18.7 | 17.6 |

What this shows:

- **Overall:** the pass mark is met for spread, drift, cross-limb relation and loudness spread. Humanized grooves are much closer to the originals than flat ones. They also beat naive random jitter clearly on the structure statistics (drift and cross-limb), which naive jitter cannot reproduce.
- **Where it fails:**
  - Timing offset by position, and per-instrument lean, are not improved. In this dataset they are mostly specific to each drummer and each take, so a style average does not predict a new take.
  - Snare and kick spreads come out about 25% too small. The model's spread is fitted on plain hits, while the originals include flams and drags.
- **Per style:**
  - Latin and pop improve on position offsets (23.8 → 14.3 and 17.6 → 12.8 ms).
  - Reggae and afrobeat (one held-out groove each) get worse on position offsets and loudness profile.
  - Full per-style table: run the `check` example.

### Listening test (not yet done)

`check --render 8` rendered 8 trios through the Naked Drums kit:

- **Output:** 24-bit stereo, 44.1 kHz, 4 bars each, 7–15 s, 55 MB in total.
- **Grooves:** funk 138, soul 102, hiphop 87, pop 138, rock 65, latin/samba 116, jazz/funk 116 and punk 128 bpm.
- **Audio:** `~/Library/Application Support/superjam/testdata/human-drums/listen/trioNN/{A,B,C}.wav`, plus a `README.txt` with instructions for the listener.
- **Answer key:** kept separately in `~/Library/Application Support/superjam/testdata/human-drums/answers/key.json`. It lists which letter is original, flat or humanized, and the source groove and bars. The order is shuffled per trio.

Nobody has listened yet (it is night, and audio was never played). The blind test is still open.

## Pass mark 2: follow-me candidates

**Test phrases:** 12 synthetic guitar phrases, each 4 bars of onsets with strengths and a few ms of human wobble. Swung phrases have their offbeat eighths moved late.

**Distance between two grooves,** from 0 to 1:

- 0.6 × pattern difference: 1 − cosine of the concatenated kick, snare and hat step profiles;
- 0.2 × style difference: 0 for the same sub-style, 0.5 for the same family, 1 otherwise;
- 0.2 × tempo difference: tempos 15% apart count as fully different.

**Ranking:**

- The score combines tempo (35%; the groove's own half or double time is accepted at 0.6 weight), rhythm (35%: cosine against kick+snare and against hats), swing (15%) and density (15%).
- Hard filters: the meter must match, and fill files and grooves under 4 bars are excluded.
- The score is multiplied by a style-popularity prior, (count / max)^0.15, so styles with only two files do not win on a plain strum.
- An optional `genre` hint boosts matching grooves ×1.3.
- The top 3 are then chosen by maximal-marginal-relevance (λ = 0.65). The pool is the 30 best grooves plus anything within 80% of the best score.

**What counts as sensible:**

- Style: each phrase has a hand-made list of plausible style families.
- Tempo: within 20% of the phrase tempo, or of its half or double.

| phrase (no genre hint) | #1 | #2 | #3 | min pair distance (plain top 3) | style ok | tempo ok |
|---|---|---|---|---|---|---|
| rock eighths 120 | rock 120 | rock 117 | rock/prog 125 | 0.32 (0.04) | 3/3 | 3/3 |
| punk eighths 180 | rock 92 | rock 180 | rock 90 | 0.26 (0.06) | 3/3 | 3/3 |
| funk 16ths 100 | rock 95 | funk 102 | rock/indie 104 | 0.36 (0.16) | 1/3 | 3/3 |
| jazz comping 150 swung | rock 145 | jazz/klezmer 152 | jazz/fast 290 | 0.51 (0.15) | 2/3 | 3/3 |
| blues shuffle 90 | rock 92 | rock 90 | jazz 93 | 0.31 (0.02) | 3/3 | 3/3 |
| reggae skank 75 | hiphop 70 | rock/halftime 140 | funk 80 | 0.67 (0.40) | 2/3 | 3/3 |
| bossa comping 130 | rock 128 | rock 130 | latin/merengue 130 | 0.43 (0.26) | 1/3 | 3/3 |
| hiphop sparse 88 | rock 88 | rock 92 | latin 84 | 0.24 (0.04) | 2/3 | 3/3 |
| ballad quarters 70 | rock/halftime 140 | hiphop 70 | rock 120 | 0.57 (0.00) | 3/3 | 3/3 |
| waltz 3/4 120 | latin/ando 125 | jazz 120 | rock 102 | 0.45 (0.45) | 3/3 | 3/3 |
| country train 160 | rock 86 | rock/halftime 140 | funk 81 | 0.52 (0.06) | 2/3 | 3/3 |
| half-time feel 140 | rock/halftime 140 | rock 135 | rock 128 | 0.47 (0.47) | 3/3 | 3/3 |

| | all 3 sensible (style and tempo) | tempo ok | mean min pair distance, diversified | plain top 3 |
|---|---|---|---|---|
| no genre hint | 6 / 12 | 36 / 36 | **0.43** | 0.17 |
| with genre hint (first word of the phrase name) | 8 / 12 | 34 / 36 | 0.37 | 0.17 |

Verdict:

- **Diversity:** met. The three candidates are 2.5× further apart than the plain top 3, and no top-3 pair is a near-duplicate (smallest single pair 0.24).
- **Tempo:** met. Every candidate's tempo is sensible without a hint.
- **Style:** fails without a hint. It is sensible for all three candidates in only 6 of 12 phrases (8 of 12 with a genre hint), against the brief's mark of at least 10 phrases.
- **Why style fails:**
  - Onsets alone cannot tell a bossa or funk strum from a rock one at the same tempo.
  - Rock is 30% of the library.
  - The dataset has 2 bossa files, 4 blues files and no real country train beat.
- **With a hint,** the failures left are:
  - reggae (the 20 reggae files are mostly at other tempos);
  - bossa (only 2 files, both from the same take);
  - country (no train beat in the library);
  - punk (the third candidate is punk at 140, outside the 20% tempo window).

  With a hint, the bossa pair has distance 0.01, so near-duplicates come back when a style is very thin.

The app should pass the user's or the agent's genre word whenever it has one.

**Word search** examples (`search_words`):

| query | top 3 |
|---|---|
| funk ghost | funk 92; funk/purdieshuffle 130; jazz/funk 116 |
| busy jazz ride | jazz/funk 116 (7.0 hits/beat); jazz/fusion 96; jazz/funk 116 |
| swing shuffle | rock/shuffle 112; jazz/swing 215; jazz/swing 185 |
| sparse hiphop 90 | hiphop 92, 92, 94 (3.3–3.5 hits/beat) |
| fill | rock fill 75; soul/motown fill 148; neworleans/funk fill 93 |
| waltz | rock 3/4 60; latin/ando 125; latin/chacarera 157 |
| half time rock 80 | rock 80; a funk/rock fill 92 (the fill penalty was raised after this run); rock/shuffle 85 |

Understood words: style names and sub-styles, busy/sparse, half time/double time, fill/beat, swung/straight, fast/slow, ride, ghost, toms, soft/loud, a bpm number, and 3/4, 6/8, waltz, 5/4. Unknown words are returned to the caller.

## Pass mark 3: drum tab round trip

**Format:**

- A header line: `tempo 120 meter 4/4 grid 4 bars 2`.
- One row per instrument: `HH|x-x-X-x-|...`, with `-` for empty, `g` for ghost, `x` for normal and `X` for accent.
- With feel kept, a line per row: `HH@ +3.2:92 -1.0:40 ...`. It holds the offset from the grid cell in ms (0.1 ms precision) and the exact velocity, in hit order.
- **Grid choice:** the grid escalates (4, 3, 8, 6, 12, 16, 24 cells per beat) until no two hits of one row collide. Grids used across the dataset: 4: 419 files, 8: 221, 24: 220, 12: 127, 16: 86, 3: 68, 6: 9.
- **Parsing:** `from_tab` also reads hand-written tabs with no feel lines.

Result: the round trip over **all 1150 files** (446,312 hits) with feel kept loses no hits. The worst timing error is 0.05 ms and the worst velocity error is 0, which passes the mark (within 1 ms and 1 step). The run takes 1.0 s in total.

**Without feel lines:**

- **Velocity:** the three-level letters give a mean error of 11.5 steps.
- **Timing:** the timing on the chosen grid gives a mean error of 8.2 ms.

**Size:** with feel the text is long, about 1,050 characters per bar on average. Agents should normally be given `to_tab(p, false)` plus a short summary, and send back plain tabs, which `humanize` then fills in.

## Pass mark 4: speed and size

| measure | value |
|---|---|
| index build from MIDI (1150 files, 22,583 bars) | 0.31 s |
| index cache | `~/Library/Application Support/superjam/cache/groove-index.json`, 8.83 MB |
| start-up from cache | 0.027–0.035 s |
| `follow()` top 3, per call | 0.1–0.35 ms; 0.5 ms for top 10 (target was < 50 ms) |
| `search_words()` | 0.2–0.3 ms |
| feel model fit (897 files) | 2.1 s; 357 KB JSON, compiled into the crate |
| rendering 8 trios (24 WAVs) | about 17 s |

The cache is rebuilt automatically if the index version changes or if `info.csv` changes (checked by size and modification time).

## One-step edits

These are in `edit.rs`. All of them keep each hit's human offset from its grid cell, and they are tested in `edits_keep_offsets`.

- **half time / double time:** move kick and snare within each bar (the backbeat goes to 3, or to every beat); hats are left alone.
- **hats to ride:** the same hits on 51.
- **simpler:** drops ghosts, sixteenth hats and kicks, and toms outside the last bar. A plain eighth-note beat goes to quarter-note hats.
- **busier:** the time-keeping layer goes to the next subdivision, plus snare ghosts and a kick pickup.
- **swing:** moves offbeat eighths or sixteenths late by an amount.
- **add fill:** a tom/snare fill in the last beats of a bar, with a crescendo and a crash on the next downbeat.
- **softer:** pulls each velocity toward a quiet floor by `amount` (0–0.9). Timing is untouched.

## Bass styles

Styles are data in `crates/band/data/bass-styles.json`. A style has:

- a name, a label, its genres, a tempo range, a swing amount and beats per bar;
- a list of rhythm events, each with: `at` (beat), `len`, `note` role, `vel` and `keep`.
  - Roles: root, fifth, third, seventh, octave, chord, approach.
  - `keep`: 0 always played, 1 dropped by *simpler*, 2 only played by *busier*.

Built in:

| style | what it plays |
|---|---|
| `root8` | steady eighths on the root |
| `root5` | root and fifth |
| `walking` | quarter-note chord tones, with chromatic or scale approach notes into the next chord |
| `bossa` | root and fifth, the fifth anticipating beat 3 |
| `funk16` | sixteenth-note funk |
| `onedrop` | reggae one drop |
| `halftime` | half-time |
| `waltz` | 3/4 |

Options:

- busier;
- simpler;
- follow the kick: `generate_with_kick` takes the rhythm from the drum pattern's kick, human offsets included;
- octave jumps;
- a range: chord tones stay in E1–E3 by default, and octave notes can go up to 7 above;
- human timing spread and lean.

`suggest(styles, bpm, FeelHint{swing, density, beats_per_bar, genre})` returns the top 3, each with a reason. Tested cases:

- jazz, swung, 140 → walking first;
- bossa 130 → bossa first;
- 3/4 → waltz first.

A user or agent can add a style by writing JSON; no code is needed.

## Known gaps

- **Missing styles:**
  - The dataset has 2 bossa files (both one take), 4 blues, 7 dance, 2 highlife and 1 Middle Eastern.
  - It has no brushes, no country train beat and no ballad-specific takes.
  - It has very little in odd meters: 5 files in 3/4, 5 in 6/8, 1 in 5/4 and 1 in 5/8.
  - For those styles, the feel model falls back to the style family or to "all".
- **Position offsets and lean are not predicted** for a new take (see pass mark 1). They are per-drummer habits. A fix would be per-drummer feel profiles (the dataset has 10 drummers) offered as named "drummers" the user can pick.
- **Kick and snare spreads are about 25% too small.** Flams and drags are not generated as ornaments; `humanize` never adds grace notes.
- **Follow-me needs a genre word to pick the right style family.** Without one it leans to rock, because rock dominates both the library and the strum shapes.
- **No listening test has been run.**
- **Real phrases not tested.** Follow-me was tested only on synthetic phrases, not on onsets from the real analysis crate.
- **Bass has no human-feel model learned from data.** Its timing and velocity spread are set by hand (7 ms spread, 4 ms lean), because there is no bass performance dataset here.
- **Velocity ceiling:** the kit's velocity layers stop at 127, so accents on already-loud takes cannot get louder.

## Next steps

1. Run the blind listening test on the 8 trios and record the results next to the answer key.
2. Add per-drummer feel profiles and ornament generation (flams, drags, ghost pickups), then re-check the position-offset and spread errors.
3. Feed follow-me with real onsets from the analysis crate, add the chord-change rate and accents on chord changes to the score, and learn its weights from pairs that users accept or skip.
4. Fill the style gaps with hand-written tabs plus `humanize` (bossa, brushes, train beat), since the tab path round-trips cleanly.
5. Make bass follow the drummer's measured feel (share the band clock with the kick) instead of independent noise.
