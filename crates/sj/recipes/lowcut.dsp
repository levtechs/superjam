// words: low cut high pass highpass rumble mud boom clean up thin sub kick vocal eq slope
// how: a Butterworth high-pass; the slider brings the cut up from below hearing to the Freq option (-3 dB there at 1), 12, 24 or 48 dB per octave.
import("stdfaust.lib");
amount = hslider("amount", 0, 0, 1, 0.001) : si.smoo;
freq = hslider("freq", 30, 20, 1000, 1) : si.smoo;
slope = hslider("slope", 1, 0, 2, 1);
fc = exp(log(5) * (1 - amount) + log(freq) * amount);
b2 = fi.svf.hp(fc, 0.70711);
b4 = fi.svf.hp(fc, 0.54120) : fi.svf.hp(fc, 1.30656);
b8 = fi.svf.hp(fc, 0.50980) : fi.svf.hp(fc, 0.60134) : fi.svf.hp(fc, 0.89998) : fi.svf.hp(fc, 2.56292);
w = min(1, amount * 12);
one(x) = x * (1 - w) + w * (x <: b2, b4, b8 : select3(slope));
process = one, one;
