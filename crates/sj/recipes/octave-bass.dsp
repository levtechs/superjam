// words: bass octave down sub guitar-to-bass low bassify
// how: shifts the sound down one octave, removes the top and adds low weight; mix replaces the guitar with it.
// Works on single notes. Chords turn to mud: the human should play one note at a time.
import("stdfaust.lib");
mix = hslider("mix", 0, 0, 1, 0.001);
oct = ef.transpose(2048, 256, 0 - 12) : fi.lowpass(4, 900) : fi.low_shelf(4, 120);
process = _ <: *(1 - mix), (oct : *(mix * 1.6)) :> _;
