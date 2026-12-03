# UI fixes: the note editor ("sequencer") and drums (worker "seq")

Read `docs/briefs/ui-fixes-common.md` first. You own `app/src/ui/editor.rs`, `app/src/ui/roll.rs`,
`app/src/ui/drums.rs` and `app/src/engine.rs`, plus two small changes in `app/src/ui.rs` (the shell worker owns it):
adding an Editor dock tab and removing the Drums tab. Your project copy: `target/tmp/ui/seq/projects/`.

1. The editor is a popup (`egui::Window` in editor.rs). Make it a dock panel ("Editor") that a double-click on a track
   cell opens and focuses, showing which track and section it edits, and that stays put while the person plays.
2. "when in sequencer and play space it should play the sequence not the full song": with the editor focused (or the
   pointer over it), Space plays that clip's section on loop. Decide whether alone or with the band and say why; the
   playhead in the editor moves with it.
3. "when i place down a note or edit a note or click on a key on the left it should play the note": audition every
   placed/moved/lengthened note, and a click on a piano key or a kit row name plays it, through the track's own sound
   (kit row sample, sampler zone, built-in synth, custom Faust instrument) with its level. Fast: the person should hear
   it within about 30 ms of the click. Find what the engine already has for previews (app/src/engine.rs) and reuse it.
4. Drums: "drums panel doesn't show any drums, probably because those were done as regular tracks not as drum tracks.
   if we need to discontinue the drum panel then we can do that, don't want to bloat with extra panels though." Remove
   the Drums tab. Drum tracks are edited in the editor (kit rows). The band's own drum lane (the jam's groove) must
   still be editable: open it in the same editor (its kit rows) by double-clicking it, reusing what drums.rs does
   (grooves, edits) inside the editor rather than as its own tab.
5. Starting from nothing: the person "created a new instrument under the keys category" and did not understand "how
   to open the sequencer/create chunk". Reproduce it (the "+ Track" sound picker, or a band part's sound menu in a
   section) and make the first note one obvious step away; the song worker owns the track rows, you own the editor
   and the band part rows in roll.rs.
6. Anything in your files that a natural key (Delete, arrows, Cmd+C/V, Cmd+D), a drag or a better place already
   covers: remove it.
