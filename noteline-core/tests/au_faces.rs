//! Audio Unit effects as the tracker's own (2026-11-27): each under its instrument on the SOUNDS list (the master's too),
//! added and taken out there, its own page: the plugin's face drawn, edited with the same keys as the built-in sounds,
//! then all its settings; a Valhalla's (2026-11-27) one page, its settings in groups and its face small under them. The plugins are stood in for by what they reported (`aufx::sample`).

use noteline_core::app::{Area, ADD_FX};
use noteline_core::aufx::{self, What};
use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Mods};

fn app_with_effects() -> App {
    let mut a = App::new(Song::demo());
    a.shell.sound_on = true;
    let names = ["ValhallaSupermassive", "ValhallaDelay", "ValhallaPlate", "ValhallaFutureVerb", "BigSky", "Blackhole (No MIDI)"];
    a.shell.au_effects = aufx::FACES.iter().zip(names).map(|(f, n)| (f.id.to_string(), n.to_string())).collect();
    for f in aufx::FACES {
        let (info, _) = aufx::sample(f.id).unwrap();
        a.shell.au_info.insert(f.id.to_string(), info);
    }
    a
}
/// The plugin's own values and words at its defaults (as its rack would report them), for the effect at `slot`.
fn plugin_reports(a: &mut App, ch: u8, slot: usize) {
    let id = a.song.plugins[&ch][slot].id.clone();
    let (info, said) = aufx::sample(&id).unwrap();
    a.shell.au_values.insert((ch, slot), info.params.iter().map(|p| p.default).collect());
    a.shell.au_texts.insert((ch, slot), said);
}
/// On a Valhalla's one page: the setting the cursor is on, and where the one named so is.
fn item(a: &App, ch: u8, slot: usize) -> aufx::Item { a.plug_panel(ch, slot).unwrap().into_iter().flat_map(|g| g.items).nth(a.snd.fx_at).unwrap() }
fn item_at(a: &App, ch: u8, slot: usize, is: impl Fn(&aufx::Item) -> bool) -> usize { a.plug_panel(ch, slot).unwrap().into_iter().flat_map(|g| g.items).position(|i| is(&i)).unwrap() }
fn press(a: &mut App, k: Key, now: f64) { a.act_down(k, Mods::default(), false, now); a.act_up(k); }
fn frame(a: &App, name: &str) {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, a, 1.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
}

#[test]
fn an_effect_goes_on_the_master_from_the_list_and_gets_its_own_page() {
    let mut a = app_with_effects();
    let now = 1.0;
    a.go_to(Area::Sounds);
    a.snd.inst = noteline_core::sound::instruments(&a.song).len() - 1;     // the master
    let rows = a.snd_rows();
    assert_eq!(rows.last(), Some(&(a.snd.inst, Some(ADD_FX))), "the add row under the master");
    // down onto the add row: ←→ choose among the installed effects before anything goes in (round: ← from the first is
    // the last), D tapped puts the chosen one in (Supermassive), the cursor on it
    press(&mut a, Key::Down, now);
    assert_eq!(a.snd.plug, Some(ADD_FX));
    press(&mut a, Key::Right, now);
    press(&mut a, Key::Right, now);
    assert_eq!(a.snd.fx_pick, 2);
    assert!(!a.song.plugins.contains_key(&MASTER_CH), "choosing puts nothing in");
    for _ in 0..2 { press(&mut a, Key::Left, now); }
    press(&mut a, Key::Left, now);
    assert_eq!(a.snd.fx_pick, 5, "round to the last");
    press(&mut a, Key::Right, now);
    // D held: the list of installed effects, the chosen one current
    a.act_down(Key::X, Mods::default(), false, now);
    let pop = view::popup(&a).expect("the installed effects");
    assert_eq!((pop.title.as_str(), pop.items.len(), pop.cur), ("AU EFFECT", 6, 0));
    a.act_up(Key::X);
    assert!(!a.song.plugins.contains_key(&MASTER_CH), "D held and let go without arrows: nothing chosen, nothing in");
    a.key_down(Key::D, Mods::default(), false, now); a.key_up(Key::D);
    assert_eq!(a.song.plugins[&MASTER_CH][0].id, "aufx:sMas:oDin");
    assert_eq!(a.snd.plug, Some(0));
    assert!(Song::from_text(&a.song.to_text()).unwrap().plugins[&MASTER_CH][0].id == "aufx:sMas:oDin", "kept in the song");
    plugin_reports(&mut a, MASTER_CH, 0);
    frame(&a, "190_au_list");
    // → into its page (one page, 2026-11-27): the first knob (MIX), D + → a step: 50.0 % → 51.0 %
    press(&mut a, Key::Right, now);
    assert_eq!(item(&a, MASTER_CH, 0).label, "MIX");
    let What::Param(mix) = item(&a, MASTER_CH, 0).what else { panic!() };
    assert_eq!(a.au_display(MASTER_CH, 0, mix), "50.0 %");
    a.act_down(Key::X, Mods::default(), false, now);
    a.act_down(Key::Right, Mods::default(), false, now); a.act_up(Key::Right);
    a.act_up(Key::X);
    assert_eq!(a.au_display(MASTER_CH, 0, mix), "51.0 %");
    assert_eq!(a.song.plugins[&MASTER_CH][0].params, vec![("Mix".to_string(), 0.51)]);
    // the groups in columns: MAIN (ON PRESET MODE) and MIX, then DELAY and FEEDBACK, then MOD and EQ; → the next
    // column's nearest (FEEDBACK, beside MIX), ↑ up it to DELAY's sync and DELAY, ← back to the first column, ← out
    let gs: Vec<String> = a.plug_panel(MASTER_CH, 0).unwrap().iter().map(|g| g.title.clone()).collect();
    assert_eq!(gs, ["MAIN", "MIX", "DELAY", "FEEDBACK", "MOD", "EQ"]);
    press(&mut a, Key::Right, now);
    assert_eq!(item(&a, MASTER_CH, 0).label, "FEEDBACK");
    for _ in 0..3 { press(&mut a, Key::Up, now); }
    assert_eq!(item(&a, MASTER_CH, 0).label, "DELAY");
    press(&mut a, Key::Up, now);
    assert_eq!(item(&a, MASTER_CH, 0).label, "DELAY", "the top of its column");
    assert_eq!(a.au_display(MASTER_CH, 0, 3), "300.0 ms");
    frame(&a, "191_au_supermassive");
    press(&mut a, Key::Left, now);
    assert_eq!(item(&a, MASTER_CH, 0).label, "ON");
    press(&mut a, Key::Left, now);
    assert!(a.snd.param.is_none(), "out onto the list");
    press(&mut a, Key::Right, now);
    // the mode: a list stepped by name
    let mode = a.shell.au_info["aufx:sMas:oDin"].params.iter().position(|p| p.name == "Mode").unwrap();
    assert_eq!(a.au_display(MASTER_CH, 0, mode), "Gemini");
    a.snd.fx_at = item_at(&a, MASTER_CH, 0, |i| i.what == What::Param(mode));
    a.act_down(Key::X, Mods::default(), false, now);
    a.act_down(Key::Up, Mods::default(), false, now); a.act_up(Key::Up);
    a.act_up(Key::X);
    assert_eq!(a.au_display(MASTER_CH, 0, mode), "Hydra");
    // one page: no second one (U / P leave the cursor be); ↓ from MODE the group under it (MIX), at the foot it stays
    a.key_down(Key::P, Mods::default(), false, now); a.key_up(Key::P);    // the keyboard's P (pad: left stick →)
    assert!(!a.snd.fx_list);
    assert_eq!(item(&a, MASTER_CH, 0).what, What::Param(mode));
    for _ in 0..3 { press(&mut a, Key::Down, now); }
    assert_eq!(item(&a, MASTER_CH, 0).label, "WIDTH");
    // every setting there but CLEAR (a button) and the delay in notes (shown in DELAY's place when synced)
    let n = a.plug_panel(MASTER_CH, 0).unwrap().iter().map(|g| g.items.len()).sum::<usize>();
    assert_eq!(n, 2 + 14 - 2, "ON, PRESET and 12 of its 14 settings");
    // ValhallaDelay: what its window doesn't show in MORE, going on into the next column
    a.add_fx(MASTER_CH, 1);
    plugin_reports(&mut a, MASTER_CH, 1);
    a.snd.plug = Some(1);
    a.snd.param = None;
    press(&mut a, Key::Right, now);
    let gs = a.plug_panel(MASTER_CH, 1).unwrap();
    let more = gs.iter().find(|g| g.title == "MORE").unwrap();
    assert!(more.items.iter().any(|i| i.label == "PITCH SHIFT") && !more.items.iter().any(|i| i.label.starts_with("RESERVED")));
    let (placed, cols) = aufx::panel_layout(&gs);
    assert!(placed.iter().filter(|p| p.title == "MORE").count() == 2 && cols == 6);
    for _ in 0..5 { press(&mut a, Key::Right, now); }
    assert_eq!(placed.iter().find(|p| p.items.iter().any(|(i, _)| *i == a.snd.fx_at)).unwrap().col, 5, "→ walks to the last column");
    frame(&a, "192_au_settings");
    a.snd.plug = Some(0);
    a.remove_fx(MASTER_CH, 1);
    a.snd.plug = Some(0);
    // BKSP on the list takes it out
    a.snd.param = None;
    a.act_down(Key::Backspace, Mods::default(), false, now); a.act_up(Key::Backspace);
    assert!(!a.song.plugins.contains_key(&MASTER_CH));
    assert_eq!(a.snd.plug, None);
}

#[test]
fn every_face_draws() {
    let mut a = app_with_effects();
    a.go_to(Area::Sounds);
    a.snd.inst = noteline_core::sound::instruments(&a.song).len() - 1;
    for (k, f) in aufx::FACES.iter().enumerate() {
        a.add_fx(MASTER_CH, k);
        plugin_reports(&mut a, MASTER_CH, k);
        a.snd.plug = Some(k);
        a.snd.param = Some(0);
        a.snd.fx_list = false;
        let spots = a.plug_spots(MASTER_CH, k);
        a.snd.fx_at = spots.iter().position(|s| s.editable()).unwrap();
        assert!(spots.iter().all(|s| s.what != What::Nothing || s.label.is_empty()), "{}", f.id);
        frame(&a, &format!("19{}_au_face_{}", 3 + k, f.id.split(':').nth(1).unwrap()));
    }
    // BigSky: its knobs follow its machine (ROOM: ROOM_Decay; HALL: HALL_Decay), the machine's own settings in its panel
    let bs = aufx::FACES.iter().position(|f| f.id == "aufx:dcBS:DcPg").unwrap();
    let info = a.shell.au_info["aufx:dcBS:DcPg"].clone();
    let ty = info.params.iter().position(|p| p.name == "EFFECT TYPE").unwrap();
    let hall = info.params[ty].names.iter().position(|n| n.trim() == "HALL").unwrap();
    a.song.plugins.get_mut(&MASTER_CH).unwrap()[bs].params.push(("EFFECT TYPE".into(), hall as f32));
    let spots = a.plug_spots(MASTER_CH, bs);
    let decay = spots.iter().find(|s| s.label == "DECAY").unwrap();
    assert_eq!(decay.what, What::Param(info.params.iter().position(|p| p.name == "HALL_Decay").unwrap()));
    assert!(spots.iter().any(|s| s.label == "MID EQ"), "HALL's own settings in the panel: {:?}", spots.iter().map(|s| &s.label).collect::<Vec<_>>());
    a.snd.plug = Some(bs);
    frame(&a, "199_au_face_bigsky_hall");
}

#[test]
fn d_and_arrows_on_the_add_row_choose_then_letting_go_puts_it_in() {
    let mut a = app_with_effects();
    let now = 1.0;
    a.go_to(Area::Sounds);
    a.snd.inst = noteline_core::sound::instruments(&a.song).len() - 1;
    press(&mut a, Key::Down, now);
    a.act_down(Key::X, Mods::default(), false, now);
    for _ in 0..2 { a.act_down(Key::Down, Mods::default(), false, now); a.act_up(Key::Down); }
    assert!(!a.song.plugins.contains_key(&MASTER_CH), "nothing in while D is held");
    assert_eq!(view::popup(&a).unwrap().cur, 4, "↓ goes down the list, from the first round to the last");
    a.act_up(Key::X);
    assert_eq!(a.song.plugins[&MASTER_CH][0].id, aufx::FACES[4].id, "let go: in");
    assert_eq!(a.snd.plug, Some(0));
}

#[test]
fn an_effects_page_never_shows_its_instruments_presets() {
    // (2026-11-27: D + arrows on an effect after Pianoteq popped up "PIANOTEQ PRESET")
    let mut a = app_with_effects();
    let now = 1.0;
    a.song.plugins.insert(0, vec![Plug::new("aumu:Pt9q:Mdrt", "Pianoteq 9")]);
    a.shell.au_instruments = vec![("aumu:Pt9q:Mdrt".into(), "Pianoteq 9".into())];
    a.shell.au_info.insert("aumu:Pt9q:Mdrt".into(), noteline_core::sound::AuInfo { params: vec![], presets: vec![(1, "Steinway".into()), (2, "Bluethner".into())] });
    a.add_fx(0, 0);
    plugin_reports(&mut a, 0, 1);
    a.go_to(Area::Sounds);
    a.snd.inst = noteline_core::sound::instruments(&a.song).iter().position(|(c, _)| *c == 0).unwrap();
    assert_eq!(noteline_core::sound::instruments(&a.song)[a.snd.inst].1, noteline_core::sound::AU);
    a.snd.plug = Some(1);
    press(&mut a, Key::Right, now);
    // on MIX (a knob): D held shows no list at all
    assert_eq!(item(&a, 0, 1).label, "MIX");
    a.act_down(Key::X, Mods::default(), false, now);
    assert!(view::popup(&a).is_none(), "{:?}", view::popup(&a).map(|p| p.title));
    a.act_down(Key::Right, Mods::default(), false, now); a.act_up(Key::Right);
    assert!(view::popup(&a).is_none());
    a.act_up(Key::X);
    assert_eq!(a.au_display(0, 1, 0), "51.0 %");
    // on the mode (a list): its own names
    let mode = a.shell.au_info["aufx:sMas:oDin"].params.iter().position(|p| p.name == "Mode").unwrap();
    a.snd.fx_at = item_at(&a, 0, 1, |i| i.what == What::Param(mode));
    a.act_down(Key::X, Mods::default(), false, now);
    let pop = view::popup(&a).expect("the modes");
    assert_eq!(pop.title, "MODE");
    assert_eq!(pop.items[pop.cur].0, "Gemini");
    frame(&a, "200_au_popup_mode");
    a.act_up(Key::X);
    // on the effect's row of the list: D held lists the installed effects, it current
    press(&mut a, Key::Left, now);
    while a.snd.param.is_some() { press(&mut a, Key::Left, now); }
    a.act_down(Key::X, Mods::default(), false, now);
    let pop = view::popup(&a).expect("the installed effects");
    assert_eq!((pop.title.as_str(), pop.cur), ("AU EFFECT", 0));
    a.act_up(Key::X);
}

#[test]
fn preset_files_are_walked_on_preset_and_kept_in_the_song() {
    // (2026-11-27) Valhalla's plugins report no presets to a host: their `.vpreset` files are read instead (here two
    // groups made up, in the files' own format)
    use noteline_core::aufx::files;
    let mut a = app_with_effects();
    let now = 1.0;
    let text = |mix: f32, mode: f32| format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\n<ValhallaSupermassive pluginVersion=\"2.0.0\" presetName=\"x\" Mix=\"{mix}\" Mode=\"{mode}\" Feedback=\"0.7\" Reserved1=\"0.0\"/>\n");
    let made: Vec<files::FilePreset> = [("Factory/ECHOES/Dotted/Carousel", 1.0, 0.625), ("Factory/ECHOES/Quarter-Note/Lift", 0.8, 0.0),
        ("Factory/REVERBS/A-Small/Room One", 0.3, 0.5)].iter().map(|(p, m, o)| files::preset(p, &text(*m, *o)).unwrap()).collect();
    a.shell.au_files.insert("aufx:sMas:oDin".into(), std::sync::Arc::new(made));
    a.go_to(Area::Sounds);
    a.snd.inst = noteline_core::sound::instruments(&a.song).len() - 1;
    a.add_fx(MASTER_CH, 0);
    plugin_reports(&mut a, MASTER_CH, 0);
    a.snd.plug = Some(0);
    press(&mut a, Key::Right, now);
    a.snd.fx_at = item_at(&a, MASTER_CH, 0, |i| i.what == What::Preset);
    assert_eq!(a.au_preset_name(MASTER_CH, 0), "—");
    // D + ↑: the first file, every setting it has on the effect
    let edit = |a: &mut App, k: Key| { a.act_down(Key::X, Mods::default(), false, now); a.act_down(k, Mods::default(), false, now); a.act_up(k); };
    edit(&mut a, Key::Up);
    let plug = &a.song.plugins[&MASTER_CH][0];
    assert_eq!(plug.file, "Factory/ECHOES/Dotted/Carousel");
    let mode = a.shell.au_info["aufx:sMas:oDin"].params.iter().position(|p| p.name == "Mode").unwrap();
    assert_eq!(a.au_display(MASTER_CH, 0, mode), "Orion", "Mode 0.625 reads as the window does");
    assert_eq!(a.au_preset_name(MASTER_CH, 0), "Carousel");
    // the popup: the groups as tabs, this group's presets with their folders
    let pop = view::popup(&a).expect("the preset files");
    assert_eq!(pop.tabs, ["ECHOES", "REVERBS"]);
    assert_eq!(pop.items, [("Carousel".to_string(), "Dotted".to_string()), ("Lift".into(), "Quarter-Note".into())]);
    assert_eq!((pop.tab, pop.cur), (0, 0));
    frame(&a, "201_au_preset_files");
    // ↑ the next, → the next group's first, ← back to the group before's first
    a.act_down(Key::Up, Mods::default(), false, now); a.act_up(Key::Up);
    assert_eq!(a.song.plugins[&MASTER_CH][0].file, "Factory/ECHOES/Quarter-Note/Lift");
    a.act_down(Key::Right, Mods::default(), false, now); a.act_up(Key::Right);
    assert_eq!(a.song.plugins[&MASTER_CH][0].file, "Factory/REVERBS/A-Small/Room One");
    assert_eq!(view::popup(&a).unwrap().tab, 1);
    a.act_down(Key::Left, Mods::default(), false, now); a.act_up(Key::Left);
    a.act_up(Key::X);
    assert_eq!(a.song.plugins[&MASTER_CH][0].file, "Factory/ECHOES/Dotted/Carousel");
    // kept in the song, with its settings (it plays the same where the files aren't)
    let back = Song::from_text(&a.song.to_text()).unwrap();
    assert_eq!(back.plugins, a.song.plugins);
    assert!(a.song.to_text().contains("plugfile 16 0 Factory/ECHOES/Dotted/Carousel"));
    // a setting changed from it: the name says so
    a.snd.fx_at = item_at(&a, MASTER_CH, 0, |i| i.label == "MIX");
    edit(&mut a, Key::Left);
    a.act_up(Key::X);
    assert_eq!(a.au_preset_name(MASTER_CH, 0), "Carousel *");
}
