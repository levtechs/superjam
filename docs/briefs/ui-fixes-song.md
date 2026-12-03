# UI fixes: the Song panel (worker "song")

Read `docs/briefs/ui-fixes-common.md` first. You own `app/src/ui/tracks.rs` and `app/src/ui/song.rs`.
Your project copy: `target/tmp/ui/song/projects/Happy Club Remix.sj` (11 sections, 22 tracks).

What the person found on that project, and what to do (most important first):

1. Sideways: "can't scroll sideways in tracks ... can scroll up and down but not side to side. also can't zoom in side
   to side." Make horizontal scroll work (trackpad sideways swipe, shift+wheel) and horizontal zoom (pinch, and
   cmd/ctrl+wheel), zooming around the pointer. The section header and ruler scroll with the tracks.
2. Height: "tracks very small/short vertically should zoom in to make it easier. maybe also add a vertical pinch
   zoom". Give rows a readable default height and a vertical zoom (e.g. alt/option+wheel or alt+pinch; pick what is
   natural on a Mac trackpad and say what you chose).
3. "the tracks don't take up all the vertical space because the lowest track is hidden when lazy loaded probably, even
   though a thick margin at the bottom is hidden". Every track must be reachable; the list fills the panel.
4. Playhead: "pretty much no way to place playhead where wanted. clicking on section loops it and clicking in the
   middle doesn't do anything. make it so that if you click somewhere in the song it puts the playhead there." A
   click on the ruler or anywhere in the tracks (not on a clip being dragged) puts the playhead there, playing or
   not. Looping a section stays possible, but not on a plain click (e.g. the section tab's loop toggle or a
   right-click item). Find how playback position is set today (e.g. `hear_from` in song.rs, the engine messages in
   app/src/engine.rs); if you need a new engine message, make the smallest change there and name it.
5. The section action row ("Repeat it / Move earlier / Move later / Remove / Open it / Name it") "is bloat". Remove it
   from the song panel: moving = drag the section tab; removing = select it and press Delete/Backspace (Undo brings it
   back); opening = double-click; naming and "Repeat it" go into that section's own panel (below). A right-click menu
   on a section tab is fine for the rarer actions.
6. "move the add an intro or outro button to the right to where the tracks end so if you scroll to the right in the
   tracks panel there should be a plus at the top where the section 'tabs' are which indicates adding a section."
   A "+" tab after the last section tab; clicking it offers what "Add an intro or outro" offered plus an empty new
   part. Remove the old button.
7. The "+ Track" button "is weirdly positioned in its panel". Put it where a DAW user looks: under the last track's
   name, aligned with the names column.
8. The section's own panel (`section_panel`): "section editor should show you tracks etc of that section, it should
   be similar to the song panel but narrowed down to that section essentially." Same track rows, same look, only
   that section (wider, so notes are readable), plus its chords/tempo/name/Repeat. Double-clicking a track there opens
   the note editor like it does in the song panel.
9. Remove the "Export" button from the Song tab (the File menu has "Export the song", owned by the shell worker).
   `export_window` ("Save the song", which asks about muted parts) is a popup: make it not one (for example a line
   with two buttons in the status area or song panel). Keep `export_song()` working; the File menu calls it.
10. An empty track cell must make it obvious how to start writing notes: the person "created a new instrument under
   the keys category" and did not understand "how to open the sequencer/create chunk". Reproduce what they did first
   (the "+ Track" sound picker has categories) and fix the path from a new track to writing its first notes
   (e.g. double-click an empty cell opens the editor ready to write; a faint hint on hover). The editor itself is the
   seq worker's; you own how the row leads into it.

Check with drive scripts at a narrow (900x600) and a wide window, and with the 22-track project. Report the pictures.
