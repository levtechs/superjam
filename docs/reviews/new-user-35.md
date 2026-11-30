# New-user review, round 35

**Would he turn tonight's ideas into a song with this?** Yes. Start jamming → three ideas → Key → intro/outro
→ names → Balance → Export took under ten minutes of clicking, and nothing took longer than half a second. But the
two key repairs that are new this round (Move, and play-again) leave the song in a state he can't trust. Move
says "moved into E minor" while the flag above it says the part is now in A major. Undo after play-again puts his
old take back over the agent's chords with no warning at all. He would finish the song, but some of it would
clash and he wouldn't know which part.

SAW = seen on screen or in the project files. GUESS = what he would hear or feel, which I could not check (no sound).

## The five things that slow him down most

1. **Move to E minor contradicts itself and gives up after one try (SAW, l1-moved).** The agent wrote
   Bb | Eb | F | Db into Idea B, over his recorded E-minor riff. After "Move Idea B to E minor" (202 ms), the
   status line reads "Idea B moved a semitone down to sit in E minor … (The A, E chords still stand out.)". The
   chords are now A | D | E | C, and the flag right above says "Idea B is in A major, not the song's E minor". The
   Move button is gone, so all that's left is Hear the change / Or leave it. His recording moved down a semitone
   with the chords, but he had played it in E minor over E5 | Am | B5 | E. GUESS: his riff now sits in Eb, under
   chords that still clash.
   *Change:* when the far-off chords were written by an agent over his recording, Move should offer "Go back to
   your chords" first. Only shift the chords, never his take, and never by an amount that leaves the part
   flagged. If the part is still out of key after Move, keep a Move button showing and don't say "sit in E minor".
2. **Undo after play-again brings back the clash silently (SAW, j2-replaced, k1-undo).** "Play your guitar
   again over the new chords" worked (4 ms to start looping; K replaced the take). Then the SONG DRAFT bar
   disappeared, which means the agent's chords were kept without him pressing Keep. Undo (121 ms) correctly
   put the old take back, but neither the bar nor the "may clash" note came back. His old guitar now plays over
   Bb | Eb | F | Db and nothing on screen says so.
   *Change:* after every song change, check the takes against their chords, not only after agent writes. If
   undo restores a take recorded over other chords, bring back the note and its play-again button.
3. **The outro ends on a chord his playing never reaches (SAW, m1-song; GUESS on the sound).** "An outro: 4 bars
   of Idea C, ending on Em" became D | G | A | Em, and it brought his guitar take along. That means a D-major
   arpeggio, then a sudden Em under his last bar. A → Em is not a cadence a guitarist would choose. The status
   line also says "ending on Em" while every other place says "E minor".
   *Change:* make the last two bars of the outro lead home (B7 or D → Em, or the part's own last chord). Drop his
   guitar from the bar that changed, or mark that bar. Write "ending on E minor".
4. **The Key menu and the cards name his third idea's key differently (SAW, g1-keymenu, r1-cards).** The open
   Bridge card says "D major". The Key menu says "Your ideas are in: E minor (3 ideas)". When he picked D major,
   it said nothing was moved and flagged no part, though Verse is Em | Am | D | G and Chorus was E5 | Am | B5 | E
   (h2-dmajor). The menu also lists "Db minor" and "Ab minor", where a guitarist reads C#m / G#m. Only the open card
   shows a key; the closed cards show chords and no key.
   *Change:* count the ideas the way the cards read them ("E minor: 2 ideas, D major: 1"). Flag parts against the
   chosen key using the same rule as the agent flag. Use sharp names for minor keys (C# minor, G# minor). Show the
   key on every card.
5. **Five buttons for one agent change, then the agent's chords are kept without asking (SAW, i1-draft).**
   After the agent's Bb chords, the SONG DRAFT bar (small grey line) plus the yellow guitar note offered Keep,
   Undo song changes and Play your guitar again. The Song tab showed Hear the change, Move Idea B to E minor and Or
   leave it. He has to read two places to work out the order. Recording again (item 2) and Move (item 1) each
   accepted the agent's chords as a side effect.
   *Change:* put a single card on the part: "The agent changed Idea B's chords to Bb … (far from E minor). Hear it,
   Keep, Go back, Move into key". After any of these, say in one sentence whether the agent's chords stayed.

## Every timed click

| Step | Click | Took | Shown after |
|---|---|---|---|
| Start page | Start jamming | 25 ms | |
| Keep arpeggio | Keep as new idea (K) | 1838 ms | 915 ms |
| Leftover playing | Let it go | 99 ms | |
| Song tab | Key: E minor menu opens | 11 ms | |
| | E minor (3 ideas) | 108 ms | 62 ms |
| | D major | 76 ms | |
| | Undo (key back to guess) | 71 ms | |
| Agent's Bb chords | Play your guitar again over the new chords | 4 ms | |
| | Undo (old take back) | 121 ms | 40 ms |
| | Move Idea B to E minor | 202 ms | 51 ms |
| Intro/outro | Add an intro or outro menu | 4 ms | |
| | An intro: 4 bars of Idea A, drums and bass only | 201 ms | 57 ms |
| | An outro: 4 bars of Idea C, ending on Em | 425 ms | 44 ms |
| Names | Click a part's name | 10 ms | |
| | Name it menu | (instant) | |
| | Chorus | 159 ms | 69 ms |
| | Bridge | 174 ms | 77 ms |
| Finish | Balance it for me (second run) | 420 ms | |
| | Export | 457 ms | |

Only the keep is slow: 1.8 s, and the card appears after 0.9 s. The status line says what happened each time.

## Round 34's items, checked

- Idea card keys: Em | Am | D | G is "E minor" and the riff E5 | Am | B5 | E is "E minor" (fixed, b1-three). Typing
  D | G | A | D into Idea C gave "D major" right away (e1-chords). SAW.
- Agent's Bb | Eb | F | Db into an E-minor song: flagged on the Song tab and in the SONG DRAFT bar, and
  "Move Idea B to E minor" was offered (i1-draft). SAW. Move itself: item 1.
- Play-again: the note appears, the button loops the part, and K replaced take t2 with t4 ("Recorded your
  guitar in Idea B again: 4 bars. Undo brings the old take back."). Undo restored t2. SAW. Side effects: item 2.

## Keys named two ways, or not matching what he played

- Bridge card "D major" vs Key menu "E minor (3 ideas)" (item 4).
- "ending on Em" (outro status line) vs "E minor" elsewhere.
- After Move: "sit in E minor" (status line) vs "is in A major" (flag) on the same screen.
- His arpeggio keep came out as 10 bars "G major" (d1-kept). That was because leftover playing "from last time"
  was merged into it, which gave a chord list of ten bars (Em | Am | D | G | G5 | E G | …). G major and E minor
  share their notes, so the name is defensible, but he played an Em arpeggio. "Tempo wrong? maybe 59 / 237 bpm"
  was still offered on a steady take.

## Still confusing, or makes him wait

- After a run ended without closing the window, playing already kept in Idea C came back as "playing you did not
  keep, from 49 s ago". SAW.
- He typed four chords into a 10-bar idea, so they repeat (the status line says "last bar plays G"). Nothing warns him that his
  recorded arpeggio is now under new chords: the clash note only follows *agent* changes. SAW.
- The Name it menu offers "Intro 2" and "Outro 2" for a middle part (o1-name). After renaming, the Agents panel still
  says "wrote the section Idea B" (p1-named). SAW.
- The top bar says "Looping idea B" (lower case) while the cards say "Idea B". SAW.
- Balance on the second run: "The parts already sit well against the drums, so nothing changed." I did not catch
  the first run's message. SAW (second run only).

## What a musician would still miss before calling it finished

- An outro that resolves (item 3), and an intro that leads in: a fill or a pickup bar, not just four bars of
  the verse's drums and bass.
- A real chorus: his "Chorus" is the riff part, now A | D | E | C at the same energy as the verse. Nothing lifts it
  (busier drums, open hats, the bass an octave up). GUESS.
- His guitar starts in bar 5 (the intro is drums and bass only), so there's no count-in or pickup into his
  entry. GUESS.
- Some way to see from the timeline that a take sits over chords other than the ones it was played on.

## Not tested

Sound was never played, so every "clash" and "sounds unfinished" above is a GUESS from the chord names. I did not
time the keeps for Ideas A and B (they were before the timings I kept), "the whole band" intro, the long-idea
Length note, or "Ending: rings out". Export wrote "Jam on Monday.wav" (0:56); I did not open the file.

Pictures: docs/reviews/new-user-35/ (b1-three, d1-kept, e1-chords, g1-keymenu, h2-dmajor, i1-draft, j2-replaced,
k1-undo, l1-moved, m1-song, o1-name, p1-named, r1-cards).
