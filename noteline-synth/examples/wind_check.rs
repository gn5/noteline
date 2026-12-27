//! The wind sound's presets, in numbers: A4 held while the breath (CC 2) goes up a step a second (16, 32 … 112, 127), then the
//! plate (CC 11) at 64 and 127.
//!
//!     cargo run --release -p noteline-synth --example wind_check          every preset: the level at each breath, and how bright
//!     PRESET="breath saw" cargo run …                                     one, with its harmonics (dB under the first) and the pitch
//!     SET="cutoff=700 wi_cut=4" …                                         settings on top;  WAV=1 writes target/frames/wind_<preset>.wav
//!
//!     RANGE=1 …                                                           the A of each octave, A1 to A6, at a soft breath (40) and a full one (100):
//!                                                                         BRIGHT, then how loud it seems; with FAST=1 one line of numbers a sound
//!     HARM=1 …                                                            the first twelve harmonics (dB from the first) of six notes, C4 to Bb5, held at a
//!                                                                         breath of 100 (BREATH=n), and how wide it is: the difference of the sides against their sum
//!     CLEAR=1 …                                                            two notes a tritone apart in turn, slurred, three a second, in five octaves (A1 ..
//!                                                                         A5): how far (dB) the note left behind lies under the one playing; then dry
//!                                                                         (no echoes), and how wide it is (sides against middle)
//!
//! BRIGHT is where the middle of the spectrum lies (Hz, by level), PEAK the loudest sample (dBFS), at all the breath,
//! LOUD how loud it seems over two octaves of slurred notes at a breath of 100 (the presets are levelled by it), EVEN how
//! many dB lie between the loudest and the softest of those notes.
use noteline_core::model::{Song, SOUNDS};
use noteline_core::sound::Fmt;
use noteline_synth::{params, Synth};

const SR: f32 = 48000.0;
const HS: [usize; 14] = [1, 2, 3, 4, 5, 6, 8, 10, 12, 16, 20, 24, 32, 40];
fn db(x: f32) -> f32 { 20.0 * x.max(1e-9).log10() }
/// The level of `f` Hz in `x` (a Hann window, Goertzel).
fn level(x: &[f32], f: f32) -> f32 {
    let w = std::f64::consts::TAU * (f / SR) as f64;
    let (c, mut s1, mut s2) = (2.0 * w.cos(), 0.0f64, 0.0f64);
    for (i, v) in x.iter().enumerate() {
        let h = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / x.len() as f64).cos();
        let s = *v as f64 * h + c * s1 - s2;
        (s2, s1) = (s1, s);
    }
    (4.0 * (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0).sqrt() / x.len() as f64) as f32
}

/// The power at each frequency of `x` (a Hann window; a power of two long), bins of SR / len.
fn power(x: &[f32]) -> Vec<f32> {
    let n = x.len();
    let mut a: Vec<(f32, f32)> = (0..n).map(|i| { let j = i.reverse_bits() >> (usize::BITS - n.trailing_zeros()); (x[j] * (0.5 - 0.5 * (std::f32::consts::TAU * j as f32 / n as f32).cos()), 0.0) }).collect();
    let mut m = 1;
    while m < n {
        for k in 0..m {
            let (sn, cs) = (-std::f32::consts::PI * k as f32 / m as f32).sin_cos();
            for i in (k..n).step_by(2 * m) {
                let ((ur, ui), (br, bi)) = (a[i], a[i + m]);
                let (vr, vi) = (br * cs - bi * sn, br * sn + bi * cs);
                (a[i], a[i + m]) = ((ur + vr, ui + vi), (ur - vr, ui - vi));
            }
        }
        m *= 2;
    }
    a[..n / 2].iter().map(|(r, i)| r * r + i * i).collect()
}

/// How bright and how loud each preset is from octave to octave: a piano gets brighter all the way up, evenly.
fn range(names: &[&str], idx: usize, over: &[(String, f32)], one: Option<&str>) {
    println!("{:65} how loud at 40 | at 100", " A1 .. A6: BRIGHT at 40 | at 100");
    let run = |p: usize| {
        let mut song = Song::demo();
        for t in &mut song.tracks { t.sound = 0; }
        (song.tracks[0].sound, song.tracks[0].ch) = (idx as u8, 0);
        song.sound_set.clear();
        if p > 0 { song.sound_set.insert((0, "wind.preset".into()), p as f32); }
        for (k, v) in over { song.sound_set.insert((0, format!("wind.{k}")), *v); }
        let n = (0.75 * SR) as usize;
        let mut out = [[(0.0f32, 0.0f32); 6]; 2];
        for (b, row) in out.iter_mut().enumerate() { for (o, got) in row.iter_mut().enumerate() {
            let (mut s, key) = (Synth::new(SR), 33 + 12 * o as u8);
            s.follow(&song);
            s.midi([0xB0, 2, [40, 100][b]]);
            s.midi([0x90, key, 127]);
            let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
            s.render(&mut l, &mut r);
            let f0 = 440.0 * 2f32.powf((key as f32 - 69.0) / 12.0);
            // (each harmonic with all that beats around it: the detuned ones too, left and right apart)
            let (pl, pr) = (power(&l[n - 16384..]), power(&r[n - 16384..]));
            let (mut a, mut c) = (0.0, 0.0);
            for h in 1..=80 {
                let (f, bin) = (f0 * h as f32, SR / 16384.0);
                if f > 16000.0 { break; }
                let v = (((f - f0 / 2.0) / bin) as usize..((f + f0 / 2.0) / bin) as usize).map(|i| pl[i] + pr[i]).sum::<f32>().sqrt();
                a += v * f; c += v;
            }
            let mut e = 0.0;
            for x in [&l, &r] { let (mut lo, mut mid) = (0.0f32, 0.0f32); for (i, v) in x[n - 16384..].iter().enumerate() { lo += (v - lo) * 0.013; mid += (v - lo - mid) * 0.18; let y = (v - lo) + 0.6 * (v - lo - mid); if i > 4000 { e += y * y; } } }
            *got = (a / c.max(1e-9), db((e / (2.0 * 12384.0)).sqrt()));
        } }
        out
    };
    let todo: Vec<usize> = (0..names.len()).filter(|p| one.is_none_or(|o| o == names[*p])).collect();
    // (side by side, a few at a time)
    for part in todo.chunks(6) {
        let got: Vec<_> = std::thread::scope(|t| part.iter().map(|p| t.spawn(|| run(*p))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
        for (p, o) in part.iter().zip(got) {
            let b = |r: &[(f32, f32); 6]| r.map(|x| format!("{:>5.0}", x.0)).join("");
            let l = |r: &[(f32, f32); 6]| r.map(|x| format!("{:>4.0}", x.1)).join("");
            println!("{:<16} {} |{}   {} |{}", names[*p], b(&o[0]), b(&o[1]), l(&o[0]), l(&o[1]));
        }
    }
}

/// The harmonics of a held note, as a recording of one is measured: the peaks of a long window.
fn harmonics(name: &str, p: usize, idx: usize, over: &[(String, f32)], breath: u8) {
    let mut song = Song::demo();
    for t in &mut song.tracks { t.sound = 0; }
    (song.tracks[0].sound, song.tracks[0].ch) = (idx as u8, 0);
    song.sound_set.clear();
    if p > 0 { song.sound_set.insert((0, "wind.preset".into()), p as f32); }
    for (k, v) in over { song.sound_set.insert((0, format!("wind.{k}")), *v); }
    println!("{name}");
    for key in [60u8, 65, 69, 73, 78, 82] {
        let mut s = Synth::new(SR);
        s.follow(&song);
        s.midi([0xB0, 2, breath]);
        s.midi([0x90, key, 127]);
        let n = (1.5 * SR) as usize;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        s.render(&mut l, &mut r);
        let mix = |g: f32| power(&(n - 32768..n).map(|i| (l[i] + g * r[i]) / 2.0).collect::<Vec<f32>>());
        let (mid, side) = (mix(1.0), mix(-1.0));
        let f0 = 440.0 * 2f32.powf((key as f32 - 69.0) / 12.0);
        let bin = SR / 32768.0;
        let at = |p: &[f32], h: usize| { let k = (f0 * h as f32 / bin) as usize; let w = 6 + h; 10.0 * p[k - w..=(k + w).min(p.len() - 1)].iter().fold(1e-9f32, |m, x| m.max(*x)).log10() };
        let sum = |p: &[f32]| 10.0 * p.iter().sum::<f32>().max(1e-9).log10();
        let first = at(&mid, 1);
        println!("  {f0:>4.0} Hz |{} | side {:>4.0} | level {:>5.1}", (1..=12).map(|h| format!("{:>4.0}", at(&mid, h) - first)).collect::<String>(), sum(&side) - sum(&mid),
            db((l[n - 32768..].iter().chain(&r[n - 32768..]).map(|x| x * x).sum::<f32>() / 65536.0).sqrt()));
    }
}

/// How well each note stands apart from the one before it.
fn clear(names: &[&str], idx: usize, over: &[(String, f32)], one: Option<&str>) {
    println!("{:<16} {:>30} | {:>30} | side", "", "A1 .. A5, with its echoes", "dry");
    let song_of = |p: usize, dry: bool| {
        let mut song = Song::demo();
        for t in &mut song.tracks { t.sound = 0; }
        (song.tracks[0].sound, song.tracks[0].ch) = (idx as u8, 0);
        song.sound_set.clear();
        if p > 0 { song.sound_set.insert((0, "wind.preset".into()), p as f32); }
        for (k, v) in over { song.sound_set.insert((0, format!("wind.{k}")), *v); }
        if dry { song.sound_set.insert((0, "wind.d_on".into()), 0.0); }
        song
    };
    let run = |p: usize, dry: bool| {
        let song = song_of(p, dry);
        let mut side = 0.0;
        let got: [f32; 5] = std::array::from_fn(|o| {
            let (mut s, low) = (Synth::new(SR), 33 + 12 * o as u8);
            s.follow(&song);
            s.midi([0xB0, 2, 90]);
            let n = (0.32 * SR) as usize;
            let hz = |k: u8| 440.0 * 2f32.powf((k as f32 - 69.0) / 12.0);
            let (mut new, mut old, mut mid, mut sd) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for k in 0..14 {
                let (key, last) = (low + if k % 2 == 0 { 0 } else { 6 }, low + if k % 2 == 0 { 6 } else { 0 });
                s.midi([0x90, key, 127]);
                if k > 0 { s.midi([0x80, last, 0]); }
                let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
                s.render(&mut l, &mut r);
                if k < 6 { continue; }
                for (a, b) in l.iter().zip(&r) { mid += (a + b) * (a + b); sd += (a - b) * (a - b); }
                let from = (0.07 * SR) as usize;
                let (pl, pr) = (power(&l[from..from + 8192]), power(&r[from..from + 8192]));
                let bin = SR / 8192.0;
                let at = |f: f32| { let i = (f / bin).round() as usize; (i.saturating_sub(1)..=i + 1).map(|i| pl[i] + pr[i]).sum::<f32>() };
                for h in 1..=8 {
                    let (f, g) = (hz(key) * h as f32, hz(last) * h as f32);
                    new += at(f);
                    let off = (g / hz(key) - (g / hz(key)).round()).abs() * hz(key);
                    if off > 5.0 * bin || off > 0.25 * hz(key) { old += at(g); }
                }
            }
            if o == 2 { side = 10.0 * (sd / mid).log10(); }
            10.0 * (new / old.max(1e-9)).log10()
        });
        (got, side)
    };
    let todo: Vec<usize> = (0..names.len()).filter(|p| one.is_none_or(|o| o == names[*p])).collect();
    for part in todo.chunks(6) {
        let got: Vec<_> = std::thread::scope(|t| part.iter().map(|p| t.spawn(|| (run(*p, false), run(*p, true)))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
        for (p, (wet, dry)) in part.iter().zip(got) {
            let f = |r: &[f32; 5]| r.map(|x| format!("{x:>6.1}")).join("");
            println!("{:<16} {} | {} | {:>5.1}", names[*p], f(&wet.0), f(&dry.0), dry.1);
        }
    }
}

fn main() {
    let var = |k: &str| std::env::var(k).ok();
    let idx = SOUNDS.iter().position(|s| *s == "wind").unwrap();
    let Fmt::Pick(names) = params("wind", 0)[0].fmt else { return };
    let over: Vec<(String, f32)> = var("SET").map(|s| s.split_whitespace().filter_map(|k| { let (a, b) = k.split_once('=')?; Some((a.to_string(), b.parse().ok()?)) }).collect()).unwrap_or_default();
    let one = var("PRESET");
    if var("RANGE").is_some() { return range(names, idx, &over, one.as_deref()); }
    if var("CLEAR").is_some() { return clear(names, idx, &over, one.as_deref()); }
    if var("HARM").is_some() {
        let b = var("BREATH").and_then(|b| b.parse().ok()).unwrap_or(100);
        for (p, name) in names.iter().enumerate() { if one.as_ref().is_none_or(|o| o == name) { harmonics(name, p, idx, &over, b); } }
        return;
    }
    println!("{:<16} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} | {:>6} {:>6} {:>6} {:>6} {:>5}", "breath", 16, 48, 80, 96, 112, 127, "peak", "bright", "at 48", "loud", "even");
    for (p, name) in names.iter().enumerate() {
        if one.as_ref().is_some_and(|o| o != name) { continue; }
        let mut song = Song::demo();
        for t in &mut song.tracks { t.sound = 0; }
        (song.tracks[0].sound, song.tracks[0].ch) = (idx as u8, 0);
        song.sound_set.clear();
        if p > 0 { song.sound_set.insert((0, "wind.preset".into()), p as f32); }
        for (k, v) in &over { song.sound_set.insert((0, format!("wind.{k}")), *v); }
        let mut s = Synth::new(SR);
        s.follow(&song);
        s.midi([0xB0, 2, 0]);
        s.midi([0x90, 69, 127]);
        let (mut l, mut r) = (vec![], vec![]);
        for k in 0..10 {
            if k < 8 { s.midi([0xB0, 2, ((k + 1) * 16).min(127) as u8]); } else { s.midi([0xB0, 11, [64, 127][k - 8]]); }
            let (mut a, mut b) = (vec![0.0; SR as usize], vec![0.0; SR as usize]);
            s.render(&mut a, &mut b);
            l.extend(a); r.extend(b);
        }
        let mono: Vec<f32> = l.iter().zip(&r).map(|(a, b)| (a + b) / 2.0).collect();
        let at = |k: usize| { let a = (k as f32 * SR + 0.4 * SR) as usize; a..a + (0.5 * SR) as usize };
        let rms = |k: usize| db((at(k).map(|i| (l[i] * l[i] + r[i] * r[i]) / 2.0).sum::<f32>() / (0.5 * SR)).sqrt());
        // the middle of the spectrum, by the harmonics' levels (A4's own, and between: a fifth, a sub)
        let bright = |k: usize| { let w = &mono[at(k)][..16384]; let (mut a, mut b) = (0.0, 0.0); for h in 1..80 { let f = 220.0 * h as f32; let v = level(w, f); a += v * f; b += v; } a / b.max(1e-9) };
        let peak = db(l[7 * SR as usize..8 * SR as usize].iter().chain(&r[7 * SR as usize..8 * SR as usize]).fold(0.0f32, |m, x| m.max(x.abs())));
        // as loud as it seems (what is above 1.5 kHz counts more, what is under 100 Hz less) over two octaves of slurred notes
        // at a breath of 100: the notes' mean, and how far the loudest is from the softest
        let (loud, even) = {
            let mut s = Synth::new(SR);
            s.follow(&song);
            s.midi([0xB0, 2, 100]);
            let n = (0.3 * SR) as usize;
            let (mut lv, mut lp) = (vec![], [(0.0f32, 0.0f32); 2]);
            for k in 0..28u8 {
                let note = if k < 3 { 60 } else { 45 + k };       // the first three let the filter and the echoes come up
                if k == 0 || k > 2 { s.midi([0x90, note, 127]); }
                if k > 2 { s.midi([0x80, if k == 3 { 60 } else { note - 1 }, 0]); }
                let (mut a, mut b) = (vec![0.0; n], vec![0.0; n]);
                s.render(&mut a, &mut b);
                let mut e = 0.0;
                for (x, (lo, mid)) in [&a, &b].into_iter().zip(&mut lp) { for (i, v) in x.iter().enumerate() {
                    *lo += (v - *lo) * 0.013; *mid += (v - *lo - *mid) * 0.18;
                    let y = (v - *lo) + 0.6 * (v - *lo - *mid);
                    if i > n / 4 { e += y * y; }
                } }
                if k > 2 { lv.push(db((e / (1.5 * n as f32)).sqrt())); }
            }
            (lv.iter().sum::<f32>() / lv.len() as f32, lv.iter().fold(-99.0f32, |m, x| m.max(*x)) - lv.iter().fold(99.0f32, |m, x| m.min(*x)))
        };
        println!("{name:<16} {:>6.1} {:>6.1} {:>6.1} {:>6.1} {:>6.1} {:>6.1} | {peak:>6.1} {:>6.0} {:>6.0} {loud:>6.1} {even:>5.1}", rms(0), rms(2), rms(4), rms(5), rms(6), rms(7), bright(7), bright(2));
        if one.is_some() {
            println!("step   rms cents  {}", HS.map(|h| format!("{h:>4}")).join(" "));
            for k in 0..10 {
                let w = &mono[at(k)][..16384];
                let cents = (-30..=30).max_by(|a, b| level(w, 440.0 * 2f32.powf(*a as f32 / 1200.0)).total_cmp(&level(w, 440.0 * 2f32.powf(*b as f32 / 1200.0)))).unwrap();
                let f = 440.0 * 2f32.powf(cents as f32 / 1200.0);
                let h0 = db(level(&w[..8192], f));
                println!("{:>4} {:>5.1} {cents:>5}  {}", if k < 8 { ((k + 1) * 16).min(127) } else { [64, 127][k - 8] }, rms(k), HS.map(|h| format!("{:>4.0}", db(level(&w[..8192], f * h as f32)) - h0)).join(" "));
            }
        }
        if var("WAV").is_some() {
            std::fs::create_dir_all("target/frames").unwrap();
            let path = format!("target/frames/wind_{}.wav", name.replace(' ', "_"));
            std::fs::write(&path, noteline_synth::wav(&l, &r, SR as u32)).unwrap();
            println!("wrote {path}");
        }
    }
}
