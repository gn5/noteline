//! Locked settings on the built-in sounds (2026-11-27: the plugin locks in our own engines too): A (pad: LB)
//! tapped on a SOUNDS setting locks it, again unlocks; another preset leaves a locked setting as it was (its other
//! settings the preset's own); a padlock by it; the song keeps the locks (`lock ch sound.key`).

use noteline_core::model::Song;
use noteline_core::sound::{instruments, value, Fmt, PRESET_KEY};
use noteline_core::{view, App, Canvas, Key, Mods};
use noteline_synth::params;

fn press(a: &mut App, k: Key, now: f64) { a.act_down(k, Mods::default(), false, now); a.act_up(k); }
/// D (edit) held + an arrow.
fn edit(a: &mut App, k: Key, now: f64) { a.act_down(Key::X, Mods::default(), false, now); press(a, k, now); a.act_up(Key::X); }

#[test]
fn a_locked_setting_stays_while_the_presets_change() {
    let mut a = App::new(Song::metal_demo());
    a.shell.sound_on = true;
    a.shell.sound_params = params; a.shell.sound_arts = noteline_synth::articulations; a.shell.shapes = noteline_synth::SHAPES;
    let now = 1.0;
    a.go_to(noteline_core::app::Area::Sounds);
    a.snd.inst = instruments(&a.song).iter().position(|(_, s)| *s == "lead").expect("a lead in the metal demo");
    let (ch, name, ps) = a.snd_current();
    let at = |a: &App, key: &str| a.snd_current().2.iter().position(|p| p.key == key).unwrap();
    let get = |a: &App, key: &str| { let (ch, name, ps) = a.snd_current(); value(&a.song, ch, name, &ps[at(a, key)]) };
    // the delay's mix set by hand, then locked (the keyboard's A, the link key)
    a.snd.param = Some(at(&a, "d_mix"));
    for _ in 0..3 { edit(&mut a, Key::Right, now); }
    let mine = get(&a, "d_mix");
    assert_ne!(mine, ps[at(&a, "d_mix")].default);
    a.key_down(Key::A, Mods::default(), false, now); a.key_up(Key::A);
    assert!(a.snd_locked(ch, name, "d_mix"));
    assert!(a.song.sound_locks.contains(&(ch, "lead.d_mix".to_string())));
    a.snd.param = Some(at(&a, "reverb"));
    edit(&mut a, Key::Right, now);                         // the reverb changed, not locked
    // PRESET: A there locks nothing; D + ↑ the next presets: theirs, but the delay's mix
    a.snd.param = Some(at(&a, PRESET_KEY));
    press(&mut a, Key::L, now);
    assert_eq!(a.song.sound_locks.len(), 1);
    let Fmt::Pick(names) = ps[at(&a, PRESET_KEY)].fmt else { panic!() };
    let mut seen_other_mix = false;
    for _ in 0..names.len().min(12) {
        edit(&mut a, Key::Up, now);
        let preset = noteline_core::sound::preset_of(&a.song, ch, name);
        let ps = a.params_of(ch, name);
        assert_eq!(get(&a, "d_mix"), mine, "preset {}: the locked mix stays", names[preset]);
        assert_eq!(get(&a, "reverb"), ps[at(&a, "reverb")].default, "preset {}: its own reverb", names[preset]);
        seen_other_mix |= ps[at(&a, "d_mix")].default != mine;
    }
    assert!(seen_other_mix, "a preset whose own mix differs");
    assert!(noteline_core::sound::preset_of(&a.song, ch, name) > 0);
    // BKSP on PRESET (the first): the mix still stays
    press(&mut a, Key::Backspace, now);
    assert_eq!(noteline_core::sound::preset_of(&a.song, ch, name), 0);
    assert_eq!(get(&a, "d_mix"), mine);
    // the padlock by it
    a.snd.param = Some(at(&a, "d_mix"));
    let mut c = Canvas::new(view::W, view::H, 2.0);
    a.update(now);
    view::draw(&mut c, &a, now);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write("../target/frames/206_sound_lock.png", c.to_png()).unwrap();
    // kept in the song
    let text = a.song.to_text();
    assert!(text.contains(&format!("lock {ch} lead.d_mix")), "{text}");
    assert_eq!(Song::from_text(&text).unwrap().sound_locks, a.song.sound_locks);
    // A again: unlocked, the next preset brings its own mix
    press(&mut a, Key::L, now);
    assert!(a.song.sound_locks.is_empty());
    a.snd.param = Some(at(&a, PRESET_KEY));
    for _ in 0..names.len().min(12) {
        edit(&mut a, Key::Up, now);
        let ps = a.params_of(ch, name);
        assert_eq!(get(&a, "d_mix"), ps[at(&a, "d_mix")].default);
    }
}
