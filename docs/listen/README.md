# Blind listening test (about ten minutes)

The clips are in `~/Library/Application Support/superjam/listen/blind/` (made by `python3 tools/exp/blind.py sheet reliability`).

There are 25 numbered pairs, one for each block the `reliability` run installed (p01 kick-punch is bipolar, so it
has an "up" pair and a "down" pair). Every pair is the same 8-second loop of one instrument played solo: one clip
has the block's slider at 0, the other at +100% (or, for the "down" pair, 0 against -100%). The order is random and
the files carry no labels.

1. Open `questions.md` there. For each number, play `NN_A.wav` and then `NN_B.wav`, as often as you like.
2. Write A or B for the clip that has more of the quality in the "which is ..." column, or `=` if you cannot hear a
   difference.
3. Only then open `answer-key.md` (`answer-key.json` holds the same key for scripts). The "more" column gives the
   clip that should have more of the quality.

The clips in each pair are matched in loudness (BS.1770 integrated, within 0.01 LU), so "louder" should not be the
cue. Use headphones or good speakers at a moderate level. Some solo clips sit below -20 LUFS because of a -1 dBFS
peak ceiling. You can turn them up; both clips in a pair are at the same level.

To score yourself, count the pairs you got right. In the published training-free method (Text2FX), listeners rated
45-53% of changes in the intended direction. `docs/blind-results.md` gives the listening model's score on the same
pairs.
