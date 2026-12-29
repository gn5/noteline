//! Bug hunt 13 (2026-12-28), the sound engine.
use noteline_core::model::{Song, SOUNDS};
use noteline_synth::{multi, params, Blown, Synth};
use std::path::PathBuf;
const SR: f32 = 48000.0;
type Ev = (usize, [u8; 3]);

fn song(sound: &str, vals: &[(&str, f32)]) -> Song {
    let mut s = Song::metal_demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
    s.tracks[0].ch = 0;
    s.sound_set.clear();
    s.sound_set.insert((16, "master.rev_on".into()), 0.0);
    for (k, v) in vals { s.sound_set.insert((0, format!("{sound}.{k}")), *v); }
    s
}
fn render(s: &mut Synth, n: usize, ev: &[Ev]) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    s.render_events(&mut l, &mut r, ev);
    (l, r)
}
fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }
fn step(x: &[f32]) -> f32 { x.windows(2).fold(0.0, |m, w| m.max((w[1] - w[0]).abs())) }
fn peak(x: &[f32]) -> f32 { x.iter().fold(0.0, |m, v| m.max(v.abs())) }

/// One folder for all (the bank's root is one for the process).
fn root() -> PathBuf {
    static R: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/tmp/hunt13_synth");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        multi::bank::set_root(d.clone());
        d
    }).clone()
}
fn wav_f32(x: &[f32]) -> Vec<u8> {
    let d = (x.len() * 4) as u32;
    let mut o = b"RIFF".to_vec();
    o.extend((36 + d).to_le_bytes()); o.extend(b"WAVEfmt "); o.extend(16u32.to_le_bytes());
    o.extend(3u16.to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend(48000u32.to_le_bytes()); o.extend(192000u32.to_le_bytes());
    o.extend(4u16.to_le_bytes()); o.extend(32u16.to_le_bytes()); o.extend(b"data"); o.extend(d.to_le_bytes());
    for v in x { o.extend(v.to_le_bytes()); }
    o
}
fn instrument(name: &str, x: &[f32], lp: Option<(usize, usize, usize)>) -> String {
    let d = root().join(name);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("a.wav"), wav_f32(x)).unwrap();
    let l = lp.map_or(String::new(), |(s, e, x)| format!("loop-mode = 'Forward'\nloop-start = {s}\nloop-end = {e}\nloop-crossfade = {x}\n"));
    std::fs::write(d.join("a.elmulti"), format!("name = '{name}'\n[[key-zones]]\npitch = 57\nkey-center = 57.0\n[[key-zones.velocity-layers]]\nvelocity = 1.0\n[[key-zones.velocity-layers.sample-slots]]\nsample = 'a.wav'\n{l}")).unwrap();
    format!("{name}/a.elmulti")
}
fn sine(n: usize) -> Vec<f32> { (0..n).map(|i| 0.5 * (i as f32 * 220.0 / SR * std::f32::consts::TAU).sin()).collect() }
/// The multi sound as plain as it gets: the sample through an open filter, no effects.
fn multi_song(path: &str, more: &[(&str, f32)]) -> Song { let mut v = vec![("xf_mode", 0.0)]; v.extend_from_slice(more); let mut s = song("multi", &v); s.multis.insert(0, path.into()); s }

#[test]
fn a_repeated_note_on_a_multisample_doesnt_click() {
    let p = instrument("sine", &sine(48000 * 4), None);
    multi::bank::load_now(&p).unwrap();
    let mut bad = vec![];
    for (what, off) in [("struck again while held", None), ("let go 20 ms before", Some(960usize))] {
        for at in [9600 + 55usize, 12000 + 160] {
            let mut s = Synth::new(SR);
            s.follow(&multi_song(&p, &[]));
            let mut ev: Vec<Ev> = vec![(0, [0x90, 57, 100])];
            if let Some(o) = off { ev.push((at - o, [0x80, 57, 0])); }
            ev.push((at, [0x90, 57, 100]));
            let (l, _) = render(&mut s, 24000, &ev);
            let (own, j) = (step(&l[2000..8000]), step(&l[at - 5..at + 20]));
            // (it was ten times the sine's own; what is left is the filter starting over)
            if j > 3.5 * own { bad.push(format!("{what} at {at}: a step of {j:.3}, the sine's own {own:.3}")); }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn letting_go_inside_a_loop_s_crossfade_doesnt_click() {
    // a loop whose two ends are half a wave apart, crossfaded: smooth while it is held
    let p = instrument("looped", &sine(96000), Some((24000, 48109, 12000)));
    multi::bank::load_now(&p).unwrap();
    let mut worst = (0.0f32, 0);
    let mut own = 0.0;
    for off in (36200..48000).step_by(517) {
        let mut s = Synth::new(SR);
        s.follow(&multi_song(&p, &[("release", 500.0)]));
        let (l, _) = render(&mut s, 60000, &[(0, [0x90, 57, 100]), (off, [0x80, 57, 0])]);
        own = step(&l[2000..24000]);
        let j = step(&l[off - 5..off + 20]);
        if j > worst.0 { worst = (j, off); }
    }
    assert!(worst.0 < 2.0 * own, "let go at {}: a step of {:.3}, the sine's own {own:.3}", worst.1, worst.0);
}

#[test]
fn a_bad_number_in_a_sample_doesnt_silence_everything() {
    let mut x = sine(48000);
    x[1000] = f32::NAN;
    let p = instrument("nan", &x, None);
    multi::bank::load_now(&p).unwrap();
    let mut s = Synth::new(SR);
    let mut sg = multi_song(&p, &[]);
    sg.sound_set.clear();
    s.follow(&sg);
    render(&mut s, 48000, &[(0, [0x90, 57, 100]), (24000, [0x80, 57, 0])]);
    // another sound afterwards
    s.follow(&song("lead", &[]));
    let (l, _) = render(&mut s, 48000, &[(0, [0xB0, 120, 0]), (10, [0x90, 69, 100])]);
    assert!(l.iter().all(|v| v.is_finite()) && peak(&l) > 0.01, "finite {} peak {}", l.iter().all(|v| v.is_finite()), peak(&l));
}

#[test]
fn an_instrument_that_was_missing_plays_once_it_is_there() {
    let r = root();
    let sg = multi_song("later/a.elmulti", &[]);
    let mut s = Synth::new(SR);
    let play = |s: &mut Synth| { let mut p = 0.0f32; for k in 0..60 { s.follow(&sg); let (l, _) = render(s, 480, if k == 50 { &[(0, [0x90, 57, 100])] } else { &[] }); p = p.max(peak(&l)); std::thread::sleep(std::time::Duration::from_millis(5)); } p };
    assert_eq!(play(&mut s), 0.0);
    // the pack is copied into the library (or taken out of the trash), the app's list read again
    instrument("later", &sine(48000), None);
    assert!(r.join("later/a.elmulti").is_file());
    multi::bank::set_root(r);
    let p = play(&mut s);
    assert!(p > 0.01, "still silent: {p}, {:?}", matches!(multi::bank::state("later/a.elmulti"), noteline_core::multis::State::Failed(_)));
}

#[test]
fn the_ewi_s_own_sound_comes_back_without_old_echoes() {
    let sg = song("wind", &[("d_on", 1.0), ("d_mix", 100.0), ("d_fb", 60.0), ("d_mode", 1.0), ("d_duck", 0.0)]);
    let mut b = Blown::new(SR, 256);
    for k in 0..200 {
        b.follow(Some(&sg));
        b.play(if k == 0 { &[(0, [0xB0, 2, 127]), (0, [0x90, 60, 100])] } else { &[] }, 256);
    }
    // a plugin plays for ten seconds, then the own sound is back; nobody blows
    for _ in 0..(10.0 * SR / 256.0) as usize { b.follow(None); assert!(b.play(&[], 256).is_none()); }
    let mut p = 0.0f32;
    for _ in 0..200 { b.follow(Some(&sg)); let (l, r) = b.play(&[], 256).unwrap(); p = p.max(peak(l)).max(peak(r)); }
    assert!(p < 1e-3, "old echoes at {p}");
}

#[test]
fn a_breath_column_at_nothing_stays_at_nothing() {
    // a CC 2 column on its channel at 0 for a beat (sent once: the player sends changes), then a note under it
    let mut s = Synth::new(SR);
    let mut g = song("wind", &[]);
    (g.tracks[1].kind, g.tracks[1].ch) = (noteline_core::model::TrackKind::Cc(2), 0);
    s.follow(&g);
    let (l, _) = render(&mut s, 48000, &[(0, [0xB0, 2, 0]), (24000, [0x90, 60, 100])]);
    assert!(peak(&l) < 1e-3, "breath 0 plays at {}", peak(&l));
}

// ---------- scans (print; run with --ignored --nocapture) ----------
fn presets(sound: &str) -> Vec<String> { match &params(sound, 0)[0].fmt { noteline_core::sound::Fmt::Pick(n) => n.iter().map(|x| x.to_string()).collect(), _ => vec!["".into()] } }

/// The worst spike of the second difference near `at`, against the usual one around it.
fn spike(x: &[f32], at: usize, own: (usize, usize)) -> (f32, f32) {
    let d = |a: usize, b: usize| x[a..b].windows(3).fold(0.0f32, |m, w| m.max((w[2] - 2.0 * w[1] + w[0]).abs()));
    (d(at.saturating_sub(4), at + 40), d(own.0, own.1))
}

#[test]
#[ignore]
fn scan_clicks_levels_cpu() {
    for sound in SOUNDS.iter().skip(1).filter(|s| **s != "multi") {
        for (k, name) in presets(sound).iter().enumerate() {
            let mk = |more: &[(&str, f32)]| { let mut v = vec![("preset", k as f32), ("xf_mode", 0.0)]; v.extend_from_slice(more); let mut s = Synth::new(SR); s.follow(&song(sound, &v)); s };
            if *sound == "drums" { continue; }
            // the same key struck again while it rings, against its first strike and the held note
            let mut s = mk(&[]);
            let (l, _) = render(&mut s, 96000, &[(0, [0x90, 60, 100]), (30011, [0x80, 60, 0]), (30500, [0x90, 60, 100]), (60000, [0x90, 60, 100]), (80000, [0x80, 60, 0])]);
            let (a, own) = spike(&l, 60000, (50000, 59900));
            let (b, _) = spike(&l, 80000, (50000, 59900));
            let (c, _) = spike(&l, 30500, (50000, 59900));
            let first = spike(&l, 5, (50000, 59900)).0;
            let t = std::time::Instant::now();
            let mut s2 = mk(&[]);
            let ev: Vec<Ev> = (0..8).map(|i| (0, [0x90, 48 + 4 * i as u8, 100])).collect();
            let (c8, _) = render(&mut s2, 48000, &ev);
            let cpu = t.elapsed().as_secs_f32() * 100.0;
            let flag = |x: f32| if x > 4.0 * own.max(first).max(0.002) { "!" } else { "" };
            println!("{sound:9} {name:16} rms {:6.1} chord {:6.1} cpu {cpu:4.1}% own {own:.4} first {first:.4} again {a:.4}{} off {b:.4}{} rep {c:.4}{}", 20.0 * rms(&l[4800..28000]).max(1e-9).log10(), 20.0 * rms(&c8).max(1e-9).log10(), flag(a), flag(b), flag(c));
        }
    }
}

#[test]
#[ignore]
fn scan_block_sizes_and_rates() {
    for sound in SOUNDS.iter().skip(1).filter(|s| **s != "multi") {
        for (k, name) in presets(sound).iter().enumerate() {
            let sg = song(sound, &[("preset", k as f32)]);
            let notes: Vec<u8> = if *sound == "drums" { vec![36, 38, 43, 47] } else { vec![57, 64] };
            let run = |sr: f32, blk: &dyn Fn(usize) -> usize| {
                let mut s = Synth::new(sr);
                let n = (1.5 * sr) as usize;
                let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
                let evs: Vec<Ev> = notes.iter().map(|n| (0, [0x90, *n, 100])).chain(notes.iter().map(|n| ((0.8 * sr) as usize, [0x80, *n, 0]))).collect();
                let (mut at, mut i) = (0, 0);
                while at < n {
                    let e = (at + blk(i)).min(n); i += 1;
                    s.follow(&sg);
                    let ev: Vec<Ev> = evs.iter().filter(|x| x.0 >= at && x.0 < e).map(|x| (x.0 - at, x.1)).collect();
                    s.render_events(&mut l[at..e], &mut r[at..e], &ev);
                    at = e;
                }
                (l, r)
            };
            let a = run(48000.0, &|_| 512);
            let b = run(48000.0, &|i| 1 + (i * 7919) % 700);
            if a != b { println!("BLOCK {sound} {name}: differs by {}", a.0.iter().zip(&b.0).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()))); }
            let db = |x: &(Vec<f32>, Vec<f32>)| 10.0 * (rms(&x.0).powi(2) + rms(&x.1).powi(2)).max(1e-12).log10();
            let (d0, d1, d2) = (db(&a), db(&run(44100.0, &|_| 512)), db(&run(96000.0, &|_| 512)));
            if (d1 - d0).abs() > 1.5 || (d2 - d0).abs() > 1.5 { println!("RATE {sound} {name}: 48k {d0:.1} 44.1k {d1:.1} 96k {d2:.1}"); }
        }
    }
}

#[test]
#[ignore]
fn scan_settings_that_do_nothing() {
    for sound in SOUNDS.iter().skip(1).filter(|s| **s != "multi").chain(std::iter::once(&"wind")) {
        let ps = params(sound, 0);
        // everything on, half way
        let mut base: Vec<(String, f32)> = vec![];
        for p in ps.iter().skip(1) {
            let v = match &p.fmt { noteline_core::sound::Fmt::Pick(n) => if n.len() == 2 { 1.0 } else { p.default.max(1.0).min(p.max) }, _ => p.min + 0.4 * (p.max - p.min) };
            let v = match p.key { "mono" | "chord" | "table" | "para" | "nes" | "xf_mode" | "volume" | "gate" => p.default, "f_reset" => 0.0, _ => v };
            base.push((p.key.to_string(), v));
        }
        let go = |over: Option<(&str, f32)>| {
            let vals: Vec<(&str, f32)> = base.iter().map(|(k, v)| (k.as_str(), match over { Some((o, x)) if o == k => x, _ => *v })).collect();
            let mut s = Synth::new(SR);
            s.follow(&song(sound, &vals));
            let ev: Vec<Ev> = if *sound == "drums" { (0..48).map(|i| (i * 900, [0x90, 24 + i as u8, 110])).collect() } else { vec![(0, [0x90, 50, 100]), (0, [0xD0, 70, 0]), (0, [0xB0, 1, 60]), (0, [0xB0, 2, 80]), (0, [0xB0, 11, 80]), (12000, [0x90, 57, 90]), (12400, [0x80, 50, 0]), (30000, [0x80, 57, 0])] };
            render(&mut s, 60000, &ev).0
        };
        for p in ps.iter().skip(1) {
            let (a, b) = (go(Some((p.key, p.min))), go(Some((p.key, p.max))));
            if a == b { println!("NOTHING {sound} {} ({} {})", p.key, p.group, p.label); }
        }
    }
}

struct Rng(u64);
impl Rng {
    fn n(&mut self, n: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 33) as usize % n.max(1) }
    fn f(&mut self) -> f32 { self.n(1 << 20) as f32 / (1 << 20) as f32 }
}

mod counting {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    pub struct C;
    thread_local! { pub static ON: Cell<bool> = const { Cell::new(false) }; pub static N: Cell<usize> = const { Cell::new(0) }; }
    fn note() { let _ = ON.try_with(|c| if c.get() { N.with(|a| a.set(a.get() + 1)) }); }
    unsafe impl GlobalAlloc for C {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 { note(); System.alloc(l) }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) { note(); System.dealloc(p, l) }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { note(); System.realloc(p, l, n) }
    }
    pub fn count(f: impl FnOnce()) -> usize { N.with(|a| a.set(0)); ON.with(|c| c.set(true)); f(); ON.with(|c| c.set(false)); N.with(|a| a.get()) }
}
#[global_allocator]
static A: counting::C = counting::C;

/// Keys, breath, controllers, presets, sounds, switches and settings at random while it plays: always numbers, never past the
/// ceiling, nothing allocated or freed on the audio thread, and once every key is up it goes quiet and sleeps.
#[test]
fn random_playing_and_changing() {
    let env = |k: &str, d: usize| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let multis: Vec<String> = [("fz a", None), ("fz b", Some((24000, 48109, 12000)))].iter().map(|(n, l)| { let p = instrument(n, &sine(60000), *l); multi::bank::load_now(&p).unwrap(); p }).collect();
    let mut bad = vec![];
    for seed in 0..env("SEEDS", 24) as u64 {
        let mut r = Rng(0x9E37_79B9_7F4A_7C15 ^ (seed + 1).wrapping_mul(0x1234_5678_9ABC_DEF1));
        let sr = [44100.0, 48000.0, 96000.0][r.n(3)];
        let mut s = Synth::new(sr);
        let mut sound = SOUNDS[1 + r.n(SOUNDS.len() - 1)];
        let mut sg = song(sound, &[]);
        let mut down: Vec<u8> = vec![];
        let mut log: Vec<String> = vec![format!("{sound} at {sr}")];
        let (mut l, mut rr) = (vec![0.0f32; 1024], vec![0.0f32; 1024]);
        let mut worst = (0.0f32, 0);
        for k in 0..env("LEN", 500) {
            let mut ev: Vec<Ev> = Vec::with_capacity(64);
            let n = 16 + r.n(600);
            let mut at = 0;
            for _ in 0..r.n(3) {
                at += r.n(n - at);
                let key = [30, 45, 57, 60, 64, 67, 72, 84, 100][r.n(9)] as u8;
                match r.n(8) {
                    0..=2 => { ev.push((at, [0x90, key, 1 + r.n(127) as u8])); if !down.contains(&key) { down.push(key); } }
                    3 | 4 => if !down.is_empty() { let i = r.n(down.len()); let key = down.remove(i); ev.push((at, [0x80, key, 0])); },
                    5 => ev.push((at, [0xB0, [2, 11, 1, 74, 71, 20, 21, 22, 23, 94, 95, 5][r.n(12)], r.n(128) as u8])),
                    6 => ev.push((at, [[0xE0, 0xD0][r.n(2)], r.n(128) as u8, r.n(128) as u8])),
                    _ => if r.n(10) == 0 { ev.push((at, [0xB0, [120, 123][r.n(2)], 0])); down.clear(); },
                }
            }
            let ps = params(sound, 0);
            match r.n(24) {
                0 => { sound = SOUNDS[1 + r.n(SOUNDS.len() - 1)]; sg.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8; log.push(format!("{k}: sound {sound}")); }
                1 | 2 => { let p = r.n(ps[0].max as usize + 1); noteline_core::sound::set_preset(&mut sg, 0, sound, p); log.push(format!("{k}: preset {p}")); }
                3 | 4 => { let p = &ps[1 + r.n(ps.len() - 1)]; let v = p.min + (p.max - p.min) * r.f(); let v = if p.step >= 1.0 { v.round() } else { v }; sg.sound_set.insert((0, format!("{sound}.{}", p.key)), v); log.push(format!("{k}: {} {v}", p.key)); }
                5 => { let m = r.n(3) as f32; sg.sound_set.insert((0, format!("{sound}.xf_mode")), m); log.push(format!("{k}: cross {m}")); }
                6 => { let p = &multis[r.n(2)]; sg.multis.insert(0, p.clone()); }
                7 => s.set_hold(r.n(2) == 0),
                8 => sg.bpm = [40.0, 120.0, 300.0][r.n(3)],
                _ => {}
            }
            let a = counting::count(|| { s.follow(&sg); s.render_events(&mut l[..n], &mut rr[..n], &ev); });
            if a > 0 { bad.push(format!("seed {seed} block {k}: {a} allocations; {}", log.last().unwrap())); break; }
            if let Some(v) = l[..n].iter().chain(&rr[..n]).find(|v| !v.is_finite() || v.abs() > 1.01) { bad.push(format!("seed {seed} block {k}: {v}; {}", log.join(", "))); break; }
            let p = peak(&l[..n]); if p > worst.0 { worst = (p, k); }
        }
        // every key up: quiet in the end (settings that sing for ever on purpose turned down)
        let ev: Vec<Ev> = down.iter().map(|k| (0, [0x80, *k, 0])).collect();
        for key in ["d_fb", "d2_mix", "d_mix"] { sg.sound_set.insert((0, format!("{sound}.{key}")), 0.0); }
        s.midi([0xB0, 121, 0]);
        s.follow(&sg);
        s.render_events(&mut l, &mut rr, &ev);
        let mut t = 0.0;
        while s.busy() && t < 45.0 { s.follow(&sg); s.render(&mut l, &mut rr); t += 1024.0 / sr; }
        if s.busy() { bad.push(format!("seed {seed}: still awake after 45 s at {}; {}", peak(&l), log[log.len().saturating_sub(40)..].join(", "))); }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The kit at 96 kHz against 48: each drum as loud.
#[test]
fn drums_are_as_loud_at_every_rate() {
    let mut bad = vec![];
    for note in 36u8..48 {
        let lv = |sr: f32| { let mut s = Synth::new(sr); s.follow(&song("drums", &[])); let mut e = 0.0; for _ in 0..8 { let (l, r) = render(&mut s, sr as usize / 2, &[(0, [0x90, note, 110])]); e += rms(&l).powi(2) + rms(&r).powi(2); } 10.0 * (e / 8.0).log10() };
        let (a, b, c) = (lv(48000.0), lv(44100.0), lv(96000.0));
        println!("{note}: 48k {a:.1} 44.1k {b:.1} 96k {c:.1}");
        // (the china's noise goes through its saturation: what lies above hearing at 96 kHz takes some of it)
        if (a - c).abs() > if note == 45 { 2.2 } else { 1.5 } { bad.push(format!("{note}: 48k {a:.1} dB, 96k {c:.1}")); }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The bowed strings and reeds in tune at every rate (cents off, by the best lag).
#[test]
fn the_waveguides_are_in_tune_at_every_rate() {
    let mut bad = vec![];
    for w in 21..27 { for note in [40u8, 52, 64, 76] { for sr in [44100.0f32, 48000.0, 96000.0, 192000.0] {
        let mut s = Synth::new(sr);
        s.follow(&song("wind", &[("wave", w as f32), ("square", 0.0), ("d_mix", 0.0), ("ch_mix", 0.0), ("vibrato", 0.0), ("unison", 1.0)]));
        let n = sr as usize;
        let (l, _) = render(&mut s, n, &[(0, [0xB0, 2, 90]), (0, [0x90, note, 100])]);
        let x = &l[n / 2..];
        let hz = 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0);
        let pw = |c: f32| (1..=4).map(|h| { let f = hz as f64 * h as f64 * 2f64.powf(c as f64 / 1200.0); let (mut a, mut b) = (0.0f64, 0.0f64); for (i, v) in x.iter().enumerate() { let win = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / x.len() as f64).cos(); let t = std::f64::consts::TAU * f * i as f64 / sr as f64; a += *v as f64 * win * t.cos(); b += *v as f64 * win * t.sin(); } a * a + b * b }).sum::<f64>();
        let c = (-20..=20).map(|i| i as f32 * 2.0).max_by(|a, b| pw(*a).total_cmp(&pw(*b))).unwrap();
        if c.abs() > 9.0 { bad.push(format!("wave {w} note {note} at {sr}: {c} cents, rms {:.3}", rms(x))); }
    } } }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The amp's DC blocker (every tonal sound and the kit go through it) takes the same lows at any rate.
#[test]
fn a_low_note_has_its_low_end_at_96k() {
    let p = instrument("low", &sine(48000 * 4), None);
    multi::bank::load_now(&p).unwrap();
    // the 220 Hz sample played at 41 Hz (a bass's low E)
    let lv = |sr: f32| { let mut s = Synth::new(sr); s.follow(&multi_song(&p, &[])); let (l, _) = render(&mut s, sr as usize, &[(0, [0x90, 28, 100])]); 20.0 * rms(&l[sr as usize / 4..]).log10() };
    let (a, b, c) = (lv(44100.0), lv(48000.0), lv(96000.0));
    assert!((c - b).abs() < 1.0, "44.1k {a:.1} dB, 48k {b:.1}, 96k {c:.1}, 192k {:.1}", lv(192000.0));
}

/// The tempo moves a little (a tempo column's ramp, the host's) while echoes ring: no tick in them.
#[test]
fn a_tempo_change_doesnt_tick_in_the_echoes() {
    let p = instrument("echo", &sine(48000 * 4), None);
    multi::bank::load_now(&p).unwrap();
    let mut sg = multi_song(&p, &[("d_on", 1.0), ("d_mix", 100.0), ("d_fb", 90.0), ("d_mode", 1.0), ("d_time", 3.0)]);
    sg.bpm = 120.0;
    let mut s = Synth::new(SR);
    s.follow(&sg);
    let (_, _) = render(&mut s, 48000, &[(0, [0x90, 57, 100]), (40000, [0x80, 57, 0])]);
    let mut x = render(&mut s, 9600, &[]).0;
    let own = step(&x);
    let mut worst = (0.0f32, 0.0);
    for k in 1..=40 { sg.bpm = 120.0 + 0.5 * k as f64; s.follow(&sg); let l = render(&mut s, 256, &[]).0; let last = *x.last().unwrap(); let j = (l[0] - last).abs(); if j > worst.0 { worst = (j, sg.bpm); } x = l; }
    assert!(worst.0 < 2.5 * own, "at {} bpm a step of {:.3}, the echo's own {own:.3}", worst.1, worst.0);
}

/// A FLAC that says it is enormous: refused or read, never the end of the app. (Run alone: it may abort.)
#[test]
#[ignore]
fn a_flac_that_lies_about_its_length() {
    let d = root().join("flac");
    std::fs::create_dir_all(&d).unwrap();
    let mut b = b"fLaC".to_vec();
    b.extend([0x80, 0, 0, 34]);
    let mut s = [0u8; 34];
    s[10] = 0x0B; s[11] = 0xB8; s[12] = 0x0E; s[13] = 0xFF;      // 48 kHz, 8 channels, 16 bits, 2^36 - 1 frames
    s[14..18].fill(0xFF);
    b.extend(s); b.extend([0u8; 16]);
    std::fs::write(d.join("a.wav"), b).unwrap();
    std::fs::write(d.join("a.elmulti"), "[[key-zones]]\npitch = 57\n[[key-zones.velocity-layers]]\n[[key-zones.velocity-layers.sample-slots]]\nsample = 'a.wav'\n").unwrap();
    println!("{:?}", multi::bank::load_now("flac/a.elmulti").err());
}

#[test]
#[ignore]
fn scan_slurs_and_preset_changes() {
    // wind sounds: a slur, a quick one, CC 2 jumps; and every sound: presets walked with CROSSFADE always
    for (k, name) in presets("wind").iter().enumerate() {
        let mut s = Synth::new(SR);
        s.follow(&song("wind", &[("preset", k as f32)]));
        let (l, _) = render(&mut s, 60000, &[(0, [0xB0, 2, 80]), (0, [0x90, 57, 100]), (20000, [0x90, 69, 100]), (20050, [0x80, 57, 0]), (40000, [0x80, 69, 0]), (40300, [0x90, 60, 100]), (52000, [0xB0, 2, 0])]);
        let own = spike(&l, 5, (15000, 19900)).1.max(spike(&l, 5, (32000, 39900)).1).max(spike(&l, 5, (48000, 51900)).1);
        for (w, at) in [("slur", 20000), ("off-on", 40300), ("off", 40000), ("breath", 52000)] { let j = spike(&l, at, (0, 10)).0; if j > 3.5 * own && j > 0.003 { println!("CLICK wind {name} {w}: {j:.4} own {own:.4}"); } }
    }
    for sound in SOUNDS.iter().skip(1).filter(|s| !["multi", "drums"].contains(s)) {
        let n = presets(sound).len();
        let mut s = Synth::new(SR);
        let mk = |k: usize| song(sound, &[("preset", k as f32), ("xf_mode", 2.0), ("xf_sound", 400.0)]);
        s.follow(&mk(0));
        render(&mut s, 24000, &[(0, [0x90, 57, 100])]);
        for k in 1..n {
            let a = render(&mut s, 24000, &[]).0;
            s.follow(&mk(k));
            let b = render(&mut s, 24000, &[]).0;
            let j: Vec<f32> = a[23900..].iter().chain(&b[..200]).copied().collect();
            let (x, own) = (spike(&j, 100, (0, 95)).0, spike(&a, 0, (12000, 23900)).1.max(spike(&b, 0, (12000, 23900)).1));
            if x > 3.0 * own && x > 0.004 { println!("CLICK {sound} -> {}: {x:.4} own {own:.4}", presets(sound)[k]); }
        }
    }
}

#[test]
#[ignore]
fn scan_drum_changes() {
    // each drum setting moved while everything rings: the worst step against the plain run's
    let ps = params("drums", 0);
    let hits: Vec<Ev> = [24u8, 29, 28, 46, 47, 45].iter().map(|n| (0, [0x90, *n, 110])).collect();
    for p in ps.iter().skip(1) {
        let mut s = Synth::new(SR);
        s.follow(&song("drums", &[]));
        render(&mut s, 9000, &hits);
        let mut t = s_clone(&hits);
        let base = render(&mut t, 200, &[]).0;
        s.follow(&song("drums", &[(p.key, p.at(if p.default > (p.min + p.max) / 2.0 { 0.2 } else { 0.8 }))]));
        let l = render(&mut s, 200, &[]).0;
        let j = (l[0] - base[0]).abs();
        if j > 0.02 { println!("DRUM {} jumps {j:.3} (peak {:.2})", p.key, peak(&base)); }
    }
}
fn s_clone(hits: &[Ev]) -> Synth { let mut s = Synth::new(SR); s.follow(&song("drums", &[])); render(&mut s, 9000, hits); s }
