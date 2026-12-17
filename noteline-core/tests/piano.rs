//! Piano features (2026-11-24): the tempo column (holds, ramps, across bars, MIDI export), pedal columns (CC 64 / 66 / 67
//! step), the re-pedal fx, the rolled-chord fx, the crescendo / diminuendo over a selection.
use noteline_core::model::*;
use noteline_core::player::{Player, PlayMode};
use noteline_core::{App, Key, Mods, MidiEvent};

/// `tracks` = the track lines' tails (after "track 0 0 "), each pattern = its voices' lines split by "|".
fn song(tracks: &[&str], seq: &str, pats: &[&str]) -> Song {
    let mut s = format!("tracker 1\nbpm 120\nmeter 4 4\nloop -\nseq {seq}\n");
    for t in tracks { s += &format!("track 0 0 {t}\n"); }
    let rows = (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ");
    for p in pats {
        s += "pattern\n";
        for v in p.split('|') { s += &format!("voice\nrows {rows}\n{}\n", v.trim()); }
    }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song:\n{s}"))
}
fn run(s: &Song, secs: f64) -> Vec<MidiEvent> {
    let mut p = Player::new();
    p.start(s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut out = vec![]; let mut now = 0.0;
    while now < secs { now += 0.001; p.schedule(s, now); out.extend(p.drain(now)); }
    out
}
fn ons(ev: &[MidiEvent]) -> Vec<(f64, u8)> { ev.iter().filter(|e| e.is_on()).map(|e| (e.t, e.msg[1])).collect() }
fn ccs(ev: &[MidiEvent], cc: u8) -> Vec<(f64, u8)> { ev.iter().filter(|e| e.msg[0] & 0xF0 == 0xB0 && e.msg[1] == cc).map(|e| (e.t, e.msg[2])).collect() }
fn gaps(on: &[(f64, u8)]) -> Vec<f64> { on.windows(2).map(|w| w[1].0 - w[0].0).collect() }
const BEATS: &str = "note 0 60 80 6.25 0\nnote 4 60 80 6.25 0\nnote 8 60 80 6.25 0\nnote 12 60 80 6.25 0";

/// A tempo point holds: bar 2 at 60 bpm plays its beats twice as far apart as bar 1 at 120.
#[test]
fn a_tempo_point_holds_its_tempo() {
    let s = song(&["0", "1 tempo"], "0 1", &[&format!("{BEATS} | "), &format!("{BEATS} | point 0 60 0")]);
    let on = ons(&run(&s, 7.0));
    let g = gaps(&on);
    assert!((g[0] - 0.5).abs() < 0.003, "120 bpm: a beat is 0.5 s: {g:?}");
    assert!((g[3] - 0.5).abs() < 0.003, "the last beat of bar 1 still at 120: {g:?}");
    assert!((g[4] - 1.0).abs() < 0.003 && (g[5] - 1.0).abs() < 0.003, "bar 2 at 60 bpm: a beat is 1 s: {g:?}");
}

/// A ramp (smoothing 100) from 120 at bar 1's start to 60 at bar 2's start: the beats spread out a little more each
/// time (a ritardando), and bar 2 is at 60.
#[test]
fn a_ramp_is_a_ritardando_across_the_bar_line() {
    let s = song(&["0", "1 tempo"], "0 1", &[&format!("{BEATS} | point 0 120 100"), &format!("{BEATS} | point 0 60 0")]);
    let g = gaps(&ons(&run(&s, 8.0)));
    assert!(g[..4].windows(2).all(|w| w[1] > w[0] + 0.01), "each beat of bar 1 longer than the last: {g:?}");
    assert!(g[0] > 0.5 && g[3] < 1.0, "between 120 and 60 bpm: {g:?}");
    assert!((g[4] - 1.0).abs() < 0.003, "bar 2 at 60: {g:?}");
    // a ramp of 50 % holds first: bar 1's first two beats still at 120
    let s = song(&["0", "1 tempo"], "0 1", &[&format!("{BEATS} | point 0 120 50"), &format!("{BEATS} | point 0 60 0")]);
    let g = gaps(&ons(&run(&s, 8.0)));
    assert!((g[0] - 0.5).abs() < 0.003 && (g[1] - 0.5).abs() < 0.003 && g[2] > 0.52, "the ramp starts halfway: {g:?}");
}

/// A muted tempo column doesn't play; solo on another column doesn't silence it. The song text keeps the kind.
#[test]
fn tempo_column_mute_solo_and_text() {
    let s = song(&["0 solo", "1 tempo"], "0", &[&format!("{BEATS} | point 0 60 0")]);
    assert_eq!(s.tempo_col(), Some(1));
    assert!((gaps(&ons(&run(&s, 3.0)))[0] - 1.0).abs() < 0.003, "solo elsewhere: the tempo still plays");
    let s2 = song(&["0", "1 tempo mute"], "0", &[&format!("{BEATS} | point 0 60 0")]);
    assert_eq!(s2.tempo_col(), None);
    assert!((gaps(&ons(&run(&s2, 3.0)))[0] - 0.5).abs() < 0.003, "muted: the song's bpm");
    let back = Song::from_text(&s.to_text()).unwrap();
    assert!(back.tracks[1].is_tempo() && back == s, "the text round-trips");
}

/// Following a host (the plugin): the host's tempo rules, the tempo column doesn't play.
#[test]
fn a_host_start_ignores_the_tempo_column() {
    let s = song(&["0", "1 tempo"], "0", &[&format!("{BEATS} | point 0 60 0")]);
    let mut p = Player::new();
    p.start_at(&s, 0, 0.0, 0.0);
    let mut ev = vec![]; let mut now = 0.0;
    while now < 2.0 { now += 0.001; p.schedule(&s, now); ev.extend(p.drain(now)); }
    assert!((gaps(&ons(&ev))[0] - 0.5).abs() < 0.003);
}

/// The MIDI export writes the tempo changes and places notes by position (ticks), not by seconds.
#[test]
fn the_export_writes_tempo_changes() {
    let s = song(&["0", "1 tempo"], "0 1", &[&format!("{BEATS} | "), &format!("{BEATS} | point 0 60 0")]);
    let b = noteline_core::library::export_midi(&s);
    let tempos: Vec<u32> = b.windows(6).filter(|w| w[0] == 0xFF && w[1] == 0x51 && w[2] == 3).map(|w| (w[3] as u32) << 16 | (w[4] as u32) << 8 | w[5] as u32).collect();
    assert_eq!(tempos, vec![500_000, 1_000_000], "120 bpm, then 60 bpm");
}

/// A pedal column steps: each point goes out at its own time, nothing in between.
#[test]
fn a_pedal_column_steps() {
    let s = song(&["0", "0 cc 64"], "0", &[&format!("{BEATS} | point 0 127 100\npoint 4 0 100\npoint 5 127 100\npoint 10 64 0")]);
    let c = ccs(&run(&s, 2.0), 64);
    let want = [(0.05, 127), (0.55, 0), (0.675, 127), (1.3, 64)];
    assert_eq!(c.len(), want.len(), "{c:?}");
    for ((t, v), (wt, wv)) in c.iter().zip(want) { assert!((t - wt).abs() < 0.002 && *v == wv, "{c:?}"); }
    assert_eq!(s.track_name(1), "PED");
}

/// The re-pedal fx: the pedal lifts as the note starts and goes down again its ms later.
#[test]
fn re_pedal_lifts_and_presses() {
    let s = song(&["0"], "0", &["note 4 60 80 25 0 E 80"]);
    let ev = run(&s, 1.0);
    let on = ons(&ev)[0].0;
    let c = ccs(&ev, 64);
    assert_eq!(c.len(), 2, "{c:?}");
    assert!((c[0].0 - on).abs() < 1e-9 && c[0].1 == 0, "lifted with the note: {c:?}");
    assert!((c[1].0 - on - 0.08).abs() < 1e-9 && c[1].1 == 127, "down again 80 ms later: {c:?}");
    let lift = ev.iter().position(|e| e.msg[0] & 0xF0 == 0xB0).unwrap();
    assert!(ev.iter().position(|e| e.is_on()).unwrap() < lift, "the note first, then the lift");
}

/// A rolled chord: the chord group's notes start `ms` apart, low to high; below 0, high to low. Ends stay.
#[test]
fn a_rolled_chord_spreads_by_pitch() {
    let chord = |ms: i32| song(&["0", "1", "2"], "0", &[&format!("note 0 67 80 25 0 A {ms} | link 0 16\nnote 0 60 80 25 0 | link 0 16\nnote 0 64 80 25 0")]);
    let on = ons(&run(&chord(30), 1.0));
    let t0 = on.iter().map(|x| x.0).fold(f64::MAX, f64::min);
    let at = |p: u8| on.iter().find(|x| x.1 == p).unwrap().0 - t0;
    assert!(at(60).abs() < 1e-9 && (at(64) - 0.03).abs() < 1e-9 && (at(67) - 0.06).abs() < 1e-9, "{on:?}");
    let on = ons(&run(&chord(-30), 1.0));
    let at = |p: u8| on.iter().find(|x| x.1 == p).unwrap().0 - t0;
    assert!(at(67).abs() < 1e-9 && (at(64) - 0.03).abs() < 1e-9 && (at(60) - 0.06).abs() < 1e-9, "high to low: {on:?}");
    // every note still ends where it was written
    let ev = run(&chord(30), 1.0);
    let offs: Vec<f64> = ev.iter().filter(|e| e.is_note() && !e.is_on()).map(|e| e.t).collect();
    assert!(offs.iter().all(|t| (t - offs[0]).abs() < 1e-9), "{offs:?}");
}

/// F + velocity + ↑ on a selection: a crescendo (the first note stays, the last +10, between by time); ↓ back.
#[test]
fn f_velocity_arrows_make_a_hairpin() {
    let s = song(&["0"], "0", &["note 0 60 50 6.25 0\nnote 4 60 50 6.25 0\nnote 8 60 50 6.25 0\nnote 12 60 50 6.25 0"]);
    let mut a = App::new(s);
    a.cur_v = 0; a.set_row(0);
    a.pat_anchor = Some((0, 0)); a.set_row(12);
    let key = |a: &mut App, k: Key| { a.key_down(k, Mods::default(), false, 1.0); };
    key(&mut a, Key::X); key(&mut a, Key::F); key(&mut a, Key::L);  // velocity, F, ↑
    a.key_up(Key::L); a.key_up(Key::F); a.key_up(Key::X);
    let vels: Vec<i32> = a.voice(0).notes.values().map(|n| n.vel).collect();
    assert_eq!(vels, vec![50, 53, 57, 60], "a crescendo");
    // F first, then velocity: the same
    key(&mut a, Key::F); key(&mut a, Key::X); key(&mut a, Key::K); key(&mut a, Key::K);  // ↓ twice: a diminuendo
    a.key_up(Key::K); a.key_up(Key::X); a.key_up(Key::F);
    let vels: Vec<i32> = a.voice(0).notes.values().map(|n| n.vel).collect();
    assert_eq!(vels, vec![50, 47, 43, 40]);
    a.undo();
    assert_eq!(a.voice(0).notes.values().map(|n| n.vel).collect::<Vec<_>>(), vec![50, 53, 57, 60], "one undo step a hold");
}

/// The screen: a piano column with a rolled chord and a re-pedal, a pedal column, a tempo column ramping down.
#[test]
fn frame_piano_columns() {
    use noteline_core::{canvas::Canvas, view};
    let s = song(&["0", "1", "0 cc 64", "0 tempo"], "0 1",
        &["note 0 60 80 25 0 A 30 E 80\nnote 8 62 80 25 0 E 80\nlink 0 16 | link 0 16\nnote 0 64 80 25 0\nnote 8 65 80 25 0 | point 0 127 0\npoint 8 0 0\npoint 9 127 0\npoint 14 64 0 | point 0 120 0\npoint 8 120 100",
          " | | | point 0 80 0"]);
    let mut a = App::new(s);
    a.cur_v = 3; a.set_row(8);
    let mut c = Canvas::new(view::W, view::H, 2.0);
    a.update(1.0);
    view::draw(&mut c, &a, 1.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write("../target/frames/piano_columns.png", c.to_png()).unwrap();
}

fn save(a: &mut App, name: &str) {
    use noteline_core::{canvas::Canvas, view};
    let mut c = Canvas::new(view::W, view::H, 2.0);
    a.update(1.0);
    view::draw(&mut c, a, 1.0);                                // the help's debug asserts: every line fits
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
}

/// On SOUNDS over Pianoteq, F (pad: Y) tapped opens the help's piano page; tapped again it goes back. Elsewhere it doesn't.
#[test]
fn the_piano_guide_toggles_from_sounds_over_pianoteq() {
    use noteline_core::app::{Area, PIANO_PAGE};
    use noteline_core::pad::Button;
    let mut a = App::new(Song::piano_demo());
    a.shell.sound_on = true;
    a.shell.au_instruments = vec![("aumu:Pt9q:Mdrt".into(), "Pianoteq 9".into())];
    a.go_to(Area::Sounds);
    a.snd.inst = 0;
    assert!(a.pianoteq_here());
    save(&mut a, "piano_sounds_hint");
    a.key_down(Key::F, Mods::default(), false, 1.0); a.key_up(Key::F);
    assert!(a.help.open && a.help.page == PIANO_PAGE, "F opens the piano page");
    save(&mut a, "piano_help_page");
    a.key_down(Key::F, Mods::default(), false, 1.0); a.key_up(Key::F);
    assert!(!a.help.open && a.area() == Area::Sounds, "F again: back on SOUNDS");
    a.pad_down(Button::Y, 1.0); a.pad_up(Button::Y, 1.0);
    assert!(a.help.open && a.help.page == PIANO_PAGE, "pad: Y tapped");
    a.pad_down(Button::Y, 1.0); a.pad_up(Button::Y, 1.0);
    assert!(!a.help.open && a.area() == Area::Sounds);
    // not Pianoteq: nothing
    let mut b = App::new(Song::metal_demo());
    b.shell.sound_on = true;
    b.go_to(Area::Sounds);
    assert!(!b.pianoteq_here());
    b.key_down(Key::F, Mods::default(), false, 1.0); b.key_up(Key::F);
    assert!(!b.help.open);
}

/// The guide's controller recipe for a crescendo works: X held + D-pad selects, B and Y held + ↑.
#[test]
fn the_pad_crescendo_as_the_guide_says() {
    use noteline_core::pad::Button;
    let s = song(&["0"], "0", &["note 0 60 50 6.25 0\nnote 4 60 50 6.25 0\nnote 8 60 50 6.25 0\nnote 12 60 50 6.25 0"]);
    let mut a = App::new(s);
    a.cur_v = 0; a.set_row(0);
    a.pad_down(Button::X, 1.0);
    for _ in 0..12 { a.pad_down(Button::Down, 1.0); a.pad_up(Button::Down, 1.0); }
    a.pad_up(Button::X, 1.0);
    assert!(a.pat_anchor.is_some(), "a selection");
    a.pad_down(Button::B, 1.0); a.pad_down(Button::Y, 1.0);
    a.pad_down(Button::Up, 1.0); a.pad_up(Button::Up, 1.0);
    a.pad_up(Button::Y, 1.0); a.pad_up(Button::B, 1.0);
    let vels: Vec<i32> = a.voice(0).notes.values().map(|n| n.vel).collect();
    assert_eq!(vels, vec![50, 53, 57, 60], "a crescendo from the pad");
}
