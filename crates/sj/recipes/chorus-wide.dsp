// words: wide wider chorus shimmer lush stereo spread thicken double
// how: each side gets a slowly moving short delay with a different phase, added to the dry sound.
import("stdfaust.lib");
depth = hslider("depth", 0, 0, 1, 0.001);
rate_hz = hslider("rate_hz", 0.6, 0.1, 3, 0.01);
voice(ph) = de.fdelay(4096, (0.012 + 0.004 * os.oscp(rate_hz, ph)) * ma.SR);
side(ph) = _ <: _, (voice(ph) : *(depth * 0.7)) :> _;
process = side(0), side(ma.PI / 2);
