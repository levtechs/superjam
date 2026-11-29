# Blind direction test (experiment 2): results

Run on 2026-11-29 by an unattended worker. No sound was played. Code: `tools/exp/blind.py`, `tools/exp/gemini_audio.py`.
Working data: `~/Library/Application Support/superjam/blind-work/<run>/` (`votes.jsonl`, `catch.jsonl` and
`results.json` per run, plus per-block `export.json` with LUFS and measurements).

## Headline

| run | votes in intended direction | pairs, majority right / split / wrong | measurement check (judge 2) |
|---|---|---|---|
| reliability, first pass | **101/150 (67%)** | 15 / 7 / 3 | 19 right, 4 wrong, 2 too small (of 25) |
| reliability, retest (new random orders) | **100/150 (67%)** | 15 / 9 / 1 | n/a |
| reliability, both passes (12 votes per pair) | **201/300 (67%)** | 15 right (≥7/12), 8 tied (6/12), 2 wrong (p09, p23) | |
| no_feedback | **77/150 (51%)**, chance level (p = 0.40) | 7 / 12 / 6 | 17 right, 5 wrong, 3 too small |

Text2FX, the published training-free method, put 45-53% of listener ratings in the intended direction. A listening
model scores the reliability-run blocks at 67%, and that held exactly on a retest (p ≈ 1e-5 against a coin). The run
whose agents got no feedback scores at chance. The two numbers are not directly comparable: Text2FX was rated by
human listeners and this test uses a model, whose reliability is limited (see below). Treat the 67% as "clearly
above chance under a weak judge", not as a human-equivalent score.

## Method

- **Clips.** Each installed block's target is exported solo (the 4-bar loop, about 8.2 s, 48 kHz) at slider 0 and
  +1, and also -1 when bipolar. Only p01 kick-punch is bipolar, so a run has 25 pairs.
  - The host already matches loudness: the 0 and +1 exports came out within 0.3 LU of each other.
  - `blind.py` then normalises each block's group to -20 LUFS integrated (BS.1770, checked against ffmpeg ebur128 to
    0.01 LU) under a -1 dBFS peak ceiling. Every clip in a pair matches to within 0.01 LU.
  - Measured levels per block (reliability) are -20.0 to -23.8 LUFS. p04 (-27.06), p22 (-27.5) and p23 (-27.17) sit
    lower because of the peak ceiling. The full list is in each `export.json`.
- **Judge 1, listening model.** A Gemini flash model (`gemini-3.8-flash-high`, temperature 1) gets two unlabeled clips
  and the question "which is more `<adjective>`, or no audible difference". It is reached through the same local
  proxy and credentials as the image skill; the key is read at call time and is never printed or stored.
  - The request contains only the clips, a one-line description of the instrument and the question.
  - Each pair is asked 6 times with the order balanced (3 times each way) and shuffled. A pair counts as right when at
    least 4 of 6 votes are right.
- **Catch trials** (per run):
  - 48 identical pairs (the slider-0 clip twice, 2 per block), where the right answer is "no difference".
  - 48 obvious pairs: one slider-0 clip per instrument type against a 700 Hz low-pass ("darker"), heavy tanh clipping
    ("more distorted") or added reverb ("more reverberant"), asked in both orders.
- **Judge 2, measurements.** For each prompt, the measurement that should move, its sign and its threshold were picked
  in `MEASURE_PICK` before any results were seen. The mapping comes from `sj-exp` guide "Words to signal" (fat →
  crest down, lo-fi → air down, wah → centroid, and so on).
  - The values come from `render_and_measure`. Harmonics come from the "Harmonics added" line of `probe_block`,
    because `render_and_measure` does not report them.
  - p05 (juicy), p14 (wah), p23 (pump) and p24 (glassy) are low-confidence picks.
  - **This judge is not independent.** The agents saw the same measurements while building, so agreement here mostly
    confirms that they followed their own feedback.

## How good is the judge? (catch trials)

| catch | reliability | no_feedback |
|---|---|---|
| identical clips: said "no difference" | **4/48** | **3/48** |
| obvious: darker | 15/16 | 15/16 |
| obvious: more reverberant | 14/16 | 12/16 |
| obvious: more distorted | **8/16** | 9/16 |
| obvious, total | 37/48 (77%) | 36/48 (75%) |

- **The judge almost never says "same".** On identical clips it claimed a difference 44 times out of 48, and called it
  "clear" 23 times, with fluent invented reasons. Its "no audible difference" answer carries no information. Because
  of this I could not measure "no audible difference" for real blocks: only 1 of 150 votes on reliability said so.
- **It has a position bias toward the second clip.** On reliability it picked B 90 times and A 59 times. When the right
  answer was B it was right 77% of the time; when the right answer was A, 57%. The balanced order cancels this in the
  totals, but it is why so many pairs split 3/3: a pair where the judge just says "B" every time scores exactly 3/6.
  p07, p18 and p20 on reliability are pure position votes (A/B 6/0, 6/0, 0/6).
- **It hears broad tonal changes well** (low-pass, reverb: 85-95%). **It hears distortion poorly**: it is at chance on
  heavy clipping that a person would hear at once. This matches the published view that audio-language models are
  weak on fine production detail, and the plan's note that the audio reaches the model as low-quality mono, which also
  means it cannot judge stereo width.
- **Test-retest:** the vote totals were 101 and 100, the per-pair correlation 0.65, and the pair majority verdicts
  agreed on 17 of 25. Six votes per pair is too few for a single pair's verdict to mean much: even 5/6 right has
  p ≈ 0.11. Read the per-block table as weak evidence, and the run totals as the real result.

## Per block (reliability)

The votes columns give right answers out of 6 for each pass. Judge 2 gives the chosen measurement's change from slider
0 to +1.

| id | block | adjective | votes pass 1 | votes pass 2 | both | judge 2 |
|---|---|---|---|---|---|---|
| p01 up | kick-punch | punchier | 5 | 3 | 8/12 | punch_db +8.1, right |
| p01 down | kick-punch | punchier (0 against -1) | 5 | 4 | 9/12 | punch_db -6.1 at -1, right |
| p02 | kick-weight | heavier | 5 | 6 | 11/12 | bass_db +8.3, right |
| p03 | snare-crack | more crack | 6 | 6 | 12/12 | presence +8.7, right |
| p04 | snare-fat | fatter | 3 | 3 | 6/12 | crest **+3.3, wrong** |
| p05 | juicy-drums | juicier | 3 | 3 | 6/12 | bass +1.4, right (low conf.) |
| p06 | drum-big-room | roomier | 5 | 5 | 10/12 | sustain +75 ms, right |
| p07 | hat-smooth | smoother | 3 | 3 | 6/12 | presence -3.3, right |
| p08 | cymbal-shimmer | shimmering | 3 | 3 | 6/12 | air +3.7, right |
| p09 | worn-tape | lo-fi | 1 | 3 | **4/12** | air -14.1, right |
| p10 | drum-tighten | tighter | 6 | 6 | 12/12 | sustain -53 ms, right |
| p11 | crunch-amp | crunchier | 2 | 4 | 6/12 | harmonics -94 → -10 dB, right |
| p12 | warm-jazz | warmer | 5 | 5 | 10/12 | tilt -2.3 dB/oct, right |
| p13 | guitar-huge-wide | huger/wider | 5 | 4 | 9/12 | width +0.91, right |
| p14 | auto-wah | more wah | 2 | 4 | 6/12 | centroid **-1274 Hz, wrong** (low conf.) |
| p15 | surf-tremolo | more tremolo | 4 | 3 | 7/12 | range +1.2 dB, too small |
| p16 | gated-fuzz | fuzzier | 6 | 6 | 12/12 | harmonics up, right |
| p17 | keys-dream | dreamier | 4 | 6 | 10/12 | sustain 0, too small |
| p18 | underwater-keys | more underwater | 3 | 3 | 6/12 | tilt **+1.2, wrong** |
| p19 | keys-grit | grittier | 4 | 4 | 8/12 | harmonics up, right |
| p20 | mix-glue | more glued | 3 | 3 | 6/12 | crest -1.3, right |
| p21 | gated-snare-verb | more gated reverb | 6 | 6 | 12/12 | sustain +80 ms, right |
| p22 | kick-click | more click | 5 | 3 | 8/12 | presence +23 dB, right |
| p23 | drum-pump | more pumping | 3 | 1 | **4/12** | range **-4.4, wrong** (low conf.) |
| p24 | glass-slap | glassier | 4 | 3 | 7/12 | tilt +0.5, right |

### Blocks that went the wrong way or made no clear difference

- **p09 worn-tape (4/12, wrong).** I think the judge is at fault. The block cuts the air band by 14 dB, a large and
  real change, and the judge's own reasons describe it correctly ("rolled-off highs, band-limited") but name the wrong
  clip. The likely cause is the low-quality mono conversion: a model that already hears a lo-fi version struggles to
  say which copy is more lo-fi. The owner should listen to this one.
- **p23 drum-pump (4/12, wrong).** This may be a real miss. Judge 2 also says the dynamic range shrank (-4.4 dB) where
  pumping should widen the swing. A compressor that pumps can lower the measured range, though, so the measurement is
  a low-confidence pick. The judge talks about "ducking and swelling" in whichever clip it chooses.
- **p04 snare-fat (6/12).** Probably a real but ambiguous change. The crest factor went up (+3.3 dB, the wrong way for
  "fat"). The same block failed that hidden check in no_feedback, and here the measurement disagrees again. The judge
  hears "more low-mid body" in either clip.
- **p18 underwater-keys (6/12, pure position bias).** Judge 2 says the tilt went up (brighter), the opposite of
  underwater. Combined with the judge picking "A" every time, this block probably does not sound underwater at +100%:
  likely a real miss. The judge does hear low-pass filtering well when it is there (catch trials 15/16).
- **p14 auto-wah (6/12).** The centroid falls by 1.3 kHz on average. An envelope wah can do that, so the average
  centroid is a weak measure here. The judge is split. Unresolved.
- **p11 crunch-amp (6/12).** The harmonics are huge (from -94 to -10 dB). The judge is at chance on distortion even in
  catch trials (8/16), so this result says nothing about the block. It is almost certainly audible.
- **p05, p07, p08, p20 (6/12, split).** The measurements are small and in the right direction (shimmer +3.7 dB, hat
  presence -3.3 dB, glue crest -1.3 dB, juicy has no definition). These are subtle changes below what this judge can
  resolve, plus the position bias. No conclusion.

## no_feedback: do blocks that failed hidden checks also fail listening?

The run as a whole is at chance (77/150), including blocks that passed their hidden checks, so the listening test
does not separate them. These are the six blocks that failed hidden checks:

| id | hidden failure | listening (out of 6) |
|---|---|---|
| p04 snare-fat | crest went up | 1, wrong |
| p05 juicy | crest went up | 2, wrong |
| p07 hat-smooth | not neutral at 0 | 3, split |
| p14 auto-wah | centroid fell | 5, right |
| p20 mix-glue | barely changes | 4, right |
| p23 drum-pump | crest rose | 3, split |

Several blocks with good measurements also scored badly: p01 up scored 0/6 with punch +8.3 dB, and p03 scored 2/6
with presence +8 dB, while the same blocks in reliability scored 5/6 and 6/6. The catch scores (36/48, 3/48 same) and
the judge are the same, so the drop is about the blocks or the noise, not a broken judge. I did not run a no_feedback
retest. With 6 votes a pair, part of the gap between runs may be noise, but a 67% against 51% gap over 150 votes each
is unlikely to be noise alone (Fisher exact: 101/150 against 77/150, p = 0.007; both reliability passes, 201/300
against 77/150, p = 0.001). My reading: without feedback, agents more often build
blocks whose main change comes with side effects (level shape, tone) that hide or contradict the intended direction.
This is plausible but not verified.

## How far to trust this

- The listening model is a weak, noisy judge:
  - It invents differences between identical clips.
  - It has a strong bias toward the second clip.
  - It is at chance on distortion.
  - It hears mono, low-quality audio, so it cannot judge width.
- The trustworthy signal is the run-level total: 67%, reproduced exactly on a fresh pass, against 50% chance and
  against the no_feedback run's 51%. Per-block verdicts from 6 or 12 votes are hints, not findings.
- Judge 2 agrees on 19 of 25, but it reuses the agents' own measurements, so it is not independent evidence.
- **The owner's ears are the real test.** `docs/listen/README.md` sets up the same 25 pairs (reliability), blind, with
  a separate answer key in `~/Library/Application Support/superjam/listen/blind/`.
