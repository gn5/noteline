//! Bug hunt 12 (2026-12-16): the sessions, the crossfade, the RHY pages, cue and hold. Each test is a bug that was there.

#[path = "scratch/mod.rs"] mod scratch;

use std::path::{Path, PathBuf};
use noteline_core::app::Area;
use noteline_core::input::Act;
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::sessions::Book;
use noteline_core::{library, App, Key, Mods};

struct User { app: App, now: f64, root: PathBuf }
impl User {
    fn new(lib: &str) -> User {
        let root = scratch::scratch(lib);
        for (n, s) in [("piano", Song::showcase()), ("metal", Song::metal_demo())] { library::save(&root.join(format!("{n}.song")), &s).unwrap(); }
        User::on(&root)
    }
    fn on(root: &Path) -> User {
        let mut app = App::new(Song::drum_demo());
        app.set_library(root.to_path_buf());
        app.shell.sound_on = true;
        User { app, now: 1.0, root: root.to_path_buf() }
    }
    fn down(&mut self, k: Key) { self.now += 0.1; self.app.key_down(k, Mods::default(), false, self.now); }
    fn up(&mut self, k: Key) { self.now += 0.1; self.app.key_up(k); }
    fn tap(&mut self, k: Key) { self.down(k); self.up(k); }
    fn sessions(&mut self) { self.down(Key::F); self.tap(Key::S); self.up(Key::F); }
    fn files(&mut self, row: usize) { self.app.go_to(Area::Files); self.app.files.cur = row; self.tap(Key::D); }
    fn load(&mut self, name: &str) {
        self.app.go_to(Area::Files);
        let i = self.app.files.entries.iter().position(|e| e.name == name).unwrap_or_else(|| panic!("{name} not listed"));
        self.files(4 + i);
    }
    /// The open song into session `i`.
    fn keep_in(&mut self, i: usize) { self.sessions(); self.app.sess.slot = i; self.tap(Key::D); assert_eq!(self.app.sess_here().map(|h| h.0), Some(i)); self.app.toggle_sessions(self.now); }
    fn enter(&mut self, i: usize) { self.sessions(); self.app.sess.slot = i; self.tap(Key::D); assert!(!self.app.sess.open, "{}", self.app.sess.msg); }
    /// A change to the song: the tempo.
    fn bpm(&mut self, b: f64) { self.app.song.bpm = b; self.app.go_to(Area::Pattern); self.tap(Key::K); assert!(self.app.files.dirty); }
    fn book(&self) -> Book { Book::load(&self.root).unwrap() }
}

/// Edit or velocity held while the sessions opened, let go over them: they stayed down for the app after.
#[test]
fn keys_held_over_the_sessions_come_up() {
    let mut u = User::new("hunt12_held");
    for (k, a) in [(Key::D, Act::Edit), (Key::X, Act::Velocity)] {
        u.app.go_to(Area::Pattern);
        u.down(k);
        u.sessions();
        assert!(u.app.sess.open);
        u.up(k);
        u.tap(Key::Escape);
        assert!(!u.app.sess.open && !u.app.is_held(a), "{a:?} stuck");
    }
    u.app.pad_down(Button::B, 20.0);
    u.app.pad_down(Button::L3, 20.1); u.app.pad_up(Button::L3, 20.2);
    assert!(u.app.sess.open);
    u.app.pad_up(Button::B, 20.3);
    u.app.pad_down(Button::L3, 20.4); u.app.pad_up(Button::L3, 20.5);
    assert!(!u.app.sess.open && !u.app.is_held(Act::Velocity));
}

/// Play mode: its key held while the sessions open is forgotten when it goes up (it played nothing any more).
#[test]
fn a_play_mode_key_held_over_the_sessions_comes_up() {
    let mut u = User::new("hunt12_perf");
    u.app.go_to(Area::Pattern);
    u.tap(Key::H);
    u.down(Key::D);
    u.sessions(); u.up(Key::D); u.tap(Key::Escape);
    let at = |a: &App| (a.seq_cur, a.row_time());
    let was = at(&u.app);
    u.tap(Key::D);
    assert_ne!(at(&u.app), was, "edit plays and goes on again");
}

/// The window loses the keyboard (or the controller goes) with edit down on a session: nothing is entered.
#[test]
fn losing_the_keyboard_enters_no_session() {
    let mut u = User::new("hunt12_blur");
    u.load("piano"); u.keep_in(0);
    u.load("metal"); u.keep_in(1);
    u.sessions(); u.app.sess.slot = 0;
    u.down(Key::D);
    u.app.release_keys(&[Key::D]);
    assert!(u.app.sess.open && u.app.files.name() == "metal");
    u.app.pad_down(Button::A, 30.0);
    u.app.pad_release_all();
    assert!(u.app.sess.open && u.app.files.name() == "metal");
    u.down(Key::X);
    u.app.release_keys(&[Key::X]);
    assert!(u.app.sess.open, "nor closed");
}

/// Left with changes, come back, saved, then the app was killed: the changes it was left with before came back over the newer file.
#[test]
fn a_saved_song_is_not_taken_back_to_older_changes() {
    let mut u = User::new("hunt12_saved");
    u.load("piano"); u.keep_in(0);
    u.load("metal"); u.keep_in(1);
    u.enter(0); u.bpm(90.0);
    u.enter(1); u.enter(0);
    assert_eq!(u.app.song.bpm, 90.0);
    u.bpm(77.0);
    u.app.file_save(false);
    let mut v = User::on(&u.root);                              // (killed: nothing kept on the way out)
    v.enter(0);
    assert!(v.app.song.bpm == 77.0 && !v.app.files.dirty, "{}", v.app.song.bpm);
}

/// SAVE AS NEW: the changes are in the new file; the session's song is its own file again, the place in it as it was.
#[test]
fn save_as_new_leaves_the_sessions_song_as_its_file() {
    let mut u = User::new("hunt12_new");
    u.load("piano"); u.keep_in(0);
    let was = u.app.song.bpm;
    u.load("metal"); u.keep_in(1);
    u.enter(0); u.bpm(91.0);
    u.enter(1); u.enter(0);                                     // kept with its changes
    u.app.seq_cur = 3; u.app.last_slot = 3;
    u.app.file_save(true);
    assert_eq!((u.app.files.name().as_str(), u.app.song.bpm, u.app.files.dirty), ("piano 2", 91.0, false));
    let h = u.book().slots[0].songs[0].clone();
    assert!(!h.dirty && h.bpm == was && h.slot == 3, "{h:?}");
    u.enter(0);
    assert!(u.app.song.bpm == was && !u.app.files.dirty && u.app.view_slot() == 3);
    assert_eq!(library::load(&u.root.join("piano 2.song")).unwrap().bpm, 91.0);
}

/// ... and with columns the file doesn't have, the cursor on one of them.
#[test]
fn save_as_new_with_the_cursor_past_the_file() {
    let mut u = User::new("hunt12_new2");
    u.load("metal"); u.keep_in(0);
    u.app.go_to(Area::Tracks);
    for _ in 0..40 { u.tap(Key::K); }
    u.tap(Key::D);
    let n = u.app.song.tracks.len();
    u.app.go_to(Area::Pattern); u.app.cur_v = n - 1;
    u.app.song.seq.extend([0, 0]); u.app.seq_cur = u.app.song.seq.len() - 1; u.app.last_slot = u.app.seq_cur;
    u.app.file_save(true);
    assert!(u.book().slots[0].songs[0].slot < Song::metal_demo().seq.len());
    u.enter(0);
    assert_eq!(u.app.song, library::load(&u.root.join("metal.song")).unwrap());
}

/// A list that can't be read: the page says so, and entering a session wrote the list it had in mind over it.
#[test]
fn an_unreadable_list_is_never_written_over() {
    let mut u = User::new("hunt12_unread");
    u.load("piano"); u.keep_in(0);
    u.load("metal"); u.keep_in(1);
    for named in [true, false] {
        if !named { u.files(2); assert!(u.app.files.file.is_none()); }          // (NEW SONG: no file)
        u.sessions(); u.app.sess.slot = 0;
        let list = u.root.join(".sessions/list");
        let good = std::fs::read(&list).unwrap();
        std::fs::write(&list, [0xff, 0xfe, 0x00, 0xff]).unwrap();
        for _ in 0..3 { u.tap(Key::D); }
        assert_eq!(std::fs::read(&list).unwrap(), [0xff, 0xfe, 0x00, 0xff]);
        assert!(u.app.sess.open && u.app.sess.msg.contains("can't read"), "{}", u.app.sess.msg);
        std::fs::write(&list, good).unwrap();
        u.tap(Key::Escape);
    }
}

/// A song never saved is open, another copy of the app changed the list meanwhile: entering a session wrote the older list back.
#[test]
fn another_copys_changes_stay_when_a_session_is_entered() {
    let mut u = User::new("hunt12_two");
    u.load("piano"); u.keep_in(0);
    u.files(2);                                                  // NEW SONG
    u.sessions(); u.app.sess.slot = 0;
    let mut v = User::on(&u.root);
    v.load("metal"); v.keep_in(5);
    u.tap(Key::D);
    assert_eq!(u.app.files.name(), "piano");
    assert_eq!(u.book().slots[5].songs.len(), 1, "the other copy's session is gone");
}

/// The place can't be written (a full or locked disk): the page said the song is "in no session", or nothing at all.
#[cfg(unix)]
#[test]
fn a_place_that_cant_be_written_is_told() {
    use std::os::unix::fs::PermissionsExt;
    let mut u = User::new("hunt12_locked");
    u.load("piano"); u.keep_in(0);
    u.load("metal"); u.keep_in(1);
    u.sessions(); u.app.sess.slot = 0;
    let dir = u.root.join(".sessions");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    u.tap(Key::D);
    let (open, msg, name) = (u.app.sess.open, u.app.sess.msg.clone(), u.app.files.name());
    u.tap(Key::D);
    let then = u.app.files.name();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(open && name == "metal" && msg.contains("can't keep"), "{msg}");
    assert_eq!(then, "piano", "again: goes all the same");
}

/// A plugin's window is open (its changes come into the song when it closes): the files page and the sessions close it first, or
/// they were lost with the song it was open for, and the next song got its window.
#[test]
fn a_plugins_window_closes_before_another_song_can_come() {
    let mut u = User::new("hunt12_window");
    u.app.shell.au_open = Some((0, 0));
    u.sessions();
    assert_eq!(u.app.shell.au_window.take(), Some((0, 0)));
    u.tap(Key::Escape);
    u.app.go_to(Area::Files);
    assert_eq!(u.app.shell.au_window.take(), Some((0, 0)));
    u.app.shell.au_open = None;
    u.app.go_to(Area::Pattern); u.sessions();
    assert_eq!(u.app.shell.au_window, None);
}

/// ... and what it changed counts as a change, though no key came since: quitting kept the song "as its file", the change gone.
#[test]
fn what_a_plugins_window_changed_is_kept_on_quitting() {
    let mut u = User::new("hunt12_window2");
    let mut s = Song::showcase();
    s.plugins.insert(0, vec![Plug::new("aumu:Pt9q:Mdrt", "Pianoteq 9")]);
    library::save(&u.root.join("grand.song"), &s).unwrap();
    u.load("grand"); u.keep_in(0);
    u.app.shell.au_open = Some((0, 0));
    u.app.window_closed(0, "aumu:Pt9q:Mdrt").unwrap().state = "4c26f36567fc5a12".into();
    assert!(u.app.sessions_keep());                              // (what quitting does)
    assert!(u.book().slots[0].songs[0].dirty);
    let mut v = User::on(&u.root);
    v.enter(0);
    assert_eq!(v.app.song.plugins[&0][0].state, "4c26f36567fc5a12");
}

/// A song in a session renamed to the name of one whose file is gone: two songs of one name, and the list dropped one.
#[test]
fn renamed_to_the_name_of_one_gone() {
    let mut u = User::new("hunt12_rename");
    u.load("piano"); u.keep_in(0);
    u.load("metal"); u.keep_in(1);
    std::fs::rename(u.root.join("piano.song"), scratch::scratch("hunt12_rename_away").join("piano.song")).unwrap();
    u.app.go_to(Area::Files);
    let i = u.app.files.entries.iter().position(|e| e.name == "metal").unwrap();
    u.app.files.cur = 4 + i;
    u.app.files.rename = Some(("piano".chars().collect(), 0));
    u.up(Key::D);
    assert_eq!(u.app.files.name(), "piano");
    let b = u.book();
    assert!(b.slots[0].is_empty() && b.slots[1].songs.len() == 1, "{b:?}");
}

/// The plugin: a song loaded from the library, then the host hands back another (a project opened, its undo). It still passed for that
/// file: SAVE wrote it over the file, and its session kept it as that song's unsaved changes.
#[test]
fn a_song_from_the_host_is_not_the_file_that_was_open() {
    let mut u = User::new("hunt12_host");
    u.app.shell.bpm_editable = false;
    u.load("piano"); u.keep_in(0);
    let t = u.now;
    u.app.load_host_song(u.app.song.clone(), t);
    assert_eq!(u.app.files.name(), "piano", "the same song: still that file");
    u.app.load_host_song(Song::metal_demo(), t);
    assert!(u.app.files.file.is_none() && u.app.sess_here().is_none());
    u.app.sessions_keep();
    u.app.file_save(false);
    assert_eq!(library::load(&u.root.join("piano.song")).unwrap(), Song::showcase());
    let mut v = User::on(&u.root);
    v.enter(0);
    assert_eq!(v.app.song, Song::showcase());
}

/// CUE turned off while it plays: the loop Space was pressed for goes on by itself (the section, the locks). It ran on through the song.
#[test]
fn cue_off_while_playing_keeps_the_loop() {
    use noteline_core::player::PlayMode;
    for mode in [PlayMode::LoopSeq, PlayMode::Locks] {
        let mut s = Song::two_five_one();
        s.seq = vec![0, 1, 2, 1, 0];
        s.fix_marks();
        s.loop_range = None;
        s.sections = vec![Section { start: 0, color: 0, fold: false }, Section { start: 1, color: 1, fold: false }, Section { start: 3, color: 2, fold: false }];
        let mut a = App::new(s);
        a.player.cue.set_on(true);
        (a.player.lock_start, a.player.lock_end) = (Some((1, 0)), Some((3, 0)));
        a.player.start(&a.song, 1, 0, mode, 0, 0.0);
        let mut seen = vec![];
        for i in 0..1500 {
            let now = i as f64 / 100.0;
            if i == 100 { a.player.cue.set_on(false); }
            a.update(now);
            a.player.drain(now);
            if let Some(p) = a.player.now_playing(now) { if seen.last() != Some(&p.slot) { seen.push(p.slot); } }
        }
        assert_eq!(seen, [1, 2, 1, 2, 1], "{mode:?}");
    }
}
