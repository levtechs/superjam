# Round 18: louder blocks, cleaner chord typing, first-run start area

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-17.md`. Also read `docs/reviews/new-user-17.md`. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls
(`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are logical points (pictures are
1.5x). You may edit only `docs/reviews/`. No commits. Never play sound. Keep scratch small: one `--projects`
folder, deleted at the end. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck run ends.
A menu item may not be clickable by its label; use `click-at` on its position from `look`. Note: the runner's
`play` now waits for the loop's real end, so phrases played over a loop should come out at the length played.

Write `docs/reviews/new-user-18.md` (pictures in `docs/reviews/new-user-18/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 17

- A fresh project's Jam panel opens on a start area with three big steps: 1. Listen, 2. Play with a drummer,
  3. Keep it (K).
- A typed chord in a part whose lane still plays its pattern replaces that pattern's notes in those bars (no
  stacking). Status lines and the Agents panel name "Idea A", not "a".
- Undo right after opening a project asks first when it would take back a change from before the opening.
- Double-clicking a part says it opened in its own panel below.
- Look-alike drummer chips read "rock, sparse, swung" (or "…, 96 bpm take"), not "rock, sparse 4".
- Made sounds are named in the Agents panel; keeping one while its song change is still a draft says so.
- Effect blocks in the demos and the ready-made ones are now clearly audible by default (you cannot hear; check
  what the cards and sliders say, and whether "With blocks / Without" is easy to find and understand).
- Short keep messages; the Keep tag in the smart case says "chords: a new idea · a melody: on top of X".

## What to do (about 35 minutes)

1. **Check round 17's top items** and say for each: FIXED, PARTLY or NOT FIXED.
2. **First minute on a fresh project**: is the start area obvious? Do the three steps work in order?
3. **Chord typing over a pattern**: in a demo part, type a chord over a keys part that plays its pattern and
   check the notes in that bar are replaced, the bar label changes and Undo brings the old notes back.
4. **Blocks**: open a demo, find the effect blocks for one instrument, move a slider, switch "Without" and back.
   Is it clear what a block does and how to compare?
5. **One short evening** (15 minutes) from a fresh project to an exported song, using whatever feels natural.
   Time each click with `measure`. Note anything that makes him wait or guess.
