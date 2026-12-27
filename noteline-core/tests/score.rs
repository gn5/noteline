//! SCORE on the PLAY line (2026-12-14): the song as a piano score over the lower half of the pattern screen. The
//! meter (3/8 from 3 beats of 2 ticks), the key (declared, else found), the two staves, note values with ties,
//! beams by the beat, chords from columns in step, clef changes and the toggle kept in the session.
use noteline_core::app::{Area, Field};
use noteline_core::model::*;
use noteline_core::score::{Clef, Score};
use noteline_core::{view, App, Canvas, Key, Mods};

/// An invention in 3/8, both hands in C major columns: the right hand in 16ths, the left in 8ths, then a G# and a
/// dotted quarter, and an A to end on.
fn invention() -> Song {
    // 3 beats of 2 ticks: a beat (4 of the song's 16ths) is a written 8th, a row (2 16ths) a written 16th
    let notes = |ps: &[i32], step: usize, len: f64| { let mut v = String::from("voice\nrows 0 2 4 6 8 10\n"); for (i, p) in ps.iter().enumerate() { v += &format!("note {} {p} 80 {len} 0\n", i * step); } v };
    let mut s = String::from("tracker 1\ntk 63000\nbpm 80\nloop -\nmeter 3 2\nseq 0 1 2\ntrack 0 0 0 name RH\ntrack 0 0 0 name LH\n");
    for (rh, lh) in [(notes(&[69, 71, 72, 74, 76, 77], 2, 12.5), notes(&[45, 52, 57], 4, 25.0)),
                     (notes(&[76, 74, 72, 71, 69, 68], 2, 12.5), notes(&[40], 12, 75.0)),
                     (notes(&[72, 71, 72, 76, 71, 69], 2, 12.5), notes(&[45], 12, 75.0))] {
        s += "pattern\n"; s += &rh; s += &lh;
    }
    Song::from_text(&s).expect("the song")
}

#[test]
fn an_invention_in_three_eight() {
    let s = Score::of(&invention());
    assert_eq!((s.meter.num, s.meter.den), (3, 8), "3 beats of 2 ticks read as 3/8");
    assert_eq!((s.key.tonic, s.key.minor), (9, true), "A minor, found from the notes");
    assert_eq!(s.staves, 2);
    assert_eq!(s.clefs, vec![Clef::Treble, Clef::Bass]);
    let rh = &s.bars[0].staves[0].layers[0];
    assert_eq!(rh.evs.len(), 6);
    assert!(rh.evs.iter().all(|e| e.value == 4 && e.beam == rh.evs[0].beam && e.beam.is_some()), "six 16ths under one beam: {rh:?}");
    let lh = &s.bars[0].staves[1].layers[0];
    assert!(lh.evs.iter().all(|e| e.value == 3 && e.beam.is_some()), "three 8ths beamed: {lh:?}");
    let last = &s.bars[1].staves[1].layers[0].evs;
    assert_eq!((last.len(), last[0].value, last[0].dots), (1, 2, 1), "a whole 3/8 bar is a dotted quarter");
    let gs = s.bars[1].staves[0].layers[0].evs.iter().flat_map(|e| &e.heads).find(|h| h.midi == 68).unwrap();
    assert_eq!(gs.acc, Some(1), "the raised 7th gets its sharp");
}

#[test]
fn a_declared_key_and_a_tie_over_the_bar() {
    // a D major column: a half note from beat 4 runs into the next bar
    let t = "tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0 1\ntrack 0 2 0\npattern\nvoice\nrows 0 4 8 12\n\
             note 0 60 80 25 0\nnote 4 64 80 25 0\nnote 8 67 80 25 0\nnote 12 72 80 50 0\npattern\nvoice\nrows 0 4 8 12\nnote 4 71 80 25 0\n";
    let s = Score::of(&Song::from_text(t).unwrap());
    assert_eq!((s.key.fifths, s.key.minor), (2, false), "the column's own D major: two sharps");
    assert_eq!(s.staves, 1, "one high column: one staff");
    let a = &s.bars[0].staves[0].layers[0].evs;
    assert!(a.last().unwrap().heads[0].tie, "the last note ties into the next bar");
    let b = &s.bars[1].staves[0].layers[0].evs;
    assert_eq!((b[0].value, b[0].rest, b[0].heads[0].midi), (2, false, 74), "its other half: a quarter D5");
    assert!(s.bars[0].staves[0].layers[0].evs.iter().flat_map(|e| &e.heads).all(|h| h.acc.is_none()), "F# and C# are in the key");
}

#[test]
fn columns_in_step_are_chords_and_a_high_left_hand_changes_clef() {
    let mut t = String::from("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0 1 2\ntrack 0 0 0\ntrack 0 0 0\ntrack 0 0 0\ntrack 0 0 0\n");
    let quarters = |ps: [i32; 4]| { let mut v = String::from("voice\nrows 0 4 8 12\n"); for (i, p) in ps.iter().enumerate() { v += &format!("note {} {p} 80 25 0\n", i * 4); } v };
    for lh in [[48, 43, 45, 41], [72, 76, 79, 84], [48, 43, 45, 41]] {
        t += "pattern\n";
        t += &quarters([76, 77, 79, 81]);
        t += &quarters([72, 74, 76, 77]);
        t += &quarters([67, 69, 72, 74]);
        t += &quarters(lh);
    }
    let s = Score::of(&Song::from_text(&t).unwrap());
    assert_eq!(s.staves, 2);
    let top = &s.bars[0].staves[0].layers;
    assert_eq!(top.len(), 1, "three columns in step on one staff: one voice");
    assert!(top[0].evs.iter().all(|e| e.heads.len() == 3), "three-note chords: {:?}", top[0].evs);
    let clefs: Vec<Clef> = s.bars.iter().map(|b| b.staves[1].clef).collect();
    assert_eq!(clefs, vec![Clef::Bass, Clef::Treble, Clef::Bass], "the left hand's high bar in the treble clef, then back");
}

struct User { app: App, now: f64 }
impl User {
    fn key(&mut self, k: Key) { self.app.key_down(k, Mods::default(), false, self.now); self.app.key_up(k); self.now += 0.25; }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
}

#[test]
fn the_score_field_turns_it_on_and_the_session_keeps_it() {
    let mut u = User { app: App::new(invention()), now: 1.0 };
    u.app.go_to(Area::Play);
    for _ in 0..16 { if u.app.seq_field == Some(Field::Score) { break; } u.key(Key::Semicolon); }
    assert_eq!(u.app.seq_field, Some(Field::Score), "a field of the PLAY line");
    u.app.key_down(Key::D, Mods::default(), false, u.now);
    u.app.key_down(Key::Right, Mods::default(), false, u.now); u.app.key_up(Key::Right);
    u.app.key_up(Key::D);
    assert!(u.app.score);
    u.app.go_to(Area::Pattern);
    u.app.seq_cur = 1; u.app.set_row(3);
    u.frame("236_score");
    u.app.paper = true;
    u.frame("237_score_paper");
    let text = u.app.session_text();
    let mut b = App::new(invention());
    assert!(b.restore_session(&text, 1.0, &|_| None));
    assert!(b.score, "kept in the session");
    assert!(!u.app.song.to_text().contains("score"), "not in the song");
}

#[test]
fn r3_shows_and_hides_it() {
    use noteline_core::pad::Button::{R3, View};
    let mut app = App::new(invention());
    app.pad_down(R3, 1.0); app.pad_up(R3, 1.1);
    assert!(app.score, "R3 tapped: on");
    app.pad_down(R3, 1.5); app.pad_up(R3, 1.6);
    assert!(!app.score, "again: off");
    app.pad_down(View, 2.0); app.pad_down(R3, 2.0); app.pad_up(R3, 2.1); app.pad_up(View, 2.1);
    assert!(!app.score, "View + R3 is the last action again, not the score");
}

#[test]
fn over_the_score_the_pattern_shows_half_its_page_and_follows_by_halves() {
    let mut u = User { app: App::new(invention()), now: 1.0 };
    u.app.set_row(0);
    let rows = |a: &App| view::shown(a, 0).1.iter().map(|o| o.1).collect::<Vec<_>>();
    assert_eq!(rows(&u.app), vec![0, 1, 2, 3, 4, 5], "score off: the whole bar");
    u.app.score = true;
    assert_eq!(rows(&u.app), vec![0, 1, 2], "on, cursor in the first half: its three rows");
    u.app.set_row(4);
    assert_eq!(rows(&u.app), vec![3, 4, 5], "the cursor in the second half turns to it");
    u.frame("238_score_half");
    // two bars a page: half a page = one bar, the cursor's
    u.app.song.bars_shown = 2;
    u.app.seq_cur = 1; u.app.set_row(1);
    assert_eq!(view::shown(&u.app, 0).1, vec![(1, 0), (1, 1), (1, 2), (1, 3), (1, 4), (1, 5)], "slot 1: the page's second half");
    u.app.song.bars_shown = 1;
    // playing, the cursor goes with the playhead's half (80 bpm: a 16th 0.1875 s, a bar 12 of them)
    u.app.seq_cur = 0; u.app.set_row(0);
    u.app.toggle_play(10.0);
    u.app.update(10.4);
    assert_eq!((u.app.seq_cur, u.app.cur_s()), (0, 0), "first half playing");
    u.app.update(11.4);
    assert_eq!((u.app.seq_cur, u.app.cur_s()), (0, 3), "second half: the cursor turns with it");
    u.app.update(12.5);
    assert_eq!((u.app.seq_cur, u.app.cur_s()), (1, 0), "the next bar's first half");
    assert_eq!(view::shown(&u.app, 0).1, vec![(1, 0), (1, 1), (1, 2)]);
}

#[test]
fn the_score_as_heard_or_as_written() {
    use noteline_core::pad::Button::{R3, Y};
    let mut u = User { app: App::new(invention()), now: 1.0 };
    u.app.song.transpose = 2;
    // the invention reads in A minor as written, in B minor as heard (two up)
    let (heard, written) = (Score::of_as(&u.app.song, true).key, Score::of_as(&u.app.song, false).key);
    assert_eq!((written.tonic, written.minor, written.fifths), (9, true, 0), "as written: A minor");
    assert_eq!((heard.tonic, heard.minor, heard.fifths), (11, true, 2), "as heard: B minor");
    assert_eq!(Score::of(&u.app.song).key, heard, "as heard by default");
    // the keyboard: F+T
    u.app.score = true;
    u.app.key_down(Key::F, Mods::default(), false, u.now);
    u.app.key_down(Key::T, Mods::default(), false, u.now); u.app.key_up(Key::T);
    u.app.key_up(Key::F);
    assert!(u.app.score_written, "F+T: as written");
    assert!(u.app.fx_map.is_none() && u.app.song.transpose == 2, "nothing else");
    u.frame("239_score_written");
    // the controller: Y held + R3 (Y let go after it opens no kinds map), R3 alone still the score on / off
    u.app.pad_down(Y, 2.0); u.app.pad_down(R3, 2.1); u.app.pad_up(R3, 2.2); u.app.pad_up(Y, 2.3);
    assert!(!u.app.score_written && u.app.score, "Y + R3: as heard again, the score still on");
    assert!(u.app.fx_map.is_none(), "Y's release opened nothing");
    u.app.pad_down(R3, 3.0); u.app.pad_up(R3, 3.1);
    assert!(!u.app.score, "R3: off");
    // kept with the session
    u.app.score_written = true;
    let mut b = App::new(invention());
    assert!(b.restore_session(&u.app.session_text(), 1.0, &|_| None));
    assert!(b.score_written);
}

#[test]
fn the_playhead_glides_on_to_the_barline() {
    use noteline_core::score::layout::BarPlace;
    let bp = BarPlace { bar: 0, x0: 0.0, x1: 20.0, cols: vec![(0, 2.0), (8 * TK, 10.0)], time: None };
    assert_eq!(bp.play_x(4 * TK, 16 * TK, None), 6.0, "between two times: in proportion");
    assert_eq!(bp.play_x(12 * TK, 16 * TK, None), 15.0, "past the last note: on towards the barline, not stuck on the note");
    assert_eq!(bp.play_x(16 * TK, 16 * TK, None), 20.0, "the system's last bar: at its end, the barline");
    assert_eq!(bp.play_x(16 * TK, 16 * TK, Some(24.0)), 24.0, "else on to the next bar's first note: no jump over the barline");
}

#[test]
fn locks_loop_marks_key_changes_and_tempo_in_green() {
    // the invention with a key fx (E minor from bar 3), repeats, endings, Segno / Fine / D.S., a loop and the locks
    let text = invention().to_text().replacen("note 0 72 80 12.5 0\n", "note 0 72 80 12.5 0 T 129\n", 1);
    let mut song = Song::from_text(&text).expect("the song");
    song.mark_mut(0).start = true; song.mark_mut(0).segno = true;
    song.mark_mut(1).end = 2; song.mark_mut(1).ending = 1;
    song.mark_mut(2).ending = 2; song.mark_mut(2).fine = true; song.mark_mut(2).jump = Jump::DsFine;
    song.loop_range = Some((1, 2));
    let mut u = User { app: App::new(song), now: 1.0 };
    u.app.score = true;
    u.app.player.lock_start = Some((0, 4 * TK)); u.app.player.lock_end = Some((2, 8 * TK));
    u.app.seq_cur = 2; u.app.set_row(0);
    assert!(u.app.song.to_text().contains("T 129"), "the key fx is there");
    u.frame("240_score_extras");
}

/// Quarter notes, one column a pattern.
fn hands(bars: &[([i32; 4], [i32; 4])]) -> Song {
    let q = |ps: [i32; 4]| { let mut v = String::from("voice\nrows 0 4 8 12\n"); for (i, p) in ps.iter().enumerate() { v += &format!("note {} {p} 80 25 0\n", i * 4); } v };
    let mut t = String::from("tracker 1\ntk 63000\nbpm 90\nloop -\nseq");
    for i in 0..bars.len() { t += &format!(" {i}"); }
    t += "\ntrack 0 0 0 name RH\ntrack 0 0 1 name LH\n";
    for (rh, lh) in bars { t += "pattern\n"; t += &q(*rh); t += &q(*lh); }
    Song::from_text(&t).unwrap()
}

#[test]
fn a_high_passage_goes_under_8va_and_a_low_one_over_8vb() {
    // bar 2: the right hand three octaves up (C7…F7), the left down at the bottom of the piano (C1…F1)
    let song = hands(&[([72, 74, 76, 77], [48, 43, 45, 41]), ([96, 98, 100, 101], [24, 26, 28, 29]), ([72, 74, 76, 77], [48, 43, 45, 41])]);
    let s = Score::of(&song);
    let ott: Vec<(i8, i8)> = s.bars.iter().map(|b| (b.staves[0].ott, b.staves[1].ott)).collect();
    assert_eq!(ott, vec![(0, 0), (-1, 1), (0, 0)], "8va over the high bar (not 15ma: two ledger lines are fine), 8vb under the low one");
    let c7 = s.bars[1].staves[0].layers[0].evs[0].heads[0].clone();
    assert_eq!((c7.midi, c7.step), (96, 42), "C7 written as C6 under the 8va line, still sounding C7");
    assert_eq!(s.bars[1].staves[1].clef, Clef::Bass, "the low bar keeps its bass clef");
    let mut u = User { app: App::new(song), now: 1.0 };
    u.app.score = true;
    u.app.seq_cur = 1; u.app.set_row(0);
    u.frame("241_score_8va");
}

#[test]
fn staves_clefs_and_octaves_by_hand() {
    let song = hands(&[([72, 74, 76, 77], [48, 43, 45, 41]), ([76, 77, 79, 81], [41, 43, 45, 47])]);
    let mut u = User { app: App::new(song), now: 1.0 };
    u.app.score = true;
    let f = |u: &mut User, k: Key| { u.app.key_down(Key::F, Mods::default(), false, u.now); u.app.key_down(k, Mods::default(), false, u.now); u.app.key_up(k); u.app.key_up(Key::F); u.now += 0.25; };
    // F+W: the next staves and clefs, round
    let mut seen = vec![];
    for _ in 0..6 { f(&mut u, Key::W); let s = Score::of(&u.app.song); seen.push((u.app.song.score_set.layout, s.clefs.clone())); }
    assert_eq!(seen[0], (StaffLayout::Grand, vec![Clef::Treble, Clef::Bass]));
    assert_eq!(seen[1], (StaffLayout::Treble, vec![Clef::Treble]), "one treble staff: both hands on it");
    assert_eq!(seen[2], (StaffLayout::Bass, vec![Clef::Bass]));
    assert_eq!(seen[3], (StaffLayout::Trebles, vec![Clef::Treble, Clef::Treble]));
    assert_eq!(seen[4], (StaffLayout::Basses, vec![Clef::Bass, Clef::Bass]));
    assert_eq!(seen[5].0, StaffLayout::Auto, "round to automatic");
    // with two treble staves the left hand's bar 2 has no clef change: fixed by hand
    f(&mut u, Key::W); f(&mut u, Key::W); f(&mut u, Key::W); f(&mut u, Key::W);
    assert!(Score::of(&u.app.song).bars.iter().all(|b| b.staves[1].clef == Clef::Treble));
    // F+R on the left hand's column: the lower staff written an octave higher, its clef marked 8vb
    f(&mut u, Key::W); f(&mut u, Key::W); f(&mut u, Key::W);                 // grand staff
    u.app.cur_v = 1;
    let before = Score::of(&u.app.song).bars[0].staves[1].layers[0].evs[0].heads[0].step;
    f(&mut u, Key::R);
    assert_eq!(u.app.song.score_set.oct, [None, Some(1)], "the cursor's staff only");
    let s = Score::of(&u.app.song);
    assert_eq!(s.bars[0].staves[1].layers[0].evs[0].heads[0].step, before + 7, "written an octave higher");
    assert_eq!(s.oct, vec![0, 1]);
    assert!(s.bars.iter().all(|b| b.staves[1].ott == 0), "fixed: no 8vb lines on it");
    u.app.seq_cur = 0; u.app.set_row(0);
    u.frame("242_score_octave_clef");
    // kept in the song text, read back; undo takes it back
    assert!(u.app.song.to_text().contains("score grand a 1"), "{}", u.app.song.to_text());
    assert_eq!(Song::from_text(&u.app.song.to_text()).unwrap().score_set, u.app.song.score_set);
    u.app.key_down(Key::Z, Mods { cmd: true, ..Default::default() }, false, u.now); u.app.key_up(Key::Z);
    assert_eq!(u.app.song.score_set.oct, [None, None], "undo");
    // the PLAY line's STAFF field: D+↑↓ the cursor's staff's octave (the right hand's: the upper one), D+←→ the layout,
    // BKSP all automatic
    u.app.cur_v = 0;
    u.app.go_to(Area::Play);
    for _ in 0..16 { if u.app.seq_field == Some(Field::Staff) { break; } u.key(Key::Semicolon); }
    assert_eq!(u.app.seq_field, Some(Field::Staff));
    u.app.key_down(Key::D, Mods::default(), false, u.now);
    u.app.key_down(Key::Down, Mods::default(), false, u.now); u.app.key_up(Key::Down);
    u.app.key_down(Key::Right, Mods::default(), false, u.now); u.app.key_up(Key::Right);
    u.app.key_up(Key::D);
    assert_eq!(u.app.song.score_set.oct, [Some(-1), None], "↓: the upper staff written an octave lower (8va)");
    assert_eq!(u.app.song.score_set.layout, StaffLayout::Treble, "→: the next layout after grand");
    u.frame("243_score_staff_field");
    u.key(Key::Backspace);
    assert!(u.app.song.score_set.is_auto(), "BKSP: all automatic");
    // F+Q too
    f(&mut u, Key::R); f(&mut u, Key::Q);
    assert!(u.app.song.score_set.is_auto());
}

#[test]
fn one_column_on_two_staves_by_hand_splits_at_middle_c() {
    let t = "tracker 1\ntk 63000\nbpm 90\nloop -\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows 0 4 8 12\nnote 0 72 80 25 0\nnote 4 48 80 25 0\nnote 8 60 80 25 0\nnote 12 55 80 25 0\n";
    let mut song = Song::from_text(t).unwrap();
    assert_eq!(Score::of(&song).staves, 1, "automatic: one line, one staff");
    song.score_set.layout = StaffLayout::Grand;
    let s = Score::of(&song);
    let on = |st: usize| -> Vec<i32> { s.bars[0].staves[st].layers.iter().flat_map(|l| l.evs.iter().flat_map(|e| e.heads.iter().map(|h| h.midi))).collect() };
    assert_eq!((on(0), on(1)), (vec![72, 60], vec![48, 55]), "middle C and up on the treble staff, the rest on the bass");
    let plan = Score::plan_of(&song, true);
    assert_eq!((plan.staff_of(0, Some(72)), plan.staff_of(0, Some(48))), (0, 1), "the cursor's staff by its note");
}

#[test]
fn the_staves_a_pianist_would_take() {
    let v = |ps: [i32; 4]| { let mut v = String::from("voice\nrows 0 4 8 12\n"); for (i, p) in ps.iter().enumerate() { v += &format!("note {} {p} 80 25 0\n", i * 4); } v };
    let song = |chs: [u8; 2], a: [i32; 4], b: [i32; 4]| Song::from_text(&format!("tracker 1\ntk 63000\nbpm 90\nloop -\nseq 0\ntrack 0 0 {}\ntrack 0 0 {}\npattern\n{}{}", chs[0], chs[1], v(a), v(b))).unwrap();
    let clefs = |s: &Song| Score::of(s).clefs;
    use Clef::{Bass, Treble};
    assert_eq!(clefs(&song([0, 0], [72, 74, 76, 77], [64, 65, 67, 69])), vec![Treble], "a melody and the notes under it: one treble staff");
    assert_eq!(clefs(&song([0, 0], [52, 53, 55, 57], [43, 45, 47, 48])), vec![Bass], "two low lines: one bass staff");
    assert_eq!(clefs(&song([0, 0], [72, 74, 76, 77], [48, 50, 52, 53])), vec![Treble, Bass], "far apart: a grand staff");
    assert_eq!(clefs(&song([0, 1], [79, 81, 83, 84], [72, 74, 76, 77])), vec![Treble, Treble], "two hands, both high: two treble staves");
    assert_eq!(clefs(&song([0, 1], [50, 52, 53, 55], [36, 38, 40, 41])), vec![Bass, Bass], "both low: two bass staves");
}

#[test]
fn the_play_line_fits_with_everything_on_it() {
    let mut u = User { app: App::new(hands(&[([72, 74, 76, 77], [48, 43, 45, 41])])), now: 1.0 };
    u.app.score = true;
    u.app.pad.seen = true;
    u.app.song.transpose = -12; u.app.song.bars_shown = 2;
    u.app.key_down(Key::C, Mods { cmd: true, ..Default::default() }, false, u.now); u.app.key_up(Key::C);
    u.frame("244_play_line_full");
    u.app.play_mode = noteline_core::player::PlayMode::Locks;
    u.app.player.lock_start = Some((0, 0)); u.app.player.lock_end = Some((0, 12 * TK));
    u.app.shell.bpm_editable = false;
    u.frame("245_play_line_host_locks");
}

#[test]
fn a_note_cut_at_the_barline_has_no_tie() {
    // the last note of bar 1 is longer than what is left of the bar, but bar 2 starts with a note in the same column
    let t = "tracker 1\ntk 63000\nbpm 90\nloop -\nseq 0 1\ntrack 0 0 0\npattern\nvoice\nrows 0 4 8 12\nnote 12 72 80 50 0\npattern\nvoice\nrows 0 4 8 12\nnote 0 74 80 25 0\n";
    let s = Score::of(&Song::from_text(t).unwrap());
    let last = s.bars[0].staves[0].layers[0].evs.iter().rfind(|e| !e.rest).unwrap();
    assert!(!last.heads[0].tie, "nothing to tie to: {last:?}");
}

// ---- 2026-12-15: read against a printed score (Bach's first cello suite, every note), what differed

/// A column's bar: its notes (start, midi, length in 16ths).
type Notes = Vec<(f64, i32, f64)>;
/// One column, bar by bar.
fn solo(head: &str, bars: &[Notes]) -> Score {
    cols(head, &bars.iter().map(|b| vec![b.clone()]).collect::<Vec<_>>(), 1)
}
fn cols(head: &str, bars: &[Vec<Notes>], n: usize) -> Score {
    let mut s = format!("tracker 1\ntk 63000\nbpm 60\n{head}seq {}\n", (0..bars.len()).map(|i| i.to_string()).collect::<Vec<_>>().join(" "));
    for _ in 0..n { s += "track 0 0 0\n"; }
    for b in bars {
        s += "pattern\n";
        for v in b {
            let rows: Vec<String> = v.iter().map(|x| x.0.to_string()).collect();
            s += &format!("voice\nrows {}\n", if rows.is_empty() { "0".into() } else { rows.join(" ") });
            for (t, p, l) in v { s += &format!("note {t} {p} 80 {} 0\n", l * 100.0 / 16.0); }
        }
    }
    Score::of(&Song::from_text(&s).expect("the song"))
}
fn run(ps: &[i32]) -> Notes { ps.iter().enumerate().map(|(i, &p)| (i as f64, p, 1.0)).collect() }
fn heads(s: &Score) -> Vec<(i32, i32)> { s.bars.iter().flat_map(|b| b.staves.iter().flat_map(|s| s.layers.iter().flat_map(|l| l.evs.iter().flat_map(|e| e.heads.iter().map(|h| (h.midi, h.alter)))))).collect() }

#[test]
fn a_leading_note_is_a_sharp_though_its_resolution_comes_later() {
    // the G# of an E7 goes to its A a few notes on, over B C D F, where flats were as near
    let s = solo("", &[run(&[72, 71, 72, 69, 65, 64, 65, 62, 59, 62, 65, 68, 71, 68, 65, 62]), run(&[60, 64, 69, 72, 76, 72, 69, 64, 57, 60, 64, 69, 67, 65, 64, 62]),
        run(&[60, 64, 67, 72, 64, 67, 72, 76, 74, 71, 67, 65, 64, 62, 60, 59])]);
    assert_eq!(s.key.fifths, 0);
    assert!(heads(&s).iter().filter(|h| h.0 == 68).all(|h| h.1 == 1), "G#, not Ab: {:?}", heads(&s));
    // the same key on F minor's side: Ab falling to G
    let s = solo("", &[run(&[60, 64, 67, 72, 64, 67, 72, 76, 74, 71, 67, 65, 64, 62, 60, 59]), run(&[60, 65, 68, 72, 77, 75, 72, 68, 67, 65, 63, 62, 60, 62, 63, 60]),
        run(&[67, 65, 64, 62, 60, 64, 67, 72, 71, 67, 62, 59, 60, 64, 67, 72])]);
    assert!(heads(&s).iter().filter(|h| h.0 == 68).all(|h| h.1 == -1), "Ab: {:?}", heads(&s));
    assert!(heads(&s).iter().filter(|h| h.0 == 63).all(|h| h.1 == -1), "Eb: {:?}", heads(&s));
}

#[test]
fn a_triplet_inside_a_beat_takes_only_its_part() {
    // a dotted 8th, then three 32nds in the time of two
    let s = "tracker 1\ntk 63000\nbpm 60\nmeter 3 4\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows 0 3 3.333333 3.666667 4 8\nsplit 3 4 3\n\
             note 0 69 80 18.75 0\nnote 3 67 80 2.0833333 0\nnote 3.333333 65 80 2.0833333 0\nnote 3.666667 64 80 2.0833333 0\nnote 4 62 80 25 0\nnote 8 60 80 25 0\n";
    let s = Score::of(&Song::from_text(s).unwrap());
    let l = &s.bars[0].staves[0].layers[0];
    let v: Vec<(u8, u8, bool)> = l.evs.iter().map(|e| (e.value, e.dots, e.tuplet.is_some())).collect();
    assert_eq!(v, vec![(3, 1, false), (5, 0, true), (5, 0, true), (5, 0, true), (2, 0, false), (2, 0, false)], "{l:?}");
    assert_eq!((l.tuplets.len(), l.tuplets[0].num, l.tuplets[0].from, l.tuplets[0].to), (1, 3, 1, 3));
    assert!(l.evs[..4].iter().all(|e| e.beam.is_some() && e.beam == l.evs[0].beam), "one beam over the beat");
    assert!(l.evs.iter().flat_map(|e| &e.heads).all(|h| !h.tie), "nothing cut and tied");
}

#[test]
fn a_bar_of_eighths_in_three_four_is_under_one_beam() {
    let e = |ps: [i32; 6]| ps.iter().enumerate().map(|(i, &p)| (2.0 * i as f64, p, 2.0)).collect::<Vec<_>>();
    let mut mixed = e([60, 62, 64, 65, 67, 69]);
    mixed[5] = (10.0, 69, 1.0); mixed.push((11.0, 71, 1.0));
    let s = solo("meter 3 4\n", &[e([72, 71, 69, 67, 65, 64]), mixed]);
    let l = |b: usize| &s.bars[b].staves[0].layers[0].evs;
    assert!(l(0).iter().all(|e| e.beam.is_some() && e.beam == l(0)[0].beam), "six under one");
    assert!(l(1)[1].beam != l(1)[2].beam && l(1)[4].beam == l(1)[6].beam, "with 16ths: by the beat");
}

#[test]
fn an_upbeat_has_no_rests_and_the_last_bar_is_as_much_shorter() {
    let s = solo("", &[vec![(15.0, 71, 1.0)], run(&[72, 71, 69, 67, 69, 64, 65, 67, 69, 71, 72, 74, 76, 74, 72, 71]), vec![(0.0, 72, 15.0)]]);
    let evs = |b: usize| &s.bars[b].staves[0].layers[0].evs;
    assert_eq!((evs(0).len(), evs(0)[0].rest), (1, false), "only the upbeat's note: {:?}", evs(0));
    assert!(evs(2).iter().all(|e| !e.rest), "no rest after the last note: {:?}", evs(2));
    // a first bar that starts early enough is a bar with its rests; so is a last bar of a song with no upbeat
    let s = solo("", &[vec![(4.0, 71, 12.0)], vec![(0.0, 72, 8.0)]]);
    assert!(s.bars[0].staves[0].layers[0].evs[0].rest && s.bars[1].staves[0].layers[0].evs[1].rest);
}

#[test]
fn a_chord_under_a_tied_note_is_one_chord() {
    // C G E as a quarter, the E held on a 16th more: the E tied, no rests under what follows
    let mut top = run(&[0; 0]);
    top.push((0.0, 76, 5.0));
    top.extend([74, 72, 71, 72, 67, 69, 71, 72, 74, 76].iter().enumerate().map(|(i, &p)| (5.0 + i as f64, p, 1.0)));
    let s = cols("", &[vec![top, vec![(0.0, 67, 4.0)], vec![(0.0, 60, 4.0)]]], 3);
    let sb = &s.bars[0].staves[0];
    assert_eq!(sb.layers.len(), 1, "{sb:?}");
    let e = &sb.layers[0].evs[0];
    assert_eq!(e.heads.iter().map(|h| (h.midi, h.tie)).collect::<Vec<_>>(), vec![(60, false), (67, false), (76, true)]);
    assert!(sb.layers[0].evs.iter().filter(|e| e.rest).all(|e| e.at >= 15 * TK));
}

#[test]
fn the_tempo_counts_the_beat() {
    // (the drawing: a quarter, a dotted quarter in 6/8, an eighth in 3/8)
    for (n, head) in [(262, "meter 3 4\n"), (263, "meter 2 6\n"), (264, "meter 3 2\n")] {
        let beats = if n == 263 { 2 } else { 3 };
        let mut s = format!("tracker 1\ntk 63000\nbpm 60\n{head}seq 0\ntrack 0 0 0\npattern\nvoice\nrows 0 4\n");
        for b in 0..beats { s += &format!("note {} {} 80 25 0\n", 4 * b, 67 + b); }
        let mut u = User { app: App::new(Song::from_text(&s).unwrap()), now: 1.0 };
        u.app.score = true;
        u.frame(&format!("{n}_score_tempo"));
    }
}

// ---- 2026-12-15: the fifteen inventions and the second cello suite against print ----

fn evs(s: &Score, b: usize, st: usize) -> Vec<(u8, u8, bool)> {
    s.bars[b].staves[st].layers[0].evs.iter().map(|e| (e.value, e.dots, e.rest)).collect()
}

#[test]
fn a_note_held_over_several_bars_is_tied_all_the_way() {
    // (a song file kept its length, loading it cut it to one whole note, and the score stopped at the second bar)
    // (3/8: a bar is 12 of the song's 16ths, a written 16th two of them)
    let left = || (0..6).map(|i| (2.0 * i as f64, 48 + [0, 2, 4, 5, 7, 9][i], 2.0)).collect::<Notes>();
    let mut bars = vec![vec![vec![(0.0, 67, 76.0)], left()]];
    for _ in 1..6 { bars.push(vec![vec![], left()]); }
    bars.push(vec![vec![(4.0, 69, 8.0)], left()]);
    let s = cols("meter 3 2\n", &bars, 2);
    for b in 0..6 {
        assert_eq!(evs(&s, b, 0), vec![(2, 1, false)], "bar {b}: a dotted quarter");
        assert!(s.bars[b].staves[0].layers[0].evs[0].heads[0].tie, "bar {b}: tied on");
    }
    let last = &s.bars[6].staves[0].layers[0].evs;
    assert_eq!((last[0].heads[0].midi, last[0].heads[0].tie, last[0].span), (67, false, 2 * TK), "its end");
}

#[test]
fn compound_time_shows_its_beats() {
    // 9/8: a dotted quarter and an 8th of the next beat (no half note), a whole bar, two beats of rest
    let s = solo("meter 3 6\n", &[vec![(0.0, 72, 16.0 / 3.0)], vec![(0.0, 72, 12.0)], vec![(0.0, 72, 4.0)]]);
    assert_eq!((s.meter.num, s.meter.den), (9, 8));
    assert_eq!(evs(&s, 0, 0)[..2], [(2, 1, false), (3, 0, false)], "a dotted quarter tied to an 8th");
    assert_eq!(evs(&s, 1, 0), vec![(1, 1, false), (2, 1, false)], "a dotted half tied to a dotted quarter");
    assert_eq!(evs(&s, 2, 0), vec![(2, 1, false), (2, 1, true), (2, 1, true)], "a rest a beat");
}

#[test]
fn three_four_rests_by_the_beat() {
    let s = solo("meter 3 4\n", &[vec![(0.0, 72, 4.0)], vec![(0.0, 72, 12.0)]]);
    assert_eq!(evs(&s, 0, 0), vec![(2, 0, false), (2, 0, true), (2, 0, true)], "two quarter rests, not a half rest");
}

#[test]
fn eighth_quarter_eighth_in_a_half_bar_is_a_quarter() {
    let s = solo("", &[vec![(0.0, 72, 2.0), (2.0, 74, 4.0), (6.0, 76, 2.0), (8.0, 77, 8.0)], vec![(0.0, 72, 6.0), (6.0, 74, 4.0), (10.0, 76, 6.0)]]);
    assert_eq!(evs(&s, 0, 0), vec![(3, 0, false), (2, 0, false), (3, 0, false), (1, 0, false)]);
    // over the middle of the bar it is still two, tied
    let l = &s.bars[1].staves[0].layers[0].evs;
    assert!(l.iter().any(|e| e.at == 6 * TK && e.span == 2 * TK && e.heads[0].tie), "{l:?}");
}

#[test]
fn the_key_listens_to_the_bass_the_piece_ends_on() {
    // A minor with many raised notes; its last bar goes down past the A to an E before it ends on the A
    let s = solo("", &[run(&[69, 71, 72, 74, 76, 78, 80, 81, 79, 77, 76, 74, 72, 71, 69, 68]), run(&[69, 76, 72, 76, 71, 76, 68, 76, 69, 76, 72, 76, 71, 76, 68, 76]),
        vec![(0.0, 64, 4.0), (4.0, 52, 4.0), (8.0, 57, 8.0)]]);
    assert_eq!((s.key.fifths, s.key.minor), (0, true));
}

#[test]
fn a_cello_alone_is_on_one_staff() {
    // a line and its double stops in two columns of one channel, low all along: one bass staff, not two
    let s = cols("", &[vec![run(&[50, 52, 53, 55, 57, 59, 60, 62, 60, 59, 57, 55, 53, 52, 50, 48]), vec![(0.0, 45, 16.0)]],
        vec![run(&[45, 47, 48, 50, 52, 53, 55, 57, 55, 53, 52, 50, 48, 47, 45, 43]), vec![(0.0, 33, 16.0)]]], 2);
    assert!(s.bars.iter().all(|b| b.staves.len() == 1 && b.staves[0].clef == Clef::Bass));
}

#[test]
fn three_voices_that_dont_fit_two_by_column_are_sorted_by_note() {
    // a dotted 8th and a 16th over two held quarters, then voices that change places: nothing cut short or left out
    let s = cols("meter 3 4\n", &[vec![
        vec![(0.0, 52, 3.0), (3.0, 59, 1.0), (4.0, 59, 8.0)], vec![(0.0, 45, 4.0), (4.0, 52, 8.0)], vec![(0.0, 40, 3.0)]]], 3);
    let sb = &s.bars[0].staves[0];
    let mut got: Vec<(i32, Tk)> = sb.layers.iter().flat_map(|l| l.evs.iter().flat_map(|e| e.heads.iter().map(move |h| (h.midi, e.span)))).collect();
    got.sort();
    assert_eq!(got, vec![(40, 3 * TK), (45, 4 * TK), (52, 3 * TK), (52, 8 * TK), (59, TK), (59, 8 * TK)], "{sb:?}");
}

#[test]
fn a_clef_change_leaves_a_repeats_dots_alone() {
    let low = [vec![vec![(0.0, 72, 8.0), (8.0, 74, 8.0)]], vec![run(&[40, 43, 45, 47, 48, 47, 45, 43, 40, 43, 45, 47, 48, 47, 45, 43])]];
    let mut s = String::from("tracker 1\ntk 63000\nbpm 60\nseq 0 1\nmark 0 :|2\ntrack 0 0 0\n");
    for b in &low { s += "pattern\nvoice\nrows 0\n"; for (t, p, l) in &b[0] { s += &format!("note {t} {p} 80 {} 0\n", l * 6.25); } }
    let mut u = User { app: App::new(Song::from_text(&s).unwrap()), now: 1.0 };
    u.app.score = true;
    u.frame("265_score_clef_repeat");
}

// ---- 2026-12-17: cello suites 3-6 against Mutopia's print (13,680 heads), what differed

#[test]
fn a_piece_that_opens_and_closes_in_c_is_in_c_though_it_stays_long_in_g() {
    // the third suite's gigue: two bars of C, three wandering in G (F sharps all along), a cadence home
    let c = || run(&[48, 52, 55, 60, 64, 67, 72, 67, 64, 60, 55, 52, 48, 52, 55, 60]);
    let g = || run(&[55, 59, 62, 66, 67, 66, 64, 62, 59, 62, 66, 67, 71, 67, 62, 59]);
    let mut bars = vec![c(), c()];
    for _ in 0..3 { bars.push(g()); }
    bars.push(run(&[55, 59, 62, 65, 67, 65, 62, 59, 55, 59, 62, 65, 67, 65, 62, 55]));
    bars.push(vec![(0.0, 48, 4.0), (4.0, 52, 4.0), (8.0, 55, 4.0), (12.0, 60, 4.0)]);
    let s = solo("", &bars);
    assert_eq!((s.key.fifths, s.key.minor), (0, false), "C major, not G");
}

#[test]
fn a_double_stop_held_over_an_eighth_is_one_chord_tied_on() {
    // the fourth suite's prelude, bar 59: a quarter double stop whose top note is tied on, an 8th under it
    let top = { let mut v: Notes = vec![(0.0, 84, 5.0)]; v.extend((5..16).map(|i: i32| (i as f64, 88 - i, 1.0))); v };
    let s = cols("", &[vec![top, vec![(0.0, 75, 4.0)], vec![(0.0, 65, 2.0)]]], 3);
    let sb = &s.bars[0].staves;
    let chord = |want: &[i32]| sb.iter().flat_map(|st| st.layers.iter().flat_map(|l| l.evs.iter())).find(|e| { let mut m: Vec<i32> = e.heads.iter().map(|h| h.midi).collect(); m.sort(); m == want }).cloned();
    let up = chord(&[75, 84]).unwrap_or_else(|| panic!("the quarter double stop: {sb:?}"));
    assert_eq!((up.value, up.dots), (2, 0), "a quarter");
    assert_eq!(up.heads.iter().map(|h| (h.midi, h.tie)).collect::<Vec<_>>(), vec![(75, false), (84, true)], "only the top note tied on");
    let low = chord(&[65]).unwrap_or_else(|| panic!("the 8th under it: {sb:?}"));
    assert_eq!((low.value, low.dots), (3, 0), "an 8th, not a quarter");
}

#[test]
fn an_eighth_quarter_eighth_in_three_four_is_not_tied() {
    // the third suite's sarabande: a quarter from the middle of a beat to the middle of the next
    let s = solo("meter 3 4\n", &[vec![(0.0, 72, 2.0), (2.0, 74, 4.0), (6.0, 76, 2.0), (8.0, 77, 4.0)]]);
    assert_eq!(evs(&s, 0, 0), vec![(3, 0, false), (2, 0, false), (3, 0, false), (2, 0, false)]);
}
