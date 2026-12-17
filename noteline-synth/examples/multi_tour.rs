//! A few multisamples from the library played through the multi sound: a scale up two octaves (soft to loud: the
//! velocity layers), then a held chord (loops, release), into target/frames/multi_tour.wav, with each one's levels.
//! `MULTI=<path under Multisamples>` (several: `;` between) plays those instead.
//!
//!     cargo run --release -p noteline-synth --example multi_tour

use std::path::PathBuf;
use noteline_core::model::{Song, SOUNDS};
use noteline_synth::Synth;

const SR: f32 = 48000.0;

fn main() {
    let root = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Documents/Noteline").join(noteline_core::multis::DIR);
    noteline_synth::multi::bank::set_root(root.clone());
    let picks: Vec<String> = match std::env::var("MULTI") {
        Ok(s) => s.split(';').map(str::to_string).collect(),
        Err(_) => {
            let all = noteline_core::multis::scan(&root);
            // the first instrument of each pack
            noteline_core::multis::packs(&all).iter().map(|(_, i)| all[*i].rel.clone()).collect()
        }
    };
    let (mut l, mut r) = (vec![], vec![]);
    for p in &picks {
        let t = std::time::Instant::now();
        if let Err(e) = noteline_synth::multi::bank::load_now(p) { println!("{p}: {e}"); continue; }
        let load = t.elapsed();
        let mut song = Song::metal_demo();
        for tr in &mut song.tracks { tr.sound = 0; }
        song.tracks[0].sound = SOUNDS.iter().position(|s| *s == "multi").unwrap() as u8;
        let ch = song.tracks[0].ch;
        song.multis.insert(ch, p.clone());
        let mut s = Synth::new(SR);
        s.follow(&song);
        let (mut pl, mut pr) = (vec![], vec![]);
        let mut play = |s: &mut Synth, secs: f32| {
            let n = (secs * SR) as usize;
            let (mut a, mut b) = (vec![0.0; n], vec![0.0; n]);
            s.follow(&song);
            s.render(&mut a, &mut b);
            pl.extend(a); pr.extend(b);
        };
        let st = 0x90 | ch;
        for (i, n) in [48u8, 50, 52, 53, 55, 57, 59, 60, 62, 64, 65, 67, 69, 71, 72].iter().enumerate() {
            let v = (30 + i * 6) as u8;
            s.midi([st, *n, v]); play(&mut s, 0.22); s.midi([st & 0x8F | 0x80, *n, 0]); play(&mut s, 0.03);
        }
        for n in [48u8, 55, 60, 64, 67] { s.midi([st, n, 100]); }
        play(&mut s, 2.0);
        for n in [48u8, 55, 60, 64, 67] { s.midi([0x80 | ch, n, 0]); }
        play(&mut s, 1.2);
        let peak = pl.iter().chain(&pr).fold(0.0f32, |m, x| m.max(x.abs()));
        let rms = (pl.iter().chain(&pr).map(|x| x * x).sum::<f32>() / (2 * pl.len()) as f32).sqrt();
        println!("{:<60} peak {:>6.1} dB  rms {:>6.1} dB  loaded in {:>4} ms{}", p, 20.0 * peak.log10(), 20.0 * rms.log10(), load.as_millis(),
            if peak < 1e-4 { "  ! silent" } else if peak > 0.97 { "  ! clips" } else { "" });
        l.extend(pl); r.extend(pr);
    }
    std::fs::create_dir_all("target/frames").unwrap();
    std::fs::write("target/frames/multi_tour.wav", noteline_synth::wav(&l, &r, SR as u32)).unwrap();
    println!("target/frames/multi_tour.wav ({:.0} s)", l.len() as f32 / SR);
}
