//! Bug hunt 14, playback times. Each test states what should happen.
use noteline_core::model::*;
use noteline_core::player::{Player, PlayMode};
use noteline_core::transport::{HostPos, Transport};
use noteline_core::{App, MidiEvent};

const ROWS: &str = "rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15";
fn song(bpm: f64, head: &str, tracks: &[&str], seq: &str, pats: &[&str]) -> Song {
    let mut s = format!("tracker 1\ntk 63000\nbpm {bpm}\nmeter 4 4\nseq {seq}\n{head}\n");
    for t in tracks { s += &format!("track 0 0 {t}\n"); }
    for p in pats { s += "pattern\n"; for v in p.split('|') { s += &format!("voice\n{ROWS}\n{}\n", v.trim().replace(';', "\n")); } }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song:\n{s}"))
}
fn go(p: &mut Player, s: &Song, now: &mut f64, to: f64) -> Vec<MidiEvent> {
    let mut out = vec![];
    while *now < to { *now += 0.003; p.schedule(s, *now); out.extend(p.drain(*now)); }
    out
}
/// The time of run position `x` (16ths) where the tempo goes straight from `a` to `b` over `len` 16ths (exact integral).
fn ramp_time(a: f64, b: f64, len: f64, x: f64) -> f64 {
    let k = (b - a) / len; 15.0 / k * ((a + k * x) / a).ln()
}

/// Triplets and other tuplets, each note as long as its row (a new note's own length): each is let go exactly when the next is
/// struck, off first. (Off one rounding error later, a MONO sound slides instead of striking: which notes is chance.)
#[test]
fn touching_notes_always_let_go_first() {
    let mut bad = vec![];
    for tup in [3usize, 5, 6, 7] {
        let ks: Vec<String> = (0..4 * tup).map(|k| format!("{:.6}", k as f64 * 4.0 / tup as f64)).collect();
        let line: Vec<String> = ks.iter().enumerate().map(|(k, t)| format!("note {t} {} 80 {:.6} 0", 60 + k % 5, 25.0 / tup as f64)).collect();
        let s = Song::from_text(&format!("tracker 1\ntk 63000\nbpm 120\nmeter 4 4\nseq 0\nloop -\ntrack 0 0 0\npattern\nvoice\nrows {}\n{}\n", ks.join(" "), line.join("\n"))).unwrap();
        let mut p = Player::new(); let mut now = 0.0;
        p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
        let ev = go(&mut p, &s, &mut now, 60.0);
        let (mut on, mut over, mut n) = (0i32, 0, 0);
        for e in ev.iter().filter(|e| e.is_note()) { if e.is_on() { n += 1; if on > 0 { over += 1; } on += 1; } else { on -= 1; } }
        if over > 0 { bad.push(format!("{tup} in a beat: {over} of {n} struck before the last was let go")); }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// A roll and a retrigger over a ritardando (120 to 60 over the bar): each hit on its place in the bar, by the tempo there.
#[test]
fn a_roll_follows_a_tempo_ramp() { hits_on_a_ramp("O 2", 0.5, 32); }
#[test]
fn a_retrigger_follows_a_tempo_ramp() { hits_on_a_ramp("R 16", 1.0, 16); }
fn hits_on_a_ramp(fx: &str, per: f64, n: usize) {
    let s = song(120.0, "loop -", &["0", "1 tempo"], "0 1", &[&format!("note 0 60 80 100 0 {fx} | point 0 120 100"), "| point 0 60 0"]);
    let mut p = Player::new(); let mut now = 0.0;
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let on: Vec<f64> = go(&mut p, &s, &mut now, 2.8).iter().filter(|e| e.is_on()).map(|e| e.t).collect();
    let worst = on.iter().take(n).enumerate().map(|(h, t)| (t - on[0] - ramp_time(120.0, 60.0, 16.0, h as f64 * per)).abs()).fold(0.0, f64::max);
    assert!(on.len() == n && worst < 0.002, "{fx}: {} hits for {n}, the worst {:.1} ms off its place", on.len(), worst * 1e3);
}

/// A host's tempo ramp: afterwards the song is still where the host is.
#[test]
fn a_hosts_tempo_ramp_leaves_no_offset() {
    let line: Vec<String> = (0..16).map(|k| format!("note {k} 60 80 3 0")).collect();
    let mut app = App::new(song(120.0, "loop -", &["0"], "0", &[&line.join(";")]));
    let mut tr: Transport<()> = Transport::new();
    let (sr, n) = (48000.0, 1024usize);
    let dur = n as f64 / sr;
    let (mut ppq, mut worst, mut late) = (0.0f64, 0.0f64, 0.0f64);
    // the host's tempo: 100 to 180 bpm in 4 s, held, the reported one is the block's first sample's
    let bpm = |t: f64| 100.0 + 20.0 * t.min(4.0);
    for b in 0..600 {
        let t0 = b as f64 * dur;
        let h = HostPos { playing: true, ppq: Some(ppq), tempo: Some(bpm(t0)), cycle: None };
        tr.block(&mut app, t0, t0 + dur, 0.5 / sr, Some(&h), None, 0.0, |_| Some(()));
        // where the host is through this block
        let step = |x: f64| { let m = 32; (0..m).map(|i| bpm(t0 + x * (i as f64 + 0.5) / m as f64) / 60.0 * x / m as f64).sum::<f64>() };
        for (e, _) in tr.here.iter().filter(|e| e.0.is_on()) {
            let at = (ppq + step(e.t - t0)) * 4.0;
            let off = (at - at.round()) * 15.0 / bpm(e.t);
            if off.abs() > worst.abs() { worst = off; }
            late = off;
        }
        ppq += step(dur);
    }
    assert!(late.abs() < 0.001, "{:.2} ms off the host's grid for good after one ramp (worst {:.2})", late * 1e3, worst * 1e3);
}

/// A bar of rolls in twelve columns costs its first block about twelve times what one column does (not hundreds: the queue's sort).
#[test]
fn a_block_with_many_rolls_stays_cheap() {
    let first = |cols: usize, len: usize, roll: usize| {
        let v = format!("note 0 60 80 {len} 0 O {roll}");
        let tracks: Vec<String> = (0..cols).map(|c| format!("{} sound guitar", c % 16)).collect();
        let s = song(140.0, "loop -", &tracks.iter().map(|t| t.as_str()).collect::<Vec<_>>(), "0", &[&vec![v; cols].join("|")]);
        (0..7).map(|_| {
            let mut p = Player::new(); p.built_in_sounds = true;
            p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
            let t = std::time::Instant::now(); p.drain(0.001); t.elapsed().as_secs_f64()
        }).fold(f64::MAX, f64::min)
    };
    let (one, all) = (first(1, 100, 8), first(12, 100, 8));
    assert!(all < one * 150.0 + 0.0005, "one column {:.3} ms, twelve {:.2} ms", one * 1e3, all * 1e3);
}

/// A chord bent together on one channel: each bend is sent once, not once a note.
#[test]
fn a_bent_chord_sends_each_bend_once() {
    let v = "note 0 60 80 100 0 G -2 B 2";
    let s = song(120.0, "loop -", &["0"; 6], "0", &[&[v; 6].join("|")]);
    let mut p = Player::new(); let mut now = 0.0;
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let ev: Vec<_> = go(&mut p, &s, &mut now, 2.0).into_iter().filter(|e| e.msg[0] & 0xF0 == 0xE0).collect();
    let twice = ev.windows(2).filter(|w| w[0].msg == w[1].msg).count();
    assert!(twice < 4, "{twice} of {} bends say again what the channel is at", ev.len());
}
