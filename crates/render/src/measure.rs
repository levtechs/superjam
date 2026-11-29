//! Numbers that describe a sound. The agent cannot hear, so these are its ears.

use kit::Stem;
use rustfft::{FftPlanner, num_complex::Complex32};
use std::collections::BTreeMap;

pub type Measures = BTreeMap<String, f32>;

/// Name, lowest and highest frequency of each broad band.
pub const BANDS: [(&str, f32, f32); 6] = [
    ("sub", 20.0, 60.0),
    ("low", 60.0, 250.0),
    ("lowmid", 250.0, 800.0),
    ("mid", 800.0, 2500.0),
    ("presence", 2500.0, 6000.0),
    ("air", 6000.0, 18000.0),
];

/// What each measurement means, for the guide and for error messages.
pub const METRICS: [(&str, &str); 20] = [
    ("lufs", "loudness as heard (LUFS)"),
    ("peak_db", "highest sample peak (dBFS)"),
    ("rms_db", "average level (dBFS)"),
    ("crest_db", "peak minus average level; lower means denser, more squashed"),
    ("range_db", "spread between loud and quiet moments; compression lowers it, gating raises it"),
    ("centroid_hz", "centre of the spectrum; higher sounds brighter"),
    ("tilt_db_oct", "slope of the spectrum in dB per octave; more negative sounds darker"),
    ("band_sub_db", "20-60 Hz share of the energy (dB relative to the whole)"),
    ("band_low_db", "60-250 Hz share: weight, thump, body"),
    ("bass_db", "level of everything below 250 Hz against everything above it; higher is heavier"),
    ("band_lowmid_db", "250-800 Hz share: warmth, mud, boxiness"),
    ("band_mid_db", "800-2500 Hz share: honk, knock, bite"),
    ("band_presence_db", "2.5-6 kHz share: click, crack, edge"),
    ("band_air_db", "6-18 kHz share: sizzle, air"),
    ("punch_db", "level of each hit's first 25 ms over its body; higher means more attack"),
    ("sustain_ms", "time for a hit to fall 20 dB; higher means longer ring or room"),
    ("attack_ms", "time for a hit to rise to its peak"),
    ("width", "0 is mono, 1 is fully wide"),
    ("harmonics_db", "level of added harmonics on a clean test tone relative to the tone (from the test bench); higher means more saturation"),
    ("dc", "constant offset; should be 0"),
];

pub fn is_metric(name: &str) -> bool {
    METRICS.iter().any(|(n, _)| *n == name)
}

pub fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}
pub fn pdb(p: f32) -> f32 {
    10.0 * p.max(1e-18).log10()
}

pub fn mid(s: &Stem) -> Vec<f32> {
    s.l.iter().zip(&s.r).map(|(a, b)| 0.5 * (a + b)).collect()
}

pub fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / x.len() as f64).sqrt() as f32
}

pub fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0f32, |m, v| m.max(v.abs()))
}

/// Average power spectrum.
pub struct Spectrum {
    pub rate: f32,
    pub n: usize,
    pub power: Vec<f32>,
}

pub fn spectrum(x: &[f32], rate: u32) -> Spectrum {
    let mut n = 16384usize;
    while n > 1024 && x.len() < 2 * n {
        n /= 2;
    }
    let hop = n / 2;
    let win: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos()).collect();
    let wsum: f32 = win.iter().map(|w| w * w).sum();
    let fft = FftPlanner::<f32>::new().plan_fft_forward(n);
    let mut power = vec![0.0f64; n / 2 + 1];
    let mut buf = vec![Complex32::new(0.0, 0.0); n];
    let mut count = 0;
    let mut start = 0usize;
    loop {
        for i in 0..n {
            let v = x.get(start + i).copied().unwrap_or(0.0);
            buf[i] = Complex32::new(v * win[i], 0.0);
        }
        fft.process(&mut buf);
        for (k, p) in power.iter_mut().enumerate() {
            *p += buf[k].norm_sqr() as f64;
        }
        count += 1;
        start += hop;
        if start + n > x.len() {
            break;
        }
    }
    let scale = 1.0 / (count as f64 * wsum as f64);
    Spectrum { rate: rate as f32, n, power: power.iter().map(|p| (*p * scale) as f32).collect() }
}

impl Spectrum {
    pub fn bin_hz(&self) -> f32 {
        self.rate / self.n as f32
    }

    /// Power between two frequencies; bins on the edges count in proportion.
    pub fn band(&self, lo: f32, hi: f32) -> f32 {
        let bin = self.bin_hz();
        let k0 = ((lo / bin) - 0.5).floor().max(0.0) as usize;
        let k1 = (((hi / bin) + 0.5).ceil() as usize).min(self.power.len() - 1);
        let mut sum = 0.0f32;
        for k in k0..=k1 {
            let a = (k as f32 - 0.5) * bin;
            let b = (k as f32 + 0.5) * bin;
            let overlap = (b.min(hi) - a.max(lo)).max(0.0) / bin;
            sum += self.power[k] * overlap;
        }
        sum
    }

    pub fn total(&self) -> f32 {
        self.band(20.0, 20000.0f32.min(self.rate * 0.49))
    }

    /// Power per third-octave band: (centre frequency, power).
    pub fn thirds(&self) -> Vec<(f32, f32)> {
        third_centres()
            .into_iter()
            .filter(|c| *c * 1.1225 < self.rate * 0.49)
            .map(|c| (c, self.band(c / 1.1225, c * 1.1225)))
            .collect()
    }

    pub fn centroid(&self) -> f32 {
        let bin = self.bin_hz();
        let (mut num, mut den) = (0.0f64, 0.0f64);
        for (k, p) in self.power.iter().enumerate() {
            let f = k as f32 * bin;
            if (20.0..=20000.0).contains(&f) {
                num += f as f64 * *p as f64;
                den += *p as f64;
            }
        }
        if den > 0.0 { (num / den) as f32 } else { 0.0 }
    }

    /// Slope of the spectrum in dB per octave, 50 Hz to 12.5 kHz.
    pub fn tilt(&self) -> f32 {
        let t: Vec<(f32, f32)> = self.thirds().into_iter().filter(|(c, _)| (50.0..=12500.0).contains(c)).map(|(c, p)| (c.log2(), pdb(p))).collect();
        let top = t.iter().fold(f32::MIN, |m, v| m.max(v.1));
        let pts: Vec<(f32, f32)> = t.into_iter().filter(|v| v.1 > top - 50.0).collect();
        if pts.len() < 3 {
            return 0.0;
        }
        let n = pts.len() as f32;
        let mx = pts.iter().map(|p| p.0).sum::<f32>() / n;
        let my = pts.iter().map(|p| p.1).sum::<f32>() / n;
        let sxy: f32 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
        let sxx: f32 = pts.iter().map(|p| (p.0 - mx) * (p.0 - mx)).sum();
        if sxx > 0.0 { sxy / sxx } else { 0.0 }
    }
}

pub fn third_centres() -> Vec<f32> {
    (0..30).map(|k| 25.0 * 2f32.powf(k as f32 / 3.0)).collect()
}

/// Loudness as heard (EBU R128, integrated). Falls back to average level for
/// sounds too short to measure.
pub fn lufs(s: &Stem, rate: u32) -> f32 {
    let mut e = match ebur128::EbuR128::new(2, rate, ebur128::Mode::I) {
        Ok(e) => e,
        Err(_) => return db(rms(&mid(s))) - 0.69,
    };
    let mut inter = Vec::with_capacity(8192);
    for (cl, cr) in s.l.chunks(4096).zip(s.r.chunks(4096)) {
        inter.clear();
        for (a, b) in cl.iter().zip(cr) {
            inter.push(*a);
            inter.push(*b);
        }
        let _ = e.add_frames_f32(&inter);
    }
    match e.loudness_global() {
        Ok(v) if v.is_finite() => v as f32,
        _ => {
            let p = 0.5 * (rms(&s.l).powi(2) + rms(&s.r).powi(2));
            pdb(p * 2.0) - 0.69
        }
    }
}

/// Level in one-millisecond steps.
pub struct Steps {
    /// Highest absolute value in each millisecond.
    pub pk: Vec<f32>,
    /// Mean square in each millisecond.
    pub pw: Vec<f32>,
}

pub fn steps(x: &[f32], rate: u32) -> Steps {
    let hop = (rate / 1000).max(1) as usize;
    let n = x.len() / hop;
    let mut pk = Vec::with_capacity(n);
    let mut pw = Vec::with_capacity(n);
    for c in x.chunks_exact(hop) {
        pk.push(c.iter().fold(0f32, |m, v| m.max(v.abs())));
        pw.push(c.iter().map(|v| v * v).sum::<f32>() / hop as f32);
    }
    Steps { pk, pw }
}

fn mean(x: &[f32]) -> f32 {
    if x.is_empty() { 0.0 } else { x.iter().sum::<f32>() / x.len() as f32 }
}

/// Start times of hits, in milliseconds.
pub fn onsets(st: &Steps) -> Vec<usize> {
    let n = st.pw.len();
    if n < 60 {
        return Vec::new();
    }
    let level: Vec<f32> = (0..n).map(|i| pdb(mean(&st.pw[i..(i + 5).min(n)]))).collect();
    let top = level.iter().fold(f32::MIN, |m, v| m.max(*v));
    let mut rise = vec![0.0f32; n];
    for i in 25..n {
        let before = pdb(mean(&st.pw[i - 25..i - 5]));
        rise[i] = level[i] - before;
    }
    let mut out: Vec<usize> = Vec::new();
    let mut i = 25;
    while i < n {
        if rise[i] >= 8.0 && level[i] >= top - 35.0 {
            // Take the steepest point of this rise.
            let end = (i + 15).min(n);
            let mut best = i;
            for j in i..end {
                if rise[j] > rise[best] {
                    best = j;
                }
            }
            if out.last().is_none_or(|l| best >= l + 70) {
                out.push(best);
            }
            i = best + 70;
        } else {
            i += 1;
        }
    }
    out
}

/// Attack, body and decay of the hits: (punch dB, sustain ms, attack ms).
pub fn hit_shape(st: &Steps, ons: &[usize]) -> (f32, f32, f32) {
    let n = st.pw.len();
    let r10: Vec<f32> = (0..n).map(|i| mean(&st.pw[i.saturating_sub(5)..(i + 5).min(n)]).sqrt()).collect();
    let (mut punch, mut sustain, mut attack) = (Vec::new(), Vec::new(), Vec::new());
    for (k, &t) in ons.iter().enumerate() {
        let next = ons.get(k + 1).copied().unwrap_or(n);
        let w_end = (t + 25).min(n);
        if w_end <= t {
            continue;
        }
        let mut tp = t;
        for j in t..w_end {
            if st.pk[j] > st.pk[tp] {
                tp = j;
            }
        }
        let p = st.pk[tp];
        if p <= 0.0 {
            continue;
        }
        let b0 = tp + 40;
        let b1 = (tp + 140).min(next.saturating_sub(5)).min(n);
        if b1 >= b0 + 30 {
            let body = mean(&st.pw[b0..b1]).sqrt();
            punch.push(db(p) - db(body));
        }
        let pr = r10[t..(t + 30).min(n)].iter().fold(0f32, |m, v| m.max(*v));
        let limit = next.min(tp + 1500).min(n);
        let mut j = tp;
        while j < limit && r10[j] >= pr * 0.1 {
            j += 1;
        }
        sustain.push((j - tp) as f32);
        let mut a = tp;
        let floor = tp.saturating_sub(40);
        while a > floor && st.pk[a] >= 0.1 * p {
            a -= 1;
        }
        attack.push((tp - a) as f32);
    }
    (mean(&punch), mean(&sustain), mean(&attack))
}

fn range_db(st: &Steps) -> f32 {
    let mut lv: Vec<f32> = st.pw.chunks(50).map(|c| pdb(mean(c))).collect();
    let top = lv.iter().fold(f32::MIN, |m, v| m.max(*v));
    lv.retain(|v| *v > top - 50.0);
    if lv.len() < 4 {
        return 0.0;
    }
    lv.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |p: f32| lv[((lv.len() - 1) as f32 * p).round() as usize];
    q(0.95) - q(0.10)
}

pub fn measures(s: &Stem, rate: u32) -> Measures {
    let m = mid(s);
    let mut out = Measures::new();
    let pk = peak(&s.l).max(peak(&s.r));
    let r = (0.5 * (rms(&s.l).powi(2) + rms(&s.r).powi(2))).sqrt();
    out.insert("lufs".into(), lufs(s, rate));
    out.insert("peak_db".into(), db(pk));
    out.insert("rms_db".into(), db(r));
    out.insert("crest_db".into(), db(pk) - db(r));
    out.insert("dc".into(), if m.is_empty() { 0.0 } else { m.iter().sum::<f32>() / m.len() as f32 });
    let sp = spectrum(&m, rate);
    let total = sp.total().max(1e-18);
    out.insert("centroid_hz".into(), sp.centroid());
    out.insert("tilt_db_oct".into(), sp.tilt());
    for (name, lo, hi) in BANDS {
        out.insert(format!("band_{name}_db"), pdb(sp.band(lo, hi) / total));
    }
    out.insert("bass_db".into(), pdb(sp.band(20.0, 250.0) / sp.band(250.0, 18000.0).max(1e-12)));
    // Rumble below hearing would blur the hit shapes, so it is left out here.
    let st = steps(&highpass(&m, rate, 25.0), rate);
    let ons = onsets(&st);
    let (punch, sustain, attack) = hit_shape(&st, &ons);
    out.insert("punch_db".into(), punch);
    out.insert("sustain_ms".into(), sustain);
    out.insert("attack_ms".into(), attack);
    out.insert("onsets".into(), ons.len() as f32);
    out.insert("range_db".into(), range_db(&st));
    let side: Vec<f32> = s.l.iter().zip(&s.r).map(|(a, b)| 0.5 * (a - b)).collect();
    let (pm, ps) = (rms(&m).powi(2), rms(&side).powi(2));
    out.insert("width".into(), if pm + ps > 0.0 { 2.0 * ps / (pm + ps) } else { 0.0 });
    out
}

/// Second-order high-pass.
pub fn highpass(x: &[f32], rate: u32, fc: f32) -> Vec<f32> {
    let w0 = 2.0 * std::f32::consts::PI * fc / rate as f32;
    let alpha = w0.sin() / (2.0 * 0.7071);
    let cw = w0.cos();
    let a0 = 1.0 + alpha;
    let (b0, b1, b2) = ((1.0 + cw) / 2.0 / a0, -(1.0 + cw) / a0, (1.0 + cw) / 2.0 / a0);
    let (a1, a2) = (-2.0 * cw / a0, (1.0 - alpha) / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    x.iter()
        .map(|&v| {
            let y = b0 * v + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            x2 = x1;
            x1 = v;
            y2 = y1;
            y1 = y;
            y
        })
        .collect()
}

pub fn scaled(s: &Stem, gain: f32) -> Stem {
    Stem { l: s.l.iter().map(|v| v * gain).collect(), r: s.r.iter().map(|v| v * gain).collect() }
}

pub struct Comparison {
    pub before: Measures,
    /// Measured after bringing `after` to the loudness of `before`.
    pub after: Measures,
    pub delta: Measures,
    /// How much louder `after` was before matching, in dB.
    pub level_change_db: f32,
    /// Change per third-octave band at matched loudness: (centre Hz, dB).
    pub thirds_delta: Vec<(f32, f32)>,
    /// Largest band change among bands that carry sound.
    pub max_band_change_db: f32,
    /// Level of (after - before) relative to before. Near 0 dB or above means
    /// a different signal; below -40 dB means almost no change.
    pub residual_db: f32,
    /// `after` at matched loudness.
    pub matched: Stem,
}

pub fn compare(before: &Stem, after: &Stem, rate: u32) -> Comparison {
    let lb = lufs(before, rate);
    let la = lufs(after, rate);
    let level_change_db = if la.is_finite() && lb.is_finite() { la - lb } else { 0.0 };
    let matched = scaled(after, pedal::db_to_lin(-level_change_db.clamp(-40.0, 40.0)));
    let mb = measures(before, rate);
    let ma = measures(&matched, rate);
    let mut delta = Measures::new();
    for (k, v) in &mb {
        if let Some(a) = ma.get(k) {
            delta.insert(k.clone(), a - v);
        }
    }
    let sb = spectrum(&mid(before), rate).thirds();
    let sa = spectrum(&mid(&matched), rate).thirds();
    let top = sb.iter().fold(f32::MIN, |m, v| m.max(pdb(v.1)));
    let mut thirds_delta = Vec::new();
    let mut max_band = 0.0f32;
    for (b, a) in sb.iter().zip(&sa) {
        let d = pdb(a.1) - pdb(b.1);
        thirds_delta.push((b.0, d));
        if pdb(b.1) > top - 40.0 || pdb(a.1) > top - 40.0 {
            max_band = max_band.max(d.abs());
        }
    }
    let n = before.l.len().min(matched.l.len());
    let diff: Vec<f32> = (0..n).map(|i| 0.5 * ((matched.l[i] - before.l[i]) + (matched.r[i] - before.r[i]))).collect();
    let residual_db = db(rms(&diff)) - db(rms(&mid(before)));
    Comparison { before: mb, after: ma, delta, level_change_db, thirds_delta, max_band_change_db: max_band, residual_db, matched }
}
