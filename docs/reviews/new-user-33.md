# Round 33: a first-time user review

**Would he turn tonight's ideas into a song with this? Yes, but not one he'd play to a friend without fixing
the key of the riff part by hand.** He went from Listen to an exported 0:52 song: three ideas, an intro, named
parts, the same bass in every part, a fade, Balance, and a late fourth idea. Every click answered in under
three quarters of a second, and everything undid. Round 32's naming, letter and outro problems are gone. What
still costs him is the key: the riff is flagged as a key change, "Move to G major" turns it into a part with
an F major chord, and later the agent swaps that part's chords under the recording without a word. Playing he
didn't keep is still mostly lost when the app dies.

Runner: the frozen `drive-review`, run on one scratch projects folder, which I deleted at the end. No sound was
played. SAW means I saw it on screen or in the status line. GUESS means it is my reading of why.

## The five things that slow him down most

1. **Unkept playing after a crash comes back as a scrap** (SAW, b4-reopen, b4-kept). He played a 13 s riff,
   waited 75 s and the app died (the run ended without `close`). On reopen the line said ""First jam" still
   had playing you did not keep, from just now (1 s). It is back on the tape". The tape showed a sliver. K
   kept "1 bar at 113 bpm in E major", which is not his riff. The same riff ended with a proper close came
   back whole (9 s). A riff played less than a minute before the crash came back with nothing at all
   (b2-reopen: "Nothing to keep yet"). GUESS: the minute save writes only what is new since the last save, or
   it cuts the tape at the save point. *Change:* save everything on the tape since the last keep, and save
   within seconds, not a minute. The window promises him there's no record button.
2. **"Move to G major" makes the riff part worse, not better** (SAW, d2-song, e1-moved). He strummed
   Em|Am|D|G, then played a riff over E|A|D|G (read as "A major"). The Song tab warned "Idea C is in A major,
   the rest in G major: the key changes where they meet." He took the offered fix. Then "Idea C now plays in G
   major. Your recorded playing in it was moved to match" and the chords became **D | G | C | F**. F major is
   not in G major, and his E-minor riff now sounds a step lower than he played it. GUESS: E|A|D|G is E-minor
   (Dorian) playing, so the warning is still false. The cure moves the right notes by the wrong amount, because
   it trusts the guessed key. *Change:* don't warn when the chords share most notes with the song's key. When
   moving, choose the shift with the fewest out-of-key chords, and say in the line which chord will stand out.
3. **The agent changed the Bridge's chords under his recorded riff and nothing noticed** (SAW, h1-draft). I
   called `set_section` bridge chords "C | G | Am | D". The Bridge still plays his pitch-shifted riff, which
   spells D|G|C|F. The draft bar says only ""bridge": new chords". There's no warning in the bar, the Song tab
   or the Agents panel ("wrote the section "bridge""). GUESS: the band and the guitar now clash in all four
   bars. *Change:* when chords change in a part that holds recorded playing, say so in the draft bar ("your
   playing in Bridge was played over other chords"). The same applies to the agent tool's answer.
4. **"Hear it: Before" plays the old song but shows the new one** (SAW, h2-before). Before and With switch in
   about 0.1 s, and Undo song changes, Undo and Keep all work and say so. But while Before plays, the timeline
   still shows the new Bridge chords, so what he hears and what he reads differ. Both start from bar 1, so
   comparing the chorus means waiting about 17 s each time. *Change:* draw the old chords while Before plays.
   Start at the first changed part, or offer to (the changed parts are already underlined in yellow).
5. **Small leftovers.** Clicking the "Keep  (K)" button once after a reopen did nothing and said nothing
   (8 ms), while the K key worked. The export line still says "The last chord rings for 3 s after the final
   bar" with the ending set to fade out (g3-export). Spelling is still mixed: "called verse", "Opened
   "verse"" and "intro"/"outro" in lower case beside "Verse"/"Chorus". The keep line for the A-major riff
   didn't mention a key change, but the Song tab did. The outro copies the last part (Bridge) with its F chord.
   *Change:* make the button match the key, name the fade in the export line, and use one capitalised name
   everywhere.

## Every timed click (TOOK = until the window had answered)

| # | Click | Took | What it said / did |
|---|---|---|---|
| 1 | Listen | 2 ms | "Listening to the stand-in player." |
| 2 | Play with a drummer | 7 ms | "The drummer plays rock at 117 bpm. Play along, then press K." |
| 3 | K (strum) | 500 ms | "New idea A: kept 4 bars at 117 bpm in G major." |
| 4 | K (arpeggio) | 610 ms | "New idea B: kept 4 bars at 117 bpm in E minor. Press Loop ... Meant it on top of idea A? Undo, then K." |
| 5 | K (riff, E A D G) | not timed | "New idea C: kept 4 bars at 117 bpm in A major." No word on the key. |
| 6 | Keep (K) button after reopen | 8 ms | Nothing happened, no line |
| 7 | Move Idea C to G major | 228 ms | "Idea C now plays in G major. Your recorded playing in it was moved to match; its timing is unchanged." |
| 8 | Click a part's name | 9 ms | "Looping idea A. Press Space to hear it." |
| 9 | Name it > verse / chorus / bridge | 130 / 133 / 126 ms | "Idea A is now called verse." etc. |
| 10 | Name it > verse again | - | Greyed "verse (its name now)", nothing happens |
| 11 | Add an intro | 155 ms | "Added an intro: 4 bars of Verse, before everything. ..." |
| 12 | Add an outro | 157 ms | "Added an outro: 4 bars of Bridge, after everything..." |
| 13 | Ending > It fades out | 112 ms | "The song now fades out over its last part." |
| 14 | Keep as new idea (K), late | 713 ms | "New idea D: kept 4 bars at 117 bpm in E minor." It went in before the outro. |
| 15 | Double-click Verse (open) | - | "Opened "verse" in its own panel below, looping. ..." |
| 16 | Bass > Steady eighths on the root | 163 ms | ""verse": the bass now plays steady eighths on the root." |
| 17 | In every part | 151 ms | "The same bass now in 5 more parts: "intro", "chorus", "bridge", idea D, "outro". Each follows its own chords. Undo takes it back." |
| 18 | Undo / Redo | 123 / 117 ms | "Undone: putting the bass of "verse" in every part." / "Redone: ..." |
| 19 | Balance it for me | 347 ms | "Balanced against the drums: the bass louder, the guitar quieter. Undo puts the levels back." |
| 20 | Export | 335 ms | "The song is saved as "First jam.wav" (0:52). ... (The last chord rings for 3 s after the final bar.)" |
| 21 | Hear it: Before | 103 ms | "Playing the song as it was before your agent's changes." |
| 22 | Hear it: With the changes | 127 ms | "Playing the song with your agent's changes." |
| 23 | Undo song changes | 93 ms | "Song changes undone. The song is as it was before." |
| 24 | Undo (top bar) | 93 ms | "Undone: the "Undo song changes" (your agent's changes are back)." |
| 25 | Keep song changes | 5 ms | "Kept the song changes." |

## Round 32's top items

- **A late idea goes after the outro: FIXED** (SAW, f5-late). The order is intro, Verse, Chorus, Bridge,
  Idea D, outro, and the fade stays on the outro.
- **Letters reused after naming: FIXED.** After A, B and C were named, the late idea was D.
- **The false key warning: PARTLY.** I didn't replay round 32's exact Em|Am|D|G against E|C5|G|D. Idea B's
  E-minor arpeggio beside the G-major idea A raised no warning (the relative key now counts as the same). But
  an E-minor riff over E|A|D|G was read as A major and flagged, and the fix made it worse (item 2).
- **Unkept playing after an unclean exit: PARTLY** (item 1). Something now comes back, but only a scrap.
- **Re-picking a name: FIXED** (SAW, e3-rename). The menu shows "verse (its name now)" greyed out.
- Export line and mixed spellings (round 32's item 5): NOT FIXED.

## What a real musician would still miss

- **A key he can trust and set.** He can't say "this song is in E minor". Everything follows a guessed key per
  idea, and the guess drives both the warning and the shift.
- **Hearing a recorded riff clash with chords.** Nothing compares his playing's notes with the part's chords
  after a move or an agent change.
- **A second verse that differs**, a last chorus that is bigger, and a real ending chord. The outro is a copy
  of whatever came last.
- **Vocals or a lead line over the top.** Nothing in this evening invited him to add one.

## Not tested

- The "Move ... to" button on the idea card (I used the Song tab line), and its Undo.
- "In every part" for drums, guitar, keys or lead (only the bass).
- `reject_song` from the agent side, and a second agent draft on top of a kept one.
- Opening the exported WAV. I saw the line, not the file.
- Whether the minute save survives longer playing (several minutes, several keeps) or a real crash rather
  than the runner ending.
