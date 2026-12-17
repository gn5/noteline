mod scratch;
use noteline_core::model::*;
use noteline_core::{App, Key, Mods};
use std::panic::{catch_unwind, AssertUnwindSafe};

#[derive(Clone, Copy, Debug)]
enum Ev { Down(Key, Mods), Up(Key) }

const KEYS: &[Key] = &[Key::Up, Key::Down, Key::Left, Key::Right, Key::Up, Key::Down, Key::Left, Key::Right,
    Key::X, Key::Z, Key::C, Key::V, Key::S, Key::N, Key::B, Key::D, Key::L, Key::F, Key::A, Key::K, Key::I, Key::O, Key::G, Key::M, Key::J,
    Key::Tab, Key::Q, Key::W, Key::E, Key::R, Key::T, Key::Y, Key::U, Key::Minus, Key::Plus, Key::Enter, Key::Escape, Key::Backspace,
    Key::Digit(0), Key::Digit(1), Key::Digit(2), Key::Digit(3), Key::Digit(4), Key::Digit(5), Key::Digit(7), Key::Digit(9), Key::H, Key::P, Key::Slash, Key::Y, Key::Semicolon, Key::Comma, Key::Period, Key::Semicolon, Key::Digit(6), Key::Digit(8)];
const HOLD: &[Key] = &[Key::D, Key::X, Key::Z, Key::C, Key::S, Key::B, Key::V, Key::A, Key::F, Key::G];

fn gen(seed: u64, n: usize) -> Vec<Ev> {
    let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut r = move |m: u64| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (s >> 33) % m };
    let mut out = vec![]; let mut held: Vec<Key> = vec![];
    for _ in 0..n {
        let c = r(100);
        if c < 10 { let h = HOLD[r(HOLD.len() as u64) as usize]; if !held.contains(&h) { held.push(h); out.push(Ev::Down(h, Mods::default())); } continue; }
        if c < 18 && !held.is_empty() { let h = held.remove(r(held.len() as u64) as usize); out.push(Ev::Up(h)); continue; }
        if c < 22 { let d = r(5) as u8 + 1; out.push(Ev::Down(Key::Digit(d), Mods { alt: true, ..Mods::default() })); out.push(Ev::Up(Key::Digit(d))); continue; }
        let k = KEYS[r(KEYS.len() as u64) as usize];
        let mut m = Mods::default();
        let mm = r(10);
        if mm == 0 || mm == 1 { m.shift = true; } else if mm == 2 { m.alt = true; } else if mm == 3 && r(3) == 0 { m.cmd = true; }
        if m.cmd && !matches!(k, Key::Z | Key::C | Key::V | Key::Y) { m.cmd = false; }
        out.push(Ev::Down(k, m)); out.push(Ev::Up(k));
    }
    out
}

fn lib() -> std::path::PathBuf {
    // inside target/, never the user's library
    scratch::scratch("fuzz_keys_lib")
}

fn run(evs: &[Ev], draw: bool) -> Result<(), String> {
    let r = catch_unwind(AssertUnwindSafe(|| {
        let mut app = App::new(Song::demo());
        app.set_library(lib());
        app.shell.sound_on = true;           // the SOUNDS and MIXER pages too (with no settings: the core knows no engine)
        let mut now = 1.0;
        for e in evs {
            match *e { Ev::Down(k, m) => app.key_down(k, m, false, now), Ev::Up(k) => app.key_up(k) }
            now += 0.01; app.update(now);
            if draw {
                let mut c = noteline_core::Canvas::new(noteline_core::view::W, noteline_core::view::H, 1.0);
                noteline_core::view::draw(&mut c, &app, now);
            }
        }
    }));
    r.map_err(|e| e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())
}

fn minimise(mut evs: Vec<Ev>, draw: bool) -> Vec<Ev> {
    let msg = run(&evs, draw).unwrap_err();
    let mut chunk = evs.len() / 2;
    while chunk >= 1 {
        let mut i = 0;
        while i < evs.len() {
            let mut t = evs.clone(); let e = (i + chunk).min(t.len()); t.drain(i..e);
            if run(&t, draw).err().as_deref() == Some(&msg) { evs = t; } else { i += chunk; }
        }
        chunk /= 2;
    }
    evs
}

#[test]
fn fuzz() {
    std::panic::set_hook(Box::new(|_| {}));
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(4);   // SEEDS=300 in --release for a long run
    let start: u64 = std::env::var("START").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let draw = std::env::var("DRAW").is_ok();
    let len: usize = std::env::var("LEN").ok().and_then(|s| s.parse().ok()).unwrap_or(400);
    let mut found = std::collections::BTreeMap::new();
    for seed in start..start + seeds {
        let evs = gen(seed, len);
        if let Err(m) = run(&evs, draw) {
            let key: String = m.chars().take(60).collect();
            if found.contains_key(&key) { continue; }
            let min = minimise(evs, draw);
            found.insert(key, (seed, min));
        }
    }
    let _ = std::panic::take_hook();
    for (m, (seed, evs)) in &found { println!("PANIC seed {seed}: {m}\n  {:?}", evs); }
    assert!(found.is_empty(), "{} panics (above)", found.len());
}
