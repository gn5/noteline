//! What a crossfade costs: eight notes held on a sound, as it is, while its settings glide, and while another preset comes in.
//! `cargo run --release -p noteline-synth --example xfade_cost`: the share of one core, 48 kHz, 128-frame blocks, and the worst
//! block (a block lasts 2.7 ms).
use noteline_core::model::{Song, SOUNDS};
use noteline_synth::Synth;

fn main() {
    println!("{:10} {:>8} {:>8} {:>8}   worst block (ms): held, the change", "", "held", "gliding", "crossing");
    for sound in ["lead", "synth", "guitar", "wave", "macro", "keys"] {
        let mut s = Song::metal_demo();
        for t in &mut s.tracks { t.sound = 0; }
        s.sound_set.clear();
        s.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
        let ch = s.tracks[0].ch;
        let key = |k: &str| (ch, format!("{sound}.xf_{k}"));
        for (k, v) in [("mode", 2.0), ("sound", 10000.0), ("set", 5000.0)] { s.sound_set.insert(key(k), v); }
        let mut y = Synth::new(48000.0);
        y.follow(&s);
        let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
        let on: Vec<(usize, [u8; 3])> = (0..8).map(|i| (0, [0x90 | ch, 45 + 4 * i, 90])).collect();
        y.render_events(&mut l, &mut r, &on);
        let mut run = |y: &mut Synth, s: &Song| {
            let t = std::time::Instant::now();
            let mut worst = 0.0f64;
            for _ in 0..1500 { let b = std::time::Instant::now(); y.follow(s); y.render_events(&mut l, &mut r, &[]); worst = worst.max(b.elapsed().as_secs_f64() * 1000.0); }
            (t.elapsed().as_secs_f64() / 4.0 * 100.0, worst)
        };
        let held = run(&mut y, &s);
        s.sound_set.insert((ch, format!("{sound}.volume")), -6.0);
        let glide = run(&mut y, &s);
        run(&mut y, &s);
        noteline_core::sound::set_preset(&mut s, ch, sound, 2);
        let cross = run(&mut y, &s);
        println!("{sound:10} {:7.1}% {:7.1}% {:7.1}%   {:.2} {:.2}", held.0, glide.0, cross.0, held.1, cross.1);
    }
}
