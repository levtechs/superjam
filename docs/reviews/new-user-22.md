# New-user review, round 22

**Would he turn tonight's ideas into a song with this?** Yes. In a fresh project he got from three kept ideas to
an exported song in about ten clicks, and each arranging click took less than half a second. The things still
slowing him down are wrong or confusing results, not the time things take: an Undo that says it worked when
nothing changed, a take listed twice, and a phrase stamped with the loop's tempo instead of his own.

Every run used the stand-in player with sound off, in one scratch projects folder that was deleted afterwards.
Pictures are in `new-user-22/`.

## The five things that slow him down most

1. **One chord change takes two Undos, and the first one says it worked** (`u8-chord-undo1.png`). He typed
   `C | F | C | G7` into the part's Chords field and pressed Enter. The first Undo said "Undone: the chord change
   in "verse"." but the field still showed G7. The second Undo printed the same line and only then put the old
   chords back. As a result, five Undos after five changes didn't reach the first change; a sixth was needed.
   *Change:* make one Enter in the Chords field one undo step (the edit seems to be saved twice, maybe once by the
   field and once when the bass and keys follow). If it really must be two steps, never print "Undone" for a step
   that changes nothing he can see.
2. **A take is listed twice, and Take off removes both** (`u6-takes.png`, Sunday demo, "verse"). "Your takes (2)"
   showed "Guitar · 16.6 s" twice. Pressing Take off on one of them removed the whole take, the "Your takes"
   button disappeared, and get_song showed verse with no takes. Undo brought back "(2)".
   *Change:* list each take once. If two entries really point at the same file, Take off must say that both go.
3. **A phrase played at 110 over a 130 loop is kept "at 130 bpm"** (`k8-110over130.png`). With idea D looping at
   130 he strummed at 110 and pressed K. The result was "New idea G: kept 4 bars at 130 bpm in E minor", with
   chords `Em | Am | Am Bm . . | Bm Em`, which is the 110 phrase cut into 130 bars. Nothing on the card says the
   tempo was taken from the loop. *Change:* when the playing is clearly off the loop's tempo, read his own tempo
   for a new idea, or say "kept at the loop's 130; you played nearer 110" with a chip to switch.
4. **The headings of the top cards are still hidden under the tape after a keep** (`k3-melnew.png`,
   `k8-110over130.png`: only the bottom of "Idea E" and "Idea F" shows under the tape). Round 21 listed this, and
   it is NOT FIXED. After K he can't see the names or the Loop/Open/Discard buttons of the ideas he just made
   without scrolling. *Change:* after a keep, scroll the card list to the new card's heading, or keep the list
   below the tape instead of under it.
5. **The Undo history is lost when the project is reopened** (Evening project). After reopening, the first Undo
   said "Undo now would take back the last change from before you opened this project. Press Undo again". The
   second Undo took back only that one change. The three moves and the repeat he had just made could no longer be
   undone one by one. The message is honest, but a guitarist who closes the window and comes back expects Undo to
   keep working. *Change:* keep the undo steps in the project folder, or say once on opening "Undo goes back one
   step from last time".

Smaller things:
- **Repeat it is fast in a fresh project but slow in a demo.** It took 382 ms in Evening and **5014 ms** on
  "lift" in the Sunday demo, stopped. Round 21 measured 3.9 s in Rise.
- **The keep hint is now one long sentence:** "Your melody went on top of idea A as a lead: 4 bars. Meant a new
  idea? Undo, then K (or next time press "or: as a new idea")." It names the button, but it is 24 words.
- **The Keep button changes its label.** It reads "Keep as new idea (K)" until the first keep in a session, then
  "Keep (K)". That is fine for him but surprising.
- **The part editor squeezes the song.** With a part panel open, the song timeline shrinks to a strip with the row
  labels stacked (`u7-five.png`).

## Round 21's items

| Item | Now |
|---|---|
| Undo went back only one arranging step | **FIXED**. Undo ×6 and Redo ×2 walked through drum, chord, bass, take and move changes, each in under 0.7 s, and the screen matched each message (except the double chord step, #1) |
| A melody kept as a new idea came out 5 bars | **FIXED**. Every keep was 4 bars, at 90, 110, 116 and 130 |
| "Move later" swapped identical copies | **FIXED**. Idea A jumped over both copies of B. Move later is greyed out once a part is last (`e6-moved.png`) |
| "twice" said on the 3rd copy | **FIXED** as far as tested: "Idea B now plays twice in a row here." on the first repeat |
| Repeat it took 3.9 s | **PARTLY**. 382 ms in a fresh project, 5.0 s in the Sunday demo |
| Sentences starting lowercase | **FIXED**. "Lift now plays twice…", "Idea A now comes later." |
| "plays as soon as the sounds are ready" stayed after it played | **FIXED**. After idea A became the loop, Space said "Playing." |
| Part name clicked while stopped said "Looping" | **FIXED**. "Looping idea B. Press Space to hear it." |
| M on the drums said nothing | not re-tested this round |
| Card headings under the tape after a keep | **NOT FIXED** (#4) |
| Hint didn't name "or: as a new idea" | **FIXED**, though now long |
| Export has 7 s of ring-out | **PARTLY**. Still 7 s, but the message now says "The last 7 seconds are the final notes ringing out." |
| Opening the single drums pushes other Mixer rows out | **NOT FIXED**. Drums ▾ shows Kick to Cymbals; Bass, Guitar, Keys and Lead scroll out of view (`e7-drums.png`) |
| Mixer shows numbers | **NOT FIXED**. "+0.0", "-8.0" beside every slider |
| Drag Undo text "Moved Idea C before Idea A." | not tested (the runner has no drag command) |

## Undo depth (Sunday demo)

Five changes were made: drummer chip Busier on "lift" (2164 ms), Swing (1165 ms), Move later (1492 ms), chords
typed in "verse", bass style Walking (394 ms) and Take off (276 ms). Then came Undo ×5: 285, 626, 358, 293 and
303 ms. The messages were the take, the bass, the chord change (twice, #1), and the drum change. A 6th Undo said
"Undone: moving lift later." Redo ×2 took 282 and 304 ms and the screen matched.

## Keeps over a loop ("Late night", 90 to 130 bpm)

| Played | Over | Pressed | ms | Result |
|---|---|---|---|---|
| strum 90 | nothing | K | 840 | New idea A, 4 bars, 90, G major, became the loop |
| line 90 | loop A | K | 676 | Lead on top of A, 4 bars, with the long hint |
| strum 90 | loop A | K | 787 | New idea B |
| line 90 | loop A | or: as a new idea | 460 | New idea C, 4 bars (chords E5 ×4) |
| strum 90 | loop A | or: chords on top of idea A too | 661 | Added on top of A: 4 bars of guitar |
| strum 130, line 130, strum 110 | stopped | K | – | Ideas D, E (Undo 99 ms), E again; each kept at its own tempo |
| line 130 | loop D | K, then Undo, then or: as a new idea | –/78/731 | Lead on D; Undo said "K now keeps it as a new idea."; New idea F |
| strum 130 | loop D | or: chords on top of idea D too | 404 | Added on top of D |
| strum 110 | loop D (130) | K | – | New idea G "at 130 bpm" (#3) |

## The evening: fresh project to exported song (every timed click)

| Step | Click | ms | What he saw |
|---|---|---|---|
| 1 | New project | 192 | name field |
| 2 | Create ("Evening") | 40 | "Opened 'Evening'…" |
| 3 | 1. Listen | 5 | "Listening to the stand-in player." |
| 4 | 2. Play with a drummer | 5 | practice loop plays |
| 5 | K (riff at 116) | – | "New idea A: kept 4 bars at 117 bpm in D major.", A loops |
| 6 | K (line over A) | – | lead on top of A, long hint (`e1-three.png`) |
| 7 | Listen (after reopening) | 30 | listening |
| 8 | or: as a new idea (strum) | 842 (shown 340) | New idea B, 116, E minor |
| 9 | or: as a new idea (strum) | 655 (shown 313) | New idea C, 116, G major |
| 10 | Song tab | 47 | timeline A, B, C, 0:25 |
| 11 | part name "Idea B" | 7 | arranging row: Repeat it / Move earlier / Move later / Take out / Open it |
| 12 | Repeat it | 382 (shown 45) | "Idea B now plays twice in a row here." |
| 13 | part name "Idea A" | 5 | "Looping idea A. Press Space to hear it." |
| 14 | Move later ×3 | 230, 106, 115 | "Idea A now comes later." Order B B C A, 0:33 |
| 15 | Export | 194 | "The song is saved as "Evening.wav" (0:39)…" (`e6-export.png`) |
| 16 | Undo, Undo, Redo (after reopening) | 6, 158, 86 | only one step back is possible (#5) |
| 17 | Drums ⏵ in Mixer | 11 | five drum rows push the others away |

Including the stand-in's playing, the evening took well under 15 minutes. Every click that changed the song took
less than 0.9 s. Nothing in the evening needed an agent.

Notes on the runner: `measure Keep  (K)` fails before the first keep, because the label is then "Keep as new idea
(K)", so I used `key K`. `measure Song` clicks the top-bar "Song" loop switch, not the tab, so I used `tab Song`.
