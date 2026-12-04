# New-user review, round 41

**Could he change an agent's song himself, and finish one of his own, with this? Yes. In Demo - Rise he renamed
a band row, turned Drums into a track and moved a snare hit. From the disco remix he kept only the drums and
bass, and the song stayed whole. He wrote four notes on a track of his own and Space played only that clip. A
new project went from two ideas to an exported file. What costs him now: the "Before the changes" switch froze
the window for 12 s, keeping drums and bass meant 19 single unticks and ended with "3 parts came out of the
song" when no part did, and a band row turned into a track still looks like a different kind of thing.**

Frozen `drive-review` and `sj-review`, one scratch folder (deleted), no sound, 1600x1000 and 900x600.
Pictures: `new-user-41/`. Not done: "Show in Finder" (opens the real Finder); the fresh evening at 900x600.

## Round-40 check list

1. **"Choose what to keep" listed 416 lines; keeping one erased the song: FIXED.** It lists 27 lines, one per
   track, each with a ">" to open (`c2-choose.png`). After he unticked 19 lines, the keep held exactly the 8
   ticked tracks; every part and the order stayed. The wording is new trouble (item 2 below).
2. **Space in the editor played the band, and the double-click moved the playhead: FIXED.** "Playing only Pad's
   clip, round its 2 bars. Shift+Space plays it with the band; Space stops." The playhead stayed put.
3. **Adding a track took five hidden steps: PARTLY.** "+ Track" is in sight (`e1-addtrack.png`). Its box no
   longer has a sound picker. The Editor asks "Pad has no sound yet. Pick what plays its notes:" and one click
   works (`e2-editor.png`). A click writes a quarter note. Still open: only C4 is named, a click lands "at 1.1
   and a bit", and the new row hides under Lead (item 4). Not re-checked: fader speed, the Sends amount.
4. **The project remembered things he never did: PARTLY.**
   Every reopen of "Evening" said ""Evening" still had playing you did not keep, from 45 s ago (35 s)", after
   he had kept that take as idea B. After reopening Rise, Undo first warned well ("Undo now would take back the
   last change from before you opened this project. Press Undo again to do that."); the next press said only
   "Undone: the last change to the song (from before you opened it)". It had turned Drums back into a band row,
   unsaid (`a6-undo-old2.png`). Not measured: the lost first click, the first-open time.
5. **The agent's re-run brought refused parts back: FIXED for the song.** The agent re-sent Kick and Violins.
   It was told "kept theirs (set to -14.0); yours (set to -12.0) was not written" and "nothing new to hear",
   and the window stayed unchanged (`c4-after-rerun.png`).
   New: `get_state` said "the person in the window" added Bell EQ … Juice (the agent's own blocks). The agent is
   never told plainly that only drums and bass were kept; it sees 58 lines of "they did not keep your version".
   pattern() doubling was not re-tested.

Round-40 "Buttons that should not exist": the "+ Track" sound picker is gone. "Tick all"/"Untick all" are
gone, with nothing in their place (item 2). "Undo song changes" is now "Don't keep", which is clear. "Show the
file" is gone from the Song header, but the export status still names it (item 5). "List" and "Make a setting
move" were not reached.

## The five things that slow him down most

1. **The Hearing switch froze the window** (`c1-agents.png`). "Before the changes" while playing: nothing moved
   for **11.8 s**, then "Now playing the song as it was before your agent's changes." Going back to "Agent's
   version" took 4.4 s, and "Keep these" took 9.9 s. The playhead did keep its place (good). He presses it twice
   more, thinking it missed. *Change:* build the "before" mixer in the builder thread as soon as a song draft
   exists, so that the switch only swaps the two. If it is not ready, say "Getting the old version ready..." at
   once.
2. **Keeping "only the drums and bass" is 19 single clicks, then a scare** (`c2-choose.png`,
   `c3-ticked-top.png`, `c3-kept.png`).
   - The box shows 5 of 27 lines at 1600x1000.
   - The lines speak the file's language: "Kick: fx, level changed; changes in verse-1", "Gang Left: level,
     pan, sends changed; changes in drop-3". Clap's line runs off the right edge.
   - The card above says "happy-remix made 1 change / Small changes to the song" over 27 changed tracks.
   - The button read "Keep these (takes 3 parts out)". The status said "3 parts came out of the song", yet all
     11 parts were still there: "parts" here meant clips on unticked tracks.

   *Change:* group lines by what they are (Drums, Bass, Strings, Voices, Effects), with one tick per group. Use
   the part names he sees ("Verse 1", "Drop 3") and plain words ("louder", "moved left", "new echo"). Say "3
   clips the agent added come out (Gang Left in Drop 3 ...)", never "parts". Let the box grow to the panel. Make
   the card title count what is listed.
3. **A band row turned into a track still looks like something else** (`a2-rclick.png`, `a3-drumtrack.png`,
   `a4-drumeditor.png`).
   - The right-click menu offers "Edit notes as a track", so he reads band rows as not tracks.
   - After the change, the Mixer row "All drums" became "Drums" with narrower faders and new "mid / No ducking"
     buttons. The Blocks panel still heads Drum Smash with "All drums".
   - The change took 3.4 s.
   - The messages say "Undone: Drums's notes in Drumsin" and "Moved a note to snare at 1.4". He doesn't know
     what "1.4" is.
   - The part names "Drumsin"/"Bassin" read like typos.

   Nothing on screen says "lane" any more. *Change:* call the menu item "Change its notes", make every row's
   Mixer line look the same, and keep one name in Blocks. Use "beat 4 of bar 1".
4. **His own track: the row he just made disappears, and the keys have no names** (`e2-editor.png`,
   `e4-notes.png`).
   - With the editor open, the Song view shrinks and his Pad row sits below Lead, out of sight, with no
     scrollbar.
   - Only C4 is labelled.
   - The Snap box says 1/16, but the notes are a quarter long. They start "1.1 and a bit" because the click is
     snapped to sixteenths, not beats.
   - In the Mixer, Pad alone has "mid / No ducking".

   *Change:* scroll the track list to the row being edited. Name every C, and the note under the pointer.
   Snap a click to the note length it writes.
5. **The fresh evening: the Keep button jumps, and the status points at buttons that are not there**
   (`f2-new.png`, `f3-kept2.png`, `f5-export.png`).
   - Before the first idea, "3. Keep it (K)" is a big button in the middle. After it, Keep moves to a small
     orange button top right. His second click on the old place did nothing, without a word.
   - Export from the File menu worked in 0.5 s ("Evening.wav", 1:07). But to find the file it says "Show the
     file" opens its folder, while the menu item is "Show in Finder".
   - The tape message on every reopen (round-40 item 4).
   - At 900x600 the Mixer shows 2.5 rows, and the faders are 50 points long (`d2-small.png`).

   *Change:* keep Keep in one place. Make the status line name "File > Show in Finder". Say the tape message
   once.

Better than round 40: part tabs at 900x600 read in full (`b1-rise-small.png`, only Outro is cut). Mute and
solo are heard at once and each says what plays ("Only Hats (and other soloed tracks) can be heard."), though
that line does not name Clap, which is soloed too (`d1-solo.png`). "Give it a song shape" said exactly what it
did.

## Buttons that should not exist

- "Edit notes as a track" in the row menu: a row is already a track; the item should just be "Change its notes".
- "Move Intro to F minor" on the disco remix (`c1-agents.png`): a yellow warning about the agent's keys sits
  over an unkept draft; he cannot tell whether the agent meant it. Show it on the draft card as a question to
  the agent, not as a one-click retune.
- "No ducking" on Pad (and later on Drums) only: one row differs from all the others for no reason he can see.
- "Hide the list" next to "Keep these": the list is the reason he opened it.

## Every timed click (SHOWN = first change on screen, TOOK = window free again, ms)

| Step | Action | SHOWN | TOOK |
|---|---|---|---|
| Rise | Rename Guitar to Riff | 74 | 221 |
| Rise | Drums: "Edit notes as a track" | 132 | 3365 |
| Rise | Undo the snare move | - | 311 |
| Rise | Undo again (guard message) | - | 7 |
| Rise | Undo after reopening | - | 1021 |
| Disco | Hearing: Before the changes (playing) | 11769 | 11769 |
| Disco | Hearing: Agent's version | 87 | 4360 |
| Disco | Choose what to keep | - | 36 |
| Disco | Keep these (8 of 27 ticked) | 136 | 9931 |
| Disco | Mute Kick while playing | 111 | 1195 |
| Disco | Solo Clap | 129 | 2512 |
| Disco | Solo Hats | 125 | 567 |
| Disco | Un-solo Clap | 92 | 415 |
| Disco | Un-mute Kick | 138 | 481 |
| Rise | "+ Track" | - | 20 |
| Rise | Add the track "Pad" | 72 | 200 |
| Rise | Pick sound "Pad" in the Editor | 65 | 173 |
| Rise | Note 1 / 2 / 3 / 4 | 50/32/80/61 | 222/187/245/258 |
| Evening | New project "Evening" (File) | - | 71 |
| Evening | Keep idea A | 794 | 794 |
| Evening | Keep idea B | 660 | 1047 |
| Evening | Give it a song shape | 57 | 347 |
| Evening | File > Export the song | - | 506 |
