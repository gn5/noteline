//! SIGNS on the PLAY line (2026-12-28): degrees as eclipses, octaves as ripples, velocities as galaxies, in every view that writes
//! notes; the legend while the cursor is on it; a note's length as a dot where it is
//! cut; the beats on the leftmost column only; the minimal screen.
use noteline_core::app::{Area, Field, Layout};
use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Mods};

fn draw(a: &App, name: &str) -> Canvas {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, a, 50.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    c
}
/// Column 1: every degree in turn, octaves 1–7, a crescendo; column 2 a note that goes on into the next bar.
fn song() -> Song {
    let mut s = "tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0 1\ntrack 0 0 0\ntrack 0 0 1\n".to_string();
    s += "pattern\nvoice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";
    for i in 0..16 { s += &format!("note {i} {} {} 5 0\n", 12 * (2 + i % 7) + i % 12, 6 * i + 8); }
    s += "voice\nrows 0 8\nnote 0 60 80 25 0\nnote 8 63 80 75 0\n";
    s += "pattern\nvoice\nrows 0\nvoice\nrows 0\n";
    Song::from_text(&s).expect("the song")
}
fn app() -> App { let mut a = App::new(song()); a.go_to(Area::Pattern); a.cur_v = 0; a.set_row(0); a }
fn differ(a: &Canvas, b: &Canvas) -> usize { a.buf.iter().zip(&b.buf).filter(|(p, q)| p != q).count() }

#[test]
fn the_field_turns_the_symbols_on_and_shows_what_each_means() {
    let mut a = app();
    a.go_to(Area::Play);
    let mods = Mods::default();
    for _ in 0..25 { if a.seq_field == Some(Field::Signs) { break; } a.key_down(Key::Semicolon, mods, false, 1.0); a.key_up(Key::Semicolon); }
    assert_eq!(a.seq_field, Some(Field::Signs), "a field of the PLAY line");
    let flip = |a: &mut App| { a.key_down(Key::D, mods, false, 1.0); a.key_down(Key::Right, mods, false, 1.0); a.key_up(Key::Right); a.key_up(Key::D); };
    let numbers = a.song.clone();
    flip(&mut a);
    assert!(a.signs);
    draw(&a, "310_signs_legend");
    assert!(a.song == numbers, "only how it looks");
    assert!(a.session_text().lines().any(|l| l.starts_with("view ") && l.split(' ').nth(20) == Some("1")), "kept in the session");
    let mut b = App::new(Song::demo());
    assert!(b.restore_session(&a.session_text(), 0.0, &|_| None));
    assert!(b.signs);
    flip(&mut a);
    assert!(!a.signs);
}

#[test]
fn every_view_with_notes_writes_symbols() {
    for (i, l) in [Layout::Columns, Layout::Bars, Layout::Overview].into_iter().enumerate() {
        let mut a = app();
        a.layout = l;
        let was = draw(&a, "311_numbers");
        a.signs = true;
        assert!(differ(&was, &draw(&a, &format!("31{}_signs", i + 2))) > 2000, "{l:?}");
    }
}

#[test]
fn tight_tuplets_and_paper_keep_the_symbols() {
    let mut a = app();
    a.signs = true;
    let shift = Mods { shift: true, ..Mods::default() };
    for _ in 0..3 { a.act_down(Key::Down, shift, false, 1.0); a.act_up(Key::Down); }
    draw(&a, "316_signs_selection");
    // the first beat in nine: the smallest rows there are
    a.act_down(Key::D, Mods::default(), false, 1.0); a.act_down(Key::Digit(9), Mods::default(), false, 1.0); a.act_up(Key::Digit(9)); a.act_up(Key::D);
    assert!(a.voice(0).rows.len() > 16, "divided: {}", a.voice(0).rows.len());
    let black = draw(&a, "317_signs_tuplet");
    a.paper = true;
    assert!(differ(&black, &draw(&a, "318_signs_paper")) > 100_000);
}

#[test]
fn a_flat_has_its_degrees_colour_over_a_white_curve() {
    // each note alone on row 1: the pixels where its degree is drawn
    let colours = |midi: i32| {
        let mut a = App::new(Song::from_text(&format!("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows 0 1 2 3 4 5 6 7 8\nnote 4 {midi} 80 5 0\n")).expect("a song"));
        a.go_to(Area::Pattern); a.cur_v = 0; a.set_row(0); a.signs = true;
        let c = draw(&a, "319_signs_colours");
        // row 5 is 120 px under the first (at 75); the degree about x 210 to 230
        let mut seen: Vec<(u32, usize)> = vec![];
        for y in 185 * 2..206 * 2 { for x in 208 * 2..232 * 2 { let p = c.buf[y * c.w + x] & 0xffffff; match seen.iter_mut().find(|s| s.0 == p) { Some(s) => s.1 += 1, None => seen.push((p, 1)) } } }
        seen.retain(|s| s.1 >= 8 && s.0.to_be_bytes().iter().any(|b| *b > 200));
        seen
    };
    let has = |v: &[(u32, usize)], p: u32| v.iter().any(|s| s.0 == p);
    let mut seven = vec![];
    for (flat, natural) in [(1, 2), (3, 4), (6, 7), (8, 9), (10, 11), (0, 0), (5, 5)] {
        let n = colours(48 + natural);
        let own = n.iter().max_by_key(|s| s.1).expect("drawn").0;
        assert!(!has(&n, 0xffffff), "no curve under {natural}: {n:x?}");
        if flat != natural { let f = colours(48 + flat); assert!(has(&f, own) && has(&f, 0xffffff), "{flat}: {f:x?}, {own:x}"); }
        assert!(!seven.contains(&own)); seven.push(own);
    }
}

#[test]
fn the_pin_says_where_the_octaves_turn_up() {
    // the degrees' seven colours round column 1's octaves (x 232 to 256), on each row that has them: a pin has its own note's
    let seven = [0xffe08a, 0x35ddd0, 0x5af25a, 0xf25aa6, 0xff8f4a, 0x4a7dff, 0xb066ff];
    let pins = |a: &App, name: &str| { let c = draw(a, name);
        (0..16).filter(|r| { let y = 75 + 30 * r;
            // (top left of the octave; nowhere else)
            let n = |x0: usize, x1: usize| seven.map(|own| ((y - 14) * 2..(y + 12) * 2).flat_map(|py| (x0 * 2..x1 * 2).map(move |x| (x, py))).filter(|(x, py)| c.buf[py * c.w + x] & 0xffffff == own).count());
            assert_eq!([n(192, 211), n(243, 256)], [[0; 7]; 2], "row {r}: no pin by a velocity, none for lower");
            let (degree, pin) = (n(212, 231), n(232, 240));
            for i in 0..7 { assert!(pin[i] == 0 || degree[i] > 0, "row {r}: a pin in another note's colour, {pin:?} by {degree:?}"); }
            pin.iter().sum::<usize>() > 3 }).collect::<Vec<_>>() };
    let line = |notes: &[i32]| { let mut a = one(&notes.iter().enumerate().map(|(i, m)| format!("note {} {m} {} 5 0\n", 2 * i, 40 + 10 * (i % 3))).collect::<String>()); a.set_row(15); a };
    assert_eq!(pins(&line(&[62, 64, 67, 71, 62]), "320_pins_same"), [] as [usize; 0], "higher, louder, the same octave: none");
    assert_eq!(pins(&line(&[62, 74, 86, 98]), "321_pins"), [2], "a rise: where it starts");
    assert_eq!(pins(&line(&[98, 86, 74, 62]), "322_pins"), [] as [usize; 0], "a fall: none");
    assert_eq!(pins(&line(&[62, 74, 62, 74, 76, 86, 74, 86]), "323_pins"), [2, 6, 14], "each turn up; the same octave in between is no turn");
    assert_eq!(pins(&line(&[60, 72, 65, 77, 57, 71, 59, 80]), "337_pins_colours"), [2, 6, 10, 14], "in a 1's colour, a 4's, a 7's, a flat 6's");
    // the first of a bar goes by the bars before: down into this one, so up from there is a turn; up into it is the turn, and on up is none
    for (before, want) in [(74, vec![4]), (50, vec![0])] {
        let mut a = line(&[62, 62, 74]);
        a.song.patterns[1][0].notes.clear();
        let n = Note { midi: before, ..a.song.patterns[0][0].notes[&0].clone() };
        a.song.patterns[1][0].notes.insert(0, n);
        a.song.seq = vec![1, 0]; a.seq_cur = 1; a.set_row(15);
        assert_eq!(pins(&a, "324_pins_bar"), want, "after {before}");
    }
}

#[test]
fn an_octave_is_its_outermost_curve_on_the_notes_line() {
    // octaves 5 (the dot), 6, 7, 8: one shape each, in its own colour, about its row; 4 is 6 upside down
    let c = draw(&one(&[72, 84, 96, 108, 60].iter().enumerate().map(|(i, m)| format!("note {} {m} 80 5 0\n", 2 * i)).collect::<String>()), "325_octaves");
    let ink = |r: usize, own: u32| { let y0 = 75 + 60 * r; let mut seen = std::collections::BTreeSet::new(); let (mut a, mut b) = (999, 0);
        for y in (y0 - 14) * 2..(y0 + 14) * 2 { for x in 233 * 2..255 * 2 { let p = c.buf[y * c.w + x] & 0xffffff; seen.insert(p); if p == own { a = a.min(y); b = b.max(y); } } }
        (seen, (a + b) as f32 / 4.0 - y0 as f32) };
    for (r, own) in [(0, 0xe4e0ff), (1, 0xc87a42), (2, 0xc6ced8), (3, 0xffc93c), (4, 0xc87a42)] {
        let (seen, mid) = ink(r, own);
        assert!(seen.contains(&own) && [0xe4e0ff, 0xc87a42, 0xc6ced8, 0xffc93c].iter().filter(|p| seen.contains(p)).count() == 1, "row {r}: {seen:x?}");
        assert!(mid.abs() < 3.0, "row {r}: {mid} px off its line");
    }
}

#[test]
fn the_cursor_and_the_beats_are_green() {
    for l in [Layout::Columns, Layout::Bars, Layout::Overview] {
        let mut a = one("note 0 60 80 5 0\n");
        a.layout = l; a.minimal = true; a.set_row(4);
        let has = |a: &App, p: u32, name: &str| draw(a, name).buf.iter().filter(|q| **q & 0xffffff == p).count() > 8;
        for perform in [false, true] {
            a.perform = perform;
            assert!(!has(&a, view::col::CYAN, "339_cursor") && has(&a, view::col::LOOP, "339_cursor"), "{l:?}, play mode {perform}");
        }
    }
}

/// One column of 16ths with these note lines, the cursor on the last row (rows 30 px apart from y 75).
fn one(notes: &str) -> App {
    let mut a = App::new(Song::from_text(&format!("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0 1\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n{notes}voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\nnote 5 60 80 6.25 0.3\npattern\nvoice\nrows 0\nnote 0 60 80 6.25 0\nvoice\nrows 0\n")).expect("a song"));
    a.go_to(Area::Pattern); a.cur_v = 0; a.set_row(15); a.signs = true;
    a
}
/// Whether something is drawn in the square of 3 px each way round (x, y).
fn at(c: &Canvas, x: f32, y: f32) -> bool { ((y * 2.0) as usize - 6..(y * 2.0) as usize + 6).any(|py| ((x * 2.0) as usize - 6..(x * 2.0) as usize + 6).any(|px| c.buf[py * c.w + px] != view::col::BG)) }

#[test]
fn a_length_shows_only_where_it_is_cut() {
    let row = |r: f32| 75.0 + 30.0 * r;
    let x = 179.0;                                               // column 1's length line
    // 4 rows long, the next note right there: nothing
    let c = draw(&one("note 0 60 80 25 0\nnote 4 62 80 75 0\n"), "326_length_touching");
    assert!((0..16).all(|r| !at(&c, x, row(r as f32))), "legato: no mark");
    // cut after two rows: a dot there, nothing where it starts nor at the next note
    let c = draw(&one("note 0 60 80 12.5 0\nnote 4 62 80 75 0\n"), "327_length_cut");
    assert_eq!((0..8).map(|r| at(&c, x, row(r as f32))).collect::<Vec<_>>(), [false, false, true, false, false, false, false, false]);
    let own = c.buf[(row(2.0) * 2.0) as usize * c.w + (x * 2.0) as usize];
    assert_eq!(own, 0xffe08a, "in the note's own colour, the 1's champagne, not the track's blue: {own:x}");
    // a hair short of the next note reads as touching it
    let c = draw(&one("note 0 60 80 24.5 0\nnote 4 62 80 75 0\n"), "328_length_hair");
    assert!((0..16).all(|r| !at(&c, x, row(r as f32))), "a hair: no mark");
    // into the next bar and cut there: MONO shows the end in that bar's cell only
    let mut a = one("note 12 60 80 37.5 0\n");
    a.song.patterns[1][0].notes.clear(); a.layout = Layout::Bars;
    let c = draw(&a, "329_length_next_bar");
    assert!((0..16).all(|r| !at(&c, x, row(r as f32))) && at(&c, x + 186.0, row(2.0)), "its end, two rows into bar 2");
}

#[test]
fn unchanged_velocities_and_octaves_are_left_out() {
    let c = draw(&one("note 0 60 80 25 0\nnote 4 62 80 25 0\nnote 8 62 40 25 0\nnote 12 74 40 25 0\n"), "330_unchanged");
    let row = |r: usize| { let y = 75.0 + 30.0 * r as f32; (at(&c, 191.5, y), at(&c, 220.0, y), at(&c, 241.5, y)) };
    assert_eq!([row(0), row(4), row(8), row(12)], [(true, true, true), (false, true, false), (true, true, false), (false, true, true)]);
}

#[test]
fn beats_are_on_the_leftmost_column_and_the_closest_one_by_the_cursor() {
    let mut a = one("");
    let row = |r: usize| 75.0 + 30.0 * r as f32;
    let col = |a: &App, x: f32| { let c = draw(a, "331_beats"); (0..16).filter(|r| at(&c, x, row(*r))).collect::<Vec<_>>() };
    a.set_row(4);
    assert_eq!(col(&a, 150.0), [0, 4, 8, 12], "column 1: its beats");
    assert_eq!(col(&a, 310.0), [5], "column 2: the 16th its late note is closest to");
    a.set_row(6);
    assert_eq!(col(&a, 150.0), [0, 4, 8, 12], "no dot follows the cursor there");
    a.cur_v = 1; a.set_row(8);
    assert_eq!(col(&a, 310.0), [5, 8], "and the beat the cursor is on");
    for (r, want) in [(9, vec![5, 8]), (10, vec![5, 8]), (11, vec![5, 12]), (15, vec![5, 12])] {
        a.set_row(r);
        assert_eq!(col(&a, 310.0), want, "row {r}: the closest beat, above or below, nothing by the cursor itself");
    }
}

#[test]
fn minimal_shows_the_sequence_and_the_pattern_alone() {
    let m = Mods::default();
    let mut a = one("note 0 60 80 25 0\n");
    let flip = |a: &mut App| { a.key_down(Key::F, m, false, 1.0); a.key_down(Key::H, m, false, 1.0); a.key_up(Key::H); a.key_up(Key::F); };
    // (what is under the pattern, left of it under the sequence, the header's words)
    let shown = |a: &App| { let c = draw(a, "332_minimal"); let any = |x0: usize, y0: usize, x1: usize, y1: usize| (y0 * 2..y1 * 2).any(|y| c.buf[y * c.w + x0 * 2..y * c.w + x1 * 2].iter().any(|p| *p != view::col::BG));
        [any(0, 566, 1280, 720), any(0, 330, 120, 560), any(150, 0, 1280, 44), any(150, 44, 310, 52), any(180, 60, 250, 90), any(30, 60, 110, 90)] };
    let song = a.song.clone();
    assert_eq!(shown(&a), [true, true, true, false, true, true]);
    flip(&mut a);
    assert!(a.minimal && !a.perform && a.song == song);
    for l in [Layout::Columns, Layout::Bars, Layout::Overview] { a.layout = l; let s = shown(&a); assert_eq!((s[0], s[1], s[2], s[3], s[5]), (false, false, false, false, true), "{l:?}: nothing over the columns"); }
    a.layout = Layout::Columns;
    let mut b = App::new(Song::demo());
    assert!(b.restore_session(&a.session_text(), 0.0, &|_| None) && b.minimal, "kept in the session");
    a.go_to(Area::Play);
    assert!(shown(&a)[0], "in the PLAY fields their line shows");
    a.go_to(Area::Tracks);
    assert!(shown(&a)[0], "other pages keep all of it");
    a.go_to(Area::Pattern);
    // the controller: RB held + R3
    use noteline_core::pad::Button;
    a.pad_down(Button::RB, 2.0); a.pad_down(Button::R3, 2.1); a.pad_up(Button::R3, 2.2); a.pad_up(Button::RB, 2.3);
    assert!(!a.minimal && !a.score && a.layout == Layout::Columns);
}

#[test]
fn minimal_has_the_sequence_as_dots_until_you_go_there() {
    let mut a = App::new(Song::demo());
    a.go_to(Area::Pattern); a.minimal = true;
    // the sequence's numbers (slot, pattern) and its "+" under the four slots; the dots' line
    let look = |a: &App, name: &str| { let c = draw(a, name); let any = |x0: usize, y0: usize, x1: usize, y1: usize| (y0 * 2..y1 * 2).any(|y| c.buf[y * c.w + x0 * 2..y * c.w + x1 * 2].iter().any(|p| *p != view::col::BG));
        (any(44, 64, 110, 152), any(20, 154, 110, 175), (0..4).all(|i| any(34, 72 + 22 * i, 41, 79 + 22 * i))) };
    assert_eq!(look(&a, "333_minimal_dots"), (false, false, true), "dots alone");
    a.go_to(Area::Sequence);
    let there = look(&a, "334_minimal_in_the_sequence");
    assert!(there.0 && there.1, "in it: the numbers and the +");
    a.go_to(Area::Play);
    assert_eq!(look(&a, "335_minimal_play_fields"), (false, false, true));
    a.go_to(Area::Pattern);
    assert_eq!(look(&a, "333_minimal_dots"), (false, false, true));
    a.minimal = false;
    let all = look(&a, "336_not_minimal");
    assert!(all.0 && all.1);
}

#[test]
fn the_sequences_dots_have_the_views_colour() {
    // nine views of one column each: the first seven in the degrees' colours, the others grey
    let mut a = App::new(Song::demo());
    a.go_to(Area::Pattern); a.minimal = true;
    a.song.views = (0..9).map(|i| vec![i % a.song.tracks.len()]).collect();
    a.seq_cur = 1;
    let dot = |a: &App, slot: usize, name: &str| { let c = draw(a, name); c.buf[(75 + 22 * slot) * 2 * c.w + 37 * 2] & 0xffffff };
    let mut seen = vec![];
    for v in 0..9 {
        a.view = v; a.cur_v = a.song.views[v][0];
        let (mine, other) = (dot(&a, 1, "337_minimal_view_dots"), dot(&a, 0, "337_minimal_view_dots"));
        assert_eq!(mine, other, "view {v}: every dot alike");
        seen.push(mine);
    }
    assert_eq!(seen, [0xffe08a, 0x35ddd0, 0x5af25a, 0xf25aa6, 0xff8f4a, 0x4a7dff, 0xb066ff, 0xbdbdbd, 0xbdbdbd]);
}

#[test]
fn a_column_looks_the_same_wherever_the_cursor_is() {
    // column 2: notes cut short, one nudged off the grid, a chord group with column 1
    let rows = "0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15";
    let v = |a: i32, b: i32| format!("voice\nrows {rows}\nnote 0 {a} 80 5 0\nnote 4 {b} 40 5 1\nnote 6 {a} 90 5 0\n");
    let t = format!("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0 1\ntrack 0 0 0\ntrack 0 0 1\npattern\n{}{}link 0 8\npattern\nvoice\nrows {rows}\nvoice\nrows {rows}\n", v(60, 64), v(67, 74));
    for (layout, signs, name) in [(Layout::Columns, true, "signs"), (Layout::Columns, false, "numbers"), (Layout::Overview, true, "harm")] {
        let shot = |slot: usize, col: usize| {
            let mut a = App::new(Song::from_text(&t).expect("the song")); a.go_to(Area::Pattern); a.layout = layout; a.signs = signs;
            a.seq_cur = slot; a.cur_v = col; a.set_row(15);
            let c = draw(&a, &format!("338_undimmed_{name}_{slot}{col}"));
            // the notes' rows, clear of the cursor's; both columns
            (62 * 2..290 * 2).flat_map(|y| (145 * 2..470 * 2).map(move |x| (x, y))).map(|(x, y)| c.buf[y * c.w + x]).collect::<Vec<_>>()
        };
        let on = shot(0, 1);
        assert!(on.iter().any(|p| p & 0xffffff != 0));
        assert!(on == shot(0, 0), "{name}: the cursor on column 1");
        if layout == Layout::Overview { assert!(on == shot(1, 1), "{name}: the cursor in bar 2"); }
    }
}

#[test]
fn the_play_locks_are_pale_ice_apart_from_the_beats_under_them() {
    for l in [Layout::Columns, Layout::Bars, Layout::Overview] {
        let mut a = one("note 0 60 80 5 0\n");
        a.layout = l; a.set_row(6);
        let ice = |a: &App| draw(a, &format!("340_locks_{l:?}")).buf.iter().filter(|q| **q & 0xffffff == view::col::PLAY_LOCK).count();
        assert_eq!(ice(&a), 0, "{l:?}: no lock");
        a.player.lock_start = Some((0, 4 * TK));
        let start = ice(&a);
        a.player.lock_end = Some((0, 8 * TK));
        assert!(start > 60 && ice(&a) > start + 60, "{l:?}: both on their beats, {start} then {}", ice(&a));
        // (the triangle still shows round the bracket)
        assert!(draw(&a, "340_locks").buf.iter().any(|q| *q & 0xffffff == view::col::LOOP), "{l:?}");
    }
}
