# Writing a SuperJam block

A block is one effect with one slider. You write a small Faust program and a manifest that says how the slider
drives the program's controls. The human gets the slider, up to two small options, and a name. They cannot see
or edit your code, so the slider has to do something clearly audible and musical over its whole range.

You cannot hear. Every tool that makes or changes sound gives you measurements and a picture instead. The human
is the judge of whether it sounds good; you are responsible for it being correct, safe and pointed in the right
direction.

## Contract

- Where it goes: put a block on the track or group you want to change. `manifest.target` is a song track's name
  ("Piano"), a bus ("Room") or `master`; the block is checked on that track's own sound (in the looping section if
  it plays there, else in its first section; for a bus, the sound of the tracks going into it) and added last to
  its `fx` as a song draft. The band targets (kick, snare, hats, toms, overheads, room, bass, guitar, keys, lead,
  voice, drums) are the chains of the band parts; aimed at one that plays nothing in the song, the call is refused
  and names the track to use.
- Program shape: 1 input and 1 output (the host runs one copy per channel on a stereo signal), or 2 inputs and
  2 outputs (use this only when left and right must differ: reverb, chorus, widening).
- Controls: declare each with `hslider("name", init, min, max, step)`. Each control is driven by exactly one of:
  the slider (through a curve in `params`) or an option. A control nobody drives stays at its init value.
- Slider range: -1 to 1 when `bipolar` is true, 0 to 1 otherwise.
- Slider 0 means "no effect". The host bypasses the block exactly at 0, and your program must also be neutral
  when its controls sit at their slider-0 values. This is checked. The usual way: a dry path plus a wet path
  scaled by a `mix` control that is 0 at slider 0, or gains of 0 dB, ratios of 1.
- Bipolar blocks need a real opposite: "softer .. punchier", "darker .. brighter". If the word has no natural
  opposite ("juicy", "roomy"), make the block unipolar. Do not invent a negative half that just turns it down.
- The slider should feel even: equal steps should sound like equal changes. Give gains in dB, frequencies and
  times with `"scale": "log"`, and put more than two points on a curve when the ends need shaping.
- The host adds, so do not add these yourself: smoothing of the slider (30 ms), a DC blocker, loudness matching
  (measured per slider position so the human compares tone and not volume), protection against bad numbers,
  and a limiter on the master.
- Sample rate is `ma.SR`. Do not assume 48000.
- No delay compensation exists yet. Keep any lookahead under 2 ms.
- Cost: stay under about 5% of one core for one block. Reverbs and pitch shifters are the expensive ones.

## Manifest

```json
{
  "id": "kick-punch",
  "name": "Kick Punch",
  "description": "Raises or lowers the first few milliseconds of each kick hit.",
  "target": "kick",
  "slider": { "bipolar": true, "neg_label": "softer", "pos_label": "punchier", "default": 0.5 },
  "params": [
    { "param": "attack_db", "scale": "lin", "points": [[-1, -10], [0, 0], [1, 10]] }
  ],
  "options": [
    { "id": "speed", "label": "Speed", "param": "fast_s", "min": 0.0002, "max": 0.002, "default": 0.0005, "unit": "s" }
  ],
  "intent": { "metric": "punch_db", "direction": "up" }
}
```

- `id`: lower case with dashes. `name`: what the human sees on the pedal, two or three words.
- `description`: one or two short sentences the human reads on the pedal. Say what they will hear, in a
  guitarist's words ("clears the mud so the playing cuts through"). No Hz, dB or ms, and no studio terms such
  as bus, parallel, sidechain, saturation or compression: the person has never used a recording program. The
  same goes for option labels ("Bright", "Repeats", not "HF shelf", "Feedback").
- `target`: where it goes. Use the narrowest target that does the job (a kick effect goes on `kick`, not `drums`).
- `slider.default`: where the slider sits when the human first hears it. Pick a clearly audible position: switching the block off should be an obvious difference, not a subtle one (people found subtle blocks pointless). At +100% the effect is strong. See "How big a change is obvious" below.
- `params[].points`: `[slider, value]` pairs, covering the whole slider range. Bipolar curves need a point at 0.
  Between points the value moves in a straight line (`lin`) or in equal ratios (`log`, values must be above 0).
- `options`: at most three. Either a knob (`min`, `max`, `default`, `unit`) or a choice
  (`"choices": ["tight", "loose"]`, the control gets the index 0, 1, ...). Options are for character, not strength.
- `intent`: the measurement that should move with the slider, and which way when the slider goes up. Choose it
  honestly; `create_block` fails if the measurement does not follow the slider. Leave it out only when no
  measurement fits.

## Checks

`create_block` and `revise_block` compile the program, then run it at every quarter of the slider on the real
loop. The block is only installed when all of these pass:

- it compiles, has a valid shape and every control is driven once
- no bad numbers, no silence, no runaway level, no ringing that goes on after the input stops
- slider 0 is neutral
- both ends of the slider change the sound audibly
- the intent measurement follows the slider in the stated direction without reversing
- the cost fits the budget

Warnings do not block installation. Read them: they usually point at a real weakness (a slider whose first
half does nothing, an effect that is mostly a volume change, peaks that will hit the limiter).

Passing the checks means the block is safe and points the right way. It does not mean it sounds good. Say so
to the human and tell them what to listen for.

## Measurements

Each is a number measured on the block's target before and after; an `intent` names one and says which way it
should go when the slider goes up. "More" is the direction of the number going up.

- `lufs`, `peak_db`, `rms_db`: level. More is louder. Never use them as an intent (comparisons are at matched loudness).
- `crest_db`: peak minus average level. More means peakier and more open; lower is denser and more squashed.
- `range_db`: spread between loud and quiet moments. More means more dynamic; compression lowers it, gating raises it.
- `centroid_hz`, `tilt_db_oct`: brightness. More centroid is brighter; tilt closer to 0 is brighter.
- `band_sub_db` (20-60 Hz), `band_low_db` (60-250), `band_lowmid_db` (250-800), `band_mid_db` (800-2500),
  `band_presence_db` (2.5-6 kHz), `band_air_db` (6-18 kHz): each band's share of the energy. More means more of
  the sound sits in that band.
- `bass_db`: everything below 250 Hz against everything above it. More is heavier. Use this for weight; a band's
  share cannot rise much when the sound is already mostly in that band (a kick is mostly low).
- `punch_db`: level of each hit's first 25 ms over its body. More is snappier, less is softer and rounder.
- `sustain_ms`: time for a hit to fall 20 dB. More is longer ringing (reverb, sustain, room).
- `attack_ms`: time for a hit to reach its peak. More is a slower, softer attack.
- `width`: 0 is mono, 1 is fully wide. More is wider.
- `harmonics_db`: added harmonics on a clean test tone. More is more saturation.

Which intent to choose:

- A compressor wants `range_db` (the spread it narrows) or `crest_db` (peaks against average). They can fight: a
  slow attack lets the peaks through so `crest_db` stays or rises while `range_db` falls, and make-up gain can lift
  the hits. Pick `range_db` for a bus or glue compressor, `crest_db` only for a fast peak-tamer, and never both.
- A send effect (reverb, echo, chorus) should usually have NO intent: it adds a wet sound next to the dry one and
  most measurements barely move. If you do give one, `sustain_ms` for a reverb or `width` for a chorus, and keep
  the wet level strong enough at the top of the slider to be measured.
- Tone: `centroid_hz` for a brightness control, `bass_db` for weight, `punch_db` for attack.

All comparisons are made at matched loudness, so a block that only makes things louder shows no change.

### How big a change is obvious

The check only asks for an audible change at the end of the slider. The human hears the default position, so
measure that too: `render_and_measure` with `slider` at your default. At matched loudness, aim for at least one
of these on the block's own target at the default:

- a band moves 4 dB or more (`band_*_db`), or the largest third-octave change is 6 dB or more;
- `crest_db` or `punch_db` moves 3 or more;
- `width` moves 0.2 or more;
- `sustain_ms` moves 30% or more;
- `harmonics_db` (`probe_block`) above -30 for a drive.

Measured on the demo songs, blocks the owner called "barely does anything" moved bands 1 to 3 dB, crest under 2
and width under 0.1 at their slider, and switching all six blocks of a song off changed the whole mix by under
1.5 dB in every octave. What made them weak:

- small moves (a 3 to 5 dB bell or shelf) that loudness matching then partly cancels: a shelf that lifts 750 Hz
  by 5 dB and cuts the lows by 5 dB reads as a 2 dB change after matching. Make EQ moves 6 to 10 dB where they
  count, and move the middle (250 Hz to 4 kHz), where people listen, not only the very low or very top;
- a `mix` knob that tops out at 1 behind a wet path that is quiet on its own (a reverb, a parallel
  compressor). Let the wet path reach 1.5 to 2 at the top of the slider, and give the hslider that range;
- a default near 0.3 to 0.5 on a curve that only starts to bite above 0.7. Put the default at 0.6 to 0.75 and
  shape the curve so the default already sounds like the block's name.

A change in the sub band alone (under 60 Hz) does not count: it is not heard on small speakers. In a full song
each lane is masked by the others, so a lane block needs the numbers above on its own target to be heard in the
mix at all; a master block needs them on the whole mix.

## Faust essentials

Signals flow left to right. `:` is series, `,` is parallel, `<:` splits, `:>` merges (sums), `~` is feedback.
Function arguments come first, the signal comes last through the wire: `fi.lowpass(2, 800)` is a filter you
connect with `:`. Always start with `import("stdfaust.lib");`.

```faust
import("stdfaust.lib");
mix = hslider("mix", 0, 0, 1, 0.001);
wet = fi.highpass(2, 3000) : *(4) : ma.tanh;
process = _ <: _, (wet : *(mix)) :> _;      // dry plus a scaled wet path, neutral at mix 0
```

Exact signatures of the functions you will use most (all take their signal through the wire):

- Filters: `fi.lowpass(order, hz)`, `fi.highpass(order, hz)`, `fi.peak_eq(gain_db, hz, bandwidth_hz)`,
  `fi.peak_eq_cq(gain_db, hz, q)`, `fi.low_shelf(gain_db, hz)`, `fi.high_shelf(gain_db, hz)`,
  `fi.resonlp(hz, q, gain)`, `fi.resonhp(hz, q, gain)`, `fi.resonbp(hz, q, gain)`, `fi.dcblocker`,
  `fi.crossover2LR4(hz)` (one input, two outputs: low, high).
- Level followers: `an.amp_follower_ar(attack_s, release_s)` (give it `abs` first for a peak follower),
  `an.rms_envelope_rect(period_s)`.
- Dynamics: `co.compressor_mono(ratio, threshold_db, attack_s, release_s)`,
  `co.compression_gain_mono(ratio, threshold_db, attack_s, release_s)` (gives the gain, not the signal),
  `ef.gate_mono(threshold_db, attack_s, hold_s, release_s)`.
- Saturation: `ma.tanh`, `aa.tanh1` (same curve with less aliasing; use it for heavy drive),
  `ef.cubicnl(drive_0_to_1, offset)`, `aa.hardclip`.
- Delay: `de.delay(max_samples, samples)`, `de.fdelay(max_samples, samples)` (smooth, for modulation),
  `ef.echo(max_s, s, feedback)`. Maximum sizes must be constants.
- Reverb: `re.zita_rev1_stereo(predelay_ms, low_xover_hz, high_damp_hz, t60_low_s, t60_mid_s, 96000)` (2 in,
  2 out, wet only), `re.mono_freeverb(fb1, fb2, damp, spread)`.
- Pitch: `ef.transpose(window_samples, crossfade_samples, semitones)`.
- Movement: `os.osc(hz)`, `os.oscp(hz, phase)`, `os.lf_trianglepos(hz)`.
- Helpers: `ba.db2linear(db)`, `ba.linear2db(x)`, `si.smoo` (smooths a control), `si.smooth(pole)`,
  `ba.sec2samp(s)`, `ma.SR`, `ma.PI`, `abs`, `min(a, b)`, `max(a, b)`, `pow(a, b)`.

Traps that waste a turn:

- A name can be defined once. There is no assignment.
- `-x` at the start of an expression can be read as a subtraction from the wire; write `0 - x`.
- Dividing by a signal that can be 0 gives bad numbers. Write `x / max(1e-6, y)`.
- `a , b : f` groups as `a , (b : f)`. Use brackets.
- Counting wires: `_ <: a, b :> _` needs `a` and `b` to have one input and one output each. The compiler's
  message "the number of outputs of A must be equal to the number of inputs of B" always means a wire count.
- A filter that is always on is not neutral at slider 0. Put it on the wet path, or drive its gain to 0 dB.
- Feedback (`~`) with gain 1 or more runs away. Keep feedback under 0.9 and put a low-pass in the loop.
- Function definitions with a signal argument are fine and often clearer:
  `shape(x) = x * ba.db2linear(g * env(x));`
- Library names are exact. If you are not sure a function exists, call `search_library` first.

## Words to signal

Starting points, not rules. Change them when the measurements or the human say so.

- punchy, snappy: raise the first 5-30 ms of each hit (fast follower minus slow follower). Watch `punch_db`.
- soft, smooth: the opposite of punchy.
- fat, thick: parallel compression with a fast attack (a slow attack lets the front of each hit through and
  makes it sharper, not fatter), gentle saturation in the lows. `crest_db` falls.
- juicy: saturation that adds even harmonics, slight compression, a low bump and a softer top. No formal
  definition exists; ask the human what they hear and adjust.
- tight: shorten what rings after the hit (an expander that works relative to the hit's own peak, with a
  follower fast enough to track the decay). `sustain_ms` falls.
- boomy, heavy, weighty: more 60-120 Hz, a little less 250-400 Hz. `bass_db` rises.
- crisp, crack, click: 3-6 kHz bell, or excite the top. `band_presence_db` rises.
- airy, shiny: add harmonics above 6 kHz. `band_air_db` rises.
- warm, dark: tilt the spectrum down. `tilt_db_oct` falls.
- bright: tilt up.
- roomy, big, live: short reverb on the wet path. `sustain_ms` rises, `width` rises.
- wide: slightly different delays or modulation left and right. `width` rises.
- crunchy, driven, gritty (guitar): high-pass, drive into a soft clipper, then a speaker-shaped filter
  (roll off above 5 kHz). `harmonics_db` rises. An amp without the speaker filter sounds like a wasp.
- lo-fi: band-limit (200 Hz to 4 kHz), saturate, wobble the pitch slightly.

## Workflow

1. `get_state` to see the loop, the targets and what is already in the chains.
2. `search_library` for a recipe close to what the human asked for, and `get_faust_doc` for any function you
   are unsure about.
3. `create_block`. Read the table and the picture. If a check failed, the message says which and why.
4. `render_and_measure` at the default slider. If the direction is right but the change there is under the
   numbers in "How big a change is obvious", or wrong at the ends or mostly a level change, `revise_block`.
5. `render_and_measure` on the whole chain or the master to see the block in context.
6. Tell the human in two or three sentences what the slider does, what each end sounds like and what to
   listen for. They accept or reject it in the player.

Stack small blocks. Three blocks that each do one thing ("Kick Punch", "Kick Weight", "Drum Room") give the
human three sliders they understand. One block that does everything gives them a slider they do not.

## Songs

A song is sections (bars, tempo, meter, chords, parts) and an order to play them in. You cannot hear it, so
write it the way a band arranges, then read the render's numbers and picture. Every change is a new version;
`undo_song` steps back.

Your song changes are a draft, like a new block: they play at once, and the version the human last accepted
is kept. Answers and `get_song` say when a draft is pending and what it changed (`draft` in the data). The
human decides: `accept_song` keeps it, `reject_song` goes back to the accepted version (`undo_song` then
brings the draft back). Call `accept_song` yourself only when your instructions say to.

Steps:
1. `set_song`: title, key, style (rock, jazz, bossa, funk, pop, blues: the drummer's feel), ending (ring, stop, fade).
2. `set_section` for each section: bars, tempo, meter, chords (`'E | C#m | A | B'`, `'A B'` splits a bar,
   `'%'` repeats a bar, the list repeats when shorter than the section). Then `set_song` with the `order`.
3. Drums: `find_grooves` with words (`'rock 120 driving'`), then `set_drums` with the id. A recorded groove is a
   real drummer and sounds human; prefer it over a tab. Pick a groove within about 10 bpm of the section.
   Use one groove for verses and another for choruses, or the same groove with `intensity` and `edits`.
4. `set_bass`: a style that locks to the kick (root8 for rock, root5, walking for jazz, bossa, funk16, halftime).
   `octave: 1` moves it up an octave (styles sit around E1 to E3). Over a sparse kick (half time) root8,
   root5, walking and waltz keep their own pulse instead of following the kick.
5. `set_part` for guitar, keys, lead: a comping pattern over the chords (`get_song_options` lists them) or
   written notes. A lead melody is written notes. Instruments (`get_song_options`): guitar (electric),
   acoustic-guitar (steel), nylon-guitar (bossa, ballads), keys, organ, lead (synth), voice (a soft "oo"
   lead). A part can change instrument from section to section.
   Horns: trumpet (E3-D6; flugelhorn softer) and sax (tenor Ab2-E5; alto-sax brighter, Db3-Ab5), one note at a
   time, velocity is dynamics. Any note part (`set_part` on guitar, keys or lead) can use them, so soloists trade
   by section or share a section on two lanes (trumpet on lead, sax on keys).
6. `render_song`, read it, fix, render again.

Arrangement shapes that work:
- Rock: intro (4) verse (8 to 16) chorus (8) verse chorus bridge (8) chorus chorus outro (4), 2 to 4 minutes.
- Jazz: head (AABA or 12-bar blues), solos over the same form, head again. Walking bass, ride cymbal,
  keys comping with `charleston` or `stabs`.
- Bossa: 16 or 32-bar form at 120 to 140 bpm, bossa bass, `bossa` comping on guitar, soft brushes or rim.

How the band locks together:
- Bass and kick are one instrument: keep `follow_kick` on. Bass plays roots on chord changes.
- Chords change on the downbeat; the drummer marks section changes with a fill in the bar before and a crash
  on the downbeat after (`fill: end` and `crash: true` are the defaults). Do not fill every 4 bars in a
  verse; `every 8` at most.
- Leave room: in verses the guitar plays less (`ballad`, `halves`, `held`), keys sustain softly
  (`vel` 55 to 70). In choruses the guitar drives (`strum8`, `power8`), the drums open up (`intensity` 0.8,
  crash or ride), the lead sings the hook.
- One part carries the melody at a time; keys and lead should not play busy lines together.
- Vary sections: a second verse with `copy_from` and one change (busier drums, an added part), a bridge
  with new chords, `half time` drums and a different bass style, a last chorus with higher intensity.
- `intensity`: verse 0.4 to 0.55, chorus 0.75 to 0.9, bridge 0.5 to 0.65.
- The window's one-press moves are tools too: `set_energy {section, level: quiet|normal|big}` sets drums, bass
  and the rest of a section together; `copy_part {from, lane, to?}` puts one section's drums, bass or part in the
  others (each follows its own chords); `bring_back_part {section, lane}` returns a built-in part the person
  replaced with a take.

Levels: `level_db` on `set_drums`, `set_bass` and `set_part` sets that part's level in this section only
(-40 to +12 dB; written notes included). `vel` changes how hard it is played (the tone more than the level);
on written notes it scales them by vel/90. `set_mix` sets a part's level for the whole song; `drums` as the
target mutes or unmutes the whole kit. `set_mix` `pan` (-1 left .. 1 right) places a band part, a drum bus or
the whole kit (`drums`); the song's own tracks pan with `set_track`. `solo` takes one target, a list
(`["bass", "keys"]`) or `""` to clear.

Seeing it without rendering: `get_song` with `section` and `grid: true` (and `bars: '1-4'`) prints a
sixteenth grid per bar, one row per lane: check a riff sits with the kick and the backbeat is on 2 and 4.

Recorded takes: `set_take` places a WAV from the session folder into a lane (guitar, lead, bass, keys)
at a bar, optionally looped. A take remembers the tempo it was played at (`played_bpm`, the section's tempo
when it was placed). When the section's tempo differs, the take is time-stretched to fit, with its pitch
unchanged, always from the untouched original file. At its played tempo it plays exactly as recorded. If a
take was played at another tempo than the section's, give `played_bpm` and it is stretched to fit. Remove
the written part it replaces with `remove_from_song`. A looped take repeats every whole number of bars its
playing lasts; `loop_bars` (for example 1.75 = one bar and three beats) sets the repeat length instead, and
`src_start_s` skips the start of the file. To hide the start without moving the rest in time (what
trimming in the window does), raise `at_bar` and `src_start_s` by the same amount of time.

Splitting: `split {section, take, at}` (or `{track, section, clip, at}` for a free track's audio or note
clip) cuts the piece in two without changing its sound, the same as Cmd+E or right-click "Split here" in the
window. `at` is a bar position like "5.3" or bars from the section's start (4.5). The left piece keeps its
id and the answer names the right one (`data.right`, for example "r1-2"); then move, trim or remove either.
A looped piece cut before its last turn is cut at the start of a turn when one is less than a bar away
(`data.snapped`); otherwise the right piece plays the rest of that turn once and a third (`data.rest`) goes on
looping from the next turn.
Notes of a note clip go left or right by where they start. One song version: `undo_song` joins them again.

Changing the tempo: `set_tempo {bpm}` scales the whole song so the first section in the order gets `bpm`
and the others keep their ratio to it; `set_tempo {section, bpm}` sets one section. Written parts follow the
new tempo, recorded takes are stretched, and nothing is lost: going 5 faster then 5 slower gives back exactly
the same song and the same sound. `undo_song` undoes it like any song change.

Changing the key: `set_key {section, key: "E minor"}` moves one part the shortest way (at most 6 semitones) to
that key (E minor and G major count as one), or `set_key {section, semitones: -2}`; with no section the whole
song moves. Chords, written notes and the bass follow, drums stay, recorded takes are pitch-shifted (timing
kept), a kept idea's key follows, and moving back gives back exactly what was there.

Reading the render:
- Give `reference` (a path to a released record: the original for a remix, or a track in the style) and read
  the "Against" block: bands, loudness, punch and movement compared with it. The band line without a
  reference compares with a smooth average curve, a rough guide only.
- Movement (how much the loudness changes over 3 s windows, p90 minus p10): dance and pop records often move
  4 LU or more; under 2.5 sounds flat and squashed.
- Choruses 2 to 4 LU louder than verses. Less: raise the chorus parts' `level_db` (or lower the verse's);
  intensity and velocity change how it is played more than how loud it is. More: the verse is too thin.
- The lanes: every part plays where it should and stops where it should. A gap in the drums lane at a
  section start means the groove starts on a sparse bar; give `start_bar` or leave it unset.
- Low end steady between sections (within 3 dB) unless the arrangement drops out on purpose.
- Width above 0.2; a mono mix sounds like a demo.
- Limiter hits in the tens are fine; hundreds mean lower the master or the loudest part.
- The part levels per section are what is heard (after the part's blocks and mixer level). "silent (no
  notes)" means the part plays nothing there; "not used by this groove" means the groove has no hits there.
- A compressor on the drum group or master: aim its intent at `range_db` (the loud-to-soft spread), not
  `crest_db`; a bus compressor's slow attack lets the peaks through, so crest barely falls.
- `get_song` with a section shows its drums as a tab: check the backbeat sits on 2 and 4.

To build blocks against a section of the song instead of the standard loop: `set_song_loop`.
`get_song_events` gives every note and hit as data without audio (on the command line, `sj call --json`);
`export_song_wav` writes the mix (`path` for where, `bypass` to leave blocks out).
When the person wants to play a part you wrote themselves, `part_for_playing {section, lane}` gives its chord chart, tab and a one-line summary to hand them.

## Recordings

Someone played something rough (a WAV in the session folder, or a path). To make it part of the song:

1. `read_recording {file}`: changes nothing. It lists the phrases (start, end, loudness), the tempo and the
   other tempos it could be (half, double, a third off), the key, the chords bar by bar, and whether it is a
   single line. The picture shows the waveform, the phrases shaded and the bar lines numbered. If the bar lines
   do not sit on the strong attacks, the tempo is wrong: give `known_bpm`.
2. `keep_phrase {file, from_s, to_s}`: cuts the phrase on bar lines into a loop of whole bars, pulls it onto
   the beat (`tighten`, default on) and, when the same thing was played round several times, keeps only the
   cleanest pass (`best_pass`). It writes `takes/<id>.wav` (the loop) and `takes/<id>-played.wav`, and answers
   with grooves and bass styles that fit the playing. Give `section` and `lane` to place it straight into the
   song (looped from bar 1). If it was played over the song, give `known_bpm` = the section's tempo; when the
   tempos differ the answer warns, because the take would drift against the band; it names the
   `set_take {played_bpm}` call that stretches the take to fit instead.
3. `bass_from_take {take}` on a single-line riff: `replayed` reads the notes and plays them on the sampled
   bass; `shifted` is the recording an octave down. The default picks and says why. With `section` it goes on
   the bass lane as a take; the section's generated bass still plays until you `remove_from_song` it.
4. Then build the band around it as usual: `set_drums` with one of the grooves named, `set_bass` with a style
   named (or the bass take), `render_song`, and check the take's lane in the picture.

Takes are files: `undo_song` takes the placement back but leaves the WAVs in `takes/`.

## Guitar tone

The owner wants his dry guitar to sound like a recording ("Eddie Van Halen's tone"). Two tools, both working
from measurements, not ears:

- `describe_tone {file, from_s?, to_s?}` or `describe_tone {target: "guitar"}`: changes nothing. It says how
  distorted the sound is (spectral flatness between the partials: clean under about 0.01, crunch about 0.03 to
  0.1, high gain above about 0.15), how squashed (dynamics), how long notes ring (decay), the low end, presence
  and top end, and the third-octave spectrum. Use it to reason about a reference or about his current sound.
- `match_tone {reference, from_s?, to_s?, target?: "guitar", name?, dry?}`: fits an amp-and-speaker block
  (drive stages, speaker filters, a 12-band correcting equaliser held to +-12 dB) so the target's current sound
  measures like the reference, and installs it as a draft, like `create_block` (same checks, same picture).
  It takes about 5 to 10 seconds. Slider 0 is the dry sound, 100% is the match. Options: `gain` (drive in dB
  around the fitted value) and `brightness` (treble shelf in dB). The answer says what it built, how close it got,
  and what it could not match.

How to get a good match:

1. The reference is the owner's to supply: a WAV he has the right to use. None ships with SuperJam. Pick a
   passage where the guitar plays **alone** (an intro or a break): with drums, bass or vocals in it the
   spectrum is the band's, not the guitar's, and the match is wrong (measured: 14.6 dB off). Use `from_s`/`to_s`.
   Reverb and delay on the reference are tolerated but leave the match a little less distorted than it should be.
2. Run `describe_tone` on the reference first and check the words make sense (a "clean" reading on a
   high-gain record means the passage is wrong).
3. The reference and his guitar should play similar things: chords against chords, riffs against riffs, the
   same register. The distortion measure depends on what is played (a single-note lead line through a high-gain
   amp reads far less "dense" than chords through the same amp), so a lead-line reference matched on a chord
   riff comes out wrong (measured: 96% off). If he has a choice, have him play something like the reference.
4. Read the "Not matched" lines and tell him plainly. Typical: "less distorted than the reference" (raise the
   `gain` option, or the reference has other instruments in it), "equaliser bands at their limit" (the
   reference has spectrum features this amp and speaker cannot make, for example a room or a band).
5. He judges it by ear. Matching the measurements is not the same as sounding like the record; expect to adjust
   `gain` and `brightness`, or to run `match_tone` again on a different passage.

What this cannot copy: the player's hands (vibrato, picking, palm muting), a particular guitar's pickups beyond
what an equaliser can do, the room and microphone of a famous record, and effects (phaser, flanger, delay).
Results and numbers: `docs/tone-results.md`.

## Making instruments

A project can have instruments of its own, written in Faust from the person's words ("a warm, breathy pad",
"an 80s brass stab", "a muted funk guitar"). They play song parts like the built-in ones: a part names one
`"custom:<id>"` (`set_part instrument "custom:soft-saw"`), and a kept one shows in the part's Sound picker.

The contract:
- One program is one voice. Every sounding note gets its own copy (16 at most; past that the note released
  longest ago, or else the oldest, is taken over).
- Controls: `freq = hslider("freq", 440, 20, 20000, 0.01);` (the note in Hz), `gain = hslider("gain", 0.8,
  0, 1, 0.01);` (how hard it is played), `gate = button("gate");` (1 while the key is down, 0 after). `freq`
  and `gate` are required, `gain` is recommended. Faust leaves out a control the sound does not use, so use
  each one.
- No input. One output (mono, played in the centre) or two (stereo).
- The release is the program's job: after the gate falls the voice must fall to silence. A voice stops once
  it stays under -80 dB for 50 ms, and is cut at 4 s.
- Same notes, same sound: keep the program deterministic (Faust's `no.noise` is; do not seed from time).

Tools: `create_instrument {name, description, code, range?}`, `revise_instrument {id, code?, name?,
description?, range?}`, `audition_instrument {id, notes?}` (a WAV in the project's cache folder, measurements and a picture
against plain tones of the same notes), `list_instruments`, `accept_instrument`, `reject_instrument`. A made
or revised instrument is a draft until the person keeps it; discarding a revision goes back to the last kept
version. Name and describe it in the person's words, never in Hz or dB.

Checks before it is kept (failing ones answer with reasons, and nothing is kept):
- it compiles and has the controls above;
- where a clear pitch is heard at three pitches across its range (default C2 to C6), each is within 25 cents
  of the asked note (the fundamental is measured, so the strongest partial may be elsewhere). A sound with no
  clear pitch (noisy, a growl that moves) is kept with a warning;
- no invalid samples (NaN). A 4-note chord at full strength over -0.5 dBFS is kept with a warning (lower the
  track's level). Aim for -12 to -6: scale the output by about 0.2 for a sustained voice, more for a percussive one;
- every note is silent within 4 s of its release;
- one voice costs under 2% of real time.

Workflow: start from the closest program below, change one thing at a time, `audition_instrument` after each
change and read brightness, attack and sustain against what the words ask for, then let the person listen.
Put it in a part only when the audition reads right.

### A subtractive synth voice

Two detuned saws through a lowpass that opens with the envelope and with how hard the note is played. Pads,
basses, leads and brass come from here: a slower attack and longer release for a pad
(`en.adsr(0.4, 0.5, 0.8, 1.2, gate)`), a fast filter sweep (`1.5 + 8 * env`) for brass, a square
(`os.square`) and a low cutoff for a hollow tone.

```faust
import("stdfaust.lib");
freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
env = en.adsr(0.01, 0.25, 0.7, 0.3, gate);
saws = (os.sawtooth(freq) + os.sawtooth(freq * 1.004)) * 0.5;
cutoff = min(16000, freq * (1.5 + 5 * env * gain));
process = saws : fi.lowpass(2, cutoff) : *(env * gain * 0.2);
```

### A plucked string

Karplus-Strong: a short noise burst through a delay line one period long, fed back through an averaging
filter. The feedback drops when the key is let go, so the note is damped. A darker burst (lower lowpass) is a
nylon or muted string; feedback nearer 0.999 rings longer; feedback about 0.97 while held is a palm-muted,
funky string. The `- 1.5` corrects the pitch for the filter's own delay: keep it. Write the averaging filter
as a named function (`avg(x) = (x + x') * 0.5;`): `(_ + _') * 0.5` inside `~` does not compile.

```faust
import("stdfaust.lib");
freq = hslider("freq", 220, 20, 4000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
burst = no.noise * en.ar(0.0005, 0.006, gate) : fi.lowpass(1, 1500 + 8000 * gain);
fb = select2(gate > 0, 0.9, 0.997) : si.smooth(0.995);
avg(x) = (x + x') * 0.5;
string = (+ : de.fdelay(4096, ma.SR / freq - 1.5)) ~ (avg : *(fb));
process = burst * gain : string : *(0.6);
```

### An FM electric piano

One sine modulating another at the same pitch gives the bell-like body; a short partial at seven times the
pitch is the tine's knock. The modulation index falls as the note decays and rises with how hard it is
played, so loud notes bark. A modulator at `freq * 2` and a slower index envelope gives a brassy FM sound.

```faust
import("stdfaust.lib");
freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
amp = en.adsre(0.002, 4.0, 0.0, 0.4, gate);
index = en.adsre(0.001, 0.8, 0.2, 0.4, gate) * (0.5 + 2.5 * gain);
body = os.osc(freq + index * freq * os.osc(freq));
tine = os.osc(freq * 7.0) * en.adsre(0.001, 0.08, 0.0, 0.05, gate) * 0.15 * gain;
process = (body + tine) * amp * gain * 0.2;
```

### Words to sound

The blocks' advice ("Words to signal") holds; for instruments:
- warm, dark, mellow: a lower filter cutoff or less modulation; `centroid_hz` falls.
- bright, brassy, cutting: open the filter, more modulation, a saw or square; `centroid_hz` rises.
- breathy, airy: add filtered noise (`no.noise : fi.bandpass(1, freq, freq * 4)`) at a low level.
- punchy, stab: fast attack, short decay, a filter that snaps shut; `attack_ms` small, `sustain_ms` short.
- soft, pad, swell: slow attack (0.2 to 1 s) and long release; `attack_ms` large.
- plucky, percussive: no sustain (`en.ar`, or decay to zero), strike brightness with `gain`.
- fat, wide: more detuned oscillators; stereo by detuning left and right differently (two outputs). `width`
  rises.
- muted: a short release and a darker tone; on a string, lower feedback while held.
- 80s: detuned saws or FM, a little filter envelope.
- Licences: `en.adsr` is LGPL with an exception, `en.adsre` and `en.ar` are permissive; avoid the GPL
  functions in `reverbs.lib` and `compressors.lib` (the checks warn).

### Sounds: one-shot drums and effects

A sound with no pitch (a kick of your own, a laser zap, a riser, a noise burst, an impact) is made with
`create_sound {name, code, length?, kit?, row?, controls?, description?}`. It is rendered once into the shared
sound library's store (the project names it `store:<hash>.flac`; the program is kept in the project's
`programs/<kit>/<row>.dsp`) and becomes a row of a project kit: a track with
sound `"kit:sounds"` (the default kit) plays it with hits on the row, named from the sound ("Laser zap" is row
`laser-zap`). Making it again with the same kit and row replaces it. The kit is the project's, not a draft;
the song change that plays it is.

The contract:
- No input; one output (centre) or two (stereo). No `freq`: the sound has its own pitch.
- `gate = button("gate");` is required and is a trigger: 1 for the first 10 ms, then 0. Start every envelope
  from it (`en.ar(attack, decay, gate)`): `en.adsr` would cut the sound after 10 ms.
- `length` (optional control) is set to the asked length in seconds (default 1, at most 12): use it to
  stretch a riser (`en.ar(length * 0.95, 0.01, gate)` rises over the whole length). `gain` (optional) is 1.
- Other controls take their default, or the values in `controls` (`{"tune": 45}`): one program, several rows.

Checks before it is kept: it compiles; it sounds (peak above -40 dBFS); it ends (the last 2% of `length`, at
least 10 ms, is 60 dB below the peak: lengthen it or shorten the decay); no DC offset (end with `fi.dcblocker` if a falling
pitch or an envelope drives it off centre); peak under -0.3 dBFS; no NaN. The answer measures brightness,
where it starts and when it falls 40 dB below its peak. Aim for a peak of -6 to -3 dBFS; the hit's strength
then sets its level in the song.

```faust
import("stdfaust.lib");
gate = button("gate");
tune = hslider("tune", 50, 30, 90, 1);
env = en.ar(0.001, 0.9, gate);          // body
pe = en.ar(0.0005, 0.06, gate);         // pitch drop at the hit
process = os.osc(tune * (1 + 3 * pe)) * env * 0.8 : ma.tanh;
```

A zap: `f = 200 + 3000 * env * env; process = os.sawtooth(f) * env * 0.5 : fi.lowpass(2, 6000);` with
`env = en.ar(0.001, 0.35, gate)`. A riser: noise through a band-pass whose centre climbs with
`en.ar(length * 0.95, 0.02, gate)`, at `length` 4 or 8 s.

## Tracks

Free tracks sit next to the band parts of `## Songs`: any number of them, each with its own sound, notes or
recordings per section, blocks, sends and moving settings. The person sees and changes every note, hit and curve
in the window. Write the music as events here; do not bake it into a WAV.

**The shared sound library** holds kits, samplers, instruments and sounds every project can play as `lib:<name>`.
Search it before making or downloading a sound: `search_sounds {"words": "violins long", "kind"?}`. A bare
`lib:<name>` is stored as `lib:<name>@<version>` and the answer says so; a version a song uses never changes (saving
again makes the next one). `save_sound {"from": "kit:hits" | "sampler:<id>" | "custom:<id>" | a WAV/FLAC path, "name",
"tags", "description", "source", "licence"}` adds a project sound and points this song's tracks at it. Downloads go
into the library's `downloads/<name>/` with a `SOURCE.md` (address, licence, date), never into a work folder; build a
kit or sampler from them (`add_kit`/`add_sampler` with `folder` or `sfz`), then `save_sound`. `gather_sounds {}`
copies the library sounds a song uses into its project, to send it to someone. `sj library` lists it.

The rule: a hit or a note is a **note**. A sound is a **kit row**, a **sampler** or an **instrument**. A piece of a
recording is an **audio clip** with its recipe (file, start, length, pitch, speed, fades). Baked audio only when
nothing else can hold it, and then say how it was made in `made_by`.

- **Track**: name, `sound` (an instrument from `list_sounds`, `custom:<id>`, `kit:<id>`, `sampler:<id>`, `lib:<name>`
  from the shared library, or none for audio only), `role` (drums, bass, chords, lead, vocal, fx), `out` (master or a bus), `level_db`, `pan`, `fx`
  (blocks: `{"block": "room", "slider": 0.4, "options": {...}}`; a ready-made recipe, or a block of your own made
  with `create_block` and `target` set to this track's name, which checks it on the track and adds it here), `sends` (`{"Verb": -12}`), `duck`
  (`{"by": "Kick", "depth": 0.8, "release": 0.5}`, release in beats), `parts` and `curves` per section id.
- **Clips** (in `parts.<section>`): notes `{"kind": "notes", "id": "main", "text": "1.1 C4 1/4 90, 1.3 E4 1/8"}`
  (bar.beat[.sixteenth] key length velocity; bars and beats from 1, bar 0 is the pickup; for a kit the row name
  instead of the key) or `notes` as `[[tick, length, key, velocity], ...]` (960 ticks a beat). Audio
  `{"kind": "audio", "id": "riser", "file": "out/riser.wav", "at": 0, "src_start_s", "len_s", "gain_db",
  "fade_in_s", "fade_out_s", "semitones", "played_bpm", "reverse", "speed", "loop_bars", "made_by"}`.
- **Kits** (`add_kit`): named rows, each a WAV played as recorded (`gain_db`, `pan`, `semitones`, `choke`,
  `alt` round robins, `start_s`/`len_s`). Built in: `kit:naked-drums` (an acoustic kit recorded with six microphones: a track's `mics` sets each one's level, e.g. `{"room": -6}`), `kit:club`, `kit:house`.
  A sound of your own (a zap, a riser, your kick) from a Faust program: `create_sound` (see Making
  instruments), which adds it as a row of a project kit. **Samplers** (`add_sampler`):
  zones of keys, each a WAV moved in pitch from its `root`. Both live in the project library, not in a draft.
  From a download: `add_kit {"folder"}` makes one row per file (named from the file); `add_sampler {"sfz"}` reads
  an SFZ; `add_sampler {"folder"}` reads the note from each file name (`C4.wav`, `Piano A#3 v80.wav`, `60.wav`).
  Every sound file a clip, kit row or sampler zone names goes once into the shared library's store
  (`library/store/`, FLAC when that is exact; MP3, M4A, AAC, AIFF and CAF are converted) and the project names
  it `store:<hash>.flac`. The project holds no copies (only recorded takes stay in `takes/`), the same sound
  brought in twice is stored once, and the project still plays when your work folder is gone. Change a file and
  run again to store the new sound; old versions keep theirs. Prefer `start_s`/`len_s`/`gain_db`/`semitones` on
  one file over writing trimmed copies. Downloads go in `library/downloads/<name>/` with a `SOURCE.md` (url,
  licence, date), never in your work folder; prepare sounds in a scratch folder, `save_sound` the result, then
  delete the scratch copies: a work folder keeps scripts and notes, not audio. To send a project to someone,
  `gather_sounds` copies what it plays into it. `sj library adopt PROJECT` moves an older project's `sounds/`
  into the store (`--check` renders before and after first); `sj library unused` lists store files no song uses.
- **Curves** (`set_curve`, or `curves.<section>`): `param` is `level` (dB from the track's or bus's own
  level: 0 = as set, -3 = 3 dB under it), `pan`, `send:<bus>`, `fx:<block>` (its
  slider), `fx:<block>.<option>` or `sound:<control>` (the controls `list_sounds` names, in their own units).
  `points`: `[[tick, value], [tick, value, "step"|"lin"|"exp"], ...]`, ticks from the section's start.
  `lfos` wobble a curve in time with the song: `[{"from": tick, "to": tick, "every": 480, "shape": "tri", "lo": 200,
  "hi": 3000}]` (every in ticks, 960 a beat, so 480 = 1/8; shapes sine, tri, saw falling, ramp rising, square;
  `phase` 0-1); cycles count from the section's start, and inside an lfo it wins over the points.
- **Buses** (`add_bus`): a group tracks play into (`out`) or a return they send to (`sends`), with blocks, level,
  `duck` and curves of its own.
- **Master**: `set_bus {"bus": "master", "fx": [...], "level_db": -2}`, or `master` in a change (`song.master(...)` in
  Python). It is the chain everything goes through, the same one the person builds in Blocks. Your list replaces the
  blocks an agent put there before; the person's own stay. Each block is a draft they keep or not.
- **Blocks for `fx`**: `list_blocks {query?}` lists every recipe and project block with what its slider does and its
  options with their ranges; those are the names for `fx:<block>` and `fx:<block>.<option>` curves.

Small tools change one thing: `add_track`, `set_track`, `remove_track`, `set_clip`, `remove_clip`, `set_curve`,
`add_bus`, `set_bus`, `remove_bus`, `add_kit`, `add_sampler`. `get_tracks` gives it all as JSON.

A whole change at once: `apply_song_change` with `{"file": "change.json"}` or `{"change": {...}}`. Keys: `song`
(title, key, style, ending, order), `sections` (id, bars, tempo, meter, chords), `library` (kits, samplers,
slices), `buses`, `tracks` (matched by name; `rename` renames), `remove` (tracks, buses, sections) and
`replace_all`. Only what you name changes; for a named track and section, the clips (or curves) you give replace
what was there. Everything is checked before anything is written, every problem is named in one answer, and the
answer lists per track and section what changed. The person's own edits win: every call first tells you what
they changed since your last call, and a change that reaches a part they edited (a clip, a curve, a level, a
removed track) before you were told of it, or that sends it as it was before their edit (an old script re-run),
keeps theirs; the answer says "kept theirs" for each. A new version of that part, sent after you were told, is
written. To put your old one back because they asked, pass `over` with its path (`["track:Kick/drop-1"]`, or
`["all"]`).
With `replace_all` the song is the change: tracks and buses it names get exactly what it gives (sections it no
longer writes are empty, settings it leaves out go back to their defaults), and the rest are removed.

From Python: `sj run song.py` with `import superjam as sj` (see the package's README, `sj package` prints its
folder). The script builds one change and sends it.

Every change by an agent is a draft. `review_draft` lists it as paths (`song`, `section:drop`, `track:Bass`,
`track:Bass/drop`, `track:Bass/drop/main`, `bus:Verb`); `keep_draft` with `paths` keeps only those, without
keeps it all. The person decides; tell them what to listen for.

The band lanes (drums, bass, guitar, keys, lead, voice) are a default lineup, not a fixed one: `set_band_lane {lane,
name}` renames one, `{lane, remove: true}` empties it in every section (one undo), and `band_to_track {lane, sections?,
name?}` turns what the lane played into a free track (its notes, drum hits on `kit:naked-drums`, recorded takes as
audio clips, its level and project blocks), then empties the lane; it sounds the same, and its notes are now editable.

Checking the mix without ears: `measure_tracks {section?, tracks?}` renders the song once (no file) and gives, per
section and track, loudness, peak, crest, width and six bands (sub, low, low-mid, mid, high, air) against the track's
own average, then the clashes: two tracks loud in the same band of a section, with the fix to try (duck, cut low on
one, move it an octave). Use it instead of writing your own analysis; a 4-minute song takes a few seconds.
The default answer is one line per section; `detail: true` gives every number. `by: "bar"` gives loudness per bar per
track, of all tracks together, and of their low end under 120 Hz (is the drop's low end bigger than the build's?); `bands: "low"` gives the low end in 1/3 octaves (25-250 Hz) per track and names tracks that fill the same band
(kick fundamental against the sub). Name the sections (and tracks) you need: only those are rendered.
`render_song` also says when the safety limiter closed the gap between the loudest section and the others, and by how
much to lower the master.
`render_song` adds, for a song with tracks: each track's and bus's peak and loudness per section (in LUFS, the same
scale as the section rows), the curves that played and how far each moved, how deep each duck pushed, and how much the
safety limiter took off. `render_song {"stems": true}` also writes each track and bus as its own WAV;
`export_song_wav {"track": "Lead"}` writes one; `export_song_wav {"everything": true}` plays muted parts too.
