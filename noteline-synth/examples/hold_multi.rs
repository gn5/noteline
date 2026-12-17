//! A multisample that can be held for ever, made out of one that can't (or whose loop moves too much to improvise over): each
//! note is tuned, levelled over its length, its top softened, and given a long crossfaded loop, then written as a new `.elmulti`.
//!
//!     cargo run --release -p noteline-synth --example hold_multi -- <out folder> <name> <low pass Hz> <source>…
//!
//! A source is an `.elmulti`, an `.sfz`, or a folder of WAV / FLAC files with the note in their names ("…_F#3_…", C4 = 60), with
//! `@36-59` after it for only those notes; several: the first that has a note near a place wins. `EVERY=4`: a sample every 4
//! semitones at most. Samples a wrong octave in their names are put right by `OCT=-1`.
use std::path::{Path, PathBuf};
use noteline_synth::multi::{parse, read_audio};

struct Src { file: PathBuf, note: i32, tune: f32, side: i8 }

fn note_of(s: &str) -> Option<i32> {
    let s = s.trim();
    if let Ok(n) = s.parse() { return Some(n); }
    let b = s.as_bytes();
    let pc = [9, 11, 0, 2, 4, 5, 7][(b.first()?.to_ascii_uppercase()).checked_sub(b'A').filter(|k| *k < 7)? as usize];
    let (acc, rest) = match b.get(1)? { b'#' => (1, &s[2..]), b'b' => (-1, &s[2..]), _ => (0, &s[1..]) };
    Some(pc + acc + 12 * (rest.parse::<i32>().ok()? + 1))
}

fn sources(arg: &str) -> Vec<Src> {
    let (path, range) = match arg.rsplit_once('@') { Some((p, r)) => (p, r.split_once('-').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap()), None => (arg, (0, 127)) };
    let p = Path::new(path);
    let oct: i32 = std::env::var("OCT").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let dir = p.parent().unwrap();
    let mut v = vec![];
    if path.ends_with(".elmulti") {
        for z in parse(&std::fs::read_to_string(p).unwrap()).zones {
            // the softest layer's first sample
            let Some(l) = z.layers.iter().min_by(|a, b| a.vel.total_cmp(&b.vel)) else { continue };
            v.push(Src { file: dir.join(&l.slots[0].sample), note: z.center.round() as i32, tune: 0.0, side: 0 });
        }
    } else if path.ends_with(".sfz") {
        let text = std::fs::read_to_string(p).unwrap();
        for r in text.split("<region>").skip(1) {
            let r = r.split("\n<").next().unwrap();
            let get = |k: &str| r.split(&format!("{k}=")).nth(1).map(|x| if k == "sample" { x.lines().next().unwrap().trim() } else { x.split_whitespace().next().unwrap() });
            let Some(f) = get("sample") else { continue };
            v.push(Src { file: dir.join(f.replace('\\', "/")), note: note_of(get("pitch_keycenter").unwrap()).unwrap(), tune: get("tune").and_then(|s| s.parse().ok()).unwrap_or(0.0),
                side: match get("pan") { Some("-100") => -1, Some("100") => 1, _ => 0 } });
        }
    } else {
        for e in std::fs::read_dir(p).unwrap().flatten() {
            let name = e.path().file_stem().unwrap().to_string_lossy().into_owned();
            let Some(n) = name.split(['_', '-', ' ']).filter(|w| w.len() <= 4 && w.len() >= 2 && !w.starts_with("rr")).find_map(|w| note_of(w).filter(|_| w.as_bytes()[0].is_ascii_uppercase())) else { continue };
            v.push(Src { file: e.path(), note: n, tune: 0.0, side: 0 });
        }
    }
    for s in &mut v { s.note += 12 * oct; }
    v.retain(|s| s.note >= range.0 && s.note <= range.1);
    v.sort_by_key(|s| (s.note, s.side));
    v
}

type St = [Vec<f32>; 2];
fn lowpass(x: &mut [f32], hz: f32, sr: f32) {
    // two poles, Butterworth
    let w = (std::f32::consts::PI * hz.min(sr * 0.45) / sr).tan();
    let n = 1.0 / (1.0 + std::f32::consts::SQRT_2 * w + w * w);
    let (b0, a1, a2) = (w * w * n, 2.0 * (w * w - 1.0) * n, (1.0 - std::f32::consts::SQRT_2 * w + w * w) * n);
    let (mut z1, mut z2) = (0.0, 0.0);
    for v in x { let i = *v; let o = b0 * i + z1; z1 = 2.0 * b0 * i - a1 * o + z2; z2 = b0 * i - a2 * o; *v = o; }
}
/// The level around each hundredth of a second (RMS over `win` seconds), of both sides.
fn levels(x: &St, sr: f32, win: f32) -> Vec<f32> {
    let hop = (sr / 100.0) as usize;
    let mut sum = vec![0.0f64];
    for i in 0..x[0].len() { sum.push(sum[i] + (x[0][i] as f64).powi(2) + (x[1][i] as f64).powi(2)); }
    let h = (win * sr / 2.0) as usize;
    (0..x[0].len() / hop).map(|k| { let (a, b) = ((k * hop).saturating_sub(h), (k * hop + h).min(x[0].len())); ((sum[b] - sum[a]) / (2 * (b - a)) as f64).sqrt() as f32 }).collect()
}
/// `x` played `cents` higher (read between its samples by a cubic).
fn tuned(x: Vec<f32>, cents: f32) -> Vec<f32> {
    if cents == 0.0 { return x; }
    let step = 2f64.powf(cents as f64 / 1200.0);
    let at = |i: isize| x.get(i.max(0) as usize).copied().unwrap_or(0.0);
    (0..(x.len() as f64 / step) as usize).map(|k| {
        let p = k as f64 * step;
        let (i, f) = (p as isize, p.fract() as f32);
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))
    }).collect()
}
/// How loud each of the note's octaves below, itself and above is in `x`, in dB (a sine of each held against it, in pieces).
fn octaves(x: &[f32], sr: f32, note: i32) -> [f32; 3] {
    [-12, 0, 12].map(|o| {
        let w = std::f32::consts::TAU * 440.0 * 2f32.powf((note + o - 69) as f32 / 12.0) / sr;
        let n = (sr * 0.2) as usize;
        let e: f32 = x.chunks_exact(n).map(|c| { let (mut a, mut b) = (0.0f32, 0.0f32); for (k, v) in c.iter().enumerate() { let h = 0.5 - 0.5 * (std::f32::consts::TAU * k as f32 / n as f32).cos(); let (s, q) = (w * k as f32).sin_cos(); a += v * s * h; b += v * q * h; } (a * a + b * b) / (n * n) as f32 }).sum::<f32>() / (x.len() / n).max(1) as f32;
        10.0 * (e * 16.0 + 1e-12).log10()
    })
}
/// How many cents the sound is off `note`: its period looked for near the note's, over eight of them (more: the next count
/// of periods would be as near), then over some forty around what that gave.
fn cents_off(x: &[f32], sr: f32, note: i32) -> f32 {
    let hz = 440.0 * 2f64.powf((note - 69) as f64 / 12.0);
    let look = |m: f64, mid: f64, width: f64| -> f64 {
        let lag = sr as f64 / hz * m;
        let n = ((sr * 1.5) as usize).min(x.len().saturating_sub((lag * 1.05) as usize + 4));
        let at = |d: usize| -> f64 { let (mut a, mut b, mut c) = (0.0f64, 0.0, 0.0); for i in (0..n).step_by(2) { let (p, q) = (x[i] as f64, x[i + d] as f64); a += p * q; b += p * p; c += q * q; } a / (b * c).sqrt().max(1e-12) };
        let (lo, hi) = ((lag * 2f64.powf(-(mid + width) / 1200.0)) as usize, (lag * 2f64.powf(-(mid - width) / 1200.0)).ceil() as usize);
        let best = (lo..=hi).max_by(|a, b| at(*a).total_cmp(&at(*b))).unwrap();
        let (l, c, r) = (at(best - 1), at(best), at(best + 1));
        let d = best as f64 + if l + r - 2.0 * c < -1e-12 { (0.5 * (l - r) / (l + r - 2.0 * c)).clamp(-0.5, 0.5) } else { 0.0 };
        1200.0 * (lag / d).log2()
    };
    let near = look(8.0, 0.0, 60.0);
    look((hz * 0.06).round().clamp(8.0, 40.0), near, 12.0) as f32
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (out, name, lp) = (Path::new(&a[0]).join(&a[1]), &a[1], a[2].parse::<f32>().unwrap());
    let every: i32 = std::env::var("EVERY").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut src: Vec<Src> = vec![];
    for s in a[3..].iter().flat_map(|x| sources(x)) {
        if src.iter().all(|o| (o.note - s.note).abs() >= every || (o.note == s.note && o.side != s.side && o.side != 0)) { src.push(s); }
    }
    src.sort_by_key(|s| (s.note, s.side));
    std::fs::create_dir_all(&out).unwrap();
    let mut done: Vec<(i32, f32, String, usize, usize)> = vec![];
    let mut i = 0;
    while i < src.len() {
        let s = &src[i];
        let au = match read_audio(&s.file) { Ok(x) => x, Err(e) => { println!("{}: {e}", s.file.display()); i += 1; continue } };
        let sr = au.rate as f32;
        let mut x: St = [(0..au.frames()).map(|k| au.at(k as isize).0).collect(), (0..au.frames()).map(|k| au.at(k as isize).1).collect()];
        for c in &mut x { *c = tuned(std::mem::take(c), s.tune); }
        // a pair of files, one a side
        if s.side != 0 && i + 1 < src.len() && src[i + 1].note == s.note {
            let o = read_audio(&src[i + 1].file).unwrap();
            x[1] = tuned((0..o.frames()).map(|k| o.at(k as isize).0).collect(), src[i + 1].tune);
            let n = x[1].len().min(x[0].len());
            for c in &mut x { c.truncate(n); }
            i += 1;
        }
        i += 1;
        for c in &mut x { let m = c.iter().sum::<f32>() / c.len() as f32; for v in c.iter_mut() { *v -= m; } lowpass(c, lp, sr); }
        // where it sounds: from near its usual level to where it falls away from it
        let lv = levels(&x, sr, 0.15);
        let mut sorted = lv.clone(); sorted.sort_by(f32::total_cmp);
        let usual = sorted[sorted.len() * 7 / 10];
        let hop = (sr / 100.0) as usize;
        let t0 = lv.iter().position(|l| *l > usual * 0.35).unwrap() * hop;
        let t1 = (lv.iter().rposition(|l| *l > usual * 0.35).unwrap() * hop).saturating_sub((0.25 * sr) as usize).max(t0 + sr as usize);
        let mut x: St = x.map(|c| c[t0..t1.min(c.len())].to_vec());
        // one level from start to end (a gain that follows the level slowly, at most 14 dB up)
        let lv = levels(&x, sr, 0.5);
        let goal = 0.141;                                          // -17 dBFS
        let gain = |k: usize| { let f = k as f32 / hop as f32; let j = (f as usize).min(lv.len() - 1); let n = (j + 1).min(lv.len() - 1); goal / (lv[j] + (lv[n] - lv[j]) * f.fract()).max(usual * 0.2) };
        for c in &mut x { for (k, v) in c.iter_mut().enumerate() { *v *= gain(k); } }
        let n = x[0].len();
        let mono: Vec<f32> = (0..n).map(|k| x[0][k] + x[1][k]).collect();
        let off = cents_off(&mono[(n / 3).min(n.saturating_sub((2.2 * sr) as usize))..], sr, s.note);
        let oc = octaves(&mono, sr, s.note);
        // the loop: its last `xf` frames turn into what comes before its start, where the two are most alike
        let start = (0.25 * sr) as usize;
        let xf = (((n - start) as f32 * 0.4) as usize).min((2.5 * sr) as usize);
        let le = n;
        let alike = |ls: usize, st: usize| -> f64 {
            let (p, q) = (&mono[le - xf..le], &mono[ls - xf..ls]);
            let (mut a, mut b, mut c) = (0.0f64, 0.0, 0.0);
            for k in (0..xf).step_by(st) { let (u, v) = (p[k] as f64, q[k] as f64); a += u * v; b += u * u; c += v * v; }
            a / (b * c).sqrt().max(1e-12)
        };
        let (lo, hi) = (start + xf, (start + xf + (0.4 * sr) as usize).min(le - xf));
        let best = (lo..hi).max_by(|a, b| alike(*a, 61).total_cmp(&alike(*b, 61))).unwrap();
        let ls = (best.saturating_sub(6).max(lo)..(best + 7).min(hi)).max_by(|a, b| alike(*a, 3).total_cmp(&alike(*b, 3))).unwrap();
        let rho = alike(ls, 1) as f32;
        for c in &mut x {
            let before: Vec<f32> = c[ls - xf..ls].to_vec();
            for (k, b) in before.iter().enumerate() {
                let t = k as f32 / xf as f32;
                let (u, v) = (1.0 - t, t);
                c[le - xf + k] = (c[le - xf + k] * u + b * v) / (u * u + v * v + 2.0 * u * v * rho).sqrt();
            }
            // it fades in softly: a bow's scratch, a key's click are no part of a pad
            let f = (0.12 * sr) as usize;
            for (k, v) in c[..f].iter_mut().enumerate() { let t = k as f32 / f as f32; *v *= t * t * (3.0 - 2.0 * t); }
            // a little past the loop's end, for reading between samples
            for k in 0..64 { let v = c[ls + k]; c.push(v); }
        }
        let top = x.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs()));
        if top > 0.9 { for v in x.iter_mut().flatten() { *v *= 0.9 / top; } }
        let file = format!("{} {:03}.wav", name, s.note);
        let mut b: Vec<u8> = vec![];
        let frames = x[0].len();
        let bytes = (frames * 4) as u32;
        b.extend(b"RIFF"); b.extend((36 + bytes).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes()); b.extend(2u16.to_le_bytes()); b.extend(au.rate.to_le_bytes()); b.extend((au.rate * 4).to_le_bytes()); b.extend(4u16.to_le_bytes()); b.extend(16u16.to_le_bytes());
        b.extend(b"data"); b.extend(bytes.to_le_bytes());
        for k in 0..frames { for c in &x { b.extend(((c[k] * 32767.0).round() as i16).to_le_bytes()); } }
        std::fs::write(out.join(&file), b).unwrap();
        println!("{name} {:>3}: {:>5.1} s, loop {:>4.1} s over {:>3.1} s, alike {rho:>5.2}, {off:>+6.1} ct, octaves {oc:>4.0?}, peak {top:.2}", s.note, n as f32 / sr, (le - ls) as f32 / sr, xf as f32 / sr);
        done.push((s.note, off, file, ls, le));
    }
    let mut t = format!("# ELEKTRON MULTI-SAMPLE MAPPING FORMAT\nversion = 0\nname = '{name}'\n");
    for (k, (n, off, file, ls, le)) in done.iter().enumerate() {
        let from = if k == 0 { 0 } else { (done[k - 1].0 + n) / 2 + 1 };
        t += &format!("\n[[key-zones]]\npitch = {from}\nkey-center = {:.3}\n\n[[key-zones.velocity-layers]]\nvelocity = 0.0\nstrategy = 'Forward'\n\n[[key-zones.velocity-layers.sample-slots]]\nsample = '{file}'\nloop-mode = 'Forward'\nkeep-looping-on-release = true\nloop-start = {ls}\nloop-end = {le}\nloop-crossfade = 0\n", *n as f32 + off / 100.0);
    }
    std::fs::write(out.join(format!("{name}.elmulti")), t).unwrap();
}
