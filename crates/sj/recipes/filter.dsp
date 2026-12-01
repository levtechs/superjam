// words: filter sweep cutoff lowpass highpass bandpass resonance dark thin muffled opening build drop
// how: a steep two-stage filter; the slider moves the cutoff from fully open to the Cutoff option.
import("stdfaust.lib");
amount = hslider("amount", 0, 0, 1, 0.001) : si.smoo;
cutoff = hslider("cutoff", 800, 20, 20000, 1) : si.smoo;
res = hslider("resonance", 0.3, 0, 1, 0.01) : si.smoo;
mode = hslider("mode", 0, 0, 2, 1);
lnc = log(max(20, min(20000, cutoff)));
fc(open) = exp(log(open) * (1 - amount) + lnc * amount) : max(20) : min(20000);
q = 0.707 + amount * res * 9;
lp = fi.svf.lp(fc(20000), 0.54) : fi.svf.lp(fc(20000), q);
hp = fi.svf.hp(fc(20), 0.54) : fi.svf.hp(fc(20), q);
bp(x) = x * (1 - amount) + amount * (x : fi.svf.bp(exp(lnc), 0.8 + res * 6) : *(1.4));
w = min(1, amount * 12);
one(x) = x * (1 - w) + w * (x <: lp, hp, bp : select3(mode));
process = one, one;
