# Dogfood: one club track written with the `superjam` package

The night of 30 November 2026, by the sounds worker. I wrote one script the way a remixing agent would, using only
`python/superjam/README.md` and `skills/superjam-foundations/SKILL.md`. It is 40 bars at 128 bpm in F minor:
intro 8, build 8, drop 16, break 8. It ran with `target/debug/sj run club.py` in a scratch project (`SJ_SESSION`
and `SJ_PROJECTS` pointed at the scratchpad, never at the person's projects). The script is in the appendix.

What the script uses:
- **Drums:** `kit:club` drums written with `pattern()`, and a snare roll that goes from quarters to eighths to
  sixteenths to thirty-seconds, with a `level` curve on it.
- **Bass:** a reese bass with a high-pass `filter`, a `sub` under it, and a `wobble` whose `sound:rate` moves from
  2 to 4 to 8. All three are ducked by the kick.
- **Lead:** supersaw chords through a `filter`. Its `fx:filter.cutoff` curve opens from 300 to 16000 Hz over the
  8-bar build, and a `level` curve holds the build back.
- **Hits:** `riser-8s` placed so it ends on the drop, then `impact` and `crash` on the downbeat, a `downlifter`
  into the break and a `reverse-cymbal`.
- **Reverb:** a return bus `Verb` with `reverb` at slider 1, fed by sends.
- **Limiter:** `limit` on a group bus `Mix` that everything goes through. There is no master chain (see 1 below).

## Results (version 3)

| | intro | build | drop | break | whole |
|---|---|---|---|---|---|
| Loudness (LUFS) | -10.9 | -9.5 | -8.4 | -13.5 | -9.8 |

- Peak -0.5 dBFS, crest 10.8 dB. It renders 1:21 in about 5 to 8 s.
- **Filter sweep:** measured from the WAV, per bar of the build, as 1.5 to 5 kHz energy against 60 to 250 Hz. It
  goes -27, -30, -25, -13, -10, -11, -5, -3 dB, so the filter opens.
- **`sound:rate`:** a wobble alone, with rate set to 1 then 6, measures a modulation of exactly 1.0 Hz and then
  6.0 Hz.
- **Ducking:** a sub ducked by a kick (kick fader at -30) dips about 9 dB on every beat and recovers within an
  eighth note.
- **Errors for wrong names are very good.** Each says what exists and what is close:
  - wrong kit row: `the kit has no row 'kik'. Rows: ...`
  - wrong sound: `no sound 'supersaww'. Close: supersaw.`
  - wrong control: `supersaw has no control 'cutof'. Controls: cutoff, detune, resonance`
  - wrong block option: `block filter has no option 'cutof'. Options: cutoff, resonance, mode`
  - wrong block: `no block 'reverbb'. Close: reverb, room.`
  - wrong block in a curve: `curve fx:filtr.cutoff names block 'filtr', which is not on it. Blocks: filter`
- `list_sounds` lists every synth with its controls, ranges and starting values, and both kits with their rows.
  That is enough to write the curves without guessing.

How the mix changed between renders:
- **Version 1:** the build (-6.8) was louder than the drop (-8.1), the lead was buried (-27 LUFS), and the low end
  sat at +13 dB against pink.
- **Fixes:** I pulled the roll down, brought the lead up, put a high-pass on the reese, and held the build back
  with level curves on the lead and the bass.

## Frictions, most important first

### Others must fix (render, tools, window)

1. **There is no master chain.** The README and the skill say "effects on the master" for club loudness, but
   nothing writes them. `song.bus("master", fx=[...])` fails with
   `apply_song_change: a bus needs a name other than master`.
   - Workaround (now in the README): a group bus `Mix` carrying `limit`, with `out="Mix"` on every track and
     return.
   - Even then, `render_song` says `the master limiter caught 1116 peaks`. SuperJam's own safety limiter works
     after my limiter and cannot be switched off or told what it should do.
   - Wanted: `song.master(fx=[...])` (a `master` entry in the change format, or `set_bus` allowed on `master`),
     and a render report that says how much the safety limiter took off, in dB, not a count of peaks.
2. **`render_song` does not list buses.** The `Verb` return and the `Mix` group are invisible, so I could not read
   the reverb's level or what my limiter did. Buses should get a line each, like tracks.
3. **`render_song` cannot confirm movement.** To know that the filter sweep opened, the wobble's rate moved and the
   duck dipped, I had to load the WAV in numpy myself. Wanted, per track, either:
   - the curves that played and the range each moved over ("Lead: fx:filter.cutoff 300 to 16000 in build"), plus
     how deep the duck went, or
   - a stems option, so one track can be measured alone.
4. **The answer reads as written for the old song model.**
   - `Next: fix what the numbers show with set_drums / set_bass / set_part / set_section` is wrong for free tracks.
     It should point at changing the script, or at `set_track` / `set_clip` / `set_curve`.
   - `Check: choruses louder than verses (2 to 4 LU)` does not fit an intro, build, drop and break. It should talk
     about the sections the song actually has, or the role of the loudest one.
   - The "Song draft pending ..." paragraph appeared twice in one `render_song` answer.
5. **The checks don't know the style.**
   - `'intro' has no bass` and `'break' has no bass` fire on a club intro and break, where that is intended.
   - `The mix is heavy in deep bass (the 32 band is +10 dB against pink)` uses a reference that suits a band.
     Club music sits several dB higher there. With `style="club"` set, the bands should be judged against a club
     reference, or the answer should say what range is normal for the style.
6. **Two different numbers for one part.** The section lines give "each part's level in dB RMS" (Lead -21) and the
   track lines give LUFS (Lead -18.4). An agent can't tell which to steer by. One scale would do.
7. **A track's peak is measured before the buses, but nothing says so.** It can be above 0 (Kick 0.5, Clap 1.8)
   while the master is fine. Say "before the buses", or report it as headroom.
8. **`search_library` does not show a recipe's options or their ranges.** There is no tool that lists blocks with
   their options. To write `fx:filter.cutoff` I had to read the recipe JSON. The README now has a table, but the
   tool should say it too, since the names are the curve parameters.
9. Small: `sj.open()` with no title renders as `'Untitled'`. That is fine, but the scratch projects for single
   checks pile up as "Untitled" in the projects list if `SJ_PROJECTS` isn't set.

### Fixed tonight (in my files, plus one line in someone else's)

- **`python/superjam/__init__.py`:**
  - `submit()`, `render()` and `export()` printed their answer and also returned it, so the README's own
    `print(song.submit())` printed everything twice. They now only return it.
  - `t.set(fx=[...])` was refused: `track 'T': no setting 'fx' (sound, role, ...)`, although
    `song.track(..., fx=[...])` takes it. `set()` on tracks and buses now takes `fx=` (replaces the chain) and
    `sends={bus: db}`.
- **`python/superjam/README.md`:**
  - The `level` curve is the fader in dB and takes the place of `level_db`, it is not an offset. I ramped
    `-14 to 0` thinking it was an offset, and the roll came out at -6.9 LUFS, louder than the whole drop.
  - Buses: how to make a return and a group, and the master workaround.
  - A table of the eight movement blocks with their slider meaning and every option id and range.
  - `t.set(...)` added to the table.
- **`crates/inst/synths/pad.dsp`** (rebuilt `.wasm`/`.json`): the pad's left and right were independent (side/mid
  1.04, correlation -0.04), so it was hollow in mono and made the break read width 1.02. It now has a shared centre
  voice and narrowed sides: side/mid 0.59, correlation 0.48. The supersaw measured fine (0.37 / 0.75).
- **`crates/sj/src/track_tools.rs`** (not my file, one line in `num()`): `list_sounds` printed the pad's attack
  range as `0.-4`. It now trims the trailing dot.

## Appendix: club.py

```python
"""Club test: 40 bars at 128 bpm in F minor. intro 8, build 8, drop 16, break 8."""
import superjam as sj

song = sj.open(whole_song=True, as_="club")
song.set(title="Club Test", key="F minor", style="club")
CH = "Fm | Db | Ab | Eb"
song.section("intro", bars=8, tempo=128, chords=CH)
song.section("build", bars=8, tempo=128, chords=CH)
song.section("drop", bars=16, tempo=128, chords=CH)
song.section("break", bars=8, tempo=128, chords=CH)
song.order = ["intro", "build", "drop", "break"]

verb = song.bus("Verb", fx=[sj.fx("reverb", 1.0, size=3, decay=4)], level_db=-4)

# ---- drums
kick = song.track("Kick", sound="kit:club", role="drums", level_db=-2)
kick.pattern("intro", "x... x... x... x...", "kick", vel=100, bars=[5, 6, 7, 8])
kick.pattern("build", "x... x... x... x...", "kick", vel=105, bars=[1, 2, 3, 4, 5, 6])
kick.pattern("drop", "x... x... x... x...", "kick", vel=118)
kick.hit(sj.at("drop", 1), "kick-sub", vel=90)

clap = song.track("Clap", sound="kit:club", role="drums", level_db=4).send("Verb", -10)
clap.pattern("drop", ".... x... .... x...", "clap", vel=110)

hats = song.track("Hats", sound="kit:club", role="drums", level_db=4, pan=0.15)
hats.pattern("intro", "..x. ..x. ..x. ..x.", "hat", vel=80)
hats.pattern("drop", "..x. ..x. ..x. ..x.", "open-hat", vel=90)
hats.pattern("drop", "x.x. x.x. x.x. x.x.", "hat", vel=60, accent=80, clip="closed")
hats.pattern("break", "..x. ..x. ..x. ..x.", "hat", vel=60)

# A snare roll in the build that speeds up: quarters, eighths, sixteenths, then thirty-seconds.
roll = song.track("Roll", sound="kit:club", role="drums", level_db=-8).send("Verb", -8)
for b in song.bars("build"):
    step = "1/4" if b <= 4 else "1/8" if b <= 6 else "1/16" if b == 7 else "1/32"
    for pos in song.grid("build", step, bars=[b]):
        roll.hit(pos, "snare-tight", vel=50 + 9 * b)
roll.curve("level").ramp(sj.at("build", 1), sj.at("build", 8, 4.99), -30, -16)  # the fader in dB

# ---- risers and hits
fxt = song.track("FX", sound="kit:club", role="fx", level_db=-6).send("Verb", -6)
fxt.hit(sj.at("build", 4, 3), "riser-8s", vel=110)           # 8 s ~ 4.27 bars at 128: ends on the drop
fxt.hit(sj.at("drop", 1), "impact", vel=120)
fxt.hit(sj.at("drop", 1), "crash", vel=110)
fxt.hit(sj.at("break", 1), "downlifter", vel=100)
fxt.hit(sj.at("drop", 16, 3), "reverse-cymbal", vel=90)

# ---- bass: reese roots on the off-beat eighths, ducked by the kick
bass = song.track("Bass", sound="reese", role="bass", level_db=-8, fx=[sj.fx("filter", 1.0, cutoff=120, mode=1)]).duck(by="Kick", depth=0.8, release="1/8")
for sec in ("build", "drop"):
    for pos, name in song.chords_of(sec):
        root = sj.chord(name, octave=1)[0]
        for k in range(4):
            bass.note(pos + sj.beats(k) + "1/8", root, len="1/8", vel=100)

sub = song.track("Sub", sound="sub", role="bass", level_db=-15).duck(by="Kick", depth=0.9, release="1/8")
for pos, name in song.chords_of("drop"):
    sub.note(pos, sj.chord(name, octave=1)[0], len="1 bars", vel=100)

# ---- lead: supersaw chords, a filter that opens over the build
lead = song.track("Lead", sound="supersaw", role="lead", level_db=0, fx=[sj.fx("filter", 1.0, cutoff=300, mode=0)])
lead.send("Verb", -9)
for sec in ("build", "drop"):
    for pos, name in song.chords_of(sec):
        for k, ln in ((0, "1/4"), (1.5, "1/8"), (2.5, "1/4"), (3.5, "1/8")):
            lead.chord(pos + sj.beats(k), name, len=ln, vel=95, octave=4)
lead.curve("fx:filter.cutoff").ramp(sj.at("build", 1), sj.at("build", 8, 4.99), 300, 16000, "exp")
lead.curve("fx:filter.cutoff").set(sj.at("drop", 1), 20000)
# hold the build back so the drop lands: the lead and bass come up to their full level on the downbeat
lead.curve("level").ramp(sj.at("build", 1), sj.at("build", 8, 4.99), -10, -4).set(sj.at("drop", 1), 0)
bass.curve("level").set(sj.at("build", 1), -16).set(sj.at("drop", 1), -8)

# ---- wobble in the second half of the drop, its rate speeding up
wob = song.track("Wobble", sound="wobble", role="bass", level_db=-4).duck(by="Kick", depth=0.6, release="1/8")
for pos, name in song.chords_of("drop"):
    if pos.bar >= 9:
        wob.note(pos, sj.chord(name, octave=2)[0], len="1 bars", vel=100)
wob.curve("sound:rate").set(sj.at("drop", 9), 2).set(sj.at("drop", 13), 4).set(sj.at("drop", 15), 8)

# ---- break: pad chords
pad = song.track("Pad", sound="pad", role="keys", level_db=-2).send("Verb", -6)
for sec in ("intro", "break"):
    for pos, name in song.chords_of(sec):
        pad.chord(pos, name, len="1 bars", vel=80, octave=3)

# ---- master
# No master chain in the change format: a group bus that everything goes through instead.
song.bus("Mix", fx=[sj.fx("limit", 0.4)])
for t in ("Kick", "Clap", "Hats", "Roll", "FX", "Bass", "Sub", "Lead", "Wobble", "Pad"):
    song.track(t, out="Mix")
verb.set(out="Mix")

print(song.submit(note="club test"))
print(song.render())
```
