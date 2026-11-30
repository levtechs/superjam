# New-user review, round 25

**Would he turn tonight's ideas into a song with this?** Yes. In a fresh project ("Evening") he got from an empty
window to an exported 0:37 song in about a dozen clicks. Every click took less than 0.6 s, and the chords he typed
landed one per bar. Round 24's chord problems are gone from the idea card and the part panel. The new weak spot is
the piano roll's "Add a chord". It ignores the `|` bar lines, and it lays new notes over the old ones, so the name
on the bar and the notes underneath stop matching. With five ideas, the cards still jump under the pointer each
time he presses Loop.

Stand-in player, sound off. I used one scratch folder (demos copied once, deleted at the end). Pictures are in
`new-user-25/`.

## The five things that slow him down most

1. **"Add a chord" ignores bar lines and stacks notes on top of the old ones** (`g2-addchord.png`,
   `g3-addchord-bars.png`). On the keys of an 8-bar idea A he typed `G Em C D`. That went in fine, one chord per bar
   (bars 1 to 4), and the keys switched to "Your written notes". Then he put the orange line back at bar 1 and typed
   `C | G Am | F | F`. The status said "C G Am F F put in on the keys. The part's chords are now C | G | Am | F | F |
   F | C G | G". So the `|` bar lines were ignored: G and Am each got a bar of their own, and the fifth chord
   spilled into bar 5. Also, the old G Em C D notes stayed under the new ones. Bar 1 now reads "C", but it holds a
   C chord and a G chord at once. The Chords field on the same panel gets the `|` right (`Am | F | C G | G` put C
   and G together in bar 3). *Change:* read `|` in "Add a chord" the same way the Chords field does. When a chord
   goes into a bar, replace that bar's keys notes instead of adding to them.
2. **More chords than bars are taken without a word, and half of them never play** (`e4-song-8chords.png`). On
   idea A's card (4 bars) he typed `C G Am F C G F F`. The status said "the chords are now C | G | Am | F | C | G |
   F | F. The bass follows them." But the Song timeline shows only C G Am F under idea A, and the card still says
   "4 bars". The last four chords are stored but never heard. Typing three chords (`C G Am`) for 4 bars was
   accepted too, and bar 4 is left with no chord name. *Change:* when the count doesn't fit, say so and offer the
   fix: "Idea A is 4 bars, so only C G Am F play. Make it 8 bars?" with a button. For fewer chords, say which bar
   is left without one.
3. **Idea cards still move under the pointer** (`c3-five.png`, `d1-loopB.png`, `d4-detailsA.png`). With five
   ideas the cards fit with no scrolling (good). But when the song plays, the cards start at y 218. As soon as any
   idea loops, they all start at y 241. Pressing Loop on a one-line card opens it and moves it: B's Loop was at
   (693, 218) and B's heading moved to y 242. C's card jumped from y 447 to y 302 when he looped it. The cards sit
   in two columns, so an open card leaves a tall empty space beside it (`d1-loopB.png`). Opening A's Details by
   hand pushed the looping card E half out of view (`d4-detailsA.png`). *Change:* keep every card's heading where
   it is when a card opens. Use one column, or open the details in a fixed spot beside the list. Give the area
   above the cards the same height whether or not something loops.
4. **A typed Mixer level gives no message and can't be undone, and Undo takes back something else**. In
   "Evening" he typed `-3` and Enter in Guitar's box. The box read "-3.0 dB" and the status line didn't change.
   He pressed Undo to try it. Undo kept the level at -3.0 dB and instead took back his organ sound: "Undone: the
   sound of the keys in Idea A (back to electric piano)." The song he exported then had the electric piano, which
   he never asked for. *Change:* say "Guitar is now -3 dB (it was -4)." and make Undo take back the level.
5. **A strum played slower than the loop is kept at the loop's tempo with an odd bar count**. While idea A looped
   at 117 he strummed at 90. K said "New idea C: kept 5 bars at 117 bpm in G major." He played 4 bars at 90. With
   five ideas the card is only one line, so "Tempo wrong?" is hidden. The chords read `Em | Em C . . | C . . G | G
   | D`, and the dots mean nothing to him. Ideas D (140) and E (100) were recognised as his own tempo. *Change:*
   offer "Your own tempo: 90?" in the keep message when the bar count comes out odd. Show the chords on one-line
   cards without the dots ("Em | Em C | C G | G | D").

Smaller things:
- **Wrong word in the part panel:** typing chords in the part panel's Chords field said "The bass and keys follow
  them." Idea A had no keys part (get_song lists only drums, bass and his take). This happened in both projects.
- **His own take keeps the old chords** (a guess; I can't hear it). After typing new chords for a played idea, the
  bass follows them but his recorded guitar still plays what he played. The message could say "Your guitar stays
  as you played it."
- **The top bar still jumps once, on the first keep** (`b1-new.png` vs `c1-ideaA.png`). With only the practice
  drummer, Listen is at x 576. After idea A is kept, "Looping idea A" appears and the tempo box turns into
  "117 bpm" text, and Listen moves to x 726. Between "Song" and "Looping …" it now holds still.
- **Clicking the same spot twice on the Song tab** after "Move earlier" hit the other part ("Looping idea A"), as
  in round 24. The arranging row is fine. The parts move because that is what he asked for.
- **Keeps take 0.5 to 0.9 s** (A 514 ms, B 704, C 844, D 851, E 872). That's better than round 24's 1.7 s.

## Round 24's items

| Item | Now |
|---|---|
| Part panel's Chords field hidden in a fold, typing appended | **FIXED**. Chords is on the Length/Tempo row (`f1-part.png`). One click selects it, and typing `Am F C G` replaced the old chords exactly |
| `Em C G D` all landed in bar 1 | **FIXED** on the card and in the part panel: "the chords are now Em \| C \| G \| D", one per bar on the timeline. "Add a chord" has a new problem with `\|` (#1) |
| Cards missing "You played" | **FIXED**. Every open card shows "You played guitar 4 bars". One-line cards show only chords, which is fine |
| Top bar shifts when a part loops | **FIXED** between "Song" and "Looping idea B": Tempo stays at x 657, Listen at x 726. It still shifts once, on the very first keep (smaller things) |
| Redo named the old sound | **FIXED**: "Redone: the sound of the keys in Idea A." It's correct but doesn't name the sound; "…plays organ again" would be clearer |

## Many ideas ("Tonight", five ideas at 117, 117, 117, 140, 100)

All five cards fit on screen without scrolling (`c3-five.png`). Only the looping card is open; the others are one
line with Loop, Open, Discard, Details and their chords. Each card's Loop worked on the first click: B 19 ms, C 19,
D 29, E 10, A 11. Each time, the status line said "Looping Idea C. Press Looping to play the song on through." The
Details button opened A in 15 ms. "Match the loop: 117" showed on own-tempo idea E. What hurts is the moving cards
(#3).

## Typed chords: what he typed vs. what he got

| Where | Typed | Result |
|---|---|---|
| Card A (4 bars) | `C G Am F` | C \| G \| Am \| F, matches |
| Card A | `C \| G \| Am F \| F` | matches |
| Card A | `Em D` / `C G Am` | 2 or 3 bars filled, the rest have no name and no warning |
| Card A | `C G Am F C G F F` | 8 stored, only 4 play (#2) |
| Card A | `Cmaj7 G/B Am7 Fsus2` | matches |
| Card A | `C G Am Q` | ""Q" is not a chord I can read, so the chords did not change." Good |
| Part panel A | `Am F C G`, then `Am \| F \| C G \| G` | match; Length 8 then repeats them (`f3-len8.png`) |
| Add a chord (keys) | `G Em C D` at bar 1 | one per bar, matches (`g2-addchord.png`) |
| Add a chord (keys) | `C \| G Am \| F \| F` at bar 1 | `\|` ignored, notes stacked over the old ones (#1). Undo (86 ms) took it back |

## The evening ("Evening", fresh project) and every timed click (ms)

| Step | Click | ms | What he saw |
|---|---|---|---|
| 1 | New project, name, Create | 40 | "Opened 'Evening'…" |
| 2 | Tempo box: 96, Enter | – | "The practice drummer now plays at 96 bpm." |
| 3 | 1. Listen / 2. Play with a drummer | 9 / 6 | the drummer starts |
| 4 | Keep as new idea (K), strum | 552 | "New idea A: kept 4 bars at 96 bpm in G major." |
| 5 | Keep (K), riff | 452 | "New idea B: kept 4 bars at 96 bpm in D major…" |
| 6 | Song: "Idea B" name | 10 | "Looping idea B. Press Space to hear it." |
| 7 | Repeat it / Move earlier | 244 / 195 | order B A B (`h3-arranged.png`) |
| 8 | same spot again | 4 | hit idea A: "Looping idea A" |
| 9 | double-click "Idea A", Chords `Em C G D` | – | "…the chords are now Em \| C \| G \| D. The bass and keys follow them." (there are no keys) |
| 10 | + Add a part / Keys | 9 / 133 | "Idea A: a keys part holds the chords." |
| 11 | Sound: Organ | 131 | "Idea A: the keys part is now played on organ." |
| 12 | Undo / Redo | 85 / 84 | Undo names electric piano; Redo: "Redone: the sound of the keys in Idea A." |
| 13 | Back to the song | 7 | song view |
| 14 | Mixer Guitar box, `-3`, Enter | – | box reads -3.0 dB, no message |
| 15 | Undo | 83 | took back the organ instead of the level (#4) |
| 16 | Export | 223 | "The song is saved as "Evening.wav" (0:37). "Show the file" opens its folder…" (`h4-export.png`) |

In "Tonight": the keeps were 514, 704, 844, 851 and 872 ms. + Add a part / Keys took 10 / 206 ms, and Length 8
took 481 ms.

## What worked well (keep it)

One-click selection in the Chords fields. Chords typed with spaces go one per bar. "Q is not a chord" leaves the
old chords alone. Five ideas fit on one screen. The Song/Looping label holds still. Every arranging click and
every Undo is under 0.25 s. Export takes 0.2 s and has a "Show the file" button.

**Not tested:** sound itself, real guitar input, Cmd+Z, agent-made sounds, dragging parts, reopening after the
evening (reopening between runs kept everything, but the tape starts empty).
