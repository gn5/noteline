//! Bug hunt 3 (2026-11-21), playback: meters 1–7, ticks 1–9, big nudges, locks / loop seq, retime, ENTER, export.
use noteline_core::model::*;
use noteline_core::player::{Player, PlayMode};
use noteline_core::MidiEvent;

/// `meter` beats, `ticks` a beat, one note column; each pattern is its note lines; rows every tick plus the notes' times.
fn song(meter: u32, ticks: u32, seq: &str, pats: &[&str]) -> Song {
    let end = meter as f64 * 4.0;
    let grid = 4.0 / ticks as f64;
    let mut s = format!("tracker 1\nbpm 120\nmeter {meter} {ticks}\nloop -\nseq {seq}\ntrack 0 0 0\n");
    for p in pats {
        let mut rows: Vec<f64> = grid_times(0, key(end), key(grid)).into_iter().map(time_of).collect::<Vec<f64>>();
        for l in p.lines() { if let Some(t) = l.split_whitespace().nth(1).and_then(|x| x.parse::<f64>().ok()) { rows.push(t); } }
        rows.sort_by(|a, b| a.partial_cmp(b).unwrap());
        rows.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        s += &format!("pattern\nvoice\nrows {}\n{}\n", rows.iter().map(|r| format!("{r}")).collect::<Vec<_>>().join(" "), p);
    }
    Song::from_text(&s).unwrap()
}
fn run(p: &mut Player, s: &Song, from: f64, secs: f64) -> Vec<MidiEvent> {
    let mut out = vec![]; let mut now = from;
    while now < from + secs { now += 0.001; p.schedule(s, now); out.extend(p.drain(now)); }
    out
}
fn ons(ev: &[MidiEvent], pitch: u8) -> Vec<f64> { ev.iter().filter(|e| e.is_on() && e.msg[1] == pitch).map(|e| e.t).collect() }

/// A note nudged early (N+arrows go to half a tick: ±2 16ths with 1 tick a beat; text / exact up to ±6) is queued
/// only half a 16th + LOOKAHEAD before its bar, so its time is clamped to "now": it is heard late.
#[test]
fn early_nudge_on_row_0_is_heard_late() {
    let s = song(4, 1, "0 1", &["note 8 50 80 6.25 0", "note 0 60 80 6.25 -2"]);
    let mut p = Player::default();
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let ev = run(&mut p, &s, 0.0, 2.5);
    let sd = s.step_dur();
    let want = 0.05 + 14.0 * sd;                       // bar 2 at 0.05 + 16 sd, nudged 2 16ths early
    let got = ons(&ev, 60);
    assert_eq!(got.len(), 1);
    assert!((got[0] - want).abs() < 1e-6, "note nudged -2 on bar 2's first row: heard at {:.4} s, expected {want:.4} s ({:.1} ms late)", got[0], (got[0] - want) * 1000.0);
}

/// The same in the MIDI export: it schedules in 0.1 s steps, so even a −1 nudge at 60 bpm comes out late.
#[test]
fn export_early_nudge_is_late() {
    let mut s = song(4, 2, "0 1", &["note 8 50 80 6.25 0", "note 0 60 80 6.25 -1"]);
    s.bpm = 60.0;
    let smf = noteline_core::library::export_midi(&s);
    // walk the track: delta times, find the note-on of 60
    let trk = &smf[22..];
    let (mut i, mut tick) = (0usize, 0u32);
    let mut found = None;
    while i < trk.len() {
        let mut d = 0u32;
        loop { let b = trk[i]; i += 1; d = (d << 7) | (b & 0x7f) as u32; if b & 0x80 == 0 { break; } }
        tick += d;
        if trk[i] == 0xFF { let len = trk[i + 2] as usize; if trk[i + 1] == 0x2F { break; } i += 3 + len; continue; }
        let m = &trk[i..i + 3]; i += 3;
        if m[0] & 0xF0 == 0x90 && m[1] == 60 && m[2] > 0 { found = Some(tick); }
    }
    let want = 16 * 120 - 120;                            // bar 2 (16 16ths of 120 ticks) less one 16th
    assert_eq!(found, Some(want), "exported note-on tick {found:?}, expected {want}");
}

/// A tempo change (host automation) early in a bar drops a note of the previous bar nudged late into this one:
/// `retime` cuts what has not started, but queues again only from the current bar.
#[test]
fn retime_drops_late_nudged_note_from_previous_bar() {
    let mut s = song(4, 4, "0 1", &["note 15 60 80 6.25 2", "note 8 70 80 6.25 0"]);
    let mut p = Player::default();
    p.start_at(&s, 0, 0.0, 0.0);
    let mut ev = run(&mut p, &s, 0.0, 2.05);           // bar 2 starts at 2.0 s; the nudged note is due at 2.125 s
    s.bpm = 110.0;
    ev.extend(run(&mut p, &s, 2.05, 2.0));
    assert_eq!(ons(&ev, 60).len(), 1, "the note of bar 1 nudged into bar 2 was never played after the tempo change: {:?}", ons(&ev, 60));
    assert_eq!(ons(&ev, 70).len(), 1);
}

/// An end lock right after a note nudged late: the note is heard past the lock, after the jump back, as a 0.5 ms click.
#[test]
fn note_nudged_past_end_lock_is_a_click() {
    let s = song(4, 4, "0", &["note 0 50 80 6.25 0\nnote 7 60 80 6.25 1.5"]);
    let mut p = Player::default();
    p.lock_end = Some((0, key(8.0)));
    p.start(&s, 0, 0, PlayMode::Locks, 0, 0.0);
    let ev = run(&mut p, &s, 0.0, 2.5);
    let notes: Vec<&MidiEvent> = ev.iter().filter(|e| e.is_note() && e.msg[1] == 60).collect();
    let Some(on) = notes.iter().find(|e| e.is_on()).map(|e| e.t) else { return };   // dropped: no click
    let off = notes.iter().find(|e| !e.is_on()).unwrap().t;
    assert!(off - on > 0.01, "the note lasts {:.2} ms (on {on:.4}, off {off:.4}), the loop point is {:.4}", (off - on) * 1000.0, 0.05 + 8.0 * s.step_dur());
}

/// ENTER in "tick" mode plays the notes within ±½ 16th: with 9 ticks a beat (4/9 16th apart) that is the
/// neighbouring tick too.
#[test]
fn tick_audition_with_9_ticks_takes_the_next_tick() {
    let r: Vec<String> = grid_times(0, key(16.0), key(4.0 / 9.0)).into_iter().map(time_of).collect::<Vec<f64>>().iter().map(|t| format!("{}", (t * 10000.0).round() / 10000.0)).collect();
    let rows = r.join(" ");
    let t1 = (4.0f64 / 9.0 * 10000.0).round() / 10000.0;
    let text = format!("tracker 1\nbpm 120\nmeter 4 9\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows {rows}\nnote 0 60 80 6.25 0\nvoice\nrows {rows}\nnote {t1} 64 80 6.25 0\n");
    let s = Song::from_text(&text).unwrap();
    let mut a = noteline_core::App::new(s);
    a.cur_v = 0; a.set_row(0);
    let got: Vec<i32> = a.audition_notes(noteline_core::app::Audition::Tick).iter().map(|(_, n, _)| n.midi).collect();
    assert_eq!(got, vec![60], "ENTER (tick) on tick 0 also plays column 2's note on the next tick (4/9 of a 16th later)");
}

// ---------- fuzz: random meters / ticks / nudges / fx / modes, the fuzz_midi checks ----------

struct Rng(u64);
impl Rng {
    fn n(&mut self, m: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % m.max(1) }
    fn f(&mut self) -> f64 { self.n(1_000_000) as f64 / 1_000_000.0 }
}

#[derive(Default)]
struct Synth { on: std::collections::BTreeMap<(u8, u8), usize>, bend: [u16; 16], last_t: f64, problems: Vec<String> }
impl Synth {
    fn take(&mut self, evs: &[MidiEvent], when: &str) {
        if std::env::var("DUMP").is_ok() { for e in evs { if e.msg[0] & 0xF0 == 0xE0 || e.is_note() { eprintln!("  {:.4} {:?} [{when}]", e.t, e.msg); } } }
        for e in evs {
            let rpn = e.msg[0] & 0xF0 == 0xB0 && [101, 100, 6, 38].contains(&e.msg[1]);
            if e.t + 1e-9 < self.last_t && !(rpn && std::env::var("IGN").is_ok()) { self.problems.push(format!("{when}: out of order {} after {} {:?}", e.t, self.last_t, e.msg)); }
            if !e.t.is_finite() { self.problems.push(format!("{when}: time {}", e.t)); }
            self.last_t = self.last_t.max(e.t);
            let (st, ch, a, b) = (e.msg[0] & 0xF0, e.msg[0] & 15, e.msg[1], e.msg[2]);
            if a > 127 || b > 127 { self.problems.push(format!("{when}: data byte out of range {:?}", e.msg)); }
            match st {
                0x90 if b > 0 => {
                    let c = self.on.entry((ch, a)).or_default();
                    if *c > 0 { self.problems.push(format!("{when}: ch {ch} note {a} on while on (t {:.4})", e.t)); }
                    *c += 1;
                }
                0x80 | 0x90 => { if let Some(c) = self.on.get_mut(&(ch, a)) { *c = c.saturating_sub(1); } }
                0xB0 => {}
                0xE0 => self.bend[ch as usize] = a as u16 | (b as u16) << 7,
                _ => self.problems.push(format!("{when}: unexpected status {:?}", e.msg)),
            }
        }
    }
}

fn random_song(r: &mut Rng) -> Song {
    let meter = 1 + r.n(7) as u32;
    let ticks = 1 + r.n(9) as u32;
    let end = meter as f64 * 4.0;
    let grid = 4.0 / ticks as f64;
    let npat = 1 + r.n(3) as usize;
    let nseq = 1 + r.n(5) as usize;
    let seq: Vec<String> = (0..nseq).map(|_| r.n(npat as u64).to_string()).collect();
    let ntr = 1 + r.n(3) as usize;
    let cc_col = r.n(3) == 0;
    let mut s = format!("tracker 1\nbpm {}\nmeter {meter} {ticks}\n", [60, 97, 120, 174, 240][r.n(5) as usize]);
    if r.n(3) == 0 && nseq > 1 { let a = r.n(nseq as u64); let b = a + r.n(nseq as u64 - a); s += &format!("loop {a} {b}\n"); } else { s += "loop -\n"; }
    s += &format!("seq {}\n", seq.join(" "));
    for i in 0..ntr { s += &format!("track 0 {} {}\n", r.n(12), i % 2); }
    if cc_col { s += "track 0 0 2 cc 74\n"; }
    for _ in 0..npat {
        s += "pattern\n";
        for _ in 0..ntr {
            let mut rows = grid_times(0, key(end), key(grid)).into_iter().map(time_of).collect::<Vec<f64>>();
            let mut notes = vec![];
            for _ in 0..r.n(6) {
                let t = if r.n(2) == 0 { rows[r.n(rows.len() as u64) as usize] } else { ((r.f() * end) * 10000.0).floor() / 10000.0 };
                let off = match r.n(4) { 0 => 0.0, 1 => r.f() * 12.0 - 6.0, 2 => [-6.0, 6.0, -2.0, 2.0][r.n(4) as usize], _ => r.f() - 0.5 };
                let off = (off * 10000.0f64).round() / 10000.0;
                let pitch = [48, 50, 52, 55, 60][r.n(5) as usize];
                let len = [1.0, 6.25, 25.0, 100.0, 3.3333][r.n(5) as usize];
                let fx = match r.n(8) { 0 => " R 3".to_string(), 1 => " O 2".into(), 2 => format!(" C {}", r.n(100)), 3 => " B 2".into(), 4 => " G -3".into(), _ => String::new() };
                rows.push(t);
                notes.push(format!("note {t} {pitch} {} {len} {off}{fx}", 1 + r.n(100)));
            }
            rows.sort_by(|a, b| a.partial_cmp(b).unwrap());
            rows.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
            s += &format!("voice\nrows {}\n{}\n", rows.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "), notes.join("\n"));
        }
        if cc_col {
            let rows = grid_times(0, key(end), key(grid)).into_iter().map(time_of).collect::<Vec<f64>>();
            s += &format!("voice\nrows {}\n", rows.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "));
            for _ in 0..r.n(4) { s += &format!("point {} {} {}\n", rows[r.n(rows.len() as u64) as usize], r.n(128), r.n(101)); }
        }
    }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song text:\n{s}"))
}

fn fuzz_run(seed: u64, len: usize) -> Vec<String> {
    let mut r = Rng(seed.wrapping_mul(2654435761).wrapping_add(99));
    let mut s = random_song(&mut r);
    let mut p = Player::default();
    p.built_in_sounds = r.n(2) == 0;
    let mut synth = Synth { bend: [8192; 16], ..Synth::default() };
    let mut now = 1.0;
    let mut log = vec![format!("meter {} ticks {} bpm {} seq {:?} loop {:?}", s.beats_per_bar, s.ticks, s.bpm, s.seq, s.loop_range)];
    for _ in 0..len {
        let c = r.n(100);
        let what = if c < 8 {
            let mode = PlayMode::ALL[r.n(6) as usize];
            let slot = r.n(s.seq.len() as u64) as usize;
            let ct = r.f() * time_of(s.bar_end());
            if r.n(2) == 0 { p.lock_start = Some((r.n(s.seq.len() as u64) as usize, key(r.f() * time_of(s.bar_end())))); } else { p.lock_start = None; }
            if r.n(2) == 0 { p.lock_end = Some((r.n(s.seq.len() as u64) as usize, key(r.f() * time_of(s.bar_end())))); } else { p.lock_end = None; }
            p.lead = [0.0, 0.05, 0.12][r.n(3) as usize];
            if p.playing { p.stop(now); }
            p.start(&s, slot, key(ct), mode, r.n(5) as u32, now);
            format!("start {mode:?} slot {slot} t {ct:.3} locks {:?} {:?}", p.lock_start, p.lock_end)
        } else if c < 11 {
            let slot = r.n(s.seq.len() as u64) as usize; let t = r.f() * time_of(s.bar_end());
            p.start_at(&s, slot, t, now); format!("start_at {slot} {t:.3}")
        } else if c < 13 { p.stop(now); "stop".into() }
        else if c < 16 { s.bpm = [60.0, 97.0, 120.0, 174.0, 240.0][r.n(5) as usize]; format!("bpm {}", s.bpm) }
        else if c < 18 {
            let tr = r.n(s.tracks.len() as u64) as usize;
            let n = Note { midi: 40 + r.n(30) as i32, vel: 80, len: len_of_pct(25.0), off: key(0.0), fx: if r.n(2) == 0 { vec![Fx { kind: FxKind::Bnd, val: 3 }] } else { vec![] } };
            if s.tracks[tr].cc().is_none() { p.latch(&s, tr, &n, 0, None, now); }
            "latch".into()
        } else if c < 19 { p.release_latched(now); "release".into() }
        else {
            let dt = [0.001, 0.004, 0.016, 0.05, 0.3, 1.0][r.n(6) as usize];
            let end = now + dt;
            while now < end { now += 0.001; p.schedule(&s, now); let e = p.drain(now); synth.take(&e, "play"); }
            continue;
        };
        log.push(what);
        now += 0.0005;
        p.schedule(&s, now);
        let e = p.drain(now);
        synth.take(&e, log.last().unwrap());
    }
    p.stop(now);
    p.release_latched(now);
    for _ in 0..2000 { now += 0.002; p.schedule(&s, now); let e = p.drain(now); synth.take(&e, "after stop"); }
    let mut out = synth.problems;
    let stuck: Vec<_> = synth.on.iter().filter(|(_, c)| **c > 0).map(|(k, _)| *k).collect();
    if !stuck.is_empty() { out.push(format!("stuck after stop: {stuck:?}")); }
    for (ch, b) in synth.bend.iter().enumerate() { if *b != 8192 && std::env::var("IGN").is_err() { out.push(format!("ch {ch} left bent ({b})")); } }
    if !out.is_empty() { out.push(format!("actions: {:?} ... {:?}", &log[..1], &log[log.len().saturating_sub(8)..])); }
    out
}

#[test]
fn fuzz_meters_ticks_nudges() {
    let start: u64 = std::env::var("START").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(40);
    let len: usize = std::env::var("LEN").ok().and_then(|s| s.parse().ok()).unwrap_or(300);
    let mut bad = vec![];
    for seed in start..start + seeds {
        let res = std::panic::catch_unwind(|| fuzz_run(seed, len));
        match res {
            Ok(p) if p.is_empty() => {}
            Ok(p) => bad.push(format!("seed {seed}:\n  {}", p.iter().take(5).cloned().collect::<Vec<_>>().join("\n  "))),
            Err(e) => bad.push(format!("seed {seed}: panic {:?}", e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())))),
        }
    }
    assert!(bad.is_empty(), "{} of {seeds} runs went wrong:\n{}", bad.len(), bad.join("\n"));
}

/// A bend note right where play starts (host start_at, Space, retime): the RPN 0 (bend range) is stamped 2 ms before
/// the note, before what has already been handed out: out of time order.
#[test]
fn rpn_before_a_bend_at_the_start_is_stamped_in_the_past() {
    let s = song(4, 4, "0", &["note 0 60 80 25 0 B 2"]);
    let mut p = Player::default();
    let _ = p.drain(1.0);                                    // the shell has handed out everything up to 1.0 s
    p.start_at(&s, 0, 0.0, 1.0);
    let ev = p.drain(1.001);
    let early: Vec<_> = ev.iter().filter(|e| e.t < 1.0 - 1e-9).map(|e| (e.t, e.msg)).collect();
    assert!(early.is_empty(), "events stamped before the time already drained (1.0 s): {early:?}");
}

/// ENTER on a column whose earlier ENTER note was bent: the release queues the centre 4 ms ahead and clears the
/// channel's bent bit; a stop within those 4 ms (host stop, Space) drops the queued centre and, the bit gone, sends none.
#[test]
fn stop_right_after_enter_leaves_the_channel_bent() {
    let s = song(4, 4, "0", &["note 0 60 80 25 0"]);
    let mut p = Player::default();
    let bent = Note { midi: 60, vel: 80, len: len_of_pct(25.0), off: key(0.0), fx: vec![Fx { kind: FxKind::Bnd, val: 3 }] };
    let plain = Note { midi: 62, vel: 80, len: len_of_pct(25.0), off: key(0.0), fx: vec![] };
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut ev = run(&mut p, &s, 0.0, 0.2);
    p.latch(&s, 0, &bent, 0, None, 0.2);
    ev.extend(run(&mut p, &s, 0.2, 0.5));                  // bent up and held
    p.latch(&s, 0, &plain, 0, None, 0.7);                  // the column's next ENTER note: the bent one stops
    ev.extend(p.drain(0.701));
    p.stop(0.701);                                         // a millisecond later: stop
    ev.extend(run(&mut p, &s, 0.701, 0.5));
    let last = ev.iter().rev().find(|e| e.msg[0] == 0xE0).map(|e| e.msg[1] as u16 | (e.msg[2] as u16) << 7);
    assert_eq!(last, Some(8192), "the channel's last pitch bend: {last:?} (not back to the centre)");
}

/// The host's bar → slot (`slot_for_bar`) agrees with what playback reaches by itself, in any meter, with a loop.
#[test]
fn slot_for_bar_matches_playback_with_loop_and_meter() {
    for meter in 1..=7 {
        let mut s = song(meter, 3, "0 1 2 3 0", &["note 0 40 80 1 0", "note 0 41 80 1 0", "note 0 42 80 1 0", "note 0 43 80 1 0"]);
        s.loop_range = Some((1, 3));
        let mut p = Player::default();
        p.start_at(&s, 0, 0.0, 0.0);
        let ev = run(&mut p, &s, 0.0, s.bar_dur() * 9.5);
        let played: Vec<u8> = ev.iter().filter(|e| e.is_on()).map(|e| e.msg[1]).collect();
        let want: Vec<u8> = (0..played.len() as u64).map(|b| 40 + s.seq[p.slot_for_bar(&s, b)] as u8).collect();
        assert_eq!(played, want, "meter {meter}");
    }
}
