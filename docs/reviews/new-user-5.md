# New-user review, round 5: a last look before the owner wakes up

I played the guitarist from `docs/briefs/new-user-review.md` and followed `docs/briefs/new-user-review-5.md`, using the
frozen runner. Each phrase and each dropped take got its own empty projects folder in my scratchpad. The evening was
one project (`eve`) over five runs. Pictures are in `docs/reviews/new-user-5/`. All quoted text is copied from the
runner's transcript or read off the pictures. I heard nothing.

## Ready to show him at 8:30?

**Yes, with one warning.** Most of round 4's list is fixed. The song draft, the Song tab and the export all worked
from start to finish. **The thing most likely to put him off in the first half hour:** after he keeps one sung line,
"Keep as" stays on **Voice**. His next strummed guitar is then kept as a second *voice*, so no chords are read and no
bass comes in. The card says "none yet: play chords on top", but he just did (`42-eve-guitar-on-voice.png`). That is
exactly the "sing, then strum on top" path the round-5 changes were built for, and it fails the first time he tries it.

## Fix first

1. **"Keep as" stays on Voice, so the guitar on top becomes a voice** (`41-eve-voice.png`, `42-eve-guitar-on-voice.png`).
   I chose Keep as: Voice, played `line 100 4` and pressed K. That gave "New idea A … No chords yet, so only the drummer
   plays along: play chords on top and they are read from that". The picker still said "Voice" and the button said
   "Keep voice on idea A (K)". I strummed (`strum 100 8`) and pressed K: "Added on top of idea A: 10 bars of voice."
   The card reads "On top, 1 voice 10 bars". Chords: "none yet: play chords on top, or type them". Bass: none. The riff
   I kept next "as a new idea" also came in as voice ("New idea B … No chords yet").
   *Fix:* after a voice is kept, set "Keep as" back to Guitar. That was asked for in round 3 and round 4 too. Failing
   that, when something kept "as voice" is clearly strummed chords, read the chords anyway, or ask "That sounded like
   guitar: keep it as guitar?". When I set the picker back to Guitar by hand, it worked well: "The chords were read
   from it (Em | Am | D | G), and a bass player joined" (`45-eve-chords-on-top.png`).

2. **Two of the three ready-made agent sounds now fail** (`44-eve-agent-sound.png`, `46-eve-agent-block.png`).
   In the evening project, "amp-crunch" and "body-lift" both ended with: "Your agent tried "body-lift": it did not pass
   the sound check, so nothing was added." In round 4, body-lift worked ("Fatness"). Here the loop was an idea made
   of voice takes, which may be the reason (my guess). "transient-shaper" worked ("Punch"). The message is clear and
   red, but asking "make the snare fatter" and getting nothing twice in a row will feel broken. *Fix:* check body-lift
   and amp-crunch against a loop made of voice takes or idea loops. If the snare is too quiet to measure, measure on the
   practice loop instead of failing.

3. **One of his real takes still comes in at the wrong tempo, and "Tempo wrong?" doesn't offer the right one**
   (`22-take-2.png`, `27-take2-tempo-wrong.png`). `rocky-groove.media/track-2-take-1.wav` (116) became "13 bars at
   119 bpm". The card offers "maybe 148 bpm / 77 bpm". The popup offers 59, 79, 178, 238, and "Another reading: 148
   bpm". None of these is close to 116. Only the "Or set it" box can fix it, and the runner could not type into that
   box (I can't say whether it works). *Fix:* when the take sits between two readings, offer the nearby tempo too
   ("maybe 116"). When a take comes in at an odd bar count like 13, try the nearby tempo that gives 12 or 16.

4. **A sparse phrase is cut to one bar** (`15-phrase-sparse-80-4.png`). `play sparse 80 4` gave "New idea A: kept 1 bar
   at 84 bpm in G major: G". The tape shows the phrase as two pieces, and K kept only the last one. The top bar then
   reads "84 bpm · 1 bars". *Fix:* don't split a phrase at gaps shorter than about a bar, and write "1 bar", not "1 bars".

5. **A sung line kept over the practice drummer still comes out at an odd length** (`41-eve-voice.png`). With the
   drummer at 117, `play line 100 4` was kept as "5 bars at 117 bpm". The new "odd becomes even" rule didn't apply,
   because the line was fitted to the drummer. The status line is also very long: four sentences, one of which is
   about the tempo. *Fix:* use the same even-bars rule when a phrase is fitted to the drummer's tempo. Split the
   message so the tempo part is on the card.

## Round-4 check

| Round 4 item | Now | Evidence |
|---|---|---|
| 1. Own edits mixed into agent's Song draft | **FIXED** | With the draft "Your agent: "intro": new chords" waiting, I set idea A's drummer to rock 3 ("Idea A: the drummer now plays "rock 3"."). The banner still listed only the agent's change. After "Undo song changes", rock 3 was still on (`51-eve-own-edit-draft.png`, `52-eve-after-undo-draft.png`). |
| 2. Hummed voice line sets wrong chords | **FIXED**, but see Fix first 1 | "No chords yet, so only the drummer plays along" (`41-eve-voice.png`). Guitar on top does set the chords, but only when Keep as is set back to Guitar by hand. |
| 3. Song tab "No song yet" with a draft showing | **FIXED** | An intro with bass but no chords: the Song tab shows all five parts, the banner says "new part "intro": 4 bars at 117 bpm with bass, but no drums or chords" (`47-eve-song-draft.png`). |
| 4. Dropped take becomes 13 bars after tempo fix | **FIXED for track-1** | rocky track-1 comes in as "12 bars at 116 bpm … E5 \| D5 \| Em \| G" (`21-take-1.png`). track-2 still comes in as 13 bars (Fix first 3). |
| 5. "Everything" fader out of sight, Drums fader odd | **FIXED** (one small catch) | "Everything" sits pinned at the top of the Mixer. Drums has its own row with S. When a draft block shows, the Drums row is half cut off at the bottom (`52-eve-after-undo-draft.png`). |
| Voice called "your playing" | **FIXED** | The voice lane says "your singing", the card says "You sang a voice line" (`47-eve-song-draft.png`). |
| Agent's outro "with … a recording" | **FIXED** | "new part "outro": 4 bars at 117 bpm with drums and your singing" |
| New agent sound not in status line | **FIXED** | "Your agent made "Punch" for the kick. It is a draft in Blocks: try the slider, then Keep or Discard." (`49-eve-agent-kick.png`) |
| Voice block names vague | not checked | |
| Sound menu: "Hear myself" unexplained, jargon | **FIXED** (mostly) | "Plays your guitar or voice back to you through SuperJam while Listen is on." Last line is now "No sound? Open the Mac's Audio MIDI Setup and set the device to 48000 Hz." It still lists virtual devices ("Nathan Deck", "Bus Movie") (`55-sound-menu.png`). |
| Practice tempo leaks between projects | **NOT FIXED or unclear** | A brand-new projects folder opens at "Tempo = 117 bpm". It may be a remembered setting or the default; I can't tell which. |
| Drummer-tempo message too long | **NOT FIXED** | See Fix first 5. |
| K label differs playing vs stopped | **NOT FIXED** | Playing: "Keep on idea A (K)" + "as a new idea". Stopped: "Keep as new idea (K)" + "on top of idea B" (`42`, `52`). |
| "Keep as" stays on Lead/Voice | **NOT FIXED**, now the worst item | Fix first 1. |
| Kept length reported two ways | **FIXED** | Status "10 bars of voice. The idea is now 10 bars long to fit it" matches the card "voice 10 bars". |
| Agent's ending not shown | **FIXED** | The Song header says "1:06 · 5 sections · fades out" (`47-eve-song-draft.png`). |
| Top-bar Tempo control gone after first idea | **NOT FIXED** | Plain text "117 bpm · 4 bars" once an idea exists. |
| Drum steps not drawn as boxes | **PARTLY** | The hits now sit in the middle of each cell. Cells have lines at the beats but are still not drawn as boxes (`55-sound-menu.png`, background). |
| What-plays button looks disabled | **NOT RE-CHECKED** | Still drawn as a grey button ("Stopped: idea B v"). |

## Step 2: phrases (each a fresh project, loop stopped)

| Played | Kept | Chords shown | Verdict |
|---|---|---|---|
| `line 100 4` | 4 bars, 100 bpm, E minor | A5 C5 \| A5 C5 \| A5 C5 \| % "(a single-note line, so the band follows its root notes)" | Right length and tempo. Root chords as promised (`11`). |
| `riff 120 4` | 4 bars, 120 bpm, D major | E5 \| A5 \| D \| G | Right length and tempo. A mix of power chords and full chords, and no "single-note" note, so the riff was read as chords. The alternatives offered, "101 / 105 bpm", are odd (`12`). |
| `strum 90 8` | 4 bars, 90 bpm, G major | Em \| Am \| D \| G, "You played it 2 times; this is pass 2, the cleanest." | Right (`13`). |
| `arpeggio 110 4` | 4 bars, 110 bpm, G major | Em \| Am \| D \| G | Right (`14`). |
| `sparse 80 4` | **1 bar, 84 bpm** | G | **Wrong**: cut to one bar, tempo off by 4 (`15`). |
| `line 132 8 25` (sloppy) | 8 bars, 132 bpm, G major | A5 C5 \| % \| A5 C5 \| A5 C5 \| A5 G5 \| D5 C5 \| A5 C5 \| A5 G5 | Right length and tempo, root chords (`16`). |
| `strum 117 8` with the practice drummer at 117 | 4 bars, 117 bpm | Em \| Am \| D \| G, pass 2 of 2 | Lands on the bar: first chord Em on bar 1, no "it sounded like" warning (`31-drummer-strum.png`). |

I don't know the stand-in's exact notes, so for chords I can only say they're the same from run to run and sound
likely. The single-note lines get no chord that doesn't fit, which is the round-4 complaint fixed.

## Step 3: the owner's takes (each dropped on an empty project)

| Take (true tempo) | Became | "Tempo wrong?" offers | Verdict |
|---|---|---|---|
| rocky-groove track-1 (116) | 12 bars, 116 bpm, C major: C5 \| Fmaj7 \| C \| Fmaj7 F \| C \| Fmaj7 \| C \| Fmaj7 \| E5 \| D5 \| Em \| G | 74 / 146 | **Right**, turnaround at the end, as the brief expected (`21-take-1.png`). |
| rocky-groove track-2 (116) | 13 bars, 119 bpm, C major | 148 / 77; popup 59, 79, 178, 238, "Another reading: 148" | **Wrong** by 3 bpm, odd length, no right fix offered (`22`, `27`). |
| jam-7 track-1 (92) | 9 bars, 93 bpm, F# major: C#7 \| C#7 C7 \| … \| Bbm7 | 97 / 123 | Tempo close enough. 9 bars is odd. A key of "F# major" with mostly C#7 is a doubtful guess (`23`). |
| jam-5 track-1 (120) | 2 bars, 120 bpm: C7 \| Gmaj7, "You played it 5 times; this is pass 1" | (none) | Tempo right. Whether the take really repeats a 2-bar phrase I can't tell without hearing (`24`). |
| jam-3 track-1 (140) | 2 bars, 140 bpm, E minor: Em \| %, "played it 2 times" | (none) | Tempo right. A 2-bar loop of one chord may be too short for what he played (my guess) (`25`). |

Four of five tempos are right or within 1 bpm, which is a big step up.

## Step 4: one evening, start to finish (project `eve`)

Open → Play (practice drummer at 117) → Listen → Keep as Voice → sung line, K (idea A, no chords, drummer only) →
strum on top, K → **kept as voice, not guitar** (Fix first 1) → riff "as a new idea" (B, also voice) → agent
"amp-crunch": failed → (by hand) Keep as Guitar, strum on top of B: chords and bass come in → agent "body-lift":
failed → agent writes intro (4 bars, bass), outro (copy of A), order "intro a b a outro", fade ending → Song tab
shows it all with a clear banner → agent "Punch" on kick: draft card with Keep/Discard → Keep song changes →
Export: "The song is saved as a sound file: …/eve/projects/First jam.sj/exports/First jam.wav" plus "Show the file"
(`50-eve-export.png`) → a later agent chord change → my own drummer change → Undo song changes: my change stayed.

**Where he would stop:** at step 3 of this list. He'd see "none yet: play chords on top" right after playing chords
on top. If he gets past that, the rest of the evening has no dead ends.

Smaller things seen on the way:
- Idea B's header says "E major" while its chords read "Em | Am | D | G" (`52-eve-after-undo-draft.png`). The key
  came from the riff kept as voice and was not updated when the guitar chords came in.
- Clicking an idea's name ("Idea A") does not select it; only "Loop it" does. I expected the name to select it, and he
  probably would too.
- The song-draft banner is cut off with "…" when it lists three changes ("new part "outro": 4 …").

## Step 5: anything worse since round 4?

- **Agent sounds failing** (Fix first 2) is the only thing that looks worse. body-lift worked in round 4 and fails here.
- Nothing else got worse that I saw.

## What worked well (keep it)

- Single-note lines: root chords only, with the plain reason given ("a single-note line, so the band follows its root notes").
- A sung line starts with the drummer only and says how to get chords. Guitar on top then reads the chords and brings
  the bass in, and says so in one sentence (`45-eve-chords-on-top.png`).
- The rocky-groove track-1 take: 12 bars, 116, turnaround at the end.
- The Song tab copes with a half-written intro, and the banner says what's missing (`47-eve-song-draft.png`).
- The Song header shows "fades out". Voice lanes say "your singing".
- His own edits stay out of the agent's draft and survive "Undo song changes".
- The new agent sound is announced in the status line. Failures are announced in red.
- "Everything" is pinned at the top of the Mixer. The Sound menu explains "Hear myself".
- Export with the full path and "Show the file".

## What the runner can't check

- **Sound itself:** whether "Punch" or the fade ending sound right, and whether the root-only bass fits a sung line.
- **A real guitar or voice:** the stand-in phrases are clean and regular. A real sung melody may be split or read differently.
- **Typing a tempo** in "Tempo wrong? → Or set it": the runner's typing didn't reach the box (`29-take2-typing.png`).
  This is probably the runner, but I can't confirm.
- **Cmd+Z and double-click,** mouse-wheel scrolling of the Mixer.
- **Whether jam-5 and jam-3 really repeat** a 2-bar phrase: that needs hearing.
