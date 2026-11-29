# Morning report, Sunday 29 November

SuperJam is a working app in `~/code/superjam`. You can jam into it, keep a phrase with one key, get a real
drummer's groove and a bass under it, edit the drums, have an agent write new effects and whole song
arrangements as drafts you keep or undo, and export a WAV. It was checked without sound: by 95 automated
tests, by measurements, and by ten rounds of simulated first-time users driving the real window.

**Nobody has heard any of it, and no real guitar has been plugged in.** Those are the two things only you can
check. The next two sections say how, in about half an hour.

## Try it

```sh
open ~/code/superjam/docs/tour/tour.mp4       # 91 s walkthrough made from real window pictures
```

```sh
cd ~/code/superjam && ./target/debug/superjam
```

The second command opens the window. It is already built, and four songs the agent wrote overnight are already
in its project list. It is also installed as a Mac app: SuperJam is in Applications, and `superjam` and `sj` work in a terminal.

In the window:

1. The first start makes a project called "First jam" and plays nothing until you press **Play** (Space). That
   is the practice drummer. Set its tempo in the top bar and its style with **Band plays**. The empty project
   also offers the four finished songs ("Or look at a finished song first:"); "Two Bars of Sunday (your
   takes)" is built around two of your own recordings from lupe.
2. **Sound** (top bar) chooses where you hear SuperJam and where your guitar comes in. Use headphones or an
   audio interface: with the laptop's microphone and speakers "Hear myself" stays off so it cannot howl.
3. Click **Listen** and play. The Mac will ask for microphone permission the first time. I could not click
   through that prompt, so this step is untried on a real input. An input that cannot run at 48000 Hz is
   converted as it comes in.
4. When something was good, press **K**. It becomes an idea with tempo, key, chords, a drummer and a bass.
   Pick other drummers and bass styles on the idea's card.
5. The project name (top left) is a menu: start a new project, or **Open another** to get back to a demo.
6. To bring in an agent: `claude mcp add superjam -- ~/code/superjam/target/debug/sj mcp`, or install the
   opencode plugin (`opencode-superjam/docs/SETUP.md`). Then ask in plain words, for example "make the kick
   punchier", "build a song around idea A" or "play the whole song from the chorus".

`docs/getting-started.md` has the longer version.

## Listen first

```sh
open ~/code/superjam/listen-first/index.html
```

One page with everything worth a listen: the four songs, 25 before/after pairs of agent-made effects, 8
drummer comparisons, bass made from a guitar, and tone matching on your own takes. Answers are hidden until
you ask for them. **Copy my answers** gives text you can paste into the chat. It takes about 20 minutes and
settles three questions that measurements could not:

- Do the agent's effects move the sound the way the words say?
- Does the "human feel" drumming pass for the real drummer's take?
- Which way of making a bass from your guitar is good enough to keep?

A Gemini listening model was tried as a stand-in for your ears. It failed every planted fault on mixed music
(0 of 32), so its opinions are not used anywhere in this report.

## The two tests the plan asked for

**Test A, the sound customizer: go.** An agent writes a small effect in Faust, the app compiles it, runs it in
a sandbox and checks it before you ever hear it.

| Question | Result |
|---|---|
| Does the agent produce a working effect? | 96 of 96 requests ended with one installed, across four runs. Sonnet got it first try on 18 of 24; the median time to sound was 8 s. |
| What goes wrong? | Of 154 attempts, 6 did not compile and 28 failed a check and were sent back. Words like "denser", "fatter" and "juicier" are the weak spot. |
| Do the checks matter? | Yes. With measurements hidden, 6 of 24 installed effects failed the hidden checks. |
| Is a recipe library needed? | Less than expected: without it the agent still installed 24 of 24, with more retries. |
| Does a stack run live? | 7 effects with every slider moving used at most 5% of the time available, on the real sound card at a 2.7 ms buffer, with no dropouts in 20 s (zeros were sent to the speakers). |
| Do they sound like the words? | Unknown until you listen. The listening model said 67% for effects built with measurements against 51% for ones built blind, but it is not a reliable judge. |

**Test B, capture: works, with two marks missed.**

| Piece | Result |
|---|---|
| Finding the notes | F 0.97. |
| Chords | Root right on 96% of beats, exact chord on 78% (simulated playing). |
| Tightening | Timing spread down 74%, no clicks. Passes. |
| Keep to loop | 265 ms. Passes. |
| Tempo with a drummer or click going | Known, so not a problem. |
| Tempo of free playing | 83% right on simulated phrases (98% within the top three). **Your own takes: 7 of 11** (was 4; the mark was 8). The idea card offers the other readings and takes a typed tempo. |
| Picking the cleanest of several passes | Cleanest chosen 82.5% of the time (mark 90%); a bad pass chosen 2 times in 240. |

## What exists

| Piece | What it does | How it was checked |
|---|---|---|
| Blocks (effects) | Agent-written or ready-made (14), one slider each, drafts with Keep and Discard, exact bypass at zero, loudness matched, switched off if they misbehave. | Tests; four experiment runs; a stress run on the sound card. |
| Jam tab | Always listening for three minutes; K keeps the last phrase or a marked stretch; ideas with tempo, key, chords; layers on top; a file dropped on the window becomes an idea; Voice, Lead, Guitar, or Bass made from your guitar. | Tests with a simulated guitarist; ten review rounds. |
| The band | 1,150 real drummers' grooves with human timing and loudness; a drummer chosen to suit the phrase; bass styles that follow chords and kick; styles by genre. | Tests; held-out comparison with real takes. |
| Drums tab | Grid editing, groove search by words, one-click changes (half time, busier, swing...), fills, feel, tap-in with F, J, H. | Tests; review rounds. |
| Song tab | Sections with their own tempo, order row, whole-song playback, your takes on the timeline with an editor, "Play a part myself" (tab for a written part, then your take in its place), export. | Tests; review rounds. |
| Agent side | 41 tools over MCP: sounds, drums, bass, written parts, takes, recordings, song order, export, tone matching, and Play, Stop and the playhead of the open window. The agent gets before/after pictures. Its changes are drafts. | Run inside real opencode: all five trials worked. The Play control was added after that and has its own test. |
| Instruments | Multi-microphone drum kit (Naked Drums), sampled bass, built-in keys, organ, guitar, lead, voice. | Measured; not heard. |
| Mixer, Undo, projects, Sound menu | A level for each instrument, the kit and everything; Undo for the last change; named projects; device choice. | Tests; review rounds. |
| opencode plugin | A panel with the song timeline, drafts, playback and a feed. | 14 tests; loads in a scratch opencode server. Not tried inside opencode Desktop. |
| Videos | `docs/tour/tour.mp4` (walkthrough, 91 s) and `docs/video/animatic.mp4` (launch film animatic, 66 s). | Frames viewed. |

Size: about 37,000 lines of Rust in 12 crates plus the window, 2,200 of TypeScript, 2,400 of Python.

## Simulated first-time users

Ten rounds of agents played a guitarist with no production experience, drove the real window through a
script runner, and wrote down what confused them. 124 findings went into `docs/reviews/fix-list.md`: 100 fixed,
6 partly, 16 left, 2 as intended. The verdicts went from "the app keeps quietly overruling him" (round 2) to
"probably yes, but only the first time" (3), "yes, ready" (4), "yes, with one warning" (5), "yes, if someone
tells him where the demos are" (6) and a plain "yes" in rounds 7 to 10. The warning and the demos are both
fixed: an empty project now offers the demo songs on its first screen.

The runner cannot hear, drag, double-click or press Cmd+Z, so those remain unchecked.

## What I think of it

The flow from playing to an idea with a band works and reads clearly. I would expect three things to bother
you in the first hour:

- **Free tempo reading.** With no drummer going, the tempo was read wrong for about one simulated phrase in
  six and for four of your own eleven takes. Starting the practice drummer first avoids it.
- **How it sounds.** The mixes measured boxy and dull before a fix at 03:50 and measure reasonable now, but
  that is a measurement.
- **Latency through the app** is untested on a real input. The buffer is 2.7 ms and the bar-line maths
  assumes 25 ms round trip, which is a guess.

## Missed marks and known weak spots

- Tone matching from a recording gets the family of a sound, not a clone (`docs/tone-results.md`). Pulling a
  guitar out of a full mix was not attempted, so "Eddie Van Halen's tone" is not there.
- The drummer that follows your phrase picks the right style 6 of 12 times without a genre word and 8 of 12
  with one (mark 10). Choose a style in **Band plays**.
- "Simpler" in the Drums tab can remove a hit you placed by hand.
- Your second rocky-groove take reads 119 bpm (played at 116), and none of the offered tempos is near 116.
- Bass made from a chord recording is unreliable; the tool warns. Single-note lines work.
- Everything assumes 4 beats in a bar when you jam. Songs can hold other meters, the Jam tab cannot.

## Not done from the plan

- **One project file.** A project is a folder named `Something.sj`, not a single file like SuperBrick's `.sb`.
- **Moving clips freely.** Takes can be moved, trimmed, repeated, copied and removed, but only within a part.
  There is no cut, paste or drag on the timeline, and effects apply to an instrument, not to one clip.
- **Amp captures and speaker impulse responses** (the Neural Amp Modeler player and convolver).
- **Pitch correction for singing**, MIDI input, searching sample libraries.
- **Installing the plugin** into your real opencode, and trying it in opencode Desktop.
- **Experiment 6**, the amp under your fingers: it needs sound and a guitar.
- **A general command log.** Undo covers the last change, not a history.

## What I did on your Mac

- **Nothing is committed** in `~/code/superjam`. Say the word and I will make the first commit.
- **lupe** is on the branch `pre-supernote` with one commit of your pending work, not pushed. The research
  notes moved from lupe into `superjam/docs/research`.
- **Downloads**: the Faust compiler (npm, 35 MB), Naked Drums (1.2 GB), Growlybass (340 MB), GuitarSet for
  testing, and a small beat-tracking model. Licences are in `docs/licences.md`; everything shipped is
  permissive or CC BY.
- **Data** is in `~/Library/Application Support/superjam` (about 7 GB, of which 2.6 GB is test data you can
  delete). The groove library was copied there from lupe's folder; lupe's copy is untouched.
- **The disk filled up at 03:20.** The build folder had reached 20 GB. I deleted build caches, 54 intermediate
  song renders and one worker's scratch build, all made overnight. Nothing of yours was removed. Builds now
  keep less (`Cargo.toml`); 10 GB is free.
- **Clips made from three of your lupe recordings went to Gemini.** A worker running the listening check sent
  short dry guitar lines from `bassa`, `jam-4` and `jam-7`, and their bass versions, to the Gemini model
  through your local setup. I had not told it to keep your recordings out, and I should have. Everything else
  sent there was generated audio.
- **No sound was played** and the volume was not touched. `caffeinate` kept the Mac awake and ends by itself
  before 9:00.
- **This chat is still attached to the lupe folder.** Moving it to `~/code/superjam` was refused by the app
  while you were away; ask and I will try again.

## For you to decide

1. Listen (`listen-first/index.html`) and plug in a guitar. Tell me what is wrong; that sets the next work.
2. Whether to commit, and whether the name SuperJam stays.
3. What comes next. My suggestion: fix what your ears and hands find, then the single project file and free
   clip editing, then install the plugin and record the real demo.

## Where things are

| Read | For |
|---|---|
| `docs/getting-started.md` | Using the app. |
| `docs/test-results.md`, `docs/blind-results.md` | Test A in full. |
| `docs/test-b-results.md` | Test B in full, with the tempo addendum. |
| `docs/band-results.md`, `docs/drums-panel.md` | Drummer, human feel, bass styles, the drum editor. |
| `docs/bass-results.md`, `docs/tone-results.md` | Bass from guitar; tone matching. |
| `docs/song-results.md`, `docs/sound-quality.md`, `docs/listening-check.md` | Songs, instruments, what was measured in the mixes. |
| `docs/mcp-end-to-end.md` | The agent path inside real opencode. |
| `docs/reviews/` | The ten simulated first-time users and the fix list. |
| `docs/video/README.md`, `docs/tour/README.md` | How each video was made and what is staged in it. |
| `docs/licences.md` | Every licence, with what to do if SuperJam is sold. |
| `docs/status.md` | The overnight log, hour by hour. |
| `docs/plan.md` | The plan this was built from. |

## Last update, 07:40 (read this first if short on time)

Work paused at 06:15 when the usage limit was reached and went on at 07:10 after it reset. These are the
final numbers; the sections above agree with them.

- **Tests:** `cargo test --workspace` passes on the final code: 95 passed, 0 failed, 2 ignored. One run at
  07:33 failed two effect-safety tests. The cause was in the tests, not the app: two of them wrote the same
  scratch file at the same moment. Each now has its own folder; they passed six times in a row afterwards.
- **Sound card:** a 10 second run on the real output with silence sent to it, after the last audio changes: 128-frame buffers (2.7 ms), worst case 6% of a deadline, the longest wait between two buffers was one buffer, no effect switched off.
- **Simulated first-time users:** ten rounds ran; rounds 7 to 10 each said "yes", ready. Round 10 was a
  short check of the final build and found nothing that got worse. The fix list (`docs/reviews/fix-list.md`)
  has 124 findings: 100 fixed, 6 partly, 16 left, 2 as intended.
- **Fixed after 05:45:** Undo takes back a keep, and puts "Keep as" and the place back so K keeps it the same
  way again; a built-in part you replaced with your own take can be brought back even after a restart; effect
  knobs show a percent, not dB or Hz; dropping a voice memo, mp3, AIFF or FLAC on the window works; an effect
  whose code never returns is switched off after about 100 ms and can no longer hang the sound; jumps of the
  playhead no longer click; the song draft bar says when a new part has chords nobody plays; the Add block
  menu says what each block does; the Song timeline shows each bar's chord under the part names.
- **Tour video:** `docs/tour/tour.mp4` was captured again from the 06:08 build, so it shows the window almost
  as it is now (the wording changes from rounds 9 and 10 and the chords on the song timeline came after). The 05:00 cut is kept as `docs/tour/tour-0500.mp4`.
- **Launch film:** `docs/video/animatic.mp4` is the final 66 second cut from 06:16, with the three fixes I
  asked for (idea card with its chords, the song timeline filling the frame, a shorter end card). It is an
  animatic, as you asked. One effect card in it still shows a knob as "Bright 1.0 dB" for about a second;
  the window now shows a percent. `docs/video/README.md` ends with the director's list of what a full
  render would still need.
- **Still true:** nobody has listened to anything, live guitar on a real input is untried, and nothing is
  committed.
