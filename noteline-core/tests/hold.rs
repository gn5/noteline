//! HOLD (2026-12-15): a chord held to the end of its loop rings on when the loop comes round, no note-off, no note-on;
//! whatever changes is struck as before.
use noteline_core::{app::{Area, Field, Key, Mods}, model::*, pad::Button, player::PlayMode, view, App, Canvas};

/// A bar: each column's notes (row, midi, length %).
type Bar = &'static [&'static [(u32, i32, f64)]];
/// A song of one bar a slot, every column on channel 1.
fn song(bars: &[Bar]) -> Song {
    let mut t = String::from("tracker 1\ntk 63000\nbpm 120\nloop -\nseq");
    for i in 0..bars.len() { t += &format!(" {i}"); }
    t += "\n";
    for _ in 0..bars[0].len() { t += "track 0 0 0\n"; }
    for bar in bars {
        t += "pattern\n";
        for v in *bar {
            t += "voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";
            for (r, m, l) in *v { t += &format!("note {r} {m} 80 {l} 0\n"); }
        }
    }
    Song::from_text(&t).expect("the song")
}
/// Plays for `secs` (frames of 1/60 s, `mid` called once a frame): the note messages as (time from the start, on, pitch).
fn run(app: &mut App, secs: f64, mut mid: impl FnMut(&mut App, f64)) -> Vec<(f64, bool, u8)> {
    let mut out = vec![];
    app.player.start(&app.song, 0, 0, app.play_mode, 0, 0.0);
    let mut now = 0.0;
    while now < secs {
        mid(app, now);
        app.update(now);
        for e in app.player.drain(now) { if e.is_note() { out.push((e.t - 0.05, e.is_on(), e.msg[1])); } }
        now += 1.0 / 60.0;
    }
    out
}
fn looped(s: Song, hold: bool) -> App { let mut a = App::new(s); a.play_mode = PlayMode::LoopBar; a.player.hold = hold; a }
fn ons(ev: &[(f64, bool, u8)], p: u8) -> Vec<f64> { ev.iter().filter(|e| e.1 && e.2 == p).map(|e| (e.0 * 1000.0).round() / 1000.0).collect() }
fn offs(ev: &[(f64, bool, u8)], p: u8) -> Vec<f64> { ev.iter().filter(|e| !e.1 && e.2 == p).map(|e| (e.0 * 1000.0).round() / 1000.0).collect() }

const CHORD: Bar = &[&[(0, 60, 100.0)], &[(0, 64, 100.0)], &[(0, 67, 100.0)]];

#[test]
fn a_chord_looped_rings_on() {
    let ev = run(&mut looped(song(&[CHORD]), false), 9.0, |_, _| {});
    assert_eq!(ons(&ev, 60), [0.0, 2.0, 4.0, 6.0, 8.0], "off: struck each time round");
    let mut a = looped(song(&[CHORD]), true);
    let ev = run(&mut a, 9.0, |_, _| {});
    assert_eq!(ev.len(), 3, "struck once, nothing else: {ev:?}");
    assert!(ev.iter().all(|e| e.1));
    assert_eq!(a.player.sent_notes().len(), 3);
    assert!(a.player.sounding.iter().any(|s| s.midi == 60 && s.t0 < 9.0 && s.t1 > 9.0), "shown as sounding");
    a.player.stop(9.0);
    let end = a.player.drain(9.5);
    assert_eq!(end.iter().filter(|e| e.is_note() && !e.is_on()).count(), 3, "Space lets it go");
    assert!(a.player.sent_notes().is_empty());
}

#[test]
fn what_is_not_the_same_held_note_is_struck() {
    // a pulse: its last note touches the first of the next pass, all struck
    const PULSE: Bar = &[&[(0, 48, 25.0), (4, 48, 25.0), (8, 48, 25.0), (12, 48, 25.0)]];
    let ev = run(&mut looped(song(&[PULSE]), true), 3.9, |_, _| {});
    assert_eq!(ons(&ev, 48), [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5]);
    // one that stops before the end
    let ev = run(&mut looped(song(&[&[&[(0, 60, 90.0)]]]), true), 3.9, |_, _| {});
    assert_eq!((ons(&ev, 60), offs(&ev, 60)), (vec![0.0, 2.0], vec![1.8, 3.8]));
    // a retrigger, a bend: their strikes are the point
    for fx in [Fx { kind: FxKind::Ret, val: 4 }, Fx { kind: FxKind::Bnd, val: 2 }] {
        let mut s = song(&[&[&[(0, 60, 100.0)]]]);
        s.patterns[0][0].notes.get_mut(&0).unwrap().fx.push(fx);
        let ev = run(&mut looped(s, true), 3.9, |_, _| {});
        assert!(ons(&ev, 60).contains(&2.0), "{ev:?}");
    }
    // drums
    let mut s = song(&[&[&[(0, 36, 100.0)]]]);
    s.tracks[0].ch = 9;
    assert_eq!(ons(&run(&mut looped(s, true), 3.9, |_, _| {}), 36), [0.0, 2.0]);
}

/// Changes: the same chord again rings on over the barline, the notes a chord shares with the next one too, the others move.
#[test]
fn common_tones_ring_through_the_changes() {
    let am: Bar = &[&[(0, 60, 100.0)], &[(0, 64, 100.0)], &[(0, 69, 100.0)]];
    let mut a = App::new(song(&[CHORD, CHORD, am]));
    a.player.hold = true;
    let ev = run(&mut a, 11.9, |_, _| {});                     // two times round
    assert_eq!((ons(&ev, 60), ons(&ev, 64)), (vec![0.0], vec![0.0]));
    assert_eq!((ons(&ev, 67), offs(&ev, 67)), (vec![0.0, 6.0], vec![4.0, 10.0]));
    assert_eq!((ons(&ev, 69), offs(&ev, 69)), (vec![4.0, 10.0], vec![6.0]));
}

/// A note starting in the bar and lasting a whole one, a note of two bars in a one-bar loop, a loop by the locks.
#[test]
fn any_place_in_the_loop() {
    let ev = run(&mut looped(song(&[&[&[(6, 60, 100.0)], &[(0, 72, 200.0)]]]), true), 7.9, |_, _| {});
    assert_eq!((ons(&ev, 60), ons(&ev, 72)), (vec![0.75], vec![0.0]));
    assert!(offs(&ev, 60).is_empty() && offs(&ev, 72).is_empty());
    let mut a = App::new(song(&[&[&[(4, 60, 100.0)]]]));
    a.player.hold = true;
    (a.player.lock_start, a.player.lock_end, a.play_mode) = (Some((0, 4 * TK)), Some((0, 10 * TK)), PlayMode::Locks);
    let ev = run(&mut a, 5.0, |_, _| {});
    assert_eq!(ev.len(), 1, "{ev:?}");
}

/// While it rings: a tempo change (no gap), an edit, a mute, the switch itself.
#[test]
fn changes_while_it_rings() {
    for bpm in [70.0, 190.0, 121.0] {
        let ev = run(&mut looped(song(&[CHORD]), true), 12.0, |a, t| if t > 2.9 { a.song.bpm = bpm });
        assert_eq!(ev.len(), 3, "{bpm}: {ev:?}");
        // right in the window where the next pass is struck already
        let ev = run(&mut looped(song(&[CHORD]), true), 12.0, |a, t| if t > 3.95 { a.song.bpm = bpm });
        assert_eq!(ev.len(), 3, "{bpm}, late: {ev:?}");
    }
    let ev = run(&mut looped(song(&[CHORD]), true), 7.9, |a, t| if t > 3.0 { a.song.patterns[0][1].notes.get_mut(&0).unwrap().midi = 63 });
    assert_eq!((ons(&ev, 60), offs(&ev, 64), ons(&ev, 63)), (vec![0.0], vec![4.0], vec![4.0]), "only the note that moved");
    let ev = run(&mut looped(song(&[CHORD]), true), 7.9, |a, t| if t > 3.0 { a.song.tracks[0].mute = true });
    assert_eq!((offs(&ev, 60), offs(&ev, 64)), (vec![4.0], vec![]));
    let ev = run(&mut looped(song(&[CHORD]), false), 9.9, |a, t| a.player.hold = t > 3.0 && t < 7.0);
    assert_eq!(ons(&ev, 60), [0.0, 2.0, 8.0], "on: from the next time round; off: the same");
}

/// Two columns on one key: both ring on, and both let go.
#[test]
fn two_columns_on_one_key() {
    let mut a = looped(song(&[&[&[(0, 60, 100.0)], &[(0, 60, 100.0)]]]), true);
    run(&mut a, 7.0, |_, _| {});
    assert_eq!(a.player.sent_notes(), &[(0, 60)]);
    a.player.hold = false;
    for i in 0..120 { a.song.patterns[0][0].notes.clear(); a.song.patterns[0][1].notes.clear(); let t = 7.0 + i as f64 / 60.0; a.update(t); a.player.drain(t); }
    assert!(a.player.sent_notes().is_empty(), "{:?}", a.player.sent_notes());
}

#[test]
fn the_switch() {
    let mut a = App::new(song(&[CHORD]));
    let key = |a: &mut App, k| { a.key_down(k, Mods::default(), false, 1.0); a.key_up(k); };
    key(&mut a, Key::Y);
    assert!(a.player.hold && a.ms_msg.is_some());
    key(&mut a, Key::Y);
    assert!(!a.player.hold);
    let before = a.undo_len();
    for b in [Button::Y, Button::L3] { a.pad_down(b, 2.0); }
    for b in [Button::L3, Button::Y] { a.pad_up(b, 2.1); }
    assert!(a.player.hold && a.fx_map.is_none(), "Y + L3, no kinds map");
    assert_eq!(a.undo_len(), before, "no undo");
    let text = a.session_text();
    let mut b = App::new(Song::demo());
    assert!(b.restore_session(&text, 0.0, &|_| None) && b.player.hold, "kept with the session");
    a.go_to(Area::Play);
    a.seq_field = Some(Field::Hold);
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, &a, 3.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write("../target/frames/246_hold.png", c.to_png()).unwrap();
}
