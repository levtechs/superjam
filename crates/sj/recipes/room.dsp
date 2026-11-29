// words: room roomy big live space reverb ambience wet hall studio
// how: a short stereo reverb on a wet path. Two inputs and two outputs because left and right differ.
import("stdfaust.lib");
mix = hslider("mix", 0, 0, 1, 0.001);
decay_s = hslider("decay_s", 0.6, 0.2, 2.5, 0.01);
rev = re.zita_rev1_stereo(12, 200, 5000, decay_s * 1.1, decay_s, 96000);
process = _,_ <: (_,_), (rev : *(mix), *(mix)) :> _,_;
