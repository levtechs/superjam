# SuperJam launch video: treatment

## The goal (one sentence)

Make you *see* a song being born: one orange thread of light pulled out of a guitar string in a dark room,
which every new layer of the band, and every sentence typed to the agent, weaves thicker and brighter,
until it is a burning structure around the player on the last chorus.

## The look: "The Thread"

- **One idea, carried through every shot.** Sound is a filament of SuperJam orange (rgb 255,122,47) light.
  The riff draws it in the air as it is played (pitch is height, time is distance). Everything that joins the
  song is a new kind of light on the same thread: the drummer is white-hot pulses that run along it on the
  kicks and snares; the bass is a heavy deep-amber cable that swells under it; the agent's pedal is the
  thread pulled through a hologram with one slider; sections are lengths of the braid that stack into a
  spiral above the player. Nothing else glows.
- **The room.** Pitch black, one warm practice lamp, one cool rim light. A real (not mannequin) man on a
  stool with a dark electric guitar. Face never shown: framed below the eyes, from behind, or in silhouette.
  Both hands always belong to the body (left on the neck, right picking over the pickups).
- **The UI is part of the same world.** The real SuperJam window (dark theme, orange waveform tape, block cards
  with one slider, DRAFT / Keep) and the real opencode window, rebuilt in Remotion from the real look and the
  real song data. The thread leaves the 3D room and becomes the orange waveform in the app's tape; the
  pedal's code in opencode lifts off the screen as light. No gradient callouts, no fake branding.
- **Cutting.** Every cut is on a bar line of the song (120 bpm, a bar is 2 s = 48 frames). Every new layer of
  the music arrives on a cut, and the picture shows what arrived.

## The soundtrack

The song is "Rise" (E minor, 120 bpm), made overnight by an agent through SuperJam's own tools
(`songs/rise`). Its sections already grow layer by layer: intro (riff alone), drumsin, bassin, band (keys,
lead), chorus, bridge, finale, outro. The video hears one continuous performance: four-bar pieces from the
stage files, cut on bar lines with short equal-power cross-fades, so the riff never restarts and the band
keeps gaining layers.

| Video | Source | What is heard |
|---|---|---|
| 0:00 to 0:08 | stage1-riff, song 0:00 to 0:08 | the bare riff, dry |
| 0:08 to 0:16 | stage2-drums, song 0:16 to 0:24 | the drummer falls in |
| 0:16 to 0:24 | stage3-bass, song 0:32 to 0:40 | the bass falls in |
| 0:24 to 0:32 | stage4-band, song 0:48 to 0:56 | keys and lead, every block off |
| 0:32 to 0:40 | stage5-final, song 0:56 to 1:04 | the same bars with the agent's blocks on |
| 0:40 to 0:48 | stage5-final, song 1:04 to 1:12 | first chorus |
| 0:48 to 0:56 | stage5-final, song 1:36 to 1:44 | the finale (last chorus, everything) |
| 0:56 to 1:04 | stage5-final, song 1:52 to 2:00+ | outro, the last chord rings out |

## Shot list (1920x1080, 24 fps, about 64 s)

| # | Time | 3D / UI | What is seen | Heard |
|---|---|---|---|---|
| 1 | 0:00 to 0:02 | 3D | HOOK. Macro in the dark: the pick hits the low E string on frame 1, the string flares and an orange filament whips off it and past the lens. | riff, first note on frame 1 |
| 2 | 0:02 to 0:06 | 3D | Wide: the player on a stool in a pool of warm light, playing; the filament pours out of the guitar and draws the riff through the dark room in a long arc that fades behind it. Slow push in. | riff |
| 3 | 0:06 to 0:08 | 3D | Caught out of the air: the filament freezes; its last four bars snap into a glowing loop that hangs over the guitar. | riff |
| 4 | 0:08 to 0:11 | UI | The SuperJam window: the kept phrase lands as the orange waveform on the tape; tempo, key and chords light up on the beats (120 bpm, E minor, Em Em C D); the drum lane fills with a recorded groove. | drums fall in on the cut |
| 5 | 0:11 to 0:16 | 3D | The loop circles the player; white-hot pulses run along it on every kick and snare (from the song's real drum events). Camera orbits low. | riff + drums |
| 6 | 0:16 to 0:20 | 3D | Low angle: a heavy deep-amber cable rises out of the floor and swells on every bass note under the thread. | bass falls in |
| 7 | 0:20 to 0:24 | UI | opencode, SuperJam plugin: the player's sentence is typed into the prompt: "make the riff heavier and build this into a song". | riff, drums, bass |
| 8 | 0:24 to 0:28 | UI | The agent works: real tool calls (create_block, set_slider) and the real Faust code of "Riff Amp" stream in. | band, blocks off |
| 9 | 0:28 to 0:32 | 3D | The code lifts off as light and folds into a hologram pedal with one slider, the thread passing through it. | band, blocks off |
| 10 | 0:32 to 0:36 | UI | The block card in SuperJam: DRAFT, by agent; the slider slides up; Keep. On the bar line the blocks switch on. | the finished mix arrives |
| 11 | 0:36 to 0:40 | 3D | The thread, now thick and braided, swings around the player; the lamp swells. | finished mix |
| 12 | 0:40 to 0:45 | UI | The song timeline: intro, drumsin, bassin, band, chorus, bridge, finale, outro stack in as the agent arranges the sections. | chorus |
| 13 | 0:45 to 0:48 | 3D | The sections as lengths of braid stack into a spiral above the player. | chorus |
| 14 | 0:48 to 1:01 | 3D | The last chorus: every strand ignites at once; the camera cranes up from the player's hands through the spiral. | finale, full band |
| 15 | 1:01 to 1:06 | UI | Title: SuperJam wordmark, "a jam-first studio your agent can drive", "plugin for opencode". The last chord rings out. | outro |

3D: shots 1, 2, 3, 5, 6, 9, 11, 13, 14 (about 37 s). UI: shots 4, 7, 8, 10, 12, 15 (about 27 s).
All 3D shots are cameras on one shared scene with one timeline driven by the song's real note and drum
events, so the thread, the hands and the music agree everywhere and nothing goes backwards between cuts.

## Revision (05:30)

After review the end card was cut from about 10 s to 5 s. The time went to the Song timeline (one
extra second) and to the finale crane, which now runs on through the outro to 1:01. The music edit
is unchanged, so every 3D shot stays on its beat.
