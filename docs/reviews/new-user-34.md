# Round 34: a first-time user review

**Would he turn tonight's ideas into a song with this? Yes.** Starting from the start page he kept three
ideas (the third the E-minor riff E5 | Am | B5 | E), named them Verse, Chorus and Bridge, and added an intro
and an outro set to fade. He put the Chorus bass in every part, balanced the mix and exported a 0:44 song. That took
about 25 clicks. Every click answered in under 0.9 s, except Move (1.0 s). Round 33's four top items are fixed:
- Playing he didn't keep came back whole after the app died.
- The riff is no longer called a key change.
- Move lands in the right key.
- Before starts two bars early and shows the old chords.

What still costs him: chords the agent writes are not checked for key. The key on an idea's card is still
wrong for his riffs. The "may clash" note leaves him with nothing to do about it.

Runner: the frozen `drive-review` and `sj-review`, run on one scratch projects folder, which I deleted at the
end. No sound was played. SAW means I saw it on screen or in the status line. GUESS means it is my reading of why.

## The five things that slow him down most

1. **The agent can put a part in a far key without a word** (SAW, g1-warn). In "First jam" an agent set Idea B
   to `Bb | Eb | F | Db` in a song whose other ideas are in G and A. He pressed Keep song changes: no "key
   changes where they meet" line and no Move button. Yet a dropped file in D minor got both at once (k1-song).
   GUESS: the key check still reads the key of the *recorded playing*. The agent changed only the chords, so the
   check never fires. *Change:* when a part's chords change, judge it by its chords like everything else. Say it
   in the SONG DRAFT bar, before he keeps it.
2. **The key on an idea's card is wrong for his riffs** (SAW, h2-cardC, b2-kept). The riff E5 | Am | B5 | E
   sits in E minor (the brief's own example), but the card says "E major". The riff E|A|D|G|E|Am|D5|G was kept
   as "in A major" (status line and card). The Song tab no longer complains, so the label is only cosmetic, but
   it is the first thing he reads about his idea. A guitarist who knows his riff is in E minor stops trusting
   the app. *Change:* make the card and the Keep line use the same chord-based reading as the key check.
3. **"Your recorded guitar was played over the old ones (they may clash)" leaves him stuck** (SAW, f1-draft,
   k3-agent). The note works and names the part correctly ("Chorus: new chords, but..."). But it is small grey
   text under the draft bar and offers no next step. He can only guess between Before/With, Undo, or playing
   it again. *Change:* add one plain step next to it: "Play it again over the new chords" (opens the part with
   Play a part myself), or "Keep your playing, undo the chords".
4. **Dropped recordings turn into huge parts at other tempos** (SAW, k1-song). Three dropped files became
   ideas of 50 bars at 132 bpm, 12 bars at 116 and 39 bars at 104. All three went into the song before the
   outro, and the song grew from 0:41 to 4:06. A key warning appeared for the D-minor one. Nothing was said about
   the length or the tempo jumps between parts. *Change:* when an idea is more than about 16 bars or more than a
   few bpm off the song, say so on Keep, and offer "keep it as an idea, not in the song".
5. **Intro and outro are plain copies, and a few names are still lower case** (SAW, i7-song, i2-named).
   - "An intro: 4 bars of Verse" is the Verse again, with full drums and full guitar. The outro is the Bridge
     again with a fade. A musician would want the intro thinner (no guitar, or drums only) and the outro to end
     on the home chord. After an intro exists, the menu offers "An intro: 4 bars of Intro, before everything", a
     second intro made from the first.
   - "Name it" lists intro, verse, chorus... in lower case. The status line says "Idea A is now called verse."
     while the timeline, menus and Agents panel all say "Verse".
   - The bass styles have two sets of names. The Jam card says "Half-time, Root and fifth, Steady eighths". The
     part editor says "With the kick drum, Steady eighths on the root, Root and fifth, Walking...".
   - *Change:* capitalise the menu and the status line. Make the intro a thinned-out version (drums and bass
     only), with a choice in the menu. Use one set of bass names.

## Round 33's items, re-checked

| Item | Result |
|---|---|
| Playing not kept, unclean exit | FIXED (SAW, b2-reopen/b2-kept). Played an 8-bar riff, waited 4 s and ended the run without close. On reopen: "still had playing you did not keep, from 11 s ago (17 s). It is back on the tape". The Keep button (738 ms) kept "8 bars at 117 bpm". The tape still shows its "from last time" label after the keep (minor). |
| Keep button after a reopen | FIXED, see above. |
| E-minor riff over E-A-D-G flagged as a key change | FIXED in the Song tab, no warning. The card still says "A major" (item 2 above). |
| "Move ... to" | FIXED (SAW, k2-moved). A dropped D-minor song: "Move Idea F to G major" moved it 2 up, to E minor, which sits with G. It still names the chords that stand out: "(The E, A, G#m, Gm, B, Fm chords still stand out.)" "2 semitones" is a word he may not know; "two frets up" would be his word. |
| Agent changes chords under a recording | FIXED (SAW, f1-draft): the draft bar warns (item 3 above). |
| Before / With | FIXED (SAW, f2-before, f3-with). Before starts at 21.2 s, two bars before the changed Idea C, and the timeline shows the old chords Em C G; With shows C G Am. |
| Export with a fade | FIXED (SAW, j3-export): "...(0:44). It fades out at the end, as you set." |
| One name per part | Mostly fixed: "Chorus" in the draft bar, the Agents panel ("wrote the section Chorus"), the title, the In every part line and Undo. Lower case only in Name it (item 5). |

## Every timed click

| Step | Click | Took | Line he read |
|---|---|---|---|
| Crash check | Listen | 2 ms | |
| | Play with a drummer | 7 ms | |
| | Keep it (K), after reopen | 738 ms | New idea A: kept 8 bars at 117 bpm in A major. |
| | Keep (K), strum | 534 ms | New idea B ... Meant it on top of Idea A? Undo, then K. |
| Agent draft | Hear it: Before | 68 ms | Playing the song as it was before your agent's changes. |
| | With the changes | 143 ms | Playing the song with your agent's changes. |
| | Undo song changes | 131 ms | Song changes undone. |
| | Keep song changes | 7 ms | Kept the song changes. |
| Fresh evening | Start jamming | 84 ms | Opened 'Jam on Monday'. Your agent now works on this project too. |
| | Listen | 11 ms | Listening to the stand-in player. |
| | Play with a drummer | 8 ms | The drummer plays rock at 117 bpm. |
| | Keep it (K), strum | 634 ms | New idea A: kept 4 bars ... in G major. |
| | Keep (K), arpeggio | 884 ms (shown 432) | New idea B ... |
| | Keep (K), riff | not captured | Idea C, E5 \| Am \| B5 \| E, card "E major" |
| Song tab | Click Idea A's name | 9 ms | Looping Idea A. |
| | Name it > verse | 179 ms | Idea A is now called verse. |
| | Idea B > chorus | 7 + 159 ms | Idea B is now called chorus. |
| | Idea C > bridge | 3 + 102 ms | Idea C is now called bridge. |
| | Add an intro or outro | 8 ms | menu |
| | An intro: 4 bars of Verse | 127 ms | Added an intro ... |
| | An outro: 4 bars of Bridge | 137 ms | Added an outro ... |
| | Ending > It fades out | 6 + 131 ms | The song now fades out over its last part. |
| Chorus opened | Bass | 8 ms | |
| | Plays menu > Steady eighths on the root | 3 + 168 ms | Chorus: the bass now plays steady eighths on the root. |
| | In every part | 206 ms | The same bass now in 4 more parts: Intro, Verse, Bridge, Outro. |
| | Undo / Redo | 76 / 108 ms | Undone / Redone: putting the bass of Chorus in every part. |
| | Back to the song | 8 ms | |
| Finish | Balance it for me | 301 ms | Balanced against the drums: the bass louder, the guitar quieter. |
| | Export | 267 ms | The song is saved as "Jam on Monday.wav" (0:44) ... fades out at the end. |
| Key | Move Idea F to G major | 1030 ms (shown 111) | Idea F moved 2 semitones up to sit in G major ... |

## What still confuses him or makes him wait

- "Your agent now works on this project too" appears when he opens his first jam, before any agent is
  connected. The Agents panel says "No agent has worked here yet." (SAW)
- "Tempo wrong? maybe 59 bpm / 234 bpm" on the riff's card is noise when the drummer's tempo was known (SAW, h2-cardC).
- Nothing makes him wait: Move is the only click near one second.

## What a musician would still miss before calling it finished

- An intro and outro that sound like an intro and outro (see item 5), and an ending on the home chord.
- Any change in energy between parts. In "First jam" every part had the same drum intensity (0.6), no fill and
  no crash where it starts (agent view). GUESS: the same holds for this song, whose drums look alike part to
  part on the timeline. A chorus that does not lift reads as a loop.
- A way to play a second guitar or a solo over the whole song from the Song tab. "Play a part myself" exists
  only inside one part.
- Hearing the export: it is saved, but nothing on screen offers to play the file.

## Not tested

- How Move behaves on his own *played* riff in a far key: the stand-in always plays in E minor. Move was tried
  only on a dropped file (D minor).
- The capture time for keeping the third (riff) idea: the runner output was cut off.
- Anything about sound: no audio was played. Nothing about how the fade, Balance or the moved part sound was heard.
