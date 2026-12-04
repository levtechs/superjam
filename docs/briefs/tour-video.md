# A short tour video made from the real window

The owner asked for "a report of everything you've done, ideally some kind of demo video/tutorial". The promo
animatic (docs/video/) is the flashy one and belongs to another worker. Yours is the plain one: **a 70 to 100
second walkthrough that shows a first evening with SuperJam, built only from pictures of the real window**, with
a caption per step and one of the songs made tonight as the soundtrack. Someone who watches it should know how
to use the app.

## Ground rules

- No sound may be played on this Mac, ever: the owner is asleep next to it. Write files; never open, play or
  preview them with a player. `ffmpeg`/`ffprobe` are at `/opt/homebrew/bin`. Do not change the volume.
- No commits. Edit only `docs/tour/**` and `tools/tour/**`. Keep scratch files small and inside your own
  scratch folder; the disk is tight (about 12 GB free): do not build the Rust workspace, use the frozen
  binaries below.
- Nothing that needs approval: no installs, no downloads, no network.

## Tools

- The window is driven by `~/Library/Application Support/superjam/bin/drive-review SCRIPT --projects DIR --out DIR`
  (a frozen copy of `app/examples/drive.rs`; read that file's header for the commands: `look`, `shot NAME`,
  `click LABEL`, `click-at X Y`, `drag`, `key K`, `type TEXT`, `wait N`, `play STYLE BPM BARS`, `agent TOOL {json}`,
  `tab NAME`, `drop PATH`, `status`). Pictures are 1920x1200. `look` lists what is on screen with positions.
  `docs/briefs/new-user-review.md` and `new-user-review-3.md` explain the runner in more detail, and
  `docs/reviews/new-user-4.md` shows whole flows that work.
- The agent's side: `agent TOOL {json}` inside a script, or `sj-review call TOOL '{json}'` beside the runner with
  `--session <project folder>`. `sj-review guide` and `sj-review tools` describe the tools. Recipes make blocks
  quickly: `create_block {"recipe":"amp-crunch"}`.
- `docs/getting-started.md` is the written version of the same tour: follow its order.
- PIL is installed (`python3 -c "import PIL"`), for captions and compositing. Font: any system font.

## The story (one picture or short run of pictures per beat)

1. First open: the practice drummer, style and tempo.
2. Listen on, play a riff, press K: "New idea A: kept 4 bars at ..." and the idea card.
3. The card: chords read from the playing, a drummer and a bass player to choose.
4. A second part on top (a lead line), and a sung line if it reads well.
5. Drums tab: a real drummer's groove, one click changes, tap a beat.
6. The agent: ask for a sound in plain words, it arrives as a draft with one slider, Keep or Discard.
7. The agent writes the rest of the song: the song draft bar, Keep song changes.
8. Song tab: the timeline, order, Play the whole song, Export.
9. End card: "SuperJam: jam first, then let your agent finish the song" and where to start
   (`python3 tools/install.py`, `open dist/SuperJam.app`, `docs/getting-started.md`).

Make the project look like real use: several ideas, two or three agent-made blocks with real names, a song with
five or more parts. You may drop the owner's take `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/rocky-groove.media/track-1-take-1.wav`
as one of the ideas.

## Making the film

- 1920x1080, 24 or 30 fps, H.264 + AAC, under 40 MB. Each beat: the window picture (scaled to fit, on a dark
  ground), a slow push-in or a highlight box on the part being talked about, and a caption bar in plain words
  (white on dark, large enough to read on a phone, at most two lines). Cross-fade between beats.
- Soundtrack: `~/Library/Application Support/superjam/songs/fromjam/out2/song.wav` (the song an agent built
  around the owner's own two takes) if it exists, else `songs/funk/out2/song.wav`. Start from its start, fade
  out at the end. Say in the last caption or in the README which song it is.
- Script everything (`tools/tour/make.py` or similar) so it can be made again after the window changes:
  the runner scripts, the caption list, the compositing, the ffmpeg call.

## Hand in

- `docs/tour/tour.mp4`, `docs/tour/README.md` (what it shows beat by beat, how to remake it, what is staged:
  the "playing" is a stand-in player, the agent calls are scripted), and the stills in `docs/tour/stills/`.
- Check your own film: extract a frame per beat with ffmpeg and look at each one; fix captions that are cut
  off, pictures that show an error, or beats that show nothing happening.
- Send a half-way note with `--tell`, and stop by 06:20.
