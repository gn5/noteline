//! Bug hunt 10 (2026-12-15): the EWI and SL88 pages, what goes on around them (windows, undo, the MIXER), and random keys
//! and MIDI over all of it.
mod scratch;
use noteline_core::app::{Area, Focus, RigRow};
use noteline_core::model::*;
use noteline_core::rig::{rig_ch, Rig, RigIn, EWI, RIG_PARAMS, SL88};
use noteline_core::sound::{AuInfo, AuParam};
use noteline_core::{aufx, view, App, Canvas, Key, Mods};

const PT: &str = "aumu:Pt9q:Mdrt";
const SURGE: &str = "aumu:SgXT:VmbA";
const SMAS: &str = "aufx:sMas:oDin";
const DELAY: &str = "aufx:dLay:oDin";

fn plug(id: &str, name: &str, state: &str) -> Plug { let mut p = Plug::new(id, name); p.state = state.into(); p }
fn rigs() -> [Rig; 2] {
    let mut surge = plug(SURGE, "Surge XT", "1");
    surge.called = "breath lead".into();
    [Rig { chain: vec![surge, plug(SMAS, "ValhallaSupermassive", "2")], ..Rig::default() }, Rig { chain: vec![plug(PT, "Pianoteq 9", "3")], ..Rig::default() }]
}
fn app() -> App {
    let mut a = App::new(Song::demo());
    a.set_library(scratch::scratch("hunt10_lib"));
    a.shell.sound_on = true;
    a.shell.sound_params = |s, _| if s == "master" { let i = RIG_PARAMS.iter().position(|p| p.key == "volume").unwrap(); &RIG_PARAMS[i..=i] } else { &[] };        // (its volume, for the MIXER)
    a.shell.au_instruments = vec![(PT.into(), "Pianoteq 9".into()), (SURGE.into(), "Surge XT".into())];
    a.shell.au_effects = vec![(DELAY.into(), "ValhallaDelay".into()), (SMAS.into(), "ValhallaSupermassive".into())];
    for id in [SMAS, DELAY] {
        let (info, said) = aufx::sample(id).unwrap();
        for slot in 1..6 { a.shell.au_values.insert((rig_ch(EWI), slot), info.params.iter().map(|p| p.default).collect()); a.shell.au_texts.insert((rig_ch(EWI), slot), said.clone()); }
        a.shell.au_info.insert(id.into(), info);
    }
    let knob = |n: &str| AuParam { name: n.into(), min: 0.0, max: 1.0, default: 0.5, ..Default::default() };
    for id in [PT, SURGE] { a.shell.au_info.insert(id.into(), AuInfo { presets: vec![(0, "one".into()), (2, "two".into())], params: (0..40).map(|i| knob(&format!("Knob {i}"))).collect() }); }
    a.set_rigs(rigs());
    a
}
fn press(a: &mut App, k: Key) { a.act_down(k, Mods::default(), false, 1.0); a.act_up(k); }
fn tap(a: &mut App) { a.key_down(Key::D, Mods::default(), false, 1.0); a.key_up(Key::D); }
fn with_edit(a: &mut App, k: Key) { a.act_down(Key::X, Mods::default(), false, 1.0); press(a, k); a.act_up(Key::X); }
fn to_row(a: &mut App, r: RigRow) {
    for _ in 0..20 { press(a, Key::Up); }
    for _ in 0..20 { if a.rig_row() == r { return; } press(a, Key::Down); }
    panic!("{r:?} is no row of {:?}", a.rig_rows());
}
fn set_of(key: &str) -> RigRow { RigRow::Set(RIG_PARAMS.iter().position(|p| p.key == key).unwrap()) }
fn taken(r: &RigIn) -> Vec<[u8; 3]> { let mut v = Vec::with_capacity(4096); r.take(&mut v); v.into_iter().map(|m| m.1).collect() }

#[test]
fn a_full_queue_keeps_the_note_offs() {
    let a = app();
    let r = &a.shell.rigs[EWI];
    r.play([0x90, 60, 100]);
    assert_eq!(taken(r), [[0x90, 60, 100]]);
    // the audio stops for a while: the key goes up, breath goes on
    r.play([0x80, 60, 0]);
    for i in 0..5000u32 { r.play([0xB0, 2, (i % 128) as u8]); }
    assert!(taken(r).contains(&[0x80, 60, 0]), "what was down comes up when it is back");
}

#[test]
fn a_program_change_leaves_the_preset_alone() {
    let a = app();
    let r = &a.shell.rigs[SL88];
    for m in [[0xB0, 0, 1], [0xB0, 32, 0], [0xC0, 5, 0], [0xB0, 64, 127]] { r.play(m); }
    assert_eq!(taken(r), [[0xB0, 64, 127]], "bank and program changes stay out, the pedal goes through");
}

#[test]
fn a_test_note_held_from_one_page_to_the_other_ends() {
    let mut a = app();
    a.go_to(Area::Rig(0));
    a.act_down(Key::Enter, Mods::default(), false, 1.0);
    let on = taken(&a.shell.rigs[0]);
    let key = on.iter().find(|m| m[0] == 0x90).unwrap()[1];
    a.go_to(Area::Rig(1));
    a.act_down(Key::Enter, Mods::default(), false, 1.1);
    assert!(taken(&a.shell.rigs[0]).iter().any(|m| m[0] == 0x80 && m[1] == key), "the first one is let go");
    a.act_up(Key::Enter);
    let v = taken(&a.shell.rigs[1]);
    assert_eq!((v.iter().filter(|m| m[0] == 0x90).count(), v.iter().filter(|m| m[0] == 0x80).count()), (1, 1));
}

#[test]
fn an_instrument_stepped_past_comes_back_as_it_was() {
    let mut a = app();
    let was = a.rigs.clone();
    a.go_to(Area::Rig(0));
    // (the list: none, its patch, Pianoteq, Surge)
    with_edit(&mut a, Key::Right);
    assert_eq!((a.rigs[0].chain[0].id.as_str(), a.rigs[0].chain[0].state.as_str()), (PT, ""), "another one starts as it comes, not as the SL88 has it");
    with_edit(&mut a, Key::Left);
    assert_eq!(a.rigs, was, "back on it: its patch is still there");
    press(&mut a, Key::Backspace);
    assert!(!a.rigs[0].has_instrument());
    with_edit(&mut a, Key::Right);
    assert_eq!(a.rigs, was);
    // an effect too
    to_row(&mut a, RigRow::Fx(1));
    with_edit(&mut a, Key::Left);
    assert_eq!(a.rigs[0].chain[1].id, DELAY);
    with_edit(&mut a, Key::Right);
    assert_eq!(a.rigs, was);
    press(&mut a, Key::Backspace);
    assert_eq!(a.rigs[0].chain.len(), 1);
    a.add_fx(rig_ch(0), 1);
    assert_eq!(a.rigs, was);
}

#[test]
fn an_instrument_not_installed_can_be_taken_out() {
    let mut a = app();
    a.rigs[1].chain[0] = Plug::new("aumu:gone:gone", "Gone");
    a.go_to(Area::Rig(1));
    press(&mut a, Key::Backspace);
    assert!(a.rigs[1].chain.is_empty());
}

#[test]
fn the_mixer_cursor_stays_on_its_strip() {
    let mut a = app();
    a.set_rigs(Default::default());
    a.go_to(Area::Mixer);
    for _ in 0..40 { press(&mut a, Key::Right); }
    assert_eq!(a.mix_current().0, MASTER_CH);
    a.shell.rigs[0].plug(vec!["EWI-USB".into()]);                       // its strip comes in before the master's
    assert_eq!(a.mix_current().0, MASTER_CH);
    let v = a.song.sound_set.clone();
    with_edit(&mut a, Key::Left);
    assert!(a.song.sound_set != v && a.rigs[0] == Rig::default(), "and it is the master that changes");
    press(&mut a, Key::Left);
    assert_eq!(a.mix_current().0, rig_ch(0));
    a.shell.rigs[0].plug(vec![]);
    assert_eq!(a.mix_current().0, MASTER_CH, "its own strip gone: the one that took its place");
}

#[test]
fn windows_close_before_their_chain_goes_and_keep_what_was_changed() {
    let mut a = app();
    let (ch, on) = (rig_ch(0), set_of("on"));
    a.go_to(Area::Rig(0));
    // switched off with the window open: closed (the shell saves it then); off, none opens
    a.shell.au_open = Some((ch, 0));
    to_row(&mut a, on);
    tap(&mut a);
    assert!(!a.rigs[0].on);
    assert_eq!(a.shell.au_window.take(), Some((ch, 0)));
    a.window_closed(ch, SURGE).unwrap().state = "new".into();
    assert_eq!((a.rigs[0].chain[0].state.as_str(), a.shell.au_open), ("new", None));
    for r in [RigRow::Inst, RigRow::Fx(1)] { to_row(&mut a, r); tap(&mut a); assert_eq!(a.shell.au_window, None, "{r:?}: nothing is loaded"); }
    to_row(&mut a, on);
    tap(&mut a);
    to_row(&mut a, RigRow::Fx(1));
    tap(&mut a);
    assert_eq!(a.shell.au_window.take(), Some((ch, 1)));
    // an effect in front of the one shown taken out: what was changed in the window goes to the one it showed
    a.add_fx(ch, 0);
    a.shell.au_open = Some((ch, 2));
    a.remove_fx(ch, 1);
    assert_eq!(a.shell.au_window.take(), Some((ch, 2)), "the window as the shell knows it");
    a.window_closed(ch, DELAY).unwrap().state = "d".into();
    assert_eq!((a.rigs[0].chain[1].id.as_str(), a.rigs[0].chain[1].state.as_str()), (DELAY, "d"));
    // the one shown taken out itself: kept for when it comes back
    a.shell.au_open = Some((ch, 1));
    a.remove_fx(ch, 1);
    a.window_closed(ch, DELAY).unwrap().state = "e".into();
    a.add_fx(ch, 0);
    assert_eq!(a.rigs[0].chain[1].state, "e");
    // in a song it is gone (undo has it): nothing else takes its state
    a.add_fx(MASTER_CH, 0); a.add_fx(MASTER_CH, 0);
    a.shell.au_open = Some((MASTER_CH, 0));
    a.remove_fx(MASTER_CH, 0);
    assert!(a.window_closed(MASTER_CH, DELAY).is_none() && a.song.plugins[&MASTER_CH][0].state.is_empty());
}

#[test]
fn a_setting_given_back_is_the_presets_own() {
    let mut a = app();
    let ch = rig_ch(0);
    let name = a.shell.au_info[SMAS].params[0].name.clone();
    a.shell.au_files.insert(SMAS.into(), std::sync::Arc::new(vec![aufx::files::FilePreset { path: "Factory/A/B".into(), name: "B".into(), tab: "A".into(), sub: String::new(), values: vec![(name.clone(), 0.25)] }]));
    let p = &mut a.rigs[0].chain[1];
    (p.file, p.state, p.params) = ("Factory/A/B".into(), String::new(), vec![(name.clone(), 0.9)]);
    a.go_to(Area::Rig(0));
    to_row(&mut a, RigRow::Fx(1));
    assert!(a.au_preset_name(ch, 1).ends_with(" *"));
    press(&mut a, Key::Right);
    // onto that setting, wherever the page has it
    let at = a.plug_panel(ch, 1).unwrap().iter().flat_map(|g| g.items.clone()).position(|i| i.what == aufx::What::Param(0)).unwrap();
    a.snd.fx_at = at;
    press(&mut a, Key::Backspace);
    let v = a.rigs[0].chain[1].params.iter().find(|(k, _)| *k == name).map(|p| p.1);
    assert_eq!(v, Some(0.25), "the file's, not the plugin's default");
    assert!(!a.au_preset_name(ch, 1).ends_with(" *"));
    // a patch brought over says when a setting differs from it
    assert_eq!(a.au_preset_name(ch, 0), "breath lead");
    a.rigs[0].chain[0].params.push(("Knob 1".into(), 0.1));
    assert_eq!(a.au_preset_name(ch, 0), "breath lead *");
}

#[test]
fn undo_never_lands_on_a_page_the_build_lacks() {
    let mut a = App::new(Song::demo());
    a.focus = Focus::Rig(1);
    a.song.bpm += 1.0;
    let mut b = App::new(Song::demo());
    press(&mut b, Key::Digit(3));                                       // one edit, its step then said to be from a rig's page
    b.focus = Focus::Rig(1);
    b.undo();
    assert!(b.has_area(b.area()));
}

/// Random keys over every page, instruments played, plugged in and out, with the audio side taking what they send: nothing
/// panics (drawn too), and every note is up once the keys are.
#[test]
fn fuzz_rigs() {
    let env = |n: &str, d: u64| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    for seed in env("START", 0)..env("START", 0) + env("SEEDS", 6) { rig_run(seed, env("LEN", 400) as usize, seed % 3 == 0); }
}
fn rig_run(seed: u64, len: usize, draw: bool) {
    let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut r = move |m: u64| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (s >> 33) % m };
    let mut a = app();
    let keys = [Key::Up, Key::Down, Key::Left, Key::Right, Key::D, Key::X, Key::A, Key::G, Key::Enter, Key::Backspace, Key::Escape, Key::Tab, Key::U, Key::P, Key::I, Key::O, Key::Y, Key::F, Key::Z, Key::Space, Key::N, Key::M, Key::Comma, Key::Period, Key::Digit(6), Key::Digit(7)];
    let mut held: Vec<Key> = vec![];
    let mut down = [[0i32; 128]; 2];                                    // as the plugins hear them
    let mut fingers: Vec<(usize, u8)> = vec![];
    let mut now = 1.0;
    a.go_to(Area::Rig((seed % 2) as u8));
    let follow = |a: &App, down: &mut [[i32; 128]; 2], at: usize| for (k, d) in down.iter_mut().enumerate() {
        for m in taken(&a.shell.rigs[k]) {
            match m[0] { 0x90 => d[m[1] as usize] += 1, 0x80 => d[m[1] as usize] = 0, 0xB0 | 0xD0 | 0xE0 | 0xA0 => {} x => panic!("seed {seed} step {at}: {x:x}") }
        }
    };
    for i in 0..len {
        now += 0.02;
        match r(20) {
            0..=2 => { let k = [Key::D, Key::X, Key::A, Key::G, Key::F][r(5) as usize]; if let Some(at) = held.iter().position(|h| *h == k) { held.remove(at); a.key_up(k); } else { held.push(k); a.key_down(k, Mods::default(), false, now); } }
            3..=12 => { let k = keys[r(keys.len() as u64) as usize]; if !held.contains(&k) { a.key_down(k, Mods::default(), false, now); if r(6) == 0 { a.key_down(k, Mods::default(), true, now); } a.key_up(k); } }
            13..=15 => { let (k, n) = (r(2) as usize, 40 + r(40) as u8); a.shell.rigs[k].heard(&[0x90, n, 90]); a.shell.rigs[k].play([0x90, n, 90]); if !fingers.contains(&(k, n)) { fingers.push((k, n)); } }
            16 | 17 => if !fingers.is_empty() { let (k, n) = fingers.remove(r(fingers.len() as u64) as usize); a.shell.rigs[k].heard(&[0x80, n, 0]); a.shell.rigs[k].play([0x80, n, 0]); },
            18 => { let k = r(2) as usize; let m = [[0xB0, 2, r(128) as u8], [0xE0, 0, r(128) as u8], [0xD0, r(128) as u8, 0], [0xC0, r(128) as u8, 0], [0xB0, 64, r(128) as u8]][r(5) as usize]; a.shell.rigs[k].heard(&m); a.shell.rigs[k].play(m); }
            _ => match r(3) { 0 => a.shell.rigs[r(2) as usize].plug(if r(2) == 0 { vec![] } else { vec!["EWI-USB".into()] }), 1 => a.go_to(Area::Rig(r(2) as u8)), _ => a.go_to(if r(2) == 0 { Area::Mixer } else { Area::Sounds }) },
        }
        a.update(now);
        a.frame_due(now, now - 0.02);
        // the shell: a window asked for opens, or the open one closes
        if let Some(w) = a.shell.au_window.take() { if a.shell.au_open.is_some() || r(2) == 0 { a.window_closed(w.0, SURGE); a.shell.au_open = None; } else { a.shell.au_open = Some(w); } }
        if r(3) == 0 { follow(&a, &mut down, i); }
        for rig in &a.rigs { assert_eq!(Rig::from_text(&rig.to_text()).as_ref(), Some(rig), "seed {seed} step {i}"); assert!(rig.chain.iter().skip(1).all(|p| !p.is_instrument())); }
        if draw { let mut c = Canvas::new(view::W, view::H, 1.0); view::draw(&mut c, &a, now); }
    }
    for k in held { a.key_up(k); }
    for (k, n) in fingers { a.shell.rigs[k].play([0x80, n, 0]); }
    a.key_up(Key::Enter); a.key_up(Key::G);
    follow(&a, &mut down, len);
    for (k, d) in down.iter().enumerate() { assert!(d.iter().all(|n| *n == 0), "seed {seed}: rig {k} keeps {:?}", d.iter().enumerate().filter(|x| *x.1 != 0).collect::<Vec<_>>()); }
}
