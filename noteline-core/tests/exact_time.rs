//! Times are exact (`Tk`, 63000 a 16th): every tick setting, tuplets and tuplets inside tuplets land on whole numbers,
//! song text keeps them exactly, and text from before (times kept to 1/10000 of a 16th) loads onto its rows.

use noteline_core::model::*;

#[test]
fn nested_tuplets_round_trip_exactly() {
    for ticks in 1..=9 {
        let mut s = Song::showcase();
        s.set_ticks(ticks, false);
        for v in s.patterns.iter_mut().flatten() {
            for n in [5, 3, 7] { let (a, b) = (v.rows[1], v.rows[2]); v.divide(a, b, n); }
        }
        let back = Song::from_text(&s.to_text()).unwrap();
        assert_eq!(back, s, "{ticks} ticks a beat");
    }
}

#[test]
fn every_tick_setting_and_tuplet_up_to_ten_is_whole() {
    for ticks in 1..=9 { assert_eq!((4 * TK) % ticks, 0, "{ticks} ticks a beat"); }
    for n in 1..=10 { assert_eq!(TK % n, 0, "{n} over a 16th"); }
    assert_eq!(WHOLE % 100, 0, "1 % of a whole note");
}

#[test]
fn old_text_with_four_decimals_lands_on_its_rows() {
    // 7 ticks a beat: the old build wrote 4/7 as 0.5714, 8/7 as 1.1429
    let rows: Vec<String> = (0..28).map(|i| format!("{}", (i as f64 * 4.0 / 7.0 * 10000.0).round() / 10000.0)).collect();
    let text = format!("tracker 1\nbpm 120\nmeter 4 7\nloop -\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows {}\nnote 1.1429 60 80 10 0\nnote 2.8571 62 80 10 0\nlink 0.5714 2.8571\n", rows.join(" "));
    let s = Song::from_text(&text).unwrap();
    let v = &s.patterns[0][0];
    let g = 4 * TK / 7;
    assert!(v.rows.iter().all(|r| r % g == 0), "rows on the ticks: {:?}", v.rows);
    assert_eq!(v.notes.keys().copied().collect::<Vec<_>>(), vec![2 * g, 5 * g]);
    assert_eq!(v.links, vec![(g, 5 * g)]);
    // written again, it is new text: exact from then on
    assert!(s.to_text().lines().any(|l| l == TK_LINE));
    assert_eq!(Song::from_text(&s.to_text()).unwrap(), s);
}
