# Round 23: one Undo per change, Undo after reopening, own tempo over a loop, record a take again

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-22.md`. Also read `docs/reviews/new-user-22.md`. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls
(`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are logical points (pictures are
1.5x). You may edit only `docs/reviews/`. No commits. Never play sound. Keep scratch small: one `--projects`
folder, deleted at the end (the disk is nearly full: never copy demo projects more than once). Run the runner
under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck run ends. A menu item may not be clickable by its label;
use `click-at` on its position from `look`. To reopen the same project in a second run, pass
`--session "<projects folder>/<name>.sj"` (a second `--projects` run may open a different project).
New runner command: `take PART TAKEID` opens the take editor (take ids look like `t1`; `get_song` shows them).

Write `docs/reviews/new-user-23.md` (pictures in `docs/reviews/new-user-23/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 22

- One Enter in a Chords field (part panel or idea card) is one change: one Undo takes it back.
- A part that plays twice in the song lists its takes once in "Your takes".
- A phrase played clearly off the loop's tempo (say 110 over a 130 loop) and kept as a new idea is kept at
  the tempo it was played, and the message says so; the card offers the loop's tempo as a chip.
- The undo history is saved in the project: after closing and reopening, Undo and Redo go on step by step.
- The take editor has "Record it again": the part loops with Listen on, and the next K replaces that take
  (Undo brings the old one back).
- The Keep tag over a looping idea has a one-click "or: as a new idea".
- Idea card notes ("timing tidied") sit on the tempo row, so more cards fit.

## What to do (about 35 minutes)

1. **Check round 22's top items** and say for each: FIXED, PARTLY or NOT FIXED.
2. **Undo after reopening**: in a fresh project keep two ideas and make three arranging changes, end the run,
   reopen the same project in a new run, then Undo four times and Redo once. Does each say what it did and does
   the screen match?
3. **Record it again**: open a take's editor, press "Record it again", play the phrase again, press K. Is it
   clear which take was replaced? Does Undo bring the old one back?
4. **Own tempo**: with an idea looping at 130 (set the practice drummer's tempo first), play a strum at 110 and
   keep it. What does the card say?
5. **One short evening** (15 minutes) from a fresh project to an exported song, using whatever feels natural.
   Time each click with `measure`. Note anything that makes him wait or guess.
