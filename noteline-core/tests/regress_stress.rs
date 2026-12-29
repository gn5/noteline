//! What the standard stress test (`stress_play.rs`) found on 2026-12-28, each on its own. Each test states what should happen.
use noteline_core::model::*;
use noteline_core::player::{Player, PlayMode};
use noteline_core::transport::{HostPos, Transport};
use noteline_core::{App, Key, MidiEvent, Mods};

const ROWS: &str = "rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15";
const D: f64 = 512.0 / 48000.0;
const HALF: f64 = 0.5 / 48000.0;
fn song(bpm: f64, tracks: &[&str], seq: &str, pats: &[&str]) -> Song {
    let mut s = format!("tracker 1\ntk 63000\nbpm {bpm}\nmeter 4 4\nseq {seq}\nloop -\n");
    for t in tracks { s += &format!("track 0 0 {t}\n"); }
    for p in pats { s += "pattern\n"; for v in p.split('|') { s += &format!("voice\n{ROWS}\n{}\n", v.trim().replace(';', "\n")); } }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song:\n{s}"))
}
fn go(p: &mut Player, s: &Song, now: &mut f64, to: f64) -> Vec<MidiEvent> {
    let mut out = vec![];
    while *now < to { *now += 0.003; p.schedule(s, *now); out.extend(p.drain(*now)); }
    out
}
fn ons(ev: &[MidiEvent]) -> Vec<f64> { ev.iter().filter(|e| e.is_on()).map(|e| e.t).collect() }
fn offs(ev: &[MidiEvent]) -> Vec<f64> { ev.iter().filter(|e| e.is_note() && !e.is_on()).map(|e| e.t).collect() }
/// Seconds from `a` bpm, `len` 16ths to `b` bpm in a straight line, to 16th `x`.
fn ramp_time(a: f64, b: f64, len: f64, x: f64) -> f64 { let k = (b - a) / len; 15.0 / k * ((a + k * x) / a).ln() }

/// The bpm halved under a note that sounds: it ends where it is written, a beat and more later than at the old tempo, and its
/// later hits come where they are written.
#[test]
fn a_sounding_note_follows_the_tempo() {
    for (fx, hits) in [("", vec![0.0]), (" R 4", vec![0.0, 4.0, 8.0, 12.0])] {
        let mut s = song(120.0, &["0"], "0 1", &[&format!("note 0 60 80 100 0{fx}"), ""]);
        let mut p = Player::new();
        let mut now = 0.0;
        p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
        let mut ev = go(&mut p, &s, &mut now, 0.501);          // about a beat: 4 of its 16 16ths
        s.bpm = 60.0;
        let c = now + 0.003 - ons(&ev)[0];                   // (from the next pass on)
        let is = |x: f64| if x * 0.125 <= c { x * 0.125 } else { c + (x - c / 0.125) * 0.25 };
        ev.extend(go(&mut p, &s, &mut now, 4.0));
        let on = ons(&ev);
        assert_eq!(on.len(), hits.len(), "struck at {on:?}");
        for (a, x) in on.iter().zip(&hits) { assert!((a - on[0] - is(*x)).abs() < 0.001, "struck at {on:?}, 16th {x} is at {:.3}", on[0] + is(*x)); }
        if fx.is_empty() { let off = offs(&ev)[0] - on[0]; assert!((off - is(16.0)).abs() < 0.001, "let go after {off:.3} s, written {:.3}", is(16.0)); }
    }
}

/// A host's tempo glides while the app is busy for 0.4 s: that is no jump, the note that sounds isn't cut.
#[test]
fn a_busy_app_in_a_hosts_ramp_cuts_nothing() {
    let mut app = App::new(song(100.0, &["0"], "0 1", &["note 0 60 80 200 0", ""]));
    let mut tr: Transport<()> = Transport::new();
    let bpm = |t: f64| 100.0 + 40.0 * t;
    let ppq = |t: f64| (100.0 * t + 20.0 * t * t) / 60.0;
    let mut ev = vec![];
    for b in 0..140 {
        let t0 = b as f64 * D;
        let h = HostPos { playing: true, ppq: Some(ppq(t0)), tempo: Some(bpm(t0)), cycle: None };
        if (40..78).contains(&b) {
            assert!(tr.goes_on(Some(&h), D), "taken for a jump at {t0:.3}");
            tr.skip(t0, t0 + D, HALF, 0.0, |_| Some(()));
        } else { tr.block(&mut app, t0, t0 + D, HALF, Some(&h), None, 0.0, |_| Some(())); }
        ev.extend(tr.here.iter().map(|e| e.0));
    }
    assert_eq!((ons(&ev).len(), offs(&ev)), (1, vec![]), "a two-bar note, 1.5 s into it");
}

/// The audio is gone for a second (another BUFFER on SETUP): the playhead waits where the sound stopped.
#[test]
fn the_playhead_waits_with_the_audio() {
    let mut app = App::new(song(120.0, &["0"], "0 1 0 1", &["note 0 60 80 5 0", "note 0 62 80 5 0"]));
    let mut tr: Transport<()> = Transport::new();
    app.toggle_play(0.0);
    let mut t0 = 0.0;
    for _ in 0..150 { tr.block(&mut app, t0, t0 + D, HALF, None, Some(0.03), 0.0, |_| Some(())); t0 += D; }
    let at = |a: &App, t: f64| { let s = a.player.now_playing(t).unwrap(); s.slot as f64 * 16.0 + s.x };
    let was = at(&app, t0);
    for i in 1..100 { let x = at(&app, t0 + i as f64 * 0.01); assert!(x >= was - 1e-6 && x < was + 1.0, "{i}0 ms into the wait: 16th {x:.2}, the sound stopped at {was:.2}"); }
}

/// MIDI OUT TIMING below 0 hands out ahead what plays here too: ENTER on the key whose note is about to sound (or to stop) comes
/// after it, and sounds until it is let go.
#[test]
fn enter_over_a_note_handed_out_ahead_sounds() {
    for press in 0..40 {
        let line: Vec<String> = (0..16).map(|k| format!("note {k} 60 80 3 0")).collect();
        let mut app = App::new(song(120.0, &["0"], "0", &[&line.join(";")]));
        let mut tr: Transport<()> = Transport::new();
        app.toggle_play(0.0);
        let (mut t0, mut on, mut id) = (0.0, 0i32, vec![]);
        for b in 0..120 {
            tr.block(&mut app, t0, t0 + D / 4.0, HALF, None, Some(0.03), 0.01, |_| Some(()));
            for (e, _) in tr.here.iter().filter(|e| e.0.is_note()) {
                on += if e.is_on() { 1 } else { -1 };
                assert!((0..=1).contains(&on), "press {press}: {e:?} with {on} on");
            }
            if b == 60 + press {
                app.key_down(Key::G, Mods::default(), false, t0 + D / 4.0); app.key_up(Key::G);
                id = app.player.latch_ids();
                // the song's notes out of the way: what is on from here is ENTER's
                for v in app.song.patterns[0].iter_mut() { v.notes.clear(); }
            }
            t0 += D / 4.0;
        }
        assert!(!id.is_empty() && on == 1, "press {press}: ENTER's note was cut");
    }
}

/// A steep ramp (60 to 240 bpm in a bar), from its start and entered in the middle: every 16th where the ramp puts it.
#[test]
fn a_steep_ramp_is_exact_from_anywhere() {
    let line: Vec<String> = (0..16).map(|k| format!("note {k} 60 80 1 0")).collect();
    let s = song(60.0, &["0", "1 tempo"], "0 1", &[&format!("{} | point 0 60 100", line.join(";")), "| point 0 240 0"]);
    for from in [0usize, 6] {
        let mut p = Player::new();
        let mut now = 0.0;
        p.start_at_with(&s, 0, from as f64, 0.0, true);
        let on = ons(&go(&mut p, &s, &mut now, 2.0));
        for (i, t) in on.iter().take(16 - from).enumerate() {
            let is = ramp_time(60.0, 240.0, 16.0, (from + i) as f64) - ramp_time(60.0, 240.0, 16.0, from as f64);
            assert!((t - on[0] - is).abs() < 0.0002, "from 16th {from}: 16th {} at {:.4}, the ramp puts it at {is:.4}", from + i, t - on[0]);
        }
        assert!(on.len() >= 16 - from, "{} struck", on.len());
    }
}

/// A host slows down while the app is busy: the run is put back a hair, over a note that went out already, and the tempo changes
/// again before it gets there: that note isn't struck a second time.
#[test]
fn put_back_twice_strikes_once() {
    let mut s = song(120.0, &["0"], "0 1", &["note 0 60 80 5 0; note 4 62 80 5 0; note 8 64 80 5 0", ""]);
    let mut p = Player::new();
    let mut now = 0.0;
    p.start_at_with(&s, 0, 0.0, 0.0, false);
    let mut ev = go(&mut p, &s, &mut now, 0.502);              // the note on beat 2 (0.5 s) just went out
    s.bpm = 110.0;
    p.steer(&s, now, -0.1);
    s.bpm = 105.0;
    ev.extend(go(&mut p, &s, &mut now, 3.0));
    let on: Vec<u8> = ev.iter().filter(|e| e.is_on()).map(|e| e.msg[1]).collect();
    assert_eq!(on, [60, 62, 64]);
}
