//! Bug hunt 13, area minimal_keys: held buttons, remaps, minimal.
#[allow(dead_code)]
mod scratch;
use noteline_core::app::{Area, Field, Focus, Layout};
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::{view, App, Canvas, Key, Mods};
use std::panic::{catch_unwind, AssertUnwindSafe};

const M: Mods = Mods { shift: false, alt: false, cmd: false };
fn frame(a: &App, now: f64, name: &str) -> Canvas {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, a, now);
    if !name.is_empty() { std::fs::create_dir_all("../target/frames").unwrap(); std::fs::write(format!("../target/frames/h13_{name}.png"), c.to_png()).unwrap(); }
    c
}
fn app() -> App { let mut a = App::new(Song::demo()); a.go_to(Area::Pattern); a }

// ---- a stick pressed with a button held, the button let go a moment before the stick ----
#[test]
fn rb_r3_with_rb_let_go_first() {
    let mut a = app();
    let (l, s, sc) = (a.layout, a.seam, a.score);
    a.pad_down(Button::RB, 1.0); a.pad_down(Button::R3, 1.1); a.pad_up(Button::RB, 1.15); a.pad_up(Button::R3, 1.17);
    assert_eq!((a.minimal, a.layout, a.seam, a.score), (true, l, s, sc), "minimal, nothing else (minimal, layout, seam, score)");
}
#[test]
fn rb_l3_with_rb_let_go_first() {
    let mut a = app();
    let (l, s) = (a.layout, a.seam);
    a.pad_down(Button::RB, 1.0); a.pad_down(Button::L3, 1.1); a.pad_up(Button::RB, 1.15); a.pad_up(Button::L3, 1.17);
    assert_eq!((a.sess.open, a.layout, a.seam), (false, l, s), "undo, not the sessions page and another layout");
}
#[test]
fn lb_l3_and_y_l3_and_y_r3_with_the_button_let_go_first() {
    let mut out = vec![];
    for (hold, st) in [(Button::LB, Button::L3), (Button::Y, Button::L3), (Button::Y, Button::R3)] {
        let mut a = app();
        a.pad_down(hold, 1.0); a.pad_down(st, 1.1); a.pad_up(hold, 1.15); a.pad_up(st, 1.17);
        out.push((a.player.cue.on(), a.player.hold, a.score_written, a.sess.open, a.score));
    }
    assert_eq!(out, vec![(true, false, false, false, false), (false, true, false, false, false), (false, false, true, false, false)], "cue, hold, as written: (cue, hold, written, sessions, score)");
}
#[test]
fn play_mode_y_held_for_a_stick_does_not_go_back() {
    let mut a = app();
    a.toggle_perform(0.5);
    a.pad_down(Button::A, 1.0); a.pad_up(Button::A, 1.1); a.pad_down(Button::A, 1.2); a.pad_up(Button::A, 1.3);
    let at = (a.seq_cur, a.cur_t);
    a.pad_down(Button::Y, 2.0); a.pad_down(Button::L3, 2.1);
    for i in 0..40 { a.pad_tick(2.1 + i as f64 * 0.016); }
    a.pad_up(Button::L3, 2.75); a.pad_up(Button::Y, 2.8);
    assert!(a.player.hold);
    assert_eq!((a.seq_cur, a.cur_t), at, "hold on, the cursor where it was");
}

// ---- what minimal hides: all of it (2026-12-28, Guillaume: no words at the foot, no play mode triangle) ----
#[test]
fn minimal_says_nothing_at_the_foot() {
    let foot = |a: &App, now: f64| { let c = frame(a, now, ""); c.buf[c.w * 1140..].iter().any(|p| *p != view::col::BG) };
    // a message: notes merged onto one another
    let s = "tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows 0 1 2 3 4 5 6 7 8\nnote 0 60 80 5 0\nnote 1 62 80 5 0\nnote 2 64 80 5 0\nnote 3 65 80 5 0\n";
    let mut a = App::new(Song::from_text(s).unwrap());
    a.go_to(Area::Pattern); a.set_row(0);
    a.minimal = true;
    a.key_down(Key::S, M, false, 1.0); for _ in 0..3 { a.key_down(Key::K, M, false, 1.0); a.key_up(Key::K); } a.key_up(Key::S);
    a.key_down(Key::Z, M, false, 2.0); a.key_down(Key::Digit(1), M, false, 2.0); a.key_up(Key::Digit(1)); a.key_up(Key::Z);
    assert!(a.ms_msg.as_ref().is_some_and(|m| m.1.contains("merged")));
    assert!(!foot(&a, 2.0), "a message");
    a.minimal = false; assert!(foot(&a, 2.0)); a.minimal = true;
    // play mode, the edit step while Share is held, a pre-roll
    a.toggle_perform(3.0);
    assert!(a.perform && !foot(&a, 3.0), "play mode");
    a.toggle_perform(3.1);
    a.pad_down(Button::Share, 4.0); a.pad_down(Button::RUp, 4.1); a.pad_up(Button::RUp, 4.2);
    assert!(!foot(&a, 4.2), "the edit step");
    a.pad_up(Button::Share, 4.3);
    let mut a = app(); a.minimal = true; a.seq_cur = 1;
    a.play_mode = noteline_core::player::PlayMode::BeforeBar; a.pre_beats = 4;
    a.key_down(Key::Space, M, false, 5.0); a.key_up(Key::Space);
    a.update(5.3);
    assert!(a.player.now_playing(5.3).is_some_and(|p| p.pre), "{:?}", (a.player.playing, a.focus, a.play_mode, a.player.now_playing(5.3).map(|p| (p.slot, p.x, p.pre))));
    assert!(!foot(&a, 5.3), "a pre-roll");
}

// ---- the screen follows the player from session to session (paper does) ----
#[test]
fn minimal_stays_when_another_session_opens() {
    let mut a = app();
    a.set_library(scratch::scratch("h13_sess"));
    let tap = |a: &mut App, k: Key, t: f64| { a.key_down(k, M, false, t); a.key_up(k); };
    a.file_save(false);
    let open = |a: &mut App, t: f64| { a.key_down(Key::F, M, false, t); tap(a, Key::S, t); a.key_up(Key::F); };
    open(&mut a, 1.0); assert!(a.sess.open);
    tap(&mut a, Key::D, 1.1);                          // the open song into the empty session 1
    if a.sess.open { tap(&mut a, Key::Escape, 1.2); }
    println!("file {:?} slot {}", a.files.file, a.sess.slot);
    a.minimal = true; a.paper = true; a.signs = true;
    // the session again, from another song
    a.load_song(Song::demo(), 2.0); a.files.file = None; a.files.dirty = false;
    open(&mut a, 3.0); println!("{:?}", a.sess.msg);
    tap(&mut a, Key::D, 3.1);
    println!("open {} file {:?} msg {:?}", a.sess.open, a.files.file, a.ms_msg);
    assert!(a.files.file.is_some(), "went there");
    assert!(a.paper);
    assert!(a.minimal, "the minimal screen as it was (manual: \"What a session keeps\" doesn't name it)");
}

// ---- hints with remapped keys ----
#[test]
fn hints_name_remapped_keys() {
    let mut a = app();
    a.keys.put(Key::H, Key::Y);                          // play mode's job on the keyboard's Y (hold's goes to H)
    a.key_down(Key::Y, M, false, 1.0); a.key_up(Key::Y);
    assert!(a.perform, "Y turns play mode on now");
    let before = frame(&a, 50.0, "remap_play_mode");
    let mut b = app(); b.toggle_perform(1.0); b.ms_msg = None; a.ms_msg = None;
    let _ = before;
    // the status line of the two differs only if the hint's "H edit" follows the remap
    let strip = |c: &Canvas| c.buf[c.w * 1380..c.w * 1424].to_vec();
    assert!(strip(&frame(&a, 50.0, "")) != strip(&frame(&b, 50.0, "")), "the line says \"H edit\" though the key is Y now");
}

// ---- the pad's help ----
#[test]
fn the_pads_help_names_rb_r3() {
    let all: Vec<String> = noteline_core::help::PAD_COLUMNS.iter().flat_map(|c| c.iter()).flat_map(|s| s.1.iter()).map(|l| format!("{} {}", l.0, l.1)).collect();
    let drawn = include_str!("../src/view/helppage.rs");
    assert!(all.iter().any(|l| l.contains("minimal")) || drawn.contains("minimal"), "minimal is on the CONTROLLER or COMBOS page");
}

// ---- pictures to look at ----
#[test]
fn pictures() {
    let mut a = App::new(Song::showcase());
    a.go_to(Area::Pattern);
    a.minimal = true; a.signs = true;
    a.mute_demo();
    frame(&a, 50.0, "min_cols");
    a.layout = Layout::Overview; frame(&a, 50.0, "min_harm");
    a.layout = Layout::Bars; frame(&a, 50.0, "min_mono");
    a.layout = Layout::Columns; a.score = true; frame(&a, 50.0, "min_score"); a.score = false;
    a.seam = true; frame(&a, 50.0, "min_seam"); a.seam = false;
    a.song.bars_shown = 3; frame(&a, 50.0, "min_bars"); a.song.bars_shown = 1;
    let mut d = App::new(Song::drum_demo()); d.go_to(Area::Pattern); d.show_drums(); d.minimal = true; d.signs = true; frame(&d, 50.0, "min_drums");
    // the sequence: long, a selection, a loop, sections folded, marks, locks
    let mut a = App::new(Song::showcase());
    for _ in 0..12 { let n = a.song.seq.len(); a.song.insert_slots(n, &[0, 1], false); }
    a.song.loop_range = Some((1, 4));
    a.song.mark_mut(2).start = true; a.song.mark_mut(4).end = 2; a.song.mark_mut(4).segno = true;
    a.go_to(Area::Sequence); a.seq_cur = 1;
    a.key_down(Key::S, M, false, 1.0); for _ in 0..3 { a.key_down(Key::K, M, false, 1.0); a.key_up(Key::K); } a.key_up(Key::S);
    a.player.lock_start = Some((2, 0)); a.player.lock_end = Some((3, 0));
    a.minimal = true; a.signs = true;
    frame(&a, 50.0, "min_seq_there");
    a.key_down(Key::Semicolon, M, false, 1.0); a.key_up(Key::Semicolon);
    println!("anchor {:?} focus {:?}", a.seq_anchor, a.focus);
    frame(&a, 50.0, "min_seq_sel");
    // SIGNS' legend
    a.go_to(Area::Play); a.seq_field = Some(Field::Signs); frame(&a, 50.0, "min_legend");
    a.pad_down(Button::View, 3.0); a.pad_down(Button::Menu, 3.0); a.pad_up(Button::Menu, 3.0); a.pad_up(Button::View, 3.0); frame(&a, 50.0, "min_menu");
}
trait Demo { fn mute_demo(&mut self); }
impl Demo for App { fn mute_demo(&mut self) { self.song.tracks[1].mute = true; } }

/// The PLAY line at its widest: looked at by eye, each field in turn.
#[test]
fn play_line_widest() {
    let n = 98;
    let mut a = App::new(Song::demo());
    while a.song.seq.len() < n + 2 { let l = a.song.seq.len(); a.song.insert_slots(l, &[0], false); }
    a.shell.bpm_editable = false; a.song.bpm = 299.0; a.song.transpose = -24; a.perform = true; a.signs = true; a.names = true; a.score = true; a.tick_exact = true;
    a.ring = noteline_core::app::RING.iter().enumerate().max_by_key(|r| r.1.1.len()).unwrap().0;
    a.player.hold = true; a.song.bars_shown = 4;
    a.pad.step_on = true; a.pad.seen = true;
    a.pre_beats = 16; a.listen = noteline_core::app::Audition::ALL[2]; a.advance = noteline_core::app::Advance::ALL[2];
    a.go_to(Area::Pattern); a.act_down(Key::C, Mods { cmd: true, ..M }, false, 1.0);
    a.player.lock_start = Some((98, 13 * TK + TK / 3)); a.player.lock_end = Some((99, 15 * TK + TK / 3)); a.play_mode = noteline_core::player::PlayMode::Locks;
    a.go_to(Area::Play);
    for (i, f) in [Field::Mode, Field::Beats, Field::Listen, Field::Advance, Field::Follow, Field::Ring].iter().enumerate() { { a.seq_field = Some(*f); frame(&a, 50.0, &format!("play_{i}")); } }
    a.player.cue.set_on(true); a.song.loop_range = Some((97, 99)); a.seq_field = Some(Field::Mode); frame(&a, 50.0, "play_cue");
}

// ---- random keys and buttons ----
#[test]
fn random_keys_and_buttons_minimal_and_signs() {
    let env = |n: &str, d: u64| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let keys = [Key::J, Key::K, Key::L, Key::Semicolon, Key::U, Key::I, Key::O, Key::P, Key::N, Key::M, Key::Comma, Key::Period, Key::D, Key::X, Key::C, Key::B, Key::Z,
        Key::G, Key::H, Key::Y, Key::Q, Key::W, Key::Digit(1), Key::Digit(3), Key::Digit(5), Key::Digit(8), Key::Space, Key::Tab, Key::Escape, Key::Backspace, Key::Slash, Key::Enter];
    let mods = [Key::S, Key::A, Key::F, Key::V, Key::D, Key::X, Key::C];
    let mut bad = vec![];
    for seed in env("START", 0)..env("START", 0) + env("SEEDS", 24) {
        let len = env("LEN", 700);
        let mut at = 0;
        let r = catch_unwind(AssertUnwindSafe(|| {
            let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let mut r = move |m: usize| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((s >> 33) % m as u64) as usize };
            let mut a = App::new(match seed % 4 { 0 => Song::demo(), 1 => Song::showcase(), 2 => Song::drum_demo(), _ => Song::two_five_one() });
            a.set_library(scratch::scratch("h13_fuzz"));
            a.minimal = seed % 3 != 0; a.signs = seed % 2 == 0;
            if seed % 5 == 4 { a.start_tour(); }
            a.go_to(Area::Pattern);
            let (mut held, mut down): (Vec<Key>, Vec<Button>) = (vec![], vec![]);
            let mut now = 1.0;
            let mut c = Canvas::new(view::W, view::H, 1.0);
            for i in 0..len {
                at = i;
                now += 0.03;
                match r(24) {
                    0..=2 => { let k = mods[r(mods.len())]; if let Some(p) = held.iter().position(|h| *h == k) { held.remove(p); a.key_up(k); } else { held.push(k); a.key_down(k, M, false, now); } }
                    3..=10 => { let k = keys[r(keys.len())]; if !held.contains(&k) { a.key_down(k, M, false, now); if r(3) == 0 { a.key_down(k, M, true, now); } a.key_up(k); } }
                    11..=14 => { let b = Button::ALL[r(25)]; if !down.contains(&b) { down.push(b); a.pad_down(b, now); } }
                    15..=18 => if !down.is_empty() { let b = down.remove(r(down.len())); a.pad_up(b, now); },
                    19 => { a.key_down(Key::F, M, false, now); a.key_down(Key::H, M, false, now); a.key_up(Key::H); if !held.contains(&Key::F) { a.key_up(Key::F); } }
                    20 => { a.key_down(if r(3) == 0 { Key::Y } else { Key::Z }, Mods { cmd: true, ..M }, false, now); }
                    21 => a.go_to([Area::Pattern, Area::Sequence, Area::Play, Area::Tracks, Area::Files, Area::Pattern, Area::Rhythm][r(7)]),
                    22 => a.layout = Layout::ALL[r(4)],
                    _ => { a.pad_tick(now); }
                }
                if r(150) == 0 { for k in held.drain(..) { a.key_up(k); } for b in down.drain(..) { a.pad_up(b, now); }
                    for k in [Key::S, Key::A, Key::F, Key::V] { assert!(!a.phys_held(k), "{k:?} stuck"); }
                }
                a.update(now); a.frame_due(now, now - 0.03);
                view::draw(&mut c, &a, now);
            }
        }));
        if let Err(e) = r { bad.push((seed, at, e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())))); }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
#[allow(unused)] fn _f(_: Focus) {}

// ---- nothing stays held (events shrunk to the fewest that still fail) ----
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ev { K(Key), Ku(Key), Rep(Key), B(Button), Bu(Button), Cmd(Key), Go(Area), Tick }
/// Runs them (a key or button that is down isn't pressed again), lets all go: what stays held.
fn stuck(evs: &[Ev], seed: u64) -> Vec<Key> {
    let mut a = App::new(match seed % 4 { 0 => Song::demo(), 1 => Song::showcase(), 2 => Song::drum_demo(), _ => Song::two_five_one() });
    a.set_library(scratch::scratch("h13_stuck"));
    a.go_to(Area::Pattern);
    let (mut held, mut down): (Vec<Key>, Vec<Button>) = (vec![], vec![]);
    let mut now = 1.0;
    for e in evs {
        now += 0.03;
        match *e {
            Ev::K(k) => if !held.contains(&k) { held.push(k); a.key_down(k, M, false, now); },
            Ev::Ku(k) => if let Some(p) = held.iter().position(|h| *h == k) { held.remove(p); a.key_up(k); },
            Ev::Rep(k) => if held.contains(&k) { a.key_down(k, M, true, now); },
            Ev::B(b) => if !down.contains(&b) { down.push(b); a.pad_down(b, now); },
            Ev::Bu(b) => if let Some(p) = down.iter().position(|h| *h == b) { down.remove(p); a.pad_up(b, now); },
            Ev::Cmd(k) => a.key_down(k, Mods { cmd: true, ..M }, false, now),
            Ev::Go(x) => a.go_to(x),
            Ev::Tick => { a.pad_tick(now); }
        }
        a.update(now);
    }
    for k in held { a.key_up(k); }
    for b in down { a.pad_up(b, now); }
    [Key::X, Key::Z, Key::C, Key::N, Key::D, Key::M, Key::J, Key::Enter].into_iter().filter(|k| a.is_held(*k)).chain([Key::S, Key::A, Key::F, Key::V].into_iter().filter(|k| a.phys_held(*k))).collect()
}
fn random_stuck(keyboard: bool, pad: bool) -> Vec<(u64, Vec<Key>, Vec<Ev>)> {
    let keys = [Key::J, Key::K, Key::L, Key::Semicolon, Key::U, Key::I, Key::O, Key::P, Key::N, Key::M, Key::Comma, Key::Period, Key::D, Key::X, Key::C, Key::B, Key::Z,
        Key::G, Key::H, Key::Y, Key::Q, Key::Digit(1), Key::Digit(3), Key::Space, Key::Tab, Key::Escape, Key::Backspace, Key::Slash, Key::Slash, Key::Enter, Key::Enter, Key::S, Key::A, Key::F, Key::V, Key::D, Key::X, Key::F, Key::G];
    let mut found: Vec<(u64, Vec<Key>, Vec<Ev>)> = vec![];
    for seed in 0..std::env::var("STUCK").ok().and_then(|s| s.parse().ok()).unwrap_or(60u64) {
        let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut r = move |m: usize| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((s >> 33) % m as u64) as usize };
        let mut evs = vec![];
        for _ in 0..80 {
            let k = keys[r(keys.len())]; let b = Button::ALL[r(25)];
            let e = match r(16) { 0..=3 => Ev::K(k), 4..=6 => Ev::Ku(k), 7 => Ev::Rep(k), 8..=10 => Ev::B(b), 11..=13 => Ev::Bu(b), 14 => if r(3) == 0 { Ev::Cmd(Key::Z) } else { Ev::Tick }, _ => Ev::Go([Area::Pattern, Area::Sequence, Area::Tracks, Area::Play, Area::Rhythm, Area::Files][r(6)]) };
            if match e { Ev::K(_) | Ev::Ku(_) | Ev::Rep(_) | Ev::Cmd(_) => keyboard, Ev::B(_) | Ev::Bu(_) | Ev::Tick => pad, _ => true } { evs.push(e); }
        }
        if stuck(&evs, seed).is_empty() { continue; }
        let mut n = evs.len() / 2;
        while n > 0 { let mut i = 0; while i + n <= evs.len() { let mut t = evs.clone(); t.drain(i..i + n); if !stuck(&t, seed).is_empty() { evs = t; } else { i += n; } } n /= 2; }
        let what = stuck(&evs, seed);
        if found.iter().all(|f| f.1 != what || f.2.len() > evs.len()) { found.push((seed, what, evs)); }
    }
    found
}
#[test]
fn nothing_stays_held_keyboard() { let f = random_stuck(true, false); assert!(f.is_empty(), "{} {:#?}", f.len(), f.iter().map(|x| format!("{x:?}")).collect::<Vec<_>>()); }
#[test]
fn nothing_stays_held_pad() { let f = random_stuck(false, true); assert!(f.is_empty(), "{} {:#?}", f.len(), f.iter().map(|x| format!("{x:?}")).collect::<Vec<_>>()); }
#[test]
fn nothing_stays_held_both() { let f = random_stuck(true, true); assert!(f.is_empty(), "{} {:#?}", f.len(), f.iter().map(|x| format!("{x:?}")).collect::<Vec<_>>()); }
/// X held while a remap's new key is waited for (help open): it repeats, then goes up: velocity stays held for good.
#[test]
fn a_key_held_into_the_remap_is_let_go() {
    let mut a = app();
    a.key_down(Key::X, M, false, 1.0);
    a.key_down(Key::Slash, M, false, 1.1); a.key_up(Key::Slash);
    a.key_down(Key::Enter, M, false, 1.2); a.key_up(Key::Enter);
    assert!(a.help_waiting());
    a.key_down(Key::X, M, true, 1.3); a.key_up(Key::X);
    assert!(!a.is_held(Key::Z), "velocity is not held any more");
}
/// Saving fails from the pattern page: does anything on screen say so?
#[test]
fn a_failed_save_from_the_pattern_is_told() {
    let mut a = app();
    let dir = scratch::scratch("h13_nosave");
    a.set_library(dir.clone());
    a.files.file = Some(dir.join("gone").join("nowhere").join("x.song")); std::fs::write(dir.join("gone"), "a file, not a folder").unwrap();
    let was = frame(&a, 50.0, "");
    a.key_down(Key::S, Mods { cmd: true, ..M }, false, 5.0);
    println!("{:?}", a.files.msg);
    assert!(a.files.msg.starts_with("can't save"));
    assert!(was.buf != frame(&a, 50.0, "failed_save").buf, "\"{}\" shows", a.files.msg);
}
