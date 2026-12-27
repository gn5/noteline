//! The RHY page (2026-12-15: practise placements over any chord progression): one-bar programs of hits, one shown at a
//! time, a browser of them all, eight chains of them with their own loops, one playing beside the song when turned on, and one
//! kind of hit for the whole page. 2026-12-16: eight pages of them. Frames 255–259, 266–268.
mod scratch;
use noteline_core::{app::{Area, Focus, Key, Mods, RhyRow, RhyZone, CHAINS, PAGES, PAGE_BARS, PAGE_CHAINS, PROGRAMS, STEPS}, model::*, pad::Button, player::{MidiEvent, PlayMode}, transport::{HostPos, Transport}, App, Canvas};

const SR: f64 = 48000.0;
/// 120 bpm: a 16th 0.125 s, a bar 2 s; a note on each beat, its pitch 60 + slot.
fn song(slots: usize) -> Song {
    let mut s = String::from("tracker 1\nbpm 120\nloop -\nseq");
    for i in 0..slots { s += &format!(" {i}"); }
    s += "\ntrack 0 0 0\n";
    for i in 0..slots {
        s += "pattern\nvoice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";
        for b in 0..4 { s += &format!("note {} {} 80 6 0\n", b * 4, 60 + i); }
    }
    Song::from_text(&s).unwrap()
}
/// The page as it was before there were eight (24 bars, eight chains), which the app still reads: page 1. Its first bars: quarters,
/// the backbeat, the off-beats, the Charleston, its answer, the son clave, the tresillo running on, the anticipations.
fn one_page() -> String {
    let bars: [&[u32]; 8] = [&[0, 4, 8, 12], &[4, 12], &[2, 6, 10, 14], &[0, 6], &[2, 8], &[0, 3, 6, 10, 12], &[0, 3, 6, 8, 11, 14], &[6, 14]];
    let chains: [&[usize]; 4] = [&[0, 1, 2, 3], &[3, 4], &[5, 6], &[2, 7]];
    let mut seq: Vec<usize> = (0..24).collect();
    for c in 0..8 { for k in 0..16 { seq.push(chains.get(c).and_then(|c| c.get(k)).copied().unwrap_or(24)); } }
    let mut s = format!("rhyon 0\nrhychain 0\nrhy tracker 1\nrhy tk 63000\nrhy bpm 100\nrhy loop -\nrhy seq {}\nrhy track 9 0 9 sound keys vel 100 len 6.25\n", seq.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "));
    for i in 0..25 {
        s += "rhy pattern\nrhy voice\nrhy rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";
        for t in bars.get(i).copied().unwrap_or(&[]) { s += &format!("rhy note {t} 76 100 6.25 0\n"); }
    }
    s
}
struct User { app: App, now: f64, tr: Transport<u8>, t: f64, main: Vec<MidiEvent>, rhy: Vec<MidiEvent> }
impl User {
    fn new(slots: usize) -> User {
        let mut app = App::new(song(slots));
        app.set_library(scratch::scratch("rhythm_lib"));
        app.rhythm_restore(&one_page(), 0.0);
        User { app, now: 0.0, tr: Transport::new(), t: 0.0, main: vec![], rhy: vec![] }
    }
    fn key(&mut self, k: Key) { self.app.key_down(k, Mods::default(), false, self.now); self.app.key_up(k); self.now += 0.01; }
    fn hold(&mut self, h: Key, keys: &[Key]) { self.app.key_down(h, Mods::default(), false, self.now); for k in keys { self.key(*k); } self.app.key_up(h); }
    fn pad(&mut self, b: Button) { self.app.pad_down(b, self.now); self.app.pad_up(b, self.now); self.now += 0.01; }
    /// The page's own app.
    fn r(&self) -> &App { self.app.rhythm.as_ref().unwrap() }
    fn chain(&self) -> Vec<usize> { self.r().rhythm_chain(self.r().rhythm_cursor().0).steps.iter().map(|p| p + 1).collect() }
    /// The chain picked, written as these bars (from 1), no loop.
    fn set_chain(&mut self, bars: &[usize]) {
        let r = self.app.rhythm.as_mut().unwrap();
        let at = PROGRAMS + r.rhythm_cursor().0 * STEPS;
        for k in 0..STEPS { r.song.seq[at + k] = bars.get(k).map_or(PROGRAMS, |b| b - 1); }
    }
    fn zone(&self) -> RhyZone { self.r().rhythm_zone().unwrap() }
    /// The hits of program `n` (from 1), in 16ths.
    fn hits(&self, n: usize) -> Vec<f64> { self.r().song.patterns[n - 1][0].notes.keys().map(|k| time_of(*k)).collect() }
    /// Blocks of 256 frames up to `t`.
    fn run(&mut self, t: f64, host: Option<&mut HostPos>) {
        let mut host = host;
        while self.t < t {
            let t1 = self.t + 256.0 / SR;
            self.tr.block(&mut self.app, self.t, t1, 0.5 / SR, host.as_deref(), None, 0.0, |_| Some(0));
            self.main.extend(self.tr.here.iter().map(|e| e.0));
            self.rhy.extend(self.tr.rhythm().copied());
            if let Some(h) = host.as_deref_mut() { if let (Some(p), Some(b)) = (h.ppq.as_mut(), h.tempo) { *p += 256.0 / SR * b / 60.0; } }
            self.t = t1;
        }
        self.now = self.now.max(self.t);
    }
    fn struck(ev: &[MidiEvent]) -> Vec<f64> { ev.iter().filter(|e| e.is_on()).map(|e| (e.t * 1000.0).round() / 1000.0).collect() }
    fn shot(&self, name: &str) {
        let mut c = Canvas::new(noteline_core::view::W, noteline_core::view::H, 2.0);
        noteline_core::view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
}
fn balanced(ev: &[MidiEvent]) {
    let mut on: Vec<(u8, u8)> = vec![];
    for e in ev.iter().filter(|e| e.is_note()) {
        let k = (e.msg[0] & 15, e.msg[1]);
        if e.is_on() { assert!(!on.contains(&k), "struck while on: {k:?} at {}", e.t); on.push(k); } else { on.retain(|x| *x != k); }
    }
    assert!(on.is_empty(), "left on: {on:?}");
}

#[test]
fn one_bar_is_edited_and_any_bar_is_a_move_away() {
    let mut u = User::new(2);
    u.app.go_to(Area::Sequence);
    u.key(Key::M);                                             // the page map: under SEQ
    assert_eq!(u.app.focus, Focus::Rhythm);
    assert_eq!((u.zone(), u.r().view_slot()), (RhyZone::Bar, 0));
    assert_eq!(u.hits(1), [0.0, 4.0, 8.0, 12.0]);
    u.shot("255_rhythm");
    // I twice: the bars; → and ↓ show each one large as the cursor comes onto it
    u.key(Key::I); assert_eq!(u.zone(), RhyZone::Chains);
    u.key(Key::I); assert_eq!(u.zone(), RhyZone::Bars);
    for k in [Key::K, Key::Semicolon, Key::Semicolon] { u.key(k); }
    assert_eq!(u.r().view_slot(), 8);
    u.shot("256_rhythm_bars");
    // ← from the first of a row: into the bar; hits on the first row and three rows down
    for _ in 0..3 { u.key(Key::J); }
    assert_eq!((u.zone(), u.r().view_slot()), (RhyZone::Bar, 6));
    u.key(Key::O); for _ in 0..2 { u.key(Key::Semicolon); } u.key(Key::I);
    assert_eq!((u.zone(), u.r().view_slot()), (RhyZone::Bar, 8));
    u.key(Key::D);
    for _ in 0..3 { u.key(Key::K); }
    u.key(Key::D);
    assert_eq!(u.hits(9), [0.0, 3.0]);
    // the cursor stays in the bar at either end
    for _ in 0..40 { u.key(Key::K); }
    assert_eq!((u.r().view_slot(), u.r().cur_s()), (8, 15));
    for _ in 0..40 { u.key(Key::L); }
    assert_eq!((u.r().view_slot(), u.r().cur_s()), (8, 0));
    // the bars again: D puts this one on the chain's step (the first); on its "+" it makes the chain longer, time after time
    u.key(Key::O);
    u.key(Key::D);
    assert_eq!(u.chain(), [9, 2, 3, 4]);
    u.key(Key::O);
    for _ in 0..6 { u.key(Key::Semicolon); }
    u.key(Key::I);
    u.key(Key::L); u.key(Key::L);                              // ↑ from the first row: the chains
    assert_eq!(u.zone(), RhyZone::Chains);
    u.key(Key::I);
    for _ in 0..3 { u.key(Key::D); u.key(Key::Semicolon); }
    assert_eq!(&u.chain()[..4], [9, 2, 3, 4]);
    assert_eq!(u.chain().len(), 7);
    // Z: a copy of it in a free bar, the cursor there; X+D empties it
    let here = u.r().view_slot();
    u.app.rhythm.as_mut().unwrap().seq_cur = 5; u.key(Key::Z);
    let copy = u.r().view_slot();
    assert!(copy != here && copy != 5 && u.hits(copy + 1) == u.hits(6), "{copy}");
    u.app.key_down(Key::X, Mods::default(), false, u.now); u.key(Key::D); u.app.key_up(Key::X);
    assert!(u.hits(copy + 1).is_empty() && !u.hits(6).is_empty());
}

#[test]
fn eight_chains_are_stepped_through_from_anywhere() {
    let mut u = User::new(1);
    u.app.go_to(Area::Rhythm);
    assert_eq!(u.chain(), [1, 2, 3, 4]);
    // U / P (pad: left stick) while on the bar: the chain changes, the bar on screen doesn't
    u.key(Key::P); assert_eq!((u.chain(), u.zone(), u.r().view_slot()), (vec![4, 5], RhyZone::Bar, 0));
    u.key(Key::P); assert_eq!(u.chain(), [6, 7]);
    u.key(Key::U); assert_eq!(u.chain(), [4, 5]);
    u.pad(Button::LRight); assert_eq!(u.chain(), [6, 7]);
    // on the chains: ↑↓, the same step if it has one, else its "+"; the number row
    u.key(Key::I); u.key(Key::Semicolon);
    assert_eq!((u.r().rhythm_cursor(), u.r().view_slot()), ((2, 1), 6));
    u.key(Key::K); assert_eq!(u.r().rhythm_cursor(), (3, 1));
    u.key(Key::K); assert_eq!(u.r().rhythm_cursor(), (4, 0), "an empty one: its +");
    u.key(Key::D); assert_eq!(u.chain(), [8], "the bar shown last");
    u.key(Key::Semicolon); u.key(Key::D);
    u.hold(Key::D, &[Key::J, Key::L]);                         // D + arrows: the bar before, a row of the browser up
    assert_eq!(u.chain(), [8, 1]);
    u.key(Key::Digit(1)); assert_eq!(u.chain(), [1, 2, 3, 4]);
    u.key(Key::Digit(8)); assert_eq!((u.r().rhythm_cursor().0, u.chain().len()), (7, 0));
    u.key(Key::Digit(3));
    // ↓ past the last: the bars
    for _ in 0..6 { u.key(Key::K); }
    assert_eq!((u.zone(), u.r().rhythm_cursor().0), (RhyZone::Bars, PAGE_CHAINS - 1));
    u.key(Key::Digit(5));
    u.shot("257_rhythm_chains");
    // undo goes back to the chain it was made on
    u.app.key_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, u.now); u.app.key_up(Key::Z);
    assert_eq!((u.zone(), u.r().rhythm_cursor()), (RhyZone::Chains, (4, 1)));
    assert_eq!(u.chain(), [8, 8]);
}

#[test]
fn another_chain_takes_over_at_the_next_bar() {
    for at in [0.4, 1.0, 1.8, 1.95] {
        let mut u = User::new(1);
        u.hold(Key::F, &[Key::U]);
        u.app.go_to(Area::Rhythm);
        u.key(Key::Space);
        u.run(2.0 + at, None);
        u.key(Key::P);                                         // chain 2: the Charleston, its answer
        u.run(11.0, None);
        let p = places(&u);
        let bar = |b: i64| p.iter().filter(|x| x.0 == b).map(|x| x.1).collect::<Vec<_>>();
        assert_eq!((bar(0), bar(1)), (vec![0.0, 4.0, 8.0, 12.0], vec![4.0, 12.0]), "{at}: the bar playing is played to its end");
        assert_eq!((bar(2), bar(3), bar(4)), (vec![0.0, 6.0], vec![2.0, 8.0], vec![0.0, 6.0]), "{at}");
        // an empty one: silence; back: from the next bar again
        u.key(Key::Digit(8));
        u.app.rhythm.as_mut().unwrap().focus = Focus::Pattern;
        u.key(Key::Space);
        u.run(u.t + 0.5, None);
        balanced(&u.rhy);
    }
    let mut u = User::new(1);
    u.hold(Key::F, &[Key::U]);
    u.app.go_to(Area::Rhythm);
    for _ in 0..5 { u.key(Key::P); }                           // chain 6, empty
    u.key(Key::Space);
    u.run(3.0, None);
    assert!(u.rhy.is_empty());
    for _ in 0..5 { u.key(Key::U); }
    u.run(6.5, None);
    assert_eq!(&places(&u)[..4], [(2, 0.0), (2, 4.0), (2, 8.0), (2, 12.0)], "the song has gone on: it comes in on its bar");
    // a loop set on it while it plays: from the next bar too
    u.key(Key::Space);
}

#[test]
fn every_hit_is_the_page_s_one() {
    let mut u = User::new(1);
    u.app.go_to(Area::Rhythm);
    let all = |u: &User| { let mut v: Vec<(i32, i32, f64)> = u.r().song.patterns.iter().flat_map(|p| p[0].notes.values().map(|n| (n.midi, n.vel, pct_of_len(n.len)))).collect(); v.dedup(); v };
    assert_eq!(all(&u), [(76, 100, 6.25)]);
    // D, X and C with the arrows on a hit: every hit of every bar
    u.hold(Key::D, &[Key::Semicolon]);
    u.hold(Key::X, &[Key::K]);
    u.hold(Key::C, &[Key::L]);
    assert_eq!(all(&u), [(77, 90, 12.5)]);
    assert_eq!(u.hits(1).len(), 4, "and no hit more or less");
    // a degree typed is a hit like the others; 0 (a blank) takes it out
    u.key(Key::K); u.key(Key::Digit(3));
    assert_eq!((u.hits(1), all(&u)), (vec![0.0, 1.0, 4.0, 8.0, 12.0], vec![(77, 90, 12.5)]));
    u.key(Key::Digit(0));
    assert_eq!(u.hits(1), [0.0, 4.0, 8.0, 12.0]);
    // nudges stay each hit's own
    u.key(Key::L); u.hold(Key::B, &[Key::K]);
    let n: Vec<bool> = u.r().song.patterns[0][0].notes.values().map(|n| n.off != 0).collect();
    assert_eq!(n, [true, false, false, false]);
    // the settings, left of the bar; BKSP as it came; one undo step each
    u.key(Key::J);
    assert_eq!((u.zone(), u.r().inner.as_ref().unwrap().row), (RhyZone::Settings, Some(RhyRow::On)));
    u.key(Key::K); u.key(Key::Backspace);
    u.key(Key::K); u.key(Key::Backspace);
    u.key(Key::K); u.key(Key::Backspace);
    assert_eq!(all(&u), [(76, 100, 6.25)]);
    u.app.key_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, u.now); u.app.key_up(Key::Z);
    assert_eq!(all(&u), [(76, 100, 12.5)]);
    // a song's notes pasted there turn into its hits too
    let text = u.r().song.to_text();
    assert!(Song::read(&text, PROGRAMS).unwrap() == u.r().song && Song::from_text(&text).is_none(), "more bars than a song has patterns");
}

#[test]
fn a_bar_alone_is_heard_with_g() {
    let mut u = User::new(1);
    u.app.go_to(Area::Rhythm);
    u.key(Key::I); u.key(Key::I);
    u.key(Key::Semicolon);                                     // bar 2: the backbeat
    u.run(0.1, None);
    u.now = 0.1;
    u.key(Key::G);
    u.run(2.5, None);
    let r: Vec<f64> = User::struck(&u.rhy).iter().map(|t| ((t - 0.105) / 0.125 * 100.0).round() / 100.0).collect();
    assert_eq!(r.iter().map(|x| x.round()).collect::<Vec<_>>(), [4.0, 12.0]);
    balanced(&u.rhy);
    // Space while it sounds: cut short, the song starts
    u.key(Key::G);
    u.run(u.t + 0.2, None);
    u.rhy.clear();
    u.key(Key::Space);
    u.run(u.t + 1.5, None);
    assert!(u.app.player.playing && u.rhy.iter().all(|e| !e.is_on()));
}

#[test]
fn the_chain_plays_beside_the_song_whatever_it_does() {
    let mut u = User::new(3);
    // off: nothing
    u.key(Key::Space);
    u.run(3.0, None);
    assert!(u.rhy.is_empty() && !u.main.is_empty());
    u.key(Key::Space);
    u.run(3.2, None);
    balanced(&u.main);
    // F+U: on, from any page; the song loops its second bar, the chain walks through its four programs
    u.main.clear();
    u.hold(Key::F, &[Key::U]);
    assert!(u.app.rhythm_on());
    u.app.play_mode = PlayMode::LoopBar;
    u.app.go_to(Area::Sequence); u.app.seq_cur = 1;
    u.key(Key::Space);
    u.run(u.t + 12.0, None);
    let (m, r) = (User::struck(&u.main), User::struck(&u.rhy));
    let t0 = m[0];
    let rel: Vec<f64> = r.iter().map(|t| ((t - t0) * 1000.0).round() / 1000.0).collect();
    let e = |bar: usize, at: &[f64]| at.iter().map(|x| ((bar as f64 * 2.0 + x * 0.125) * 1000.0).round() / 1000.0).collect::<Vec<_>>();
    let mut want = vec![];
    for b in 0..5 { want.extend(e(b, [&[0.0, 4.0, 8.0, 12.0][..], &[4.0, 12.0], &[2.0, 6.0, 10.0, 14.0], &[0.0, 6.0]][b % 4])); }
    assert!(rel.len() >= want.len(), "{rel:?}");
    for (a, b) in rel.iter().zip(&want) { assert!((a - b).abs() < 0.0011, "{rel:?}\n{want:?}"); }
    assert!(u.main.iter().filter(|e| e.is_on()).all(|e| e.msg[1] == 61), "the song stays on its bar");
    // on the page: the playhead in the program playing, the chain's step marked
    u.app.go_to(Area::Rhythm);
    u.shot("258_rhythm_playing");
    u.key(Key::Space);                                         // Space there stops both
    assert!(!u.app.player.playing);
    u.run(u.t + 0.5, None);
    assert!(!u.r().player.playing);
    balanced(&u.main); balanced(&u.rhy);
}

/// The chain's hits from 2 s a bar on, as (bar, 16th) from the song's first note.
fn places(u: &User) -> Vec<(i64, f64)> {
    let t0 = User::struck(&u.main)[0];
    User::struck(&u.rhy).iter().map(|t| { let x = ((t - t0) / 0.125 * 100.0).round() / 100.0; ((x / 16.0).floor() as i64, x.rem_euclid(16.0)) }).collect()
}

#[test]
fn a_loop_in_the_chain_goes_round_and_on_off_waits_for_the_bar() {
    let mut u = User::new(2);
    u.app.go_to(Area::Rhythm);
    u.key(Key::I); u.key(Key::Semicolon);                      // the chain's second step
    u.app.key_down(Key::S, Mods::default(), false, u.now); u.key(Key::Semicolon); u.app.key_up(Key::S);
    u.key(Key::A);                                             // steps 2–3 loop
    assert_eq!(u.r().rhythm_chain(0).looped, Some((1, 2)));
    u.shot("259_rhythm_loop");
    // off: Space plays the song alone; F+U half way through the second bar: from the third, the loop's step that would be there
    u.key(Key::Space);
    u.run(3.1, None);
    assert!(u.rhy.is_empty());
    u.hold(Key::F, &[Key::U]);
    u.run(8.2, None);
    let p = places(&u);
    assert!(p.iter().all(|(b, _)| *b >= 2), "{p:?}");
    assert_eq!(&p[..6], [(2, 4.0), (2, 12.0), (3, 2.0), (3, 6.0), (3, 10.0), (3, 14.0)]);
    // off again: it stops, nothing left on, the song goes on
    u.hold(Key::F, &[Key::U]);
    let (n, m) = (u.rhy.iter().filter(|e| e.is_on()).count(), u.main.len());
    u.run(12.0, None);
    assert!(u.rhy.iter().filter(|e| e.is_on()).count() <= n + 1 && u.main.len() > m);
    balanced(&u.rhy);
}

#[test]
fn its_settings_undo_and_keys_are_its_own() {
    let mut u = User::new(2);
    let (song0, steps) = (u.app.song.clone(), u.app.history_ids().0.len());
    u.app.go_to(Area::Rhythm);
    u.key(Key::J);                                             // ← from the bar: ON
    u.key(Key::D);
    assert!(u.app.rhythm_on());
    for _ in 0..4 { u.key(Key::K); }                           // TICKS, the last (no sound to pick without the engine)
    u.hold(Key::D, &[Key::J]);
    assert_eq!(u.r().song.ticks, 3);
    assert_eq!(u.hits(1), [0.0, 4.0, 8.0, 12.0], "hits keep their time");
    u.key(Key::Backspace);
    assert_eq!(u.r().song.ticks, 4);
    // into the programs, delete a hit, take it back: the song is never touched
    u.key(Key::Semicolon);
    assert_eq!(u.r().focus, Focus::Pattern);
    u.key(Key::Backspace);
    assert_eq!(u.hits(1).len(), 3);
    u.app.key_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, u.now); u.app.key_up(Key::Z);
    assert_eq!(u.hits(1).len(), 4);
    assert_eq!((u.app.song == song0, u.app.history_ids().0.len()), (true, steps));
    // the keys that belong to the app: the page map (PLAY is right of it), the help and back
    u.key(Key::Slash);
    assert!(u.app.help.open);
    u.key(Key::Escape);
    assert!(!u.app.help.open && u.app.focus == Focus::Rhythm);
    u.key(Key::Period);
    assert_eq!(u.app.area(), Area::Play);
    u.key(Key::N);
    assert_eq!(u.app.focus, Focus::Rhythm);
    // what has no meaning there does nothing: layouts, locks, play mode, a score, mutes
    for k in [Key::H, Key::V] { u.key(k); }
    u.hold(Key::F, &[Key::I, Key::O, Key::M, Key::N, Key::T]);
    let r = u.r();
    assert_eq!((r.layout, r.perform, r.score, r.player.lock_start, r.song.tracks[0].mute, r.song.tracks[0].solo), (noteline_core::Layout::Bars, false, false, None, false, false));
    // a key held over the way out: not held there
    u.app.key_down(Key::D, Mods::default(), false, u.now);
    u.app.go_to(Area::Pattern);
    u.app.key_up(Key::D);
    u.key(Key::K);
    assert!(u.app.song == song0, "nothing edited");
}

#[test]
fn a_chain_grows_shrinks_and_keeps_its_loop() {
    let mut u = User::new(1);
    u.app.go_to(Area::Rhythm);
    u.key(Key::I);
    u.key(Key::Z);                                             // a copy of the step
    assert_eq!((u.chain(), u.r().rhythm_cursor()), (vec![1, 1, 2, 3, 4], (0, 1)));
    // steps 2–3 looped: a copy inside makes it longer, a step before it moves it, one taken out shortens it
    u.app.key_down(Key::S, Mods::default(), false, u.now); u.key(Key::Semicolon); u.app.key_up(Key::S);
    u.key(Key::A);
    let lp = |u: &User| u.r().rhythm_chain(0).looped;
    assert_eq!(lp(&u), Some((1, 2)));
    u.key(Key::J); u.key(Key::Z);
    assert_eq!((u.chain(), lp(&u)), (vec![1, 1, 1, 2, 3, 4], Some((1, 3))));
    for _ in 0..2 { u.key(Key::J); }
    u.key(Key::Backspace);
    assert_eq!((u.chain(), lp(&u)), (vec![1, 1, 2, 3, 4], Some((0, 2))));
    u.key(Key::Backspace);
    assert_eq!((u.chain(), lp(&u)), (vec![1, 2, 3, 4], Some((0, 1))));
    for _ in 0..9 { u.key(Key::Backspace); }
    assert_eq!((u.chain().len(), lp(&u)), (0, None));
    assert_eq!(u.hits(2), [4.0, 12.0], "its bars are all there");
    // sixteen steps at most
    u.key(Key::D);
    for _ in 0..30 { u.key(Key::Z); }
    assert_eq!(u.chain().len(), STEPS);
    u.key(Key::I);
    for _ in 0..3 { u.key(Key::D); }
    assert_eq!(u.chain().len(), STEPS);
    // the other chains never moved
    assert_eq!((1..4).map(|c| u.r().rhythm_chain(c).steps.len()).collect::<Vec<_>>(), [2, 2, 2]);
}

#[test]
fn the_controller_does_the_same() {
    let mut u = User::new(2);
    u.app.go_to(Area::Rhythm);
    u.pad(Button::LDown); u.pad(Button::LDown);                // the left stick: the chains, the bars
    assert_eq!(u.zone(), RhyZone::Bars);
    for b in [Button::Down, Button::Right, Button::Right] { u.pad(b); }
    u.pad(Button::LDown);                                      // the bar
    u.pad(Button::A);
    assert_eq!(u.hits(9), [0.0]);
    u.pad(Button::LUp);
    u.pad(Button::A);                                          // on the chain's first step
    assert_eq!(u.chain(), [9, 2, 3, 4]);
    u.pad(Button::LUp);
    u.pad(Button::LB);                                         // loop
    assert_eq!(u.r().rhythm_chain(0).looped, Some((0, 0)));
    u.app.pad_down(Button::A, u.now); u.pad(Button::X); u.app.pad_up(Button::A, u.now);     // A then X: a copy
    assert_eq!(u.chain(), [9, 9, 2, 3, 4]);
    u.app.pad_down(Button::B, u.now); u.pad(Button::A); u.app.pad_up(Button::B, u.now);     // B + A: out
    assert_eq!(u.chain(), [9, 2, 3, 4]);
    // both triggers: no PLAY cross there; Menu plays the song
    u.app.pad_down(Button::LT, u.now); u.app.pad_down(Button::RT, u.now); u.app.pad_up(Button::RT, u.now); u.app.pad_up(Button::LT, u.now);
    u.pad(Button::Menu);
    assert!(u.app.player.playing);
    u.pad(Button::Menu);
    assert!(!u.app.player.playing);
}

#[test]
fn it_comes_back_with_the_session_and_stays_out_of_songs() {
    let mut u = User::new(2);
    u.app.go_to(Area::Rhythm);
    u.key(Key::K); u.key(Key::D);
    u.key(Key::P); u.key(Key::I); u.key(Key::Z); u.key(Key::A);
    u.hold(Key::F, &[Key::U]);
    let text = u.app.session_text();
    let mut b = App::new(song(1));
    b.set_library(scratch::scratch("rhythm_lib"));
    assert!(b.restore_session(&text, 0.0, &|_| None));
    assert_eq!((b.focus, b.rhythm_on()), (Focus::Rhythm, true));
    assert_eq!(b.rhythm.as_ref().unwrap().song.to_text(), u.r().song.to_text());
    assert_eq!((b.rhythm.as_ref().unwrap().rhythm_cursor().0, u.chain(), u.r().rhythm_chain(1).looped), (1, vec![4, 4, 5], Some((1, 1))));
    assert_eq!(b.session_text(), text);
    assert!(!u.app.song.to_text().contains("rhy"));
    // the plugin's state: a song's text with the page's lines after it, which any build reads as the song
    let state = format!("{}\n{}", u.app.song.to_text(), u.app.rhythm_save().unwrap().lines());
    assert!(Song::from_text(&state).unwrap() == u.app.song);
    // another song: the page stays, in its meter
    let mut s = song(1); s.set_meter(3);
    u.app.load_song(s, u.now);
    assert!(u.app.rhythm_on());
    assert_eq!((u.r().song.beats_per_bar, u.hits(1)), (3, vec![0.0, 1.0, 4.0, 8.0]));
    u.app.load_song(song(1), u.now);
    assert_eq!(u.hits(1), [0.0, 1.0, 4.0, 8.0, 12.0]);
    // lines it can't make a page of: it stays as it is
    for bad in ["", "rhyon 1\nrhy tracker 1\nrhy seq 0\n", "rhy nonsense"] { b.rhythm_restore(bad, 0.0); assert!(b.rhythm_on()); }
}

#[test]
fn it_follows_the_tempo_the_cue_and_the_host() {
    // another tempo half way: the two stay together
    let mut u = User::new(2);
    u.hold(Key::F, &[Key::U]);
    u.set_chain(&[1]);
    u.key(Key::Space);
    u.run(2.7, None);
    u.app.song.bpm = 91.0;
    u.run(9.0, None);
    let (m, r) = (User::struck(&u.main), User::struck(&u.rhy));
    assert_eq!(m.len(), r.len());
    for (a, b) in m.iter().zip(&r) { assert!((a - b).abs() < 0.0011, "{m:?}\n{r:?}"); }
    // a cue cuts the bar: the chain starts its next one with the song's
    u.key(Key::Space);
    u.run(9.5, None);
    u.main.clear(); u.rhy.clear();
    u.app.song.bpm = 120.0;
    u.app.player.cue.set_on(true);
    u.key(Key::Space);
    u.run(u.t + 1.3, None);
    u.app.player.cue.fire();
    u.run(u.t + 3.0, None);
    let (m, r) = (User::struck(&u.main), User::struck(&u.rhy));
    assert_eq!(m.len(), r.len());
    for (a, b) in m.iter().zip(&r) { assert!((a - b).abs() < 0.0011, "{m:?}\n{r:?}"); }
    u.app.player.cue.set_on(false);
    u.key(Key::Space);
    u.run(u.t + 0.5, None);
    balanced(&u.main); balanced(&u.rhy);
    // a host from its fourth bar: the chain's step that would be there by then (four steps: the fourth)
    let mut u = User::new(2);
    u.hold(Key::F, &[Key::U]);
    let mut h = HostPos { playing: true, ppq: Some(12.0), tempo: Some(120.0), cycle: None };
    u.run(3.9, Some(&mut h));
    let r: Vec<f64> = User::struck(&u.rhy).iter().map(|t| (t / 0.125).round()).collect();
    assert_eq!(r, [0.0, 6.0, 16.0, 20.0, 24.0, 28.0]);
    h.playing = false;
    u.run(4.2, Some(&mut h));
    balanced(&u.main); balanced(&u.rhy);
}

#[test]
fn a_pre_roll_and_locks_leave_it_in_whole_bars() {
    // before bar, 2 beats: the chain starts with the bar, not with the pre-roll
    let mut u = User::new(2);
    u.hold(Key::F, &[Key::U]);
    u.app.play_mode = PlayMode::BeforeBar; u.app.pre_beats = 2;
    u.app.seq_cur = 1;
    u.key(Key::Space);
    u.run(6.0, None);
    let (m, r) = (User::struck(&u.main), User::struck(&u.rhy));
    let bar = m[0] + 1.0;                                      // (two beats of the slot before)
    assert_eq!(u.main.iter().find(|e| e.is_on() && e.msg[1] == 61).map(|e| ((e.t - bar) * 1000.0).round()), Some(0.0));
    assert!((r[0] - bar).abs() < 0.0011, "{m:?}\n{r:?}");
    assert!((r[4] - bar - 2.5).abs() < 0.0011, "then the second program's first hit, on beat 2");
    u.key(Key::Space);
    u.run(6.3, None);
    balanced(&u.rhy);
    // the locks go round two beats of the song: the chain still goes by whole bars
    let mut u = User::new(1);
    u.hold(Key::F, &[Key::U]);
    u.app.player.lock_start = Some((0, 0)); u.app.player.lock_end = Some((0, key(8.0)));
    u.app.play_mode = PlayMode::Locks;
    u.key(Key::Space);
    u.run(8.0, None);
    let p = places(&u);
    assert_eq!(&p[..10], [(0, 0.0), (0, 4.0), (0, 8.0), (0, 12.0), (1, 4.0), (1, 12.0), (2, 2.0), (2, 6.0), (2, 10.0), (2, 14.0)]);
}

#[test]
fn enter_there_is_heard_and_space_lets_it_go() {
    let mut u = User::new(1);
    u.app.go_to(Area::Rhythm);
    u.key(Key::G);
    u.run(0.2, None);
    assert_eq!(u.rhy.iter().filter(|e| e.is_on()).count(), 1);
    u.key(Key::Space);
    assert!(!u.app.player.playing, "the first Space only lets go");
    u.run(0.4, None);
    balanced(&u.rhy);
}

/// Random keys and buttons on and around the page while it plays, retimes and loads: the programs and the chain stay what they are,
/// nothing is left on, and no panic. A long run: SEEDS=300 LEN=1500 in release.
#[test]
fn random_keys_keep_it_whole() {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    for seed in env("FROM", 1)..=env("SEEDS", 12) {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut rnd = move |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 11) % n };
        let mut u = User::new(1 + rnd(4) as usize);
        u.app.go_to(Area::Rhythm);
        let keys = [Key::A, Key::S, Key::D, Key::F, Key::G, Key::Z, Key::X, Key::C, Key::V, Key::B, Key::N, Key::M, Key::H, Key::Y, Key::J, Key::K, Key::L, Key::Semicolon, Key::U, Key::I, Key::O, Key::P,
                    Key::Q, Key::W, Key::Digit(0), Key::Digit(1), Key::Digit(3), Key::Digit(5), Key::Space, Key::Enter, Key::Backspace, Key::Escape, Key::Tab, Key::Slash, Key::Comma, Key::Period];
        let pads = [Button::A, Button::B, Button::X, Button::Y, Button::LB, Button::RB, Button::LT, Button::RT, Button::Up, Button::Down, Button::Left, Button::Right, Button::LUp, Button::LDown, Button::LLeft, Button::LRight,
                    Button::RUp, Button::RDown, Button::RLeft, Button::RRight, Button::Menu, Button::View, Button::L3, Button::R3, Button::Share];
        let (mut kd, mut pd): (Vec<Key>, Vec<Button>) = (vec![], vec![]);
        let mut busy = 0;
        for _ in 0..env("LEN", 250) {
            u.now += 0.02;
            // the audio keeps up, some blocks without the app
            while u.t < u.now {
                let t1 = u.t + 256.0 / SR;
                if busy == 0 && rnd(40) == 0 { busy = rnd(12); }
                if busy > 0 { busy -= 1; u.tr.skip(u.t, t1, 0.5 / SR, 0.0, |_| Some(0)); u.main.extend(u.tr.here.iter().map(|e| e.0)); u.rhy.extend(u.tr.rhythm().copied()); u.t = t1; } else { u.run(t1 - 1e-9, None); }
            }
            let what = rnd(20);
            if std::env::var("SHOW").is_ok() { println!("{:.2} t {:.2} act {what} focus {:?} playing {} latched {} seq {} perform {}", u.now, u.t, u.app.focus, u.app.player.playing, u.app.player.latched.len(), u.app.seq_cur, u.app.perform); }
            match what {
                0..=8 => { let k = keys[rnd(keys.len() as u64) as usize]; u.app.key_down(k, Mods { cmd: rnd(12) == 0 && k == Key::Z, ..Mods::default() }, rnd(6) == 0, u.now); if rnd(4) == 0 { kd.push(k); } else { u.app.key_up(k); } }
                9..=13 => { let b = pads[rnd(pads.len() as u64) as usize]; u.app.pad_down(b, u.now); if rnd(4) == 0 { pd.push(b); } else { u.app.pad_up(b, u.now); } }
                14 => { for k in kd.drain(..) { u.app.key_up(k); } for b in pd.drain(..) { u.app.pad_up(b, u.now); } }
                15 => { if u.app.focus != Focus::Rhythm { u.app.go_to(Area::Rhythm); } }
                16 => { u.app.pad_tick(u.now); if rnd(3) == 0 { let s = u.app.session_text(); let mut b = App::new(song(1)); assert!(b.restore_session(&s, 0.0, &|_| None)); assert!(b.rhythm.as_ref().unwrap().song == u.r().song, "seed {seed}"); } }
                17 | 18 => u.now += rnd(60) as f64 * 0.01,
                _ => { if rnd(3) == 0 { u.app.song.bpm = 60.0 + rnd(140) as f64; } let mut c = Canvas::new(noteline_core::view::W, noteline_core::view::H, 0.5); noteline_core::view::draw(&mut c, &u.app, u.now); }
            }
            let r = u.r();
            assert_eq!(r.song.seq[..PROGRAMS], (0..PROGRAMS).collect::<Vec<_>>(), "seed {seed}: the programs");
            assert_eq!((r.song.seq.len(), r.song.loop_range), (PROGRAMS + CHAINS * STEPS, None), "seed {seed}");
            for c in 0..CHAINS {
                let (ch, all) = (r.rhythm_chain(c), &r.song.seq[PROGRAMS + c * STEPS..PROGRAMS + (c + 1) * STEPS]);
                assert!(all[..ch.steps.len()].iter().all(|p| p / PAGE_BARS == c / PAGE_CHAINS) && all[ch.steps.len()..].iter().all(|p| *p == PROGRAMS), "seed {seed}: chain {c} {all:?}");
                assert!(ch.looped.is_none_or(|(a, b)| a <= b && b < ch.steps.len()), "seed {seed}: its loop");
                let marks = (0..STEPS).filter(|k| !r.song.mark(PROGRAMS + c * STEPS + k).is_none()).count();
                assert!(marks == ch.looped.map_or(0, |(a, b)| if a == b { 1 } else { 2 }), "seed {seed}: marks of chain {c}");
            }
            let mut hits: Vec<(i32, i32, i64)> = r.song.patterns.iter().flat_map(|p| p[0].notes.values().map(|n| (n.midi, n.vel, n.len))).collect();
            hits.sort(); hits.dedup();
            assert!(hits.len() <= 1 && r.song.patterns[PROGRAMS][0].notes.is_empty(), "seed {seed}: {hits:?}");
            assert_eq!((r.song.tracks.len(), r.song.beats_per_bar), (1, u.app.song.beats_per_bar), "seed {seed}");
            assert_eq!(r.view_slot() / PAGE_BARS, r.rhythm_page(), "seed {seed}: the bar on screen is the page's");
            assert!(r.seq_cur < r.song.seq.len() && (r.focus != Focus::Pattern || r.seq_cur < PROGRAMS), "seed {seed}: {:?} at {}", r.focus, r.seq_cur);
        }
        for k in kd { u.app.key_up(k); } for b in pd { u.app.pad_up(b, u.now); }
        u.app.pad_release_all();
        let (t, now) = (u.t, u.t.max(u.now));
        u.app.player.stop(t); u.app.player.release_latched(now);
        u.app.rhythm.as_mut().unwrap().player.release_latched(now);
        u.run(u.t.max(now) + 9.0, None);                        // (a bar heard alone goes to its end: seven beats at 60 at most)
        for ev in [&u.main, &u.rhy] {
            let mut on = std::collections::BTreeSet::new();
            for e in ev.iter().filter(|e| e.is_note()) { let k = (e.msg[0] & 15, e.msg[1]); if e.is_on() { on.insert(k); } else { on.remove(&k); } }
            if !on.is_empty() { for e in ev.iter().rev().take(14) { println!("{:.3} {:x?} end t {t:.3} now {now:.3}", e.t, e.msg); } }
            assert!(on.is_empty(), "seed {seed}: left on {on:?}");
        }
    }
}

/// Eight pages (2026-12-16), each with chains and bars of its own: ← from the chains (→ from the bar) is the list of them; U / P go on
/// from a page's last chain into the next page; what is done on one leaves the others alone.
#[test]
fn eight_pages_each_with_its_own_chains_and_bars() {
    let mut u = User::new(1);
    u.app.go_to(Area::Rhythm);
    let before = u.r().song.clone();
    u.key(Key::Semicolon);                                     // → from the bar
    assert_eq!((u.zone(), u.r().rhythm_page()), (RhyZone::Pages, 0));
    u.key(Key::K); u.key(Key::K);
    assert_eq!((u.zone(), u.r().rhythm_page(), u.r().rhythm_cursor().0), (RhyZone::Pages, 2, 2 * PAGE_CHAINS));
    assert_eq!(u.r().view_slot() / PAGE_BARS, 2, "its own bar on screen");
    u.shot("266_rhythm_pages");
    u.key(Key::Digit(5)); assert_eq!(u.r().rhythm_page(), 4);
    u.shot("267_rhythm_sextuplets");
    for _ in 0..4 { u.key(Key::L); }
    u.key(Key::L); assert_eq!(u.r().rhythm_page(), 0, "the first: no further");
    u.key(Key::K);
    // → its chains; the number row: a chain of this page; ← from the first step: the pages again
    u.key(Key::Semicolon);
    assert_eq!((u.zone(), u.r().rhythm_cursor()), (RhyZone::Chains, (PAGE_CHAINS, 0)));
    u.key(Key::Digit(8)); assert_eq!(u.r().rhythm_cursor().0, 2 * PAGE_CHAINS - 1);
    // ↓ from the last chain is the page's bars, P goes on into the next page, U back
    u.key(Key::P); assert_eq!((u.r().rhythm_page(), u.r().rhythm_cursor().0), (2, 2 * PAGE_CHAINS));
    u.key(Key::U); assert_eq!((u.r().rhythm_page(), u.r().rhythm_cursor().0), (1, 2 * PAGE_CHAINS - 1));
    u.key(Key::K); assert_eq!((u.zone(), u.r().view_slot() / PAGE_BARS), (RhyZone::Bars, 1));
    for _ in 0..40 { u.key(Key::K); u.key(Key::Semicolon); }
    assert_eq!(u.r().view_slot(), 2 * PAGE_BARS - 1, "its last bar, not the next page's");
    assert!(u.r().song == before, "nothing edited so far");
    // a bar made here goes onto a chain of this page; D + arrows stay among its bars
    u.key(Key::I); u.key(Key::D); u.key(Key::O);
    u.key(Key::D);
    let c = u.r().rhythm_cursor().0;
    assert_eq!(u.r().rhythm_chain(c).steps[0], 2 * PAGE_BARS - 1);
    u.key(Key::O);
    u.hold(Key::D, &[Key::Semicolon, Key::K]);
    assert_eq!(u.r().rhythm_chain(c).steps[0], 2 * PAGE_BARS - 1);
    for p in 0..PAGES { if p != 1 { assert!((0..PAGE_CHAINS).all(|k| chain(&before, p * PAGE_CHAINS + k) == chain(&u.r().song, p * PAGE_CHAINS + k)), "page {p}"); } }
    // each page remembers its chain
    u.key(Key::J); assert_eq!(u.zone(), RhyZone::Pages);
    u.key(Key::K); u.key(Key::L);
    assert_eq!(u.r().rhythm_cursor().0, c);
    u.key(Key::J); assert_eq!(u.zone(), RhyZone::Bar);
    // undo goes back to the page it was made on
    u.app.key_down(Key::P, Mods::default(), false, u.now); u.app.key_up(Key::P);
    assert_eq!(u.r().rhythm_page(), 2);
    for _ in 0..3 { u.app.key_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, u.now); u.app.key_up(Key::Z); u.now += 0.01; }
    assert_eq!(u.r().rhythm_page(), 1);
    assert!(u.r().song == before);
    // kept with the session: page, chain, all of it
    let t = u.app.session_text();
    let mut b = App::new(song(1));
    b.set_library(scratch::scratch("rhythm_lib"));
    assert!(b.restore_session(&t, 0.0, &|_| None));
    assert_eq!((b.rhythm.as_ref().unwrap().rhythm_page(), b.session_text() == t), (1, true));
}
fn chain(s: &Song, c: usize) -> Vec<usize> { s.seq[PROGRAMS + c * STEPS..PROGRAMS + (c + 1) * STEPS].to_vec() }

/// The one page there was is read as page 1, whatever its meter and ticks; the others are as they come.
#[test]
fn the_single_page_of_before_is_page_one() {
    let fresh = App::new(song(1));
    let f = fresh.rhythm.as_ref().unwrap();
    for (from, to) in [("rhy bpm 100", "rhy bpm 100"), ("rhy bpm 100", "rhy bpm 100\nrhy meter 4 3"), ("rhy loop -", "rhy loop -\nrhy mark 25 |:\nrhy mark 26 :|2\nrhy set 9 hit.sound 1")] {
        let mut a = App::new(song(1));
        a.rhythm_restore(&one_page().replace(from, to).replace("rhychain 0", "rhychain 2"), 0.0);
        let r = a.rhythm.as_ref().unwrap();
        assert_eq!((r.rhythm_page(), r.rhythm_cursor().0), (0, 2));
        assert_eq!(r.rhythm_chain(0).steps, [0, 1, 2, 3]);
        assert_eq!(r.rhythm_chain(0).looped, to.contains("mark").then_some((1, 2)));
        assert_eq!(r.rhythm_hit(), to.contains("hit.sound") as usize, "its sound kept");
        assert_eq!(r.song.patterns[7][0].notes.keys().map(|k| time_of(*k)).collect::<Vec<_>>(), [6.0, 14.0]);
        assert!((8..24).all(|p| r.song.patterns[p][0].notes.is_empty()));
        for c in PAGE_CHAINS..CHAINS { assert_eq!(r.rhythm_chain(c), f.rhythm_chain(c)); }
        for p in PAGE_BARS..PROGRAMS {
            let (x, y) = (&r.song.patterns[p][0].notes, &f.song.patterns[p][0].notes);
            assert!(x.len() == y.len() && x.iter().zip(y).all(|((a, n), (b, m))| a + n.off == b + m.off), "{to}: bar {p} keeps its times");
        }
    }
}

/// What the pages come with: every chain filled, every hit on its place when it plays beside the song, triplets too, and the
/// same round after round.
#[test]
fn the_pages_come_filled_and_play_on_their_places() {
    let mut u = User::new(1);
    u.app = App::new(song(1));
    u.app.go_to(Area::Rhythm);
    let r = u.r();
    assert_eq!((r.rhythm_page(), r.rhythm_cursor(), r.view_slot()), (0, (0, 0), 0));
    assert!((0..CHAINS).all(|c| !r.rhythm_chain(c).steps.is_empty()));
    // page 4's first chain: twelve triplets, on rows of their own
    let p = r.rhythm_chain(3 * PAGE_CHAINS).steps[0];
    let k: Vec<Tk> = r.song.patterns[p][0].notes.keys().copied().collect();
    assert_eq!(k, (0..12).map(|i| i * 4 * TK / 3).collect::<Vec<_>>());
    assert_eq!(r.song.patterns[p][0].rows, k);
    let song0 = r.song.clone();
    // the fullest bar there is, large: 24 hits
    for k in [Key::Semicolon, Key::Digit(5), Key::Semicolon, Key::Digit(8), Key::Semicolon, Key::Semicolon] { u.key(k); }
    assert_eq!(u.hits(u.r().view_slot() + 1).len(), 24);
    u.shot("269_rhythm_full_bar");
    u.hold(Key::F, &[Key::U]);
    for c in 0..CHAINS {
        let st = u.r().rhythm_chain(c).steps;
        u.app = { let mut a = App::new(song(1)); a.rhythm_restore(&u.app.rhythm_save().unwrap().lines().lines().map(|l| if l.starts_with("rhychain") { format!("rhychain {c}\n") } else { format!("{l}\n") }).collect::<String>(), 0.0); a };
        (u.t, u.now, u.tr) = (0.0, 0.0, Transport::new());
        u.main.clear(); u.rhy.clear();
        assert!(u.app.rhythm_on() && u.r().song == song0, "chain {c}");
        u.app.toggle_play(0.0);
        let bars = st.len().max(2) + 1;
        u.run(bars as f64 * 2.0 + 0.06, None);
        let t0 = User::struck(&u.main)[0];
        let got: Vec<f64> = u.rhy.iter().filter(|e| e.is_on()).map(|e| (e.t - t0) / 0.125).filter(|t| *t < bars as f64 * 16.0 - 0.01).collect();
        let want: Vec<f64> = (0..bars).flat_map(|b| song0.patterns[st[b % st.len()]][0].notes.keys().map(|k| b as f64 * 16.0 + time_of(*k)).collect::<Vec<_>>()).collect();
        assert_eq!(got.len(), want.len(), "chain {c}");
        for (g, w) in got.iter().zip(&want) { assert!((g - w).abs() < 0.01, "chain {c}: {g} for {w}"); }
    }
}

/// Another page picked while the song plays: its chain takes over at the next bar, as another chain does.
#[test]
fn another_page_takes_over_at_the_next_bar() {
    let mut u = User::new(1);
    u.hold(Key::F, &[Key::U]);
    u.app.go_to(Area::Rhythm);
    u.key(Key::Space);
    u.run(2.9, None);
    u.key(Key::Semicolon); u.key(Key::Digit(4));               // page 4: triplets
    u.shot("268_rhythm_page_playing");
    u.run(6.2, None);
    let p = places(&u);
    let bar = |b: i64| p.iter().filter(|x| x.0 == b).count();
    assert_eq!((bar(0), bar(1), bar(2)), (4, 2, 12));
    u.key(Key::Space);
    u.run(u.t + 1.0, None);
    balanced(&u.rhy);
}

/// FOLLOW (2026-12-27, the last of the settings on the left): while the chain plays the large bar is the one that sounds; off, it stays the cursor's.
#[test]
fn follow_turns_the_large_bar_with_the_chain() {
    let mut u = User::new(2);
    u.app.go_to(Area::Rhythm);
    u.set_chain(&[1, 3, 5]);
    u.hold(Key::F, &[Key::U]);
    let tick = |u: &mut User, t: f64| { u.run(t, None); u.app.update(u.now); };
    // off, as it comes: it stays
    u.key(Key::Space);
    let t0 = u.t;
    tick(&mut u, t0 + 3.0);
    assert_eq!((u.zone(), u.r().rhythm_bar()), (RhyZone::Bar, 0));
    // on: the last setting, D
    u.key(Key::Left); assert_eq!(u.zone(), RhyZone::Settings);
    for _ in 0..9 { u.key(Key::Down); }
    assert_eq!(u.r().inner.as_ref().unwrap().row, Some(RhyRow::Follow));
    u.key(Key::D);
    assert!(u.r().inner.as_ref().unwrap().follow);
    tick(&mut u, t0 + 3.2);
    assert_eq!(u.r().rhythm_bar(), 2, "the second step's bar");
    u.shot("299_rhythm_follow");
    // on the chains the cursor stays on its step, only the large bar turns; a key there still means the step
    u.key(Key::Right); u.key(Key::I); assert_eq!(u.zone(), RhyZone::Chains);
    let step = u.r().rhythm_cursor();
    tick(&mut u, t0 + 5.0);
    assert_eq!((u.r().rhythm_bar(), u.r().rhythm_cursor(), u.r().view_slot()), (4, step, 0));
    u.shot("300_rhythm_follow_chains");
    // on the small bars too
    u.key(Key::I); assert_eq!(u.zone(), RhyZone::Bars);
    let cur = u.r().view_slot();
    tick(&mut u, t0 + 7.0);
    assert_eq!((u.r().rhythm_bar(), u.r().view_slot()), (0, cur));
    // on the bar the cursor goes along, and an edit is in the bar that shows
    u.key(Key::I); assert_eq!(u.zone(), RhyZone::Bar);
    tick(&mut u, t0 + 9.0);
    assert_eq!((u.r().rhythm_bar(), u.r().seq_cur, u.zone()), (2, 2, RhyZone::Bar));
    // a chain of another page picked: the page stays there while the old one plays its bar out
    for _ in 0..PAGE_CHAINS { u.key(Key::P); }
    let page = u.r().rhythm_page();
    u.app.update(u.now);
    assert_eq!((page, u.r().rhythm_page(), u.r().rhythm_bar() / PAGE_BARS), (1, 1, 1));
    tick(&mut u, t0 + 11.0);
    assert_eq!((u.r().rhythm_page(), u.r().rhythm_bar()), (1, u.r().rhythm_chain(PAGE_CHAINS).steps[u.r().player.place(u.now).and_then(|p| App::rhythm_step(p.0)).unwrap().1]));
    // stopped: the bar it was on stays; the switch comes back with the session, and is off in one without it
    let bar = u.r().rhythm_bar();
    u.key(Key::Space); u.app.update(u.now);
    assert_eq!(u.r().rhythm_bar(), bar);
    let s = u.app.session_text();
    let mut b = App::new(song(1));
    assert!(b.restore_session(&s, 0.0, &|_| None) && b.rhythm.as_ref().unwrap().inner.as_ref().unwrap().follow);
    assert!(b.restore_session(&s.replace("rhyfollow 1\n", ""), 0.0, &|_| None) && !b.rhythm.as_ref().unwrap().inner.as_ref().unwrap().follow);
    // the controller: the same, A
    let mut u = User::new(1);
    u.app.go_to(Area::Rhythm);
    u.pad(Button::Left);
    for _ in 0..9 { u.pad(Button::Down); }
    u.pad(Button::A); assert!(u.r().inner.as_ref().unwrap().follow);
    u.pad(Button::A); assert!(!u.r().inner.as_ref().unwrap().follow);
}
