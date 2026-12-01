# New-user review, round 38

**Would he turn tonight's ideas into a song with this? Yes. Three ideas became a named song with an intro, a Big
chorus, an outro, a balance and a WAV in about 20 clicks, and only Big and one keep took over a second. Every
round-37 item checked is fixed. What would still cost him trust: a fourth idea slips into the song order without
a word, small leftovers make the song end raggedly (a 5-bar idea, an outro whose guitar stops halfway, an agent
part added after the outro), and "%" in chord fields.**

Frozen `drive-review` and `sj-review`, one scratch folder (deleted). No sound played. Pictures: `new-user-38/`.
## The five things that slow him down most

1. **Keeping a new idea puts it in the song without telling him** (`y0-song.png`). With the song finished
   (intro, verse, chorus, verse, chorus, bridge, chorus, outro), he keeps one more phrase on the Jam tab as idea
   D. When he returns to the Song tab, the timeline has an "Idea D" box between the last Chorus and the Outro.
   The header went from "5 parts, 8 in the order" to "6 parts, 9 in the order" and the song grew 10 seconds. The
   keep message only said it was kept. A guitarist who was just sketching a riff for later now finds it in the
   middle of his ending. *Change:* once the song has a shape (or has been named, balanced or exported), new
   ideas go to the ideas list only. Show "Put it in the song" on the card. If it does go in, say where:
   "...and put it after the last Chorus (Undo takes it out)".

2. **The ending comes out ragged** (`b1-three.png`, `g1-introoutro.png`, `aa1-solo.png`). Three small problems
   add up:
   - K on a 4-bar arpeggio kept **5 bars**: the ring-out tail became a nearly empty fifth bar. That idea became
     the Bridge, which reads "Bridge 5 bars" with a dead bar at its end.
   - The outro ("4 bars of Idea B, then B7 leads home") plays his guitar take for only 2 of its 4 bars, so the
     last two bars are drums and bass under silence.
   - When the agent adds a part (Solo), it lands after the Outro, so the song "ends" and then a solo starts.

   *Change:* trim a keep to whole bars when the last bar is only ring-out (or ask "4 bars or 5?"). Let the
   outro loop the guitar take to its end, or say "your guitar stops after 2 bars". New parts from the agent go
   before the outro.

3. **Picking D major still cannot give a D-major song** (`o1-dmajor.png`, `p1-moved.png`). The wording is now
   right. The button reads "Move the whole song to B minor (the notes of D major)", and after the 469 ms move the
   header, the Key button and the message all say B minor. But between the pick and the move, the header says
   "in D major" while every part is still in E minor ("Nothing was moved"), so the key is named two ways. And a
   guitarist who picked D major wanted D as home. B minor is not what he asked for, and nothing offers a real
   D-major version. *Change:* keep the header on what the chords are in until he acts ("in E minor; you picked
   D major"). Next to the B-minor button, offer "Make it D major (brighter: the chords change)".

4. **"%" in chord fields and cards; the field and the roll disagree** (`l1-big.png`, `x1-chip.png`). The idea
   card and the part panel's Chords field read "E | C5 | D | %". The roll above the notes says "4 D" for the
   same bar, and after a new tempo reading the field reads "Em | % | Am | % | D5 | D | G | %". He doesn't read
   "%" as "same again", and here it is the same chord written two ways on one screen. *Change:* write chords out
   everywhere he sees them, as the roll and the timeline already do.

5. **Clicks that do nothing, and jargon in messages** (`w1-tempo.png`, `t1-again.png`, `ab1-solomoved.png`,
   `l1-big.png`):
   - Under "Tempo wrong?", "Keep at this tempo" (at the same 100 bpm) shows no message, and the
     "maybe 50 / 200 bpm" guesses stay.
   - After an Undo of a keep and a reopen, K does nothing (9 ms, empty status line). The Keep button is still
     orange while the tape says it is empty.
   - Messages: "Solo moved 3 semitones down" and Big's "the rest 2 dB louder".
   - Big takes 1386 ms, the slowest click of the evening.

   *Change:* "Keep at this tempo" should say "Idea D stays at 100 bpm" and clear the guesses. Grey Keep out when
   the tape is empty. Write "moved down to sit in E minor" and "the rest a little louder".

## Every timed click

| Step | Took | What he saw |
|---|---|---|
| Listen | 2 ms | listening |
| K, idea A | 605 ms | "New idea A: kept 4 bars at 100 bpm in E minor" |
| K, idea B | ~600 ms | card "E \| C5 \| D \| %" |
| K, idea C | ~600 ms | 5 bars from a 4-bar arpeggio; "maybe 50 / 200 bpm" on the card |
| Song tab | 72 ms | "in E minor · 0:31 · 3 parts"; "Key: E minor?" |
| Give it a song shape | 917 ms | A B A B C B (1:00), points to Energy: Big |
| Add an intro or outro (menu) | 8 ms | intro with drums and bass / whole band / outro |
| Intro, drums and bass | 523 ms | intro drums as busy as the verse |
| Outro | 277 ms | "...B7 and Em bring it home"; guitar covers 2 of 4 bars |
| Click a part's name | 5 ms | loops it, strip with Repeat / Move / Take out / Open / Name |
| Name it menu, then Chorus / Verse / Bridge | 9, then 381 / 248 / 157 ms | names on the timeline |
| Open it | 14 ms | part panel; Chords field still has "%" |
| Energy: Big | **1386 ms** | "harder drums with a crash and a fill; a busier bass; the rest 2 dB louder" |
| Balance it for me | 550 ms | "the bass came up ... Your guitar stays on top." |
| Export | 625 ms | "First jam.wav" (1:22) "...rings out a little after the end." |
| Key menu, then D major | 8 / 183 ms | header "in D major", "Nothing was moved" |
| Move the whole song to B minor | 469 ms | header and button say B minor, chords Bm... |
| Undo the move | 140 ms | "Undone: moving the whole song to another key." |
| Make E minor the song's key | 243 ms | back to E minor |
| K, idea D | 619 ms | kept; also put into the song order (see 1) |
| Undo new idea | 224 ms | "Undone: the new idea D." (no K line) |
| K after reopen with nothing new | 9 ms | nothing; status line empty |
| K, phrase left from last run + new one | 1568 ms | "kept 9 bars at 99 bpm" |
| Keep at this tempo (same 100) | 11 ms | nothing visible; guesses stay |
| Tempo chip 200 bpm, then Undo | 1163 / 164 ms | "read again at 200 bpm, 8 bars"; guesses gone; Undo clean |
| Go back to the chords you played | 151 ms | "back to the ones you played: Em \| Am \| D \| G" |
| Undo after Go back | 154 ms | agent's SONG DRAFT bar back with Bb chords and the clash line |
| Play it again over these chords | 12 ms | "Looping Verse. Play your guitar again and press K..." |
| Undo while recording again | 5 ms | "Not recording it again: the old take stays..." |
| Undo song changes (agent bar) | 327 ms | "Song changes undone." |
| Move Solo to E minor | 338 ms | "Solo moved 3 semitones down to sit in E minor." |

## Round-37 items checked

- Move names the key it lands in: **fixed** (B minor in the button, header, Key button and message).
- Undo of a new idea: **fixed**, no false K line.
- Balance message: **fixed**, short and consistent. The faders read bass -4.0 and guitar -7.2, explained in the
  hover text (`m2-balancehover.png`).
- Go back then Undo: **fixed**, the draft bar comes back with Bb | Eb | F | Db (`y1-clash.png`, `y2-undo.png`).
- Play it again then Undo: **fixed**, cancels the recording first (`z2-undo.png`).
- Drummer chips: **fixed**, one per sound.
- Tempo guesses after picking a chip: **fixed**. They stay after "Keep at this tempo", though (see 5).
- Song header always names the key: yes. The roll writes chords out, but fields and cards still show "%".
- An agent part in Bb major gets "Move Solo to E minor": **fixed** (`aa1-solo.png`).
- The export note about the last chord ringing out: **fixed**.

## Named two ways, doing nothing, or no next step

- Named two ways:
  - Key: the header says "in D major" while the parts are in E minor.
  - Chords: "%" in the field vs "4 D" in the roll for the same bar.
  - Song: "First jam" in the window vs "Jam" for the agent.
  - Part: "Idea D" on the timeline vs "d" for the agent.
- Doing nothing: "Keep at this tempo" at the current tempo, and K after reopening (with Keep still orange).
- "Add an intro or outro" still offers an intro after one exists.
- No next step: after the D-major pick ("Nothing was moved") there are two buttons, but nothing says which one
  gets him what he asked for.

## What a musician would still miss before calling it finished

- A real ending: the outro's guitar stops halfway, and anything added later goes after it.
- An intro lighter than the verse, a Bridge without a dead fifth bar, and a build into the last chorus.

## Not verified

- Nothing was heard: busy drums and empty bars come from the pictures and the agent's song read-out. The keep
  message for idea D read "kept" only, as far as the runner showed. The window was never resized.
