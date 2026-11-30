# Round 29: simulated first-time user

**Would he turn tonight's ideas into a song with this?** Yes. On a fresh project he went from "Start jamming"
to an exported song (0:32, B A A, with a keys part he typed in) without waiting more than 0.47 s on any
click. All three of round 28's top items are fixed. The new trap is about playing he did not keep. If he
keeps one phrase, the other phrases he played but did not keep are gone after he closes the window, and
nothing tells him.

Pictures are in `docs/reviews/new-user-29/`. Nothing played sound. The scratch projects were deleted at the end.

## Round 28's top items

| Item | Now |
|---|---|
| Roll's "Add a chord" adds to the refused text after a refusal and an Undo | FIXED. `Em Amm C D` was refused. Undo said "Nothing to undo there: ... Press Undo again to take back the keys notes in Idea A.", and clicking then typing `F Em D C` replaced it: "Idea A: F \| Em \| D \| C put in on the keys." The card works the same way (c1-typo, c1-fixed) |
| Playing from last time comes back as "from just now" | FIXED. The first reopen said "from 1 min ago (10 s)". A second reopen without playing said "from 2 min ago". "Let it go" sits beside "from last time" on the tape (t2-reopen1). After clicking it and reopening, the playing was gone and nothing was said (t4-after-letgo) |
| The same chords again get three different answers | FIXED. Card and part panel: "Those are already the chords, so nothing changed." Roll (keys already written out): "Those chords are already there, so nothing changed." No Undo step was added. The two wordings still differ slightly, and see item 4 |
| Roll writes `%` out | FIXED. `C \| G Am \| F \| %` stays `%` in the part's Chords |
| "Too many chords" messages are long and point to a missing control | PARTLY. Both now say where Length is, but they are still long (item 4) |
| Level boxes say dB | NOT FIXED ("-8.0 dB", a2-jam) |
| Ideas in different keys with no word | NOT FIXED (item 2) |

## Playing from last time (step 2)

- He played a riff, did not keep it, and closed. On reopening, the status said ""Jam on Monday" still had playing
  you did not keep, from 1 min ago (10 s). It is back on the tape: K keeps its last phrase, or drag over the tape
  to pick one." The tape showed it with a small "from last time" label and a "Let it go" button. The second
  reopen kept the date ("from 2 min ago").
- He clicked "Let it go" (26 ms): "Let go: that playing will not come back next time (it stays on the tape until
  you close the project)." The words are clear. When he hovered the button, the tape's own hint covered its
  hint, so it read "...ot wanted: it will not come back when the project opens" (t3-hover-letgo).
- He played a riff and then a strum, kept the strum (637 ms), closed and reopened. The tape was empty and nothing
  was said: the riff, which he never kept, was gone (t5-marked, then t6-reopen). It happened again later with a
  riff and a sparse phrase, then K (z2-reopen). Item 1.

## The five things that slow him down most

1. **Keeping one phrase silently drops the rest of the unkept playing.** The window promises "Everything you
   play is remembered for ten minutes", and since round 27 unkept playing comes back after closing. But once he
   keeps anything, the phrases he played before it do not come back next time, and nothing warns him
   (t6-reopen, z2-reopen). The riff he meant to keep "in a moment" is lost. I SAW the loss. I GUESS it is meant
   to stop old playing from piling up. *Change:* save all unkept playing on close, as you do when nothing was
   kept. Or, if dropping it is intended, say so when he closes: "The 15 seconds you played before idea C will
   not come back. Keep them for next time?"
2. **Ideas in different keys sit side by side with no word (from round 28).** Idea A was read as G major and
   idea B as A major (`E | A | D | G`). After he typed C G Am F into A, the song ran B (A major) then A (C major)
   and nothing on screen said they might clash (s1-export). *Change:* add one line to the newer card or the Song
   header: "Idea B is in A, idea A is in C. Tempo and key are under Open."
3. **Two of everything on the first screen, and Keep buttons that look ready when there is nothing to keep.**
   The first project screen (a2-jam) has two Listens (top bar and "1. Listen") and two Keeps ("Keep as new idea
   (K)" top right and "3. Keep it (K)"). After one idea it adds "Keep (K)", "or: as a new idea", "or: chords on
   top of idea A too" and a tiny rule ("chords: a new idea · a melody: on top of idea A"). After a reopen,
   Listen is off but the orange Keep still looks ready. Pressing it says "Nothing to keep yet. Switch on Listen
   and play something." *Change:* show one Keep button, grey it out when the tape is empty, and put the "or:"
   choices in a small menu on it. On reopen, either remember Listen or say "Listen is off" on the tape.
4. **Chord messages are still long, and the roll treats "the same chords" differently.** With more chords than
   bars, the card says: "Idea B: the chords are now "E | A | D | G | E | A | D | G". The bass follows them. Your
   recorded playing stays as you played it. Only the first 4 of the 8 chords fit in 4 bars (Length, in the
   part's own panel, makes it longer)." (z1-cardmany). The roll says: "Idea A: C | G | Am | F (only those up to
   bar 4 fit; Length makes the part longer) put in on the keys. The part's chords are now ..." (r1-many). When
   the keys still play their pattern and he types the chords already there into the roll, it answers "Idea A:
   the keys now play your notes. Undo goes back to its pattern.", so the same entry changed something here.
   *Change:* make it one short sentence: "Only 4 of the 8 chords fit in 4 bars. [Make it 8 bars]", as a button.
   In the roll, when the chords match, leave the pattern alone and say nothing changed. Use one wording in all
   three places.
5. **Small guesses.** The status line says "Your agent now works on this project too." on every new project,
   though no agent is connected. The level boxes show dB. With the part panel open and four rows on the
   timeline, the M and S buttons drop off the rows (r1-many). Export says "The last 7 seconds are the final
   notes ringing out", which is long next to a 26-second song. "Tempo wrong?" on a 96 bpm part offers 131 bpm
   (from round 28). The part panel has two "Drums" buttons (top row and Edit row, p1-open). *Change:* only
   mention the agent after one has connected. Show levels as plain numbers. Keep M and S when the rows shrink.
   Cut the ring-out to about 2 s. Drop the odd tempo guess. Rename the top-row button "Drum pattern".

## First five minutes, fresh eyes (step 4)

- Start page (a1-home): "Start jamming" (orange) is plainly the way in. "New project..." looks like the same
  thing with more steps. Its hint, "Start a new song with a name of your choice", makes the difference clear,
  but only on hover. The "Recent" card says "No song yet", which reads well.
- First project screen (a2-jam): "Catch an idea / 1. Listen / 2. Play with a drummer / 3. Keep it (K)" plus
  the line "there is no record button" is the clearest part of the window. He would press 1, 2, play, then 3.
  He hesitates over: the orange "Keep as new idea (K)" at the top right (is it a different Keep?); "Practice"
  in the top bar (a mode? a button?); "Blocks", which is a word he has never used; and the Agents panel, which
  shows a command line (`sj mcp --session '/private/tmp/...'`), a full file path he does not need to see.
- "Tighten timing", "Band plays any style" and "Keep as Guitar" all read as what they do.

## The evening (step 3), in short

Start jamming, 1. Listen, 2. Play with a drummer, play, 3. Keep it gave idea A at 117 bpm (G major,
`Em | Am | D | G`). A riff kept with "or: as a new idea" became idea B. He changed B's drummer and A's bass,
tried the card chords (same, typo, Undo, fix), opened A, added Keys, typed chords in the roll, went back to the
song, moved A after B, repeated A, and exported. Every message said what had just happened in plain words.
Nothing started or stopped without him asking.

## What worked well (keep it)

- The red "Nothing changed: "Amm" is not a chord I can read..." message, followed by Undo saying what a second
  Undo would take back. Clicking the field always replaces the old text.
- "Let it go" and its message. The tape labels "from last time" and keeps the date.
- Every music change is fast: everything is under 0.5 s, except Keep (0.45-0.64 s).
- "Show the file" appears next to Export after export.

## Could not test

Sound itself, real guitar input and Cmd+Z. Whether dropping unkept playing after a keep (item 1) is meant to
happen; I only saw the result.

## Timed clicks

| Click | Took (shown after) | Said |
|---|---|---|
| Start jamming | 22-31 ms | "Opened 'Jam on Monday 2'. Your agent now works on this project too." |
| 1. Listen | 8 ms | "Listening to the stand-in player." |
| 2. Play with a drummer | 6 ms | "The drummer plays rock at 117 bpm. Play along, then press K." |
| 3. Keep it (K) | 447 ms; 637 ms | "New idea A: kept 4 bars at 117 bpm in G major." |
| or: as a new idea | 474 ms (304) | "New idea B: kept 4 bars at 100 bpm in A major. Press Loop on its card..." |
| Let it go | 26 ms | "Let go: that playing will not come back next time..." |
| Undo after a refused entry (card / roll) | 5 ms / 13 ms | "Nothing to undo there: that was not put in..." |
| Undo a card chord change | 46 ms (30) | "Undone: the chord change in idea B." |
| Drummer "rock, on the ride" | 310 ms (46) | "Idea B: the drummer now plays "rock, on the ride"..." |
| Bass "Steady eighths" | 112 ms (39) | "Idea A: the bass now plays "Steady eighths"..." |
| Undo / Redo (bass) | 69 ms / 46 ms | "Undone: the bass change in idea A." / "Redone: ..." |
| Open (idea A) | 29 ms | "Opened Idea A in its own panel below, looping..." |
| + Add a part / Keys | 11 ms / 107 ms | "Idea A: a keys part holds the chords." |
| Back to the song | 7 ms | (the panel closes) |
| Move later | 326 ms (44) | "Idea A now comes after Idea B." |
| Repeat it | 243 ms (41) | "Idea A now plays twice in a row here." |
| Export | 200 ms | "The song is saved as "Jam on Monday 2.wav" (0:32)..." |
