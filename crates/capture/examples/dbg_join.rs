use analyze::sim;
use analyze::BeatGrid;
use capture::tighten::{self, GridMode, StretchMethod, TightenParams};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let idx: usize = a[1].parse().unwrap();
    let src_t: f64 = a[2].parse().unwrap();
    let sr = 48000;
    let (_, score, timing) = sim::dataset(1, idx + 1).pop().unwrap();
    let (x, truth) = sim::render(&score, &timing, sr, 0.5);
    let an = analyze::analyze(&x, sr, &Default::default());
    let g = BeatGrid::steady(truth.bpm, truth.bar_one, truth.beats_per_bar, truth.bar_one, truth.duration);
    let p = TightenParams { method: StretchMethod::Slice, grid: GridMode::Steady, ..Default::default() };
    let plan = tighten::plan(&an.onsets, &g, sr, x.len(), &p);
    let r = tighten::render(&x, &plan);
    let j = r.joins.iter().min_by_key(|j| ((j.source as f64 / sr as f64 - src_t).abs() * 1e6) as i64).unwrap();
    println!("{j:?}");
    for m in plan.markers.iter().take(3) { println!("{m:?}"); }
    for k in -10i64..12 {
        let s = (j.source as i64 + k * 48) as usize;
        let o = (j.output as i64 + k * 48) as usize;
        let r1 = |v: &[f32], i: usize| 20.0 * ((v[i..i + 48].iter().map(|x| x * x).sum::<f32>() / 48.0).sqrt() + 1e-9).log10();
        println!("{k:3} ms  src {:7.1}  out {:7.1}", r1(&x, s), r1(&r.audio, o));
    }
}
