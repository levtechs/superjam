# New user review 2: one guitarist's first morning (parts A, B, C, plus projects, Drums tab and song drafts)

Reviewer: new-user-2. App driven with the review runner using `--projects` on one projects folder kept across runs.
Pictures are in `docs/reviews/new-user-2/`. I could not hear anything. Everything below comes from pictures and
status lines unless it is marked *guess*.

## 1. Verdict

He would probably still be there after half an hour. Keep (K) really does keep a phrase without stopping, the idea
card hands him a drummer and a bass player with plain buttons, and the yellow draft cards for the agent's sounds are
easy to read. But the app keeps quietly overruling him. It keeps his 100 bpm playing as "117 bpm, 5 bars". It says
the agent changed his song while the window shows nothing new. A drummer he edited shows "none". Undo sometimes says
"Undone." while the screen still shows the old state. The thing most likely to make him quit: **he asks the agent
for a chorus, the agent says it did it, and his window shows nothing until he restarts the app.** For someone who
has given up on every program before, "it says it worked but nothing happened" ends the trial.

## 2. Problems, worst first

### P1. The agent's song changes do not appear in the open window (BLOCKER)
- **Did:** with the app playing, the agent ran `set_section` (a 4-bar chorus, 120 bpm, C | G | Am | F), then
  `set_drums "driving rock"` and `set_bass root8`. I waited up to 8 s.
- **Saw:** the Song tab still showed 2 sections. Nothing new was playing and no draft bar appeared
  (`40-agent-song-tab.png`, `47-live-wait8.png`). The only sign was in the Agents panel: `wrote a section in
  section "chorus"`. Meanwhile the agent was told the new version was playing. After I quit and restarted the app,
  the yellow **SONG DRAFT** bar finally appeared (`41-after-restart.png`, `43-song-with-draft.png`). A second live
  change (a bridge) after the restart also never showed in the timeline or the bar (`45-live-second-change.png`).
- **Expected:** the moment the agent writes the chorus, the draft bar appears, the chorus shows in the Song tab,
  and he can hear it.
- **Why it matters:** this is the main promise of "an agent helps build the whole song". The agent will tell him
  "done, have a listen", and he has nothing to listen to.
- **Fix:** the window must pick up song changes made by an agent while it is open, the same way it already picks up
  the agent's sound blocks. Those appear instantly as yellow cards (`61-agent-blocks.png`).

### P2. The tempo and bar count he played are overruled (BLOCKER for his song, he does not get his song back)
- **Did:** `play strum 100 4` (4 bars at 100 bpm) and pressed K. In a second project, `play riff 95 4`.
- **Saw:** "Kept 5 bars at 117 bpm in G major: Em | Em Am | Am D | D G | G" (`11-kept.png`). Every chord straddles a
  bar line, as if the bar lines were in the wrong place. The second project gave the same result (117 bpm, 5 bars).
  "Tempo wrong?" only offers Half 58 / Two thirds 78 / 1.5x 176 / Twice 234 (`25-tempo-wrong.png`), and none of them
  is 100.
- **Expected:** "Kept 4 bars at 100 bpm: Em | Am | D | G".
- **Why it matters:** the chords, the drummer and the bass are all built on this reading, so everything after it is
  off. *Guess:* the app keeps its practice-loop tempo (117) instead of the tempo he played.
- **Fix:** read the tempo from his playing. Let "Tempo wrong?" accept a number he types or taps (for example "Tap 4
  times"), and offer the nearby tempos (95, 100, 105) as well as the half and double ones.

### P3. After editing the drummer in the Drums tab, the idea card says the drummer is "none" (CONFUSING, looks like lost work)
- **Did:** in the Drums tab: Busier, Half time, a shuffle groove from Find, and a few clicked steps. Then back to Jam.
- **Saw:** idea A's card has **none** highlighted in the Drummer row (`26-layer-kept.png`, and still in
  `76-undo-drummer.png`), while the Song tab clearly shows drums playing under idea A (`34-song-tab.png`).
- **Expected:** "Drummer: your own version (edited)" highlighted, or the name of the groove he picked.
- **Why it matters:** he will think his drum edits were thrown away. If he clicks "none" to "turn it back on", he may
  really lose them.
- **Fix:** add an "edited" (or "your own") choice to the Drummer row and highlight it whenever the Drums tab has
  changed the beat.

### P4. Undo says "Undone." when the screen did not fully change, and covers only some actions (CONFUSING)
- **Saw:**
  - In the Drums tab, the first Undo put the old grid back, but the header still said "Your own version of a blues,
    shuffle groove … at 72 bpm" and "Changed: busier, half time" stayed. A second Undo said "Undone." and nothing
    visible changed (`20-undo1.png`, `21-undo2.png`).
  - These had no Undo at all, and no status line either: clicked steps in the grid (`13-step-clicked.png`, only
    "Saving…"), Tap a beat (`24-tap-done.png`), mixer level/mute/solo (after a mixer change, `click Undo` found no
    button), and "Keep song changes" (`49-undo-after-keep.png`).
  - Undo history is gone after a restart (`18-drums-reopened.png`).
  - These undid correctly: discarding an idea (`33-undo-discard.png`), discarding an agent's block draft
    (`65-undo-discard-block.png`), removing a block (`67-removed.png`), and a drummer choice on the card
    (`75-drummer-rock2.png` then `76-undo-drummer.png`).
  - The Undo button is small and grey at the bottom right and only appears for a while.
- **Fix:** say what was undone ("Undid: drummer back to rock 1"). Give every change, including grid clicks, tapping
  and the mixer, a status line and an undo step. Keep Undo in one fixed, visible place.

### P5. Switching projects inside the app shows "Loading…" for 10 to 40 seconds (CONFUSING, feels broken)
- **Did:** in the project menu (the "First jam v" button, `50-project-menu.png`), made "Rainy day riff" (works:
  "Opened 'Rainy day riff'…", `51-new-project.png`), then switched back to First jam.
- **Saw:** every panel said "Loading…" with no progress, still after 10 s, twice (`55-back-to-first.png`,
  `60-switch-back-wait10.png`). It eventually loaded somewhere between 10 and 40 s. A fresh start opened the last
  project instantly and his two ideas were all there (`57-restart-first.png`), so his work was not lost.
- **Why it matters:** an empty window plus "Loading…" for 10 s looks like his project vanished.
- **Fix:** make the switch as fast as a fresh start. Until then, show "Opening First jam (2 ideas)…" with a progress
  bar.

### P6. The song draft bar does not say what changed, and he cannot compare old with new (CONFUSING)
- **Saw (after restart):** "SONG DRAFT  Your agent: chorus added · order changed" with Hear the song / Keep song
  changes / Undo song changes (`43-song-with-draft.png`). The bar does not say that the drums and bass were also
  set. "Hear the song" disappears once clicked (`44-hear-draft.png`), and there is no "hear it as it was". "Undo song
  changes" throws away everything at once (`46-undo-song-changes.png`). "Keep song changes" cannot be undone. The
  chorus runs at 120 bpm while the top bar still says 117. The new section is labelled "chorus" in lowercase, next
  to "Idea A" and "Idea B".
- **Fix:** list each change in his words ("New chorus, 4 bars: C G Am F · driving rock drums · bass playing eighths
  · comes after idea B"), add "Hear before" next to "Hear the song", and let him keep or undo each item.

### P7. A ready-made block he picks himself fails with programmer wording (CONFUSING)
- **Did:** Add block → Snare → Fatness. The hint is good ("Lifts the body of each hit…", `70-hover-fatness.png`).
- **Saw:** status "The program compiled (161 ms) but did not pass the checks. Nothing was installed."
  (`71-fatness-failed.png`). The first try, clicking by label, instead said "- added Punch (transient-shaper) on
  kick". The agent's "make the snare fatter" (body-lift) also failed. The Agents panel then shows, in yellow:
  "tried body-lift: slider up was meant to lower crest_db … the compressor hardly acts; lower the threshold or
  raise the ratio" (`61-agent-blocks.png`).
- **Why it matters:** he picked a sound from the app's own menu and got an error he cannot read. "Compiled",
  "crest_db", "compressor", "threshold" and "ratio" are all words he does not know.
- **Fix:** do not offer blocks that cannot work on that sound. If one fails, say "Fatness didn't suit this snare.
  Nothing changed. Try Juice or Crack." In the Agents panel, show "tried to make the snare fatter, it didn't work,
  nothing changed" and put the technical details behind a "details" link.

### P8. Fixing a chord: typing adds to the old text and the edit is silently dropped (CONFUSING)
- **Did:** clicked the Chords field to change a chord and typed.
- **Saw:** the cursor goes to the end, so the text is added on. Then the red error: "the chords cannot be read …
  'GG': cannot read 'G'…" (`29-chords-fixed.png`). The old chords stay and his edit is gone.
- **Fix:** let him click a single chord to change it (a small pop-up with the chord, or arrows up and down).
  Failing that, select the whole bar on click, and keep his text in the field with the bad part underlined.

### P9. The Drums tab is mostly good but hard to read in places (CONFUSING / POLISH)
- `12-drums-tab.png`: the legend explains big, small and ring, but not the **diamonds** on the snare. The "x" at
  the end of every row is not explained (*guess:* clear the row). The kick hits are tiny dim dots, so the most
  important part of the beat is the hardest to see.
- Find "slow bluesy shuffle" lists rock 50 and rock 60 before the shuffles, and nothing marks the best match
  (`16-find.png`). Picking "shuffle 72 bpm" then plays at 117, not slow (`19-picked-shuffle.png`).
- The Feel sliders (How hard, Loose/Tight, Pushing/Laid back) are cut off at the bottom and need scrolling
  (`12-drums-tab.png` vs `17-scrolled-feel.png`).
- Tap a beat shows the keys (F kick, J snare, H hi-hat), which is good (`22-tap-a-beat.png`). But there is no clear
  "recording now" state, no choice between adding and replacing, and no message when it is done (`23-tapping.png`,
  `24-tap-done.png`).
- The header text changes wording between runs ("Your own beat: the drummer's hits keep their real timing…" vs
  "Your own version of …").
- **Fix:** add diamonds and x to the legend, draw the kick bigger and brighter, put the best match first and play
  it at its own tempo (or ask), move the Feel sliders into view, and give tapping a red "Tapping… press Enter when
  done" state.

### P10. The Keep area changes its meaning between runs (CONFUSING)
- **Saw:** first "goes on top of idea A" with a button "as a new idea" (`26-layer-kept.png`). After a restart, the
  reverse: small text "becomes a new idea" with a button "on top of idea B" (`41-after-restart.png`). The small
  orange text is easy to miss next to the big Keep (K).
- **Fix:** always the same default, said in big words on the Keep button itself: "Keep on top of B (K)" and "Keep as
  new idea".

### P11. Sloppy playing is kept without a word (POLISH)
- `play strum 117 4 120 0.3` (very loose, 30% wrong notes) was kept as idea B "Em | C | G | D" with the usual
  "tightened by 20 ms" (`30-sloppy-new-idea.png`). Nothing says "this one was rough".
- **Fix:** "That was loose; I tightened it a lot. Hear it or Discard." Also offer Discard right in the status line.

### P12. Words a newcomer does not understand (CONFUSING)
- "Hear With blocks / Without" in the top bar, from the first second, when he has no blocks (`01-first-window.png`).
- "Playing the whole song through the blocks." (`37-whole-song.png`) when there are no blocks.
- Mixer levels shown as "-8.0" (dB) with no explanation. Keys and Room appear although he has no keys.
- "Too loud: the safety limiter is holding the mix back" after he raised the snare (`73-mixer-mute-solo.png`).
  "Limiter" is a new word, and the message offers no fix.
- The **Loop** tab is an orange waveform with no text and nothing to do (`08-loop-tab.png`).
- The Song tab title says "Jam", not the project's name (`34-song-tab.png`).
- The Agents panel reads 'wrote a section in section "chorus"'.
- **Fix:** hide "Hear With blocks/Without" until there is a block, and then say "Hear: with my sounds / original".
  Show levels as a plain slider (or "louder/quieter"). Say "Too loud. I'm turning it down to protect your ears.
  Lower a slider." Explain or hide the Loop tab. Use the project name. Write "wrote a new chorus".

### P13. Layout cut-offs (POLISH)
- The mixer's Guitar row (his own instrument) is cut off below Bass and needs scrolling (`11-kept.png`).
- The "Tempo wrong?" pop-up covers the Blocks tab (`25-tempo-wrong.png`).
- A block's "…" menu has only Remove. I found no way to move a block (`66-block-menu.png`).
- Discarding the idea that is playing jumps to the practice loop instead of the other idea (`35-discarded-B.png`).

## 3. What worked well, keep it

- **K with nothing played** says "Nothing to keep yet. Switch on Listen and play something." (`05-k-nothing.png`).
  This is exactly right.
- **The idea card** (`11-kept.png`): chords, Drummer rock 1–4/none, Bass Half-time/Root and fifth/Steady
  eighths/none, all one click. "key is a guess" is honest.
- **Keeping on top, and "Bass, from my guitar"** work and are explained ("Played again on the sampled bass (30 notes
  read)", `28-bass-from-guitar.png`). "On top guitar [Take off]" on the card is clear.
- **Agent's sound blocks** appear instantly as yellow DRAFT cards, with "1 draft · waiting for you: Keep or Discard
  on each yellow card", a one-line description, a slider with words at both ends (off / more gain, softer /
  punchier) and Keep/Discard (`61-agent-blocks.png`). "Without" greys the blocks out, so he can see what is
  bypassed (`62-without.png`). This is the best part of the app.
- **Add block** groups by sound and has helpful hints (`68-add-block.png`, `70-hover-fatness.png`). After adding,
  the status line says "Added Crack to the snare. Its slider says how much; Remove is behind its "…" button."
  (`72-added-crack.png`). Every message should be this good.
- **Solo** shows "Only the snare can be heard. [Hear everything]" (`73-mixer-mute-solo.png`). Very clear.
- **Drums tab one-click changes** (Half time, Busier, Swing, Softer, …) say what they did ("Idea A: drummer is now
  half time", `15-halftime.png`), and the Find box takes plain words.
- **Projects:** the project menu (`50-project-menu.png`) is plain ("Everything you keep… is saved as you go"), and
  his work was still there in both projects after restarts.
- **The Blocks empty state** explains blocks in one sentence with an example request.

## 4. Not tested, or could not judge

- Anything that needs hearing: whether the kept phrase, the drummer, the bass, the Crunch Amp, Without/With or the
  song draft sound right, and whether the limiter warning was real.
- Real guitar input through a microphone or interface: the runner's `play` stands in for it.
- Cmd+Z: the runner has no such key, so only the Undo button was tried.
- Dragging panel tabs and "Put the panels back": not tried, for time.
- Connecting a real agent: I only read the Agents panel ("sj mcp", Copy, "adding this command as an MCP server in
  opencode or Claude Code"). For him, "MCP server" is a meaningless word.
- Whether the slow project switch (P5) is the same outside the runner.
- What dragging a mark on the tape is for: it makes a grey mark and a "Clear mark" button (`31-tape-drag.png`), and
  nothing says what the mark does. I could not find out.
