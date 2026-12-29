use noteline_core::model::*;
use noteline_core::player::Player;
use noteline_core::{library, App};

fn grid_song(rows: &str, notes: &str) -> String {
    format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows {rows}\n{notes}\n")
}
fn events(song: &Song) -> Vec<noteline_core::MidiEvent> {
    let mut p = Player::default();
    p.start_at(song, 0, 0.0, 1.0);
    let mut t = 1.0;
    let mut out = vec![];
    while t < 1.0 + song.bar_dur() - 0.01 { t += 0.01; p.schedule(song, t); out.extend(p.drain(t)); }
    out
}

#[test]
fn nan_or_infinite_values_are_rejected() {
    // they used to load, then panic on play / MIDI export (NaN event times)
    for bad in ["note 0 60 80 NaN 0", "note 0 60 80 inf 0", "note 0 60 80 50 NaN", "note NaN 60 80 50 0"] {
        assert!(Song::from_text(&grid_song("0 4 8 12", bad)).is_none(), "{bad}");
    }
    assert!(Song::from_text(&grid_song("0 NaN", "")).is_none() && Song::from_text(&grid_song("0 1e300", "")).is_none(), "rows inside the bar");
    let s = Song::from_text(&grid_song("0 4 8 12", "note 0 60 80 50 0")).unwrap();
    let _ = library::export_midi(&s);
    events(&s);
}

/// Legato same-pitch notes in a 6-tuplet: before saving, the first note-off comes before the second
/// note-on; after a save/load round trip (len rounded to 1e-4) it comes after, so the second is cut.
#[test]
fn len_rounding_breaks_legato() {
    let t1 = 16.0 / 6.0;
    let mut v = Voice::empty();
    v.rows = (0..6).map(|i| key(i as f64 * t1)).collect();
    v.splits = vec![Split { t0: key(0.0), t1: key(16.0), n: 6 }];
    // what place_len computes: the row's span on the rounded keys
    let len = key(t1);
    v.notes.insert(key(0.0), Note { midi: 60, vel: 80, len, off: key(0.0), fx: vec![] });
    v.notes.insert(key(t1), Note { midi: 60, vel: 80, len, off: key(0.0), fx: vec![] });
    let song = Song { tracks: vec![Track::notes(0, 0)], patterns: vec![vec![v].into()], seq: vec![0], loop_range: None, bpm: 120.0, beats_per_bar: 4, ticks: 4, plugins: Default::default(), sound_set: Default::default(), sound_locks: Default::default(), multis: Default::default(), views: vec![], sections: vec![FIRST_SECTION], transpose: 0, bars_shown: 1, score_set: Default::default(), marks: vec![] };
    let back = Song::from_text(&song.to_text()).unwrap();
    eprintln!("len before {len:?}, after {:?}", back.patterns[0][0].notes.values().next().unwrap().len);
    let order = |s: &Song| { let e = events(s); e.iter().take(3).map(|e| if e.is_on() { format!("on@{:.9}", e.t) } else { format!("off@{:.9}", e.t) }).collect::<Vec<_>>() };
    eprintln!("before: {:?}\nafter:  {:?}", order(&song), order(&back));
    assert_eq!(back, song, "song changed by a save/load round trip");
}

#[test]
fn negative_nudge_on_first_row_never_plays() {
    let s = Song::from_text(&grid_song("0 4 8 12", "note 0 60 80 10 -0.25\nnote 4 62 80 10 0")).unwrap();
    let e = events(&s);
    let ons: Vec<u8> = e.iter().filter(|e| e.is_on()).map(|e| e.msg[1]).collect();
    let mid = library::export_midi(&s);
    let has60 = mid.windows(2).any(|w| w[0] == 0x90 && w[1] == 60);
    assert!(ons.contains(&60) && has60, "nudged note at row 0 missing: live ons {ons:?}, in export {has60}");
}

#[test]
fn session_hostile_values() {
    let mut a = App::new(Song::demo());
    a.set_library(std::path::PathBuf::from("../target/test-songs/zz"));
    let base = a.session_text();
    let s = base.replace(&base.lines().find(|l| l.starts_with("cursor")).unwrap().to_string(), "cursor 99 999 99 99 99 99")
        .replace("locks - - - -", "locks 1 NaN 3 inf");
    let mut b = App::new(Song::demo());
    b.set_library(std::path::PathBuf::from("../target/test-songs/zz"));
    assert!(b.restore_session(&s, 0.0, &|_| None));
    b.act_down(noteline_core::Key::Space, Default::default(), false, 1.0);
    for i in 0..100 { let t = 1.0 + i as f64 * 0.02; b.update(t); b.player.drain(t); }
    let mut c = noteline_core::Canvas::new(noteline_core::view::W, noteline_core::view::H, 1.0);
    noteline_core::view::draw(&mut c, &b, 3.0);
    eprintln!("playing={} locks={:?} {:?}", b.player.playing, b.player.lock_start, b.player.lock_end);
}

#[test]
fn len_rounding_survey() {
    let mut bad = vec![];
    for (t0, t1) in [(0.0, 4.0), (12.0, 16.0), (0.0, 16.0), (4.0, 8.0), (8.0, 10.0)] {
        for n in 2..=9u32 {
            let rows: Vec<f64> = (0..n).map(|i| t0 + i as f64 * (t1 - t0) / n as f64).collect();
            for r in 0..rows.len() - 1 {
                let (a, b) = (time_of(key(rows[r])), time_of(key(rows[r + 1])));
                let len = (b - a) / STEPS_F * 100.0;
                let saved: f64 = format!("{}", (len * 1e4).round() / 1e4).parse().unwrap();
                let end = a + saved / 100.0 * STEPS_F;
                if end > b + 1e-12 { bad.push(format!("{n}-tuplet {t0}..{t1} row {r}")); }
            }
        }
    }
    eprintln!("{} overlapping after reload: {:?}", bad.len(), &bad[..bad.len().min(12)]);
}

fn parse_smf(b: &[u8]) -> Vec<(u32, [u8; 3])> {
    let mut i = 22; let mut t = 0u32; let mut out = vec![];
    let end = b.len();
    while i < end {
        let mut d = 0u32; loop { let x = b[i]; i += 1; d = (d << 7) | (x & 0x7f) as u32; if x & 0x80 == 0 { break; } }
        t += d;
        if b[i] == 0xFF { let l = b[i + 2] as usize; i += 3 + l; continue; }
        out.push((t, [b[i], b[i + 1], b[i + 2]])); i += 3;
    }
    out
}

#[test]
fn export_long_note_past_end_cut_by_wrapped_bar() {
    let s = Song::from_text(&grid_song("0 4 8 12", "note 0 60 80 25 0\nnote 8 60 80 100 0")).unwrap();
    let ev = parse_smf(&library::export_midi(&s));
    eprintln!("{ev:?}");
    let last_off = ev.iter().filter(|e| e.1[0] & 0xF0 == 0x80).map(|e| e.0).max().unwrap();
    assert_eq!(last_off, 2880, "the note at step 8 lasting a whole bar should end at tick 2880");
}

#[test]
fn rename_case_only() {
    let d = std::path::PathBuf::from("../target/test-songs/zz-rename");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("Groove.song");
    library::save(&f, &Song::demo()).unwrap();
    let r = library::rename(&f, "groove");
    eprintln!("rename Groove -> groove: {r:?}");
    assert!(r.is_ok());
}

#[test]
fn next_name_cases() {
    let d = std::path::PathBuf::from("../target/test-songs/zz-names");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    assert_eq!(library::next_name(&d, "song 9"), "song 10");
    assert_eq!(library::next_name(&d, "song 99999999999"), "song 100000000000");
}

#[test]
fn metal_demo_keeps_its_sounds_through_text() {
    let s = Song::metal_demo();
    let t = s.to_text();
    assert!(t.contains(" sound drums") && t.contains(" sound guitar") && t.contains(" sound bass") && t.contains(" sound lead"));
    assert_eq!(Song::from_text(&t).unwrap(), s);
    // an unknown sound name (a newer build's) loads as MIDI out
    let odd = t.replacen(" sound lead", " sound theremin", 1);
    assert_eq!(Song::from_text(&odd).unwrap().tracks[6].sound, 0);
}

/// The app's start / quit copies: one per change, skipped when the newest is the same song, oldest pruned,
/// and the folder shows on the files page.
#[test]
fn autosaves_on_start_and_quit() {
    let root = std::path::PathBuf::from("target/test-songs/autosaves");
    let _ = std::fs::remove_dir_all(&root);
    let a = Song::demo();
    let p = library::autosave(&root, "2026-11-21 10.00.00 start demo", &a).unwrap().expect("first copy");
    assert_eq!(library::load(&p).unwrap().to_text(), a.to_text());
    assert!(library::autosave(&root, "2026-11-21 10.05.00 quit demo", &a).unwrap().is_none(), "same song: no new copy");
    let mut b = a.clone();
    b.bpm = 97.0;
    assert!(library::autosave(&root, "2026-11-21 10.05.00 quit demo", &b).unwrap().is_some());
    // the same name twice gets a number, not an overwrite
    let c = Song::metal_demo();
    let p2 = library::autosave(&root, "2026-11-21 10.05.00 quit demo", &c).unwrap().unwrap();
    assert!(p2.to_string_lossy().ends_with("quit demo 2.song"), "{}", p2.display());
    let dir = root.join(library::AUTOSAVES);
    let count = || std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "song")).count();
    assert_eq!(count(), 3);
    // past the limit, the oldest go
    for i in 0..library::KEEP_AUTOSAVES {
        let mut s = a.clone();
        s.bpm = 60.0 + i as f64;
        library::autosave(&root, &format!("2026-11-22 {:02}.{:02}.00 quit demo", i / 60, i % 60), &s).unwrap();
    }
    assert_eq!(count(), library::KEEP_AUTOSAVES);
    assert!(!dir.join("2026-11-21 10.00.00 start demo.song").exists(), "the oldest went first");
    let listed = library::list(&root, &root, library::Sort::Name, &mut Default::default());
    assert!(listed.iter().any(|e| e.kind == library::EntryKind::Folder && e.name == library::AUTOSAVES));
}
