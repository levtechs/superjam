# Getting started with SuperJam

Ten minutes from nothing to a first idea with a drummer and a bass player. Nothing here was heard by anyone
yet: everything was built and tested overnight with the sound off. So the first thing to find out is simply
whether it sounds and feels right.

## 1. Start it

```sh
cd ~/code/superjam
cargo build -p app -p sj
./target/debug/sj check
./target/debug/superjam
```

`sj check` says whether the drum kit, the drummer grooves, the bass samples and the sound-code compiler are in
place. The first start makes a project called "First jam". Projects live in
`~/Library/Application Support/superjam/projects/`, one folder each (`First jam.sj`).

To install it as a Mac app, the way SuperBrick installs:

```sh
python3 tools/install.py --plugin   # /Applications/SuperJam.app, `superjam` and `sj` in ~/.local/bin,
                                    # and the opencode plugin added to ~/.config/opencode/opencode.jsonc
```

Then open SuperJam from Applications, Spotlight or Launchpad, or type `superjam`. The app carries its own
sound-code compiler, so it no longer needs this repository; it needs Node (`node` on the Mac) and the data
folder. Leave out `--plugin` to keep your opencode config as it is. Opening a project by double-clicking its
folder in Finder does not work yet; use the start page, **File > Open recent**, or `superjam "Name.sj"`.

SuperJam opens on its **start page**: your recent projects and the demo songs as cards. **Start jamming**
opens a new project at once (named for the day), so you can play straight away; **New project…** asks for a
name first. Right-click a card to rename a project (not the one that is open) or show it in Finder. Click the
SuperJam logo in the top bar to come back to the start page.

## The top bar

From the left, as in SuperBrick: the logo (start page), **File** (new project, open recent, export, Show in
Finder), **Undo** and **Redo** (Cmd+Z, Shift+Cmd+Z), back to the start, **Play/Pause** (Space), where the
playhead is, the tempo, **Listen**, **Keep** (K), **Sound**, **Panels**, **Layout** and **Theme**.

- **Panels**: close any panel with the x on its tab; bring it back from here.
- **Layout**: **Default**, **Jam** (the tape and ideas big) or **Song** (the timeline big).

## 2. Hear the practice drummer

Press **Play** (or Space). A real drummer's groove plays, with a stand-in guitar and keys. In the top bar:

- **Tempo**: drag the number to change the drummer's tempo.
- **Band plays** (Jam tab): the drummer's style (rock, funk, blues, and so on).

## 3. Plug in and listen

1. Open **Sound** in the top bar and choose what you hear SuperJam on and what your guitar or microphone comes
   in on. The sound card must run at 48000 Hz (Audio MIDI Setup).
2. Press **Listen**. The first time, macOS asks whether SuperJam may use the microphone. Listen stays on:
   the next time you open a project it is already listening, so you can just play.
3. Play. The stand-in guitar and keys go quiet and only the drummer stays.

With the laptop's own speakers and microphone, **Hear myself** stays off so nothing howls. With headphones or
an audio interface, switch it on to hear your guitar through the blocks.

The delay between the pick and the sound was not measured on a real instrument. If it feels late, say so: that
is the first thing to fix.

## 4. Keep what was good

Everything you play is remembered for ten minutes on the tape strip in the **Jam** tab. When something was
good, press **K**. SuperJam finds the last phrase, works out its tempo, key and chords, tightens the timing a
little, and turns it into **idea A**, looping with a drummer and a bass player.

- To keep a different stretch, drag across it on the tape first, then press K.
- **Keep as** chooses what it is: guitar, lead, bass made from your guitar, or voice.
- While an idea loops, K puts the next phrase **on top of it**. The Keep button always says where it will go.
  If the idea already has your guitar chords and you play a melody over it, the melody goes on top as a lead;
  new chords become a new idea. Undo, then K, keeps it the other way, and the small "Keep somewhere else"
  menu beside Keep keeps the next phrase the other way at once (Shift+K does too).
- Playing you did not keep is not lost when you close SuperJam or switch projects, or even if it quits
  suddenly: it is saved with the project a moment after each phrase and back on the tape next time you open it
  (the status line says so), so K or a drag still keeps it.
  On the tape it is marked "from last time".
- A part that plays more than once: click its second (or third) time on the Song timeline to loop that one;
  Move earlier/later then moves that copy, and the loop follows it. A part name cut short shows in full on hover.
- You can also drop a sound file (WAV, a voice memo, mp3, AIFF or FLAC) on the window. It becomes a new idea.

On the idea's card:

- **Chords**: click and type to correct them (`Em | C | G D | %`). Words without bar lines are one bar each;
  `%` repeats the bar before and `.` lets the chord before ring on. If a chord cannot be read nothing changes,
  and the text is selected so you can just type it again.
- **Drummer** and **Bass**: click another one. They change at once.
- **Tempo wrong?**: if the tempo was read wrongly, the other likely tempos are one click away. This happens
  most with a recording made without the drummer playing, so jam along with the drummer when you can.
- **Loop** on the card plays just that idea round and round; click it again to play on through. **Open** gives
  the idea its own tab.
- With three ideas or more, the Jam panel lists them one per line, with the chosen one's card beside the list.
  Click an idea's name to see its card; the list itself never moves.
- More chords than the idea has bars: only the first ones play, and the message says how to make it longer.
- Keeping never starts or switches the music by itself. Your first idea becomes the loop; later ones wait until
  you press **Loop** on their card.
- **Undo** (top left, or Cmd+Z) takes back changes one by one (up to 60), **Redo** brings them back; each says what it took back. The history is kept in the project, so Undo still works after you close it and come back. After a keep it also puts **Keep as** back, so pressing K again keeps the same phrase the same way.

## 5. Shape the drums

The **Drums** tab shows the looping idea's drums as a grid. Click a step to add or change a hit, search real
grooves in words ("half time shuffle"), use the one-click changes (Half time, Busier, Swing, ...), or switch
on **Tap a beat** and play it in with F (kick), J (snare) and H (hi-hat). Hits you add are played the way that
drummer plays, not like a machine.
When the panel is too narrow for every bar's steps to be big enough to click, the grid shows two bars at a
time ("Showing bars 1-2 / bars 3-4"); while playing it follows the playhead.

## 6. Bring in the agent

The agent is the AI you chat with in opencode or Claude Code. Connected to SuperJam it makes sounds, writes
parts and builds the song, and you keep or undo what it did.

- **opencode**: install the plugin in `opencode-superjam/` (steps in `opencode-superjam/docs/SETUP.md`). It adds
  a SuperJam panel beside the chat and connects the tools for you.
- **Claude Code or anything else that speaks MCP**: the **Agents** panel shows the command to add. Copy it.

Then ask in plain words. Things that work now:

- "Make the kick punchier." "Give the guitar a crunchy amp." "Make the snare fatter."
  The agent writes a **block**: one effect with one slider. It appears in the **Blocks** panel as a draft. Move
  the slider, switch **Hear** to **Without** to compare, then **Keep** or **Discard**.
- "Write a song from idea A: intro, verse, chorus, a bridge, and an ending."
  A banner says what changed. It warns when the agent's chords are in a key far from the rest of the song, and
  when new chords go under playing you recorded: then **Play your guitar again over the new chords** loops that
  part and your next K replaces the old take (Undo brings it back). **Hear it: Before |
  With the changes** plays the song as it was or as changed, from just before the first change, and the Song
  timeline shows the chords of the one you hear. Then **Keep song changes** or **Undo song changes**.
- "Make a bass line from my guitar take." "Read this recording and tell me the chords."
- "Match the guitar tone of this recording: /path/to/file.wav." This gets the family of a sound, not a clone.
- "Play the whole song from the bridge." "Stop." "Loop the chorus."
  The agent can press Play and Stop and move the playhead in the open window. The status line says when it did.

The agent cannot hear. It works from measurements and pictures of the sound, so you are the one who judges.

## 7. The song

The **Song** tab shows the whole song on a timeline: every part, the drums, bass, your takes. Each bar's chord is written under the part names.

- **Play** plays the song from the playhead. **Click a part's name** to loop just that part; click it again to
  play on through. Click below the names to move the playhead.
- **Pinch** to zoom in on the timeline, **swipe with two fingers** to move along it; **Fit** shows it all again.
- **M** and **S** on each row silence that instrument, or play only it.
- **Double-click a part's name** (or right-click it, **Open it**) to work on that part in its own panel under the
  song, as a subbuild works in SuperBrick. At the top: its length (2, 4, 8, 16 or any number of bars), its tempo
  and its chords. Below, one button per instrument in the part (Drums, Bass, Guitar, Keys, Lead, Your takes);
  **+ Add a part** adds one.
- Each instrument has a **Sound** (guitar, nylon guitar, electric piano, organ, synth lead, trumpet, flugelhorn,
  tenor or alto sax, ...), what it **Plays** (a pattern over the chords, or your own written notes; for the bass,
  "With the kick drum" or a style such as walking or bossa nova), and a **piano roll** of its notes:
  - drag a note to move it, drag its right edge to make it longer, double-click to add or remove one;
  - drag on an empty spot to select several, then drag them together; Delete removes them, the arrow keys move
    them (Shift: an octave), Alt turns off the snapping;
  - **type a chord name** (G6, Am7, Bb/D ...) and press Enter: its notes come in at the orange line, selected.
    Up and Down try other voicings. "G Em C D" puts in one chord per bar; with bar lines, "C | G Am | F" puts two
    chords in the second bar; `%` repeats a bar and `.` lets a chord ring on. Click an empty spot to move the line;
    typing a letter A to G over the roll starts a chord too. Typed chords also become the part's chords, so the
    bass and the other instruments follow them.
  Changing a note of a pattern writes that instrument out note by note; Undo goes back to the pattern.
- **A sound that is not in the list**: ask your agent in words ("make a soft, bell-like keys sound for the
  chorus"). It builds the sound and it appears at the top of each part's Sound list, marked "(new)". Pick it,
  listen, then **Keep this sound** or **Discard it** (the part goes back to its usual sound).
- **Tempo**: change a part's tempo at the top of its panel. Your recorded takes are stretched to fit without
  changing their pitch, from the untouched original, so going back to the old tempo gives exactly the old sound.
- **Right-click a part** to move it earlier or later, play it twice, take it out of the song, or add a part.
- **Export** writes a WAV into the project's `exports` folder.
- **Click one of your takes** on the timeline to change it: which bar it starts at, how long it plays, whether
  it repeats, how much of its start to skip, its level. You can also copy it to another part or take it off.
- **Play a part myself** (in a part's own tab) shows a part the agent wrote (bass, lead, keys or guitar) as a chord chart and tab.
  It can silence the built-in player while you play along, and then use your take in its place.

Every change in this tab can be taken back with **Undo** (top left, or Cmd+Z).

To play a recorded take again, click it on the Song timeline and press **Record it again**: the part loops,
you play, press K, and the new take replaces the old one (Undo brings the old one back). While it waits, an
orange strip under the top bar says so; **Cancel** (or Escape) stops waiting and keeps the old take.

### Songs to open first

Five songs the agent wrote can be added to the project list (the newest, "Tres Vozes", is a jazz bossa
where trumpet, guitar and tenor sax trade solos):

```bash
python3 tools/demo_projects.py
```

They are on the start page under "Songs to open first", and an empty project offers them too. They are also in
**File > Open recent**, as "Demo - ...". The one called
"Two Bars of Sunday (your takes)" is built around two of your own recordings. Nothing is overwritten if you
run the command twice.

With two or three ideas, **Give it a song shape** in the Song tab's top row plays them as a song: the first as a
verse, the second as a chorus (verse, chorus, verse, chorus), and a third as a bridge before the last chorus. Your
parts stay as they are; Undo puts the old order back.

Then finish it in the same row: "Add an intro or outro" puts 4 bars of the first part before
everything (an intro can be drums and bass only, or the whole band), or 4 bars of the last part after it whose
last two chords lead home (B7 then Em in E minor); your recorded playing stops before them so it does not clash. "Ending" picks how it ends (the last chord rings out, it fades
out, or it stops dead). Click a part's name and use "Name it" to call it intro, verse, chorus, bridge, solo or
outro (or your own word); an idea keeps its card in Jam under its new name. Undo takes back each of these.

When parts were kept on different days they may not match. The Song tab then says so under its title: a part
at another tempo gets a button that plays it at the song's tempo (recorded playing is stretched without
changing its pitch, and Undo puts it back exactly), and a part whose chords are not in the song's key is named, with a button that
moves it (band and recorded playing) by exactly the step that puts it in key. Keys that are the same notes or one
step apart (E minor and G major, C and G) count as matching. A part's key is always read from its chords (a riff
E5 | Am | B5 | E is in E minor), on the idea cards, in the keep line and on the Song tab.
The **Key** menu in the Song tab's header sets the key the song is in (until then it shows the key most of your
ideas share, with a question mark); every part is then judged against it. Choosing a key moves nothing.

If a part's chords end up in another key than the one you played it in (your agent wrote new chords, or Undo
brought an old take back), a red line says so on the Song tab and on the idea's card, with two ways out: **Go back
to the chords you played**, or **Play it again over these chords** (it loops the part; your next K replaces the
old take, and Undo brings it back).

## 8. The mix

The **Mixer** has one level for each instrument, plus **Drums** (the whole kit) and **Everything**, in dB: drag a
level, or click it and type a number. **M** silences
a row; **S** plays only that row. Every Mixer change says what it did, and Undo takes it back.
In a part's own panel, **Energy** sets how hard the band plays it: **Quiet** (softer drums with no crash, a
simpler bass), **Normal**, or **Big** (harder drums with a crash and a fill, a busier bass). The rest of the part (your recorded playing and
the keys, guitar or lead) comes up 2 dB with each step toward Big and goes down 2 dB toward Quiet, so a Big chorus
lifts as a whole. Make the chorus Big and the intro Quiet. One Undo takes it back.

In a part's own panel, **In every part** puts that part's drums, bass, guitar, keys or lead (its sound and how
it plays) in every other part of the song; each part keeps its own chords, and one Undo takes it back.

**Balance it for me** sets the instruments' levels against the drums in one step (one Undo puts them back).

## When something is wrong

- No sound: check **Sound**, and that the Mac's sound card is at 48000 Hz.
- "N dropouts" in red in the top bar: the computer could not keep up. Tell me how many blocks were on.
- A block that misbehaves is switched off by itself and says why on its card.
- Anything confusing in the first half hour is worth writing down. Three simulated first-time users went
  through the app overnight, and what they found is in `docs/reviews/fix-list.md`, but none of them could hear.
