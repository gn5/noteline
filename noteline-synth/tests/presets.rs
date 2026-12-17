//! Presets (fixed in the engine, picked on the SOUNDS page; the song keeps only what is turned away from them) and
//! articulations (the ART fx: each instrument its own list), with the real engine. Frames go to target/frames.

use noteline_core::app::Area;
use noteline_core::model::{Fx, FxKind, Song};
use noteline_core::sound::{art_index, value, Fmt, ARTS};
use noteline_core::{view, App, Canvas, Key, Mods};
use noteline_synth::{articulations, params, Synth};

struct User { app: App, now: f64 }
impl User {
    fn new() -> User {
        let mut app = App::new(Song::metal_demo());
        app.shell.sound_on = true;
        app.shell.sound_params = params;
        app.shell.sound_arts = articulations;
        User { app, now: 1.0 }
    }
    fn press(&mut self, k: Key) { self.app.act_down(k, Mods::default(), false, self.now); self.app.act_up(k); self.now += 0.01; }
    fn hold(&mut self, h: Key, keys: &[Key]) {
        self.app.act_down(h, Mods::default(), false, self.now);
        for k in keys { self.press(*k); }
        self.app.act_up(h);
    }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
    fn here(&self) -> (&'static str, f32) {
        let (ch, name, ps) = self.app.snd_current();
        let p = &ps[self.app.snd.param.unwrap()];
        (p.key, value(&self.app.song, ch, name, p))
    }
    /// The song's settings on a channel.
    fn set_on(&self, ch: u8) -> Vec<(String, f32)> { self.app.song.sound_set.iter().filter(|((c, _), _)| *c == ch).map(|((_, k), v)| (k.clone(), *v)).collect() }
}

fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt() }

/// A note on `ch` (with CC 22 = `art`, the player's articulation) through a synth following `song`: left channel.
fn take(song: &Song, ch: u8, note: u8, art: u8) -> Vec<f32> {
    let mut s = Synth::new(48000.0);
    s.follow(song);
    let (mut l, mut r) = (vec![0.0; 24000], vec![0.0; 24000]);
    s.render_events(&mut l, &mut r, &[(0, [0xB0 | ch, 22, art]), (0, [0x90 | ch, note, 110]), (12000, [0x80 | ch, note, 0])]);
    l
}

#[test]
fn a_preset_is_picked_from_a_fixed_list_and_changes_sit_on_top_of_it() {
    let mut u = User::new();
    u.app.go_to(Area::Sounds);
    while u.app.snd_current().1 != "bass" { u.press(Key::Down); }
    u.press(Key::Right);
    assert_eq!(u.here(), ("preset", 0.0));
    let Fmt::Pick(names) = u.app.snd_current().2[0].fmt else { panic!("PRESET is a list") };
    assert!(names.len() >= 6, "{names:?}");
    let plain = take(&u.app.song, 1, 28, 0);
    // a change made on the first preset…
    u.app.song.sound_set.insert((1, "bass.drive".into()), 30.0);
    // …goes with it: X+↑ the next preset as the list shows them, in subgroups (heavy: grit saw, metal growl …), whose
    // values are now the defaults
    u.hold(Key::X, &[Key::Up]);
    assert_eq!(u.here(), ("preset", 3.0));
    assert_eq!(u.set_on(1), vec![("bass.preset".to_string(), 3.0)]);
    let ps = u.app.snd_current().2;
    assert!(std::ptr::eq(ps, params("bass", 3)));
    assert!(ps.iter().zip(params("bass", 0)).any(|(a, b)| a.default != b.default), "a preset sets something");
    assert!(ps.iter().zip(params("bass", 0)).all(|(a, b)| a.key == b.key), "the same settings in the same order");
    // the synth plays it
    let picked = take(&u.app.song, 1, 28, 0);
    assert!(plain.iter().zip(&picked).any(|(a, b)| (a - b).abs() > 1e-3), "another sound");
    // a change on it is kept against the preset's value; BKSP takes it back to the preset's, not the old default
    u.press(Key::Down);                                  // below PRESET: the FILTER's first setting
    let (key, v0) = u.here();
    u.hold(Key::X, &[Key::Up]);
    assert_ne!(u.here().1, v0);
    assert_eq!(u.set_on(1).len(), 2, "preset + {key}");
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(back.sound_set, u.app.song.sound_set, "the song text keeps both");
    u.press(Key::Backspace);
    assert_eq!(u.here(), (key, v0));
    u.press(Key::Up);
    u.frame("150_sounds_preset");
    // the popup: the subgroups as tabs, the presets of the one shown by name
    u.app.act_down(Key::X, Mods::default(), false, u.now);
    let p = view::popup(&u.app).unwrap();
    assert_eq!(p.tabs, ["heavy", "electric", "synth", "moving", "fusion", "matriarch", "pad still", "pad slow"]);
    assert_eq!((p.title.as_str(), p.tabs[p.tab].as_str(), p.items[p.cur].0.as_str(), p.items.len()), ("PRESET", "heavy", "metal growl", 5));
    // X+→: the next subgroup, at its first preset
    u.press(Key::Right);
    assert_eq!(u.here(), ("preset", 1.0));
    let p = view::popup(&u.app).unwrap();
    assert_eq!((p.tabs[p.tab].as_str(), p.items[p.cur].0.as_str()), ("electric", "pick bass"));
    u.frame("151_popup_presets");
    // X+↓ from a subgroup's first: the last of the one before (the shown order runs on); X+← at the first subgroup stays
    u.press(Key::Down);
    assert_eq!(u.here(), ("preset", names.iter().position(|n| *n == "vel growl").unwrap() as f32));
    u.press(Key::Left); u.press(Key::Left);
    assert_eq!(u.here(), ("preset", 0.0));
    u.app.act_up(Key::X);
    // BKSP on PRESET: the first again, and nothing of the channel's left in the song
    u.press(Key::Backspace);
    assert_eq!(u.here(), ("preset", 0.0));
    assert!(u.set_on(1).is_empty());
}

#[test]
fn every_sound_has_presets_and_each_one_sounds() {
    for s in ["lead", "guitar", "bass", "clean", "fretless", "synth", "macro", "wave", "chip", "keys", "drums"] {
        let idx = noteline_core::model::SOUNDS.iter().position(|x| *x == s).unwrap() as u8;
        let Fmt::Pick(names) = params(s, 0)[0].fmt else { panic!("{s}: PRESET first") };
        let note = if s == "drums" { 38 } else { params(s, 0)[1].note };
        for (p, name) in names.iter().enumerate() {
            let mut song = Song::metal_demo();
            for t in &mut song.tracks { t.sound = 0; }
            song.tracks[0].sound = idx;
            song.sound_set.clear();
            if p > 0 { song.sound_set.insert((song.tracks[0].ch, format!("{s}.preset")), p as f32); }
            let x = take(&song, song.tracks[0].ch, note, 0);
            let level = rms(&x[..12000]);
            assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 1.0), "{s} {name}");
            assert!(level > 0.003, "{s} {name} is silent: {level}");
        }
    }
}

#[test]
fn old_songs_keep_their_sound_the_first_preset_is_the_sound_as_it_was() {
    // the wave sound's old PRESET (its tables) is the new one: a song saying "wave.preset 3" still plays brass
    assert_eq!(match params("wave", 3)[0].fmt { Fmt::Pick(n) => n[3], _ => "" }, "brass");
    assert_eq!(params("wave", 3).iter().find(|p| p.key == "table").map(|p| p.default), Some(3.0));
    // the others' first preset is the sound as designed before presets (a few of its values, and the new settings at
    // what the old engine did: two copies, no sync, no pitch envelope, no LFO wobble, no noise)
    let d = |s: &str, k: &str| params(s, 0).iter().find(|p| p.key == k).map(|p| p.default);
    assert_eq!((d("guitar", "drive"), d("lead", "detune"), d("bass", "cutoff"), d("drums", "kick_level")), (Some(45.0), Some(9.0), Some(450.0), Some(0.0)));
    for s in ["lead", "guitar", "bass", "clean", "fretless", "synth"] {
        assert_eq!([d(s, "unison"), d(s, "sync"), d(s, "p_env"), d(s, "pwm"), d(s, "lfo_cut"), d(s, "noise")], [Some(2.0), Some(0.0), Some(0.0), Some(0.0), Some(0.0), Some(0.0)], "{s}");
    }
}

#[test]
fn an_articulation_comes_from_the_instruments_own_list_and_changes_the_note() {
    let mut u = User::new();
    // the bass column (channel 1): its articulations make the ART row of the fx kinds map
    let vi = u.app.song.tracks.iter().position(|t| t.ch == 1).unwrap();
    u.app.go_to(Area::Pattern);
    u.app.cur_v = vi;
    let row = (0..u.app.voice(vi).rows.len()).find(|s| u.app.voice(vi).note_at_row(*s).is_some()).unwrap();
    u.app.set_row(row);
    let arts = articulations("bass");
    assert_eq!(u.app.col_arts(vi), arts);
    assert!(arts.len() >= 4);
    let map = u.app.fx_map_rows();
    let art_rows: Vec<&(&str, Vec<Fx>)> = map.iter().filter(|r| r.0 == "ART").collect();
    assert_eq!(art_rows.iter().map(|r| r.1.len()).sum::<usize>(), arts.len());
    // on the "+" fx slot, the map open on the ART row's first cell: X picks it
    u.app.cur_fx = Some(u.app.note_at().unwrap().fx.len());
    let r = map.iter().position(|r| r.0 == "ART").unwrap();
    u.app.fx_map = Some((r, 0));
    u.frame("152_fx_map_articulations");
    u.press(Key::X);
    let f = *u.app.note_at().unwrap().fx.last().unwrap();
    assert_eq!((f.kind, f.val), (FxKind::Art, arts[0] as i32));
    assert_eq!(f.label(), ARTS[arts[0] as usize].0);
    // X+→ on it: the bass's next articulation (not the whole list's)
    u.hold(Key::X, &[Key::Right]);
    assert_eq!(u.app.note_at().unwrap().fx.last().unwrap().val, arts[1] as i32);
    // saved as "X n" ("A" is the rolled chord), both kept apart through the text
    assert_eq!((FxKind::Art.code(), FxKind::Arp.code()), ("X", "A"));
    let art = format!(" X {}", arts[1]);
    let text = u.app.song.to_text().replacen(&art, &format!(" A 30{art}"), 1);
    let back = Song::from_text(&text).unwrap();
    assert_eq!(back.to_text(), text);
    let n = back.patterns.iter().flat_map(|p| p.iter()).flat_map(|v| v.notes.values()).find(|n| n.fx.len() >= 2 && n.fx[0].kind == FxKind::Arp).unwrap();
    assert_eq!(n.fx[1], Fx { kind: FxKind::Art, val: arts[1] as i32 });
    // a CC column / a MIDI column has none
    u.app.song.tracks[vi].sound = 0;
    assert!(u.app.col_arts(vi).is_empty());
    // the engine: a ghost is much quieter than the plain note, a slide in starts lower
    let song = Song::metal_demo();
    let ghost = art_index("ghost").unwrap() as u8 + 1;
    assert!(arts.contains(&(ghost - 1)));
    let (plain, soft) = (rms(&take(&song, 1, 28, 0)), rms(&take(&song, 1, 28, ghost)));
    assert!(soft < plain * 0.5, "ghost {soft} vs {plain}");
    // an articulation the instrument doesn't have plays plain
    let flam = art_index("flam").unwrap() as u8 + 1;
    assert_eq!(take(&song, 1, 28, flam), take(&song, 1, 28, 0));
    // the drums: a flam is two hits
    let hits = |x: &[f32]| x.windows(480).step_by(480).filter(|w| rms(w) > 0.02).count();
    let (one, two) = (take(&song, 9, 38, 0), take(&song, 9, 38, flam));
    assert!(rms(&two[..2400]) > 0.0 && hits(&two) >= hits(&one), "flam");
}
