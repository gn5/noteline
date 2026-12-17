//! Synth stress (bug hunt 8, 2026-11-26): every preset of every sound, random and extreme settings, at three sample rates,
//! played hard (chords, aftertouch, bends, CC sweeps, CC 120 / 123, extreme notes): no NaN, no inf, nothing blowing up.
use noteline_core::model::{Song, SOUNDS, MASTER_CH};
use noteline_synth::{params, Synth};

fn song_with(sound: &str, vals: &[(String, f32)], master: &[(String, f32)]) -> Song {
    let mut s = Song::metal_demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
    s.tracks[0].ch = 0;
    s.sound_set.clear();
    for (k, v) in vals { s.sound_set.insert((0, format!("{sound}.{k}")), *v); }
    for (k, v) in master { s.sound_set.insert((MASTER_CH, format!("master.{k}")), *v); }
    s
}

struct Rng(u64);
impl Rng { fn next(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 40) as f32 / (1u64 << 24) as f32 } }

fn events() -> Vec<(usize, [u8; 3])> {
    let sr = 48000.0;
    let at = |t: f32| (t * sr) as usize;
    let mut ev = vec![(at(0.0), [0x90, 40, 127]), (at(0.0), [0x90, 64, 100]), (at(0.01), [0x90, 67, 90]), (at(0.02), [0x90, 96, 127]),
        (at(0.1), [0xD0, 100, 0]), (at(0.12), [0xA0, 64, 120])];
    for i in 0..20 { ev.push((at(0.2 + i as f32 * 0.02), [0xB0, 1, (i * 6) as u8])); ev.push((at(0.2 + i as f32 * 0.02), [0xE0, 0, (i * 6) as u8])); }
    for (i, cc) in [74u8, 71, 70, 79, 77, 80, 81, 82, 16, 17, 18, 19, 20, 21, 22].iter().enumerate() { ev.push((at(0.7 + i as f32 * 0.01), [0xB0, *cc, 127])); }
    ev.push((at(0.9), [0x90, 64, 0])); ev.push((at(0.9), [0x80, 40, 0])); ev.push((at(0.95), [0x90, 20, 127])); ev.push((at(0.96), [0x90, 108, 127]));
    ev.push((at(1.0), [0xB0, 123, 0]));
    ev.sort_by_key(|e| e.0);
    ev
}

fn check(sound: &str, vals: &[(String, f32)], master: &[(String, f32)]) -> Option<String> {
    let sr: f32 = std::env::var("SR").ok().and_then(|s| s.parse().ok()).unwrap_or(48000.0);
    let mut s = Synth::new(sr);
    s.follow(&song_with(sound, vals, master));
    let n = (1.6 * sr) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    s.render_events(&mut l, &mut r, &events());
    let peak = l.iter().chain(&r).fold(0.0f32, |m, v| if v.is_finite() { m.max(v.abs()) } else { f32::INFINITY });
    if !peak.is_finite() || peak > 8.0 { return Some(format!("{sound}: peak {peak} with {vals:?} master {master:?}")); }
    None
}

#[test]
fn random_settings_never_blow_up() {
    // a quick round by default; STRIDE=1 ROUNDS=40 (and SR=22050 / 192000) for every preset and more random settings
    let env = |k: &str, d: usize| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let (stride, rounds) = (env("STRIDE", 5).max(1), env("ROUNDS", 8));
    let mut bad = vec![];
    let mut rng = Rng(0x1234_5678_9abc_def1);
    for sound in SOUNDS.iter().skip(1) {
        let ps = params(sound, 0);
        let presets = ps[0].max as usize + 1;
        for preset in (0..presets).step_by(stride) {
            if let Some(b) = check(sound, &[("preset".into(), preset as f32)], &[]) { bad.push(b); }
        }
        for round in 0..rounds {
            let vals: Vec<(String, f32)> = ps.iter().skip(1).map(|p| {
                let x = match round { 0 => 0.0, 1 => 1.0, _ => rng.next() };
                let v = p.min + (p.max - p.min) * x;
                (p.key.to_string(), if p.step >= 1.0 { v.round() } else { v })
            }).collect();
            if let Some(b) = check(sound, &vals, &[]) { bad.push(b); }
        }
    }
    for b in &bad { println!("{b}"); }
    assert!(bad.is_empty(), "{} blowups", bad.len());
}

#[test]
fn random_master_settings_never_blow_up() {
    let mut bad = vec![];
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let ms = params("master", 0);
    for round in 0..40 {
        let vals: Vec<(String, f32)> = ms.iter().map(|p| {
            let x = match round { 0 => 0.0, 1 => 1.0, _ => rng.next() };
            let v = p.min + (p.max - p.min) * x;
            (p.key.trim_start_matches("master.").to_string(), if p.step >= 1.0 { v.round() } else { v })
        }).collect();
        if let Some(b) = check("lead", &[], &vals) { bad.push(b); }
    }
    for b in &bad { println!("{b}"); }
    assert!(bad.is_empty(), "{} blowups", bad.len());
}
