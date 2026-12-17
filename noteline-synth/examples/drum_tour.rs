//! The drum kit, kind by kind: each kind's four variations (octave below, the kit's own, one up, two up)
//! in turn, into target/frames/drum_tour.wav, with each hit's levels:
//! `cargo run --release -p noteline-synth --example drum_tour`.
use noteline_core::model::{Song, SOUNDS};
use noteline_core::sound::{drum_name, DRUM_KINDS};
use noteline_synth::Synth;

fn main() {
    let sr = 48000.0f32;
    let mut song = Song::metal_demo();
    for t in &mut song.tracks { t.sound = 0; }
    song.tracks[0].sound = SOUNDS.iter().position(|s| *s == "drums").unwrap() as u8;
    let ch = song.tracks[0].ch;
    let (mut l, mut r) = (vec![], vec![]);
    let gap = (sr * 0.45) as usize;
    for (k, kind) in DRUM_KINDS.iter().enumerate() {
        print!("{kind:7}");
        for v in 0..4u8 {
            let note = 24 + v * 12 + k as u8;
            let mut s = Synth::new(sr);
            s.follow(&song);
            let n = if v == 3 && k == 10 || k == 6 || k == 9 || k == 11 { gap * 3 } else { gap };
            let (mut a, mut b) = (vec![0.0; n], vec![0.0; n]);
            s.render_events(&mut a, &mut b, &[(0, [0x90 | ch, note, 110]), (gap / 2, [0x80 | ch, note, 0])]);
            let pk = a.iter().chain(&b).fold(0.0f32, |m, x| m.max(x.abs()));
            let w = (sr * 0.1) as usize;
            let rm = (a[..w].iter().chain(&b[..w]).map(|x| x * x).sum::<f32>() / (2 * w) as f32).sqrt();
            print!("  {:>15} {:5.1} {:5.1}", drum_name(note), 20.0 * pk.max(1e-9).log10(), 20.0 * rm.max(1e-9).log10());
            l.extend(a); r.extend(b);
        }
        println!();
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/frames");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("drum_tour.wav");
    std::fs::write(&path, noteline_synth::wav(&l, &r, sr as u32)).unwrap();
    println!("wrote {} (peak dBFS, rms dBFS of the first 100 ms)", path.display());
}
