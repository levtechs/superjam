# Test A results: can an agent write the pedal?

Written overnight on 2026-11-29. Everything here was measured on this machine (Apple M2) with no sound
played; nobody has listened to any of it yet. Where a number comes from a listening model or from a
measurement instead of a person, it says so.

## The call

**Go, with two changes of course.**

The mechanism works: an agent that cannot hear writes a small sound program, the app compiles it, checks
it and puts one slider on it, and this takes seconds. All 96 requests across four runs ended with a
working block installed. The engine carries seven of these at once at 2% of its time budget.

The two changes:

1. **"Denser / fatter / juicier" is the weak spot.** Most failed attempts were blocks meant to make a
   drum denser that made it spikier instead. The agents got there on the second or third try, but only
   because the checks told them. This family of words needs better ready-made starting points and a
   better measurement than the one used (see "What failed").
2. **The checks matter more than the library.** Hiding the ready-made recipes cost little. Hiding the
   measurements let a quarter of the blocks through broken. So the measurements stay mandatory and are
   where further work pays.

Whether the blocks *sound* like the words is the blind test below. That part is judged by a listening
model, which is weaker evidence than your ears, so a ten-minute listening sheet is waiting in
`docs/listen/README.md`.

## Experiment 1: reliability

24 plain-word requests ("make the kick punchier", "give the snare more crack", "warmer guitar", "glue the
drums together", …) across kick, snare, hi-hat, cymbals, whole kit, guitar, keys and the full mix. One
agent per request, working only through the command-line tools. Requests are in `tools/exp/prompts.json`.

| Run | Installed | Right first time | Attempts | Did not compile | Failed a check | Median seconds from first attempt to sound | Median agent time |
|---|---|---|---|---|---|---|---|
| Sonnet, full tools | 24 of 24 | 18 | 39 | 2 | 7 | 8 | 16 s |
| Haiku, full tools | 24 of 24 | 17 | 41 | 2 | 9 | 13 | 26 s |

- A compile takes 0.15 to 0.45 s and the check of all slider positions 0.1 to 0.5 s.
- A median request is 4 tool calls: read the guide, look at the state, search, create.
- The smaller, cheaper model (Haiku) also got every request installed. It leaned on the ready-made
  recipes far more: 10 of its 24 blocks are a recipe used unchanged, against none for Sonnet, which
  adapted them or wrote its own.

## Experiment 3: ready-made pieces against free-form code

Same 24 requests with the recipe library hidden, so every block is written from the Faust standard
library and the guide alone.

| Run | Installed | Right first time | Attempts | Did not compile | Failed a check | Blocks with warnings |
|---|---|---|---|---|---|---|
| With recipes | 24 of 24 | 18 | 39 | 2 | 7 | 3 |
| Without recipes | 24 of 24 | 16 | 43 | 1 | 12 | 7 |

Free-form code still works every time. The recipes save about one failed attempt in six and halve the
number of blocks that pass with a warning. They are worth keeping as starting points, and they are what
makes a cheap model usable, but they are not what makes the approach work.

## Experiment 4: with and without measurements

Same 24 requests, but the agent is told nothing about how its block measured: anything that compiles and
runs is installed, and the measuring tools refuse.

| Run | Installed | Would have failed the checks | Blocks with warnings |
|---|---|---|---|
| With measurements | 24 of 24 | 0 | 3 |
| Without measurements | 24 of 24 | 6 (one in four) | 10 |

Without feedback the agent stops after one attempt, satisfied, and a quarter of what it ships does the
wrong thing: the slider moves the sound the wrong way, does nothing at one end, or changes the sound
when it is at zero. This is the "it compiled but it is wrong" failure the research found in other
products. The checks catch it.

## Experiment 5: several blocks live

Seven blocks at once (kick punch, snare fatness, drum glue, tape juice, guitar amp, room, air), every
slider moving on every audio callback, and the whole mixer replaced every two seconds as happens when
an agent revises a block. 24 seconds of audio at 256-sample buffers.

| Measure | Result |
|---|---|
| Engine time used, average | 2.1% of the deadline |
| Engine time used, worst callback | 5.2% of the deadline |
| Blocks switched off by a guard | 0 |
| Samples the safety limiter held back | 0 |
| Largest jump between samples | 0.169, against 0.163 for the same music with nothing moving |
| Stop and start | exactly silent when stopped, no click |

Mixer swaps are crossfaded over 30 ms and the old mixer is handed back to be freed off the audio thread.
This is `app/tests/engine.rs`; it runs the real audio callback without a sound card.

## Experiment 2: do the blocks sound like the words?

A listening model (Gemini, hearing unlabeled pairs at matched loudness, six votes a pair in balanced order) was
asked "which is more `<word>`?" for every block the agents installed. Nobody human has listened yet.

| Blocks from | Votes in the intended direction | Pairs right / split / wrong |
|---|---|---|
| Agents that saw measurements (the normal setup) | 201 of 300 (67%), the same on a retest | 15 / 8 / 2 of 25 |
| Agents that built blind (no measurements shown) | 77 of 150 (51%, chance) | 7 / 12 / 6 of 25 |

- **The feedback loop is what makes it work.** With measurements the blocks move the sound the intended way clearly
  more often than chance; without them they do not. The published training-free method (Text2FX) scored 45-53% with
  human listeners, but that number is not directly comparable with a model's votes.
- **The judge is weak, so 67% is a floor on a rough scale, not a human score.** On identical clips it claimed to hear
  a difference 44 times in 48. It hears broad tone changes well (darker 15 of 16, more reverb 14 of 16) and
  distortion poorly (8 of 16 on heavy clipping), and it leans toward the second clip.
- The two pairs it called wrong were p09 and p23; the split pairs are mostly words about density and saturation
  ("fat", "juicy", "glue"), which is where the judge is weakest and where the build checks also sent most blocks back.
- A listening sheet for a person is in `docs/listen/README.md`; the clips are in
  `~/Library/Application Support/superjam/listen/blind/`. Ten minutes with it would replace this model's verdict
  with a real one. Full method and per-block table: `docs/blind-results.md`.

## Experiment 6: amp from words on a live guitar

Not done as written. A live guitar needs the microphone permission prompt and sound, and both were ruled
out for the night. What stands in for it:

- The engine was run on the real sound card with zeros sent to the speakers: 128-frame buffers (2.7 ms),
  7 blocks with moving sliders, worst callback 5% of its deadline, no dropouts in a 20 s run.
- Agents built amp and tone blocks on guitar parts in the reliability runs and in the songs (for example
  "Riff Amp" in the song "Rise"), and those passed the same checks as every other block.
- Whether an amp block feels right under the fingers (delay from pick to sound, how it cleans up when
  playing softly) is untested. It is the first thing on the owner's checklist.

## Experiment 7: matching a tone from a recording

Built and measured; details in `docs/tone-results.md`. **The pass mark set beforehand was not met.**

- What exists: the tools `match_tone {reference}` and `describe_tone`, and `crates/tone`. A match takes 7 to
  10 s and installs an ordinary block (drive stages, a speaker section and a 12-band correcting equaliser),
  with the usual slider and checks.
- Result on riffs the fit had not seen: every match cut the spectrum distance by 59 to 86%, but only 1 of 4
  characters came under the 2.5 dB line (3 were needed), and the amount of distortion landed within 25% for
  2 of 4.
- On the owner's own guitar takes (same guitar on both sides), distortion landed within 1 to 16% for all four
  characters, and the spectrum ended 2.0 to 4.0 dB away.
- The main cause is measured, not guessed: what is played changes the measurements. The true hidden chain,
  judged the same way on a different riff, is itself 1.4 to 3.2 dB off. So matching from a different riff has
  a floor near the pass mark.
- What this means: `match_tone` gets the family of a sound (how bright, how distorted, roughly which
  speaker). It does not clone a specific player's tone, and nobody has listened to its results. The stretch
  goal in the plan (a named player's tone from a record) needs the guitar pulled out of a full mix first,
  which was not attempted.

## What failed, and what it means

Across the four runs there were 154 attempts. 6 did not compile, 28 failed a check and were sent back,
and 6 more would have failed but were let through in the run with measurements hidden. An attempt can
fail for more than one reason.

| Why an attempt failed a check | Times |
|---|---|
| Meant to make the sound denser or more even, made it spikier | 20 |
| Meant to move brightness or a frequency band, moved it the other way or not at all | 9 |
| Slider at zero still changed the sound | 4 |
| Slider at full barely changed the sound | 4 |
| Meant to widen, did not | 2 |

The first row is one problem seen many times. A compressor with make-up gain raises the leading edge of
a drum hit along with everything else, so "peak against average" goes up when the agent wanted it down.
Two things follow. The agents need a recipe for density that does not rely on a compressor (the
`body-lift` and `tape-juice` recipes are that, and were the fix the agents converged on). And "peak
against average" is a blunt stand-in for "fat"; a measure of how full the body of the hit is would be
closer to what the word means.

## What is not verified

- Nobody has listened. Every "right" in this file means "passed the checks".
- The requests were written by me, not by you. Your words may be harder.
- The live guitar path (input, delay under the fingers, feel) has not been run.
- One loop, one kit, one tempo. A different groove or a quieter player may change what passes.
- The time budget guard was never triggered by a real block, so its behaviour under a truly heavy block
  is only covered by the unit test.
