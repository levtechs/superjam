# UI fixes round 2: the Jam tab and the export line (song worker)

Same rules as docs/briefs/ui-fixes-common.md (own files only, no commits, no cargo clean or fmt, test on your own
copy of happy3 and on a fresh project, drive-check with pictures, report what you did and did not verify). Hard
stop 21:30 EST. You own app/src/ui/jam.rs now (plus song.rs and tracks.rs as before).

The person's rule for every element: it exists only if it is needed. It goes if a natural key (Delete, arrows,
Space, K), a mouse drag, a double-click or a right-click does the same, or if the option belongs somewhere else.
Fewer popups: panels, not windows.

1. **Verify the inline export line** you left unverified (a song with a muted or left-out part, and one without).
2. **Jam tab bloat pass.** The Jam tab is the core: catching a musician's ideas fast (play, K keeps a phrase,
   ideas become a song). Do not remove anything a capture flow needs. Look for buttons and text rows that repeat a
   key, a drag or a double-click, options that belong in another panel, and explanation text that is always on
   screen. Make the tab calmer and faster to read at 900x600 and at 1600x1000. List every removed or moved
   element in your report, with where its job went.
3. **Song tab header.** "Key", "Ending", "Versions" dropdowns plus the title row: check them against the rule.
   Versions may belong in the File menu or the Agents panel; say what you chose.

Report with `oc.sh --tell`: files, what changed, pictures (paths), what is not verified.
