# New user, round 17: chords, made sounds, melody on top

**Would he turn tonight's ideas into a song with this?** Yes. A fresh project went to an exported song in
about 20 actions: two strummed ideas, a melody on top, typed keys chords, a sound change, a reorder and
Export. Each change answered in a fraction of a second, apart from the first Keep (1.7 s). Two of the
three main changes this round work and say so clearly: a single-note line goes on top as a lead, and
typed chords become the part's chords. The weak spot has moved earlier, to what gets kept. A 4-bar
phrase played over the loop comes back as a 5-bar idea with half-bar chord changes, or as power-chord
nonsense ("E5 . . A5 | B5 C5 E5 A5"). He would have to fix that before anything else.

SAW = seen on screen; GUESS = my reading. Pictures: `docs/reviews/new-user-17/`. Frozen runner, no sound.

## The five things that slow him down most

1. **A 4-bar phrase played over the loop is kept as 5 bars with garbled chords.** (SAW, 07, 20.) In two
   projects, every phrase played while an idea looped came back as "5 bars". A strum of the same chords
   as Idea A was kept as `Em | Em C . . | C G . . | G D . . | D`. A riff was kept as
   `E5 | E C5 | C G5 | D | %`. The single-note line that went in as a new idea (after Undo, K) was kept as
   `E5 . . A5 | B5 C5 E5 A5 | G5 A5 | D5 C5 E5 A5 | G5 D5`, which reads every note as a chord. The same
   strum on a stopped loop gave a clean `Em | Am | D | G` in 4 bars. The Song timeline then shows these
   labels on every bar. GUESS: the phrase is not lined up with the loop's bar lines. *Change:* when the
   loop is playing, cut the kept phrase on the loop's bars, and keep its length when it matches (4 bars
   in, 4 bars out). For a single-note line kept as an idea, show the chords the band will play
   (roots), not one "5" chord per note.
2. **The labels on Keep and Undo don't match what happens.** (SAW, 07.)
   - The small tag beside Keep said "on top of idea A" while new chords were played. K made a new idea C
     instead, which was right, but the tag had said otherwise.
   - Undo in a newly opened window went back past the open with "Undone: the last change to the song
     (from before you opened it)." That was the lead kept on top in the previous run, gone with one
     click (round 16 noted this too).
   - After a new idea from a melody, Idea A grew a "Tempo wrong? maybe 133 bpm 126 bpm" row that was
     not there before (07).

   *Change:* make the tag say "new idea or on top of idea A (chords: new idea; a melody: on top)", or
   update it from what is being played. Ask before Undo reaches back before the open.
3. **Typed chords sit on top of the old chord notes.** (SAW, 11, 13, 21.) After "+ Add a part > Keys"
   (held chords), typing "C G Am F" + Enter added the new chord notes (white, selected) while the earlier
   held notes (blue) stayed in the roll. The agent's view of the same part then read "comping held, 24
   written notes": six notes a bar for four triads. On the Song timeline the keys lane is a thick stack
   (13). *Change:* when typed chords cover whole bars of an untouched pattern, replace the pattern notes
   in those bars. Say "Replaced the keys' held chords with C G Am F."
4. **Ids and leftover lines are still in his face.** (SAW.)
   - Status after "+ Add a part > Keys": `"a": a keys part holds the chords.` After a sound change:
     `"a": the keys part is now played on organ.`
   - Agents panel: `wrote a part for "c"`. Sound list hint: `make a soft, bell-like keys sound for "a"` (14).
   - "Ask your agent for a sound, or add a block yourself." still shows as the status line whenever a
     project opens (08, 13, 20).
   - The drummer chip still reads "rock, sparse 4".

   The typed-chord message uses "Idea A" correctly, so the fix exists. *Change:* use the part's name
   everywhere, and clear the opening status line.
5. **A made sound is two decisions, and the panel doesn't name it.** (SAW, 13-18.)
   - The Agents panel says "made a new sound: pick it at the top of a part's Sound list to try it, then
     keep it", without the sound's name or the part it went on. The SONG DRAFT banner says only "idea A:
     different keys".
   - After "Keep this sound" ("Kept the sound "Glassy keys". It is in every part's Sound list now.") the
     SONG DRAFT banner with "Keep song changes / Undo song changes" stayed. It still stayed after
     "Discard it" on the other part (18).
   - GUESS: he will think Keep this sound already kept the change and leave the banner. Or he will press
     Undo song changes and lose the sound on the part he just kept.

   *Change:* name the sound in the Agents line and in the banner ("idea A: keys now play your new sound
   Glassy keys"). When he keeps or discards the sound, say what happens to the song draft, or settle
   that part of the draft at the same time.

Smaller points:
- Double-click on a part's name opens it, but also starts the loop, and the status line talks only about
  the loop ("Looping idea A. Click its name again to play on through.") (09). With the SONG DRAFT banner
  shown, everything moves down 32 points. A double-click aimed by habit at the old spot does nothing (SAW).
- The chords are still behind the closed "From your playing: chords, drummer, bass and tempo". The roll's
  bar labels ("1 C  2 G  3 Am  4 F") now show them, which is most of what he needs (11).
- Typing a chord letter over the roll after clicking an empty spot still does nothing (22). Clicking a
  note shows a neat "D4 · bar 3, beat 1" hint (21).
- "Discarded the sound "Warm pad"." doesn't say idea C's keys went back to Electric piano (18). Export
  says 0:30 while the header says 0:24 (24), the same open point as round 16.

## Round 16's top items

| Item | Now |
|---|---|
| 1. Double-click on a part's name doesn't open it | FIXED (09), and the hint above the timeline says so. It also starts the loop (smaller points). |
| 2. Typed chords and chord names disagree | FIXED (also "Em C G D" in the evening): bar labels, Song timeline and bass all switch. "Idea A: C G Am F put in on the keys. The part's chords are now C \| G \| Am \| F, and the band follows them." (11). The new notes are stacked on the old ones (item 3). |
| 3. Adding an instrument doesn't show it | FIXED: the panel switches to "Keys · Electric piano" (10). The status line uses `"a"`. |
| 4. Roll ignores what a guitarist tries first | NOT FIXED for a typed letter (22). The short-note grab and the double-click note length were not rechecked. |
| 5. Chords hidden; stale status line; "Looping Idea A"; "rock, sparse 4" | PARTLY: the roll labels show the chords and the top bar now says "Looping idea A". The stale line and "rock, sparse 4" remain. |

## Melody over chords (Sunday night, then Late idea)

- Strum, K: "New idea A: kept 4 bars at 100 bpm in G major." Loop on, `play line`, K: "Added on top of
  idea A: 4 bars of lead. It was a single-note line, so it went on top as a lead. Meant a new idea? Press
  Undo, then K." The card gets "On top, 1 lead 4 bars Take off" (04). That is exactly what he expects.
- Undo: "Undone: the lead you just kept. K now keeps it as a new idea." K: "New idea B … It is a
  single-note line, so the band follows its root notes." Both clear, but the idea is 5 bars with a chord
  per note (item 1).
- New chords over the loop: "New idea C: kept 5 bars …" (07). Lands where expected; long messages.

## A made sound

`create_instrument` (FM keys "Glassy keys", and a "Warm pad"), then `set_part` on idea A and idea C. The
window showed the SONG DRAFT banner and two Agents lines (13). The part's Sound row read "Glassy keys
(new)" with an orange "Keep this sound" and "Discard it" beside it. The Sound list puts both new sounds at
the top, marked "(new)", with a hint at the bottom (14). The hints say "It is new. Keep it and it stays in
this project's Sound lists." (15) and "Throws the new sound away; this part goes back to its usual sound."
(17). Both are clear. Keep and Discard did what they said (16, 18). What is new and what Keep does is
clear in the part panel. It is not clear from the banner or the Agents panel (item 5).

## Every timed click

| Action | Time |
|---|---|
| New project > Create | 115 ms |
| Listen | 15 ms |
| Keep (first idea, button) | 1663 ms |
| Undo (lead kept on top) | 26 ms |
| Undo (fresh window, reached before the open) | 45 ms |
| + Add a part > Keys (two projects) | 221 ms / 186 ms |
| Keep this sound | 26 ms |
| Discard it | 240 ms |
| Sound > Organ | 207 ms |
| Back to the song | 4 ms |
| Export | 313 ms |

Not timed (the runner times single clicks only): K by key, typed chords, double-click, part drag. Each
had its status line by the next script step (under about 1 s).

## Not checked

Sound itself; real guitar input (the stand-in player may cause the 5-bar phrases); Cmd+Z; whether Undo
brings a discarded sound back; what "Undo song changes" does to a sound he has already kept.
