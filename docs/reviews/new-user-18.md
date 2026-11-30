# New user, round 18: louder blocks, cleaner chord typing, first-run start area

**Would he turn tonight's ideas into a song with this?** Yes, and he would start faster than last round.
The new start area works on the first try: Listen, Play with a drummer, Keep it. Each step answered in
milliseconds, and the first Keep came back as a clean `Em | Am | D | G` in 4 bars. A fresh project
reached an exported WAV in about a dozen actions. A phrase played over a running loop now comes back at
the right length with clean chords. A typed chord replaces the old notes instead of stacking on them.
The costliest problem is now tempo. The drummer always starts at 117. A phrase played at 100 gets
squeezed into 117 and comes back as 5 bars with chords smeared across the bar lines. The idea it hurts
has no "Tempo wrong?" button, even though two messages send him to it.

SAW = seen on screen; GUESS = my reading. Pictures: `docs/reviews/new-user-18/`. Frozen runner, no sound.
The made-sound flow (round 17 item 5) was **not checked** this round. It needs an agent to write an
instrument from scratch, which did not fit in the time.

## The five things that slow him down most

1. **The drummer's tempo is fixed at 117, and a phrase played slower is squeezed to fit.** (SAW, 22, 23, 25.)
   - In "Rainy evening" I played a 4-bar strum at 100 bpm over the drummer. Keep said "kept 5 bars at 117 bpm
     ... you played at about 100 bpm, not the drummer's 117 ... set it right with "Tempo wrong?" on the
     card." The chords came out `Em | Am | Am D . . | D G | G`.
   - Idea A's card has no "Tempo wrong?" button (23). Idea B, kept later, does have one (26).
   - The top-bar Tempo button only repeats "use "Tempo wrong?" on its card" (4 ms, nothing to set).
   - The part panel's Tempo spinner was the only place left. Double-click, type 100, Enter gave
     "Idea A now plays at 260 bpm." (25). GUESS: the typed digits were added to "117" instead of replacing it.
     That may be the runner, but it is what a fast typist would also hit.
   - *Change:* in step 2, let the first strum set the drummer's tempo, or offer "count me in at..." with a
     tap. Always show "Tempo wrong?" on a card whose Keep message points to it. Make the Tempo button
     open a number he can type.
2. **A melody kept with the loop stopped still comes back wrong.** (SAW, 10, 11.)
   - In "Friday night" I played a 4-bar single-note line with idea A set to loop but stopped. It came back
     as a 2-bar new idea with chords `E5 | E5 . . F#5`, marked "try 2 of 2 / Keep all". The status said
     "You played it 2 times; this is pass 2, the cleanest".
   - The Keep tag beside the K button said "on top of idea A", but K made a new idea.
   - While the loop is playing, the tag reads well: "chords: a new idea · a melody: on top of idea A" (11).
   - *Change:* show the stopped-loop rule in the tag ("a melody: a new idea"). Treat a 4-bar line as one
     pass, not two, when it doesn't repeat. For a single-note idea, show root chords, not one "5" per note.
3. **Typed chords now replace the old notes, but the label and Undo stray.** (SAW, 16, 17.)
   - In Rise's 8-bar chorus, Am typed at bar 3 beat 2 replaced the organ's D notes there, with no stacking.
     The status said "The part's chords are now C | G | D Am | Em".
   - Bar 7's label also changed to "D Am", but the keys in bar 7 still play D (GUESS: the 4-chord list
     repeats over 8 bars).
   - "Plays" switched to "Your written notes" without saying so.
   - Undo (353 ms) brought everything back: notes, "Held chords" and chords. But it also left the window
     "Looping chorus" with the playhead at bar 33.
   - Messages still open with an id-like `"chorus":`.
   - *Change:* store an 8-bar chord list when the chord is typed in one bar, so the label covers only that
     bar. Say "the keys now play your written notes" in the status. Leave the loop and playhead where they
     were on Undo. Use the section's name the way "Idea A" is used.
4. **Comparing blocks works, but nothing confirms it.** (SAW, 18, 19.)
   - Rise's Blocks panel is grouped per instrument, with plain descriptions and slider ends like
     "off ... crunch". "With blocks / Without" sit at the top with the hint "The same with every block off,
     to compare". Both answer in about 10 ms.
   - Under "Without" the cards grey out, but each still shows a blue "On". He will wonder if it worked.
   - Neither moving a slider (Riff Amp 45% to 83%) nor pressing Without writes a status line.
   - The demo's Agents panel is full of the demo maker's old lines ("kept the draft "Mix Glue" 19 min ago",
     "1 try did not work"), which read like his own history.
   - *Change:* under Without, show "Off" or "skipped" on each card, plus a status line like "Hearing
     everything without blocks. With blocks brings them back." Clear the demo's agent history when it is copied.
5. **Small guesses between ideas and the song.** (SAW unless marked.)
   - A reopened project lands on the Song tab, and Space plays the song through once instead of looping (09).
   - The Loop button on a card only sets the loop; Space is still needed. The status then says "Click its
     name again to play on through", but on the Jam tab it is a button called Loop, not a name.
   - The only way to repeat or reorder a part is right-click, and that hint is in small grey text. The
     runner can't right-click, so this is untested.
   - Export (216 ms) said "(0:25)" while the song header says "0:18". GUESS: a tail of silence or ring-out.
     He will ask where the 7 seconds came from.
   - Studio words still leak: "The timing was loose (29 ms)", and the mixer shows "-8.0", "+0.0".
   - Idea letters skip after Undo (A, B, C, D, F).
   - *Change:* reopen on Jam with the last idea looping. Make Loop on a card start playing. Say what the
     export adds ("with 7 seconds of ring-out"). Drop the ms and the mixer numbers.

## Round 17's top items

| Round 17 item | Now | What I saw |
|---|---|---|
| 1. Phrase over the loop kept as 5 bars, garbled chords | PARTLY | Over a playing loop: 4 bars, `Em \| Am \| D \| G` (13), and a melody went on top as a 4-bar lead (12). With the loop stopped: melody became 2 bars of "E5" chords (10). |
| 2. Keep tag / Undo labels mismatch; Undo past open; stale tempo row | PARTLY | Undo past open now asks first, then says "(from before you opened it)": FIXED. Tag wrong when the loop is set but stopped. Ideas C and D grew "Tempo wrong? maybe 148 bpm 163 bpm" after a later run (played at 117). |
| 3. Typed chords stack on the pattern | FIXED | Am replaced the D notes; Undo restored them (16, 17). Label spills into bar 7. |
| 4. Ids in messages, stale status, "rock, sparse 4" chip | PARTLY | "Idea A" in status lines; empty status line on reopen; chips read "rock, steady / rock, half time / rock, sparse / funk, ghost notes". Still `"chorus":` and "(29 ms)". |
| 5. Made sound named, Keep with song draft | NOT CHECKED | Not tested this round. |

## First minute on a fresh project (03-06)

- New project then Create (51 ms) opens "Catch an idea" with 1. Listen, 2. Play with a drummer ("rock at
  117 bpm, or play on your own"), 3. Keep it (K), and a line saying there is no record button. It is obvious.
- 1. Listen: "Listening. When a phrase comes out well, press K." Step 2 turns into "2. Stop the drummer".
  Step 3 kept "New idea A: kept 4 bars at 117 bpm in G major", which then loops.
- After the first idea, the top-bar tempo spinner becomes a "Tempo" button that cannot set anything (item 1).
- The drummer chips re-order after each pick, and funk disappeared from idea A's list. Mildly confusing.

## Every timed click

| Where | Click | Took | Result |
|---|---|---|---|
| Start | Create (new project) | 51 ms | Start area shown |
| Fresh project | 1. Listen | 4 ms | Listening hint |
| Fresh project | 2. Play with a drummer | 3 ms | Drummer at 117 |
| Fresh project | 3. Keep it | 1233 ms | Idea A, 4 bars, clean chords |
| Reopened project | Undo (first) | 20 ms | Asks before reaching past the open |
| Reopened project | Undo (second) | 93 ms | "Undone: the last change to the song (from before you opened it)." Doesn't say which change |
| Start | Open demo Rise | 2674 ms | Slowest click of the session |
| Rise, chorus | Keys · Organ | 7 ms | Piano roll |
| Rise, chorus | Undo typed Am | 353 ms | Notes back; loop moved to the chorus, playhead at bar 33 |
| Rise, Blocks | Without | 12 ms | Cards grey, still "On", no status |
| Rise, Blocks | With blocks | 7 ms | Back, no status |
| Rise | First Undo after open | 945 ms | Ask message |
| Rainy evening | Create | 80 ms | Start area |
| Rainy evening | 1. Listen | 8 ms | Listening |
| Rainy evening | 2. Play with a drummer | 7 ms | 117 bpm |
| Rainy evening | 3. Keep it (phrase at 100) | 939 ms | 5 bars squeezed to 117 (item 1) |
| Rainy evening | rock, half time | 168 ms | "Idea A: the drummer now plays ..." |
| Rainy evening | Steady eighths | 98 ms | Bass changed |
| Rainy evening | Tempo (top bar) | 4 ms | Points to a missing button |
| Rainy evening | Open (card) | 15 ms | "Opened Idea A in its own panel below, looping." |
| Rainy evening | Undo tempo (ask / do) | 9 / 96 ms | Back to 117 |
| Rainy evening | Listen | 8 ms | Listening |
| Rainy evening | Keep as new idea (K) | 1238 ms (shown 802) | Idea B, 4 bars, `Em \| Am \| D \| G` |
| Rainy evening, Song | Export | 216 ms | "Rainy evening.wav" (0:25), "Show the file" |
