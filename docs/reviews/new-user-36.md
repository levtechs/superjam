# Round 36: a first-time guitarist, one evening (frozen runner, no sound)

**Would he turn tonight's ideas into a song with this?** Yes. He kept three ideas, then added an intro, a Big
chorus and an outro that ends on B7 then Em. He named the parts, balanced and exported a 0:51 file, using about 25 clicks
and no click longer than half a second. What still costs him is the screen after an agent's change. He sees two
warnings about the same clash and about eight buttons. One card still offers a "Move" that does nothing. Another
message promises a "Move" button that is not on the screen.

Pictures are in `docs/reviews/new-user-36/`. Project "Jam on Monday": Idea A strum Em | Am | D | G, Idea B
riff E | C5 | D | %, Idea C arpeggio Em | Am | Bm | Em (at 90 bpm), all three cards reading E minor.

## Round 35's items, checked

- **Clash line**: works and reads well (g1-clash). It says: "Your guitar in Idea A was played in E minor; its
  chords are now in Bb major, so they clash." It sits next to "Go back to the chords you played" and "Play it
  again over these chords".
  - **Go back** puts Em | Am | D | G back and says so (i1-goback).
  - **Undo** brings the clash line back.
  - Play again, K, then Undo also brings the line back with "The old take is back" (j2-undo). Round 35's silent
    clash is **fixed**.
- **Move offered only when it lands**: on the Song tab, yes. A part with a clash gets no Move. A part an agent
  made from nothing in Bb | Eb | F | Db gets "Hear the change / Or leave it" with no Move (k2-newpart).
  - With Bb | Eb | F | Bb it gets "Move Idea D to E minor", which works in 100 ms. The message says "your
    recorded playing with it", but the part has no recorded playing (n1-moved).
- **Key menu**: "Your ideas are in: E minor (3 ideas)" matches the cards. Minor keys are now named C# minor and
  G# minor (e1-keymenu). **Fixed.**
- **D major for an E-minor song** (f1-dmajor): only Idea B is flagged ("Idea B is in E minor, not the song's D
  major", with Move Idea B to D major). Ideas A and C also hold Am, which is not in D major, and their cards
  also say E minor, yet they are not flagged. With all three cards reading E minor and one flagged, it looks
  random to him.
- **Outro** (p1-outro): "An outro: 4 bars of Idea C, then B7 leads home to E minor". The chords are Em | Am |
  B7 | Em and his playing stops at the end of bar 2.
  - On paper that is a real ending, V then I. Nothing is heard in this run, so the sound is unchecked.
  - His playing no longer covers the B7, so the clash from round 35 is gone. **Fixed.**
  - The status line draws a box where "B7 → Em" should have an arrow (the font has no →).

## The five things that slow him down most

1. **One agent change, two warnings, about eight buttons, and a promise the screen does not keep.**
   - After the agent's `set_section` on Idea A (g1-clash) he sees all of these at once:
     - the SONG DRAFT bar (Before / With the changes / Keep / Undo song changes);
     - its grey line: '"Move" on the Song tab puts it in E minor';
     - a yellow "Your guitar in Idea A was played over the old chords" with its own "Play your guitar again over
       the new chords";
     - the red clash line with its two buttons.
   - There is no Move on the Song tab, and the yellow and red lines say the same thing twice.
   - The same false Move promise shows for a new agent part that gets no Move (k2-newpart).
   - *Change:* show only the red clash line when there is a clash. Drop the yellow line. Write the draft bar's
     hint from the same rule that decides whether Move is offered, or leave the hint out.
2. **The idea card still offers "Move to E minor" to a part with a clash, and the button is hidden and dead.**
   - On Idea A's card (g2-card, k1-cardmove) the button sits under Loop and Open ("Mo\ Loop n Open").
   - Clicking where it shows did nothing visible.
   - *Change:* use the Song tab's rule on the card too (no Move when there is a clash), and stop it drawing under
     the other buttons.
3. **Moving the key when he chose it judges ideas unevenly.** D major flags Idea B but not A or C, which share
   the cards' "E minor" and also contain Am. "Hear the change" is the wrong offer here: he picked the key, so there
   is no change between parts to hear.
   - *Change:* when he picks a key, list every idea whose chords are not in it, in one line ("Verse, Chorus and
     Bridge have chords outside D major"). Offer one "Move them all" and one "Go back to E minor".
4. **The intro is not quiet, and the Energy row shows two names for the same thing.**
   - "An intro: 4 bars of Idea A, drums and bass only" opens with Energy at **Normal** (v1-intro), and its drums
     look as busy as the verse.
   - After Big on the chorus the bass is "busier, with octave jumps", but its menu still reads "Root and fifth"
     (u1-big). So the bass is named two ways.
   - Balance made his guitar quieter than the bass (guitar -8.0, bass -4.7). For a guitarist's song that is
     backwards.
   - *Change:* make the drums-and-bass intro Quiet and mark it so. Have the Plays menu name what Big plays, or say
     "Root and fifth, busier". Keep the person's own playing at least level with the bass in Balance.
5. **Small wrong or unclear messages:**
   - "your recorded playing with it" for a part with none.
   - After play again with nothing recorded, Undo shows in red "Could not undo: the song has changed since then."
     (i4-undo2), but nothing changed that he can see.
   - "Undone: the new idea D. K now keeps it the other way." He cannot tell what the other way is.
   - The tempo line has "(1 more parts too)".
   - A steady 100 bpm take still offers "Tempo wrong? maybe 50 / 200 bpm".
   - The drummer choices include "rock, on the ride, 92 bpm" after the Bridge was set to 100.
   - The top bar says "Looping idea A" in lower case where the Song tab says "Idea A".
   - *Change:* fix each wording. Offer half and double tempo only when the reading is unsure.

## Smaller things seen

- The Song tab header drops "in E minor" while a clash is showing (it reads "0:30 · 3 parts"), so he loses the
  key at the moment it matters.
- Energy itself is clear: "Chorus is big: the drums hit harder, with a crash and a fill, and the bass plays
  busier, with octave jumps. Undo takes it back." One Undo takes back both drums and bass.
- Export's message is clear and says why 0:48 became 0:51 (the last chord rings 3 s).

## What a musician would still miss before calling it finished

- **A chorus that lifts in more than drums.** Big changes drums and bass, but his guitar is the same take at the
  same level.
- **A second verse and chorus.** "Repeat it" exists, but nothing suggests a song shape (verse, chorus, verse,
  chorus, bridge, chorus, outro) from three ideas.
- **The riff chorus E | C5 | D | %** sits between E minor parts and is never questioned. That is right musically,
  but the card says E minor while the chord is E major, and he is not told why that is fine.
- **Proof the outro sounds finished**: B7 then Em on paper, never heard.

## Timed clicks

| What | Took | Result |
|---|---|---|
| Keep as new idea (K), from a reopened window | 707 ms | idea kept |
| Undo (new idea) | 65 ms | "K now keeps it the other way." (unclear) |
| Key menu opens | 13 ms | E minor (3 ideas) |
| D major | 87 ms | only Idea B flagged |
| Undo (key) | 67 ms | back to E minor |
| Go back to the chords you played | 67 / 98 ms | chords restored, clash line gone |
| Undo (Go back) | 61 ms | clash line back |
| Play it again over these chords | 7 ms | loops Idea A, "RECORDING AGAIN" bar |
| Undo with nothing recorded | 63 ms | red "Could not undo …" |
| Hear the change | 10 ms | plays from just before Idea D |
| Move Idea D to E minor | 100 ms | moved; message mentions playing it lacks |
| Undo (Move) | 78 ms | "Undone: the key change of Idea D." |
| Undo song changes | 94 ms | song as before |
| Play Idea C at 100 | 387 ms | "Idea C now plays at 100 bpm" |
| Add an intro or outro (menu) | 8 ms | three choices |
| An intro, drums and bass only | 274 ms | added, Energy reads Normal |
| An outro, B7 leads home | 147 ms | Em Am B7 Em, playing stops after bar 2 |
| Click a part name | 8 ms | loops it, shows Repeat / Move / Name it |
| Name it (menu) | 8 ms | Intro 2, Verse, Chorus, Bridge, Solo, Outro 2 |
| Verse / Chorus / Bridge | 174 / 149 / 105 ms | named |
| Undo (wrong name) | 129 ms | "Undone: naming Outro Bridge." |
| Open it | 14 ms | part panel opens below |
| Big | 488 ms (104 ms again) | drums and bass busier |
| Undo (Big) | 82 ms | "Undone: making Chorus big." |
| Balance it for me | 358 ms | guitar quieter than bass |
| Export | 440 ms | Jam on Monday.wav, 0:51 |

Nothing took a full second. What slows him is reading the screen after an agent change (item 1), not waiting.
