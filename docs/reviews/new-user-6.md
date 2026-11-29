# New-user review, round 6: the demos, the take editor, "Play a part myself"

I played the guitarist from `docs/briefs/new-user-review.md` and followed `docs/briefs/new-user-review-6.md` with the
frozen runner. The demos were made with `tools/demo_projects.py` into scratch folders. Pictures are in
`docs/reviews/new-user-6/`. All quoted text is copied from the runner's transcript or read off the pictures. I heard
nothing. Two items from the round-5 list weren't rechecked for lack of time (marked in the table).

Runner note: `--projects` takes the folder *above* `projects/`. The demo script writes to `<dir>/projects/`, so pass
`--projects <dir>`. When I passed `<dir>/projects`, no demos showed and a stray `projects/projects/First jam.sj` was
made.

## Ready to show him at 8:30?

**Yes, if someone tells him where the demos are.** The take editor and "Play a part myself" both work. Each change
says what it did in one plain sentence, and Undo takes it back. **The thing most likely to put him off in the first
half hour:** in "Play a part myself", if the loop is stopped when he presses K, his take becomes a new jam idea
("New idea A: kept 8 bars … in G major"), not a take on the part. The window gives no sign of this, and
"Use my take instead" then does nothing. He is likely to press Space before playing (the brief's own runner note tells
you to), so he would hit this on his first try.

## Fix first

1. **K in "Play a part myself" with the loop stopped makes a new idea** (from the transcript; the picture of that try
   was overwritten by the second try, and `15-after-keep.png` now shows the second one). I opened Play a part myself on "intro" in Demo - Rise, pressed "Silence the built-in guitar while
   I play", then Listen (the status said "Listening. Play the guitar along with the loop, then press K to keep your take on
   this part.", and the loop started). Then I pressed Space, which **stopped** the loop, played `line 120 8` and pressed K:
   "New idea A: kept 8 bars at 120 bpm in G major: A5 C5 | A5 G5 | … If the tempo is wrong, it may be 108." The
   "Play it yourself: intro" window stayed open. "Use my take instead of the built-in one" and Undo did nothing after that.
   With the loop left running, the same steps worked (fix 3 covers the wording).
   *Fix:* while the "Play it yourself" window is open, K always keeps the take on that part, playing or stopped. Or,
   when the loop is stopped, say "Start the loop (Space) and play along, so your take lines up with the part" and don't
   make a new idea.

2. **Nothing on the first screen points to the demos** (`01-first-open.png`, `02-project-menu.png`). The app opens on an
   empty "First jam". The demos are only in the project-name menu ("First jam v"), under "Open another", each with
   "(27 s ago)" after it. He won't open a menu named after his own project to look for examples.
   *Fix:* on an empty first project, add one line to the empty tape or status line: "New here? Open a demo song:
   Demo - Rise, …" with the names clickable. Drop the "(27 s ago)" from demo entries, or write "demo".

3. **The wording in "Play a part myself" after a keep is wrong in two places** (transcript, second try). "Added on top of
   idea INTRO: 9 bars of guitar. You played 9 bars and the idea is 8 bars long, so only the first 8 bars are used."
   "intro" is a song part, not an idea, and "INTRO" is in capitals. The stand-in played 8 bars at the part's tempo, so
   "9 bars" is odd. Pressing "Silence the built-in guitar while I play" puts nothing in the status line. Only the button
   changes, to "Bring back the built-in guitar".
   *Fix:* "Kept your guitar take on "intro" (8 bars)." Count the bars against the part's own grid. Add a status line for
   Silence: "The built-in guitar is silent in "intro" while this window is open."

4. **The take editor's numbers aren't in a guitarist's units** (`07-repeats.png`). A short drag on "Starts at bar" gave
   "Your guitar now starts at bar 1.66 of "verse"." A short drag on Level gave "Your guitar is now at +11.0 dB". "Skips
   0.00 s of the recording's start" is in seconds. He thinks in bars and beats, and "dB" means nothing to him. A level
   that jumps to +11 from a small drag is probably too loud, though I can't hear it.
   *Fix:* make "Starts at bar" snap to beats and read "bar 2, beat 3". Make Skips read in beats too. Show Level as a slider
   with "quieter / louder" and no number, with a smaller range. The take's level (-3.0 dB) and the Guitar fader (-4.0)
   are also two different numbers for "how loud is my guitar", which is confusing.

5. **The demo's block cards and the Agents log are full of words he doesn't know** (`04-sunday-open.png`). "Moves the bass
   out of the guitar's 260 Hz hump into its own 85 Hz pocket, with a little 500-2500 Hz grit", "Bus compression and a
   little tanh density on the whole kit", "Gentle 2-bus compression (slow attack)", "Gain 10.0 dB", "Time 14.0 ms". The
   Agents panel opens on a long list including "changed the mix (failed)", "tried "Mix Finish": it did not pass the sound
   check, so nothing was added", and "listened to the song by its measurements" five times. As a first look, this reads
   as "this program is for engineers, and it fails a lot", which is the feeling that made him quit other programs.
   *Fix:* rewrite the demo block descriptions in his words ("makes the bass easier to hear under the guitar"). Fold failed
   attempts and repeats in the log into one line, or hide them in demos.

## Round-5 check

| Round 5 item | Now | Evidence |
|---|---|---|
| 1. "Keep as" stays on Voice | **FIXED** | After a voice keep: "… "Keep as" is back on Guitar." The picker reads Guitar. The strum on top was kept as guitar: "The chords were read from it (Em \| C \| G \| D), and a bass player joined." (`18-after-voice-keep.png`, `19-guitar-on-top.png`) |
| 2. body-lift / amp-crunch fail on a voice idea | **FIXED** | Same project (idea A begun as voice): "Your agent made "Fatness" for the snare. It is a draft in Blocks…" and "Your agent made "Crunch Amp" for the guitar…" (`19-guitar-on-top.png`). |
| 3. rocky track-2 wrong tempo | **not checked** | No time for dropped takes this round. |
| 4. Sparse phrase cut to one bar | **FIXED** | `sparse 80 4` → "New idea A: kept 4 bars at 80 bpm in E minor: Em \| Am \| D5 \| G." (`20-sparse.png`) |
| 5. Voice over drummer odd length, long message | **PARTLY** | The line kept over the stopped app (no drummer) was "4 bars at 100 bpm". I didn't retest with the drummer playing. The status line is still five sentences long (see the row above for item 1). |
| Card key not following chords | **FIXED (doubtful key)** | The card went from "E minor" to "4 bars · 100 bpm · G major" once the chords Em \| C \| G \| D came in. It follows, but with Em as the first chord, E minor would be the likelier key. The card says "key is a guess". |
| Clicking an idea's name | **not checked** | |
| Song-draft banner cut off | **FIXED (as seen)** | "Your agent: wrote a song with 7 parts (drums and bass)" fits on one line (`04-sunday-open.png`). |
| Top-bar Tempo gone after the first idea | **NOT FIXED** | Once idea A exists, the top bar reads "113 bpm · 4 bars" as plain text, with no Tempo control (`24-eve-song.png`). The same is true in the demos ("116 bpm · 4 bars"). |
| K label differs playing/stopped | **NOT FIXED** | Stopped: "Keep as new idea  (K)", and while an idea plays it becomes "on top of idea A". In "Play a part myself" this difference now matters (Fix first 1). |
| Practice tempo leak | **looks FIXED** | The practice drummer at 113 was kept as the idea's tempo ("kept at the drummer's tempo"). I didn't check it leaking into other projects. |
| Drum boxes, grey what-plays button | **not re-checked** | |
| Anything worse | none seen | |

## The demos, as his very first look

Opened "Demo - Two Bars of Sunday (your takes)" and "Demo - Rise".

- **What he gets at once:** the Song tab with named parts in order ("1. intro 2. verse 3. lift …"), one row per
  instrument, and his own playing as green and blue bands labelled "your playing". The band's parts are drawn as notes
  (`04-sunday-open.png`). "Play the whole song", "Practice loop", "Play a part myself" and "Export" are plain words.
  "Click a part on the timeline to loop it." Clicking the verse set the top bar to "Stopped: "verse"" and the status
  line to "Looping "verse"." Telling his playing from the band's is easy.
- **The song draft:** a yellow "SONG DRAFT" banner says "Your agent: wrote a song with 7 parts (drums and bass)", with
  "Hear the song" and "Keep song changes". The header next to it says "11 sections". He will wonder which seven. Nothing
  says what Undo would do to the draft. There is no "Undo song changes" button in view, only "Keep song changes", so
  "what if I don't like it?" has no answer on screen. *Fix:* put "Undo song changes" next to Keep, and say "7 new parts"
  or "the parts with drums and bass".
- **"your playing" on the keys row** (Sunday: chorus and chorus-last). He owns no keyboard. The card text explains that a
  second jam take was "played on the keys lane", but he won't read that far. It looks like a mistake.
- **"see what the agent did":** only through the Agents log, and that is a long, repetitive list with failures in it (Fix
  first 5). The timeline doesn't mark which parts the agent wrote.
- **The Mixer's Drums row** is half hidden under the Agents panel in both demos.
- Reopening: the next run reopened the last project (Demo - Two Bars of Sunday), which is good.

## The take editor (Sunday demo, verse guitar)

Clicking the guitar band in the verse opened "Your guitar in verse" with: "Each change is heard at once. Undo (bottom
right, or Cmd+Z) takes the last one back." Then Counts as / Starts at bar / Plays for / Repeats / Skips / Level / "Copy
to another part" / "Take off" (`05-take-editor.png`).

| Step | Status line | Seen on the timeline? |
|---|---|---|
| Move start (drag) | "Your guitar now starts at bar 1.66 of "verse"." | **Yes**: the green band now starts later in both verses. |
| Repeats | "Your guitar now repeats as a loop." | **No visible change** (`07-repeats.png`). The take already fills the part, so nothing new is drawn. He'll think it did nothing. |
| Undo | "Undone: Your guitar now repeats as a loop." | Box unticked. |
| Copy to bridge | "Copied your guitar to "bridge". It starts at that part's first beat." | **Yes**, a "your playing" band appears in the bridge, but it's drawn **over** the agent's written guitar notes (`10-copied-bridge.png`). Do both play now? Nothing says. |
| Level | "Your guitar is now at +11.0 dB." | No: level isn't drawn anywhere. |
| Take off | "Took your guitar off "verse"." | **Yes**, the green band is gone from both verses, and the editor closes (`11-take-off.png`). |
| Undo | "Undone: Took your guitar off "verse"." | Band back. |

Notes:
- **One click both loops the verse and opens the editor.** That's fine, but the first click on a take only looped it in my
  first try. It opened on the next run (my guess: I clicked a few pixels off the band). He may need two clicks.
- **The editor covers the second verse and the chorus**, so the copy of the change in verse 2 is hidden behind it.
- **Changes to "verse" change both verses.** That's sensible, but the window title "Your guitar in verse" doesn't say
  "(both times)".
- Unclear words for him: **"Counts as"** (counts as what? "Plays as: Guitar" or "Lane" would be clearer), **"Skips … of the
  recording's start"** (he'd say "start the take later in"), **"dB"**, and **"as a loop of whole bars"** is fine.
- The "Copy to another part" list has no "verse" (right), but it lists "lift" and "chorus-last" without saying where they
  come in the song.

## "Play a part myself" (Demo - Rise, intro)

`14-play-part.png`: "Play it yourself: intro". "Which part do you want to play? Guitar", then the steps
"1 Silence the built-in guitar while I play | 2 Listen | 3 Use my take instead of the built-in one". Then "Guitar in
'intro', the first time through. Guitar tab in standard tuning (low E at the bottom). 8 bars at 120 bpm, mostly eighth
notes, lowest note C, highest D." A chord chart ("bars 1-4 | Em | Em | C | D |") and a clean tab with a
"1 e + a 2 e + a" count line and the chord over each bar.

- **What he would follow:** all of it on the page. The tab is standard and readable, the numbered steps are a real
  guide, and step 3 is greyed until there is a take. On the second try, with the loop left running: Listen →
  "Listening. Play the guitar along with the loop, then press K to keep your take on this part." → K → kept →
  "Use my take instead" → "Your take plays in place of the built-in guitar." → Undo → "Undone: Your take plays in place
  of the built-in guitar." That is the whole path, and it works (`16-use-my-take.png`, `17-undo-use.png`).
- **What he would not follow:**
  - The stopped-loop K (Fix first 1).
  - "idea INTRO" and "9 bars" (Fix first 3).
  - **Which part:** the window only offers the intro, "the first time through". There is no way to choose the verse here.
    He has to know to click the verse on the timeline first (my guess, not tested).
  - The window covers the whole timeline, so he can't watch where the loop is while he plays. A moving marker on the tab
    would help.
  - "Which part do you want to play? Guitar" shows one button. In Rise, the bass and lead are written too. Whether they'd
    show for a demo with a written bass I didn't check.

## Step 5: an evening from an empty project

A second empty project (`--projects` a fresh folder). Pictures 21, 24, 26, 27.

| Step | What he sees | Stops him? |
|---|---|---|
| Practice drummer to his tempo | "The practice drummer now plays at 113 bpm." | No |
| Strum (`play strum 104`) over the drummer at 113 | "kept 4 bars at 113 bpm in E minor: Em \| Em Am \| Am D \| D … kept at the drummer's tempo" | **Maybe.** The chords come out smeared across bar lines ("Em Am", "Am D"), because a take played at 104 was read at 113. He was off the drummer's tempo, but nothing tells him "you played slower than the drummer". *New in this round as far as I know. Fix: when the take's own tempo is far from the drummer's, say so, and read the chords at the take's tempo.* |
| Lead on top | "2 bars of lead … repeats … "Keep as" is back on Guitar." The card says "lead 4 bars". | No (`21-eve-lead.png`) |
| Second idea (riff) | "New idea B: kept 4 bars at 113 bpm in A major: E \| A \| D \| G" | No |
| Ready-made block on guitar, then on bass | "Added Crunch Amp to the guitar. Its slider says how much; Remove is behind its "…" button." / "Added Weight to the bass. …" The Add block menu lists only sounds that are in the loop. | No. The Weight card still shows "Depth 80 Hz". |
| Agent-written sound | "Your agent made "Punch" for the kick. It is a draft in Blocks: try the slider, then Keep or Discard." | No |
| Agent-written song around the ideas (intro, A B A B, outro) | Banner "Your agent: 5 changes to the song", with a plain list ("new part "intro": 4 bars at 113 bpm with drums, but no bass · …") and **Hear the song / Keep song changes / Undo song changes** (`24-eve-song.png`) | No. This banner is very good. In the Sunday demo there is no "Undo song changes" (`04-sunday-open.png`), so the demo teaches less than his own project does. |
| Song tab, open his take, move it | "Your guitar now starts at bar 1.33 of idea A." The band moves right in both idea A parts (`27-eve-moved.png`) | **Some.** Plays for changed from 4.00 to 3.67 bars by itself, unannounced, and Repeats stays ticked, so does the loop still fill the bar? The status line said nothing about it. The empty status after opening the editor reads "Ask your agent for a sound, or add a block yourself." |
| Export | "The song is saved as a sound file: …/First jam.sj/exports/Evening One.wav", with a "Show the file" button | No. The path is long but "Show the file" makes up for it. |

Where he'd stop: probably nowhere fatal. The two spots he'd frown at are the smeared chords when he played off the
drummer's tempo, and the take quietly getting shorter when he moved it.

Runner note: after "Keep song changes" the banner goes away and the whole timeline moves up by about 48 px. My first
click on a take after that landed in the keys row and only looped the part. The same thing probably explains my "first
click only looped" note in the take-editor section. A real user clicks what they see, so it isn't a problem for him.

## What worked well (keep it)

- Every take-editor change and every "Play a part myself" step names itself in the status line, and Undo names what it
  took back ("Undone: Took your guitar off "verse".").
- The tab and chord chart in "Play it yourself". Real tab, count line, chords over bars, tuning stated.
- The numbered three steps in that window, with step 3 greyed until there is a take.
- "your playing" bands vs drawn notes make his own playing easy to tell from the band's.
- The round-5 top items: "Keep as" returns to Guitar and says so, agent sounds no longer fail on a voice idea, sparse
  playing is one phrase.
- The project reopens where he left it.
- The agent-song banner in his own project lists every change in plain words, with Hear, Keep and Undo side by side.
- Export saves the file under the song's title ("Evening One.wav") and gives a "Show the file" button.

## What the runner can't check

- **Sound:** whether the take moved to bar 1.66 is in time, whether +11 dB is far too loud, whether the copied bridge
  guitar clashes with the written one, and whether "Silence the built-in guitar" really silences it.
- **A real guitar:** following the tab along with the loop.
- **Cmd+Z, double-click, dragging a take on the timeline, mouse-wheel scrolling** of the long Agents log.
- The editor and "Play it yourself" windows don't show in `look`, only in pictures, so I clicked them by position.
