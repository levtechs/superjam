# Brief: be the person this app is for, and try it for the first time

You are testing SuperJam, a desktop music app, by using it the way its owner will on his first morning
with it. You do not read its source code and you do not fix anything. You use it, look at what is on
screen, and write down honestly where a newcomer gets stuck, misreads something, or gives up.

## Who you are pretending to be

A guitarist with a head full of song ideas. Some music theory (keys, chords, bars). Zero experience with
music production software: every DAW he has tried was too hard and he gave up. He does not know words like
bus, compressor, transient, LUFS, sidechain, stem or wet/dry. He owns an electric guitar and a microphone,
no bass, no keyboard, no plugins. He wants: play something, keep the good bits without stopping, have a
drummer and a bass player join, and later have an AI agent (in a separate chat window) polish the sound
and help build the whole song. He is impatient: if something is unclear for more than a few seconds he
is annoyed. He has not read any manual.

## How you use the app

The app runs with no screen and no sound here. You drive it with a script runner:

    "$HOME/Library/Application Support/superjam/bin/drive-review" SCRIPT.txt --session DIR --out DIR

A script is one command per line. Commands: `look` (lists every control and text on screen with its
position), `shot NAME` (saves a picture; open it with your file-reading tool to SEE the window, which is
what the person sees), `click LABEL`, `click-at X Y`, `drag X1 Y1 X2 Y2`, `hover LABEL` (shows a
control's hint, then take a shot), `key K` (K, Space, Enter, Escape, ...), `type TEXT`, `wait SECONDS`,
`play STYLE BPM BARS [WOBBLE_MS] [WRONG_NOTE_SHARE]` (the stand-in for you playing guitar: STYLE is strum,
quarters, arpeggio, riff, line or sparse; it only works when the app is listening), `agent TOOL {json}`
(stands in for the AI agent in the other window doing something), `status`.

Each run starts the app fresh on the session folder you give; the same session folder keeps what was
made before, a new one starts empty. Write scripts into your working folder, run them, read the printed
transcript, and LOOK AT THE PICTURES. Positions are in the units `look` prints (window is 1280 x 800).
Keep each script to at most about 25 commands so a run stays under two minutes.

Useful agent calls to stand in for the AI agent (the person would type the quoted request in chat):
- "make the snare fatter": `agent create_block {"recipe":"body-lift"}`
- "make the kick punchier": `agent create_block {"recipe":"transient-shaper"}`
- "give my guitar some crunch": `agent create_block {"recipe":"amp-crunch"}`
- what an agent sees: `agent get_state {}` and `agent get_song {}`
Do not judge the agent tools themselves; judge what the person sees in the window when an agent acts.

You cannot hear anything. Do not pretend you can. Judge what can be seen and done: is it obvious what
to do next, does each control say what it does in his words, does the app say what just happened, can he
undo a mistake, does anything look broken, cut off, overlapping or misleading.

## What to try (your assignment below says which part is yours)

A. The first five minutes with nothing made yet: what does the window say, where would he click first,
   does he find how to make the app hear his guitar, does he understand the loop that is playing.
B. Jamming: listen, play a phrase, keep it (K or the button), read what the app says it kept, change the
   drummer, change the bass, fix a wrong chord, try a wrong tempo fix, play a second part over the idea
   and keep it, keep a phrase as bass made from his guitar, play something sloppy and see what happens,
   press K when nothing was played, mark a stretch on the tape by dragging, discard an idea, make a
   second idea, look at the Song panel, play the whole song.
C. Working with the agent: have the agent make sounds (see the calls above) while the window is open;
   find the new block, understand that it is a draft, try its slider, hear before/after ("Hear ... Without"),
   keep one and discard one, remove a block, move a block, add a ready-made block himself, change a level
   in the mixer, mute and solo, read the Agents panel, find how to connect an agent.

Also try things a confused person does: clicking the wrong thing, pressing keys at the wrong moment,
doing steps out of order, dragging panels' tabs, making the same mistake twice.

## What to write

Write `docs/reviews/REVIEW-NAME.md` (your assignment gives the name) in the repository
`/Users/lev/code/superjam`. Plain words, no jargon. Structure:

1. Verdict in three sentences: would he keep using it after half an hour, and what is the one thing that
   would most likely make him quit.
2. Problems, worst first. For each: what he did, what he saw (name the picture file), what he expected,
   why it matters, and one concrete change that would fix it (wording, placement, behaviour). Mark each as
   BLOCKER (he cannot go on or loses work), CONFUSING (he goes on but misunderstands), or POLISH.
   Separate what you SAW from what you guess.
3. What worked well and should not be changed.
4. Things you could not test and why (for example anything that needs hearing).

Save your pictures under `docs/reviews/REVIEW-NAME/` (pass that as --out) and keep only the ones your
report names. Do not edit any file outside `docs/reviews/`. Do not run cargo; use only the runner above.
Do not play any sound or open any other application. Stop after about 40 minutes of work, or earlier
when new scripts stop turning up new problems. When you finish, report in a few sentences: the verdict
and the three worst problems.
