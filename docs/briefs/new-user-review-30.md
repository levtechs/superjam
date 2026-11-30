# Round 30: unkept playing after a keep, one Keep, chords that do not fit, a fresh evening

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-29.md` (its runner and disk notes all still apply). Also read
`docs/reviews/new-user-29.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound.

The disk is nearly full (well under 1 GB free at times). Keep scratch small: one `--projects` folder, deleted
at the end. Do not copy the demo projects. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck
run ends. To reopen the same project in a second run, pass `--session "<projects>/projects/<name>.sj"`. The
runner's `close` command closes the window the way the app does (it saves unkept playing).

Write `docs/reviews/new-user-30.md` (pictures in `docs/reviews/new-user-30/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 29

- Closing saves every bit of playing that was not kept, also when something was kept in between (long
  silences between phrases are shortened to a second).
- A new idea kept in a different key from the other ideas says so in its message; the card shows that key in
  another colour (hover for a word).
- The first project screen has one Keep ("3. Keep it"). Keep buttons are greyed when there is nothing new on
  the tape to keep.
- Chord messages are shorter. When a part has more chords than bars, a line under its Chords field says
  "Only 4 of the 8 chords play." with a "Make it 8 bars" button.
- "Your agent now works on this project too" is only said once an agent has worked with him.
- The part panel's top row no longer has a second "Drums" button (the Drums lane button in the editor stays).
- Export's ring-out note is shorter. While the screen has changed and the sound is catching up, the status bar
  says "Getting the sound ready…".

## What to do (about 30 minutes)

1. **Check round 29's top items** (unkept playing lost after a keep, different keys with no word, two Keeps and
   a Keep that looks ready on an empty tape, long chord messages) and say for each: FIXED, PARTLY or NOT FIXED.
2. **Unkept playing**: play a riff, then a strum, keep the strum, `close`, reopen. Is the riff back? Keep it.
   Close and reopen again: nothing should come back.
3. **One short evening** (15 minutes) from a fresh project (Start jamming) to an exported song: keep two or
   three ideas (one in another key), type more chords than bars on one and use "Make it N bars", change a
   drummer and a bass, add a keys part, order the song, export. Time each click with `measure`.
4. **What would a real musician still miss?** From what you saw, list up to five things that would stop him
   making a finished, good-sounding song (not small wording), most important first.
