//! Bug hunt 14, what is timed while someone plays by hand. The sound card is a fake one: a block every `dur`, its first sample
//! heard `lat` later (what `audio.rs` hands the transport), and an event stamped before its block is heard at the block's start.
use noteline_core::app::Area;
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::player::{smear_end, MidiEvent};
use noteline_core::transport::Transport;
use noteline_core::{App, Key, Mods};

struct Card { a: App, tr: Transport<()>, now: f64, block: f64, lat: f64, dur: f64, ev: Vec<(f64, MidiEvent)> }
impl Card {
    fn new(s: Song, lat: f64) -> Card {
        let mut a = App::new(s);
        a.go_to(Area::Pattern); a.cur_v = 0; a.set_row(0);
        let mut c = Card { a, tr: Transport::new(), now: 100.0, block: 100.0, lat, dur: 256.0 / 48000.0, ev: vec![] };
        c.go(0.1);
        c.ev.clear();
        c
    }
    fn go(&mut self, d: f64) {
        self.now += d;
        while self.block <= self.now {
            let (t0, d) = (self.block + self.lat, self.dur);
            self.tr.block(&mut self.a, t0, t0 + d, 0.5 / 48000.0, None, Some(self.lat + d + 0.003), 0.0, |_| Some(()));
            for (e, _) in &self.tr.here { self.ev.push((e.t.max(t0), *e)); }
            self.block += d;
        }
    }
    fn ons(&self) -> Vec<f64> { self.ev.iter().filter(|e| e.1.is_on()).map(|e| e.0).collect() }
    fn offs(&self) -> Vec<f64> { self.ev.iter().filter(|e| e.1.is_note() && !e.1.is_on()).map(|e| e.0).collect() }
}
fn song(tracks: usize, voice: impl Fn(usize) -> String) -> Song {
    let mut s = "tracker 1\ntk 63000\nbpm 120\nmeter 4 4\nloop -\nseq 0\n".to_string();
    for i in 0..tracks { s += &format!("track 0 0 {i}\n"); }
    s += "pattern\n";
    for i in 0..tracks { s += "voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n"; s += &voice(i); }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song\n{s}"))
}
const LATS: [f64; 3] = [0.012, 0.03, 0.18];    // a USB interface, the Mac's speakers, Bluetooth

/// A note typed: heard for its 16th (0.125 s), however late the sound card is.
#[test]
fn a_typed_note_is_heard_for_its_length_on_any_output() {
    let mut got = vec![];
    for lat in LATS {
        let mut c = Card::new(song(1, |_| String::new()), lat);
        c.a.key_down(Key::Digit(1), Mods::default(), false, c.now);
        c.go(0.05);
        c.a.key_up_at(Key::Digit(1), c.now);
        c.go(1.0);
        assert_eq!((c.ons().len(), c.offs().len()), (1, 1));
        got.push(((c.offs()[0] - c.ons()[0]) * 1000.0).round());
    }
    assert!(got.iter().all(|g| (g - 125.0).abs() < 10.0), "heard for {got:?} ms at latencies {LATS:?}");
}
/// A chord rolled at 30 ms, played by ENTER: its notes come 30 ms apart.
#[test]
fn a_rolled_chord_rolls_on_any_output() {
    let mut got = vec![];
    for lat in LATS {
        let mut c = Card::new(song(4, |i| format!("note 0 {} 80 25 0{}\n{}", 48 + 4 * i, if i == 0 { " A 30" } else { "" }, if i > 0 { "link 0 4\n" } else { "" })), lat);
        c.a.key_down(Key::G, Mods::default(), false, c.now);
        c.go(1.0);
        let on = c.ons();
        assert_eq!(on.len(), 4);
        got.push(on.windows(2).map(|w| ((w[1] - w[0]) * 1000.0).round()).collect::<Vec<_>>());
    }
    assert!(got.iter().flatten().all(|g| (g - 30.0).abs() < 7.0), "gaps {got:?} ms at latencies {LATS:?}");
}
/// A bar heard alone (RHY's ENTER): four even 16ths stay even.
#[test]
fn a_bar_heard_alone_keeps_its_rhythm() {
    let mut got = vec![];
    for lat in LATS {
        let mut c = Card::new(song(1, |_| "note 0 60 80 3 0\nnote 1 60 80 3 0\nnote 2 60 80 3 0\nnote 3 60 80 3 0\n".into()), lat);
        let s = c.a.song.clone();
        c.a.player.preview_bar(&s, 0, 0, c.now);
        c.go(1.0);
        got.push(c.ons().windows(2).map(|w| ((w[1] - w[0]) * 1000.0).round()).collect::<Vec<_>>());
    }
    assert!(got.iter().flatten().all(|g| (g - 125.0).abs() < 7.0), "gaps {got:?} ms at latencies {LATS:?}");
}
/// Play mode's STOP at 0.25 s: a note tapped for 60 ms is heard for 60 + 250 ms.
#[test]
fn stop_counts_from_what_is_heard() {
    let mut got = vec![];
    for lat in LATS {
        let mut c = Card::new(song(1, |_| "note 0 60 80 25 0\n".into()), lat);
        c.a.perform = true; c.a.ring = 1;
        c.a.pad_down(Button::A, c.now);
        c.go(0.06);
        c.a.pad_up(Button::A, c.now);
        c.go(1.0);
        got.push(((c.offs()[0] - c.ons()[0]) * 1000.0).round());
    }
    assert!(got.iter().all(|g| (g - 310.0).abs() < 10.0), "heard for {got:?} ms at latencies {LATS:?}");
}
/// Play mode, Y / F tapped (back): the note it stops was sounding until now: its glow fades from now, not from the last A.
#[test]
fn a_note_stopped_by_back_fades_from_now() {
    for pad in [true, false] {
        let mut c = Card::new(song(1, |_| "note 0 60 80 25 0\nnote 8 62 80 25 0\n".into()), 0.012);
        c.a.perform = true;
        c.go(0.1); c.a.pad_down(Button::A, c.now); c.go(0.05); c.a.pad_up(Button::A, c.now);
        c.go(0.5); c.a.pad_down(Button::A, c.now); c.go(0.05); c.a.pad_up(Button::A, c.now);
        c.go(3.0);
        let live = c.a.player.sounding.iter().filter(|s| s.t1.is_infinite()).count();
        assert_eq!(live, 1, "the second note rings");
        for _ in 0..2 {                                        // (first back onto the note itself, then before it)
            if pad { c.a.pad_down(Button::Y, c.now); c.go(0.05); c.a.pad_up(Button::Y, c.now); } else { c.a.key_down(Key::F, Mods::default(), false, c.now); c.go(0.05); c.a.key_up_at(Key::F, c.now); }
            c.go(0.02);
        }
        assert!(c.a.player.latch_ids().is_empty(), "stopped");
        let left = c.a.player.sounding.iter().map(|s| smear_end(s) - c.now).fold(0.0, f64::max);
        assert!(left > 0.9, "pad {pad}: its light has {left:.2} s left");
    }
}
/// STOP was due and the thread that hands events out is late: a key that then lets the note go does not move its end later.
#[test]
fn a_note_past_its_stop_does_not_get_a_later_end() {
    let s = song(1, |_| "note 0 60 80 25 0\n".into());
    let mut a = App::new(s.clone());
    let n = s.patterns[0][0].notes.values().next().unwrap().clone();
    a.player.latch(&s, 0, &n, 0, None, 10.0);
    let ids: Vec<u32> = a.player.latch_ids().iter().map(|l| l.0).collect();
    a.player.drain(10.1);
    a.player.let_ring(&ids, 0.25, 10.1);
    a.player.release_ids(&ids, 10.39);                         // (the 10.35 not handed out yet)
    let off = a.player.drain(11.0).iter().find(|e| e.is_note() && !e.is_on()).unwrap().t;
    assert!((off - 10.35).abs() < 1e-6, "ends at {off}");
}
/// Playing with follow on: at each frame the bar on screen is the one the playhead is in (the page turned a latency early:
/// the next bar without a playhead on it).
#[test]
fn the_page_turns_with_the_playhead() {
    let mut worst = vec![];
    for lat in LATS {
        let mut s = song(1, |_| "note 0 60 80 25 0\n".into());
        s.seq = vec![0; 4];
        let mut c = Card::new(s, lat);
        c.a.key_down(Key::Space, Mods::default(), false, c.now);
        c.a.key_up_at(Key::Space, c.now);
        let (mut off, mut turns) = (0, 0);
        let mut last = 0;
        for _ in 0..60 * 7 {
            c.go(1.0 / 60.0);
            let Some(p) = c.a.player.now_playing(c.now) else { continue };
            if p.slot != last { turns += 1; last = p.slot; }
            if p.slot != c.a.view_slot() { off += 1; }
        }
        assert_eq!(turns, 3);
        worst.push(off as f64 / turns as f64);
    }
    assert!(worst.iter().all(|w| *w <= 1.0), "frames a turn with the playhead's bar not on screen: {worst:?} at latencies {LATS:?}");
}
