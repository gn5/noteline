//! Bug hunt 14, input: from a key, a pad button or an instrument to the sound and the screen (fake clocks, counts).

use noteline_core::app::Focus;
use noteline_core::model::*;
use noteline_core::player::MidiEvent;
use noteline_core::transport::{OutQueue, Transport};
use noteline_core::{App, Key, Mods};

const M: Mods = Mods { shift: false, alt: false, cmd: false };

fn app() -> App {
    let mut s = Song::showcase();
    s.bpm = 120.0;
    let mut a = App::new(s);
    a.focus = Focus::Pattern;
    a
}
/// The first note-on, and the last note-off, out of 1 ms blocks starting at `t`.
fn first(a: &mut App, t: f64, on: bool) -> Option<f64> {
    let mut tr: Transport<()> = Transport::new();
    for i in 0..60 {
        let t0 = t + i as f64 * 0.001;
        tr.block(a, t0, t0 + 0.001, 1e-5, None, Some(0.004), 0.0, |_| None);
        if let Some(e) = tr.out.iter().find(|e| e.is_note() && e.is_on() == on) { return Some(e.t); }
    }
    None
}

/// ENTER, play mode's A / B, a test note: struck when the key goes down (it was always 5 ms later, its end 4 ms).
#[test]
fn a_key_strikes_at_once() {
    let mut a = app();
    let t = 10.0;
    let n = Note::new(0, 4, 4.0, 100);
    a.player.latch(&a.song.clone(), 0, &n, 0, None, t);
    let at = first(&mut a, t, true).expect("a note-on");
    println!("strike: {:.1} ms after the key", (at - t) * 1e3);
    let t2 = 11.0;
    a.player.release_latched(t2);
    let off = first(&mut a, t2, false).expect("a note-off");
    println!("let go: {:.1} ms after the key", (off - t2) * 1e3);
    assert!(at - t < 0.0015 && off - t2 < 0.0015, "strike {} ms, end {} ms late", (at - t) * 1e3, (off - t2) * 1e3);
}

/// A key played through while the song goes to a port (messages are handed over 10 ms ahead): it isn't held back until
/// after what was handed over, on other channels.
#[test]
fn a_live_key_does_not_wait_behind_playback() {
    let mut q = OutQueue::default();
    let (now, ahead) = (5.0, 0.010);
    q.push(MidiEvent::on(now + 0.0099, 0, 40, 100));
    q.take(now, 0.0, ahead, |_, _| {});
    q.push(MidiEvent::on(now + 0.001, 1, 60, 100));            // a key on channel 2, a millisecond later
    let mut at = None;
    q.take(now + 0.001, 0.0, ahead, |t, _| at = Some(t));
    let late = at.unwrap() - (now + 0.001);
    println!("live key stamped {:.1} ms late", late * 1e3);
    assert!(late < 0.0005, "{} ms", late * 1e3);
}

/// V held a while, then let go: the cursor shines from then on.
#[test]
fn the_cursor_shines_from_the_key_up() {
    let mut a = app();
    a.key_down(Key::V, M, false, 1.0);
    a.key_up_at(Key::V, 2.7);
    let h = a.halo_at.expect("a halo");
    println!("halo is {:.2} s old as it starts", 2.7 - h);
    assert!(2.7 - h < 0.01);
}

/// When each note-on is heard, as the audio callback places it: at its time, or at the start of its block if that is past
/// (`audio.rs`: `(e.t - t0).max(0)`). Blocks of 256 at 48 kHz, heard `lat` after they are made; the key at `t`.
fn heard(a: &mut App, t: f64, lat: f64, press: impl FnOnce(&mut App, f64)) -> Vec<f64> {
    let dur = 256.0 / 48000.0;
    let mut tr: Transport<()> = Transport::new();
    let (mut now, mut press, mut out) = (t - 20.4 * dur, Some(press), vec![]);
    for _ in 0..600 {
        if now >= t { if let Some(p) = press.take() { p(a, t); } }
        let t0 = now + lat;
        tr.block(a, t0, t0 + dur, 0.5 / 48000.0, None, Some(lat + dur + 0.003), 0.0, |_| Some(()));
        out.extend(tr.here.iter().filter(|(e, _)| e.is_note() && e.is_on()).map(|(e, _)| e.t.max(t0)));
        now += dur;
    }
    out
}
fn gaps(v: &[f64]) -> Vec<f64> { v.windows(2).map(|w| ((w[1] - w[0]) * 1e4).round() / 10.0).collect() }

/// A retrigger, a rolled chord, a bar heard alone: the first gap as long as the others, whatever the output's latency
/// (the first hit is heard a latency after the key, the next ones came at their time counted from the key).
#[test]
fn the_first_gap_of_a_roll_is_not_cut_short() {
    let mut bad = vec![];
    for lat in [0.010, 0.025, 0.150] {
        let mut a = app();
        let mut n = Note::new(0, 4, 4.0, 100);
        n.fx.push(Fx { kind: FxKind::Ret, val: 4 });
        let g = gaps(&heard(&mut a, 10.0, lat, |a, t| { let s = a.song.clone(); a.player.latch(&s, 0, &n, 0, None, t) }));
        println!("latency {:.0} ms, retrigger of 4: gaps {g:?} ms", lat * 1e3);
        if (g[0] - g[1]).abs() > 0.2 { bad.push(g); }
        // a chord group rolled 30 ms a note, ENTER on it
        let mut a = rolled();
        let g = gaps(&heard(&mut a, 10.0, lat, |a, t| a.key_down(Key::Enter, M, false, t)));
        println!("latency {:.0} ms, chord rolled 30 ms: gaps {g:?} ms", lat * 1e3);
        assert_eq!(g.len(), 3);
        if (g[0] - g[1]).abs() > 0.2 { bad.push(g); }
        // four quarters of a bar heard alone (the RHY page's G)
        let mut a = app();
        let p = a.song.seq[0];
        let v = &mut a.song.patterns[p][0];
        v.notes.clear();
        for i in 0..4 { let k = key(i as f64 * 4.0); v.rows.retain(|r| *r != k); v.rows.push(k); v.rows.sort(); v.notes.insert(k, Note::new(0, 4, 1.0, 100)); }
        let g = gaps(&heard(&mut a, 10.0, lat, |a, t| { let s = a.song.clone(); a.player.preview_bar(&s, 0, 0, t) }));
        println!("latency {:.0} ms, a bar heard alone: gaps {g:?} ms", lat * 1e3);
        if (g[0] - g[1]).abs() > 0.2 { bad.push(g); }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
/// Four columns, a chord group on the first beat, rolled 30 ms a note; the cursor on it.
fn rolled() -> App {
    let mut s = Song::demo();
    let p = s.seq[0];
    for i in 0..4 {
        s.tracks[i].kind = TrackKind::Notes; s.tracks[i].ch = i as u8;
        let v = &mut s.patterns[p][i];
        v.notes.clear(); v.links.clear();
        let mut n = Note::new([0, 4, 7, 11][i], 4, 4.0, 100);
        n.fx.push(Fx { kind: FxKind::Arp, val: 30 });
        v.notes.insert(0, n);
        if i > 0 { v.links.push((0, key(4.0))); }
    }
    let mut a = App::new(s);
    a.focus = Focus::Pattern; a.cur_v = 0; a.set_row(0);
    a
}

/// An instrument plugged in while you look (no key pressed): the status line says so. As the standalone tells it
/// (`main.rs` `instruments`).
#[test]
fn a_message_the_shell_gives_is_shown() {
    let mut a = app();
    a.key_down(Key::Down, M, false, 1.0); a.key_up_at(Key::Down, 1.1);
    let px = |a: &App| { let mut c = noteline_core::canvas::Canvas::new(1280, 720, 1.0); noteline_core::view::draw(&mut c, a, 5.0); c.buf };
    let before = px(&a);
    a.ms_msg = Some((a.last_key_at, "EWI-USB plugged in".into()));
    assert!(px(&a) != before, "nothing on the screen says it");
}
