// words: glue glued compress compressor compression bus tame even level control pump together
// how: one stereo compressor whose ratio rises from 1 (no compression) with the slider. The attack is slow
// enough to keep the front of each hit, so it evens out levels and leaves the punch.
import("stdfaust.lib");
ratio = hslider("ratio", 1, 1, 8, 0.01);
thresh_db = hslider("thresh_db", -24, -40, -6, 0.1);
release_s = hslider("release_s", 0.15, 0.05, 0.6, 0.001);
process = co.compressor_stereo(ratio, thresh_db, 0.01, release_s);
