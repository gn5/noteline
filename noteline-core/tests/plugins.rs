//! Audio Units in the song: kept in its text, picked on the tracks page (SOUND: built-in sounds then
//! instruments; AU FX: effects), and the piano demo. The hosting itself is the standalone app's (au.rs).

use noteline_core::app::{Area, TrkField};
use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Mods};

fn app_with_units(song: Song) -> App {
    let mut a = App::new(song);
    a.shell.sound_on = true;
    a.shell.au_instruments = vec![("aumu:Pt9q:Mdrt".into(), "Pianoteq 9".into()), ("aumu:Vita:Tyte".into(), "Vital".into())];
    a.shell.au_effects = vec![("aufx:plat:oDin".into(), "ValhallaPlate".into()), ("aufx:sMas:oDin".into(), "ValhallaSupermassive".into())];
    a
}

#[test]
fn the_piano_demo_plays_one_channel_through_pianoteq_and_supermassive() {
    let s = Song::piano_demo();
    assert_eq!((s.patterns.len(), s.tracks.len(), s.seq.len()), (1, 4, 1));
    assert!(s.tracks.iter().all(|t| t.ch == 0 && t.sound == 0), "four columns into channel 1, no built-in sound");
    let chain = &s.plugins[&0];
    assert_eq!(chain.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["aumu:Pt9q:Mdrt", "aufx:sMas:oDin"]);
    assert_eq!(chain[0].preset, Some(7));
    // kept in the song text, with the preset and settings
    let back = Song::from_text(&s.to_text()).unwrap();
    assert_eq!(back.plugins, s.plugins);
    assert!(s.to_text().contains("plugin 0 aumu:Pt9q:Mdrt Pianoteq 9"));
    assert!(s.to_text().contains("plugparam 0 1 0.35 Mix"));
}

#[test]
fn a_code_with_a_space_survives_the_text() {
    let mut s = Song::demo();
    s.plugins.insert(3, vec![Plug::new("aumu:ab c:xyz ", "Some Synth"), Plug::new("aufx:dLay:oDin", "ValhallaDelay")]);
    let back = Song::from_text(&s.to_text()).unwrap();
    assert_eq!(back.plugins[&3][0].id, "aumu:ab c:xyz ");
    assert_eq!(back.plugins[&3][0].name, "Some Synth");
}

#[test]
fn the_tracks_page_picks_audio_units_after_the_built_in_sounds() {
    let mut a = app_with_units(Song::demo());
    let now = 1.0;
    a.go_to(Area::Tracks);
    a.trk.cur = 0; a.trk.field = TrkField::Sound;
    let ch = a.song.tracks[0].ch;
    // from the last built-in sound one more step: the first Audio Unit
    a.song.tracks[0].sound = (SOUNDS.len() - 1) as u8;
    a.act_down(Key::X, Mods::default(), false, now);
    let p = view::popup(&a).unwrap();
    assert_eq!(p.items.len(), SOUNDS.len() + 2);
    assert_eq!(p.items[SOUNDS.len()], ("Pianoteq 9".to_string(), "Audio Unit".to_string()));
    a.act_down(Key::Up, Mods::default(), false, now); a.act_up(Key::Up);
    assert_eq!(a.song.plugins[&ch][0].name, "Pianoteq 9");
    assert_eq!(a.song.tracks[0].sound, 0, "the built-in sound goes back to none");
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, &a, now);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write("../target/frames/104_tracks_au_sound.png", c.to_png()).unwrap();
    a.act_up(Key::X);
    // AU FX: an effect after it, then another, then none
    a.trk.field = TrkField::Fx;
    a.act_down(Key::X, Mods::default(), false, now);
    for _ in 0..2 { a.act_down(Key::Up, Mods::default(), false, now); a.act_up(Key::Up); }
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, &a, now);
    std::fs::write("../target/frames/105_tracks_au_fx.png", c.to_png()).unwrap();
    a.act_up(Key::X);
    assert_eq!(a.song.plugins[&ch].iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Pianoteq 9", "ValhallaSupermassive"]);
    a.act_down(Key::X, Mods::default(), false, now);
    a.act_down(Key::Up, Mods::default(), false, now); a.act_up(Key::Up);   // round to none
    a.act_up(Key::X);
    assert_eq!(a.song.plugins[&ch].len(), 1);
    // back to a built-in sound: the channel's Audio Units go
    a.trk.field = TrkField::Sound;
    a.act_down(Key::X, Mods::default(), false, now);
    a.act_down(Key::Down, Mods::default(), false, now); a.act_up(Key::Down);
    a.act_up(Key::X);
    assert!(!a.song.plugins.contains_key(&ch));
    assert_eq!(a.song.tracks[0].sound as usize, SOUNDS.len() - 1);
}

#[test]
fn no_audio_units_no_au_fx_field() {
    let mut a = App::new(Song::demo());
    a.shell.sound_on = true;
    assert_eq!(a.trk_fields(), 9);
    a.shell.au_effects = vec![("aufx:x:y".into(), "X".into())];
    assert_eq!(a.trk_fields(), 10);
}

#[test]
fn the_sounds_page_sets_a_plugins_preset_and_settings() {
    use noteline_core::sound::{self, AuInfo, AuParam};
    let mut a = app_with_units(Song::piano_demo());
    let now = 1.0;
    let p = |n: &str, d: f32| AuParam { name: n.into(), min: 0.0, max: 1.0, default: d, ..Default::default() };
    a.shell.au_info.insert("aumu:Pt9q:Mdrt".into(), AuInfo { params: vec![p("Volume", 0.5), p("Hammer Hardness", 0.4)], presets: vec![(5, "Bright"), (7, "Concert"), (9, "Jazz")].into_iter().map(|(n, s)| (n, s.to_string())).collect() });
    a.shell.au_info.insert("aufx:sMas:oDin".into(), AuInfo { params: vec![p("Mix", 0.5), p("Feedback", 0.5)], presets: vec![] });
    a.shell.au_values.insert((0, 0), vec![0.8, 0.4]);
    // the channel is listed by its plugin
    assert_eq!(sound::instruments(&a.song)[0], (0, sound::AU));
    a.go_to(Area::Sounds);
    a.snd.inst = 0;
    // → into the plugins: the instrument's PRESET row; X+↑ the next preset, its settings in the song go
    a.song.plugins.get_mut(&0).unwrap()[0].params.push(("Volume".into(), 0.3));
    a.act_down(Key::Right, Mods::default(), false, now); a.act_up(Key::Right);
    a.act_down(Key::X, Mods::default(), false, now);
    let pop = view::popup(&a).expect("a popup of the presets");
    assert_eq!(pop.items.len(), 3);
    a.act_down(Key::Up, Mods::default(), false, now); a.act_up(Key::Up);
    a.act_up(Key::X);
    assert_eq!(a.song.plugins[&0][0].preset, Some(9));
    assert!(a.song.plugins[&0][0].params.is_empty());
    // ↓ Volume: what the plugin plays (0.8) until the song sets it; X+→ a hundredth, X+↑ ten
    a.act_down(Key::Down, Mods::default(), false, now); a.act_up(Key::Down);
    assert_eq!(a.au_value(0, 0, 0), 0.8);
    a.act_down(Key::X, Mods::default(), false, now);
    a.act_down(Key::Right, Mods::default(), false, now); a.act_up(Key::Right);
    a.act_down(Key::Up, Mods::default(), false, now); a.act_up(Key::Up);
    a.act_up(Key::X);
    assert!((a.au_value(0, 0, 0) - 0.91).abs() < 1e-4);
    // (2026-11-27) the reverb is a row of its own under the piano: ← out to the list, ↓ onto it, → its face, on its MIX, from
    // the song (0.35)
    while a.snd.param.is_some() { a.act_down(Key::Left, Mods::default(), false, now); a.act_up(Key::Left); }
    a.act_down(Key::Down, Mods::default(), false, now); a.act_up(Key::Down);
    assert_eq!(a.snd.plug, Some(1));
    a.act_down(Key::Right, Mods::default(), false, now); a.act_up(Key::Right);
    let items: Vec<_> = a.plug_panel(0, 1).unwrap().into_iter().flat_map(|g| g.items).collect();
    assert_eq!(items[a.snd.fx_at].label, "MIX", "a Valhalla's one page, on its first knob");
    assert_eq!(a.au_value(0, 1, 0), 0.35);
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, &a, now);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write("../target/frames/106_sounds_au.png", c.to_png()).unwrap();
    // BKSP gives it back to the plugin
    a.act_down(Key::Backspace, Mods::default(), false, now); a.act_up(Key::Backspace);
    assert!(!a.song.plugins[&0][1].params.iter().any(|(k, _)| k == "Mix"));
    // the song keeps the rest
    let back = Song::from_text(&a.song.to_text()).unwrap();
    assert_eq!(back.plugins, a.song.plugins);
    // ← back to the list
    a.act_down(Key::Left, Mods::default(), false, now); a.act_up(Key::Left);
    assert!(a.snd.param.is_none());
}

#[test]
fn d_opens_a_plugins_own_window_and_its_saved_state_stays_in_the_song() {
    let mut a = app_with_units(Song::piano_demo());
    let now = 1.0;
    let tap = |a: &mut App, k: Key| { a.key_down(k, Mods::default(), false, now); a.key_up(k); };
    a.go_to(Area::Sounds);
    a.snd.inst = 0;
    // on the list: the instrument's window
    tap(&mut a, Key::D);
    assert_eq!(a.shell.au_window.take(), Some((0, 0)));
    // (2026-11-27) the reverb, a row of its own under the piano: D on it opens its window
    a.shell.au_info.insert("aumu:Pt9q:Mdrt".into(), Default::default());
    a.shell.au_info.insert("aufx:sMas:oDin".into(), Default::default());
    tap(&mut a, Key::Down);
    assert_eq!(a.snd.plug, Some(1));
    tap(&mut a, Key::D);
    assert_eq!(a.shell.au_window.take(), Some((0, 1)));
    // → its page (one page: no settings reported, so ON and PRESET only), on ON: D flips it (the reverb bypassed), not the window
    tap(&mut a, Key::Right);
    assert_eq!(a.plug_cur(0, 1).0, noteline_core::aufx::What::On);
    tap(&mut a, Key::D);
    assert_eq!(a.shell.au_window, None);
    assert!(a.song.plugins[&0][1].bypass);
    assert!(a.song.to_text().contains("plugbypass 0 1"));
    assert_eq!(Song::from_text(&a.song.to_text()).unwrap().plugins, a.song.plugins);
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, &a, now);
    std::fs::write("../target/frames/108_sounds_au_bypass.png", c.to_png()).unwrap();
    tap(&mut a, Key::D);
    assert!(!a.song.plugins[&0][1].bypass);
    // ↓ PRESET: D opens its window
    tap(&mut a, Key::Down);
    tap(&mut a, Key::D);
    assert_eq!(a.shell.au_window.take(), Some((0, 1)));
    // D held with an arrow is an edit, not the window
    a.key_down(Key::D, Mods::default(), false, now);
    a.key_down(Key::Up, Mods::default(), false, now); a.key_up(Key::Up);
    a.key_up(Key::D);
    assert_eq!(a.shell.au_window, None);
    // the window saved its state: the song names it, and keeps it
    a.song.plugins.get_mut(&0).unwrap()[1].state = "4aea3b04178c23e0".into();
    let text = a.song.to_text();
    assert!(text.contains("plugstate 0 1 4aea3b04178c23e0"));
    assert_eq!(Song::from_text(&text).unwrap().plugins, a.song.plugins);
    // its header says the window is open
    a.shell.au_open = Some((0, 1));
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, &a, now);
    std::fs::write("../target/frames/107_sounds_au_window.png", c.to_png()).unwrap();
}
