//! The shared transport (2026-11-22, `transport.rs`): the timing glue the standalone's audio callback, its MIDI
//! thread and the VST3's `process` all use, driven here with a fake clock and a fake host.
use noteline_core::app::App;
use noteline_core::model::*;
use noteline_core::transport::{host_start, BlockClock, HostPos, KeyRoutes, OutQueue, Transport};
use noteline_core::MidiEvent;

/// 120 bpm (a bar = 2 s, a 16th = 0.125 s): channel 0 plays 60 62 64 65 on the beats, channel 1 plays 72 on beat 1.
fn song() -> Song {
    let s = "tracker 1\nbpm 120\nmeter 4 4\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows 0 4 8 12\n\
             note 0 60 80 10 0\nnote 4 62 80 10 0\nnote 8 64 80 10 0\nnote 12 65 80 10 0\nvoice\nrows 0 4 8 12\nnote 0 72 80 10 0\n";
    Song::from_text(s).unwrap()
}

const SR: f64 = 48000.0;

fn ons(ev: &[MidiEvent]) -> Vec<(f64, u8)> { ev.iter().filter(|e| e.is_on()).map(|e| (e.t, e.msg[1])).collect() }

#[test]
fn block_clock_is_seamless_and_resyncs_on_a_jump() {
    let mut c = BlockClock::default();
    assert_eq!(c.start(1.0, 0.01), 1.0);
    let t = c.start(1.0105, 0.01);                       // the stamp says 0.5 ms later than where the last ended
    assert!((t - (1.01 + 0.0005 * 0.01)).abs() < 1e-12, "{t}");
    assert_eq!(c.resyncs, 0);
    assert_eq!(c.start(1.5, 0.01), 1.5);                 // the device skipped: afresh
    assert_eq!(c.resyncs, 1);
}

/// Sound-card blocks with MIDI out drained 4 ms early: every event comes out exactly once, sound events inside their
/// own block, MIDI out no later than its block + early, the same events as draining the player in 1 ms steps.
#[test]
fn blocks_hand_out_every_event_once_and_on_time() {
    let (n, early) = (256.0, 0.004);
    let mut app = App::new(song());
    host_start(&mut app, 0.0, 0.1);
    let mut reference = App::new(song());
    host_start(&mut reference, 0.0, 0.1);
    let mut want = vec![];
    let mut t = 0.0;
    while t < 4.5 { t += 0.001; reference.update(t); want.extend(reference.player.drain(t)); }

    let mut tr: Transport<u8> = Transport::new();
    let (mut here, mut out) = (vec![], vec![]);
    let mut t0 = 0.0;
    while t0 < 4.3 {
        let t1 = t0 + n / SR;
        tr.block(&mut app, t0, t1, 0.5 / SR, None, None, early, |e| if e.msg[0] & 15 == 0 { Some(7) } else { None });
        for (e, d) in &tr.here {
            assert_eq!(*d, 7);
            assert!(e.t >= t0 - 1e-6 && e.t <= t1 - 0.5 / SR, "sound event at {} outside its block {t0}..{t1}", e.t);
            here.push(*e);
        }
        for e in &tr.out { assert!(e.t <= t1 + early, "MIDI out at {} handed out late (block ends {t1})", e.t); out.push(*e); }
        t0 = t1;
    }
    assert!(out.iter().all(|e| e.msg[0] & 15 == 1) && here.iter().all(|e| e.msg[0] & 15 == 0));
    let key = |e: &MidiEvent| ((e.t * 1e6).round() as i64, e.msg);
    let mut got: Vec<_> = here.iter().chain(out.iter()).filter(|e| e.t < 4.2).map(key).collect();
    let mut want: Vec<_> = want.iter().filter(|e| e.t < 4.2).map(key).collect();
    got.sort(); want.sort();
    assert_eq!(got, want);
    assert_eq!(ons(&here).iter().filter(|(t, _)| *t < 2.1).count(), 4);
}

/// The app's lock was busy for a block: what was drained ahead and is due in it still plays then.
#[test]
fn a_busy_block_still_plays_what_was_drained_ahead() {
    let mut app = App::new(song());
    host_start(&mut app, 0.0, 0.01);
    let mut tr: Transport<()> = Transport::new();
    let d = 0.005;
    tr.block(&mut app, 0.0, d, 0.5 / SR, None, None, 0.02, |_| Some(()));     // drains up to 25 ms: the note at 10 ms
    assert!(tr.here.is_empty(), "{:?}", tr.here.iter().map(|(e, _)| (e.t, e.msg)).collect::<Vec<_>>());
    tr.skip(d, 2.0 * d, 0.5 / SR, 0.02, |_| Some(()));                                           // 5..10 ms without the app
    assert!(tr.here.is_empty());
    tr.skip(2.0 * d, 3.0 * d, 0.5 / SR, 0.02, |_| Some(()));                                     // 10..15 ms: the note plays
    assert_eq!(ons(&tr.here.iter().map(|(e, _)| *e).collect::<Vec<_>>()).len(), 2);
}

/// A host block by block: ppq moves on by the block, as a host's does.
struct Host { pos: HostPos, t: f64, block: f64 }

impl Host {
    fn new(ppq: f64, block: f64) -> Host { Host { pos: HostPos { playing: true, ppq: Some(ppq), tempo: Some(120.0), cycle: None }, t: 10.0, block } }
    fn step(&mut self, tr: &mut Transport<()>, app: &mut App, ev: &mut Vec<MidiEvent>) {
        let t1 = self.t + self.block;
        tr.block(app, self.t, t1, 0.5 / SR, Some(&self.pos), None, 0.0, |_| None);
        ev.extend(tr.out.iter().copied());
        self.advance();
    }
    fn advance(&mut self) {
        let q = self.block * 2.0;                                        // 120 bpm: 2 quarter notes a second
        let mut p = self.pos.ppq.unwrap() + q;
        if let Some((c0, c1)) = self.pos.cycle { if p > c1 { p = c0 + (p - c1); } }
        self.pos.ppq = Some(p);
        self.t += self.block;
    }
}

#[test]
fn a_count_in_starts_the_song_where_the_host_reaches_zero() {
    let mut app = App::new(song());
    let mut tr = Transport::new();
    let mut h = Host::new(-2.0, 512.0 / SR);                             // two beats before the song: 1 s
    let mut ev = vec![];
    while h.t < 12.5 { h.step(&mut tr, &mut app, &mut ev); }
    let first = ons(&ev)[0];
    assert!((first.0 - 11.0).abs() < 1e-6, "first note at {} (host reaches 0 at 11.0)", first.0);
    assert_eq!(ons(&ev).iter().filter(|(_, k)| *k == 60).count(), 1);
}

/// Blocks the app's lock was busy for: the host moved on by them, which is no jump (no restart, no note twice).
#[test]
fn busy_blocks_are_no_jump() {
    let mut app = App::new(song());
    let mut tr = Transport::new();
    let mut h = Host::new(0.0, 256.0 / SR);
    let mut ev = vec![];
    for _ in 0..20 { h.step(&mut tr, &mut app, &mut ev); }
    for _ in 0..5 { tr.skipped(h.block); h.advance(); }
    while h.t < 12.1 { h.step(&mut tr, &mut app, &mut ev); }
    let got: Vec<u8> = ons(&ev).iter().map(|(_, k)| *k).collect();
    assert_eq!(got, vec![60, 72, 62, 64, 65, 60, 72], "a restart would strike a note again");
}

/// The host loops beats 0..2 (1 s) and the wrap falls inside a block: the loop's start plays at the wrap, nothing
/// past the loop's end plays.
#[test]
fn a_host_loop_wraps_inside_a_block() {
    let mut app = App::new(song());
    let mut tr = Transport::new();
    let mut h = Host::new(0.0, 0.07);
    h.pos.cycle = Some((0.0, 2.0));
    let mut ev = vec![];
    while h.t < 12.9 { h.step(&mut tr, &mut app, &mut ev); }
    let sixties: Vec<f64> = ons(&ev).iter().filter(|(_, k)| *k == 60).map(|(t, _)| *t).collect();
    assert_eq!(sixties.len(), 3, "{sixties:?}");
    for (i, t) in sixties.iter().enumerate() { assert!((t - (10.0 + i as f64)).abs() < 1e-6, "{sixties:?}"); }
    assert!(!ons(&ev).iter().any(|(_, k)| *k == 64 || *k == 65), "notes past the loop's end played");
    assert!(ons(&ev).iter().any(|(t, k)| *k == 62 && (t - 11.5).abs() < 1e-6));
}

/// A song loaded while the host plays: playback starts again from where the host is.
#[test]
fn a_load_while_the_host_plays_starts_again_from_the_host() {
    let mut app = App::new(song());
    let mut tr = Transport::new();
    let mut h = Host::new(0.0, 256.0 / SR);
    let mut ev = vec![];
    while h.t < 10.6 { h.step(&mut tr, &mut app, &mut ev); }
    app.load_song(song(), h.t);
    assert!(!app.player.playing);
    ev.clear();
    while h.t < 11.6 { h.step(&mut tr, &mut app, &mut ev); }
    assert!(app.player.playing);
    assert!(ons(&ev).iter().any(|(t, k)| *k == 64 && (t - 11.0).abs() < 1e-6), "{:?}", ons(&ev));
}

#[test]
fn a_host_stop_stops_and_a_jump_restarts() {
    let mut app = App::new(song());
    let mut tr = Transport::new();
    let mut h = Host::new(0.0, 256.0 / SR);
    let mut ev = vec![];
    while h.t < 10.2 { h.step(&mut tr, &mut app, &mut ev); }
    h.pos.ppq = Some(3.0);                                               // the host jumps to beat 4: 65 at once
    ev.clear();
    h.step(&mut tr, &mut app, &mut ev);
    let t_jump = h.t - h.block;
    assert!(ons(&ev).iter().any(|(t, k)| *k == 65 && (t - t_jump).abs() < 1e-6), "{:?}", ons(&ev));
    h.pos.playing = false;
    h.step(&mut tr, &mut app, &mut ev);
    assert!(!app.player.playing && !tr.host_playing());
}

#[test]
fn key_routes_send_a_note_off_where_its_note_on_went() {
    let mut r: KeyRoutes<u8> = KeyRoutes::default();
    assert_eq!(r.route(&[0x90, 60, 100], || 1), 1);
    assert_eq!(r.route(&[0x80, 60, 0], || 2), 1);                       // the channel changed meanwhile: still 1
    assert_eq!(r.route(&[0x80, 60, 0], || 2), 2);                       // forgotten
    assert_eq!(r.route(&[0x91, 61, 9], || 3), 3);
    assert_eq!(r.route(&[0x91, 61, 0], || 4), 3);                       // a note-on at velocity 0 is a note-off
    assert_eq!(r.route(&[0xB0, 7, 9], || 5), 5);
}

#[test]
fn the_out_queue_keeps_time_order_and_never_stamps_backwards() {
    let mut q = OutQueue::default();
    let e = |t: f64, msg: [u8; 3]| MidiEvent { t, msg };
    q.extend([e(1.0, [0x90, 60, 100]), e(0.5, [0x90, 62, 100]), e(1.0, [0x80, 62, 0])]);
    let mut sent = vec![];
    q.take(1.0, 0.0, 0.0, |t, m| sent.push((t, m)));
    assert_eq!(sent, vec![(0.5, [0x90, 62, 100]), (1.0, [0x80, 62, 0]), (1.0, [0x90, 60, 100])]);
    q.push(e(1.01, [0x80, 60, 0]));
    assert_eq!(q.next_due(-0.02), Some(1.01 - 0.02));
    sent.clear();
    q.take(2.0, -0.02, 0.0, |t, m| sent.push((t, m)));                // MIDI OUT TIMING moved 20 ms earlier
    assert_eq!(sent, vec![(1.0, [0x80, 60, 0])], "stamped before the note-on it ends");
    assert!(q.is_empty());
}

/// MIDI OUT TIMING early (20 ms): sound events drained ahead wait in the carry; an ENTER note pressed meanwhile is
/// stamped earlier than them. Each block's `here` must still be in time order: the synth applies them in list
/// order, so a later one first would hold back (or reorder) an earlier one.
#[test]
fn here_stays_in_time_order_with_early_midi_and_enter_notes() {
    let (n, early) = (256.0, 0.02);
    let mut app = App::new(song());
    host_start(&mut app, 0.0, 0.1);
    let mut tr: Transport<u8> = Transport::new();
    let mut t0 = 0.0;
    let note = Note { midi: 67, ..app.song.patterns[0][0].notes.values().next().unwrap().clone() };
    while t0 < 2.5 {
        let t1 = t0 + n / SR;
        // an ENTER note on column 2 in every block, pressed a little before it is heard
        { let s = app.song.clone(); app.player.latch(&s, 1, &note, 0, None, t0 - 0.003); }
        tr.block(&mut app, t0, t1, 0.5 / SR, None, None, early, |_| Some(0));
        let ts: Vec<f64> = tr.here.iter().map(|(e, _)| e.t).collect();
        assert!(ts.windows(2).all(|w| w[0] <= w[1]), "block at {t0}: events out of time order {ts:?}");
        t0 = t1;
    }
}

/// A chord's messages at one time keep the order the player drained them in (each note's CCs right before its own
/// note-on); only a note-off goes ahead (2026-11-26, bug hunt 8: every CC went before every note-on).
#[test]
fn the_out_queue_keeps_a_chords_ccs_by_their_notes() {
    let mut q = OutQueue::default();
    let e = |msg: [u8; 3]| MidiEvent { t: 1.0, msg };
    q.extend([e([0xB0, 22, 3]), e([0x90, 60, 100]), e([0xB0, 22, 5]), e([0x90, 64, 100]), e([0x80, 55, 0])]);
    let mut sent = vec![];
    q.take(1.0, 0.0, 0.0, |_, m| sent.push(m));
    assert_eq!(sent, vec![[0x80, 55, 0], [0xB0, 22, 3], [0x90, 60, 100], [0xB0, 22, 5], [0x90, 64, 100]]);
}
