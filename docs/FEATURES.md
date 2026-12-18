# Features and controls

A tour of the SuperJam window. For a first session step by step, see [getting-started.md](getting-started.md).

![The SuperJam window with a song open](images/app.jpg)

The screenshots in this file were taken on 29 November 2026. Some labels have changed since: the drums now open
inside a part's panel instead of their own tab, and the light and dark colours are in the **Panels** menu.

## Contents

- [The window](#the-window)
- [The top bar](#the-top-bar)
- [Jam: keeping what you play](#jam-keeping-what-you-play)
- [Song: the arrangement](#song-the-arrangement)
- [A part's panel, drums and the note editor](#a-parts-panel-drums-and-the-note-editor)
- [Blocks: effects with one slider](#blocks-effects-with-one-slider)
- [Mixer](#mixer)
- [Agents and drafts](#agents-and-drafts)
- [Working with an agent](#working-with-an-agent)
- [Projects, history and files](#projects-history-and-files)
- [Keyboard and mouse](#keyboard-and-mouse)

## The window

The window is made of panels with tabs. You can drag tabs to rearrange them. **Panels** in the top bar lists
them, and its **Layout** item offers three arrangements (Default, Jam, Song) and **Put the panels back**.

| Area | What it's for |
| --- | --- |
| Top bar | Play, tempo, Listen, Keep, where sound comes in and goes out, the project menu, Undo and Redo |
| Jam | The tape of what you just played, and the ideas you kept from it |
| Song | The whole song as a timeline of parts, with a row per instrument |
| Loop | A picture of the loudness of what is playing now; click to jump |
| Part | One part of the song (a verse, a chorus): its tracks, chords, tempo, notes and drums |
| Editor | The notes of one track in one part, as a grid |
| Take | One of your recordings in the song: where it starts, how long and how loud it plays |
| Play it yourself | A part the agent wrote, shown as chords and tab so you can learn and play it |
| Blocks | Effects, one card each, grouped by the sound they change |
| Mixer | Levels, mute and solo for each instrument |
| Agents | What each agent did, newest first, and the song draft waiting for you |
| Status line | The last thing that happened, at the bottom of the window |

## The top bar

- **The logo** goes to the start page.
- **The project name** is a menu: a new project, recent projects, the start page, **Versions**,
  **Export the song**, **Export every track** and **Show in Finder**.
- **Undo** and **Redo** take back or redo your last change, or an agent's.
- **Back to the start** (Home) moves the playhead to the beginning. **Play** (Space) plays or pauses.
- **Tempo** sets the speed. The playhead position shows next to it.
- **Listen** turns the input on. While it is on, SuperJam records what you play onto a tape, shown in the Jam
  panel.
- **Keep** (K) keeps what you just played. See the next section.
- **Sound** chooses where you hear SuperJam and where your guitar or microphone comes in. **Hear myself** plays
  your input back to you; with the laptop's own microphone and speakers it stays off so it can't howl.
- **Panels** lists the panels, the layouts and the colours (Dark, Light, or the same as the Mac).

## Jam: keeping what you play

![An idea card with its chords, drummer and bass](images/idea-card.jpg)

With nothing open, the practice drummer plays when you press **Play**. **Band plays** sets its style.

Turn on **Listen** and play. When a phrase was good, press **K**. SuperJam cuts it from the tape, works out its
tempo, key and chords, and turns it into an **idea**: a card with the chords, a choice of drummers and a choice
of bass styles. **Tighten timing** nudges your notes a little closer to the beat, and the card says by how much.
**Keep as** sets what you were playing (guitar, lead, voice and so on), and the keep button can put a new phrase
on top of the selected idea instead of starting another.

On the card you can pick another drummer or bass, or **none**. If the tempo it found is wrong, **Tempo wrong?**
offers other readings. **Discard** removes the idea. Shift+K keeps the other way from the button's label (a new
idea instead of on top, for example).

## Song: the arrangement

The Song panel shows the song as parts in order (intro, verse, chorus and so on), each with rows for drums,
bass, your recordings and the other instruments.

- Click a part's name to loop it, and click again to play on through. Click below the name to move the playhead.
- Double-click a part's tab to open it in its own panel. Drag it to move it. Right-click it for more.
- **Give it a song shape** builds an arrangement from your ideas. The **Ending** menu chooses whether the song
  fades out or stops dead. **Key** moves the whole song to another key.
- Your recordings show as clips. Click one to open it as a **Take**, where you can change where it starts, how
  long it plays and how loud it is, or **Record it again**. Cmd+E splits it at the playhead.

Swipe sideways to scroll, pinch (or Cmd+scroll) to zoom, and Option+swipe up or down for taller rows.

## A part's panel, drums and the note editor

A part's panel (its tab reads **Part:** and the part's name) holds that part's tracks, chords, tempo and notes.

The drums for the part are edited here, one row per drum. **Tap a beat** lets you play a pattern on the keys:
F for the kick, J for the snare and H for the hi-hat.

**Play a part myself** shows a part as chords and tab, so you can learn it, mute the built-in one and keep your
own take in its place.

Opening a track gives the **note editor**: a grid of notes (piano keys, or a drum kit's named rows), a strip for
how hard each note is played, the track's recordings, and a lane for each setting that moves over time. Arrow
keys move the selected notes (Shift moves them an octave), and Delete removes them. In the chord field, Up and
Down try other ways of playing the chord and Enter puts it in.

## Blocks: effects with one slider

A **block** changes one sound in one way and gives you one slider for how much, for example "Kick Punch: softer
to punchier". Ask your agent for one in plain words ("make the kick punchier"), or pick a ready-made one with
**Add block**. Each card has an **On** switch and a menu with more (move it to another sound, remove it).

A block the agent wrote is a yellow **draft** card until you **Keep** or **Discard** it. **With blocks** and
**Without** in the top bar let you compare the sound with and without them.

Inside, a block is a small program written in [Faust](https://faust.grame.fr) (a language for sound
effects). SuperJam compiles it and runs it in a sandbox, with guards against sudden loud sounds and with the
loudness matched, so turning a block on doesn't just make things louder.

## Mixer

One row per instrument with its level, **M** (mute) and **S** (solo), and **Everything** for the whole song.
**Balance it for me** sets the levels for you.

## Agents and drafts

![A song draft from an agent, waiting at the top of the window](images/song-draft.jpg)

The Agents panel lists what each agent did, newest first. When nobody has connected yet, it shows the `sj mcp`
command with a **Copy** button (see [AGENTS.md](AGENTS.md)).

When an agent changes the song, the change is a **song draft**: it plays at once, and your last kept version stays
in place. The draft card says what changed, and lets you hear the song with and without the changes,
**Keep song changes** or undo them. You can also keep only some of the changes, part by part.

## Working with an agent

Connect an agent (in opencode, Claude Code or another MCP client) and ask in plain words, for example "make the
kick punchier", "build a song around idea A" or "play the whole song from the chorus". The agent works on the
project the window has open, and your window plays its changes within a moment.

- Everything an agent changes is a draft you keep or undo.
- Your own edits win: if you change a part the agent is working on, the agent is told and builds on your edit.
- Several agents can share a project. Each one passes its own name, and the Agents panel shows who did what.

Setup is in [AGENTS.md](AGENTS.md).

## Projects, history and files

- The start page lists recent projects, **Start jamming**, **New project…** and some finished songs to look at
  first. Right-click a project to rename it, show it in Finder or remove it from the list (the project stays on
  disk).
- The first start makes a project called "First jam".
- Each project is a folder ending in `.sj`. Finder shows it as one file, and double-clicking it opens it in
  SuperJam.
- Every version of the song is saved. **Versions** in the project menu goes back to an earlier one, and **Undo**
  steps back one change at a time. Undo never deletes your recordings.
- **Export the song** writes a WAV file of the song into the project's `exports` folder. **Export every track**
  writes the song and each track as its own WAV file, into the project's `renders` folder.
- **Gather sounds** appears when the song plays sounds from your sound library. It copies them into the project so
  it plays the same on another Mac.

Where these files live on disk is in [SETUP.md](SETUP.md#where-files-live).

## Keyboard and mouse

| Action | Control |
| --- | --- |
| Play or pause | Space |
| Play the editor's part with the band | Shift+Space (in the note editor) |
| Back to the start | Home |
| Keep what you just played | K |
| Keep it the other way | Shift+K |
| Undo / Redo | Cmd+Z / Cmd+Shift+Z |
| Cancel "Record it again" or a selection | Esc |
| Remove a selected block, idea, note or piece of a take | Delete or Backspace |
| Split a take or clip at the playhead | Cmd+E (hold Option to turn off snapping) |
| Tap a beat: kick, snare, hi-hat | F, J, H |
| Move selected notes | Arrow keys (Shift: an octave) |
| Try another way of playing a chord | Up / Down in the chord field, Enter to put it in |
| Loop a part | Click its name on the timeline |
| Open a part | Double-click its tab |
| Scroll / zoom the timeline | Two-finger swipe / pinch or Cmd+scroll |
| Taller rows | Option+swipe up or down |