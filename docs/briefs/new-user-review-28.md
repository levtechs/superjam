# Round 28: one chord field everywhere, Mixer undo, repeated parts, a fresh evening

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-27.md` (its runner notes all still apply). Also read `docs/reviews/new-user-27.md`.
Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and
`sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are
logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play sound.

The disk is nearly full (under 1 GB free at times). Keep scratch small: one `--projects` folder, deleted at
the end. Copy the demo projects at most once (`python3 tools/demo_projects.py <folder>`), only if a step needs
them, and delete them when done (opening a demo writes a sound cache of up to 250 MB). Run the runner under
`perl -e 'alarm 600; exec @ARGV' ...` so a stuck run ends. `--projects DIR` also makes a "First jam.sj"; pick
your project by name.

Write `docs/reviews/new-user-28.md` (pictures in `docs/reviews/new-user-28/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 27

- The idea card's Chords and the part panel's Chords are now the same field: a refused entry keeps its text
  selected (typing replaces it), says why in red with "Put the old chords back", and is not refused twice
  when he clicks away. An entry equal to the current chords says they stay as they were. The roll's
  "Add a chord" keeps his spelling and refuses only when nothing fits.
- Undo right after a refused entry first says there is nothing to undo there, and names what a second
  Undo would take back.
- Mixer: Undo names the change ("making the guitar quieter"). Level boxes take a typed number on Enter.
  A lane that plays more than one sound lists them under its row.
- Playing restored from the tape after closing is said once, names the project, and the file is then gone.
  "3. Keep it" works on restored playing. "2. Play with a drummer" and the top bar's "Song" say a line.
- Repeated parts: clicking a part's second (third...) time on the Song timeline loops that copy;
  "Move earlier/later" moves the copy that is looping, the loop follows it, and the message says which time
  moved where ("Chorus's second time now comes after bridge.").
- A part name cut short on the timeline shows its whole name, length, tempo and chords on hover.

## What to do (about 35 minutes)

1. **Check round 27's top items** (Undo after a refused entry, the three chord fields disagreeing, the
   restored-tape message coming back, "Keep it" greyed after a restore, Mixer sounds only on hover,
   Move later on a repeated part, Mixer Undo wording) and say for each: FIXED, PARTLY or NOT FIXED.
2. **Chords everywhere**: in an idea card, a part panel and the roll, try `Em . Am .`, `C | G Am | F | %`,
   a typo, the correction right after, the same chords again, and more chords than bars. Undo each.
3. **A repeated part**: copy the demos once, open Rise, "Repeat it" on the chorus, click its second time,
   Move later twice, Undo twice. Does the loop stay on the copy he chose, and do the messages match what he
   sees?
4. **One short evening** (15 minutes) from a fresh project (Start jamming) to an exported song, using
   whatever feels natural. Time each click with `measure`. Note anything that makes him wait or guess.
