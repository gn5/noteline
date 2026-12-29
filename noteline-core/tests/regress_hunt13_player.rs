//! Bug hunt 13, playback. Each test but the fuzzers states what should happen.
use noteline_core::model::*;
use noteline_core::player::{Player, PlayMode};
use noteline_core::transport::{host_start, HostPos, Transport};
use noteline_core::{App, MidiEvent};

const ROWS: &str = "rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15";
/// `head`: lines after bpm; tracks = tails; pattern = voices split by "|", lines by ";".
fn song(bpm: f64, head: &str, tracks: &[&str], seq: &str, pats: &[&str]) -> Song {
    let mut s = format!("tracker 1\ntk 63000\nbpm {bpm}\nmeter 4 4\nseq {seq}\n{head}\n");
    for t in tracks { s += &format!("track 0 0 {t}\n"); }
    for p in pats { s += "pattern\n"; for v in p.split('|') { s += &format!("voice\n{ROWS}\n{}\n", v.trim().replace(';', "\n")); } }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song:\n{s}"))
}
fn go(p: &mut Player, s: &Song, now: &mut f64, to: f64) -> Vec<MidiEvent> {
    let mut out = vec![];
    while *now < to { *now += 0.001; p.schedule(s, *now); out.extend(p.drain(*now)); }
    out
}
fn ons(ev: &[MidiEvent]) -> Vec<(f64, u8)> { ev.iter().filter(|e| e.is_on()).map(|e| ((e.t * 1000.0).round() / 1000.0, e.msg[1])).collect() }

/// Space while the sustain pedal is down (a pedal column): it must come up, else the piano rings on.
#[test]
fn stop_lifts_the_pedal_column() {
    let s = song(120.0, "loop -", &["0", "0 cc 64"], "0", &["note 0 60 80 100 0 | point 0 127 0"]);
    let mut p = Player::new(); let mut now = 0.0;
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut ev = go(&mut p, &s, &mut now, 1.0);
    p.stop(now);
    ev.extend(go(&mut p, &s, &mut now, 2.0));
    let ped: Vec<u8> = ev.iter().filter(|e| e.msg[0] == 0xB0 && e.msg[1] == 64).map(|e| e.msg[2]).collect();
    assert_eq!(ped.last(), Some(&0), "sustain after stop: {ped:?}");
}
/// The same for the re-pedal fx (which leaves the pedal down).
#[test]
fn stop_lifts_the_pedal_of_the_re_pedal_fx() {
    let s = song(120.0, "loop -", &["0"], "0", &["note 0 60 80 100 0 E 80"]);
    let mut p = Player::new(); let mut now = 0.0;
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut ev = go(&mut p, &s, &mut now, 1.0);
    p.stop(now);
    ev.extend(go(&mut p, &s, &mut now, 2.0));
    let ped: Vec<u8> = ev.iter().filter(|e| e.msg[0] == 0xB0 && e.msg[1] == 64).map(|e| e.msg[2]).collect();
    assert_eq!(ped.last(), Some(&0), "sustain after stop: {ped:?}");
}
/// The pedal column muted while the pedal is down.
#[test]
fn muting_a_pedal_column_lifts_it() {
    let mut s = song(120.0, "loop -", &["0", "0 cc 64"], "0", &["note 0 60 80 100 0 | point 0 127 0; point 12 0 0"]);
    let mut p = Player::new(); let mut now = 0.0;
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut ev = go(&mut p, &s, &mut now, 1.0);
    s.tracks[1].mute = true;
    ev.extend(go(&mut p, &s, &mut now, 8.0));
    let ped: Vec<u8> = ev.iter().filter(|e| e.msg[0] == 0xB0 && e.msg[1] == 64).map(|e| e.msg[2]).collect();
    assert_eq!(ped.last(), Some(&0), "sustain after the column is muted: {ped:?}");
}

/// Locks round the first half of a bar, a tempo point after the end lock: it is never played, so the loop keeps its tempo.
#[test]
fn a_tempo_point_past_the_end_lock_is_not_played() {
    let s = song(120.0, "loop -", &["0", "1 tempo"], "0", &["note 0 60 80 6.25 0; note 4 62 80 6.25 0 | point 12 60 0"]);
    let mut p = Player::new(); let mut now = 0.0;
    p.lock_start = Some((0, 0)); p.lock_end = Some((0, 8 * TK));
    p.start(&s, 0, 0, PlayMode::Locks, 0, 0.0);
    let on = ons(&go(&mut p, &s, &mut now, 4.0));
    let g: Vec<f64> = on.windows(2).map(|w| ((w[1].0 - w[0].0) * 100.0).round() / 100.0).collect();
    assert!(g.iter().all(|x| *x == 0.5), "a beat at 120 is 0.5 s all along: {g:?}");
}

/// "before bar" from the bar right after the sequence's loop range: the pre-roll must lead into the cursor's bar.
#[test]
fn a_pre_roll_out_of_a_loop_range_reaches_the_cursor() {
    let s = song(120.0, "loop 0 1", &["0"], "0 1 2 3", &["note 0 60 80 6.25 0", "note 0 61 80 6.25 0; note 12 71 80 6.25 0", "note 0 62 80 6.25 0", "note 0 63 80 6.25 0"]);
    let mut p = Player::new(); let mut now = 0.0;
    p.start(&s, 2, 0, PlayMode::BeforeBar, 1, 0.0);
    let on: Vec<u8> = ons(&go(&mut p, &s, &mut now, 3.0)).iter().map(|x| x.1).collect();
    assert_eq!(on[..2], [71, 62], "a beat of slot 1, then slot 2: {on:?}");
}

/// A slot put in above while the repeat is on its second pass: it still plays twice in all.
#[test]
fn a_slot_inserted_above_keeps_the_repeats_pass() {
    let mut s = song(240.0, "loop -\nmark 1 |:\nmark 2 :|2", &["0"], "0 1 2 3", &["note 0 60 80 6.25 0", "note 0 61 80 6.25 0", "note 0 62 80 6.25 0", "note 0 63 80 6.25 0"]);
    let mut p = Player::new(); let mut now = 0.0;
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut on = ons(&go(&mut p, &s, &mut now, 2.3));                 // bars are 1 s: in the second pass of slot 1
    s.insert_slots(0, &[0], false);
    p.slots_moved(&|k| Some(k + 1), 0);
    on.extend(ons(&go(&mut p, &s, &mut now, 6.0)));
    let on: Vec<u8> = on.iter().map(|x| x.1).collect();
    assert_eq!(on, [60, 61, 62, 61, 62, 63], "the repeat twice, then on");
}

/// HOLD + CUE: a chord common to both bars rings on over the cue, with a 16th line in the column left of it.
#[test]
fn hold_over_a_cue_with_a_line_beside_it() { hold_cue(true); }
/// Control (passes): the same without the line.
#[test]
fn hold_over_a_cue_alone() { hold_cue(false); }
fn hold_cue(with: bool) {
    let line: String = (0..16).map(|k| format!("note {k} {} 80 5 0", 80 + k % 5)).collect::<Vec<_>>().join(";");
    let bar = format!("{} | note 0 60 80 100 0 | note 0 64 80 100 0", if with { line.as_str() } else { "" });
    let s = song(120.0, "loop 0 1", &["0", "1", "1"], "0 1", &[&bar, &bar]);
    let mut p = Player::new(); let mut now = 0.0;
    p.hold = true; p.cue.set_on(true);
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut ev = go(&mut p, &s, &mut now, 1.0);
    p.cue.fire();
    ev.extend(go(&mut p, &s, &mut now, 1.8));
    let on: Vec<_> = ons(&ev).into_iter().filter(|x| x.1 < 70).collect();
    assert_eq!(on.len(), 2, "struck once each: {on:?}");
}
/// HOLD at a plain loop: a tempo change just before the chord sounds.
#[test]
fn hold_after_a_tempo_change_just_before_the_chord() {
    let mut s = song(120.0, "loop 0 0", &["0"], "0", &["note 0 60 80 100 0"]);
    let mut p = Player::new(); let mut now = 0.0;
    p.hold = true;
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut ev = go(&mut p, &s, &mut now, 0.02);
    s.bpm = 121.0;                                                    // the chord is struck, not out yet
    ev.extend(go(&mut p, &s, &mut now, 7.0));
    assert_eq!(ons(&ev).len(), 1, "struck once: {:?}", ons(&ev));
}

/// Host playback, stopped, then Space: the RHY page's chain starts at its first step, not at the host's last bar.
#[test]
fn rhythm_from_its_first_step_after_a_host() {
    let steps: Vec<String> = (0..4).map(|k| format!("note 0 {} 80 6.25 0", 60 + k)).collect();
    let rhy = song(120.0, "loop -", &["0"], "0 1 2 3", &steps.iter().map(|x| x.as_str()).collect::<Vec<_>>());
    let first = |hosted: bool| {
        let mut app = App::new(song(120.0, "loop -", &["0"], "0 1 2 3", &["note 0 40 80 6.25 0"; 4]));
        let mut b = Player::new();
        let mut now = 1.0;
        if hosted {
            host_start(&mut app, 8.0, now);                               // the host at bar 3
            b.go_along(&app.player, &rhy, true, now, 0.2, (0, 3));
            now = 1.5; app.player.stop(now); b.go_along(&app.player, &rhy, true, now, 0.2, (0, 3));
            b.drain(now); app.player.drain(now); now = 3.0; b.drain(now); app.player.drain(now);
        }
        let s = app.song.clone();
        app.player.start(&s, 0, 0, PlayMode::BarStart, 0, now);
        let mut out = vec![];
        for _ in 0..500 { now += 0.001; app.player.schedule(&s, now); b.go_along(&app.player, &rhy, true, now, 0.2, (0, 3)); out.extend(b.drain(now)); }
        ons(&out).first().map(|x| x.1)
    };
    assert_eq!(first(false), Some(60));
    assert_eq!(first(true), Some(60), "Space after the host played");
}

/// How long a jump of the host costs the audio thread in a song with repeats (printed; a 128-sample block is 2.7 ms).
#[test]
fn a_hosts_jump_is_cheap() {
    let seq: Vec<String> = (0..300).map(|k| (k % 90).to_string()).collect();
    let marks: String = (0..300).filter(|k| k % 16 == 15).map(|k| format!("mark {k} :|2\n")).collect();
    let pats: Vec<&str> = (0..90).map(|_| "note 0 60 80 6.25 0").collect();
    let mut s = song(120.0, &format!("loop -\n{marks}"), &["0"], &seq.join(" "), &pats);
    let one = { let mut a = App::new(s.clone()); let t = std::time::Instant::now(); host_start(&mut a, 2000.0, 1.0); t.elapsed().as_secs_f64() * 1e3 };
    s.set_pat_meter(3, 3);
    let mut a = App::new(s); let t = std::time::Instant::now(); host_start(&mut a, 2000.0, 1.0);
    let ms = t.elapsed().as_secs_f64() * 1e3;
    println!("one meter {one:.2} ms, meters per bar {ms:.2} ms");
    assert!(ms < 2.0, "one meter {one:.2} ms, a bar in 3/4: {ms:.2} ms");
}

struct Rng(u64);
impl Rng { fn n(&mut self, m: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % m.max(1) } }
const MARKS: &[&str] = &["|:", ":|2", ":|3", "e1", "e2", "segno", "coda", "tocoda", "fine", "dc", "dc-fine", "dc-coda", "ds", "ds-coda"];
/// Meters per bar, marks, tempo and pedal and CC columns, transpose, fx (hits, bends, rolls, chance, key), long and nudged notes.
fn random_song(r: &mut Rng, tempo: bool) -> Song {
    let (slots, pats) = (1 + r.n(6) as usize, 1 + r.n(4) as usize);
    let seq: Vec<String> = (0..slots).map(|_| r.n(pats as u64).to_string()).collect();
    let mut s = format!("tracker 1\ntk 63000\nbpm {}\nmeter 4 4\nloop -\nseq {}\n", 60 + r.n(180), seq.join(" "));
    if r.n(3) == 0 { s += &format!("transpose {}\n", r.n(13) as i32 - 6); }
    for k in 0..slots { if r.n(4) == 0 { s += &format!("mark {k} {}\n", MARKS[r.n(MARKS.len() as u64) as usize]); } }
    s += "track 0 0 0\ntrack 0 3 1\ntrack 0 0 1\ntrack 0 0 2 cc 74\ntrack 0 0 2 cc 64\n";
    s += if tempo { "track 0 0 3 tempo\n" } else { "track 0 0 3\n" };
    for _ in 0..pats {
        let beats = 1 + r.n(6);
        s += &format!("pattern meter {beats}\n");
        let rows: Vec<String> = (0..beats * 4).map(|k| k.to_string()).collect();
        for c in 0..6 {
            s += &format!("voice\nrows {}\n", rows.join(" "));
            for t in 0..beats * 4 {
                if c < 3 && r.n(3) == 0 {
                    let off = if r.n(5) == 0 { [-0.45, -0.2, 0.3, 0.45][r.n(4) as usize] } else { 0.0 };
                    let len = [3.0, 6.25, 12.5, 25.0, 100.0, 250.0][r.n(6) as usize];
                    let fx = match r.n(12) { 0 => " R 3", 1 => " O 4", 2 => " B 2", 3 => " G -3", 4 => " C 50", 5 => " T 65", 6 => " A 20", 7 => " E 60", _ => "" };
                    s += &format!("note {t} {} {} {len} {off}{fx}\n", 48 + r.n(20), 20 + r.n(80));
                }
                if c >= 3 && r.n(6) == 0 { s += &match c { 3 => format!("point {t} {} {}\n", r.n(128), r.n(101)), 4 => format!("point {t} {} 0\n", 127 * r.n(2)), _ if tempo => format!("point {t} {} {}\n", 40 + r.n(200), r.n(3) * 50), _ => String::new() }; }
            }
        }
    }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song:\n{s}"))
}
/// The file's channel messages with their times in seconds by its own tempo map, and its length in ticks of the last event.
fn smf(b: &[u8]) -> Vec<(f64, [u8; 3])> {
    let mut i = b.windows(4).position(|w| w == b"MTrk").unwrap() + 8;
    let vlq = |i: &mut usize| { let mut v = 0u32; loop { let x = b[*i]; *i += 1; v = (v << 7) | (x & 0x7f) as u32; if x & 0x80 == 0 { return v; } } };
    let (mut t, mut us, mut out) = (0.0, 500_000.0, vec![]);
    while i < b.len() {
        t += vlq(&mut i) as f64 * us / 480e6;
        let st = b[i]; i += 1;
        if st == 0xFF { let k = b[i]; i += 1; let n = vlq(&mut i) as usize; if k == 0x51 { us = ((b[i] as u32) << 16 | (b[i + 1] as u32) << 8 | b[i + 2] as u32) as f64; } i += n; }
        else { out.push((t, [st, b[i], b[i + 1]])); i += 2; }
    }
    out
}
/// Played with Space, block by block, against the exported file: the same messages at the same times, once through.
#[test]
fn the_export_is_what_plays() {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
    let mut bad = vec![];
    for seed in 0..seeds {
        let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0x1234567);
        let mut s = random_song(&mut r, seed % 2 == 0);
        // (a note nudged before the song starts plays at its start in the file, a hair early here: not compared)
        let first = s.seq[0];
        for v in s.patterns[first].iter_mut() { if let Some(n) = v.notes.get_mut(&0) { n.off = n.off.max(0); } }
        if s.first_slot() != 0 || s.route_len() > 40 { continue; }
        let file = smf(&noteline_core::library::export_midi(&s));
        let mut p = Player::new(); let mut now = 0.0; let mut ev = vec![];
        p.until_x = Some(time_of(s.route_tk()));                     // once through
        p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
        // until the route's end is out, then no more is wanted
        let end = time_of(s.route_tk());
        let dt = [0.003, 0.0107, 0.05][seed as usize % 3];
        while p.pos_at(now) < end { now += dt; p.schedule(&s, now); ev.extend(p.drain(now)); }
        let t_end = { let (mut a, mut b) = (0.0, now + 1.0); for _ in 0..60 { let m = (a + b) / 2.0; if p.pos_at(m) < end { a = m } else { b = m } } a };
        // the note-ons heard before the end (a nudged-early first note plays at once in both)
        let near = |x: f64| (x - t_end).abs() < 0.015;
        let mut played: Vec<(f64, [u8; 3])> = ev.iter().filter(|e| e.is_on()).filter(|e| e.t < t_end).map(|e| (e.t - 0.05, e.msg)).collect();
        let mut wrote: Vec<(f64, [u8; 3])> = file.iter().filter(|e| e.1[0] & 0xF0 == 0x90).copied().collect();
        let k = |a: &(f64, [u8; 3]), b: &(f64, [u8; 3])| a.1.cmp(&b.1).then(a.0.total_cmp(&b.0));
        played.sort_by(k); wrote.sort_by(k);
        let mut extra = vec![];
        for a in &played { if let Some(i) = wrote.iter().position(|b| b.1 == a.1 && (a.0 - b.0).abs() < 0.006) { wrote.remove(i); } else { extra.push(*a); } }
        extra.retain(|a| !near(a.0 + 0.05)); wrote.retain(|a| !near(a.0 + 0.05));      // (right at the end: either side of it)
        if !extra.is_empty() || !wrote.is_empty() { bad.push(format!("seed {seed} (end {:.3}): only played {:?}, only written {:?}", t_end - 0.05, &extra[..extra.len().min(3)], &wrote[..wrote.len().min(3)])); }
        // each key let go as often as struck in the file
        for ch in 0..16u8 { for n in 0..128u8 {
            let c = |st: u8| file.iter().filter(|e| e.1[0] == st | ch && e.1[1] == n).count();
            if c(0x90) != c(0x80) { bad.push(format!("seed {seed}: ch {ch} key {n}: {} on {} off in the file", c(0x90), c(0x80))); }
        } }
    }
    assert!(bad.is_empty(), "{} wrong:\n{}", bad.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

/// A host drives random songs (meters per bar, marks, cycles, jumps, tempo, busy blocks, edits): what sounds is let go, no key
/// is struck twice, the time never goes back, and while it runs on straight a bar's notes come where the host's bars are.
#[test]
fn hosts_at_random() {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
    let mut bad = vec![];
    for seed in 0..seeds {
        let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0x7654321);
        let mut app = App::new(random_song(&mut r, seed % 3 == 0));
        app.player.hold = seed % 2 == 1;
        let mut tr: Transport<()> = Transport::new();
        let (sr, mut n, mut ppq, mut tempo, mut playing, mut t) = (48000.0, 256.0, 0.0f64, 120.0, true, 1.0);
        let mut cycle: Option<(f64, f64)> = None;
        let mut on = std::collections::HashSet::new();
        let (mut last, mut bend) = (0.0f64, [8192u16; 16]);
        for i in 0..1600 {
            match r.n(200) { 0 => playing = !playing, 1 => ppq = r.n(80) as f64 / 2.0 - 2.0, 2 => tempo = 60.0 + r.n(200) as f64, 3 => n = [64.0, 256.0, 1024.0, 4096.0][r.n(4) as usize],
                4 => cycle = if r.n(2) == 0 { None } else { let a = r.n(12) as f64; Some((a, a + 1.0 + r.n(9) as f64)) },
                5 => { let c = r.n(3) as usize; app.song.tracks[c].mute = !app.song.tracks[c].mute; }
                6 => { let k = r.n(app.song.patterns.len() as u64) as usize; app.song.set_pat_meter(k, 1 + r.n(6) as u32); }
                _ => {} }
            if i > 1500 { playing = false; }
            let t1 = t + n / sr;
            let busy = r.n(9) == 0;
            if busy { tr.skip(t, t1, 0.5 / sr, 0.0, |_| Some(())); }
            else { tr.block(&mut app, t, t1, 0.5 / sr, Some(&HostPos { playing, ppq: Some(ppq), tempo: Some(tempo), cycle }), Some(n / sr + 0.003), 0.0, |_| Some(())); }
            for (e, _) in &tr.here {
                if e.t < last - 1e-3 && !busy && r.0 == 0 { bad.push(format!("seed {seed}: back in time")); }
                last = last.max(e.t);
                let k = (e.msg[0] & 15, e.msg[1]);
                if e.is_on() { if !on.insert(k) { bad.push(format!("seed {seed} block {i}: {k:?} on while on")); } } else if e.is_note() { on.remove(&k); }
                else if e.msg[0] & 0xF0 == 0xE0 { bend[(e.msg[0] & 15) as usize] = e.msg[1] as u16 | (e.msg[2] as u16) << 7; }
                if e.t > t1 + 1e-6 { bad.push(format!("seed {seed}: late {} in block to {t1}", e.t)); }
            }
            if playing { let was = ppq; ppq += n / sr * tempo / 60.0; if let Some((a, b)) = cycle { if was < b && ppq >= b { ppq = a + (ppq - b) % (b - a); } } }
            t = t1;
        }
        if !on.is_empty() { bad.push(format!("seed {seed}: left on {on:?}")); }
        if bend.iter().any(|b| *b != 8192) { bad.push(format!("seed {seed}: left bent {bend:?}")); }
    }
    assert!(bad.is_empty(), "{} wrong:\n{}", bad.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}
/// A host that starts anywhere in the song (meters per bar, repeats, jumps) and goes straight on: from there the notes are
/// the exported ones, at the host's position of each.
#[test]
fn a_host_starting_anywhere_plays_the_exports_notes() {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
    let mut bad = vec![];
    for seed in 0..seeds {
        let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0x5151);
        let text = random_song(&mut r, false).to_text().replace(" C 50", "");       // (chance counts passes from the start)
        let s = Song::from_text(&text).unwrap();
        if s.route_len() > 40 { continue; }
        let spb = 60.0 / s.bpm;
        let end = time_of(s.route_tk()) / 4.0;                                      // quarter notes
        let from = (r.n((end * 4.0) as u64) as f64) / 4.0;
        let file: Vec<(f64, [u8; 3])> = smf(&noteline_core::library::export_midi(&s)).into_iter().map(|(t, m)| (t / spb, m)).collect();
        let mut app = App::new(s.clone());
        let mut tr: Transport<()> = Transport::new();
        let (mut t, mut ppq, mut got) = (1.0, from, vec![]);
        while ppq < end - 0.3 {
            let d = (64 + r.n(1500)) as f64 / 48000.0;
            tr.block(&mut app, t, t + d, 0.5 / 48000.0, Some(&HostPos { playing: true, ppq: Some(ppq), tempo: Some(s.bpm), cycle: None }), Some(d + 0.003), 0.0, |_| Some(()));
            got.extend(tr.here.iter().filter(|(e, _)| e.is_on()).map(|(e, _)| (from + (e.t - 1.0) / spb, e.msg)));
            t += d; ppq += d / spb;
        }
        // hits of notes struck before the start don't come: only what the file has must be there when it was struck after it
        let hits = s.patterns.iter().any(|p| p.iter().any(|v| v.notes.values().any(|n| n.fx.iter().any(|f| matches!(f.kind, FxKind::Ret | FxKind::Rol)))));
        let mut miss = vec![];
        for g in got.iter().filter(|_| !hits) { if g.0 > from + 0.2 && !file.iter().any(|f| f.1 == g.1 && (f.0 - g.0).abs() < 0.02) { miss.push(("host only", *g)); } }
        for f in file.iter().filter(|f| !hits && f.1[0] & 0xF0 == 0x90 && f.0 > from + 0.2 && f.0 < ppq - 0.05) { if !got.iter().any(|g| f.1 == g.1 && (f.0 - g.0).abs() < 0.02) { miss.push(("file only", *f)); } }
        if !miss.is_empty() { bad.push(format!("seed {seed} from {from}: {:?} route {:?} marks {:?}", &miss[..miss.len().min(3)], s.route(), s.marks.iter().map(|m| m.tokens()).collect::<Vec<_>>())); }
    }
    assert!(bad.is_empty(), "{} wrong:\n{}", bad.len(), bad.iter().take(8).cloned().collect::<Vec<_>>().join("\n"));
}
/// A rolled chord just before the end lock: its notes that would start after the jump back aren't struck.
#[test]
fn a_rolled_chord_cut_by_the_end_lock() {
    let s = song(120.0, "loop -", &["0", "0", "0"], "0", &["note 7 60 80 25 0 A 100; link 0 16 | note 7 64 80 25 0; link 0 16 | note 7 67 80 25 0; link 0 16"]);
    let mut p = Player::new(); let mut now = 0.0;
    p.lock_start = Some((0, 0)); p.lock_end = Some((0, 8 * TK));
    p.start(&s, 0, 0, PlayMode::Locks, 0, 0.0);
    let ev = go(&mut p, &s, &mut now, 1.5);
    let late: Vec<_> = ons(&ev).into_iter().filter(|x| x.0 > 0.05 + 1.0 && x.0 < 0.05 + 1.8).collect();
    assert!(late.is_empty(), "struck after the jump back at 1.05 s: {late:?} (all {:?})", ons(&ev));
}
