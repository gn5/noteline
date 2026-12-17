//! The song's rules hold however it changes: every change ends in one pass (`App::settle`), and a song read from text
//! is put under the same rules (`Song::settle_rows`).

use noteline_core::model::*;

#[test]
fn a_follower_read_from_text_takes_its_leaders_rows() {
    let r: Vec<String> = (0..16).map(|i| i.to_string()).collect();
    // column 2 is chained to column 1 over beat 1, but its rows there were written as a triplet
    let text = format!("tracker 1\n{TK_LINE}\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1\npattern\nvoice\nrows {all}\nnote 0 60 80 10 0\nvoice\nrows 0 1.3333333333333333 2.6666666666666665 {rest}\nsplit 0 4 3\nlink 0 4\nnote 1.3333333333333333 64 80 10 0\n",
        all = r.join(" "), rest = r[4..].join(" "));
    let s = Song::from_text(&text).unwrap();
    let (a, b) = (&s.patterns[0][0], &s.patterns[0][1]);
    assert_eq!(a.rows, b.rows, "the leader's rows");
    assert!(b.splits.is_empty());
    assert_eq!(b.notes.keys().copied().collect::<Vec<_>>(), vec![TK], "its note on the nearest of them");
    assert_eq!(Song::from_text(&s.to_text()).unwrap(), s);
}

#[test]
fn a_chain_to_a_cc_column_goes() {
    let mut s = Song::showcase();
    s.tracks[1].kind = TrackKind::Cc(74);
    s.patterns[0][1].links = vec![(0, key(4.0))];
    s.settle_rows();
    assert!(s.patterns[0][1].links.is_empty());
}

/// The cursor sits on a time: rows that change under it (new ticks a beat, a shorter bar, a division of another beat)
/// leave it on its time, not on its row number.
#[test]
fn the_cursor_stays_on_its_time_when_rows_change_under_it() {
    use noteline_core::app::{App, Area, Mods};
    use noteline_core::input::Act;
    let mut a = App::new(Song::metal_demo());
    a.go_to(Area::Pattern);
    a.cur_v = 0;
    a.set_row(8);                                        // beat 3
    assert_eq!(a.row_time(), key(8.0));
    a.set_ticks(2);                                      // 8ths: beat 3 is row 4 now
    assert_eq!((a.row_time(), a.cur_s()), (key(8.0), 4));
    a.set_ticks(4);
    assert_eq!((a.row_time(), a.cur_s()), (key(8.0), 8));
    // three rows over beat 1, made from beat 1: the cursor goes back to beat 3 by time
    let t = a.row_time();
    a.set_row(0);
    for _ in 0..3 { a.act_down(Act::Down, Mods { shift: true, ..Mods::default() }, false, 1.0); a.act_up(Act::Down); }
    a.act_down(Act::Divide, Mods::default(), false, 1.0);
    a.act_down(Act::Num(3), Mods::default(), false, 1.0); a.act_up(Act::Num(3));
    a.act_up(Act::Divide);
    assert_eq!(a.voice(0).rows.iter().filter(|r| **r < key(4.0)).count(), 3, "three rows in beat 1");
    a.cur_t = t;
    assert_eq!((a.row_time(), a.cur_s()), (key(8.0), 7), "beat 3 is row 7 now");
    // a bar of 2 beats: beat 3 is gone, the cursor on the last row
    a.set_meter(2);
    assert_eq!(a.cur_s(), a.voice(0).rows.len() - 1);
}
