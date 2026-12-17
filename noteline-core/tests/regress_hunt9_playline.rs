//! Bug hunt: TRANSPOSE, BARS shown, NOTE NAMES (the PLAY line's three newest fields). Probes, not regression tests.
mod scratch;
use noteline_core::app::{Area, Layout};
use noteline_core::model::*;
use noteline_core::player::{PlayMode, Player};
use noteline_core::{view, App, Canvas, Key, MidiEvent, Mods};

fn frame(app: &mut App, now: f64, name: &str) -> Canvas {
    let mut c = Canvas::new(view::W, view::H, 1.0);
    app.update(now);
    view::draw(&mut c, app, now);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    c
}

/// The MIDI note a name says ("Bbb4", "Fx3", "C-1").
fn pitch_of(name: &str) -> i32 {
    let l = "CDEFGAB".find(&name[..1]).unwrap();
    let nat = [0, 2, 4, 5, 7, 9, 11][l];
    let rest = &name[1..];
    let split = rest.find(|c: char| c.is_ascii_digit() || c == '-').unwrap();
    let acc = match &rest[..split] { "" => 0, "b" => -1, "bb" => -2, "#" => 1, "x" => 2, a => panic!("odd accidental {a} in {name}") };
    let oct: i32 = rest[split..].parse().unwrap();
    (oct + 1) * 12 + nat + acc
}

#[test]
fn spell_every_root_scale_degree() {
    let mut odd = vec![];
    #[allow(clippy::needless_range_loop)]
    for scale in 0..SCALES.len() {
        for root in 0..12 {
            for &d in SCALES[scale].1 {
                for base in [0, 48, 59, 60, 71, 115] {
                    let pitch = base + d + root;
                    if !(0..=127).contains(&pitch) { continue; }
                    let n = spell(pc_of(base + d), pitch, root, scale);
                    assert_eq!(pitch_of(&n), pitch, "{n}: root {root} scale {} degree {d}", SCALES[scale].0);
                    if base == 60 && (n.contains("bb") || n.contains('x')) { odd.push(format!("{} {} deg {}: {n}", ROOTS[root as usize], SCALES[scale].0, NAMES[d as usize])); }
                }
            }
        }
    }
    assert!(odd.is_empty(), "double accidentals ({}):\n{}", odd.len(), odd.join("\n"));
    // lydian's raised 4th is a sharp 4, not a flat 5
    assert_eq!(spell(6, 66, 0, 4), "F#4");
    assert_eq!(spell(6, 68, 2, 4), "G#4");
    assert_eq!(spell(6, 69, 3, 6), "A4");                  // Eb locrian's 5b: Bbb respelt
    assert_eq!(spell(3, 65, 2, 1), "F4");                  // D minor's 3b stays F
    assert_eq!(spell(9, 71, 2, 1), "B4");                  // D minor raised 6th
}

/// Several bars stacked: do the rows still sit on the dot line's times?
#[test]
fn stacked_rows_drift_off_their_times() {
    // 4/4, 4 ticks, four bars; the last bar has a triplet over its last beat in column 0
    let mut s = String::from("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0 1 2 3\nshown 4\ntrack 0 0 0\n");
    for k in 0..4 {
        s += "pattern\nvoice\n";
        if k == 3 { s += "rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13.3333 14.6667\nsplit 12 16 3\n"; } else { s += "rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n"; }
        s += "note 11 60 80 6.25 0\n";
    }
    let song = Song::from_text(&s).unwrap_or_else(|| panic!("{s}"));
    let mut app = App::new(song);
    app.go_to(Area::Pattern);
    app.layout = Layout::Columns;
    app.seq_cur = 3; app.set_row(0);
    assert_eq!(view::bars_on_screen(&app), 4);
    let (v, org) = view::shown(&app, 0);
    let ys = view::row_ys(&v).0;
    let geo = view::Geo::screen(&app);
    let mut worst = (0.0f32, 0usize);
    for (r, t) in v.rows.iter().enumerate() {
        let d = ys[r] - geo.time_y(*t);
        if d.abs() > worst.0.abs() { worst = (d, r); }
    }
    let r = worst.1;
    println!("worst drift {:.1} px at shown row {r} (slot {}, row {}), a 16th is {:.1} px", worst.0, org[r].0, org[r].1, geo.time_y(1.0) - geo.time_y(0.0));
    frame(&mut app, 1.0, "hunt9_playline_stacked_drift");
    // the same song without the triplet: no drift
    let plain = s.replace("rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13.3333 14.6667\nsplit 12 16 3\n", "rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n");
    let mut app2 = App::new(Song::from_text(&plain).unwrap());
    app2.go_to(Area::Pattern); app2.seq_cur = 3;
    let (v2, _) = view::shown(&app2, 0);
    let ys2 = view::row_ys(&v2).0;
    let d2 = v2.rows.iter().enumerate().map(|(r, t)| (ys2[r] - geo.time_y(*t)).abs()).fold(0.0f32, f32::max);
    println!("without the triplet: worst {d2:.2} px");
    assert!(worst.0.abs() < 4.0, "rows {:.1} px off their time on the dot line (a 16th is 7.5 px)", worst.0);
}

fn run(s: &Song, secs: f64) -> Vec<MidiEvent> {
    let mut p = Player::new();
    p.start(s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut out = vec![]; let mut now = 0.0;
    while now < secs { now += 0.001; p.schedule(s, now); out.extend(p.drain(now)); }
    out
}

/// A plain (MIDI) column put on the kit's channel plays the built-in kit, but the transpose moves it.
#[test]
fn a_midi_column_on_the_kits_channel_is_transposed() {
    let rows = (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ");
    let s = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntranspose 2\ntrack 9 0 9 sound drums\ntrack 9 0 9\npattern\nvoice\nrows {rows}\nnote 0 36 80 6.25 0\nvoice\nrows {rows}\nnote 4 38 80 6.25 0\n");
    let song = Song::from_text(&s).unwrap();
    let ons: Vec<(u8, u8)> = run(&song, 1.5).iter().filter(|e| e.is_on()).map(|e| (e.msg[0] & 15, e.msg[1])).collect();
    println!("{ons:?}");
    assert_eq!(ons, vec![(9, 36), (9, 38)], "both columns play the kit on channel 10: a snare transposed is another drum");
}

/// One drum rule, by the column's channel (2026-12-12): a General MIDI drum column (channel 10, no sound) is not
/// transposed either, and NOTES doesn't name it; a MIDI column on the kit's channel is a drum column (the drum grid, the
/// status line's drum names); a "drums" column on a channel a tuned sound plays is tuned.
#[test]
fn one_drum_rule() {
    let rows = (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ");
    let s = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntranspose 2\ntrack 0 0 9\ntrack 0 0 0\ntrack 0 0 1 sound drums\ntrack 0 0 1\ntrack 0 0 2 sound lead\ntrack 0 0 2 sound drums\npattern\nvoice\nrows {rows}\nnote 0 38 80 6.25 0\nvoice\nrows {rows}\nnote 0 60 80 6.25 0\n{}", format!("voice\nrows {rows}\n").repeat(4));
    let song = Song::from_text(&s).unwrap();
    let ons: Vec<(u8, u8)> = run(&song, 1.0).iter().filter(|e| e.is_on()).map(|e| (e.msg[0] & 15, e.msg[1])).collect();
    assert_eq!(ons, vec![(9, 38), (0, 62)], "channel 10's snare stays, the MIDI column moves");
    let tuned: Vec<bool> = (0..6).map(|i| song.tuned(i)).collect();
    assert_eq!(tuned, vec![false, true, false, false, true, true]);
    let kit: Vec<bool> = (0..6).map(|i| song.kit_col(i)).collect();
    assert_eq!(kit, vec![false, false, true, true, false, false], "the kit's channel's columns, and only those");
    let app = App::new(song);
    assert!(app.is_drum_col(3), "a MIDI column on the kit's channel plays drums");
    assert!(!app.is_drum_col(5), "a drums column on a channel the lead plays is tuned");
}

/// The status line's "sends": a note pushed past 127 by the transpose sends nothing, yet sent_pitch names one.
#[test]
fn sent_pitch_past_127() {
    let rows = (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ");
    let s = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntranspose 24\ntrack 0 11 0\npattern\nvoice\nrows {rows}\nnote 0 120 80 6.25 0\n");
    let mut app = App::new(Song::from_text(&s).unwrap());
    app.go_to(Area::Pattern); app.cur_v = 0; app.set_row(0);
    println!("sent_pitch {:?}", app.sent_pitch());
    frame(&mut app, 1.0, "hunt9_playline_sends_past_127");
    assert!(app.sent_pitch().is_none_or(|p| p <= 127), "status says it sends {:?}", app.sent_pitch());
}

/// NOTES on, the cursor on column 1's fx: column 2's names should stay.
#[test]
fn names_exception_is_only_the_cursors_column() {
    let rows = (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ");
    let s = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows {rows}\nnote 0 60 80 6.25 0 R 2\nvoice\nrows {rows}\nnote 0 64 80 6.25 0 R 3\nnote 4 67 80 6.25 0\n");
    let mut app = App::new(Song::from_text(&s).unwrap());
    app.go_to(Area::Pattern); app.cur_v = 0; app.set_row(0);
    app.names = true;
    let a = frame(&mut app, 1.0, "hunt9_playline_names_cursor_note");
    app.cur_fx = Some(0);
    let b = frame(&mut app, 1.0, "hunt9_playline_names_cursor_fx");
    // column 2 is at x 310..470; compare its area, rows of its notes
    let diff = (75..300).flat_map(|y| (310 + 83..470).map(move |x| (x, y))).filter(|&(x, y)| a.buf[y * a.w + x] != b.buf[y * b.w + x]).count();
    println!("pixels of column 2's names area that change: {diff}");
    assert_eq!(diff, 0, "column 2 dropped its names when the cursor went onto column 1's fx");
}

/// BARS: ←→ in the bars view with stacking: next bar is under, not right.
#[test]
fn bars_view_left_right_with_stacking() {
    let rows = (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ");
    let mut s = String::from("tracker 1\nbpm 120\nloop -\nseq 0 1 2 3 4 5 6 7\nshown 2\ntrack 0 0 0\n");
    for _ in 0..8 { s += &format!("pattern\nvoice\nrows {rows}\nnote 0 60 80 6.25 0\n"); }
    let mut app = App::new(Song::from_text(&s).unwrap());
    app.go_to(Area::Pattern);
    app.layout = Layout::Bars;
    app.seq_cur = 0; app.set_row(0);
    app.key_down(Key::Semicolon, Mods::default(), false, 1.0); app.key_up(Key::Semicolon);
    println!("→ from slot 0 in the bars view, two bars a cell: slot {}", app.view_slot());
    frame(&mut app, 1.5, "hunt9_playline_bars_lr");
}

/// One-slot songs with several bars shown: every layout draws without a panic.
#[test]
fn one_slot_song_every_layout() {
    for shown in 1..=4 {
        for meter in [1, 3, 4, 7] {
            for ticks in [1, 3, 4, 9] {
                let mut song = Song::from_text("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 0 cc 74\npattern\nvoice\nrows 0\nvoice\nrows 0\n").unwrap();
                song.bars_shown = shown;
                let mut app = App::new(song);
                app.set_meter(meter); app.set_ticks(ticks);
                app.go_to(Area::Pattern);
                for l in [Layout::Columns, Layout::Bars, Layout::Overview] {
                    app.layout = l;
                    for seam in [false, true] {
                        app.seam = seam;
                        let mut c = Canvas::new(view::W, view::H, 1.0);
                        app.update(1.0);
                        view::draw(&mut c, &app, 1.0);
                        for k in [Key::K, Key::K, Key::I, Key::L, Key::Semicolon, Key::J] { app.key_down(k, Mods::default(), false, 1.0); app.key_up(k); }
                        view::draw(&mut c, &app, 1.0);
                    }
                }
            }
        }
    }
}

/// Random keys with BARS 2–4, a transpose and NOTES on, drawn each key: any panic?
#[test]
fn fuzz_stacked_keys() {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    const KEYS: &[Key] = &[Key::Up, Key::Down, Key::Left, Key::Right, Key::Up, Key::Down, Key::K, Key::L, Key::J, Key::Semicolon, Key::K, Key::L,
        Key::X, Key::Z, Key::C, Key::V, Key::S, Key::B, Key::D, Key::F, Key::A, Key::I, Key::O, Key::G, Key::U, Key::P, Key::H,
        Key::Q, Key::W, Key::E, Key::R, Key::T, Key::Enter, Key::Escape, Key::Backspace, Key::Space,
        Key::Digit(0), Key::Digit(1), Key::Digit(2), Key::Digit(3), Key::Digit(5), Key::Digit(7)];
    const HOLD: &[Key] = &[Key::D, Key::X, Key::Z, Key::C, Key::S, Key::B, Key::V, Key::A, Key::F];
    let lib = scratch::scratch("hunt9_playline_lib");
    let mut fails = vec![];
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(6);
    for seed in 0..seeds {
        let r = catch_unwind(AssertUnwindSafe(|| {
            let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let mut rnd = move |m: u64| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (s >> 33) % m };
            let mut app = App::new(Song::demo());
            app.set_library(lib.clone());
            app.go_to(Area::Pattern);
            app.names = true;
            app.song.transpose = rnd(49) as i32 - 24;
            app.song.bars_shown = 2 + rnd(3) as u32;
            if rnd(2) == 0 { app.set_meter(1 + rnd(7) as u32); }
            if rnd(2) == 0 { app.set_ticks(1 + rnd(9) as u32); }
            let mut held: Vec<Key> = vec![];
            let mut now = 1.0;
            for _ in 0..400 {
                let c = rnd(100);
                if c < 8 { let h = HOLD[rnd(HOLD.len() as u64) as usize]; if !held.contains(&h) { held.push(h); app.key_down(h, Mods::default(), false, now); } }
                else if c < 16 && !held.is_empty() { let h = held.remove(rnd(held.len() as u64) as usize); app.key_up(h); }
                else if c < 19 { app.layout = [Layout::Columns, Layout::Bars, Layout::Overview, Layout::Drums][rnd(4) as usize]; }
                else if c < 21 { app.seam = !app.seam; }
                else if c < 23 { app.song.bars_shown = 1 + rnd(4) as u32; }
                else {
                    let k = KEYS[rnd(KEYS.len() as u64) as usize];
                    let m = Mods { shift: rnd(8) == 0, ..Mods::default() };
                    app.key_down(k, m, false, now); app.key_up(k);
                }
                now += 0.05; app.update(now);
                let mut cv = Canvas::new(view::W, view::H, 1.0);
                view::draw(&mut cv, &app, now);
            }
        }));
        if let Err(e) = r { fails.push((seed, e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())); }
    }
    assert!(fails.is_empty(), "{fails:?}");
}
