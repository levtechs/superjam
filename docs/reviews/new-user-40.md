# New-user review, round 40

**Could he change an agent's song himself, and finish one of his own, with this? Each single edit, yes: a kick
hit, a part out and back, the Outro moved, a track of his own with four notes, a level and an echo, each in one
gesture. Finishing his own song still works as in round 38. But "Choose what to keep" on an agent song he had
never kept erased the whole song when he kept one line (Undo brought it back). Space in the note editor plays the
band from the middle of the part, not his clip. Nothing tells him when the agent's re-run left his edit alone.**

Frozen `drive-review` and `sj-review`, one scratch folder (deleted), no sound, both sizes. Pictures: `new-user-40/`.

## The five things that slow him down most

1. **Keeping one line of the agent's song threw the rest of the song away** (`h5-a.png`, `h5-b.png`). The song
   draft he opened had never been kept. After the agent's script changed two parts, "Choose what to keep" listed
   **416 lines**: the whole song, as of the empty start. Lines read like "Intro: added: 6 bars at 169.376 bpm",
   "full-up: added: audio from full_up-8ebf8969.flac", "lowcut: freq, over time: added: 2 points" and "plays
   custom:bouncy-house-bass". His own new track was listed too ("My line: added, plays lead"). The agent's two
   changes sat about 2,700 and 7,800 points down a box 170 points high. He pressed Untick all, scrolled, ticked
   Kick's Drop 2 and pressed Keep these. The status said "Kept the ticked changes; the rest is back the way it
   was." The Song tab said "No song yet", the Mixer held only Kick, and his own track was gone. Cmd+Z brought it
   back ("Undone: keeping some of the changes."). Once the whole draft was kept, the next list held 6 lines,
   read well, and left his own Kick edit unticked with a clear yellow note (`h5-d.png`).
   *Change:* list only what the agent's latest run changed, compared with what he last heard, not the empty
   start. Never take out a part, track or echo he did not untick. Before a keep removes parts, say so: "This takes
   11 parts out of the song." Never list his own edits as the agent's.

2. **Space in the editor plays the band from the middle of the part, not his clip** (`h4-l.png`). Double-clicking
   the cell to open the editor also moved the playhead to bar 59, halfway through Verse 2. Space then looped all
   of Verse 2 with every track, starting at bar 59, which is after his four notes at bars 1 to 4 of the part. The
   top bar said "Looping Verse 2", and nothing showed the other tracks silenced. In `app/src/ui.rs`, Space with
   the editor in front calls `st.space(in_editor)`, which loops the whole part. *Change:* Space in the editor
   plays only this clip, from its first bar, with the other tracks off; Shift+Space adds the band. A
   double-click that opens the editor should leave the playhead alone.

3. **Adding his own track takes five hidden steps** (`h1-addtrack.png`, `h3-soundlist.png`, `h4-j.png`).
   - "+ Track" sits under the 23rd track, out of sight until he scrolls the track list. The list then keeps
     scrolling into empty space.
   - The sound picker inside the "+ Track" box closes the whole box when clicked, so he adds the track with "no
     sound yet". The editor then asks for a sound anyway; picking one there worked: "My line now plays Synth
     lead."
   - Each click writes a 1/16 note about 3 pixels wide, and only C4 is named on the keys. Each of the 4 notes
     gave the same line: "Changed My line's notes in Verse 2."
   - In the Mixer, a 29-point drag took his level to -13 dB. Sends is on/off per echo with no amount.

   *Change:* keep "+ Track" pinned under the track names. Fix the picker or drop it (see Buttons). Make a click
   write a quarter note, or the last length he used. Name every C. Make the fader slower near 0 dB.

4. **The project remembers things he never did** (`f5-undo.png`). Every reopen of the agent's project said
   "'Happy Club Remix' still had playing you did not keep, from 1 h ago (9 s)". He never played in it. After a
   reopen, Cmd+Z said "Undone: the level of Clap." and Clap showed muted; he never touched Clap. A part taken out
   before closing could not be undone after reopening ("Could not undo: the song has changed since then.").
   The first click after opening a project was lost every time (807 ms and 1242 ms, playhead stayed at bar 1).
   The first open from the home page took 19.6 s (the screen changed after 158 ms). *Change:* show the tape
   message only for playing done in this project. Start Undo with his own changes from this session, or name
   whose change it undoes. Make the first click count.

5. **The agent hears about his edit; he hears nothing** (`h5-g.png`). On its re-run the agent was told plainly:
   "track:Kick/drop-1: kept theirs (79 hits); yours (80 hits) was not written". The window showed only "agent
   changed the song (3 times)". The draft card still said "Your agent made 1 change" with two tracks inside, and
   earlier "Wrote a song with 11 parts" for a two-part change. The bass part he had refused came back as a new
   draft on the re-run, because refusing a part does not protect it the way an edit does. `pattern()` added the
   agent's kicks on top of the old ones instead of replacing them (192 hits in Drop 2, doubled hits in the
   editor). On the agent side, one Keep-these and an Undo came back as 400 lines ("... and 398 more").
   *Change:* add a line to the draft card: "Your change to Kick in Drop 1 stays; the agent's version was not
   used." Treat a refused part like his own edit. Count changes per track in the card title. Make `pattern()`
   replace what is in that part.

## Buttons that should not exist

- **Sound picker in the "+ Track" box**: it closes the box, and the editor asks for the sound anyway.
- **"List" on an Unlisted card**: right-click already lists and unlists. The Unlisted page's own text, "Projects
  your agent made", is wrong when he unlisted the project himself.
- **"Tick all" / "Untick all"**: needed only because the list is 416 lines. With a list of the latest change
  (about 6 lines) they are clutter.
- **"Undo song changes" beside "Keep song changes"**: Cmd+Z and the top-bar Undo exist. If it means "throw the
  agent's draft away", call it that ("Don't keep").
- **"Show the file" in the Song header after export**: the status line names the file, and File > Show in Finder
  does the same.
- **"Make a setting move"**: dragging in the setting's lane under the notes could start one.

## Step by step

- Home page: Start jamming, New project…, Recent / Unlisted (1). Right-click on a card: Open, Rename…, Show in
  Finder, Unlist from Recent. Every "Start jamming" makes another project ("Jam on Friday 2", 3, 4, 5).
- Finding his way: a click on the bar numbers puts the playhead on that exact bar; a click on the chord row jumps
  to the chord's start. Pinch zoom does not keep the bar under his fingers in place (`c1-zoom.png`).
  Option+swipe makes rows taller (`c7-taller.png`). Zoom is kept across a reopen. The editor's zoom is not.
- Moving a kick hit: one drag (`e2-kickmoved.png`). Lengthening a bass note: bass notes were 4 points wide;
  **not verified**.
- Taking a part out: Delete works ("…taken out of the song here (the part itself stays, in Jam). Undo puts it
  back."). If an editor cell was still outlined after closing the editor, Delete did nothing and said nothing.
- Moving the Outro: dragging its tab onto Chorus 2 worked ("Moved Outro before Chorus 2.").
- Adding an outro to a part that has none: not found. The "+" tab offered only Drop 1 (it went to the end, after
  Tail) and an empty 4-bar part. The tab's right-click menu has Name it, Repeat it, Move earlier/later, Take out
  of the song. The hover hint covers that menu's first item (`f6-rclick.png`).
- A fresh song: two keeps → "Give it a song shape" → "Idea A, Idea B, Idea A, Idea B (1:17)" → File > Export the
  song → `Jam on Friday 5.sj/exports/Jam on Friday 5.wav`. Nothing got worse than round 38 (`h6-f.png`). "Key:
  E minor?" keeps its question mark.

## At 900x600

- Part tabs are cut: "Ir", "Vers", "Choru", "Drop" (`s7-song.png`). The time next to the bar number is gone.
- With the editor open, the song shrinks to 1.5 rows. The editor shows 2 rows. "How hard", "Make a setting move"
  and the note count sit under the Mixer (`s7-editor.png`).
- "Choose what to keep" has about 70 points of room. **Keep these** is at y 597 in a 600-point window, under the
  status line: he must scroll the Agents panel to find it (`s7-keep.png`).
- The Blocks panel keeps a third of the width while he edits notes. Mixer names are cut ("Build Vo…").

## Every timed click

| Click | Time | What he saw |
|---|---|---|
| Unlist / List (right-click, card) | 1 / 4 ms | "…is under Unlisted now." / "…under Recent now." |
| Open Happy from its card | **19601 ms** (shown 158) | the song draft, two block drafts |
| First click after opening | lost (807, 1242 ms) | nothing |
| Click on bar numbers / lane | 11-24 / 30 ms | playhead on that bar |
| Space | instant | plays from the playhead |
| Delete a part / Undo it | instant / **1265 ms** | "Undone: taking Verse 2 out of the song." |
| "+" tab | 14 ms | Drop 1, or an empty 4-bar part |
| "+ Track" (after scrolling) | 33 ms | the new-track box |
| Add the track | 738 ms | "Added the track My line. Pick its sound in the Editor…" |
| Synth lead (in the editor) | 644 ms | "My line now plays Synth lead." |
| Each of 4 notes | 565-688 ms | "Changed My line's notes in Verse 2." ×4 |
| Level drag / Sends / Verb | - / 12 / **1097 ms** | "My line is quieter now." / "My line goes to Verb now." |
| Choose what to keep | 36-50 ms | 416 lines (first), 6 lines (later) |
| Untick all | 40 ms | all off |
| Keep these (one line of 416) | 109 ms | **the song is gone** |
| Cmd+Z after that | instant | "Undone: keeping some of the changes." |
| Keep song changes | 50 ms | "Kept the song changes." |
| Keep these (Kick only) | 977 ms | "Kept the ticked changes; the rest is back…" |
| Start jamming / Listen | 61 / 3 ms | new project / "Listening to the stand-in player." |
| Give it a song shape | under 3 s (not read) | "The song now goes Idea A, Idea B, Idea A, Idea B (1:17)." |
| File | 13 ms | menu with Export the song, Versions, Show in Finder |
| Export the song | **1527 ms** | "The song is saved as "Jam on Friday 5.wav" (1:19)." |

**Not verified.** Nothing was heard. Lengthening a note was not done. Whether Space silences other tracks was read from the code
and the runner's state line, not heard. Whether the window shows a message while the agent's re-run happens live
was not watched (the window was opened afterwards).
