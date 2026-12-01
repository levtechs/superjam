// words: eq bell peak boost cut notch presence honk box mud ring resonance frequency
// how: one peaking band; the slider is its gain, -12 to +12 dB, at the Freq option with width Q.
import("stdfaust.lib");
gain = hslider("gain", 0, -12, 12, 0.01) : si.smoo;
freq = hslider("freq", 1000, 30, 16000, 1) : si.smoo;
q = hslider("q", 1, 0.3, 8, 0.01) : si.smoo;
one = fi.svf.bell(freq, q, gain);
process = one, one;
