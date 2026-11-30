# Round 28: simulated first-time user

**Would he turn tonight's ideas into a song with this?** Yes. From "Start jamming" to an exported song (0:37,
A A B) took seven clicks, and none of them made him wait more than 0.73 s. Undo after a refused chord entry
now says what it will do, which was round 27's worst problem. Two traps remain: after a refusal and an Undo,
the roll's chord field adds new typing onto the refused text, and playing he did not keep comes back on every
launch with the words "from just now".

Pictures are in `docs/reviews/new-user-28/`. Nothing played sound. The scratch projects (a fresh one, a second
fresh one, Rise, Tres Vozes) are deleted.

## Round 27's items

| Item | Now |
|---|---|
| Undo after a refused entry takes back something else | FIXED in the card, the part panel and the roll: "Nothing to undo there: that was not put in, so nothing changed. Press Undo again to take back the new idea B." (c2-undo1, r3-typo) |
| The three chord fields disagree | PARTLY. Refusals, the red line and "Put the old chords back", and the "only the first 4 chords play" rule now match. The roll still writes `%` out as the chord before it (`C \| G Am \| F \| F`), but the card and the part keep `%`. Entering the same chords again gets three different answers (item 3 below) |
| Restored-tape message comes back | PARTLY. It is said once per launch and names the project, and after "Keep" the file is gone (t5-keep). If he does not keep it, it comes back on every launch, each time saying "from just now" (t2-restored) |
| "Keep it" greyed after a restore | FIXED. "Keep as new idea (K)" kept the restored playing as idea C in 483 ms |
| Mixer sounds only on hover | FIXED. "plays: Electric piano, Organ" sits under the Keys row (d1-rise) |
| Move later on a repeated part | FIXED. The loop stays on the copy he chose and the messages match the screen (below) |
| Mixer Undo wording | FIXED. "Undone: making the bass quieter.", "Redone: making the bass quieter.", "Undone: making the guitar quieter." |
| Others | Double period in the card message: FIXED. Typed level waits for Enter: FIXED. Level boxes still read "-8.0 dB": NOT FIXED. Top bar "Song" says a line but stays on the Jam tab: PARTLY |

## Chords everywhere (card, part panel, roll)

- `Em . Am .`: accepted in all three. The roll's bar labels follow it ("1 Em, 2 Em, 3 Am, 4 Am"). In the roll
  it also switches the keys to written notes, and the message says so and that Undo goes back.
- `C | G Am | F | %`: the card and the part keep it as typed. The roll writes it out as `... | F | F`.
- A typo (`Em Amm C D`): refused everywhere with the same clear red reason and "Put the old chords back".
  Clicking away does not refuse it a second time. Typing again straight away replaces it (FIXED).
- The correction after a typo then Undo: on the card the field has lost focus, so typing goes nowhere until he
  clicks it again. In the roll, clicking and typing adds to the refused text (r3-many, item 1).
- The same chords again: never says "they stay as they were" (item 3).
- More chords than bars: the same rule everywhere ("Only the first 4 of the 8 chords play ... Length makes
  it longer"). But the card has no Length control, and the roll's version of the message runs past two lines.

## A repeated part (Rise)

Clicking "chorus" said "Looping "chorus"" (13 ms). "Repeat it" said "Chorus now plays twice in a row here."
It took 1.7 s, though the bar showed in 0.1 s. Clicking the second chorus said "Looping "chorus" (its second
time)." "Move later" gave "Chorus's second time now comes after bridge.", then "...after finale.". The orange
"chorus · looping" label moved with it each time (d3-later1, d3-later2). Undo twice brought the copy back to
where it started, and the loop followed it. Both Undos said "Undone: moving chorus later." without saying
"second time". That is a small difference and nothing he would misread.

## One short evening (fresh project)

Start jamming, then Listen, then a riff at 96, then "3. Keep it". That gave "New idea A: kept 4 bars at 96 bpm
in A major.", and idea A started looping with the band. He strummed a second part and chose "or: as a new
idea", which made idea B (G major). The Song tab already had A and B in order. Clicking A and then "Repeat it"
gave "Idea A now plays twice in a row here." "Export" said "The song is saved as "Jam on Monday 2.wav" (0:37).
"Show the file" opens its folder." It all went quickly. Where he guessed:
- Idea A was read as A major (chords E A D G) and idea B as G major. They were put side by side with no word
  that they might clash.
- "Tempo wrong?" on a 96 bpm part offers 48, 192 and 136. He would not know where 136 came from.
- The top bar's "Looping idea A" is not remembered on the next launch, which is fine. Its "Song" button says
  "Play plays the song through..." but leaves him on the Jam tab.

## The five things that slow him down most

1. **After a refusal and an Undo, the roll's chord field adds to the refused text instead of replacing it.**
   He typed `Em Amm C D` in "Add a chord", saw the refusal and pressed Undo, which correctly said there was
   nothing to undo. Then he clicked the field and typed `F Em D C`. It became `Em Amm C D F Em D C ...`. Every
   later entry was refused again with the same "Amm" message, and the field is too narrow for him to see why
   (r3-many). *Change:* when the field gets focus, select everything in it, as the card and part fields do.
   Or put the old chords back when Undo answers "nothing to undo there".
2. **Playing he did not keep comes back on every launch as "from just now".** Closing the window saves the
   restored playing again with a new date, so a riff from last week would still say "just now" and would
   come back every evening until he keeps it. *Change:* keep the playing's first date, so it says "from
   Monday". Offer "Let it go" next to K, and after one launch where he ignores it, stop bringing it back.
3. **Entering the same chords again answers three different ways, and none is the promised "they stay as
   they were".** The card shows only the idle hint. The part panel leaves the earlier "the chords are now..."
   message up, which looks as if something just changed. The roll puts the notes in again ("Idea A: bass
   notes changed."), which adds an Undo step. *Change:* in all three, compare with the current chords and say
   "Those are already the chords; nothing changed." Do not add an Undo step.
4. **The roll still writes `%` out, and the "too many chords" messages are long and point to a missing
   control.** The card says "Length makes it longer", but the card has no Length. *Change:* keep `%` as typed
   in the roll's chords, as the other two do. Shorten the message to "Only the first 4 chords fit in 4 bars;
   Open the part to make it longer." and make "Open" a button on the card.
5. **Small guesses in the evening.** The top bar "Song" does not bring up the Song tab. The level boxes say
   dB. "Repeat it" on Rise took 1.7 s with no sign that it was working. Ideas in different keys sit side by
   side with no word. *Change:* make "Song" show the tab. Show levels as a plain "-8", or hide the number
   until he clicks. Show "Repeating chorus..." while it works. When a new idea's key differs from the
   others, add a line to its card ("in G, the other ideas are in A: Tempo and key under Open").

## Timed clicks

| Click | Took (shown after) | Said |
|---|---|---|
| Start jamming (first, second project) | 23 ms, 9 ms | "Opened 'Jam on Monday 2'..." |
| 1. Listen / Listen | 2-18 ms | "Listening to the stand-in player." |
| 2. Play with a drummer | 8 ms | "The drummer plays rock at 117 bpm. Play along, then press K." |
| 3. Keep it (two runs) | 482 ms, 476 ms | "New idea A: kept 4 bars at ..." |
| Keep as new idea (K) | 726 ms (363) | "New idea B: kept 4 bars at 92 bpm in G major..." |
| or: as a new idea | 519 ms (356) | "New idea B: kept 4 bars at 96 bpm in G major..." |
| Keep as new idea, on restored playing | 483 ms (298) | "New idea C: kept 4 bars at 100 bpm in A major..." |
| Undo after a card chord change | 48 ms | "Undone: the chord change in idea A." |
| Open (idea A) | 13 ms | "Opened Idea A in its own panel below, looping..." |
| Rise: click "chorus" / its second time | 13 ms / 12 ms | "Looping "chorus" (its second time)..." |
| Rise: Repeat it | 1674 ms (108) | "Chorus now plays twice in a row here." |
| Rise: Move later, Move later | 485 ms, 186 ms | "Chorus's second time now comes after bridge / finale." |
| Rise: Undo, Undo | 190 ms, 183 ms | "Undone: moving chorus later." (both) |
| Mixer: Undo, Redo, Undo | 12, 15, 11 ms | "Undone: making the bass quieter." ... |
| Song: click idea A | 7 ms | "Looping idea A. Press Space to hear it." |
| Song: Repeat it (own song) | 212 ms (46) | "Idea A now plays twice in a row here." |
| Top bar "Song" | 43 ms | "Play plays the song through. Click a part's name in Song to loop it." |
| Export | 283 ms | "The song is saved as "Jam on Monday 2.wav" (0:37)..." |
