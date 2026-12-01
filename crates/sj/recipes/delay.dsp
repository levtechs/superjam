// words: delay echo repeat dub feedback ping throw tail long echoes
// how: a stereo delay whose repeats get darker each time, on a wet path next to the dry sound.
import("stdfaust.lib");
mix = hslider("mix", 0, 0, 1, 0.001) : si.smoo;
time_ms = hslider("time_ms", 375, 20, 2000, 1) : si.smoo;
feedback = hslider("feedback", 0.4, 0, 0.9, 0.01) : si.smoo;
d(t) = de.fdelay(131072, t * 0.001 * ma.SR);
echo(t) = (+ : d(t) : fi.lowpass(1, 5000) : fi.highpass(1, 150)) ~ *(feedback);
side(t) = _ <: _, (echo(t) : *(mix)) :> _;
process = side(time_ms), side(time_ms * 1.01);
