//! Bug hunt 8 (2026-11-26, one blind agent on the whole workspace; fixed): points pasted between a CC and a tempo column
//! keep to the new column's range, a slot deleted while playing leaves the key fx carried into the next bar, a long note
//! into a bar with another tempo (a tempo column) keeps its length. Then two fuzzers: random edits round-trip through song
//! text, and undo all the way gives the song back (SEEDS=400 for a long run).
mod scratch;
use noteline_core::model::*;
use noteline_core::player::*;

fn pat(fx: &str) -> String { format!("pattern\nvoice\nrows 0 4 8 12\nnote 0 60 80 6.25 0{fx}\n") }

/// The same through the keys: playing from slot 1, Backspace on SEQ slot 0 while slot 2's bar is already queued.
#[test]
fn deleting_a_slot_from_the_seq_list_while_playing_keeps_the_key_fx_carried() {
    use noteline_core::{App, Key, Mods};
    let text = format!("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0 1 2 3\ntrack 0 0 0\n{}{}{}{}", pat(""), pat(""), pat(" T 64"), pat(""));
    let mut a = App::new(Song::from_text(&text).unwrap());
    a.follow = false;
    a.seq_cur = 1;
    a.toggle_play(0.0);
    let mut ons = vec![];
    let mut now = 0.0;
    while now < 2.0 { a.update(now); ons.extend(a.player.drain(now + 0.01).into_iter().filter(|e| e.is_on())); now += 0.01; }
    a.go_to(noteline_core::app::Area::Sequence);
    a.seq_cur = 0;
    a.act_down(Key::Backspace, Mods::default(), false, now); a.act_up(Key::Backspace);
    assert_eq!(a.song.seq.len(), 3, "slot 0 deleted");
    while now < 7.0 { a.update(now); ons.extend(a.player.drain(now + 0.01).into_iter().filter(|e| e.is_on())); now += 0.01; }
    let pitches: Vec<u8> = ons.iter().map(|e| e.msg[1]).collect();
    assert_eq!(&pitches[..3], &[60, 62, 62], "the bar after the key fx keeps its key: {pitches:?}");
}

/// Copy a CC point (value 0) and paste it into a tempo column: the tempo column holds a 0 bpm point (its range is
/// 20–300), and the reverse puts a 200 into a CC column (0–127). Only a reload (`clamp_points`) puts them back in range.
#[test]
fn pasting_between_cc_and_tempo_columns_keeps_points_in_range() {
    use noteline_core::{App, Key, Mods};
    let rows = (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ");
    let text = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0 cc 74\ntrack 0 0 1 tempo\n\
        pattern\nvoice\nrows {rows}\npoint 0 0 0\nvoice\nrows {rows}\npoint 0 200 0\n");
    let cmd = |a: &mut App, k: Key| { a.act_down(k, Mods { cmd: true, ..Mods::default() }, false, 1.0); a.act_up(k); };
    let tap = |a: &mut App, k: Key| { a.act_down(k, Mods::default(), false, 1.0); a.act_up(k); };
    // CC → tempo
    let mut a = App::new(Song::from_text(&text).unwrap());
    a.cur_v = 0; a.set_row(0);
    cmd(&mut a, Key::C);
    tap(&mut a, Key::Right);
    assert_eq!(a.cur_v, 1);
    cmd(&mut a, Key::V);
    let tempo = a.song.patterns[0][1].points.get(&0).map(|p| p.val);
    // tempo → CC
    let mut b = App::new(Song::from_text(&text).unwrap());
    b.cur_v = 1; b.set_row(0);
    cmd(&mut b, Key::C);
    tap(&mut b, Key::Left);
    assert_eq!(b.cur_v, 0);
    cmd(&mut b, Key::V);
    let cc = b.song.patterns[0][0].points.get(&0).map(|p| p.val);
    let reload_a = Song::from_text(&a.song.to_text()).unwrap();
    assert!(tempo.is_some_and(|v| v >= 20) && cc.is_some_and(|v| v <= 127),
        "pasted: tempo column point {tempo:?} bpm (plays at {} bpm), CC column point {cc:?}; a reload reads the tempo back as {:?}",
        a.song.tempo_at(0, 0.5), reload_a.patterns[0][1].points.get(&0).map(|p| p.val));
}

/// A note in bar 1 (120 bpm) held a whole note into bar 2, where the tempo column drops to 60 bpm: 8 16ths at 0.125 s
/// and 8 at 0.25 s, 3.0 s. It is struck before bar 2 is made (bars are made 6 16ths ahead): its length was read off a
/// tempo timeline without bar 2's tempo.
#[test]
fn a_long_note_into_a_slower_bar_keeps_its_length() {
    let rows = (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ");
    let text = format!("tracker 1\nbpm 120\nloop -\nseq 0 1\ntrack 0 0 0\ntrack 0 0 1 tempo\n\
        pattern\nvoice\nrows {rows}\nnote 8 60 80 100 0\nvoice\nrows {rows}\npoint 0 120 0\n\
        pattern\nvoice\nrows {rows}\nvoice\nrows {rows}\npoint 0 60 0\n");
    let s = Song::from_text(&text).unwrap();
    let mut p = Player::new();
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut ev = vec![]; let mut now = 0.0;
    while now < 6.0 { now += 0.001; p.schedule(&s, now); ev.extend(p.drain(now)); }
    let on = ev.iter().find(|e| e.is_on()).unwrap().t;
    let off = ev.iter().find(|e| e.is_note() && !e.is_on()).unwrap().t;
    assert!((off - on - 3.0).abs() < 0.01, "the note lasts {} s, should be 3.0 s", off - on);
}

/// The key fx of slot 2's pattern (root D) carries into slot 3. Deleting slot 0 while slot 2's bar is already made
/// leaves `last_ton` keyed by the old slot number: the next bar (old slot 3) is played in the track's own key.
#[test]
fn deleting_a_slot_while_playing_keeps_the_key_fx_carried() {
    let text = format!("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0 1 2 3\ntrack 0 0 0\n{}{}{}{}", pat(""), pat(""), pat(" T 64"), pat(""));
    let song = Song::from_text(&text).unwrap();
    let mut p = Player::new();
    p.start(&song, 1, 0, PlayMode::BarStart, 0, 0.0);
    let mut ons = vec![];
    let mut now = 0.0;
    // play until slot 2's bar is made (bars are made 6 16ths ahead) but before its notes are due
    while now < 2.0 { p.schedule(&song, now); ons.extend(p.drain(now + 0.01).into_iter().filter(|e| e.is_on())); now += 0.01; }
    // slot 0 deleted: everything moves up one
    let mut song2 = song.clone();
    song2.remove_slots(0, 0);
    p.slots_moved(&|s| if s == 0 { None } else { Some(s - 1) }, 0);
    while now < 7.0 { p.schedule(&song2, now); ons.extend(p.drain(now + 0.01).into_iter().filter(|e| e.is_on())); now += 0.01; }
    // bars: old slot 1 (C), old slot 2 (key fx: D), old slot 3 (D carried)
    let pitches: Vec<u8> = ons.iter().map(|e| e.msg[1]).collect();
    assert_eq!(&pitches[..3], &[60, 62, 62], "the bar after the key fx keeps its key: {pitches:?}");
}

mod rt {
    use noteline_core::model::*;
    use noteline_core::{App, Key, Mods};
    const KEYS: &[Key] = &[Key::Up, Key::Down, Key::Left, Key::Right, Key::Up, Key::Down, Key::Left, Key::Right,
        Key::X, Key::Z, Key::C, Key::V, Key::S, Key::N, Key::B, Key::D, Key::L, Key::F, Key::A, Key::K, Key::I, Key::O, Key::G, Key::M, Key::J,
        Key::Tab, Key::Q, Key::W, Key::E, Key::R, Key::T, Key::Y, Key::U, Key::Minus, Key::Plus, Key::Enter, Key::Escape, Key::Backspace,
        Key::Digit(0), Key::Digit(1), Key::Digit(2), Key::Digit(3), Key::Digit(4), Key::Digit(5), Key::Digit(7), Key::Digit(9), Key::H, Key::P, Key::Y, Key::Semicolon, Key::Comma, Key::Period, Key::Digit(6), Key::Digit(8)];
    const HOLD: &[Key] = &[Key::D, Key::X, Key::Z, Key::C, Key::S, Key::B, Key::V, Key::A, Key::F, Key::G];

    /// Whatever the keys make, the song text reads back as the same song.
    #[test]
    fn edited_songs_round_trip_through_text() {
        let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
        let mut fails = vec![];
        for seed in 0..seeds {
            let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let mut r = move |m: u64| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (s >> 33) % m };
            let start = match seed % 4 { 0 => Song::demo(), 1 => Song::showcase(), 2 => Song::drum_demo(), _ => Song::piano_demo() };
            let mut app = App::new(start);
            app.set_library(crate::scratch::scratch("hunt8_lib"));
            app.shell.sound_on = true;
            let mut now = 1.0;
            let mut held: Vec<Key> = vec![];
            for step in 0..1500 {
                let c = r(100);
                if c < 10 { let h = HOLD[r(HOLD.len() as u64) as usize]; if !held.contains(&h) { held.push(h); app.key_down(h, Mods::default(), false, now); } }
                else if c < 18 && !held.is_empty() { let h = held.remove(r(held.len() as u64) as usize); app.key_up(h); }
                else if c < 22 { let d = r(5) as u8 + 1; app.key_down(Key::Digit(d), Mods { alt: true, ..Mods::default() }, false, now); app.key_up(Key::Digit(d)); }
                else {
                    let k = KEYS[r(KEYS.len() as u64) as usize];
                    let mut m = Mods::default();
                    let mm = r(10);
                    if mm < 2 { m.shift = true; } else if mm == 2 { m.alt = true; } else if mm == 3 && r(3) == 0 && matches!(k, Key::Z | Key::Y) { m.cmd = true; }
                    app.key_down(k, m, false, now); app.key_up(k);
                }
                now += 0.01; app.update(now);
                if step % 50 == 49 && held.is_empty() {
                    let t = app.song.to_text();
                    match Song::from_text(&t) {
                        None => { fails.push(format!("seed {seed} step {step}: own text refused")); break; }
                        Some(b) if b != app.song => {
                            let t2 = b.to_text();
                            let diff: Vec<String> = t.lines().zip(t2.lines()).filter(|(a, b)| a != b).take(4).map(|(a, b)| format!("{a} | {b}")).collect();
                            fails.push(format!("seed {seed} step {step}: differs after reload; text diff {diff:?} (same text: {})", t == t2));
                            break;
                        }
                        _ => {}
                    }
                }
            }
        }
        for f in &fails { println!("{f}"); }
        assert!(fails.is_empty(), "{} songs don't round-trip", fails.len());
    }

    /// Random edits, then undo all the way: the song as it was (mute / solo aside).
    #[test]
    fn undo_all_the_way_gives_the_song_back() {
        let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
        let mut fails = vec![];
        let plain = |s: &Song| { let mut s = s.clone(); for t in &mut s.tracks { t.mute = false; t.solo = false; } s };
        for seed in 0..seeds {
            let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let mut r = move |m: u64| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (s >> 33) % m };
            let start = match seed % 4 { 0 => Song::demo(), 1 => Song::showcase(), 2 => Song::drum_demo(), _ => Song::piano_demo() };
            let mut app = App::new(start);
            app.set_library(crate::scratch::scratch("hunt8_lib2"));
            app.shell.sound_on = true;
            let orig = plain(&app.song);
            let loads = app.shell.loads;
            let mut now = 1.0;
            let mut held: Vec<Key> = vec![];
            let mut steps = vec![];
            for _ in 0..600 {
                let c = r(100);
                let ev = if c < 10 { let h = HOLD[r(HOLD.len() as u64) as usize]; if held.contains(&h) { continue; } held.push(h); app.key_down(h, Mods::default(), false, now); format!("down {h:?}") }
                else if c < 18 && !held.is_empty() { let h = held.remove(r(held.len() as u64) as usize); app.key_up(h); format!("up {h:?}") }
                else {
                    let k = KEYS[r(KEYS.len() as u64) as usize];
                    if matches!(k, Key::Tab) { continue; }   // stay off the files page (a load clears undo)
                    let mut m = Mods::default();
                    if r(10) < 2 { m.shift = true; }
                    app.key_down(k, m, false, now); app.key_up(k);
                    format!("tap {k:?} {m:?}")
                };
                steps.push(ev);
                now += 0.01; app.update(now);
            }
            for h in held.drain(..) { app.key_up(h); }
            if app.shell.loads != loads || app.undo_len() >= 200 { println!("skip {seed}"); continue; }
            println!("seed {seed} checked with {} undo steps", app.undo_len());
            while app.can_undo() { app.undo(); }
            if plain(&app.song) != orig {
                let (a, b) = (orig.to_text(), app.song.to_text());
                let diff: Vec<String> = a.lines().zip(b.lines()).filter(|(x, y)| x != y).take(3).map(|(x, y)| format!("{x} | {y}")).collect();
                fails.push(format!("seed {seed}: {diff:?} (lines {} vs {})", a.lines().count(), b.lines().count()));
            }
        }
        for f in &fails { println!("{f}"); }
        assert!(fails.is_empty(), "{} runs don't undo back", fails.len());
    }
}
