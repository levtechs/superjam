# Worker: the window (tracks you can see, add, edit and mix)

Read `makeover-common.md` first.

You own: new `app/src/ui/tracks.rs`, new `app/src/ui/editor.rs`, new `app/src/ui/review.rs` (more new files under
`app/src/ui/` are fine), and small edits in `app/src/ui.rs`, `app/src/ui/song.rs` and `app/src/builder.rs` to hook
them in (the renderer worker also edits builder.rs around its stems code at ~line 1762: stay away from that spot).

The rule: every change the person makes goes through the same tool an agent would call (the window already does this
through builder.rs and the `sj` tools), using the tool contract in `docs/song-v2.md` section 5. The tools worker is
writing those tools now; build against the contract and test once they land (`grep -n '"add_track"' crates/sj/src`).

Build, in this order:
1. **Song tab rows for free tracks**, under the band lanes: one row per track (name, colour, mute, solo, level), one
   cell per section in song order showing a miniature of its clips (note ticks, audio blocks, a line for each curve).
   "+ Track" with a name field and a sound picker (from `list_sounds`), rename, remove, reorder, change sound.
   Must stay smooth with 30 tracks x 20 sections.
2. **The editor**, opened by double-clicking a cell (or expanding a track): a grid for one track in one section.
   Rows are the kit's rows (named) for `kit:` sounds, piano keys for pitched ones. Click to add a note, drag to move or
   change length, right-click or delete key to remove, velocity by vertical drag on a velocity strip. Snap to 1/16
   with a snap menu. Saves through `set_clip` (one version per finished gesture, not per mouse move). Audio clips show
   as blocks with a strip for their recipe fields (gain, fades, semitones, reverse, speed). Curves: a lane under the
   grid per curve, points draggable, saved through `set_curve`.
3. **Mixer strips** for free tracks and buses (level, pan, mute, solo, sends, duck key), through `set_track`/`set_bus`.
4. **Review panel** for agent drafts: the `review_draft` tree with tick boxes and "Keep these" (`keep_draft paths`).
   Put it where the current song-draft bar is; keep the existing Keep/Reject behaviour working.

Look at `app/src/ui/roll.rs` and `app/src/ui/drums.rs` for how grids are drawn now, and `app/src/ui/song.rs` for the
Song tab. Test with the drive runner (`app/examples/drive.rs`, see how `docs/briefs/new-user-*.md` use it) on a scratch
project: add a track, add notes in the editor, check `song.json` has them; take screenshots and look at them.
