//! End-user tests: drive the app only with key presses, then check the state, the MIDI output
//! and the rendered screen (frames are written to target/frames/*.png for inspection).

use noteline_core::app::{Advance, Area, Field, Focus, TrkField};
use noteline_core::model::*;
#[allow(unused_imports)]
use noteline_core::model::{Fx, FxKind};
use noteline_core::player::PlayMode;
use noteline_core::{view, App, Canvas, Key, Mods};

struct User { app: App, now: f64 }

impl User {
    fn new() -> User { User { app: App::new(Song::demo()), now: 1.0 } }
    fn press(&mut self, k: Key) { self.press_m(k, Mods::default()); }
    /// A key on the keyboard (the layout: remapped letters, H J K L, the modifier letters), not an action.
    fn key(&mut self, k: Key) { self.app.key_down(k, Mods::default(), false, self.now); self.app.key_up(k); }
    /// Keys on the keyboard: `holds` go down in order, each of `keys` is tapped, then the holds come up.
    fn kb(&mut self, holds: &[Key], keys: &[Key]) {
        for h in holds { self.app.key_down(*h, Mods::default(), false, self.now); }
        for k in keys { self.key(*k); }
        for h in holds.iter().rev() { self.app.key_up(*h); }
    }
    fn press_m(&mut self, k: Key, m: Mods) { self.app.act_down(k, m, false, self.now); self.app.act_up(k); }
    fn hold(&mut self, h: Key, keys: &[Key]) {
        self.app.act_down(h, Mods::default(), false, self.now);
        for k in keys { self.press(*k); }
        self.app.act_up(h);
    }
    fn shift(&mut self, k: Key) { self.press_m(k, Mods { shift: true, ..Mods::default() }); }
    fn alt_shift(&mut self, k: Key) { self.press_m(k, Mods { shift: true, alt: true, ..Mods::default() }); }
    /// Hold `h`, press each key with a modifier, let go.
    fn hold_m(&mut self, h: Key, m: Mods, keys: &[Key]) {
        self.app.act_down(h, Mods::default(), false, self.now);
        for k in keys { self.press_m(*k, m); }
        self.app.act_up(h);
    }
    fn cmd(&mut self, k: Key) { self.press_m(k, Mods { cmd: true, ..Mods::default() }); }
    fn undo(&mut self) { self.cmd(Key::Z); }
    fn redo(&mut self) { self.press_m(Key::Z, Mods { cmd: true, shift: true, ..Mods::default() }); }
    fn alt(&mut self, k: Key) { self.press_m(k, Mods { alt: true, ..Mods::default() }); }
    fn note(&self) -> Option<Note> { self.app.note_at().cloned() }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
    fn advance(&mut self, secs: f64) -> Vec<noteline_core::MidiEvent> {
        let mut out = vec![];
        let end = self.now + secs;
        while self.now < end { self.now += 0.001; self.app.update(self.now); out.extend(self.app.player.drain(self.now)); }
        out
    }
}

#[test]
fn starts_on_the_demo_song() {
    let mut u = User::new();
    assert_eq!(u.app.cur_s(), 10);
    assert_eq!(u.note().unwrap().midi, 75); // 3b (Eb) in octave 5
    u.frame("01_start");
}

#[test]
fn add_note_copies_nearest_and_edits_in_scale() {
    let mut u = User::new();
    u.press(Key::Right);                       // to voice 2 (→ skips the fx slots), nearest row to t=10
    for _ in 0..8 { u.press(Key::Up); }        // row 2
    assert!(u.note().is_none());
    u.press(Key::X);                           // copies the E4 above …
    assert_eq!(u.note().unwrap().midi, 64);
    let gap = |a: f64, b: f64| (b - a) / 16.0 * 100.0;
    assert_eq!(u.note().unwrap().len, len_of_pct(gap(2.0, 8.15)), "… but stops at the next note (step 9, nudged)");
    assert_eq!(u.app.voice(1).notes[&0].len, len_of_pct(gap(0.0, 2.0)), "and the E4 above now ends where it starts");
    u.hold(Key::X, &[Key::Right, Key::Right, Key::Up]);   // F, G, then an octave up
    assert_eq!(u.note().unwrap().midi, 79);
    u.hold(Key::Z, &[Key::Down]);              // velocity -10
    // already touching the next note: C held with the arrow key repeating doesn't grow it
    let d = Mods::default();
    u.app.act_down(Key::C, d, false, u.now);
    for k in [Key::Up, Key::Right] { u.app.act_down(k, d, true, u.now); u.app.act_up(k); }
    u.app.act_up(Key::C);
    assert_eq!(u.note().unwrap().len, len_of_pct(gap(2.0, 8.15)));
    u.hold(Key::C, &[Key::Up, Key::Right]);    // a fresh press there goes on past it: length +11, overlapping
    let n = u.note().unwrap();
    assert_eq!(n.vel, 72 - 10); assert!((pct_of_len(n.len) - (gap(2.0, 8.15) + 11.0)).abs() < 1e-3);
    u.press(Key::Y); assert_eq!(pc_of(u.note().unwrap().midi), 9);
    u.press(Key::B);        assert_eq!(pc_of(u.note().unwrap().midi), 8);
    u.hold(Key::Z, &[Key::X]);                 // Z+X deletes
    assert!(u.note().is_none());
    u.frame("02_edit");
}

#[test]
fn split_a_beat_into_five_and_nudge() {
    let mut u = User::new();
    u.press(Key::Right); u.press(Key::Right);   // column 2 → column 3
    for _ in 0..6 { u.press(Key::Up); }        // row 4
    u.shift(Key::Down); u.shift(Key::Down); u.shift(Key::Down);
    u.hold(Key::D, &[Key::Digit(5)]);
    let rows: Vec<f64> = u.app.voice(2).rows.iter().map(|r| (time_of(*r) * 100.0).round() / 100.0).collect();
    assert_eq!(&rows[4..10], &[4.0, 4.8, 5.6, 6.4, 7.2, 8.0]);
    u.press(Key::Down); u.press(Key::X);
    u.hold(Key::N, &[Key::Right, Key::Right]);
    assert!((time_of(u.note().unwrap().off) - 0.10).abs() < 1e-9);
    u.frame("03_split_nudge");
}

#[test]
fn sequence_add_duplicate_loop() {
    let mut u = User::new();
    u.press(Key::Tab);                          // into the sequence
    assert_eq!(u.app.focus, Focus::Sequence);
    u.press(Key::Down); u.shift(Key::Down);     // select slots 1-2
    u.press(Key::L);
    assert_eq!(u.app.song.loop_range, Some((1, 2)));
    u.press(Key::D);                            // duplicate slot 2 as a new pattern
    assert_eq!(u.app.song.seq, vec![0, 1, 0, 2, 1]);
    u.press(Key::Down); u.press(Key::Down);     // to "+"
    u.press(Key::X);
    assert_eq!(u.app.song.seq.len(), 6);
    u.frame("04_sequence");
}

#[test]
fn moving_past_the_bar_and_alt_jumps_between_patterns() {
    let mut u = User::new();
    for _ in 0..5 { u.press(Key::Down); }       // row 10 -> 14 -> next slot row 0
    assert_eq!((u.app.seq_cur, u.app.cur_s()), (1, 0));
    u.press(Key::Up);
    assert_eq!(u.app.seq_cur, 0);
    u.alt(Key::Down); u.alt(Key::Down);
    assert_eq!(u.app.seq_cur, 2);
    u.alt(Key::Up);
    assert_eq!(u.app.seq_cur, 1);
}

#[test]
fn play_fields_and_bpm() {
    let mut u = User::new();
    u.press(Key::Tab);                          // into the sequence
    for _ in 0..5 { u.press(Key::Down); }       // 4 slots, "+", then the fields
    assert_eq!(u.app.seq_field, Some(Field::Mode));
    u.hold(Key::X, &[Key::Left]);                          // round to the last: bar start · loop bar · loop seq · locks · before bar · before cursor
    assert_eq!(u.app.play_mode, PlayMode::BeforeCursor);
    u.press(Key::Right); u.hold(Key::X, &[Key::Up]);        // the fields are one line: ←→ between them
    assert_eq!(u.app.pre_beats, 5);
    for _ in 0..15 { u.press(Key::Right); }                // enter · then · follow · cue · hold · edit/play · stop · signs · notes · score · score key · staves · bars · transpose · bpm (at the right end)
    assert_eq!(u.app.seq_field, Some(Field::Bpm));
    u.hold(Key::X, &[Key::Down, Key::Right]);
    assert_eq!(u.app.song.bpm, 111.0);
    u.frame("05_play_fields");
    u.press(Key::H);
    u.frame("06_help");
}

#[test]
fn playback_sends_midi_on_the_right_channels_and_times() {
    let mut u = User::new();
    u.press(Key::Space);
    let start = u.now;
    let ev = u.advance(2.1);                    // just over one bar at 120 bpm
    let ons: Vec<_> = ev.iter().filter(|e| e.is_on() && e.msg[0] & 15 < 3).collect();   // columns 1–3
    // pattern 00 has 8 + 3 + 3 notes
    assert_eq!(ons.iter().filter(|e| e.t < start + 2.04).count(), 14);
    // first notes on beat 1 on channels 0, 1, 2
    let first: Vec<u8> = ons.iter().filter(|e| e.t < start + 0.06).map(|e| e.msg[0] & 15).collect();
    assert_eq!(first.len(), 3);
    // the nudged note of voice 2 (step 8 + 0.15) at 120 bpm: 0.125 s per step
    let nudged = ons.iter().find(|e| e.msg[0] & 15 == 1 && e.msg[1] == 65).unwrap();
    assert!(((nudged.t - (start + 0.05)) - 8.15 * 0.125).abs() < 0.002, "{}", nudged.t - start);
    u.frame("07_playing");
    u.press(Key::Space);
    let tail = u.advance(0.05);
    assert!(tail.iter().all(|e| !e.is_on()));
}

#[test]
fn pre_roll_keeps_the_view() {
    let mut u = User::new();
    u.alt(Key::Down);                          // view slot 1
    u.app.play_mode = PlayMode::BeforeBar; u.app.pre_beats = 2;
    u.press(Key::Space);
    u.advance(0.4);
    assert_eq!(u.app.seq_cur, 1);              // still showing slot 1 while hearing slot 0
    assert!(u.app.player.now_playing(u.now).unwrap().pre);
    u.advance(1.0);
    assert!(!u.app.player.now_playing(u.now).unwrap().pre);
}

#[test]
fn undo_and_redo_edits() {
    let mut u = User::new();
    assert_eq!(u.note().unwrap().midi, 75);
    u.hold(Key::X, &[Key::Right, Key::Right, Key::Up]); // three edits while X is held = one undo step
    let edited = u.note().unwrap().midi;
    assert_ne!(edited, 75);
    u.press(Key::Up); u.press(Key::X);         // add a note on row 9
    assert!(u.note().is_some());
    u.undo();                           // undo the new note; cursor goes back to row 9
    assert_eq!(u.app.cur_s(), 9);
    assert!(u.note().is_none());
    u.undo();                           // undo the pitch edits in one go
    assert_eq!((u.app.cur_s(), u.note().unwrap().midi), (10, 75));
    u.undo();                           // nothing more to undo
    assert_eq!(u.note().unwrap().midi, 75);
    u.redo();
    assert_eq!(u.note().unwrap().midi, edited);
    u.redo();
    assert_eq!(u.app.cur_s(), 9);
    assert!(u.note().is_some());
    // a new edit clears redo
    u.undo();
    assert!(u.app.can_redo());
    u.press(Key::T);
    assert!(!u.app.can_redo());
    // sequence edits undo too
    u.press(Key::Tab); u.press(Key::D);
    assert_eq!(u.app.song.seq.len(), 5);
    u.undo();
    assert_eq!(u.app.song.seq, vec![0, 1, 0, 1]);
}

#[test]
fn copy_rows_and_paste_into_another_track_and_a_split() {
    let mut u = User::new();
    for _ in 0..10 { u.press(Key::Up); }       // voice 1, row 0
    for _ in 0..7 { u.shift(Key::Down); }      // select rows 0-7 (notes on 0, 4, 6)
    u.cmd(Key::C);
    assert_eq!(u.app.clip.as_ref().unwrap().voices[0].notes.len(), 3);
    u.press(Key::Right); u.press(Key::Down);   // voice 2, row 8
    assert_eq!(u.app.cur_s(), 8);
    u.cmd(Key::V);                           // replaces steps 8-15 of voice 2
    let got: Vec<(i64, i32)> = u.app.voice(1).notes.iter().map(|(k, n)| (*k, n.midi)).collect();
    let m = |s: f64| key(s);
    assert_eq!(got, vec![(m(0.0), 64), (m(8.0), 72), (m(12.0), 79), (m(14.0), 76)]);
    u.frame("08_paste");
    u.undo();
    assert_eq!(u.app.voice(1).notes.len(), 3);
    assert!((time_of(u.app.voice(1).notes[&m(8.0)].off) - 0.15).abs() < 1e-9); // the nudged note is back
    // paste on step 11 of the melody, whose last beat is triplets (12, 13.33, 14.67): steps 11-15
    // are cleared, the note at +0 lands on 11, the one at +4 (step 15) snaps to the triplet 14.67,
    // the one at +6 falls past the bar end and is dropped
    u.press(Key::Left);
    while u.app.cur_s() < 11 { u.press(Key::Down); }
    u.cmd(Key::V);
    let v = u.app.voice(0);
    let tail: Vec<(i64, i32)> = v.notes.iter().filter(|(k, _)| **k >= m(11.0)).map(|(k, n)| (*k, n.midi)).collect();
    assert_eq!(tail, vec![(m(11.0), 72), (m(12.0 + 8.0 / 3.0), 79)]);
    assert_eq!(v.notes[&m(10.0)].midi, 75);    // the note before the paste is untouched
    u.frame("09_paste_triplets");
}

#[test]
fn song_saves_and_loads_as_text() {
    let mut u = User::new();
    u.press(Key::Tab); u.press(Key::Down); u.press(Key::L); // loop slot 1
    u.press(Key::Right);
    u.hold(Key::N, &[Key::Right]);                          // a nudge, so a non-integer offset is saved
    let text = u.app.song.to_text();
    assert!(text.starts_with("tracker 1\n"));
    let back = Song::from_text(&text).expect("reads its own output");
    assert_eq!(back, u.app.song);                           // triplet rows, splits, nudges, loop: exact
    assert!(Song::from_text("tracker 1\nseq 5\n").is_none()); // a broken song is refused, not loaded
    assert!(Song::from_text("hello").is_none());
    let mut fresh = App::new(Song::demo());
    fresh.load_song(back, 0.0);
    assert!(!fresh.can_undo());
    assert_eq!(fresh.song.loop_range, Some((1, 1)));
}

#[test]
fn following_a_host_transport_starts_mid_bar() {
    let mut u = User::new();
    // the host starts at bar 2, beat 3 (step 8): slot 1 (pattern 01) has notes on 8 and 10 for voice 1
    let song = u.app.song.clone();
    let slot = u.app.player.slot_for_bar(&song, 1);
    assert_eq!(slot, 1);
    let now = u.now;
    u.app.player.start_at(&song, slot, 8.0, now);
    let ev = u.advance(0.3);
    let ons: Vec<_> = ev.iter().filter(|e| e.is_on() && e.msg[0] & 15 < 3).collect();   // columns 1–3
    assert!(ons.iter().all(|e| e.t >= now - 1e-9));
    // step 8 notes start right away (no 50 ms start delay), step 10 two 16ths (0.25 s) later
    let v1: Vec<f64> = ons.iter().filter(|e| e.msg[0] & 15 == 0).map(|e| ((e.t - now) * 1000.0).round()).collect();
    assert_eq!(v1, vec![0.0, 250.0]);
    // with a loop on slots 1-2, bar 5 of the host is slot 1 again: 0 1 2 | 1 2 | 1
    u.app.song.loop_range = Some((1, 2));
    assert_eq!(u.app.player.slot_for_bar(&u.app.song, 5), 1);
    assert_eq!(u.app.player.slot_for_bar(&u.app.song, 4), 2);
    assert_eq!(u.app.player.slot_for_bar(&u.app.song, 3), 1);
}

#[test]
fn typed_notes_land_closest_to_the_note_above() {
    use noteline_core::app::pick_octave;
    assert_eq!(pick_octave(71, 0, None), 72);      // after a 7 (B4), a 1 is the C just above
    assert_eq!(pick_octave(72, 11, None), 71);     // after a 1, a 7 is the B just below
    assert_eq!(pick_octave(60, 6, None), 66);      // a tie (tritone) goes up
    assert_eq!(pick_octave(60, 7, Some(-1)), 55);  // - : the octave below the previous note's
    assert_eq!(pick_octave(60, 0, Some(1)), 72);   // + : the octave above

    let mut u = User::new();                       // melody: C6 on step 9, Eb5 on 11
    u.press(Key::Up);                              // step 10 (row 9), empty
    u.press(Key::U);                               // 7: B5, just under the C6 above
    assert_eq!(u.note().unwrap().midi, 83);
    u.press(Key::Down);                            // step 11 has Eb5; typing replaces its pitch
    u.press(Key::Q);                               // 1 after 7: C6, the one above
    assert_eq!(u.note().unwrap().midi, 84);
    u.press(Key::Down);                            // step 12, empty
    u.press(Key::Minus);
    assert_eq!(u.app.pending_oct, Some(-1));
    u.frame("10_minus_pending");
    u.press(Key::E);                               // -3: E in the octave below C6's
    assert_eq!(u.note().unwrap().midi, 76);
    assert_eq!(u.app.pending_oct, None);
    u.press(Key::Plus); u.press(Key::Digit(3));    // +3b: Eb an octave above C6's octave
    assert_eq!(u.note().unwrap().midi, 99);
    u.press(Key::Minus); u.press(Key::Up); u.press(Key::Down); // anything else cancels the -
    u.press(Key::Digit(2));                        // 2b closest to C6 (row above): Db6
    assert_eq!(u.note().unwrap().midi, 85);
    // the hold keys still work over the piano keys: D+3 splits, and digits under D don't type notes
    let before = u.app.voice(0).notes.len();
    u.hold(Key::D, &[Key::Digit(3)]);
    assert_eq!(u.app.voice(0).notes.len(), before);
    u.frame("11_typed_notes");
}

/// The step the playhead is drawn on in track 1 (looks for the cyan marker on the screen, left of the
/// timeline dots), if any. The playhead glides, so: the step it is in (from that row down to the next).
fn playhead_step_on_screen(u: &mut User) -> Option<usize> {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    u.app.update(u.now);
    view::draw(&mut c, &u.app, u.now);
    let x = (150.0 - 10.0) as usize * 2;           // just left of column 1's dots
    (0..16).find(|s| {
        let y = (75.0 + 30.0 * *s as f32) as usize * 2;
        (y - 2..y + 58).any(|yy| c.buf[yy * c.w + x] == view::col::CYAN)
    })
}

#[test]
fn pre_roll_before_the_cursor_shows_the_playhead_coming() {
    let mut u = User::new();                   // cursor on step 11 (row 10) of track 1
    for _ in 0..2 { u.press(Key::Down); }      // step 13 (t = 12)
    u.app.play_mode = PlayMode::BeforeCursor; u.app.pre_beats = 2;
    u.press(Key::Space);
    u.advance(0.05 + 2.0 * 0.125 + 0.01);      // start delay, then two 16ths
    let np = u.app.player.now_playing(u.now).unwrap();
    assert_eq!((np.slot, np.step, np.pre), (0, 6, true), "pre-roll starts 2 beats (8 steps) before the cursor");
    assert_eq!(playhead_step_on_screen(&mut u), Some(6), "the playhead is visible during the pre-roll");
    u.frame("12_pre_roll");
    u.advance(1.0);                            // 8 more 16ths: past the cursor
    assert_eq!(u.app.player.now_playing(u.now).unwrap().step, 14);
    assert_eq!(playhead_step_on_screen(&mut u), Some(14));
}

#[test]
fn before_cursor_uses_the_pattern_cursor_even_from_the_play_fields() {
    let mut u = User::new();                   // cursor on step 11 of track 1
    u.press(Key::Down);                        // step 12 (t = 11)
    u.press(Key::Down);                        // step 13 (t = 12): the yellow dot of beat 4
    u.press(Key::Tab); u.press(Key::Tab);      // Tab, Tab: to the PLAY fields, as when setting them
    u.app.play_mode = PlayMode::BeforeCursor; u.app.pre_beats = 1;
    u.press(Key::Space);
    u.advance(0.05 + 0.01);
    let np = u.app.player.now_playing(u.now).unwrap();
    assert_eq!((np.slot, np.step, np.pre), (0, 8, true), "1 beat before the cursor: from beat 3 (the red dot) of this pattern");
    u.advance(4.0 * 0.125);
    let np = u.app.player.now_playing(u.now).unwrap();
    assert_eq!((np.slot, np.step, np.pre), (0, 12, false), "then the cursor's beat");
}

#[test]
fn tab_and_alt_numbers_move_between_the_areas() {
    let mut u = User::new();
    assert_eq!(u.app.area(), Area::Pattern);
    u.press(Key::Tab); assert_eq!(u.app.area(), Area::Sequence);
    u.press(Key::Tab); assert_eq!(u.app.area(), Area::Play);
    u.press(Key::Tab); assert_eq!(u.app.area(), Area::Tracks);
    u.press(Key::Tab); assert_eq!(u.app.area(), Area::Files);
    u.press(Key::Tab); assert_eq!(u.app.area(), Area::Rhythm);
    u.press(Key::Tab); assert_eq!(u.app.area(), Area::Pattern);
    u.shift(Key::Tab); assert_eq!(u.app.area(), Area::Rhythm, "Shift+Tab goes back");
    u.shift(Key::Tab); assert_eq!(u.app.area(), Area::Files);
    u.alt(Key::Digit(2)); assert_eq!(u.app.area(), Area::Sequence);
    u.alt(Key::Digit(1)); assert_eq!(u.app.area(), Area::Pattern);
    assert_eq!((u.app.cur_v, u.app.cur_s(), u.note().unwrap().midi), (0, 10, 75), "the pattern cursor is where it was");
    u.alt(Key::Digit(2)); assert_eq!(u.app.song.seq.len(), 4, "Alt+2 doesn't type a flat");
}

#[test]
fn tracks_page_adds_columns_up_to_64_and_sets_their_midi_channel() {
    let mut u = User::new();
    u.alt(Key::Digit(4));                                   // tracks page
    assert_eq!(u.app.focus, Focus::Tracks);
    for _ in 0..3 { u.press(Key::Down); }                   // past the 3 columns, onto "+"
    for _ in 0..70 { u.press(Key::X); for _ in 0..3 { u.press(Key::Down); } }
    assert_eq!(u.app.song.tracks.len(), 64, "stops at 64 columns");
    assert!(u.app.song.patterns.iter().all(|p| p.len() == 64), "every pattern has a voice per column");
    let chs: Vec<u8> = u.app.song.tracks.iter().map(|t| t.ch).collect();
    assert_eq!(chs, [0, 1, 2, 3, 0, 4, 4].into_iter().chain(5..16).chain([15; 46]).collect::<Vec<u8>>(), "new columns take the free channels, then the one above");
    u.frame("13_tracks_page");

    // column 2 onto MIDI channel 10
    for _ in 1..u.app.trk.cur { u.press(Key::Up); }
    assert_eq!((u.app.trk.cur, u.app.trk.field), (1, TrkField::Ch));
    u.hold(Key::X, &[Key::Right; 8]);
    assert_eq!(u.app.song.tracks[1].ch, 9);
    u.press(Key::Escape);
    assert_eq!((u.app.focus, u.app.cur_v), (Focus::Pattern, 1), "back in the pattern, on that column");

    // its notes go out on channel 10
    u.press(Key::Space);
    let sent = u.advance(0.1);
    assert!(sent.iter().any(|e| e.is_on() && e.msg[0] == 0x99), "column 2 plays on channel 10");
    assert!(sent.iter().any(|e| e.is_on() && e.msg[0] == 0x90), "column 1 still on channel 1");
    u.press(Key::Space);

    // and the song text keeps the channels
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(back, u.app.song);
}

#[test]
fn columns_past_seven_are_in_the_next_view() {
    let mut u = User::new();
    u.alt(Key::Digit(4));
    for _ in 0..3 { u.press(Key::Down); }
    for _ in 0..5 { u.press(Key::X); u.press(Key::Down); }   // 8 columns
    u.press(Key::Escape);
    assert_eq!(u.app.cur_v, 7);
    assert_eq!((u.app.view, u.app.view_cols()), (1, vec![7]), "column 8 is in the second view (7 a view)");
    u.frame("14_scrolled");
    u.press(Key::Left);
    assert_eq!(u.app.cur_v, 7, "←→ never scroll: the view holds only column 8");
    u.shift(Key::V);
    assert_eq!((u.app.view, u.app.cur_v), (0, 0), "Shift+V: the first view, on its first column");
}

#[test]
fn m_and_arrows_move_the_column_with_its_notes() {
    let mut u = User::new();
    let (a, b) = (u.app.song.patterns[0][0].clone(), u.app.song.patterns[0][1].clone());
    let ta = u.app.song.tracks[0].clone();
    u.hold(Key::M, &[Key::Right]);
    assert_eq!(u.app.cur_v, 1, "the cursor moves with the column");
    assert_eq!((&u.app.song.patterns[0][1], &u.app.song.patterns[0][0]), (&a, &b));
    assert_eq!(u.app.song.tracks[1], ta, "scale and channel move too");
    assert_eq!(u.note().unwrap().midi, 75, "still on the same note");
    u.undo();
    assert_eq!(u.app.song.patterns[0][0], a);
}

#[test]
fn selection_spans_columns_for_copy_paste_split_and_delete() {
    let mut u = User::new();
    for _ in 0..10 { u.press(Key::Up); }                 // step 1 of column 1
    u.shift(Key::Right); u.shift(Key::Right);            // columns 1–3
    for _ in 0..3 { u.shift(Key::Down); }                // steps 1–4
    assert_eq!((u.app.sel_cols(), u.app.sel_span()), (vec![0, 1, 2], (0, key(4.0))));
    u.frame("15_selection");
    u.cmd(Key::C);
    let clip = u.app.clip.clone().unwrap();
    assert_eq!(clip.voices.len(), 3);
    assert!(clip.voices.iter().all(|v| v.notes.len() == 1), "the beat-1 note of each column");

    // paste on step 12 of column 1: lands in columns 1–3
    for _ in 0..8 { u.press(Key::Down); }               // plain move: the selection goes
    u.press(Key::Left); u.press(Key::Left);             // back to column 1 (the cursor was on 3)
    assert!(u.app.pat_anchor.is_none());
    u.cmd(Key::V);
    for vi in 0..3 {
        let n = u.app.song.patterns[0][vi].notes.get(&key(11.0)).cloned();
        assert_eq!(n.map(|n| n.midi), Some(clip.voices[vi].notes[0].1.midi), "column {} gets its note", vi + 1);
    }

    // D+3 on a 2-column selection splits both
    u.shift(Key::Right);
    u.hold(Key::D, &[Key::Digit(3)]);
    assert!(u.app.song.patterns[0][0].splits.contains(&Split { t0: key(11.0), t1: key(12.0), n: 3 }));
    assert!(u.app.song.patterns[0][1].splits.contains(&Split { t0: key(11.0), t1: key(12.0), n: 3 }));

    // Backspace clears a selection
    u.shift(Key::Right); u.shift(Key::Down);
    u.press(Key::Backspace);
    assert!(u.app.pat_anchor.is_none());
}

#[test]
fn old_song_text_without_channels_still_loads() {
    let mut three = Song::demo();
    for i in (3..7).rev() { three.delete_track(i); }       // the 3 note columns songs had before channels
    let mut text = three.to_text();
    text = text.lines().map(|l| if l.starts_with("track ") { l.rsplit_once(' ').unwrap().0.to_string() } else { l.to_string() })
        .collect::<Vec<_>>().join("\n");
    assert!(text.contains("\ntrack 0 0\n"));
    assert_eq!(Song::from_text(&text).unwrap(), three, "channels default to the column number");
}

/// → until the cursor is on column `vi` (stepping over fx slots on the way).
fn go_to_col(u: &mut User, vi: usize) {
    for _ in 0..40 { if u.app.cur_v == vi && u.app.cur_fx.is_none() { return; } u.press(Key::Right); }
    panic!("never reached column {vi}");
}
fn top(u: &mut User) { for _ in 0..u.app.cur_s() { u.press(Key::Up); } }

#[test]
fn cc_column_points_are_added_moved_smoothed_and_deleted_with_the_note_keys() {
    let mut u = User::new();
    go_to_col(&mut u, 4);                                   // the CC 74 column
    assert!(u.app.is_cc(4));
    top(&mut u);
    let v = u.app.voice(4).clone();
    assert_eq!(v.cc_at(0.0), Some(20.0));
    assert_eq!(v.cc_at(1.0), Some(65.0), "smooth 100: half way at half time");
    assert!(v.cc_at(0.5).unwrap() < 20.0 + 45.0 * 0.5, "an S-curve starts flat");
    u.frame("16_cc_column");

    u.press(Key::Down);                                     // step 2: no point
    assert!(u.app.point_at().is_none());
    u.press(Key::X);                                        // adds one on the line, where the curve is
    assert_eq!(u.app.point_at().map(|p| p.val), Some(65));
    u.hold(Key::X, &[Key::Right, Key::Right, Key::Up]);     // value +1 +1 +10
    assert_eq!(u.app.point_at().map(|p| p.val), Some(77));
    u.hold(Key::C, &[Key::Down, Key::Down]);                // smoothing 100 → 80
    assert_eq!(u.app.point_at().map(|p| p.smooth), Some(80));
    assert_eq!(u.app.player.drain(u.now + 1.0).iter().rfind(|e| e.msg[0] == 0xB0 && e.msg[1] == 74).map(|e| e.msg[2]), Some(77), "editing sends the CC");
    u.hold(Key::Z, &[Key::X]);                              // Z+X deletes it
    assert!(u.app.point_at().is_none());
    u.press(Key::Up); u.press(Key::Backspace);              // Backspace too
    assert!(!u.app.voice(4).points.contains_key(&key(0.0)));
    u.undo(); u.undo();
    assert_eq!(u.app.voice(4).points.len(), 9);

    // note keys do nothing on a CC column
    u.press(Key::Q);
    assert!(u.app.voice(4).notes.is_empty());
}

#[test]
fn cc_column_plays_its_curve_as_midi_cc() {
    let mut u = User::new();
    u.press(Key::Space);
    let sent = u.advance(2.0);                              // one bar of pattern 00
    let cc: Vec<(f64, u8)> = sent.iter().filter(|e| e.msg[0] == 0xB0 && e.msg[1] == 74).map(|e| (e.t, e.msg[2])).collect();
    assert!(cc.len() > 40, "the wave is sent as many small steps ({})", cc.len());
    assert!(cc.iter().any(|(_, v)| *v == 20) && cc.iter().any(|(_, v)| *v == 110), "it swings from 20 to 110");
    assert!(cc.windows(2).all(|w| w[0].1 != w[1].1), "only changes are sent");
    assert!(sent.iter().all(|e| e.msg[0] & 0xF0 != 0x90 || e.msg[0] & 15 != 0 || e.msg[1] != 74), "a CC column sends no notes");
}

#[test]
fn note_fx_are_added_edited_and_deleted_right_of_the_note() {
    let mut u = User::new();
    go_to_col(&mut u, 3);                                   // the fx demo column
    top(&mut u);                                            // its first note has R4
    u.press(Key::Right);                                    // plain → goes to the next column…
    assert_eq!((u.app.cur_v, u.app.cur_fx), (4, None));
    u.press(Key::Left);
    u.alt(Key::Right);                                      // …Alt+→ onto the fx slots
    assert_eq!(u.app.fx_at(), Some(Fx { kind: FxKind::Ret, val: 4 }));
    u.hold(Key::X, &[Key::Right, Key::Right]);
    assert_eq!(u.app.fx_at().map(|f| f.val), Some(6));
    u.press(Key::Right);                                    // the "+" slot
    assert_eq!((u.app.cur_fx, u.app.fx_at()), (Some(1), None));
    u.press(Key::X);                                        // adds one (the same kind as the one before)
    assert_eq!(u.app.fx_at(), Some(Fx { kind: FxKind::Ret, val: 2 }));
    u.hold_m(Key::X, Mods { shift: true, ..Mods::default() }, &[Key::Up]);   // A+X+↑ (Shift): next kind (retrigger → chance)
    assert_eq!(u.app.fx_at(), Some(Fx { kind: FxKind::Cha, val: 50 }));
    u.hold(Key::X, &[Key::Up]);                             // X+↑: +10
    assert_eq!(u.app.fx_at().map(|f| f.val), Some(60));
    u.frame("17_note_fx");
    u.hold(Key::Z, &[Key::X]);                              // deletes it
    assert_eq!(u.note().unwrap().fx, vec![Fx { kind: FxKind::Ret, val: 6 }]);
    u.press(Key::Left); u.press(Key::Left);                 // back on the note
    assert_eq!(u.app.cur_fx, None);
    u.press(Key::Down);                                     // fx slot kept only on note rows
    assert_eq!(u.app.cur_fx, None);

    // a new note doesn't copy the fx of the note it copies
    u.press(Key::X);
    assert!(u.note().unwrap().fx.is_empty());
}

#[test]
fn retrigger_and_chance_change_what_plays() {
    let mut song = Song::demo();
    for p in &mut song.patterns { for v in p.iter_mut() { v.notes.clear(); v.points.clear(); } }
    let n = |fx: &[(FxKind, i32)]| Note::new(0, 5, 4.0, 100).with_fx(fx);
    song.patterns[0][0].notes.insert(key(0.0), n(&[(FxKind::Ret, 4)]));
    song.patterns[0][1].notes.insert(key(0.0), n(&[(FxKind::Cha, 0)]));
    song.patterns[0][2].notes.insert(key(0.0), n(&[(FxKind::Cha, 100)]));
    song.patterns[0][3].notes.insert(key(0.0), n(&[(FxKind::Cha, 50)]));
    song.seq = vec![0]; song.loop_range = None;
    let mut u = User { app: App::new(song), now: 1.0 };
    u.press(Key::Space);
    let sent = u.advance(2.0 * 20.0);                       // 20 passes of the bar
    let ons = |ch: u8| sent.iter().filter(|e| e.is_on() && e.msg[0] & 15 == ch).map(|e| e.t).collect::<Vec<_>>();
    let r = ons(0);
    assert_eq!(r.len(), 4 * 20, "R4: four hits per pass");
    assert!((r[1] - r[0] - 0.125).abs() < 0.002, "evenly over the 4-step note: one per 16th");
    assert!(ons(1).is_empty(), "0% never plays");
    assert_eq!(ons(2).len(), 20, "100% always plays");
    let half = ons(3).len();
    assert!((4..=16).contains(&half), "50% plays some of the passes ({half}/20)");
}

#[test]
fn scale_fx_changes_the_scale_from_that_note_on() {
    let mut u = User::new();
    go_to_col(&mut u, 3);                                   // step 9 of the fx column has "min" (S 1)
    top(&mut u);
    assert_eq!(u.app.track_at(3, 0).scale, 0, "major before it");
    assert_eq!(u.app.track_at(3, 9).scale, 1, "minor from it on");
    assert_eq!(u.app.track_at(3, 12).root, 2, "key D from step 13");
    for _ in 0..8 { u.press(Key::Down); }                   // the 3b with the scale fx (Eb in C minor)
    assert_eq!(u.note().unwrap().midi, 75);
    u.hold(Key::X, &[Key::Right]);                          // a scale step up in C minor: F
    assert_eq!(u.note().unwrap().midi, 77);
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(back, u.app.song, "fx and CC points survive saving");
}

#[test]
fn mute_and_solo_silence_columns_without_being_undo_steps() {
    let ons = |sent: &[noteline_core::MidiEvent], ch: u8| sent.iter().filter(|e| e.is_on() && e.msg[0] & 15 == ch).count();
    let mut u = User::new();
    u.hold(Key::Z, &[Key::Down]);                           // an edit to undo later: velocity -10
    let vel = u.note().unwrap().vel;
    u.alt(Key::M);                                          // mute column 1
    assert!(u.app.song.tracks[0].mute);
    u.undo();
    assert_ne!(u.note().unwrap().vel, vel, "undo reverted the edit…");
    assert!(u.app.song.tracks[0].mute, "…but not the mute");
    let steps = u.app.undo_len();
    u.press(Key::Space);
    let sent = u.advance(2.0);
    assert_eq!(ons(&sent, 0), 0, "muted column 1 (ch 1) sends nothing");
    assert!(ons(&sent, 1) > 0 && ons(&sent, 2) > 0);
    u.press(Key::Space);
    go_to_col(&mut u, 1);
    u.alt(Key::S);                                          // solo column 2
    assert!(!u.app.song.audible(2) && u.app.song.audible(1));
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert!(back.tracks[0].mute && back.tracks[1].solo, "saved in the song text");
    u.press(Key::Space);
    let sent = u.advance(2.0);
    assert!(ons(&sent, 1) > 0);
    assert_eq!(ons(&sent, 0) + ons(&sent, 2) + ons(&sent, 3), 0, "only the soloed column plays");
    u.frame("18_mute_solo");
    u.press(Key::Space);
    u.alt(Key::Digit(0));                                   // clear all
    assert!(u.app.song.tracks.iter().all(|t| !t.mute && !t.solo));
    assert_eq!(u.app.undo_len(), steps, "mute/solo toggles added no undo steps");
}

#[test]
fn piano_top_band_shows_the_midi_notes_sent_in_channel_colours() {
    let mut u = User::new();
    u.press(Key::Space);
    let mut seen = 0;
    for _ in 0..40 {
        u.advance(0.05);
        let sent: Vec<(u8, u8)> = u.app.player.sent_notes().to_vec();
        if sent.is_empty() { continue; }
        let mut c = Canvas::new(view::W, view::H, 2.0);
        view::draw(&mut c, &u.app, u.now);
        let y = (606.0 + 6.0) as usize * 2;                 // inside the top quarter of the keys
        let row = &c.buf[y * c.w..(y + 1) * c.w];
        for (ch, _) in &sent { assert!(row.contains(&view::col::TRACK[*ch as usize % 16]), "channel {} shown", ch + 1); }
        seen += 1;
        if seen == 3 { std::fs::write("../target/frames/19_piano_band.png", c.to_png()).unwrap(); }
    }
    assert!(seen > 0);
}

#[test]
fn hold_key_edits_apply_to_everything_in_the_selection() {
    let mut u = User::new();
    go_to_col(&mut u, 2); top(&mut u);
    for _ in 0..7 { u.shift(Key::Down); }                  // steps 1–8 …
    u.shift(Key::Right); u.shift(Key::Right);              // … of columns 3, 4 and the CC column 5
    let notes = |u: &User| -> Vec<Note> { (2..4).flat_map(|vi| u.app.voice(vi).notes.range(..key(8.0)).map(|(_, n)| n.clone()).collect::<Vec<_>>()).collect() };
    let pts = |u: &User| -> Vec<Point> { u.app.voice(4).points.range(..key(8.0)).map(|(_, p)| *p).collect() };
    let (n0, p0) = (notes(&u), pts(&u));
    assert!(n0.len() >= 4 && p0.len() == 4);
    u.hold(Key::Z, &[Key::Down]);                          // velocity −10
    u.hold(Key::X, &[Key::Up]);                            // an octave up; CC values +10
    u.hold(Key::C, &[Key::Right]);                         // length +1; CC smoothing +1 (capped at 100)
    u.hold(Key::N, &[Key::Right]);                         // nudge later
    assert!(u.app.pat_anchor.is_some(), "the selection stays");
    for (a, b) in n0.iter().zip(notes(&u)) {
        assert_eq!((b.midi, b.vel, b.len), (a.midi + 12, (a.vel - 10).max(0), len_of_pct(pct_of_len(a.len) + 1.0).min(WHOLE)));
        assert!(b.off > a.off);
    }
    for (a, b) in p0.iter().zip(pts(&u)) { assert_eq!(b.val, (a.val + 10).min(127)); }
    assert!(u.app.voice(2).notes.range(key(8.0)..).all(|(k, n)| u.app.song.patterns[0][2].notes[k] == *n), "outside untouched");
    u.press(Key::X);                                       // X alone adds nothing in a selection
    assert_eq!(notes(&u).len(), n0.len());
    u.frame("20_selection_edit");
    u.undo(); u.undo(); u.undo(); u.undo();
    assert_eq!((notes(&u), pts(&u)), (n0.clone(), p0.clone()), "each hold is one undo step");
    u.hold(Key::Z, &[Key::X]);                             // Z+X deletes the selection
    assert!(notes(&u).is_empty() && pts(&u).is_empty());
}

#[test]
fn lengthening_stops_at_the_next_note_until_pressed_again() {
    let mut u = User::new();
    for _ in 0..u.app.cur_s() { u.press(Key::Up); }
    for _ in 0..4 { u.press(Key::Down); }                  // column 1, step 5: a note, the next one at step 7
    let next = u.app.voice(0).notes.range(key(4.0) + 1..).next().map(|(k, n)| time_of(*k + n.off)).unwrap();
    u.hold(Key::C, &[Key::Down]);                           // shorter first: −10
    let short = u.note().unwrap().len;
    // then try to grow it a lot: C held, ↑ held down (the key repeating)
    u.app.act_down(Key::C, Mods::default(), false, u.now);
    u.app.act_down(Key::Up, Mods::default(), false, u.now);
    for _ in 0..8 { u.app.act_down(Key::Up, Mods::default(), true, u.now); }
    u.app.act_up(Key::Up); u.app.act_up(Key::C);
    let n = u.note().unwrap();
    assert!(n.len > short, "it grew");
    assert!(4.0 + time_of(n.off) + n.len_steps() <= next + 1e-6, "but its note-off is not past the next note");
    assert!(4.0 + time_of(n.off) + (pct_of_len(n.len) + 1.0) / 100.0 * 16.0 > next, "it reaches it");
    u.hold(Key::C, &[Key::Up]);                            // C+↑ pressed again: a hold over the next note
    assert!(4.0 + u.note().unwrap().len_steps() > next);
    u.frame("21_overlap");
}

#[test]
fn the_root_transposes_what_a_column_sends() {
    let mut u = User::new();
    top(&mut u);                                            // column 1, step 1: a "1" (C) in C major
    assert_eq!(pc_of(u.note().unwrap().midi), 0);
    u.hold(Key::S, &[Key::Up, Key::Up, Key::Up]);           // root C → Eb
    assert_eq!(u.app.song.tracks[0].root, 3);
    let n = u.note().unwrap();
    assert_eq!(pc_of(n.midi), 0, "still shown and kept as a 1");
    assert_eq!(u.app.sent_pitch(), Some(n.midi + 3), "but it is an Eb");
    u.press(Key::Enter);                                    // audition: the Eb goes out
    let sent = u.advance(0.05);
    assert!(sent.iter().any(|e| e.is_on() && e.msg[1] as i32 == n.midi + 3));
    assert!(sent.iter().all(|e| !e.is_on() || e.msg[1] as i32 != n.midi));
    assert!(u.app.player.sent_notes().contains(&(0, (n.midi + 3) as u8)));
    u.advance(1.0);                                         // the audition is over
    // the piano shows both in the column's colour: the 1 on the C key, the Eb sent in the top band
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, &u.app, u.now);
    let px = |m: i32, y: f32| { let (x, wk) = view::piano_key(m); let xc = if [1, 3, 6, 8, 10].contains(&pc_of(m)) { x } else { x + wk / 2.0 }; c.buf[(y * 2.0) as usize * c.w + (xc * 2.0) as usize] };
    let (top, low) = (view::PIANO_Y + 8.0, view::PIANO_Y + view::PIANO_H - 22.0);
    let blue = view::col::TRACK[0];
    assert_eq!(px(n.midi + 3, top), blue, "Eb: top band");
    assert_ne!(px(n.midi, top), blue, "C: no band");
    assert!(px(n.midi, low) != view::col::KEY_WHITE, "C: the key is coloured (the number 1)");
    assert_eq!(px(n.midi + 3, view::PIANO_Y + 34.0), view::col::KEY_BLACK, "Eb: only its top quarter");
    u.frame("22_root_eb");
    // X+→ steps in the scale and sends Eb major's 2: F
    u.hold(Key::X, &[Key::Right]);
    assert_eq!(u.app.sent_pitch(), Some(n.midi + 2 + 3));
    // playing: column 1 sends everything 3 up; a key fx (kD at step 13 of column 4) moves what follows by 2
    let mut song = Song::demo();
    song.tracks[0].root = 3;
    let mut base = Song::demo();
    for s in [&mut song, &mut base] { s.seq = vec![0]; s.loop_range = None; }
    let run = |s: Song| { let mut u = User { app: App::new(s), now: 1.0 }; u.press(Key::Space); u.advance(1.9) };
    let ons = |ev: &[noteline_core::MidiEvent], ch: u8| ev.iter().filter(|e| e.is_on() && e.msg[0] & 15 == ch).map(|e| e.msg[1] as i32).collect::<Vec<_>>();
    let (a, b) = (run(base), run(song));
    assert_eq!(ons(&a, 0).iter().map(|m| m + 3).collect::<Vec<_>>(), ons(&b, 0));
    let (k, last) = Song::demo().patterns[0][3].notes.iter().next_back().map(|(k, n)| (time_of(*k), n.midi)).unwrap();
    assert_eq!(k, 12.0, "the kD + R2 note");
    let c4 = ons(&a, 3);
    assert_eq!(&c4[c4.len() - 2..], &[last + 2, last + 2], "its two hits go out in D");
}

#[test]
fn l_links_columns_into_a_chord_group_and_back() {
    let mut u = User::new();
    top(&mut u);                                            // column 1, step 1
    for _ in 0..7 { u.shift(Key::Down); }                   // steps 1–8 …
    u.shift(Key::Right);                                    // … of columns 1 and 2
    u.press(Key::L);                                        // column 2 follows column 1 there
    assert_eq!(u.app.voice(1).links, vec![(0, key(8.0))]);
    assert_eq!(u.app.group(0, key(3.0)), (0, 1));
    assert_eq!(u.app.group(1, key(9.0)), (1, 1), "not after the span");
    // a trigger in one is a trigger in both: column 1's notes at 5 and 7 gave column 2 blanks
    for t in [4.0, 6.0] { assert!(u.app.voice(1).notes[&key(t)].is_blank()); }
    assert!(!u.app.voice(0).notes.contains_key(&key(8.0)) || u.app.voice(1).notes.contains_key(&key(8.0)), "outside: independent");
    u.press(Key::Escape);
    top(&mut u);                                            // column 2, step 1 (the cursor ended on column 2)
    assert_eq!(u.app.cur_v, 1);
    let both = |u: &User| (u.app.voice(0).notes[&0].clone(), u.app.voice(1).notes[&0].clone());
    let (a0, b0) = both(&u);
    u.hold(Key::Z, &[Key::Up]);                             // velocity +10 on column 2 only
    u.hold(Key::N, &[Key::Right]);                          // nudge: one trigger time, so both
    let (a, b) = both(&u);
    assert_eq!((a.vel, b.vel), (a0.vel, (b0.vel + 10).min(100)), "each chord note has its own velocity");
    assert!(a.off > 0 && a.off == b.off, "the nudge is shared");
    u.hold_m(Key::Z, SHIFT, &[Key::Down]);                  // SHIFT+Z+↓: the whole chord −10
    u.hold_m(Key::C, SHIFT, &[Key::Down]);                  // SHIFT+C+↓: the whole chord shorter
    let (a2, b2) = both(&u);
    assert_eq!((a2.vel, b2.vel), (a.vel - 10, b.vel - 10));
    assert_eq!((a2.len, b2.len), (len_of_pct(pct_of_len(a.len) - 10.0), len_of_pct(pct_of_len(b.len) - 10.0)));
    let (a, b) = (a2, b2);
    assert_ne!(a.midi, b.midi, "pitches stay each column's");
    u.press(Key::Down); u.press(Key::Down);                 // step 3: empty in both
    u.press(Key::E);                                        // type a 3 in column 2
    assert!(u.app.voice(0).notes[&key(2.0)].is_blank(), "column 1 gets the trigger, as a blank");
    u.press(Key::Digit(0));                                 // 0: make column 2's note a blank too
    assert!(u.app.voice(1).notes[&key(2.0)].is_blank());
    u.hold(Key::Z, &[Key::X]);                              // Z+X deletes the chord, in both columns
    assert!(!u.app.voice(0).notes.contains_key(&key(2.0)) && !u.app.voice(1).notes.contains_key(&key(2.0)));
    u.press(Key::Up); u.press(Key::Up);                     // step 1
    u.shift(Key::Down); u.shift(Key::Down);
    u.hold(Key::D, &[Key::Digit(3)]);                       // a triplet on column 2 splits column 1 too
    let tri = Split { t0: key(0.0), t1: key(3.0), n: 3 };
    assert!(u.app.voice(1).splits.contains(&tri), "column 2 split: {:?}", u.app.voice(1).splits);
    assert!(u.app.voice(0).splits.contains(&tri), "column 1 split with it: {:?}", u.app.voice(0).splits);
    let span = |vi: usize| u.app.voice(vi).rows.iter().map(|t| time_of(*t)).filter(|t| *t < 8.0).collect::<Vec<_>>();
    assert_eq!(span(0), span(1), "the same rows over the linked span");
    assert_eq!(&span(0)[..4], &[0.0, 1.0, 2.0, 3.0]);
    u.frame("23_chord_link");
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(back, u.app.song, "links and blanks are saved");
    // L again on the same span unlinks; the notes stay, then edit on their own
    top(&mut u);
    for _ in 0..7 { u.shift(Key::Down); }
    u.shift(Key::Left);
    u.press(Key::L);
    assert!(u.app.voice(1).links.is_empty());
    u.press(Key::Escape);
    top(&mut u);
    let before = u.app.voice(1).notes[&0].vel;
    u.hold(Key::Z, &[Key::Down]);                           // on column 1 only now
    assert_eq!(u.app.voice(1).notes[&0].vel, before);
}

#[test]
fn a_chord_group_plays_as_one_trigger() {
    let mut song = Song::demo();
    song.seq = vec![0]; song.loop_range = None;
    // a 50% chance on the whole chord: both notes are there or neither, every pass
    for vi in [5, 6] { song.patterns[0][vi].notes.get_mut(&0).unwrap().fx = vec![Fx { kind: FxKind::Cha, val: 50 }]; }
    let mut u = User { app: App::new(song), now: 1.0 };
    u.press(Key::Space);
    let sent = u.advance(2.0 * 12.0);
    let ons: Vec<f64> = sent.iter().filter(|e| e.is_on() && e.msg[0] & 15 == 4).map(|e| e.t).collect();
    let at = |t: f64| ons.iter().filter(|x| (**x - t).abs() < 0.003).count();
    let (bar, s0) = (2.0, sent.iter().find(|e| e.is_on() && e.msg[0] & 15 == 1).unwrap().t);   // column 2 plays on every step 1
    let mut played = 0;
    for pass in 0..12 {
        let start = s0 + pass as f64 * bar;
        let n = at(start);
        assert!(n == 0 || n == 2, "both or neither (pass {pass}: {n})");
        if n == 2 { played += 1; }
        assert_eq!(at(start + 6.0 * bar / 16.0), 1, "step 7: the blank sends nothing, one note");
    }
    assert!((2..=10).contains(&played), "50%: some passes ({played}/12)");
}

const SHIFT: Mods = Mods { shift: true, alt: false, cmd: false };
const ALT: Mods = Mods { shift: false, alt: true, cmd: false };

#[test]
fn shift_x_carries_the_chord_above_down_and_shift_edits_the_whole_chord() {
    let mut u = User::new();
    go_to_col(&mut u, 6); top(&mut u);                      // the demo chord (columns 6 + 7)
    for _ in 0..11 { u.press(Key::Down); }                  // step 13: the last chord (1 3)
    assert_eq!(u.app.row_time(), key(12.0));
    u.hold(Key::X, &[Key::Up]);                             // its top note an octave up …
    u.hold(Key::Z, &[Key::Up]);                             // … and louder
    let (lo, hi) = (u.app.voice(5).notes[&key(12.0)].clone(), u.app.voice(6).notes[&key(12.0)].clone());
    assert_ne!(lo.vel, hi.vel);
    u.press(Key::Down);                                     // step 14, empty in both
    u.press_m(Key::X, SHIFT);                               // SHIFT+X: the chord above, as it is
    let (lo2, hi2) = (u.app.voice(5).notes[&key(13.0)].clone(), u.app.voice(6).notes[&key(13.0)].clone());
    assert_eq!((lo2.midi, lo2.vel, lo2.len), (lo.midi, lo.vel, lo.len));
    assert_eq!((hi2.midi, hi2.vel, hi2.len), (hi.midi, hi.vel, hi.len), "the top note keeps its octave and velocity");
    u.hold_m(Key::X, SHIFT, &[Key::Up]);                    // SHIFT+X+↑: the whole chord up an octave
    assert_eq!((u.app.voice(5).notes[&key(13.0)].midi, u.app.voice(6).notes[&key(13.0)].midi), (lo.midi + 12, hi.midi + 12));
    u.hold(Key::X, &[Key::Down]);                           // plain X+↓: just this column's note
    assert_eq!((u.app.voice(5).notes[&key(13.0)].midi, u.app.voice(6).notes[&key(13.0)].midi), (lo.midi + 12, hi.midi));
    u.press(Key::Down);                                     // a plain X adds a note and a blank, as before
    u.press(Key::X);
    assert!(u.app.voice(5).notes[&key(14.0)].is_blank() && !u.app.voice(6).notes[&key(14.0)].is_blank());
    u.frame("24_chord_copy");
}

#[test]
fn a_dense_tuplet_stays_in_its_beat_and_filling_it_plays_legato() {
    let mut u = User::new();
    go_to_col(&mut u, 2); top(&mut u);                      // column 3: a note on step 1, the next on step 9
    for _ in 0..3 { u.shift(Key::Down); }                  // the first beat (4 rows)
    u.hold(Key::D, &[Key::Digit(9)]);                       // 9 rows in it
    assert_eq!(u.app.voice(2).rows.iter().filter(|t| **t < key(4.0)).count(), 9);
    // on screen all 9 sit before the yellow dot (step 5), at their true time
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, &u.app, u.now);
    let (ys, _) = view::row_ys(u.app.voice(2));
    let beat2 = view::step_y(&u.app.song, 4.0);
    assert!(ys[..9].iter().all(|y| *y < beat2 - 2.0), "all 9 rows before beat 2: {:?} < {beat2}", &ys[..9]);
    assert!(ys[9] >= beat2 - 0.5, "beat 2 stays where it is");
    // filling the 9 ticks with X: each note lasts its ninth (touching the next), none overlaps
    for _ in 0..8 { u.press(Key::Down); u.press(Key::X); }
    let v = u.app.voice(2);
    let notes: Vec<(f64, f64)> = v.notes.range(..key(4.0)).map(|(k, n)| (time_of(*k + n.off), n.len_steps())).collect();
    assert_eq!(notes.len(), 9);
    for w in notes.windows(2) { assert!((w[0].0 + w[0].1 - w[1].0).abs() < 1e-9, "legato: {:?} ends on {:?}", w[0], w[1]); }
    assert!((notes[8].1 - 4.0 / 9.0).abs() < 1e-3, "the last one: one ninth of the beat");
    u.frame("25_tuplet_9");
}

#[test]
fn g_shows_the_seam_between_two_patterns_around_the_cursor() {
    let mut u = User::new();                                // slot 0, step 11: the second half
    assert_eq!(view::seam(&u.app), None);
    u.press(Key::G);
    assert_eq!(view::seam(&u.app), Some((Some(0), Some(1))), "this pattern's second half, then the next one's first");
    let (v, org) = view::shown(&u.app, 0);
    assert_eq!(v.rows.len(), org.len());
    let p0 = &u.app.song.patterns[u.app.song.seq[0]][0];
    let upper: Vec<Tk> = p0.rows.iter().copied().filter(|t| *t >= key(8.0)).map(|t| t - key(8.0)).collect();
    assert_eq!(&v.rows[..upper.len()], &upper[..], "the top half: steps 9–16 of pattern 00 (its triplet too)");
    assert_eq!(v.rows[upper.len()], key(8.0), "then pattern 01 from its step 1, in the middle of the screen");
    assert!(org[upper.len()..].iter().all(|(s, _)| *s == 1));
    assert_eq!(v.splits, vec![Split { t0: key(4.0), t1: key(8.0), n: 3 }], "the triplet moved up with its half");
    u.frame("26_seam");
    // down past the end of the pattern: the cursor goes on into 01 and the view stays
    while u.app.view_slot() == 0 { u.press(Key::Down); }
    assert_eq!((u.app.view_slot(), u.app.cur_s()), (1, 0));
    assert_eq!(view::seam(&u.app), Some((Some(0), Some(1))));
    // editing there edits pattern 01
    u.press(Key::Down);
    u.press(Key::Q);
    let p1 = u.app.song.seq[1];
    assert!(u.app.song.patterns[p1][0].notes.contains_key(&key(1.0)), "the note went into pattern 01");
    // into 01's second half: the view moves on a bar (01 + 02)
    while u.app.row_time() < key(8.0) { u.press(Key::Down); }
    assert_eq!(view::seam(&u.app), Some((Some(1), Some(2))));
    // at the very start of the song there is nothing before: the top half is empty
    u.press_m(Key::Up, ALT); u.press_m(Key::Up, ALT);       // back to slot 0
    top(&mut u);
    assert_eq!(view::seam(&u.app), Some((None, Some(0))));
    u.press(Key::G);
    assert_eq!(view::seam(&u.app), None, "G again: back to one bar");
}

#[test]
fn enter_shift_enter_and_alt_enter_audition_different_slices() {
    use noteline_core::app::Audition;
    let cols = |u: &User, m: Audition| u.app.audition_notes(m).iter().map(|(vi, n, _)| (*vi, n.midi)).collect::<Vec<_>>();
    let mut u = User::new();
    go_to_col(&mut u, 5); top(&mut u);                     // the demo chord, step 1
    assert_eq!(cols(&u, Audition::Chord).iter().map(|c| c.0).collect::<Vec<_>>(), vec![5, 6], "ENTER: the note and its chord");
    let tick: Vec<usize> = cols(&u, Audition::Tick).iter().map(|c| c.0).collect();
    assert_eq!(tick, vec![0, 1, 2, 3, 5, 6], "SHIFT+ENTER: everything on step 1 (not the CC column)");
    // step 9: column 2's note there is nudged (+0.15): it still counts as on that tick
    for _ in 0..8 { u.press(Key::Down); }
    assert_eq!(u.app.row_time(), key(8.0));
    assert!(cols(&u, Audition::Tick).iter().any(|c| c.0 == 1), "the nudged note is in");
    // step 3: no column has a note there; ALT+ENTER plays what sounds there, one note per column, from above
    let mut u = User::new();
    top(&mut u);
    for _ in 0..2 { u.press(Key::Down); }
    assert!(u.note().is_none());
    assert!(cols(&u, Audition::Tick).is_empty() && cols(&u, Audition::Chord).is_empty());
    let above = cols(&u, Audition::Above);
    assert_eq!(above.iter().map(|c| c.0).collect::<Vec<_>>(), vec![0, 1, 2, 3, 5, 6]);
    let first = |vi: usize| u.app.voice(vi).notes[&0].midi;
    assert!(above.iter().all(|(vi, m)| *m == first(*vi)), "the step-1 notes");
    // K picks what ENTER plays: chord → tick → all sounding (kept in the session)
    assert_eq!(u.app.listen, Audition::Chord);
    u.press(Key::K);
    assert_eq!(u.app.listen, Audition::Tick);
    // tick: ENTER on step 1 → 6 note-ons at once
    top(&mut u);
    u.press(Key::Enter);
    let ons = u.advance(0.02).iter().filter(|e| e.is_on()).count();
    assert_eq!(ons, 6);
    u.press(Key::Space);                                    // their note-offs
    u.alt(Key::M);                                          // a muted column stays quiet
    u.press(Key::K);
    assert_eq!(u.app.listen, Audition::Above);
    assert!(u.app.session_text().lines().any(|l| l.starts_with("view ") && l.split(' ').nth(9) == Some("2")));
    u.press(Key::Enter);
    let sent = u.advance(0.02);                             // at once (a retriggered note hits again later)
    assert_eq!(sent.iter().filter(|e| e.is_on()).count(), 5);
}

/// A fresh, empty song folder for one test.
fn library(u: &mut User, name: &str) -> std::path::PathBuf {
    let root = std::env::current_dir().unwrap().join("../target/test-songs").join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    u.app.set_library(root.clone());
    root
}

fn entry_names(u: &User) -> Vec<String> { u.app.files.entries.iter().map(|e| e.name.clone()).collect() }

#[test]
fn files_page_saves_lists_sorts_and_loads() {
    let mut u = User::new();
    let root = library(&mut u, "save");
    u.alt(Key::Digit(5));
    assert_eq!(u.app.area(), Area::Files);
    assert!(u.app.files.entries.is_empty() && !u.app.files.dirty, "an empty folder, the demo song unchanged");
    u.press(Key::Enter);                                      // SAVE: a song never saved gets the next free name
    assert!(root.join("song 1.song").exists());
    assert_eq!((u.app.files.name(), u.app.files.dirty), ("song 1".to_string(), false));
    assert_eq!(entry_names(&u), ["song 1"]);
    let info = u.app.files.entries[0].info.clone().unwrap();
    assert_eq!((info.bpm, info.columns), (u.app.song.bpm, 7), "the list reads tempo and columns from the file");

    // edit, Cmd+S from the pattern saves into the same file
    u.alt(Key::Digit(1));
    u.hold(Key::X, &[Key::Up]);                             // the note an octave up
    assert!(u.app.files.dirty, "an edit is an unsaved change");
    u.cmd(Key::S);
    assert!(!u.app.files.dirty);
    assert_eq!(std::fs::read_to_string(root.join("song 1.song")).unwrap(), u.app.song.to_text());

    // SAVE AS NEW: → along the action line, ENTER
    u.alt(Key::Digit(5));
    u.press(Key::Up);                                         // from the list back up to the action line
    u.press(Key::Right); u.press(Key::Enter);
    assert_eq!(u.app.files.name(), "song 2");
    // more songs, with known ages: sorted newest first, A–Z with S (numbers in number order)
    std::fs::write(root.join("song 10.song"), Song::demo().to_text()).unwrap();
    std::fs::write(root.join("beat.song"), Song::demo().to_text()).unwrap();
    std::fs::create_dir(root.join("live set")).unwrap();
    let age = |name: &str, secs: u64| {
        let f = std::fs::File::options().write(true).open(root.join(name)).unwrap();
        f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(secs)).unwrap();
    };
    age("beat.song", 3 * 86_400); age("song 1.song", 3600); age("song 2.song", 60); age("song 10.song", 7200);
    u.alt(Key::Digit(1)); u.alt(Key::Digit(5));
    assert_eq!(entry_names(&u), ["live set", "song 2", "song 1", "song 10", "beat"], "folders first, then newest first");
    assert_eq!(u.app.files.entry().unwrap().name, "song 2", "the cursor starts on the song you have");
    u.press(Key::S);
    assert_eq!(entry_names(&u), ["live set", "beat", "song 1", "song 2", "song 10"], "S: A–Z, song 2 before song 10");
    u.frame("27_files");

    // loading over unsaved changes asks for a second ENTER
    u.alt(Key::Digit(1)); u.hold(Key::X, &[Key::Down]); u.alt(Key::Digit(5));
    assert!(u.app.files.dirty);
    let edited = u.app.song.to_text();
    u.press(Key::Up);                                         // A–Z: song 2 → song 1
    assert_eq!(u.app.files.entry().unwrap().name, "song 1");
    u.press(Key::Enter);
    assert_eq!(u.app.song.to_text(), edited, "not loaded yet");
    assert!(u.app.files.msg.contains("ENTER again"), "{}", u.app.files.msg);
    u.press(Key::Enter);
    assert_eq!(u.app.files.name(), "song 1");
    assert_eq!(u.app.song.to_text(), std::fs::read_to_string(root.join("song 1.song")).unwrap(), "loaded");
    assert!(!u.app.files.dirty);
    assert_eq!(u.app.undo_len(), 0, "a loaded song starts a new undo history");

    // folders: → opens, ← goes back up (never above the top folder)
    u.press(Key::Up); u.press(Key::Up);
    assert_eq!(u.app.files.entry().unwrap().name, "live set");
    u.press(Key::Right);
    assert!(u.app.files.dir.ends_with("live set"));
    assert_eq!(entry_names(&u), [".."]);
    u.press(Key::Left);
    assert_eq!(u.app.files.dir, root);
    u.press(Key::Left);
    assert_eq!(u.app.files.dir, root, "not above the top folder");
}

#[test]
fn files_page_renames_copies_and_trashes() {
    let mut u = User::new();
    let root = library(&mut u, "manage");
    u.cmd(Key::S);                                            // Cmd+S works from the pattern too
    assert!(root.join("song 1.song").exists());
    u.alt(Key::Digit(5));
    assert_eq!(u.app.files.entry().unwrap().name, "song 1");
    // X + arrows edits the name M8 style; letting go of X renames the file
    u.app.act_down(Key::X, Mods::default(), false, u.now);
    u.press(Key::Up);                                         // s → t
    for _ in 0..6 { u.press(Key::Right); }                    // to the end: a new character
    u.press(Key::Down);                                       // ' ' → '_' (going down wraps to the end)
    assert!(u.app.files.rename.is_some());
    u.app.act_up(Key::X);
    assert!(root.join("tong 1_.song").exists() && !root.join("song 1.song").exists());
    assert_eq!(u.app.files.name(), "tong 1_", "the song follows its file");
    u.press(Key::D);
    assert_eq!(u.app.files.entry().unwrap().name, "tong 1_ 2", "D: a copy under the next free name");
    u.hold(Key::Z, &[Key::X]);
    assert!(root.join(".trash/tong 1_ 2.song").exists(), "Z+X moves it to .trash, nothing is deleted");
    assert_eq!(entry_names(&u), ["trash", "tong 1_"], ".trash shows as the folder \"trash\", to get songs back");
    assert_eq!(u.app.files.name(), "tong 1_");
}

#[test]
fn midi_export_writes_a_standard_midi_file() {
    let mut u = User::new();
    let root = library(&mut u, "export");
    u.cmd(Key::S);
    let path = u.app.file_export().unwrap();
    assert_eq!(path, root.join("exports/song 1.mid"));
    let b = std::fs::read(&path).unwrap();
    assert_eq!(&b[..14], b"MThd\0\0\0\x06\0\0\0\x01\x01\xE0", "type 0, one track, 480 ticks per beat");
    assert_eq!(&b[14..18], b"MTrk");
    let len = u32::from_be_bytes(b[18..22].try_into().unwrap()) as usize;
    assert_eq!(b.len(), 22 + len);
    let us = (60_000_000.0 / u.app.song.bpm).round() as u32;
    assert_eq!(&b[22..29], &[0, 0xFF, 0x51, 3, (us >> 16) as u8, (us >> 8) as u8, us as u8], "tempo first");
    assert_eq!(&b[b.len() - 3..], &[0xFF, 0x2F, 0], "end of track");
    // walk the events: every note-on has its note-off, and the first note of the demo is on the downbeat
    let (mut i, mut tick, mut ons, mut offs, mut first_on) = (37usize, 0u32, 0, 0, None);
    while i < b.len() - 4 {
        let mut d = 0u32;
        loop { let x = b[i]; i += 1; d = (d << 7) | (x & 0x7f) as u32; if x < 0x80 { break; } }
        tick += d;
        let st = b[i];
        if st & 0xF0 == 0x90 && b[i + 2] > 0 { ons += 1; first_on.get_or_insert(tick); }
        if st & 0xF0 == 0x80 { offs += 1; }
        i += 3;
    }
    assert!(ons > 10, "{ons} notes");
    assert_eq!(ons, offs);
    assert_eq!(first_on, Some(0));
    assert_eq!(tick as f64, (tick as f64).round());
}

#[test]
fn session_comes_back_exactly_where_it_was() {
    // a saved song, edited after saving, cursor moved, seam view on, on the tracks page
    let mut u = User::new();
    let root = library(&mut u, "session");
    u.cmd(Key::S);
    u.hold(Key::X, &[Key::Up]);                                // an unsaved change
    u.press(Key::Right); u.press(Key::Down); u.press(Key::G);
    u.alt(Key::Digit(4)); u.press(Key::Down);
    let text = u.app.session_text();

    let mut back = App::new(Song::demo());
    back.set_library(root.clone());
    let steps = |id: u64| u.app.history_text(id);
    assert!(back.restore_session(&text, 1.0, &steps));
    assert_eq!(back.song.to_text(), u.app.song.to_text(), "the song, unsaved change included");
    assert_eq!((back.cur_v, back.cur_s(), back.view_slot(), back.trk.cur), (u.app.cur_v, u.app.cur_s(), u.app.view_slot(), u.app.trk.cur));
    assert_eq!(back.area(), Area::Tracks);
    assert!(back.seam);
    assert_eq!(back.files.file, u.app.files.file, "still song 1's file");
    assert!(back.files.dirty, "and it still has unsaved changes (compared with the file on disk)");
    assert_eq!(back.session_text(), text, "nothing lost or added");
    // undo comes back too: Cmd+Z after reopening undoes the last edit, Shift+Cmd+Z redoes it
    assert_eq!(back.undo_len(), u.app.undo_len());
    let (edited, before) = (u.app.song.to_text(), { u.undo(); let b = u.app.song.to_text(); u.redo(); b });
    let mut b = User { app: back, now: 1.0 };
    b.undo();
    assert_eq!(b.app.song.to_text(), before, "the undo history survived the restart");
    b.redo();
    assert_eq!(b.app.song.to_text(), edited);
    // a lost step file: the steps after it (nearest to now) still come back
    let (undo_ids, _) = u.app.history_ids();
    let mut b3 = App::new(Song::demo());
    b3.set_library(root.clone());
    let first = undo_ids[0];
    assert!(b3.restore_session(&text, 1.0, &|id| if id == first { None } else { u.app.history_text(id) }));
    assert_eq!(b3.undo_len(), undo_ids.len() - 1);

    // a song never saved and untouched is not 'unsaved'; garbage is refused
    let fresh = App::new(Song::demo());
    let mut b2 = App::new(Song::demo());
    assert!(b2.restore_session(&fresh.session_text(), 1.0, &|_| None));
    assert!(!b2.files.dirty && b2.files.file.is_none());
    assert!(!b2.restore_session("nonsense", 1.0, &|_| None));
}

#[test]
fn p_switches_to_the_paper_theme_and_back() {
    let mut u = User::new();
    let bg = |u: &mut User| { let mut c = Canvas::new(view::W, view::H, 2.0); view::draw(&mut c, &u.app, u.now); c.buf[4 * c.w + 4] };
    assert_eq!(bg(&mut u), view::col::BG, "dark by default");
    u.press(Key::P);
    assert!(u.app.paper);
    let p = bg(&mut u);
    assert!((p >> 16) & 255 > 220 && (p & 255) > 200 && (p >> 16) & 255 >= p & 255, "cream paper: {p:06x}");
    u.press(Key::Space);                   // playing on paper: notes glow, the playhead glides
    u.advance(0.05 + 0.3);
    u.frame("28_paper");
    u.press(Key::Space);
    let text = u.app.session_text();
    assert!(text.lines().any(|l| l.starts_with("view ") && l.split(' ').nth(6) == Some("1")), "the theme is kept in the session");
    u.press(Key::P);
    assert_eq!(bg(&mut u), view::col::BG);
}

#[test]
fn a_playing_note_glows_in_its_column_colour() {
    let mut u = User::new();
    u.press(Key::Space);
    u.advance(0.05 + 0.02);                // just after the first 16th starts
    u.frame("29_glow");
    let on = u.app.player.sounding.iter().filter(|s| s.at.is_some() && u.now >= s.t0 && u.now < s.t1).count();
    assert!(on > 0, "something is sounding at the start of the demo");
}

#[test]
fn v_switches_to_the_bars_view_and_the_overview() {
    use noteline_core::Layout;
    let mut u = User::new();
    assert_eq!(u.app.layout, Layout::Columns);
    u.press(Key::V);
    assert_eq!(u.app.layout, Layout::Bars, "V: one column across six bars");
    let (v0, t0) = (u.app.cur_v, u.app.row_time());
    u.press(Key::Right);                                    // → is the next bar, same column, same time
    assert_eq!((u.app.view_slot(), u.app.cur_v), (1, v0));
    assert!((time_of(u.app.row_time() - t0)).abs() < 0.6);
    u.press(Key::Left);
    assert_eq!(u.app.view_slot(), 0);
    u.press(Key::Left);                                     // nothing before the first bar
    assert_eq!(u.app.view_slot(), 0);
    u.alt(Key::Down);                                       // Alt+↓ (U / P, the left stick ←→): the next bar, as everywhere
    assert_eq!((u.app.view_slot(), u.app.cur_v), (1, v0));
    u.alt(Key::Up);
    assert_eq!(u.app.view_slot(), 0);
    u.shift(Key::V);                                        // I (Shift+V, the left stick ↓): the next column
    assert_eq!((u.app.view_slot(), u.app.cur_v), (0, v0 + 1));
    u.press_m(Key::V, Mods { shift: true, alt: true, ..Mods::default() });   // O: back
    assert_eq!(u.app.cur_v, v0);
    u.press(Key::Right);
    // editing works on the bar the cursor is in: X on an empty row of bar 2 adds a note to its pattern
    let pat = u.app.song.seq[1];
    while u.note().is_some() { u.press(Key::Down); }
    let before = u.app.song.patterns[pat][v0].notes.len();
    u.press(Key::X);
    assert_eq!(u.app.song.patterns[pat][v0].notes.len(), before + 1);
    u.frame("30_bars");
    u.undo();

    u.press(Key::V);
    assert_eq!(u.app.layout, Layout::Overview, "V again: six bars of six columns");
    let vs = u.app.ov_voices();
    assert_eq!(vs, vec![0, 1, 2, 3, 5, 6], "the note columns (the CC column 5 is left out)");
    u.alt(Key::Up); u.alt(Key::Up);                         // back to the first bar
    u.app.cur_v = 5; u.press(Key::Right);                   // → walks the columns ...
    assert_eq!((u.app.view_slot(), u.app.cur_v), (0, 6));
    u.press(Key::Right);                                    // ... and on into the next bar
    assert_eq!((u.app.view_slot(), u.app.cur_v), (1, 0));
    u.press(Key::Left);
    assert_eq!((u.app.view_slot(), u.app.cur_v), (0, 6));
    assert_eq!([0, 1, 3, 6, 8, 10, 11].map(view::deg_char), ["1", "a", "b", "x", "y", "z", "7"], "flats in one character");
    u.frame("31_overview");
    assert!(u.app.session_text().lines().any(|l| l.starts_with("view ") && l.split(' ').nth(7) == Some("2")), "the layout is kept in the session");
    u.press(Key::V);
    assert_eq!(u.app.layout, Layout::Columns);
}

#[test]
fn scale_and_key_fx_show_where_they_change() {
    let mut u = User::new();
    // column 4 of the demo, slot 0: min at step 9, kD at step 13
    assert_eq!(view::tonality_at(&u.app, 3, 0, 2.0), (0, 0), "C major before");
    assert_eq!(view::tonality_at(&u.app, 3, 0, 8.0), (0, 1), "C minor from the Scl note on");
    assert_eq!(view::tonality_at(&u.app, 3, 0, 14.0), (2, 1), "D minor after the key change");
    assert_eq!(view::tonality_changes(&u.app, 3, 0), vec![(8, "C min".to_string()), (12, "D min".to_string())]);
    // changes carry across bars: slot 1 (no fx of its own) and slot 2 (pattern 00 again) start in D minor
    assert_eq!(u.app.song.tonality_entering(1, 3), (2, 1));
    assert_eq!(view::tonality_at(&u.app, 3, 2, 2.0), (2, 1), "pattern 00 again, now coming in from D minor");
    assert_eq!(view::tonality_changes(&u.app, 3, 2), vec![(8, "C min".to_string()), (12, "D min".to_string())], "the key fx sets root and scale");
    assert_eq!(u.app.song.tonality_entering(0, 3), (0, 0), "the first slot starts in the track's own");
    // and that is what is sent: a note of slot 1 goes out a whole tone up (root D)
    u.app.cur_v = 3; u.app.seq_cur = 1; u.app.set_row(0);
    let n = u.note().expect("slot 1 starts with a note in column 4");
    assert_eq!(u.app.sent_pitch(), Some(n.midi + 2));
    u.press(Key::Space);
    let sent = u.advance(0.05 + 0.05);
    assert!(sent.iter().any(|e| e.is_on() && e.msg[1] as i32 == n.midi + 2), "played from slot 1, in D");
    u.press(Key::Space);
    u.app.seq_cur = 0;
    // the header follows the cursor
    u.app.cur_v = 3; u.app.set_row(13);
    u.frame("32_key_header");
    u.press(Key::V);
    u.frame("33_bars_key_tags");
    u.press(Key::V);
    u.frame("34_overview_key_tags");
}

#[test]
fn one_key_fx_sets_root_and_scale() {
    let ton = |r, s| Fx { kind: FxKind::Ton, val: ton_val(r, s) }.label();
    assert_eq!([ton(2, 0), ton(2, 1), ton(1, 0), ton(7, 2), ton(0, 9), ton(0, 12)], ["2M", "2m", "aM", "5dor", "1C", "1M3"]);
    let mut u = User::new();
    go_to_col(&mut u, 3);
    top(&mut u);
    u.alt(Key::Right);
    u.press(Key::Right);                                    // the "+" slot after R4
    u.press(Key::X);
    u.hold_m(Key::X, Mods { shift: true, ..Mods::default() }, &[Key::Down]);   // A+X+↓ from retrigger wraps round to key…
    assert_eq!(u.app.fx_at(), Some(Fx { kind: FxKind::Ton, val: ton_val(0, 0) }), "…starting at what is in force: C major");
    u.hold(Key::X, &[Key::Right, Key::Right]);              // X+→→: the root up two semitones
    assert_eq!(u.app.fx_at().unwrap().label(), "2M");
    u.hold(Key::X, &[Key::Up]);                             // X+↑: the next scale
    assert_eq!(u.app.fx_at().unwrap().label(), "2m");
    assert_eq!(view::tonality_at(&u.app, 3, 0, 1.0), (2, 1), "D minor from that note on");
    assert_eq!(u.app.sent_pitch(), Some(u.note().unwrap().midi + 2), "and it sounds in D");
    u.frame("33_key_fx");
    // kept in the song text as T, and the older S / K fx still load
    let song = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(song.tonality_entering(1, 3).0, 2);
    let old = u.app.song.to_text().replacen(&format!(" T {}", ton_val(2, 1)), " S 3 K 5", 1);
    let song = Song::from_text(&old).unwrap();
    let n = song.patterns[0][3].note_at_row(0).unwrap();
    assert_eq!(n.tonality_fx(), (Some(5), Some(3)), "an old song's scale + root fx");
}

#[test]
fn shift_d_n_puts_a_lead_in_tuplet_before_the_cursor() {
    let mut u = User::new();
    let shift = Mods { shift: true, ..Mods::default() };
    go_to_col(&mut u, 2);
    top(&mut u);
    for _ in 0..4 { u.press(Key::Down); }                   // beat 2
    let landing = u.note();
    u.hold_m(Key::D, shift, &[Key::Digit(3)]);              // a triplet over beat 1, leading into beat 2
    let rows = &u.app.voice(2).rows;
    assert_eq!(rows[..4].iter().map(|t| (time_of(*t) * 300.0).round() / 300.0).collect::<Vec<_>>(), [0.0, 4.0 / 3.0, 8.0 / 3.0, 4.0]);
    assert_eq!((u.app.row_time(), u.note()), (key(4.0), landing), "the cursor stays on the note it leads to");
    u.hold_m(Key::D, shift, &[Key::Digit(5)]);              // again: the same beat, now in 5
    assert_eq!(u.app.voice(2).rows[..6].iter().map(|t| (time_of(*t) * 100.0).round() / 100.0).collect::<Vec<_>>(), [0.0, 0.8, 1.6, 2.4, 3.2, 4.0]);
    // with a selection, the lead-in fills it up to the cursor: beat 3 in 5, leading into beat 4
    for _ in 0..4 { u.press(Key::Down); }                   // beat 3
    for _ in 0..4 { u.shift(Key::Down); }                   // selected down to beat 4
    assert_eq!(u.app.row_time(), key(12.0));
    u.hold_m(Key::D, shift, &[Key::Digit(5)]);
    let rows = u.app.voice(2).rows.clone();
    let i = rows.iter().position(|t| *t == key(8.0)).unwrap();
    assert_eq!(rows[i..i + 6].iter().map(|t| (time_of(*t) * 100.0).round() / 100.0).collect::<Vec<_>>(), [8.0, 8.8, 9.6, 10.4, 11.2, 12.0]);
    assert_eq!((u.app.row_time(), u.app.pat_anchor), (key(12.0), None));
    u.frame("34_lead_in");
    top(&mut u);                                            // on the bar's first row nothing is before it
    let before = u.app.voice(2).rows.clone();
    u.hold_m(Key::D, shift, &[Key::Digit(3)]);
    assert_eq!(u.app.voice(2).rows, before);
}

#[test]
fn enter_holds_the_note_until_space_and_a_moves_the_cursor_on() {
    let mut u = User::new();
    go_to_col(&mut u, 0);
    top(&mut u);
    let pitch = u.app.sent_pitch().unwrap() as u8;
    u.press(Key::Enter);
    let sent = u.advance(3.0);                              // longer than the note (and the bar)
    assert_eq!(sent.iter().filter(|e| e.is_on()).map(|e| e.msg[1]).collect::<Vec<_>>(), [pitch]);
    assert!(!sent.iter().any(|e| !e.is_on() && e.is_note()), "its length is ignored: still held after release");
    assert!(u.app.player.sounding.iter().any(|s| s.midi == pitch as i32), "shown as sounding");
    u.press(Key::Space);                                    // Space: the note-off, no playing
    let sent = u.advance(0.05);
    assert_eq!(sent.iter().filter(|e| e.is_note()).map(|e| (e.is_on(), e.msg[1])).collect::<Vec<_>>(), [(false, pitch)]);
    assert!(!u.app.player.playing);
    u.press(Key::Space);                                    // nothing held: Space plays as before
    assert!(u.app.player.playing);
    u.press(Key::Space);
    u.advance(0.1);

    // A: stay → next note (any column in view) → next in column
    assert_eq!(u.app.advance, Advance::Stay);
    u.press(Key::Enter);
    assert_eq!(u.app.row_time(), 0, "stay");
    u.press(Key::A);
    assert_eq!(u.app.advance, Advance::Any);
    u.frame("35_enter_advance");
    let next_any = (0..7).flat_map(|vi| u.app.voice(vi).notes.keys().map(|k| noteline_core::model::time_of(*k)).collect::<Vec<_>>())
        .filter(|t| *t > 0.0).fold(16.0, f64::min);
    u.press(Key::Enter);
    assert_eq!(time_of(u.app.row_time()), next_any, "the next time any column in view has a note");
    u.press(Key::A);
    assert_eq!(u.app.advance, Advance::Column);
    let mine: Vec<f64> = u.app.voice(0).notes.keys().map(|k| noteline_core::model::time_of(*k)).collect();
    let first = u.app.voice(0).notes.values().next().unwrap().clone();
    u.advance(0.1);
    u.press(Key::Enter);
    assert_eq!(time_of(u.app.row_time()), *mine.iter().find(|t| **t > next_any).unwrap(), "the column's next note");
    // the column's next ENTER note stops the one it held
    u.press(Key::Enter);
    let sent = u.advance(0.05);
    assert_eq!(sent.iter().filter(|e| e.is_note()).count(), 2, "one note-off, one note-on");
    assert!(!sent[0].is_on() && sent[1].is_on());
    assert_eq!(u.app.player.latched.len(), 1);
    // on past the column's last note: into the next bar of the sequence
    for _ in 0..mine.len() { u.press(Key::Enter); }
    assert_eq!(u.app.seq_cur, 1);
    assert!(u.app.session_text().lines().any(|l| l.starts_with("view ") && l.split(' ').nth(8) == Some("2")), "kept in the session");
    let _ = first;
    u.press(Key::Space);
    assert!(u.app.player.latched.is_empty());
}

#[test]
fn next_note_lands_on_tuplets_in_other_columns() {
    let mut u = User::new();
    u.press(Key::A);                                        // next note
    go_to_col(&mut u, 1);
    top(&mut u);
    for _ in 0..12 { u.press(Key::Down); }
    assert_eq!(u.app.row_time(), key(12.0));
    assert!(!u.app.voice(1).rows.iter().any(|r| (time_of(*r) - 40.0 / 3.0).abs() < 1e-3), "column 2 has no row on the triplet");
    u.press(Key::Enter);                                    // column 1's triplet: 12, 13⅓, 14⅔
    assert_eq!(u.app.cur_v, 0, "on to the column with the note");
    assert!((time_of(u.app.row_time()) - 40.0 / 3.0).abs() < 1e-6, "at its exact time ({})", u.app.row_time());
    u.press(Key::Enter);
    assert!((time_of(u.app.row_time()) - 44.0 / 3.0).abs() < 1e-6);
    u.press(Key::Enter);                                    // nothing more in this bar: the next one, at its first note
    assert_eq!((u.app.seq_cur, u.app.row_time()), (1, key(0.0)));
    u.press(Key::Space);
}

/// The (slot, 16th) steps the playhead goes through over `secs`, each once in a row.
fn steps_heard(u: &mut User, secs: f64) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = vec![];
    let end = u.now + secs;
    while u.now < end {
        u.now += 0.002; u.app.update(u.now); u.app.player.drain(u.now);
        if let Some(e) = u.app.player.now_playing(u.now) { if out.last() != Some(&(e.slot, e.step)) { out.push((e.slot, e.step)); } }
    }
    out
}

#[test]
fn i_and_o_lock_where_play_starts_and_loops_back() {
    let mut u = User::new();
    go_to_col(&mut u, 0);
    top(&mut u);
    for _ in 0..4 { u.press(Key::Down); }
    u.press(Key::I);                                        // start lock on beat 2
    assert_eq!(u.app.player.lock_start, Some((0, key(4.0))));
    for _ in 0..8 { u.press(Key::Down); }
    u.press(Key::O);                                        // end lock on beat 4
    assert_eq!(u.app.player.lock_end, Some((0, key(12.0))));
    u.frame("36_play_locks");
    top(&mut u);                                            // where the cursor is doesn't matter now
    u.press(Key::Space);
    let heard = steps_heard(&mut u, 0.125 * 8.0 * 2.5);     // two and a half times round (120 bpm: 16ths of 0.125 s)
    let one: Vec<(usize, usize)> = (4..12).map(|s| (0, s)).collect();
    assert_eq!(heard[..16], [one.clone(), one].concat()[..], "beat 2 to beat 4, again and again");
    u.press(Key::Space);
    // the notes too: only what is in there
    u.press(Key::Space);
    let sent = u.advance(0.9);
    let firsts: Vec<f64> = u.app.voice(0).notes.keys().map(|k| time_of(*k)).filter(|t| *t >= 4.0 && *t < 12.0).collect();
    assert_eq!(sent.iter().filter(|e| e.is_on() && e.msg[0] & 15 == 0).count(), firsts.len(), "column 1's notes from beat 2 to beat 4");
    u.press(Key::Space);
    // across bars: from the last two 16ths of slot 0 to the second 16th of slot 1
    u.press(Key::I); u.press(Key::O);                       // both off
    assert_eq!((u.app.player.lock_start, u.app.player.lock_end), (None, None));
    go_to_col(&mut u, 1);                                   // a column on the plain 16ths
    top(&mut u);
    for _ in 0..14 { u.press(Key::Down); }
    u.press(Key::I);
    for _ in 0..4 { u.press(Key::Down); }                   // on into slot 1
    assert_eq!((u.app.seq_cur, u.app.row_time()), (1, key(2.0)));
    u.press(Key::O);
    u.press(Key::Space);
    let heard = steps_heard(&mut u, 0.125 * 4.0 * 2.5);
    assert_eq!(heard[..8], [(0, 14), (0, 15), (1, 0), (1, 1), (0, 14), (0, 15), (1, 0), (1, 1)]);
    u.press(Key::Space);
    // kept in the session; an end before the start loops nothing (plays on as usual)
    let mut v = App::new(Song::demo());
    assert!(v.restore_session(&u.app.session_text(), 0.0, &|_| None));
    assert_eq!((v.player.lock_start, v.player.lock_end), (Some((0, key(14.0))), Some((1, key(2.0)))));
    u.app.player.lock_end = Some((0, key(3.0)));
    u.press(Key::Space);
    assert_eq!(steps_heard(&mut u, 0.125 * 4.0)[..3], [(0, 14), (0, 15), (1, 0)]);
    u.press(Key::Space);
}

#[test]
fn v_keeps_the_cursor_on_its_note_and_lights_it_up() {
    use noteline_core::Layout;
    let mut u = User::new();
    go_to_col(&mut u, 2);
    top(&mut u);
    for _ in 0..16 + 6 { u.press(Key::Down); }              // slot 1, row 6
    let at = |u: &User| (u.app.cur_v, u.app.view_slot(), u.app.row_time());
    let here = at(&u);
    assert_eq!(here, (2, 1, key(6.0)));
    assert_eq!(u.app.halo_at, None);
    for (layout, name) in [(Layout::Bars, "37_halo_bars"), (Layout::Overview, "38_halo_overview"), (Layout::Columns, "39_halo_columns")] {
        u.press(Key::V);
        assert_eq!(u.app.layout, layout);
        assert_eq!(at(&u), here, "same column, bar and row in {layout:?}");
        assert_eq!(u.app.halo_at, Some(u.now), "the cursor lights up");
        u.frame(name);
    }
    u.press(Key::Down);                                     // moving puts it out
    assert_eq!(u.app.halo_at, None);
    u.press(Key::G);                                        // the seam view moves things too
    assert!(u.app.halo_at.is_some());
    u.press(Key::G);
    u.press(Key::Tab);                                      // and coming back into the pattern
    assert_eq!(u.app.halo_at, None);
    for _ in 0..5 { u.press(Key::Tab); }
    assert_eq!(u.app.focus, Focus::Pattern);
    assert!(u.app.halo_at.is_some());
}

/// How many pixels in the logical rectangle differ from the background, drawn at time `now`.
fn ink(u: &mut User, now: f64, x0: f32, y0: f32, x1: f32, y1: f32) -> usize {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, &u.app, now);
    let w = (view::W as f32 * 2.0) as usize;
    let bg = c.buf[0];
    let mut n = 0;
    for y in (y0 * 2.0) as usize..(y1 * 2.0) as usize { for x in (x0 * 2.0) as usize..(x1 * 2.0) as usize { if c.buf[y * w + x] != bg { n += 1; } } }
    n
}

#[test]
fn the_status_line_and_the_play_line_are_always_there() {
    let mut u = User::new();
    u.press(Key::Down);
    let t = u.now;
    // the status line: there while you work and long after
    assert!(ink(&mut u, t + 0.5, 0.0, 690.0, 1280.0, 710.0) > 100);
    assert!(ink(&mut u, t + 30.0, 0.0, 690.0, 1280.0, 710.0) > 100, "it doesn't fade");
    // the PLAY line: every field, at the defaults too
    let play = |u: &mut User| ink(u, u.now, 140.0, view::PLAY_Y - 10.0, 1000.0, view::PLAY_Y + 10.0);
    let quiet = play(&mut u);
    assert!(quiet > 100, "there at the defaults");
    u.app.go_to(noteline_core::app::Area::Play);
    assert!(play(&mut u) > 100, "the PLAY fields");
    u.frame("40_quiet_play_fields");
}

#[test]
fn a_nudge_comes_off_easily() {
    let mut u = User::new();
    go_to_col(&mut u, 0);
    top(&mut u);
    u.hold(Key::N, &[Key::Right, Key::Right]);              // +0.10
    assert_eq!(u.note().unwrap().off, key(0.1));
    u.hold(Key::N, &[Key::Up]);                             // −0.25 would cross the grid: it stops on it
    assert_eq!(u.note().unwrap().off, 0);
    u.hold(Key::N, &[Key::Left, Key::Left, Key::Left]);
    assert_eq!(u.note().unwrap().off, key(-0.15));
    u.hold(Key::N, &[Key::Backspace]);                      // N+BKSP: back on the grid, the note stays
    assert_eq!(u.note().map(|n| n.off), Some(0));
    u.hold(Key::N, &[Key::Left]);
    u.hold(Key::N, &[Key::Digit(0)]);                       // N+0 too
    assert_eq!(u.note().map(|n| n.off), Some(0));
    // a new note copies the nudge of the note above it (none above: on the grid)
    u.hold(Key::N, &[Key::Right, Key::Right, Key::Right]);
    u.press(Key::Down);
    u.press(Key::X);
    assert_eq!(u.note().unwrap().off, key(0.15));
    u.hold(Key::N, &[Key::Backspace]);
    u.press(Key::Down);
    u.press(Key::X);
    assert_eq!(u.note().unwrap().off, 0);
    // a selection: every note in it
    top(&mut u);
    for _ in 0..8 { u.shift(Key::Down); }
    u.hold(Key::N, &[Key::Right]);
    u.hold(Key::N, &[Key::Backspace]);
    assert!(u.app.voice(0).notes.iter().filter(|(k, _)| time_of(**k) <= 8.0).all(|(_, n)| n.off == 0));
    assert!(!u.app.voice(0).notes.is_empty());
}

#[test]
fn a_song_in_three_four_has_twelve_16ths_a_bar() {
    let mut u = User::new();
    let before = u.app.song.clone();
    u.alt(Key::Digit(3));                                   // the PLAY fields
    for _ in 0..17 { u.press(Key::Right); }                 // from · beats · enter · then · follow · hold · cue · edit/play · stop · signs · notes · score · score key · staves · bars · transpose · bpm · meter
    assert_eq!(u.app.seq_field, Some(Field::Meter));
    u.hold(Key::X, &[Key::Down]);                           // (↑↓ the whole song, ←→ this bar)
    assert_eq!(u.app.song.beats_per_bar, 3);
    for p in &u.app.song.patterns {
        for v in p {
            assert_eq!(v.end, key(12.0));
            assert!(v.rows.iter().all(|r| *r < key(12.0)) && !v.rows.is_empty());
            assert!(v.notes.keys().chain(v.points.keys()).all(|k| time_of(*k) < 12.0));
        }
    }
    u.frame("40_three_four_fields");
    // the text keeps it
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(back.beats_per_bar, 3);
    assert_eq!(back, u.app.song);
    // playing: 12 16ths, then the next slot
    u.alt(Key::Digit(1));
    go_to_col(&mut u, 1);
    top(&mut u);
    u.press(Key::Space);
    let heard = steps_heard(&mut u, 0.125 * 12.0 * 1.5);
    let want: Vec<(usize, usize)> = (0..12).map(|s| (0, s)).chain((0..4).map(|s| (1, s))).collect();
    assert_eq!(heard[..16], want[..]);
    u.press(Key::Space);
    // the cursor stops on the last 16th and runs on into the next bar
    top(&mut u);
    for _ in 0..11 { u.press(Key::Down); }
    assert_eq!(u.app.row_time(), key(11.0));
    let s = u.app.view_slot();
    u.press(Key::Down);
    assert_eq!((u.app.view_slot(), u.app.row_time()), (s + 1, 0));
    u.press(Key::Up);
    u.frame("41_three_four");
    u.press(Key::V); u.frame("42_three_four_bars");
    u.press(Key::V); u.frame("43_three_four_overview");
    u.press(Key::V); u.press(Key::G); u.frame("44_three_four_seam"); u.press(Key::G);
    // a new pattern is 12 16ths too
    let p = u.app.song.empty_pattern();
    assert!(p.iter().all(|v| v.rows.len() == 12));
    // back to 4/4 (undo, or the field again)
    u.undo();
    assert_eq!(u.app.song, before);
    u.redo();
    u.alt(Key::Digit(3));
    for _ in 0..17 { u.press(Key::Right); }
    u.hold(Key::X, &[Key::Up]);
    assert_eq!(u.app.song.beats_per_bar, 4);
    assert!(u.app.song.patterns.iter().flatten().all(|v| v.end == key(16.0) && v.hidden.is_none()));
    assert_eq!(u.app.song.patterns, before.patterns, "the hidden 4th beat comes back as it was");
}

#[test]
fn without_the_sound_engine_there_is_no_sounds_page_but_songs_keep_its_settings() {
    let mut u = User::new();
    assert!(!u.app.shell.sound_on);
    u.alt(Key::Digit(6));
    assert_eq!(u.app.focus, Focus::Pattern, "Alt+6 goes nowhere");
    u.alt(Key::Digit(5));
    u.press(Key::Tab); u.press(Key::Tab);
    assert_eq!(u.app.focus, Focus::Pattern, "Tab skips it: files → RHY → pattern");
    // a song made with the sounds keeps their settings through a MIDI-only build
    let text = format!("{}set 0 guitar.drive 30\nset master master.room 70\n", Song::demo().to_text());
    let song = Song::from_text(&text).unwrap();
    assert_eq!(song.sound_set.len(), 2);
    assert!(song.to_text().contains("set 0 guitar.drive 30") && song.to_text().contains("set master master.room 70"));
    assert_eq!(Song::from_text(&song.to_text()).unwrap(), song);
}

#[test]
fn keys_are_remapped_from_the_help_page_swapped_when_taken_and_kept() {
    use noteline_core::app::HelpMode;
    use noteline_core::help::{show_keys, step, stops};
    let dir = std::path::PathBuf::from("../target/test-songs/keys-remap");
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join(".keys");
    let mut u = User::new();
    u.app.use_keys_file(file.clone());
    assert!(u.app.keys.is_default(), "no file yet: every key on its own");
    u.key(Key::Slash);
    assert!(u.app.help.open);
    // the arrows walk the keys: ↓ a line, → the next key on it or the next column
    let st = stops(false);
    assert_eq!(step(&st, 0, 0, 1), 3, "↓ the next line (past J K L ;)");
    let piano = st.iter().position(|s| s.key_text == "Q W E R T").unwrap();
    assert_eq!(step(&st, piano, 1, 0), piano + 1, "→ the next key on the line");
    assert_eq!(st[step(&st, piano + 4, 1, 0)].col, 1, "past the last one: the next column");
    // on V (the layouts): ENTER, then P, which is in use (the next view): ENTER again swaps them
    u.app.help.cur = st.iter().position(|s| s.tok.is_some_and(|t| t.1 == Key::V)).unwrap();
    u.key(Key::Enter);
    assert_eq!(u.app.help.mode, HelpMode::Waiting(Key::V));
    u.key(Key::Down);                                       // not a letter: still waiting
    assert_eq!(u.app.help.mode, HelpMode::Waiting(Key::V));
    u.key(Key::P);
    assert_eq!(u.app.help.mode, HelpMode::Confirm(Key::V, Key::P));
    assert!(u.app.help.msg.as_deref().unwrap().contains("P is in use (←→ pattern"), "{:?}", u.app.help.msg);
    u.frame("71_help_remap_confirm");
    u.key(Key::Enter);
    assert_eq!((u.app.keys.physical(Key::V), u.app.keys.physical(Key::P)), (Key::P, Key::V));
    assert_eq!(show_keys("V", &u.app.keys), "P", "the help page shows the key that does it now");
    u.frame("72_help_remapped");
    u.key(Key::Escape);
    assert!(!u.app.help.open);
    // P now steps the layout (columns → seam), F+V the paper theme
    u.key(Key::P);
    assert!(u.app.seam && !u.app.paper);
    u.kb(&[Key::F], &[Key::V]);
    assert!(u.app.paper);
    // kept: a new app with the same file has it
    let mut again = App::new(Song::demo());
    again.use_keys_file(file.clone());
    assert_eq!(again.keys, u.app.keys);
    // ESC while waiting leaves it; BKSP puts the key back on its own (and the file follows)
    u.key(Key::Slash);
    u.key(Key::Enter);
    u.key(Key::Escape);
    assert_eq!((u.app.help.mode, u.app.keys.physical(Key::V)), (HelpMode::Browse, Key::P));
    u.key(Key::Backspace);
    assert!(u.app.keys.is_default());
    let mut third = App::new(Song::demo());
    third.use_keys_file(file);
    assert!(third.keys.is_default());
    // Cmd shortcuts stay where they are: with D and Z swapped, Cmd+Z still undoes
    u.app.keys.put(Key::D, Key::Z);
    u.key(Key::Escape);
    u.key(Key::Down);                                       // an empty row
    let before = u.app.song.clone();
    u.key(Key::Z);                                          // Z now adds a note (D's job)
    assert_ne!(u.app.song, before);
    u.cmd(Key::Z);
    assert_eq!(u.app.song, before);
}

#[test]
fn a_line_with_no_letter_key_says_so() {
    let mut u = User::new();
    u.press(Key::H);
    u.app.help.cur = noteline_core::help::stops(false).iter().position(|s| s.key_text == "ESC  BKSP").unwrap();
    u.press(Key::Enter);
    assert!(u.app.help.msg.as_deref().unwrap().contains("only letter keys"));
    assert_eq!(u.app.help.mode, noteline_core::app::HelpMode::Browse);
}

#[test]
fn the_overview_shows_the_play_locks() {
    let mut u = User::new();
    u.press(Key::I);                                          // start lock at the cursor
    for _ in 0..8 { u.press(Key::Down); }
    u.press(Key::O);
    assert!(u.app.player.lock_start.is_some() && u.app.player.lock_end.is_some());
    u.press(Key::V); u.press(Key::V);                         // the overview
    assert_eq!(u.app.layout, noteline_core::app::Layout::Overview);
    u.frame("73_overview_locks");
}

#[test]
fn up_down_stay_in_the_fx_column_and_x_on_plus_copies_the_fx_above() {
    let mut u = User::new();
    let fxd = Note::new(0, 4, 1.0, 100).with_fx(&[(FxKind::Ret, 3), (FxKind::Cha, 50)]);
    u.app.song.patterns[0][0] = Voice::from_steps(&[(0, fxd), (8, Note::new(4, 4, 1.0, 100))]);
    u.app.cur_v = 0; u.app.set_row(0); u.app.cur_fx = None;
    u.alt(Key::Right);
    u.press(Key::Right);
    assert_eq!(u.app.cur_fx, Some(1));                       // on the Cha slot
    for _ in 0..4 { u.press(Key::Down); }
    assert_eq!((u.app.cur_s(), u.app.cur_fx, u.app.fx_col), (4, None, Some(1)));   // an empty row: still the fx column
    u.frame("77_fx_column_on_an_empty_row");
    for _ in 0..4 { u.press(Key::Down); }
    assert_eq!(u.app.cur_s(), 8);
    assert_eq!(u.app.cur_fx, Some(0));                       // a note with no fx: on its "+"
    u.press(Key::X);                                         // copies the fx above in that slot
    assert_eq!(u.note().unwrap().fx, vec![Fx { kind: FxKind::Ret, val: 3 }]);
    for _ in 0..8 { u.press(Key::Up); }
    assert_eq!((u.app.cur_s(), u.app.cur_fx), (0, Some(0)));   // back up: the slot last worked on
    u.press(Key::Left); u.press(Key::Left);
    u.press(Key::Down);
    assert_eq!(u.app.cur_fx, None);                          // off the fx: plain ↑↓ again
}

#[test]
fn status_hints_name_the_remapped_keys() {
    let mut u = User::new();
    u.app.keys.put(Key::X, Key::K);                          // X's job on K (K's on X)
    u.app.go_to(Area::Tracks);
    u.frame("79_status_hints_remapped");
    u.app.keys.put(Key::X, Key::X);
    assert!(u.app.keys.is_default());
}

#[test]
fn the_setup_page_walks_the_shells_settings_and_marks_a_change_for_it() {
    use noteline_core::setup::{Cpu, Row, Setup};
    let mut u = User::new();
    // no setup (plugin, tests): Alt+8 stays put and Tab never lands there
    u.alt(Key::Digit(8));
    assert_eq!(u.app.focus, Focus::Pattern);
    for _ in 0..8 { u.press(Key::Tab); assert_ne!(u.app.focus, Focus::Setup); }
    u.app.go_to(Area::Pattern);
    let cpu = Cpu::default();
    cpu.set(0.12);
    u.app.setup = Some(Setup {
        rows: vec![
            Row::new("AUDIO", "out", "OUTPUT", vec!["system default".into(), "MacBook Pro Speakers".into(), "Scarlett 2i2 USB".into()], 2),
            Row::new("AUDIO", "rate", "SAMPLE RATE", vec!["44100 Hz".into(), "48000 Hz".into()], 1),
            Row::new("MIDI", "midi_out", "OUT", vec!["Noteline (virtual port)".into()], 0),
        ],
        cpu: Some(cpu), info: vec!["audio: Scarlett 2i2 USB · 48000 Hz · 256 frames = 5.3 ms · device latency 1.4 ms · a long name to wrap".into()], changed: false,
        about: vec!["version 0.1.0".into(), "built 2026-11-21 10:00".into(), "commit 3f0f45a0c1".into(), "github.com/gn5/noteline/commit/3f0f45a0c1".into()],
        ..Setup::default()
    });
    u.alt(Key::Digit(8));
    assert_eq!(u.app.focus, Focus::Setup);
    u.press(Key::Down);
    assert_eq!(u.app.setup_row, 1);
    u.app.act_down(Key::X, Mods::default(), false, u.now);
    let p = view::popup(&u.app).unwrap();
    assert_eq!((p.items[p.cur].0.as_str(), p.items.len()), ("48000 Hz", 2));
    u.press(Key::Left);
    u.frame("80_setup_popup");
    u.app.act_up(Key::X);
    let s = u.app.setup.as_ref().unwrap();
    assert!(s.changed, "the shell applies it now X is up");
    assert_eq!(s.value("rate"), Some("44100 Hz"));
    assert_eq!(Setup::saved(&s.to_text()).iter().find(|(k, _)| k == "out").map(|(_, v)| v.as_str()), Some("Scarlett 2i2 USB"));
    u.hold(Key::X, &[Key::Left]);                             // at the end: stays
    assert_eq!(u.app.setup.as_ref().unwrap().value("rate"), Some("44100 Hz"));
    u.frame("81_setup");
    u.press(Key::Escape);
    assert_eq!(u.app.focus, Focus::Pattern);
}

#[test]
fn the_screen_is_redrawn_only_while_something_on_it_moves() {
    let mut u = User::new();
    u.press(Key::Down);
    let t = u.now;
    assert!(!u.app.animating(t + 10.0), "a still screen: no frames until a key");
    u.app.player.start_at(&u.app.song, 0, 0.0, t + 10.0);
    assert!(u.app.animating(t + 10.5), "playing on the pattern: the playhead moves");
    u.app.go_to(Area::Tracks);
    assert!(!u.app.animating(t + 10.5), "the tracks page shows no playback");
    u.app.go_to(Area::Pattern);
    u.app.player.stop(t + 11.0);
    assert!(!u.app.animating(t + 20.0));
    // the SETUP page's CPU meter: a few frames a second
    u.app.setup = Some(Default::default());
    u.app.go_to(Area::Setup);
    assert!(!u.app.frame_due(t + 20.0, 0.1) && u.app.frame_due(t + 20.0, 0.3));
}

#[test]
fn shift_v_cycles_the_views_and_comes_back_where_it_was_in_each() {
    let mut u = User::new();
    u.alt(Key::Digit(4));
    for _ in 0..3 { u.press(Key::Down); }
    while u.app.song.tracks.len() < 14 { u.press(Key::X); u.press(Key::Down); }
    u.press(Key::Escape);
    u.alt(Key::Digit(1));
    u.shift(Key::V);                                       // back to view 1
    while u.app.view != 0 { u.shift(Key::V); }
    u.press(Key::Right); u.press(Key::Right);
    let (v0, c0) = (u.app.view, u.app.cur_v);
    assert_eq!(u.app.view_cols(), (0..7).collect::<Vec<_>>(), "automatic views: 7 columns each, in order");
    u.shift(Key::V);
    assert_eq!((u.app.view, u.app.cur_v), (1, 13), "a view without the column: where the cursor last was in it");
    for _ in 0..4 { u.press(Key::Left); }
    assert_eq!(u.app.cur_v, 9);
    u.shift(Key::V);
    assert_eq!((u.app.view, u.app.cur_v), (v0, c0), "back where it was in that view");
    u.alt_shift(Key::V);
    assert_eq!((u.app.view, u.app.cur_v), (1, 9), "Shift+Alt+V goes back, to where it was");
    for _ in 0..6 { u.press(Key::Right); }
    assert_eq!((u.app.focus, u.app.cur_v), (Focus::Pattern, 13), "past the view's last column: it stays, no scrolling");
    for _ in 0..7 { u.press(Key::Left); }
    assert_eq!(u.app.focus, Focus::Sequence, "before the view's first column: the sequence, drawn left of the columns");
    u.press(Key::Right);
    assert_eq!((u.app.focus, u.app.cur_v), (Focus::Pattern, 7), "→ back into the columns");
}

#[test]
fn views_are_made_on_the_tracks_page_and_kept_in_the_song() {
    let mut u = User::new();
    u.alt(Key::Digit(4));
    for _ in 0..3 { u.press(Key::Down); }
    while u.app.song.tracks.len() < 10 { u.press(Key::X); u.press(Key::Down); }
    for _ in 0..20 { u.press(Key::Up); }                   // above the first track: the views
    assert!(u.app.trk.view.is_some(), "↑ on the first track goes up into the views");
    assert_eq!(u.app.trk.view, Some((0, 0)));
    // a third view: the "+" line under the two automatic ones; it starts with the cursor's column
    u.press(Key::Down); u.press(Key::Down);
    assert_eq!(u.app.trk.view, Some((2, 0)));
    u.press(Key::X);
    assert_eq!(u.app.song.views.len(), 3, "the automatic views became the song's own, plus the new one");
    let first = u.app.song.views[2][0];
    u.press(Key::Right);                                   // its "+" slot: one more column
    u.press(Key::X);
    assert_eq!(u.app.song.views[2].len(), 2);
    u.hold(Key::X, &[Key::Right]);                         // X+→: another column there, one not in the view
    let v = u.app.song.views[2].clone();
    assert!(v[1] != first && v[0] == first, "{v:?}");
    u.frame("15_views");
    // the same column in two views is fine; Z+X takes it out of this one only
    u.hold(Key::Z, &[Key::X]);
    assert_eq!(u.app.song.views[2], vec![first]);
    // ENTER: that view in the pattern
    u.press(Key::Enter);
    assert_eq!((u.app.focus, u.app.view, u.app.view_cols()), (Focus::Pattern, 2, vec![first]));
    // kept in the song's text
    let text = u.app.song.to_text();
    assert!(text.contains(&format!("view {}", first + 1)), "{text}");
    let back = noteline_core::model::Song::from_text(&text).unwrap();
    assert_eq!(back.views, u.app.song.views);
    // deleting a column takes it out of the views and renumbers the rest
    let mut s = back.clone();
    s.views = vec![vec![0, 3, 5], vec![3]];
    s.delete_track(3);
    assert_eq!(s.views, vec![vec![0, 4]]);
}

#[test]
fn drum_columns_start_in_c_chromatic() {
    use noteline_core::model::{chromatic, Song, SOUNDS};
    let demo = Song::metal_demo();
    assert!(demo.tracks.iter().filter(|t| SOUNDS[t.sound as usize] == "drums").all(|t| (t.scale, t.root) == (chromatic(), 0)));
    let mut u = User::new();
    u.app.shell.sound_on = true;
    u.app.song.tracks[0].root = 3;
    u.alt(Key::Digit(4));
    while u.app.trk.field != TrkField::Sound { u.press(Key::Right); }
    let drums = SOUNDS.iter().position(|s| *s == "drums").unwrap();
    while (u.app.song.tracks[0].sound as usize) != drums { u.hold(Key::X, &[Key::Right]); }
    assert_eq!((u.app.song.tracks[0].scale, u.app.song.tracks[0].root), (chromatic(), 0), "drums: C chromatic");
    u.hold(Key::X, &[Key::Right]);                             // the next sound, a tuned one: C major
    assert_ne!(u.app.song.tracks[0].sound as usize, drums);
    assert_eq!((u.app.song.tracks[0].scale, u.app.song.tracks[0].root), (0, 0), "off drums: C major");
    u.app.song.tracks[0].scale = 2; u.app.song.tracks[0].root = 2;   // D dorian, picked by hand
    u.hold(Key::X, &[Key::Right]);                             // another tuned sound keeps it
    assert_eq!((u.app.song.tracks[0].scale, u.app.song.tracks[0].root), (2, 2));
}

/// The keyboard layout, with no Alt or Shift: three rows of arrows on the right hand, the left hand holds the verbs.
#[test]
fn the_keyboard_moves_with_three_arrow_rows_and_acts_with_left_hand_holds() {
    let mut u = User::new();
    let (v0, s0) = (u.app.cur_v, u.app.cur_s());
    // J K L ; = ← ↓ ↑ → (index, middle, ring, little finger)
    u.key(Key::L); assert!(u.app.cur_s() < s0, "L: up");
    u.key(Key::K); assert_eq!(u.app.cur_s(), s0, "K: down");
    u.key(Key::Semicolon); assert_eq!(u.app.cur_v, v0 + 1, "; right");
    u.key(Key::J); assert_eq!(u.app.cur_v, v0, "J: left");
    // S + move: select; ESC drops it
    u.kb(&[Key::S], &[Key::K, Key::K]);
    assert!(u.app.pat_anchor.is_some());
    u.key(Key::Escape);
    assert!(u.app.pat_anchor.is_none());
    // B + move: nudge, B + BKSP back on the grid
    u.kb(&[Key::B], &[Key::Semicolon]);
    assert!(u.note().unwrap().off > 0, "B+; nudges later");
    u.kb(&[Key::B], &[Key::Backspace]);
    assert_eq!(u.note().unwrap().off, 0);
    // V tapped: columns → seam → bars → overview → columns
    u.key(Key::V); assert!(u.app.seam, "V: the seam first");
    u.key(Key::V); assert!(!u.app.seam && u.app.layout == noteline_core::app::Layout::Bars);
    u.key(Key::V); assert_eq!(u.app.layout, noteline_core::app::Layout::Overview);
    u.key(Key::V); assert_eq!(u.app.layout, noteline_core::app::Layout::Columns);
    // V held + move: the column moves (no layout change)
    let t0 = u.app.song.tracks[0].clone();
    u.kb(&[Key::V], &[Key::Semicolon]);
    assert_eq!((u.app.cur_v, &u.app.song.tracks[1]), (1, &t0));
    assert_eq!(u.app.layout, noteline_core::app::Layout::Columns, "a V that moved a column isn't a tap");
    u.kb(&[Key::V], &[Key::J]);
    // U I O P: the song (P the next pattern, U back; I / O the views)
    let slot = u.app.view_slot();
    u.key(Key::P);
    assert_eq!(u.app.view_slot(), slot + 1, "P: the next pattern");
    u.key(Key::U);
    assert_eq!(u.app.view_slot(), slot);
    // N M , .: steps on the page map (→ the column's row, ← back, ↓ PLAY, ↑ back where it was, ↑ files)
    use noteline_core::app::Area;
    u.key(Key::Period);
    assert_eq!((u.app.focus, u.app.trk.cur), (Focus::Tracks, 0), ". the column's row on the tracks page");
    u.key(Key::N);
    assert_eq!(u.app.area(), Area::Pattern, "N: back");
    u.key(Key::M); assert_eq!(u.app.area(), Area::Play, "M: down to PLAY");
    u.key(Key::Comma); assert_eq!(u.app.area(), Area::Pattern, ", back up where it was");
    u.key(Key::Comma); assert_eq!(u.app.area(), Area::Play, ", up again: nothing above, round to PLAY");
    u.key(Key::M); assert_eq!(u.app.area(), Area::Pattern);
    // F: the extra layer. A page, solo, mute, all back on, paper
    u.kb(&[Key::F], &[Key::Digit(4)]);
    assert_eq!(u.app.focus, Focus::Tracks, "F+4: the tracks page");
    u.key(Key::Escape);
    u.kb(&[Key::F], &[Key::N]); u.key(Key::Semicolon); u.kb(&[Key::F], &[Key::M]);
    assert!(u.app.song.tracks[0].solo && u.app.song.tracks[1].mute);
    u.kb(&[Key::F], &[Key::Comma]);
    assert!(u.app.song.tracks.iter().all(|t| !t.solo && !t.mute));
    u.kb(&[Key::F], &[Key::P]); assert!(u.app.paper, "F+P: paper");
    u.kb(&[Key::F], &[Key::P]); assert!(!u.app.paper);
    u.key(Key::J);
    // A tapped: link the selected rows of this column to the left one
    u.key(Key::Semicolon);
    u.kb(&[Key::S], &[Key::K]);
    u.key(Key::A);
    assert!(!u.app.song.patterns[u.app.song.seq[slot]][1].links.is_empty(), "A: linked");
    u.key(Key::Escape);
    // F + ;: onto a note's fx slots
    go_to_col(&mut u, 3);
    top(&mut u);
    u.kb(&[Key::F], &[Key::Semicolon]);
    assert_eq!(u.app.cur_fx, Some(0));
    u.key(Key::J);
    // / help · D + move edits · Cmd+Y redo
    u.key(Key::Slash); assert!(u.app.help.open);
    u.key(Key::Escape); assert!(!u.app.help.open);
    top(&mut u);
    let before = u.app.song.clone();
    u.kb(&[Key::D], &[Key::L]);
    let after = u.app.song.clone();
    assert_ne!(after, before, "D+L: pitch up");
    u.undo();
    assert_eq!(u.app.song, before);
    u.app.key_down(Key::Y, Mods { cmd: true, ..Mods::default() }, false, u.now);
    assert_eq!(u.app.song, after, "Cmd+Y: redo");
    // the number row types the degrees, Q W E R T the flats; X+D deletes
    u.key(Key::Digit(5));
    assert_eq!(u.note().unwrap().midi.rem_euclid(12), 7, "5: the fifth");
    u.key(Key::Q);
    assert_eq!(u.note().unwrap().midi.rem_euclid(12), 1, "Q: 2b");
    u.kb(&[Key::X], &[Key::D]);
    assert!(u.note().is_none(), "X+D: deleted");
    // Z + n divides (the digit is not a note then)
    let before = u.app.song.clone();
    u.kb(&[Key::Z], &[Key::Digit(3)]);
    assert_ne!(u.app.song, before, "Z+3: divided");
    assert!(u.note().is_none(), "and no note typed");
    u.undo();
    // PLAY fields: what ENTER plays, then where, and follow, with D like any field
    u.kb(&[Key::F], &[Key::Digit(3)]);
    while u.app.seq_field != Some(Field::Follow) { u.key(Key::Semicolon); }
    u.kb(&[Key::D], &[Key::Semicolon]);
    assert!(!u.app.follow, "follow off");
    u.key(Key::J);
    u.kb(&[Key::D], &[Key::Semicolon]);
    assert_eq!(u.app.advance, Advance::ALL[1]);
    u.frame("82_play_fields");
}

#[test]
fn d_on_the_files_page_does_what_enter_does() {
    let mut u = User::new();
    let root = library(&mut u, "x-does-it");
    u.kb(&[Key::F], &[Key::Digit(5)]);
    u.key(Key::D);                                           // SAVE
    assert!(root.join("song 1.song").exists());
    u.kb(&[Key::X], &[Key::D]);                              // X+D on the action line: nothing, and no SAVE either
    assert!(!root.join("song 2.song").exists());
}

/// The song map above the page map: a dot per view and slot, the cursor's lit; U I O P move on it.
#[test]
fn the_song_map_shows_views_by_slots_and_u_i_o_p_move_on_it() {
    use noteline_core::model::{Track, Voice};
    let mut u = User::new();
    // seven more columns (a second view), with notes in the first pattern only
    for k in 0..7 {
        u.app.song.tracks.push(Track::notes(0, 5));
        for (pi, p) in u.app.song.patterns.iter_mut().enumerate() {
            let mut v = Voice::empty();
            if pi == 0 && k == 0 { v = Song::demo().patterns[0][0].clone(); }
            p.push(v);
        }
    }
    assert_eq!(u.app.song.views().len(), 2);
    let slot = u.app.view_slot();
    u.key(Key::I);
    assert_eq!(u.app.view, 1, "I: the next view");
    u.key(Key::P);
    assert_eq!((u.app.view, u.app.view_slot()), (1, slot + 1), "P: the next pattern, same view");
    u.frame("83_song_map");
    u.key(Key::O);
    assert_eq!(u.app.view, 0, "O: back");
    u.key(Key::U);
    assert_eq!(u.app.view_slot(), slot);
}

/// The song the app starts with: seven slots, three views, a key change in the bridge, and it plays cleanly.
#[test]
fn the_showcase_song_has_slots_views_and_a_bridge_in_g_major() {
    use noteline_core::player::PlayMode;
    let song = Song::showcase();
    assert_eq!((song.seq.len(), song.views().len(), song.tracks.len()), (7, 3, 13));
    assert_eq!(Song::from_text(&song.to_text()).as_ref(), Some(&song), "kept as text");
    let mut u = User { app: App::new(song.clone()), now: 1.0 };
    // the chorus (slot 3) in the band view, then the harmony view
    for _ in 0..3 { u.key(Key::P); }
    assert_eq!(u.app.view_slot(), 3);
    u.frame("84_showcase");
    u.key(Key::I);
    u.frame("85_showcase_harmony");
    u.key(Key::I);
    u.frame("86_showcase_melodies");
    // the bridge (slot 6): the lead's first note is a B, the 3rd of G major (written as 3 under the key fx)
    u.app.player.start(&song, 6, 0, PlayMode::BarStart, 1, 1.0);
    let ev = u.app.player.drain(1.2);
    let lead = ev.iter().find(|e| e.msg[0] == 0x92 && e.msg[2] > 0).expect("the lead plays");
    assert_eq!(lead.msg[1] % 12, 11, "B");
    u.app.player.stop(1.2);
    // the whole song, twice round: every note-on has its note-off, nothing out of range
    u.app.player.start(&song, 0, 0, PlayMode::BarStart, 1, 2.0);
    let bar = song.step_dur() * 16.0;
    let mut ev = vec![];
    let mut t = 2.0;
    while t < 2.0 + bar * 14.0 { t += 0.01; u.app.update(t); ev.extend(u.app.player.drain(t)); }
    let ons = ev.iter().filter(|e| e.msg[0] & 0xF0 == 0x90 && e.msg[2] > 0).count();
    assert!(ons > 500, "{ons} notes");
    assert!(ev.iter().all(|e| e.msg[1] < 128 && e.msg[2] < 128));
}

/// The layout map (above the song map's dots): multitrack in the middle, mono left, split bar right, harmonic on
/// top; V + U I O P step on it, V tapped still goes to the next one, and holding V for that is not a tap.
#[test]
fn v_and_u_i_o_p_step_on_the_layout_map() {
    use noteline_core::app::Layout;
    let mut u = User::new();
    let multi = (Layout::Columns, false);
    assert_eq!(u.app.layout_here(), multi);
    u.kb(&[Key::V], &[Key::U]);
    assert_eq!(u.app.layout_here(), (Layout::Bars, false), "left: mono");
    u.kb(&[Key::V], &[Key::U]);
    assert_eq!(u.app.layout_here(), (Layout::Columns, true), "nothing further left: round to the split bar");
    u.frame("87_layout_map");
    u.kb(&[Key::V], &[Key::O]);
    assert_eq!(u.app.layout_here(), (Layout::Overview, false), "up: harmonic");
    u.kb(&[Key::V], &[Key::U]);
    assert_eq!(u.app.layout_here(), (Layout::Bars, false), "left from harmonic: the closest that way, mono");
    u.kb(&[Key::V], &[Key::O]);
    u.kb(&[Key::V], &[Key::P]);
    assert_eq!(u.app.layout_here(), (Layout::Columns, true), "right from harmonic: split");
    u.kb(&[Key::V], &[Key::U]);
    assert_eq!(u.app.layout_here(), multi);
    u.kb(&[Key::V], &[Key::I]);
    assert_eq!(u.app.layout_here(), (Layout::Overview, false), "down from the bottom row: round to the top, harmonic");
    u.kb(&[Key::V], &[Key::I]);
    assert_eq!(u.app.layout_here(), multi, "down: back to multitrack");
    let view = u.app.view;
    u.key(Key::V);
    assert_eq!(u.app.layout_here(), (Layout::Columns, true), "V tapped: the next, as before");
    assert_eq!(u.app.view, view, "V + U / P never changed the view");
}

/// Any map: a step to an empty place finds the closest cell that way, and with nothing that way goes round.
#[test]
fn map_steps_find_the_closest_cell_and_go_round() {
    use noteline_core::app::{map_step, Area};
    let cells = [(1, 0), (0, 1), (1, 1), (2, 1)];          // the layout map: HARM / MONO MULTI SPLIT
    assert_eq!(map_step(&cells, (1, 0), (-1, 0)), Some(1));
    assert_eq!(map_step(&cells, (1, 0), (1, 0)), Some(3));
    assert_eq!(map_step(&cells, (1, 1), (0, 1)), Some(0));
    assert_eq!(map_step(&cells, (2, 1), (1, 0)), Some(1), "right of the last: the first in the row");
    // the page map: up from PAT (nothing above) round to PLAY, the opposite step back, down again PLAY
    let mut u = User::new();
    u.app.map_move(0, -1);
    assert_eq!(u.app.area(), Area::Play);
    u.app.map_move(0, 1);
    assert_eq!(u.app.area(), Area::Pattern, "the opposite step comes back");
    u.app.map_move(-1, 0);
    u.app.map_move(-1, 0);
    assert_eq!(u.app.area(), Area::Tracks, "left of SEQ: round to the end of the row (TRK, no sounds in this build)");
}

/// A long song: the sequence list shows fourteen slots around the cursor's, and a bar beside it shows where those are
/// in the whole sequence.
#[test]
fn the_sequence_list_shows_where_it_is_in_a_long_song() {
    let mut song = Song::showcase();
    song.seq = (0..50).map(|i| [0, 1, 1, 2, 1, 2, 3][i % 7]).collect();
    let mut u = User { app: App::new(song), now: 1.0 };
    let bar = |u: &mut User| ink(u, u.now, 99.0, 60.0, 106.0, 330.0);   // the SEQ list's 12 rows
    let start = bar(&mut u);
    assert!(start > 0, "the bar is there");
    for _ in 0..40 { u.key(Key::P); }
    assert_eq!(u.app.view_slot(), 40);
    u.frame("88_song_map_long");
    assert!(bar(&mut u) > 0);
    let mut short = User { app: App::new(Song::showcase()), now: 1.0 };
    assert_eq!(bar(&mut short), 0, "seven slots fit: no bar");
}

/// HELP FILE SET: a little map of their own. `/` opens help from any page and then goes along it (help → files →
/// setup, and the next / back to the page the first one was pressed on); ESC or a page-map step goes back there too.
#[test]
fn slash_cycles_help_files_setup_and_esc_or_a_map_step_goes_back() {
    use noteline_core::app::Area;
    let mut u = User::new();
    u.app.setup = Some(noteline_core::setup::Setup::default());
    u.app.go_to(Area::Tracks);
    u.key(Key::Slash);
    assert!(u.app.help.open);
    u.key(Key::Slash);
    assert_eq!((u.app.help.open, u.app.focus), (false, Focus::Files));
    u.frame("89_util_map_files");
    u.key(Key::Slash);
    assert_eq!(u.app.focus, Focus::Setup);
    u.key(Key::Slash);
    assert_eq!((u.app.help.open, u.app.area()), (false, Area::Tracks), "the fourth /: back where the first was pressed");
    u.key(Key::Slash);
    u.key(Key::Escape);
    assert_eq!((u.app.help.open, u.app.area()), (false, Area::Tracks), "ESC: back where / was pressed");
    // a page-map step leaves too, from files and from help
    u.key(Key::Slash); u.key(Key::Slash);
    assert_eq!(u.app.focus, Focus::Files);
    u.key(Key::Period);
    assert_eq!(u.app.area(), Area::Tracks);
    u.app.go_to(Area::Pattern);
    u.key(Key::Slash);
    u.key(Key::N);
    assert_eq!((u.app.help.open, u.app.area()), (false, Area::Pattern));
    // no setup page in this build: help, files, back
    u.app.setup = None;
    u.key(Key::Slash); u.key(Key::Slash); u.key(Key::Slash);
    assert_eq!((u.app.help.open, u.app.area()), (false, Area::Pattern));
}

/// Track names: automatic ones (the sound's letters and which one, CC74 for a CC column) until a track gets its own
/// on the tracks page (X + arrows, as a file's name); kept in the song text, one undo step, BKSP back to automatic.
#[test]
fn tracks_get_automatic_names_and_can_be_renamed() {
    use noteline_core::app::{Area, TrkField};
    use noteline_core::model::{Track, TrackKind};
    let mut u = User::new();
    let auto: Vec<String> = (0..u.app.song.tracks.len()).map(|i| u.app.song.track_name(i)).collect();
    assert_eq!(auto[0], "MID1");
    assert!(auto.iter().any(|n| n.starts_with("CC")), "a CC column: CC and its number");
    u.app.song.tracks.push(Track { sound: 4, ..Track::notes(0, 9) });
    u.app.song.tracks.push(Track { sound: 4, ..Track::notes(0, 9) });
    for p in &mut u.app.song.patterns { p.push(noteline_core::model::Voice::empty()); p.push(noteline_core::model::Voice::empty()); }
    let n = u.app.song.tracks.len();
    assert_eq!((u.app.song.track_name(n - 2), u.app.song.track_name(n - 1)), ("DRM1".into(), "DRM2".into()));
    // rename the first: X + ↑ on its first letter, → past the end, ↑ a new letter
    u.app.go_to(Area::Tracks);
    u.app.trk.cur = 0;
    u.app.trk.field = TrkField::Name;
    let undo_before = u.app.history_ids().0.len();
    u.app.act_down(Key::X, Mods::default(), false, u.now);
    u.press(Key::Up);
    for _ in 0..4 { u.press(Key::Right); }
    u.press(Key::Up);
    u.frame("90_track_rename");
    u.app.act_up(Key::X);
    assert_eq!(u.app.song.tracks[0].name, "NID1A");
    assert_eq!(u.app.song.track_name(0), "NID1A");
    assert_eq!(u.app.history_ids().0.len(), undo_before + 1, "one undo step");
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(back.tracks[0].name, "NID1A", "kept in the song text");
    u.app.go_to(Area::Pattern);
    u.frame("91_named_header");
    // no longer than eight letters
    u.app.go_to(Area::Tracks);
    u.app.trk.field = TrkField::Name;
    u.app.act_down(Key::X, Mods::default(), false, u.now);
    for _ in 0..12 { u.press(Key::Right); u.press(Key::Up); }
    u.app.act_up(Key::X);
    assert_eq!(u.app.song.tracks[0].name.chars().count(), 8);
    // BKSP: the automatic name again
    u.press(Key::Backspace);
    assert_eq!((u.app.song.tracks[0].name.as_str(), u.app.song.track_name(0).as_str()), ("", "MID1"));
    let _ = TrackKind::Notes;
}

/// X held on a field that picks from a few shows the choices: the PLAY fields (from, meter, enter, then,
/// follow; not beats or bpm), the tracks page's channel, kind and root, a key fx's scales.
#[test]
fn popups_on_the_play_fields_tracks_and_key_fx() {
    let mut u = User::new();
    u.press(Key::Tab);
    for _ in 0..5 { u.press(Key::Down); }
    assert_eq!(u.app.seq_field, Some(Field::Mode));
    let x_down = |u: &mut User| u.app.act_down(Key::X, Mods::default(), false, u.now);
    x_down(&mut u);
    let p = view::popup(&u.app).unwrap();
    assert_eq!((p.title.as_str(), p.items.len(), p.cur), ("PLAY FROM", 6, 0));
    u.press(Key::Up);                                          // X+↑: the next one, the list runs upwards
    assert_eq!(u.app.play_mode, PlayMode::LoopBar);
    assert_eq!(view::popup(&u.app).unwrap().cur, 1);
    u.frame("101_play_from_popup");
    u.app.act_up(Key::X);
    assert!(view::popup(&u.app).is_none(), "only while X is held");
    let mut seen = vec![];
    for _ in 0..17 {
        u.press(Key::Right);
        x_down(&mut u);
        seen.push((u.app.seq_field.unwrap(), view::popup(&u.app).map(|p| p.items.len())));
        if u.app.seq_field == Some(Field::Listen) { u.frame("102_play_enter_popup"); }
        u.app.act_up(Key::X);
    }
    assert_eq!(seen, vec![(Field::Beats, None), (Field::Listen, Some(3)), (Field::Advance, Some(3)), (Field::Follow, Some(1)),
        (Field::Cue, None), (Field::Hold, None), (Field::Perform, None), (Field::Ring, Some(7)), (Field::Signs, None), (Field::Names, None), (Field::Score, None), (Field::ScoreKey, None), (Field::Staff, None), (Field::Shown, None), (Field::Transpose, None), (Field::Bpm, None), (Field::Meter, None)]);
    // tracks page: channel (with the columns on each), kind, root
    u.alt(Key::Digit(4));
    for (f, n) in [(TrkField::Ch, 16), (TrkField::Kind, 2), (TrkField::Root, 12)] {
        u.app.trk.field = f;
        x_down(&mut u);
        let p = view::popup(&u.app).unwrap_or_else(|| panic!("{f:?}"));
        assert_eq!(p.items.len(), n, "{f:?}");
        if f == TrkField::Ch { assert!(!p.items[p.cur].1.is_empty(), "the channel's columns named"); u.frame("103_tracks_channel_popup"); }
        u.app.act_up(Key::X);
    }
}

#[test]
fn loop_seq_plays_the_seq_loop_round_and_round_else_the_section() {
    let mut u = User::new();
    u.app.song.loop_range = Some((1, 2));
    u.app.play_mode = PlayMode::LoopSeq;
    u.alt(Key::Digit(1));
    top(&mut u);                                            // the cursor in slot 0, outside the loop: it starts at 1
    u.press(Key::Space);
    let bar = u.app.song.step_dur() * time_of(u.app.song.bar_end());
    let heard = steps_heard(&mut u, bar * 4.5);
    let slots: Vec<usize> = heard.iter().filter(|(_, st)| *st == 0).map(|(s, _)| *s).collect();
    assert_eq!(slots[..4], [1, 2, 1, 2]);
    u.press(Key::Space);
    // the session keeps it (and the old numbering of the others)
    let text = u.app.session_text();
    let mut w = App::new(Song::demo());
    w.restore_session(&text, 1.0, &|_| None);
    assert_eq!(w.play_mode, PlayMode::LoopSeq);
    // no SEQ loop: the cursor's section
    let mut v = User::new();
    v.app.song.sections = vec![FIRST_SECTION, Section { start: 2, color: 1, fold: false }];
    v.app.song.loop_range = None;
    v.app.play_mode = PlayMode::LoopSeq;
    for _ in 0..3 { v.alt(Key::Down); }                      // to slot 3
    assert_eq!(v.app.view_slot(), 3);
    v.press(Key::Space);
    let heard = steps_heard(&mut v, bar * 4.5);
    let slots: Vec<usize> = heard.iter().filter(|(_, st)| *st == 0).map(|(s, _)| *s).collect();
    assert_eq!(slots[..4], [3, 2, 3, 2], "from the cursor's bar, round its section (slots 2–3)");
}

#[test]
fn the_locks_count_only_in_the_locks_mode() {
    let mut u = User::new();
    u.alt(Key::Digit(1));
    top(&mut u);
    for _ in 0..4 { u.press(Key::Down); }
    u.app.key_down(Key::F, Mods::default(), false, u.now); u.press(Key::I); u.app.key_up(Key::F);   // F + I: the start lock
    assert!(u.app.player.lock_start.is_some());
    assert_eq!(u.app.play_mode, PlayMode::Locks, "a lock set: play by the locks");
    u.press(Key::Space);
    let bar = u.app.song.step_dur() * time_of(u.app.song.bar_end());
    let heard = steps_heard(&mut u, bar * 0.2);
    assert_eq!(heard[0], (0, 4), "from the start lock");
    u.press(Key::Space);
    // another from: the lock stays (drawn) but play starts at the bar
    u.app.play_mode = PlayMode::BarStart;
    u.press(Key::Space);
    let heard = steps_heard(&mut u, bar * 0.2);
    assert_eq!(heard[0], (0, 0), "bar start ignores the lock");
    u.press(Key::Space);
    // the lock off again: back to bar start
    u.app.play_mode = PlayMode::Locks;
    u.app.key_down(Key::F, Mods::default(), false, u.now); u.press(Key::I); u.app.key_up(Key::F);
    assert!(u.app.player.lock_start.is_none());
    assert_eq!(u.app.play_mode, PlayMode::BarStart);
}

#[test]
fn the_old_tracker_folder_moves_to_noteline_and_leaves_a_link() {
    let base = std::env::temp_dir().join(format!("noteline-move-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (old, new) = (base.join("Tracker"), base.join("Noteline"));
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("a.song"), "x").unwrap();
    noteline_core::library::move_old_library(&old, &new);
    assert_eq!(std::fs::read_to_string(new.join("a.song")).unwrap(), "x");
    assert!(old.is_symlink() && old.join("a.song").exists(), "old paths still lead there");
    noteline_core::library::move_old_library(&old, &new); // twice: nothing happens
    assert!(new.join("a.song").exists());
    let _ = std::fs::remove_dir_all(&base);
}
