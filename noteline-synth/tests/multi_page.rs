//! The multi sound (2026-11-28): a multisample pack made here (sines at known pitches, two velocity layers, two takes
//! taking turns, a loop) read, browsed and played, the song keeping its path; frames 207–209 of the SOUNDS page.

use std::path::{Path, PathBuf};
use noteline_core::app::Area;
use noteline_core::model::{Song, SOUNDS};
use noteline_core::sound::MULTI_KEY;
use noteline_core::{view, App, Canvas, Key, Mods};
use noteline_synth::Synth;

const SR: u32 = 48000;

fn hz(n: f32) -> f32 { 440.0 * 2f32.powf((n - 69.0) / 12.0) }

/// A sine at `freq` (soft: half as loud), `secs` long, as a stereo WAV.
fn sine(freq: f32, amp: f32, secs: f32) -> Vec<u8> {
    let n = (secs * SR as f32) as usize;
    let l: Vec<f32> = (0..n).map(|i| amp * (i as f32 * freq / SR as f32 * std::f32::consts::TAU).sin()).collect();
    noteline_synth::wav(&l, &l, SR)
}

/// The library, made once for all the tests here (they run at once).
fn make_library() -> PathBuf {
    static LIB: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    LIB.get_or_init(build_library).clone()
}

/// Two packs under `<lib>/Multisamples`: "Test Sines" (keys 48 60 72, layers 1.0 / 0.5, two takes, the top zone
/// looped) and "Other Pack" with one instrument.
fn build_library() -> PathBuf {
    let lib = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-songs/multi-page");
    let root = noteline_core::multis::root(&lib);
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("Test Sines/Sines");
    std::fs::create_dir_all(&dir).unwrap();
    let mut text = String::from("# ELEKTRON MULTI-SAMPLE MAPPING FORMAT\nversion = 0\nname = 'Test Sines'\n\n");
    for (k, key) in [48u8, 60, 72].into_iter().enumerate() {
        text += &format!("[[key-zones]]\npitch = {}\nkey-center = {key}.0\n\n", if k == 0 { 0 } else { key - 6 });
        for (vel, amp) in [(1.0, 0.8), (0.5, 0.4)] {
            text += &format!("[[key-zones.velocity-layers]]\nvelocity = {vel}\nstrategy = 'Forward'\n\n");
            for take in 0..2 {
                let f = format!("s{key}-{vel}-{take}.wav");
                std::fs::write(dir.join(&f), sine(hz(key as f32), amp, 1.0)).unwrap();
                text += &format!("[[key-zones.velocity-layers.sample-slots]]\nsample = '{f}'\n");
                text += if key == 72 { "loop-mode = 'Forward'\nkeep-looping-on-release = false\nloop-start = 4800\nloop-end = 43200\nloop-crossfade = 480\n\n" } else { "loop-mode = 'Off'\n\n" };
            }
        }
    }
    std::fs::write(dir.join("Sines.elmulti"), text).unwrap();
    let other = root.join("Other Pack/Low");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("low.wav"), sine(hz(36.0), 0.8, 1.0)).unwrap();
    std::fs::write(other.join("Low.elmulti"), "version = 0\nname = 'Low'\n[[key-zones]]\npitch = 0\nkey-center = 36.0\n[[key-zones.velocity-layers]]\nvelocity = 1.0\n[[key-zones.velocity-layers.sample-slots]]\nsample = 'low.wav'\nloop-mode = 'Off'\n").unwrap();
    noteline_synth::multi::bank::set_root(root);
    lib
}

const SINES: &str = "Test Sines/Sines/Sines.elmulti";

/// A song whose first column plays the multi sound on its channel.
fn song() -> (Song, u8) {
    let mut s = Song::metal_demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == "multi").unwrap() as u8;
    let ch = s.tracks[0].ch;
    (s, ch)
}

struct User { app: App, now: f64 }
impl User {
    fn new(lib: &Path) -> User {
        let (song, _) = song();
        let mut app = App::new(song);
        app.shell.sound_on = true;
        app.shell.sound_params = noteline_synth::params; app.shell.sound_arts = noteline_synth::articulations; app.shell.shapes = noteline_synth::SHAPES;
        app.set_library(lib.to_path_buf());
        app.rescan_multis();
        app.go_to(Area::Sounds);
        // the cursor on the multi sound's MULTI
        let list = noteline_core::sound::instruments(&app.song);
        app.snd.inst = list.iter().position(|(_, n)| *n == "multi").unwrap();
        let (_, _, ps) = app.snd_current();
        app.snd.param = Some(ps.iter().position(|p| p.key == MULTI_KEY).unwrap());
        User { app, now: 1.0 }
    }
    /// A key on the keyboard (D: edit).
    fn press(&mut self, k: Key) { self.app.key_down(k, Mods::default(), false, self.now); self.app.key_up(k); self.now += 0.01; }
    /// D (edit) held over `keys`.
    fn edit(&mut self, keys: &[Key]) {
        self.app.key_down(Key::D, Mods::default(), false, self.now);
        for k in keys { self.press(*k); }
        self.app.key_up(Key::D);
        self.now += 0.01;
    }
    fn multi(&self) -> Option<&str> { let (ch, _, _) = self.app.snd_current(); self.app.multi_of(ch) }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
}

#[test]
fn the_library_lists_packs_and_instruments() {
    let lib = make_library();
    let l = noteline_core::multis::scan(&noteline_core::multis::root(&lib));
    let names: Vec<_> = l.iter().map(|e| (e.pack.as_str(), e.name.as_str())).collect();
    assert_eq!(names, [("Other Pack", "Low"), ("Test Sines", "Sines")]);
    let m = noteline_synth::multi::load(&noteline_core::multis::root(&lib).join(SINES)).unwrap();
    assert_eq!((m.name.as_str(), m.zones.len(), m.samples()), ("Test Sines", 3, 12));
    assert_eq!(m.zones.iter().map(|z| z.pitch).collect::<Vec<_>>(), [0, 54, 66]);
}

#[test]
fn d_arrows_pick_and_the_browser_previews_keeps_or_puts_back() {
    let lib = make_library();
    let mut u = User::new(&lib);
    assert_eq!(u.multi(), None);
    // D + ↓: the first instrument; again: the next (into the next pack); D + →: the next pack's first (round)
    u.edit(&[Key::Down]);
    assert_eq!(u.multi(), Some("Other Pack/Low/Low.elmulti"));
    u.edit(&[Key::Down]);
    assert_eq!(u.multi(), Some(SINES));
    u.edit(&[Key::Right]);
    assert_eq!(u.multi(), Some("Other Pack/Low/Low.elmulti"));
    // D tapped: the browser, on it; ↓ lands on the next (the song has it: ENTER plays it), ESC puts the old one back
    u.press(Key::D);
    assert!(u.app.snd.browse.is_some());
    u.press(Key::Down);
    assert_eq!(u.multi(), Some(SINES));
    u.frame("208_multi_browser_loading");
    u.press(Key::Escape);
    assert!(u.app.snd.browse.is_none());
    assert_eq!(u.multi(), Some("Other Pack/Low/Low.elmulti"));
    // again, and D keeps it
    u.press(Key::D);
    u.press(Key::Right);
    u.press(Key::D);
    assert!(u.app.snd.browse.is_none());
    assert_eq!(u.multi(), Some(SINES));
    // BKSP: none
    u.press(Key::Backspace);
    assert_eq!(u.multi(), None);
    // the song text keeps it (a path with spaces)
    u.edit(&[Key::Down, Key::Down]);
    let text = u.app.song.to_text();
    assert!(text.contains("multi 0 Test Sines/Sines/Sines.elmulti") || text.lines().any(|l| l.starts_with("multi ") && l.ends_with(SINES)), "{text}");
    let back = Song::from_text(&text).unwrap();
    assert_eq!(back.multis, u.app.song.multis);
    // undo takes it back
    u.app.undo();
    assert_ne!(u.app.song.multis, back.multis);
}

/// Rising zero crossings a second in `x`.
fn pitch(x: &[f32]) -> f32 {
    let n = x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    n as f32 * SR as f32 / x.len() as f32
}

#[test]
fn the_synth_plays_the_zone_layer_and_pitch_and_waits_for_the_load() {
    let _lib = make_library();
    let (mut s, ch) = song();
    s.multis.insert(ch, SINES.to_string());
    let mut syn = Synth::new(SR as f32);
    // loaded by the bank's own thread: silent till then, then it plays
    let t = std::time::Instant::now();
    let mut buf = (vec![0.0; 512], vec![0.0; 512]);
    loop {
        syn.follow(&s);
        syn.render(&mut buf.0, &mut buf.1);
        if matches!(noteline_synth::multi::bank::state(SINES), noteline_core::multis::State::Ready(_)) { syn.follow(&s); break; }
        assert!(t.elapsed().as_secs() < 10, "loaded");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let play = |syn: &mut Synth, note: u8, vel: u8| {
        let (mut l, mut r) = (vec![0.0; 24000], vec![0.0; 24000]);
        syn.render_events(&mut l, &mut r, &[(0, [0x90 | ch, note, vel]), (20000, [0x80 | ch, note, 0])]);
        let x = &l[4800..19200];
        (pitch(x), (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt())
    };
    // the zone's own key: its pitch; between zones: transposed from the nearest below
    let (f60, loud) = play(&mut syn, 60, 127);
    assert!((f60 - hz(60.0)).abs() < 2.0, "{f60}");
    let (f62, _) = play(&mut syn, 62, 127);
    assert!((f62 - hz(62.0)).abs() < 2.0, "{f62}");
    let (f40, _) = play(&mut syn, 40, 127);
    assert!((f40 - hz(40.0)).abs() < 2.0, "{f40}");
    // a soft note takes the soft layer (half as loud) and, VEL LEVEL at 40 %, plays a little softer still
    let (_, soft) = play(&mut syn, 60, 40);
    assert!(soft < loud * 0.45 && soft > loud * 0.2, "{soft} vs {loud}");
}

#[test]
fn frames_of_the_page_and_the_browser() {
    let lib = make_library();
    noteline_synth::multi::bank::load_now(SINES).unwrap();
    let mut u = User::new(&lib);
    u.edit(&[Key::Down, Key::Down]);
    assert_eq!(u.multi(), Some(SINES));
    u.frame("207_multi_sounds");
    u.press(Key::D);
    u.frame("209_multi_browser");
}

#[test]
fn the_sample_editor_shows_while_start_end_and_the_loop_change() {
    let lib = make_library();
    noteline_synth::multi::bank::load_now(SINES).unwrap();
    let mut u = User::new(&lib);
    u.edit(&[Key::Down, Key::Down]);
    // the TEST note on the looped zone (key 72)
    let (ch, _, ps) = u.app.snd_current();
    let at = |u: &mut User, key: &str| { let i = ps.iter().position(|p| p.key == key).unwrap(); u.app.snd.param = Some(i); };
    u.app.snd.test.insert(ch, (Some(72), 110));
    // D held on LENGTH, ← a few times: the loop shorter, the editor drawn with its seam
    at(&mut u, "s_len");
    u.app.key_down(Key::D, Mods::default(), false, u.now);
    for _ in 0..3 { u.press(Key::Down); }
    u.frame("210_multi_loop_editor");
    u.app.key_up(Key::D);
    let v = |u: &User, k: &str| { let p = ps.iter().find(|p| p.key == k).unwrap(); noteline_core::sound::value(&u.app.song, ch, "multi", p) };
    assert_eq!(v(&u, "s_len"), 70.0);
    // END: the editor shows the end close up, its fade
    at(&mut u, "s_end");
    u.app.key_down(Key::D, Mods::default(), false, u.now);
    u.press(Key::Down);
    u.frame("211_multi_end_editor");
    u.app.key_up(Key::D);
    assert_eq!(v(&u, "s_end"), 90.0);
    // the song keeps them
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(back.sound_set, u.app.song.sound_set);
}

#[test]
fn the_browser_shows_what_plays_now_and_the_piano_its_zones() {
    let lib = make_library();
    noteline_synth::multi::bank::load_now(SINES).unwrap();
    let mut u = User::new(&lib);
    u.edit(&[Key::Down, Key::Down]);
    assert_eq!(u.multi(), Some(SINES));
    u.press(Key::D);
    assert!(u.app.snd.browse.is_some());
    let (ch, _, _) = u.app.snd_current();
    // the browser follows the channel (the shells' timer asks `frame_due`)
    u.app.frame_due(u.now, 0.0);
    assert_eq!(u.app.smp_shown(), Some(ch));
    let mut syn = Synth::new(SR as f32);
    syn.share_meters(&u.app.shell.meters);
    syn.follow(&u.app.song);
    // a soft note in the middle zone, a loud one in the top zone
    let (mut l, mut r) = (vec![0.0; 4800], vec![0.0; 4800]);
    syn.render_events(&mut l, &mut r, &[(0, [0x90 | ch, 60, 40]), (0, [0x90 | ch, 74, 120])]);
    let now = u.app.shell.meters.smp.read(ch);
    assert_eq!(now.len(), 2, "{now:?}");
    let soft = now.iter().find(|v| v.note == 60).unwrap();
    let loud = now.iter().find(|v| v.note == 74).unwrap();
    assert_eq!((soft.zone, loud.zone), (1, 2));
    assert_ne!(soft.layer, loud.layer, "a soft note plays the soft layer");
    assert!(soft.at > 0.05 && soft.at < 0.2, "a tenth of a second into a one-second sample: {}", soft.at);
    // something moves: frames are due while they sound
    assert!(u.app.frame_due(u.now, 0.0));
    u.frame("212_multi_browser_now");
    // let go: the voices go, once their release is over
    syn.render_events(&mut l, &mut r, &[(0, [0x80 | ch, 60, 0]), (0, [0x80 | ch, 74, 0])]);
    for _ in 0..10 { syn.render(&mut l, &mut r); }
    assert!(u.app.shell.meters.smp.read(ch).is_empty());
    // another page: the engine is told to follow nothing
    u.press(Key::Escape);
    u.app.go_to(Area::Pattern);
    u.app.frame_due(u.now, 0.0);
    assert_eq!(u.app.shell.meters.smp.watched(), None);
}
