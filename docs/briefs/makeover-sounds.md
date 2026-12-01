# Worker: sounds (a club kit, synths for club music, and blocks that sweep)

Read `makeover-common.md` first.

You own: new `assets/kits/club/` (WAVs + `kit.json` in the `tracks::KitDef` shape), new block recipes in
`crates/sj/recipes/` (`.dsp` + `.json`, like `slap-echo`), new built-in Faust instruments (find how `create_instrument`
/ `crates/inst/src/faust.rs` load custom instruments and add built-in ones the same way, shipped with the app), a
generator script `tools/make_club_kit.py` if you synthesize the WAVs with numpy, and `tools/install.py` only to copy
`assets/kits/` into the bundle's Resources (tell the parent; the parent also edits install.py to ship `python/`).

Why: the remix agent made all of these itself in numpy (see `/Users/lev/projects/happy!/work/scripts/instruments.py`
and `dsp.py`: read them, they are the bar to meet or beat) because SuperJam had one acoustic kit and only pitched
instruments.

Build, in this order:
1. **`kit:club`**: 24-bit 48 kHz one-shots, mono or stereo, peak about -1 dBFS, rows: `kick`, `kick-hard`, `kick-sub`
   (long 808-style), `clap`, `snare`, `snare-tight`, `rim`, `hat`, `open-hat` (choke "hat" with `hat`), `ride`,
   `crash`, `impact`, risers of fixed length `riser-2s`, `riser-4s`, `riser-8s`,
   `downlifter`, `noise-sweep`, `siren`, `air-horn`, `reverse-cymbal`, `snap`, `shaker`, `tom-lo`, `tom-hi`. Make them
   sound like modern club/EDM production, not toys: listen with your measurements (spectrum, envelope), compare to
   the agent's.
2. **Pitched synths** as built-in instruments: `supersaw`, `reese`, `wobble` (an LFO on a filter, with a `rate` control in Hz and a `cutoff` control so curves can move them), `sub`,
   `pluck`, `pad`, `brass-stab`, `fm-piano`, `growl`. Each with named controls curves can move (`sound:<control>`):
   at least `cutoff`, and `rate` where it makes sense. Mono with glide where it's a bass/lead.
3. **Blocks for movement**, each with options curves can move: `filter` (options `cutoff` Hz 20-20000, `resonance`,
   `mode` lp/hp/bp as 0/1/2), `delay` (time in ms, feedback, mix),
   `reverb` (size, decay, mix; a big plate/hall), `drive` (soft clip / saturation), `width` (stereo width),
   `limit` (a clean lookahead limiter for buses and master), `bitcrush`, `gate` (a trance gate in ms). Check each
   passes the block checks the way recipes do (look at how recipes are tested/installed and how `create_block` checks
   audibility); a gentle bus/master block failed the audibility check in the remix session: add what the guide calls
   an intent for "subtle" if needed, or make the check accept small but measurable changes on master/bus targets.

Tell the parent the exact sound names, rows, controls and options when each part lands; the package docs list them.
