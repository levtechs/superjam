# New user, round 16: the new part editor

**Would he turn tonight's ideas into a song with this?** Yes, for a simple song. In one sitting he kept
two ideas, opened one, gave it a keys part, typed "Em C G D", changed the sound to organ, put the parts
in order and exported. Every step answered in well under a second. The editor still does a few things he
would not expect. The double-click on a part's name, the way the brief says to open a part, did nothing
in two projects. A new instrument opens with the wrong panel showing. Typed chords do not change the chord
names shown on the bars. With those three fixed, he would use it every evening.

SAW = seen in a picture or the status line. GUESS = my reading of how he would take it. Pictures are in
`docs/reviews/new-user-16/`. The runner was `drive-review`, with no sound.

## The five things that slow him down most

1. **Double-clicking a part's name on the Song timeline does not open it.** (SAW, 03, 25.) I tried "head"
   in the horn demo twice and "Idea A" in my own project. Each time the status line said "Playing the song
   on through." and nothing opened. The only way in is the Open button on a Jam card. On the Song tab
   there is no visible way at all, and the hint above the timeline mentions only drag and right-click.
   *Change:* make double-click open the part (check that the single-click loop doesn't swallow it). Add
   "Open" to the right-click menu, and to the hint: "Double-click a part's name to change it."
2. **Typed chords and the chord names disagree.** (SAW, 30.) "Em C G D" + Enter on the keys of Idea A
   wrote new notes, but the bar headers still read Em, Am, D, G. The Song timeline and the hidden "From
   your playing: chords" list still say Am too. The status line said
   `"a": the keys is now written out note by note, with your change.`, which talks about the pattern and
   not the chords he typed. ("the keys is" is also bad grammar, and `"a"` is a code id where "Idea A"
   should be.) *Change:* when he types a progression over whole bars, offer to change the part's chords.
   At the least, label the typed chords on the roll. Say "Idea A: keys now play Em C G D." and use the
   part's name.
3. **Adding an instrument doesn't show the instrument you added.** (SAW, 28.) "+ Add a part > Keys"
   added "Keys · Electric piano", already playing held chords. But the panel stayed on "Your takes (1)" and
   the status line was empty. He has to spot the new button and click it before he can see or change
   anything. *Change:* select the new instrument and say "Added keys (electric piano) playing held chords
   over your chords."
4. **The roll ignores things a guitarist tries first.** (SAW, 18, 21.)
   - Typing a chord name (A-G) over the roll after clicking an empty spot did nothing. The click only
     moved the orange line to "bar 9, beat 2".
   - A small drag that started 7 points off a bass note's centre only selected the note and did not move
     it.
   - A new note from a double-click is about a bar long (SAW). For a melody he wants a beat.

   *Change:* typing a letter over the roll should focus "Add a chord" with that letter in it. Make the
   area you can grab on a short note taller. Give a double-clicked note the length of the last note
   changed, or one beat.
5. **The part panel hides its chords and some leftovers from round 15 remain.**
   - On an idea, the chords sit behind a closed "From your playing: chords, drummer, bass and tempo"
     (SAW, 26).
   - In the demo the Chords field is cut off on screen. After Length 12 it still lists all 16 chords
     (SAW, 22).
   - "Ask your agent for a sound, or add a block yourself." appears as the status line when a part opens
     (SAW).
   - The top bar still reads "Looping Idea A" with a capital I (SAW). The drummer chip still says "rock,
     sparse 4" (SAW).

   *Change:* show the chords as a line of names above the roll, one per bar, cut to the part's length.
   Clear the old status line when a part opens.

Smaller points:
- A tenor sax given Gm7 played three notes at once, with no word that a sax plays one note (SAW, 11).
- The keys Sound menu also offers Guitar, Voice, Trumpet and saxes. That is fine, but the lane is then
  still called "keys" (SAW).
- The export said 0:26 while the header says 0:19. I guess the extra is the ending and the ring-out
  (GUESS), but he may wonder about it.

## Round 15's open items

| Item | Now |
|---|---|
| Instrument picker hid some instruments / offered wrong ones | PARTLY: "+ Add a part" offers Guitar, Keys, Lead (27), and Sound lists 10 sounds per lane (31). Lanes are still named keys/lead whatever plays them. |
| A lane's name doesn't say what plays it; code-id part names | PARTLY: the Edit buttons now say "Keys · Tenor sax", "Lead · Trumpet", and demo parts have readable names. The timeline lanes still say keys/lead. The Agents panel still lists ids like "tr4_gt". The status line uses `"a"`. |
| Undo reached back before the project was opened | PARTLY: it still does, but now says so: "Undone: the last change to the song (from before you opened it)." (32). In a fresh run, that undid his typed progression. |
| Horn demo slow to open (9–15 s) | FIXED: 3.2 s from the start page, with the window showing after 0.14 s (01). |
| Small mismatches (bass chips, part name click, wording) | PARTLY: "Looping Idea A", "rock, sparse 4" and the stale blocks line remain. Clicking a name still loops without opening (item 1 above). |
| Bass style didn't change the bass | FIXED: Walking and Reggae visibly change the notes (15-17). |
| Crash/fill drawing; part's Drums button opened shared tab | Not rechecked this round. |

## The part editor, step by step (horn demo "head", then my own idea)

- The part opens with Length 2/4/8/16 plus a box, Tempo, Chords and one Edit button per instrument
  (02, 04). "tab part head" works. The double-click does not (above).
- **Lead (trumpet):** move by drag, lengthen by dragging the right edge, add with a double-click, delete
  with a double-click. All worked (06-09). Each one said `"head": lead notes changed.` Undo said
  "Undone: the lead notes in "head"." (10). That is clear.
- **Chord on the tenor-sax keys:** typing "Gm7" + Enter put three notes in at bar 1, selected, and moved
  the line to bar 2. The hint changed to "Up and Down try other voicings, Shift moves it an octave". Up
  and Down visibly re-voiced it (11-13). This is the best part of the editor.
- **Bass:** the Plays menu offers With the kick drum, Steady eighths, Root and fifth, Walking, Bossa
  nova, Funk, Reggae and Half-time (14). There is no Sound picker for the bass.
- **Pattern bass:** drag-selecting notes and pressing Delete switched the bass to "Your written notes".
  The status line said it in plain words, including "Undo goes back to the pattern". Undo did go back
  (19, 20).
- **Custom length:** typing 12 in the box + Enter said `"head" is now 12 bars long.`, and the song went
  from 2:54 to 2:47 (22).

## The evening (fresh project "Friday riffs")

Create, keep two strummed ideas with K, open Idea A from its card, Add a part > Keys, type "Em C G D",
Organ, drag Idea B before Idea A, Export. All done in about 15 actions (23-34).
- "Moved Idea B before Idea A." and "The song is saved as "Friday riffs.wav" (0:26)." both read well.
- Idea B's kept message is long and runs off the status line (SAW).
- Listen was off when the project reopened in the runner. This may be the runner (GUESS).

## Every timed click

| Action | Time |
|---|---|
| Open the horn demo from the start page | 3158 ms (shown after 142 ms) |
| Undo a lead note change (first / second) | 868 ms / 15 ms |
| Bass Plays > Walking | 822 ms |
| Bass Plays > Reggae | 503 ms |
| Undo the bass style | 350 ms |
| Undo the delete of selected bass notes | 550 ms |
| Click the custom length box | 16 ms |
| Undo the length change | 428 ms |
| New project > Create | 44 ms |
| Keep idea A (K) | 641 ms |
| Keep idea B (K) | 682 ms |
| Open on idea A's card (first / again) | 124 ms / 14 ms |
| + Add a part > Keys | 9 ms |
| Undo (fresh run, undid the typed progression) | 55 ms |
| Sound > Organ on the keys | 121 ms |
| Export | 292 ms |

Not timed: note drags, double-clicks on the roll, typed chords, Up/Down and the part drag. The runner's
`measure` only times single clicks. Each of these had its status line by the next step of the script
(about 1 s), but I have no figure for them.
