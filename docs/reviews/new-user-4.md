# New-user review, round 4: were round 3's fixes made, and new ground

I played the guitarist from `docs/briefs/new-user-review.md` and followed `docs/briefs/new-user-review-4.md`. Every
run used an absolute projects folder in my scratchpad (p1: dropped file, p2: three ideas, p3: voice, p4/p5: the
whole evening). Pictures are in `docs/reviews/new-user-4/`. All quoted text is copied from the runner's transcript or
read off the pictures. I heard nothing.

**Is it ready to hand to the owner at 8:30? Yes. Round 3's five big problems are fixed. Two new things will
confuse him: his own drum edits show up inside the agent's "Song draft", and a hummed voice line sets the chords
for the whole idea, and those chords are wrong.**

## Round 3 fix table

| Round 3 item | Now | Evidence |
|---|---|---|
| 1. Dropped take read at the wrong tempo, right answer hidden | **FIXED** (first reading still 74, as expected) | The card says "Tempo wrong? maybe [117 bpm] [59 bpm]" right on it, and the status line is one sentence that fits. The take is no longer called "loose" (`02-dropped.png`). One click on "117 bpm" gives "Kept 13 bars at 117 bpm…" (`03-after-117.png`), see smaller things. |
| 2. Agent's half-empty part looks normal | **FIXED** | Banner: "Your agent: new part "intro": 4 bars at 117 bpm with bass, but no drums or chords" (`05-song-draft.png`). The intro now takes the song's tempo (117), not some other idea's. |
| 3. Failed agent sound only in the Agents log | **FIXED** | Status line: "Your agent tried "amp-crunch": it did not pass the sound check, so nothing was added. It can try again if you ask." (`06-agent-crunch.png`). |
| 4. Export path wrong | **FIXED** | Status line shows the full real path `…/p2/projects/First jam.sj/exports/First jam.wav`. The file is there, and a new "Show the file" button appears (`12-export.png`). |
| 5. Selected idea hidden on reopen | **FIXED** | On reopen, three cards sit side by side and idea C is selected and in view (`10-reopen.png`). |
| "Simpler" removed a hand-placed hit | **FIXED** | I put a kick on beat 2 ("Idea B: 1 kick hit put in"), then pressed Simpler. The kick is still there (`30-simpler.png`). |
| Drums grid vs Mixer disagree | **FIXED** (mixer side) | The mixer now always lists Hi-hat, Toms, Cymbals and Room. The grid still shows hits that don't sit on the step lines (`29-drums.png`). |
| K does different things playing vs stopped | **NOT FIXED** | While playing: "Keep on idea A (K)". Stopped or reopened: "Keep as new idea (K)" with "on top of idea A" beside it (`08-three-ideas.png` vs `10-reopen.png`). |
| "Keep as" stays on Lead after one lead | **NOT FIXED** (same with Voice) | After a voice was kept on idea B, the picker still says "Voice" and the button "Keep voice on idea B (K)" (`24-eve-agent-part.png`). It does go back to Guitar on reopen. |
| Kept length reported two ways | **NOT FIXED** | Status line: "Added on top of idea A: 4 bars of guitar… repeats under the idea's 5 bars". Card: "On top, 1 guitar 5 bars" (`15-guitar-on-voice.png`). |
| Song tab hint doesn't match clicks | **FIXED** | Hint is now "Click a part on the timeline to loop it." and the Order menu has "Loop this part" → "Looping idea B." (`11-order-menu.png`). |
| Agent's ending not shown | **PARTLY** | The banner says "the song now fades out at the end", but the timeline shows no ending and the Song header doesn't mention it (`28-ending.png`). |
| "Band plays" not remembered | **FIXED** | I set jazz ("The next idea you keep gets a jazz band.") and reopened. It still says "jazz". |
| Top-bar Tempo control disappears after first idea | **NOT FIXED** | Before any idea it is "Tempo = 117 bpm". After one, it is plain text "96 bpm · 4 bars". |
| Undo message has two full stops | **FIXED** | "Undone: Idea B: the voice part on top is taken off." |
| "Tempo wrong?" popup wording | **FIXED** | "It was read as 96 bpm. Keep it at:" (`31-tempo-wrong.png`). |
| Drummer names run together ("neworleans") | **FIXED** | The buttons read "rock 1 · funk 2 · rock 3 · hip hop 4" (`02-dropped.png`). |
| Song header shows the wrong key | **FIXED** | With mixed keys no key is shown ("0:30 · 3 sections"). With one idea it says "in Em", which is right. |
| Mixer rows come and go | **FIXED** | Keys, Lead and Voice stay in the mixer even when they aren't playing (greyed name) (`10-reopen.png`). |
| Drum steps not drawn as boxes | **NOT FIXED** | Hits still sit between the column lines (`29-drums.png`). |
| Long status lines cut off | **PARTLY** | Most fit now. The "It sounded like you played at about 80 bpm, not the drummer's 96… If it sounds wrong…" line is still cut off (`08-three-ideas.png`). |
| What-plays picker in the top bar | **WORKS, looks switched off** | "Stopped: idea A v" opens "What Play plays: The practice loop / Idea A / The whole song" (`04-what-plays-menu.png`). The button is drawn in grey, like a disabled control, so he may never click it. |

## Five things to fix first

1. **His own edits are mixed into the agent's "Song draft".** (`30-simpler.png`, `31-tempo-wrong.png`)
   While the agent's ending change was waiting, I clicked a kick into idea B and pressed Simpler. The yellow banner
   then read "SONG DRAFT · Your agent: the song now fades out at the end · idea B: different drums". The drum change
   was mine, not the agent's, and "Undo song changes" sits right next to it. He would think the agent touched his
   drums, and pressing Undo to drop the fade would probably throw away his own drum edit too (I guess this from
   the banner; I didn't press it).
   *Expected:* the banner lists only what the agent did. His own edits are kept straight away, or listed apart
   as "you: idea B drums".

2. **A hummed voice line decides the chords, and they are wrong.** (`14-voice-kept.png`, `15-guitar-on-voice.png`)
   With "Keep as: Voice" I kept a single sung line (`play line 100 4`). It became idea A with the chords
   "Em Bm | Em A5 | A5 | Cm A5 | Cm". A C minor chord in E minor is almost certainly a wrong guess from a melody. The
   bass plays those chords. Then I put a strummed guitar on top. The chords stayed the voice's guesses and were not
   read from the guitar. The card says only "key is a guess".
   *Expected:* a voice line kept as a new idea gets no chords at first (the band plays drums only, or one root
   note), with "Play chords on top and I'll read them" on the card. When guitar is added on top of a voice idea,
   read the chords from the guitar.

3. **The Song tab says "No song yet" while a song draft is showing.** (`05-song-draft.png`, `07-song-reopen.png`)
   In the dropped-file project (idea A plus the agent's intro), the banner said "the parts now play in this order:
   idea A, intro". The Song tab body still said "No song yet. Keep an idea in Jam, or ask your agent to write one."
   It stayed like that after reopening and after "Keep song changes". The agent's own `get_song` showed both parts.
   In the other projects the Song tab was fine, so this seems tied to the dropped file or to the 117-bpm re-keep.
   *Expected:* the timeline with idea A and intro, and Export.

4. **Fixing a dropped take's tempo changes its length to 13 bars.** (`02-dropped.png` → `03-after-117.png`)
   At 74 bpm it was 8 bars. One click on "117 bpm" gave "Kept 13 bars at 117 bpm … G | %", with a last bar that
   only repeats. 13 is an odd length for a song idea, so looping it will feel off by a bar.
   *Expected:* a whole number of phrases (12 or 16 bars), or a line saying "13 bars, the last one repeated, so you
   may want to trim it".

5. **The new "Everything" fader can't be seen without scrolling, and "Drums" looks different from its neighbours.**
   (`21-hover-everything.png`)
   The mixer panel shows Bass, Guitar, Keys, Lead, Voice, then Drums and half of Kick. "Everything" is below Room
   and out of sight, and the runner couldn't scroll to it. The Drums fader is on a different scale (0 dB sits
   three-quarters of the way along, while the -8 dB rows sit in the middle), and it has no M button. Up close it
   makes sense, but at a glance it looks like Drums is turned up much louder than the rest.
   *Expected:* "Everything" pinned at the top or bottom of the Mixer where it is always visible, and a one-line hint
   on Drums ("all drums together, after the blocks").

## Smaller things

- **A voice is called "your playing".** In the Song tab the voice lane says "your playing", the same as the guitar
  lane (`16-song-voice.png`, `26-eve-song.png`). "your singing" or "your voice" would read better. The card says
  "You played voice", which is odd wording.
- **The agent's outro says "with drums, bass and a recording".** (`24-eve-agent-part.png`) The "recording" is his
  own guitar from idea A. "and your guitar from idea A" would say what it is.
- **A new agent sound doesn't reach the status line.** When "Fatness" arrived, the status line kept saying "Added on
  top of idea B: 4 bars of voice." The yellow card and "1 draft · waiting for you" are clear enough, but failures
  now go to the status line and successes don't.
- **Voice blocks have vague names.** Add block → Voice offers "Juice, Tone Tilt, Glue, Room, Wide Chorus, Slap Echo,
  Air" (`19-voice-blocks.png`) with no description until one is added. "Glue" and "Juice" mean nothing to him.
  A short hint per item ("Glue: evens out loud and quiet words") would help.
- **The Sound menu** (`18-sound-menu.png`) is mostly clear: "You hear SuperJam on" / "Your guitar or microphone
  comes in on", and a good yellow warning that the laptop speakers next to the microphone will howl. Nothing
  says what "Hear myself" *does* ("hear your guitar through SuperJam while you play"). The last line, "The sound
  card must be set to 48000 Hz (Audio MIDI Setup)", is jargon. It lists every audio device on the Mac, including
  virtual ones ("Nathan Deck", "Bus Movie"), which he may not recognise.
- **The practice tempo leaks between projects (a guess).** A brand-new empty project (p3) opened at "Tempo = 117
  bpm", the tempo I had set in the dropped-file project. A new project should start at the usual tempo.
- **Ideas kept at the drummer's tempo** get a clear message ("It sounded like you played at about 120 bpm, not the
  drummer's 96…") and a "maybe 120 bpm" button. Good, but the message is too long for the status line.

## The whole evening in ten minutes (p4 → p5)

From an empty project: Listen → strum, K (idea A) → riff, "as a new idea" (B) → Keep as Voice, line, K (voice on B)
→ agent makes "Fatness" on the snare → agent writes an "outro" copied from A with half-time drums → Keep song
changes, Keep the block → Song tab: "1. Idea A" → Move later → Export. It all worked, and the export file exists at
the path shown (`27-eve-export.png`). Moments where he wouldn't know what to do next:

1. Making the second idea while A loops: the big button says "Keep on idea A (K)", so he must find the smaller
   "as a new idea" next to it.
2. Getting from Guitar to Voice means opening the "Keep as" picker. Nothing on screen says a voice needs that.
3. After the voice was kept, the picker stayed on Voice, so his next strum would be kept as voice.
4. The agent's "outro" says "a recording". He has to guess it's his guitar.
5. The banner shows "Keep song changes" and the block card shows "Keep". These are two separate keeps for two
   agent jobs, and the difference isn't explained (both are clear on their own).
6. The agent's fade-out ending isn't shown on the timeline, so after keeping it he can't check it.

There were no dead ends and every step had a visible next button. The six moments above are pauses, not stops.

## What is good and must not be undone

- The dropped-file card with "maybe 117 bpm / 59 bpm" right on it, and the short one-sentence status line (`02-dropped.png`).
- The draft banner saying what a new part lacks ("with bass, but no drums or chords") (`05-song-draft.png`).
- Failed agent work said plainly in the status line (`06-agent-crunch.png`).
- Export showing the real full path, plus "Show the file" (`12-export.png`).
- Three idea cards across, the selected one in view after reopening (`10-reopen.png`).
- "Loop this part" in the Order menu and the matching hint (`11-order-menu.png`).
- The "What Play plays" menu: practice loop / this idea / whole song (`04-what-plays-menu.png`).
- The Voice lane in the Song timeline and the Voice row in the Mixer lighting up when a voice exists (`26-eve-song.png`).
- The Sound menu's howl warning about speakers next to the microphone (`18-sound-menu.png`).
- "Simpler" keeping hand-placed hits, and "your own" showing on the drummer row after edits (`30-simpler.png`, `31-tempo-wrong.png`).
- Mixer rows that stay put.
- The "Tempo wrong?" popup with its plain choices and "Another reading: 91 bpm" (`31-tempo-wrong.png`).

## What I could not check

- **Any sound.** I couldn't hear whether the voice sits well, whether "Fatness" works, or whether the export fades out.
- **A real voice.** `play line` is a single-note stand-in. A real hummed melody may read differently, but chord
  guessing from any single line will have the same problem.
- **"Hear myself"** needs a sound card. I only read the menu.
- **Scrolling the Mixer** to "Everything": the runner has no mouse wheel.
- **What "Undo song changes" does to the person's own drum edit** in item 1. I didn't press it.
