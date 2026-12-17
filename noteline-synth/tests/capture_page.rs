//! The SAMPLE page (2026-11-28): above SOUNDS on the page map, an instrument (or several at once) captured as a
//! multisample of its own, which the multi sound then plays; frames 213–215.

use std::path::PathBuf;
use noteline_core::app::{Area, CAP_GO};
use noteline_core::capture::{Stage, SETTINGS};
use noteline_core::{view, App, Canvas, Key, Mods};

struct User { app: App, now: f64 }
impl User {
    fn new(lib: &str) -> User {
        let lib = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-songs").join(lib);
        let _ = std::fs::remove_dir_all(&lib);
        std::fs::create_dir_all(&lib).unwrap();
        let mut app = App::new(noteline_core::model::Song::metal_demo());
        app.shell.sound_on = true;
        app.shell.sound_params = noteline_synth::params; app.shell.sound_arts = noteline_synth::articulations; app.shell.shapes = noteline_synth::SHAPES;
        app.shell.capture = Some(noteline_synth::capture_render);
        app.set_library(lib);
        app.go_to(Area::Sounds);
        User { app, now: 1.0 }
    }
    fn press(&mut self, k: Key) { self.app.key_down(k, Mods::default(), false, self.now); self.app.key_up(k); self.now += 0.01; }
    fn edit(&mut self, keys: &[Key]) {
        self.app.key_down(Key::D, Mods::default(), false, self.now);
        for k in keys { self.press(*k); }
        self.app.key_up(Key::D);
        self.now += 0.01;
    }
    fn set(&mut self, key: &str, v: f32) { let i = SETTINGS.iter().position(|p| p.key == key).unwrap(); self.app.cap.vals[i] = v; }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
    /// Every capture over (a minute at most), a frame of it under way on the way.
    fn wait(&mut self, mid: Option<&str>) {
        let t0 = std::time::Instant::now();
        let mut shot = mid.is_none();
        while self.app.cap_busy() {
            if !shot && self.app.cap.jobs.iter().any(|j| j.done.load(std::sync::atomic::Ordering::Relaxed) >= 2) { self.frame(mid.unwrap()); shot = true; }
            assert!(t0.elapsed().as_secs() < 60, "captures never ended");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

#[test]
fn the_page_sits_above_sounds_and_carries_the_instrument() {
    let mut u = User::new("capture-page-map");
    // SOUNDS on the bass (the metal demo's second instrument): ↑ on the page map is SAMPLE, on the bass too
    u.app.snd.inst = 1;
    let bass = noteline_core::sound::instruments(&u.app.song)[1].0;
    u.app.jump(0, -1);
    assert_eq!(u.app.area(), Area::Capture);
    assert_eq!(u.app.cap_cur(), Some(bass));
    // and back down onto it
    u.app.cap.inst = 0;
    let first = u.app.cap_cur().unwrap();
    u.app.jump(0, 1);
    assert_eq!(u.app.area(), Area::Sounds);
    assert_eq!(noteline_core::sound::instruments(&u.app.song)[u.app.snd.inst].0, first);
    // without a shell that captures, no such page
    let mut v = User::new("capture-page-none");
    v.app.shell.capture = None;
    v.app.jump(0, -1);
    assert_ne!(v.app.area(), Area::Capture);
    // the map goes round: up from SAMPLE is PLAY, down from MIXER is SAMPLE
    u.app.go_to(Area::Capture);
    u.app.jump(0, -1);
    assert_eq!(u.app.area(), Area::Play);
    u.app.go_to(Area::Mixer);
    u.app.jump(0, 1);
    assert_eq!(u.app.area(), Area::Capture);
}

#[test]
fn keys_pick_instruments_and_change_settings() {
    let mut u = User::new("capture-page-keys");
    u.app.go_to(Area::Capture);
    assert_eq!(u.app.cap.param, None);
    // D tapped picks the instrument, again unpicks; ↓ and D: another
    let list: Vec<u8> = u.app.cap_list().iter().map(|x| x.0).collect();
    u.press(Key::D);
    assert!(u.app.cap.on.contains(&list[0]));
    u.press(Key::Down);
    u.press(Key::D);
    assert_eq!(u.app.cap_chosen(), vec![list[0], list[1]]);
    // → into the settings: FROM; D + ↑ an octave up, D + → a semitone
    u.press(Key::Right);
    assert_eq!(u.app.cap.param, Some(0));
    u.edit(&[Key::Up, Key::Right]);
    assert_eq!(u.app.cap.vals[0], 49.0);
    // TO never under FROM
    u.press(Key::Down);
    u.edit(&[Key::Down, Key::Down, Key::Down, Key::Down, Key::Down, Key::Down]);
    assert!(u.app.cap.vals[1] >= u.app.cap.vals[0]);
    assert_eq!(u.app.cap.vals[0], u.app.cap.vals[1]);
    // BKSP: the default (FROM follows nothing back: it stays)
    u.press(Key::Backspace);
    assert_eq!(u.app.cap.vals[1], 96.0);
    // PER OCTAVE: D tapped steps through its choices
    u.press(Key::Down);
    let po = u.app.cap.vals[2];
    u.press(Key::D);
    assert_eq!(u.app.cap.vals[2], (po + 1.0) % 6.0);
    // → VELOCITY's first row; → → CAPTURE on the second line by ↓
    u.press(Key::Right);
    assert_eq!(SETTINGS[u.app.cap.param.unwrap()].key, "vel_hi");
    // ← from the first group goes back to the list, where it was
    u.press(Key::Left);
    u.press(Key::Left);
    assert_eq!(u.app.cap.param, None);
    assert_eq!(u.app.cap.inst, 1);
    u.press(Key::Right);
    assert_eq!(SETTINGS[u.app.cap.param.unwrap()].key, "per_oct");
    // the session keeps the settings and the picks
    let text = u.app.session().text();
    let mut w = User::new("capture-page-keys-2");
    assert!(w.app.restore_session(&text, 1.0, &|_| None));
    assert_eq!(w.app.cap.vals, u.app.cap.vals);
    assert_eq!(w.app.cap.on, u.app.cap.on);
    w.frame("213_sample_page");
}

#[test]
fn two_instruments_picked_are_captured_together_as_one_sound() {
    let mut u = User::new("capture-page-run");
    u.app.go_to(Area::Capture);
    // the lead and the bass, two notes an octave apart, two velocity layers, two takes each: short ones, as played
    let list: Vec<(u8, &str)> = u.app.cap_list();
    let lead = list.iter().position(|x| x.1 == "lead").unwrap_or(0);
    let bass = list.iter().position(|x| x.1 == "bass").unwrap_or(1);
    for i in [lead, bass] { u.app.cap.inst = i; u.press(Key::D); }
    u.set("from", 48.0); u.set("to", 60.0); u.set("per_oct", 0.0);
    u.set("layers", 2.0); u.set("vel_lo", 60.0); u.set("robins", 2.0);
    u.set("hold", 0.2); u.set("tail", 0.3); u.set("gap", 0.05); u.set("loop", 1.0); u.set("level", 0.0);
    u.app.cap.param = Some(CAP_GO);
    u.press(Key::D);
    // one capture of both: every note on the two at once
    assert_eq!(u.app.cap.jobs.len(), 1);
    let mut chs = vec![list[lead].0, list[bass].0];
    chs.sort();
    assert_eq!(u.app.cap.jobs[0].chs, chs);
    assert!(u.app.cap_busy());
    u.wait(Some("214_sample_capturing"));
    let both = u.app.cap.jobs[0].now();
    assert_eq!(both.stage, Stage::Done, "{:?}", both.stage);
    // the next key lists it for the multi sound: one instrument under Captured, named after both, 2 zones × 2 layers × 2 takes
    u.press(Key::Down);
    let caps: Vec<_> = u.app.shell.multis.iter().filter(|e| e.pack == noteline_core::capture::DIR).collect();
    assert_eq!(caps.len(), 1, "{:?}", u.app.shell.multis.iter().map(|e| (&e.pack, &e.name)).collect::<Vec<_>>());
    assert!(caps[0].rel.contains("LEAD") && caps[0].rel.contains("BASS") && caps[0].rel.contains(" + "), "{}", caps[0].rel);
    let root = noteline_core::multis::root(&u.app.files.root);
    let m = noteline_synth::multi::load(&root.join(&caps[0].rel)).unwrap();
    assert_eq!(m.zones.len(), 2);
    assert_eq!(m.samples(), 8);
    assert_eq!(m.zones.iter().map(|z| z.pitch).collect::<Vec<_>>(), [0, 54]);
    u.frame("215_sample_done");
    // the lead alone, as played: quieter than the two together on every take
    u.app.cap.on.clear();
    u.app.cap.inst = lead;
    u.app.cap.param = None;
    u.press(Key::D);
    u.app.cap.param = Some(CAP_GO);
    u.press(Key::D);
    u.wait(None);
    let alone = u.app.cap.jobs.last().unwrap().now();
    assert_eq!(alone.stage, Stage::Done);
    for (n, v, pk) in &alone.got {
        let together = both.got.iter().filter(|g| g.0 == *n && g.1 == *v).map(|g| g.2).fold(0.0f32, f32::max);
        assert!(together > *pk * 1.05, "{n} {v}: {together} together, {pk} alone");
    }
    // stopping one under way leaves nothing behind
    u.set("hold", 2.0);
    u.press(Key::D);
    std::thread::sleep(std::time::Duration::from_millis(50));
    u.press(Key::D);
    u.wait(None);
    assert_eq!(u.app.cap.jobs.last().unwrap().now().stage, Stage::Stopped);
    assert_eq!(std::fs::read_dir(root.join(noteline_core::capture::DIR)).unwrap().count(), 2);
}
