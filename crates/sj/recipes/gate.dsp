// words: gate trance chop stutter pulse rhythmic cut sidechain pump choppy
// how: switches the sound on and off in steps of a set length, with short fades so it does not click.
import("stdfaust.lib");
depth = hslider("depth", 0, 0, 1, 0.001) : si.smoo;
step_ms = hslider("step_ms", 125, 20, 1000, 1);
duty = hslider("duty", 0.5, 0.1, 0.9, 0.01);
ph = (+(1 / (step_ms * 0.001 * ma.SR)) : ma.frac) ~ _;
open = (ph < duty) : si.smooth(ba.tau2pole(0.002));
g = 1 - depth * (1 - open);
process = *(g), *(g);
