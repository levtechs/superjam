# Round 30: simulated first-time user

**Would he turn tonight's ideas into a song with this?** Yes, but the playing that comes back after closing
cannot be kept. Starting from "Start jamming", he exported a 1:19 song (A A E B D, with a keys part on A). No
click made him wait more than 1.0 s. The riff he did not keep does come back now. When he presses K, he gets a
1-bar scrap from the end of the tape and the riff stays unkept. Ideas in G, D and C, one of them at a
different tempo, ran side by side with no word about it.

Pictures are in `docs/reviews/new-user-30/`. Nothing played sound. The scratch projects were deleted at the end.

## Round 29's top items

| Item | Now |
|---|---|
| Unkept playing lost after a keep | PARTLY. He played a riff and then a strum, kept the strum, closed and reopened. The riff came back: ""Jam on Monday" still had playing you did not keep, from just now (13 s). It is back on the tape: K keeps its last phrase, or drag over the tape to pick one." (b2-reopen). Keeping it failed (item 1) |
| Different keys with no word | NOT SEEN. Idea A was read as G major, B as D major and E (a dropped recording) as C major. No message, colour or hover mentioned a key (c1-twoideas, d1-drop). Maybe the app counts these as neighbouring keys. I could not get the stand-in player to play a key further away |
| Two Keeps, and Keep looking ready on an empty tape | FIXED. The first screen has one Keep ("3. Keep it (K)"), greyed until something is played (a2-jam). After a reopen with an empty tape, "Keep as new idea (K)" is greyed too (c5-ideas). Once one idea exists, the row grows again: Keep, "or: as a new idea", "or: chords on top of idea A too" and the small rule line (b2-reopen) |
| Long chord messages | FIXED. "Idea B: the chords are now "E \| C5 \| D \| A \| E \| C5 \| D \| A". The bass follows them. Only 4 of the 8 fit in its 4 bars." Under the field: "Only 4 of the 8 chords play." [Make it 8 bars] (e1-manychords). One click (357 ms): "Idea B is 8 bars now, so all its chords play." (e2-made8) |
| Agent mentioned on every new project | MOSTLY FIXED. Opening says only "Opened 'Jam on Monday'.". The idle hint still says "Play something and press K to keep it. Your agent can do anything here too: just ask it." (c5-ideas) |
| Ring-out note | PARTLY. The note is shorter ("(It ends with 7 s of the last notes ringing out.)"), but the tail is still 7 s: a 1:03 song saved as 1:09 (g2-export) |
| Level boxes in dB | NOT FIXED ("-8.0 dB", a2-jam) |
| Second "Drums" button in the part panel | FIXED (g1-keys: Edit row only) |
| "Getting the sound ready…" | Never seen. Every change landed within 0.4 s, so it may simply never have been needed |

## Unkept playing (step 2)

- Riff, then strum, K: "New idea A: kept 4 bars at 117 bpm in G major." (675 ms). `close`, reopen: the riff
  is back on the tape with "from last time" and "Let it go" (b2-reopen). This part is fixed.
- He pressed K to keep it, as the status line told him. He got "New idea B: kept 1 bar at 118 bpm in D major."
  K had kept the short orange stretch at the right end of the restored tape (one bar, chord "D"), not the riff
  (b3-keepriff). He reopened, and the riff came back again (b4-reopen2).
- He then did what the message offered: "drag over the tape to pick one". The drag left only a thin white line
  and a "Clear mark" button (b7-marked). K kept the same 1-bar scrap again, as idea C, then once more as idea D.
  Nothing said it was a copy of idea B. The riff came back on every reopen ("from 1 min ago (13 s)"). He never
  kept it. I GUESS the runner's drag is too quick to mark a stretch (in round 29 it worked on a live tape), so
  the drag part is unverified. The scrap being kept by K, three times, I SAW.

## The five things that slow him down most

1. **K on returned playing keeps a scrap, not the riff (BLOCKER for that riff).** The status line promises "K
   keeps its last phrase". The last phrase on a restored tape is a 1-bar bit after the riff, probably the
   shortened silence or a leftover of the strum he had kept (b2-reopen, b3-keepriff). He gets "1 bar ... D
   major" and the riff stays behind. Repeated K makes copies with no warning. *Change:* when playing comes back,
   mark the whole returned phrase (the riff) so that K keeps it. Drop scraps shorter than a bar from the
   restored tape. If K would keep the same stretch as an existing idea, say "That is already idea B".
2. **Ideas in different keys and tempos are put together with no word.** The song ran G major at 100 bpm, then
   the dropped recording (C major, 12 bars at 116 bpm), then D major and G again (g3-ordered). The top bar said
   100 bpm throughout. Nothing told him that one part would speed up, or that the keys differ. *Change:* when
   ideas in a song differ in key or tempo by more than a little, say so once in the Song header: "Idea E is
   faster (116) and in C. [Play it at 100]". Also check that the "different key" note fires for G against D
   and C, or explain why it does not.
3. **The Keep row grows back to four controls after the first idea.** The first screen is clean (a2-jam). From
   the second idea on there are "Keep (K)", "or: as a new idea", "or: chords on top of idea A too" and "chords:
   a new idea · a melody: on top of idea A" (b2-reopen). With a mark on the tape, it becomes "Keep as new idea
   (K)" with no choice at all. *Change:* one Keep button with a small arrow for "on top of idea A". Drop the
   rule line.
4. **"Tempo wrong?" offers guesses no one would choose.** He played at 117 and was offered "59 bpm" and "234
   bpm". A 1-bar scrap got "160 bpm". The dropped 116 bpm recording got "74 bpm" (d1-drop). *Change:* offer only
   half and double, and only when the reading is unsure. Hide the button when "key is a guess" and the tempo
   came from the drummer.
5. **Small guesses.** dB on every level box. The Agents panel shows "sj mcp" on a new project, but `sj mcp
   --session 'p30/projects/Jam on Monday 2.sj'` once there is an idea: a file path he does not need. The 7 s
   ring-out. Clicking the left edge of an idea's row in the list (x 70) did not select it; clicking its name
   did. *Change:* plain numbers for levels, always the short command, a ring-out of about 2 s, and make the
   whole row clickable.

## The evening (step 3), in short

Start jamming, 1. Listen, 2. Play with a drummer, strum at 100: "New idea A: kept 4 bars at 100 bpm in G major.
You played at about 100 bpm, not the drummer's 117, so it was kept at your tempo and the drummer follows it."
That reads well. The riff went in with "or: as a new idea" (B, D major), then two more phrases (C, D), and a
dropped recording (E, C major, 116 bpm). He typed eight chords into B and pressed "Make it 8 bars". He changed
B's drummer and A's bass (with Undo and Redo), discarded C, opened A and added Keys ("Idea A: a keys part holds
the chords."). Back on the Song tab he moved E earlier twice, repeated A, and exported (g3-ordered). Every
message said what happened. Nothing started or stopped without him asking.

## What a real musician would still miss (step 4)

1. **Help joining ideas into one song.** Parts at 100 and 116 bpm, in G, D and C, just sit end to end. Nothing
   offers to bring them to one tempo or key, or to add a bar of fill or a pickup between them.
2. **Picking exactly the bit of the tape he wants.** Without a reliable way to keep "that riff, from here to
   there", ideas get lost or turn into 1-bar scraps (item 1).
3. **Song sections with names and an ending.** The song is "Idea A, A, E, B, D". Nothing on screen offers
   intro, verse, chorus, or an ending other than stopping with 7 s ringing out. Without an agent he would not
   know how to make a song start and end like a song.
4. **Takes over the whole song.** Keys can be typed into one part. Playing a solo or a vocal across several
   parts in one go was not in sight on the Song tab.
5. **Knowing it sounds good.** The mix is "-8.0 dB" boxes and sliders. Nothing says whether the guitar sits too
   loud or the bass is lost. That is left to the agent, and with no agent connected he has no guide.

## What worked well (keep it)

- The first screen: one greyed Keep that lights up when there is something to keep.
- The returned playing is labelled "from last time", with "Let it go" beside it.
- "Only 4 of the 8 chords play." with [Make it 8 bars]: one short line and a fix in one click.
- The tempo message on the first keep, and "Move earlier" greyed on the first part.
- Speed: everything is under 0.45 s except the first Keep (0.68-1.0 s).

## Could not test

Sound, real guitar input and Cmd+Z. Whether the tape drag fails only in the runner (b7-marked). Whether the
"different key" note works for keys further apart than G, D and C. The stand-in player gave nothing else.

## Timed clicks

| Click | Took (shown after) | Said |
|---|---|---|
| Start jamming | 49 ms | "Opened 'Jam on Monday 2'." |
| 1. Listen | 19 ms | "Listening to the stand-in player." |
| 2. Play with a drummer | 6-8 ms | "The drummer plays rock at 117 bpm. Play along, then press K." |
| 3. Keep it (K) | 675 ms; 1017 ms | "New idea A: kept 4 bars at 100 bpm in G major. You played at about 100 bpm..." |
| or: as a new idea | 674 ms (379) | "New idea B: kept 4 bars at 100 bpm in D major. Press Loop on its card..." |
| Keep (K) on returned playing | 121 ms | "New idea B: kept 1 bar at 118 bpm in D major." (the scrap) |
| Keep as new idea (K) | 91-122 ms; 519-561 ms | "New idea C/D: kept ..." |
| Idea B in the list | 146 ms | (card opens) |
| Make it 8 bars | 357 ms (53) | "Idea B is 8 bars now, so all its chords play." |
| Drummer "rock, on the ride" | 420 ms (49) | "Idea B: the drummer now plays "rock, on the ride". It loops now: press Space..." |
| Discard (idea C) | 113 ms (47) | "Discarded idea C. Undo brings it back." |
| Bass "Steady eighths" | 231 ms (74) | "Idea A: the bass now plays "Steady eighths"..." |
| Undo / Redo | 119 ms / 100 ms | "Undone: the bass change in idea A." / "Redone: ..." |
| Open (idea A) | 25 ms | "Opened Idea A in its own panel below, looping..." |
| + Add a part / Keys | 11 ms / 187 ms (70) | "Idea A: a keys part holds the chords." |
| Back to the song | 3 ms | (the panel closes) |
| A part's name on the timeline | 7 ms | "Looping idea E. Press Space to hear it." |
| Move earlier | 183 ms (72); 133 ms (53) | "Idea E now comes before Idea D." / "... before Idea B." |
| Repeat it | 400 ms (43) | "Idea A now plays twice in a row here." |
| Export | 312 ms; 380 ms | "The song is saved as "Jam on Monday 2.wav" (1:19). "Show the file" opens its folder..." |
