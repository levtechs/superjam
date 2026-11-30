# Round 27: simulated first-time user

**Would he turn tonight's ideas into a song with this?** Yes. From the jam screen to an exported song (0:35,
in the order A B A) took four clicks on the Song tab, and every click answered in under 0.7 s. `.` and `%` now
work, but each of the three chord fields still behaves a little differently. A typo followed by Undo can still
throw away a whole idea, and a project he reopens says "not kept" about playing he has already kept.

Pictures are in `docs/reviews/new-user-27/`. Nothing played sound. Project folders were scratch copies, now deleted.

## Round 26's items

| Item | Now |
|---|---|
| `.` refused | FIXED. `Em . Am .` is accepted in the card, the part Chords field and the roll (c1-card-dots, r5-dots) |
| `%` without bar lines refused with a wrong reason | FIXED. `C G % Am` is accepted in all three |
| Refused entry gets appended to | PARTLY. Roll: FIXED. The refused text stays selected and the next typing replaces it. Card: the typo stays, but typing again does nothing until he clicks the field again. Part panel: the field quietly goes back to the old chords, so the typo is gone and he cannot see what was wrong (p2-typo) |
| Insert line left at the end | FIXED. After several chords the line goes back to "goes in at bar 1". The field is empty and ready, and Undo removes exactly that entry |
| dB in Mixer messages | FIXED in the messages ("Guitar is quieter now. Undo puts it back."). The level boxes on each row still read "-8.0 dB" |
| Long more-chords message | FIXED in the card and the part panel: "Only the first 4 of the 8 chords play: Idea A is 4 bars (Length makes it longer)." Fits the line |
| Practice tempo ignores a typed 96 | FIXED. Nothing changes while typing; Enter gives "The practice drummer now plays at 96 bpm." Mixer level boxes do not follow this yet: typing -3 says "Bass is louder now" before Enter. PARTLY there |

## The five things that slow him down most

1. **Undo after a refused chord entry takes back something else, and that can cost a whole idea.** He typed
   `Em Amm C D` on idea A's card, saw it refused, and pressed Undo to "take back the typo". The app answered
   "Undone: the new idea B." Then he fixed the chords, which cleared Redo, so idea B was gone for good. In the
   roll the same thing took back the keys part. *Change:* when the last thing on screen was a refusal, make
   Undo say "Nothing to undo there: that entry was not put in. Undo again to take back <last step>." Or
   ask once before undoing a keep. At the least, do not clear Redo when the chords did not actually change.
2. **The three chord fields still follow three sets of rules.**
   - Same entry, three spellings. `Em . Am .` stays "Em | . | Am | ." on the card. In the roll's message the
     dots turn into "Em | % | Am | %", and the bar labels show Em Em Am Am. In the part panel the bar labels
     show "2 ." and "4 .". A `%` is written out in one place and kept in another.
   - More chords than bars. The card and the part field take the first 4 and say so. The roll refuses: "only 4
     of those chords fit... Click earlier in the roll to start there". That advice makes no sense when he is
     already at bar 1 (r7-many).
   - Retry after a typo. See round 26's table above.
   - Hints. The card's hint mentions `|` and E5 but not `.` or `%`, and it covers the red error text under the
     field (c2-card-typo). The part field explains `%` but not `.`. Only the roll's refusal explains both.

   *Change:* one shared reader that also writes the result back in one shape (keep `.` and `%` as typed
   everywhere), the same rule for too many chords everywhere, and one hint everywhere: "| between bars · .
   rings on · % repeats the bar".
3. **The "not kept" message comes back about playing that was kept.** Step 4 worked well. He closed with two
   phrases unkept, reopened, and saw "Your playing from just now that you did not keep (27 s) is back on the
   tape". K kept it as idea A (k2-reopened). But every later open still said "Your playing from 1 min ago /
   2 min ago that you did not keep... is back", although its last phrase was idea A by then. "Start jamming"
   reopened that same project, not a new one, so his fresh evening began with yesterday's warning. The message
   also stays on the status line through several clicks that do not replace it (Play with a drummer, Song).
   *Change:* once K or a drag keeps a phrase from the restored playing, mark it kept and stop announcing it.
   Name the project in the message ("Jam on Monday 2 still has playing you did not keep"). Let any new action
   replace the line. On the reopened tape, the "15 s ago" labels are also wrong (it was minutes ago), and
   "3. Keep it (K)" looks greyed out exactly when K is the thing to press.
4. **Sound names: the timeline is clear, the lanes and the Mixer are not.** In the horn demo every part on the
   Song timeline names its sound under the lane ("tenor sax", "electric piano", "trumpet", "nylon guitar").
   That answers "who plays where" at a glance (h1-song). But the lanes are still called keys and lead. "Tenor
   sax" sits on the keys lane, and in the sax solo "electric piano" sits on the lead lane, so he reads it as the
   keys taking the solo. The Mixer rows just say Keys and Lead. The hover list did not appear when he clicked
   the row, so to find the sax fader he had to guess it was under Keys. Part names are cut to "ir", "trum",
   "guit", "sax-4" at this zoom. *Change:* when a lane holds two or more sounds, show them on the Mixer row
   ("Keys: sax, e-piano") without hovering. Put the sound name in the cut-off part label's tooltip.
5. **Song order: which copy moved?** After "Repeat it" (A A B) and "Move later", the order became A B A. The
   highlight stayed on the first A, "Move earlier" greyed out, and the message said only "Idea A now comes
   later." It was the second copy that moved, not the one he had selected. *Change:* move the selected copy,
   keep the selection on it, and say where it is now ("Idea A's second time now comes after idea B").

Smaller things:
- The card message has a double period ("Em | . | Am | ..").
- When a corrected entry equals the old chords, nothing is said and the red refusal stays on the line.
- Mixer Undo/Redo say "Undone: the bass level." but not which way it went.
- The top bar's Panels/Layout labels overlap the meter in the horn demo, whose title is long.

## What went well

- `.`, `%` and `|` all work now. In the roll, entering several chords puts the line back to the start, and one
  Undo removes the whole entry.
- Typing a tempo waits for Enter.
- Closing without keeping no longer loses playing.
- The Song tab built itself from the two ideas. Repeat, Move and Export are each one click and fast. Export
  said where the file is, how long it is, and why the last 7 s are quiet ringing.

## Timed clicks

| Step | Click | Time | Status line after |
|---|---|---|---|
| Fresh start | Start jamming | 30 ms | (opened "Jam on Monday") |
| Tempo | type 96 then Enter in Tempo | instant | "The practice drummer now plays at 96 bpm." |
| Jam | 1. Listen | 2 ms | ready |
| Jam | 2. Play with a drummer | 7 ms | drummer starts |
| Jam | 3. Keep it (K) | 532 ms | "New idea A: kept 4 bars at 96 bpm in G major." |
| Jam | K after a riff | <1 s | "New idea B: kept 4 bars ... Meant it on top of idea A? Undo, then K." |
| Card | Chords field, Enter | <1 s | "Idea A: the chords are now ..." |
| Part panel | Open (card) | <1 s | "Opened Idea A in its own panel below, looping..." |
| Roll | Add a chord, Enter | <1 s | "... put in on the keys ... (Undo goes back)." |
| Mixer | drag Guitar fader | <1 s | "Guitar is quieter now. Undo puts it back." |
| Reopen | `--session` after close | open | "...did not keep (27 s) is back on the tape..." |
| Reopen | K | <1 s | "New idea A: kept 4 bars at 100 bpm in D major." |
| Evening | Song (top bar) | 7 ms | old line stays; Song tab not shown |
| Evening | part name "Idea A" | 16 ms | "Looping idea A. Press Space to hear it." |
| Evening | Repeat it | 692 ms (shown 42 ms) | "Idea A now plays twice in a row here." |
| Evening | Move later | 91 ms (shown 46 ms) | "Idea A now comes later." |
| Evening | Export | 199 ms | "The song is saved as "Jam on Monday 2.wav" (0:35)..." |

The top bar's "Song" button switches what Play plays but does not bring up the Song tab. He clicked it
expecting the song and stayed on the jam screen.
