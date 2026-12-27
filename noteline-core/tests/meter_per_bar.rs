//! A meter per bar (2026-12-18): each pattern has its own number of beats (a 3/4 bar, then a 5/4 one, as a
//! transcription changes meter), set on the PLAY line's meter field with ←→ (↑↓: every bar). It plays, saves, exports,
//! follows a host and is written in the score bar by bar, a time signature where it changes.

use noteline_core::app::{Area, Field};
use noteline_core::model::*;
use noteline_core::player::{PlayMode, Player};
use noteline_core::score::{layout, Score};
use noteline_core::{view, App, Canvas, Key, MidiEvent, Mods};

/// Three bars, 3/4, 5/4 and 4/4, a quarter note on each beat (the first of each bar its own pitch: 60, 62, 64).
fn song() -> Song {
    let mut t = String::from("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0 1 2\ntrack 0 0 0\n");
    for (b, first) in [(3, 60), (5, 62), (4, 64)] {
        t += &format!("pattern meter {b}\nvoice\nrows");
        for r in 0..4 * b { t += &format!(" {r}"); }
        t += "\n";
        for beat in 0..b { t += &format!("note {} {} 80 25 0\n", 4 * beat, if beat == 0 { first } else { 67 }); }
    }
    Song::from_text(&t).expect("a song")
}

fn ons(ev: &[MidiEvent], pitch: u8) -> Vec<f64> { ev.iter().filter(|e| e.is_on() && e.msg[1] == pitch).map(|e| e.t).collect() }

#[test]
fn each_bar_keeps_its_own_meter_in_song_text() {
    let s = song();
    assert_eq!((s.slot_beats(0), s.slot_beats(1), s.slot_beats(2)), (3, 5, 4));
    assert!(!s.one_meter());
    let text = s.to_text();
    assert!(text.contains("pattern meter 3\n") && text.contains("pattern meter 5\n") && text.contains("pattern\nvoice"), "4/4 is the song's: no word");
    assert_eq!(Song::from_text(&text).unwrap(), s);
    // the bars' starts, one after the other
    assert_eq!((s.slot_start(1), s.slot_start(2)), (key(12.0), key(32.0)));
    assert_eq!(s.route_tk(), key(48.0));
    // a new column gets each pattern's own length
    let mut s2 = s.clone();
    s2.add_track(0).unwrap();
    assert!(s2.patterns.iter().all(|p| p.iter().all(|v| v.end == p[0].end)));
}

#[test]
fn bars_play_one_after_the_other_each_its_own_length() {
    let s = song();
    let mut p = Player::default();
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 1.0);
    let (mut ev, mut now) = (vec![], 1.0);
    while now < 9.0 { now += 0.001; p.schedule(&s, now); ev.extend(p.drain(now)); }
    let (a, b, c) = (ons(&ev, 60), ons(&ev, 62), ons(&ev, 64));
    // 120 bpm: a beat half a second; 3 beats, then 5, then 4, then round again
    assert!((b[0] - a[0] - 1.5).abs() < 1e-6, "the 5/4 bar after three beats: {}", b[0] - a[0]);
    assert!((c[0] - a[0] - 4.0).abs() < 1e-6, "the 4/4 bar after eight");
    assert!((a[1] - a[0] - 6.0).abs() < 1e-6, "round again after twelve");
    assert_eq!(ons(&ev, 67).iter().filter(|t| **t < a[1]).count(), 2 + 4 + 3, "every beat of every bar");
}

#[test]
fn the_meter_field_sets_this_bar_with_left_right_and_every_bar_with_up_down() {
    let mut a = App::new(song());
    (a.seq_cur, a.last_slot) = (1, 1);
    a.go_to(Area::Play);
    for _ in 0..20 { if a.seq_field == Some(Field::Meter) { break; } tap(&mut a, Key::Semicolon); }
    assert_eq!(a.seq_field, Some(Field::Meter));
    hold(&mut a, Key::D, Key::J);                                // ← : this bar, 5 → 4
    assert_eq!((a.song.slot_beats(0), a.song.slot_beats(1), a.song.slot_beats(2)), (3, 4, 4));
    hold(&mut a, Key::D, Key::Semicolon);
    hold(&mut a, Key::D, Key::Semicolon);                        // → → : 6
    assert_eq!(a.song.slot_beats(1), 6);
    assert_eq!(a.song.patterns[1][0].notes.len(), 5, "the notes of 5/4 still there (the 6th beat empty)");
    hold(&mut a, Key::D, Key::K);                                // ↓ : every bar, 6 → 5
    assert!(a.song.one_meter() && a.song.beats_per_bar == 5);
    a.undo();
    assert_eq!((a.song.slot_beats(0), a.song.slot_beats(1), a.song.slot_beats(2)), (3, 6, 4), "undo: each its own again");
}

fn tap(a: &mut App, k: Key) { a.key_down(k, Mods::default(), false, 1.0); a.key_up(k); }
fn hold(a: &mut App, h: Key, k: Key) { a.key_down(h, Mods::default(), false, 1.0); tap(a, k); a.key_up(h); }

#[test]
fn the_midi_export_has_each_time_signature_and_every_note_in_place() {
    let smf = noteline_core::library::export_midi(&song());
    let sigs: Vec<u8> = smf.windows(4).filter(|w| w[..3] == [0xFF, 0x58, 0x04]).map(|w| w[3]).collect();
    assert_eq!(sigs, vec![3, 5, 4]);
    // the first notes' ticks (120 a 16th): bar 2 at 12 16ths, bar 3 at 32
    let mut t = 0u32; let mut i = 22;                            // past the header and the track's length
    let mut firsts = vec![];
    while i < smf.len() {
        let mut d = 0u32;
        loop { let b = smf[i]; i += 1; d = (d << 7) | (b & 0x7F) as u32; if b & 0x80 == 0 { break; } }
        t += d;
        match smf[i] {
            0xFF => { let len = smf[i + 2] as usize; i += 3 + len; }
            s if s & 0xF0 == 0x90 => { if smf[i + 2] > 0 && [60, 62, 64].contains(&smf[i + 1]) { firsts.push((smf[i + 1], t)); } i += 3; }
            s if s & 0xF0 == 0xC0 || s & 0xF0 == 0xD0 => i += 2,
            _ => i += 3,
        }
    }
    assert_eq!(firsts, vec![(60, 0), (62, 12 * 120), (64, 32 * 120)]);
}

#[test]
fn a_host_position_lands_in_the_right_bar() {
    let mut a = App::new(song());
    noteline_core::transport::host_start(&mut a, 9.0, 1.0);       // 3 + 5 beats: one beat into the 4/4 bar
    let (slot, t) = a.player.place(1.0).unwrap();
    assert_eq!(slot, 2);
    assert!((t - 4.0).abs() < 1e-9);
    noteline_core::transport::host_start(&mut a, 3.0, 2.0);       // the 5/4 bar's start
    assert_eq!(a.player.place(2.0).unwrap().0, 1);
}

#[test]
fn the_score_writes_each_bar_in_its_meter_and_a_time_signature_where_it_changes() {
    let s = song();
    let sc = Score::of(&s);
    let m: Vec<(u32, u32)> = sc.bars.iter().map(|b| (b.meter.num, b.meter.den)).collect();
    assert_eq!(m, vec![(3, 4), (5, 4), (4, 4)]);
    assert_eq!((0..3).map(|i| layout::time_change(&sc, i)).collect::<Vec<_>>(), vec![false, true, true]);
    // a 5/4 bar of quarters: five quarters, no rest
    let evs = &sc.bars[1].staves[0].layers[0].evs;
    assert_eq!(evs.iter().filter(|e| !e.rest && e.value == 2).count(), 5);
    // the screen: the columns over the score (BARS 2: the 3/4 and the 5/4 bar one under the other)
    let mut a = App::new(s);
    a.score = true;
    a.song.bars_shown = 2;
    let mut c = Canvas::new(view::W, view::H, 2.0);
    a.update(1.0);
    view::draw(&mut c, &a, 1.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write("../target/frames/278_meter_per_bar.png", c.to_png()).unwrap();
}
