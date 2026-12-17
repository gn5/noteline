//! Bug hunt 7 (2026-11-26, one blind agent on noteline-core): tempo points over 127 through song text, a CC column turned
//! into a tempo column, undo / redo while playing after slots were put in or taken out, a rolled chord over a host's tempo
//! change, Cmd+Y's unsaved mark, a paste in the bars view.
use noteline_core::app::{Focus, TrkField};
use noteline_core::model::*;
use noteline_core::player::{Player, PlayMode};
use noteline_core::{Act, App, Key, Layout, Mods};

fn rows() -> String { (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ") }
fn cmd() -> Mods { Mods { cmd: true, ..Default::default() } }
fn tap(a: &mut App, k: Key, m: Mods, now: f64) { a.key_down(k, m, false, now); a.key_up(k); }

#[test]
fn tempo_points_over_127_survive_song_text() {
    let s = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1 tempo\ntrack 0 0 2 cc 74\npattern\nvoice\nrows {r}\nnote 0 60 80 6.25 0\n\
        voice\nrows {r}\npoint 0 160 0\npoint 4 300 0\npoint 8 5 0\nvoice\nrows {r}\npoint 0 160 0\n", r = rows());
    let song = Song::from_text(&s).unwrap();
    let vals = |vi: usize| song.patterns[0][vi].points.values().map(|p| p.val).collect::<Vec<_>>();
    assert_eq!(vals(1), vec![160, 300, 20], "bpm, in the tempo column's range");
    assert_eq!(vals(2), vec![127], "a CC column stays 0–127");
    // and back through text (a session, an undo step, a plugin's state)
    let again = Song::from_text(&song.to_text()).unwrap();
    assert_eq!(again.patterns[0][1].points.values().map(|p| p.val).collect::<Vec<_>>(), vec![160, 300, 20]);
}

#[test]
fn a_cc_column_turned_into_tempo_gets_bpm_in_range() {
    let s = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1 cc 74\npattern\nvoice\nrows {r}\nnote 0 60 80 6.25 0\nvoice\nrows {r}\npoint 0 0 0\npoint 4 100 0\n", r = rows());
    let mut a = App::new(Song::from_text(&s).unwrap());
    a.focus = Focus::Tracks;
    a.trk.cur = 1; a.trk.field = TrkField::Kind;
    a.act_down(Key::X, Mods::default(), false, 0.0);
    a.act_down(Key::Right, Mods::default(), false, 0.0); a.act_up(Key::Right);
    a.act_up(Key::X);
    assert!(a.song.tracks[1].is_tempo(), "CC → tempo");
    let vals: Vec<i32> = a.song.patterns[0][1].points.values().map(|p| p.val).collect();
    assert_eq!(vals, vec![TEMPO_MIN, 100], "a 0 is no tempo: the slowest there is");
}

#[test]
fn undo_while_looping_a_bar_keeps_that_bar_after_a_slot_before_it_came_back() {
    let r = rows();
    let s = format!("tracker 1\nbpm 120\nloop -\nseq 0 1 2\ntrack 0 0 0\npattern\nvoice\nrows {r}\nnote 0 60 80 6.25 0\npattern\nvoice\nrows {r}\nnote 0 62 80 6.25 0\npattern\nvoice\nrows {r}\nnote 0 64 80 6.25 0\n");
    let mut a = App::new(Song::from_text(&s).unwrap());
    a.seq_cur = 2; a.last_slot = 2;
    a.play_mode = PlayMode::LoopBar;
    a.toggle_play(0.0);
    let (mut now, mut ons) = (0.0f64, vec![]);
    let step = |a: &mut App, until: f64, now: &mut f64, ons: &mut Vec<u8>| {
        while *now < until { *now += 0.001; a.update(*now); for e in a.player.drain(*now) { if e.is_on() { ons.push(e.msg[1]); } } }
    };
    step(&mut a, 2.5, &mut now, &mut ons);
    // slot 0 deleted: the loop follows its bar (now slot 1)
    a.focus = Focus::Sequence; a.seq_cur = 0; a.follow = false;
    a.act_down(Act::Delete, Mods::default(), false, now); a.act_up(Act::Delete);
    assert_eq!(a.song.seq.len(), 2);
    step(&mut a, 5.0, &mut now, &mut ons);
    // undo puts it back: still that bar (slot 2 again), then redo takes it out again: still that bar
    tap(&mut a, Key::Z, cmd(), now);
    assert_eq!(a.song.seq.len(), 3);
    let n0 = ons.len();
    step(&mut a, 9.0, &mut now, &mut ons);
    assert!(ons[n0..].iter().all(|p| *p == 64) && ons.len() > n0, "after undo: {:?}", &ons[n0..]);
    tap(&mut a, Key::Y, cmd(), now);
    assert_eq!(a.song.seq.len(), 2);
    let n1 = ons.len();
    step(&mut a, 13.0, &mut now, &mut ons);
    assert!(ons[n1..].iter().all(|p| *p == 64) && ons.len() > n1, "after redo: {:?}", &ons[n1..]);
}

#[test]
fn a_rolled_chord_keeps_its_later_notes_over_a_tempo_change() {
    let r = rows();
    let s = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 0\npattern\nvoice\nrows {r}\nnote 4 60 80 6.25 0 A 100\nvoice\nrows {r}\nlink 0 16\nnote 4 64 80 6.25 0 A 100\n");
    for change in [false, true] {
        let mut song = Song::from_text(&s).unwrap();
        let mut p = Player::new();
        p.start(&song, 0, 0, PlayMode::BarStart, 0, 0.0);
        let (mut now, mut ons) = (0.0f64, vec![]);
        while now < 1.5 {
            now += 0.001;
            if change && (now - 0.58).abs() < 0.0005 { song.bpm = 121.0; }   // a host's tempo moves between the roll's two notes
            p.schedule(&song, now);
            for e in p.drain(now) { if e.is_on() { ons.push(e.msg[1]); } }
        }
        assert_eq!(ons, vec![60, 64], "tempo changed: {change}");
    }
}

#[test]
fn redo_by_cmd_y_marks_the_song_unsaved_at_once() {
    let mut a = App::new(Song::from_text(&format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows {}\nnote 0 60 80 6.25 0\n", rows())).unwrap());
    a.set_row(4);
    a.act_down(Key::X, Mods::default(), false, 0.0); a.act_up(Key::X);   // a note added
    assert!(a.files.dirty);
    tap(&mut a, Key::Z, cmd(), 0.1);
    assert!(!a.files.dirty, "undone: as it was");
    tap(&mut a, Key::Y, cmd(), 0.2);
    assert!(a.files.dirty, "redone: unsaved again, before any other key");
}

#[test]
fn a_paste_in_the_bars_view_goes_only_into_the_column_shown() {
    let r = rows();
    let s = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows {r}\nnote 0 60 80 6.25 0\nvoice\nrows {r}\nnote 0 64 80 6.25 0\n");
    let mut a = App::new(Song::from_text(&s).unwrap());
    // both columns' first row copied
    a.cur_v = 1; a.set_row(0);
    a.pat_anchor = Some((0, 0));
    tap(&mut a, Key::C, cmd(), 0.0);
    a.pat_anchor = None;
    // into the bars view, on column 0's row 8
    a.layout = Layout::Bars;
    a.cur_v = 0; a.set_row(8);
    tap(&mut a, Key::V, cmd(), 0.1);
    assert!(a.song.patterns[0][0].notes.contains_key(&(8 * TK)), "the column shown gets the paste");
    assert!(!a.song.patterns[0][1].notes.contains_key(&(8 * TK)), "the column off screen is left alone");
}
