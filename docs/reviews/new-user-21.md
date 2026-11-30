# New user, round 21: Mixer kit row, chips that loop, keep options, arranging row

**Would he turn tonight's ideas into a song with this?** Yes. From a fresh project he got three ideas, a lead on
top, drummer and bass changes he can hear, a repeated part, a tidied order and an exported file. Almost every
click answered in well under a second. The new arranging row ("Repeat it", "Move earlier", "Move later", "Take
out of the song") is the easiest way to arrange so far. But **Undo only goes back one arranging step**. After
that it does nothing and says nothing, so a part he repeated by mistake can't be undone.

SAW = seen on screen; GUESS = my reading. Pictures: `docs/reviews/new-user-21/`. Frozen runner, no sound.

## The five things that slow him down most

1. **Undo stops after one arranging step, and says nothing.** (SAW, two projects.)
   - In his own song I pressed Repeat it, then Move earlier, then Undo three times. The first Undo put the
     move back. The second and third took 6 ms each and changed nothing. The status line still read "Undone:
     Idea B now comes earlier." and the header stayed at "5 in the order". The repeat stayed.
   - It was the same in Demo - Rise: Repeat it, Move later, Take out of the song, then Undo three times. Only the
     take-out came back. The song stayed at "9 in the order" (d2-undone).
   - The Undo message also reads like the change is still there: "Undone: Idea B is taken out of the song here.
     The part itself is still there." He would read that as "it is still out".
   - *Change:* make every arranging step undoable, one at a time. When there is nothing left to undo, say so.
     Word the message as the result: "Idea B is back in the song." / "Idea B plays once again." / "Idea B is back
     where it was."
2. **A melody kept as a new idea is still 5 bars.** (SAW, e5-melody-new, s2-repeated.)
   - I had idea A looping, played a 4-bar line and pressed K, which put it on top as a lead. Then Undo, then "or:
     as a new idea". The result was "New idea C: kept **5 bars** ... It is a single-note line". The chords were
     `E5 | A5 | D5 | D5 | D5`.
   - On the Song timeline, the first bar of idea C's guitar is flat (no playing) and the line starts after it
     (s2-repeated, right-hand part). GUESS: the trim from round 20 cuts the end, but the extra bar is at the
     start.
   - *Change:* over a loop, keep only the bars he played. Drop an empty first bar as well as a quiet last one.
3. **The arranging row sometimes says it did something that he can't see.** (SAW.)
   - With two copies of "chorus" side by side, "Move later" on the looping copy said "chorus now comes later."
     The order looked exactly the same (d2-later), because the two copies just swapped places.
   - "Repeat it" on a part that already plays twice said "Idea B now plays twice in a row here." It was the third
     copy: "5 in the order".
   - Repeat it took **3.9 s** in Demo - Rise while it was playing (0.2-0.7 s in his own song).
   - Messages start with a small letter: "chorus now comes later.", "chorus is taken out of the song here."
   - *Change:* move the part past the copies that are the same as it. Count the copies in the message ("Idea B
     now plays 3 times in a row"). Start sentences with a capital letter.
4. **Status lines go stale, and M says nothing.** (SAW.)
   - After the card's Loop on a fresh open, "Looping Idea A. It plays as soon as the sounds are ready." stayed
     for the whole 9-second run, although the music started within 0.1 s (m1-open, m1-solo).
   - Clicking a part's name on the Song timeline while stopped says "Looping idea B. Click its name again to
     play on through." Nothing plays until Space.
   - Solo explains itself: "Only the drums can be heard. Hear everything" (m1-solo), and "Only the snare can be
     heard. Click S again to hear everything." (m2-snare-solo). Silencing the drums with M changes nothing in
     the words.
   - *Change:* clear "as soon as they are ready" once it plays. When stopped, say "Idea B is selected: press
     Play to loop it". When something is silenced, show "Drums are silenced" next to Everything.
5. **Small things that make him guess.** (SAW.)
   - After a keep, the card list stays scrolled so idea A's and B's headings are hidden under the tape
     (e5-chips-b). This was in round 20 as well.
   - After an automatic choice the hint is still "Meant a new idea? Undo, then K." The button "or: as a new
     idea" sits right above it, but the hint doesn't name it.
   - Export: "(0:38) ... The last 7 seconds are the final notes ringing out." That's 7 seconds of a 31-second
     song.
   - Opening the single drums in the Mixer pushes Bass, Guitar, Keys and Lead out of the small panel. He has to
     scroll to find them again (m1-open).
   - The Mixer still shows numbers ("+0.0", "-8.0") next to each slider.
   - Undo after a drag reads "Undone: Moved Idea C before Idea A." (still as in round 20).

## Round 20's top items

| Round 20 item | Now | What I saw |
|---|---|---|
| 1. Melody as new idea is 5 bars | NOT FIXED | `E5 \| A5 \| D5 \| D5 \| D5`, 5 bars, via Undo plus "or: as a new idea" over a loop (item 2). |
| 2. Keep messages send him the long way | PARTLY | An explicit "or: as a new idea" no longer gets a "Meant..." sentence. Messages say "idea A", not "the looping idea". The hint after an automatic choice still says "Undo, then K." instead of naming the button. |
| 3. Card Loop after open stays stopped | FIXED | It played after 110 ms on two fresh opens. The message "plays as soon as the sounds are ready" stays too long (item 4). |
| 4. Tempo chips | FIXED | Played at 100 over a drummer at 117, the chips were "50 / 200 / 117 bpm". With a lead on top, "Tempo wrong?" is greyed and the hover says "Take off the parts on top first..." (e4-tempo-grey). |
| 5. Small things | PARTLY | The "or:" buttons now have their own row and cover nothing (e3-lead). Scroll-cut headings, the drag Undo wording and the 7-second ring-out are unchanged. I didn't retest selecting a chord. |

## Mixer (task 2)

- One "Drums" row sits right under Everything, in orange with a small arrow (e1-fresh). M took 12-46 ms, S 8 ms. S
  showed "Only the drums can be heard." with a "Hear everything" button (m1-solo). That is very clear.
- Clicking "Drums" opened Kick, Snare, Hi-hat, Toms, Cymbals, Room (m1-open). Soloing the snare named it on the
  status line. GUESS: he finds the arrow, though nothing says "click to see each drum".

## Ideas (task 3)

- With A looping, I clicked "rock, ghost notes" on idea B (761 ms). It said: "Idea B: the drummer now plays
  "rock, ghost notes". It loops now, so you hear it." The loop moved to B. Then "Steady eighths" on A (130 ms)
  moved it back, with the same kind of sentence. He can hear each change, and the sentence says why the loop
  jumped.

## Arranging (task 4)

- The row "Idea B: Repeat it, Move earlier, Move later, Take out of the song, Open it" appears as soon as a part
  is clicked (s2-repeated). It is far easier than right-click. Only the looping copy is marked "looping". Each
  step answers in plain words. Undo is the weak point (item 1).

## Every timed click

| Where | Click | Took | Result |
|---|---|---|---|
| Start page | New project / Create | 1 / 60 ms | "Opened 'Late night'." |
| Evening (100 over 117) | 1. Listen, 2. drummer, 3. Keep it | not recorded | Idea A, 4 bars at 100, `Em \| Am \| D \| G`, drummer follows |
| reopened, stopped | Loop on card A | 7-111 ms | Plays (FIXED) |
| looping A | Keep, riff | 896 ms | New idea B, 4 bars, `E \| A \| D \| G` |
| looping A | Keep, line | 974-1000 ms | Lead on top of A, 4 bars |
| looping A | Undo the lead | 62 ms | "K now keeps it as a new idea." |
| looping A | or: as a new idea | **1355 ms** | Idea C, **5 bars** |
| looping A | Drummer chip on B | 761 ms | B loops, change named |
| looping B | Bass chip on A | 130 ms | A loops, change named |
| Mixer | Drums M / S | 12-46 / 8 ms | Solo explained, M silent |
| Mixer | Drums (open), Snare S | 9 / 12 ms | "Only the snare can be heard." |
| Song, own | Part name (stopped) | 7-20 ms | Says "Looping", stays stopped |
| Song, own | Repeat it | 166-699 ms | "plays twice" (also said on the 3rd copy) |
| Song, own | Move earlier / later | 180-490 / 104 ms | Named |
| Song, own | Undo (move) | 86-119 ms | Put back |
| Song, own | Undo again (the repeat) | 6 ms | **Nothing happens** |
| Song, own | Take out of the song | 96-117 ms | Named |
| Song, own | Drag C before A / Undo | instant / 70 ms | "Moved Idea C before Idea A." |
| Song, own | Export (e6-export) | 195 ms | "Late night.wav" (0:38, 7 s of ringing out) |
| Rise, playing | Repeat it | **3894 ms** | "chorus now plays twice..." |
| Rise | Move later | 822 ms | Nothing visible changes |
| Rise | Take out / Undo / Undo / Undo | 445 / 393 / 15 / 22 ms | Only the take-out is undone |

## Not tested

- Sound, real guitar input, Cmd+Z, the "Show the file" button (it would open Finder), clicking a tempo chip,
  agent-made sounds. GUESS: the Undo gap (item 1) is new with the arranging row. Nothing else got worse than
  round 20.
