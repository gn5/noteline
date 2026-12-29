//! Bug hunt 13, area pattern_view: what the pattern screen draws. Fixed 2026-12-28.
use noteline_core::app::{Area, Layout};
use noteline_core::model::*;
use noteline_core::player::PlayMode;
use noteline_core::{view, App, Canvas};

fn draw(a: &App, now: f64, name: &str) -> Canvas {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, a, now);
    if !name.is_empty() {
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/h13_{name}.png"), c.to_png()).unwrap();
    }
    c
}
fn rows(n: usize) -> String { (0..n).map(|r| format!(" {r}")).collect() }
fn open(text: &str) -> App {
    let mut a = App::new(Song::from_text(text).unwrap_or_else(|| panic!("bad song\n{text}")));
    a.go_to(Area::Pattern); a.cur_v = 0; a.set_row(0);
    a
}
const HEAD: &str = "tracker 1\ntk 63000\nbpm 120\nloop -\n";
/// Whether anything is drawn within 3 px of (x, y).
fn at(c: &Canvas, x: f32, y: f32) -> bool { ((y * 2.0) as usize - 6..(y * 2.0) as usize + 6).any(|py| ((x * 2.0) as usize - 6..(x * 2.0) as usize + 6).any(|px| c.buf[py * c.w + px] != view::col::BG)) }

#[test]
fn a_note_cut_in_the_scores_other_half_has_its_dot() {
    // struck on row 4, ends at row 10 (6 rows), nothing after it until row 14
    let t = format!("{HEAD}seq 0\ntrack 0 0 0\npattern\nvoice\nrows{}\nnote 4 60 80 37.5 0\nnote 14 62 80 12.5 0\n", rows(16));
    let mut a = open(&t);
    a.signs = true;
    a.set_row(15);
    // without the score: a dot at row 10
    let c = draw(&a, 50.0, "half_off");
    assert!(at(&c, 179.0, 75.0 + 300.0), "the whole bar shows its end");
    a.score = true;
    let c = draw(&a, 50.0, "half_low");                         // rows 8 to 15 from y 75
    let low = at(&c, 179.0, 75.0 + 60.0);
    a.set_row(0);
    let c = draw(&a, 50.0, "half_up");
    let up = (0..9).any(|r| at(&c, 179.0, 75.0 + 30.0 * r as f32));
    assert!(low || up, "the note's end shows in neither half: it reads as lasting until row 14");
}

#[test]
fn a_note_cut_in_the_next_bar_has_its_dot_in_multi() {
    let t = format!("{HEAD}seq 0 1\ntrack 0 0 0\npattern\nvoice\nrows{0}\nnote 12 60 80 37.5 0\npattern\nvoice\nrows{0}\nnote 8 62 80 12.5 0\n", rows(16));
    let mut a = open(&t);
    a.signs = true;
    a.set_row(4);
    let first = (0..17).any(|r| at(&draw(&a, 50.0, ""), 179.0, 75.0 + 30.0 * r as f32));
    a.seq_cur = 1; a.set_row(15);
    let second = at(&draw(&a, 50.0, "next_bar"), 179.0, 75.0 + 60.0);
    assert!(first || second, "ends two rows into bar 2, six before the next note: no mark in either bar");
}

fn meters(shown: usize, pats: &[usize], extra: &str) -> String {
    let mut t = format!("{HEAD}shown {shown}\nseq{}\ntrack 0 0 0{extra}\n", rows(pats.len()));
    for b in pats { t += &format!("pattern meter {b}\nvoice\nrows{}\n", rows(b * 4)); }
    t
}

#[test]
fn mono_cells_in_other_meters_have_their_beats() {
    // two bars a cell: 4+4, then 4+3 (squeezed differently: its beats sit elsewhere than the first cell's)
    let a = { let mut a = open(&meters(2, &[4, 4, 4, 3], "")); a.layout = Layout::Bars; a };
    let c = draw(&a, 50.0, "mono_beats");
    let cell2 = (75..555).filter(|y| at(&c, 144.0 + 186.0, *y as f32)).count();
    assert!(cell2 > 20, "the second cell (4/4 + 3/4) draws no beats: {cell2}");
}

#[test]
fn mono_and_harm_stack_lines_sit_where_the_next_bar_starts() {
    // two bars a cell: 4+4 (the cursor's), then 2+4: its second bar starts after two beats
    let mut a = open(&meters(2, &[4, 4, 2, 4], ""));
    a.layout = Layout::Bars;
    let line = |a: &App, name: &str| { let c = draw(a, 50.0, name); (60..560usize).filter(|y| (0..40).all(|k| (0..2).any(|d| c.buf[(y * 2 + d) * c.w + (150 + 186 + 40 + k) * 2] == view::col::GUIDE))).collect::<Vec<_>>() };
    let from_first = line(&a, "stack_line_a");
    a.seq_cur = 2; a.set_row(0);
    let from_second = line(&a, "stack_line_b");
    assert_eq!(from_first, from_second, "the same cell's line moves with the cursor's cell");
}

#[test]
fn a_cc_curve_in_mono_doesnt_depend_on_the_cursors_bar() {
    let mut t = format!("{HEAD}seq 0 1\ntrack 0 0 0 cc 74\n");
    for b in [2, 4] { t += &format!("pattern meter {b}\nvoice\nrows{}\npoint 0 20 0\npoint {} 100 0\n", rows(b * 4), b * 4 - 1); }
    let mut a = open(&t);
    a.layout = Layout::Bars;
    // the curve's pixels in bar 2's cell, away from the points
    let ink = |a: &App, name: &str| { let c = draw(a, 50.0, name); (100..530usize).filter(|y| (184..300).any(|x| { let p = c.buf[y * 2 * c.w + (186 + x) * 2]; p == view::track_color(a, 0) })).count() };
    let away = ink(&a, "cc_mono_a");
    a.seq_cur = 1; a.set_row(0);
    let on = ink(&a, "cc_mono_b");
    assert!((away as i32 - on as i32).abs() < 20, "bar 2's curve: {away} rows high from bar 1, {on} from bar 2");
}

#[test]
fn harm_pins_of_two_columns_stay_apart() {
    // the one pin there is, by an octave where it turns up: in its own column, clear of the next one's degree and in its note's colour (2s and a 3: turquoise, green)
    let one = |a_next: i32, b_next: i32, name: &str| {
        let t = format!("{HEAD}seq 0\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows{0}\nnote 0 62 80 5 0\nnote 4 {a_next} 80 5 0\nvoice\nrows{0}\nnote 0 62 80 5 0\nnote 4 {b_next} 80 5 0\n", rows(16));
        let mut a = open(&t); a.signs = true; a.layout = Layout::Overview; a.set_row(12);
        let c = draw(&a, 50.0, name);
        // the 2's turquoise on that row, in column 1 (its x from 160) and column 2 (24 px on)
        [160, 184].map(|x0| (183 * 2..195 * 2).flat_map(|y| ((x0 + 12) * 2..(x0 + 20) * 2).map(move |x| (x, y)))
            .filter(|(x, y)| { let p = c.buf[y * c.w + x]; let (r, g, b) = (p >> 16 & 255, p >> 8 & 255, p & 255); g > 120 && b > 110 && g > b && r * 3 < g }).count() > 2)
    };
    assert_eq!(one(50, 64, "harm_pin_a"), [false, false], "an octave down, a degree up: none");
    assert_eq!(one(74, 62, "harm_pin_b"), [true, false], "column 1's octave up");
    assert_eq!(one(62, 74, "harm_pin_ab"), [false, true], "column 2's");
    assert_eq!(one(74, 74, "harm_pin_both"), [true, true]);
}

#[test]
fn beats_stay_readable_with_the_leftmost_column_muted() {
    let t = format!("{HEAD}seq 0\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows{0}\nvoice\nrows{0}\n", rows(16));
    let mut a = open(&t); a.cur_v = 1; a.set_row(2);
    let bright = |a: &App, n: &str| { let c = draw(a, 50.0, n); (190 * 2..200 * 2).flat_map(|y| (140 * 2..160 * 2).map(move |x| (x, y))).map(|(x, y)| c.buf[y * c.w + x] & 255).max().unwrap() };
    let on = bright(&a, "beats");
    a.song.tracks[0].mute = true;
    let off = bright(&a, "beats_muted");
    assert!(off * 10 > on * 7, "beat 2: {on} bright, with column 1 muted {off}");
}

#[test]
fn a_key_change_in_harm_hides_no_note() {
    // BARS 2: rows 15 px apart; a note on row 3, a key change on row 4
    let song = |fx: &str| format!("{HEAD}shown 2\nseq 0 0\ntrack 0 0 0\npattern\nvoice\nrows{}\nnote 3 60 80 5 0\nnote 4 60 80 5 0{fx}\n", rows(16));
    let ink = |fx: &str, name: &str| { let mut a = open(&song(fx)); a.layout = Layout::Overview; a.set_row(12); let c = draw(&a, 50.0, name);
        (113 * 2..127 * 2).flat_map(|y| (161 * 2..180 * 2).map(move |x| (x, y))).filter(|(x, y)| c.buf[y * c.w + x] >> 16 & 255 > 200 && c.buf[y * c.w + x] >> 8 & 255 < 130).count() };
    let (plain, key) = (ink("", "harm_key_off"), ink(&format!(" T {}", 3 * 32 + 1), "harm_key_on"));
    assert!(key * 2 > plain, "row 3's 1: {plain} red pixels, {key} under the key change's tag");
}

#[test]
fn a_muted_columns_bars_are_dimmed_whole_in_mono() {
    // the cursor in a 2/4 bar, a 4/4 bar beside it with notes on its first and its middle row
    let t = format!("{HEAD}seq 0 1\ntrack 0 0 0 mute\npattern meter 2\nvoice\nrows{}\npattern meter 4\nvoice\nrows{}\nnote 0 60 80 5 0\nnote 8 60 80 5 0\n", rows(8), rows(16));
    let mut a = open(&t); a.layout = Layout::Bars;
    let c = draw(&a, 50.0, "mono_muted");
    let red = |row: usize| (75 + 30 * row - 9..75 + 30 * row + 9).flat_map(|y| (186 + 212..186 + 230).map(move |x| (x, y))).map(|(x, y)| c.buf[y * 2 * c.w + x * 2] >> 16 & 255).max().unwrap();
    assert!(red(0).abs_diff(red(8)) < 30, "row 0 at {}, row 8 at {}", red(0), red(8));
}

struct Rng(u64);
impl Rng { fn n(&mut self, m: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % m.max(1) } }

/// Random songs (meters, ticks, tuplets, nudges, blanks, CC, tempo, drums, links, views, key fx), every layout and switch, stopped and
/// playing: no panic, and the same picture twice.
#[test]
fn random_songs_draw_in_every_view() {
    let n: u64 = std::env::var("SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
    let mut bad = vec![];
    for seed in 0..n {
        let r = std::panic::catch_unwind(|| {
            let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 77);
            let (pats, ticks) = (1 + r.n(4), 1 + r.n(9));
            let slots = 1 + r.n(9);
            let nt = 1 + r.n(9) as usize;
            let mut t = format!("{HEAD}meter {} {ticks}\nshown {}\ntranspose {}\nseq{}\n", 1 + r.n(7), 1 + r.n(4), r.n(49) as i32 - 24, (0..slots).map(|_| format!(" {}", r.n(pats))).collect::<String>());
            let kinds: Vec<u64> = (0..nt).map(|_| r.n(9)).collect();
            for (i, k) in kinds.iter().enumerate() { t += &format!("track {} {} {}{}\n", r.n(17), r.n(12), i % 16, match k { 0 => " cc 74", 1 => " cc 64", 2 => " tempo", 3 => " sound drums", _ => "" }); }
            if r.n(2) == 0 { for _ in 0..1 + r.n(3) { t += "view"; for _ in 0..1 + r.n(6) { t += &format!(" {}", 1 + r.n(nt as u64)); } t += "\n"; } }
            for _ in 0..pats {
                let b = 1 + r.n(7);
                t += &format!("pattern meter {b}\n");
                for k in &kinds {
                    let g = 4.0 / ticks as f64;
                    let mut rows: Vec<f64> = (0..b * ticks).map(|i| i as f64 * g).collect();
                    let sp = (r.n(3) == 0).then(|| (r.n(b) as f64 * 4.0, 2 + r.n(11)));
                    if let Some((a, n)) = sp { rows.retain(|x| *x < a || *x >= a + 4.0); rows.extend((0..n).map(|i| a + 4.0 * i as f64 / n as f64)); rows.sort_by(f64::total_cmp); }
                    t += "voice\nrows"; for x in &rows { t += &format!(" {x:.6}"); } t += "\n";
                    if let Some((a, n)) = sp { t += &format!("split {a} {} {n}\n", a + 4.0); }
                    if r.n(3) == 0 { let a = r.n(b * 4) as f64; t += &format!("link {a} {}\n", a + 1.0 + r.n(4) as f64); }
                    for x in &rows { if r.n(3) == 0 {
                        if *k < 3 { t += &format!("point {x:.6} {} {}\n", r.n(200), r.n(101)); }
                        else { let fx = match r.n(6) { 0 => format!(" T {}", r.n(12) * 32 + r.n(17)), 1 => " R 4 C 50 B 3".into(), _ => String::new() };
                            t += &format!("note {x:.6} {} {} {} {}{fx}\n", r.n(129) as i32 - 1, r.n(101), [0.5, 6.25, 25.0, 100.0, 300.0][r.n(5) as usize], [0.0, 0.0, 0.5, -0.5, -3.0, 3.0][r.n(6) as usize]); }
                    } }
                }
            }
            let mut a = open(&t);
            a.set_library("../target/test-songs/hunt13_pattern_view".into());
            for _ in 0..6 {
                a.seq_cur = r.n(a.song.seq.len() as u64) as usize;
                a.cur_v = r.n(nt as u64) as usize;
                a.go_to(Area::Pattern);
                a.set_row(r.n(a.voice(a.cur_v).rows.len() as u64) as usize);
                a.layout = Layout::ALL[r.n(3) as usize];
                if r.n(4) == 0 { a.show_drums(); }
                (a.seam, a.score, a.signs, a.names, a.paper, a.minimal) = (r.n(3) == 0, r.n(4) == 0, r.n(3) > 0, r.n(3) == 0, r.n(3) == 0, r.n(5) == 0);
                a.song.tracks[r.n(nt as u64) as usize].mute ^= r.n(4) == 0;
                if r.n(3) == 0 { a.player.lock_start = Some((r.n(slots) as usize, key(r.n(20) as f64))); a.player.lock_end = Some((r.n(slots) as usize, key(r.n(20) as f64 + 0.5))); }
                let mut now = 1.0;
                if r.n(2) == 0 {
                    let (s, c) = (a.seq_cur, a.cur_t);
                    let song = a.song.clone();
                    a.player.start(&song, s, c, PlayMode::BarStart, 0, now);
                    for _ in 0..30 { now += 0.05; a.player.schedule(&song, now); a.player.drain(now); }
                }
                let mut c = Canvas::new(view::W, view::H, 1.0);
                view::draw(&mut c, &a, now);
                let mut d = Canvas::new(view::W, view::H, 1.0);
                view::draw(&mut d, &a, now);
                assert!(c.buf == d.buf, "not the same twice");
                a.player.stop(now);
            }
        });
        if let Err(e) = r { bad.push((seed, e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())); }
    }
    assert!(bad.is_empty(), "{} of {n}: {:?}", bad.len(), &bad[..bad.len().min(6)]);
}
