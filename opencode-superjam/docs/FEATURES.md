# Features

The panel sits in opencode's side panel, beside the chat. It shows a small part of SuperJam: what
you need to work with the agent on your music, and nothing else. There's no mixer and no file
browser here; those live in the SuperJam app.

It has four parts: the **timeline** across the top, **Play** in the top bar, **Your turn** (what
the agent wants you to decide) and **What the agent is doing**.

## A song

![A song: sections across the top, one lane per instrument, a changed bass part marked, and a guitar sound waiting for a decision](images/song.png)

- **Sections** run across the top, each with its own colour, name, tempo and, when it isn't four
  beats to the bar, its metre (for example `6/8`). Bar numbers and chords sit under them.
- **One lane per instrument.** Drum hits are drawn as small ticks; bass, guitar, keys and lead are
  drawn as a tiny piano roll. The words on each part say what it is in plain language ("steady
  root notes", "a drummer's groove", "written part").
- **Changed since you last listened.** When the agent changes a part, it gets an amber outline and
  a **new** tag, so your eye lands on it. Press **Play** and the marks clear.
- **Sounds on an instrument** sit under its name. Amber ones are still waiting for you.
- **Click anywhere on the timeline** to move the playhead there.

## Listen

**Play** plays exactly what the timeline shows, and the playhead moves with it. The first press
takes a moment while SuperJam records the song.

When the newest change is a sound you haven't decided on yet, a **Before / After** switch appears
next to Play, with the sound's name. **Before** plays the music without that sound, and **After**
plays it with the sound, so you can hear what it does.

## The loop, before there's a song

![The loop with two sounds waiting for a decision and one already kept](images/loop-drafts.png)

Until there's a song, the timeline shows the four-bar loop SuperJam plays, with what each
instrument is doing. One line under it says what to ask the agent for, and **Ask the agent** puts
that request into the chat for you to send or change.

## Your turn

Every sound the agent makes is a **draft** until you decide. Each one gets a card:

- One line in plain words: what it is and which instrument it's on.
- A **Strength** slider, with words at each end that say which way is which ("softer" and
  "punchier"). Moving it changes the sound right away, so press **Play** to try it before you
  decide.
- **Keep** makes it part of your music. **Discard** throws it away.
- **Ask for a change** starts a message to the agent about that sound in the chat.

Everything you do here is done as you, not as the agent, and the agent sees it on its next step.

## What the agent is doing

A short list of what the agent did, newest first, in plain words: "Made Punch for the kick",
"Changed the bass in a section", "You kept Punch". Steps that took a few tries say so ("took 3
tries"), and something that didn't work is shown in red.

Under the list is the newest before-and-after picture the agent made of a sound. Click it to see it
bigger.

## Starting out

![A new session: the loop, nothing to decide yet, and nothing done yet](images/empty.png)

In a new session the panel shows the loop and says what to ask for. The two boxes below say what
will appear in them.

![The panel cannot find SuperJam's sj program and says how to fix it](images/no-sj.png)

If the panel can't find SuperJam, it says so, says how to fix it, and offers to open its settings.
See [Install and setup](SETUP.md#finding-sj-and-the-session).
