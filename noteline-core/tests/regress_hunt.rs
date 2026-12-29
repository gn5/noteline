//! Bug hunt 2 (2026-11-21): each test pins a bug six agents found (editing, playback, input, files, screen).
use noteline_core::app::{Focus, Layout};
use noteline_core::model::*;
use noteline_core::pad::Button::*;
use noteline_core::player::{Player, PlayMode};
use noteline_core::{library, view, App, Canvas, Key, MidiEvent, Mods};

fn rows() -> String { (0..16).map(|i| i.to_string()).collect::<Vec<_>>().join(" ") }
fn song(seq: &str, notes: &str) -> Song {
    Song::from_text(&format!("tracker 1\nbpm 120\nloop -\nseq {seq}\ntrack 0 0 0\npattern\nvoice\nrows {}\n{notes}\n", rows())).unwrap()
}
fn bend_of(e: &MidiEvent) -> Option<u16> { (e.msg[0] & 0xF0 == 0xE0).then(|| e.msg[1] as u16 | (e.msg[2] as u16) << 7) }
fn ons(ev: &[MidiEvent], pitch: u8) -> usize { ev.iter().filter(|e| e.is_on() && e.msg[1] == pitch).count() }
fn press(a: &mut App, k: Key) { a.act_down(k, Mods::default(), false, 1.0); a.act_up(k); }
fn hold(a: &mut App, h: Key, keys: &[Key]) { a.act_down(h, Mods::default(), false, 1.0); for k in keys { press(a, *k); } a.act_up(h); }
fn lib(name: &str) -> std::path::PathBuf {
    let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-songs/hunt").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

// ----- playback -----

#[test]
fn a_host_tempo_ramp_keeps_retriggers_and_late_nudges() {
    // a tempo change every block (host automation): the 4 hits of a retrigger all play, a note nudged late plays once
    for (text, pitch, want) in [("note 0 60 80 50 0 R 4", 60, 4), ("note 4 62 80 6.25 0.45", 62, 1), ("note 4 64 80 25 -0.45", 64, 1)] {
        let mut s = song("0", text);
        let mut p = Player::default();
        p.start_at(&s, 0, 0.0, 1.0);
        let mut ev = vec![];
        let mut t = 1.0;
        while t < 2.9 { t += 0.01; s.bpm += 0.01; p.schedule(&s, t); ev.extend(p.drain(t + 0.012)); }
        assert_eq!(ons(&ev, pitch), want, "{text}");
    }
}

#[test]
fn bends_come_back_to_the_centre() {
    let s = song("0", "note 0 60 80 100 0 B 2");
    let n = s.patterns[0][0].notes.values().next().unwrap().clone();
    // ENTER then Space during the ramp
    let mut p = Player::default();
    p.latch(&s, 0, &n, 0, None, 1.0);
    p.release_latched(1.05);
    let ev = p.drain(3.0);
    assert_eq!(ev.iter().rev().find_map(bend_of), Some(8192), "Space mid-bend");
    // the column's next ENTER note (no bend) doesn't inherit the ramp
    let plain = Note { fx: vec![], ..n.clone() };
    let mut p = Player::default();
    p.latch(&s, 0, &n, 0, None, 1.0);
    p.latch(&s, 0, &plain, 0, None, 1.03);
    let ev = p.drain(3.0);
    let on2 = ev.iter().rposition(|e| e.is_on()).unwrap();
    assert!(ev[on2..].iter().filter_map(bend_of).all(|b| b == 8192), "no bend after the plain note");
    // stop after the shell drained ahead
    let mut p = Player::default();
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut ev = vec![];
    let mut t = 0.0;
    while t < 0.12 { t += 0.01; p.schedule(&s, t); ev.extend(p.drain(t + 0.05)); }
    p.stop(t);
    ev.extend(p.drain(t + 1.0));
    ev.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
    assert_eq!(ev.iter().rev().find_map(bend_of), Some(8192), "stop");
    // a MIDI export ends centred
    let midi = library::export_midi(&song("0", "note 12 60 80 50 0 B 2"));
    let last = midi.windows(3).rposition(|w| w[0] == 0xE0).unwrap();
    assert_eq!((midi[last + 1], midi[last + 2]), (0, 64));
}

#[test]
fn a_stop_with_long_latency_never_hangs_a_note() {
    let s = song("0", "note 0 60 80 50 0");
    let mut p = Player::default();
    p.lead = 0.2;
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 1.0);
    p.schedule(&s, 1.0);
    let mut ev = p.drain(1.21);
    p.stop(1.06);
    ev.extend(p.drain(2.0));
    let on = ev.iter().find(|e| e.is_on()).unwrap().t;
    let off = ev.iter().find(|e| e.is_note() && !e.is_on()).unwrap().t;
    assert!(off >= on, "off {off} before on {on}");
}

#[test]
fn palm_mute_stays_with_its_own_note_on_a_shared_channel() {
    let text = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0 sound guitar\ntrack 0 0 0 sound guitar\npattern\nvoice\nrows {r}\nnote 0 40 80 6 0 P 100\nvoice\nrows {r}\nnote 0 47 80 6 0\n", r = rows());
    let s = Song::from_text(&text).unwrap();
    let mut p = Player::default();
    p.built_in_sounds = true;
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    p.schedule(&s, 0.0);
    let ev = p.drain(1.0);
    let i40 = ev.iter().position(|e| e.is_on() && e.msg[1] == 40).unwrap();
    let mute = ev[..i40].iter().rev().find(|e| e.msg[0] & 0xF0 == 0xB0 && e.msg[1] == 20).unwrap();
    assert_eq!(mute.msg[2], 127, "the palm-muted note gets its own CC 20");
}

#[test]
fn slow_tempo_early_nudge_on_row_0_is_on_time() {
    let mut s = Song::from_text(&format!("tracker 1\nbpm 30\nloop -\nseq 0 1\ntrack 0 0 0\npattern\nvoice\nrows {r}\npattern\nvoice\nrows {r}\nnote 0 60 80 6.25 -0.5\n", r = rows())).unwrap();
    s.bpm = 30.0;
    let mut p = Player::default();
    p.start_at(&s, 0, 0.0, 1.0);
    let mut ev = vec![];
    let mut t = 1.0;
    while t < 1.0 + 2.0 * s.bar_dur() { t += 0.01; p.schedule(&s, t); ev.extend(p.drain(t)); }
    let on = ev.iter().find(|e| e.is_on()).unwrap().t;
    let want = 1.0 + s.bar_dur() - 0.5 * s.step_dur();
    assert!((on - want).abs() < 0.011, "on {on} want {want}");
}

#[test]
fn previews_last_as_long_as_playback_in_3_4() {
    let mut s = song("0", "note 0 60 80 6.25 0");
    s.set_meter(3);
    let n = s.patterns[0][0].notes.values().next().unwrap().clone();
    let mut p = Player::default();
    p.preview(&s, 0, &n, 0, true, 1.0);
    let ev = p.drain(5.0);
    let d = ev.iter().find(|e| e.is_note() && !e.is_on()).unwrap().t - ev.iter().find(|e| e.is_on()).unwrap().t;
    assert!((d - s.step_dur()).abs() < 1e-6, "{d}");
}

// ----- editing -----

#[test]
fn cut_copies_the_whole_chord() {
    let mut a = App::new(Song::demo());
    a.cur_v = 5; a.set_row(0);
    let (lo, hi) = a.group(5, key(0.0));
    assert!(hi > lo, "the demo's columns 6 + 7 are a chord");
    let before: Vec<i32> = (lo..=hi).map(|c| a.song.patterns[0][c].notes.get(&key(0.0)).unwrap().midi).collect();
    a.pad_down(A, 1.0); a.pad_down(B, 1.0); a.pad_up(B, 1.0); a.pad_up(A, 1.0);     // A then B: cut
    a.cur_v = lo;
    a.act_down(Key::V, Mods { cmd: true, ..Mods::default() }, false, 1.0);
    let after: Vec<i32> = (lo..=hi).map(|c| a.song.patterns[0][c].notes.get(&key(0.0)).map_or(-99, |n| n.midi)).collect();
    assert_eq!(after, before);
}

#[test]
fn widen_in_the_bars_view_stays_in_its_column() {
    let mut a = App::new(Song::demo());
    a.cur_v = 2; a.layout = Layout::Bars;
    for _ in 0..3 { a.pad_down(RB, 1.0); a.pad_down(Y, 1.0); a.pad_up(Y, 1.0); a.pad_up(RB, 1.0); }
    assert_eq!(a.sel_cols(), vec![2]);
}

#[test]
fn a_view_edit_is_an_undo_step_and_moves_stay_in_the_view() {
    let mut a = App::new(Song::demo());
    a.song.views = vec![(0..7).collect()];
    a.cur_v = 1;
    hold(&mut a, Key::M, &[Key::Right]);
    assert_eq!(a.song.views[0][..3], [0, 2, 1]);
    a.act_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, 1.0);
    assert_eq!(a.song.views[0][..3], [0, 1, 2], "undone");
    // automatic views: the last column of a view doesn't move into the next
    let mut b = App::new(Song::demo());
    while b.song.tracks.len() < 14 { b.song.add_track(b.song.tracks.len() - 1); }
    b.cur_v = 6;
    hold(&mut b, Key::M, &[Key::Right]);
    assert_eq!((b.cur_v, b.view), (6, 0));
}

#[test]
fn divide_splits_the_same_time_in_every_column() {
    let mut v = Voice::empty();
    v.resplit(12, 15, 3);                                // a triplet over 12..16
    let mut w = v.clone();
    w.divide(key(12.0), key(14.0), 2);
    assert_eq!(w.rows.iter().filter(|r| (key(12.0)..key(14.0)).contains(*r)).count(), 2, "{:?}", w.rows);
    // splitting part of a tuplet keeps the rest of its bracket where it can
    let mut t = Voice::empty();
    t.resplit(0, 3, 4);                                   // four 16ths in 4 (plain) … then 8..14 in 6
    t.divide(key(8.0), key(14.0), 6);
    t.divide(key(8.0), key(10.0), 1);
    assert!(t.splits.iter().any(|s| s.t0 == key(10.0) && s.t1 == key(14.0) && s.n == 4), "{:?}", t.splits);
}

#[test]
fn octave_steps_at_the_ends_keep_the_note() {
    let mut a = App::new(Song::demo());
    a.cur_v = 0; a.set_row(0);
    a.song.patterns[0][0].notes.get_mut(&key(0.0)).unwrap().midi = 120;
    hold(&mut a, Key::X, &[Key::Up]);
    assert_eq!(a.note_at().unwrap().midi, 120);
}

#[test]
fn left_of_the_first_column_is_the_sequence() {
    let mut a = App::new(Song::demo());
    a.cur_v = 0;
    press(&mut a, Key::Left);
    assert_eq!(a.focus, Focus::Sequence);
    press(&mut a, Key::Right);
    assert_eq!(a.focus, Focus::Pattern);
}

// ----- keys and pad -----

#[test]
fn a_key_held_while_the_help_waits_is_let_go() {
    let mut a = App::new(Song::demo());
    a.key_down(Key::Slash, Mods::default(), false, 1.0); a.key_up(Key::Slash);
    a.key_down(Key::Right, Mods::default(), false, 1.0); a.key_up(Key::Right);
    a.key_down(Key::X, Mods::default(), false, 1.0);           // velocity held
    a.key_down(Key::G, Mods::default(), false, 1.0); a.key_up(Key::G);   // waits for the new key
    a.key_up(Key::X);
    a.key_down(Key::Escape, Mods::default(), false, 1.0); a.key_up(Key::Escape);
    assert!(!a.is_held(Key::Z), "velocity let go");
}

#[test]
fn the_pad_leaves_a_remap_with_b() {
    let mut a = App::new(Song::demo());
    a.key_down(Key::Slash, Mods::default(), false, 1.0); a.key_up(Key::Slash);
    a.key_down(Key::Right, Mods::default(), false, 1.0); a.key_up(Key::Right);
    a.pad_down(LT, 1.0); a.pad_up(LT, 1.0);
    assert!(a.help_waiting());
    a.pad_down(B, 1.0); a.pad_up(B, 1.0);
    assert!(!a.help_waiting());
}

#[test]
fn opening_the_menu_or_losing_focus_does_no_tap_job() {
    let mut a = App::new(Song::demo());
    let layout = a.layout;
    a.pad_down(RB, 1.0); a.pad_down(View, 1.0); a.pad_down(Menu, 1.0);
    assert_eq!(a.layout, layout, "the menu");
    let mut b = App::new(Song::demo());
    b.pad_down(RB, 1.0);
    b.pad_release_all();
    assert_eq!(b.layout, layout, "the pad let go");
    b.key_down(Key::V, Mods::default(), false, 1.0);
    b.release_keys(&[Key::V]);
    assert_eq!(b.layout, layout, "the keyboard let go");
}

#[test]
fn share_repeats_pattern_edits_only_on_the_pattern() {
    let mut a = App::new(Song::demo());
    a.pad_down(A, 1.0); a.pad_down(B, 1.0); a.pad_up(B, 1.0); a.pad_up(A, 1.0);     // a cut
    a.go_to(noteline_core::app::Area::Tracks);
    let text = a.song.to_text();
    a.pad_down(Share, 1.0); a.pad_up(Share, 1.0);
    assert_eq!(a.song.to_text(), text);
}

#[test]
fn a_flick_keeps_y_held() {
    let mut a = App::new(Song::demo());
    a.pad_down(Y, 1.0);
    a.pad_down(RLeft, 1.0); a.pad_up(RLeft, 1.0);
    assert!(a.phys_held(Key::F));
}

#[test]
fn view_past_the_last_help_page_goes_on_to_files_then_back() {
    // (2026-11-21: past the last help page View goes on as / does, files, setup, back; it used to close the help)
    let mut a = App::new(Song::demo());
    for _ in 0..3 { a.pad_down(View, 1.0); a.pad_up(View, 1.0); }
    assert!(!a.help.open);
    assert_eq!(a.focus, Focus::Files);
    a.pad_down(View, 1.0); a.pad_up(View, 1.0);
    assert_eq!(a.focus, Focus::Pattern);
}

// ----- files -----

#[test]
fn the_open_song_is_not_reloaded_and_unsaved_work_is_kept() {
    let root = lib("open");
    let mut a = App::new(Song::demo());
    a.set_library(root.clone());
    a.file_save(false);
    a.go_to(noteline_core::app::Area::Files);                 // the cursor on the open song
    press(&mut a, Key::Enter);
    assert!(a.files.msg.contains("already open"), "{}", a.files.msg);
    a.song.bpm = 99.0; a.files.dirty = true;
    press(&mut a, Key::Enter);
    assert_eq!(a.song.bpm, 99.0, "first ENTER only asks");
    press(&mut a, Key::Enter);
    assert_eq!(a.song.bpm, 120.0, "the second goes back to the saved one");
    let kept = std::fs::read_dir(root.join(library::AUTOSAVES)).unwrap().count();
    assert_eq!(kept, 1, "the replaced changes kept in autosaves");
}

#[test]
fn autosave_pruning_spares_other_songs() {
    let root = lib("prune");
    let dir = root.join(library::AUTOSAVES);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("1 my riff.song"), Song::demo().to_text()).unwrap();
    let mut s = Song::demo();
    for i in 0..(library::KEEP_AUTOSAVES + 3) {
        s.bpm = 60.0 + i as f64;
        library::autosave(&root, &format!("2026-11-21 10.{:02}.{:02} quit x", i / 60, i % 60), &s).unwrap();
    }
    assert!(dir.join("1 my riff.song").exists());
    assert!(library::is_autosave_name("2026-11-21 14.32.05 start demo") && !library::is_autosave_name("1 my riff"));
}

#[test]
fn a_session_whose_file_is_gone_is_unsaved() {
    let root = lib("gone");
    let mut a = App::new(Song::demo());
    a.set_library(root.clone());
    a.file_save(false);
    let text = a.session_text();
    std::fs::remove_file(a.files.file.clone().unwrap()).unwrap();
    let mut b = App::new(Song::demo());
    b.set_library(root);
    assert!(b.restore_session(&text, 1.0, &|_| None));
    assert!(b.files.dirty);
}

#[test]
fn audio_unit_names_and_ids_round_trip() {
    let mut s = Song::demo();
    let mut p = Plug::new("aufx:dly_:Ab%d", "  My  Delay ");
    p.params.push(("Wet  Mix".into(), 0.5));
    s.plugins.insert(1, vec![Plug::new("aumu:Pt9q:Mdrt", "Pianoteq 9"), p]);
    let back = Song::from_text(&s.to_text()).unwrap();
    assert_eq!(back.plugins, s.plugins);
}

#[test]
fn trash_is_a_folder_and_saving_from_it_goes_to_the_library() {
    let root = lib("trash");
    let mut a = App::new(Song::demo());
    a.set_library(root.clone());
    a.file_save(false);
    let f = a.files.file.clone().unwrap();
    let moved = library::trash(&f, &root).unwrap();
    let names: Vec<String> = library::list(&root, &root, library::Sort::Name, &mut Default::default()).into_iter().map(|e| e.name).collect();
    assert!(names.contains(&"trash".to_string()), "{names:?}");
    a.files.file = Some(moved);
    a.song.bpm = 100.0;
    a.file_save(false);
    assert_eq!(a.files.file.as_ref().unwrap().parent().unwrap(), root.as_path());
}

// ----- screen -----

#[test]
fn three_wide_fx_stay_in_their_column() {
    let mut a = App::new(Song::demo());
    let n = a.song.patterns[0][0].notes.values_mut().next().unwrap();
    n.fx = vec![Fx { kind: FxKind::Bnd, val: -12 }, Fx { kind: FxKind::Ton, val: ton_val(10, 6) }, Fx { kind: FxKind::Cha, val: 100 }];
    let mut c = Canvas::new(view::W, view::H, 1.0);
    a.update(1.0);
    view::draw(&mut c, &a, 1.0);
    let line = view::fit_line(&c, &"word · ".repeat(400), 500.0);
    assert!(c.measure(&line, noteline_core::canvas::Face::R12) <= 500.0);
}
