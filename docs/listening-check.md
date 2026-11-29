# Listening check: a machine's first listen to the overnight audio

Run 2026-11-29, 02:53 to 03:15, nobody listening. Everything here is either **measured** (numbers computed from
the audio), **model said** (Gemini 3.8 flash with audio input, the same call as `tools/exp/blind.py`), or
**conclusion** (my reading of both). Script: `tools/exp/listen.py` (`prep`, `measure`, `ask`, `report`). Raw data:
`~/Library/Application Support/superjam/listen/check/` (`measure.json`, `results.json`, `*.jsonl`, clips, controls).

## Five lines for the morning

1. **Play funk ("Dorian Sauce") first.** It has no measured gross fault and the model liked it most (4.9/5 for "band
   playing together", 4.1 "finished"). It is quiet, though (−20 LUFS against rise's −16.8): turn it up.
2. **Expect a thin bottom in all three songs.** The bass has almost no deep fundamental (most of its energy sits at
   150–300 Hz and 650–1300 Hz) and the mixes are boxy (250–500 Hz too strong) and dull (8 kHz far too weak).
3. **Fault 1, all songs, from the bass entry (rise 0:32, funk 0:00, bossa 0:00):** the bass is a midrange bass. In rise
   it sits 7–13 dB under the kick below 120 Hz. Check it first in rise's chorus at 1:04.
4. **Fault 2, rise from 0:28 on:** the delivered `rise/out/song.wav` is not what its session renders now. The two files
   are identical up to about 0:24 and then differ by about as much as the whole bass part (−25 dBFS). funk and bossa
   differ too, by less (−26 to −35 dBFS). Listen knowing that the file may come from an older engine build.
5. **Fault 3, rise 1:20, 1:36 and 1:52:** level jumps of −4.8, +4.5 and −5.0 LU at section joins (bridge, finale and
   outro). They are probably deliberate, but they are steep. One model warning to ignore: it says the pitched parts
   vanish in bossa at 1:20 and 1:34. They don't; measurement shows them at an even level.

## How far the stand-in ear can be trusted (controls)

The test excerpts were rise's chorus and bossa's chorus, 24–30 s each. The planted faults were: the bass a semitone
sharp, the drums 120 ms late, hard clipping (pushed 12 dB into a clip, then loudness-matched), and the right channel
silent. Each fault changes the signal by −3 to −11 dB relative to the clean clip, so none of them is subtle.

**Single clip, "is anything wrong?" (the same question used on the songs), 4 repeats × 2 songs:**

| clip | n | right fault named | any fault named |
|---|---|---|---|
| clean | 8 | — | 0 |
| bass semitone up | 8 | 0 | 0 |
| drums 120 ms late | 8 | 0 | 0 |
| hard clipping | 8 | 0 | 0 |
| right channel missing | 8 | 0 | 2 ("missing part", not "stereo") |

It noticed **0 of 32** real faults, and it gave the broken clips the same marks as the clean ones (band 4.2–4.6 against
4.5, finished 3.4–3.9 against 3.75).

**Forced choice, clean against faulted (A/B, both orders, 2 repeats per order, the question naming the fault or not):**

| fault | told what to look for | asked generally |
|---|---|---|
| bass semitone up | 4/8 right | 2/8 right, 6 "same" |
| drums late | 3/8 | 1/8, 6 "same" |
| hard clipping | 4/8 | 3/8 |
| channel missing | 3/8 | 2/8 |
| identical clips | 0/4 said "same" | 0/4 said "same" |

When told what to look for it was right **14/32 (44%)**, which is chance (p = 0.6). It picked clip B 41 times out of 72.
It never once called two identical clips the same.

**Conclusion:** on mixed music the model cannot hear wrong notes, late drums, clipping or a dead channel. Both its
"nothing wrong" and its "something wrong" mean little. Where it can help is in describing arrangement (what plays when,
style, energy), and even there it invents instruments: it named a bass in rise's 0:16–0:32 section 3 times out of 3,
and no bass plays there (measured: the bass stem is silent until 0:28). Treat everything under "model said" below as a
loose impression. Only the measurements are evidence.

## Songs

Section times are where each section starts in the song. Model marks are the mean of 3 listens to a clip that starts
2 s before the section (at most 30 s long). "Band" means "sounds like a band playing together" and "fin" means "sounds
finished", both 1–5.

### Measured, whole songs

| song | LUFS | peak | samples ≥ −0.1 dBFS | gaps < −50 dBFS | width | L/R balance |
|---|---|---|---|---|---|---|
| rise | −16.8 | −0.9 | 0 | none | 0.39 | 0.0 dB |
| funk | −20.1 | −2.0 | 0 | none | 0.56 | −0.15 dB |
| bossa | −19.5 | −0.5 | 0 | none | 0.39 | −0.1 dB |

- No clipping, no dropouts, no lopsided stereo.
- **Tone against a pink-noise slope** (octave bands, dB above or below the line): every section of every song is
  under the line at 63 Hz (rise −1 to −7, funk −3 to −6, bossa −5 to −11). Every section is over it at 250–500 Hz
  (bossa +5 to +8, funk 500 Hz–1 kHz up to +7.5 in the bridge, rise's bridge and outro +5 at 250 Hz). Every section
  is well under at 8 kHz (−9 to −26). That reads as boxy, short of deep bass and short of air.
- **Bass part** (the full mix minus a render with the bass muted, which is exact because renders repeat to −220 dB):
  the strongest frequency is 146 Hz in rise, 220 Hz in funk and 331 Hz in bossa. The 40–80 Hz octave is 14–18 dB below
  the bass part's strongest octave. Below 120 Hz the bass sits 7–13 dB under the drums in rise and about level with
  them in funk and bossa.
- **The delivered song.wav files are not a fresh render of their sessions.** Loudness matches (within 0.2 LU), but the
  difference signal is −25 dBFS in rise (from 0:28, which is the bass entry), −26 to −31 in funk and −26 to −35 in
  bossa. Every review number above was taken from fresh renders of copies of the sessions; the model clips came from
  the delivered files.

### rise (E minor rock, 120 bpm, 2:06)

| section | start | LUFS | join | model: band / fin / energy | model said | measured |
|---|---|---|---|---|---|---|
| intro | 0:00 | −19.6 | — | 3.3 / 2.7 / 2 | "solo clean guitar riff" (correct) | guitar only |
| drumsin | 0:16 | −18.8 | −0.6 | 4.0 / 3.7 / 3 | "drums stiff, programmed"; hears a bass that isn't there | drums −24 dBFS |
| bassin | 0:32 | −17.6 | −0.3 | 4.3 / 4.0 / 3 | "dry", "drums rigid next to the bass" | bass enters at −23 |
| band | 0:48 | −16.7 | −0.5 | 4.7 / 3.7 / 3.7 | "slightly bright and crowded upper mids" | |
| chorus | 1:04 | −14.7 | +1.7 | 4.7 / 4.0 / 4 | "needs more low-end weight", "no vocal" | bass 7–13 dB under the kick in the lows |
| bridge | 1:20 | −18.7 | **−4.8** | 4.3 / 3.7 / 3 | "sparse, demo-like" | +5.8 at 250 Hz |
| finale | 1:36 | −13.9 | **+4.5** | ~4.3 / ~3.7 | "rigid synth lead" | loudest section |
| outro | 1:52 | −18.2 | **−5.0** | ~4.3 / ~3.7 | "sparse after the transition" | |

**Conclusion:** the build-up is clear and works as written. Low end and the steep joins at 1:20, 1:36 and 1:52 are what
to listen for. The model never complained of anything gross.

### funk "Dorian Sauce" (D minor, 104 bpm, 2:35)

| section | start | LUFS | join | model: band / fin / energy | model said |
|---|---|---|---|---|---|
| intro | 0:00 | −21.6 | — | 5.0 / 4.7 / 4 | "tight, well produced" |
| verse | 0:09 | −22.5 | −4.2 | 5.0 / 4.0 / 3 | "backing groove, needs a lead" |
| chorus | 0:28 | −18.9 | −0.7 | 5.0 / 4.0 / 4 | "no lead vocal" |
| verse2 | 0:46 | −22.5 | −5.4 | 5.0 / 4.0 / 3 | "clean, a bit sparse" |
| chorus2 | 1:05 | −18.9 | −1.5 | 5.0 / 4.0 / 4 | "no lead melody" |
| bridge | 1:23 | −23.6 | −3.6 | 4.7 / 4.3 / 3.3 | "a bit dry and sequenced" |
| chorus3 | 1:42 | −18.9 | +0.9 | 5.0 / 4.0 / 4 | "entrance could be punchier" |
| chorus4 | 2:00 | −18.1 | −3.1 | 5.0 / 4.3 / 4 | "horns slightly dry and forward" |
| outro | 2:19 | −19.6 | −4.0 | 4.7 / 4.0 / 3.3 | "long decay after the last hit" |

Measured: the bridge drops bass and drums by about 9 dB (to −39/−40 dBFS) while the other parts stay at −27. That is a
real valley, as written. Its 500 Hz–1 kHz band is +4 to +7.5 over pink, the most nasal spot in the song. The
whole song is about 3 LU quieter than rise.

### bossa "Last Tram to Lapa" (A minor, 132 bpm, 2:24)

| section | start | LUFS | join | model: band / fin / energy | model said |
|---|---|---|---|---|---|
| intro | 0:00 | −21.5 | — | 4.7 / 4.7 / 2 | "clean, well balanced" |
| verse | 0:07 | −20.3 | −0.1 | 4.7 / 4.3 / 2 | "synth flute lead sounds synthetic" |
| chorus | 0:36 | −18.3 | +1.4 | 4.3 / 4.0 / 2.3 | "sterile, MIDI-programmed" |
| verse2 | 0:51 | −19.8 | −1.9 | 5.0 / 3.7 / 2.3 | (hears vocals that don't exist) |
| chorus2 | 1:20 | −18.2 | −1.6 | **3.3 / 2.0** | 2 of 3 listens: "all pitched instruments missing" |
| bridge | 1:34 | −21.0 | −4.0 | **1.7 / 1.3** | 3 of 3: "bass and harmony drop out, only percussion"; 2 of 3: "abrupt cut" |
| chorus3 | 1:49 | −17.9 | +2.5 | 5.0 / 4.3 / 3 | "flute could use more depth" |
| outro | 2:04 | −20.1 | −2.5 | 4.3 / 4.0 / 2 | "sparse, then silence after the last chord" |

Measured: the pitched parts (the mix minus bass and drums) hold at −22 to −25 dBFS from 1:16 to 1:48, the same as the
rest of the song, and the bass holds at −28 to −31. **Nothing drops out.** What does change in the bridge, by design
(`notes.md`): the drums go half-time, the guitar plays half notes, the lead stops and the electric piano carries the
melody. Bossa is the most boxy and dull of the three: +5 to +8 dB at 250 Hz and −13 to −27 at 8 kHz.

**Conclusion:** the model's strongest complaint of the night is wrong as a fact. It may still be a sign that the bossa
bridge sounds thin or static to a casual ear, and that is worth an owner's listen at 1:34. The model was confident here
and wrong, which is the clearest example of why its "faults" can't be trusted.

## Human-feel drums (8 trios × all 6 orders = 48 trials)

Each trial played three clips (the real take, flat, and humanized by code) and asked which one was the real drummer
and which was the flat one, plus a 1–10 "human" score for each clip.

| | result | chance | p |
|---|---|---|---|
| real take picked as real | 11/48 (23%) | 33% | 0.17 |
| humanized take picked as real | **23/48 (48%)** | 33% | 0.045 |
| flat take picked as flat | 15/48 (31%) | 33% | 0.88 |
| humanized scored above flat | 28/48 | 50% | 0.31 |
| humanized score nearer the real one than flat's is | 19/48 | 50% | 0.19 |
| mean "human" score | real 4.0, humanized 6.5, flat 5.0 | | |

It also leaned toward the last clip: it picked position 3 as real 21 times, position 2 17 times and position 1 10 times.
No trio was told apart reliably; the best was 3 of 6.

**Conclusion:** the model can't find the real drummer (it does worse than chance) and can't find the flat take. It does
prefer the humanized version to the real one (p ≈ 0.05), but since it can't recognise the real one, that is not
evidence that the humanizer sounds human. It only says the humanizer sounds "human" to this model. This needs a person.

## Bass from guitar (8 sets, 3 listens each, 141 trials)

| way | n | called "real electric bass" | mean real-bass score (1–5) | faults named most |
|---|---|---|---|---|
| 1 dry guitar | 24 | 7 | 2.2 | too thin 10 |
| 2 bass-octave block (live) | 24 | 12 | 3.1 | warble 4, noise 4, soft starts 4, thin 4 |
| 2b old recipe | 21 | 7 (10 "synth bass") | 2.5 | robotic timing 7 |
| 3 PSOLA shift | 24 | 9 (10 "pitched-down guitar") | 2.8 | **noise/artefacts 13, warble 11**, thin 8 |
| 4 replayed on Growlybass | 24 | **16** | **3.7** | robotic timing 5 |
| 5 sampled-bass reference | 24 | 15 | 3.6 | spread thinly |

For the three owner sets, way 5 is the same file as way 4, so those listens are repeats. Scores for a single set swing
a lot. For example, owner-jam4-line gave way 3 a 4.7 and way 4 a 2.3, while owner-bassa gave way 4 a 3.7 and way 3 a 1.0.

**Conclusion:** the model separates the dry guitar from the rest and puts way 4 level with the real sampled bass.
Way 4 against way 2: 16/24 against 12/24, which is not significant (p ≈ 0.15 for 16/24 against a coin). The one
consistent fault report is warble and artefacts on way 3, the PSOLA shift. That fits what the method is known to do,
so it is worth checking by ear.

## Fixes worth making, most valuable first

1. **Give the bass a real bottom** (bass block or `set_bass` tone): more fundamental at 40–100 Hz, less of the
   650–1300 Hz band. This is measured in all three songs and is the biggest audible improvement on offer.
2. **Find out which render the owner should hear.** `out/song.wav` differs from a fresh render in all three songs (rise
   most, from the bass entry). Either re-export with the current build, or record the engine version and git hash in
   `notes.md` and in the WAV, so the difference can be explained.
3. **Tilt the mix:** cut about 3–5 dB around 250–500 Hz and lift above 4 kHz (bossa most, then funk's bridge, then
   rise's bridge and outro). A master EQ, or a per-part EQ on guitar and keys.
4. **Make part velocity change part level** (reported in `funk/notes.md` and `bossa/notes.md`: `vel` changes moved
   parts by 0–2 dB). Without that, agents can't balance a mix from numbers.
5. **Normalise exports** to one loudness target (funk is 3 LU under rise), or report the difference with the export.
6. **Smooth rise's joins** at 1:20, 1:36 and 1:52 (±5 LU), for example with a one-bar fill or crescendo, if they turn
   out not to be wanted.
7. **Bass from guitar:** go on with way 4 (replay the notes), and look at way 3's warble before any further work on it.
8. **Tools:** a quick check for "bass under the kick" and for octave balance against pink in `render_song` output
   would have caught faults 1 and 3 without anyone listening. `export_song_wav` should be able to write to a given path.

## What the machine could not judge

- Wrong or clashing notes, timing errors and clipping inside a mix: the model failed every planted fault, and I didn't
  check notes against chords by measurement.
- Whether the songs are any good: melody, the chord voicing in context, whether the bossa really swings, whether the
  bridges are a good idea.
- Groove feel: whether the humanized drums sound human. The model failed the real-drummer test.
- Stereo image: the model hears mono, so the width numbers above are measurement only.
- Which of the two renders (delivered against current) sounds right.
- Whether the bass tone is "wrong" or just a style choice. The measurement says thin, but not whether that bothers a
  listener on laptop speakers.
