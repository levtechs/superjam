// words: reverb hall plate big space wash ambient huge tail cathedral
// how: a large stereo reverb (jpverb) on a wet path next to the dry sound.
import("stdfaust.lib");
mix = hslider("mix", 0, 0, 1, 0.001) : si.smoo;
size = hslider("size", 2, 0.5, 5, 0.01);
decay = hslider("decay", 3, 0.3, 12, 0.01);
rev = re.jpverb(decay, 0.3, size, 0.7, 0.1, 2, 1, 1, 0.6, 400, 4000);
process = _,_ <: (_,_), (rev : *(mix), *(mix)) :> _,_;
