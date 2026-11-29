// words: fat fatter thick dense body sustain squash smash parallel big full
// how: two level followers with the same attack and different release; where the slow one is above the quick
// one the hit is ringing out, and that part is turned up. Peaks stay, the body between them rises. No
// threshold, so it works at any level. The gain rises slowly and drops at once, so the front of the next hit
// is never turned up. (A compressor with makeup gain was tried first: its attack let the front of each hit
// through louder and made the sound sharper, not fatter.)
import("stdfaust.lib");
lift_db = hslider("lift_db", 0, 0, 18, 0.1);
release_s = hslider("release_s", 0.25, 0.08, 0.6, 0.001);
quick = abs : an.amp_follower_ar(0.0002, 0.02);
held = abs : an.amp_follower_ar(0.0002, release_s);
ring(x) = max(0, held(x) - quick(x)) / max(1e-5, held(x));
gain(x) = ring(x) : an.amp_follower_ar(0.006, 0.0002) : *(lift_db) : ba.db2linear;
process = _ <: _, gain : *;
