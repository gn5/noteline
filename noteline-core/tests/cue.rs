//! CUE (2026-12-15): playback goes round one bar until a cue, then is at once on the loop's next one; with HOLD, what two
//! chords share rings through the jump. The cue is G, or a touch on a MIDI instrument picked or learnt on SETUP.
use noteline_core::{app::{Area, Field, Focus, Key, Mods}, cue::{Cue, Detector, Fed, Signal}, model::*, pad::Button, player::{MidiEvent, PlayMode}, setup::{device_key, Ear, Row, Setup}, App, Canvas};

/// The 2-5-1 demo without its drums (bars of 60 / 92 × 4 s = 2.609 s).
fn demo() -> App {
    let mut s = Song::two_five_one();
    for t in s.tracks.iter_mut().filter(|t| t.ch == 9) { t.mute = true; }
    let a = App::new(s);
    a.player.cue.set_on(true);
    a
}
/// Frames of 1/100 s from Space: `mid` at each, then what is due (times from the first note).
fn run(a: &mut App, secs: f64, mut mid: impl FnMut(&mut App, usize)) -> Vec<(f64, bool, u8)> {
    let mut out = vec![];
    let slot = a.seq_cur;
    a.player.start(&a.song, slot, 0, a.play_mode, 0, 0.0);
    for i in 0..(secs * 100.0) as usize {
        let now = i as f64 / 100.0;
        mid(a, i);
        a.update(now);
        for e in a.player.drain(now) { if e.is_note() { out.push((((e.t - 0.05) * 1000.0).round() / 1000.0, e.is_on(), e.msg[1])); } }
    }
    out
}
fn struck(ev: &[(f64, bool, u8)]) -> Vec<(f64, Vec<u8>)> {
    let mut v: Vec<(f64, Vec<u8>)> = vec![];
    for e in ev.iter().filter(|e| e.1) { match v.last_mut() { Some(l) if (l.0 - e.0).abs() < 0.002 => l.1.push(e.2), _ => v.push((e.0, vec![e.2])) } }
    for l in &mut v { l.1.sort(); }
    v
}
fn slot(a: &App, now: f64) -> usize { a.player.now_playing(now).unwrap().slot }

#[test]
fn a_bar_goes_round_until_the_cue() {
    let mut a = demo();
    // six passes of the first bar, no cue: never the second
    let mut seen = vec![];
    let ev = run(&mut a, 15.0, |a, i| if i > 10 { seen.push(slot(a, i as f64 / 100.0)) });
    assert!(seen.iter().all(|s| *s == 0));
    let s = struck(&ev);
    assert_eq!(s.len(), 6);
    assert!(s.iter().all(|x| x.1 == [38, 53, 57, 60, 64]), "{s:?}");
}

#[test]
fn a_cue_jumps_at_once_and_round_the_loop() {
    let mut a = demo();
    // in the middle of a bar, just before its end, on its first beat: where it comes
    let at = [100, 470, 480, 900];
    let mut seen = vec![];
    let ev = run(&mut a, 12.0, |a, i| {
        if at.contains(&i) { a.player.cue.fire(); }
        if at.iter().any(|c| i == c + 2) { seen.push(slot(a, i as f64 / 100.0)); }
    });
    assert_eq!(seen, [1, 2, 0, 1], "round: the last bar's next is the first");
    let s = struck(&ev);
    let when: Vec<f64> = s.iter().map(|x| x.0).collect();
    // each cue starts its bar then and there (the next 1/100 s), from its top: the passes count from it
    for c in at { assert!(when.iter().any(|w| (w + 0.05 - c as f64 / 100.0).abs() < 0.011), "a bar starts at {c}: {when:?}"); }
    assert_eq!(s[1].1, [31, 53, 57, 59, 64], "G13 under the cue");
    assert!((s[2].0 - s[1].0 - 2.609).abs() < 0.002, "then goes round itself, from the cue");
    // nothing is left on from the bar that was cut
    let mut on: Vec<u8> = vec![];
    for e in &ev { if e.1 { assert!(!on.contains(&e.2), "struck while on"); on.push(e.2); } else { on.retain(|p| *p != e.2); } }
    assert_eq!(on.len(), 5);
    assert_eq!(a.player.sent_notes().len(), 5);
    a.player.stop(12.0);
    assert_eq!(a.player.drain(13.0).iter().filter(|e| !e.is_on()).count(), 5);
}

#[test]
fn held_notes_ring_through_the_cue() {
    let mut a = demo();
    a.player.hold = true;
    // after one pass and a bit, then after three (HOLD has taken the note-offs on from pass to pass by then)
    let ev = run(&mut a, 16.0, |a, i| if [300, 1200].contains(&i) { a.player.cue.fire() });
    let s: Vec<Vec<u8>> = struck(&ev).into_iter().map(|x| x.1).collect();
    assert_eq!(s, [vec![38, 53, 57, 60, 64], vec![31, 59], vec![36, 52, 55, 62]], "only what changes is struck, and each bar's chord once");
    let off: Vec<(f64, u8)> = ev.iter().filter(|e| !e.1).map(|e| (e.0, e.2)).collect();
    assert!(off.iter().take(2).all(|o| (o.0 - 2.95).abs() < 0.02) && off.iter().skip(2).all(|o| (o.0 - 11.95).abs() < 0.02), "let go at the cue: {off:?}");
    let mut gone: Vec<u8> = off.iter().map(|o| o.1).collect();
    gone.sort();
    assert_eq!(gone, [31, 38, 53, 57, 60, 64]);
    assert_eq!(a.player.sent_notes().len(), 5);
}

#[test]
fn the_loop_is_the_one_selected() {
    let mut s = Song::two_five_one();
    s.seq = vec![0, 1, 2, 1, 0];
    s.fix_marks();
    s.loop_range = Some((1, 3));
    let walk = |a: &mut App, from: usize| {
        a.seq_cur = from;
        let locks = (a.player.lock_start, a.player.lock_end);
        a.player = noteline_core::player::Player::new();         // (each walk starts its clock again)
        (a.player.lock_start, a.player.lock_end) = locks;
        a.player.cue.set_on(true);
        let mut v = vec![];
        run(a, 5.0, |a, i| { if i % 100 == 99 { v.push(slot(a, i as f64 / 100.0)); a.player.cue.fire(); } });
        a.player.stop(5.0);
        v
    };
    let mut a = App::new(s);
    a.player.cue.set_on(true);
    for mode in [PlayMode::BarStart, PlayMode::LoopBar, PlayMode::LoopSeq, PlayMode::BeforeBar] {
        a.play_mode = mode;
        assert_eq!(walk(&mut a, 2), [1, 2, 3, 1, 2], "{mode:?}: the loop from its first bar, wherever the cursor is");
    }
    // play locks: the bars between them
    a.play_mode = PlayMode::Locks;
    a.player.lock_start = Some((2, 0)); a.player.lock_end = Some((4, 0));
    assert_eq!(a.cue_range(), (2, 3));
    assert_eq!(walk(&mut a, 0), [2, 3, 2, 3, 2]);
    // no loop: the section (the whole sequence here)
    a.play_mode = PlayMode::BarStart; a.song.loop_range = None;
    assert_eq!(walk(&mut a, 3), [0, 1, 2, 3, 4]);
}

#[test]
fn tempo_nudges_and_the_switch_while_playing() {
    // an early first note isn't lost by a cue, and is heard at once
    let mut a = demo();
    for c in 0..5 { let n = a.song.patterns[1][c].notes.get_mut(&0).unwrap(); n.off = -TK / 5; }
    let ev = run(&mut a, 3.0, |a, i| if i == 150 { a.player.cue.fire() });
    assert_eq!(struck(&ev)[1].1, [31, 53, 57, 59, 64]);
    // switched off while waiting: on it goes; on again: waits where it is
    let mut a = demo();
    let mut seen = vec![];
    run(&mut a, 16.0, |a, i| {
        if i == 300 { a.player.cue.set_on(false); }
        if i == 600 { a.player.cue.set_on(true); }
        if i > 10 { seen.push(slot(a, i as f64 / 100.0)); }
    });
    seen.dedup();
    assert_eq!(seen, [0, 1], "one bar on, then it waits there: {seen:?}");
    // a tempo column: the bar a cue starts plays at its own tempo
    let mut a = demo();
    a.song.add_track(a.song.tracks.len() - 1);
    let last = a.song.tracks.len() - 1;
    a.song.tracks[last].kind = TrackKind::Tempo;
    a.song.patterns[0][last].points.insert(0, Point { val: 120, smooth: 0 });
    a.song.patterns[1][last].points.insert(0, Point { val: 60, smooth: 0 });
    let ev = run(&mut a, 12.0, |a, i| if i == 300 { a.player.cue.fire() });
    let t: Vec<f64> = struck(&ev).iter().map(|x| x.0).collect();
    assert!((t[1] - t[0] - 2.0).abs() < 0.002 && (t[3] - t[2] - 4.0).abs() < 0.002, "{t:?}");
}

#[test]
fn a_cut_bar_leaves_nothing_behind() {
    // retriggers, bends, a rolled chord, a pedal down: cued at every moment, hold on and off, nothing hangs
    for hold in [false, true] {
        for at in (6..262).step_by(7) {
            let mut a = demo();
            a.player.hold = hold;
            a.song.add_track(a.song.tracks.len() - 1);
            let last = a.song.tracks.len() - 1;
            a.song.tracks[last].kind = TrackKind::Cc(64);
            a.song.patterns[0][last].points.insert(0, Point { val: 127, smooth: 0 });
            a.song.patterns[0][last].points.insert(key(12.0), Point { val: 0, smooth: 0 });
            let fx = |kind, val| vec![Fx { kind, val }];
            a.song.patterns[0][0].notes.get_mut(&0).unwrap().fx = fx(FxKind::Ret, 8);
            a.song.patterns[0][1].notes.get_mut(&0).unwrap().fx = fx(FxKind::Arp, 60);
            a.song.patterns[0][4].notes.get_mut(&0).unwrap().fx = fx(FxKind::Bnd, 3);
            let slot0 = a.seq_cur;
            a.player.start(&a.song, slot0, 0, PlayMode::BarStart, 0, 0.0);
            let mut all: Vec<MidiEvent> = vec![];
            for i in 0..500 {
                let now = i as f64 / 100.0;
                if i == at { a.player.cue.fire(); }
                a.update(now);
                all.extend(a.player.drain(now));
                if i == at + 12 {
                    let mut on: Vec<u8> = a.player.sent_notes().iter().map(|n| n.1).collect();
                    on.sort();
                    assert_eq!(on, [31, 53, 57, 59, 64], "hold {hold}, cue at {at}");
                    let last = |st: u8, d: Option<u8>| all.iter().rfind(|e| e.msg[0] == st && d.is_none_or(|d| e.msg[1] == d)).map(|e| (e.msg[1], e.msg[2]));
                    assert!(last(0xE1, None).is_none_or(|m| m == (0, 64)), "the bend is back, cue at {at}");
                    assert!(last(0xB0, Some(64)).is_none_or(|m| m.1 == 0), "the pedal is up, cue at {at}");
                }
            }
            for w in all.windows(2) { assert!(w[1].t >= w[0].t - 0.02, "in order"); }
        }
    }
}

#[test]
fn signals_count_once_a_touch_and_are_not_played() {
    let cue = Cue::default();
    let mut d = Detector::default();
    let bend = |v: i32| { let v = v + 8192; [0xE0, (v & 127) as u8, (v >> 7) as u8] };
    cue.listen(Signal::BendUp, 12);
    // off: the thumb plate bends as ever, no cue
    assert_eq!(d.feed(&cue, 0, true, &bend(4000)), Fed::Play);
    // switched on while it is down: it comes back as it went, then a new touch counts
    cue.set_on(true);
    assert_eq!(d.feed(&cue, 0, true, &bend(3000)), Fed::Play);
    assert_eq!(d.feed(&cue, 0, true, &bend(0)), Fed::Play);
    assert_eq!(cue.count(), 0);
    for v in [200, 900, 5000, 8191, 5000, 6000, 900, 100, 0] { assert_eq!(d.feed(&cue, 0, true, &bend(v)), Fed::Eat, "{v}"); }
    assert_eq!(cue.count(), 1, "one touch, one cue");
    // the other plate still bends; from it straight to the cue's, the wheel is put back to the centre
    assert_eq!(d.feed(&cue, 0, true, &bend(-4000)), Fed::Play);
    std::thread::sleep(std::time::Duration::from_millis(70));
    assert_eq!(d.feed(&cue, 0, true, &bend(5000)), Fed::Instead([0xE0, 0, 64]));
    assert_eq!(cue.count(), 2);
    assert_eq!(d.feed(&cue, 0, true, &[0x90, 60, 90]), Fed::Play, "notes play on");
    // a controller, only from the instrument picked
    cue.listen(Signal::Cc(65), 64);
    let mut other = Detector::default();
    assert_eq!(other.feed(&cue, 1, false, &[0xB0, 65, 127]), Fed::Play);
    assert_eq!(cue.count(), 2);
    for v in [10, 63, 64, 127, 40, 70, 20, 0] { d.feed(&cue, 0, true, &[0xB3, 65, v]); }
    assert_eq!(cue.count(), 3, "half way, and it has to come back well under to count again");
    // a note: its note-off goes the same way
    cue.listen(Signal::Note(36), 64);
    assert_eq!(d.feed(&cue, 0, true, &[0x90, 36, 5]), Fed::Eat);
    assert_eq!(d.feed(&cue, 0, true, &[0x80, 36, 0]), Fed::Eat);
    assert_eq!(d.feed(&cue, 0, true, &[0x90, 37, 5]), Fed::Play);
    // learning: the first thing clearly pressed, on whichever instrument; that touch is neither played nor a cue
    let n = cue.count();
    cue.learn(true);
    assert_eq!(d.feed(&cue, 4, true, &[0xB0, 2, 3]), Fed::Eat, "a controller at rest isn't it");
    assert!(cue.learnt().is_none());
    assert_eq!(d.feed(&cue, 4, true, &bend(6000)), Fed::Eat);
    assert_eq!(cue.learnt(), Some((Signal::BendUp, 4)));
    assert!(!cue.learning());
    cue.listen(Signal::BendUp, 12);
    assert_eq!(d.feed(&cue, 4, true, &bend(7000)), Fed::Eat);
    assert_eq!(d.feed(&cue, 4, true, &bend(0)), Fed::Eat);
    assert_eq!(cue.count(), n);
    for s in Signal::all() { assert_eq!(Signal::parse(&s.name()), Some(s)); cue.listen(s, 12); assert_eq!(cue.signal(), s); }
}

fn setup() -> Setup {
    let on = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut s = Setup { saved: vec![("in:Old_synth".into(), "off".into())], ..Setup::default() };
    let to = on(&["the cursor's column", "its own channel", "channel 1", "only the cue", "off"]);
    s.rows.push(Row::new("AUDIO", "out", "OUTPUT", on(&["Scarlett 2i2 USB"]), 0));
    s.rows.push(Row::new("AUDIO", "rate", "SAMPLE RATE", on(&["44100 Hz"]), 0));
    s.rows.push(Row::new("AUDIO", "buffer", "BUFFER", on(&["512 frames · 11.6 ms"]), 0));
    s.rows.push(Row::new("MIDI OUT", "midi_out", "OUT", on(&["Noteline (virtual port)"]), 0));
    s.rows.push(Row::new("MIDI OUT", "midi_offset", "OUT TIMING", on(&["on time"]), 0));
    for n in ["SL88 GRAND", "EWI-USB"] {
        s.rows.push(Row::new("INSTRUMENTS", device_key(n), n, to.clone(), 0));
        s.ears.push((device_key(n), Ear::default()));
    }
    s.rows.push(Row::new("CUE", "cue", "SIGNAL", Signal::all().iter().map(|s| s.name()).collect(), 1));
    s.rows.push(Row::new("CUE", "cue_touch", "TOUCH", on(&["light", "half way", "all the way"]), 0));
    s.rows.push(Row::new("CUE", "cue_from", "FROM", on(&["any instrument", "SL88 GRAND", "EWI-USB"]), 0));
    s.info = vec!["MIDI out: Noteline (virtual port)".into()];
    s
}

#[test]
fn setup_learns_the_cue_by_touch() {
    let mut a = App::new(Song::two_five_one());
    a.setup = Some(setup());
    a.go_to(Area::Setup);
    a.setup_row = 7;
    let m = Mods::default();
    // D tapped on SIGNAL: it waits; D again, ENTER, ESC or leaving the page: it doesn't
    a.key_down(Key::D, m, false, 1.0); a.key_up(Key::D);
    assert!(a.player.cue.learning());
    let names = vec!["SL88 GRAND".to_string(), "EWI-USB".to_string()];
    let mut d = Detector::default();
    a.setup.as_ref().unwrap().ears[0].1.heard(&[0x90, 61, 88]);
    let msg = [0xB0, 65, 127];
    a.setup.as_ref().unwrap().ears[1].1.heard(&msg);
    let mut c = Canvas::new(noteline_core::view::W, noteline_core::view::H, 2.0);
    view(&mut c, &a, "247_setup_learn");
    d.feed(&a.player.cue.clone(), 1, true, &msg);
    assert!(a.cue_learnt(&names));
    assert!(!a.cue_learnt(&names), "once");
    let s = a.setup.as_ref().unwrap();
    assert_eq!((s.value("cue"), s.value("cue_from"), s.changed), (Some("CC 65"), Some("EWI-USB"), true));
    assert!(s.to_text().contains("\nin:Old_synth off\n") && s.to_text().contains("\nin:EWI-USB the cursor's column\n"), "an instrument not plugged in keeps its choice");
    view(&mut c, &a, "248_setup_instruments");
    for k in [Key::D, Key::G, Key::Escape, Key::U] {
        a.go_to(Area::Setup);
        a.key_down(Key::D, m, false, 2.0); a.key_up(Key::D);
        assert!(a.player.cue.learning());
        a.key_down(k, m, false, 2.1); a.key_up(k);
        assert!(!a.player.cue.learning(), "{k:?}");
    }
    // D + arrows pick from the list, no learning
    a.go_to(Area::Setup); a.setup_row = 7;
    a.key_down(Key::D, m, false, 3.0); a.key_down(Key::L, m, false, 3.0); a.key_up(Key::L); a.key_up(Key::D);
    assert_eq!(a.setup.as_ref().unwrap().value("cue"), Some("CC 66"));
    assert!(!a.player.cue.learning());
}
fn view(c: &mut Canvas, a: &App, name: &str) {
    noteline_core::view::draw(c, a, 1.0);
    let _ = std::fs::create_dir_all("../target/frames");
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
}

#[test]
fn the_switch_and_the_cue_key() {
    let mut a = App::new(Song::two_five_one());
    let m = Mods::default();
    let fy = |a: &mut App| { a.key_down(Key::F, m, false, 0.0); a.key_down(Key::Y, m, false, 0.0); a.key_up(Key::Y); a.key_up(Key::F); };
    fy(&mut a);
    assert!(a.player.cue.on() && !a.player.hold, "F+Y: cue, Y alone: hold");
    let text = a.session_text();
    let mut b = App::new(Song::demo());
    assert!(b.restore_session(&text, 0.0, &|_| None) && b.player.cue.on(), "kept in the session");
    fy(&mut a);
    assert!(!a.player.cue.on());
    // the pad: LB held + L3, no undo, no link
    let before = a.song.clone();
    a.pad_down(Button::LB, 0.0); a.pad_down(Button::L3, 0.0); a.pad_up(Button::L3, 0.0); a.pad_up(Button::LB, 0.0);
    assert!(a.player.cue.on() && a.song == before);
    a.go_to(Area::Play);
    a.seq_field = Some(Field::Cue);
    for on in [false, true] { a.key_down(Key::D, m, false, 0.0); a.key_down(Key::L, m, false, 0.0); a.key_up(Key::L); a.key_up(Key::D); assert_eq!(a.player.cue.on(), on); }
    // G while it plays: the next bar, nothing latched; stopped: G hears the note as ever
    a.go_to(Area::Pattern);
    a.key_down(Key::Space, m, false, 1.0); a.key_up(Key::Space);
    let mut c = Canvas::new(noteline_core::view::W, noteline_core::view::H, 2.0);
    for i in 100..300 {
        let now = i as f64 / 100.0;
        if i == 200 { a.key_down(Key::G, m, false, now); a.key_up(Key::G); }
        a.update(now); a.player.drain(now);
    }
    assert_eq!((slot(&a, 3.0), a.player.latched.len(), a.focus), (1, 0, Focus::Pattern));
    noteline_core::view::draw(&mut c, &a, 3.0);
    std::fs::write("../target/frames/249_cue.png", c.to_png()).unwrap();
    a.key_down(Key::Space, m, false, 3.0); a.key_up(Key::Space);
    a.set_row(0);
    a.key_down(Key::G, m, false, 3.1); a.key_up(Key::G);
    assert!(!a.player.playing);
    assert!(!a.player.latched.is_empty(), "{:?} {:?} {} {}", a.focus, a.note_at(), a.view_slot(), a.cur_v);
}

#[test]
fn a_host_moves_the_run_itself() {
    let mut a = demo();
    a.player.start_at(&a.song, 0, 0.0, 0.0);
    assert!(!a.player.waits());
    for i in 0..300 { a.player.cue.fire(); a.update(i as f64 / 100.0); a.player.drain(i as f64 / 100.0); }
    assert_eq!(slot(&a, 2.9), 1, "the second bar in its time, cues or not");
}
