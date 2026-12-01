// words: drive saturate dirt grit warm fuzz overdrive crunch thick distort
// how: pushes the sound into a soft curve that rounds the peaks and adds harmonics, blended with the dry sound.
import("stdfaust.lib");
amount = hslider("amount", 0, 0, 1, 0.001) : si.smoo;
tone = hslider("tone", 8000, 1000, 16000, 1) : si.smoo;
hard = hslider("hard", 0, 0, 1, 1);
g = 1 + amount * amount * 40;
soft(x) = ma.tanh(g * x) / ma.tanh(g);
clip(x) = max(-0.7, min(0.7, g * x + 0.15 * g * x * x)) / 0.7;
shape(x) = select2(hard, soft(x), clip(x)) : fi.dcblocker : fi.lowpass(2, tone);
trim = pow(g, -0.8);
one(x) = x * (1 - amount) + amount * trim * shape(x);
process = one, one;
