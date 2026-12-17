//! The EWI and SL88 pages (2026-12-15): each instrument's own Audio Unit chain, kept by the app and not in the song, with
//! its page on the map, its strip on the MIXER, its switch, and the way past the main reverb.
use noteline_core::app::{map_step, Area, Focus, RigRow, ADD_FX};
use noteline_core::model::*;
use noteline_core::rig::{rig_ch, rig_for, side_port, Rig, EWI, RIG_PARAMS, SL88};
use noteline_core::{aufx, view, App, Canvas, Key, Mods};

fn rigs() -> [Rig; 2] {
    let mut surge = Plug::new("aumu:SgXT:VmbA", "Surge XT");
    (surge.state, surge.called) = ("1".into(), "breath lead".into());
    let ewi = Rig { chain: vec![surge, Plug::new("aufx:sMas:oDin", "ValhallaSupermassive")], transpose: -12, drive: 1.825, volume: 3.1, ..Rig::default() };
    let mut pt = Plug::new("aumu:Pt9q:Mdrt", "Pianoteq 9");
    pt.preset = Some(2);
    [ewi, Rig { chain: vec![pt], ..Rig::default() }]
}
fn app_with(r: [Rig; 2]) -> App {
    let mut a = App::new(Song::demo());
    a.shell.sound_on = true;
    a.shell.au_instruments = vec![("aumu:Pt9q:Mdrt".into(), "Pianoteq 9".into()), ("aumu:SgXT:VmbA".into(), "Surge XT".into())];
    a.shell.au_effects = vec![("aufx:dLay:oDin".into(), "ValhallaDelay".into()), ("aufx:sMas:oDin".into(), "ValhallaSupermassive".into())];
    let (info, said) = aufx::sample("aufx:sMas:oDin").unwrap();
    a.shell.au_values.insert((rig_ch(EWI), 1), info.params.iter().map(|p| p.default).collect());
    a.shell.au_texts.insert((rig_ch(EWI), 1), said);
    a.shell.au_info.insert("aufx:sMas:oDin".into(), info);
    a.shell.au_info.insert("aumu:Pt9q:Mdrt".into(), noteline_core::sound::AuInfo { presets: vec![(0, "NY Steinway D Classical".into()), (2, "K2 Warm".into())], ..Default::default() });
    a.set_rigs(r);
    a
}
fn app() -> App { app_with(rigs()) }
fn press(a: &mut App, k: Key) { a.act_down(k, Mods::default(), false, 1.0); a.act_up(k); }
/// D tapped, as on the keyboard.
fn tap(a: &mut App) { a.key_down(Key::D, Mods::default(), false, 1.0); a.key_up(Key::D); }
fn with_edit(a: &mut App, k: Key) { a.act_down(Key::X, Mods::default(), false, 1.0); press(a, k); a.act_up(Key::X); }
fn to_row(a: &mut App, r: RigRow) {
    for _ in 0..20 { press(a, Key::Up); }
    for _ in 0..20 { if a.rig_row() == r { return; } press(a, Key::Down); }
    panic!("{r:?} is no row of {:?}", a.rig_rows());
}
fn set_of(key: &str) -> RigRow { RigRow::Set(RIG_PARAMS.iter().position(|p| p.key == key).unwrap()) }
fn frame(a: &App, name: &str) {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, a, 1.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
}

#[test]
fn a_device_finds_its_page_by_its_name() {
    for (n, k) in [("EWI-USB", Some(EWI)), ("EWI5000", Some(EWI)), ("SL CTRL", Some(SL88)), ("SL GRAND", Some(SL88)), ("Numa SL88 Port 1", Some(SL88)), ("SL DAW", None), ("SL LINK", None), ("USB MIDI PK88V2", None), ("SLIDER", None)] {
        assert_eq!(rig_for(n), k, "{n}");
    }
    assert!(side_port("SL DAW") && side_port("SL LINK") && !side_port("SL CTRL") && !side_port("IAC DAW"));
}

#[test]
fn a_rig_comes_back_from_its_text() {
    let mut r = rigs();
    (r[0].on, r[0].main, r[0].reverb, r[0].pan, r[0].mute) = (false, true, 55.0, -20.0, true);
    r[0].chain[1].bypass = true;
    r[0].chain[1].locks.push("Mix".into());
    r[0].chain[1].params.push(("Mix".into(), 0.25));
    for x in &r { assert_eq!(Rig::from_text(&x.to_text()).as_ref(), Some(x)); }
    assert_eq!(Rig::from_text("rig 1\nvolume NaN\npan 900\nwhat 3\nplugin 9 aumu:a:b x\n"), Some(Rig { pan: 100.0, ..Rig::default() }), "nonsense left out, values kept in range");
    assert_eq!(Rig::from_text("tk 63000\n"), None);
}

#[test]
fn the_pages_are_on_the_map_and_the_old_steps_stay() {
    let mut a = app();
    let cells = a.map_cells();
    assert!(cells.iter().any(|c| c.0 == Area::Rig(0)) && cells.iter().any(|c| c.0 == Area::Rig(1)), "both, nothing plugged in");
    let bare = app_with(Default::default());
    assert!(!bare.map_cells().iter().any(|c| c.0 == Area::Rig(1)), "nothing set up and never plugged in: no page (2026-12-17)");
    bare.shell.rigs[1].wanted.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(bare.map_cells().iter().any(|c| c.0 == Area::Rig(1)), "plugged in once: its page");
    assert!(!App::new(Song::demo()).map_cells().iter().any(|c| matches!(c.0, Area::Rig(_))), "a shell without them (the plugin) has none");
    let at = |p: Area| { let c = cells.iter().find(|c| c.0 == p).unwrap(); (c.1, c.2) };
    let step = |from: Area, d: (i32, i32)| cells[map_step(&cells.iter().map(|c| (c.1, c.2)).collect::<Vec<_>>(), at(from), d).unwrap()].0;
    assert_eq!((step(Area::Tracks, (0, -1)), step(Area::Sequence, (0, -1)), step(Area::Sounds, (-1, 0))), (Area::Sounds, Area::Sounds, Area::Sequence), "as before");
    assert_eq!((step(Area::Rig(0), (1, 0)), step(Area::Rig(0), (0, 1)), step(Area::Rig(1), (-1, 0))), (Area::Rig(1), Area::Sounds, Area::Rig(0)));
    for k in 0..2u8 { a.go_to(Area::Rig(k)); assert_eq!((a.focus, a.area()), (Focus::Rig(k), Area::Rig(k))); }
    press(&mut a, Key::Escape);
    assert_eq!(a.focus, Focus::Pattern);
}

#[test]
fn the_list_picks_what_it_plays_and_the_song_never_changes() {
    let mut a = app_with(Default::default());
    a.shell.rigs[1].wanted.store(true, std::sync::atomic::Ordering::Relaxed);   // an SL88 plugged in once: its page is there
    let song = a.song.clone();
    a.go_to(Area::Rig(1));
    assert_eq!(a.rig_row(), RigRow::Inst);
    assert!(!a.rig_rows().contains(&RigRow::Add), "no effect without an instrument");
    with_edit(&mut a, Key::Right);
    assert_eq!(a.rigs[1].chain[0].name, "Pianoteq 9");
    to_row(&mut a, RigRow::Add);
    a.snd.fx_pick = 1;
    tap(&mut a);
    assert_eq!(a.rigs[1].chain.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Pianoteq 9", "ValhallaSupermassive"]);
    assert_eq!(a.rig_row(), RigRow::Fx(1));
    // another instrument: its effects stay
    to_row(&mut a, RigRow::Inst);
    with_edit(&mut a, Key::Right);
    assert_eq!(a.rigs[1].chain.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Surge XT", "ValhallaSupermassive"]);
    to_row(&mut a, RigRow::Fx(1));
    press(&mut a, Key::Backspace);
    assert_eq!(a.rigs[1].chain.len(), 1);
    to_row(&mut a, set_of("transpose"));
    with_edit(&mut a, Key::Down);
    with_edit(&mut a, Key::Right);
    assert_eq!(a.rigs[1].transpose, -11);
    assert!(a.rigs[0].chain.is_empty(), "the other one isn't touched");
    assert!(a.song == song && !a.files.dirty, "not the song's");
    a.load_song(Song::demo(), 1.0);
    assert_eq!(a.rigs[1].transpose, -11, "a song loaded leaves it");
}

#[test]
fn a_plugins_own_page_works_on_a_rig() {
    let mut a = app();
    a.song.plugins.insert(0, vec![Plug::new("aumu:Pt9q:Mdrt", "Pianoteq 9")]);
    let song = a.song.clone();
    a.go_to(Area::Rig(0));
    to_row(&mut a, RigRow::Fx(1));
    press(&mut a, Key::Right);
    assert!(a.snd.param.is_some(), "into Supermassive's page");
    let mix = a.plug_panel(rig_ch(EWI), 1).unwrap().into_iter().flat_map(|g| g.items).position(|i| i.label == "MIX").unwrap();
    a.snd.fx_at = mix;
    with_edit(&mut a, Key::Right);
    press(&mut a, Key::L);                                       // locked
    assert_eq!((a.rigs[0].chain[1].params.len(), a.rigs[0].chain[1].locks.len()), (1, 1));
    assert!(a.song == song);
    frame(&a, "252_rig_ewi_supermassive");
    // SOUNDS keeps its own cursor, this page its own
    a.go_to(Area::Sounds);
    assert!(a.snd.plug.is_none() && a.snd.param.is_none());
    a.go_to(Area::Rig(1));
    assert_eq!(a.rig_row(), RigRow::Inst);
    a.go_to(Area::Rig(0));
    assert_eq!((a.rig_row(), a.snd.param.is_some(), a.snd.fx_at), (RigRow::Fx(1), true, mix));
}

#[test]
fn messages_go_through_with_the_shift_and_let_go() {
    let a = app();
    let e = a.shell.rigs[EWI].clone();
    let mut out = Vec::with_capacity(64);
    let mut take = |e: &noteline_core::rig::RigIn| { out.clear(); assert!(e.take(&mut out)); out.iter().map(|x| x.1).collect::<Vec<_>>() };
    for m in [[0x95, 72, 90], [0xB5, 2, 60], [0xD5, 33, 0]] { e.play(m); }
    assert_eq!(take(&e), [[0x90, 60, 90], [0xB0, 2, 60], [0xD0, 33, 0]], "any channel, an octave down");
    // the shift changed while it is held: its note-off goes to the note struck
    e.follow(&Rig { transpose: 0, ..a.rigs[0].clone() });
    e.play([0x85, 72, 0]);
    e.play([0x85, 72, 0]);
    assert_eq!(take(&e), [[0x80, 60, 0]]);
    e.play([0x90, 72, 90]);
    e.plug(vec!["EWI-USB".into()]);
    e.plug(vec![]);
    let gone = take(&e);
    assert!(gone.contains(&[0x80, 72, 0]) && gone.contains(&[0xE0, 0, 64]) && gone.contains(&[0xB0, 2, 0]), "unplugged: {gone:?}");
    // a note past the keyboard isn't played, nor its note-off
    e.follow(&Rig { transpose: 36, ..Rig::default() });
    for m in [[0x90, 120, 90], [0x80, 120, 0]] { e.play(m); }
    assert!(take(&e).is_empty());
    // nothing takes them (no audio): they don't pile up
    for _ in 0..10_000 { e.play([0xB0, 2, 1]); }
    let mut all = Vec::with_capacity(20_000);
    e.take(&mut all);
    assert!(all.len() <= 2048);
}

#[test]
fn off_unloads_the_plugins_and_plays_nothing() {
    let mut a = app();
    assert!(a.rig_chain(EWI).is_none(), "nothing plugged in yet: not loaded");
    a.shell.rigs[EWI].plug(vec!["EWI-USB".into()]);
    assert_eq!(a.rig_chain(EWI).map(|c| c.len()), Some(2));
    assert!(a.rig_chain(SL88).is_none());
    a.shell.rigs[EWI].play([0x90, 72, 90]);
    a.go_to(Area::Rig(0));
    to_row(&mut a, set_of("on"));
    tap(&mut a);
    assert!(!a.rigs[0].on && a.rig_chain(EWI).is_none());
    let mut out = Vec::with_capacity(64);
    a.shell.rigs[EWI].take(&mut out);
    assert!(out.iter().any(|m| m.1 == [0x80, 60, 0]), "the note held goes");
    out.clear();
    a.shell.rigs[EWI].play([0x90, 74, 90]);
    a.shell.rigs[EWI].take(&mut out);
    assert!(out.is_empty());
    assert_eq!(a.shell.rigs[EWI].gains()[1..3], [0.0, 0.0]);
    frame(&a, "254_rig_off");
    tap(&mut a);
    assert!(a.rig_chain(EWI).is_some());
}

#[test]
fn the_mixer_has_a_strip_for_each() {
    let mut a = app();
    let song = a.song.clone();
    let list = a.mix_list();
    assert_eq!(list[list.len() - 3..].iter().map(|s| s.0).collect::<Vec<_>>(), [rig_ch(0), rig_ch(1), MASTER_CH]);
    assert!(app_with(Default::default()).mix_list().iter().all(|s| s.0 <= MASTER_CH), "none set up, none plugged in: no strip");
    a.go_to(Area::Mixer);
    a.mix.inst = list.len() - 3;
    let keys: Vec<String> = { let (ch, _, ps) = a.mix_current(); noteline_core::sound::strip_rows(ch, ps).into_iter().map(|r| match r { noteline_core::sound::MixRow::Param(_, l) => l.to_string(), r => format!("{r:?}") }).collect() };
    assert_eq!(keys, ["VOLUME", "PAN", "REVERB", "MAIN REV", "Mute", "ON"]);
    a.mix.row = 0;
    with_edit(&mut a, Key::Right);
    assert!((a.rigs[0].volume - 3.5).abs() < 1e-4);
    // the main reverb: off (past it) until switched on; D flips it, its arrows don't
    let g = a.rigs[0].gains();
    assert_eq!((g[3], g[4]), (0.0, 0.0));
    a.mix.row = 3;
    press(&mut a, Key::X);
    assert!(a.rigs[0].main);
    let g = a.rigs[0].gains();
    assert!(g[3] == 1.0 && (g[4] - 0.3).abs() < 1e-6);
    with_edit(&mut a, Key::Right);
    assert!(!a.rigs[0].main, "once for X, not again for the arrow");
    a.mix.row = 4;
    press(&mut a, Key::X);
    assert!(a.rigs[0].mute && a.strip_muted(rig_ch(0)) && !a.strip_muted(rig_ch(1)));
    a.mix.row = 5;
    press(&mut a, Key::X);
    assert!(!a.rigs[0].on && a.rigs[1].on);
    press(&mut a, Key::X);
    press(&mut a, Key::Right);
    assert_eq!((a.mix_current().0, a.mix.row), (rig_ch(1), 5), "the next strip, the same row");
    a.rigs[0].mute = false;
    a.rigs[0].main = true;
    for (i, v) in [(rig_ch(0), 0.4f32), (rig_ch(1), 0.2)] { a.shell.meters.peaks[i as usize].store(v.to_bits(), std::sync::atomic::Ordering::Relaxed); }
    assert!(a.song == song);
    frame(&a, "253_mixer_rigs");
}

#[test]
fn the_pages_show_what_is_played() {
    let mut a = app();
    let e = a.shell.rigs[EWI].clone();
    e.plug(vec!["EWI-USB".into()]);
    for m in [[0x90u8, 79, 101], [0xB0, 2, 88], [0xD0, 70, 0], [0xE0, 0, 92], [0xB0, 11, 30]] { e.heard(&m); e.play(m); }
    a.shell.meters.peaks[rig_ch(EWI) as usize].store(0.35f32.to_bits(), std::sync::atomic::Ordering::Relaxed);
    a.go_to(Area::Rig(0));
    assert_eq!((e.note(), e.down()), (Some((79, 101)), vec![79]));
    assert_eq!(e.controls(), [(2, 88), (11, 30), (128, 70), (129, 92)]);
    frame(&a, "250_rig_ewi");
    let s = a.shell.rigs[SL88].clone();
    s.plug(vec!["SL CTRL".into()]);
    for m in [[0x90u8, 48, 70], [0x90, 60, 64], [0x90, 63, 60], [0x90, 67, 66], [0x90, 70, 72], [0xB0, 64, 127]] { s.heard(&m); }
    a.go_to(Area::Rig(1));
    to_row(&mut a, RigRow::Inst);
    frame(&a, "251_rig_sl88");
    s.heard(&[0x80, 60, 0]);
    assert_eq!(s.down(), [48, 63, 67, 70]);
    // ENTER: the test note, off when it goes up
    let mut out = Vec::with_capacity(64);
    a.act_down(Key::Enter, Mods::default(), false, 1.0);
    s.take(&mut out);
    assert_eq!(out.last().map(|m| m.1), Some([0x90, 60, 100]));
    a.act_up(Key::Enter);
    out.clear();
    s.take(&mut out);
    assert_eq!(out[0].1, [0x80, 60, 0]);
    // the whole screen moves only while something is played
    assert!(a.snd.plug != Some(ADD_FX));
}
