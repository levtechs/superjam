# Brief: blind direction test (experiment 2)

You are a worker on SuperJam (`/Users/lev/code/superjam`). Read `docs/plan.md` sections 1 and 10 and "Test A" for
background, and `docs/status.md` for the overnight rules. The owner is asleep: never play sound, never open a window,
never ask a question; decide and keep going. Do not commit. Do not edit any crate; your files live in `tools/exp/`
and `docs/`.

## What exists

Agents were asked for 24 sound changes in plain words (`tools/exp/prompts.json`: `id`, `target`, `words`,
`adjective`). Each run left a session with one installed block:
`~/Library/Application Support/superjam/experiments/<run>/<id>/session/` for run in `reliability`, `no_recipes`,
`no_feedback`, `haiku`. `results.json` in each run folder says which block was installed.

`~/Library/Application Support/superjam/bin/sj-exp` is the command-line tool (same as `target/debug/sj`). With
`SJ_SESSION=<session dir>` set: `sj-exp call get_state`, `sj-exp call set_slider '{"block":"<id>","value":-1}'`,
`sj-exp call export_wav '{...}'`, `sj-exp tools` (lists every tool with its arguments), `sj-exp guide`. Work on a
COPY of each session folder, never the original.

## The question

When a block's slider goes from 0 to +100% (and to -100% for bipolar blocks), does a listener who is not told which
is which hear the change in the direction the words asked for? The published training-free method (Text2FX) got
45-53% of listener ratings in the intended direction, 67-74% for best of two. We want to know where we stand.

## What to build

1. `tools/exp/blind.py`: for every installed block of a run, export the block's target (solo, so the change is
   audible) at slider 0 and +1, and -1 when bipolar, as short WAV clips at matched loudness (the tool already
   matches loudness when the block asks for it; check, and report the measured LUFS of each clip).
2. A judge that hears two clips in random order, unlabeled, and answers which one is more `<adjective>` (or
   "no audible difference"). Each pair is judged several times with the order shuffled; count a pair as right only
   when the majority is right, and report raw vote accuracy as well. Add catch trials (the same clip twice; a clip
   against an obviously different one) to measure the judge itself.
   - Judge 1, a listening model: Gemini takes audio. This machine reaches Gemini through the credentials the
     image-generation skill uses: read `~/.claude/skills/imagegen/gen.mjs` to see how it authenticates and calls
     the API, and reuse that for audio input. NEVER print, log or write the key anywhere. Send only the rendered
     clips and the question; no names of people or of this project. If Gemini cannot be reached for audio after a
     reasonable try, say so plainly and rely on judge 2.
   - Judge 2, measurements: for each adjective pick, before looking at results, the measurement that should move
     (the prompts file has the target and adjective; `sj-exp guide` section "Words to signal" lists the mapping)
     and check its direction and size from `render_and_measure` output. This is not independent of the checks the
     agent saw, so report it separately and say so.
3. Run it on `reliability` (all 24) and, if time allows, `no_feedback` (to see whether blocks that failed hidden
   checks also fail the listening test).
4. A listening sheet for the owner: `docs/listen/README.md` plus the clips copied to
   `~/Library/Application Support/superjam/listen/blind/` as `NN_A.wav` / `NN_B.wav` with the answer key in a
   separate file, so the owner can take the same test in ten minutes.

## Report

Write `docs/blind-results.md`: the numbers (per block and overall, with the count of votes), the judge's catch-trial
score, which blocks went the wrong way or made no audible difference and why you think so, and an honest statement
of how far a listening model's verdict can be trusted (studies rate them weak on fine production detail). Use
`~/.claude/skills/opencode-subagents/oc.sh --tell "<one line>"` for a short progress note at the half-way point.
Your final message must give the headline numbers, what you decided, and what is not done or not verified.
