//! The sessions page (pad L3, F+S): eight pages of eight, each with its songs and the place in each. Frames 274–277.

#[path = "scratch/mod.rs"] mod scratch;

use std::path::{Path, PathBuf};
use noteline_core::app::{Area, Focus, Layout, SessCol, AREAS};
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::sessions::{Book, PER_PAGE, SLOTS};
use noteline_core::{library, view, App, Canvas, Key, Mods};

struct User { app: App, now: f64, root: PathBuf }

impl User {
    fn new(lib: &str) -> User {
        let root = scratch::scratch(lib);
        for (n, s) in [("piano", Song::showcase()), ("metal", Song::metal_demo()), ("loop", Song::two_five_one())] { library::save(&root.join(format!("{n}.song")), &s).unwrap(); }
        User::on(&root)
    }
    /// The app started on a library that is there.
    fn on(root: &Path) -> User {
        let mut app = App::new(Song::drum_demo());
        app.set_library(root.to_path_buf());
        app.shell.sound_on = true;
        User { app, now: 1.0, root: root.to_path_buf() }
    }
    fn kb(&mut self, holds: &[Key], taps: &[Key]) {
        self.now += 0.1;
        for h in holds { self.app.key_down(*h, Mods::default(), false, self.now); }
        for t in taps { self.app.key_down(*t, Mods::default(), false, self.now); self.app.key_up(*t); }
        for h in holds.iter().rev() { self.app.key_up(*h); }
    }
    fn keys(&mut self, taps: &[Key]) { self.kb(&[], taps) }
    fn pad(&mut self, holds: &[Button], taps: &[Button]) {
        self.now += 0.1;
        for h in holds { self.app.pad_down(*h, self.now); }
        for t in taps { self.app.pad_down(*t, self.now); self.app.pad_up(*t, self.now); }
        for h in holds.iter().rev() { self.app.pad_up(*h, self.now); }
    }
    /// A song loaded from the files page.
    fn load(&mut self, name: &str) {
        self.app.go_to(Area::Files);
        let i = self.app.files.entries.iter().position(|e| e.name == name).unwrap_or_else(|| panic!("{name} not listed"));
        self.app.files.cur = 4 + i;
        self.keys(&[Key::D]);
    }
    /// Session `i` (of all 64) under the cursor of the page, opened.
    fn at(&mut self, i: usize) {
        if !self.app.sess.open { self.kb(&[Key::F], &[Key::S]); }
        assert!(self.app.sess.open);
        if self.app.sess.col == SessCol::Songs { self.keys(&[Key::J]); }
        while self.app.sess.page() < i / PER_PAGE { self.keys(&[Key::P]); }
        while self.app.sess.page() > i / PER_PAGE { self.keys(&[Key::U]); }
        while self.app.sess.slot < i { self.keys(&[Key::K]); }
        while self.app.sess.slot > i { self.keys(&[Key::L]); }
    }
    fn shot(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
    fn msg(&self) -> String { self.app.ms_msg.clone().map_or(String::new(), |m| m.1) }
}

/// Two uses of the app, each in its session: going from one to the other, and back, finds everything as it was left.
#[test]
fn each_session_comes_back_as_it_was_left() {
    let mut u = User::new("sess_back");
    // the piano: play mode, names and the score on, the cursor in bar 2, column 2
    u.load("piano");
    u.app.go_to(Area::Pattern);
    u.app.seq_cur = 1; u.app.last_slot = 1; u.app.cur_v = 1; u.app.set_row(3);
    u.app.score = true; u.app.names = true; u.app.signs = true; u.app.pre_beats = 3;
    u.at(0);
    u.keys(&[Key::D]);
    assert!(u.app.sess.open && u.app.sess.msg.contains("piano"), "{}", u.app.sess.msg);
    u.kb(&[Key::F], &[Key::S]);
    assert!(!u.app.sess.open, "F+S again closes it");
    let piano = u.app.song.to_text();
    // the loop: on the mixer, hold on, the RHY page's chain 10 along with it, other layout
    u.load("loop");
    u.app.go_to(Area::Pattern);
    u.app.score = false; u.app.names = false; u.app.signs = false; u.app.layout = Layout::Overview;
    u.app.toggle_hold(u.now); u.app.toggle_rhythm(u.now);
    u.app.go_to(Area::Rhythm);
    for _ in 0..9 { u.keys(&[Key::P]); }
    assert_eq!(u.app.rhythm.as_ref().unwrap().rhythm_cursor().0, 9);
    u.app.go_to(Area::Mixer);
    u.at(9);
    assert_eq!((u.app.sess.page(), u.app.sess.slot), (1, 9));
    u.keys(&[Key::D]);
    // back to the piano
    u.at(0);
    u.keys(&[Key::D]);
    assert!(!u.app.sess.open && u.msg() == "session piano", "{}", u.msg());
    assert_eq!((u.app.song.to_text(), u.app.files.name(), u.app.files.dirty), (piano, "piano".into(), false));
    assert_eq!((u.app.focus, u.app.view_slot(), u.app.cur_v, u.app.cur_s()), (Focus::Pattern, 1, 1, 3));
    assert_eq!((u.app.score, u.app.names && u.app.signs, u.app.pre_beats, u.app.player.hold, u.app.layout), (true, true, 3, false, Layout::Columns));
    assert!(!u.app.rhythm_save().unwrap().lines().starts_with("rhyon 1"));
    // and the loop
    u.at(9);
    u.keys(&[Key::D]);
    assert_eq!((u.app.files.name(), u.app.focus, u.app.player.hold, u.app.layout, u.app.score), ("loop".into(), Focus::Mixer, true, Layout::Overview, false));
    assert_eq!(u.app.rhythm.as_ref().unwrap().rhythm_cursor().0, 9);
    assert!(u.app.rhythm_save().unwrap().lines().starts_with("rhyon 1"));
    // the app quit and started again: the list is there, and it opens on the loop's session with nothing open yet
    u.app.sessions_keep();
    let mut v = User::on(&u.root);
    v.at(0);
    v.keys(&[Key::D]);
    assert_eq!((v.app.files.name(), v.app.view_slot(), v.app.cur_v), ("piano".into(), 1, 1));
}

/// Changes not saved to the song's file stay with the session: no question on the way out, all there on the way back,
/// the file untouched; loading the open song again goes back to the saved one.
#[test]
fn unsaved_changes_stay_with_the_session() {
    let mut u = User::new("sess_dirty");
    u.load("metal");
    u.app.go_to(Area::Pattern);
    u.at(3); u.keys(&[Key::D, Key::X]);
    let saved = std::fs::read_to_string(u.root.join("metal.song")).unwrap();
    u.keys(&[Key::K, Key::Digit(5), Key::K, Key::Digit(3)]);
    assert!(u.app.files.dirty);
    let mine = u.app.song.to_text();
    u.load("piano");                                           // no "unsaved changes" question: the session keeps them
    assert_eq!(u.app.files.name(), "piano");
    assert_eq!(std::fs::read_to_string(u.root.join("metal.song")).unwrap(), saved, "the file is as it was");
    u.load("metal");                                           // from the files page too: as it was left
    assert_eq!((u.app.song.to_text(), u.app.files.dirty, u.app.focus), (mine.clone(), true, Focus::Files));
    // again: the saved one, asked first
    u.load("metal");
    assert_eq!(u.app.song.to_text(), mine);
    u.keys(&[Key::D]);
    assert_eq!((u.app.song.to_text() == mine, u.app.files.dirty), (false, false));
    // no undo step takes the new song for an edit of the old one
    u.at(3); u.keys(&[Key::X]);
    assert_eq!(u.app.undo_len(), 0);
}

/// A song that is in no session with unsaved changes: asked before it is left, and a copy goes to autosaves.
#[test]
fn a_song_in_no_session_is_asked_for() {
    let mut u = User::new("sess_ask");
    u.load("loop"); u.at(0); u.keys(&[Key::D, Key::X]);
    u.load("metal");
    u.app.go_to(Area::Pattern);
    u.keys(&[Key::Digit(5)]);
    assert!(u.app.files.dirty);
    u.at(0);
    u.keys(&[Key::D]);
    assert!(u.app.sess.open && u.app.files.name() == "metal" && u.app.sess.msg.contains("unsaved changes in metal"), "{}", u.app.sess.msg);
    u.keys(&[Key::D]);
    assert!(!u.app.sess.open && u.app.files.name() == "loop");
    let copies: Vec<String> = std::fs::read_dir(u.root.join(library::AUTOSAVES)).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    assert!(copies.iter().any(|n| n.contains("replaced metal")), "{copies:?}");
}

/// A song is in one session; a session has several songs, and opens on the one it was left in.
#[test]
fn a_song_is_in_one_session_and_a_session_has_many() {
    let mut u = User::new("sess_many");
    for n in ["piano", "metal", "loop"] {
        u.load(n);
        u.app.go_to(Area::Pattern);
        u.at(5);
        if n == "piano" { u.keys(&[Key::D]); } else {          // → to its songs, ↓ to the "+"
            u.keys(&[Key::Semicolon]);
            assert_eq!(u.app.sess.col, SessCol::Songs);
            for _ in 0..3 { u.keys(&[Key::K]); }
            u.keys(&[Key::D]);
        }
        u.keys(&[Key::X]);
    }
    let names = |u: &User, i: usize| u.app.sess.book.slots[i].songs.iter().map(|h| h.name()).collect::<Vec<_>>();
    assert_eq!(names(&u, 5), ["piano", "metal", "loop"]);
    u.at(5); u.keys(&[Key::Semicolon]);
    assert_eq!((u.app.sess.song, u.app.sess_rows()), (2, 3), "on the open one; no + when it is in");
    u.keys(&[Key::L]);
    u.shot("274_sessions_songs");
    u.keys(&[Key::D]);
    assert_eq!(u.app.files.name(), "metal");
    u.load("loop"); u.load("metal");
    u.app.go_to(Area::Pattern);
    u.load("piano");
    // into another session: out of the first, asked first
    u.at(20); u.keys(&[Key::D, Key::D]);
    assert!(u.app.sess.msg.contains("moved here from page 1, session 6"), "{}", u.app.sess.msg);
    assert_eq!((names(&u, 5), names(&u, 20)), (vec!["metal".to_string(), "loop".into()], vec!["piano".to_string()]));
    // the session opens on the song it was left in
    u.at(5); u.keys(&[Key::D]);
    assert_eq!(u.app.files.name(), "metal");
    // taken out: the file stays; the session emptied: asked first
    u.at(5); u.keys(&[Key::Semicolon, Key::L, Key::L]); u.kb(&[Key::X], &[Key::D]);
    assert!(u.app.sess.open, "X used with D doesn't close it");
    assert_eq!(names(&u, 5), ["loop"]);
    assert!(u.root.join("metal.song").exists());
    u.keys(&[Key::J, Key::Backspace]);
    assert_eq!(names(&u, 5), ["loop"], "asked first: {}", u.app.sess.msg);
    u.keys(&[Key::Backspace]);
    assert!(names(&u, 5).is_empty() && u.root.join("loop.song").exists());
    // what is on disk is what the page shows, one state a song left
    assert!(Book::load(&u.root).unwrap() == u.app.sess.book);
    assert_eq!(std::fs::read_dir(u.root.join(".sessions")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".state")).count(), 1);
}

/// The open song leaves its session only when D is pressed again: one D too many on "+" (or on an empty session) takes
/// nothing away (a Bach prelude went to the scales' session that way, 2026-12-19).
#[test]
fn a_song_is_asked_for_before_it_leaves_its_session() {
    let mut u = User::new("sess_ask_move");
    u.load("metal"); u.at(8); u.keys(&[Key::D, Key::X]);
    u.load("piano"); u.at(0); u.keys(&[Key::D]);
    assert!(u.app.sess.msg.contains("is in this session"), "in none before: not asked ({})", u.app.sess.msg);
    let disk = |u: &User| { let b = Book::load(&u.root).unwrap(); [0, 8, 9].map(|i| b.slots[i].songs.iter().map(|h| h.name()).collect::<Vec<_>>()) };
    let before = [vec!["piano".to_string()], vec!["metal".into()], vec![]];
    // "+" under the other session's song: told where it is, nothing moved
    u.at(8); u.keys(&[Key::Semicolon, Key::K, Key::D]);
    assert!(u.app.sess.msg.starts_with("piano is in piano (page 1, session 1)") && u.app.sess.msg.contains("again to move it here"), "{}", u.app.sess.msg);
    u.shot("279_sessions_move");
    assert_eq!(disk(&u), before);
    // going elsewhere takes the question back: an empty session asks afresh
    u.keys(&[Key::J, Key::K, Key::D]);
    assert_eq!((u.app.sess.slot, disk(&u)), (9, before.clone()), "{}", u.app.sess.msg);
    // left there: the song opens from its own session, as before
    u.keys(&[Key::X]);
    u.at(8); u.keys(&[Key::D]);
    u.at(0); u.keys(&[Key::D]);
    assert_eq!(u.app.files.name(), "piano");
    // asked twice: it moves; the controller's buttons the same
    u.at(9); u.keys(&[Key::D, Key::D]);
    assert!(u.app.sess.msg.contains("moved here from page 1, session 1"), "{}", u.app.sess.msg);
    assert_eq!(disk(&u), [vec![], vec!["metal".to_string()], vec!["piano".into()]]);
    u.at(8); u.keys(&[Key::Semicolon, Key::K]); u.pad(&[], &[Button::A]);
    assert!(u.app.sess.msg.contains("A again to move it here"), "{}", u.app.sess.msg);
    u.pad(&[], &[Button::A]);
    assert_eq!(disk(&u), [vec![], vec!["metal".to_string(), "piano".into()], vec![]]);
}

/// Names (pages and sessions), sessions moved, a song never saved kept under a file of its own; the files page's renames and the
/// trash followed; a song whose file is gone written again.
#[test]
fn names_moves_and_files() {
    let mut u = User::new("sess_names");
    // a song never saved: it gets a file
    assert!(u.app.files.file.is_none());
    u.at(0); u.keys(&[Key::D]);
    assert_eq!((u.app.files.name(), u.app.sess.book.slots[0].shown()), ("song 1".into(), "song 1".into()));
    // D + arrows: its name, letter by letter; the page's too
    u.kb(&[Key::D], &[Key::L, Key::L]);
    assert_eq!(u.app.sess.book.slots[0].name, "uong 1");
    u.keys(&[Key::J]);
    assert_eq!(u.app.sess.col, SessCol::Pages);
    u.app.key_down(Key::D, Mods::default(), false, u.now);
    for k in [Key::L, Key::L, Key::Semicolon, Key::L] { u.keys(&[k]); }
    u.shot("275_sessions_naming");
    u.app.key_up(Key::D);
    assert_eq!(u.app.sess.book.pages[0], "ba");
    assert!(u.app.sess.open);
    // V + ↑↓: it moves, on into the next page
    u.keys(&[Key::Semicolon]);
    u.kb(&[Key::V], &[Key::K; 8]);
    assert_eq!((u.app.sess.slot, u.app.sess.page(), u.app.sess.book.slots[8].name.as_str(), u.app.sess.book.slots[0].is_empty()), (8, 1, "uong 1", true));
    u.keys(&[Key::Escape]);
    // renamed on the files page: still in its session
    u.app.go_to(Area::Files);
    u.kb(&[Key::D], &[Key::L]);
    assert_eq!(u.app.files.name(), "tong 1");
    u.load("metal");
    u.at(8); u.keys(&[Key::D]);
    assert_eq!(u.app.files.name(), "tong 1");
    // its file gone (the Finder): written again from the session
    u.load("metal");
    std::fs::remove_file(u.root.join("tong 1.song")).unwrap();
    u.at(8); u.keys(&[Key::D]);
    assert!(u.root.join("tong 1.song").exists() && u.msg().contains("written again"), "{}", u.msg());
    assert_eq!((u.app.files.name(), u.app.files.dirty), ("tong 1".into(), false));
    // trashed on the files page: out of the session
    u.app.go_to(Area::Files);
    u.kb(&[Key::X], &[Key::D]);
    u.at(8);
    assert!(u.app.sess.book.slots[8].is_empty());
}

/// The pad: L3 opens and closes it, A goes there, B back, the left stick turns the pages; undo is RB + L3 now; on the RHY
/// page and over the help too; nothing it is given reaches the song.
#[test]
fn the_pad_opens_it() {
    use Button::*;
    let mut u = User::new("sess_pad");
    u.load("piano");
    u.app.go_to(Area::Pattern);
    let fresh = u.app.song.to_text();
    u.pad(&[], &[L3]);
    assert!(u.app.sess.open);
    u.pad(&[], &[LRight, LRight, Down, LDown]);
    assert_eq!(u.app.sess.slot, 18);
    u.pad(&[], &[A]);
    assert_eq!(u.app.sess.book.slots[18].shown(), "piano");
    u.pad(&[A], &[Up]);
    assert_eq!(u.app.sess.book.slots[18].name, "qiano");
    u.shot("276_sessions_pad");
    u.pad(&[], &[X, Y, RT, Share, RUp, RLeft, LB, LT]);       // LT as A: the song open is this one, back to it
    assert!(!u.app.sess.open);
    u.pad(&[], &[L3, B]);
    assert!(!u.app.sess.open && u.app.song.to_text() == fresh && u.app.song.tracks.iter().all(|t| !t.mute && !t.solo));
    // undo, redo
    u.pad(&[], &[Down, A]);
    let added = u.app.song.to_text();
    assert_ne!(added, fresh);
    u.pad(&[RB], &[L3]);
    assert!(u.app.song.to_text() == fresh && !u.app.sess.open && u.app.layout == Layout::Columns);
    u.pad(&[View], &[L3]);
    assert!(u.app.song.to_text() == added && !u.app.sess.open);
    // from RHY and from the help
    u.app.go_to(Area::Rhythm);
    u.pad(&[], &[L3]);
    assert!(u.app.sess.open);
    u.pad(&[], &[Up, Down]);
    u.shot("277_sessions_over_rhy");
    u.pad(&[], &[L3]);
    assert!(!u.app.sess.open && u.app.focus == Focus::Rhythm);
    u.pad(&[], &[View, L3]);
    assert!(u.app.sess.open && !u.app.help.open);
    // LB + D-pad: a step on the page map, as ever
    u.pad(&[LB], &[Right]);
    assert!(!u.app.sess.open && u.app.focus != Focus::Rhythm);
    // Space plays on under it
    u.pad(&[], &[L3, Menu]);
    assert!(u.app.sess.open && u.app.player.playing);
}

/// Another copy of the app (the plugin) kept the song since: what it had unsaved goes to autosaves before it is written over.
#[test]
fn two_copies_of_the_app_lose_nothing() {
    let mut a = User::new("sess_two");
    a.load("metal"); a.app.go_to(Area::Pattern); a.at(0); a.keys(&[Key::D, Key::X]);
    let mut b = User::on(&a.root);
    b.at(0); b.keys(&[Key::D]);
    b.keys(&[Key::Digit(5)]);
    let theirs = b.app.song.to_text();
    assert!(b.app.files.dirty);
    b.app.sessions_keep();
    // (kept in another second, as it would be)
    let list = a.root.join(".sessions/list");
    let mut book = Book::load(&a.root).unwrap();
    book.slots[0].songs[0].when += 5;
    std::fs::write(&list, book.to_text()).unwrap();
    a.app.sessions_keep();
    let dir = a.root.join(library::AUTOSAVES);
    assert!(std::fs::read_dir(dir).unwrap().flatten().any(|e| std::fs::read_to_string(e.path()).unwrap() == theirs));
    // a list that can't be read is never written over
    std::fs::write(&list, [0xff, 0xfe, 0x00]).unwrap();
    a.load("piano"); a.kb(&[Key::F], &[Key::S]); a.keys(&[Key::K, Key::D]);
    assert!(a.app.sess.msg.contains("can't read"), "{}", a.app.sess.msg);
    assert_eq!(std::fs::read(&list).unwrap(), [0xff, 0xfe, 0x00]);
}

/// Song text that isn't the app's: broken lines skipped, a song in two sessions only in the first, round trip.
#[test]
fn the_list_reads_back() {
    let t = "tracker-sessions 1\nnext 3\npage 0 piano\npage 9 no\nname 2 my  ewi\nlast 2 7\nsong 2 7 100 92.5 3 1 a b/c d.song\nsong 3 8 0 x y z a b/c d.song\nsong 3 7 0 100 0 0 other.song\nsong 99 1 1 1 1 1 x\nsong 4\nsong 5 9 1 NaN 0 0 n.song\njunk\n";
    let b = Book::from_text(t);
    assert_eq!((b.pages[0].as_str(), b.slots[2].name.as_str(), b.slots[2].songs[0].path.to_str().unwrap()), ("piano", "my  ewi", "a b/c d.song"));
    assert!(b.slots[3].is_empty() && b.slots[4].is_empty() && b.slots[5].songs[0].bpm == 120.0);
    assert_eq!(Book::from_text(&b.to_text()), b);
    let mut b = b;
    assert_eq!(b.put(0, Path::new("new.song")), 10, "an id never used");
}

/// Random keys and buttons with the page in play: the list on disk is whole, a song is in one session, and what was left is found.
#[test]
fn random_keys_keep_the_sessions_whole() {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    for seed in 0..env("SEEDS", 12) {
        let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut rnd = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n };
        let mut u = User::new(&format!("sess_fuzz_{}", seed % 4));
        let keys = [Key::J, Key::K, Key::L, Key::Semicolon, Key::U, Key::P, Key::I, Key::O, Key::D, Key::D, Key::D, Key::X, Key::V, Key::F, Key::S, Key::A, Key::G, Key::Backspace, Key::Escape, Key::Digit(3), Key::Space, Key::Slash, Key::M, Key::N];
        let pads = Button::ALL;
        let (mut kd, mut pd): (Vec<Key>, Vec<Button>) = (vec![], vec![]);
        for _ in 0..env("LEN", 250) {
            u.now += 0.05;
            match rnd(12) {
                0..=5 => { let k = keys[rnd(keys.len() as u64) as usize]; u.app.key_down(k, Mods::default(), rnd(8) == 0, u.now); if rnd(4) == 0 { kd.push(k) } else { u.app.key_up(k) } }
                6..=7 => { let b = pads[rnd(pads.len() as u64) as usize]; u.app.pad_down(b, u.now); if rnd(4) == 0 { pd.push(b) } else { u.app.pad_up(b, u.now) } }
                8 => { for k in kd.drain(..) { u.app.key_up(k); } for b in pd.drain(..) { u.app.pad_up(b, u.now); } }
                9 => if !u.app.sess.open { u.app.toggle_sessions(u.now) },
                10 => { u.app.go_to(AREAS[rnd(AREAS.len() as u64) as usize]); }
                _ => { let mut c = Canvas::new(view::W, view::H, 0.5); u.app.update(u.now); view::draw(&mut c, &u.app, u.now); }
            }
            let b = Book::load(&u.root).unwrap();
            let mut paths: Vec<_> = b.slots.iter().flat_map(|s| s.songs.iter().map(|h| h.path.clone())).collect();
            let n = paths.len();
            paths.sort(); paths.dedup();
            assert_eq!(paths.len(), n, "seed {seed}: a song in two sessions");
            assert!(u.app.sess.slot < SLOTS, "seed {seed}");
            for h in b.slots.iter().flat_map(|s| &s.songs) { assert!(Book::read_state(&u.root, h.id).is_some(), "seed {seed}: {} has no state", h.name()); }
        }
        for k in kd { u.app.key_up(k); } for b in pd { u.app.pad_up(b, u.now); }
        u.app.pad_release_all();
        // every song kept is still reachable, as its list says
        let b = Book::load(&u.root).unwrap();
        if u.app.sess.open { u.app.toggle_sessions(u.now); }
        for h in b.slots.iter().flat_map(|s| &s.songs) {
            let mut v = User::on(&u.root);
            let i = b.by_id(h.id).unwrap().0;
            v.app.toggle_sessions(v.now);
            v.app.sess.slot = i; v.app.sess.col = SessCol::Songs; v.app.sess.song = b.by_id(h.id).unwrap().1;
            v.keys(&[Key::D]);
            assert_eq!((v.app.files.name(), v.app.view_slot()), (h.name(), h.slot), "seed {seed}: {}", v.app.sess.msg);
        }
    }
}
