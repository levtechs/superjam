# New-user review, round 7: the last check before he wakes up

I played the guitarist from `docs/briefs/new-user-review.md` and followed `docs/briefs/new-user-review-7.md` with the
frozen runner (`drive-review`). I filled fresh folders with `tools/demo_projects.py` and passed them with `--projects`.
Pictures are in `docs/reviews/new-user-7/`. All quoted text is copied from the runner's transcript or read off the
pictures. I heard nothing.

## Ready to show him at 8:30?

**Yes.** Every big item from round 6 is fixed or close to it. The first screen points to the demos. K in "Play a part
myself" keeps the take on the part whether the loop is playing or not. Demos open with no draft banner. The take
editor uses bars and plain words. The agent can start and stop the window, and the status line says "Your agent
pressed Play."

**Most likely to put him off in the first half hour:** right after "Use my take instead of the built-in one", the
"Play it yourself" window shrinks to *"Nothing in intro is played by the built-in band yet (only drums, or only your
own takes), so there is no part to learn here."* That contradicts what he just did (`09-use-take.png`): the tab he was
reading disappears, and the window tells him there is nothing to learn. Undo brings it back. It looks like a mistake
at the moment he succeeds.

## Fix first

1. **"Use my take" turns the window into a wrong message** (`09-use-take.png`). After step 3 the window shows only
   "Your own playing is used for the guitar here." plus the "Nothing in intro is played by the built-in band yet …"
   line. The tab, the chords and the three steps are gone, so there is no way to switch back from inside the window.
   *Fix:* keep the tab and the three steps visible. Change step 3 to a "Use the built-in guitar again" button, and
   drop the "nothing to learn" line when the part has a built-in guitar that is only switched off.

2. **The agent's wrong requests are reported to the person as if they had worked.**
   - `transport {"at_s":500,"play":true}` in Demo - Rise (2:00 long): the status line says *"Your agent moved to 8:20
     and pressed Play."* The window went to bar 1 of "intro" ("now at bar 1 of 8 (0:00 of 0:16)").
   - `transport {"bar":400}`: the status says *"Your agent moved to bar 8."* The agent is told "at bar 8 of 8" with no
     word that bar 400 was past the end.

   The person reads a time that never happened, and the agent doesn't learn it asked for too much.
   *Fix:* when the request is out of range, tell the agent: "There is no bar 400: "intro" has 8 bars (the whole song
   has 60). Moved to bar 8." The status line should show only where the window really went ("Your agent moved to the
   end of "intro".").

3. **`transport {}` on a just-opened demo describes the wrong thing.** The answer was *"The window is stopped on the
   practice loop, at 0:00 of 0:00."* The window says "Stopped: "intro"" and the runner shows `idea/section intro`
   (same answer twice, `p2` and after reopening). An agent that trusts this will give wrong advice.
   *Fix:* report what the top bar shows. In my runs, the answer was right once Play had been pressed.

4. **The "Silence the built-in guitar" button can disagree with what it does** (`07-after-silence.png`). In run 1
   I pressed Silence, then Undo, and closed the app. On the next start the button read "Silence the built-in guitar
   while I play", but clicking it said *"The built-in guitar plays again."* So the guitar had stayed silent while the
   label said otherwise. In a single run the label and the action matched each time, and after "Use my take" → Undo
   the label went back to "Silence…" (`10-undo.png`). I can't tell from outside whether the silence survives a
   restart or whether Undo leaves it on. Either way, he could end up with a silent guitar and no sign of it. *Fix:* make
   the label come from the real state every time the window opens. Close the silence when the window closes, or show
   "built-in guitar silenced" in the Mixer's Guitar row.

5. **Agent actions on the window aren't credited the same way and aren't in the Agents log.**
   - "Your agent pressed Play." / "Your agent moved to bar 5." / "Your agent pressed Stop." are good.
   - `{"what":"song","bar":9,"play":true}` shows only *"Playing the whole song."*
   - `{"what":"loop"}` shows *"Back to the loop."*

   Neither says the agent did it, so he'll think he clicked something. The Agents panel lists none of the transport
   actions (`16-agents-log.png`), so a status line he missed is gone for good. *Fix:* start all of them with "Your
   agent …" ("Your agent started the whole song from bar 9."). Add one log line per run of transport actions
   ("pressed Play / Stop").

## Round-6 check

| Round 6 item | Now | Evidence |
|---|---|---|
| 1. K with the loop stopped makes a new idea | **FIXED** | Opened Play it yourself on "intro", pressed Silence, then Listen (the loop started), stopped it with Space, played `line 120 8`, pressed K: *"Kept your guitar take on "intro": 8 bars."* "ideas 0", so no new idea. "Use my take instead" then worked: *"Your take plays in place of the built-in guitar."* Undo: *"Undone: Your take plays in place of the built-in guitar."* (`08-stopped-keep.png`, `09-use-take.png`, `10-undo.png`). |
| 2. Nothing on the first screen points to the demos | **FIXED** | Under the empty tape: *"Or look at a finished song first:  Last Tram to Lapa  Dorian Sauce  Rise  Two Bars of Sunday (your takes)"* as buttons (`01-first-open.png`). Clicking Rise: *"Opened 'Demo - Rise'. Your agent now works on this project too."* |
| 3. Wording after a keep ("idea INTRO", "9 bars", silent Silence) | **PARTLY** | "idea INTRO" is gone and Silence now speaks (*"The built-in guitar is silent. Play it yourself."*). With the loop **playing**, K still says *"Kept your guitar take on "intro": 9 bars. You played 9 bars and the part is 8 bars long, so only the first 8 bars are used."* for an 8-bar `line 120 8`. With the loop stopped it said "8 bars". |
| 4. Take editor not in a guitarist's units | **FIXED (as seen)** | "Instrument Guitar · Starts at bar 1 · Plays for 6 bars · Repeats: again and again, as a loop of whole bars · Leaves out 0.00 seconds from the start of the recording · Loudness as recorded" (`20-take-editor.png`). "Leaves out … seconds" is still in seconds, but it reads fine. I didn't drag the controls, so "bar 2, beat 3" and "+3.0" were not seen. |
| 5. Demo block cards and Agents log full of jargon | **FIXED, one leftover** | Rise's cards: "Keeps the low end clean and adds a growl on top, so the bass line comes through on small speakers…", slider ends "off … growl". Agents log: *"1 try did not work (nothing was changed by it). Show it"*, then plain lines. Leftover: the Riff Amp card still shows **"Bright 1.0 dB"** (`03-play-part.png`, bottom left). |
| Song draft banner in demos with no "Undo song changes" | **FIXED** | Demos open with no banner. In my own project the banner has Hear the song / Keep song changes / **Undo song changes** (`19-eve-song.png`). |
| "your playing" on the keys row (Sunday) | **not checked** | I didn't open Sunday this round. |
| Mixer's Drums row half hidden | **PARTLY** | "Drums +0.0" shows, but Kick … Room are below the fold of the Mixer box, and the Agents panel is under it (`01-first-open.png`). |
| Editor/window covers the timeline | **as designed** | "Play it yourself" sits under the top bar and covers the timeline. The top bar stays usable (see step 3). |
| Top-bar Tempo gone after the first idea | **NOT FIXED** | Empty project: a "117 bpm" box. After idea A: "117 bpm · 6 bars" as plain grey text (`19-eve-song.png`). |
| Take quietly shorter after a move | **not checked** | I didn't drag Starts at this round. |
| Off-tempo strum not explained | **FIXED** | *"New idea A: kept 6 bars at 117 bpm in G major: G \| Em \| Am \| D \| G \| %. It sounded like you played at about 110 bpm, not the drummer's 117: it was kept at the drummer's tempo. If it sounds wrong, set it right with "Tempo wrong?" on the card."* It's long, and "6 bars" for a 4-bar strum (see step 5), but it tells him. |

## Step 2: the very first screen

`01-first-open.png`. Empty "First jam", practice loop stopped. The Jam tab says "The tape is empty", then *"Switch on
Listen (top bar) and play. Everything is remembered for three minutes; press K to keep the last phrase."*, then *"Or
look at a finished song first:"* with four demo buttons. He will see them: they're the only buttons in the big empty
area. Blocks says "No blocks yet" with a two-line explanation. The Agents panel says "No agent has worked here yet." and
how to connect.

Opening Rise goes straight to the Song tab with no banner, header *"Rise in E minor · 2:00 · 8 parts"*, the order
buttons, and cards in plain words. Nothing asks him to decide something he didn't start. Good.

Small things:
- "Two Bars of Sunday (your takes)": "your takes" will puzzle him, because they aren't his. "(with recorded guitar)"
  would be clearer.
- To get back to his empty "First jam" he has to use the project menu. I didn't test that.

## Step 3: "Play a part myself" in Demo - Rise

`03-play-part.png`: "Play it yourself: intro". The three numbered steps, the chord chart and the tab, under a top bar
that is still visible.

| Step | Status line | OK? |
|---|---|---|
| 1 Silence | "The built-in guitar is silent. Play it yourself." The button becomes "Bring back the built-in guitar". | Yes. The row of buttons shifts left when the label gets shorter, which is why my first scripted click missed Listen. A person clicks what they see, so it's no problem for him. |
| 2 Listen | "Listening. Play the guitar along with the loop, then press K to keep your take on this part." The loop starts by itself. | Yes |
| Space (loop stopped), play, K | "Kept your guitar take on "intro": 8 bars." The loop starts again by itself after K. | Yes (fixed). The "Listening. Play … along with the loop" line stays up while the loop is stopped; minor. |
| Loop left playing, play, K | "Kept your guitar take on "intro": 9 bars. You played 9 bars and the part is 8 bars long…" | Wording, see table row 3 |
| 3 Use my take | "Your take plays in place of the built-in guitar." The window collapses to the wrong "nothing to learn" message. | **No**, Fix first 1 (`09-use-take.png`) |
| Undo | "Undone: Your take plays in place of the built-in guitar." Window and tab come back. | Yes (`10-undo.png`) |
| Second Undo | Nothing changed in the status line. | Unclear: did it remove the take, the silence, or nothing? After this, the "your playing, repeating" band was still on the intro guitar row on top of the written notes (`13-agent-song-bar9.png`, `16-agents-log.png`). He can't tell whether his take or the built-in guitar plays there. |

**Top bar reachable the whole time?** Yes. With the window open, clicking ▶/■ at the top stopped the loop, the Sound
menu opened over the window (`11-topbar-menu.png`), and Space worked. The top bar gets wider when Listen is on (an
"Input" meter appears), so the play-mode picker moves right. That's harmless.

## Step 4: the agent presses Play (Demo - Rise)

| Agent call | Answer to the agent | Status line he sees | Judgement |
|---|---|---|---|
| `{}` | "The window is stopped on the practice loop, at 0:00 of 0:00." | (none) | **Wrong**: the window shows "Stopped: "intro"". Fix first 3 |
| `{"play":true}` | "playing the part "intro", now at bar 1 of 8 (0:00 of 0:16)" | "Your agent pressed Play." | Good |
| `{"bar":5}` | "now at bar 5 of 8 (0:08 of 0:16)" | "Your agent moved to bar 5." | Good |
| `{"what":"song","bar":9,"play":true}` | "The window is getting the whole song ready and starts it by itself in a few seconds." | "Playing the whole song." | It worked: the playhead was in "drumsin", and the stop that followed reported bar 10 of 60 (`13-agent-song-bar9.png`). But the answer doesn't confirm bar 9, and the status line doesn't say it was the agent. Fix first 5 |
| `{"play":false}` | "stopped on the whole song, at bar 10 of 60 (0:18 of 2:06)" | "Your agent pressed Stop." | Good. The song is "2:00" in the header and "2:06" here; trivial. |
| `{"what":"loop"}` | "stopped on the part "intro", at bar 1 of 8" | "Back to the loop." | It works, but it isn't credited to the agent |
| `{"bar":400}` | "at bar 8 of 8 (0:14 of 0:16)" | "Your agent moved to bar 8." | Out of range is silently clamped. Fix first 2 |
| `{"what":"nothing"}` | "FAILED: `what` is 'song' (the whole song) or 'loop' (the looped part). To choose which part loops, use set_song_loop." | unchanged | **Good**: a useful answer, and the person is left alone |
| `{"at_s":500,"play":true}` | "now at bar 1 of 8 (0:00 of 0:16)" | "Your agent moved to 8:20 and pressed Play." | **The status line is false.** Fix first 2 |

`get_state` has the "Window:" line while playing: *"Window: The window is playing the part "a", now at bar 5 of 6
(0:08 of 0:12). The person has Listen on, so they may be playing along."* The last sentence is a nice touch. In a
stopped demo I didn't see a Window line in the part of the output I filtered; not verified.

Would he understand who did what? Mostly yes, from "Your agent pressed Play." It breaks for "Playing the whole song."
and "Back to the loop.", and nothing goes into the Agents log.

## Step 5: an evening from an empty project

Fresh empty folder (pictures 19, 20).

| Step | What he sees | Stops him? |
|---|---|---|
| Listen, Space, `play strum 110 4`, K | "New idea A: kept **6 bars** at 117 bpm in G major: G \| Em \| Am \| D \| G \| %. It sounded like you played at about 110 bpm, not the drummer's 117: it was kept at the drummer's tempo. If it sounds wrong, set it right with "Tempo wrong?" on the card." | **Maybe.** It tells him about the tempo now, which is good. But he played 4 bars and got 6 with a "%" (repeat) bar at the end. The message is four sentences. *Fix: count the bars at the tempo he played, or say "about 4 bars" and trim. Shorten to two sentences.* |
| `play line 110 4` on top, K | "Added on top of idea A: 6 bars of guitar. It sounded like you played at about 110 bpm, but the idea is at 117: it was fitted to that." | No. But the Song timeline shows only one "your playing" band on the guitar row, so his second take can't be seen or clicked on its own (`19-eve-song.png`). Not verified whether both play. |
| Agent makes a guitar sound (amp-crunch) | "Your agent made "Crunch Amp" for the guitar. It is a draft in Blocks: try the slider, then Keep or Discard." Card says "A rock amplifier and speaker for a direct guitar…", "off … more gain", "Tone 0.50". | No. "Tone 0.50" is a bare number. |
| Agent presses Play while he has Listen on | "Your agent pressed Play." | No. Good that the agent is told he may be playing along. |
| A wrongly named agent call (my mistake, `create_song`) | Status: **"Your agent create song (failed). It can try again if you ask."** | Broken English. *Fix:* "Your agent tried something that did not work; it can try again if you ask." Folding the failure into the log works ("2 tries did not work (nothing was changed by them). Show them"). |
| Agent orders the song (`set_song`, A A A) | Banner: "SONG DRAFT Your agent: 2 changes to the song · the parts now play in this order: idea A, idea A, idea A · the song is now called "Evening"" with **Hear the song / Keep song changes / Undo song changes**. Header "Evening in G · 0:37 · 1 part, 3 in the order". | No. Clear. |
| Song tab, click his take | "Your guitar in idea A" editor with the new wording (`20-take-editor.png`) | No |

Where he'd stop: nowhere fatal. He'd frown at "6 bars" for what he played as 4. Then he'd look for the Tempo box that
was in the top bar a minute ago, and it's gone.

## Anything worse than round 6

- **New, as far as I can tell:** the "nothing to learn here" collapse after "Use my take" (Fix first 1). Round 6
  didn't mention it, but I haven't compared with round 6's `16-use-my-take.png`.
- **New with the new feature:** the false "moved to 8:20" status (Fix first 2).
- Nothing else got worse that I saw.

## What worked well (keep it)

- The demo buttons on the empty first screen.
- K inside "Play it yourself" keeps the take on the part, playing or stopped, and says so in one line.
- "Silence" now says what it did, and the button label flips to "Bring back the built-in guitar".
- The take editor's wording: "Instrument", "Starts at bar 1", "Plays for 6 bars", "Loudness as recorded".
- Demo cards in plain words, with plain slider ends ("off … growl", "off … glued").
- Failed agent tries folded into one line with "Show them".
- "Your agent pressed Play." / "moved to bar 5." / "pressed Stop." The agent is told when the person has Listen on.
- The wrong `what` gets a short, useful answer and leaves the window alone.
- The song-draft banner in his own project: plain list of changes, with Hear / Keep / Undo.

## What I could not check

- **Sound:** whether Silence really silences, whether his take or the built-in guitar plays after Undo, and whether
  the second guitar take plays.
- **Restart behaviour of Silence** (Fix first 4): I saw the mismatch once, after Silence → Undo → restart, and
  couldn't pin down which step caused it.
- Take-editor drags ("bar 2, beat 3", "+3.0"), the Sunday demo, the Two Bars take click, and the "7 parts, 11 in the
  order" header (I used Rise, which has 8 and 8).
- Cmd+Z and a real guitar.
