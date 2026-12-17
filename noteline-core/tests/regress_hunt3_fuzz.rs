//! Bug hunt 3 (2026-11-21): a broad fuzz over today's state space (meters 1–7, ticks 1–9, snap / exact, the PLAY
//! fields, pad buttons, layouts, the drum grid, sections, loops, locks) with invariants after every step, plus the
//! session and the files page.
mod scratch;

use noteline_core::app::{Area, Field};
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::player::PlayMode;
use noteline_core::Layout;
use noteline_core::{view, App, Canvas, Key, Mods};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

fn lib(name: &str) -> PathBuf {
    scratch::scratch(&format!("hunt3_{name}"))
}

// ---------------------------------------------------------------------------------------------------------------
// invariants

fn plain(s: &Song) -> Song {
    let mut s = s.clone();
    for t in &mut s.tracks { t.mute = false; t.solo = false; }
    s
}

fn check_voice(v: &Voice, what: &str) -> Result<(), String> {
    if v.rows.is_empty() { return Err(format!("{what}: no rows")); }
    for w in v.rows.windows(2) { if !(w[0] < w[1]) { return Err(format!("{what}: rows not sorted {:?}", v.rows)); } }
    if v.rows[0] < 0 || *v.rows.last().unwrap() >= v.end { return Err(format!("{what}: rows outside 0..{} {:?}", v.end, v.rows)); }
    for k in v.notes.keys() {
        if !v.rows.iter().any(|r| key(*r) == *k) { return Err(format!("{what}: note at {} on no row {:?}", time_of(*k), v.rows)); }
    }
    for k in v.points.keys() {
        if !v.rows.iter().any(|r| key(*r) == *k) { return Err(format!("{what}: point at {} on no row {:?}", time_of(*k), v.rows)); }
    }
    Ok(())
}

fn check_song(s: &Song) -> Result<(), String> {
    if s.seq.is_empty() { return Err("empty seq".into()); }
    for p in &s.seq { if *p >= s.patterns.len() { return Err(format!("seq names pattern {p} of {}", s.patterns.len())); } }
    let end = s.bar_end();
    for (pi, p) in s.patterns.iter().enumerate() {
        if p.len() != s.tracks.len() { return Err(format!("pattern {pi} has {} voices for {} tracks", p.len(), s.tracks.len())); }
        for (vi, v) in p.iter().enumerate() {
            if v.end != end { return Err(format!("p{pi} v{vi}: end {} vs bar {end}", v.end)); }
            if v.grid != s.grid() { return Err(format!("p{pi} v{vi}: grid {} vs song {}", v.grid, s.grid())); }
            check_voice(v, &format!("p{pi} v{vi}"))?;
        }
    }
    if let Some((a, b)) = s.loop_range { if a > b || b >= s.seq.len() { return Err(format!("loop {a}..{b} of {}", s.seq.len())); } }
    if s.sections.is_empty() || s.sections[0].start != 0 { return Err(format!("sections {:?}", s.sections)); }
    for w in s.sections.windows(2) { if w[0].start >= w[1].start { return Err(format!("sections not increasing {:?}", s.sections)); } }
    if s.sections.last().unwrap().start >= s.seq.len() { return Err(format!("section past the seq {:?} len {}", s.sections, s.seq.len())); }
    for v in s.views.iter().flatten() { if *v >= s.tracks.len() { return Err(format!("view names column {v}")); } }
    match Song::from_text(&s.to_text()) {
        None => return Err("text doesn't load".into()),
        Some(b) if b != *s => return Err(format!("text round trip differs:\n{}\n----\n{}", s.to_text(), b.to_text())),
        _ => {}
    }
    Ok(())
}

fn check_app(app: &App) -> Result<(), String> {
    check_song(&app.song)?;
    let s = &app.song;
    if app.cur_v >= s.tracks.len() { return Err(format!("cur_v {} of {}", app.cur_v, s.tracks.len())); }
    if app.seq_cur > s.seq.len() { return Err(format!("seq_cur {} of {}", app.seq_cur, s.seq.len())); }
    let n = app.voice(app.cur_v).rows.len();
    if app.cur_s() >= n { return Err(format!("cur_s {} of {n} rows", app.cur_s())); }
    for (nm, l) in [("start", app.player.lock_start), ("end", app.player.lock_end)] {
        if let Some((slot, t)) = l {
            if slot >= s.seq.len() && std::env::var("SKIP_LOCK").is_err() { return Err(format!("lock {nm} slot {slot} of {}", s.seq.len())); }
            if t < 0 || t >= s.bar_end() { return Err(format!("lock {nm} at {t} past the bar {}", s.bar_end())); }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// the fuzzer

#[derive(Clone, Copy, Debug)]
enum Ev {
    Down(Key, Mods), Up(Key),
    PadDown(Button), PadUp(Button),
    /// into the PLAY fields onto field i, D held + arrow
    FieldEdit(usize, Key),
    Wait(u8),
    Undo, Redo,
    Go(u8),
}

const KEYS: &[Key] = &[Key::Up, Key::Down, Key::Left, Key::Right, Key::Up, Key::Down, Key::Left, Key::Right,
    Key::J, Key::K, Key::L, Key::Semicolon, Key::J, Key::K, Key::L, Key::Semicolon,
    Key::X, Key::Z, Key::C, Key::V, Key::S, Key::N, Key::B, Key::D, Key::F, Key::A, Key::G, Key::M, Key::H,
    Key::Tab, Key::Q, Key::W, Key::E, Key::R, Key::T, Key::Y, Key::U, Key::I, Key::O, Key::P, Key::Minus, Key::Plus, Key::Enter, Key::Escape, Key::Backspace,
    Key::Digit(0), Key::Digit(1), Key::Digit(2), Key::Digit(3), Key::Digit(4), Key::Digit(5), Key::Digit(6), Key::Digit(7), Key::Digit(8), Key::Digit(9),
    Key::Slash, Key::Comma, Key::Period, Key::Space];
const HOLD: &[Key] = &[Key::D, Key::X, Key::Z, Key::C, Key::S, Key::B, Key::V, Key::A, Key::F, Key::J];
const FIELDS: [Field; 10] = [Field::Mode, Field::Beats, Field::Listen, Field::Advance, Field::Follow, Field::Transpose, Field::Bpm, Field::Meter, Field::Ticks, Field::Snap];

struct Rng(u64);
impl Rng {
    fn r(&mut self, m: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % m }
}

#[derive(Clone, Copy, Debug)]
struct Start { song: u8, meter: u32, ticks: u32, exact: bool, drums: bool }

fn start_of(seed: u64) -> Start {
    let mut r = Rng(seed ^ 0x9e37_79b9_7f4a_7c15);
    Start { song: r.r(4) as u8, meter: 1 + r.r(7) as u32, ticks: 1 + r.r(9) as u32, exact: r.r(2) == 0, drums: r.r(3) == 0 }
}

fn gen(seed: u64, n: usize) -> Vec<Ev> {
    let mut r = Rng(seed);
    let mut out = vec![]; let mut held: Vec<Key> = vec![]; let mut pads: Vec<Button> = vec![];
    for _ in 0..n {
        let c = r.r(100);
        if c < 9 { let h = HOLD[r.r(HOLD.len() as u64) as usize]; if !held.contains(&h) { held.push(h); out.push(Ev::Down(h, Mods::default())); } continue; }
        if c < 16 && !held.is_empty() { let h = held.remove(r.r(held.len() as u64) as usize); out.push(Ev::Up(h)); continue; }
        if c < 24 { let b = Button::ALL[r.r(25) as usize]; if !pads.contains(&b) { pads.push(b); out.push(Ev::PadDown(b)); } continue; }
        if c < 30 && !pads.is_empty() { let b = pads.remove(r.r(pads.len() as u64) as usize); out.push(Ev::PadUp(b)); continue; }
        if c < 34 { let f = r.r(9) as usize; let k = [Key::Left, Key::Right, Key::Up, Key::Down][r.r(4) as usize]; out.push(Ev::FieldEdit(f, k)); continue; }
        if c < 36 { out.push(Ev::Wait(r.r(40) as u8)); continue; }
        if c < 38 { out.push(Ev::Undo); continue; }
        if c < 39 { out.push(Ev::Redo); continue; }
        if c < 45 { out.push(Ev::Go([0, 0, 0, 0, 1, 2, 3][r.r(7) as usize])); continue; }
        if c < 47 { let d = 1 + r.r(8) as u8; out.push(Ev::Down(Key::Digit(d), Mods { alt: true, ..Mods::default() })); out.push(Ev::Up(Key::Digit(d))); continue; }
        let k = KEYS[r.r(KEYS.len() as u64) as usize];
        let mut m = Mods::default();
        if r.r(12) == 0 { m.shift = true; }
        out.push(Ev::Down(k, m)); out.push(Ev::Up(k));
    }
    for h in held { out.push(Ev::Up(h)); }
    for b in pads { out.push(Ev::PadUp(b)); }
    out
}

fn make_app(st: Start, libdir: &std::path::Path) -> App {
    let mut song = match st.song { 0 => Song::demo(), 1 => Song::drum_demo(), 2 => Song::showcase(), _ => Song::metal_demo() };
    song.set_meter(st.meter);
    song.set_ticks(st.ticks, st.exact);
    let mut app = App::new(Song::demo());
    app.load_song(song, 0.5);
    app.set_library(libdir.to_path_buf());
    app.shell.sound_on = true;
    app.tick_exact = st.exact;
    if st.drums && st.song == 1 { app.show_drums(); }
    app
}

/// Runs the events; Err(msg) on a panic or a broken invariant.
fn run(st: Start, evs: &[Ev], draw: bool, deep: bool) -> Result<(), String> {
    let libdir = lib("fuzz");
    let r = catch_unwind(AssertUnwindSafe(|| -> Result<(), String> {
        let mut app = make_app(st, &libdir);
        check_app(&app).map_err(|e| format!("start: {e}"))?;
        let mut now = 1.0;
        let mut base = plain(&app.song);         // the song when the history was last empty
        let mut c = Canvas::new(view::W, view::H, 1.0);
        for (i, e) in evs.iter().enumerate() {
            match *e {
                Ev::Down(k, m) => app.key_down(k, m, false, now),
                Ev::Up(k) => app.key_up(k),
                Ev::PadDown(b) => app.pad_down(b, now),
                Ev::PadUp(b) => app.pad_up(b, now),
                Ev::FieldEdit(f, k) => {
                    if !app.any_held() && !app.help.open {
                        app.go_to(Area::Play);
                        for _ in 0..20 { if app.seq_field == Some(FIELDS[f]) { break; } app.key_down(Key::Semicolon, Mods::default(), false, now); app.key_up(Key::Semicolon); }
                        app.key_down(Key::D, Mods::default(), false, now);
                        app.key_down(k, Mods::default(), false, now); app.key_up(k);
                        app.key_up(Key::D);
                    }
                }
                Ev::Wait(n) => { for _ in 0..n { now += 0.05; app.pad_tick(now); app.update(now); app.player.drain(now); } }
                Ev::Undo => { app.key_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, now); app.key_up(Key::Z); }
                Ev::Redo => { app.key_down(Key::Z, Mods { cmd: true, shift: true, ..Mods::default() }, false, now); app.key_up(Key::Z); }
                Ev::Go(a) => if !app.any_held() { app.go_to([Area::Pattern, Area::Sequence, Area::Tracks, Area::Play][a as usize]); },
            }
            now += 0.01; app.pad_tick(now); app.update(now); app.player.drain(now);
            if app.shell.quit_asked { app.shell.quit_asked = false; }
            if draw && i % 20 == 0 { view::draw(&mut c, &app, now); }
            check_app(&app).map_err(|e| format!("step {i} {e:?}: {}", e))?;
            let (u, rd) = app.history_ids();
            if u.is_empty() && rd.is_empty() { base = plain(&app.song); }
        }
        if draw { view::draw(&mut c, &app, now); }
        if std::env::var("STATS").is_ok() { println!("undo {} seq {} pats {} tracks {} meter {} ticks {} focus {:?} layout {:?} secs {} loop {:?} locks {:?} {:?}", app.undo_len(), app.song.seq.len(), app.song.patterns.len(), app.song.tracks.len(), app.song.beats_per_bar, app.song.ticks, app.focus, app.layout, app.song.sections.len(), app.song.loop_range, app.player.lock_start, app.player.lock_end); }
        if deep && app.undo_len() < 190 {
            // undo all the way back: the start song; redo all the way: the end song
            while app.can_redo() { app.redo(); check_app(&app).map_err(|e| format!("redoing first: {e}"))?; }
            let end = plain(&app.song);
            let n = app.undo_len();
            for _ in 0..n { app.undo(); check_app(&app).map_err(|e| format!("undoing: {e}"))?; }
            if plain(&app.song) != base { return Err(format!("undo all != start\n{}\n----\n{}", base.to_text(), plain(&app.song).to_text())); }
            while app.can_redo() { app.redo(); check_app(&app).map_err(|e| format!("redoing: {e}"))?; }
            if plain(&app.song) != end { return Err(format!("redo all != end\n{}\n----\n{}", end.to_text(), plain(&app.song).to_text())); }
        }
        Ok(())
    }));
    let skip = std::env::var("SKIP").unwrap_or_default();
    match r {
        Ok(Err(m)) if skip.split(',').any(|s| !s.is_empty() && m.contains(s)) => Ok(()),
        Ok(r) => r,
        Err(e) => Err(format!("PANIC {}", e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())),
    }
}

fn first_line(s: &str) -> String {
    // the kind of failure, without numbers that shift as the case shrinks
    s.lines().next().unwrap_or("").split_once(": ").map_or(s.lines().next().unwrap_or("").to_string(), |x| x.1.to_string()).split('[').next().unwrap_or("").chars().filter(|c| !c.is_ascii_digit()).take(40).collect()
}

fn minimise(st: Start, mut evs: Vec<Ev>, draw: bool, deep: bool) -> Vec<Ev> {
    let msg = first_line(&run(st, &evs, draw, deep).unwrap_err());
    let mut chunk = evs.len() / 2;
    while chunk >= 1 {
        let mut i = 0;
        while i < evs.len() {
            let mut t = evs.clone(); let e = (i + chunk).min(t.len()); t.drain(i..e);
            if run(st, &t, draw, deep).err().map(|m| first_line(&m)).as_deref() == Some(&msg) { evs = t; } else { i += chunk; }
        }
        chunk /= 2;
    }
    evs
}

#[test]
fn fuzz_today() {
    std::panic::set_hook(Box::new(|_| {}));
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
    let start: u64 = std::env::var("START").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let len: usize = std::env::var("LEN").ok().and_then(|s| s.parse().ok()).unwrap_or(300);
    let draw = std::env::var("NODRAW").is_err();
    let mut found = std::collections::BTreeMap::new();
    for seed in start..start + seeds {
        let st = start_of(seed);
        let evs = gen(seed, len);
        if let Err(m) = run(st, &evs, draw, true) {
            let k = first_line(&m);
            if found.contains_key(&k) { continue; }
            let min = minimise(st, evs, draw, true);
            let msg = run(st, &min, draw, true).unwrap_err();
            found.insert(k, (seed, st, min, msg));
        }
    }
    let _ = std::panic::take_hook();
    for (seed, st, evs, msg) in found.values() { println!("FAIL seed {seed} {st:?}\n  {}\n  {:?}\n", msg.chars().take(1500).collect::<String>(), evs); }
}

/// Linking a column (L / A tapped) on a row its left neighbour has no row in (a 32nd between its 16ths): the leader
/// gets a blank at that time but no row for it, so the note sits on no row (not shown, not editable, `check_voice`).
#[test]
fn link_on_a_row_the_leader_lacks_leaves_a_note_on_no_row() {
    let mut song = Song::demo();
    for v in &mut song.patterns[song.seq[0]] { v.links.clear(); }
    let p = song.seq[0];
    song.patterns[p][1] = { let mut v = Voice::grid_bar(key(16.0), key(1.0)); v.divide(key(0.0), key(4.0), 8); v.notes.insert(key(0.5), DEFAULT_NOTE); v };
    song.patterns[p][0] = Voice::grid_bar(key(16.0), key(1.0));
    let mut app = App::new(Song::demo());
    app.load_song(song, 0.5);
    app.cur_v = 1;
    app.set_row(app.voice(1).rows.iter().position(|r| near(*r, 0.5)).unwrap());
    app.act_down(Key::L, Mods::default(), false, 1.0); app.act_up(Key::L);
    assert!(app.voice(1).links.iter().any(|l| l.0 <= key(0.5) && l.1 > key(0.5)), "linked: {:?}", app.voice(1).links);
    check_song(&app.song).unwrap();
}

/// A new column in a song of 3 ticks a beat: its voices come with a row every 16th (grid 1), not the song's ticks.
#[test]
fn new_column_takes_the_song_ticks() {
    let mut song = Song::demo();
    song.set_ticks(3, false);
    let at = song.add_track(0).unwrap();
    for p in &song.patterns {
        assert!(p[at].grid == song.grid(), "grid {} vs song {}", p[at].grid, song.grid());
        assert_eq!(p[at].rows.len(), 12, "rows {:?}", p[at].rows);
    }
    check_song(&song).unwrap();
}

/// The same in 3 beats a bar at 6 ticks, through the tracks page ("+" row, edit tapped) and the text round trip.
#[test]
fn new_column_from_tracks_page_round_trips() {
    let mut song = Song::demo();
    song.set_meter(3); song.set_ticks(6, false);
    let mut app = App::new(Song::demo()); app.load_song(song, 0.5);
    let n = app.song.tracks.len();
    app.go_to(Area::Tracks);
    app.trk.cur = n;                                       // the "+" row
    app.act_down(Key::X, Mods::default(), false, 1.0); app.act_up(Key::X);
    assert_eq!(app.song.tracks.len(), n + 1, "a column added");
    check_song(&app.song).unwrap();
}

// ---------------------------------------------------------------------------------------------------------------
// the session

fn settings(a: &App) -> String {
    format!("{:?} {} {:?} {:?} {:?} {} {} {} {} {} {} {:?} {:?} {} {} {} {:?}", a.play_mode, a.tick_exact, a.layout, a.advance, a.listen, a.pad.step_on, a.pad.step(),
        a.seam, a.follow, a.paper, a.pre_beats, a.player.lock_start, a.player.lock_end, a.cur_v, a.cur_s(), a.seq_cur, a.area())
}

fn round(a: &App) -> App {
    let text = a.session_text();
    let mut b = App::new(Song::demo());
    b.set_library(a.files.root.clone());
    assert!(b.restore_session(&text, 2.0, &|_| None), "restores");
    b
}

/// Every PLAY field, layout, edit step and lock comes back from the session text, in every meter / tick count.
#[test]
fn session_round_trips_every_play_field() {
    let libdir = lib("session");
    let mut n = 0;
    for &mode in PlayMode::ALL.iter() {
        for exact in [false, true] {
            for (li, layout) in [Layout::Columns, Layout::Bars, Layout::Overview, Layout::Drums].into_iter().enumerate() {
                let mut song = Song::drum_demo();
                let beats = 1 + (n % 7) as u32; let ticks = 1 + (n % 9) as u32; n += 1;
                song.set_meter(beats); song.set_ticks(ticks, exact);
                let mut a = App::new(Song::demo()); a.set_library(libdir.clone()); a.load_song(song, 0.5);
                if layout == Layout::Drums { a.show_drums(); } else { a.layout = layout; }
                a.tick_exact = exact;
                a.go_to(Area::Pattern);
                a.pad_down(Button::Share, 1.0); for _ in 0..li * 3 { a.pad_down(Button::RUp, 1.0); a.pad_up(Button::RUp, 1.0); } a.pad_up(Button::Share, 1.0);
                assert_eq!(a.pad.step() as usize, 1 + li * 3, "the step by Share + right stick");
                a.pad.step_on = li % 2 == 1;
                a.advance = noteline_core::app::Advance::ALL[li % 3]; a.listen = noteline_core::app::Audition::ALL[(li + 1) % 3];
                a.pre_beats = li as u32 * 2; a.paper = exact; a.seam = li == 0 && exact;
                let end = a.song.bar_end(); let g = a.song.grid();
                let last = (end - 1) / g * g;            // the bar's last tick
                a.player.lock_start = Some((0, key(0.0)));
                a.player.lock_end = Some((a.song.seq.len() - 1, last));
                a.play_mode = mode;
                a.cur_v = 3; a.set_row(a.voice(3).rows.len() - 1); a.seq_cur = a.song.seq.len() - 1;
                let b = round(&a);
                assert_eq!(settings(&b), settings(&a), "mode {mode:?} exact {exact} layout {layout:?} {beats}/{ticks}");
                assert_eq!(b.song, a.song);
            }
        }
    }
}

/// A session whose locks don't fit the song (a slot past the sequence) drops them; then "locks" has nothing to play
/// by and should go back to bar start (`locks_settled` runs before the mode is read, so it never does).
#[test]
fn session_with_dropped_locks_leaves_play_mode_on_locks() {
    let mut a = App::new(Song::demo()); a.set_library(lib("session2"));
    a.player.lock_start = Some((0, key(0.0)));
    a.play_mode = PlayMode::Locks;
    let text = a.session_text().replace("locks 0 0 - -", "locks 99 0 - -");
    assert!(text.contains("locks 99 0"), "{text}");
    let mut b = App::new(Song::demo()); b.set_library(lib("session2"));
    assert!(b.restore_session(&text, 2.0, &|_| None));
    assert_eq!(b.player.lock_start, None, "the lock past the sequence goes");
    assert_eq!(b.play_mode, PlayMode::BarStart, "no locks left: bar start");
}

// ---------------------------------------------------------------------------------------------------------------
// the files page

fn files_do(a: &mut App, action: usize, now: f64) {
    a.go_to(Area::Files);
    a.files.cur = action;
    a.act_down(Key::Enter, Mods::default(), false, now); a.act_up(Key::Enter);
}

/// NEW SONG from a 5/4 song at 7 ticks (exact): one pattern, 4/4, 4 ticks, every voice a bar of 16ths.
#[test]
fn new_song_is_one_plain_4_4_pattern() {
    let dir = lib("files_new");
    let mut song = Song::drum_demo(); song.set_meter(5); song.set_ticks(7, true);
    let mut a = App::new(Song::demo()); a.set_library(dir.clone()); a.load_song(song, 0.5);
    a.tick_exact = true;
    a.player.lock_start = Some((1, key(2.0)));
    files_do(&mut a, 2, 1.0);
    let s = &a.song;
    assert_eq!((s.beats_per_bar, s.ticks, s.seq.len(), s.patterns.len()), (4, 4, 1, 1));
    for v in &s.patterns[0] { assert_eq!(v.rows.len(), 16); assert!(v.notes.is_empty() && v.points.is_empty() && v.hidden.is_none() && v.links.is_empty()); }
    assert_eq!(a.player.lock_start, None);
    check_app(&a).unwrap();
}

/// Save and load songs with hidden beats and odd ticks: the loaded song is the saved one; the autosave names stay.
#[test]
fn save_load_hidden_beats_and_odd_ticks() {
    let dir = lib("files_hidden");
    for e in std::fs::read_dir(&dir).unwrap() { let p = e.unwrap().path(); if p.is_file() { std::fs::remove_file(p).unwrap(); } }
    for (beats, ticks, exact) in [(2, 3, false), (3, 5, true), (7, 9, true), (1, 1, true), (5, 7, false)] {
        let mut song = Song::showcase(); song.set_meter(beats); song.set_ticks(ticks, exact);
        check_song(&song).unwrap();
        let mut a = App::new(Song::demo()); a.set_library(dir.clone()); a.load_song(song.clone(), 0.5);
        files_do(&mut a, 1, 1.0);                                  // SAVE AS NEW
        let path = a.files.file.clone().expect("saved");
        let back = noteline_core::library::load(&path).expect("loads");
        assert_eq!(back, song, "{beats}/{ticks} exact {exact}");
        // and back to 4/4 at 4 ticks after loading: the hidden beats come back as they were saved
        let mut b = back.clone(); b.set_meter(4); let mut c = song.clone(); c.set_meter(4);
        assert_eq!(b, c);
    }
    assert!(noteline_core::library::is_autosave_name("2026-11-21 14.32.05 quit song 1"));
    assert!(!noteline_core::library::is_autosave_name("song 1"));
}

fn field_edit(a: &mut App, f: Field, k: Key, now: f64) {
    a.go_to(Area::Play);
    for _ in 0..20 { if a.seq_field == Some(f) { break; } a.key_down(Key::Semicolon, Mods::default(), false, now); a.key_up(Key::Semicolon); }
    assert_eq!(a.seq_field, Some(f));
    a.key_down(Key::D, Mods::default(), false, now); a.key_down(k, Mods::default(), false, now); a.key_up(k); a.key_up(Key::D);
}

/// Meter down through the PLAY field drops a lock in the hidden beat; undo brings the meter and the lock back,
/// redo takes both away again; the session after each keeps what is shown.
#[test]
fn meter_field_undo_keeps_locks() {
    let mut a = App::new(Song::demo()); a.set_library(lib("meter_undo"));
    a.player.lock_end = Some((0, key(14.0))); a.player.lock_start = Some((0, key(2.0))); a.play_mode = PlayMode::Locks;
    field_edit(&mut a, Field::Meter, Key::Left, 1.0);
    assert_eq!(a.song.beats_per_bar, 3);
    assert_eq!(a.player.lock_end, None);
    a.key_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, 1.1); a.key_up(Key::Z);
    assert_eq!(a.song.beats_per_bar, 4);
    assert_eq!(a.player.lock_end, Some((0, key(14.0))));
    let b = round(&a); assert_eq!(b.player.lock_end, Some((0, key(14.0))));
    a.key_down(Key::Z, Mods { cmd: true, shift: true, ..Mods::default() }, false, 1.2); a.key_up(Key::Z);
    assert_eq!((a.song.beats_per_bar, a.player.lock_end), (3, None));
    // ticks too: 4 → 5 → undo, the song as it was
    let before = a.song.clone();
    field_edit(&mut a, Field::Ticks, Key::Right, 1.3);
    assert_eq!(a.song.ticks, 5);
    a.key_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, 1.4); a.key_up(Key::Z);
    assert_eq!(a.song, before);
    check_app(&a).unwrap();
}

/// Random columns (notes on 16ths and tuplet rows, nudges up to half a 16th, meters 1–7) onto random ticks, snap or
/// exact, and back: every note still on a row, nothing lost in exact mode while a free row is possible.
#[test]
fn fuzz_regrid() {
    let mut fails = vec![];
    for seed in 0..std::env::var("REGRID_N").ok().and_then(|s| s.parse().ok()).unwrap_or(3000u64) {
        let mut r = Rng(seed + 77);
        let mut song = Song::demo();
        song.set_meter(1 + r.r(7) as u32);
        let p = song.seq[0];
        let end = song.bar_end();
        let mut v = Voice::grid_bar(end, TK);
        if r.r(2) == 0 { let a = r.r(end as u64 / 4 / TK as u64) as Tk * 4 * TK; v.divide(a, (a + 4 * TK).min(end), 2 + r.r(8) as u32); }
        let rows = v.rows.clone();
        for t in rows { if r.r(3) == 0 { let mut n = DEFAULT_NOTE; n.off = key((r.r(101) as f64 - 50.0) / 100.0 * 0.5); n.midi = 40 + r.r(40) as i32; v.notes.insert(key(t), n); } }
        let count = v.notes.len();
        song.patterns[p][0] = v;
        let mut s = song.clone();
        let mut steps = vec![];
        for _ in 0..3 {
            let t = 1 + r.r(9) as u32; let exact = r.r(2) == 0;
            steps.push((t, exact));
            s.set_ticks(t, exact);
            if let Err(e) = check_song(&s) { fails.push(format!("seed {seed} {steps:?}: {e}")); break; }
            if exact && s.patterns[p][0].notes.len() != count { fails.push(format!("seed {seed} {steps:?}: exact lost notes {} → {}", count, s.patterns[p][0].notes.len())); break; }
            if !exact { break; }
        }
    }
    for f in fails.iter().take(8) { println!("{}", f.chars().take(300).collect::<String>()); }
    assert!(fails.is_empty(), "{} failures", fails.len());
}

/// Exact re-ticking keeps every note at its time: 16ths 0, 1 and 4 onto 1 tick a beat. The 16th at 1 takes tick 4
/// (nudged -3), the note on 4 then finds ticks 4 and 0 taken and wants a row of its own at 4, where the moved one
/// sits: it is dropped.
#[test]
fn exact_ticks_drop_a_note() {
    let mut song = Song::demo();
    let p = song.seq[0];
    let mut v = Voice::grid_bar(key(16.0), key(1.0));
    for (t, m) in [(0.0, 60), (1.0, 62), (4.0, 64)] { v.notes.insert(key(t), Note { midi: m, ..DEFAULT_NOTE }); }
    song.patterns[p][0] = v;
    let mut a = App::new(Song::demo()); a.load_song(song, 0.5);
    a.tick_exact = true;
    a.set_ticks(1);
    let v = a.voice(0);
    let heard: Vec<(f64, i32)> = v.notes.iter().map(|(k, n)| (time_of(*k + n.off), n.midi)).collect();
    assert_eq!(heard.len(), 3, "every note kept: {heard:?} rows {:?}", v.rows);
}
