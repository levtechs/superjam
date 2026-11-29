# New-user review, round 10: a short last check of the final build

**Ready at 8:30? Yes.** All four round-9 fixes (E1 to E4) work. The fifteen-minute evening went from start to
finish with no stop, and nothing got worse.

I played the guitarist from `docs/briefs/new-user-review.md`, following `docs/briefs/new-user-review-10.md` and
`-8.md`, with the frozen runner `drive-review` (refreshed 07:24). I used three scratch project folders:

- **Part 1, steps 1 to 3:** one empty folder.
- **Part 1, step 4:** one folder filled by `tools/demo_projects.py`.
- **Part 2:** a new empty folder.

Pictures are in `docs/reviews/new-user-10/`. Quotes are copied from the transcript or read off the pictures. I
heard nothing. Work ran 07:25 to 07:30. No step was skipped.

## Part 1: the round-9 fixes

| Row | What I checked | State | What I saw |
|---|---|---|---|
| E1 | Lead on top, then Undo, then K | FIXED | K gave *"Added on top of idea A: 4 bars of lead. "Keep as" is back on Guitar."* Undo gave *"Undone: the lead you just kept. "Keep as" is on Lead again."* (`01-undo-lead.png`). The next K gave the same lead-on-top line, and the card shows "On top, 1 lead": no second guitar (`02-lead-again.png`). |
| E1 | Second idea ("as a new idea"), then Undo, then K | FIXED | "as a new idea" gave *"New idea B: kept 4 bars at 117 bpm in A major: E \| A \| D \| G."* After Undo (*"Undone: the new idea B."*), the orange button reads "Keep as new idea (K)" (`03-undo-second.png`). K then made idea B again (`04-second-again.png`). |
| E2 | Agent's new part with drums and bass but no guitar or keys | FIXED | The draft bar reads *"new part "chorus": 4 bars at 117 bpm with drums and bass; nobody plays its chords yet (ask for a guitar or keys part, or play it yourself) · the parts now play in this order: idea A, idea B, chorus"* (`07-song-draft-bass.png`). Before the bass arrived it said *"with drums, but no bass; nobody plays ..."*. |
| E3 | Note line on the idea card | FIXED | *"timing tidied a little · key is a guess"* (`04-second-again.png`). |
| E3 | Export status line | FIXED | *"The song is saved as "First jam.wav". "Show the file" opens its folder."* A "Show the file" button sits beside Export (`17-export.png`). |
| E3 | Add block, then Guitar | FIXED | Each entry has a plain line under its name, for example Juice: *"Thickens the sound the way old tape does: denser, a little rounder on top, a little fuller below."* "Bass" is now *"Bass from guitar"* (`09-add-guitar.png`). The menu header *"Which sound should it change?"* reads well. |
| E4 | Song tab on Rise | FIXED | Each part shows its chords under its name: intro *"Em C D Em C D"*, bridge *"Am C Am B Am C Am B"*. They are small, but the whole 2:00 song reads at a glance (`10-rise-song.png`). |

Small things I noticed in Part 1 (minor, not blockers):

- **Rise's last part label.** On Rise's timeline the last part shows only *"outro"*, with no "8 bars", because the
  part runs into the right edge (`10-rise-song.png`). (POLISH)
- **A failed agent call.** I first sent an agent bass call with a style name that does not exist. The status
  line said *"Something your agent tried did not work (changed the bass of "chorus"). Nothing was changed by
  it; ..."* The words in brackets describe a change that did not happen. "(tried to change the bass of
  "chorus")" would read better. The Agents panel said it well: *"1 try did not work (nothing was changed by
  it). Show it"*. (POLISH)
- **Rise's names and history.** Rise's part names "drumsin" and "bassin" look like typos to a guitarist, and its
  Agents panel opens with *"1 try did not work"* from the demo's history. Both come from how the demo was made,
  not from the window. (POLISH)

## Part 2: fifteen minutes, start to finish (new folder)

These steps went through with no stop:

1. Set the practice drummer to funk: *"The practice drummer now plays funk."*
2. Set the tempo to 100: *"The practice drummer now plays at 100 bpm."*
3. Listened, played and pressed K: *"New idea A: kept 4 bars at 100 bpm in G major: Em | Am | D | G."*
   (`12-idea.png`).
4. Kept a lead on top: *"Added on top of idea A: 4 bars of lead."*
5. The agent made a Crunch Amp: *"Your agent made "Crunch Amp" for the guitar. It is a draft in Blocks: try
   the slider, then Keep or Discard."* Keep gave *"Kept Crunch Amp."* (`14-agent-block.png`).
6. The agent made a song draft: a chorus with drums and bass. The draft bar named the missing chord part
   (`15-song-draft.png`). "Keep song changes" gave *"Kept the song changes."* (`16-kept.png`).
7. Export gave the plain line above (`17-export.png`).
8. Reopened: idea A, the lead, the funk band, Crunch Amp, the song order "1. Idea A  2. chorus" and the Agents
   history were all still there (`18-reopen.png`, `19-reopen-song.png`).

The only thing that might make him wonder: the kept song's chorus has no guitar, so it plays drums and bass
only. The window told him so in the draft bar before he kept it, and the fix list already covers this.

## Anything that got worse

Nothing got worse since round 9.
