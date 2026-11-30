# Round 25: typed chords, compact idea cards, a steady top bar, a fresh evening

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-24.md`. Also read `docs/reviews/new-user-24.md`. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls
(`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are logical points (pictures are
1.5x). You may edit only `docs/reviews/`. No commits. Never play sound. Keep scratch small: one `--projects`
folder, deleted at the end (the disk is nearly full: copy the demo projects at most once, with
`python3 tools/demo_projects.py <folder>`). Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a
stuck run ends. A menu item may not be clickable by its label; use `click-at` on its position from `look`. To
reopen the same project in a second run, pass `--session "<projects folder>/<name>.sj"`. A text field shows in
`look` as `field X,Y = <text>`: click it with `click-at`, then `type`, then `key Enter`.

Write `docs/reviews/new-user-25.md` (pictures in `docs/reviews/new-user-25/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 24

- Chords typed with spaces and no bars ("Em C G D") go one per bar; the status line says the result
  ("… the chords are now Em | C | G | D").
- Clicking into a Chords field selects what is there, so typing replaces it.
- The part panel has its own Chords field for ideas too (not only in the "From your playing" fold).
- Every idea card that shows its details lists what you played ("You played guitar · 4 bars").
- With three or more ideas, only the looping idea (or the newest when nothing loops) shows its details; the
  others are one line with a "Details" button and their chords.
- The top bar keeps its layout when a loop starts ("Song" and "Looping chorus" take the same room).
- Redo says what came back, without the old sound's name.
- A melody kept over a loop at the player's own tempo shows "Match the loop: N" on its card.

## What to do (about 35 minutes)

1. **Check round 24's top items** (chords field hidden and appending, chords landing in bar 1, missing take
   rows, top bar shift, Redo naming the old sound) and say for each: FIXED, PARTLY or NOT FIXED.
2. **Many ideas**: keep five ideas in a row (strums and riffs at different tempos). Can he still see and pick
   each one without scrolling around? Loop each in turn with its card's Loop; open one's details by hand.
3. **Typed chords**: on an idea card, in the part panel and in the piano roll's "Add a chord" field, type
   chords with and without `|`. Does what he hears and sees match what he typed?
4. **One short evening** (15 minutes) from a fresh project to an exported song, using whatever feels natural.
   Time each click with `measure`. Note anything that makes him wait or guess.
