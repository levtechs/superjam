# Round 31: simulated first-time user

**Would he turn tonight's ideas into a song with this?** Yes. Starting from "Start jamming", he kept three ideas,
changed one drummer and one bass, added keys, moved and repeated parts, and exported a 0:39 song in 18 timed
clicks. Only one click took more than 0.7 s. The riff that comes back after closing is now kept whole. The Song
tab now says when a part is at another tempo or key, and one click fixes the tempo, with Undo. What still
costs him: duplicate ideas after an unclean exit, the narrow drum steps, and a key warning that only says
"play it again".

Pictures are in `docs/reviews/new-user-31/`. Nothing played sound. The scratch projects were deleted. SAW means
I saw it on screen or in the status line. GUESS means I inferred it.

## Round 30's top items

| Item | Now |
|---|---|
| K on brought-back playing keeps a scrap | FIXED. Riff, strum, K, `close`, reopen: ""Jam on Monday" still had playing you did not keep, from 12 s ago (9 s). It is back on the tape..." (b2-reopen). K kept the whole riff as idea B: 4 bars, E \| A \| D \| G (b3-keep). K again: "Nothing new since the last keep..." (b4-again). One gap remains (item 1 below) |
| Keys and tempos joined with no word | FIXED on the Song tab, PARTLY elsewhere. A yellow line under the title: "Idea B plays at 88 bpm; the rest of the song is at 104." [Play Idea B at 104] (d2-song). Also: "Idea C seems to be in A major, the rest in E minor: the key changes there..." (d6-key). The message shown when he keeps an idea in another key says nothing about it |
| Keep row growing to four controls | FIXED. Now "Keep (K)" plus "Keep somewhere else ⏷", which has "As a new idea, even a melody" and "On top of idea A, chords too" (f3-menu). The plain Keep does not say where the take goes |
| Silly tempo guesses | PARTLY. An idea kept on the drummer's tempo shows no guesses (SAW). An idea played alone shows "maybe 58 / 234". An idea kept with the drummer running but played at 104 (drummer at 117) still showed "maybe 52 bpm / 208 bpm" |
| Small items | Idea rows clickable at their left edge: FIXED (28,239 selected A). The tape's "N s ago" labels are readable: FIXED. "-8.0 dB" level boxes: NOT FIXED. The long `sj mcp --session '/private/...'` path in Agents: NOT FIXED. 7 s ring-out at the end of an export: NOT FIXED (g3-export) |

## Brought-back playing (step 2)

- After `close` and reopen, K keeps the riff whole, and a second K says there is nothing new (SAW).
- He clicked the kept phrase on the tape, with Listen off, then pressed K: "That stretch is already kept: it is
  Idea G. Mark another stretch, or play something new." (c3-already). Kept phrases are labelled on the tape
  with their idea's name.
- A drag over the tape again drew only a thin white line plus "Clear mark", and K said "Nothing new". I GUESS
  the runner's drag is too fast, as in round 30. Clicking a phrase works.
- **Gap (SAW, b6-dupe):** one run ended without `close` right after a keep, which is like the app quitting or
  crashing. On the next open the already-kept riff came back as unkept playing. K made ideas C and D, both
  copies of idea B, with no "already idea B" warning. After a proper `close` nothing came back. Oddly, the
  status line was then empty, with no "Opened".

## Parts that do not match (step 3)

- With the drummer at 117 he strummed at 104. Keep took **1724 ms**: "New idea A: kept 4 bars at 104 bpm in E
  minor. You played at about 104 bpm, not the drummer's 117, so it was kept at your tempo and the drummer
  follows it." The message is clear, but the wait is long.
- He played a riff alone at 88, which became idea B in G major (no key note, because E minor and G major count
  as one key). The Song tab said "Idea B plays at 88 bpm; the rest of the song is at 104." He clicked [Play Idea
  B at 104] (452 ms): "Idea B now plays at 104 bpm, like the rest of the song." (d3-fixed). Undo (46 ms):
  "Undone: the tempo change of idea B." Redo (44 ms): "Redone: ...". All of it is clear.
- A third idea at 117 in A major put two notes on one line in small yellow text: the tempo note with its button,
  and "Idea C seems to be in A major, the rest in E minor: the key changes there. Fine if wanted; otherwise
  play it again in E minor." (d6-key). The tempo has a one-click fix. The key has only "play it again".
- Idea B's drummer choices include "rock, on the ride, 92 bpm", a tempo that matches nothing in the song.

## The drum grid (step 4)

- The rows are tall (about 50 points each: Crash, Ride, Hi-hat, Toms, Snare, Kick). The grid is still only
  about 490 points wide for 64 sixteenths, so each step is **about 7.6 points wide** (e1-drums). Every row took
  clicks at both ends (7-240 ms). In a real drummer's groove, hits 7 points apart are easy to miss.
- Four clicks on one snare step cycled it back to the start, but the status said "put in / taken out / put in
  / put in". It never says loud or soft, it lags one click behind, and the crash click said nothing at all
  (e4-cycle-crop).

## The five things that slow him down most

1. **Unclean exit brings kept playing back, and K duplicates it.** After the app quits without its own close,
   K makes silent copies of an idea. Change: write "kept" marks to the saved tape at keep time, not at close.
   Or give K on the restored tape the same "already Idea B" check that a click gets.
2. **Drum steps are too narrow, and the click messages are wrong.** At 7.6 points wide, he misses steps, and
   the status line contradicts what he sees. Change: let the grid scroll or zoom to one or two bars at a time,
   so steps are 25 points or wider. Make each click's message say what that step is now ("snare on beat 2:
   loud / soft / off").
3. **A key mismatch only says "play it again".** The note is small yellow text sharing a line with the tempo
   note. He was not told when he kept the idea. Change: give each note its own line. Say it in the keep
   message ("in A major; the other ideas are in E minor"). Offer [Move Idea C to E minor] next to [Play at
   104], like the tempo fix (GUESS: shifting pitch may sound worse, so let him hear it and Undo).
4. **Keep took 1.7 s when he played off the drummer's tempo, and the card still offered "maybe 52 / 208".**
   That was the only slow click of the evening. The guesses are nonsense once the app has said "you played at
   104". Change: when the keep message has already settled the tempo, show no guesses. Keep the fast path
   under 0.7 s, or show "Keeping..." straight away.
5. **Carryovers that say "studio" to him:** "-8.0 dB" boxes, the long path and command in Agents, and a 7 s
   ring-out (a 32.8 s song saved as 0:39). Change: plain level words or no number. Show "Copy" without the
   path. Fade or trim the tail, or ask once.

## One evening (step 5), every timed click

Fresh project, Start jamming, to an exported song (A A C B, keys under A).

| # | Click | Time | What it said |
|---|---|---|---|
| 1 | Start jamming | 124 ms | "Opened 'Jam on Monday 2'." |
| 2 | 1. Listen | 10 ms | Tape runs |
| 3 | 2. Play with a drummer | 8 ms | Drummer at 117 |
| 4 | 3. Keep it (K), strum with drummer | 536 ms | "New idea A: kept 4 bars at 117 bpm in G major." No guesses on card |
| 5 | Keep somewhere else ⏷, menu | (opens) | Two choices (f3-menu) |
| 6 | "As a new idea, even a melody" | 492 ms | "New idea B: kept 4 bars at 117 bpm in A major. Press Loop on its card..." (no key word) |
| 7 | Keep (K), arpeggio | 643 ms | "New idea C: ... in G major." |
| 8 | Drummer "rock, half time" on C | 155 ms | "Idea C: the drummer now plays "rock, half time". It loops now: press Space to hear it." |
| 9 | Bass "Steady eighths" on C | 98 ms | "Idea C: the bass now plays "Steady eighths"." |
| 10 | Idea row A, left edge | instant | Selected A |
| 11 | Open | 9 ms | "Opened Idea A in its own panel below, looping..." |
| 12 | + Add a part | 8 ms | Guitar / Keys / Lead appear, no status line |
| 13 | Keys | 161 ms | "Idea A: a keys part holds the chords." (g1-keys) |
| 14 | Back to the song | 3 ms | Song tab: B in A major, key note shown (g2-song) |
| 15 | Idea C's name on the Song tab | 15 ms | "Looping idea C. Press Space to hear it." |
| 16 | Move earlier | 96 ms | "Idea C now comes before Idea B." |
| 17 | Idea A's name, then Repeat it | 26 + 269 ms | "Idea A now plays twice in a row here." |
| 18 | Export | 182 ms | "The song is saved as "Jam on Monday 2.wav" (0:39)... (It ends with 7 s of the last notes ringing out.)" |

Other timed clicks: K in step 2, 695 ms. Keep off the drummer's tempo, **1724 ms**. Play Idea B at 104, 452 ms.
Undo, 46 ms. Redo, 44 ms. Drum steps, 7-240 ms.

Notes from the evening: the keys part went under idea A only, and nothing offered to put it under the other
ideas (g2-song). "+ Add a part" gave no status line, but its choices appeared right under it.

## What a real musician would still miss

1. **Hearing it.** None of this was heard. Whether the 104 fix sounds natural (it stretches without changing
   pitch) is unverified.
2. **A key fix as easy as the tempo fix**, or at least a capo-style hint ("play it 2 frets lower").
3. **Parts across the whole song**: put the keys (or a drummer change) under every idea at once.
4. **Names for parts** (verse, chorus) on the Song tab instead of Idea A/B/C, and an ending: a fade or a last
   hit instead of a 7 s ring.
5. **Loud and soft drum hits** that he can see and set, on steps wide enough to hit.

Not tested: real sound, a real guitar, Cmd+Z from the keyboard (Undo and Redo were clicked), and the tape drag
(the runner limit).
