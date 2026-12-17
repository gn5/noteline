//! The macro sound, model by model: a short phrase at TIMBRE 10, 50 and 90 % (COLOR 50 %), into
//! target/frames/macro_tour.wav, with each model's levels:
//! `cargo run --release -p noteline-synth --example macro_tour`.
use noteline_core::model::{Song, SOUNDS};
use noteline_synth::Synth;

fn main() {
    let sr = 48000.0f32;
    let mac = SOUNDS.iter().position(|s| *s == "macro").unwrap() as u8;
    let models = ["fold", "phase", "fm", "pluck", "sync", "swarm"];
    let (mut l, mut r) = (vec![], vec![]);
    let phrase = [48u8, 55, 60, 63, 67, 60];
    let step = (sr * 0.18) as usize;
    for (m, name) in models.iter().enumerate() {
        let (mut ml, mut mr) = (vec![], vec![]);
        for timbre in [10.0, 50.0, 90.0] {
            let mut song = Song::demo();
            for t in &mut song.tracks { t.sound = 0; }
            song.tracks[0].sound = mac;
            song.tracks[0].ch = 0;
            song.sound_set.insert((0, "macro.model".into()), m as f32);
            song.sound_set.insert((0, "macro.timbre".into()), timbre);
            let mut s = Synth::new(sr);
            s.follow(&song);
            let n = step * phrase.len() + (sr * 0.6) as usize;
            let (mut a, mut b) = (vec![0.0; n], vec![0.0; n]);
            let mut ev = vec![];
            for (i, p) in phrase.iter().enumerate() { ev.push((i * step, [0x90, *p, 100])); ev.push((i * step + step * 3 / 4, [0x80, *p, 0])); }
            s.render_events(&mut a, &mut b, &ev);
            ml.extend(a); mr.extend(b);
        }
        let pk = ml.iter().chain(&mr).fold(0.0f32, |x, v| x.max(v.abs()));
        let rm = (ml.iter().chain(&mr).map(|v| v * v).sum::<f32>() / (2 * ml.len()) as f32).sqrt();
        println!("{name:6} peak {:6.1} dBFS, rms {:6.1} dBFS", 20.0 * pk.max(1e-9).log10(), 20.0 * rm.max(1e-9).log10());
        l.extend(ml); r.extend(mr);
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/frames");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("macro_tour.wav");
    std::fs::write(&path, noteline_synth::wav(&l, &r, sr as u32)).unwrap();
    println!("wrote {}", path.display());
}
