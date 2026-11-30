# Round 26: bar lines in typed chords, the idea list, undoable Mixer, a fresh evening

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-25.md`. Also read `docs/reviews/new-user-25.md`. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls
(`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are logical points (pictures are
1.5x). You may edit only `docs/reviews/`. No commits. Never play sound. Keep scratch small: one `--projects`
folder, deleted at the end (the disk is nearly full, about 2 GB free: copy the demo projects at most once, with
`python3 tools/demo_projects.py <folder>`, or not at all). Run the runner under
`perl -e 'alarm 600; exec @ARGV' ...` so a stuck run ends. A menu item may not be clickable by its label; use
`click-at` on its position from `look`. To reopen the same project in a second run, pass
`--session "<projects folder>/<name>.sj"`. A text field shows in `look` as `field X,Y = <text>`: click it with
`click-at`, then `type`, then `key Enter`. In the runner, use `click Undo` (the key Cmd+Z does nothing there).

Write `docs/reviews/new-user-26.md` (pictures in `docs/reviews/new-user-26/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 25

- The piano roll's "Add a chord" field reads `|` as bar lines: "C | G Am | F" puts G and Am in the second bar,
  half a bar each; `%` repeats the bar before; `.` lets a chord ring on. Typed chords replace the notes under
  them instead of piling on top. Chords past the part's end are counted and said.
- More chords than bars (in an idea's chords, the part panel or the roll): the message says only the first ones
  play and how to make the part longer. Fewer chords: the message says they repeat.
- The chord message names only the parts that really follow the chords, and says your recorded playing stays
  as you played it.
- With three or more ideas, the Jam panel shows a fixed list (one line per idea, with Loop) and the chosen
  idea's full card beside it (below it on a narrow panel). The chosen one is the one you clicked, else the new
  or looping one, else the newest. Nothing should jump when an idea starts looping.
- The keep-options row under Keep always takes its room, and the top bar keeps its layout on the first keep.
- Every Mixer change (dragging or typing a level, M, S) says what it did and can be undone and redone, one
  step per click or drag.
- A strum at 90 over a 117 loop no longer counts as "fitting" (3:4 and 4:3 were dropped); it keeps its own
  tempo.

## What to do (about 35 minutes)

1. **Check round 25's top items** (bar lines ignored in Add a chord, more chords than bars accepted silently,
   cards jumping when one loops, Mixer level not undoable, Undo taking back the wrong thing, the top bar
   shifting on the first keep, the strum at 90 kept at 117) and say for each: FIXED, PARTLY or NOT FIXED.
2. **Many ideas**: keep five ideas (strums and riffs at different tempos). Use the list: loop each in turn,
   click names to see their cards, keep another while one loops. Does anything move under the pointer?
3. **Typed chords**: in the roll's "Add a chord" with and without `|`, with `%` and `.`; more chords than
   bars on an idea card and in the part panel. Does what he hears and sees match what he typed and what the
   message says?
4. **Mixer**: move levels, mute, solo, then Undo and Redo several times. Do the messages and the faders agree?
5. **One short evening** (15 minutes) from a fresh project (Start jamming) to an exported song, using whatever
   feels natural. Time each click with `measure`. Note anything that makes him wait or guess.

- Opening the single drums in the Mixer leaves the instruments where they are; the drums go at the end of
  the list and the status line says so. Check that nothing moves under the pointer.
