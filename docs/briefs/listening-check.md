# Brief: a stand-in ear for everything nobody has listened to yet

Repository `/Users/lev/code/superjam`. The owner is asleep and the laptop must stay silent: never play
sound, never open another application, no commits, edit nothing except `tools/exp/listen.py` (new),
`docs/listening-check.md` (new) and files under
`~/Library/Application Support/superjam/listen/check/`. Do not print or store any API key.

Overnight this project produced audio that no person has heard: three songs written by agents through the
app's tools, drums made to sound human by code, and three ways of turning a guitar into a bass. Before the
owner listens in the morning, find the gross problems a machine can find, and say how far the machine can
be trusted.

## Two instruments

1. A listening model: Gemini with audio input, reached the way `tools/exp/blind.py` does (read it; reuse
   its call). `docs/blind-results.md` documents its weaknesses: it reports differences between identical
   clips, hears distortion poorly, leans toward the second clip, and audio is merged to mono. Design
   around that: short clips (about 20 to 30 s), concrete questions, repeats, and above all CONTROL clips
   with planted faults so you can report how often it notices a fault that is really there and how often
   it invents one.
2. Measurements you compute yourself (Python with numpy, scipy and soundfile if present; otherwise write
   WAV reading by hand): clipping, loudness per section, spectrum balance against a pink-noise-like slope,
   low-end build-up (bass against kick), stereo width, silence gaps, level of each part.

## What to check

A. Songs: `~/Library/Application Support/superjam/songs/{rise,funk,bossa}/out/song.wav`, each with
   `notes.md` and a `session/` folder (`song.json` holds sections, chords and parts). For every section
   of every song: what the model hears (instruments, style, energy), whether anything sounds wrong
   (clashing notes, a part out of time, harsh or muddy sound, something too loud or missing, an abrupt
   join), and a 1 to 5 mark for "sounds like a band playing together" and "sounds finished". Controls:
   make broken copies of two excerpts (bass moved up a semitone using the song tools or by re-mixing
   exported parts, drums delayed by 120 ms, hard clipping, one channel missing) and unbroken repeats.
   `"$HOME/Library/Application Support/superjam/bin/sj-review" call export_song_wav ...` and
   `... call get_song '{}'` with `SJ_SESSION` set to a COPY of a song's session folder let you export
   single parts or sections (run `sj-review tools` for the list); never change the originals.
B. Human-feel drums: `~/Library/Application Support/superjam/testdata/human-drums/listen/` (eight trios:
   a real drummer's take, the same groove flat on the grid, and flat made human by code; key in
   `../answers/key.json`). Can the model tell which is the real take, and does it rate the code-made one
   nearer the real one than the flat one? Enough repeats and order shuffling for the numbers to mean
   something; report against chance.
C. Bass from guitar: `~/Library/Application Support/superjam/testdata/bass-from-guitar/listen/` (read its
   README). Which of the ways is most often taken for a real bass guitar, and what faults are heard.

## Deliver

`docs/listening-check.md` in plain words: first a five-line summary a tired person can act on (which
song to play first, what to expect, the three worst concrete faults with times in the song); then how
reliable the stand-in ear proved on the controls (numbers); then findings per song and section, drums,
bass; then a list of fixes worth making to the songs or the tools, most valuable first; then what a
machine could not judge. Separate what was measured, what the model said, and what you conclude.
Stop by 05:15 local time. Tell your parent when done:
`~/.claude/skills/opencode-subagents/oc.sh --tell "..."` (two sentences).
