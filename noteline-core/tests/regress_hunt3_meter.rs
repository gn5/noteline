//! Bug hunt 3 (2026-11-21): the meter (1–7 beats) and ticks (1–9 a beat).
mod scratch;
use noteline_core::model::*;

fn rows16() -> String { (0..16).map(|i| i.to_string()).collect::<Vec<_>>().join(" ") }
fn song(notes: &str) -> Song {
    Song::from_text(&format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows {}\n{notes}\n", rows16())).unwrap()
}
/// (column, heard time) of every note in pattern 0, sorted.
fn heard(s: &Song) -> Vec<(usize, i64)> {
    let mut v: Vec<(usize, i64)> = s.patterns[0].iter().enumerate()
        .flat_map(|(vi, v)| v.notes.iter().map(move |(k, n)| (vi, *k + n.off))).collect();
    v.sort();
    v
}
/// Every note and point sits on a row; rows sorted, inside the bar.
fn check_voice(v: &Voice, what: &str) {
    assert!(!v.rows.is_empty(), "{what}: no rows");
    assert!(v.rows.windows(2).all(|w| w[1] > w[0]), "{what}: rows not increasing {:?}", v.rows);
    assert!(v.rows.iter().all(|r| *r >= 0 && *r < v.end), "{what}: row outside the bar {:?}", v.rows);
    for k in v.notes.keys() { assert!(v.rows.iter().any(|r| key(*r) == *k), "{what}: note at {} on no row {:?}", time_of(*k), v.rows); }
    for k in v.points.keys() { assert!(v.rows.iter().any(|r| key(*r) == *k), "{what}: point at {} on no row {:?}", time_of(*k), v.rows); }
}

// ----- exact ticks -----

#[test]
fn exact_ticks_never_lose_a_note() {
    // ticks 4 → 1, exact: 0 stays, 3 takes tick 4, 4 finds 4 and 0 taken and wants a row of its own at 4: taken too
    let mut s = song("note 0 59 80 6.25 0\nnote 3 60 80 6.25 0\nnote 4 62 80 6.25 0");
    let before = heard(&s);
    s.set_ticks(1, true);
    assert_eq!(s.patterns[0][0].notes.len(), 3, "a note went missing: {:?}", s.patterns[0][0].notes);
    assert_eq!(heard(&s), before, "exact keeps every note where it is heard");
}

#[test]
fn exact_ticks_keep_the_heard_time_of_a_late_note() {
    // 12 takes tick 12; 15 nudged +0.5 (heard 15.5) finds 12 taken and goes to 8, 7.5 away: its nudge is cut to 6
    let mut s = song("note 12 60 80 6.25 0\nnote 15 62 80 6.25 0.5");
    let before = heard(&s);
    s.set_ticks(1, true);
    assert_eq!(heard(&s), before, "{:?}", s.patterns[0][0].notes);
}

// ----- meter -----

#[test]
fn a_tuplet_across_a_beat_comes_back_whole() {
    // a triplet over 10..14 crosses the line of beat 4: 3 beats cut it, 4 again should give it back as it was
    let mut v = Voice::empty();
    v.divide(key(10.0), key(14.0), 3);
    v.notes.insert(key(10.0 + 8.0 / 3.0), Note::new(0, 5, 1.0, 100));
    let before = v.clone();
    v.set_end(key(12.0));
    v.set_end(key(16.0));
    assert_eq!(v.rows, before.rows);
    assert_eq!(v.splits, before.splits, "the triplet's bracket");
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); self.0 >> 33 }
    fn below(&mut self, n: u64) -> u64 { self.next() % n }
}
fn check_song(s: &Song, what: &str) {
    for (p, pat) in s.patterns.iter().enumerate() {
        for (vi, v) in pat.iter().enumerate() {
            let w = format!("{what} p{p} c{vi}");
            assert_eq!(v.end, s.bar_end(), "{w}: end");
            check_voice(v, &w);
        }
    }
    let back = Song::from_text(&s.to_text()).unwrap_or_else(|| panic!("{what}: text does not load"));
    for (p, (a, b)) in back.patterns.iter().zip(&s.patterns).enumerate() {
        for (vi, (x, y)) in a.iter().zip(b).enumerate() { assert_eq!(x, y, "{what} p{p} c{vi}: text round trip"); }
    }
    assert_eq!(back, *s, "{what}: text round trip");
}

#[test]
fn fuzz_meter_ticks_edits_keep_the_song_sound() {
    let n: u64 = std::env::var("FUZZ_N").ok().and_then(|x| x.parse().ok()).unwrap_or(300);
    for seed in 0..n {
        let mut r = Rng(seed + 1);
        let mut s = if seed % 2 == 0 { Song::showcase() } else { Song::demo() };
        let mut log = vec![];
        for _ in 0..12 {
            match r.below(4) {
                0 => { let b = 1 + r.below(7) as u32; log.push(format!("meter {b}")); s.set_meter(b); }
                1 => { let t = 1 + r.below(9) as u32; let e = r.below(2) == 0; log.push(format!("ticks {t} {e}")); s.set_ticks(t, e); }
                2 => {
                    let p = r.below(s.patterns.len() as u64) as usize;
                    let vi = r.below(s.patterns[p].len() as u64) as usize;
                    let v = &mut s.patterns[p][vi];
                    let a = r.below(v.rows.len() as u64) as usize;
                    let b = (a + r.below(4) as usize).min(v.rows.len() - 1);
                    let k = r.below(8) as u32;
                    log.push(format!("resplit p{p} c{vi} {a} {b} {k}"));
                    v.resplit(a, b, k);
                }
                _ => {
                    let p = r.below(s.patterns.len() as u64) as usize;
                    let vi = r.below(s.patterns[p].len() as u64) as usize;
                    let v = &mut s.patterns[p][vi];
                    let a = r.below(v.rows.len() as u64) as usize;
                    let t = v.rows[a];
                    log.push(format!("note p{p} c{vi} at {t}"));
                    v.notes.entry(key(t)).or_insert(Note::new(0, 5, 1.0, 100));
                }
            }
            if std::env::var("SKIP_LINKS").is_ok() { for p in &mut s.patterns { for v in p.iter_mut() { if v.hidden.as_ref().is_some_and(|h| h.rows.is_empty()) { v.hidden = None; } } } }
            s.settle_rows();                                   // the edits went past the app: the song's chord-group rule, as the app keeps it
            check_song(&s, &format!("seed {seed} {log:?}"));
        }
    }
}

#[test]
fn fuzz_meter_alone_comes_back_as_it_was() {
    // only beats changes (no other edit): back at 4 beats every pattern is as it was
    for seed in 0..200u64 {
        let mut r = Rng(seed + 7);
        let mut s = if seed % 2 == 0 { Song::showcase() } else { Song::demo() };
        if seed % 3 == 0 { s.set_ticks(1 + r.below(9) as u32, r.below(2) == 0); }
        let before = s.clone();
        let mut log = vec![];
        for _ in 0..6 { let b = 1 + r.below(7) as u32; log.push(b); s.set_meter(b); check_song(&s, &format!("seed {seed} {log:?}")); }
        s.set_meter(4);
        for (p, (a, b)) in s.patterns.iter().zip(&before.patterns).enumerate() {
            for (vi, (x, y)) in a.iter().zip(b).enumerate() { let (x, y) = (norm(x), norm(y)); assert!(x == y, "seed {seed} {log:?} p{p} c{vi}: {}", diff(&x, &y)); }
        }
    }
}

fn diff(a: &Voice, b: &Voice) -> String {
    let mut out = String::new();
    if a.rows != b.rows { out += &format!("rows {:?} vs {:?}\n", a.rows, b.rows); }
    if a.splits != b.splits { out += &format!("splits {:?} vs {:?}\n", a.splits, b.splits); }
    if a.links != b.links { out += &format!("links {:?} vs {:?}\n", a.links, b.links); }
    if a.notes != b.notes { out += &format!("notes {:?}\n vs {:?}\n", a.notes, b.notes); }
    if a.points != b.points { out += &format!("points {:?} vs {:?}\n", a.points, b.points); }
    if a.hidden != b.hidden { out += &format!("hidden {:?}\n vs {:?}\n", a.hidden, b.hidden); }
    out
}

/// Hidden that holds only plain ticks counts as nothing.
fn norm(v: &Voice) -> Voice {
    let mut v = v.clone();
    if v.hidden.as_ref().is_some_and(|h| h.notes.is_empty() && h.points.is_empty() && h.splits.is_empty() && h.links.is_empty()) { v.hidden = None; }
    v
}

#[test]
fn five_beats_two_then_four_leaves_nothing_hidden() {
    // 4 → 5 → 2 → 4: the bar is as it was, but plain ticks 16..20 stay "hidden" (saved in the text, the song differs)
    let mut s = song("note 10 60 80 6.25 0");
    let before = s.clone();
    for b in [5, 2, 4] { s.set_meter(b); }
    assert!(s.patterns[0][0] == before.patterns[0][0], "{}", diff(&s.patterns[0][0], &before.patterns[0][0]));
    assert_eq!(s.to_text(), before.to_text());
}

// ----- playing -----

fn play_all(s: &Song, bars: usize) -> Vec<noteline_core::MidiEvent> {
    let mut p = noteline_core::player::Player::default();
    let end = 1.0 + bars as f64 * s.bar_dur();
    p.until = Some(end);
    p.start_at(s, 0, 0.0, 1.0);
    let mut ev = vec![];
    let mut t = 1.0;
    while t < end + 1.0 { t += 0.01; p.schedule(s, t); ev.extend(p.drain(t + 0.012)); }
    ev
}

#[test]
fn seven_beats_nine_ticks_play_every_tick_on_time() {
    for (beats, ticks) in [(7, 9), (5, 7), (1, 1), (3, 5), (7, 1), (1, 9)] {
        let mut s = song("");
        s.set_meter(beats);
        s.set_ticks(ticks, false);
        let v = &mut s.patterns[0][0];
        let rows = v.rows.clone();
        assert_eq!(rows.len() as u32, beats * ticks, "{beats}/{ticks}: a row a tick");
        for (i, r) in rows.iter().enumerate() { v.notes.insert(key(*r), Note { midi: 40 + i as i32, vel: 80, len: len_of_pct(0.5), off: key(0.0), fx: vec![] }); }
        s.seq = vec![0, 0];
        let ev = play_all(&s, 2);
        let ons: Vec<f64> = ev.iter().filter(|e| e.is_on()).map(|e| e.t).collect();
        assert_eq!(ons.len(), rows.len() * 2, "{beats}/{ticks}: every tick, both bars");
        let sd = s.step_dur();
        for (i, t) in ons.iter().enumerate() {
            let want = 1.0 + (i / rows.len()) as f64 * s.bar_dur() + time_of(rows[i % rows.len()]) * sd;
            assert!((t - want).abs() < 1e-3, "{beats}/{ticks}: note {i} at {t}, want {want}");
        }
        // MIDI export: two bars, every note
        let mid = noteline_core::library::export_midi(&s);
        assert!(mid.len() > 30);
    }
}

// ----- the editor: undo, redo, session -----

use noteline_core::app::{Area, Field};
use noteline_core::{App, Key, Mods};

struct User { app: App, now: f64 }
impl User {
    fn new(song: Song) -> User { User { app: App::new(song), now: 1.0 } }
    fn key(&mut self, holds: &[Key], taps: &[Key]) {
        for h in holds { self.app.key_down(*h, Mods::default(), false, self.now); }
        for t in taps { self.app.key_down(*t, Mods::default(), false, self.now); self.app.key_up(*t); }
        for h in holds.iter().rev() { self.app.key_up(*h); }
        self.now += 0.5;
    }
    fn field(&mut self, f: Field) {
        self.app.go_to(Area::Play);
        for _ in 0..20 { if self.app.seq_field == Some(f) { return; } self.key(&[], &[Key::Semicolon]); }
        panic!("no field {f:?}");
    }
}

#[test]
fn meter_and_ticks_undo_redo_and_the_session_keep_everything() {
    let mut u = User::new(Song::showcase());
    let s0 = u.app.song.clone();
    u.field(Field::Meter);
    u.key(&[Key::D], &[Key::J, Key::J]);                 // 4 → 2 beats
    let s1 = u.app.song.clone();
    assert_eq!(s1.beats_per_bar, 2);
    u.field(Field::Ticks);
    u.key(&[Key::D], &[Key::Semicolon]);                 // 4 → 5 ticks
    let s2 = u.app.song.clone();
    assert_eq!(s2.ticks, 5);
    u.field(Field::Meter);
    u.key(&[Key::D], &[Key::Semicolon; 3]);              // 2 → 5 beats
    let s3 = u.app.song.clone();
    assert_eq!(s3.beats_per_bar, 5);
    for s in [&s1, &s2, &s3] { check_song(s, "steps"); }
    // the session (and its undo steps) as the autosave writes them
    let text = u.app.session_text();
    let steps: std::collections::HashMap<u64, String> = { let (a, b) = u.app.history_ids(); a.iter().chain(&b).map(|i| (*i, u.app.history_text(*i).unwrap())).collect() };
    let mut w = App::new(Song::metal_demo());
    assert!(w.restore_session(&text, 1.0, &|i| steps.get(&i).cloned()));
    assert_eq!(w.song, s3, "session: the song");
    assert_eq!(w.undo_len(), u.app.undo_len(), "session: every undo step");
    for (app, what) in [(&mut u.app, "live"), (&mut w, "restored")] {
        app.undo(); assert_eq!(app.song, s2, "{what}: undo 1");
        app.undo(); assert_eq!(app.song, s1, "{what}: undo 2");
        app.undo(); assert_eq!(app.song, s0, "{what}: undo 3");
        app.redo(); app.redo(); app.redo();
        assert_eq!(app.song, s3, "{what}: redo");
    }
}

#[test]
fn back_to_the_ticks_after_a_split_on_odd_grids() {
    for ticks in 1..=9u32 {
        for beats in [1u32, 3, 4, 7] {
            let mut s = song("");
            s.set_meter(beats);
            s.set_ticks(ticks, false);
            let v = &mut s.patterns[0][0];
            let orig = v.rows.clone();
            let last = v.rows.len() - 1;
            for (a, b, n) in [(0, 0, 3), (0, last, 5), (last, last, 2)] {
                let mut w = v.clone();
                w.resplit(a, b, n);
                let (a2, b2) = (w.rows.iter().position(|r| near(*r, orig[a])).unwrap(), w.rows.len() - 1 - (last - b));
                w.resplit(a2, b2, 0);
                assert_eq!(w.rows.len(), orig.len(), "{beats}/{ticks} split {a}..{b} into {n}, then back: {:?}", w.rows);
                for (x, y) in w.rows.iter().zip(&orig) { assert!(near(*x, *y), "{beats}/{ticks}: {:?} vs {:?}", w.rows, orig); }
                assert!(w.splits.is_empty());
            }
        }
    }
}

const KEYS: &[Key] = &[Key::Up, Key::Down, Key::Left, Key::Right, Key::Up, Key::Down, Key::Left, Key::Right,
    Key::J, Key::K, Key::L, Key::Semicolon, Key::J, Key::K, Key::L, Key::Semicolon,
    Key::D, Key::X, Key::C, Key::B, Key::A, Key::Z, Key::S, Key::U, Key::P, Key::Backspace, Key::Enter, Key::Escape,
    Key::Digit(0), Key::Digit(1), Key::Digit(2), Key::Digit(3), Key::Digit(4), Key::Digit(5), Key::Digit(7), Key::Digit(9),
    Key::Q, Key::W, Key::E, Key::Minus, Key::Plus];
const HOLD: &[Key] = &[Key::D, Key::X, Key::Z, Key::C, Key::S, Key::B, Key::A];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ev { Down(Key), Up(Key), Tap(Key), Meter(u32), Ticks(u32) }

fn gen(seed: u64, len: usize) -> Vec<Ev> {
    let mut r = Rng(seed * 31 + 5);
    let mut out = vec![Ev::Meter(1 + r.below(7) as u32), Ev::Ticks(1 + r.below(9) as u32)];
    let mut held: Vec<Key> = vec![];
    for _ in 0..len {
        let c = r.below(100);
        if c < 12 { let h = HOLD[r.below(HOLD.len() as u64) as usize]; if !held.contains(&h) { held.push(h); out.push(Ev::Down(h)); } }
        else if c < 22 && !held.is_empty() { let h = held.remove(r.below(held.len() as u64) as usize); out.push(Ev::Up(h)); }
        else if c < 25 && held.is_empty() { out.push(if r.below(2) == 0 { Ev::Meter(1 + r.below(7) as u32) } else { Ev::Ticks(1 + r.below(9) as u32) }); }
        else { let k = KEYS[r.below(KEYS.len() as u64) as usize]; if !held.contains(&k) { out.push(Ev::Tap(k)); } }
    }
    for h in held { out.push(Ev::Up(h)); }
    out
}

/// Plays the events; Err(what went wrong) at the first broken check.
fn run(song: &Song, exact: bool, evs: &[Ev]) -> Result<(), String> {
    let lib = scratch::scratch("hunt3_meter_lib");
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut app = App::new(song.clone());
        app.set_library(lib.clone());
        app.tick_exact = exact;
        app.go_to(Area::Pattern);
        let mut now = 1.0;
        let mut start = app.song.clone();
        let mut held = 0;
        for e in evs {
            match *e {
                Ev::Down(k) => { held += 1; app.key_down(k, Mods::default(), false, now) }
                Ev::Up(k) => { held -= 1; app.key_up(k) }
                Ev::Tap(k) => { app.key_down(k, Mods::default(), false, now); app.key_up(k); }
                Ev::Meter(b) => app.set_meter(b),
                Ev::Ticks(t) => app.set_ticks(t),
            }
            if matches!(e, Ev::Meter(_) | Ev::Ticks(_)) && app.undo_len() == 0 { start = app.song.clone(); }
            now += 0.05; app.update(now);
            if app.focus != noteline_core::app::Focus::Pattern && held == 0 { app.go_to(Area::Pattern); }
            assert!(app.cur_s() < app.voice(app.cur_v).rows.len(), "cursor off the rows");
            check_song(&app.song, "");
        }
        let end = app.song.clone();
        let n = app.undo_len();
        for _ in 0..n { app.undo(); }
        if n < 200 { assert!(app.song == start, "undo all"); }
        for _ in 0..n { app.redo(); }
        assert!(app.song == end, "undo all, redo all");
    }));
    r.map_err(|e| e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())
}
fn kind(m: &str) -> String { m.split(':').next().unwrap_or("").chars().filter(|c| !c.is_ascii_digit()).take(40).collect() }
fn minimise(song: &Song, exact: bool, mut evs: Vec<Ev>) -> Vec<Ev> {
    let want = kind(&run(song, exact, &evs).unwrap_err());
    let mut chunk = evs.len() / 2;
    while chunk >= 1 {
        let mut i = 0;
        while i < evs.len() {
            let mut t = evs.clone(); let e = (i + chunk).min(t.len()); t.drain(i..e);
            if run(song, exact, &t).err().is_some_and(|m| kind(&m) == want) { evs = t; } else { i += chunk; }
        }
        chunk /= 2;
    }
    evs
}

#[test]
fn fuzz_editing_on_odd_meters_keeps_the_song_sound_and_undo_whole() {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    let len: usize = std::env::var("LEN").ok().and_then(|s| s.parse().ok()).unwrap_or(150);
    std::panic::set_hook(Box::new(|_| {}));
    let mut fails = vec![];
    for seed in 0..seeds {
        let song = if seed % 2 == 0 { Song::showcase() } else { Song::demo() };
        let exact = seed % 3 == 0;
        let evs = gen(seed, len);
        if run(&song, exact, &evs).is_err() {
            let small = minimise(&song, exact, evs);
            let m2 = run(&song, exact, &small).unwrap_err();
            fails.push(format!("seed {seed} (exact {exact}): {}\n  {small:?}", m2.chars().take(700).collect::<String>()));
            if fails.len() >= 4 { break; }
        }
    }
    let _ = std::panic::take_hook();
    assert!(fails.is_empty(), "{}", fails.join("\n"));
}

#[test]
fn a_division_that_starts_before_a_chord_group_leaves_no_note_off_its_rows() {
    // column 2 is chained to 1 over 5..6 only; dividing 4..8 of column 1 into one row (D+1, from 4, before the group
    // starts) leaves column 2 out, then the chord sync puts column 2's trigger at 5 back into column 1, where it has no row
    let r = rows16();
    let text = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows {r}\nnote 4 60 80 6.25 0\nnote 5 62 80 6.25 0\nvoice\nrows {r}\nlink 5 6\nnote 5 65 80 6.25 0\n");
    let mut app = App::new(Song::from_text(&text).unwrap());
    app.go_to(Area::Pattern);
    app.cur_v = 0; app.set_row(7);
    app.pat_anchor = Some((0, key(4.0)));                     // rows 4..7 of column 1 selected
    app.key_down(Key::Z, Mods::default(), false, 1.0);  // divide
    app.key_down(Key::Digit(1), Mods::default(), false, 1.0); app.key_up(Key::Digit(1));
    app.key_up(Key::Z);
    assert_eq!(app.song.patterns[0][0].rows.len(), 13, "4..8 is one row now");
    check_song(&app.song, "after D+1");
}

#[test]
fn a_chord_group_hidden_by_fewer_beats_survives_the_text() {
    // a row from 10 runs to the bar end; 3 beats hide the group's last beat (16 → 12) with no row starting there: the
    // hidden part is only a link, and the text writes a hidden part only when it has rows
    let mut s = Song::from_text("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows 0 2 4 6 8 10\nvoice\nrows 0 2 4 6 8 10\nlink 0 16\n").unwrap();
    s.set_meter(3);
    let back = Song::from_text(&s.to_text()).unwrap();
    assert!(back == s, "{}", diff(&back.patterns[0][1], &s.patterns[0][1]));
    let (mut a, mut b) = (s, back);
    a.set_meter(4); b.set_meter(4);
    assert_eq!(b.patterns[0][1].links, a.patterns[0][1].links, "back in 4/4 after a save: the group over the whole bar");
}

#[test]
fn linking_a_tuplet_row_puts_no_note_off_the_leaders_rows() {
    // column 2 has its first 16th split in two, a note on the second half; linking that row (A tapped) to column 1,
    // which has no row starting in 0.5..1: the chord sync copies the trigger into column 1 at 0.5, where it has no row
    let r = rows16();
    let text = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows {r}\nvoice\nrows 0 0.5 {}\nsplit 0 1 2\nnote 0.5 62 80 3 0\n",
        (1..16).map(|i| i.to_string()).collect::<Vec<_>>().join(" "));
    let mut app = App::new(Song::from_text(&text).unwrap());
    app.go_to(Area::Pattern);
    app.cur_v = 1; app.set_row(1);
    app.key_down(Key::A, Mods::default(), false, 1.0); app.key_up(Key::A);
    assert!(!app.song.patterns[0][1].links.is_empty(), "linked");
    check_song(&app.song, "after the link");
}
