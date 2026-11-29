# What the two simulated first-time users found, and what was done about it

Source: `new-user-jam.md` and `new-user-agent.md` (round 1, 02:26). Fixes landed by 02:50 and are covered by
`cargo test -p app` (window, jam and project tests). A second review round follows; its findings are in
`new-user-jam-2.md` and `new-user-agent-2.md`. Status is kept up to date as fixes land:
`todo`, `done`, or `left` (with the reason).

## Blockers

| # | Problem | Fix | Status |
|---|---|---|---|
| B1 | Nothing can be undone: Discard on an idea, Remove on a block and Discard on a draft are instant and final. | An Undo button in the status line after each of them, and Cmd+Z. | done |
| B2 | The screen is behind what was just done: the status line says "done" 1 to 15 s before the cards, top bar and song catch up ("Play the whole song", "Tempo wrong?", a kept bass part). | Send the answer after the view is rebuilt; show "working" while anything is pending; whole-song button reacts at once; clicking a section leaves whole-song mode. | done |
| B3 | Idea cards jump (newest goes left) and the third is cut off. | Order A, B, C; wrap onto rows; scroll down. | done |
| B4 | Block cards and mixer rows fall off the bottom of their panels with no scroll bar. | Visible scroll bars. A note when drafts are out of view was not added. | done, in part |

## Confusing

| # | Problem | Fix | Status |
|---|---|---|---|
| C1 | K makes a new idea or adds to the looping one by a hidden rule. | Say where it goes next to Keep; second button and Shift+K for the other choice. | done |
| C2 | A part added on top cannot be removed on its own. | One row per take in the card, each with a remove button. | done |
| C3 | A take that does not fit the idea (other tempo, other length) is kept without a word; "2 bars of bass" when 4 were played. | Say what was cut or stretched. | done |
| C4 | "Tempo wrong?" offers odd pairs (140 / 146). | Offer half, double, two thirds and one and a half times, in words. Hide when the idea has parts on top (re-keeping would drop them). | done |
| C5 | Marking sparse single notes on the tape: "nothing was played in that stretch". | Keep a marked stretch as marked when it has sound in it. | done |
| C6 | Status line speaks the program's language ("Drums for 'a' set (song version 2)", "transient-shaper version 1 is accepted", "69.97219152578965 bpm", "Compiled in 176 ms"). | Every action the person takes gets its own plain sentence with the card's name. | done |
| C7 | Song panel says "a" and "your take t1", top bar says "idea CHORUS". | "Idea A" for ideas, the section's name for sections. | done |
| C8 | Agents panel fills with the window's own reads and the person's clicks; the connect help disappears. | Show agents only; merge repeats; card names; keep the connect help until an agent has connected. | done |
| C9 | First screen: no word on what the practice loop is; "Playing" while stopped; Listen does not look like a button; "0% load" (once "844%" in red). | Hint and "Stopped"; Listen as a button; load shown only when high, in words. | done |
| C10 | Solo silences the other rows with no sign; mute and solo survive a restart silently. | Dim silenced rows; a "Solo on: only Guitar [clear]" notice; hints in words. | done |
| C11 | Dragging a tab tears the panel off into a floating box. | No floating panels; "Reset layout" in the project menu. | done |
| C12 | No sign the app hears the guitar: the bar next to Listen is unlabelled (and stayed empty for the stand-in player). | Label "Input"; make sure the stand-in player moves it. No input picker yet. | done |

## Polish

| # | Problem | Fix | Status |
|---|---|---|---|
| P1 | A block the person adds is a "draft made by an agent". | Blocks the person adds are kept at once (Remove and Undo are there). Header says only "waiting for you". | done |
| P2 | Add block lists all 14 for every sound, with a leaked search-word list in the hint. | Only blocks that suit the sound; hint is the plain description. | done |
| P3 | Card descriptions cut mid-word; second control has no hint. | Wrap; hint from the option's label and range. | done |
| P4 | Mixer fader far too sensitive; "dB". | Narrower range, double-click resets. | done |
| P5 | "looping" on an idea while stopped. | "selected" when stopped. | done |
| P6 | "Keep as" stays on bass. | The Keep button names the lane when it is not guitar. | done |
| P7 | Bass choices change order between cards. | Fixed order. | done |
| P8 | K after silence says nothing. | "Nothing new since the last keep." | done |
| P9 | The tape strip shrinks after the first keep. | Same height before and after. | done |
| P10 | Chord names like "E5". | Hint: "5 means a power chord". | done |
| P11 | Panel tabs are not announced as clickable (screen readers). | Left: a limit of the docking library. | left |
| P12 | Section names an agent chose ("drumsin"). | Left: the agent's choice; the guide now asks for plain names. | left |

## Kept as they are (both reviewers liked them)

Listen + K; the first keep message; fixing a chord in place; drummer and bass as one-click choices; the clear
message when K has nothing; empty-state texts; hints on Listen and Keep; the Song view; agent drafts as yellow
cards with Keep / Discard; one big slider per block with words at both ends; "Without" greying the cards.

## Found while fixing

| Problem | Fix | Status |
|---|---|---|
| A phrase the person kept showed up as "SONG DRAFT your agent". | The window now records its own song changes as the person's. | done |
| The idea card was taller than its panel. | The top area is taller. | done |
| Asking for drums by words alone failed. | `set_drums` with words picks the best real groove and says which. | done |

## Not testable by a simulated user

Anything heard; a real guitar or microphone and the macOS prompt; latency.

## Round 2 (03:00 to 03:30)

Sources: `fix-check.md` (a checker went through every row above) and `new-user-2.md` (a second first-time user
with fresh eyes, covering the first hour, the Drums tab, agent song drafts and Undo). The checker found 19 of 31
rows fixed, 11 partly, 1 not checkable by the runner.

One finding was the test runner's fault, not the app's: the runner's "wait 8 seconds" took well under a second
of real time, so "the agent's song change never shows up" and "Loading… for 40 seconds" were really "it takes one
to two seconds". The runner now waits in real time, and the window says "Updating…" during those seconds.

| # | Problem | Fix | Status |
|---|---|---|---|
| R1 | "Tempo wrong?" threw away the person's chords, drummer and bass. | It keeps all three (chords are refitted when the bar count changes) and says so. A tempo can also be typed. | done |
| R2 | Playing at another tempo than the drummer was kept at the drummer's tempo without a word (100 bpm kept as "5 bars at 117"). | The keep message says what tempo it heard and offers it under "Tempo wrong?". The practice drummer has a Tempo control in the top bar and a style picker, and the stand-in guitar and keys go quiet while Listen is on. | done |
| R3 | After editing drums by hand the idea card showed Drummer "none". | A selected "your own" chip (and "written out" for a bass an agent wrote). | done |
| R4 | Idea cards ran off the right edge. | Rows of as many as fit. | done |
| R5 | Undo did not say what it undid and was hard to find. | Always visible at the right of the status line (greyed out with a reason when there is nothing to undo); "Undone: discarding idea B." | done |
| R6 | A ready-made block that fails its check told the person "The program compiled (161 ms) but did not pass the checks". | "That block does not suit this sound as it is here, so nothing was added." | done |
| R7 | A chord the app cannot read was dropped silently, and the field appended to old text. | The typed text stays, the unreadable word is named, and "Put the old chords back" is offered. | done |
| R8 | Keep did not say where the phrase would go. | The button says it: "Keep on idea A (K)" or "Keep as new idea (K)". | done |
| R9 | A loose take was kept without comment. | "That one was loose: notes were moved by N ms on average, so playing it again may sound better." | done |
| R10 | Wording: "Hear With blocks / Without" before any block exists; "through the blocks"; the limiter message; recipe ids and "version 1" in the Agents panel; "Loading…" on a project switch; the Song tab titled "Jam". | Hidden until a block exists; plain sentences; block names; "Opening "name"…"; the project's name. | done |
| R11 | The Mixer hid the Guitar row below the drums. | The person's instruments first, then the kit. | done |
| R12 | Discarding the playing idea fell back to the practice loop. | It loops another idea when there is one. | done |
| R13 | A click on a section's name while the whole song plays did nothing useful. | It loops that section; a click below the name jumps. | done |
| R14 | The song draft bar said "a: takes changed · order changed". | Plain lines: `new part "chorus": 8 bars at 120 bpm with drums and bass`, `idea A: new chords`. | done |
| R15 | No way to export, reorder parts or bring in a recording from the window. | Song tab: Export (a sound file in the project's folder), an Order row (move, repeat, take out, add), and a sound file dropped on the window becomes an idea. | done |
| R16 | Drums tab: no legend, dim kick, best match not first, Feel sliders cut off, tapping state stuck, grid clicks not undoable. | Legend, readable kick, best match first with a note on tempo, two-column side that fits, tapping ends on Enter, Esc, stop or leaving the tab, every change undoable; see `docs/drums-panel.md`. | done |
| R17 | "Hear before" for a song draft, and keeping one change of a draft but not another. | Not done. | left |
| R18 | Mixer levels and "Keep song changes" cannot be undone. | Not done (levels are a slider away; a kept draft can be stepped back by an agent with `undo_song`). | left |


## Round 3 (03:45 to 04:00)

From `new-user-3.md`: one whole evening, from first open to an exported song. Verdict: "Probably yes, but only
the first time, and only because the agent did most of the song."

| # | What the person hit | What was done | State |
|---|---|---|---|
| T1 | A dropped recording was read at the wrong tempo (116 bpm kept as 74), with the right one cut off in the status line; it was also called "loose". | The other likely tempos are buttons on the card ("maybe 117 bpm"), one click to keep it again with chords, drummer and bass unchanged. "Loose" is said only when the tempo was known. The reading itself is with a worker (`docs/briefs/tempo-reading.md`). | partly |
| T2 | An agent's new part had bass only and a strange tempo; the draft banner did not say so. | The banner says what a new part has and lacks ("with bass, but no drums"). A new part now starts at the song's usual tempo and the tool answers with "Check" lines for what it lacks. | done |
| T3 | A failed agent sound showed only as a small line in the Agents panel. | It is said in the status line: "Your agent tried "X": it did not pass the sound check, so nothing was added. It can try again if you ask." | done |
| T4 | Export named a path where the file was not. | The path is made absolute before it is used and shown. The open-project note is absolute too, and a project is found again after its folder moves. | done |
| T5 | On reopening, the selected idea was out of view; two cards per row where three fit. | Cards are a little narrower (three fit at the default size) and the selected idea is scrolled into view when a project opens. | done |
| T6 | Mixer rows came and went; the grid showed hi-hat hits while the Mixer said no hi-hat. | Every row is always there, silent ones dimmed with a hint. The hi-hat hint explains that a foot hi-hat is heard on Cymbals and Room. | done |
| T7 | No obvious way to choose what Play plays; the Tempo control vanishes once an idea loops. | "Stopped: idea A v" in the top bar is a picker: the practice loop, any idea or part, the whole song. (An idea's tempo is still changed with "Tempo wrong?", not a top-bar control.) | partly |
| T8 | Song tab: the hint did not match the Order row; the ending an agent set was not shown; "in G" with ideas in other keys. | Hint reworded; "Loop this part" in each Order menu; a draft says when the ending changed; the key is left out when ideas disagree. | done |
| T9 | "5 bars ... only the first 4 are used" for a lead that was 4 bars with a ringing last note. | A take whose extra bar holds no new notes is reported at the idea's length. | done |
| T10 | "Band plays" was not remembered; "Undone: … .." with two full stops; "Keep the same playing again at:"; "neworleans 2". | Remembered with the project; one full stop; "Keep it at:"; "New Orleans 2". | done |
| T11 | "Simpler" removed a hand-placed drum hit. | Not changed: a drum hit carries no mark that says a person placed it, so "Simpler" cannot spare those yet. | left |
| T12 | K does different things playing and stopped; "Keep as" stays on Lead after a keep. | Left: the Keep button's label always says what K will do. | left |

Also added in this round, not from a review: a **Sound** menu (which device you hear and play through, "Hear
myself", a warning when the laptop's speakers and microphone would howl); a **Voice** lane (keep singing or
humming as it was sung; a Voice row in the Song tab and Mixer); faders on **Drums** and **Everything**; SuperJam
keeps its own copy of the drummer grooves and no longer reads lupe's data folder.


## Round 4 (04:05 to 04:30)

From `new-user-4.md`: a check of the round-3 fixes, the Voice lane, the Sound menu, the new faders, and one
more whole evening. Verdict: "Yes, ready for 8:30"; all five big round-3 problems fixed.

| # | What the person hit | What was done | State |
|---|---|---|---|
| U1 | His own drum edits were listed in the agent's song draft, next to "Undo song changes". | A change the person makes while a draft is waiting now becomes part of the accepted song, and stays when the draft is undone (test `human_edit_on_a_draft_is_kept`). | done |
| U2 | A sung line kept as a new idea got wrong chords (Cm in E minor); guitar on top did not re-read them. | A sung line or a single-note lead starts with no chords and the drummer only; the first strummed guitar on top sets the chords and brings a bass player in. A single-note guitar riff keeps root chords only ("A5 C5"). | done |
| U3 | Song tab said "No song yet" while the draft bar listed parts. | Cause: an agent gave a part a bass style but no chords, and the whole song then failed to read. Such a part is now skipped with a note, and the Song tab falls back to showing the parts with the reason in red. | done |
| U4 | "117 bpm" on the dropped take gave 13 bars. | The take is 26.8 s long, which is 13 bars at 117: correct. Since then the tempo reading was improved (below), so the button is rarely needed. | as intended |
| U5 | "Everything" fader below the scroll; the Drums fader looked different. | "Everything" is fixed at the top of the Mixer; the Drums fader has a hint. | done |
| U6 | Voice takes called "your playing"; "a recording" in draft words; a new agent sound not announced; Sound menu wording; top-bar picker looked switched off; the ending not shown in the Song tab. | "You sang a voice line", "your singing", "your guitar"; a new agent sound is said in the status line with what to do; the menu explains "Hear myself" and what to do when there is no sound; the picker is no longer greyed; "fades out" in the Song header. | done |
| U7 | K differs playing and stopped; "Keep as" stays on Lead or Voice; lengths reported two ways; the Tempo control is gone once an idea loops; drum hits between grid lines. | Left. The Keep button's label always says what K will do. | left |

Found by me while checking round 4 (04:10 to 04:30):

| # | What was wrong | What was done | State |
|---|---|---|---|
| V1 | A 4-bar single-note line was kept as 5 bars: the beat had been found half a beat off (on the off-beats), so bar one landed in the wrong place. | A phrase played alone is re-read with its first note as beat one when the first note falls between beats or the bar count is odd, and that reading is used when it gives an even length. Tried on six kinds of phrase: all at the played length. | done |
| V2 | The owner's own takes were read at the wrong tempo when dropped in (116 as 74). | The tempo reading was reworked by a worker (`docs/test-b-results.md`, addendum): his takes 4 of 11 right before, 7 of 11 after; simulated playing 57% to 83% first choice, 98% in the first three. In the window, four of his takes now come in at 116, 93, 120 and 140. | done, pass mark (8 of 11) missed by one |
| V3 | With the tempo right, his 12-bar take was cut to "2 bars, played 6 times": the repeat finder looked only at rhythm. | Passes that play different chords are one long phrase, not repeats. The take now comes in as 12 bars at 116 bpm: C | Fmaj7 | C | Fmaj7 | ... | Em | Dm | Em | G. | done |
| V4 | Agents inside opencode guessed `name` or `id` for a new section, gave a take by its file alone, and wrote a block's manifest beside the code (`docs/mcp-end-to-end.md`). | All three forms are accepted. The pictures an agent is shown are also saved in the project's `renders` folder. Agents are told to pass a name of their own when several work on one project. | done |
| V5 | No Mac app, only a program started from the terminal. | `python3 tools/install.py` makes `dist/SuperJam.app` with an icon, the microphone question in plain words, and `sj` inside it. A project folder (`name.sj`) shows as one file in Finder once the app has been opened. | done; double-clicking a project in Finder does not open it yet |

## Round 5 (04:30 to 05:10)

From `new-user-5.md`: a check of round 4, a table of phrase lengths, the owner's own takes dropped in, and one
short evening. Verdict: "Yes, with one warning" (the warning was W1).

| # | What the person hit | What was done | State |
|---|---|---|---|
| W1 | "Keep as" stayed on Voice, so the guitar strummed on top was kept as a voice line: no chords, no bass. | After a keep as Lead, Voice or Bass the picker goes back to Guitar and the status line says so. | done |
| W2 | Ready-made blocks (Fatness, Amp) failed the sound check in a project whose only idea was a sung line: the sound they were checked on was silent. | A block for a sound that is silent in the loop is checked on a stand-in of that sound. A ready-made block whose only failing is "does little on this sound" is added with a note instead of refused. | done |
| W3 | A sparse phrase (one chord a bar at 80 bpm) was cut into one-bar pieces. | Notes up to 2.2 s apart now belong to one phrase. The same phrase keeps as 4 bars at 80 bpm. | done |
| W4 | After the guitar set a sung idea's chords the card still showed the key read from the voice. | The key is read again with the chords. | done |
| W5 | Clicking an idea's name did nothing; "1 bars"; a long song-draft line was cut with "…". | The name loops the idea; "1 bar"; the draft bar wraps and shows up to six changes. | done |
| W6 | The owner's second rocky-groove take reads 13 bars at 119 bpm (played at 116), and no offered tempo is near 116. | Left. "Tempo wrong?" takes a typed tempo. | left |
| W7 | A line at 100 bpm over a 117 bpm drummer is kept as 5 bars; K's label differs playing and stopped; the Tempo control is gone once an idea loops; the Mixer's Drums row is partly cut while a draft bar shows. | Left; the first is said in the keep message ("you played nearer 100"). | left |

Found by me after round 5 (04:45 to 05:10):

| # | What was wrong | What was done | State |
|---|---|---|---|
| X1 | With "bass follows the kick" the bass had no note on the first beat of many parts: a kick the drummer played a hair early sat at the very end of the groove and was counted for no bar. Seen in the bass tab of "Play a part myself". | That kick now counts for the first bar (test `bass_downbeat`). Parts with bass but none on beat one, before and after: funk 1 to 0, bossa 3 to 0, the song on the owner's takes 5 of 11 to 0. Those three songs were exported again. | done |
| X2 | Opening an old project announced an old agent failure as if it had just happened. | What was already there when a project opens is not announced. | done |
| X3 | The Keep button called a written part "idea INTRO". | It uses the part's own name: `on top of "intro"`. | done |
| X4 | A project with a written song and no ideas opened on the empty Jam tab. | It opens on the Song tab. | done |
| X5 | A recorded take could only be moved or trimmed by an agent. | Clicking a take on the Song timeline opens a small editor: counts as, starts at bar, plays for, repeats, skips, level, copy to another part, take off. Every change can be undone (test `takes`). | done |
| X6 | Nothing to open on the first morning but an empty project. | `tools/demo_projects.py` puts the four agent-written songs into the project list as "Demo - ..." projects. | done |


## Round 6 (05:00 to 05:30)

Sixth simulated first-time user: `new-user-6.md`. Verdict: "Yes, if someone tells him where the demos are."

| # | What the person hit | What was done | State |
|---|---|---|---|
| Y1 | In "Play a part myself", pressing K with the loop stopped made a new idea out of the take that was meant for the part. | While that window is open, what is kept goes on the part being learned, playing or stopped. Tried both ways in the driven window. | done |
| Y2 | The "Play it yourself" window opened over the top bar, hiding Play, Stop and Listen. | It opens under the top bar and cannot be dragged over it. | done |
| Y3 | Nothing on the first screen pointed to the demo songs. | An empty project shows "Or look at a finished song first:" with one button per demo. | done |
| Y4 | A take kept on a written part was reported as "Added on top of idea INTRO". The Silence button gave no status line. | `Kept your guitar take on "intro": 8 bars.` The Silence button says what it did. | done |
| Y5 | Take editor: "Starts at bar 1.66", "+11.0 dB", "Skips 0.00 s", "Counts as". | Starts at "bar 2, beat 3" (quarter bars; a typed "2 3" is read too); "Plays for 4 bars"; "Leaves out N seconds from the start of the recording"; "Loudness: as recorded / +3.0"; "Instrument". | done |
| Y6 | Demo block cards were full of studio terms (Hz, bus compression, tanh). | The demo copies carry plain descriptions and knob names (30 cards). The guide now tells agents to describe a block in a guitarist's words. Blocks an agent makes from now on depend on it following that. | done |
| Y7 | The Agents panel of a demo was a long log with many failed tries. | Tries that did not work are folded into one line ("6 tries did not work (nothing was changed by them). Show them"). | done |
| Y8 | The demo built on the owner's takes opened with a "SONG DRAFT" banner that had Keep but no Undo. | Demo copies are marked as kept songs. | done |
| Y9 | Song header said "11 sections" while the draft banner said "7 parts". | The header says "7 parts, 11 in the order". | done |
| Y10 | "Repeats" changed nothing visible on the timeline. | A repeating take is labelled "your playing, repeating". | done |
| Y11 | "Play a part myself" offers only the part that is looping; the top-bar Tempo control is gone once an idea loops; K's label differs playing and stopped. | Left. | left |

Found by me after round 6:

| # | What was missing | What was done | State |
|---|---|---|---|
| Z1 | The agent could change the song but not press Play or move the playhead. | New tool `transport` (play, stop, go to a bar or a second, whole song or loop) and a "Window:" line in `get_state`. The window answers within a second; the status line says "Your agent pressed Play." (test `remote`). It works only while the window is open on that project. | done |

## Round 7 (05:35 to 05:45)

Seventh simulated first-time user: `new-user-7.md`. Verdict: "Yes", ready for 8:30. It confirmed the round-6
fixes (demo buttons on the first screen, K with the loop stopped, no banner on the demos, the take editor's
wording).

| # | What the person hit | What was done | State |
|---|---|---|---|
| A1 | After "Use my take instead of the built-in one" the "Play it yourself" window shrank to "Nothing in intro is played by the built-in band yet". | The tab stays up as a reference, the window says "Your own playing is now the guitar in intro." and offers "Use the built-in guitar again". Tried in the driven window. | done |
| A2 | An agent's request for a place that does not exist was reported as done ("moved to 8:20" in a 16 second part; bar 400 quietly became bar 8). | The window says where it really landed ("moved to bar 8", "moved to 0:04"), and the agent is told "There is no bar 400: the part "intro" has 8 bars." A loop wraps round; a song stops at its end. | done |
| A3 | `transport {}` right after a project opened answered "practice loop, 0:00 of 0:00". | The tool waits up to 5 seconds for the window to finish opening, and otherwise says the window is still opening. | done |
| A4 | An agent switching to the whole song or back was shown as if the person had done it, and nothing was written in the Agents panel. | Status: "Your agent started the whole song from bar 9." / "Your agent went back to the loop." The Agents panel gets one line per request ("pressed Play", "moved the playhead and pressed Play"). | done |
| A5 | "Your agent create song (failed)". | "Your agent tried "create song", which is not something SuperJam can do. It can try again if you ask." | done |
| A6 | The top-bar Tempo control vanished once an idea or a part looped. | A "120 bpm" button stays there; clicking it says how that tempo is changed ("Tempo wrong?" on the idea card, or ask the agent for a written part). The tempo of an idea still cannot be dragged from the top bar. | partly |
| A7 | An 8-bar line played over the loop was reported as "9 bars... only the first 8 are used" because of its landing note. | A take one bar longer with only a landing note or chord past the end counts as the part's length. | done |
| A8 | After a restart the Silence button's label and what it did disagreed. | Could not be reproduced: label and action agreed in every order tried in the driven window. Treated as a timing artifact of the runner. | left |
| A9 | A 4-bar strum at 110 bpm over the practice drummer at 117 was kept as 6 bars; "Bright 1.0 dB" and "Tone 0.50" are bare numbers; two takes on one lane are drawn as one band; the Mixer's drum rows sit below the fold. | Left. | left |

Found by me after round 7:

| # | What was missing | What was done | State |
|---|---|---|---|
| B1 | A microphone or interface that cannot run at 48000 Hz was refused with advice that cannot be followed for a fixed-rate device. | Such an input is opened at its own rate and converted as it comes in; the status line says so. Outputs are unchanged. Tested with a unit test, not with a real 44100 Hz device. | done |
| B2 | A closed "Play it yourself" window could leave the built-in part silent with no hint. | Closing it says "The built-in guitar is still silent. The M on its row in the Mixer brings it back." A "Learn another part" picker was added. | done |


## Round 8 (05:45 to 06:15)

The eighth simulated first-time user (`new-user-8.md`) said "Yes", ready for 8:30. Four of round 7's five
first fixes were confirmed fixed and one partly.

| # | What the person hit | What was done | State |
|---|---|---|---|
| C1 | Undo right after keeping a take did not take it back: "Could not undo: the song has changed since then", or nothing, and the card ended with two leads. | A keep is now remembered for Undo like any other change. Undo removes the take (or the whole new idea), puts the loop back where it was and frees that stretch of the tape so it can be kept again. | done |
| C2 | After reopening the project, "Play it yourself" said "no part to learn here" and there was no way back to the built-in guitar. | The built-in part is saved in the project (`replaced-parts.json`) when a take replaces it. After a restart the window says "Your own playing is the guitar in intro." with "Use the built-in guitar again", which puts it back. | done |
| C3 | A 4- or 8-bar phrase played over the loop was reported as 5 or 9 bars. | Not reproduced with the current build (the same scripts gave 4 and 8). The rule was relaxed anyway: spilling up to one bar into the next time round is trimmed without three sentences about it. | done, in part |
| C4 | Knobs on effect cards read "Bright 1.0 dB", "Speed 0.50 Hz", "Grit 2.00 x"; one description said "milliseconds", another "bus compressor". | Knobs show how far along they are ("40%"); the exact figure and unit are in the hover text. Five ready-made descriptions were reworded. | done |
| C5 | The demo is called "Two Bars of Sunday (your takes)" although a newcomer has no takes. | Left as it is: for the owner it is true (the song is built on his two recordings), and that is why it is listed first. | as intended |
| C6 | Clicking a drummer chip on a card that is not playing gives no hint that it is not heard; a second take on one lane is drawn as one band; the Mixer's drum rows sit below the fold; demos show "16 s ago" in the project menu. | Left. | left |

Found by me after round 8:

| # | What was missing | What was done | State |
|---|---|---|---|
| D1 | Dropping a file on the window read WAV only. | Voice memos (m4a), mp3, AIFF and FLAC are converted with the Mac's own converter on the way in; anything else gets a plain message. | done |
| D2 | A read-only review of the sound thread found that an effect whose code never returns would hang the sound for good, and that such code had no memory limit after start. | Every call into an effect's code now has a deadline (about 100 ms live); past it the effect is switched off and the sound goes on. Memory and stack are capped, and a control that points outside the program is refused. Tested with a program that loops for ever. | done |
| D3 | The same review: a jump of the playhead while playing clicked; a second change arriving during a crossfade cut the first one short; live input lost sound with large input buffers. | Jumps fade out, move and fade in; a change that arrives during a crossfade waits for it; live input is read behind a small cushion and only trimmed when a backlog stays. Tested: 38 jumps and back-to-back swaps add no click. | done |
| D4 | The same review: an effect that fails goes dry at once instead of fading (a possible click at that one moment); the sound card's clock drift between input and output is not followed. | Left. | left |

## Round 9 (06:10 to 07:20)

The ninth simulated first-time user (`new-user-9.md`) checked the round-8 fixes and played one short evening on a fresh folder. Verdict: "Ready at 8:30? Yes." It found C2, C3, C4 and D1 fixed and C1 partly fixed.

| # | What the reviewer found | What was done | State |
|---|---|---|---|
| E1 | Undo right after a keep took the take back but forgot how it was kept: "Keep as" stayed on Guitar and the next K made a new idea, not a lead on top. | Undo of a keep puts "Keep as" back ("Undone: the lead you just kept. "Keep as" is on Lead again.") and the next K goes to the same place as the undone keep. Tried in the driven window for a lead on top and for a second idea. | done |
| E2 | An agent's new part had chords that nothing plays, and the song draft bar did not say so. | The draft bar adds "nobody plays its chords yet (ask for a guitar or keys part, or play it yourself)". | done |
| E3 | Programmer words left: "tightened by 23 ms on average" on the idea card; the export line showed only a long folder path; "Juice" and "Glue" in the Add block menu say nothing by themselves. | The card says "timing tidied" or "timing tidied a little"; export says `The song is saved as "<file>". "Show the file" opens its folder.`; each entry in the Add block menu has its description under its name. | done |
| E4 | After bringing a built-in part back there is no "take mine off too" beside it; the Guitar menu's "Bass" entry reads oddly; chords are not shown on the Song timeline; what K does changes after the first idea. | The Song timeline shows each bar's chord under the part names, and the block is now called "Bass from guitar". The other two are left. | done, in part |

Found by me after round 9:

| # | What was missing | What was done | State |
|---|---|---|---|
| F1 | The launch film's effect card still shows a knob as "Bright 1.0 dB"; the window now shows it as a percent. | Left: the film is an animatic and that shot is one second long. | left |

## Round 10 (07:25 to 07:40)

A short last check of the final build (`new-user-10.md`): "Ready at 8:30? Yes." It found E1 to E4 fixed, ran a fifteen-minute evening from a fresh folder with no stop, and said nothing got worse.

| # | What the reviewer found | What was done | State |
|---|---|---|---|
| G1 | A failed agent step was reported in words that sound as if it happened: "Something your agent tried did not work (changed the bass of "chorus")". | The line now says what was tried: "Your agent tried to change the bass of "chorus", and that did not work. Nothing was changed by it; it can try again if you ask." Tried with two failing calls. | done |
| G2 | The last part on the Rise demo's timeline shows only "outro" without its length; the demo's part names "drumsin" and "bassin" look like typos; its Agents panel opens with one failed try from when it was made. | Left: they come from how that demo was written. | left |

Found by me after round 10:

| # | What was missing | What was done | State |
|---|---|---|---|
| H1 | One full test run failed two effect-safety tests. Two tests built the same small effect into the same scratch folder at the same moment, and one read the file while the other was rewriting it. The app builds each effect in a folder of its own, so only the tests were affected. | Each test build has its own folder. The two tests passed six times in a row and the full suite passed again. | done |

