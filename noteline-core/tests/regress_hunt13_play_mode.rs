//! Bug hunt 13, the piano strip and play mode. Each test says what should happen.
use noteline_core::app::{Area, CursorAt};
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::player::MidiEvent;
use noteline_core::{view, App, Canvas, Key, Mods};
use std::collections::BTreeSet;

const ROWS: &str = "rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";
type N<'a> = (f64, i32, f64, f64, &'a str); // time, midi, length %, nudge, fx
fn song(seq: &str, extra: &str, tracks: usize, pats: &[&[&[N]]]) -> Song {
    let mut s = format!("tracker 1\ntk 63000\nbpm 120\nmeter 4 4\nloop -\nseq {seq}\n{extra}");
    for i in 0..tracks { s += &format!("track 0 0 {i}\n"); }
    for p in pats {
        s += "pattern\n";
        for v in *p { s += "voice\n"; s += ROWS; for (t, m, l, o, fx) in *v { s += &format!("note {t} {m} 80 {l} {o} {fx}\n"); } }
    }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song\n{s}"))
}
struct U { a: App, now: f64, ev: Vec<MidiEvent> }
impl U {
    fn new(s: Song) -> U { let mut a = App::new(s); a.go_to(Area::Pattern); a.cur_v = 0; a.set_row(0); a.perform = true; U { a, now: 1.0, ev: vec![] } }
    fn go(&mut self, d: f64) { let end = self.now + d; while self.now < end { self.now += 0.01; self.a.pad_tick(self.now); self.a.update(self.now); let e = self.a.player.drain(self.now); self.ev.extend(e); } }
    fn tap(&mut self, b: Button) { self.a.pad_down(b, self.now); self.go(0.05); self.a.pad_up(b, self.now); self.go(0.05); }
    fn key(&mut self, k: Key) { self.a.key_down(k, Mods::default(), false, self.now); self.go(0.05); self.a.key_up_at(k, self.now); self.go(0.05); }
    fn held(&self) -> Vec<u8> { let mut v: Vec<u8> = self.a.player.sent_notes().iter().map(|n| n.1).collect(); v.sort(); v }
    fn ons(&mut self) -> Vec<u8> { let mut v: Vec<u8> = self.ev.drain(..).filter(|e| e.is_on()).map(|e| e.msg[1]).collect(); v.sort(); v }
    fn at(&self) -> (usize, usize, f64) { (self.a.view_slot(), self.a.cur_v, time_of(self.a.row_time())) }
    fn filled(&self) -> Vec<u8> { let mut v: Vec<u8> = self.a.player.sounding.iter().filter(|s| self.now >= s.t0 && self.now <= s.t1).map(|s| s.midi as u8).collect(); v.sort(); v.dedup(); v }
}

/// Two hands on one tick, one nudged early and one late (a humanized piece): B plays both, as the strip's outlines say.
#[test]
fn b_plays_every_note_on_the_tick_however_nudged() {
    let mut u = U::new(song("0", "", 2, &[&[&[(0., 60, 6., 0., ""), (4., 62, 6., -0.3, "")], &[(0., 48, 6., 0., ""), (4., 50, 6., 0.3, "")]]]));
    u.tap(Button::B);
    assert_eq!(u.ons(), [48, 60]);
    let shown: Vec<i32> = u.a.cursor_notes().iter().filter(|n| n.at != CursorAt::Held).map(|n| n.sent).collect();
    assert_eq!(shown, [62, 50], "the strip outlines both");
    u.tap(Button::B);
    assert_eq!(u.ons(), [50, 62], "B plays both");
}
/// The same with a finer column: its note on the cursor's tick is passed over for its 32nd after it, then not played either.
#[test]
fn b_plays_the_note_on_the_tick_not_drop_it_for_a_nearer_one() {
    let mut s = song("0", "", 2, &[&[&[(4., 62, 6., 0.3, "")], &[]]]);
    let t = s.to_text().replacen("voice\n", "VOICE1\n", 1);
    let i = t.rfind("voice\n").unwrap();
    let t = format!("{}voice\nrows 0 1 2 3 4 4.5 5 6 7 8 9 10 11 12 13 14 15\nnote 4 50 80 3 0\nnote 4.5 52 80 3 0\n", &t[..i]).replace("VOICE1", "voice");
    s = Song::from_text(&t).unwrap();
    let mut u = U::new(s);
    u.a.set_row(4);
    u.tap(Button::B);
    assert_eq!(u.ons(), [50, 62], "column 2's note on beat 2");
}
/// A bar's rest in the column: A goes on to its next note after it.
#[test]
fn a_goes_on_over_an_empty_bar() {
    let mut u = U::new(song("0 1 0", "", 2, &[&[&[(0., 60, 25., 0., "")], &[(0., 48, 25., 0., "")]], &[&[], &[(0., 50, 25., 0., "")]]]));
    u.tap(Button::A);
    assert_eq!((u.ons(), u.at().0), (vec![60], 2), "played, the cursor on the next 60, two bars on");
}
/// A bar with its repeat: the bass's whole note was over when the repeat began again.
#[test]
fn a_ringing_note_ends_at_its_written_end_over_a_repeat() {
    let mut u = U::new(song("0 1", "mark 0 |: :|2\n", 2, &[&[&[(4., 60, 25., 0., ""), (8., 62, 25., 0., "")], &[(0., 48, 100., 0., "")]], &[&[(0., 64, 25., 0., "")], &[]]]));
    u.tap(Button::B); u.tap(Button::A); u.tap(Button::A);
    assert_eq!(u.at(), (0, 0, 4.0), "round again");
    u.tap(Button::A);                                        // the second time's beat 2: the bass's bar is over
    assert_eq!(u.held(), [60], "the whole note of the first pass has ended");
}
/// A slot put in above while the bass rings: it still rings under the next note of its bar.
#[test]
fn a_ringing_note_follows_its_slot() {
    let mut u = U::new(song("0 1", "", 2, &[&[&[], &[]], &[&[(0., 60, 25., 0., ""), (4., 62, 25., 0., ""), (8., 64, 25., 0., "")], &[(0., 48, 100., 0., "")]]]));
    u.a.seq_cur = 1; u.a.last_slot = 1; u.a.set_row(0);
    u.tap(Button::B);
    assert_eq!(u.held(), [48, 60]);
    u.a.go_to(Area::Sequence);
    u.a.seq_cur = 0;
    u.key(Key::Z);                                           // slot 0 copied under itself
    u.a.go_to(Area::Pattern);
    u.a.seq_cur = 2; u.a.last_slot = 2; u.a.cur_v = 0; u.a.set_row(4);
    u.tap(Button::A);
    assert_eq!(u.held(), [48, 62], "the bass's whole note isn't over");
}
/// Y back to a column of another view: that view is shown (the cursor was nowhere on screen).
#[test]
fn y_back_shows_the_column_it_goes_to() {
    let v: Vec<&[N]> = (0..9).map(|_| &[(0., 60, 6., 0., ""), (4., 62, 6., 0., "")][..]).collect();
    let mut u = U::new(song("0", "", 9, &[&v]));
    u.tap(Button::A);
    u.key(Key::I);                                           // the next view
    assert!(u.a.cur_v >= 7, "{:?}", u.at());
    u.tap(Button::Y);
    assert_eq!(u.at(), (0, 0, 0.0));
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, &u.a, u.now);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write("../target/frames/hunt13_y_view.png", c.to_png()).unwrap();
    assert!(u.a.view_cols().contains(&u.a.cur_v), "column {} isn't in the view shown {:?}", u.a.cur_v + 1, u.a.view_cols());
}
/// X plays again what B played, whatever view is shown now.
#[test]
fn x_again_after_another_view() {
    let v: Vec<Vec<N>> = (0..9).map(|i| vec![(0., 60 + i, 6., 0., ""), (4., 80 + i, 6., 0., "")]).collect();
    let v: Vec<&[N]> = v.iter().map(|v| &v[..]).collect();
    let mut u = U::new(song("0", "", 9, &[&v]));
    u.tap(Button::B);
    assert_eq!(u.ons(), [60, 61, 62, 63, 64, 65, 66]);
    u.key(Key::I);
    u.tap(Button::X);
    assert_eq!(u.ons(), [60, 61, 62, 63, 64, 65, 66], "what the last B played");
}
/// STOP and CUE: a note of play mode sounds past the cue until its STOP: the strip shows it as long.
#[test]
fn the_strip_shows_a_stop_note_over_a_cue() {
    let mut u = U::new(song("0 1", "", 2, &[&[&[(0., 60, 25., 0., "")], &[(0., 48, 100., 0., "")]], &[&[], &[(0., 50, 100., 0., "")]]]));
    u.a.ring = 4;                                            // 2 s
    u.a.song.tracks[0].mute = false;
    u.a.follow = false;
    u.a.player.cue.set_on(true);
    u.a.key_down(Key::Space, Mods::default(), false, u.now); u.a.key_up(Key::Space);
    u.go(0.5);
    u.a.cur_v = 0; u.a.set_row(0);
    u.tap(Button::A);
    u.go(0.2);
    assert!(u.held().contains(&60) && u.filled().contains(&60));
    u.a.player.cue.fire();
    u.go(0.3);
    assert!(u.held().contains(&60), "still on: {:?}", u.held());
    assert!(u.filled().contains(&60), "sounds, the strip says {:?}", u.filled());
}

/// Playback about to strike the column's note as an ENTER / A note of the same pitch there stops: the strip (and the glow) still show it.
#[test]
fn a_note_struck_by_playback_is_shown_when_a_latched_one_stops_just_before() {
    let mut u = U::new(song("0", "", 1, &[&[&[(0., 60, 25., 0., ""), (4., 60, 25., 0., ""), (8., 60, 25., 0., ""), (12., 60, 25., 0., "")]]]));
    u.a.follow = false;
    u.a.key_down(Key::Space, Mods::default(), false, u.now); u.a.key_up(Key::Space);   // beats at 1.05, 1.55, 2.05 ...
    u.go(0.2);
    u.a.set_row(0);
    u.tap(Button::A);
    u.go(1.85 - (u.now - 0.0) + 0.09 );                       // to 1.94: beat 3 (2.05) is queued
    u.a.set_row(0);
    u.tap(Button::A);                                        // the first A note is let go, a new one on
    u.key(Key::H);                                           // and play mode left before the beat: every latched one stops
    println!("now {:.3} {:?}", u.now, u.a.player.sounding);
    u.go(2.25 - u.now);
    assert_eq!(u.held(), [60], "playback's beat 3 sounds");
    assert_eq!(u.filled(), [60], "and the strip shows it");
}

/// Y tapped as a retrigger sounds: the hit that began before Y and still sounds stays on the strip.
#[test]
fn the_strip_keeps_a_retriggers_hit_that_still_sounds_after_y() {
    let mut u = U::new(song("0", "", 1, &[&[&[(0., 62, 25., 0., ""), (4., 60, 50., 0., "R 3"), (12., 64, 25., 0., "")]]]));
    u.tap(Button::A); u.tap(Button::A);                      // hits of 60 at 1.105 1.438 1.772, 0.27 s each
    u.go(0.15);
    u.tap(Button::Y);                                        // on 60 again
    u.tap(Button::Y);                                        // and before it: let go, the hit begun at 1.438 rings to its end
    u.go(1.6 - u.now);
    assert_eq!(u.held(), [60], "the second hit still sounds");
    assert_eq!(u.filled(), [60], "and the strip shows it");
}

struct Rng(u64);
impl Rng { fn n(&mut self, m: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % m.max(1) } }

/// (SEEDS= LEN= longer, NOFX=1: exactly the notes outlined (no retrigger hits of the note before), NOHOLD=1, SEED=n one_seed prints one.)
/// Random songs and keys: whatever A / B strike is what the strip outlined; at each moment the strip's filled notes are the
/// ones on by the MIDI; nothing left on at the end; pad and keyboard the same.
fn run(seed: u64, len: usize, calm: bool) -> Result<(), String> {
    let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xABCDEF);
    let slots = 1 + r.n(5);
    let mut s = String::from("tracker 1\ntk 63000\nbpm 120\nmeter 4 4\nloop -\nseq");
    for _ in 0..slots { s += &format!(" {}", r.n(3)); }
    s += "\n";
    for k in 0..slots { if r.n(4) == 0 { s += &format!("mark {k} {}\n", ["|:", ":|2", "e1", "e2", "segno", "dc", "|: :|3"][r.n(7) as usize]); } }
    // (a channel a column, so a key belongs to one column)
    for i in 0..9 { s += &format!("track 0 {} {i}\n", r.n(12)); }
    for p in 0..3 {
        s += &if r.n(3) == 0 { format!("pattern meter {}\n", 2 + r.n(4)) } else { "pattern\n".into() };
        let _ = p;
        for v in 0..9 {
            s += "voice\n"; s += "rows 0 1 2 3 4 5 6 7\n";
            for t in 0..8 { if r.n(3) == 0 {
                let m = if r.n(9) == 0 { -1 } else { 12 + r.n(116) as i32 };
                let off = if calm { 0.0 } else { [0.0, 0.0, 0.3, -0.3][r.n(4) as usize] };
                let fx = match r.n(10) { 1 | 2 if std::env::var("NOFX").is_ok() => String::new(), 0 => format!("T {}", r.n(12) * 32), 1 => "R 3".into(), 2 => "A 40".into(), _ => String::new() };
                s += &format!("note {t} {m} 80 {} {off} {fx}\n", [6.25, 25.0, 50.0, 100.0][r.n(4) as usize]);
            } }
            if v > 0 && r.n(5) == 0 { s += "link 0 8\n"; }
        }
    }
    let nofx = std::env::var("NOFX").is_ok();
    let song = Song::from_text(&s).ok_or(format!("bad song\n{s}"))?;
    let mut u = U::new(song);
    if seed % 3 == 0 { u.a.song.transpose = r.n(49) as i32 - 24; }
    u.a.player.hold = seed % 2 == 0 && std::env::var("NOHOLD").is_err();
    let mut all: Vec<MidiEvent> = vec![];
    for i in 0..len {
        if u.a.focus != noteline_core::app::Focus::Pattern { u.a.go_to(Area::Pattern); }
        let c = r.n(100);
        let what = c; if std::env::var("SEED").is_ok() { println!("step {i} key {c} now {:.3} at {:?} playing {}", u.now, u.at(), u.a.player.playing); }
        if c < 50 {
            let all_cols = r.n(2) == 0;
            let stopped = !u.a.player.playing;
            let want: Vec<u8> = { let mut v: Vec<u8> = u.a.cursor_notes().iter().filter(|n| n.at == CursorAt::Column || (all_cols && n.at == CursorAt::Tick))
                .filter(|n| (0..=127).contains(&n.sent) && (!all_cols || u.a.cols_in_view().contains(&n.track))).map(|n| n.sent as u8).collect(); v.sort(); v.dedup(); v };
            let any = u.a.cursor_notes().iter().any(|n| (!all_cols || u.a.cols_in_view().contains(&n.track)) && (n.at == CursorAt::Column || (all_cols && n.at == CursorAt::Tick)));
            all.append(&mut u.ev);
            let place = u.at();
            let (b, k) = if all_cols { (Button::B, Key::X) } else { (Button::A, Key::D) };
            if r.n(2) == 0 { u.tap(b) } else { u.key(k) }
            u.go(0.3);
            if stopped && any {
                let got: BTreeSet<u8> = u.ev.iter().filter(|e| e.is_on()).map(|e| e.msg[1]).collect();
                let got: Vec<u8> = got.into_iter().collect();
                if (if nofx { got != want } else { want.iter().any(|w| !got.contains(w)) }) && u.a.ring != 1 { let ev: Vec<String> = u.ev.iter().map(|e| format!("{:.2} {:x?}", e.t, e.msg)).collect(); println!("seed {seed}: vel focus {:?} {:?} now {:.2}\n{ev:?}", u.a.focus, u.a.ms_msg, u.now); return Err(format!("seed {seed} step {i}: {} at {place:?} struck {got:?}, the strip said {want:?}", if all_cols { "B" } else { "A" })); }
            }
        }
        else if c < 58 { u.tap(Button::X) }
        else if c < 66 { u.tap(Button::Y) }
        else if c < 70 { u.a.pad_down(Button::Y, u.now); u.go(0.8); u.a.pad_up(Button::Y, u.now); }
        else if c < 74 { u.key(Key::Space) }
        else if c < 78 { let d = u.now + 0.0; let _ = d; u.go(0.5 + r.n(20) as f64 * 0.1) }
        else if c < 82 { u.a.ring = r.n(7) as usize }
        else if c < 85 { let i = r.n(9) as usize; let t = &mut u.a.song.tracks[i]; t.mute = !t.mute; }
        else if c < 87 { let i = r.n(9) as usize; let t = &mut u.a.song.tracks[i]; t.solo = !t.solo; }
        else if c < 94 { u.key([Key::J, Key::K, Key::L, Key::Semicolon, Key::I, Key::O, Key::U, Key::P][r.n(8) as usize]) }
        else if c < 96 { let on = u.a.player.cue.on(); u.a.player.cue.set_on(!on); }
        else if c < 98 { u.a.player.cue.fire() }
        else { u.a.go_to(Area::Sequence); u.key([Key::Z, Key::K, Key::L][r.n(3) as usize]); u.a.go_to(Area::Pattern); u.a.perform = true; }
        u.go(0.02);
        // the strip's filled notes against what the MIDI has on now
        let on: BTreeSet<(u8, u8)> = u.a.player.sent_notes().iter().copied().collect();
        let near = |t: f64| (t - u.now).abs() < 0.03;
        let fill: BTreeSet<(u8, u8)> = u.a.player.sounding.iter().filter(|s| u.now >= s.t0 && u.now <= s.t1).map(|s| (s.ch, s.midi as u8)).collect();
        for k in on.symmetric_difference(&fill) {
            if u.a.player.sounding.iter().any(|s| (s.ch, s.midi as u8) == *k && (near(s.t0) || near(s.t1))) { continue; }
            let sd: Vec<String> = u.a.player.sounding.iter().filter(|s| (s.ch, s.midi as u8) == *k).map(|s| format!("{:.2}-{:.2} tr {}", s.t0, s.t1, s.track)).collect(); if std::env::var("SEED").is_ok() { for e in all.iter().chain(&u.ev).filter(|e| e.is_note() && (e.msg[0] & 15, e.msg[1]) == *k) { println!("   {:.3} {}", e.t, if e.is_on() { "on" } else { "off" }); } }
            if std::env::var("SEED").is_ok() { u.ev.clear(); let was = u.a.player.latched.len(); u.go(6.0); println!("  6 s later (latched {was}): {:?} on {:?}", u.ev.iter().map(|e| (e.t, e.msg)).collect::<Vec<_>>(), u.a.player.sent_notes()); }
            println!("  {seed} now {:.2} key {k:?} sounding {sd:?} latched {:?}", u.now, u.a.player.latched.iter().map(|l| (l.ch, l.pitch, l.on_at)).collect::<Vec<_>>());
            return Err(format!("seed {seed} step {i} (key {what}) t {:.2}: key {k:?} on by MIDI {} , filled {}; playing {} ring {} cue {}", u.now, on.contains(k), fill.contains(k), u.a.player.playing, u.a.ring, u.a.player.cue.on()));
        }
    }
    u.a.player.cue.set_on(false);
    if u.a.player.playing { u.key(Key::Space); }
    if !u.a.player.latched.is_empty() { u.key(Key::Space); }
    u.go(0.5);
    all.append(&mut u.ev);
    if !u.a.player.sent_notes().is_empty() { return Err(format!("seed {seed}: left on {:?}", u.a.player.sent_notes())); }
    // each note-on has its note-off, once
    let mut on = std::collections::HashMap::new();
    for e in all.iter().filter(|e| e.is_note()) {
        let n = on.entry((e.msg[0] & 15, e.msg[1])).or_insert(0);
        *n += if e.is_on() { 1 } else { -1 };
        if !(0..=1).contains(n) { return Err(format!("seed {seed}: key {:?} {} at {:.2}", (e.msg[0] & 15, e.msg[1]), if *n < 0 { "note-off with nothing on" } else { "struck while on" }, e.t)); }
    }
    Ok(())
}
fn fuzz(calm: bool, base: u64) {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
    let len: usize = std::env::var("LEN").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
    let fails: Vec<String> = (base..base + seeds).filter_map(|s| match std::panic::catch_unwind(|| run(s, len, calm)) { Ok(r) => r.err(), Err(_) => Some(format!("seed {s}: panic")) }).collect();
    assert!(fails.is_empty(), "{} of {seeds}:\n{}", fails.len(), fails.iter().take(25).cloned().collect::<Vec<_>>().join("\n"));
}
#[test] fn random_play_mode_strikes_what_the_strip_says() { fuzz(true, 0); }
#[test] fn random_play_mode_with_nudges() { fuzz(false, 5000); }
#[test]
fn one_seed() {
    let Some(seed) = std::env::var("SEED").ok().and_then(|v| v.parse().ok()) else { return };
    println!("{:?}", run(seed, 250, seed < 5000));
}
