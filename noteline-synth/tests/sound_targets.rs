//! The SOUNDS page's modulation targets (2026-11-26): beside each LFO and envelope a live copy of the group its DEST
//! moves, editable there (→ in, ← back), its setting marked with where the modulation takes it now. Frame 162.

use noteline_core::app::{Area, Focus};
use noteline_core::model::Song;
use noteline_core::sound::*;
use noteline_core::{view, App, Canvas, Key, Mods};
use noteline_synth::{params, Synth};

const LEAD: u8 = 2;   // the metal demo's lead

struct User { app: App, now: f64 }
impl User {
    fn new(set: &[(&str, f32)]) -> User {
        let mut song = Song::metal_demo();
        for (k, v) in set { song.sound_set.insert((LEAD, format!("lead.{k}")), *v); }
        let mut app = App::new(song);
        app.shell.sound_on = true;
        app.shell.sound_params = params; app.shell.sound_arts = noteline_synth::articulations; app.shell.shapes = noteline_synth::SHAPES;
        let mut u = User { app, now: 1.0 };
        u.app.go_to(Area::Sounds);
        assert_eq!(u.app.focus, Focus::Sounds);
        u.app.snd.inst = instruments(&u.app.song).iter().position(|(c, _)| *c == LEAD).unwrap();
        u
    }
    fn press(&mut self, k: Key) { self.app.act_down(k, Mods::default(), false, self.now); self.app.act_up(k); self.now += 0.01; }
    fn hold(&mut self, h: Key, keys: &[Key]) {
        self.app.act_down(h, Mods::default(), false, self.now);
        for k in keys { self.press(*k); }
        self.app.act_up(h);
    }
    fn ps(&self) -> &'static [SoundParam] { self.app.snd_current().2 }
    fn idx(&self, key: &str) -> usize { self.ps().iter().position(|p| p.key == key).unwrap() }
    fn group(&self, name: &str) -> usize { groups(self.ps()).iter().position(|(g, _)| *g == name).unwrap() }
    fn on(&mut self, key: &str) { self.app.snd.param = Some(self.idx(key)); self.app.snd.via = None; }
    /// The setting under the cursor and the slot it is in.
    fn here(&self) -> (&'static str, Option<Slot>) { (self.ps()[self.app.snd.param.unwrap()].key, self.app.snd_spot()) }
    fn value(&self, key: &str) -> f32 { value(&self.app.song, LEAD, "lead", &self.ps()[self.idx(key)]) }
}

#[test]
fn every_dest_has_a_target_and_its_setting_exists() {
    for sound in ["lead", "guitar", "bass", "clean", "fretless", "synth", "chip", "keys"] {
        let ps = params(sound, 0);
        let gs = groups(ps);
        let d = ps.iter().find(|p| p.key == "l1_dest").unwrap_or_else(|| panic!("{sound} has LFO 1"));
        let Fmt::Pick(names) = d.fmt else { panic!("DEST is a list") };
        let src = gs.iter().position(|(g, _)| *g == "LFO 1").unwrap();
        assert_eq!(target_of(ps, src, 0.0), None, "off goes nowhere");
        for (i, name) in names.iter().enumerate().skip(1) {
            let (_, key, group, _) = DEST_TARGETS.iter().find(|t| t.0 == *name).unwrap_or_else(|| panic!("{name} has no target"));
            let t = target_of(ps, src, i as f32).unwrap();
            assert_eq!(t.dest, *name);
            if !key.is_empty() { assert_eq!(t.param.map(|p| ps[p].key), Some(*key), "{sound}: {name}'s setting"); }
            if !group.is_empty() { assert_eq!(t.group.map(|g| gs[g].0), Some(*group), "{sound}: {name}'s group"); }
            assert!(t.param.is_none() || t.group.is_some_and(|g| gs[g].1.contains(&t.param.unwrap())), "{sound}: {name} shown in its own group");
        }
    }
    // the riding marker: a cutoff an octave up at +¼ (4 octaves the whole way), pulse width +45 at the top
    let ps = params("lead", 0);
    let cut = ps.iter().find(|p| p.key == "cutoff").unwrap();
    assert!((modulated(cut, 1000.0, 0.25, Swing::Octaves(4.0)) - 2000.0).abs() < 1.0);
    let pw = ps.iter().find(|p| p.key == "pw").unwrap();
    assert_eq!(modulated(pw, 50.0, 1.0, Swing::Add(45.0)), pw.max.min(95.0));
}

#[test]
fn the_sources_and_their_targets_take_a_page_of_their_own() {
    let u = User::new(&[]);
    let ps = u.ps();
    let gs = groups(ps);
    let lines = layout(ps);
    let name = |s: &Slot| match s { Slot::Group(g) => gs[*g].0.to_string(), Slot::Target(g) => format!("→ {}", gs[*g].0) };
    let names: Vec<Vec<String>> = lines.iter().map(|l| l.slots.iter().map(name).collect()).collect();
    let lfo = names.iter().position(|l| l[0] == "LFO 1").unwrap();
    assert_eq!(names[lfo], ["LFO 1", "→ LFO 1", "LFO 2", "→ LFO 2", "LFO 3", "→ LFO 3"]);
    assert_eq!(names[lfo + 1], ["ENV 1", "→ ENV 1", "ENV 2", "→ ENV 2", "ENV 3", "→ ENV 3"]);
    assert_eq!((lines[lfo].cols, lines[lfo].rows), (6, TARGET_ROWS));
    // MOD and MOD 2 went up beside DRIFT and BREATH, on the page before
    let before = &names[lfo - 1];
    assert!(before.contains(&"MOD".to_string()) && before.contains(&"MOD 2".to_string()), "{before:?}");
    let (_, pages, _) = sound_pages(ps, None);
    assert_eq!(pages[lfo], pages[lfo + 1]);
    assert!(pages[lfo - 1] < pages[lfo], "the sources' page is theirs alone");
    assert_eq!(pages.iter().filter(|p| **p == pages[lfo]).count(), 2);
    assert_eq!(*pages.last().unwrap() + 1, 3, "three pages");
}

#[test]
fn right_steps_into_the_target_and_edits_the_real_setting() {
    // LFO 1 on the cutoff, LFO 2 on the pitch (no setting of its own), LFO 3 off
    let mut u = User::new(&[("l1_dest", 10.0), ("l1_depth", 40.0), ("l2_dest", 1.0), ("l2_depth", 30.0)]);
    let (lfo1, lfo2, lfo3, filter) = (u.group("LFO 1"), u.group("LFO 2"), u.group("LFO 3"), u.group("FILTER"));
    assert_eq!(u.app.snd_target(lfo1).unwrap().group, Some(filter));
    u.on("l1_dest");
    assert_eq!(u.here(), ("l1_dest", Some(Slot::Group(lfo1))));
    // → the FILTER's copy, the same row across; ↓ to the cutoff
    u.press(Key::Right);
    let (_, spot) = u.here();
    assert_eq!(spot, Some(Slot::Target(lfo1)));
    let (_, _, ps) = u.app.snd_current();
    let cut_row = groups(ps)[filter].1.iter().position(|i| ps[*i].key == "cutoff").unwrap();
    while u.app.snd_spot() == Some(Slot::Target(lfo1)) && u.here().0 != "cutoff" { u.press(Key::Down); }
    assert_eq!(u.here(), ("cutoff", Some(Slot::Target(lfo1))), "row {cut_row} of the copy");
    // edit there: the song's own cutoff changes (the FILTER group on page 1 shows the same value)
    let before = u.value("cutoff");
    u.hold(Key::X, &[Key::Right]);
    assert!(u.value("cutoff") > before, "{} → {}", before, u.value("cutoff"));
    assert_eq!(u.here(), ("cutoff", Some(Slot::Target(lfo1))), "still in the copy");
    // the page drawn there is the modulation page, the cursor's box in the copy
    let (_, pages, page) = sound_pages(ps, u.app.snd_spot());
    assert_eq!(page, *pages.last().unwrap());
    // → LFO 2 (its target, the pitch, holds no setting: passed over on the way on), → again LFO 3, → LFO 3's
    // empty target passed over: it stays
    u.press(Key::Right);
    assert_eq!(u.here().1, Some(Slot::Group(lfo2)));
    u.press(Key::Right);
    assert_eq!(u.here().1, Some(Slot::Group(lfo3)));
    u.press(Key::Right);
    assert_eq!(u.here().1, Some(Slot::Group(lfo3)), "an empty target holds no cursor");
    // ← back through: LFO 2, LFO 1's target, LFO 1
    u.press(Key::Left);
    u.press(Key::Left);
    assert_eq!(u.here().1, Some(Slot::Target(lfo1)));
    u.press(Key::Left);
    assert_eq!(u.here().1, Some(Slot::Group(lfo1)));
    // the DEST changed under the cursor: it falls back to the setting's own group
    u.press(Key::Right);
    assert_eq!(u.here().1, Some(Slot::Target(lfo1)));
    u.app.song.sound_set.insert((LEAD, "lead.l1_dest".into()), 3.0);   // pulse width: the OSC group
    assert_ne!(u.app.snd_spot(), Some(Slot::Target(lfo1)), "the FILTER copy is gone");
    assert!(u.app.snd_spot().is_some());
}

#[test]
fn the_target_moves_with_the_lfo() {
    // LFO 1 a square on the cutoff at full depth: the marker sits an octave and more off the setting, either way
    let mut u = User::new(&[("l1_dest", 10.0), ("l1_shape", 2.0), ("l1_mode", 0.0), ("l1_speed", 5.0), ("l1_depth", 100.0)]);
    u.on("l1_dest");
    let mut synth = Synth::new(48000.0);
    synth.share_meters(&u.app.shell.meters);
    synth.follow(&u.app.song);
    let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
    u.app.frame_due(u.now, 0.0);
    synth.render_events(&mut l, &mut r, &[(0, [0x90 | LEAD, 64, 100])]);
    let live = u.app.shell.meters.live.read_for(LEAD);
    let m = source_mod(LIVE_LFO, &live, 1.0).expect("LFO 1 shown");
    assert!(m.abs() > 0.9, "a square: all the way, {m}");
    let ps = u.ps();
    let cut = &ps[u.idx("cutoff")];
    let v = u.value("cutoff");
    let to = modulated(cut, v, m, Swing::Octaves(4.0));
    assert!((to / v).log2().abs() > 3.0, "{v} → {to}");
    // nothing shown: no marker
    assert_eq!(source_mod(LIVE_LFO + 2, &live, 1.0), None, "LFO 3 is off");
    // a frame: the modulation page with the cursor in LFO 1's target
    u.press(Key::Right);
    while u.here().0 != "cutoff" { u.press(Key::Down); }
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, &u.app, u.now);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write("../target/frames/162_sounds_targets.png", c.to_png()).unwrap();
}

/// The left stick on SOUNDS (2026-11-27; keyboard U / P, I / O): ←→ the sound's pages, the cursor at the same place;
/// ↓↑ the next / previous instrument, the cursor staying on the same setting when it has one.
#[test]
fn the_left_stick_turns_pages_and_sounds() {
    use noteline_core::pad::Button;
    let mut u = User::new(&[]);
    let stick = |u: &mut User, b: Button| { u.app.pad_down(b, u.now); u.app.pad_up(b, u.now); u.now += 0.01; };
    let page = |u: &User| { let (_, _, ps) = u.app.snd_current(); sound_pages(ps, u.app.snd_spot()).2 };
    u.on("cutoff");
    assert_eq!(page(&u), 0);
    // → page 2, → page 3 (the modulation page), → stays; ← back
    stick(&mut u, Button::LRight);
    assert_eq!(page(&u), 1, "{:?}", u.here());
    stick(&mut u, Button::LRight);
    assert_eq!(page(&u), 2);
    // past the last: the flow page (2026-11-27), then nothing further; back onto the settings
    stick(&mut u, Button::LRight);
    assert!(u.app.snd.flow.is_some(), "the flow page after the last");
    stick(&mut u, Button::LRight);
    assert!(u.app.snd.flow.is_some());
    stick(&mut u, Button::LLeft);
    assert!(u.app.snd.flow.is_none());
    stick(&mut u, Button::LLeft);
    stick(&mut u, Button::LLeft);
    assert_eq!(page(&u), 0);
    // the keyboard's P does the same
    u.app.key_down(Key::P, Mods::default(), false, u.now);
    u.app.key_up(Key::P);
    assert_eq!(page(&u), 1);
    // the sounds: on the cutoff, ↓ the next instrument, still on its cutoff; ↑ back
    u.on("cutoff");
    let lead = u.app.snd.inst;
    let list = instruments(&u.app.song);
    stick(&mut u, Button::LUp);
    assert_eq!(u.app.snd.inst, lead - 1, "{list:?}");
    let (_, name, ps) = u.app.snd_current();
    assert_ne!(name, "lead");
    assert_eq!(u.app.snd.param.map(|i| ps[i].key), Some("cutoff"), "{name} has a cutoff: the cursor stays on it");
    stick(&mut u, Button::LDown);
    assert_eq!(u.app.snd.inst, lead);
    assert_eq!(u.here().0, "cutoff");
    // turning away and back lands where the cursor was (and the stick no longer walks the settings, as the D-pad's ↑↓ did)
    let before = u.here();
    stick(&mut u, Button::LRight);
    assert_ne!(u.here(), before);
    stick(&mut u, Button::LLeft);
    assert_eq!(u.here(), before);
}
