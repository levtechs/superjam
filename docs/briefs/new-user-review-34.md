# Round 34: keys judged by their notes, Move puts a part exactly in key, Before shows the old chords

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-30.md` (its runner and disk notes all still apply). Also read
`docs/reviews/new-user-33.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound.

The disk is nearly full (about 1 GB free at times). Keep scratch small: one `--projects` folder, deleted at the
end. Do not copy the demo projects. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck run
ends. To reopen the same project in a second run, pass `--session "<projects>/projects/<name>.sj"`. Put
`wait 1` between a `play` and the K that keeps it. A reopened window has Listen off unless it was on when the
window closed: click Listen before playing.

Write `docs/reviews/new-user-34.md` (pictures in `docs/reviews/new-user-34/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 33

- Whether an idea sits with the others is now judged by its chords' notes against the song's key (a riff
  E5 | Am | B5 | E sits in E minor; it is no longer called "A major"). "Move ... to <key>" moves it by exactly the
  step that puts its chords in that key, and says if a chord still stands out.
- Unkept playing is saved a moment after each phrase ends (as well as every minute), so after an unclean exit
  the whole phrase comes back, and Keep picks it up.
- When an agent changes the chords of a part that has recorded playing, the SONG DRAFT bar says the recording
  was played over the old chords (they may clash).
- "Hear it: Before | With the changes" starts two bars before the first changed part, and while Before plays the
  Song timeline shows the old chords.
- Export says "It fades out at the end" for a song set to fade.
- A part goes by one name everywhere: "Idea A", or its own name with a capital ("Verse", "Trumpet solo"), in
  status lines, the Agents panel, menus and titles.

## What to do (about 30 minutes)

1. Check round 33's top items: unkept playing after an unclean exit (play a long riff, do not keep it, end the
   run without `close`, reopen, press K: the whole riff should be kept); the E-minor riff over E | A | D | G and
   "Move ... to"; an agent's `set_section` chords on a part with your recording, then Before / With.
2. A fresh evening: Start jamming, keep three ideas (one a riff in another key), build a song in the Song tab
   with an intro and an outro set to fade, name the parts, use "In every part" for the bass of one part, fix the
   key with "Move ... to", Balance, export. Time every click.
3. Look at every message and menu for a part named two different ways.
4. Say what still confuses him or makes him wait, and what a musician would still miss before calling the
   result a finished song.
