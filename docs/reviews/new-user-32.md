# Round 32: a first-time user review

**Would he turn tonight's ideas into a song with this? Yes.** From "Start jamming" to an exported song with an
intro, verse, chorus and a fade took four short runs and about 15 clicks. Every click answered in under half a
second. Naming parts, the intro and outro, the ending and Balance all say plainly what they did, and they all
undo. What still costs him is the order the song gets built in, a key warning that cries wolf, and lost playing
after a crash.

Runner: the frozen `drive-review`, in one scratch projects folder (deleted at the end). No sound was played.
SAW = seen on screen or in the status line. GUESS = my reading of why.

## The five things that slow him down most

1. **A new idea kept after the song is built goes after the outro and takes over the ending** (SAW, f2-song).
   I kept two more ideas after adding the intro, outro and fade. They went in after "outro", and the fade moved
   onto the last new idea. On top of that, the new ideas were called "idea A" and "idea B" again, although A
   and B were already Verse and Chorus. He now has an outro in the middle of his song and two different "A"s.
   *Change:* put new ideas before an outro. Keep the ending on the outro. Never reuse a letter in a project.
2. **The key warning is not reliable** (SAW, h1-two, h3-menu-over-key). In the evening run he strummed
   Em|Am|D|G (read as "G major") and then a riff E|C5|G|D (read as "D major"). The Song tab warned that "the key
   changes where they meet", but both are plain E-minor playing. A true change (my dropped A-major file) and
   this false one look exactly the same. The keep line also behaves differently each time. The dropped file's
   keep line named the key change, but the riff's K said only "Meant it on top of idea A? Undo, then K."
   *Change:* don't warn when the chords fit the other key's notes (relative and neighbouring keys). Name the
   change at keep time every time, or never. "Key is a guess" is already printed on the card; the warning
   should be as modest.
3. **Playing he hadn't kept is lost if the app dies** (SAW, b2-reopen). Steps: keep a strum, play a riff without
   keeping it, end the run without closing. On reopen the tape was empty, and K said "Nothing to keep yet." After
   a proper close the same playing comes back with a clear line (b4-reopen). GUESS: the tape is only saved on
   close. *Change:* save the tape every few seconds while listening, which is the one thing "no record button"
   promises.
4. **Picking the name a part already has renames it "-2"** (SAW). Choosing chorus again for Chorus gave "Chorus
   is now called chorus-2.", and the Jam card read "Verse-2" in the same way. Undo fixes it, but he did nothing
   wrong. There are also mixed spellings: ""verse"" in quotes and lower case in one line, "Verse" in the next,
   and lowercase "intro"/"outro" beside "Verse"/"Chorus" in the song strip. *Change:* picking the current name
   does nothing. Use one capitalised spelling everywhere.
5. **Small leftovers that make him squint.** The export line says "The last chord rings for 3 s after the
   final bar" while the ending is set to "fades out" (h3-export). The mixer boxes still read "-8.0 dB"
   (e1-balanced). The drum grid's beat labels read "1 2 3 4 | 2 2 3 4", so the bar number replaces beat 1. The
   top bar says "bar 6" while the grid says bars 3-4 of the verse (g3-playing). *Change:* name the fade in the
   export line, show words or nothing in the mixer boxes, keep "1" on the downbeat, and show part bars in the
   top bar while a part loops.

## Timed clicks

| Click | Time | What it said |
|---|---|---|
| Start jamming | 52 ms | Opened 'Jam on Monday'. |
| 1. Listen | 10 ms | Listening to the stand-in player. |
| 2. Play with a drummer | 8 ms | The drummer plays rock at 117 bpm. Play along, then press K. |
| 3. Keep it (K), with the drummer | 463 / 505 ms | New idea A: kept 4 bars at 117 bpm in G major. |
| Click a part's name (loop it) | 8-9 ms | Looping idea A. Press Space to hear it. |
| Name it > verse | 108 / 145 ms | Idea A is now called verse. |
| Name it > chorus | 85 / 124 ms | Idea B is now called chorus. |
| Undo / Redo (naming, outro, ending) | 47-59 ms | Undone: naming Idea B chorus. / Undone: adding the outro. / Redone: ... |
| Add an intro | 123 / 161 ms | Added an intro: 4 bars of Verse, before everything. Click its name to hear it; ... |
| Add an outro | 172 ms | (the same, for Chorus, after everything) |
| Ending > It fades out | 77 / 92 ms | The song now fades out over its last part. |
| Balance it for me | 354 ms | Balanced against the drums: the bass and guitar quieter. Undo puts the levels back. |
| Undo after Balance | 3 ms | Undone: balancing the parts. (every level back) |
| Hear the change | 6 ms | Playing from just before Idea B. (playhead 37.4 s, just before B at about 39 s) |
| Drum step, one click | 4-13 ms | "verse": a snare hit put in. / made louder. / made softer. / taken out. |
| Drum page "bars 3-4" | under 10 ms | (the page changes; nothing is said) |
| Export | 129 ms | The song is saved as "Jam on Monday.wav" (0:27). ... rings for 3 s ... |

## Round 31's top items

- **Duplicate idea after a crash: FIXED.** After an unclean exit, K didn't bring back the kept idea a second
  time. But the playing he hadn't kept was lost instead (item 3 above).
- **Small drum steps and wrong messages: PARTLY.** The two-page grid makes each step about 15 pt wide, up from
  7.6 pt (g1-drums), which is clickable but still small. A slow click gets the right words ("made louder",
  "taken out"). Four quick clicks get no line per click, then one correct summary: ""verse": the drums are as
  they were." No message says which beat changed.
- **Key note only on the Song tab: PARTLY.** It now has its own yellow line with "Hear the change", and that
  button does exactly what it says (f3-hear). The dropped A-major file said it at keep time. The riff's K did
  not, and the warning itself fired on a false change (item 2). The advice is still only "play it again in G
  major"; there is no one-click way out.
- **Tempo guesses with the practice drummer: FIXED.** Cards kept with the drummer show only "Tempo wrong?"
  (h1-two). Ideas kept without the drummer still offer "maybe 58 bpm / 234 bpm" (c5-jam), which is fine.
- **"-8.0 dB" boxes: NOT FIXED. Agents command: FIXED** (it shows "sj mcp", and Copy gives the whole command).
  **Ring-out: FIXED**: the exported file was 27.6 s for a 25 s song.

## Notes by step

- **Shaping a song.** Naming lives behind a small "Name it" button that only appears after clicking a part's
  name. He found it because the hint says "Click a part's name to loop it: Repeat, Move and Take out then show
  here." The menu (intro/verse/chorus/bridge/solo/outro) is clear. The Jam card follows the new name at once
  ("Verse", "Chorus", d3-jam). Intro and outro are 4-bar copies of Verse and Chorus, band and guitar both
  (d2-introoutro). They have no Jam card, so he can't loop the intro from Jam. Every Undo line names what it
  undid.
- **Balance.** I pushed the bass up to +6, pressed Balance, then Undo. It's clear: one line says which parts
  moved, and Undo puts back all of them at once (e1-balanced). The button also shows in an empty project, where
  it can do nothing useful.
- **Key change.** I couldn't strum in A with the runner (its `play` is always in E minor), so I dropped a
  generated A-major strum (A D E A). Keep line: "It is in A major; your other ideas are in G major, so the key
  changes where they meet." The Song header loses its "in G" once there are two keys. The dropped file was
  kept as 5 bars because of its tail.
- **Drum grid.** A page he picks stays picked while he clicks. When he presses play, the grid follows the
  playhead with a white line (g4-p2). In one earlier run (g3-playing) no line was drawn on the picked page
  while bar 2 played. That is fair, since bar 2 is on the other page, but he might think the grid stopped.
- **The short evening.** Start jamming, Listen, Play with a drummer, strum + K, riff + K, Song tab, name verse
  and chorus, add an intro, Ending > fades out, Export. Each step answered at once. The key warning (a false
  one) was the only puzzling line. The song lasts 0:25 and the file 0:27.

## What a real musician would still miss

1. **Recording a new take of one part in place.** He wants to play the chorus again over the band, inside the
   song, without the new take landing after the outro.
2. **A real ending.** A last hit or held chord on beat 1 after the final bar, rather than just letting the last
   bar ring, fade or stop.
3. **A two-bar count-in** before playing with the drummer, and before "Hear the change".
4. **Moving a part to another key** (the brief for this exists, `10e6e2b`), instead of "play it again".
5. **Hearing a sketch of the whole song with bars counted per part** ("verse bar 3"), so he knows where he is
   when he comes in.

## Not tested

- Real sound or a microphone: never played, as the brief requires. Whether the fade and the 3 s ring sound
  right is unheard.
- A wider window where the drum grid shows all bars at once.
- Agent calls (`sj-review`). Nothing in this round needed them.
