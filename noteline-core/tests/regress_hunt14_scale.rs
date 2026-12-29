//! Bug hunt 14, what gets slow with size (area `scale`). No absolute times: each checks how a cost grows, or counts.
use noteline_core::model::*;
use noteline_core::{app::Area, App};
use std::time::Instant;
#[path = "scratch/mod.rs"]
mod scratch;

/// `cols` columns, `pats` patterns, `slots` slots, a note every `every` 16ths.
fn song(cols: usize, pats: usize, slots: usize, every: usize) -> Song {
    let mut s = format!("tracker 1\n{TK_LINE}\nbpm 120\nloop -\nseq");
    for i in 0..slots { s += &format!(" {}", i % pats); }
    s += "\n";
    for c in 0..cols { s += &format!("track 0 0 {}\n", c % 16); }
    for _ in 0..pats { s += "pattern\n"; for c in 0..cols {
        s += "voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";
        for t in (0..16).step_by(every) { s += &format!("note {t} {} 80 6.25 0\n", 48 + (c + t) % 24); }
    } }
    Song::from_text(&s).unwrap()
}
/// The least of several runs, in seconds.
fn best(n: usize, mut f: impl FnMut()) -> f64 { (0..n).map(|_| { let t = Instant::now(); f(); t.elapsed().as_secs_f64() }).fold(f64::MAX, f64::min) }

/// The staves (the PLAY line's STAFF box, worked out again at every edit even with the score hidden) grow with the song, not
/// with its square: each note's root walked every slot before it.
#[test]
fn the_staves_cost_a_slot_the_same_in_a_long_song() {
    let plan = |s: &Song| best(5, || { noteline_core::score::Score::plan_of(s, true); });
    let (short, long) = (song(4, 50, 100, 2), song(4, 50, 800, 2));
    let (a, b) = (plan(&short), plan(&long));
    assert!(b < a * 24.0, "8 times the slots cost {:.0} times as much ({:.2} -> {:.2} ms)", b / a, a * 1e3, b * 1e3);
}

/// The files page reads each song once: sorting (or coming back to the page) asks the disk only for what changed since. A song
/// that can't be read any more, unchanged by its date and size, keeps the line it had.
#[cfg(unix)]
#[test]
fn the_files_page_reads_a_song_once() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch::scratch("h14_files");
    let p = dir.join("one.song");
    noteline_core::library::save(&p, &song(2, 2, 4, 4)).unwrap();
    let mut a = App::new(Song::demo());
    a.set_library(dir);
    a.go_to(Area::Files);
    let info = |a: &App| a.files.entries.iter().find(|e| e.name == "one").unwrap().info.is_some();
    assert!(info(&a));
    let mode = |m: u32| std::fs::set_permissions(&p, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o000);
    a.files.refresh();
    let kept = info(&a);
    mode(0o644);
    assert!(kept, "every song read and parsed again");
}
