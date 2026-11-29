# New-user review: first minutes and jamming (parts A and B)

Reviewer role: a guitarist with some theory, no DAW experience, impatient, has not read a manual.
Pictures are in `docs/reviews/new-user-jam/`, and the scripts that made them are in `docs/reviews/new-user-jam/scripts/`.
I could not hear anything, so everything below is about what can be seen and clicked.

## 1. Verdict

The first minute works better than in most music software. One button ("Listen") plus one key (K) turns playing
into a kept idea with a drummer and a bass player, and the app tells him the key and chords it heard. After half an hour,
though, he would probably not trust it. The window often shows what happened one click ago, ideas move around under
the mouse, and "Discard" deletes a whole idea at once with no way back. The one thing most likely to make him quit
is losing or mixing up his ideas. The cause is the combination of no undo, cards that jump around, and buttons that act
on whatever card now sits where he clicked.

## 2. Problems, worst first

### 1. BLOCKER: "Discard" deletes a whole idea at once with no undo, and there is no undo anywhere
- **Did:** with three ideas on screen, clicked "Discard" on one card.
- **Saw:** the idea disappeared at once. The status line said "Removed section 'b' and took it out of the order
  (song version 5)." The music jumped back to the 117 bpm "practice loop", not to one of his remaining ideas
  (`b8-discard.png`). The runner also has no undo key (Cmd+Z and Ctrl+Z were refused), and I found no Undo button.
- **Expected:** either a "Sure?" prompt or an "Undo" link in the status line, and the loop to stay on one of his ideas.
- **Why it matters:** this is the only way to get rid of anything, and it is permanent. One wrong click (see problem 3)
  throws away a riff he may not be able to play again.
- **Fix:** after a discard, show "Idea B discarded. **Undo**" for about 10 seconds, and support Cmd+Z for the last
  jam action. After a discard, loop the nearest remaining idea instead of the practice loop.

### 2. BLOCKER: the window (and the app) is often one step behind what he just did
- **Saw:**
  - After "Play the whole song", the status line said "Playing the whole song through the blocks.", but six seconds
    later the top bar still said "Playing: idea A · 70 bpm · 4 bars" (`lagtest.png`). Earlier it still said
    "Playing: practice loop · 117 bpm" with no playhead on the song (`b10-whole-song.png`). The whole song only
    appeared after the *next* click. At that point the status line described something else ("The loop is now:
    section 'a'…") while the top bar said "Playing: the whole song" (`b10-click-section.png`).
  - After clicking the "Tempo wrong? 70 bpm" fix, the status line confirmed it, but the idea card and top bar kept
    saying "8 bars · 140 bpm" with the old chords (`b7-tempo-fixed.png`). They updated only after the next action
    (`b7-drag-tape.png`).
  - After keeping a bass part, the card said "2 takes: guitar, guitar", which left out the bass he had just added
    (`b3-bass-from-guitar.png`). On a later run it said "5 takes: guitar, guitar, bass, guitar, guitar".
- **Separating seen from guessed:** the runner's own state readout agreed with the stale top bar (it said "idea/section a"
  after "Play the whole song"). So this looks like a real delay in the app, not just a slow redraw. I cannot hear
  whether the music changed on time.
- **Why it matters:** he cannot trust what the screen says, so he will click things twice. Each extra click changes
  something else.
- **Fix:** apply and redraw every jam action right away. If an action really takes time, show "working…" on the
  button that started it until it is finished.

### 3. BLOCKER: idea cards jump to new places, and the third card is cut off
- **Did:** kept a third idea, then went to click "Loop it" on idea A where it had been.
- **Saw:** each new idea goes in on the left and pushes the older ones right, so the spot where idea A had been now
  held idea B. That click looped B ("The loop is now: section 'b' of song 'Jam' (4 bars at 69.97219152578965 bpm).
  Blocks are measured and checked against it…"). The next click at the same spot discarded B (`b8-loop-it-A.png` →
  `b8-discard.png`). With three ideas, the rightmost card runs off the window, and its Discard button reads "Disca"
  (`b8-loop-it-A.png`).
- **Why it matters:** fast hands plus moving targets means deleting the wrong idea, and with problem 1 that cannot be
  undone. Ideas beyond the third cannot be reached at all.
- **Fix:** add new ideas at the end (A, B, C left to right) and never reorder them. Wrap the cards to a new row or
  let them scroll sideways instead of cutting them off.

### 4. CONFUSING: whether K makes a new idea or adds to the current one depends on a hidden rule
- **Saw:** while an idea was looping, K said "Added on top of idea A: 4 bars of guitar." After pressing Stop, the next
  K made a new "Idea B" instead (`b6-stopped-keep.png`). Nothing on screen explains this. K also starts playback by
  itself.
- **Expected:** a clear choice, such as "Keep as new idea" and "Add to idea A".
- **Fix:** show the target next to the Keep button, for example "Keep (K) → adds to Idea A" or "→ new idea", and offer
  the other choice with Shift+K or a second small button.

### 5. CONFUSING: once a part is added on top, it cannot be removed on its own
- **Saw:** after a few overdubs, the card shows only a small gray line, "5 takes: guitar, guitar, bass, guitar, guitar"
  (`b4-k-after-silence.png`). There is no list of takes and no way to mute or delete one. The only remove button
  throws away the whole idea.
- **Why it matters:** he will record a bad overdub within minutes. His only way out is to destroy the good part too.
- **Fix:** list each take as its own row inside the card (for example "Guitar 2 · 4 bars"), each with mute and ×.

### 6. CONFUSING: it keeps bad or mismatched playing without saying anything
- **Saw:**
  - Very sloppy playing (60 ms timing wobble, 30% wrong notes) was kept with the normal message "Added on top of idea A:
    4 bars of guitar."
  - A phrase played at 90 bpm over a 117 bpm idea was kept as "Added on top of idea A: 5 bars of guitar." The 4-bar
    idea now holds a 5-bar take, and nothing warned about it.
  - With "Bass, from my guitar", he played 4 bars, but the message said "2 bars of bass … (12 notes read)", with no
    reason why half was dropped (`b3-bass-from-guitar.png`).
- **Fix:** when a take does not match the idea's tempo or length, say so and offer a choice: "This was about 90 bpm;
  the idea is 117. Keep anyway / Make a new idea". When part of a phrase is dropped, say which bars were kept.

### 7. CONFUSING: the chords and tempo it reads can be wrong, and it does not flag them
- **Saw:** the same simple arpeggio at 70 bpm, kept while stopped, came back as "8 bars at 140 bpm … Em | B Em | C | C C5
  | G | D5 G5 | D | D D5" (`b6-stopped-keep.png`). It used chord names like "C5" and "D5" that he may not know.
  The "Tempo wrong?" buttons are a good idea, but they offer odd pairs such as "140 bpm / 146 bpm" and "70 bpm /
  147 bpm". The second choice looks like noise. After fixing the tempo, the drummer choices on that card also changed
  ("rock 3/rock 4" became "hiphop 3/funk 4").
- **Fix:** offer only half and double, in words he understands (for a 140 bpm guess: "Feels half as fast? 70 bpm / twice as fast? 280 bpm"). Use plain chord names, or explain "5"
  as "power chord" in a tooltip. Keep the drummer choices the same after a tempo fix.

### 8. CONFUSING: marking a stretch on the tape sometimes says nothing was there
- **Did:** played sparse single notes, dragged across the tape over clearly visible notes, then pressed K.
- **Saw:** the mark and a "Clear mark" button appeared over several visible notes (`b7-drag-tape.png`). K replied in red:
  "Not kept: nothing was played in that stretch." (`b7-keep-marked.png`). The same drag over strummed chords worked
  ("Kept 3 bars…").
- **Guess:** quiet single notes are not counted as "playing", or the mark moves with the scrolling tape.
- **Fix:** if the tape shows notes inside the mark, keep them. If the mark must be fixed in time, make it scroll
  along with the tape.

### 9. CONFUSING: the status line and the Song panel use the program's own words
- **Saw:** "Drums for 'a' set (song version 2).", "Bass for 'a': style root8 (song version 3).", "Section 'a': chords
  (song version 5).", "4 bars at 69.97219152578965 bpm", "Blocks are measured and checked against it"
  (`b2-chord-fixed.png`, `b10-click-section.png`). The Song panel labels the parts "a", "c" and "your take t1" while
  the Jam panel calls them "Idea A" and "Idea C" (`b9-song-tab.png`).
- **Fix:** use one name everywhere ("Idea A"), round tempos ("70 bpm"), and write messages like "Idea A: drummer is now
  funk 4" and "Idea A: bass now plays steady eighths". Drop "song version N" and "root8".

### 10. CONFUSING: the Agents panel fills up with the window's own internal steps, and the connect instructions disappear
- **Saw:** before anything is kept, the Agents panel explains how to connect an agent ("sj mcp", Copy). After the first
  keep, with no agent connected, those instructions are replaced by a log: "window get song events", "you set song
  loop", "you set section", repeated many times (`b1-kept.png`, `b2-chord-fixed.png`).
- **Why it matters:** he thinks an agent is doing things, and he loses the instructions for connecting one.
- **Fix:** don't log the window's own refreshes. Write his own actions in plain words, or not at all. Keep the
  "connect an agent" help visible until an agent has actually connected.

### 11. CONFUSING: the first screen does not say what the music playing is, or how to change the tempo
- **Saw:** the top bar says "Playing: practice loop" and "117 bpm · 4 bars". Neither has a hint, and the tempo cannot
  be clicked (`a3-hover-bpm.png`). The Loop tab shows an unlabeled waveform (`a4-loop-tab.png`). Before he has played
  anything, the mixer already lists "Guitar" and "Keys" (`a1-start.png`).
- **Expected:** "Practice loop: a ready-made beat to play along with. Keep a phrase and it becomes your own idea."
  He also expects a way to slow it down before he starts.
- **Fix:** add that hint to "Playing: practice loop", and make the tempo clickable on the practice loop (+/− or type
  a number).

### 12. CONFUSING: no sign that the app hears his guitar, and no input choice
- **Saw:** the Listen hint is good ("Hears your instrument … macOS asks for microphone permission the first time. Use
  headphones.", `a2-hover-listen.png`). But there is no place to pick the guitar input or the microphone. The small bar
  next to Listen stayed empty while the stand-in player was playing (`a2-listening.png`, `b1-after-playing.png`).
- **Guess:** that bar may be an input meter that the stand-in player does not feed. With a real guitar it may move.
- **Fix:** label the bar ("Input") and show a visible input picker the first time Listen is switched on.

### 13. POLISH
- After a restart, the idea card says "looping" and the top bar says "Playing: idea A" while nothing is playing
  (`b2-chord-fixed.png`). It should say "stopped" or "ready".
- The "Keep as" menu stays on "Bass, from my guitar" after use, so the next guitar phrase will also become bass. Show
  the choice in color, or reset it to Guitar after each keep.
- The button order changes between ideas (Bass: "Root and fifth, Steady eighths, Half-time" on one card; "Half-time,
  Root and fifth, Steady eighths" on another, `b6-stopped-keep.png`). Keep it fixed.
- Pressing K after a few seconds of silence while an idea is looping does nothing and says nothing; the old message
  stays (`b4-k-after-silence.png`). Say "Nothing new since the last keep."
- "0% load", "dB", "M" and "S" have no explanations in his words. At least give M and S hints ("Mute", "Solo: hear
  only this").
- The tape gets much shorter as soon as the first idea is kept (`b1-after-playing.png` → `b1-kept.png`), which looks
  like something broke.

## 3. What worked well and should not be changed

- **Listen + K.** Switch on Listen, play, press K, and you get an idea with a drummer and a bass player. It is fast,
  needs no setup, and is exactly what he wants (`b1-kept.png`).
- **The first keep message.** "Kept 4 bars at 117 bpm in G major: Em | Am | D | G. Timing tightened by 12 ms…",
  together with "key is a guess", tells him what it heard and admits doubt.
- **Fixing a chord.** Click the chord line, change one chord, press Enter. It just works.
- **Drummer and bass as plain one-click choices** on the idea card ("rock 1", "funk 4", "Root and fifth", "Steady
  eighths", "none").
- **Pressing K with nothing played** gives a clear red message: "Nothing to keep yet. Switch on Listen and play
  something." (`a3-keep-nothing.png`).
- **Empty-state texts** say what to do next: "The tape is empty", "No song yet. Keep an idea in Jam, or ask your agent
  to write one." (`a4-song-tab.png`), and the "No blocks yet" explanation.
- **Hints on Listen and Keep.** "Keeps the last phrase you played. Drag on the tape to mark another stretch." is
  exactly the right length.
- **The "Tempo wrong?" buttons** as an idea (the offered values need fixing, see problem 7).
- **The Song panel**: lanes for drums, bass and guitar, "Play the whole song", and "Click a section to loop it."
  (`b9-song-tab.png`).

## 4. Things I could not test, and why

- **Anything about sound:** whether the drummer and bass fit, whether "Tighten timing" sounds natural, how "bass from
  my guitar" sounds, whether a 90 bpm take over a 117 bpm idea sounds broken, whether the whole song plays in order,
  and how loud things are.
- **A real guitar or microphone:** the stand-in player replaces the instrument, so I could not test the macOS
  permission prompt, choosing an input, latency, or whether the meter next to Listen moves.
- **Undo by keyboard:** the runner does not accept Cmd+Z or Ctrl+Z, so I could not test whether the app supports undo.
  I found no Undo button on screen.
- **Dragging panel tabs** and resizing panels. I left this to the part C reviewer.
- **The "Without" / "With blocks" switch**, which only matters once blocks exist (part C).
- **What a restart keeps:** the three-minute tape memory was empty after each restart of the runner. That is probably
  expected, but I could not tell whether the real app keeps it while it stays open.
