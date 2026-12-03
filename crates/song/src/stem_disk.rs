//! Rendered pieces of a song kept on disk in the project's cache folder (`crate::cache`), so that opening a song a
//! second time does not render it again. See `docs/open-speed.md`.
//!
//! Each piece is one file `<project cache>/stems/<build>/<key>.bin`. `<build>` names the program
//! that wrote it (a rebuilt or updated program renders differently, so its pieces are not
//! reused); `<key>` is the piece key of `stems_cached`, which covers everything in the song that
//! changes the piece's sound. Samples are kept as 16 bits scaled per block of 256 frames (the
//! error is at least 96 dB under the loudest sound of that block, far under hearing); silent
//! blocks take four bytes. Files are written to a temporary name and renamed, so a crash leaves
//! no half file; a file that cannot be read is deleted and the piece rendered again.

use kit::Stem;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MAGIC: &[u8; 8] = b"SJSTEM1\0";
const BLOCK: usize = 256;
/// Most bytes of pieces kept per project; past it the pieces used longest ago go first.
pub const CAP_BYTES: u64 = 250 << 20;
/// Program builds whose pieces are kept (the newest ones); older ones are deleted.
const KEEP_BUILDS: usize = 1;

/// Names this program: its size and modification time, hashed.
fn build_id() -> &'static str {
    use std::hash::{Hash, Hasher};
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| {
        let mut h = Fnv::default();
        MAGIC.hash(&mut h);
        if let Some(m) = std::env::current_exe().ok().and_then(|p| std::fs::metadata(p).ok()) {
            m.len().hash(&mut h);
            if let Ok(t) = m.modified().map(|t| t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default()) {
                t.as_nanos().hash(&mut h);
            }
        }
        format!("{:016x}", h.finish())
    })
}

/// FNV-1a: stable across builds and Rust versions (the build name and the checksum).
#[derive(Clone)]
struct Fnv(u64);
impl Default for Fnv {
    fn default() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}
impl std::hash::Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ *b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
}

/// The folder for this program's pieces in a project.
pub fn dir(project: &Path) -> PathBuf {
    crate::cache::project_dir(project).join("stems").join(build_id())
}

fn file(dir: &Path, key: u64) -> PathBuf {
    dir.join(format!("{key:016x}.bin"))
}

pub fn encode(stems: &[(String, Stem)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + stems.iter().map(|(_, s)| (s.l.len() + s.r.len()) * 2 + 64).sum::<usize>());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(stems.len() as u32).to_le_bytes());
    for (name, st) in stems {
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        for ch in [&st.l, &st.r] {
            out.extend_from_slice(&(ch.len() as u32).to_le_bytes());
            for b in ch.chunks(BLOCK) {
                let peak = b.iter().fold(0f32, |m, x| m.max(x.abs()));
                let peak = if peak.is_finite() { peak } else { 0.0 };
                out.extend_from_slice(&peak.to_le_bytes());
                if peak > 0.0 {
                    let k = 32767.0 / peak;
                    for x in b {
                        out.extend_from_slice(&((x * k).round().clamp(-32767.0, 32767.0) as i16).to_le_bytes());
                    }
                }
            }
        }
    }
    let sum = checksum(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    out
}

fn checksum(b: &[u8]) -> u64 {
    // FNV over 8-byte words: fast enough for hundreds of megabytes.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut it = b.chunks_exact(8);
    for w in &mut it {
        h = (h ^ u64::from_le_bytes(w.try_into().unwrap())).wrapping_mul(0x100_0000_01b3);
    }
    for x in it.remainder() {
        h = (h ^ *x as u64).wrapping_mul(0x100_0000_01b3);
    }
    h
}

pub fn decode(b: &[u8]) -> Option<Vec<(String, Stem)>> {
    if b.len() < 20 || &b[..8] != MAGIC {
        return None;
    }
    let (body, sum) = b.split_at(b.len() - 8);
    if checksum(body) != u64::from_le_bytes(sum.try_into().ok()?) {
        return None;
    }
    let mut p = 8usize;
    let mut take = |n: usize| -> Option<&[u8]> {
        let s = body.get(p..p.checked_add(n)?)?;
        p += n;
        Some(s)
    };
    let count = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
    let mut out = Vec::with_capacity(count.min(64));
    for _ in 0..count {
        let nl = u16::from_le_bytes(take(2)?.try_into().ok()?) as usize;
        let name = String::from_utf8(take(nl)?.to_vec()).ok()?;
        let mut chans: [Vec<f32>; 2] = Default::default();
        for ch in &mut chans {
            let n = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
            if n > body.len() * 2 {
                return None;
            }
            ch.reserve_exact(n);
            while ch.len() < n {
                let m = BLOCK.min(n - ch.len());
                let peak = f32::from_le_bytes(take(4)?.try_into().ok()?);
                if peak > 0.0 {
                    let k = peak / 32767.0;
                    ch.extend(take(m * 2)?.chunks_exact(2).map(|w| i16::from_le_bytes([w[0], w[1]]) as f32 * k));
                } else {
                    ch.resize(ch.len() + m, 0.0);
                }
            }
        }
        let [l, r] = chans;
        out.push((name, Stem { l, r }));
    }
    (p == body.len()).then_some(out)
}

/// The piece `key` if this program wrote it into `dir` and it reads back whole. A file that does
/// not read back is deleted. A piece found is marked as just used.
pub fn load(dir: &Path, key: u64) -> Option<Vec<(String, Stem)>> {
    let f = file(dir, key);
    let b = std::fs::read(&f).ok()?;
    match decode(&b) {
        Some(st) => {
            if let Ok(h) = std::fs::File::options().write(true).open(&f) {
                let _ = h.set_modified(SystemTime::now());
            }
            Some(st)
        }
        None => {
            let _ = std::fs::remove_file(&f);
            None
        }
    }
}

/// Writes pieces into `dir`, then drops the pieces used longest ago past `cap` bytes and the
/// pieces of older builds. Errors (a full disk, a read-only folder) are ignored: the pieces are
/// only rendered again next time.
pub fn store(dir: &Path, pieces: &[(u64, std::sync::Arc<Vec<(String, Stem)>>)], cap: u64) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    for (key, st) in pieces {
        let f = file(dir, *key);
        if f.exists() {
            continue;
        }
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = dir.join(format!("{key:016x}.{}-{n}.tmp", std::process::id()));
        if std::fs::write(&tmp, encode(st)).is_err() || std::fs::rename(&tmp, &f).is_err() {
            let _ = std::fs::remove_file(&tmp);
            break;
        }
    }
    prune(dir, cap);
}

fn prune(dir: &Path, cap: u64) {
    let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    // Older builds' folders.
    if let Some(parent) = dir.parent() {
        if let Ok(rd) = std::fs::read_dir(parent) {
            let mut builds: Vec<(SystemTime, PathBuf)> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && p != dir).map(|p| (mtime(&p), p)).collect();
            builds.sort_by(|a, b| b.0.cmp(&a.0));
            for (_, p) in builds.into_iter().skip(KEEP_BUILDS - 1) {
                let _ = std::fs::remove_dir_all(p);
            }
        }
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        let Ok(m) = e.metadata() else { continue };
        let tmp = p.extension().is_some_and(|x| x == "tmp");
        let old = m.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 3600);
        if tmp {
            // Left by a program that stopped while writing.
            if old {
                let _ = std::fs::remove_file(&p);
            }
            continue;
        }
        files.push((m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len(), p));
    }
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort_by_key(|f| f.0);
    for (_, len, p) in files {
        if total <= cap {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            total -= len;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece() -> Vec<(String, Stem)> {
        let n = 1000;
        let l: Vec<f32> = (0..n).map(|i| if i < 300 { 0.0 } else { (i as f32 * 0.05).sin() * 0.3 }).collect();
        let r: Vec<f32> = (0..n + 17).map(|i| (i as f32 * 0.011).cos() * 1e-3).collect();
        vec![("kick".into(), Stem { l, r }), ("bass".into(), Stem { l: vec![], r: vec![0.0; 5] })]
    }

    #[test]
    fn a_piece_reads_back_within_the_16_bit_step() {
        let p = piece();
        let b = encode(&p);
        let q = decode(&b).unwrap();
        assert_eq!(p.len(), q.len());
        for ((na, a), (nb, b)) in p.iter().zip(&q) {
            assert_eq!(na, nb);
            for (x, y) in [(&a.l, &b.l), (&a.r, &b.r)] {
                assert_eq!(x.len(), y.len());
                for (u, v) in x.chunks(BLOCK).zip(y.chunks(BLOCK)) {
                    let peak = u.iter().fold(0f32, |m, s| m.max(s.abs()));
                    for (s, t) in u.iter().zip(v) {
                        assert!((s - t).abs() <= peak / 32767.0 * 0.51 + 1e-12, "{s} vs {t}");
                    }
                }
            }
        }
        // The silent start of the kick takes a scale and nothing else.
        assert!(b.len() < 2 * (1000 + 1017 + 5) + 200);
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let mut b = encode(&piece());
        assert!(decode(&b[..b.len() - 1]).is_none());
        let mid = b.len() / 2;
        b[mid] ^= 1;
        assert!(decode(&b).is_none());
        assert!(decode(b"").is_none());
    }

    #[test]
    fn stored_pieces_load_and_the_oldest_go_past_the_cap() {
        let root = std::env::temp_dir().join(format!("sj-stem-disk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let d = dir(&root);
        let p = std::sync::Arc::new(piece());
        let size = encode(&p).len() as u64;
        // Other builds' folders go (their pieces are never used by this program).
        let older = d.parent().unwrap().join("0000000000000000");
        let newer = d.parent().unwrap().join("0000000000000001");
        for (f, ago) in [(&older, 200), (&newer, 100)] {
            std::fs::create_dir_all(f).unwrap();
            std::fs::File::open(f).unwrap().set_modified(SystemTime::now() - std::time::Duration::from_secs(ago)).unwrap();
        }
        store(&d, &[(1, p.clone())], u64::MAX);
        assert!(!older.exists());
        assert!(!newer.exists());
        assert!(load(&d, 1).is_some());
        assert!(load(&d, 2).is_none());
        // Damaged: refused and deleted.
        std::fs::write(file(&d, 3), b"SJSTEM1\0garbage-garbage").unwrap();
        assert!(load(&d, 3).is_none());
        assert!(!file(&d, 3).exists());
        // Past the cap the one used longest ago goes.
        let t0 = SystemTime::now() - std::time::Duration::from_secs(100);
        std::fs::File::options().write(true).open(file(&d, 1)).unwrap().set_modified(t0).unwrap();
        store(&d, &[(2, p.clone())], size + size / 2);
        assert!(!file(&d, 1).exists());
        assert!(file(&d, 2).exists());
        std::fs::remove_dir_all(crate::cache::project_dir(&root)).unwrap();
    }
}
