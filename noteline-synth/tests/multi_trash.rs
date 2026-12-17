//! The multisample browser's trash (2026-11-28): X + D asks (NO chosen first), YES moves the instrument to
//! `Multisamples/Trash` (its folder, or its file when it shares one), never deleting anything; the Trash is a pack under
//! Captured, where X + D restores one into Captured; frames 216–217.

use std::path::{Path, PathBuf};
use noteline_core::app::Area;
use noteline_core::model::{Song, SOUNDS};
use noteline_core::sound::MULTI_KEY;
use noteline_core::{view, App, Canvas, Key, Mods};

const MAP: &str = "version = 0\nname = 'X'\n[[key-zones]]\npitch = 0\nkey-center = 60.0\n[[key-zones.velocity-layers]]\nvelocity = 1.0\n[[key-zones.velocity-layers.sample-slots]]\nsample = 's.wav'\nloop-mode = 'Off'\n";

/// A library of its own: Captured/{Bad take, Good take} (a folder each) and Pack/{One, Two} (sharing a folder).
fn library(name: &str) -> PathBuf {
    let lib = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-songs").join(name);
    let _ = std::fs::remove_dir_all(&lib);
    let root = noteline_core::multis::root(&lib);
    let wav = noteline_synth::wav(&[0.1; 4800], &[0.1; 4800], 48000);
    for (dir, files) in [("Captured/Bad take", &["Bad take"][..]), ("Captured/Good take", &["Good take"]), ("Pack/Both", &["One", "Two"])] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        std::fs::write(root.join(dir).join("s.wav"), &wav).unwrap();
        for f in files { std::fs::write(root.join(dir).join(format!("{f}.elmulti")), MAP).unwrap(); }
    }
    lib
}

struct User { app: App, now: f64, ch: u8 }
impl User {
    fn new(lib: &Path) -> User {
        let mut s = Song::metal_demo();
        for t in &mut s.tracks { t.sound = 0; }
        s.tracks[0].sound = SOUNDS.iter().position(|x| *x == "multi").unwrap() as u8;
        let ch = s.tracks[0].ch;
        let mut app = App::new(s);
        app.shell.sound_on = true;
        app.shell.sound_params = noteline_synth::params; app.shell.sound_arts = noteline_synth::articulations; app.shell.shapes = noteline_synth::SHAPES;
        app.set_library(lib.to_path_buf());
        app.rescan_multis();
        app.go_to(Area::Sounds);
        app.snd.inst = noteline_core::sound::instruments(&app.song).iter().position(|(_, n)| *n == "multi").unwrap();
        let (_, _, ps) = app.snd_current();
        app.snd.param = Some(ps.iter().position(|p| p.key == MULTI_KEY).unwrap());
        User { app, now: 1.0, ch }
    }
    fn press(&mut self, k: Key) { self.app.key_down(k, Mods::default(), false, self.now); self.app.key_up(k); self.now += 0.01; }
    /// X + D: the trash question
    fn ask(&mut self) {
        self.app.key_down(Key::X, Mods::default(), false, self.now);
        self.press(Key::D);
        self.app.key_up(Key::X);
        self.now += 0.01;
    }
    fn names(&self) -> Vec<String> { self.app.shell.multis.iter().map(|e| e.name.clone()).collect() }
    fn packs(&self) -> Vec<String> { self.app.shell.multis.iter().map(|e| e.pack.clone()).collect() }
    /// The browser's cursor onto the instrument at `rel`
    fn go(&mut self, rel: &str) {
        let at = self.app.shell.multis.iter().position(|e| e.rel == rel).unwrap();
        for _ in 0..20 { if self.app.snd.browse.as_ref().unwrap().at == at { return; } self.press(Key::Down); }
        panic!("never reached {rel}");
    }
    fn on(&self) -> Option<&str> { self.app.multi_of(self.ch) }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
}

#[test]
fn x_d_asks_no_first_and_yes_moves_the_folder_to_the_trash() {
    let lib = library("multi-trash");
    let root = noteline_core::multis::root(&lib);
    let mut u = User::new(&lib);
    assert_eq!(u.names(), ["Bad take", "Good take", "One", "Two"]);
    u.press(Key::D);                                    // the browser, on the first: Bad take
    assert!(u.app.snd.browse.is_some());
    u.press(Key::Down); u.press(Key::Up);               // landed on it: the song plays it
    assert_eq!(u.on(), Some("Captured/Bad take/Bad take.elmulti"));
    // asked, NO chosen: D answers no, nothing moves
    u.ask();
    assert_eq!(u.app.snd.browse.as_ref().unwrap().confirm, Some(false));
    u.press(Key::D);
    assert_eq!(u.app.snd.browse.as_ref().unwrap().confirm, None);
    assert!(u.app.snd.browse.is_some(), "no closes only the question");
    assert!(root.join("Captured/Bad take").exists());
    // ESC answers no too; other keys do nothing while it asks
    u.ask();
    u.press(Key::Down);
    u.press(Key::Escape);
    assert_eq!(u.app.snd.browse.as_ref().unwrap().confirm, None);
    assert_eq!(u.on(), Some("Captured/Bad take/Bad take.elmulti"));
    // → YES, then D: the folder with its samples goes to Trash (no dot: the Finder shows it), kept whole
    u.ask();
    u.press(Key::Right);
    assert_eq!(u.app.snd.browse.as_ref().unwrap().confirm, Some(true));
    u.frame("216_multi_trash_ask");
    u.press(Key::D);
    assert!(!root.join("Captured/Bad take").exists());
    assert!(root.join("Trash/Captured/Bad take/Bad take.elmulti").exists());
    assert!(root.join("Trash/Captured/Bad take/s.wav").exists());
    // the Trash is a pack of its own, right under Captured; the cursor on the next one left
    assert_eq!(u.names(), ["Good take", "Bad take", "One", "Two"]);
    assert_eq!(u.packs(), ["Captured", "Trash", "Pack", "Pack"]);
    assert_eq!(u.on(), Some("Captured/Good take/Good take.elmulti"));
    assert!(u.app.snd.browse.as_ref().unwrap().msg.as_ref().unwrap().contains("Bad take"));
    // ESC now doesn't bring back what went (it was "before")
    u.press(Key::Escape);
    assert_eq!(u.on(), None);
}

#[test]
fn x_d_in_the_trash_restores_into_captured() {
    let lib = library("multi-trash-restore");
    let root = noteline_core::multis::root(&lib);
    let mut u = User::new(&lib);
    u.press(Key::D);
    u.go("Captured/Bad take/Bad take.elmulti");
    u.ask(); u.press(Key::Right); u.press(Key::D);
    // in the Trash it plays like any (to hear it before taking it back); X + D asks to restore it, NO first
    u.go("Trash/Captured/Bad take/Bad take.elmulti");
    assert_eq!(u.on(), Some("Trash/Captured/Bad take/Bad take.elmulti"));
    u.ask();
    u.press(Key::Right);
    u.frame("217_multi_trash_restore");
    u.press(Key::D);
    // back at the top level of Captured, samples and all; the cursor on it, the song playing it
    assert!(root.join("Captured/Bad take/s.wav").exists());
    assert!(!root.join("Trash/Captured/Bad take").exists());
    assert_eq!(u.names(), ["Bad take", "Good take", "One", "Two"]);
    assert_eq!(u.on(), Some("Captured/Bad take/Bad take.elmulti"));
    // a name taken in Captured meanwhile: it comes back as "… 2"
    u.ask(); u.press(Key::Right); u.press(Key::D);
    std::fs::create_dir_all(root.join("Captured/Bad take")).unwrap();
    u.go("Trash/Captured/Bad take/Bad take.elmulti");
    u.ask(); u.press(Key::Right); u.press(Key::D);
    assert!(root.join("Captured/Bad take 2/Bad take.elmulti").exists());
    assert_eq!(u.on(), Some("Captured/Bad take 2/Bad take.elmulti"));
}

#[test]
fn an_instrument_sharing_its_folder_goes_alone_and_comes_back_where_it_was() {
    let lib = library("multi-trash-shared");
    let root = noteline_core::multis::root(&lib);
    let mut u = User::new(&lib);
    u.press(Key::D);
    // Pack/Both/One.elmulti shares its folder with Two: only its file goes, the samples stay for Two
    u.go("Pack/Both/One.elmulti");
    u.ask(); u.press(Key::Left); u.press(Key::D);       // ← turns to YES as well
    assert!(root.join("Trash/Pack/Both/One.elmulti").exists());
    assert!(root.join("Pack/Both/s.wav").exists() && root.join("Pack/Both/Two.elmulti").exists());
    assert_eq!(u.names(), ["Bad take", "Good take", "One", "Two"]);
    // restored: back beside its samples (they never left)
    u.go("Trash/Pack/Both/One.elmulti");
    u.ask(); u.press(Key::Right); u.press(Key::D);
    assert!(root.join("Pack/Both/One.elmulti").exists());
    assert_eq!(u.on(), Some("Pack/Both/One.elmulti"));
    // another "Bad take" trashed when one is there already gets "Bad take 2" there
    std::fs::create_dir_all(root.join("Trash/Captured/Bad take")).unwrap();
    u.go("Captured/Bad take/Bad take.elmulti");
    u.ask(); u.press(Key::Right); u.press(Key::D);
    assert!(root.join("Trash/Captured/Bad take 2/Bad take.elmulti").exists());
}

#[test]
fn the_old_hidden_trash_becomes_trash() {
    let lib = library("multi-trash-old");
    let root = noteline_core::multis::root(&lib);
    std::fs::rename(root.join("Captured/Bad take"), { std::fs::create_dir_all(root.join(".trash/Captured")).unwrap(); root.join(".trash/Captured/Bad take") }).unwrap();
    let u = User::new(&lib);
    assert!(root.join("Trash/Captured/Bad take/Bad take.elmulti").exists() && !root.join(".trash").exists());
    assert_eq!(u.packs(), ["Captured", "Trash", "Pack", "Pack"]);
}
