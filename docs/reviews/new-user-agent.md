# New-user review: first minutes, working with the agent, and the Song panel

Reviewer role: a guitarist who has never used music production software, has no manual, and gets impatient
fast. Parts covered: A (first five minutes), C (working with the agent), and the Song panel for a song an
agent has already written (a copy of the finished "rise" session). Pictures are in
`docs/reviews/new-user-agent/` and the scripts are in `docs/reviews/new-user-agent/scripts/`.
I could not hear anything. Every judgement below is about what is on screen.

## 1. Verdict

He would probably still be using it after half an hour. The first screen tells him what to do in plain
words, agent changes show up right away as clearly marked drafts with Keep and Discard, and the Song view
is the first "song on one screen" picture that would make sense to him. What would most likely make him
quit is "Play the whole song": the app says it is playing the whole song, but the screen keeps looping one
section. The next click then shows the whole song while the message names a section. He can't tell what he
is hearing, and that is the moment he has waited for. A close second: things leave the screen with no sign
they are there (the third agent draft, the lower mixer rows), and he can remove a block he kept with no
undo.

## 2. Problems, worst first

### 2.1 "Play the whole song" doesn't do what it says, and the next click does the opposite (BLOCKER)
- **What he did:** opened the Song tab of the finished song and clicked **Play the whole song**.
- **What he saw (SAW):** the bottom line said "Playing the whole song through the blocks." The top bar
  still said "Playing: idea CHORUS · 8 bars". The chorus section stayed highlighted, and the white line
  showing where playback is stayed inside the chorus (`s2-whole.png`). In a second run starting from the
  bridge, the same thing happened (`s3-whole-b.png`). In a third run it was unchanged after 18 seconds
  (`s4-whole-late.png`).
  He then clicked a section (bridge, later outro) to loop it. The screen switched to "Playing: the whole
  song · 60 bars", lit "Play the whole song", showed "Click to jump." and put the playback line at the
  start of the intro. Meanwhile the bottom line said "The loop is now: section 'outro' of song 'Rise'"
  (`s2-section.png`, `s4-jump.png`). On the next start of the app, the section he clicked was the loop.
  It looks as if each click shows the result of the click before it.
- **What he expected:** one click on "Play the whole song" plays from the top, the button lights up and
  the playback line moves through the sections. Clicking a section loops that section.
- **Why it matters:** hearing the whole song is the reward he came for. When the screen and the message
  disagree, he can't trust either one, and he can't tell whether a block changes the part he is hearing.
- **Fix:** make the button act at once: switch the top bar to "Playing: the whole song", light the
  button, and start the line at bar 1. The bottom message should describe what is actually happening.
  This may partly come from the test runner having no screen (a guess). Check it in the real window.

### 2.2 Things fall off the bottom of panels with no sign they are there (CONFUSING, close to BLOCKER)
- **What he did:** had the agent make three sounds (snare, kick, guitar). Later he opened the finished
  song, which has six blocks.
- **What he saw (SAW):** the badge said "3 drafts", but only two cards were fully visible. The third
  (Crunch Amp on the guitar) was cut off at the bottom edge, and its Keep/Discard buttons were half hidden
  (`c1-three-blocks.png`, `c5-added.png`). There is no visible scroll bar. The cards sit in one narrow
  column on the left, and about two thirds of the Blocks panel to the right stays empty. With the finished
  song, the six blocks run to about 1.5 times the window height (`s1-song.png`). The Mixer does the same:
  the song has ten rows and Keys and Lead are cut off below the panel edge (`s2-section.png`).
- **What he expected:** to see every draft he is asked to keep or discard, and every instrument in the
  mixer.
- **Why it matters:** a draft he can't see stays playing as a draft forever. A mixer without the lead
  row means he can't turn the lead down.
- **Fix:** lay the cards out in a grid that uses the panel width, or put each sound's chain on one row
  going right (this already happens when a sound has two blocks). Show a visible scroll bar. Add a
  "↓ 1 more draft below" note when a draft is out of view. Give the mixer a scroll bar too, or tighter rows.

### 2.3 Removing a kept block is instant and can't be undone; there is no way to move a block (BLOCKER for "loses work")
- **What he did:** opened the "…" menu on a block he had just kept (Punch on the kick) and clicked
  **Remove**.
- **What he saw (SAW):** the menu has only one entry, "Remove" (`c3-menu.png`). It removed the block at
  once with no question, and the message was "Removed transient-shaper from kick." (`c4-removed.png`).
  Nothing offered to bring it back. Discarding a draft was also instant, with no undo. Dragging a card to
  another place did nothing. I could not test Cmd+Z because the runner has no such key.
- **What he expected:** an "Undo" right after a removal, and some way to move a block (the brief asks
  "move a block").
- **Why it matters:** a block he kept is work he chose to save. An agent can rebuild it, but he has
  to know what to ask for.
- **Fix:** after Remove or Discard, show "Removed Punch from the kick. [Undo]" in the bottom line for a
  few seconds. Add "Move earlier / Move later" to the "…" menu, or let him drag cards within a row, with a
  marker showing where the card will land.

### 2.4 Messages use internal recipe names and test-report language (CONFUSING)
- **What he saw (SAW):**
  - The card says **Punch**. The Keep message says "transient-shaper version 1 is accepted." The Discard
    message says "body-lift was a new draft and is removed from snare." (Fatness).
  - The Agents panel lists "made body-lift (version 1) on snare", "made amp-crunch (version 1) on
    guitar", "made transient-shaper (version 1) on kick". None of these match the card names Fatness,
    Crunch Amp and Punch (`c1-three-blocks.png`).
  - Adding a block himself fills the bottom line with "Created "Fatness" (snare-fatness, version 1) on
    snare, place 1 of its chain, as a draft with the slider at +50%. Compiled in 176 ms, checked in
    0.3 s. All checks passed." (`c5-added.png`).
  - Clicking a section shows "...Blocks are measured and checked against it; it follows the song as the
    song changes."
- **Why it matters:** he has to work out that "transient-shaper" means the Punch card. "Compiled",
  "chain" and "checks" read like an error log.
- **Fix:** always use the card name and the sound: "Kept Punch on the kick." / "Discarded Fatness
  (snare)." / "Added Fatness to the snare. Try the slider, then Keep or Discard." / "Looping the bridge
  (8 bars)."

### 2.5 The Agents panel fills up with noise (CONFUSING)
- **What he saw (SAW):** after a few clicks the panel is a log of his own actions: "you changed the mix"
  three times, "you moved a slider", "you set song loop". It also has entries from an actor called
  **window**: "window get song events" (`s4-jump.png`, `c7-tab-drag.png`). On the finished song it is
  mostly "agent moved a slider ... 22 min ago" over and over.
- **What he expected:** a short list of what the agent did for him, ideally in his words ("made the snare
  fatter").
- **Fix:** leave out the window's own reads ("get song events") and his own actions, or show his actions
  in grey. Merge repeats ("moved 5 sliders"). Use the card name.

### 2.6 Dragging a panel tab tears the panel off into a small floating box (CONFUSING)
- **What he did:** dragged the "Mixer" tab, the way a confused person might.
- **What he saw (SAW):** the Mixer became a small floating box on top of the blocks, with its Guitar row
  cut off. The Agents panel moved into the Mixer's old place (`c7-tab-drag.png`). Nothing showed how to
  put it back.
- **Fix:** offer a "Reset layout" item, or snap the panel back when the box is dropped onto its old place.
  Or lock the layout until he chooses to unlock it.

### 2.7 Solo gives no sign that the other sounds are now silent, and mute/solo survive a restart (CONFUSING)
- **What he did:** clicked **M** on Kick and **S** on Guitar, then started the app again.
- **What he saw (SAW):** a muted row dims its name, but a soloed row only lights its own "S". Every other
  row looks exactly the same even though it is now silent (`c6-mixer.png`). The hint on M says only
  "Mute" (`c6-hover-m.png`). On the next start Kick was still muted and Guitar still soloed
  (`c7-tab-drag.png`), with no notice.
- **Why it matters:** tomorrow morning he presses Play, hears only guitar, and thinks the drummer is
  broken.
- **Fix:** dim every row that is silenced by a solo. Spell it out on hover ("Solo: hear only this").
  Show "Solo on: only Guitar is playing [clear]" in the bottom line or top bar.

### 2.8 The mixer fader jumps much further than he meant (POLISH, guess-backed)
- **What he did:** a short drag left on the Guitar fader, about 70 px.
- **What he saw (SAW):** the level went from -4.0 dB to -27.2 dB (`c6-mixer.png`). Also, "dB" means
  nothing to him.
- **Fix:** make the fader less sensitive near the middle, show a word next to the number ("quieter"), and
  let a double-click reset it.

### 2.9 First screen: Listen doesn't look like a button, and the top bar has meaningless items (CONFUSING)
- **What he saw (SAW):** `a1-start.png`. The guide text says "Switch on Listen (top bar) and play", which
  is good. But "Listen" is plain text with no button outline, and only the hover hint explains it
  (`a1-hover-listen.png`, where the hint is good and mentions headphones and microphone permission). He
  also sees:
  - "Hear With blocks / Without" before any block exists (the hover hint, "The same loop with every block
    off, to compare", is fine: `a2-hover-without.png`);
  - "Playing: practice loop" even while stopped;
  - "0% load" in the corner, which once showed "844% load" in red right after the agent made blocks
    (`c1-three-blocks.png`). Red numbers look like something broke.

  Nothing says what the practice loop is or which instruments are in it. The mixer note "Not in this
  loop: Toms, Bass, Lead" tells him there is no bass player, which is the thing he wants.
- **Fix:** give Listen a real button with a microphone icon. Make it the brightest thing on the first
  screen, not the orange Keep (K), which can do nothing yet. Say "Stopped" when stopped. Describe the
  practice loop ("Practice loop: drums, guitar and keys, 117 bpm. Play along."). Move "load" into a
  tooltip, or only show it when it is high, with words ("The computer is struggling").

### 2.10 A block he added himself is called "made by an agent" (POLISH)
- **What he saw (SAW):** after Add block → Snare → Fatness, the card says "DRAFT · by human", but the
  header still says "2 drafts · made by an agent, waiting for you to keep or discard" (`c5-added.png`).
- **Fix:** say "waiting for you to keep or discard" without "by an agent". Or add his own blocks as kept,
  since he picked them himself.

### 2.11 The ready-made block list is hard to choose from (POLISH)
- **What he saw (SAW):** Add block → Snare offers 14 names, including "Juice", "Glue", "Crack", "Tone
  Tilt", "Crunch Amp" and "Bass" for a snare. "Room" is also the name of a mixer channel
  (`c4-submenu.png`). The hover hint on Juice reads "Tape-style saturation: ..." and then
  "Good for: juicy juice tape warm saturation saturate thick analog fat glue" (`c5-hover-juice.png`),
  which looks like a leaked search-word list.
- **Fix:** show only blocks that suit the chosen sound. Give each one a short line in his words
  ("thicker, warmer"). Drop the "Good for" word list.

### 2.12 Smaller things (POLISH, SAW)
- Card descriptions are cut off mid-word: "...without louder pe…" (`c1-first-block.png`). Let them wrap,
  or show the rest on hover.
- The second control on a card ("Length 0.25 s", "Tone 0.50", "Grit 2.00 x") has no hint or end labels,
  unlike the main slider, which has good ones such as "off … fatter".
- The Jam / Song / Loop tabs were not reported as clickable by `look`, and I had to click them by
  position. Screen readers may have the same problem.
- The Loop tab is an unlabelled orange waveform of 4 bars (`a3-loop-tab.png`). He won't know what it is
  for.
- Section names "drumsin" and "bassin" look like typos. The top bar calls a section an "idea"
  ("Playing: idea CHORUS").
- The Song tab when empty is clear: "No song yet. Keep an idea in Jam, or ask your agent to write one."
  (`a3-song-tab.png`). Keep it.

## 3. What worked well; keep it

- **Agent drafts.** The new block appears within a second as a yellow card: DRAFT, "by agent", Keep /
  Discard, and a badge "1 draft · made by an agent, waiting for you to keep or discard"
  (`c1-first-block.png`). It is obvious that it's new, not yet decided, and his to judge. A new draft
  goes to the top of the list (`s5-agent-on-song.png`).
- **The one big slider per block, with words at both ends** ("off … fatter", "softer … punchier",
  "off … more gain"), and a short plain description.
- **The Without button greys out every card** (`c2-without.png`). That is a clear sign he is hearing the
  sound with the blocks bypassed.
- **Keep turns the card from yellow to calm, and the Keep/Discard buttons go away** (`c2-kept.png`).
- **The empty Blocks panel text** ("A block changes one sound in one way and gives you one slider for how
  much. Ask your agent ... or pick a ready-made one with Add block.") and the **empty Agents panel** with
  the command and a Copy button ("Copied." confirms it). "MCP server" is jargon, but he can copy and
  paste the line.
- **Pressing K with nothing played** gives a clear red message: "Nothing to keep yet. Switch on Listen
  and play something." (visible in `a2-hover-without.png`). The guide text changes once Listen is on:
  "Play. When a phrase comes out well, press K: it becomes an idea, with a drummer and a bass player."
  (`a2-listen.png`).
- **The Song view itself** (`s1-song.png`): title, key, length, sections with names and bar counts,
  coloured lanes per instrument, the playback line, and "Click a section to loop it." It is the first
  screen where he can see his whole song at a glance.
- Add block asks "Which sound should it change?" first. That is the right question for him.

## 4. What I could not test

- **Anything to do with sound:** whether the drafts sound better, whether Without truly bypasses the
  blocks, whether "Play the whole song" actually plays the whole song even though the screen disagrees,
  and whether the fader jump is as loud as the number says.
- **Real guitar input:** which input Listen uses, the microphone permission dialog, and latency. The
  runner's stand-in says "Listening to the stand-in player."
- **Undo by keyboard:** the runner has no Cmd+Z, so I don't know whether a keyboard undo exists.
- **Connecting a real agent:** whether `sj mcp` works when pasted into opencode or Claude Code.
  Outside my scope; I only judged the wording.
- **Scrolling:** the runner has no scroll wheel, so the hidden blocks and mixer rows may be reachable by
  scrolling in the real window. Even so, nothing on screen shows that there is more below.
- **Whether 2.1 also happens in the real window:** the screen and status lagging one click behind could
  partly come from the headless runner. The "844% load" spike might be a side effect of building blocks
  in the runner.
- **Jamming (part B):** covered by the other reviewer.
