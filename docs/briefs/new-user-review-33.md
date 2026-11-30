# Round 33: in every part, hear the song before the agent's changes, moving a part's key, unkept playing saved every minute

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-30.md` (its runner and disk notes all still apply). Also read
`docs/reviews/new-user-32.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound.

The disk is nearly full (well under 1 GB free at times). Keep scratch small: one `--projects` folder, deleted
at the end. Do not copy the demo projects. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck
run ends. To reopen the same project in a second run, pass `--session "<projects>/projects/<name>.sj"`. Put
`wait 1` between a `play` and the K that keeps it. A reopened window has Listen off unless it was on when the
window closed: click Listen before playing.

Write `docs/reviews/new-user-33.md` (pictures in `docs/reviews/new-user-33/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 32

- In a part's own panel, "In every part" (beside the bass, guitar, keys, lead sound and in the drums lane)
  puts that part's drums, bass or instrument part in every other part of the song, each keeping its own chords.
  One Undo takes it back.
- When an agent's song change is waiting (the SONG DRAFT bar), "Hear it: Before | With the changes" switches
  between the song as it was and with the changes, without keeping or undoing anything.
- An idea in a key that does not sit with the others: the Song tab line and the idea card offer "Move ... to
  <key>": the band follows and recorded playing is pitch-shifted, timing untouched. Keys that are the same notes
  or one step apart (G major and E minor, C and G) no longer count as a change. One Undo.
- Unkept playing is saved every minute while there is new playing, so an unclean exit (the runner ending
  without `close`) still brings it back.
- An idea kept after the song has an outro goes in before the outro (not after it). Idea letters are never
  reused, also after a part is named ("Verse" then the next new idea is C, not A).
- "Name it" shows the part's current name greyed ("verse (its name now)") instead of making "verse-2".

## What to do (about 30 minutes)

1. Check round 32's top items: a late idea and the outro, letters after naming, the false key warning
   (Em | Am | D | G against a riff in D), unkept playing after an unclean exit (end a run without `close`, then
   reopen), re-picking a name.
2. A fresh evening: Start jamming, keep three ideas (one a riff in another key), build a song in the Song tab
   with an intro, name the parts, use "In every part" for the bass of one part, fix the key with "Move ... to",
   Balance, export. Time every click.
3. As the agent (sj-review), change the song (e.g. `set_drums` on one part and `set_section` chords on
   another), then in the window use "Hear it: Before / With the changes" and keep or undo the changes.
4. Say what still confuses him or makes him wait, and what a musician would still miss before calling the
   result a finished song.
