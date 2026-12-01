// pad: a slow, wide pad of detuned saws whose lowpass breathes with a slow LFO.
// Controls a curve can move: cutoff (Hz), rate (filter LFO in Hz), detune (semitones), attack and release (seconds).
import("stdfaust.lib");
// Four poles: two state-variable lowpasses, the resonance on the second.
lp4(fc, q) = fi.svf.lp(fc, 0.54) : fi.svf.lp(fc, q);
freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
cutoff = hslider("cutoff", 3000, 40, 20000, 1) : si.smoo;
rate = hslider("rate", 0.15, 0, 10, 0.001) : si.smoo;
detune = hslider("detune", 0.15, 0, 1, 0.001) : si.smoo;
attack = hslider("attack", 0.6, 0.001, 4, 0.001);
release = hslider("release", 1.5, 0.01, 3, 0.001);
saw(d) = os.sawtooth(freq * pow(2, d / 12));
c = saw(0) * 0.9;
l = c + saw(0 - detune) + saw(detune * 0.42) + saw(0 - detune * 0.18) * 0.8 + saw(detune * 0.9) * 0.6;
r = c + saw(detune) + saw(0 - detune * 0.47) + saw(detune * 0.21) * 0.8 + saw(0 - detune * 0.86) * 0.6;
wob(p) = 1 + 0.3 * os.oscp(rate, p);
lp(p) = lp4(max(30, min(ma.SR * 0.45, cutoff * wob(p))), 0.9);
env = en.adsr(attack, 1, 0.85, release, gate);
amp = env * (0.3 + 0.7 * gain) * 0.06;
// Wide but not hollow: keep the sides a little under the middle so it holds up in mono.
ms(a, b) = (a + b) / 2 + (a - b) * 0.35, (a + b) / 2 - (a - b) * 0.35;
process = l, r : lp(0), lp(1.6) : ms : *(amp), *(amp);
