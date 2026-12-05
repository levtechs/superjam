# SuperJam launch video: animatic

**State (06:20):** complete and final for this night: every shot is the full-quality master or a finished UI render, with the 05:30 fixes in (filled chords, a full-frame Song timeline, a 5 s end card, a longer finale). No render is running.

`animatic.mp4`: 66 s, 1920x1080, 24 fps, H.264 + AAC, about 19 MB. The treatment (concept, shot list,
soundtrack edit) is in `treatment.md`; one frame per shot is in `stills/`.

The cut is already better than a layout animatic. The 3D shots are the full-quality EEVEE master
(1080p, 96 TAA samples, motion blur, every frame; rendered 03:15–05:04 on both cards), and the UI
shots are finished Remotion renders built on real captures of the app and the plugin. What it still
lacks is the polish listed below, a colour grade, and a Cycles pass if that is wanted.

## What is in the cut

The concept is "The Thread": the player's riff becomes an orange filament of light. The band, the
agent's blocks and the song sections are drawn as more strands around it, and every pulse, swell and
pitch movement comes from the real note events of the song "Rise". The track is the real song, cut on
bar lines (120 bpm, so one bar is 2 s): the riff alone, then the drums, the bass, the band, the
agent's blocks switching on, the chorus, the finale and the outro. Each stage is one of the song's
real stage mixes (`stage1-riff` … `stage5-final`). The music plays through and never restarts.
The audio comes from the rebalanced render of Rise (`songs/rise/out2`, with a fuller bass) and plays
at −15.8 LUFS integrated.

| Time | Shot | Kind |
|---|---|---|
| 0:00 | 1 Hook: macro of the pick hand, the filament whips off the string on frame 1 | 3D |
| 0:02 | 2 Wide from behind: the riff pours out as a line of light | 3D |
| 0:06 | 3 The line snaps into a loop over the player | 3D |
| 0:08 | 4 SuperJam Jam tab (real capture): the phrase lands on the tape, then the Idea A card with bpm, key and chords | UI |
| 0:11 | 5 Low orbit: drum hits run along the loop as white pulses | 3D |
| 0:16 | 6 The bass rises out of the floor as an amber ring | 3D |
| 0:20 | 7 opencode: the sentence "make the riff heavier and build this into a song" is typed | UI |
| 0:24 | 8 opencode: the `superjam_create_block riff-amp` call and the real Faust code stream in | UI |
| 0:28 | 9 The code flies off as light and folds into a hologram "Riff Amp" pedal with one slider | 3D |
| 0:32 | 10 SuperJam block card: DRAFT by agent, the slider goes up, Keep (the blocks switch on here in the music) | UI |
| 0:36 | 11 The thread is braided and thick, the lamp swells | 3D |
| 0:40 | 12 SuperJam Song tab (real capture of the Rise demo), filling the frame: every lane full and coloured, the playhead runs | UI |
| 0:45 | 13 The eight real section names stack into a spiral of rings | 3D |
| 0:48 | 14 Finale: every strand ignites, and the camera cranes slowly up through the spiral into the outro (13 s) | 3D |
| 1:01 | 15 End card (5 s): SuperJam mark and wordmark, "a jam-first studio your agent can drive", "plugin for" + the opencode logo | UI |

How the brief is met:
- **Fast hook with sound:** the first note and the light hit on frame 1.
- **A 3D human with a guitar:** a seated player whose hands are posed on the neck and the strings.
  He is always shot from behind or below eye level, so his face is never seen. His right hand picks
  on every real guitar onset, his left hand follows the pitch along the frets, and his head nods on
  the kicks.
- **opencode on screen:** shots 7 and 8, plus its logo on the end card.
- **Only real material:** all UI text, block names, code and section names are taken from the app,
  the plugin or the Rise session.

## What is still rough

- **The player model** is the kit human. The back of his head and his hair look game-like in shots
  2 and 9 when they are close.
- **The bass ring in shot 6** appears on the floor exactly on the cut where the bass comes in. It
  lifts, flashes on every real bass note, and leaves small humps where the notes were. It is still a
  ring, not a cable.
- **Shot 9:** the Faust lines blur into a streak as they fly into the pedal. An attached shoulder
  edge shows at the frame edge for a moment at about 0:30. The camera was moved so that a hand cut
  off by the frame no longer appears.
- **The "Riff Amp" pedal** is still visible, small, for the first second of shot 11, then shrinks
  and drops into the riff ring (36.2–37.6 s), so the block is shown joining the sound. It is tiny at
  that distance, so the hand-off is subtle.
- **Shot 14** runs 13 s and ends looking straight down a tunnel of rings. The player is tiny at the
  centre.
- **UI4, UI10, UI12** are captured from the 05:25 drive-review build on copies of the sessions. UI4
  is a strummed phrase at 120 bpm (chords "Em | Am | D | G" filled in, the "Tempo wrong?" row kept
  out of frame), so the tape is that strum, not the Rise guitar take. UI10 has the new plain-words
  Riff Amp description. UI12 is the Song tab of the Rise demo project (`tools/demo_projects.py`),
  filling the frame with a slow pan; its header reads "in E minor · 2:00 · 8 parts" and the voice
  lane is empty.
- **UI8:** the end of the long `amp = …` code line is cropped on the right.
- **Cuts:** most cuts are hard cuts on a bar line. Five cuts where the light carries over are short
  centred dissolves: shot 3→4, 8→9, 9→10 and 12→13 dissolve over 8 frames, and 14→15 over 12. The 12→13 cut sits
  on a beat (0:45), not a bar line. Two
  of them are true matches: the loop dissolves into the Jam-tab tape, and the pedal into the Riff Amp
  card. The others only soften the change. `tools/edit_hardcuts.py`
  is the version of the editor without dissolves.

## Where everything is (toaster, `~/Desktop/lego/superjam-promo`)

For toaster itself (reaching it, the GPU lock, detaching long jobs, links for Lev), read `~/TOASTER.md` first. This
section is only where SuperJam's promo lives. The cuts are in `renders/cut/`; Lev watches them at
<https://levstoaster.tail36514f.ts.net:10000/home/lev/Desktop/lego/superjam-promo/renders/cut/>.

- **`blender/world.py`:** the stage, the player and the guitar.
- **`blender/film.py`:** the shot times, the player's performance driven by the real note events,
  and the light strands, which are rebuilt every frame.
- **`blender/render.py`:** the cameras for each shot, and rendering a shot, a frame range or test
  stills.
- **`audio/edit.py`** builds `audio/soundtrack.wav` and `audio/events_v.json` (the note events in
  video time) from the stage mixes and events in `ref/rise/`. The current soundtrack was built with
  `AUDIO_SRC=audio/rise2`, a copy of `out2`.
- **`ui/src/sj/`:** the Remotion source of the UI shots. Real captures are in `ui/public/sjcap/`;
  the output goes to `renders/ui/UI#.mp4`.
- **`tools/edit.py TIER`** puts together `renders/cut/animatic_<TIER>.mp4` from
  `renders/<TIER>/<shot>/f_####.png`, the UI mp4s and the soundtrack. If a 3D shot is missing at
  that tier, it uses the layout render instead.
- **`tools/queue.sh TIER GPU SHOT:f0:f1 …`** renders jobs one after another on one card through
  `tools/gpu_run.sh`. Its log is `logs/q_<gpu>.log`.

## Re-render commands

Run these on toaster. `finish()` never overwrites frames, so delete a shot's folder before
re-rendering it.

**Layout tier** (EEVEE 960x540, 4 samples, rendered on twos): about 10 min on two cards.

    cd ~/Desktop/lego/superjam-promo; rm -rf renders/layout/s*
    (setsid nohup tools/queue.sh layout 0 $(sed -n 1p tools/jobs.txt) >/dev/null 2>&1 &)
    (setsid nohup tools/queue.sh layout 1 $(sed -n 2p tools/jobs.txt) >/dev/null 2>&1 &)
    # when both logs/q_0.log and logs/q_1.log end with QUEUE END:
    python3 tools/edit.py layout

**Final-lite tier** (what is in this cut: EEVEE 1080p, 24 TAA): about 0.6 h on GPU 0 and GPU 1
together (888 frames at about 5 s per frame per card).

    cd ~/Desktop/lego/superjam-promo; rm -rf renders/final/s*
    (setsid nohup tools/queue.sh final 0 $(sed -n 1p tools/jobs.txt) >/dev/null 2>&1 &)
    (setsid nohup tools/queue.sh final 1 $(sed -n 2p tools/jobs.txt) >/dev/null 2>&1 &)
    python3 tools/edit.py final

**Full-quality master** (EEVEE 1080p, 96 TAA, motion blur, written to `renders/master/`): about
20 s per frame per card in practice, so about 1.8 h on GPU 0 and GPU 1 together (the actual run
took 1 h 49 min), or about 3.6 h on one card.

    cd ~/Desktop/lego/superjam-promo; rm -rf renders/master
    (TIERDIR=master MB=1 TAA=96 setsid nohup tools/queue.sh final 0 $(sed -n 1p tools/jobs.txt) >/dev/null 2>&1 &)
    (TIERDIR=master MB=1 TAA=96 setsid nohup tools/queue.sh final 1 $(sed -n 2p tools/jobs.txt) >/dev/null 2>&1 &)
    python3 tools/edit.py master   # a shot missing in master falls back to final, then layout

**UI shots** (CPU, Remotion): about 10 min.

    ssh toaster 'cd ~/Desktop/lego/superjam-promo/ui; tools/render.sh UI4 UI7 UI8 UI10 UI12 UI15'

**One 3D shot only, for example after a camera change:**

    rm -rf renders/final/s09_pedal
    tools/queue.sh final 0 s09_pedal:673:720 & tools/queue.sh final 1 s09_pedal:721:768 &

The frame ranges for each shot are in `tools/jobs.txt`; frame = video seconds × 24 + 1.

**Soundtrack only** (for example after Rise is re-rendered with the same file names and lengths):
this rebuilds `audio/soundtrack.wav` from the new stage files and remuxes it into the mp4 without
touching the pictures. It takes about a minute and runs on the Mac.

    scp toaster:Desktop/lego/superjam-promo/tools/recut_audio.sh /tmp/
    /tmp/recut_audio.sh "$HOME/Library/Application Support/superjam/songs/rise/out2" docs/video/animatic.mp4

## With more time

1. **Replace the player** with a better-modelled, rigged human (hair, cloth folds) and give him a
   real strumming wrist. This is the biggest gain in quality.
2. **Recapture UI4 with the Rise guitar take** on the tape.
3. **Build a bass cable** that physically rises out of the floor and coils around the stool,
   instead of the ring.
4. **Grade** the master: a light film grain and a shared warm curve, so the 3D and UI shots match.
5. **Make cut-downs** at 15 s (shots 1, 2, 3, 10, 14, 15) and 30 s from the same renders.
