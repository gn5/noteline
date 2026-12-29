//! Bug hunt 13 (2026-12-28), the EWI and SL88 pages: each test states what should be.
use noteline_core::app::{Act, App, Area, Mods, OWN_ROWS};
use noteline_core::canvas::Canvas;
use noteline_core::model::{Plug, Song};
use noteline_core::rig::{Rig, RigIn, EWI, SL88};
use noteline_core::view;
use std::collections::BTreeSet;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

const SR: f32 = 48000.0;
const N: usize = 256;
const SURGE: &str = "aumu:SgXT:VmbA";

fn app(rig: Rig) -> App {
    let mut a = App::new(Song::demo());
    a.set_library(std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("hunt13_rigs"));
    a.shell.sound_on = true;
    a.shell.sound_params = noteline_synth::params;
    a.shell.sound_arts = noteline_synth::articulations;
    a.shell.shapes = noteline_synth::SHAPES;
    a.shell.au_instruments = vec![("aumu:Pt9q:Mdrt".into(), "Pianoteq 9".into()), (SURGE.into(), "Surge XT".into())];
    a.shell.au_effects = vec![("aufx:dLay:oDin".into(), "ValhallaDelay".into()), ("aufx:sMas:oDin".into(), "ValhallaSupermassive".into())];
    a.set_rigs([rig, Rig::default()]);
    a.shell.rigs[EWI].wanted.store(true, Relaxed);
    a.go_to(Area::Rig(0));
    a
}
fn press(a: &mut App, k: Act) { a.act_down(k, Mods::default(), false, 1.0); a.act_up(k); }
fn with_edit(a: &mut App, k: Act) { a.act_down(Act::Edit, Mods::default(), false, 1.0); press(a, k); a.act_up(Act::Edit); }
fn browser() -> App {
    let mut r = Rig::default();
    r.own.on = true;
    let mut a = app(r);
    press(&mut a, Act::Right);
    assert_eq!(a.snd.param, Some(0));
    a
}
fn row(a: &mut App, label: &str) { a.rig_page.own_at = Some(OWN_ROWS.iter().position(|r| r.1 == label).unwrap()); }
fn val(a: &App, label: &str) -> f32 { let i = OWN_ROWS.iter().position(|r| r.1 == label).unwrap(); a.own_value(a.own_param(i).unwrap()) }
/// What the plugin / sound has now after the messages: the CC's last values and the notes down.
#[derive(Default)]
struct Ear { cc: std::collections::BTreeMap<u8, u8>, down: BTreeSet<u8>, ons: Vec<u8> }
impl Ear {
    fn hear(&mut self, e: &RigIn, n: usize) {
        let mut v = Vec::with_capacity(2048);
        e.take_block(&mut v, n, SR as f64);
        for (_, m) in v { match m[0] { 0x90 if m[2] > 0 => { self.down.insert(m[1]); self.ons.push(m[1]); } 0x80 | 0x90 => { self.down.remove(&m[1]); } 0xB0 => { self.cc.insert(m[1], m[2]); } _ => {} } }
    }
}

/// ENTER stops a phrase in the middle of its vibrato: the plate has to come back too, as the breath and the bend do.
#[test]
fn a_phrase_stopped_in_its_vibrato_leaves_the_plate_at_rest() {
    let mut a = browser();
    row(&mut a, "PHRASE");
    a.rig_page.own_phrase = Some(2);                          // slow line
    press(&mut a, Act::Hear);
    let e = a.shell.rigs[EWI].clone();
    let mut ear = Ear::default();
    for _ in 0..3000 { ear.hear(&e, N); if ear.cc.get(&11).is_some_and(|v| *v > 90) { break; } }
    assert!(ear.cc[&11] > 90);
    press(&mut a, Act::Hear);
    assert!(!e.round());
    for _ in 0..4 { ear.hear(&e, N); }
    assert!(ear.down.is_empty());
    assert_eq!(ear.cc[&2], 0);
    assert_eq!(ear.cc[&11], 0, "the plate still pushes the pitch up for what is played next");
}
/// The last phrase asked for while its last note is still held: going round, every note is let go before it begins again.
#[test]
fn a_phrase_taken_with_a_key_still_down_lets_it_go_each_round() {
    let a = browser();
    let e = a.shell.rigs[EWI].clone();
    e.play([0xB0, 2, 90]);
    for (n, was) in [(60, 0), (62, 60), (64, 62), (67, 64)] { e.play([0x90, n, 100]); if was > 0 { e.play([0x80, was, 0]); } std::thread::sleep(Duration::from_millis(30)); }
    let ev = e.phrase().unwrap();
    let mut ear = Ear::default();
    ear.hear(&e, N);
    e.go_round(&ev);
    e.play([0x80, 67, 0]);                                       // and now the player lets go
    ear.hear(&e, N);
    let mut both = 0;
    for _ in 0..(3.0 * SR) as usize / N { ear.hear(&e, N); if ear.down.contains(&67) && ear.down.contains(&60) { both += 1; } }
    assert_eq!(both, 0, "the last note of the round before hangs under the next (blocks)");
}

/// ECHO PATCH locked, BKSP on the sounds ("as it came, but for the locked"): the patch and its amount stay together.
#[test]
fn bksp_on_a_sound_keeps_a_locked_patch_as_loud() {
    let mut a = browser();
    for (what, mix) in [("ECHO PATCH", "ECHOES"), ("SECOND PATCH", "SECOND ECHOES")] {
        row(&mut a, what);
        with_edit(&mut a, Act::Right); with_edit(&mut a, Act::Right); with_edit(&mut a, Act::Right); with_edit(&mut a, Act::Right);
        row(&mut a, mix);
        for _ in 0..3 { with_edit(&mut a, Act::Up); }
        row(&mut a, what);
        press(&mut a, Act::Link);
    }
    let was = ["ECHO PATCH", "ECHOES", "SECOND PATCH", "SECOND ECHOES"].map(|l| val(&a, l));
    println!("{was:?} locks {:?}", a.own().locks);
    assert!(!a.own_name().ends_with(" *"), "nothing here that another sound would lose");
    // another sound and back: both go along
    a.rig_page.own_at = None;
    press(&mut a, Act::Down); press(&mut a, Act::Up);
    assert_eq!(["ECHO PATCH", "ECHOES", "SECOND PATCH", "SECOND ECHOES"].map(|l| val(&a, l)), was);
    press(&mut a, Act::Delete);
    assert_eq!(["ECHO PATCH", "ECHOES", "SECOND PATCH", "SECOND ECHOES"].map(|l| val(&a, l)), was);
}

/// The words say which phrase goes round: another sound picked meanwhile doesn't change it.
#[test]
fn the_page_names_the_phrase_that_goes_round() {
    let mut a = browser();
    let fams = a.own_columns();
    let bowed = fams.iter().position(|f| f.0 == "bowed").unwrap();
    a.rigs[EWI].own.preset = fams[bowed].1[0];
    press(&mut a, Act::Hear);
    let e = a.shell.rigs[EWI].clone();
    let going = a.own_phrase();
    let k = if bowed + 1 < fams.len() { Act::Right } else { Act::Left };
    for _ in 0..3 { press(&mut a, k); }
    assert!(e.round());
    assert_eq!(a.own_phrase(), going, "the same phrase goes round");
}

/// KEEP IN THIS SOUND's own value under a lock is still there once the lock is off, on whichever sound that is done.
#[test]
fn a_lock_taken_off_on_a_kept_sound_gives_its_own_back() {
    let run = |here: bool| {
        let mut a = browser();
        row(&mut a, "RESONANCE");
        for _ in 0..3 { with_edit(&mut a, Act::Right); }
        let mine = val(&a, "RESONANCE");
        row(&mut a, "KEEP IN THIS SOUND"); with_edit(&mut a, Act::Right);
        a.rig_page.own_at = None; press(&mut a, Act::Down);
        row(&mut a, "RESONANCE");
        for _ in 0..8 { with_edit(&mut a, Act::Right); }
        press(&mut a, Act::Link);
        a.rig_page.own_at = None;
        if here { press(&mut a, Act::Up); }
        row(&mut a, "KEEP ON ALL SOUNDS"); with_edit(&mut a, Act::Left);
        a.rig_page.own_at = None;
        if here { press(&mut a, Act::Down); }
        press(&mut a, Act::Up);
        (mine, val(&a, "RESONANCE"))
    };
    let (m, v) = run(false);
    assert_eq!(m, v, "taken off on the other sound");
    let (m, v) = run(true);
    assert_eq!(m, v, "taken off on the kept sound itself");
}

/// LEAPS WAIT 8 ms: a half-way note 5 ms long isn't heard, whatever the buffer.
#[test]
fn a_wait_is_as_long_as_it_says_with_any_buffer() {
    // (real time: the buffers side by side, about 3 s)
    let one = |n: usize| {
        let mut r = Rig { wait: 8.0, ..Rig::default() };
        r.own.on = true;
        let e = RigIn::new(&r);
        let mut ear = Ear::default();
        let block = Duration::from_secs_f64(n as f64 / SR as f64);
        let start = Instant::now();
        // 30 changes A to C by way of a leap 5 ms long, 97 ms apart
        let mut evs: Vec<(f64, [u8; 3])> = vec![(0.0, [0x90, 60, 100])];
        let mut was = 60;
        for k in 0..30 { let t = 0.05 + k as f64 * 0.0973; let to = if was == 60 { 67 } else { 60 };
            evs.extend([(t, [0x90, 80, 100]), (t, [0x80, was, 0]), (t + 0.005, [0x90, to, 100]), (t + 0.005, [0x80, 80, 0])]); was = to; }
        let (mut i, mut b) = (0, 0u32);
        while i < evs.len() || start.elapsed() < Duration::from_secs_f64(evs.last().unwrap().0 + 0.1) {
            let now = start.elapsed();
            while i < evs.len() && now.as_secs_f64() >= evs[i].0 { e.play(evs[i].1); i += 1; }
            while start.elapsed() >= block * b { ear.hear(&e, n); b += 1; }
            std::thread::sleep(Duration::from_micros(200));
        }
        (n, ear.ons.iter().filter(|x| **x == 80).count())
    };
    let res: Vec<_> = std::thread::scope(|s| [64usize, 128, 256, 512, 1024].map(|n| s.spawn(move || one(n))).map(|t| t.join().unwrap()).to_vec());
    println!("(buffer, half-way notes heard of 30): {res:?}");
    assert!(res.iter().all(|r| r.1 <= 2), "{res:?}");
}

/// Random rigs written and read back, odd names and all; keep_patch loses no state.
#[test]
fn random_rigs_come_back() {
    let mut s = 99u64;
    let mut r = move |m: usize| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((s >> 33) % m as u64) as usize };
    let names = ["Surge XT", "  two  spaces ", "%20", "a%b_c", "é à ü 日本", "", "100 % wet", "gone plugin 0", "x\u{a0}y", "%25", "tab\there", "— · *"];
    for _ in 0..4000 {
        let plug = |inst: bool, r: &mut dyn FnMut(usize) -> usize| {
            let id = if inst { [SURGE, "aumu:a_b:c d", "aumu:%20x:_%5F"][r(3)] } else { ["aufx:sMas:oDin", "aufx:a b:%_x"][r(2)] };
            let mut p = Plug::new(id, names[r(names.len())]);
            if r(2) == 0 { p.state = format!("{:x}", r(100000)); }
            if r(3) == 0 { p.called = names[r(names.len())].into(); }
            if r(3) == 0 { p.preset = Some(r(300) as i32); }
            if r(3) == 0 { p.file = format!("Factory/{}", names[r(names.len())]); }
            if !inst { p.bypass = r(2) == 0; }
            for k in 0..r(4) { p.params.push((format!("{}{k}", names[r(names.len())]), r(10000) as f32 / 777.0)); }
            for k in 0..r(3) { p.locks.push(format!("{}{k}", names[r(names.len())])); }
            p
        };
        let mut g = Rig::default();
        if r(2) == 0 { g.chain.push(plug(true, &mut r)); }
        for _ in 0..r(4) { let p = plug(false, &mut r); g.chain.push(p); }
        for _ in 0..r(3) { let i = r(2) == 0; let p = plug(i, &mut r); g.gone.push(p); }
        for _ in 0..r(3) { let mut p = plug(true, &mut r); if p.state.is_empty() { p.state = "a".into(); } g.patches.push(p); }
        g.transpose = r(73) as i32 - 36; g.wait = r(51) as f32; g.step_wait = r(51) as f32; g.move_wait = r(51) as f32; g.duck = r(101) as f32 * 0.37; g.volume = r(80) as f32 * 0.5 - 30.0;
        g.own.on = r(2) == 0; g.own.preset = r(118);
        for _ in 0..r(4) { g.own.mine.insert(r(118), Default::default()); let p = r(118); g.own.mine.entry(p).or_default().insert("reso".into(), r(1000) as f32 / 7.0); g.own.stars.insert(r(118)); g.own.locks.insert(["d_mode", "reso"][r(2)].into()); }
        let states = |g: &Rig| g.chain.iter().chain(&g.gone).chain(&g.patches).filter(|p| p.is_instrument() && !p.state.is_empty()).map(|p| (p.id.clone(), p.state.clone())).collect::<BTreeSet<_>>();
        let before = states(&g);
        g.keep_patch();
        assert_eq!(states(&g), before);
        assert_eq!(Rig::from_text(&g.to_text()).as_ref(), Some(&g), "{}", g.to_text());
    }
}

/// Random keys over the EWI's list with the own sounds, patches and plugins, windows opened and closed: no patch's state is lost
/// but by BKSP twice, none lands on another plugin; drawn, minimal or not; nothing left sounding.
#[test]
fn random_keys_lose_no_patch() {
    let env = |n: &str, d: u64| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    for seed in 0..env("SEEDS", 40) {
        let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut r = move |m: usize| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((s >> 33) % m as u64) as usize };
        let mut g = Rig::default();
        for k in 1..4 { let mut p = Plug::new(if k == 3 { "aumu:Pt9q:Mdrt" } else { SURGE }, if k == 3 { "Pianoteq 9" } else { "Surge XT" }); p.state = format!("a{k}"); if k == 1 { p.called = "breath lead".into(); } g.patches.push(p); }
        g.chain = vec![g.patches[1].clone(), Plug::new("aufx:sMas:oDin", "ValhallaSupermassive")];
        g.wait = 15.0; g.move_wait = 25.0;
        let mut a = app(g);
        a.minimal = seed % 2 == 0;
        // which plugin each state was made in
        let mut made: std::collections::BTreeMap<String, String> = a.rigs[EWI].patches.iter().map(|p| (p.state.clone(), p.id.clone())).collect();
        let e = a.shell.rigs[EWI].clone();
        let mut ear = Ear::default();
        let mut next = 16u32;
        let mut edit = false;
        for i in 0..env("LEN", 300) {
            let k = [Act::Up, Act::Down, Act::Left, Act::Right, Act::Up, Act::Down, Act::Link, Act::Hear, Act::Delete, Act::Back][r(10)];
            let n = a.rigs[EWI].patches.len();
            let bksp = k == Act::Delete;
            match r(9) {
                0..=2 => press(&mut a, k),
                3 | 4 => with_edit(&mut a, k),
                5 => { use noteline_core::app::Key; a.key_down(Key::D, Mods::default(), false, 1.0); a.key_up(Key::D); }
                6 => { edit = !edit; if edit { a.act_down(Act::Edit, Mods::default(), false, 1.0); } else { a.act_up(Act::Edit); } }
                7 => { let n = 50 + r(30) as u8; e.play([0x90, n, 100]); ear.hear(&e, N); e.play([0x80, n, 0]); }
                _ => a.go_to([Area::Rig(0), Area::Rig(0), Area::Rig(SL88 as u8), Area::Mixer, Area::Sounds][r(5)]),
            }
            // the shell: windows
            if let Some(w) = a.shell.au_window.take() {
                let open = a.shell.au_open;
                if shown().with(|s| s.borrow().is_some()) {
                    let (ch, id) = shown().with(|s| s.borrow_mut().take().unwrap());
                    next += 1;
                    if let Some(p) = a.window_closed(ch, &id) { assert_eq!(p.id, id, "seed {seed} step {i}"); p.state = format!("{next:x}"); p.preset = None; if p.is_instrument() && ch == noteline_core::rig::rig_ch(EWI) { made.insert(p.state.clone(), id); } }
                    a.shell.au_open = None;
                    a.rigs_changed();
                } else if open.is_none() { if let Some(id) = a.chain(w.0).and_then(|c| c.get(w.1)).map(|p| p.id.clone()) { shown().with(|s| *s.borrow_mut() = Some((w.0, id))); a.shell.au_open = Some(w); } }
            }
            let g = &a.rigs[EWI];
            assert!(g.patches.len() >= n || bksp || edit, "seed {seed} step {i}: a patch went without BKSP");
            for p in &g.patches { assert_eq!(made.get(&p.state), Some(&p.id), "seed {seed} step {i}: {p:?}"); }
            assert_eq!(Rig::from_text(&g.to_text()).as_ref(), Some(g));
            if i % 7 == 0 { let mut c = Canvas::new(view::W, view::H, 1.0); view::draw(&mut c, &a, 1.0); }
            ear.hear(&e, N);
        }
        shown().with(|s| *s.borrow_mut() = None);
        if edit { a.act_up(Act::Edit); }
        a.act_up(Act::Hear);
        e.stop();
        for _ in 0..40 { ear.hear(&e, N); }
        assert!(ear.down.is_empty(), "seed {seed}: {:?} left", ear.down);
    }
}
/// The window open now, in the shell: (channel, plugin).
fn shown() -> &'static std::thread::LocalKey<std::cell::RefCell<Option<(u8, String)>>> {
    thread_local!(static S: std::cell::RefCell<Option<(u8, String)>> = const { std::cell::RefCell::new(None) });
    &S
}

/// ON off: ENTER on the sounds plays nothing, so nothing goes round either.
#[test]
fn switched_off_no_phrase_goes_round() {
    let mut a = browser();
    a.rigs[EWI].on = false;
    a.rigs_changed();
    press(&mut a, Act::Hear);
    let e = a.shell.rigs[EWI].clone();
    let mut ear = Ear::default();
    for _ in 0..400 { ear.hear(&e, N); }
    assert!(ear.ons.is_empty());
    assert!(!e.round(), "the page says a phrase goes round (ENTER stops) and nothing is heard");
}
/// Drawings at the extremes, to look at.
#[test]
fn frames() {
    let save = |a: &App, name: &str| {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        view::draw(&mut c, a, 1.0);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/hunt13_{name}.png"), c.to_png()).unwrap();
    };
    let mut g = Rig::default();
    for k in 0..24 { let mut p = Plug::new(SURGE, "Surge XT"); p.state = format!("a{k}"); if k % 2 == 0 { p.called = format!("a breath lead with quite a long name {k}"); } g.patches.push(p); }
    g.chain = vec![g.patches[2].clone()];
    for _ in 0..8 { g.chain.push(Plug::new("aufx:sMas:oDin", "ValhallaSupermassive")); }
    g.transpose = -12; g.drive = -3.0; g.wait = 15.0;
    let mut a = app(g.clone());
    a.shell.rigs[EWI].plug(vec!["EWI-USB".into(), "Another long wind controller".into()]);
    for c in 0..12u8 { a.shell.rigs[EWI].heard(&[0xB0, c * 7, 100]); }
    a.shell.rigs[EWI].heard(&[0x90, 72, 100]);
    save(&a, "rig_full");
    a.act_down(Act::Edit, Mods::default(), false, 1.0);
    save(&a, "rig_popup");
    a.act_up(Act::Edit);
    a.go_to(Area::Mixer);
    save(&a, "mixer");
    let mut a = browser();
    for i in 1..OWN_ROWS.len() { a.rig_page.own_at = Some(i); if i != noteline_core::app::OWN_MINE && i != noteline_core::app::OWN_ALL { for _ in 0..3 { with_edit(&mut a, Act::Up); } press(&mut a, Act::Link); } }
    row(&mut a, "KEEP IN THIS SOUND"); with_edit(&mut a, Act::Right);
    row(&mut a, "SECOND PATCH");
    save(&a, "own_full");
    a.act_down(Act::Edit, Mods::default(), false, 1.0);
    save(&a, "own_popup");
    a.act_up(Act::Edit);
}
