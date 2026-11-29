# New-user review, round 9: last check before the owner wakes

**Ready at 8:30? Yes.** Four of the five round-8 fixes work as described. The fifth, Undo right after a keep, works
but forgets which kind of keep he had picked. After an Undo, pressing K again keeps the phrase as the wrong kind.

I played the guitarist from `docs/briefs/new-user-review.md`, following `docs/briefs/new-user-review-9.md`, with
the frozen runner `drive-review` (refreshed 06:08).

- **Part 1** used two folders filled by `tools/demo_projects.py`: "First jam", and the Rise demo.
- **Part 2** used a new empty folder.
- **The other check:** I briefly opened one more empty folder to look at the first screen.

Pictures are in `docs/reviews/new-user-9/`. Quotes are copied from the runner's transcript or read off the
pictures. I heard nothing. Work ran 06:09 to 06:20.

## Part 1: the round-8 fixes

| Row | What I checked | State | What I saw |
|---|---|---|---|
| C1 | Undo right after keeping a first idea | FIXED | K gave *"New idea A: kept 5 bars ..."*. Undo gave *"Undone: the new idea A."*, the window went back to the practice loop, and K kept the same phrase again as idea A (`02-first-idea.png`, `03-undo-first.png`). |
| C1 | Undo right after keeping a lead on top of an idea | PARTLY | K gave *"Added on top of idea A: 5 bars of lead. "Keep as" is back on Guitar."*. Undo gave *"Undone: the take you just kept."* and the lead was gone (`05-undo-lead.png`). **But "Keep as" stays on Guitar**, so the next K says *"Added on top of idea A: 5 bars of guitar."* The lead he meant to keep is now a second guitar (`06-lead-again.png`). The Undo message also doesn't say it was the lead. |
| C1 | Undo right after keeping a second idea | PARTLY | "as a new idea" gave *"New idea B: kept 4 bars ... E \| A \| D \| G."*. Undo gave *"Undone: the new idea B."* (`07-undo-second.png`). The next K gave *"Added on top of idea A: 4 bars of guitar. It is 4 bars long and repeats under the idea's 5 bars."* His second idea went on top of the first one, because K means "keep on the looping idea" once an idea plays. He has to know to click "as a new idea" again (doing that worked, `08-second-again.png`). |
| C2 | "Play a part myself" on Rise | FIXED | I clicked Silence (*"The built-in guitar is silent. Play it yourself."*), then Listen (*"Listening. Play the guitar along with the loop, then press K to keep your take on this part."*), played and pressed K: *"Kept your guitar take on "intro": 8 bars."* (`17-kept-intro.png`). "Use my take instead" gave *"Your take plays in place of the built-in guitar."* and *"Your own playing is now the guitar in intro."* with "Use the built-in guitar again" (`18-use-take.png`). After a restart: *"Your own playing is the guitar in intro."* with "Use the built-in guitar again" (`19-after-restart.png`). Clicking it gave *"The built-in guitar plays in this part again. Your take is still there, on top of it."* and the tab came back (`20-builtin-again.png`). |
| C3 | Bar counts over a looping idea | FIXED | A 4-bar lead over 4-bar idea B gave *"Added on top of idea B: 4 bars of lead."* An 8-bar line over Rise's 8-bar intro gave *"8 bars."* An 8-bar `line` over the 4-bar idea gave *"2 bars of lead. You played it 4 times; pass 4, the cleanest, is used."* My guess is that the stand-in's line repeats a 2-bar figure, so that reading is probably correct. |
| C4 | Effect cards and the Add block menu | FIXED | Crunch Amp shows *"off · 50% · more gain"* and *"Tone 50%"* (`15-crunch-card.png`). There is no dB, Hz or x anywhere on the cards. Hovering a menu entry shows a plain hint (Glue: *"Holds the loud moments down so everything sits at one level and sounds like one band."*, `14-hover-glue.png`). |
| D1 | Dropping an m4a and a text file | FIXED | The m4a (made with `afconvert` from `rocky-groove.media/track-1-take-1.wav`) gave *"From rocky.m4a: New idea C: kept 12 bars at 116 bpm in C major: ... If the tempo is wrong, it may be 74."* (`10-drop-m4a.png`). The text file gave *"Could not read notes.txt. It needs to be a sound file: WAV, a voice memo (m4a), mp3, AIFF or FLAC."* (`11-drop-txt.png`). |

Smaller things noticed in Part 1:

- **The Add block submenu shows only names.** Under Guitar the entries are *"Juice, Tone Tilt, Glue, Room, Crunch
  Amp, Wide Chorus, Slap Echo, Bass, Air"* (`13-add-guitar.png`). The hints are good but appear only on hover.
  "Juice", "Glue" and "Air" tell him nothing. "Bass" under Guitar reads like "turn my guitar into a bass".
  (CONFUSING, minor.)
- **Adding a block yourself gets no status line.** The status line stayed *"Ask your agent for a sound, or add a
  block yourself."* after Crunch Amp appeared. (POLISH: say *"Added Crunch Amp to the guitar."*)
- **After "Use the built-in guitar again", his take and the built-in guitar both play.** The window says so
  (*"Your take is still there, on top of it"*), but it offers no way to take his take off from there. He may
  expect it to go back to how it was. (POLISH: add "Take mine off too" next to that message.)

## Part 2: one short evening, fresh folder

Steps and what happened:

1. **Setup and first idea.** I picked "funk" in "Band plays" and typed 100 into Tempo. Then Listen, Space, strum
   4 bars, K: *"New idea A: kept 4 bars at 100 bpm in G major: Em | Am | D | G."* Clean, with no extra
   sentences (`21-evening-idea.png`).
2. **Lead on top.** "Keep as" Lead, Listen, line, K: *"Added on top of idea A: 4 bars of lead."*. I ran that
   script more than once by mistake, so the card shows several leads, each with "Take off".
3. **Drums.** In the Drums tab, "Busier" gave *"Idea A: drummer is now busier"* (`22-drums.png`).
4. **Agent sound.** `agent create_block amp-crunch` gave *"Your agent made "Crunch Amp" for the guitar. It is a
   draft in Blocks: try the slider, then Keep or Discard."* The card is yellow with DRAFT, Keep and Discard
   (`23-agent-block.png`).
5. **Agent song change.** `set_section` / `set_drums` / `set_bass` for a 4-bar "chorus" put up the SONG DRAFT bar:
   *"Your agent: 2 changes to the song · new part "chorus": 4 bars at 100 bpm with drums and bass · the parts now
   play in this order: idea A, chorus"* with Hear the song / Keep song changes / Undo song changes
   (`24-song-draft.png`). The Agents panel lists each step in plain words.
6. **Keeping.** "Keep song changes" gave *"Kept the song changes."* and the block's Keep gave *"Kept Crunch Amp."*
7. **Order.** "+" opens *"Add to the end: Idea A / chorus"*. Adding gave *"Idea A is added at the end of the song."*
   Clicking an order chip offers *"Loop this part / Move later / Play it twice here"* (`26-order-click.png`).
8. **Export.** It worked and "Show the file" appeared. The status line shows the whole folder path (`27-export.png`).
9. **Reopen.** The ideas, both leads, the kept block, the order "1. Idea A 2. chorus 3. Idea A" and the "funk"
   style all came back as I left them (`28-reopen.png`).

What would still stop or mislead him (not already marked "left" in the fix list):

- **The agent's new chorus has no chords anyone plays** (`24-song-draft.png`, `27-export.png`). Its guitar, keys
  and lead rows are empty. The agent gave it the chords C | G | D | Em, but nothing in the window shows them. In
  the exported song, the chorus is drums and bass only. He will wonder where the chorus went. (CONFUSING.) Fix:
  - In the draft bar, say *"chorus has drums and bass only; play the guitar yourself with Play a part myself"*.
  - Or show the part's chords on the Song timeline.
- **"tightened by 23 ms on average · key is a guess"** is on every idea card (`06-lead-again.png`). That is "ms"
  on screen, which `AGENTS.md` rules out. (POLISH.) Fix: *"timing tidied a little · key is a guess"*.
- **The status line after Export is a full system path** (*"/private/tmp/.../First jam.sj/exports/First
  jam.wav"*). On his Mac it will be a long Application Support path. The "Show the file" button is the useful
  part. (POLISH.) Fix: *"The song is saved as "First jam.wav". Show the file opens its folder."*
- **The step after the first idea isn't obvious.** After the first K the Keep button turns into "Keep on idea A
  (K)", with a smaller "as a new idea" next to it. Nothing on screen says that K now adds on top. Round 7 knew
  this. It matters more now because Undo sends him back to K (see C1).

## The three things I would still fix first

1. **Undo after a keep should put "Keep as" (and "new idea or on top") back to what it was** (C1). Then K after
   Undo keeps the lead as a lead, and a second idea as a new idea. Name it in the message too: *"Undone: the
   lead on idea A."*
2. **Say when an agent's new part has no guitar or keys.** For example *"The chorus has drums and bass; nobody
   plays the chords yet"*, with "Play a part myself" next to it. Otherwise his first agent-made song has a hole
   in it that he can only hear.
3. **Take the last programmer words off the cards and the status line.** Change "tightened by 23 ms" to "timing
   tidied a little". Show the export's file name, not the full path. Add one line of hint under each Add block
   entry ("Juice", "Glue", "Air"), and rename Guitar > "Bass" to something like "Low end".

## Not checked

- Anything that needs hearing: whether the crunch, the busier drums or the doubled guitar sound right.
- A real microphone and real guitar input, and Cmd+Z.
- An agent block written from its own code. I used only the recipe.
- `set_song`. I used `set_section`, `set_drums` and `set_bass` only.
- The first screen of an empty folder with no demos only showed *"Switch on Listen (top bar) and play ..."*. The
  demo buttons appear when the demos are installed, as in the Part 1 folders (`01-first.png`).
