# Round 22: Undo steps back, arranging row, keeps over a loop

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands), the "Runner notes learned the hard way" list at the top
of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked window),
`docs/briefs/new-user-review-16.md` (the part editor) and `docs/briefs/new-user-review-21.md`. Also read
`docs/reviews/new-user-21.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound. Keep scratch small: one `--projects` folder, deleted at the end. Run the runner under
`perl -e 'alarm 600; exec @ARGV' ...` so a stuck run ends. Demo copies for a scratch folder:
`python3 tools/demo_projects.py <folder>`, then run with `SJ_PROJECTS=<folder> ... --home` and click a demo's name.

Write `docs/reviews/new-user-22.md` (pictures in `docs/reviews/new-user-22/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly first
(each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent with
`--tell` when done (one message: verdict and top three).

## What changed since round 21

- Undo and Redo now step back and forward through many changes (up to 60), not just the last one. Undo
  messages name the action taken back ("Undone: moving chorus earlier.").
- Arranging (the row under the Song title while a part loops, and the right-click menu): Move earlier/later
  skip past copies of the same part, so something visibly changes, and are greyed out when nothing would;
  "Repeat it" says how many times in a row it now plays; sentences start with a capital.
- A melody kept as a new idea over a loop should come out at the length played (an empty first bar is trimmed).
- Clicking a part's name while stopped says to press Space; muting or soloing the whole kit says so; "It plays
  as soon as the sounds are ready" is replaced by "Playing." when it does.
- The keep hint names the "or: as a new idea" button.

## What to do (about 35 minutes)

1. **Check round 21's top items** and say for each: FIXED, PARTLY or NOT FIXED.
2. **Undo depth**: in a demo, make five different changes (arranging, a drummer chip, a chord, a bass style, a
   take off), then Undo five times and Redo twice. Does each step say what it took back and does the screen match?
3. **Keeps over a loop**: keep a melody and a strum over a looping idea several times (vary tempo 90-130).
   Bar counts and where each one went.
4. **One short evening** (15 minutes) from a fresh project to an exported song, using whatever feels natural.
   Time each click with `measure`. Note anything that makes him wait or guess.
