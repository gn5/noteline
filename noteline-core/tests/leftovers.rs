//! What bug hunt 14 left (2026-12-28): the last run's undo steps are read only when undo comes to them, and a big folder
//! shows at once, its songs' details coming in after. (The end lock: lock_ring.rs.)
use noteline_core::app::{Area, Key, Mods};
use noteline_core::library::{self, EntryKind};
use noteline_core::model::*;
use noteline_core::App;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
mod scratch;

/// A song edited `n` times (an undo step each), its session and its steps as the shell keeps them.
fn edited(n: usize) -> (App, String, HashMap<u64, String>) {
    let mut a = App::new(Song::demo());
    for i in 0..n { let t = i as f64; a.act_down(Key::X, Mods::default(), false, t); let k = if i % 7 < 2 { Key::Up } else { Key::Left }; a.act_down(k, Mods::default(), false, t + 0.1); a.act_up(k); a.act_up(Key::X); }
    assert_eq!(a.undo_len(), n);
    for _ in 0..3 { a.undo(); }
    let (u, r) = a.history_ids();
    let steps = u.iter().chain(&r).map(|i| (*i, a.history_text(*i).unwrap())).collect();
    let t = a.session_text();
    (a, t, steps)
}
/// Opened again, and which steps were read since.
fn reopened(text: &str, steps: HashMap<u64, String>) -> (App, Arc<Mutex<Vec<u64>>>) {
    let read = Arc::new(Mutex::new(vec![]));
    let (mut b, r, there) = (App::new(Song::demo()), read.clone(), steps.keys().copied().collect::<Vec<_>>());
    assert!(b.restore_session_later(text, 1.0, &|i| there.contains(&i), Box::new(move |i| { r.lock().unwrap().push(i); steps.get(&i).cloned() })));
    (b, read)
}

#[test]
fn undo_steps_of_the_last_run_are_read_when_undo_comes_to_them() {
    let (mut a, text, steps) = edited(12);
    let (mut b, read) = reopened(&text, steps);
    assert!(read.lock().unwrap().is_empty(), "none before the window opens");
    assert_eq!((b.history_ids(), b.session_text()), (a.history_ids(), text));
    // all the way back, then forward: the same songs as in the run that made them
    let mut n = 0;
    while a.can_undo() { a.undo(); b.undo(); n += 1; assert_eq!((&b.song, b.cur_s()), (&a.song, a.cur_s())); assert_eq!(read.lock().unwrap().len(), n); }
    assert!(n == 9 && !b.can_undo());
    while a.can_redo() { a.redo(); b.redo(); assert_eq!(b.song, a.song); }
    assert!(!b.can_redo());
    assert_eq!(read.lock().unwrap().len(), 12, "each once");
}

#[test]
fn a_step_that_cant_be_read_any_more_ends_undo_there_and_says_so() {
    let (_, text, mut steps) = edited(12);
    let mut ids: Vec<u64> = steps.keys().copied().collect();
    ids.sort();
    steps.insert(ids[5], "cut short".into());                  // (the undo steps are the nine oldest)
    let (mut b, _) = reopened(&text, steps);
    for _ in 0..3 { b.undo(); }
    let song = b.song.clone();
    b.undo();
    assert!(b.song == song && !b.can_undo(), "nothing half done, and it stops there");
    assert!(b.ms_msg.as_ref().is_some_and(|m| m.1.contains("can't be read")));
    b.redo();
    assert!(b.song != song, "redo still works");
}

#[test]
fn a_big_folder_shows_at_once_and_fills_in() {
    let dir = scratch::scratch("leftovers_big");
    let text = Song::demo().to_text();
    let n = 3 + 400_000 / text.len().max(4000);
    for i in 0..n { std::fs::write(dir.join(format!("song {i}.song")), &text).unwrap(); }
    std::fs::write(dir.join(format!("song {n}.song")), "no song").unwrap();
    let mut a = App::new(Song::demo());
    a.set_library(dir.clone());
    a.files.sort = library::Sort::Name;
    a.go_to(Area::Files);
    let songs = |a: &App| a.files.entries.iter().filter(|e| e.kind == EntryKind::Song).cloned().collect::<Vec<_>>();
    let first = songs(&a);
    assert_eq!(first.len(), n + 1, "every name at once");
    assert!(first[0].info.is_some() && !first[n].read, "the first ones read, the last not yet");
    // the frames that go by bring the rest, and ask to be drawn
    let (mut drawn, t0) = (false, std::time::Instant::now());
    while songs(&a).iter().any(|e| !e.read) {
        assert!(t0.elapsed().as_secs() < 20, "never all read");
        std::thread::sleep(std::time::Duration::from_millis(2));
        assert!(!a.pad_tick(1.0), "not an edit");
        drawn |= a.frame_due(1.0, 0.016);
    }
    assert!(drawn);
    let now = songs(&a);
    assert!(now[..n].iter().all(|e| e.info.is_some()) && now[n].info.is_none());
    // another visit reads none of them
    a.go_to(Area::Pattern); a.go_to(Area::Files);
    assert!(songs(&a).iter().all(|e| e.read));
}
