# New-user review, round 3: one evening, from first open to an exported song

Played as the guitarist from `docs/briefs/new-user-review.md`, following `docs/briefs/new-user-review-3.md`. Every run
used one projects folder, `docs/reviews/new-user-3/proj`, so each run was "opening the app again". Pictures are in
`docs/reviews/new-user-3/`. All quoted text below is copied from the runner's transcript or read off the pictures.

## Would he finish a song with this?

**Probably yes, but only the first time, and only because the agent did most of the song.** Jamming, keeping
ideas, fixing chords, choosing a drummer and bass, ordering parts and exporting all worked without a dead end. The
thing most likely to stop him is **his own recording coming in at the wrong speed**: he drops a real take played at
about 116 bpm, and the app keeps it as "8 bars at 74 bpm" and tells him it was "loose". The only clue to the right
tempo ("it may be 117") is cut off at the edge of the status line. A guitarist who sees his own good take called
sloppy, at a speed he never played, stops trusting the app.

## The five things to fix first

1. **A dropped recording is read at the wrong tempo, and the right answer is hidden.** (`19-dropped.png`)
   The status line says: "From track-1-take-1.wav: Kept 8 bars at 74 bpm in C major: … Timing tightened by 41 ms on
   average, 76 ms at most. If the tempo is wrong, it may be 117. That one was loose: notes were moved by 41 ms on
   average, so playing it again may sound better." On screen it ends "…it may be 11…", so the correct tempo is never
   seen. The idea card offers only "Tempo wrong?" with no hint that 117 is the likely answer.
   *Fix:* when a dropped file has two likely tempos, ask before keeping it ("Is it about 74 or about 117 bpm?"), or put
   the other tempo on the idea card itself as a button ("Or 117 bpm?"). Don't call a take "loose" when its tempo is in
   doubt. Keep the status line to one short sentence and put the details on the card.

2. **The agent can leave a song part that is silent or nearly silent, and the window shows it as normal.**
   (`23-song-draft.png`, `25-section-click.png`)
   When asked for an intro, the agent added "intro" at 8 bars and 73.9 bpm (copied from idea C), with no chords,
   drums or bass. Afterwards the agent's attempts to set its tempo to 96 and give it drums failed ("the drums need a
   groove id…"). The intro that was kept is 4 bars of bass only, at 74 bpm, followed by idea B at 124 bpm. The draft
   banner said only "Your agent: new part "intro": 4 bars at 74 bpm · the parts now play in this order: …", and he
   pressed "Keep song changes" without knowing it has no drums or guitar.
   *Fix:* in the draft banner and on the timeline, say plainly what a new part is missing ("intro: bass only, no
   drums, no guitar"). Make a new part take the tempo of the part that follows it, not the one that happens to be
   selected.

3. **"Warmer, a bit crunchy" for the guitar produced nothing, and the window barely said so.** (`22-agent-kick.png`)
   Both tries with the crunch sound failed their check. All the window showed was one small yellow line in the Agents
   panel: "agent tried "amp-crunch": it did not pass the sound check, so nothing was added". The status line kept
   saying "Ask your agent for a sound, or add a block yourself." He would wait for a guitar card that never comes. (I am
   not judging the agent here; the agent tool would let a real agent try again. The point is what the window shows.)
   *Fix:* when an agent action fails, put it in the status line too ("Your agent's guitar sound didn't work out;
   nothing was changed"), and show the failure in the Blocks panel where the card would have appeared.

4. **The export message names a place where the file isn't.** (`28-export.png`)
   After Export the status line said: "The song is saved as a sound file: proj/projects/First jam.sj/exports/First
   jam.wav". The file was actually written to `proj/projects/First jam.sj/proj/projects/First jam.sj/exports/First
   jam.wav` (the folder part appears twice). This may be caused by my giving the runner a relative projects folder
   (`--projects proj`), so check it with a full path before treating it as an app bug. Either way, a relative path
   is no use to him, and there is no button to open the folder.
   *Fix:* build the export path from the project's full folder path; show the full path and add a "Show in Finder"
   button next to the message.

5. **When the project is opened again, the selected idea is out of view.** (`20-reopen-ideaC-hidden.png`)
   After the third idea, opening the project selects idea C ("Stopped: idea C", "Keep as new idea (K)" / "on top of
   idea C"), but its card is below the bottom of the Jam panel; only a thin orange line shows. The cards sit two per
   row although the panel has room for a third. Dragging in the panel did not scroll it. He sees "on top of idea C" and
   can't find idea C.
   *Fix:* scroll the selected idea into view when the project opens and whenever an idea is kept; fit three cards
   across when there is room.

## Full list

### Blockers

- **Dropped file read at the wrong tempo** (fix 1 above).

### Confusing

- **Silent or half-empty parts from the agent look like normal parts** (fix 2).
- **A failed agent sound is shown only in the Agents log** (fix 3).
- **The export path is wrong or unusable** (fix 4).
- **Selected idea hidden on reopen** (fix 5).
- **"Simpler" quietly removed a drum hit he had just put in.** In Drums I clicked the empty kick step on beat 1 of
  bar 1: "Idea A: 1 kick hit put in". Then "Simpler": "Idea A: drummer is now simpler", and that kick was gone
  (`11-drums-edited.png`, still gone after reopening in `31-reopen-drums.png`). "Busier" on a copy of the project
  kept the hand-placed kick (`33-after-busier.png`). *Fix:* never remove hits the person placed by hand, or say so
  ("Simpler also took out 1 hit you added").
- **The Drums grid and the Mixer disagree.** Idea A's grid shows hi-hat hits (`31-reopen-drums.png`). The Mixer for the
  same idea says "Not in this loop: Hi-hat, Toms, Keys, Lead" and has no Hi-hat row. Either the hi-hats don't sound
  or the Mixer is wrong. Earlier, the funk groove's grid showed a tom hit while Fill said "none" (`10-drums.png`).
  *Guess:* the ride is counted as "Cymbals" and the hi-hat row is a leftover from the groove.
- **The same K key does different things depending on whether something is playing.** While idea A loops the main
  button is "Keep on idea A (K)". After stopping or reopening it is "Keep as new idea (K)" with a small
  "on top of idea A" next to it (`06-kept.png` vs `29-reopen-jam.png`). The labels are honest, but he presses K
  without reading and gets the other result. *Fix:* keep one default (for example "new idea" unless he turned
  "on top" on), or say the result in the status line every time ("Kept as a new idea, B").
- **"Keep as" stays on Lead after a lead is kept.** After keeping the lead line, the Keep as picker still says
  "Lead" and the button says "Keep lead on idea B (K)" (`16-lead-kept.png`). His next rhythm part would be kept
  as lead. *Fix:* go back to Guitar after one lead is kept, or show the choice more boldly.
- **The kept lead's length is reported two ways.** I played 4 bars; it said "Added on top of idea B: 5 bars of lead.
  You played 5 bars and the idea is 4 bars long, so only the first 4 bars are used." (`16-lead-kept.png`).
  *Guess:* a trailing note counted as a fifth bar. Just say "4 bars of lead" when the extra is only a tail.
- **The Song tab's hint doesn't match what clicking does.** While playing, the hint says "Click a name to loop that
  part, or below it to jump." Clicking a name in the Order row ("2. Idea A") opens a menu (Move earlier, Move later,
  Play it twice here, Take out of the order) and does not loop (`25-section-click.png`). Looping works only by clicking
  the name above the timeline ("Looping idea A.", `27-loop-section.png`). There are two rows of the same names.
  *Fix:* say "Click a name on the timeline to loop it; click a name in Order to move it", or add "Loop this part" to
  the Order menu.
- **The ending the agent set isn't shown anywhere.** The agent set the ending to "fade". The draft banner didn't
  mention it and the timeline shows no ending (`23-song-draft.png`). He can't tell whether the song has an ending.
- **"Band plays" isn't remembered.** I set it to rock before the second idea ("The next idea you keep gets a rock
  band."). After reopening it said "funk" again (`29-reopen-jam.png`).
- **The top-bar Tempo control disappears once there is an idea.** Before the first idea it is a control ("Tempo = 96
  bpm"). Afterwards it is plain text "96 bpm · 4 bars" (`06-kept.png`). He can't set the practice drummer's speed for his
  next idea without stopping or deselecting, and nothing tells him how. *Fix:* keep the control and make clear
  whether it changes the selected idea or the next one.

### Polish

- The Undo message has two full stops: "Undone: Idea B: the lead part on top is taken off..".
- The "Tempo wrong?" popup reads "It was read as 96 bpm. Keep the same playing again at:" (`09-tempo-wrong.png`).
  "Keep it at:" is enough.
- The drummer choices for the dropped idea mix styles and run a word together: "funk 1 · neworleans 2 · rock 3 · funk
  4" (`19-dropped.png`). It should be "New Orleans 2", or offer only the "Band plays" style.
- The song header says "in G" although idea B is A major and idea C is C major (`27-loop-section.png`).
- Mixer rows appear and disappear depending on which idea is looping (Keys, Lead, Toms, Hi-hat come and go). Faders
  move under his hand between two clicks.
- On the Drums tab, the recorded funk groove has hits between the steps and both ride and hi-hat going at once
  (`10-drums.png`). "Click a step" is hard to follow when the steps aren't drawn as boxes.
- The status line holds very long messages (fix 1, and the "Kept 4 bars at 124 bpm…" line) that get cut off on the
  right.

## What worked well (don't undo these)

- First open (`01-first-open.png`): it is obvious what to do. "Switch on Listen (top bar) and play. Everything is
  remembered for three minutes; press K to keep the last phrase."
- The practice drummer's style and tempo: "The practice drummer now plays funk." / "…now plays at 96 bpm." (typed into
  the Tempo box).
- The keep message: "Kept 4 bars at 96 bpm in G major: Em | Am | D | G. You played it 2 times; this is pass 1, the
  cleanest." It tells him what was kept, in his own terms.
- Editing chords in the field: "Idea A: chords changed. The bass follows them."
- One-click drummer and bass choices with a clear status line each time; "your own" shows up after hand edits
  (`12-jam-after-drums.png`).
- The "Tempo wrong?" popup with half / two thirds / one and a half / twice, plus a box to type a tempo.
- The idea card's "You played guitar 4 bars / On top, 1 lead 4 bars [Take off]"; Take off and Undo both say what
  happened.
- Agent drafts: the yellow "Punch" card on Kick with DRAFT, Keep / Discard, "1 draft waiting for you…", and
  "Hear With blocks / Without" in the top bar (`22-agent-kick.png`).
- The song draft banner with "Hear the song / Keep song changes / Undo song changes" (`23-song-draft.png`).
- The Song tab's Order row and its menu: "Move later" answers "Idea A now comes later." The timeline shows each part's
  lanes, and "your playing" sits in the guitar and lead lanes.
- Export makes a full-length file: 77 s, stereo, 48 kHz.
- Reopening kept ideas, chords, drummer and bass choices, the kept block, the song order and the agent log
  (`29-reopen-jam.png`).

## What I could not check

- **Sound.** I heard nothing, so I can't say whether the funk drummer, the Punch block, the intro or the export sound
  right, or whether the hi-hats in the grid are audible.
- **Real guitar input.** All playing was the runner's stand-in (`play strum/riff/line`). I can't say whether the 74
  bpm reading of the dropped take would also happen with live playing.
- **Cmd+Z.** I used only the Undo button.
- **Scrolling the Jam panel.** The runner has no mouse wheel; a drag did not scroll, so I can't tell whether a
  newcomer could scroll down to idea C.
- **The export path.** The doubled folder may come from my relative `--projects` path (see fix 4).
- **Accepting or undoing the song draft.** I kept the one draft the agent left. I did not try "Undo song changes"
  or discarding a sound draft this round.

The project folder used is `docs/reviews/new-user-3/proj` (it holds the recordings and the exported wav).
