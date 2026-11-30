# Round 16: the new part editor

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, and `docs/briefs/new-user-review-11.md` (the reworked
window). Also read `docs/reviews/new-user-15.md`. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls.
Runner extras: `tab part ID` opens a part's panel; `measure LABEL` / `measure-at X Y` time a click; `--home`
starts on the start page; `dclick-at X Y` double-clicks; `drag X1 Y1 X2 Y2`; `type TEXT`; `key NAME`
(Enter, ArrowUp, Delete ...). The runner keeps the pointer where it last clicked while you type. Coordinates
are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play sound. Keep
scratch small: one `--projects` folder, deleted at the end. Run the runner under
`perl -e 'alarm 600; exec @ARGV' …` so a stuck run ends.

Write `docs/reviews/new-user-16.md` (pictures in `docs/reviews/new-user-16/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 15

- Opening a part (double-click its name on the Song timeline, or Open on an idea card) puts it in its own
  panel under the song. At the top: Length (2/4/8/16 or any number of bars), Tempo, Chords. Then one button
  per instrument (Drums, Bass, Guitar · sound, Keys · sound, Lead · sound, Your takes) and "+ Add a part".
- Each instrument: a Sound picker, a Plays picker (a pattern over the chords or "Your written notes"; for the
  bass "With the kick drum" or a style), "Take this part out", and a piano roll of its notes: drag to move,
  drag the right edge to lengthen, double-click to add or delete, drag on empty space to select, Delete,
  arrows (Shift = octave), Alt = no snapping. Changing a note of a pattern writes it out note by note.
- "Add a chord": type a chord name (G6, Am7, Bb/D) and Enter; notes come in at the orange line, selected;
  Up/Down try voicings; "G Em C D" goes one per bar; click an empty spot to move the line; typing A-G over
  the roll starts a chord.
- Bass styles now change the bass (before, the kick drum set its rhythm whatever style was picked).
- Drums panel: the playhead follows the part at the right speed; "Play drums only"; crash and fill drawn.
- Play shows a spinner until a song is ready; the second open of a song is much faster.
- Timeline zoom no longer jumps back to "fit"; chord names that do not fit show "...".
- Electric and nylon guitars play recorded samples; tempo changes keep recorded takes exact.

## What to do (about 35 minutes)

1. **Check round 15's open items** and say for each: FIXED, PARTLY or NOT FIXED.
2. **The part editor** (the main thing): in the horn demo and in your own project, open a part, change a few
   notes of the lead (move, lengthen, add, delete, undo), type in a chord progression on the keys, try Up and
   Down on a fresh chord, change the bass style and check the notes change, set a custom length. Time each
   change. Is it as natural as a guitarist with no DAW habits needs? What does he try that does not work?
3. **One short evening**: fresh `--projects` folder, two ideas, open one, write a simple keys part by typed
   chords, change its sound, drag the parts into order, export.
