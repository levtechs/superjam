// words: air airy crisp crispy shiny sparkle sizzle exciter top bright
// how: the top of the sound is driven into a soft clipper to make new harmonics above it, and those are added.
import("stdfaust.lib");
amount = hslider("amount", 0, 0, 1, 0.001);
freq_hz = hslider("freq_hz", 5000, 2500, 9000, 1);
ex = fi.highpass(2, freq_hz) : *(6) : ma.tanh : fi.highpass(2, freq_hz);
process = _ <: _, (ex : *(amount * 0.5)) :> _;
