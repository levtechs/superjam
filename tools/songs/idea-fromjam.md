This song does not start from nothing. It starts from a real person's jam: two rough electric guitar recordings
are in `session/recordings/` (`recordings/riff-1.wav` and `recordings/riff-2.wav`, about 26 seconds each, both
played to a click at 116 bpm in the same jam; the second may be a second layer played over the first, or another
idea). The person has ideas and can play, but cannot produce. Your job is to turn their jam into a finished rock
song in which **their playing is the heart of it**, with a band around it.

Read the guide topic "Recordings" (`./sj call get_guide '{"topic":"Recordings"}'`) before anything else. Then:

- `read_recording` both files with `known_bpm` 116 and look at the pictures. Work out what was played: the key,
  the chords bar by bar, where the phrases are, whether a recording is one line or chords.
- Keep the good phrases as takes with `keep_phrase` and place them in sections. At least three sections of the
  song must use the person's own takes, and the person's playing must stay clearly audible in them: check its
  level against the band in `render_song` and fix the balance if it is buried.
- Everything else is written to fit what the recordings actually play: the same key, chords that agree with the
  ones read from the recording (say in the notes where you were unsure of a chord), drums and bass that follow
  the rhythm of the playing. Sections without a take (for example a bridge or a breakdown) use parts you write
  in the same key and feel, so the song still sounds like one piece.
- If a single-line riff suits it, try `bass_from_take` so the bass doubles the person's riff, and say in the
  notes whether you kept it.
- Do not "fix" the person's playing by replacing it with a written part. Tightening is fine.
