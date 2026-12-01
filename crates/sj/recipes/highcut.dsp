// words: high cut low pass lowpass hiss harsh fizz dark soften top end eq slope
// how: a Butterworth low-pass; the slider brings the cut down from above hearing to the Freq option (-3 dB there at 1), 12, 24 or 48 dB per octave.
import("stdfaust.lib");
amount = hslider("amount", 0, 0, 1, 0.001) : si.smoo;
freq = hslider("freq", 16000, 1000, 20000, 1) : si.smoo;
slope = hslider("slope", 1, 0, 2, 1);
top = 0.45 * ma.SR;
fc = min(top, exp(log(top) * (1 - amount) + log(min(top, freq)) * amount));
b2 = fi.svf.lp(fc, 0.70711);
b4 = fi.svf.lp(fc, 0.54120) : fi.svf.lp(fc, 1.30656);
b8 = fi.svf.lp(fc, 0.50980) : fi.svf.lp(fc, 0.60134) : fi.svf.lp(fc, 0.89998) : fi.svf.lp(fc, 2.56292);
w = min(1, amount * 12);
one(x) = x * (1 - w) + w * (x <: b2, b4, b8 : select3(slope));
process = one, one;
