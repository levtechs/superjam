# Round 21: Mixer kit row, chips that loop, keep options, arranging in plain sight

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-18.md`. Also read `docs/reviews/new-user-20.md`. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls
(`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are logical points (pictures are
1.5x). You may edit only `docs/reviews/`. No commits. Never play sound. Keep scratch small: one `--projects`
folder, deleted at the end. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck run ends.
A menu item may not be clickable by its label; use `click-at` on its position from `look`. The runner's
`play` waits for the loop's real end, so phrases played over a loop should come out at the length played.
Demo projects for a scratch folder: `python3 tools/demo_projects.py <folder>/` then run with `--home`.

Write `docs/reviews/new-user-21.md` (pictures in `docs/reviews/new-user-21/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 20

- Mixer: the kit is one "Drums" row right under "Everything" (M, S, level); click its name to open the single
  drums. Instruments come below.
- A drummer or bass chip on an idea that is not looping now loops that idea, so the change can be heard.
- Keep options sit on their own row under Keep: "or: as a new idea" (one click) and "or: chords on top of idea
  X too". "Meant …? Undo, then K." hints show only after K made the choice itself.
- The card's Loop pressed while the sounds are still preparing plays as soon as they are ready.
- "Tempo wrong?" chips include the drummer's tempo; with parts on top, "Tempo wrong?" is shown greyed with a
  reason.
- A melody that spills one quiet bar past 4 is trimmed back to 4.
- Song tab: while a part loops, a row under the title has "Repeat it", "Move earlier", "Move later", "Take out of
  the song" and "Open it". When a part plays twice, only the copy that loops is marked "looping".

## What to do (about 35 minutes)

1. **Check round 20's top items** and say for each: FIXED, PARTLY or NOT FIXED.
2. **Mixer**: silence and solo the drums, open the single drums, and use them. Is it obvious?
3. **Ideas**: keep two ideas, change the drummer and bass of the one that is not looping. Can he hear it?
4. **Arranging**: in a demo and in his own song, repeat a part, move it, take it out, undo. Is it easy?
5. **One short evening** (15 minutes) from a fresh project to an exported song, using whatever feels natural.
   Time each click with `measure`. Note anything that makes him wait or guess.
