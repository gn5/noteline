//! The design follow-ups of bug hunt 7 (2026-11-26): what the player keeps by column follows a column moved while it plays,
//! a key that finds nothing to change leaves the pattern shared (no copy), tonality read the same everywhere.
use noteline_core::app::{Focus, TrkField};
use noteline_core::model::*;
use noteline_core::player::PlayMode;
use noteline_core::{Act, App, Key, Mods};

fn rows() -> String { (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ") }
fn press(a: &mut App, k: impl Into<Act> + Copy) { a.act_down(k, Mods::default(), false, 0.0); }
fn lift(a: &mut App, k: impl Into<Act> + Copy) { a.act_up(k); }

/// Column 0 goes into G major in slot 0 (a key fx); slot 1 has a C in column 0 (heard as G) and an E in column 1.
fn song() -> Song {
    let r = rows();
    Song::from_text(&format!("tracker 1\nbpm 120\nloop -\nseq 0 1\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows {r}\nnote 0 60 80 6.25 0 T {}\nvoice\nrows {r}\n\
        pattern\nvoice\nrows {r}\nnote 0 60 80 6.25 0\nvoice\nrows {r}\nnote 0 64 80 6.25 0\n", ton_val(7, 0))).unwrap()
}

#[test]
fn a_column_moved_while_playing_keeps_its_key_in_the_bar_already_made() {
    for moved in [false, true] {
        let mut a = App::new(song());
        a.play_mode = PlayMode::BarStart;
        a.toggle_play(0.0);
        let (mut now, mut ons) = (0.0f64, vec![]);
        while now < 3.0 {
            now += 0.001;
            if moved && (now - 1.9).abs() < 0.0005 {
                // the next bar (slot 1) is made by now: column 0 moves right on the tracks page
                a.focus = Focus::Tracks; a.trk.cur = 0; a.trk.field = TrkField::Ch;
                press(&mut a, Act::MoveCol); press(&mut a, Key::Down); lift(&mut a, Key::Down); lift(&mut a, Act::MoveCol);
                assert_eq!(a.song.tracks[1].ch, 0, "moved");
            }
            a.update(now);
            for e in a.player.drain(now) { if e.is_on() { ons.push(e.msg[1]); } }
        }
        let mut slot1: Vec<u8> = ons[1..].to_vec();
        slot1.sort();
        assert_eq!(ons[0], 67, "slot 0: G");
        assert_eq!(slot1, vec![64, 67], "slot 1, moved {moved}: the C still heard as G, the E as E");
    }
}

#[test]
fn a_key_that_finds_nothing_leaves_the_pattern_shared() {
    let mut a = App::new(song());
    let before = a.song.patterns[0].clone();
    for sel in [false, true] {
        // an empty row, then a selection of empty rows (column 1 of pattern 0 has nothing)
        a.cur_v = 1; a.set_row(8);
        a.pat_anchor = sel.then_some((1, 4));
        for k in [Act::Velocity, Act::Length, Act::Nudge] {
            press(&mut a, k); press(&mut a, Key::Right); lift(&mut a, Key::Right); lift(&mut a, k);
        }
        press(&mut a, Act::Accidental); lift(&mut a, Act::Accidental);
    }
    a.pat_anchor = None; a.cur_v = 0;
    assert!(a.song.patterns[0].same(&before), "nothing changed: no copy");
    a.set_row(0);
    press(&mut a, Act::Velocity); press(&mut a, Key::Right); lift(&mut a, Key::Right); lift(&mut a, Act::Velocity);
    assert!(!a.song.patterns[0].same(&before), "a note changed: its own copy");
}

#[test]
fn tonality_is_the_same_wherever_it_is_read() {
    let a = App::new(song());
    assert_eq!(a.song.tonality_at(0, 0, 0), (7, 0), "from the key fx's own row");
    assert_eq!(a.song.tonality_entering(1, 0), (7, 0), "carried into the next slot");
    assert_eq!(a.song.tonality_at(1, 1, 0), (0, 0), "the other column keeps its own");
    assert_eq!(a.track_at(0, 3).root, 7);
}
