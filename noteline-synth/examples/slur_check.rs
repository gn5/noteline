//! What a quick change of note does to the wind sounds beyond the notes themselves: clicks (2026-12-23, Guillaume: "weird
//! transients when switching notes too fast"). Each sound plays slurs `GAP` ms apart, a half-way fingering 6 ms long before
//! some of them, as an EWI with its key delay at 0 sends them; what is above the tone in the 6 ms after each change is
//! compared with the loudest such moment of the same notes held. `cargo run --release -p noteline-synth --example slur_check`;
//! SET="wi_edge=0,k_depth=0" = settings to try, ONLY=name, ORDER=off (the old note's off comes before the new one's on).
use noteline_core::model::{Song, SOUNDS};
use noteline_core::sound::Fmt;
use noteline_synth::{params, Synth};
const SR: f32 = 48000.0;
fn synth(p: usize) -> Synth {
    let mut song = Song::demo();
    for t in &mut song.tracks { t.sound = 0; }
    (song.tracks[0].sound, song.tracks[0].ch) = (SOUNDS.iter().position(|s| *s == "wind").unwrap() as u8, 0);
    song.sound_set.clear();
    if p > 0 { song.sound_set.insert((0, "wind.preset".into()), p as f32); }
    for k in ["d_mix", "ch_mix", "send"] { song.sound_set.insert((0, format!("wind.{k}")), 0.0); }
    for kv in std::env::var("SET").unwrap_or_default().split(',').filter(|s| !s.is_empty()) { let (k, v) = kv.split_once('=').unwrap(); song.sound_set.insert((0, format!("wind.{k}")), v.parse().unwrap()); }
    let mut s = Synth::new(SR);
    s.follow(&song);
    s
}
fn play(s: &mut Synth, ms: f32, out: &mut Vec<f32>) {
    let n = (ms * SR / 1000.0) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    s.render(&mut l, &mut r);
    out.extend(l.iter().zip(&r).map(|(a, b)| (a + b) / 2.0));
}
/// What is above `hz` (four one-pole-pairs' worth), as power in 1 ms steps.
fn above(x: &[f32], hz: f32) -> Vec<f32> {
    let mut y = x.to_vec();
    for q in [0.54f32, 1.31] {
        let w = std::f32::consts::TAU * hz / SR; let (c, a) = (w.cos(), w.sin() / (2.0 * q));
        let (b0, b1, a1, a2) = ((1.0 + c) / 2.0 / (1.0 + a), -(1.0 + c) / (1.0 + a), -2.0 * c / (1.0 + a), (1.0 - a) / (1.0 + a));
        let (mut z1, mut z2) = (0.0, 0.0);
        for v in &mut y { let x = *v; let o = b0 * x + z1; z1 = b1 * x - a1 * o + z2; z2 = b0 * x - a2 * o; *v = o; }
    }
    y.chunks(48).map(|w| w.iter().map(|v| v * v).sum::<f32>() / w.len() as f32).collect()
}
fn main() {
    let Fmt::Pick(names) = params("wind", 0)[0].fmt else { panic!() };
    let off_first = std::env::var("ORDER").is_ok_and(|o| o == "off");
    let only = std::env::var("ONLY").ok();
    let tune = [57u8, 64, 62, 69, 60, 72, 67, 74, 55, 62];
    let ps: Vec<usize> = (0..names.len()).filter(|p| only.as_ref().is_none_or(|o| names[*p] == o)).collect();
    let mut rows: Vec<(f32, f32, f32, usize)> = std::thread::scope(|sc| {
        let hs: Vec<_> = ps.chunks(ps.len().div_ceil(6)).map(|c| sc.spawn(move || c.iter().map(|&p| {
            // the notes held: how much is above 3 and 7 kHz at the loudest millisecond
            let mut held = [[0.0f32; 2]; 128];
            let mut level = 0.0f32;
            for n in tune.iter().flat_map(|n| [*n, n + 5]) { let mut s = synth(p); let mut x = vec![]; s.midi([0xB0, 2, 90]); s.midi([0x90, n, 127]); play(&mut s, 500.0, &mut x);
                let x = &x[12000..]; level = level.max(x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32);
                for (k, hz) in [3000.0, 7000.0].iter().enumerate() { held[n as usize][k] = above(x, *hz)[10..].iter().cloned().fold(0.0, f32::max); } }
            let mut worst = [-99.0f32; 3];
            for (gi, (gap, stray)) in [(120.0, false), (45.0, false), (90.0, true)].into_iter().enumerate() {
                let mut s = synth(p); let mut x = vec![]; let mut at = vec![];
                s.midi([0xB0, 2, 90]); s.midi([0x90, tune[0], 127]); play(&mut s, 400.0, &mut x);
                let mut was = tune[0];
                let mut go = |s: &mut Synth, x: &mut Vec<f32>, n: u8| { if off_first { s.midi([0x80, was, 0]); s.midi([0x90, n, 127]); } else { s.midi([0x90, n, 127]); s.midi([0x80, was, 0]); } at.push((x.len() / 48, was, n)); was = n; };
                for k in 1..40 { let n = tune[k % 10];
                    if stray { go(&mut s, &mut x, n + 5); play(&mut s, 6.0, &mut x); }
                    go(&mut s, &mut x, n); play(&mut s, gap + (k % 7) as f32 * 0.37, &mut x); }
                let mut d = vec![];
                for (k, hz) in [3000.0, 7000.0].iter().enumerate() { let a = above(&x, *hz);
                    for (i, w, n) in &at { let m = a[*i..(*i + 6).min(a.len())].iter().cloned().fold(0.0, f32::max);
                        let h = held[*w as usize][k].max(held[*n as usize][k]).max(level * 1e-6);
                        d.push(10.0 * (m / h).log10()); } }
                d.sort_by(|a, b| b.total_cmp(a));
                worst[gi] = d[d.len() / 10];       // the tenth worst in a hundred
            }
            (worst[0], worst[1], worst[2], p)
        }).collect::<Vec<_>>())).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    rows.sort_by(|a, b| b.0.max(b.1).max(b.2).total_cmp(&a.0.max(a.1).max(a.2)));
    let n = rows.len() as f32;
    println!("dB over the same notes held (slow slurs, fast ones, with half-way fingerings): mean {:.1} {:.1} {:.1}", rows.iter().map(|r| r.0).sum::<f32>() / n, rows.iter().map(|r| r.1).sum::<f32>() / n, rows.iter().map(|r| r.2).sum::<f32>() / n);
    for (a, b, c, p) in rows.iter().take(std::env::var("TOP").ok().and_then(|t| t.parse().ok()).unwrap_or(14)) { println!("{:<16} {a:>6.1} {b:>6.1} {c:>6.1}", names[*p]); }
}
