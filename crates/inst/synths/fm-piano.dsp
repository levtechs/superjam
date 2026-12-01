// fm-piano: a glassy electric piano (two-operator FM with a metal tine), with an optional auto-pan.
// Controls a curve can move: cutoff (Hz), bright (0-1, how hard the tine and bell ring), rate (auto-pan in Hz, 0 is still).
import("stdfaust.lib");
freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
cutoff = hslider("cutoff", 9000, 40, 20000, 1) : si.smoo;
bright = hslider("bright", 0.5, 0, 1, 0.01) : si.smoo;
rate = hslider("rate", 0, 0, 12, 0.01) : si.smoo;
amp = en.adsre(0.002, 3.5, 0.0, 0.35, gate);
index = en.adsre(0.001, 0.7, 0.15, 0.35, gate) * (0.4 + (1 + 3 * bright) * gain);
body = os.osc(freq + index * freq * os.osc(freq));
tine = os.osc(freq * 7.0) * en.adsre(0.001, 0.08, 0.0, 0.05, gate) * (0.08 + 0.25 * bright) * gain;
x = (body + tine) * amp * (0.3 + 0.7 * gain) * 0.3 : fi.svf.lp(max(30, min(ma.SR * 0.45, cutoff)), 0.707);
p = os.osc(rate) * 0.45 * (rate > 0);
process = x <: *(sqrt(0.5 - p * 0.5) * 1.41), *(sqrt(0.5 + p * 0.5) * 1.41);
