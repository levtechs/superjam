# Brief: the SuperJam launch video (animatic)

You are the director and the whole crew. Work alone through the night; the owner is asleep and cannot answer.
Nothing you do may make a sound on this Mac, open a window that steals focus, or trigger a permission prompt.

## What SuperJam is

A jam-first music studio that an AI agent can drive (sibling of SuperBrick, "LEGO CAD your agent can drive").
You play guitar; the app always listens, keeps the good phrase, finds its tempo, key and chords, tightens the
timing, and a real-drummer groove and a bass line join in. Then you tell an agent in opencode what you want
("make the kick punchier", "build this into a song") and it does the sound-engineer work: it writes small
effect blocks as code (each one ends up as a pedal with ONE strength slider), arranges sections into a song,
and shows its changes as drafts that you keep or discard. Repo: `/Users/lev/code/superjam`. Read
`docs/plan.md` (the vision), `docs/status.md` and `docs/test-results.md` (what really exists tonight).
Only show things that exist or that the plan clearly names; no invented features, no fake branding.

## The owner's words (follow them)

- "ideally some kind of demo video/tutorial"; "same purpose as the superbrick promo, to catch eyes on twitter"
- "do everything on toaster (rendering, project files, etc)"
- "3d renders with someone playing an instrument would be nice"
- "ideally more artistic, flashy, be very stylistic. lego video was pretty bland, i want this to be pure art. maybe set a goal."
- "make just an animatic so you don't have to spend hours rendering stuff on toaster."
- "note that there are now 2 gpus available so use both efficiently for speed"
- "the video could follow a structure where the user is like making a song and the song is playing in the
  background of the video and as the video progresses the song gets better maybe starting from an
  idea/riff/beat and then becomes more and more cool like that style of video"

## How the last video was made: read this first

`/Users/lev/code/lego/superjam-video-howto.md` is the complete how-to from the SuperBrick promo session:
how to reach toaster (`ssh toaster`), where projects go (`~/Desktop/lego/<project>`, never new folders in `~`),
Blender 4.2.9 and `gpu_run.sh` (one job per card, `GPU=0|1` pins a card; split shots into chunks to use both),
the kit scripts (`kit.py`, `kit_irl.py`, `kit_human.py`: a realistic human, no faces shown), the Remotion 4
project with an opencode UI clone, the draft tier `PROMO_DRAFT=layout` (EEVEE 960x540, 1 to 3 s per frame),
and the rules (never `pkill -f` over ssh, never rsync with `--delete`, detach long jobs, at most 2 GB extra on
this Mac). It also lists what the owner liked and rejected. Liked: a fast hook with sound at once, hologram
and "Iron Man build" feel, the real app UI, moody warm renders, a real song. Rejected: slow start, gradient
callouts, fake branding, repeated actions, abrupt section changes, mannequin humans, floating hands, music
that restarts. His bar is "EPIC".

Make a new project folder on toaster, `~/Desktop/lego/superjam-promo`. Treat the SuperBrick promo folder as
read-only: copy what you need (kit scripts, the Remotion project, tools) into yours. Do not disturb other
jobs on toaster.

## The song under the video

An agent is writing it through SuperJam's own tools right now, a rock song in E minor that grows layer by layer:
`~/Library/Application Support/superjam/songs/rise/out/` will hold `stage1-riff.wav` (the bare riff),
`stage2-…`, up to `stage5-final.wav`, plus `song.wav` and `notes.md` (sections, tempo, what each stage adds).
The session that made it is `…/songs/rise/session/` (the real song data: `song.json`; real events for a
timeline: `cd` there and run the `sj` wrapper in `…/songs/rise/`: `./sj call --json get_song_events`).
If those files are not there yet, start with the treatment and the 3D work and look again later. If by
04:30 there is still no `stage5-final.wav`, use `…/songs/funk/out/song.wav` and cut your own stages from it.
The music must never restart: cut the stages so the video hears one continuous performance that keeps
gaining layers (the stages share tempo and bar lines; cross-fade on bar lines). Build the soundtrack with
ffmpeg on toaster. Never play audio on the Mac.

## Real material you can use

- Screenshots of the real app from its headless tests: `/Users/lev/code/superjam/target/shots/*.png`
  (2560x1600; more will appear during the night, including a Jam panel with the tape of what was played and a
  song timeline). Brand colour: orange rgb(255,122,47) on a dark theme; wordmark "SuperJam".
- Before/after spectrogram pictures the agent tools produce (`renders/*.png` inside any session folder, e.g.
  under `~/Library/Application Support/superjam/experiments/reliability/*/session/renders/`).
- Real effect code written by agents: `…/experiments/reliability/*/session/blocks/*/v*/block.dsp` and
  `manifest.json` (name, slider label, pole labels).
- The opencode plugin being built in `/Users/lev/code/superjam/opencode-superjam/` (screenshots in its docs).
- For UI shots, do what the last promo did: rebuild the UI in Remotion from the real look and real data
  (not screen recordings), with opencode as the agent window (the opencode clone already exists in the old
  project). The owner got his reach last time because opencode people reposted, so opencode must be clearly
  on screen.

## What to make

1. First, a goal. Write `docs/video/treatment.md` in the repo: one sentence of artistic goal, the look
   (one strong visual idea carried through, not a feature tour), and a shot list with times, what is seen,
   what is heard (which stage of the song), and which shots are 3D, which are UI. About 45 to 70 seconds,
   1920x1080, 24 fps. The first two seconds must hook with picture and sound together.
   The spine: one riff becomes a finished song. The player plays; the phrase is caught out of the air; a
   drummer and a bass fall in; a typed sentence becomes a pedal with one slider; sections stack into a song;
   the full band lands on the last chorus with the title.
2. Then the animatic, at draft quality (layout tier, both cards busy), cut to the soundtrack. A watchable
   first cut of the whole length by about 05:30 local time, then improve the weakest shots until 07:30.
   A human playing guitar in 3D must be in it (no face needed; hands must belong to a body).
3. Deliver into the repo: `docs/video/animatic.mp4` (H.264, with the soundtrack, under 60 MB), a few stills
   in `docs/video/stills/`, and `docs/video/README.md`: what is in the cut, what is rough, exactly how to
   re-render it at full quality (commands, which card, estimated hours), and what you would change with more
   time. Keep all project files on toaster.

## Working rules

- Look at your own frames (pull stills to the scratch area and view them) and be a harsh critic; iterate.
  If a shot looks like a tech demo, redo it. Compare against the "rejected" list above before you call it done.
- Do not ask the owner anything. Decide, and write the decision down in the README.
- Tell your parent at the halfway point and at the end:
  `~/.claude/skills/opencode-subagents/oc.sh --tell "..."` (short, facts only).
- You may start your own subagents inside opencode for separable shots.
- Do not edit anything in the repo outside `docs/video/`. Do not commit.
- Hard stop at 07:30 local time: whatever is best by then must be in `docs/video/` with the README current.
