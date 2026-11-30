# New-user review, round 23

**Would he turn tonight's ideas into a song with this?** Yes. In a fresh project ("Night") he went from an empty
window to an exported 0:47 song in about a dozen clicks, and no click took longer than 0.9 s. Undo now survives
closing the window, and a phrase played off the loop's tempo keeps its own tempo. The new "Record it again" is
the weak spot: while it waits for his playing, the Keep row still offers "or: as a new idea", and pressing that
replaced his old take instead of making a new idea.

Stand-in player, sound off, one scratch folder (deleted). No demo copies (2.5 GB free): all tests ran in my own
projects "Evening" and "Night". Pictures are in `new-user-23/`.

## The five things that slow him down most

1. **While "Record it again" waits, "or: as a new idea" overwrites the take** (`r2-record-again.png`,
   Night). He opened idea A's take, pressed Record it again, played a strum, and then pressed the button that
   reads "or: as a new idea". The status line said "Recorded your guitar in idea A again: 4 bars." get_song showed
   that A's guitar was now a new take, and no idea D was made. The Keep row still says "chords: a new idea · a
   melody: on top of idea A" and offers "or: chords on top of idea A too" next to "Keep (K)". So the screen
   promises three different outcomes, but every one of them replaces the take. Undo does bring the take back.
   *Change:* while a take waits to be recorded again, make the Keep row say only "Keep (K): replaces your guitar
   in idea A" and add a "Cancel" chip. Hide or grey out the two "or:" buttons, or make them do what they say and
   end the re-record.
2. **There is no way out of "Record it again" except pressing K.** Escape did nothing (the status line and the
   loop stayed the same). The take editor closes when he presses the button, so the only sign of the mode is
   the status line, which the next message replaces. If he changes his mind, the next phrase he keeps, maybe an
   hour later, silently replaces that take. I didn't check whether the mode ends some other way, for example by
   stopping playback. *Change:* show a tag over the tape, "Recording idea A's guitar again · Cancel", while the
   mode is on. Make Escape and Stop end it.
3. **The arranging row pushes the timeline down, so a second click hits a button** (`n3-arranged.png`). He
   clicked "Idea B" and then Repeat it. Then he clicked where "Idea A" had been a moment before. The row
   "Idea B: Repeat it / Move earlier / Move later / Take out of the song / Open it" had appeared above the
   timeline and moved every part name down about 21 points. His click landed on Move earlier, and the status
   line said "Idea B now comes earlier." He changed the song without meaning to. The message told him, so Undo
   could fix it, but he has to notice. *Change:* keep room for the row at all times (empty while nothing is
   selected), or show it as a small bar over the selected part instead of above the timeline.
4. **The own-tempo message is 55 words and gets cut off** (`o1-110over130.png`). "New idea B: kept 4 bars at 110
   bpm in G major. You played at about 110 bpm, not the loop's 130, so it has its own tempo ("130 bpm" on its
   card puts it at the loop's). Press Loop on its card to hear it with the band. Meant it on top of idea A?
   Undo, then K." The status line ends at "...with the band. Me…". On the card, the "130 bpm" chip sits in the
   "Tempo wrong? maybe 55 bpm 220 bpm 130 bpm" row and looks the same as the two half- and double-tempo guesses.
   *Change:* message: "New idea B: 4 bars at 110, your own tempo (the loop is 130)." On the card, set it apart:
   "Tempo wrong? maybe 55 · 220 | Match the loop: 130".
5. **After the third keep, the first cards lose their headings** (`n1-four-keeps.png`). After K on idea C, the
   list scrolled so that C's heading shows, which is better than round 22. But A and B now start at "Chords", so
   their names and their Loop/Open/Discard buttons are hidden under the tape. *Change:* scroll so that the new
   card is at the top of the list instead of the bottom, or collapse older cards to one line.

Smaller things:
- **The take editor points to the wrong place for Undo:** "Undo (bottom right, or Cmd+Z) takes the last one back"
  (`r1-take-editor.png`). Undo is the arrow at the top left.
- **The tempo box clamps silently.** Double-clicking the tempo box and typing "130" made it read "117130", and the
  drummer jumped to 240 with no message. Only the next keep's text ("not the drummer's 240") showed it. Clicking
  once, deleting the old number and typing 96 worked: "The practice drummer now plays at 96 bpm." *Change:*
  select the whole number on the first click, and say "240 is the fastest" when it clamps.
- **Badly typed chords give no answer.** With "Em | Am | D | GEm | C | D | G" in a card's Chords field, Enter did
  nothing: no change and no message. (The runner's Cmd+A may not select all, which is how the text got appended.)
- **Redo after reopening switched the loop** from idea A to idea B; he didn't ask for that.

## Round 22's items

| Item | Now |
|---|---|
| One chord change took two Undos | **FIXED** (idea card). One Enter: "Idea A: chords changed. The bass follows them." One Undo: "Undone: the chord change in idea A." and the field went back to `Em \| Am \| D \| G` (61 ms). The next Undo went on to the previous change. Not re-tested in the part panel's Chords field |
| A take listed twice, Take off removed both | **FIXED** as far as tested. Idea A repeated in the song, opened with Open it: "Your takes (1)". Not checked in the Sunday demo |
| 110 over a 130 loop kept "at 130 bpm" | **FIXED**. "New idea B: kept 4 bars at 110 bpm…", B's card says 110 bpm and offers a 130 chip (wording: #4) |
| Card headings hidden under the tape after a keep | **PARTLY**. The new card's heading shows; the older cards' headings are now hidden (#5) |
| Undo history lost on reopening | **FIXED** (below) |
| Repeat it 5 s in the Sunday demo | not re-tested (no demo copy). In fresh projects: 508 ms and 320 ms |
| Keep hint is 24 words | **NOT FIXED**. Same text; the new own-tempo text is longer (#4) |
| Keep label changes | **NOT FIXED** (smaller things) |
| Drums ⏵ pushes the Mixer rows away, Mixer numbers | numbers **NOT FIXED**; Drums ⏵ not re-tested |

## Undo after reopening ("Evening")

Before closing: idea A (strum at 130) and idea B (strum at 110 over A). Then three arranging changes: Repeat
it on A (508 ms), Move later (82 ms), Move later (232 ms). The order was B A A. I ended the run and reopened
with `--session`. The song showed B A A (`u2-reopened.png`). Then:

| Click | ms | Message | Screen |
|---|---|---|---|
| Undo | – | "Undone: moving Idea A later." | A B A (`u3-undo1.png`) |
| Undo | 72 | "Undone: moving Idea A later." | A A B |
| Undo | 60 | "Undone: repeating Idea A." | A B, "2 parts" |
| Undo | 65 | "Undone: the new idea B." | B's card and part gone, 1 idea |
| Redo | 59 | "Redone: the new idea B." | B back, but now B loops (smaller things) |

Every step named what it took back, and the screen matched (the two identical lines read like an echo).

## Record it again ("Evening", idea A, take t2)

The take editor (`r1-take-editor.png`) has Copy to another part / Record it again / Take off. Record it again
(12 ms) closed the editor, looped idea A with Listen on, and said "Looping idea A. Play your guitar again and
press K: it replaces the old take (Undo brings it back)." He played a riff and pressed K: "Recorded your guitar
in idea A again: 4 bars. Undo brings the old take back." (`r3-replaced.png`). get_song showed take t5 in place
of t2. Undo (50 ms): "Undone: the guitar you just kept. The old take is back." get_song showed t2 again. So it's
clear which take was replaced, and Undo works. The problems are what happens before K (#1, #2).

## The evening: fresh project to exported song ("Night", every timed click)

| Step | Click | ms (shown) | What he saw |
|---|---|---|---|
| 1 | New project | 62 | name field |
| 2 | Create | 63 | "Opened 'Night'. Your agent now works on this project too." |
| 3 | Tempo box, type 96, Enter | – | "The practice drummer now plays at 96 bpm." |
| 4 | 1. Listen | 2 | "Listening to the stand-in player." |
| 5 | 2. Play with a drummer | 5 | "rock at 96 bpm" plays |
| 6 | Keep as new idea (K), strum | 748 (747) | "New idea A: kept 4 bars at 96 bpm in G major." |
| 7 | Keep (K), line over A | 550 (484) | lead on top of A, the 24-word hint |
| 8 | Keep (K), sloppy strum | 492 (371) | "New idea B: … in E minor. Press Loop on its card…" |
| 9 | or: as a new idea, riff | 872 (564) | "New idea C: kept 4 bars at 96 bpm in D major." (`n1-four-keeps.png`) |
| 10 | Song tab | – | A B C, lead under A, "0:30 · 3 parts" |
| 11 | part name "Idea B" | 6 | "Looping idea B. Press Space to hear it." |
| 12 | Repeat it | 320 (37) | "Idea B now plays twice in a row here." |
| 13 | where "Idea A" was | 104 (40) | hit Move earlier: "Idea B now comes earlier." (#3) |
| 14 | Move later | 74 (42) | "Idea B now comes later." A B B C, 0:40 (`n3-arranged.png`) |
| 15 | Export | 268 | "The song is saved as "Night.wav" (0:47). "Show the file" opens its folder. The last 7 seconds are the final notes ringing out." |
| 16 | take a t1, Record it again | 12 | looping A, waiting for K |
| 17 | Escape | – | nothing changes (#2) |
| 18 | or: as a new idea, strum | 545 (435) | replaced A's guitar instead (#1) |

With the stand-in's playing, the evening took well under 15 minutes; nothing needed an agent.

## What worked well (keep it)

Undo and Redo after reopening (each timed one under 0.1 s, each named its step); the own-tempo keep (the card
says 110 and the drummer follows it); "Your takes (1)"; the Record it again messages and its Undo; the card notes
on the tempo row (`n1-four-keeps.png`).

**Not tested:** sound itself, real guitar input, Cmd+Z, the demos (no copy, to save disk), the part panel's Chords field,
dragging parts on the timeline, and the Mixer's Drums ⏵.
