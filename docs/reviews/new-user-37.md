# New-user review, round 37

**Would he turn tonight's ideas into a song with this? Yes. Three ideas became a five-part song with a quiet
intro, a Big chorus, an outro that leads home, named parts, a balance and a WAV, all in under 25 clicks and
none slow. Most round-36 items are fixed. Two things would still lose his trust: "Move the whole song to D major"
puts it in B minor and then says "D major", and after Undo the status line says K will "keep that phrase on top
of the looping idea" when it does not.**

Frozen `drive-review` and `sj-review`, one scratch folder (deleted). No sound played. Pictures: `new-user-37/`.

## The five things that slow him down most

1. **"Move the whole song to D major" moves it to B minor and then says D major** (`m1-dmajor.png`,
   `m2-moved.png`). In an E-minor song he picks D major in the Key menu. The line reads "None of the parts is in
   D major, the key you chose: they are in E minor." with "Move the whole song to D major" and "Make E minor the
   song's key". The move takes 286 ms. It transposes down a whole step, so every part now reads Bm | Em | A | D
   (B minor, the minor key that shares D major's notes). The header says "in D major", the Key button says
   "Key: D major", and the message says "The whole song moved to D major". So the chords on screen and the name
   above them disagree, and nothing in the song sounds like it is in D major. A guitarist who wanted D major
   meant the I chord to be D. *Change:* when every part is minor and he picks a major key (or the other way
   round), either move to the matching minor key and name it ("Move the whole song to B minor, the minor of D
   major") or offer both: "to D major (the chords change mood)" and "to B minor (same mood, lower)". Whatever
   it does, the header must name the key the chords are in.
   "Make E minor the song's key" works (100 ms) and Undo of the move works (88 ms). Its message, though, repeats
   the whole sentence after "Undone: The whole...", with a capital in the middle of the line.

2. **After Undo, the line about K is false** (`k1-undok.png`). He keeps a phrase as new idea D (531 ms), then
   presses Undo (108 ms): "Undone: the new idea D. K now keeps that phrase on top of the looping idea." Nothing
   was looping, the button still says "Keep as new idea (K)", and K makes a new idea D again. It happened the
   same way twice. *Change:* say what K will actually do, which the button already knows ("K keeps it again as a
   new idea"), and only mention "on top of the looping idea" when an idea is looping.

3. **Balance says "quieter" and "leads" about the same guitar** (`h1-balance.png`). "Balance it for me"
   (362 ms) moves the bass from -8 to -4.7 and the guitar from -4 to -6.7. The message: "the bass louder, the
   guitar quieter. Your guitar now leads, above the band. (The numbers are how far each part is turned from how
   it came in, not how loud it sounds.)". The added sentence is right and helps. But "guitar quieter" and "leads"
   in one line, with the guitar fader now below the bass, read to him as a contradiction. The status line also
   cuts the message off at "Undo puts the level...". *Change:* drop "the guitar quieter" when the guitar still
   ends up on top: "The bass came up to meet the drums; your guitar stays on top." Keep the line short enough
   to fit.

4. **Undo after the card's buttons quietly reaches back past what he is looking at** (`i2-card.png`). An agent
   writes Bb | Eb | F | Db under his kept Verse. Then:
   - **Go back** (127 ms) restores Em | Am | D | G.
   - **Undo** (136 ms) brings the clash back but not the SONG DRAFT bar, so the agent's chords now count as his
     own, with nothing left to say they were an agent's.
   - **Play it again** (12 ms) opens the RECORDING AGAIN bar.
   - **Undo again** (3 ms) silently undoes the Balance from minutes earlier ("Undone: balancing the parts.")
     while the recording bar stays up.

   Each step follows the rules, but he loses track. *Change:* when Undo brings an agent's change back, bring its
   draft bar back too. While RECORDING AGAIN is up, make Undo (or Esc) cancel the recording first.

5. **Small mismatches on the cards and the song strip:**
   - The Verse card offers two drummer chips, "rock, sparse" and "rock, sparse, 100 bpm", for the same thing.
   - Idea C's card says "Tempo wrong? maybe 45/180 bpm" after he has already set it to 100.
   - The chorus chords field shows "%" where the roll above shows "D".
   - During a clash the header drops "in E minor" ("0:48 · 5 parts").
   - A new agent part in Bb major gets "Solo is in Bb major, not the song's E minor." with no button. The agent
     also placed the Solo after the Outro, and the draft line says so only in a long list.
   - The intro copies the verse's chords once and does not follow later changes to the verse.
   - Export says "rings for 3 s".

   *Change:* one drummer chip, with the tempo only when it differs; write the chord out instead of "%"; keep the
   key in the header; give a new part in another key the same Move or Keep button as an old one; say "the last
   chord rings out a little after the end".

## Round-36 items checked

| Item | Result |
|---|---|
| Agent writes Bb \| Eb \| F \| Db over his kept strum | **Fixed.** One SONG DRAFT bar with a plain grey line, one red line "Your guitar in Verse was played in E minor; its chords are now in Bb major, so they clash." with Go back / Play it again (`i1-clash.png`). No yellow line and no false Move. The card shows the same two buttons and no Move (`i2-card.png`). |
| D major for an E-minor song | **Partly.** One even line with two buttons and no "Hear the change". "Make E minor the song's key" works. "Move the whole song" lands in B minor but is named D major (item 1). |
| Drums-and-bass intro | **Fixed.** Energy reads Quiet and the bass menu says "Root and fifth, simpler" (`f1-intro.png`). In the picture the drums look about as dense as the verse; this was not heard. |
| Big on a chorus | **Fixed.** The bass menu says "Root and fifth, busier", and the message says what changed and that Undo takes it back (`g1-big.png`). |
| Balance with his guitar kept | **Partly.** The guitar stays on top and the numbers are explained, but the message contradicts itself and is cut off (item 3). |
| Undo then K | **Broken.** The message is false (item 2). |

## Timed clicks (fresh evening, then the checks)

| Click | Time | What he sees |
|---|---|---|
| Listen | 2 ms | Steps 1-2-3 |
| Keep (K), idea A | 579 ms | Card, E minor, 100 bpm |
| K, ideas B and C | ~550 ms each | Three cards, all E minor (`b1-three.png`) |
| Song tab, Play Idea C at 100 | not captured | "Idea C now plays at 100 bpm, like the rest of the song." |
| Add an intro or outro (menu) | 8 ms | Three plain choices (`e1-introoutro.png`) |
| An intro: drums and bass only | 271 ms | Intro, Quiet |
| An outro: B7 leads home | 204 ms | "then B7 and Em bring it home to E minor" |
| Click a part's name | 6 ms | Loops it, strip of actions |
| Open it | 12 ms | Part editor |
| Name it (menu) | 9 ms | Verse / Chorus / Bridge / Solo |
| Big (on the Chorus) | 357 ms | Busier bass, crash and fill |
| Balance it for me | 362 ms | Item 3 |
| Export | 388 ms | "First jam.wav" (0:51) |
| Agent clash: Go back | 127 ms | Chords restored |
| Undo | 136 ms | Clash is back, draft bar is not |
| Play it again | 12 ms | RECORDING AGAIN |
| Undo (nothing recorded) | 3 ms | Undid the Balance |
| Keep as new idea | 531 ms | Idea D |
| Undo | 108 ms | False K line |
| Go back (from Song tab) | 96 ms | Restored |
| Key menu | 9 ms | 24 keys, "Your ideas are in: E minor" |
| D major | 112 ms | One line, two buttons (`m1-dmajor.png`) |
| Move the whole song to D major | 286 ms | Chords read B minor (`m2-moved.png`) |
| Undo | 88 ms | Message repeats the whole sentence |
| Make E minor the song's key | 100 ms | Line gone |
| Agent adds Solo in Bb | none | Line without a button (`n1-newpart.png`) |
| Undo song changes | 85 ms | "Song changes undone." |

Nothing took longer than 0.6 s, and there was no waiting.

## Named two ways, buttons with nothing visible, messages without a next step

- The key is named two ways: "D major" in the header against B-minor chords (item 1). The Key button shows
  "E minor?" with a question mark until he picks a key. The agent side calls the song "Jam" while the window
  says "First jam".
- The chorus chord field shows "%" where the roll shows "D".
- Two drummer chips mean the same thing.
- Undo with RECORDING AGAIN up changes the mixer, which he cannot see from the Song tab.
- After the agent's clash, the status line keeps the generic "Play something and press K..." and does not
  point to the red line.

## What a musician would still miss before calling it finished

- A real ending (he only tried "rings out"), a build into the chorus beyond Big, and help filling a Solo.
- Loudness for sharing (the export is unmastered), and a vocal: the Voice fader exists but nothing invites one.

Not verified: no sound was heard. Quiet, Big and the balance were judged from the screen and the messages only.
