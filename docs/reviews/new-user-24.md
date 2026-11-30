# New-user review, round 24

**Would he turn tonight's ideas into a song with this?** Yes. In a fresh project ("Tonight") he went from an empty
window to an exported 0:37 song with a typed mixer level, new chords and an organ part. "Record it again" is now
safe: a clear orange strip, a way out with Escape or Cancel, and one Keep button that says what it does. The new
weak spot is the part panel's Chords field. It is folded away, and when he clicks it and types, his chords get
added to the end of the old ones. Typing "Em C G D" without bars puts all four chords in bar 1.

Stand-in player, sound off, one scratch folder (demos copied once, deleted at the end). Pictures are in `new-user-24/`.

## The five things that slow him down most

1. **The part panel's Chords field is hard to find and adds to the old chords instead of replacing them**
   (`e1-part.png`, `e2-fold.png`, `e4-chords.png`, `e7-export.png`). In an idea he had played, the panel's
   Length/Tempo row has no Chords field. The field is inside the closed fold "From your playing: chords, drummer,
   bass and tempo". He opened the fold, clicked the field and typed "Em C G D". The cursor was at the end, so the
   field read `Em | Am | D | GEm C G D`. When he clicked away he got: ""GEm" is not a chord I can read, so the chords
   did not change." (That message and the "Put the old chords back" button are good.) He then cleared the field and
   typed `Em C G D` again. This time it said "Idea A: chords changed. The bass follows them." But on the Song
   timeline, all four names sit under bar 1 ("Em C G D") and bars 2 to 4 have no chord names. In the same panel,
   "Add a chord" puts "G Em C D" one chord per bar. *Change:* put Chords on the Length/Tempo row, as the round
   notes say (or open the fold for parts he played). Select the whole field on the first click, as the Mixer level
   boxes already do. When the number of space-separated chords equals the number of bars, give each chord its own
   bar.
2. **After the first idea, the cards don't say he played anything** (`f1-four-ideas.png`, `f2-own-tempo.png`).
   Idea A's card has "You played guitar 4 bars". Ideas B, C, D and E (each one a phrase he played and kept) have no
   "You played" row. Their cards list only chords, drummer, bass and tempo guesses. The Song timeline shows "your
   playing" in B, and get_song lists take t4 there, so nothing is lost. But the card makes him think the app turned
   his riff into band chords and threw his playing away. *Change:* show "You played guitar 4 bars" on every idea
   card that has a take.
3. **The top bar moves when a part starts looping** (`a2-chorus-loop.png`). The Song timeline now holds still:
   clicking "chorus", "chorus" again and then "bridge" in Rise took 12, 5 and 7 ms, and no part name moved. But the
   top bar's "Song" becomes "Looping chorus", which pushes Tempo, Listen, Sound, Panels and Layout about 59 points
   to the right (Listen moved from x 629 to 688 in Rise, and from 598 to 654 in Tonight). Looping a part and then
   reaching for Listen is a common pair of clicks. *Change:* give that label a fixed width (cut off long part names
   with "..."), or put it after Layout.
4. **Redo says the opposite of what it did.** He changed the keys from Electric piano to Organ, pressed Undo
   ("Undone: the sound of the keys in Idea A (back to electric piano).") and then Redo. Redo said: "Redone: the
   sound of the keys in Idea A (back to electric piano)." get_song shows `keys: organ`, so Redo worked but the
   message names the wrong sound. *Change:* for Redo, give the new sound: "Redone: the keys in Idea A play organ
   again."
5. **Card headings still slide under the tape after the third keep** (`f1-four-ideas.png`, `f2-own-tempo.png`).
   After keeping E, its heading shows, but C's and D's headings (with Loop/Open/Discard) are half under the tape.
   After keeping D, a hint box from the tape ("What you played, newest on the right...") covered idea A's card. The
   pointer was left over the tape because the Keep row got taller (the "or:" buttons appeared) and pushed the tape
   down under it. *Change:* scroll so the new card is the first one in full view, and keep the Keep row the same
   height whether or not the "or:" buttons show.

Smaller things:
- **Keeping can take more than a second.** A melody on top of A, with the loop stopped: 1734 ms. Own-tempo keeps:
  1073 ms (loop stopped) and 1111 ms (loop playing). Keeping chords as a new idea took 706 to 712 ms.
- **A typed Mixer level gives no message.** One click selects the box (good), and typing "-2" and Enter made Guitar
  "-2.0 dB", but the status line stayed empty. Double-clicking the box and typing did nothing. Whether Undo takes the
  level back: not tested.
- **The orange "Recording again" strip pushes the Jam panel down 31 points.** The Keep button moves from y 94 to 125
  just as he reaches for it. It is clear, but it jumps.
- **The own-tempo card's "96 bpm" chip** (the loop's tempo) still looks like the two guesses beside it: "Tempo wrong?
  maybe 60 bpm 239 bpm 96 bpm".
- **In the default layout the Mixer's Voice row is cut off at the bottom** (all pictures). He has to scroll to see it.

## Round 23's items

| Item | Now |
|---|---|
| "or: as a new idea" overwrote the take during Record it again | **FIXED**. While it waits, the "or:" buttons are gone and Keep reads "Keep as the new take (K)" (`c1-recording-again.png`) |
| No way out of Record it again | **FIXED**. Strip: "RECORDING AGAIN Play your guitar for idea A and press K: it replaces the old take. Cancel (Esc)". Escape and Cancel both said "Not recording it again: the old take stays." The loop keeps playing |
| Arranging row pushed the timeline down | **FIXED** on the timeline. When nothing loops, the row holds "Click a part's name to loop it: Repeat, Move and Take out then show here." The top bar now shifts instead (#3) |
| Own-tempo message 55 words, cut off | **PARTLY**. Now 38 words and fits: "New idea E: kept 4 bars at 120 bpm in E minor. That is your own tempo (the loop is 96). Press Loop on its card to hear it with the band. Meant it on top of idea A? Undo, then K." |
| Card headings hidden after the third keep | **NOT FIXED** (#5) |
| Take editor said "Undo (bottom right...)" | **FIXED**: "Undo (top left, or Cmd+Z) takes the last one back." (`c1-take-editor.png`) |
| Tempo box clamps silently | **FIXED**: typing 300 gave "The practice drummer now plays at 240 bpm (240 is the fastest)." |
| Badly typed chords gave no answer | **FIXED**: status line and a line under the field, plus "Put the old chords back" |
| Redo switched the loop | not re-tested the same way. Redo of a sound change left the loop alone |

## Record it again (Tonight, idea A, take t1)

Each attempt started from the take editor (`take a t1`), then Record it again.

| Step | ms | What he saw |
|---|---|---|
| Record it again | 7 | Orange strip, loop of A starts, "Keep as the new take (K)" (`c1-recording-again.png`) |
| Escape | – | "Not recording it again: the old take stays." Strip gone, loop still playing |
| Record it again, then Cancel (Esc) button | 9 / 9 | same message |
| Record it again, strum, Keep as the new take (K) | 9 / 507 | "Recorded your guitar in idea A again: 4 bars. Undo brings the old take back." Take t5 replaced t1 (`c2-kept.png`) |
| Undo | 63 | "Undone: the guitar you just kept. The old take is back." get_song showed t1 again |

At every moment it was clear what K would do: the strip and the Keep button both say "replaces the old take".

## The evening and every timed click (ms)

| Step | Click | ms | What he saw |
|---|---|---|---|
| 1 | New project / Create | 3 / 41 | empty project opens on the Jam tab (`b3-new.png`) |
| 2 | Tempo box: 300, then 96 | – | clamp message, then "The practice drummer now plays at 96 bpm." |
| 3 | 1. Listen / 2. Play with a drummer | 9 / 7 | the practice drummer starts |
| 4 | Keep as new idea (K), strum | 706 | "New idea A: kept 4 bars at 96 bpm in G major." |
| 5 | Keep (K), melody, loop stopped | 1734 | "Your melody went on top of idea A as a lead: 4 bars. Meant a new idea? Undo, then K." |
| 6 | or: as a new idea, riff | 712 | "New idea B: kept 4 bars at 96 bpm in D major…" (card lacks "You played", #2) |
| 7 | Record it again tests | 7–507 | table above |
| 8 | Song: "Idea B" name | 8 | idea B loops, the arranging row fills in |
| 9 | Repeat it / Move earlier | 381 / 210 | "Idea B now plays twice…", "…comes earlier." Order B A B (`d2-arranged.png`) |
| 10 | where idea A's name had been | – | hit B (the parts had moved under him): "Playing the song on through." |
| 11 | Mixer Guitar box, type -2, Enter | – | box reads -2.0 dB, no message (`d3-mixer-click.png`) |
| 12 | double-click "Idea A" | – | part panel opens, looping (`e1-part.png`) |
| 13 | Chords field: type, Enter | – | appended, then error; after clearing: "chords changed" (#1) |
| 14 | + Add a part / Keys | 5 / 109 | "Idea A: a keys part holds the chords." |
| 15 | Sound menu: Organ | 138 | "Idea A: the keys part is now played on organ." |
| 16 | Undo / Redo | 108 / 78 | Redo's wording is wrong (#4) |
| 17 | Back to the song / Export | 6 / 219 | "The song is saved as "Tonight.wav" (0:37). "Show the file" opens its folder…" (`e7-export.png`) |
| 18 | Keep (K) at 120 over the 96 loop | 1111 | own-tempo message, idea E (`f2-own-tempo.png`) |

Rise demo, Song tab: chorus name 12 ms (loops), chorus again 5 ms (plays on), bridge 7 ms (loops). Nothing on the
timeline moved; the top bar did (#3).

## What worked well (keep it)

The Record it again strip, Escape and Cancel, and its single Keep label; Mixer boxes that select everything on one
click and take a plain "-2"; the chord error message with "Put the old chords back"; the tempo clamp message; the
fixed arranging row on the Song timeline; every arranging click and Undo under 0.4 s; Export in 0.2 s.

**Not tested:** sound itself, real guitar input, Cmd+Z, agent-made sounds, Undo of a Mixer level, dragging parts,
and reopening the project after the evening.
