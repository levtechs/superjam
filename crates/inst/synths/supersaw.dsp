// supersaw: seven detuned saws spread across left and right, a sine an octave down, a lowpass that opens on each note.
// Controls a curve can move: cutoff (Hz), detune (semitones of spread), resonance.
import("stdfaust.lib");
// Four poles: two state-variable lowpasses, the resonance on the second.
lp4(fc, q) = fi.svf.lp(fc, 0.54) : fi.svf.lp(fc, q);
freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
cutoff = hslider("cutoff", 9000, 40, 20000, 1) : si.smoo;
detune = hslider("detune", 0.22, 0, 1, 0.001) : si.smoo;
resonance = hslider("resonance", 0.8, 0.5, 8, 0.01) : si.smoo;
N = 7;
off(i) = ba.take(i + 1, (-1, -0.58, -0.21, 0, 0.19, 0.55, 0.97));
pan(i) = ba.take(i + 1, (-0.95, 0.7, -0.4, 0, 0.45, -0.75, 0.9));
saw(i) = os.sawtooth(freq * pow(2, detune * off(i) / 12));
side(s) = sum(i, N, saw(i) * sqrt(0.5 * (1 + s * pan(i))));
sub = os.osc(freq * 0.5) * 0.6;
env = en.adsr(0.004, 0.4, 0.8, 0.3, gate);
fenv = en.adsr(0.002, 0.35, 0.0, 0.3, gate);
fc = max(30, min(ma.SR * 0.45, cutoff * (1 + 1.2 * fenv * gain)));
lp = lp4(fc, resonance);
amp = env * (0.35 + 0.65 * gain) * 0.06;
process = side(-1) + sub, side(1) + sub : lp, lp : *(amp), *(amp);
