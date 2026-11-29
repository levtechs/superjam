// words: echo delay slap slapback repeat bounce rockabilly
// how: a filtered delay line with feedback on a wet path.
import("stdfaust.lib");
mix = hslider("mix", 0, 0, 1, 0.001);
time_ms = hslider("time_ms", 110, 40, 500, 1);
feedback = hslider("feedback", 0.25, 0, 0.7, 0.01);
echo = (+ : de.fdelay(96000, time_ms * 0.001 * ma.SR) : fi.lowpass(1, 4500) : fi.highpass(1, 200)) ~ *(feedback);
process = _ <: _, (echo : *(mix)) :> _;
