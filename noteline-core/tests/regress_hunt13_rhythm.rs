// Bug hunt 13, the RHY page.
#![allow(dead_code)]
mod scratch;
use noteline_core::{app::*, model::*, pad::Button, player::MidiEvent, transport::Transport, App, Canvas};
use noteline_core::app::STEPS;
const SR: f64 = 48000.0;
fn song(slots: usize) -> Song {
    let mut s = String::from("tracker 1\nbpm 120\nloop -\nseq");
    for i in 0..slots { s += &format!(" {i}"); }
    s += "\ntrack 0 0 0\n";
    for i in 0..slots { s += "pattern\nvoice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n"; for b in 0..4 { s += &format!("note {} {} 80 6 0\n", b * 4, 60 + i); } }
    Song::from_text(&s).unwrap()
}
struct U { app: App, now: f64, tr: Transport<u8>, t: f64, main: Vec<MidiEvent>, rhy: Vec<MidiEvent>, x: Vec<f64> }
impl U {
    fn new(n: usize) -> U { let mut app = App::new(song(n)); app.set_library(scratch::scratch("hunt13_rhythm")); U { app, now: 0.0, tr: Transport::new(), t: 0.0, main: vec![], rhy: vec![], x: vec![] } }
    fn down(&mut self, k: Key) { self.app.key_down(k, Mods::default(), false, self.now); self.now += 0.001; }
    fn up(&mut self, k: Key) { self.app.key_up(k); self.now += 0.001; }
    fn key(&mut self, k: Key) { self.down(k); self.up(k); }
    fn hold(&mut self, h: Key, ks: &[Key]) { self.down(h); for k in ks { self.key(*k); } self.up(h); }
    fn undo(&mut self) { self.app.key_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, self.now); self.app.key_up(Key::Z); self.now += 0.001; }
    fn r(&self) -> &App { self.app.rhythm.as_ref().unwrap() }
    fn rm(&mut self) -> &mut App { self.app.rhythm.as_mut().unwrap() }
    fn hits(&self, p: usize) -> Vec<f64> { self.r().song.patterns[p][0].notes.keys().map(|k| time_of(*k)).collect() }
    fn set_chain(&mut self, c: usize, bars: &[usize]) { let r = self.rm(); for k in 0..STEPS { r.song.seq[PROGRAMS + c * STEPS + k] = bars.get(k).copied().unwrap_or(PROGRAMS); } }
    fn run(&mut self, t: f64) {
        while self.t < t {
            let t1 = self.t + 256.0 / SR;
            self.tr.block(&mut self.app, self.t, t1, 0.5 / SR, None, None, 0.0, |_| Some(0));
            self.main.extend(self.tr.here.iter().map(|e| e.0));
            for e in self.tr.rhythm() { self.rhy.push(*e); self.x.push(self.app.player.pos_at(e.t)); }
            self.t = t1;
        }
        self.now = self.now.max(self.t); self.app.update(self.now);
    }
    fn shot(&self, name: &str) {
        let mut c = Canvas::new(noteline_core::view::W, noteline_core::view::H, 2.0);
        noteline_core::view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
}

/// The controller's edit step, kept in the session, is lost by a relaunch on the RHY page.
#[test]
fn edit_step_comes_back_on_rhy() {
    let mut u = U::new(1);
    u.app.pad_down(Button::Share, 0.0); u.app.pad_down(Button::RUp, 0.0); u.app.pad_up(Button::RUp, 0.0); u.app.pad_down(Button::RUp, 0.1); u.app.pad_up(Button::RUp, 0.1); u.app.pad_up(Button::Share, 0.2);
    let on_pattern = (u.app.pad.step_on, u.app.pad.step());
    assert_eq!(on_pattern, (true, 3));
    u.app.go_to(Area::Rhythm);
    let s = u.app.session_text();
    let mut b = App::new(song(1));
    assert!(b.restore_session(&s, 0.0, &|_| None));
    let live = b.rhythm.as_ref().unwrap().pad.step_on;
    b.go_to(Area::Pattern);
    assert_eq!((live, b.pad.step_on, b.pad.step()), (true, true, 3), "on RHY, then back on the pattern");
}

/// Undo of a page setting puts the cursor where the edit was made.
#[test]
fn undo_of_a_setting_goes_back_to_the_setting() {
    let mut u = U::new(1);
    u.app.go_to(Area::Rhythm);
    u.key(Key::J); u.key(Key::K); u.key(Key::K);
    let row = u.r().inner.as_ref().unwrap().row;
    assert_eq!(u.r().rhythm_zone(), Some(RhyZone::Settings));
    u.hold(Key::D, &[Key::J]); assert_ne!(u.r().song.tracks[0].vel, 100);
    u.key(Key::Semicolon); assert_eq!(u.r().rhythm_zone(), Some(RhyZone::Bar));
    u.undo();
    assert_eq!((u.r().rhythm_zone(), u.r().inner.as_ref().unwrap().row), (Some(RhyZone::Settings), row));
}

/// FOLLOW: a hold that goes on in another bar is another edit.
#[test]
fn follow_turning_under_a_held_key_makes_two_undo_steps() {
    let mut u = U::new(1);
    u.app.go_to(Area::Rhythm);
    for p in 0..2 { let h = u.r().song.patterns[0][0].notes.values().next().unwrap().clone(); let n = &mut u.rm().song.patterns[p][0].notes; n.clear(); n.insert(0, h); }
    u.set_chain(0, &[0, 1]);
    { let i = u.rm().inner.as_mut().unwrap(); i.on = true; i.follow = true; }
    u.key(Key::Space); u.run(1.0);
    assert_eq!(u.r().view_slot(), 0);
    for _ in 0..20 { u.key(Key::L); }
    let start = (u.r().song.patterns[0][0].notes[&0].off, u.r().song.patterns[1][0].notes[&0].off);
    u.down(Key::B); u.key(Key::Semicolon);
    let one = u.r().song.patterns[0][0].notes[&0].off; assert_ne!(one, start.0);
    u.run(2.6); assert_eq!(u.r().view_slot(), 1);
    u.key(Key::Semicolon); u.up(Key::B);
    assert_ne!(u.r().song.patterns[1][0].notes[&0].off, start.1);
    u.undo();
    assert_eq!((u.r().song.patterns[0][0].notes[&0].off, u.r().song.patterns[1][0].notes[&0].off), (one, start.1), "one undo: only the second bar's edit");
}

/// In a shorter meter a bar whose hits are all in the hidden beats counts as free: Z copies over it.
#[test]
fn a_bar_with_hidden_hits_is_not_free() {
    let mut u = U::new(1);
    u.app.go_to(Area::Rhythm);
    // bar 24 only hits beat 4, in no chain; every other bar of the page has hits
    let h = u.r().song.patterns[0][0].notes.values().next().unwrap().clone();
    for p in 0..PAGE_BARS { let n = &mut u.rm().song.patterns[p][0].notes; n.clear(); n.insert(if p == 23 { 12 * TK } else { 0 }, h.clone()); }
    for c in 0..PAGE_CHAINS { u.set_chain(c, &[0]); }
    u.app.set_meter(3);
    assert!(u.hits(23).is_empty());
    u.key(Key::O); assert_eq!(u.r().rhythm_zone(), Some(RhyZone::Bars));
    u.key(Key::Z);
    u.app.set_meter(4);
    assert_eq!(u.hits(23), [12.0], "bar 24's own hit is still there");
}

/// The programs don't follow each other: a key fx in a bar no chain plays changes no chain.
#[test]
fn a_key_fx_in_an_unused_bar_leaves_the_chains_alone() {
    let play = |fx: bool| {
        let mut u = U::new(1);
        u.app.go_to(Area::Rhythm);
        u.set_chain(0, &[0]);
        for c in 1..PAGE_CHAINS { u.set_chain(c, &[]); }
        let h = u.r().song.patterns[0][0].notes.values().next().unwrap().clone();
        let mut f = h.clone(); if fx { f.fx = vec![Fx { kind: FxKind::Ton, val: ton_val(5, 0) }]; }
        u.rm().song.patterns[20][0].notes.insert(0, f);
        u.rm().inner.as_mut().unwrap().on = true;
        u.key(Key::Space); u.run(1.9);
        u.rhy.iter().filter(|e| e.is_on()).map(|e| e.msg[1]).collect::<Vec<_>>()
    };
    assert_eq!(play(false), play(true));
}

/// A hit typed by a degree is heard as the page's hit, what it becomes.
#[test]
fn a_typed_hit_sounds_as_the_hit_it_is() {
    let mut u = U::new(1);
    u.app.go_to(Area::Rhythm);
    u.rm().song.patterns[0][0].notes.clear();
    u.key(Key::Digit(2)); u.run(0.3);
    let n = u.r().song.patterns[0][0].notes.values().next().unwrap().midi;
    let heard: Vec<u8> = u.rhy.iter().filter(|e| e.is_on()).map(|e| e.msg[1]).collect();
    assert_eq!(heard, [n as u8]);
}

#[test]
fn hits_brought_back_by_the_meter_are_the_page_s() {
    let mut u = U::new(1);
    u.app.go_to(Area::Rhythm);
    u.app.set_meter(3);
    u.key(Key::J); u.key(Key::K); u.hold(Key::D, &[Key::K, Key::K]);
    u.app.set_meter(4);
    let mut m: Vec<i32> = u.r().song.patterns.iter().flat_map(|p| p[0].notes.values().map(|n| n.midi)).collect(); m.sort(); m.dedup();
    assert_eq!(m.len(), 1);
}

/// Random: tempo, chains picked, loops, pages, busy blocks, on / off, FOLLOW, drawn: every whole bar plays the bar `place` says, and an
/// undisturbed chain goes step by step round its span.
#[test]
fn random_bars_play_the_chain() {
    let n = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    for seed in 1..=n("SEEDS", 12) {
        let mut x = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
        let mut rnd = move |m: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % m };
        let mut u = U::new(3);
        u.app.go_to(Area::Rhythm);
        u.rm().inner.as_mut().unwrap().on = true; u.rm().inner.as_mut().unwrap().follow = rnd(2) == 0;
        u.key(Key::Space);
        let mut seen: std::collections::BTreeMap<i64, (usize, bool, Vec<f64>)> = Default::default();   // bar -> slot, touched, its hits then
        let mut touched = true;
        while u.t < 40.0 {
            if rnd(120) == 0 { u.app.song.bpm = 80.0 + rnd(120) as f64; }
            if rnd(1100) == 0 {
                touched = true;
                match rnd(5) { 0 => u.key(Key::P), 1 => u.key(Key::U), 2 => u.key(Key::Digit(1 + rnd(8) as u8)),
                    3 => { u.key(Key::I); u.key(Key::A); }, _ => { u.key(Key::I); u.key(Key::Semicolon); u.key(Key::Z); } }
                if u.r().focus == Focus::Pattern { u.key(Key::I); }
            }
            if rnd(1500) == 0 { u.shot("hunt13_random"); }
            let t1 = u.t + 256.0 / SR;
            if rnd(60) == 0 { for _ in 0..rnd(8) { let t1 = u.t + 256.0 / SR; u.tr.skip(u.t, t1, 0.5 / SR, 0.0, |_| Some(0)); for e in u.tr.rhythm() { u.rhy.push(*e); u.x.push(u.app.player.pos_at(e.t)); } u.t = t1; } } else { u.run(t1 - 1e-9); }
            let pos = u.app.player.pos_at(u.t); let bar = (pos / 16.0).floor() as i64;
            if pos >= 0.0 && (4.0..12.0).contains(&(pos - bar as f64 * 16.0)) {
                if let Some((s, _)) = u.r().player.place(u.t) { let r = u.app.rhythm.as_ref().unwrap(); let w = r.song.patterns[r.song.seq[s]][0].notes.iter().map(|(k, n)| time_of(*k + n.off)).collect::<Vec<_>>();
                    let e = seen.entry(bar).or_insert((s, false, w)); assert_eq!(e.0, s, "seed {seed} bar {bar}: the step changed inside it"); if touched { e.1 = true; } touched = false; }
            } else if touched { if let Some(e) = seen.get_mut(&bar) { e.1 = true; } }
        }
        let mut per: std::collections::BTreeMap<i64, Vec<f64>> = Default::default();
        for (e, x) in u.rhy.iter().zip(&u.x) { if e.is_on() { let b = ((x + 0.02) / 16.0).floor(); per.entry(b as i64).or_default().push(x - b * 16.0); } }
        let last = *seen.keys().last().unwrap(); let mut checked = 0;
        for (b, (_, t, want)) in &seen {
            if *b == last || *b == 0 { continue; }
            if *t || seen.get(&(b - 1)).is_none_or(|q| q.1) || seen.get(&(b + 1)).is_some_and(|q| q.1) { continue; }
            checked += 1;
            let got = per.get(b).cloned().unwrap_or_default();
            assert!(got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.02), "seed {seed} bar {b}: {got:?} for {want:?}");
        }
        println!("seed {seed}: {checked} bars checked of {}", seen.len());
    }
}

#[test]
fn shots() {
    let mut u = U::new(2);
    u.app.signs = true; u.app.names = true; u.app.minimal = true; u.app.score = true;
    u.app.go_to(Area::Rhythm);
    u.app.set_meter(7);
    { let r = u.rm(); r.set_ticks(9); }
    { let i = u.rm().inner.as_mut().unwrap(); i.on = true; i.follow = true; }
    let h = u.r().song.patterns[0][0].notes.values().next().unwrap().clone();
    let rows = u.r().song.patterns[0][0].rows.clone();
    for r in rows { let mut n = h.clone(); n.fx = vec![Fx { kind: FxKind::Ret, val: 4 }]; u.rm().song.patterns[0][0].notes.insert(r, n); }
    u.key(Key::Space); u.run(1.7); u.shot("hunt13_dense");
    let mut u = U::new(2);
    u.app.signs = true; u.app.go_to(Area::Rhythm);
    { let i = u.rm().inner.as_mut().unwrap(); i.on = true; i.follow = true; }
    u.key(Key::K); u.key(Key::Space); u.run(1.2); u.shot("hunt13_signs");
    u.key(Key::I); u.run(3.3); u.shot("hunt13_follow_chains");
}

/// The same on the pattern (its own FOLLOW): not RHY's alone.
#[test]
fn follow_on_the_pattern_under_a_held_key_too() {
    let mut u = U::new(2);
    u.app.follow = true;
    for _ in 0..20 { u.key(Key::L); }
    u.key(Key::Space); u.run(0.8);
    u.down(Key::B); u.key(Key::Semicolon);
    let one = u.app.song.patterns[0][0].notes[&0].off; assert_ne!(one, 0);
    u.run(2.6); assert_eq!(u.app.seq_cur, 1);
    u.key(Key::Semicolon); u.up(Key::B);
    assert_ne!(u.app.song.patterns[1][0].notes[&0].off, 0);
    u.undo();
    assert_eq!((u.app.song.patterns[0][0].notes[&0].off, u.app.song.patterns[1][0].notes[&0].off), (one, 0));
}

/// Random keys and buttons crossing between the pages: all let go, neither app still holds anything.
#[test]
fn nothing_stays_held_across_the_two_apps() {
    let keys = [Key::S, Key::A, Key::F, Key::V, Key::D, Key::X, Key::C, Key::B, Key::Z, Key::G, Key::Enter, Key::J, Key::K, Key::L, Key::Semicolon, Key::U, Key::I, Key::O, Key::P, Key::N, Key::M, Key::Comma, Key::Period, Key::Digit(1), Key::Digit(3), Key::Slash, Key::Escape, Key::Tab, Key::Space];
    let pads = [Button::A, Button::B, Button::X, Button::Y, Button::LB, Button::RB, Button::LT, Button::RT, Button::Up, Button::Down, Button::Left, Button::Right, Button::LUp, Button::LDown, Button::Menu, Button::View, Button::L3, Button::R3, Button::Share];
    for seed in 1..=60u64 {
        let mut x = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
        let mut rnd = move |m: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % m };
        let mut u = U::new(2);
        let (mut kd, mut pd): (Vec<Key>, Vec<Button>) = (vec![], vec![]);
        for i in 0..200 {
            u.now += 0.03;
            if rnd(15) == 0 { u.app.go_to(if rnd(2) == 0 { Area::Rhythm } else { Area::Pattern }); }
            if rnd(3) > 0 { let k = keys[rnd(keys.len() as u64) as usize]; if let Some(j) = kd.iter().position(|q| *q == k) { kd.remove(j); u.app.key_up(k); } else { kd.push(k); u.app.key_down(k, Mods::default(), false, u.now); } }
            else { let b = pads[rnd(pads.len() as u64) as usize]; if let Some(j) = pd.iter().position(|q| *q == b) { pd.remove(j); u.app.pad_up(b, u.now); } else { pd.push(b); u.app.pad_down(b, u.now); } }
            if rnd(10) == 0 {
                for k in kd.drain(..) { u.app.key_up(k); } for b in pd.drain(..) { u.app.pad_up(b, u.now); }
                for (who, a) in [("app", &u.app), ("rhy", u.app.rhythm.as_deref().unwrap())] {
                    assert!(!a.any_held() && [Key::S, Key::A, Key::F, Key::V].iter().all(|k| !a.phys_held(*k)), "seed {seed} step {i}: {who} holds");
                }
            }
        }
    }
}
