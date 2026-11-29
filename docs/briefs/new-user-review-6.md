# Sixth round: the newest pieces, and the first ten minutes once more

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` for the runner commands added later (`tab`, `drop`, `click-at` on pickers,
`--projects DIR`, real-time `wait`). Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
and, for agent calls outside the runner, `sj-review` in the same folder. This file says only what is new.

Runner notes learned the hard way:

- Put `wait 1` between `play ...` and `key K`.
- Once an idea plays, `click Play` can match the top bar's "Playing: idea A  v" picker. Use `key Space` to start
  and stop.
- Pickers show in `look` as `menu X,Y = <value>`; open them with `click-at X Y`, then `click <choice>`.
- A take on the Song timeline is painted, not a labelled thing. Click it with `click-at X Y` at a point inside
  the coloured band of the guitar (or lead, voice) row; take a `shot` first to find it. A window titled
  "Your guitar in ..." should open.

## What changed since round 5 (04:45 to 05:10)

- After a keep as Lead, Voice or Bass the "Keep as" picker goes back to Guitar and the status line says so.
- A ready-made block added to a sound that is silent in the loop is checked on a stand-in of that sound; a
  ready-made block that only "does little here" is added with a note instead of refused.
- Sparse playing (one chord a bar) is one phrase, not one per chord.
- After guitar chords set a sung idea's chords, the card's key follows.
- Clicking an idea's name loops it. The song-draft bar wraps.
- **Song tab: click one of your takes** to open a small editor: Counts as, Starts at bar, Plays for, Repeats,
  Skips, Level, "Copy to another part", "Take off". Every change should be undoable with the Undo button.
- **Song tab: "Play a part myself"**: a part the agent wrote, shown as a chord chart and tab; it can silence the
  built-in player, then use your take in its place.
- **Demo projects.** Make a projects folder for this round and fill it:
  `python3 /Users/lev/code/superjam/tools/demo_projects.py <your scratch dir>` then run the runner with
  `--projects <your scratch dir>`. Four "Demo - ..." projects appear under the project name, "Open another".
  A project with a written song and no ideas opens on the Song tab.
- With "bass follows the kick" the bass now plays on the first beat of each part (it often did not).

## What to do (about 40 minutes)

1. **Check the round-5 list.** For each "fix first" item and each smaller item in `docs/reviews/new-user-5.md`,
   say FIXED, PARTLY or NOT FIXED with the text or picture that shows it.
2. **The demo projects, as his very first look.** He opens the app, finds the demos, opens
   "Demo - Two Bars of Sunday (your takes)" and one other. What does he understand without help? Can he play
   the whole song, loop a part, see what the agent did, tell his own playing from the band's? What on screen
   would he not understand? (This project shows a song draft waiting: is it clear what Keep and Undo would do?)
3. **The take editor**, in that demo: open a take in the verse, change where it starts, make it repeat, undo,
   copy it to the bridge, change its level, take it off, undo. Is each result visible on the timeline? Is any
   word in the editor unclear to someone who has never used a recording program?
4. **Play a part myself**, in "Demo - Rise" or any demo with a written bass or lead: open it, read the tab as a
   guitarist would, silence the built-in part, Listen, `play line <the part's tempo> <its bars>`, keep, "Use my
   take instead", then Undo. Say what he would and would not follow.
5. **One short evening from an empty project**: first open, practice drummer at his tempo, a strummed idea, a
   lead on top, a second idea, one ready-made block on the guitar and one on the bass, an agent-written sound,
   an agent-written song around the ideas, Song tab, move a take, export. Stop where he would stop.
6. Look for anything that got **worse** since round 5.

## The report

Write `docs/reviews/new-user-6.md` (pictures in `docs/reviews/new-user-6/`), leading with:

- **Ready to show him at 8:30?** Yes or no, and the one thing most likely to put him off in the first half hour.
- **Fix first** (at most five, in order, each with the exact text or picture and the fix you would make).
- The round-5 check table, then a section each for the demos, the take editor and "Play a part myself".
- What worked well, and what the runner cannot check (sound itself, a real guitar, Cmd+Z, double-click, drag).

You may edit only files under `docs/reviews/`. No commits, no sound. Send a half-way note with `--tell` and
stop by 05:50.
