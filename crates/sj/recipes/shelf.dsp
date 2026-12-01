// words: eq shelf bass treble low end top end boost cut brighter darker warmer frequency
// how: a low or high shelf; the slider is its gain, -12 to +12 dB; Freq is where it is half way.
import("stdfaust.lib");
gain = hslider("gain", 0, -12, 12, 0.01) : si.smoo;
freq = hslider("freq", 200, 30, 16000, 1) : si.smoo;
kind = hslider("kind", 0, 0, 1, 1);
one(x) = x <: fi.svf.ls(freq, 0.70711, gain), fi.svf.hs(freq, 0.70711, gain) : select2(kind);
process = one, one;
