# Fix check: are the reported problems gone?

I went through every row marked done in `fix-list.md`. For each one I repeated the steps from
`new-user-jam.md` / `new-user-agent.md` in the current app with the review runner and looked at the screenshots.
The pictures are in `fix-check/`. The sessions I used were `--session` s-a, s-j, s-k and s-c, plus `--projects` for
two new projects.

**Summary:** 31 rows (C3 is split into two rows, and "Without" greying is added): 19 FIXED, 11 PARTLY, 0 fully NOT FIXED, 1 not checked (P10). The one claim that is plainly not fixed sits inside B2: clicking a section during the whole song.

| Item | Verdict | What I saw | Picture |
|---|---|---|---|
| B1 Undo | PARTLY | Discarding an idea, taking a take off, removing a block and discarding a draft each show an Undo button in the status line, and each Undo brought the thing back ("Undone."). I could not test Cmd+Z: the runner refuses the key ("no such key 'Cmd+Z'"). | k2-discard-b, j4-undo-click, c3-undo-remove |
| B2 Instant response | PARTLY | Keep shows the card and "Playing: idea A" at once. "Play the whole song" starts at once and the button lights up. **Clicking a section, even its header, while the whole song plays does not leave whole-song mode.** The line only jumps, the hint says "Click to jump.", and no Practice loop button is shown. The fix list says the click should leave whole-song mode. | j1-kept-now, k5-whole-3s, k5-section-click, k6-section-header |
| B3 Idea order / layout | PARTLY | Ideas stay in order A, B, C. The cards do not wrap, though. The 3rd card is cut off at the right edge ("Discar") and a horizontal scroll bar appears. With 4 ideas the newest one, D, is completely off screen while the top bar says "Playing: idea D". | k1-three-ideas |
| B4 Scroll bars | PARTLY | Blocks and Mixer have visible scroll bars. With 3 drafts the third one (Crunch Amp) is out of view with no note, and the right two thirds of the Blocks panel are empty. In the Mixer a half row shows at the bottom edge, and Bass and Guitar are hidden after a keep. | c1-three, p2-kept-no-draft |
| C1 Where a keep goes | FIXED | Next to Keep it says "goes on top of idea A", with an "as a new idea" button. When stopped it says "becomes a new idea" with "on top of idea A". | p2-kept-no-draft, c7-without |
| C2 Take off one take | FIXED (new issue below) | Each take has its own "On top … [Take off]" row. Taking one off gives a message and Undo. | j3-undo-takeoff, j4-undo-click |
| C3 Keep message (bass) | FIXED | "2 bars of bass. You played it 2 times; pass 2, the cleanest, is used. It is 2 bars long and repeats under the idea's 4 bars…" | j2-bass |
| C3 Keep message (other tempo) | PARTLY | I played at 90 bpm over a 117 bpm idea. The message was "5 bars of guitar. You played 5 bars and the idea is 4 bars long, so only the first 4 bars are used." It never mentions that the tempo was different. | j3-90bpm |
| C4 Tempo wrong? | FIXED | "It was read as 117 bpm. Keep the same playing again at:" with Half (58) / Two thirds (78) / One and a half times (175) / Twice (234). **But using it loses the person's edits** (see below). | k2-tempo-menu, k3-tempo-fixed |
| C5 Keep a marked phrase | FIXED | Dragging on the tape and pressing K gives "Kept 3 bars at 71 bpm in G major…" as a new idea. | k3-keep-marked |
| C6 Status after each change | FIXED | Ideas: "the drummer now plays "funk 4"", "the bass now plays…", "chords changed. The bass follows them." Blocks: "Kept Punch.", "Discarded Fatness.", "Removed Punch." | c3-removed |
| C7 Song panel names | FIXED | The lanes read "Idea A 2 bars" and so on, and the guitar lane reads "your playing". | (seen in s-k runs; no picture kept) |
| C8 Connect help / Agents panel | PARTLY | The connect help stays visible after the first keep, and the panel shows only agents. The entries still use recipe ids: "made amp-crunch (version 1) on guitar", "transient-shaper", "body-lift". | p2-kept-no-draft, c4-added |
| C9 First screen | FIXED | "Stopped: the practice loop"; a plain hint when you hover the practice loop; Listen is a framed button; no "0% load". I never saw a high load, so I could not check that message. | a1-start, j1-hover-practice |
| C10 Solo / mute | FIXED | Solo on Guitar dims the other rows and shows "Only the guitar can be heard. [Hear everything]". Hovering M shows "Mute: silence this. Click again to bring it back." After a restart, mute and solo are still on, and the notice and dimming are still shown. | c5-mute-solo, c5-hover-m, c6-restart |
| C11 Tabs tear off | FIXED | Dragging a panel tab (Mixer) into the middle of the window changed nothing. The project menu has "Put the panels back". | c6-tab-drag, c6-project-menu |
| C12 Input meter | PARTLY | The "Input" label is there. The bar stayed empty in every shot taken right after the stand-in played, including with Listen on, while the output meter moved. The runner only takes shots after a play ends, so I could not see the bar during playing. | j1-playing, p2-kept-no-draft |
| P1 Added block is not a draft | FIXED | "Added Juice to the snare. Its slider says how much; Remove is behind its "…" button." The card has no Keep/Discard. Small: the menu says "Juice" and the card says "Snare Juice". | c4-added |
| P2 Add-block menu | FIXED | Snare offers Punch, Juice, Tone Tilt, Fatness, Room, Tighten, Slap Echo, Air and Crack. Hovering an item shows a plain sentence. | c3-snare-list, c4-hover-juice |
| P3 Block text | PARTLY | Fatness wraps but is still cut off with "…" ("on a whole kit keep…"). The hint on the second control is a bare range ("Length: from 0.08 to 0.6 s"). | c2-hover-length |
| P4 Fader | PARTLY | A 70 px drag moved the guitar fader from −4 to −20 dB, which is reasonable. Double-click to reset was not tested: the runner has no double-click. | c5-fader |
| P5 "selected" when stopped | FIXED | A stopped card says "selected" instead of "looping". | j2-restart |
| P6 Keep as bass label | FIXED | "Keep as bass (K)". | j2-bass |
| P7 Same choices on every card | PARTLY | The first three cards offer the same bass list in the same order. After "Tempo wrong? → Half" the lists change: the drummer offers rock1/funk2/rock3/rock4 and the bass offers Half-time/Reggae/Root and fifth/none. | k3-tempo-fixed |
| P8 K with nothing new | FIXED | "Nothing new since the last keep. Play something, or click a phrase on the tape to keep it again." | j3-k-silence |
| P9 Tape height | FIXED | The tape keeps its height. | j1-kept-now |
| P10 "5 means a power chord" | NOT CHECKED | Hovering "Chords" showed no hint, and the runner cannot hover the chord field itself. | — |
| Found: kept phrase shown as "SONG DRAFT your agent" | FIXED | In a new named project (`--projects`), a keep shows no song-draft bar. The bar appears only after the agent's `set_section`/`set_drums`/`set_bass`. | p2-kept-no-draft, p1-agent-draft |
| Found: idea card taller than its panel | PARTLY | It fits with 1–2 takes. With 3 or more takes it overflows again; with 4 takes the card's header (name and Discard) was scrolled out of view. | j3-90bpm |
| Found: drums by words alone | FIXED | `set_drums {"words":"driving rock"}` → "Picked groove 'drummer3/session1/13' for the words 'driving rock' (find_grooves lists others)." | p1-agent-draft |
| "Without" greys the cards | FIXED | The block cards and their sliders turn grey. | c7-without |

## Got worse or new

1. **"Tempo wrong?" throws away the person's edits (near blocker).** What I did: in s-k I changed idea A's chords to `Em | Am | D | C`, chose drummer funk 4 and bass Steady eighths, then picked Tempo wrong? → "Half as fast: 58 bpm". What I saw: the card re-read the playing as "2 bars · 58 bpm" with chords "Em Am | D G". The chord fix, funk 4 and Steady eighths were all gone, and the choice lists themselves changed. Expected: only the tempo changes, and my chords, drummer and bass stay. Change: when re-reading at a new tempo, carry over any chords, drummer and bass the person set by hand. If that is not possible, say so in the status line and offer Undo. (k3-tempo-fixed)
2. **The newest idea can be off screen.** With 4 ideas, idea D was beyond the right edge while the top bar said "Playing: idea D". Change: wrap the idea cards onto a second row, or scroll the newest card into view after each keep. (k1-three-ideas)
3. **Clicking a section does not leave whole-song mode.** This is the B2 claim above. Change: a section click should switch to looping that section and show it, as the fix list says. (k5-section-click)
4. **All take rows look the same.** With 3–4 takes each row reads "On top guitar [Take off]", with no length, time or number, so he can't tell which one is the bad take. Change: name the rows "take 2 · 4 bars · kept 1 min ago" and play a take when its row is clicked. (j3-undo-takeoff)
5. **The keep message hides a tempo mismatch.** Playing at 90 bpm over 117 says only "5 bars … only the first 4 are used". Change: add "You played at about 90 bpm; the idea is 117, so it was stretched/cut". (j3-90bpm)
6. **The whole-song top bar shows one idea's numbers.** It reads "58 bpm · 17 bars", which is idea A's tempo, while the whole song plays. Change: show the tempo of the section playing, or "mixed tempos". (k5-whole-3s)
7. **Card positions move after a Keep.** The block cards reflow when a draft is kept, so the next click can land on the wrong card. Change: keep a kept card where it was; only its border should change. (c1-three)
8. **The name differs between menu and card.** The menu says "Juice" and the card says "Snare Juice". Change: use the menu name on the card. (c4-added)

## Could not check

Cmd+Z (B1), double-click fader reset (P4) and the P10 chord hint: the runner has no Cmd key, no double-click, and cannot hover the chord field. I also could not check the C12 input bar during playing or a high-load message (C9), because shots are only taken after a play ends and the load never got high.
Nothing heard was checked (no sound, by instruction). The C7 Song-panel lanes were read from the runner's text output, not from a kept picture.
