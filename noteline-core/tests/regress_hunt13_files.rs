//! Bug hunt 13, editing and what is kept: random edits with a meter per bar, marks, sections, locks, chord groups.
#[path = "scratch/mod.rs"] mod scratch;
use noteline_core::app::*;
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::{App, Key, Mods};

struct R(u64);
impl R { fn n(&mut self, m: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % m } }
fn seeds(d: u64) -> u64 { std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(d) }
fn len(d: usize) -> usize { std::env::var("LEN").ok().and_then(|s| s.parse().ok()).unwrap_or(d) }
fn plain(s: &Song) -> Song { let mut s = s.clone(); for t in &mut s.tracks { t.mute = false; t.solo = false; } s }
fn diff(a: &Song, b: &Song) -> String {
    let (a, b) = (a.to_text(), b.to_text());
    let d: Vec<String> = a.lines().zip(b.lines()).filter(|(x, y)| x != y).take(3).map(|(x, y)| format!("{x} | {y}")).collect();
    format!("{d:?} (lines {} / {})", a.lines().count(), b.lines().count())
}
/// Every rule a song keeps; None when whole.
fn broken(s: &Song) -> Option<String> {
    for (pi, p) in s.patterns.iter().enumerate() {
        let end = s.pat_end(pi);
        for (vi, v) in p.iter().enumerate() {
            let at = format!("pattern {pi} voice {vi}");
            if v.end != end { return Some(format!("{at}: end {} not {end}", v.end)); }
            if v.grid != s.grid() { return Some(format!("{at}: grid")); }
            if v.rows.is_empty() || v.rows.windows(2).any(|w| w[1] <= w[0]) || v.rows.iter().any(|r| *r < 0 || *r >= end) { return Some(format!("{at}: rows {:?}", v.rows)); }
            if let Some(k) = v.notes.keys().chain(v.points.keys()).find(|k| !v.rows.contains(k)) { return Some(format!("{at}: something at {} on no row", time_of(*k))); }
            if v.links.iter().any(|(a, b)| *a < 0 || *b > end || a >= b) || v.links.windows(2).any(|w| w[0].1 > w[1].0) { return Some(format!("{at}: links {:?} end {end}", v.links)); }
            if v.splits.iter().any(|x| x.t0 < 0 || x.t1 > end || x.t0 >= x.t1) { return Some(format!("{at}: splits {:?}", v.splits)); }
            for sp in &v.splits { let n = v.rows.iter().filter(|r| **r >= sp.t0 && **r < sp.t1).count(); if n != sp.n as usize { return Some(format!("{at}: tuplet of {} has {n} rows", sp.n)); } }
            if let Some(h) = &v.hidden {
                if h.end <= end { return Some(format!("{at}: hidden end")); }
                if let Some(k) = h.notes.keys().chain(h.points.keys()).find(|k| !h.rows.contains(k)) { return Some(format!("{at}: hidden something at {} on no row", time_of(*k))); }
            }
        }
    }
    if s.seq.iter().any(|p| *p >= s.patterns.len()) { return Some("seq".into()); }
    if s.loop_range.is_some_and(|(a, b)| a > b || b >= s.seq.len()) { return Some(format!("loop {:?}", s.loop_range)); }
    if s.marks.len() > s.seq.len() { return Some("marks".into()); }
    let mut f = s.clone(); f.fix_sections(); f.fix_marks();
    if f != *s { return Some("sections / marks not in order".into()); }
    None
}
fn start(i: u64) -> Song {
    let mut s = match i % 6 { 0 => Song::demo(), 1 => Song::showcase(), 2 => Song::drum_demo(), 3 => Song::piano_demo(), 4 => Song::two_five_one(), _ => Song::metal_demo() };
    if i % 2 == 1 {
        for k in 0..s.patterns.len() { s.set_pat_meter(k, [3, 5, 4, 7, 2][k % 5]); }
        s.sections.push(Section { start: s.seq.len() / 2, color: 3, fold: false }); s.fix_sections();
        s.mark_mut(s.seq.len() - 1).end = 2; s.mark_mut(0).segno = true;
        s.loop_range = Some((0, s.seq.len() - 1));
    }
    Song::from_text(&s.to_text()).unwrap()
}
const TAPS: &[Key] = &[Key::J, Key::K, Key::L, Key::Semicolon, Key::J, Key::K, Key::L, Key::Semicolon, Key::U, Key::I, Key::O, Key::P, Key::D, Key::G, Key::Q, Key::W, Key::E, Key::R, Key::T,
    Key::Digit(0), Key::Digit(1), Key::Digit(2), Key::Digit(3), Key::Digit(5), Key::Digit(6), Key::Digit(7), Key::Digit(9), Key::A, Key::S, Key::F, Key::V, Key::Backspace, Key::Minus, Key::Plus, Key::B, Key::Z, Key::X, Key::Escape];
const HOLDS: &[&[Key]] = &[&[Key::D], &[Key::X], &[Key::C], &[Key::V], &[Key::B], &[Key::Z], &[Key::S], &[Key::A], &[Key::F], &[Key::A, Key::D], &[Key::A, Key::Z], &[Key::D, Key::B], &[Key::X, Key::D], &[Key::A, Key::C], &[Key::F, Key::C]];
const PADS: &[Button] = &[Button::A, Button::B, Button::X, Button::Y, Button::LB, Button::RB, Button::LT, Button::RT, Button::Up, Button::Down, Button::Left, Button::Right];

/// One random thing a player does; what it was.
fn act(a: &mut App, r: &mut R, now: f64) -> String {
    let md = Mods::default();
    match r.n(100) {
        0..=24 => { let k = TAPS[r.n(TAPS.len() as u64) as usize]; a.key_down(k, md, false, now); a.key_up(k); format!("tap {k:?}") }
        25..=59 => {
            let h = HOLDS[r.n(HOLDS.len() as u64) as usize];
            for k in h { a.key_down(*k, md, false, now); }
            let mut s = format!("hold {h:?}:");
            for _ in 0..r.n(4) { let k = TAPS[r.n(TAPS.len() as u64) as usize]; if h.contains(&k) { continue; } a.key_down(k, md, false, now); a.key_up(k); s += &format!(" {k:?}"); }
            for k in h.iter().rev() { a.key_up(*k); }
            s
        }
        60..=66 => { // S + arrows: a selection
            a.key_down(Key::S, md, false, now);
            for _ in 0..r.n(8) + 1 { let k = [Key::J, Key::K, Key::L, Key::Semicolon][r.n(4) as usize]; a.key_down(k, md, false, now); a.key_up(k); }
            a.key_up(Key::S); "select".into()
        }
        67..=74 => { let k = [Key::C, Key::V, Key::V, Key::Z][r.n(4) as usize]; let m = Mods { cmd: true, ..md }; a.key_down(k, m, false, now); a.key_up(k); format!("cmd {k:?}") }
        75..=80 => { let ar = [Area::Pattern, Area::Sequence, Area::Tracks][r.n(3) as usize]; a.go_to(ar); if ar == Area::Sequence { a.seq_field = None; } format!("go {ar:?}") }
        81..=89 => {
            // a field of the PLAY line, changed as the player does
            a.go_to(Area::Play);
            let f = [Field::Meter, Field::Meter, Field::Ticks, Field::Snap, Field::Shown, Field::Transpose, Field::Staff, Field::Mode, Field::Bpm][r.n(9) as usize];
            a.seq_field = Some(f);
            let k = [Key::J, Key::K, Key::L, Key::Semicolon][r.n(4) as usize];
            a.key_down(Key::D, md, false, now); a.key_down(k, md, false, now); a.key_up(k); a.key_up(Key::D);
            if r.n(3) > 0 { a.go_to(Area::Pattern); }
            format!("{f:?} {k:?}")
        }
        90..=94 => {
            let (p, q) = (PADS[r.n(8) as usize], PADS[r.n(12) as usize]);
            a.pad_down(p, now); if p != q { a.pad_down(q, now); a.pad_up(q, now); } a.pad_up(p, now); a.pad_release_all();
            format!("pad {p:?}+{q:?}")
        }
        95 => { let k = [Key::I, Key::O][r.n(2) as usize]; a.key_down(Key::F, md, false, now); a.key_down(k, md, false, now); a.key_up(k); a.key_up(Key::F); format!("lock {k:?}") }
        _ => { let s = r.n(a.song.seq.len() as u64) as usize; a.seq_cur = s; a.last_slot = s; a.clamp_test(); format!("slot {s}") }
    }
}
trait Clamp { fn clamp_test(&mut self); }
impl Clamp for App { fn clamp_test(&mut self) { let s = self.cur_s(); self.set_row(s); } }

fn cursor_ok(a: &App) -> Option<String> {
    if a.perform { return None; }                          // (its own test: play_modes_back…)
    if a.cur_v >= a.song.tracks.len() { return Some("cur_v".into()); }
    if a.seq_cur > a.song.seq.len() || a.view_slot() >= a.song.seq.len() { return Some("seq_cur".into()); }
    let v = &a.song.patterns[a.song.seq[a.view_slot()]][a.cur_v];
    if !v.rows.contains(&a.row_time()) { return Some(format!("cursor at {} on no row", time_of(a.row_time()))); }
    if !a.view_cols().contains(&a.cur_v) { return Some(format!("cursor column {} off screen {:?} view {} {:?} focus {:?} layout {:?}", a.cur_v, a.view_cols(), a.view, a.song.views(), a.focus, a.layout)); }
    for l in [a.player.lock_start, a.player.lock_end].into_iter().flatten() { if l.0 >= a.song.seq.len() || l.1 >= a.song.slot_end(l.0) { return Some(format!("lock {l:?}")); } }
    None
}

fn run(seed: u64, n: usize) -> Result<(), String> {
    let mut r = R(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 77);
    let mut a = App::new(start(seed));
    a.set_library(scratch::scratch("hunt13_edit"));
    a.shell.sound_on = true;
    let first = plain(&a.song);
    if let Some(b) = broken(&a.song) { return Err(format!("seed {seed} at the start: {b}")); }
    let loads = a.shell.loads;
    let mut log: Vec<String> = vec![];
    let mut now = 1.0;
    let mut dropped = false;
    for i in 0..n {
        now += 0.05;
        log.push(act(&mut a, &mut r, now));
        a.update(now);
        if a.shell.loads != loads { return Ok(()); }
        dropped |= a.undo_len() >= 200;
        let tail = || log[log.len().saturating_sub(5)..].join(" / ");
        if let Some(b) = broken(&a.song) { return Err(format!("seed {seed} step {i}: {b} after {}", tail())); }
        if let Some(b) = cursor_ok(&a) { return Err(format!("seed {seed} step {i}: {b} after {}", tail())); }
        if i % 8 == 0 {
            match Song::from_text(&a.song.to_text()) { None => return Err(format!("seed {seed} step {i}: own text refused after {}", tail())),
                Some(b) => if b != a.song { return Err(format!("seed {seed} step {i}: text differs {} after {}", diff(&a.song, &b), tail())); } }
        }
        if i % 40 == 39 {
            // killed and started again: the same place, the same history
            let t = a.session_text();
            let mut b = App::new(Song::drum_demo());
            b.set_library(scratch::scratch("hunt13_edit")); b.shell.sound_on = true;
            let steps = |id: u64| a.history_text(id);
            if !b.restore_session(&t, now, &steps) { return Err(format!("seed {seed} step {i}: session refused")); }
            let t2 = b.session_text();
            if t != t2 { let d: Vec<_> = t.lines().zip(t2.lines()).filter(|(x, y)| x != y && !x.starts_with("dirty")).take(3).collect(); if !d.is_empty() { return Err(format!("seed {seed} step {i}: session {d:?} after {}", tail())); } }
        }
    }
    if dropped { return Ok(()); }
    let last = plain(&a.song);
    let mut songs = vec![];
    while a.can_undo() {
        songs.push(plain(&a.song));
        a.undo();
        if let Some(b) = broken(&a.song).or(cursor_ok(&a)) { return Err(format!("seed {seed} undo {}: {b}", songs.len())); }
    }
    if plain(&a.song) != first { return Err(format!("seed {seed}: undone, not the first song {}", diff(&first, &a.song))); }
    while a.can_redo() {
        a.redo();
        let Some(want) = songs.pop() else { return Ok(()) };
        if plain(&a.song) != want { return Err(format!("seed {seed}: redo {} {}", songs.len(), diff(&want, &a.song))); }
        if let Some(b) = cursor_ok(&a) { return Err(format!("seed {seed} redo: {b}")); }
    }
    if plain(&a.song) != last { return Err(format!("seed {seed}: redone, not the last song")); }
    Ok(())
}

#[test]
fn random_edits_keep_the_song_whole() {
    let one = std::env::var("SEED").ok().and_then(|s| s.parse::<u64>().ok());
    let all: Vec<u64> = one.map_or_else(|| (0..seeds(40)).collect(), |s| vec![s]);
    let mut fails = vec![];
    for s in all {
        let e = std::panic::catch_unwind(|| run(s, len(250))).unwrap_or_else(|p| Err(format!("seed {s}: PANIC {:?}", p.downcast_ref::<String>())));
        if let Err(e) = e { println!("{e}"); fails.push(e); }
    }
    assert!(fails.is_empty(), "{} runs broke", fails.len());
}

fn tap(a: &mut App, k: Key) { a.key_down(k, Mods::default(), false, 2.0); a.key_up(k); a.update(2.0); }
fn hold(a: &mut App, h: Key, k: Key) { a.key_down(h, Mods::default(), false, 2.0); tap(a, k); a.key_up(h); }
fn two_views() -> Song {
    let mut t = String::from("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0 1\n");
    for c in 0..10 { t += &format!("track 0 0 {c}\n"); }
    for _ in 0..2 { t += "pattern\n"; for _ in 0..10 { t += "voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\nnote 0 60 80 25 0\nnote 4 62 80 25 0\n"; } }
    Song::from_text(&t).unwrap()
}

/// Play mode: A on column 1, the next view (O), Y: back where A played, but the screen still shows the other view.
#[test]
fn play_modes_back_shows_the_view_its_column_is_in() {
    let mut a = App::new(two_views());
    tap(&mut a, Key::H);
    assert!(a.perform);
    tap(&mut a, Key::D);
    tap(&mut a, Key::O);
    assert!(!a.view_cols().contains(&0), "on the second view now: {:?}", a.view_cols());
    tap(&mut a, Key::F);
    assert_eq!(a.cur_v, 0, "back where A played");
    assert!(a.view_cols().contains(&a.cur_v), "the cursor's column {} is not among those on screen {:?}", a.cur_v, a.view_cols());
}

/// Two chord spans with a gap, re-ticked so they touch: L on all of them must unchain (it chains again first).
#[test]
fn chains_that_touch_after_new_ticks_are_one_chain() {
    let rows = "0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15";
    let mut s = Song::from_text(&format!("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows {rows}\nvoice\nrows {rows}\nlink 0 7\nlink 8 16\n")).unwrap();
    s.set_ticks(1, false);
    println!("{:?}", s.patterns[0][1].links);
    let mut a = App::new(s);
    a.cur_v = 1; a.set_row(0);
    a.key_down(Key::S, Mods::default(), false, 1.0);
    for _ in 0..3 { tap(&mut a, Key::K); }
    a.key_up(Key::S);
    assert!((0..4).all(|r| a.song.patterns[0][1].linked_at(r * 4 * TK)), "every row is chained");
    tap(&mut a, Key::A);
    assert!(a.song.patterns[0][1].links.is_empty(), "A on what is all chained unchains it: {:?}", a.song.patterns[0][1].links);
}

/// A bar with a lock deleted while playing by the locks, then undo: the locks come back, "from locks" doesn't.
#[test]
fn undo_gives_back_playing_from_the_locks() {
    let mut a = App::new(two_views());
    a.go_to(Area::Pattern);
    hold(&mut a, Key::F, Key::I);
    let mode = a.play_mode;
    assert_eq!(format!("{mode:?}"), "Locks");
    a.go_to(Area::Sequence); a.seq_field = None;
    tap(&mut a, Key::Backspace);
    assert!(a.song.seq.len() == 1 && a.player.lock_start.is_none());
    let m = Mods { cmd: true, ..Mods::default() };
    a.key_down(Key::Z, m, false, 3.0); a.key_up(Key::Z);
    assert!(a.song.seq.len() == 2 && a.player.lock_start.is_some(), "the slot and its lock are back");
    assert_eq!(a.play_mode, mode, "and playing from it");
}

fn lib(name: &str) -> (App, std::path::PathBuf) {
    let root = scratch::scratch(name);
    let mut a = App::new(Song::demo());
    a.set_library(root.clone());
    (a, root)
}
fn on(a: &mut App, name: &str) { a.go_to(Area::Files); let i = a.files.entries.iter().position(|e| e.name == name).unwrap(); a.files.cur = 4 + i; }

/// A song with a long name (a file system allows 255 bytes) loads, but SAVE fails: its temporary file's name is longer.
#[test]
fn a_song_with_a_long_name_saves() {
    let (mut a, root) = lib("hunt13_long");
    let name = "x".repeat(249);
    std::fs::write(root.join(format!("{name}.song")), Song::two_five_one().to_text()).unwrap();
    on(&mut a, &name); tap(&mut a, Key::D);
    assert_eq!(a.files.name(), name);
    a.song.transpose = 3;
    a.file_save(false);
    assert!(a.files.msg.starts_with("saved"), "{}", a.files.msg);
}
/// The copy of what a load replaces, when the name is long: none is made, and nothing says so.
#[test]
fn what_a_load_replaces_is_kept_when_the_name_is_long() {
    let (mut a, root) = lib("hunt13_long2");
    let name = "x".repeat(230);
    std::fs::write(root.join(format!("{name}.song")), Song::two_five_one().to_text()).unwrap();
    std::fs::write(root.join("b.song"), Song::metal_demo().to_text()).unwrap();
    on(&mut a, &name); tap(&mut a, Key::D);
    a.song.transpose = 3;
    on(&mut a, "b"); tap(&mut a, Key::D); tap(&mut a, Key::D);
    assert_eq!(a.files.name(), "b");
    let n = std::fs::read_dir(root.join("autosaves")).map(|d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "song")).count()).unwrap_or(0);
    assert_eq!(n, 1, "the unsaved changes replaced are in autosaves; message: {}", a.files.msg);
}
/// "again to load A", A trashed, the next song under the cursor: D loads it over the unsaved changes unasked.
#[test]
fn a_confirmed_load_is_for_that_song_only() {
    let (mut a, root) = lib("hunt13_confirm");
    for n in ["a", "b"] { std::fs::write(root.join(format!("{n}.song")), Song::metal_demo().to_text()).unwrap(); }
    a.files.sort = noteline_core::library::Sort::Name;
    a.song.transpose = 3; 
    on(&mut a, "a"); tap(&mut a, Key::D);
    assert!(a.files.msg.contains("unsaved"), "{}", a.files.msg);
    a.key_down(Key::X, Mods::default(), false, 2.0); tap(&mut a, Key::D); a.key_up(Key::X);
    println!("{} / {:?}", a.files.msg, a.files.entry().map(|e| e.name.clone()));
    tap(&mut a, Key::D);
    assert_ne!(a.files.name(), "b", "b loaded over the unsaved changes without asking");
}
/// The same, having left the page and changed more since.
#[test]
fn a_confirm_does_not_outlive_the_page() {
    let (mut a, root) = lib("hunt13_confirm2");
    std::fs::write(root.join("a.song"), Song::metal_demo().to_text()).unwrap();
    a.song.transpose = 3;
    on(&mut a, "a"); tap(&mut a, Key::D);
    a.go_to(Area::Pattern); tap(&mut a, Key::Digit(5));
    a.go_to(Area::Files); tap(&mut a, Key::D);
    assert_ne!(a.files.name(), "a", "loaded over the unsaved changes, one press, long after it was asked");
}

/// A session left and entered again gives the song, the cursor, the locks and every setting back.
#[test]
fn sessions_give_everything_back() {
    let mut fails = vec![];
    for seed in 0..seeds(40) {
        let root = scratch::scratch("hunt13_sess");
        let _ = std::fs::remove_dir_all(&root); std::fs::create_dir_all(&root).unwrap();
        let mut r = R(seed * 7919 + 3);
        noteline_core::library::save(&root.join("one.song"), &start(seed)).unwrap();
        noteline_core::library::save(&root.join("two.song"), &start(seed + 1)).unwrap();
        let mut a = App::new(Song::drum_demo());
        a.set_library(root.clone()); a.shell.sound_on = true;
        for (i, n) in ["one", "two"].iter().enumerate() {
            on(&mut a, n); tap(&mut a, Key::D);
            a.toggle_sessions(2.0); a.sess.slot = i; a.sess.col = SessCol::Slots; tap(&mut a, Key::D);
            assert!(a.sess_here().is_some_and(|h| h.0 == i), "{}", a.sess.msg);
            a.toggle_sessions(2.0);
        }
        let mut kept: [Option<String>; 2] = [None, None];
        for round in 0..6 {
            let Some((me, _)) = a.sess_here() else { break };
            let loads = a.shell.loads;
            for _ in 0..30 { if a.sess.open { a.toggle_sessions(3.0); } if !matches!(a.focus, Focus::Pattern | Focus::Sequence | Focus::Tracks) { a.go_to(Area::Pattern); } let w = act(&mut a, &mut r, 3.0); a.update(3.0); if loads != a.shell.loads { let _ = w; break; } }
            if loads != a.shell.loads { break; }
            a.paper = false; a.files.sort = noteline_core::library::Sort::Recent; a.signs = r.n(2) == 0; a.names = r.n(2) == 0; a.ring = r.n(4) as usize; a.score = r.n(2) == 0;
            a.go_to([Area::Pattern, Area::Sequence, Area::Tracks][r.n(3) as usize]);
            a.release_keys(&[Key::D]);
            let what = |a: &App| a.session_text().lines().filter(|l| !["undo", "redo", "next", "dir", "rhy"].iter().any(|k| l.starts_with(k))).collect::<Vec<_>>().join("\n");
            if a.sess.open { a.toggle_sessions(3.9); }
            a.toggle_sessions(4.0);
            if a.sess.book.slots[..2].iter().any(|s| s.songs.len() != 1) || a.sess.book.slots[me].songs[0].name() != a.files.name() { break; }   // (the random keys moved a song)
            kept[me] = Some(what(&a));
            a.sess.slot = 1 - me; a.sess.col = SessCol::Slots; tap(&mut a, Key::D);
            if a.sess.open { fails.push(format!("seed {seed}: {}", a.sess.msg)); break; }
            if let Some(k) = &kept[1 - me] {
                let now = what(&a);
                if *k != now { fails.push(format!("seed {seed} round {round}: {:?}", k.lines().zip(now.lines()).filter(|(x, y)| x != y).take(3).collect::<Vec<_>>())); break; }
            }
        }
    }
    for f in &fails { println!("{f}"); }
    assert!(fails.is_empty());
}

/// Damaged text: refused, or a song that is whole.
#[test]
fn damaged_text_is_refused_or_whole() {
    let mut fails = vec![];
    for seed in 0..seeds(4000) {
        let mut r = R(seed * 31 + 5);
        let mut s = start(seed); s.patterns.truncate(3); s.seq = vec![0]; s.set_meter(3 + r.n(3) as u32); s.set_ticks(3, true);
        let t = s.to_text();
        let mut l: Vec<String> = t.lines().map(String::from).collect();
        for _ in 0..r.n(3) + 1 {
            let i = r.n(l.len() as u64) as usize;
            match r.n(4) { 0 => { l.remove(i); } 1 => { let x = l[i].clone(); l.insert(i, x); }
                _ => { let mut w: Vec<String> = l[i].split(' ').map(String::from).collect(); let j = r.n(w.len() as u64) as usize; w[j] = ["-1", "0", "7", "15.5", "99999", "1e300", "nan", "x"][r.n(8) as usize].into(); l[i] = w.join(" "); } }
        }
        match std::panic::catch_unwind(|| { let s = Song::from_text(&l.join("\n")); s.map(|s| (broken(&s), Song::from_text(&s.to_text()).is_some_and(|b| b == s))) }) {
            Err(_) => fails.push(format!("seed {seed}: panic")),
            Ok(Some((Some(b), _))) => fails.push(format!("seed {seed}: loaded broken: {b}")),
            Ok(Some((_, false))) => fails.push(format!("seed {seed}: not the same read again")),
            _ => {}
        }
    }
    for f in fails.iter().take(25) { println!("{f}"); }
    assert!(fails.is_empty(), "{}", fails.len());
}

/// A session left on a CC column (all tracks), entered from one that is in HARM: the cursor is on another column. The cursor is
/// put back while the layout is still the other session's.
#[test]
fn a_session_left_on_a_cc_column_comes_back_there() {
    let mut s = two_views();
    s.tracks[3].kind = TrackKind::Cc(74);
    let mut a = App::new(s);
    a.cur_v = 3; a.set_row(2);
    let t = a.session_text();
    let mut b = App::new(two_views());
    b.layout = Layout::Overview;
    assert!(b.restore_session(&t, 1.0, &|_| None));
    assert_eq!(b.layout, Layout::Columns);
    assert_eq!(b.cur_v, 3, "the cursor's column");
}
/// The view it was left in, for a column that is in two views.
#[test]
fn sessions_of_before_with_fewer_view_fields_load() {
    let mut a = App::new(two_views());
    a.signs = true; a.minimal = true; a.ring = 3; a.player.hold = true; a.score = true;
    let t = a.session_text();
    let line = t.lines().find(|l| l.starts_with("view ") && l.split(' ').count() > 12).unwrap().to_string();
    let w: Vec<&str> = line.split(' ').collect();
    assert_eq!(w.len(), 22);
    for n in 1..=22 {
        let mut b = App::new(Song::demo());
        assert!(b.restore_session(&t.replacen(&line, &w[..n].join(" "), 1), 1.0, &|_| None));
        if n >= 6 { assert_eq!((b.score, b.player.hold, b.ring, b.signs, b.minimal), (n > 15, n > 17, if n > 19 { 3 } else { 0 }, n > 20, n > 21), "{n}"); }
    }
}
/// A song whose file went away behind the app: its session still has it, unsaved changes too.
#[test]
fn trashed_and_missing_files_lose_nothing() {
    let (mut a, root) = lib("hunt13_trash");
    std::fs::write(root.join("a.song"), Song::metal_demo().to_text()).unwrap();
    on(&mut a, "a"); tap(&mut a, Key::D);
    a.toggle_sessions(2.0); a.sess.slot = 0; a.sess.col = SessCol::Slots; tap(&mut a, Key::D); a.toggle_sessions(2.0);
    a.go_to(Area::Pattern); a.cur_v = 0; hold(&mut a, Key::S, Key::K); tap(&mut a, Key::Backspace);
    a.song.transpose = 5; 
    tap(&mut a, Key::J);
    assert!(a.files.dirty);
    std::fs::remove_file(root.join("a.song")).unwrap();      // gone behind its back
    assert!(a.sessions_keep());
    let mut b = App::new(Song::demo()); b.set_library(root.clone());
    b.toggle_sessions(3.0); b.sess.slot = 0; b.sess.col = SessCol::Slots; tap(&mut b, Key::D);
    assert_eq!((b.files.name().as_str(), b.song.transpose), ("a", 5), "{}", b.sess.msg);
}
/// A note line whose row is missing (damaged text): it is on no row, so it can't be seen, but it plays.
#[test]
fn no_note_plays_that_cannot_be_seen() {
    let s = Song::from_text("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows 0 4 8 12\nnote 0 60 80 25 0\nnote 6 72 80 25 0\n");
    let Some(s) = s else { return };                         // refused: fine too
    let midi = noteline_core::library::export_midi(&s);
    let plays = midi.windows(2).any(|w| w == [0x90, 72]);
    assert!(!plays || s.patterns[0][0].rows.contains(&key(6.0)), "note 72 plays from no row {:?}", s.patterns[0][0].rows);
}
