//! Bug hunt 4 (2026-11-22): the player's ticks and time.
use noteline_core::model::*;
use noteline_core::player::{Player, PlayMode};
use noteline_core::MidiEvent;

fn song(meter: u32, ticks: u32, seq: &str, pats: &[&str]) -> Song {
    let end = meter as f64 * 4.0;
    let grid = 4.0 / ticks as f64;
    let mut s = format!("tracker 1\nbpm 120\nmeter {meter} {ticks}\nloop -\nseq {seq}\ntrack 0 0 0\n");
    for p in pats {
        let mut rows: Vec<f64> = grid_times(0, key(end), key(grid)).into_iter().map(time_of).collect::<Vec<f64>>().iter().map(|t| (t * 10000.0).round() / 10000.0).collect();
        for l in p.lines() { if let Some(t) = l.split_whitespace().nth(1).and_then(|x| x.parse::<f64>().ok()) { rows.push(t); } }
        rows.sort_by(|a, b| a.partial_cmp(b).unwrap());
        rows.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        s += &format!("pattern\nvoice\nrows {}\n{}\n", rows.iter().map(|r| format!("{r}")).collect::<Vec<_>>().join(" "), p);
    }
    Song::from_text(&s).unwrap()
}
fn run(p: &mut Player, s: &Song, from: f64, secs: f64, dt: f64) -> Vec<MidiEvent> {
    let mut out = vec![]; let mut now = from;
    while now < from + secs { now += dt; p.schedule(s, now); out.extend(p.drain(now)); }
    out
}
fn ons(ev: &[MidiEvent]) -> Vec<(f64, u8)> { ev.iter().filter(|e| e.is_on()).map(|e| (e.t, e.msg[1])).collect() }

/// Expected note-ons for straight play from slot 0, bar 0 at `t0`: (time, pitch).
fn expected(s: &Song, t0: f64, bars: usize) -> Vec<(f64, u8)> {
    let sd = s.step_dur();
    let mut out = vec![];
    for b in 0..bars {
        let slot = b % s.seq.len();
        let start = t0 + b as f64 * s.bar_dur();
        for v in &s.patterns[s.seq[slot]] {
            for (k, n) in &v.notes { out.push(((start + (time_of(*k + n.off)) * sd).max(t0), n.midi as u8)); }
        }
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap());
    out
}
fn compare(got: &[(f64, u8)], want: &[(f64, u8)], what: &str) {
    let mut g = got.to_vec(); g.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = g.len().min(want.len());
    for i in 0..n {
        assert!(g[i].1 == want[i].1 && (g[i].0 - want[i].0).abs() < 1e-6, "{what}: note {i}: got {:?}, want {:?}", g[i], want[i]);
    }
    assert_eq!(g.len(), want.len(), "{what}: count");
}

#[test]
fn long_run_odd_ticks_and_meters_no_drift() {
    for (meter, ticks, bpm) in [(7, 7, 97.0), (5, 9, 133.0), (3, 5, 61.0), (7, 3, 174.0)] {
        let end = meter as f64 * 4.0; let g = 4.0 / ticks as f64;
        let times = grid_times(0, key(end), key(g)).into_iter().map(time_of).collect::<Vec<f64>>();
        let p0: String = times.iter().enumerate().step_by(2).map(|(i, t)| format!("note {} {} 80 1 0\n", (t * 10000.0).round() / 10000.0, 40 + i % 30)).collect();
        let mut s = song(meter, ticks, "0", &[&p0]);
        s.bpm = bpm;
        let mut p = Player::default();
        p.start_at(&s, 0, 0.0, 1.0);
        let bars = 300;
        let secs = bars as f64 * s.bar_dur();
        let ev = run(&mut p, &s, 1.0, secs - 0.2, 0.0037);
        let got = ons(&ev);
        let want: Vec<_> = expected(&s, 1.0, bars).into_iter().filter(|x| x.0 <= 1.0 + secs - 0.2).collect();
        compare(&got, &want, &format!("meter {meter} ticks {ticks}"));
    }
}

/// Expected note-ons over segments (slot, from, to) played back to back from `t0` (rows in [from, to), heard ≥ t0, < cut).
fn seg_expected(s: &Song, t0: f64, segs: &[(usize, f64, f64)], upto: f64) -> Vec<(f64, u8)> {
    let sd = s.step_dur();
    let mut out = vec![]; let mut at = t0;
    let mut i = 0;
    while at < upto {
        let (slot, a, b) = segs[i % segs.len()];
        let cut = b < time_of(s.bar_end()) - 1e-9;
        for v in &s.patterns[s.seq[slot]] {
            for (k, n) in &v.notes {
                let r = time_of(*k);
                if r < a - 1e-6 || r >= b - 1e-6 { continue; }
                let h = at + (r - a + time_of(n.off)) * sd;
                if cut && h >= at + (b - a) * sd { continue; }
                if h <= upto { out.push((h.max(t0), n.midi as u8)); }
            }
        }
        at += (b - a) * sd; i += 1;
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap());
    out
}

#[test]
fn lock_loop_times() {
    for (ticks, ls, le) in [(4, (0usize, 4.0), (1usize, 8.0)), (3, (0, 4.0 / 3.0 * 4.0), (0, 4.0 / 3.0 * 10.0)), (7, (1, 4.0 / 7.0 * 5.0), (2, 4.0 / 7.0 * 3.0))] {
        let g = 4.0 / ticks as f64;
        let mk = |base: usize| -> String { grid_times(0, key(16.0), key(g)).into_iter().map(time_of).collect::<Vec<f64>>().iter().enumerate().map(|(i, t)| format!("note {} {} 80 0.5 0\n", (t * 10000.0).round() / 10000.0, base + i % 20)).collect() };
        let (a, b, c) = (mk(30), mk(60), mk(90));
        let s = song(4, ticks, "0 1 2", &[&a, &b, &c]);
        let lt = time_of(key(ls.1)); let et = time_of(key(le.1));
        let mut p = Player::default();
        p.lock_start = Some((ls.0, key(lt))); p.lock_end = Some((le.0, key(et)));
        p.start(&s, 0, 0, PlayMode::Locks, 0, 1.0);
        let ev = run(&mut p, &s, 1.0, 6.0, 0.001);
        let mut segs = vec![];
        let mut slot = ls.0; let mut from = lt;
        loop { if slot == le.0 { segs.push((slot, from, et)); break; } segs.push((slot, from, 16.0)); slot += 1; from = 0.0; }
        let want = seg_expected(&s, 1.05, &segs, 6.8);
        let got: Vec<_> = ons(&ev);
        let n = want.iter().filter(|w| w.0 <= 6.8).count().min(got.len());
        compare(&got[..n], &want[..n], &format!("ticks {ticks}"));
    }
}

struct Rng(u64);
impl Rng {
    fn n(&mut self, m: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % m.max(1) }
    fn f(&mut self) -> f64 { self.n(1_000_000) as f64 / 1_000_000.0 }
}

/// Tempo changes mid-bar (a host's automation): every note heard once, at the time its place in the song comes round.
fn retime_case(seed: u64, max_off: f64) -> Result<(), String> { retime_case2(seed, max_off, false) }
fn retime_case2(seed: u64, max_off: f64, inside: bool) -> Result<(), String> {
    let mut r = Rng(seed * 7919 + 13);
    let meter = 1 + r.n(7) as u32; let ticks = 1 + r.n(9) as u32;
    let end = meter as f64 * 4.0; let g = 4.0 / ticks as f64;
    let npat = 1 + r.n(3) as usize;
    let mut pats = vec![];
    let mut pitch = 20u8;
    for _ in 0..npat {
        let mut txt = String::new();
        let mut used = vec![];
        for t in grid_times(0, key(end), key(g)).into_iter().map(time_of).collect::<Vec<f64>>() {
            if r.n(2) == 0 { continue; }
            let t = (t * 10000.0).round() / 10000.0;
            if used.contains(&pitch) { continue; }
            let off = ((r.f() * 2.0 - 1.0) * max_off.abs() * 10000.0).round() / 10000.0;
            let off = if inside { off.clamp(-t, end - 0.01 - t) } else if max_off < 0.0 { -off.abs() } else { off };
            txt += &format!("note {t} {pitch} 80 0.5 {off}\n"); used.push(pitch);
            pitch += 1; if pitch > 120 { pitch = 20; }
        }
        pats.push(txt);
    }
    let seq: Vec<String> = (0..1 + r.n(4)).map(|_| r.n(npat as u64).to_string()).collect();
    let refs: Vec<&str> = pats.iter().map(|s| s.as_str()).collect();
    let mut s = song(meter, ticks, &seq.join(" "), &refs);
    s.bpm = 120.0;
    let mut p = Player::default();
    let t0 = 1.0;
    p.start_at(&s, 0, 0.0, t0);
    // tempo segments: (time, position in 16ths, step dur)
    let mut segs = vec![(t0, 0.0, s.step_dur())];
    let mut ev = vec![];
    let mut now = t0;
    let total = 8.0;
    let mut next_change = t0 + 0.2 + r.f();
    while now < t0 + total {
        now += 0.001;
        if now >= next_change {
            let (ta, pa, sd) = *segs.last().unwrap();
            let pos = pa + (now - ta) / sd;
            s.bpm = [60.0, 90.0, 120.0, 150.0, 200.0, 240.0][r.n(6) as usize];
            segs.push((now, pos, s.step_dur()));
            next_change = now + 0.02 + r.f() * 1.2;
        }
        p.schedule(&s, now);
        ev.extend(p.drain(now));
    }
    let horizon = now - 0.4;
    let time_of_pos = |pp: f64| -> f64 {
        let i = segs.iter().rposition(|x| x.1 <= pp + 1e-9).unwrap_or(0);
        let (ta, pa, sd) = segs[i];
        (ta + (pp - pa) * sd).max(t0)
    };
    let barlen = time_of(s.bar_end());
    let mut want = vec![]; let mut info: Vec<(u8, usize, f64, f64)> = vec![];
    for b in 0..200 {
        let slot = b % s.seq.len();
        for v in &s.patterns[s.seq[slot]] {
            for (k, n) in &v.notes {
                let pp = b as f64 * barlen + time_of(*k + n.off);
                let t = time_of_pos(pp);
                if t <= horizon { want.push((t, n.midi as u8)); info.push((n.midi as u8, b, time_of(*k), time_of(n.off))); }
            }
        }
    }
    want.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut got: Vec<_> = ons(&ev).into_iter().filter(|x| x.0 <= horizon).collect();
    got.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let segtxt = format!("meter {meter} ticks {ticks} seq {:?} changes {:?}", s.seq, segs.iter().map(|x| (format!("{:.3}", x.0), format!("{:.2}", x.1), format!("{:.4}", x.2))).collect::<Vec<_>>());
    // match each wanted to a got of the same pitch closest in time
    let mut g2 = got.clone();
    for w in &want {
        let Some(i) = g2.iter().enumerate().filter(|(_, x)| x.1 == w.1).min_by(|a, b| (a.1 .0 - w.0).abs().partial_cmp(&(b.1 .0 - w.0).abs()).unwrap()).map(|(i, _)| i) else { return Err(format!("missing pitch {} at {:.4}; {segtxt}", w.1, w.0)) };
        if (g2[i].0 - w.0).abs() > 1e-6 && (w.0 - horizon).abs() > 0.05 { return Err(format!("pitch {} at {:.4}, want {:.4} src {:?}; {segtxt}", w.1, g2[i].0, w.0, info.iter().filter(|x| x.0 == w.1).collect::<Vec<_>>())); }
        g2.remove(i);
    }
    let extra: Vec<_> = g2.iter().filter(|x| x.0 < horizon - 0.05).collect();
    if !extra.is_empty() { return Err(format!("extra notes {extra:?}; {segtxt}")); }
    Ok(())
}

#[test]
fn retime_fuzz_on_grid() {
    let bad: Vec<String> = (0..60).filter_map(|s| retime_case(s, 0.0).err().map(|e| format!("seed {s}: {e}"))).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
#[test]
fn retime_fuzz_nudged() {
    let bad: Vec<String> = (0..60).filter_map(|s| retime_case(s, 0.45).err().map(|e| format!("seed {s}: {e}"))).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
#[test]
fn retime_fuzz_big_nudges() {
    let bad: Vec<String> = (0..200).filter_map(|s| retime_case(s, 3.0).err().map(|e| format!("seed {s}: {e}"))).collect();
    assert!(bad.is_empty(), "{} bad:\n{}", bad.len(), bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
}
#[test]
fn retime_fuzz_big_nudges_inside_bar() {
    let bad: Vec<String> = (0..300).filter_map(|s| retime_case2(s, 3.0, true).err().map(|e| format!("seed {s}: {e}"))).collect();
    assert!(bad.is_empty(), "{} bad:\n{}", bad.len(), bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
}
#[test]
fn retime_fuzz_early_nudges() {
    let bad: Vec<String> = (0..300).filter_map(|s| retime_case(s, -3.0).err().map(|e| format!("seed {s}: {e}"))).collect();
    assert!(bad.is_empty(), "{} bad:\n{}", bad.len(), bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
}

/// A note nudged late over the bar line keeps its old-tempo time after a tempo change, while the bar it lands in is
/// queued again at the new tempo: it is heard after a note that comes after it in the song.
#[test]
fn retime_late_nudged_note_keeps_old_tempo_and_swaps_order() {
    let mut s = song(4, 4, "0 1", &["note 15 60 80 1 2", "note 2 70 80 1 0"]);
    s.bpm = 60.0;
    let mut p = Player::default();
    p.start_at(&s, 0, 0.0, 0.0);
    let mut ev = run(&mut p, &s, 0.0, 4.02, 0.001);            // bar 2 starts at 4.0 s
    s.bpm = 300.0;                                              // at 16.08 16ths
    ev.extend(run(&mut p, &s, 4.02, 1.0, 0.001));
    let t = |pitch: u8| ev.iter().find(|e| e.is_on() && e.msg[1] == pitch).map(|e| e.t).unwrap();
    let (a, b) = (t(60), t(70));
    let want_a = 4.02 + (17.0 - 16.08) * 0.05;
    assert!(a < b && (a - want_a).abs() < 1e-3, "note at 17 16ths heard at {a:.4} s (want {want_a:.4}), the note at 18 16ths at {b:.4} s");
}

fn smf_events(smf: &[u8]) -> Vec<(u32, [u8; 3])> {
    let trk = &smf[22..];
    let (mut i, mut tick) = (0usize, 0u32);
    let mut out = vec![];
    while i < trk.len() {
        let mut d = 0u32;
        loop { let b = trk[i]; i += 1; d = (d << 7) | (b & 0x7f) as u32; if b & 0x80 == 0 { break; } }
        tick += d;
        if trk[i] == 0xFF { let len = trk[i + 2] as usize; if trk[i + 1] == 0x2F { break; } i += 3 + len; continue; }
        let m = [trk[i], trk[i + 1], trk[i + 2]]; i += 3;
        out.push((tick, m));
    }
    out
}

fn export_case(seed: u64) -> Result<(), String> {
    let mut r = Rng(seed * 104729 + 7);
    let meter = 1 + r.n(7) as u32; let ticks = 1 + r.n(9) as u32;
    let end = meter as f64 * 4.0; let g = 4.0 / ticks as f64;
    let npat = 1 + r.n(3) as usize;
    let mut pats = vec![];
    for _ in 0..npat {
        let mut txt = String::new();
        for t in grid_times(0, key(end), key(g)).into_iter().map(time_of).collect::<Vec<f64>>() {
            if r.n(3) != 0 { continue; }
            let t = (t * 10000.0).round() / 10000.0;
            let off = match r.n(3) { 0 => 0.0, _ => ((r.f() * 2.0 - 1.0) * 2.0 * 10000.0).round() / 10000.0 };
            let fx = match r.n(6) { 0 => " R 3", 1 => " O 2", 2 => " B 2", 3 => " G -3", _ => "" };
            txt += &format!("note {t} {} 80 {} {off}{fx}\n", 40 + r.n(20), [1.0, 6.25, 12.5, 30.0][r.n(4) as usize]);
        }
        pats.push(txt);
    }
    let seq: Vec<String> = (0..1 + r.n(4)).map(|_| r.n(npat as u64).to_string()).collect();
    let refs: Vec<&str> = pats.iter().map(|s| s.as_str()).collect();
    let mut s = song(meter, ticks, &seq.join(" "), &refs);
    s.bpm = [60.0, 97.0, 120.0, 174.0][r.n(4) as usize];
    let smf = noteline_core::library::export_midi(&s);
    let ex: Vec<(u32, [u8; 3])> = smf_events(&smf).into_iter().filter(|e| e.1[0] & 0xF0 == 0x90 && e.1[2] > 0).collect();
    // playback: once through, from 1.0 s, in 1 ms steps
    let t0 = 1.0; let endt = t0 + s.seq.len() as f64 * s.bar_dur();
    let mut p = Player::default();
    p.until = Some(endt);
    p.start_at(&s, 0, 0.0, t0);
    let mut ev = vec![]; let mut now = t0;
    while now < endt + 1.0 { now += 0.001; p.schedule(&s, now); ev.extend(p.drain(now)); }
    let tps = s.bpm / 60.0 * 480.0;
    let pl: Vec<(u32, [u8; 3])> = ev.iter().filter(|e| e.is_on() && e.t < endt - 1e-9).map(|e| ((((e.t - t0) * tps).round().max(0.0)) as u32, e.msg)).collect();
    let mut a = ex.clone(); a.sort(); let mut b = pl.clone(); b.sort();
    if a != b {
        let only_ex: Vec<_> = a.iter().filter(|x| !b.contains(x)).take(4).collect();
        let only_pl: Vec<_> = b.iter().filter(|x| !a.contains(x)).take(4).collect();
        return Err(format!("meter {meter} ticks {ticks} bpm {} seq {:?}: export only {only_ex:?}, playback only {only_pl:?}", s.bpm, s.seq));
    }
    Ok(())
}

#[test]
fn export_matches_playback() {
    let bad: Vec<String> = (0..150).filter_map(|s| export_case(s).err().map(|e| format!("seed {s}: {e}"))).collect();
    assert!(bad.is_empty(), "{} bad:\n{}", bad.len(), bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
}

/// A roll (RL2) on a note one tick long with 3 ticks a beat (4/3 16th): its hits are half a 16th apart, so the last
/// one starts at 1 16th and lasts 0.4: it still sounds when the next note of the column (at 4/3) starts.
#[test]
fn roll_last_hit_outlasts_its_note() {
    let s = song(4, 3, "0", &["note 0 60 80 8.3333 0 O 2\nnote 1.3333 62 80 6.25 0"]);
    let mut p = Player::default();
    p.start_at(&s, 0, 0.0, 0.0);
    let ev = run(&mut p, &s, 0.0, 1.0, 0.001);
    let last_off = ev.iter().filter(|e| e.is_note() && !e.is_on() && e.msg[1] == 60).map(|e| e.t).fold(0.0, f64::max);
    let next_on = ev.iter().find(|e| e.is_on() && e.msg[1] == 62).unwrap().t;
    let note_end = 1.3333 * s.step_dur();
    assert!(last_off <= note_end + 1e-4, "the roll's last hit ends at {last_off:.4} s, its note at {note_end:.4} s; the next note starts at {next_on:.4} s");
}

fn heard(s: &Song) -> Vec<(usize, usize, i64, u8)> {
    let mut out = vec![];
    for (pi, p) in s.patterns.iter().enumerate() { for (vi, v) in p.iter().enumerate() {
        for (k, n) in &v.notes { out.push((pi, vi, ((time_of(*k + n.off)) * 1000.0).round() as i64, n.midi as u8)); }
    } }
    out.sort(); out
}
fn regrid_case(seed: u64) -> Result<(), String> {
    let mut r = Rng(seed * 31337 + 5);
    let meter = 1 + r.n(7) as u32; let ticks = 1 + r.n(9) as u32;
    let end = meter as f64 * 4.0;
    let mut txt = String::new();
    let mut rows: Vec<f64> = grid_times(0, key(end), key(4.0 / ticks as f64)).into_iter().map(time_of).collect::<Vec<f64>>().iter().map(|t| (t * 10000.0).round() / 10000.0).collect();
    for _ in 0..(1 + r.n(10)) {
        let t = if r.n(2) == 0 { rows[r.n(rows.len() as u64) as usize] } else { ((r.f() * end) * 10000.0).floor() / 10000.0 };
        if txt.contains(&format!("note {t} ")) { continue; }
        let off = match r.n(3) { 0 => 0.0, 1 => ((r.f() - 0.5) * 10000.0).round() / 10000.0, _ => ((r.f() * 8.0 - 4.0) * 10000.0).round() / 10000.0 };
        rows.push(t);
        txt += &format!("note {t} {} 80 6.25 {off}\n", 30 + r.n(60));
    }
    let mut s = song(meter, ticks, "0", &[&txt]);
    let before = heard(&s);
    let mut path = vec![ticks];
    for _ in 0..4 {
        let t = 1 + r.n(9) as u32;
        path.push(t);
        s.set_ticks(t, true);
        let s2 = Song::from_text(&s.to_text()).unwrap();
        for (name, x) in [("after", &s), ("saved", &s2)] {
            let h = heard(x);
            if h.len() != before.len() || h.iter().zip(&before).any(|(a, b)| a.0 != b.0 || a.1 != b.1 || a.3 != b.3 || (a.2 - b.2).abs() > 1) { return Err(format!("{name} ticks {path:?} meter {meter}: before {before:?}\n  after {h:?}\n{txt}")); }
            for v in &x.patterns[0] { for k in v.notes.keys() { if !v.rows.iter().any(|r| (key(*r) - k).abs() == 0) { return Err(format!("{name} ticks {path:?}: note at {} not on a row; rows {:?}\n{}\norig:\n{txt}", time_of(*k), v.rows, x.to_text())); } } }
        }
    }
    Ok(())
}
#[test]
fn regrid_exact_keeps_heard_times() {
    let bad: Vec<String> = (0..400).filter_map(|s| regrid_case(s).err().map(|e| format!("seed {s}: {e}"))).collect();
    assert!(bad.is_empty(), "{} bad:\n{}", bad.len(), bad.iter().take(4).cloned().collect::<Vec<_>>().join("\n"));
}

/// Exact re-ticking: two notes heard past the last tick with no free tick near them get rows of their own at the end of
/// the bar, a tick (`Tk`) apart before its end: inside the bar, so both play.
#[test]
fn exact_regrid_puts_a_note_on_the_bar_end_and_it_is_never_played() {
    let mut s = song(4, 4, "0", &["note 0 40 80 1 0\nnote 4 41 80 1 0\nnote 8 42 80 1 0\nnote 12 43 80 1 0\nnote 15 60 80 1 3.5\nnote 14 62 80 1 4.6"]);
    s.set_ticks(1, true);
    let v = &s.patterns[0][0];
    let past: Vec<f64> = v.notes.keys().map(|k| time_of(*k)).filter(|t| key(*t) >= v.end).collect();
    let mut p = Player::default();
    p.start_at(&s, 0, 0.0, 0.0);
    let ev = run(&mut p, &s, 0.0, 2.6, 0.001);
    let played: Vec<u8> = ev.iter().filter(|e| e.is_on()).map(|e| e.msg[1]).collect();
    assert!(past.is_empty() && played.contains(&62), "notes on rows at or past the bar end ({}): {past:?}; played {played:?}", v.end);
}

/// An end lock cutting a retriggered note: R4 on a note a beat long has its hits a 16th apart; with the end lock two
/// 16ths in, `d` is cut first and the four hits are squeezed into the two 16ths left (an 32nd apart) instead of the
/// first two hits being played.
#[test]
fn end_lock_squeezes_a_ratchet() {
    let s = song(4, 4, "0", &["note 0 60 80 25 0 R 4\nnote 8 50 80 1 0"]);
    let mut p = Player::default();
    p.lock_end = Some((0, key(2.0)));
    p.start(&s, 0, 0, PlayMode::Locks, 0, 0.0);
    let ev = run(&mut p, &s, 0.0, 0.05 + 2.0 * s.step_dur() - 0.001, 0.001);   // one pass
    let hits: Vec<f64> = ev.iter().filter(|e| e.is_on() && e.msg[1] == 60).map(|e| ((e.t - 0.05) / s.step_dur() * 1000.0).round() / 1000.0).collect();
    assert_eq!(hits, vec![0.0, 1.0], "the ratchet's hits (in 16ths) in the first pass of the lock loop");
}

/// Exact re-ticking: a note heard within 0.001 16th of a taken tick (the next one taken too) gets a row of its own at
/// its time, and the rows' dedup (`< 1e-3`) then throws that row away: the note plays but sits on no row (not shown,
/// the cursor can't reach it).
#[test]
fn exact_regrid_row_dedup_orphans_a_note() {
    let mut s = song(4, 4, "0", &["note 2 40 80 1 0\nnote 4 41 80 1 0\nnote 6 42 80 1 0\nnote 5 60 80 1 -0.9995"]);
    s.set_ticks(2, true);
    let v = &s.patterns[0][0];
    let orphans: Vec<f64> = v.notes.keys().filter(|k| !v.rows.iter().any(|r| key(*r) == **k)).map(|k| time_of(*k)).collect();
    assert!(orphans.is_empty(), "notes on no row: {orphans:?}; rows {:?}", v.rows);
}

/// One beat a bar (4 16ths) and a nudge of −6 (the most the song text holds): the note is heard a bar and a half before
/// its own bar, but its bar is queued only after the bar before it, so it comes out late (clamped to "now").
#[test]
fn nudge_earlier_than_a_whole_bar_is_heard_late() {
    let s = song(1, 4, "0 0 1", &["note 2 50 80 1 0", "note 0 60 80 1 -6"]);
    let mut p = Player::default();
    p.start_at(&s, 0, 0.0, 1.0);
    let ev = run(&mut p, &s, 1.0, 1.0, 0.001);
    let got = ev.iter().find(|e| e.is_on() && e.msg[1] == 60).map(|e| e.t).unwrap();
    let want = 1.0 + (8.0 - 6.0) * s.step_dur();
    assert!((got - want).abs() < 1e-6, "heard at {got:.4} s, want {want:.4} s ({:.1} ms late)", (got - want) * 1000.0);
}
