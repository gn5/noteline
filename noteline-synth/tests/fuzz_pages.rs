//! Random keys over the pages of the built-in sounds with their real settings, the EWI and SL88 pages and the MIXER, with
//! undo, sounds changed on the tracks page and instruments plugged in and out, every frame drawn: nothing panics.
//! SEEDS=300 LEN=1500 in --release for a long run.
#[path = "../../noteline-core/tests/scratch/mod.rs"]
mod scratch;
use noteline_core::app::Area;
use noteline_core::model::*;
use noteline_core::rig::{rig_ch, Rig};
use noteline_core::{aufx, view, App, Canvas, Key, Mods};

const FX: [&str; 3] = ["aufx:sMas:oDin", "aufx:dLay:oDin", "aufx:none:none"];

fn app(seed: u64) -> App {
    let mut a = App::new(if seed.is_multiple_of(2) { Song::showcase() } else { Song::drum_demo() });
    a.set_library(scratch::scratch("fuzz_pages_lib"));
    (a.shell.sound_on, a.shell.sound_params, a.shell.sound_arts, a.shell.shapes) = (true, noteline_synth::params, noteline_synth::articulations, noteline_synth::SHAPES);
    a.shell.au_instruments = vec![("aumu:a:a".into(), "One".into()), ("aumu:b:b".into(), "Two".into())];
    a.shell.au_effects = FX.iter().map(|id| (id.to_string(), id[5..9].to_string())).collect();
    for id in &FX[..2] {
        let (info, said) = aufx::sample(id).unwrap();
        for ch in 0..=18 { for s in 0..6 { a.shell.au_values.insert((ch, s), info.params.iter().map(|p| p.default).collect()); a.shell.au_texts.insert((ch, s), said.clone()); } }
        a.shell.au_info.insert(id.to_string(), info);
    }
    a.set_rigs([Rig { chain: vec![Plug::new("aumu:a:a", "One"), Plug::new(FX[0], "ValhallaSupermassive")], own: noteline_core::rig::Own { on: seed % 4 > 1, preset: seed as usize * 7, ..Default::default() }, ..Rig::default() }, Rig::default()]);
    a
}

#[test]
fn random_keys_on_the_sounds_pages() {
    let env = |n: &str, d: u64| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    for seed in env("START", 0)..env("START", 0) + env("SEEDS", 4) {
        println!("seed {seed}");                                        // (the last one printed is the one that failed)
        run(seed, env("LEN", 300) as usize);
    }
}

fn run(seed: u64, len: usize) {
    let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut r = move |m: usize| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((s >> 33) % m as u64) as usize };
    let keys = [Key::Up, Key::Down, Key::Left, Key::Right, Key::Down, Key::Right, Key::D, Key::X, Key::A, Key::G, Key::Enter, Key::Backspace, Key::Escape, Key::Tab, Key::U, Key::P, Key::I, Key::O, Key::Y, Key::F,
        Key::Z, Key::Space, Key::N, Key::M, Key::Comma, Key::Period, Key::V, Key::C, Key::S];
    let mods = [Key::D, Key::X, Key::A, Key::F, Key::V];
    let mut a = app(seed);
    let mut held: Vec<Key> = vec![];
    let mut now = 1.0;
    let mut c = Canvas::new(view::W, view::H, 1.0);
    for _ in 0..len {
        now += 0.02;
        match r(20) {
            0..=2 => { let k = mods[r(mods.len())]; if let Some(at) = held.iter().position(|h| *h == k) { held.remove(at); a.key_up(k); } else { held.push(k); a.key_down(k, Mods::default(), false, now); } }
            3..=15 => { let k = keys[r(keys.len())]; if !held.contains(&k) { for n in 0..1 + r(5) { a.key_down(k, Mods::default(), n > 0 && r(2) == 0, now); } a.key_up(k); } }
            16 => { let m = Mods { cmd: true, shift: r(3) == 0, ..Mods::default() }; a.key_down(Key::Z, m, false, now); a.key_up(Key::Z); }
            17 => a.go_to([Area::Sounds, Area::Sounds, Area::Tracks, Area::Mixer, Area::Rig(0), Area::Rig(1)][r(6)]),
            18 => { let k = r(2); let names = if r(2) == 0 { vec![] } else { vec!["EWI-USB".to_string()] }; a.shell.rigs[k].plug(names); }
            _ => { let ch = [0, 9, MASTER_CH, rig_ch(0), rig_ch(1)][r(5)]; if let Some(w) = a.shell.au_window.take() { a.shell.au_open = if a.shell.au_open.is_some() { None } else { Some(w) }; } else { a.shell.au_values.remove(&(ch, r(3))); } }
        }
        a.update(now);
        a.frame_due(now, now - 0.02);
        view::draw(&mut c, &a, now);
        // what it holds is written and read back the same
        if r(40) == 0 { assert_eq!(Song::from_text(&a.song.to_text()).as_ref(), Some(&a.song)); }
    }
}

/// Undo brings back a sound with fewer settings than the one the cursor was far down in, D held: its popup read past the end.
#[test]
fn undo_to_a_sound_with_fewer_settings_draws() {
    let mut a = app(0);
    let guitar = noteline_core::sound::instruments(&a.song).iter().position(|i| i.1 == "guitar").unwrap();
    a.go_to(Area::Sounds);
    a.snd.inst = guitar;
    let ch = a.snd_current().0;
    a.snd.param = Some(noteline_synth::params("guitar", 0).len() - 1);
    a.key_down(Key::D, Mods::default(), false, 1.0);
    for t in a.song.tracks.iter_mut().filter(|t| t.ch == ch) { t.sound = SOUNDS.iter().position(|s| *s == "drums").unwrap() as u8; }
    assert_eq!(a.snd_current().1, "drums");
    view::draw(&mut Canvas::new(view::W, view::H, 1.0), &a, 1.0);
}

/// From a CC column or a drum's note ↑ on the page map lands on its setting, also when the cursor was left on an effect's page or on
/// "+ effect": it stayed there (2026-12-16), and an arrow key then crashed.
#[test]
fn onto_a_setting_from_an_effects_row() {
    for (on_page, row) in [(false, false), (true, false), (false, true)] {
        let mut a = app(1);
        let ch = a.song.tracks.iter().find(|t| t.sound != 0).unwrap().ch;
        let cc = a.song.tracks.len();
        let mut t = a.song.tracks.iter().find(|t| t.ch == ch).unwrap().clone();
        t.kind = TrackKind::Cc(74);
        a.song.tracks.push(t);
        let bar = a.song.empty_pattern();
        for p in &mut a.song.patterns { p.push(bar[0].clone()); }
        a.go_to(Area::Sounds);
        a.snd.inst = noteline_core::sound::instruments(&a.song).iter().position(|i| i.0 == ch).unwrap();
        (a.snd.param, a.snd.plug) = (None, None);
        a.add_fx(ch, 0);
        if on_page { a.key_down(Key::Right, Mods::default(), false, 1.0); a.key_up(Key::Right); assert!(a.snd.param.is_some()); }
        if row { a.key_down(Key::Down, Mods::default(), false, 1.0); a.key_up(Key::Down); assert_eq!(a.snd.plug, Some(noteline_core::app::ADD_FX)); }
        // the CC column that drives one of this instrument's settings
        let mut want = None;
        for n in 0..128 {
            a.song.tracks[cc].kind = TrackKind::Cc(n);
            if let Some((_, p)) = a.cc_target(cc) { want = Some(p.key); break; }
        }
        a.go_to(Area::Tracks);
        a.trk.cur = cc;
        a.map_move(0, -1);
        assert_eq!(a.focus, noteline_core::app::Focus::Sounds);
        assert_eq!(a.snd.plug, None, "on the setting, not the effect");
        let (_, _, ps) = a.snd_current();
        assert_eq!(a.snd.param.map(|i| ps[i].key), want);
        for k in [Key::Down, Key::Up, Key::Left, Key::Right] { a.key_down(k, Mods::default(), false, 2.0); a.key_up(k); view::draw(&mut Canvas::new(view::W, view::H, 1.0), &a, 2.0); }
    }
}
