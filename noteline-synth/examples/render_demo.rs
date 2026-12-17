//! Plays the metal demo song (four times round) through the built-in sounds into a WAV file, and
//! prints each column's level: `cargo run --release -p noteline-synth --example render_demo`.
//! `SONG=showcase` plays the showcase instead (once through), into showcase.wav; `SONG=demo` the drums demo the app
//! starts with, into demo.wav; `SONG=2-5-1` the 2-5-1 loop; `SONG=path/to/a.song` that one (the first four bars' columns, all of it
//! mixed), into song.wav. >2k and >5k: what is above 2 and 5 kHz, in dBFS (how bright a column is).
use noteline_core::model::Song;
use noteline_core::player::Player;
use noteline_synth::Synth;

fn render(song: &Song, bars: usize, sr: f32) -> (Vec<f32>, Vec<f32>) {
    let mut synth = Synth::new(sr);
    synth.follow(song);
    let mut p = Player::default();
    let t0 = 0.1;
    p.start_at(song, 0, 0.0, t0);
    let total = ((t0 + bars as f64 * song.bar_dur() + 2.0) * sr as f64) as usize;
    let block = 256;
    let (mut l, mut r) = (vec![0.0f32; total], vec![0.0f32; total]);
    let mut at = 0;
    while at < total {
        let n = block.min(total - at);
        let (start, end) = (at as f64 / sr as f64, (at + n) as f64 / sr as f64);
        let stop = start >= t0 + bars as f64 * song.bar_dur();
        if stop && p.playing { p.stop(start); }
        if !stop { p.schedule(song, end); }
        let evs: Vec<(usize, [u8; 3])> = p.drain(end).into_iter()
            .map(|e| ((((e.t - start) * sr as f64).round().max(0.0) as usize).min(n - 1), e.msg)).collect();
        synth.render_events(&mut l[at..at + n], &mut r[at..at + n], &evs);
        at += n;
    }
    (l, r)
}

fn main() {
    let sr = 48000.0;
    let which = std::env::var("SONG").unwrap_or_default();
    let file = which.ends_with(".song");
    let showcase = file || matches!(which.as_str(), "showcase" | "demo" | "2-5-1");
    let song = match which.as_str() { "showcase" => Song::showcase(), "demo" => Song::drum_demo(), "2-5-1" => Song::two_five_one(),
        f if file => Song::from_text(&std::fs::read_to_string(f).expect("the song file")).expect("a song"), _ => Song::metal_demo() };
    let bars = if showcase { song.seq.len() } else { 4 };
    let (l, r) = render(&song, bars, sr);
    let peak = l.iter().chain(&r).fold(0.0f32, |m, v| m.max(v.abs()));
    let rms = (l.iter().chain(&r).map(|v| v * v).sum::<f32>() / (2 * l.len()) as f32).sqrt();
    println!("mix: peak {:.2} ({:.1} dBFS), rms {:.1} dBFS", peak, 20.0 * peak.log10(), 20.0 * rms.log10());
    // each column alone (the others muted)
    for i in 0..song.tracks.len() {
        let mut s = song.clone();
        for (j, t) in s.tracks.iter_mut().enumerate() { t.mute = j != i; }
        let (l, r) = render(&s, bars.min(if file { 4 } else if showcase { bars } else { 2 }), sr);
        let pk = l.iter().chain(&r).fold(0.0f32, |m, v| m.max(v.abs()));
        let rm = (l.iter().chain(&r).map(|v| v * v).sum::<f32>() / (2 * l.len()) as f32).sqrt();
        let above = |hz: f32| { let k = 1.0 - (-std::f32::consts::TAU * hz / sr).exp(); let (mut a, mut b, mut e) = (0.0f32, 0.0f32, 0.0f32);
            for v in &l { a += (v - a) * k; let y = v - a; b += (y - b) * k; e += (y - b) * (y - b); } 10.0 * (e / l.len() as f32).max(1e-12).log10() };
        println!("  column {:>2} {:<6}: peak {:.1} dBFS, rms {:.1} dBFS, >2k {:.1}, >5k {:.1}", i + 1, song.track_name(i), 20.0 * pk.max(1e-9).log10(), 20.0 * rm.max(1e-9).log10(), above(2000.0), above(5000.0));
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/frames");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(match which.as_str() { "showcase" => "showcase.wav", "demo" => "demo.wav", "2-5-1" => "2-5-1.wav", _ if file => "song.wav", _ => "metal_demo.wav" });
    std::fs::write(&path, noteline_synth::wav(&l, &r, sr as u32)).unwrap();
    println!("wrote {}", path.display());
}
