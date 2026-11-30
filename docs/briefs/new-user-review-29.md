# Round 29: chord entries after a typo, playing from last time, a fresh evening

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-28.md` (its runner and disk notes all still apply). Also read
`docs/reviews/new-user-28.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound.

The disk is nearly full (well under 1 GB free at times). Keep scratch small: one `--projects` folder, deleted
at the end. Do not copy the demo projects this round. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...`
so a stuck run ends. To reopen the same project in a second run, pass `--session "<projects>/projects/<name>.sj"`.
The runner's `close` command closes the window the way the app does (it saves unkept playing).

Write `docs/reviews/new-user-29.md` (pictures in `docs/reviews/new-user-29/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 28

- The roll's "Add a chord": clicking into it selects what is there, so typing replaces it (also after a
  refusal and an Undo). Bars typed as `%` stay `%` in the part's chords. Typing the chords already there says
  "Those chords are already there, so nothing changed." and adds no Undo step.
- The idea card's and part panel's Chords: an entry equal to the current chords says nothing changed.
- More chords than bars: shorter messages that point to Length.
- Playing from last time: closing again without playing anything new keeps the original date (it no longer
  comes back "from just now"). On the tape strip, beside "from last time", a "Let it go" button makes it not
  come back next time.

## What to do (about 30 minutes)

1. **Check round 28's top items** (roll entry after a refusal and Undo, playing from last time coming back
   re-dated, the same chords again in all three places) and say for each: FIXED, PARTLY or NOT FIXED.
2. **Playing from last time**: play something, do not keep it, `close`; reopen twice (once without playing);
   check the date. Then "Let it go", close, reopen: is it gone? Then play, keep part of it, close, reopen.
3. **One short evening** (15 minutes) from a fresh project (Start jamming) to an exported song, using whatever
   feels natural: keep two or three ideas, change a drummer and a bass, type chords somewhere, add a keys part,
   order the song, export. Time each click with `measure`. Note anything that makes him wait or guess.
4. **First five minutes, fresh eyes**: from the start page, what does he think each button does before he
   presses it? Where does he hesitate?
