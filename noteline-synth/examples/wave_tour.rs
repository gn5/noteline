//! The wave sound, preset by preset: a melody and then a held chord (D minor), into
//! target/frames/wave_tour.wav, with each preset's levels (and the synth sound's, for comparison):
//! `cargo run --release -p noteline-synth --example wave_tour`.
use noteline_core::model::{Song, SOUNDS};
use noteline_synth::Synth;

fn main() {
    let sr = 48000.0f32;
    let wave = SOUNDS.iter().position(|s| *s == "wave").unwrap() as u8;
    let synth = SOUNDS.iter().position(|s| *s == "synth").unwrap() as u8;
    let presets = noteline_synth::params("wave", 0)[0].fmt;
    let names: Vec<String> = (0..12).map(|i| presets_name(&presets, i)).collect();
    let (mut l, mut r) = (vec![], vec![]);
    let melody = [62u8, 65, 69, 67, 65, 64, 62];
    let step = (sr * 0.32) as usize;
    let chord = [50u8, 57, 62, 65, 69];
    let one = |sound: u8, preset: Option<usize>| {
        let mut song = Song::demo();
        for t in &mut song.tracks { t.sound = 0; }
        song.tracks[0].sound = sound;
        song.tracks[0].ch = 0;
        if let Some(p) = preset { song.sound_set.insert((0, "wave.preset".into()), p as f32); }
        let mut s = Synth::new(sr);
        s.follow(&song);
        let held = (sr * 2.4) as usize;
        let n = step * melody.len() + held + (sr * 1.5) as usize;
        let (mut a, mut b) = (vec![0.0; n], vec![0.0; n]);
        let mut ev = vec![];
        for (i, p) in melody.iter().enumerate() { ev.push((i * step, [0x90, *p, 100])); ev.push((i * step + step * 9 / 10, [0x80, *p, 0])); }
        let t0 = step * melody.len();
        for p in chord { ev.push((t0, [0x90, p, 90])); ev.push((t0 + held, [0x80, p, 0])); }
        s.render_events(&mut a, &mut b, &ev);
        let pk = a.iter().chain(&b).fold(0.0f32, |x, v| x.max(v.abs()));
        let rm = (a.iter().chain(&b).map(|v| v * v).sum::<f32>() / (2 * a.len()) as f32).sqrt();
        (a, b, pk, rm)
    };
    let (_, _, pk, rm) = one(synth, None);
    println!("{:13} peak {:6.1} dBFS, rms {:6.1} dBFS", "(synth)", 20.0 * pk.log10(), 20.0 * rm.log10());
    for (p, name) in names.iter().enumerate() {
        let (a, b, pk, rm) = one(wave, Some(p));
        println!("{name:13} peak {:6.1} dBFS, rms {:6.1} dBFS", 20.0 * pk.max(1e-9).log10(), 20.0 * rm.max(1e-9).log10());
        l.extend(a); r.extend(b);
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/frames");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("wave_tour.wav");
    std::fs::write(&path, noteline_synth::wav(&l, &r, sr as u32)).unwrap();
    println!("wrote {}", path.display());
}

fn presets_name(f: &noteline_core::sound::Fmt, i: usize) -> String {
    match f { noteline_core::sound::Fmt::Pick(names) => names[i].to_string(), _ => i.to_string() }
}
