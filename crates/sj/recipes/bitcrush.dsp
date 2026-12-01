// words: bitcrush crush lofi lo-fi digital retro 8bit grit decimate chip
// how: coarse steps in level and a lower sample rate, blended with the dry sound.
import("stdfaust.lib");
mix = hslider("mix", 0, 0, 1, 0.001) : si.smoo;
bits = hslider("bits", 6, 2, 16, 0.1) : si.smoo;
rate = hslider("rate", 8000, 500, 48000, 1) : si.smoo;
steps = pow(2, bits - 1);
tick = (+(rate / ma.SR) : ma.frac) ~ _ <: _, mem : <;
crush = ba.sAndH(tick) : *(steps) : floor : +(0.5) : /(steps);
one(x) = x * (1 - mix) + mix * (x : crush);
process = one, one;
