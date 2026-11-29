# Round 11: the new window, judged on speed and clarity

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later) and the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` and, for agent calls outside the runner, `sj-review`
in the same folder (both refreshed at 15:15). You may edit only `docs/reviews/`. No commits. Never play sound.
Keep scratch use small (the disk has about 6 GB free): one or two `--projects` folders, delete your copies at the end.

Write `docs/reviews/new-user-11.md` (pictures in `docs/reviews/new-user-11/`). Lead with one line: "Would he
use this every time he has an idea?". Then "The five things that slow him down most", most costly first.
Keep it under 120 lines. Tell the parent with `--tell` when done (one message: the verdict and the top three).

## The person (unchanged, but read this twice)

A guitarist with music theory and no production experience. Ideas come and go fast. Anything that makes him
wait, hunt for a button, or wonder what will happen when he clicks, loses the idea. The owner's goal for the
app: take a musician's ideas, keep them before they vanish, and turn them into a finished song. Judge
everything against that.

## What changed (the whole window was reworked)

- **One way to play.** With a song, Play plays the song from the playhead. Clicking a part's name on the Song
  timeline loops that part; clicking it again plays on through. There is no "Play the whole song", no
  "Practice loop" button and no "What Play plays" menu any more. In a project with no song, Play plays the
  practice drummer.
- **Toolbar like SuperBrick's**: the logo goes to the start page; File menu (new project, open recent, start
  page, export, Show in Finder); Undo and Redo icons (Cmd+Z, Shift+Cmd+Z); back-to-start and Play/Pause icons;
  bar and time; tempo; Listen; Keep (K); Sound; Panels (open a closed panel); Layout (Default, Jam, Song);
  Theme.
- **Start page** (new runner flag `--home`): recent projects and demo songs as cards.
- **Panels can be closed** (the x on a tab) and opened again from Panels.
- **A part on its own**: double-click a part's name on the Song timeline, or "Open" on an idea card, or
  "Open it" in the right-click menu: the part opens in its own tab below the song, with its own timeline,
  Loop, Drums and "Play a part myself". (Runner: `tab part ID`, e.g. `tab part chorus`.)
- **Timeline**: pinch to zoom, two-finger swipe to scroll (runner: `zoom X Y FACTOR`, `swipe X Y DX DY`),
  chords under each bar, M and S on every row, right-click a part for order changes.
- **Speed**: changing a drummer, a fill, the bass or the chords re-renders only what changed. Selecting a part
  is instant. Runner: `measure LABEL` clicks a button and prints `TOOK N ms` until the result is in place.
- **Keeping** no longer starts or switches the music by itself; the first idea becomes the loop.

## What to do (about 40 minutes)

1. **First five minutes, `--home` on a fresh `--projects` folder with the demos copied in**
   (`python3 /Users/lev/code/superjam/tools/demo_projects.py DIR`): what does he understand from the start
   page, the toolbar and the first project screen without reading anything? Every moment of "what does this
   do?" counts.
2. **Speed**: use `measure` on every button that changes the music and that he would press often (drummer
   chips, fills, Simpler/Busier, bass chips, Keep, Discard, Undo, Redo, Loop on a card, a part's own tab).
   List each with its time. Anything over 1 second is a problem worth naming; over 2 seconds is a top item.
   Also time opening a project (from the start page click until the Song tab shows notes).
3. **Capture an idea fast**: Listen, play (`play strum 100 4`), K. Then a second idea, then a lead on top of
   the first. Is it obvious where each one went, what is playing now, and how to hear each idea? Is anything
   started, stopped or switched without him asking?
4. **From ideas to a song**: Song tab, loop one part, play on through, change the order, open one part on its
   own, use M and S, zoom in and scroll, Export. Is the Song tab clear? Too many buttons, or missing ones?
5. **Panels and layouts**: close two panels, get them back, try each Layout. Does it make sense?
6. Quote every label or message that still reads like a programmer wrote it.

End with "Anything that got worse than round 10" (or "Nothing got worse").
