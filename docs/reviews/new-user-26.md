# Round 26: simulated first-time user

**Would he turn tonight's ideas into a song with this?** Yes. He went from Start jamming to an exported song
(0:37) in about 15 minutes. Keeping ideas, the idea list and the Mixer were smooth and nothing moved under the
pointer. Typed chords are where he still gets stuck: `.` is refused everywhere, `%` without bar lines gets a
wrong reason, and the field keeps refused text.

Pictures are in `docs/reviews/new-user-26/`.

## Round 25's items

| Item | Now |
|---|---|
| Bar lines ignored in Add a chord | FIXED. `C \| G Am \| F` puts G and Am half a bar each in bar 2, replaces the notes under them, and the message matches (i1-bars) |
| More chords than bars accepted silently | FIXED but wordy. "Idea A is 4 bars long, so only the first 4 chords play. To hear all 8, make it 8 bars (Length, in its part panel)." The status line cuts off at "in its pa…" (e1-eight-on-four). Fewer chords: "They repeat over its 4 bars, so the last bar plays C." Clear |
| Cards jumping when one loops | FIXED. List rows stay within 1 pt while you loop, click and keep (d1-clickC, d2-keep-while-loop) |
| Mixer level not undoable | FIXED. Drag, typed level, M and S each undo and redo one step, and the faders agree (n1-mixer) |
| Undo takes back the wrong thing | PARTLY. After a refused chord entry (nothing changed), Undo took back the earlier keys part: "Undone: the keys change in idea A". Correct by the history, but he expected to undo what he just typed |
| Top bar shifts on the first keep | FIXED. Tempo and Listen stay put (b0-before, b1-first-keep). Only the Keep button moves 17 pt when its label shortens |
| Strum at 90 kept at 117 | FIXED. "That is your own tempo (the loop is 117)." The card offers "Match the loop: 117" |

## The five things that slow him down most

1. **`.` (let it ring) is refused everywhere.** In the roll: "'.' in chords is not a chord name" (m2). In the
   part's Chords field: "\".\" is not a chord I can read". The brief and the guide promise it works, so he copies
   `Em . Am .` and gets an error. *Change:* accept `.` in both fields, or stop advertising it.
2. **`%` without bar lines gets a wrong reason.** `C G % Am` in the roll is refused with "% repeats the bar
   before, so it cannot come first", but it is not first. Meanwhile the part's Chords field accepts the same text
   and shows "C \| % \| G \| Am". *Change:* treat space-separated chords as one bar each, as the Chords field does.
   Use one parser for both fields.
3. **A refused entry keeps its text, and new typing is added to it.** After one refusal the field read
   "C % G .C G Am F Dm Em" (i3-toomany), so every later try fails too. *Change:* select all text on refusal (or
   on focus) so typing replaces it.
4. **The insert line stays at the end after an entry.** After the keys chords went in, the roll said "goes in at
   bar 4, beat 4" (x1-keys-roll). The next entry, on the bass, became "Am (the part ends after bar 4, so the
   last 5 did not fit) put in on the bass… The bass now play written notes" (l3). He meant bar 1. *Change:* put
   the line back to bar 1 after a whole-bar entry (or after Undo), and if most chords don't fit, refuse instead
   of putting in one. Grammar: "The bass now plays", "The bass follows them".
5. **Messages too long for the status line, and studio words in it.** The more-chords message is cut off. It
   also tells him to use "Length, in its part panel" when he is already in the part panel. The Mixer says
   "Guitar is now -14.0 dB (it was -4.0)", but AGENTS.md says no dB in the status line. Undo and Redo in the
   Mixer don't say the value they went back to. Drummer chips read "rock, sparse, 100 bpm take" ("take"?).
   *Change:* "Guitar is quieter now. Undo puts it back."; "Make it 8 bars with Length above."; show the
   full message on hover or wrap the status line.

Smaller: typing -3 in the Bass box gives its message while he is still typing (one Undo step per keystroke?).
"The single drums are at the end of the Mixer" is right and nothing moved, but they are below the visible rows,
so he has to scroll. The roll's Add a chord field tooltip covers the Drummer chips. "Your takes" view: Take off
(180,378) sits where Add a chord is in the notes view, so one mis-click removes a take (Undo brings it back).

## Many ideas (six kept: 117, 117, 90, 140, 100, 100)

The list is calm. One line per idea, Loop at the right of each row, and the chosen card beside it. Loop B to E
each took 11–14 ms. Clicking a name took 5–11 ms and showed its card. Keeping F while E looped added a row and
moved nothing. The 140 and 100 ideas kept their own tempos, and their cards offered the loop's tempo.

## Typed chords: what he typed, saw and heard

| Typed | Where | Result |
|---|---|---|
| `C \| G Am \| F` | roll, bar 1 | bar 1 C, bar 2 G + Am, bar 3 F, bar 4 unchanged. Matches |
| `Em \| Am \| C D \| Em` | keys roll | four bars, C and D half a bar each, the chords field follows. Matches (x1-keys-roll) |
| `C \| % \| G \| %` | roll | C C G G. Matches |
| `C % G .` / `C G % Am` | roll | refused, wrong reason (item 2) |
| `Em . Am .` | roll, Chords field | refused (item 1) |
| `C % G Am` | Chords field | accepted as "C \| % \| G \| Am" |
| 8 chords on 4 bars | card | only 4 play, said so. The card row still lists all 8, so the card and the sound differ |
| `Am F C G Em` | part Chords | 5 on 4, said so, but "make it 5 bars" suggests a length the Length buttons don't offer |
| fewer chords | card | "they repeat", last bar named. Good |

## Mixer

Drag Guitar 78 pt (10 dB), type -3 for Bass, M Guitar, S Bass, then Undo ×4 (4–11 ms each) and Redo ×2
(5–11 ms). Each step undid exactly one change, in reverse order, and the faders and boxes matched the
messages. Solo offers "Hear everything", which is good. Opening the drums (207 ms) moved nothing.

## The evening: every timed click

| # | Click | Time | What he saw |
|---|---|---|---|
| 1 | Start jamming | 44 ms | "Opened 'Jam on Monday 2'…" |
| 2 | Tempo box, typed 96 | – | didn't take; the drummer stayed at 117 |
| 3 | 1. Listen | 11 ms | |
| 4 | 2. Play with a drummer | 5 ms | |
| 5 | 3. Keep it (K) | 849 ms | "New idea A: kept 4 bars at 96 bpm… the drummer follows it." Good |
| 6 | K over idea A | – | "Your melody went on top of idea A as a lead… Meant a new idea? Undo, then K." Clear |
| 7 | or: as a new idea | 628 ms | "New idea B: kept 4 bars at 96 bpm in E minor." |
| 8 | Song tab, click idea B | 8 ms | Repeat it / Move earlier / Move later / Take out / Open it |
| 9 | Repeat it | 345 ms | B twice |
| 10 | Move earlier | 250 ms | "Idea B now comes earlier." B A B |
| 11 | Open it | 12 ms | part panel under the song, looping |
| 12 | + Add a part | 9 ms | menu Guitar / Keys / Lead |
| 13 | Keys | ~150 ms | Keys · Electric piano, held chords |
| 14 | Keys (roll) | 3 ms | |
| 15 | Add a chord `Em \| Am \| C D \| Em` | – | in, as typed |
| 16 | Add a chord `Em . Am .` | – | refused (item 1) |
| 17 | Export | 226 ms | "saved as "Jam on Monday 2.wav" (0:37)… last 7 seconds are the final notes ringing out." |

Nothing made him wait longer than a second. The keeps (0.6–0.85 s) are the slowest steps and feel fine. He
guessed twice: the Tempo box (did 96 take?) and what `.` means.
