# SuperJam tour video

`tour.mp4` is a 91-second walkthrough of a first evening with SuperJam: 1920x1080, 24 fps, H.264 + AAC,
20 MB. Every picture in it is a real screenshot of the app window. Each step shows one or two
screenshots with a slow zoom in, orange boxes around the part the caption talks about, and a caption
bar. The steps cross-fade into each other. The order follows `docs/getting-started.md`.

**Music:** `~/Library/Application Support/superjam/songs/fromjam/out2/song.wav`, the song an agent
built around the owner's own two takes. It plays from its start and fades out over the last 5 seconds.

Recaptured at 06:15 on 2026-11-29 from the window as it was then, after these changes: knobs show a
percent, the Keep button names where the take goes, Undo covers a keep, and the idea cards and Song tab
look a little different. The soundtrack was also re-exported with a bass fix. The 05:00 cut is kept as
`tour-0500.mp4`.

## Step by step

| # | Still(s) in `stills/` | What it shows |
|---|---|---|
| 1 | `01-practice` | First open: Play starts the practice drummer. Band plays = funk, Tempo dragged to 90 bpm. |
| 2 | `02-kept` | Listen on, play a phrase, press K. The status line reads "New idea A: kept 4 bars at 90 bpm in G major: Em \| Am \| D \| G", and idea A's card appears. |
| 3 | `03-card` | The card: the chords it read from the playing, and the Drummer and Bass choices (set to funk 3 and Root and fifth). |
| 4 | `04-lead`, `05-voice` | Keep as set to Lead, a line played, and the Keep button now reads "Keep lead on idea A (K)". The shot is taken just before K. After a keep, Keep as goes back to Guitar, so the next shot is idea A's card after a voice part is kept too ("On top, 1 lead", "On top, 2 voice"). |
| 5 | `07-dropped` | Idea B (another riff), and idea C: the owner's take `rocky-groove.media/track-1-take-1.wav` dropped in (12 bars, 116 bpm, with a "Tempo wrong? maybe 74/146" choice). |
| 6 | `08-drums-busier`, `09-tap` | Drums tab: the real drummer's groove, one click on Busier, then Tap a beat with F/J/H. |
| 7 | `10-agent-drafts`, `11-without` | The agent made three blocks with real names: Kick Punch, Warm Crunch and Voice Slap. They show as yellow drafts with one slider. The next shot: Kick Punch's slider moved to +75%, Hear set to Without, then Keep. |
| 8 | `12-song-draft` | The agent wrote the song "First Evening". The SONG DRAFT bar reads "Your agent: 8 changes to the song" and lists them. It has Hear the song, Keep song changes and Undo song changes. |
| 9 | `14-song-playing`, `15-export` | Song tab: 8 parts (intro, verse, chorus, verse, chorus, bridge, chorus, outro), 1:25, fading out at the end. Play the whole song, then Export. |
| end | — | "SuperJam: jam first, then let your agent finish the song". Then `python3 tools/install.py`, `open dist/SuperJam.app`, and `docs/getting-started.md`. |

`13-song-draft-tab.png` (the Song tab before Keep song changes) is kept with the stills but is not used
in the film.

## What is staged

- **The playing is a stand-in.** The runner's `play strum|line|riff 90 4` command feeds a made-up
  guitar into the app's input. Nobody played an instrument. The dropped take (idea C) is real: the
  owner recorded it.
- **The agent calls are scripted.** No agent chat happened. The runner script sent the same tool calls
  an agent would send: `create_block` with the amp-crunch, transient-shaper and slap-echo recipes, then
  `set_section`, `set_drums`, `set_bass`, `set_part` and `set_song`. The captions' "ask your agent in
  plain words" describes what a user would do. The film does not show a real conversation.
- The window was driven with the frozen runner `drive-review`, which clicks, drags and presses keys in
  the real app. In the Export shot, the picture is zoomed onto the Export button. Unzoomed, the status
  line shows the long scratch-folder path where that run saved the WAV.

## How to make it again

```sh
python3 tools/tour/make.py capture    # drives the window, refreshes docs/tour/stills/*.png
python3 tools/tour/make.py film       # writes docs/tour/tour.mp4 (about 1 minute, plays nothing)
python3 tools/tour/make.py frames DIR # the last frame of every shot, to check by eye
```

- `tools/tour/scripts/01.txt` to `10.txt` are the runner scripts. `capture` runs them in order on a
  fresh project folder, and each run reopens the same project. Some steps click by position
  (`click-at`): the Band plays and Keep as menus, and the Keep buttons on the block cards. If the
  window layout changes, update those numbers. Running `look` in a script prints the new positions.
- Captions, highlight boxes (in 1920x1200 window-picture pixels), shot lengths and zoom amounts are
  all in the `BEATS` list at the top of `tools/tour/make.py`. A caption has at most two lines. The
  script stops if a line is too wide.
- Needs only PIL and `/opt/homebrew/bin/ffmpeg`.
