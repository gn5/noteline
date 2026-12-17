//! Locked plugin settings (2026-11-27: lock any of a plugin's settings, the mix say, so it stays put while the
//! presets are explored): A (pad: LB) tapped on a setting of an effect's or an instrument's page locks it, again unlocks;
//! another preset (a Valhalla's preset file, a plugin's own factory preset) leaves a locked setting as it was; a padlock by
//! it; the song keeps the locks (`pluglock ch slot name`).

use noteline_core::app::Area;
use noteline_core::aufx::{self, files, What};
use noteline_core::model::*;
use noteline_core::sound::{AuInfo, AuParam};
use noteline_core::{view, App, Canvas, Key, Mods};

const SM: &str = "aufx:sMas:oDin";

fn press(a: &mut App, k: Key, now: f64) { a.act_down(k, Mods::default(), false, now); a.act_up(k); }
/// D (edit) held + an arrow.
fn edit(a: &mut App, k: Key, now: f64) { a.act_down(Key::X, Mods::default(), false, now); press(a, k, now); a.act_up(Key::X); }
fn item_at(a: &App, is: impl Fn(&aufx::Item) -> bool) -> usize {
    a.plug_panel(MASTER_CH, 0).unwrap().into_iter().flat_map(|g| g.items).position(|i| is(&i)).unwrap()
}
fn frame(a: &App, name: &str) {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, a, 1.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
}
fn param(a: &App, id: &str, name: &str) -> usize { a.shell.au_info[id].params.iter().position(|p| p.name == name).unwrap() }

/// Supermassive on the master, its page open, three preset files made up in the files' own format.
fn supermassive() -> App {
    let mut a = App::new(Song::demo());
    a.shell.sound_on = true;
    a.shell.au_effects = vec![(SM.into(), "ValhallaSupermassive".into())];
    let (info, said) = aufx::sample(SM).unwrap();
    a.shell.au_values.insert((MASTER_CH, 0), info.params.iter().map(|p| p.default).collect());
    a.shell.au_texts.insert((MASTER_CH, 0), said);
    a.shell.au_info.insert(SM.into(), info);
    let text = |mix: f32, fb: f32| format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\n<ValhallaSupermassive pluginVersion=\"2.0.0\" presetName=\"x\" Mix=\"{mix}\" Feedback=\"{fb}\"/>\n");
    let made: Vec<files::FilePreset> = [("Factory/ECHOES/Dotted/Carousel", 1.0, 0.7), ("Factory/ECHOES/Quarter-Note/Lift", 0.8, 0.2),
        ("Factory/REVERBS/A-Small/Room One", 0.3, 0.5)].iter().map(|(p, m, f)| files::preset(p, &text(*m, *f)).unwrap()).collect();
    a.shell.au_files.insert(SM.into(), std::sync::Arc::new(made));
    a.go_to(Area::Sounds);
    a.snd.inst = noteline_core::sound::instruments(&a.song).len() - 1;
    a.add_fx(MASTER_CH, 0);
    a.snd.plug = Some(0);
    press(&mut a, Key::Right, 1.0);
    a
}

#[test]
fn a_locked_mix_stays_while_the_preset_files_change() {
    let mut a = supermassive();
    let now = 1.0;
    let (mix, fb) = (param(&a, SM, "Mix"), param(&a, SM, "Feedback"));
    let value = |a: &App, i: usize| a.au_value(MASTER_CH, 0, i);
    // the first preset file, then the mix brought down a little
    a.snd.fx_at = item_at(&a, |i| i.what == What::Preset);
    edit(&mut a, Key::Up, now);
    assert_eq!(a.au_preset_name(MASTER_CH, 0), "Carousel");
    a.snd.fx_at = item_at(&a, |i| i.label == "MIX");
    for _ in 0..3 { edit(&mut a, Key::Left, now); }
    let mine = value(&a, mix);
    assert!(mine < 99.0, "the mix moved: {mine}");
    // A tapped (the keyboard's A, the link key): locked; the padlock by it
    a.key_down(Key::A, Mods::default(), false, now); a.key_up(Key::A);
    assert_eq!(a.song.plugins[&MASTER_CH][0].locks, ["Mix"]);
    assert!(a.plug_locked(MASTER_CH, 0, mix));
    assert!(!a.plug_locked(MASTER_CH, 0, fb));
    // the next presets: their feedback comes in, the mix stays, and the name has no "*" for it
    a.snd.fx_at = item_at(&a, |i| i.what == What::Preset);
    edit(&mut a, Key::Up, now);
    assert_eq!(a.song.plugins[&MASTER_CH][0].file, "Factory/ECHOES/Quarter-Note/Lift");
    assert_eq!(value(&a, mix), mine, "locked");
    let range = |a: &App, i: usize| { let p = &a.shell.au_info[SM].params[i]; (p.min, p.max) };
    let (lo, hi) = range(&a, fb);
    assert!((value(&a, fb) - (lo + 0.2 * (hi - lo))).abs() < 1e-3, "the preset's feedback");
    assert_eq!(a.au_preset_name(MASTER_CH, 0), "Lift");
    frame(&a, "204_plug_lock");
    edit(&mut a, Key::Right, now);
    assert_eq!(a.song.plugins[&MASTER_CH][0].file, "Factory/REVERBS/A-Small/Room One");
    assert_eq!(value(&a, mix), mine);
    // kept in the song
    let text = a.song.to_text();
    assert!(text.contains("pluglock 16 0 Mix"), "{text}");
    assert_eq!(Song::from_text(&text).unwrap().plugins, a.song.plugins);
    // A again on it: unlocked, the next preset brings its own mix
    a.snd.fx_at = item_at(&a, |i| i.label == "MIX");
    press(&mut a, Key::L, now);
    assert!(a.song.plugins[&MASTER_CH][0].locks.is_empty());
    a.snd.fx_at = item_at(&a, |i| i.what == What::Preset);
    edit(&mut a, Key::Left, now);
    let (lo, hi) = range(&a, mix);
    assert!((value(&a, mix) - (lo + 1.0 * (hi - lo))).abs() < 1e-3, "Carousel's mix");
    // A on PRESET or ON locks nothing
    press(&mut a, Key::L, now);
    assert!(a.song.plugins[&MASTER_CH][0].locks.is_empty());
}

#[test]
fn a_locked_setting_stays_when_a_plugins_own_preset_changes() {
    // Pianoteq's factory presets: a new one clears the song's settings over it, but the locked ones
    let mut a = App::new(Song::piano_demo());
    a.shell.sound_on = true;
    let p = |n: &str, d: f32| AuParam { name: n.into(), min: 0.0, max: 1.0, default: d, ..Default::default() };
    let id = "aumu:Pt9q:Mdrt";
    a.shell.au_info.insert(id.into(), AuInfo { params: vec![p("Volume", 0.5), p("Hammer Hardness", 0.4)],
        presets: vec![(5, "Bright".into()), (7, "Concert".into()), (9, "Jazz".into())] });
    a.shell.au_values.insert((0, 0), vec![0.8, 0.4]);
    a.go_to(Area::Sounds);
    a.snd.inst = 0;
    let now = 1.0;
    press(&mut a, Key::Right, now);                        // PRESET
    press(&mut a, Key::Down, now);                         // Volume
    edit(&mut a, Key::Left, now);
    edit(&mut a, Key::Left, now);
    assert!((a.au_value(0, 0, 0) - 0.78).abs() < 1e-4);
    press(&mut a, Key::Down, now);                         // Hammer Hardness, changed, not locked
    edit(&mut a, Key::Right, now);
    press(&mut a, Key::Up, now);
    press(&mut a, Key::L, now);
    assert_eq!(a.song.plugins[&0][0].locks, ["Volume"]);
    press(&mut a, Key::Up, now);                           // PRESET: the next
    edit(&mut a, Key::Up, now);
    let plug = &a.song.plugins[&0][0];
    assert!(plug.preset.is_some());
    assert_eq!(plug.params, [("Volume".to_string(), 0.78)], "the locked one stays over the preset, the other goes");
    frame(&a, "205_plug_lock_instrument");
}
