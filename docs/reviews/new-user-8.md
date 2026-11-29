# New-user review, round 8: the closing check

I played the guitarist from `docs/briefs/new-user-review.md` and followed `docs/briefs/new-user-review-8.md` with the
frozen runner `drive-review` (refreshed 05:41). I used two fresh folders filled by `tools/demo_projects.py`: one for
Rise, one for the half hour in "First jam". Pictures are in `docs/reviews/new-user-8/`. Quotes are copied from the
runner's transcript or read off the pictures. I heard nothing. Work ran 05:43 to 05:52.

## Ready to show him at 8:30?

**Yes.** The half hour from an empty project to an exported song went through with no dead end and almost no jargon.
Most round-7 items are fixed.

**Most likely to put him off:** Undo right after keeping a lead. It doesn't take the lead off. Once it said in red
*"Could not undo: the song has changed since then."* The other time it did nothing. He pressed Undo twice and ended
up with two leads on the card (`09-undo.png`, `11-after-undo-card.png`).

## Fix first

1. **Undo after "Added on top of idea B" doesn't undo the keep.**
   - Run 1: K kept a lead on idea B, then Undo. The status line turned red: *"Could not undo: the song has changed
     since then."* (`09-undo.png`). The lead stayed.
   - Run 2: did the same. Undo changed nothing, not even the status line, which still said *"Added on top of idea B:
     5 bars of lead. …"*. Next start, the card shows **"On top, 1 lead 4 bars Take off"** and **"On top, 2 lead 4 bars
     Take off"** (`11-after-undo-card.png`).
   - In the same project, Undo of a drummer change worked: *"Undone: Idea A: the drummer now plays "funk 2"."*

   Keeping a phrase is the thing he does most, so Undo must work right after it. *Fix:* put "Added on top of …" (and,
   I'd guess, "New idea …") on the undo list, so Undo removes that take and says *"Undone: the lead on idea B."* Until
   then, the status line could point to the card's "Take off" button.

2. **"Play it yourself" is a dead end again once the project is reopened** (`26-reopen-playit.png`).
   - In the run where I pressed "Use my take instead of the built-in one", it's fixed (`21-use-take.png`): *"Your own
     playing is now the guitar in intro."* with "Use the built-in guitar again", and the tab stays as *"What the
     built-in one played, for reference:"*.
   - After a restart, "Play a part myself" on the same part shows only the round-7 text: *"Your own playing is used for
     the guitar here. Nothing in intro is played by the built-in band yet (only the drummer, or only your own takes),
     so there is no part to learn here."* There is no tab and no way back to the built-in guitar. Undo can't help
     because it was another day.

   *Fix:* build the window from the saved project (take in place of a built-in part), the same way it's built right
   after the click. Show "Use the built-in guitar again" whenever a take replaces a written part.

3. **A 4-bar phrase played over a playing loop is still reported as 5 (or 9) bars.**
   - Lead over a 4-bar idea: *"Added on top of idea B: 5 bars of lead. You played 5 bars and the idea is 4 bars long,
     so only the first 4 bars are used. "Keep as" is back on Guitar."*
   - Guitar over Rise's 8-bar intro, `line 120 8`: *"Kept your guitar take on "intro": 9 bars. You played 9 bars and
     the part is 8 bars long, so only the first 8 bars are used."*

   The stand-in played exactly 4 and 8 bars. He'll think he played wrong, and he reads three sentences each time.
   *Fix:* count a last bar that holds only a landing note (or that sits after a loop wrap) as part of the phrase's
   length, the way round 8 now does for "Use my take". Say *"Added on top of idea B: 4 bars of lead."* and leave
   *"Keep as" is back on Guitar* to the picker itself.

4. **Knob values on block cards are still numbers with units.** Seen on the cards: Riff Amp *"Bright 1.0 dB"*,
   Keys Spread *"Speed 0.50 Hz"*, Drum Smash *"Grit 2.00 x"*, Lead Echo *"Repeats 0.30"*, Crunch Amp *"Tone 0.50"*.
   Punch's description says *"Raises or lowers the first few milliseconds of each hit."* (`16-rise-cards.png`,
   `24-agent-song.png`). AGENTS.md says no dB or Hz on cards. *Fix:* show each knob like the main slider, with words
   at both ends and a percent ("darker … brighter 55%", "slow … fast", "few … many"). Write "the very start of each
   hit" instead of "milliseconds".

5. **"Two Bars of Sunday (your takes)"** still sits on the first screen and in the project menu (`01-first.png`,
   `04-project-menu.png`). They aren't his takes. *Fix:* call it "Two Bars of Sunday (with recorded guitar)".

## Round-7 check

| Round 7 item | Now | Evidence |
|---|---|---|
| 1. "Use my take" turns the window into "nothing to learn" | **PARTLY** | Same run: fixed (`21-use-take.png`): *"Your own playing is now the guitar in intro."*, "Use the built-in guitar again", reference tab kept. After reopening: the old message, no way back (`26-reopen-playit.png`). Fix first 2. |
| 2. Out-of-range transport reported as if it worked | **FIXED** | `{"bar":400}` with the whole song playing: agent told *"There is no bar 400: the whole song has 12 bars. It went to the last bar instead. … now at bar 12 of 12"*. Status line: *"Your agent moved to bar 12."* (true). I didn't retry `at_s` 500. |
| 3. `transport {}` on a just-opened demo says "practice loop, 0:00 of 0:00" | **FIXED** | First call after Rise opened: *"The window is stopped on the part "intro", at bar 1 of 8 (0:00 of 0:16)."* |
| 4. Silence label disagrees with what it does after a restart | **FIXED (as seen)** | Pressed Silence, then restarted: the button read "Bring back the built-in guitar", which matches the guitar still being silent (`18-silenced.png`, `19-after-restart.png`). Not heard. |
| 5. Agent's song/loop switches not credited, not in the Agents log | **FIXED** | Status: *"Your agent started the whole song."*, *"Your agent went back to the loop."*, *"Your agent pressed Stop."* Log lines: "switched the window to the whole song, moved the playhead and pressed Play", "moved the playhead", "pressed Stop", "switched the window back to the loop" (`24-agent-song.png`). |
| Loop playing: "9 bars" for an 8-bar take | **NOT FIXED** | See Fix first 3 (same wording for leads: "5 bars"). |
| "Bright 1.0 dB" on Riff Amp | **NOT FIXED** | Still there, plus "0.50 Hz", "2.00 x". Fix first 4. |
| Mixer's Drums row half hidden | **NOT FIXED** | Only "Drums +0.0" shows. Kick … Room are below the fold of the Mixer box (`13-song.png`). He won't miss them early. |
| Top-bar tempo gone after the first idea | **FIXED** | After idea A the top bar keeps a **"100 bpm"** button (`06-first-idea.png`). I didn't click it to read its hint. |
| 6 bars for a 4-bar strum | **FIXED (at the drummer's tempo)** | `strum 100 4` over a 100 bpm drummer: *"New idea A: kept 4 bars at 100 bpm in G major: Em \| Am \| D \| G."* One line. I didn't repeat the off-tempo case. |
| "Your agent create song (failed)" broken English | **FIXED** | *"Your agent tried "create song", which is not something SuperJam can do. It can try again if you ask."* |
| Second take on the same row can't be seen on the Song timeline | **NOT FIXED** | Idea B has two leads on its card. The Song tab shows one "your playing, repeating" band on the lead row (`13-song.png`). |
| "(your takes)" on the Sunday demo | **NOT FIXED** | Fix first 5. |
| "Listening. Play … along with the loop" while stopped | not checked | |

## Step 2: a first half hour, fresh folder, no agent

| What he did | What he saw | Would he stop? |
|---|---|---|
| Opens the app | Empty tape, *"Switch on Listen (top bar) and play. …"*, four demo buttons (`01-first.png`) | No |
| Opens Dorian Sauce | *"Opened 'Demo - Dorian Sauce'. Your agent now works on this project too."* Song tab, plain cards, no banner | No |
| Back to his project | Project menu (`04-project-menu.png`): "Start a new project / Create", "Open another" with *"First jam (just now)"*, the demos with "16 s ago". Clicking First jam: *"Opened 'First jam'."* | **A moment.** The demos say "16 s ago" though he never opened Rise or Lapa (the tool made them). He'll wonder, then move on. |
| "Band plays" -> funk, tempo 117 -> 100 | *"The practice drummer now plays funk."* / *"The practice drummer now plays at 100 bpm."* | No |
| Listen, Space, strum 4 bars, K | *"New idea A: kept 4 bars at 100 bpm in G major: Em \| Am \| D \| G."* Card with Chords, Drummer funk 1–4, Bass, "Tempo wrong?" (`06-first-idea.png`) | **Small:** "G major" for a progression that starts and loops on Em. The card says "key is a guess", so it's honest. |
| Plays a riff, "as a new idea" | *"New idea B: kept 4 bars at 100 bpm in A major: E \| A \| D \| G."* (`07-two-ideas.png`) | No |
| Clicks "funk 3" while B loops | The click hit **idea A's** row (first card): *"Idea A: the drummer now plays "funk 3"."* | **Maybe.** The status says which idea changed, but he hears B and nothing changes. The two cards' rows look the same. Graying the cards that aren't playing, or a line "(not playing now: press Loop it to hear)", would help. |
| Types new chords on B | *"Idea B: chords changed. The bass follows them."* | No |
| Keep as -> Lead, plays a line, K | *"Added on top of idea B: 5 bars of lead. … only the first 4 bars are used. "Keep as" is back on Guitar."* (`08-lead.png`) | **Yes**, Fix first 3 |
| Undo | *"Could not undo: the song has changed since then."* in red (`09-undo.png`) | **Yes**, Fix first 1. He's lost here. |
| Drums tab, Busier | Header *"Drums of idea B · Drummer: a real drummer's funk groove (recorded at 100 bpm), playing at 100 bpm."*, legend in words, *"Idea B: drummer is now busier"* (`10-drums.png`) | No. The status line has no full stop (trivial). |
| Song tab | *"First jam 0:19 · 2 parts"*, Order "1. Idea A 2. Idea B +", timeline with drums, bass, guitar, lead (`13-song.png`) | No. Only one lead band for two leads. |
| Order "+" | *"Add to the end: Idea A / Idea B"* (`14-order-plus.png`) | No |
| Export | *"The song is saved as a sound file: /private/tmp/…/First jam.sj/exports/First jam.wav"* (`15-export.png`) | **A moment.** A full folder path is the only pointer. There's no "Show the file" button. The project menu has "Show the project's folder", but he won't connect the two. |

## Step 3: ten minutes with an agent (First jam)

- **Two sound drafts.** *"Your agent made "Crunch Amp" for the guitar. It is a draft in Blocks: try the slider, then
  Keep or Discard."*, then the same for "Punch" on the kick. The header says *"waiting for you: Keep or Discard on each
  yellow card"* (`22-two-drafts.png`). Discard on Punch: *"Discarded Punch."* Keep on Crunch Amp: *"Kept Crunch Amp."*
  Clear.
- **Song change** (new part "bridge", 4 bars, drums and bass). Banner: *"Your agent: 2 changes to the song · new part
  "bridge": 4 bars at 100 bpm with drums and bass · the parts now play in this order: idea A, idea B, bridge"* with
  Hear the song / Keep song changes / Undo song changes (`23-song-draft.png`). *"Kept the song changes."* Clear. The
  status line said nothing while the agent built it; the banner is enough.
- **`transport {"what":"song","bar":1,"play":true}`.** *"Your agent started the whole song."* Top bar "Playing: the
  whole song", playhead in idea A, log line added (`24-agent-song.png`). Stop: *"Your agent pressed Stop."*
- **Small:** the Song header says **0:29**, while the agent is told *"0:30 of 0:35"* for the same song (round 7 had
  2:00 vs 2:06). The agent's answer also calls idea B *"the part "b""*. That's agent-side only.

## Step 4: worse than round 7, and programmer wording

**Worse:** nothing new got worse. The Undo-after-lead problem (Fix first 1) may be old, since round 7 didn't undo a
lead keep. The reopen dead end (Fix first 2) is round 7's problem coming back after a restart.

**Still reads like a programmer wrote it:**
- *"Bright 1.0 dB"*, *"Speed 0.50 Hz"*, *"Grit 2.00 x"*, *"Repeats 0.30"*, *"Tone 0.50"* (block cards)
- *"Raises or lowers the first few milliseconds of each hit."* (Punch card)
- *"tightened by 12 ms on average · key is a guess"* (every idea card, `06-first-idea.png`)
- *"Could not undo: the song has changed since then."* (he made no song)
- The full `/private/tmp/…/exports/First jam.wav` path after Export
- *"Listening to the stand-in player."* is the runner's own player, so he won't see it.

## What worked well (keep it)

- The first strum: one line, the right bar count, and chords he can read.
- The top-bar tempo button stays after the first idea.
- Status lines for drummer, chords, Busier, and Keep/Discard of blocks: short and plain.
- The "Use my take" window in the same run: the reference tab and "Use the built-in guitar again".
- Agent crediting: every transport action has a "Your agent …" status line and an Agents log line. Out-of-range
  requests are explained to the agent and the person sees the truth.
- The song-draft banner lists changes in plain words with Hear / Keep / Undo.
- *"Your agent tried "create song", which is not something SuperJam can do."*

## What I could not check

- Sound: whether Busier, Crunch Amp, the bridge's bass, Silence or the take actually sound right.
- Clicking the "100 bpm" top-bar button to read how tempo changes.
- The "Learn another part" picker. Rise's intro offered only Guitar.
- Whether closing the window while a part is silenced says so. After the reopen, the window had no buttons, and
  closing it gave no message (`28-closed.png`).
- Cmd+Z, a real guitar, and the off-tempo strum case.
