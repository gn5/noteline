//! The EWI and SL88 pages (2026-12-15): each instrument's own Audio Unit chain, kept by the app and not in the song, with
//! its page on the map, its strip on the MIXER, its switch, and the way past the main reverb.
use noteline_core::app::{map_step, Area, Focus, RigRow, ADD_FX};
use noteline_core::model::*;
use noteline_core::rig::{rig_ch, rig_for, side_port, Rig, StepBack, DUCK_ON, EWI, RIG_PARAMS, SL88};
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
    for (n, k) in [("EWI-USB", Some(EWI)), ("EWI5000", Some(EWI)), ("SL CTRL", Some(SL88)), ("SL GRAND", Some(SL88)), ("Numa SL88 Port 1", Some(SL88)), ("Digital Piano", Some(SL88)), ("Digital Piano 2", Some(SL88)), ("SL DAW", None), ("SL LINK", None), ("USB MIDI PK88V2", None), ("SLIDER", None)] {
        assert_eq!(rig_for(n), k, "{n}");
    }
    assert!(side_port("SL DAW") && side_port("SL LINK") && !side_port("SL CTRL") && !side_port("IAC DAW"));
}

#[test]
fn a_rig_comes_back_from_its_text() {
    let mut r = rigs();
    (r[0].on, r[0].main, r[0].reverb, r[0].pan, r[0].mute, r[0].duck, r[0].wait, r[0].step_wait, r[0].move_wait) = (false, true, 55.0, -20.0, true, 65.0, 11.0, 3.0, 25.0);
    assert_eq!(Rig::from_text("rig 1\nownreverb 0 25\n"), Some(Rig::default()), "a word of a build in between: passed over");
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

/// FX STEP BACK: a setting of the EWI's page, off to begin with, one tap on and off; for the effects that can (the Valhallas).
#[test]
fn the_effects_step_back_when_switched_on() {
    let mut a = app();
    a.go_to(Area::Rig(EWI as u8));
    to_row(&mut a, set_of("duck"));
    assert_eq!((a.rigs[EWI].duck, a.shell.rigs[EWI].gains()[5]), (0.0, 0.0), "off: the plugin as it is");
    tap(&mut a);
    assert_eq!((a.rigs[EWI].duck, a.shell.rigs[EWI].gains()[5]), (DUCK_ON, DUCK_ON / 100.0));
    assert!(a.rigs[EWI].can_duck());
    frame(&a, "289_fx_step_back");
    with_edit(&mut a, Key::Down);
    assert_eq!(a.rigs[EWI].duck, DUCK_ON - 50.0);
    tap(&mut a);
    assert_eq!(a.rigs[EWI].duck, 0.0);
    // none that can: said on the status line, nothing breaks
    a.rigs[EWI].chain[1].bypass = true;
    assert!(!a.rigs[EWI].can_duck());
    frame(&a, "290_fx_step_back_none");
    assert_eq!(aufx::dry_at("aufx:HOLE:TIDE", 0.3), None);
    assert!((aufx::dry_at("aufx:sMas:oDin", 0.5).unwrap() - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4);
    // a piano's chords: not there
    a.go_to(Area::Rig(SL88 as u8));
    assert!(!a.rig_rows().contains(&set_of("duck")));
}

/// Down at each new note, up on a held one, whatever the blocks are cut into.
#[test]
fn stepping_back_follows_the_notes() {
    let sr = 48000.0;
    let at = |t: f32| (t * sr) as usize;
    // a line of slurred notes, the last held, then let go
    let mut evs = vec![(0, [0xB0u8, 2, 90])];
    for i in 0..5u8 { evs.push((at(0.15 * i as f32), [0x90, 70 + i, 100])); if i > 0 { evs.push((at(0.15 * i as f32) + 5, [0x80, 69 + i, 0])); } }
    evs.push((at(2.0), [0x80, 74, 0]));
    let total = at(3.0);
    let mut whole = vec![0.0; total];
    StepBack::default().run(&evs, 0, &mut whole, sr);
    assert!(whole[at(0.04)..at(0.8)].iter().all(|v| *v > 0.99), "down all through the line");
    assert!(whole[at(1.9)] < 0.05, "back on the held one: {}", whole[at(1.9)]);
    assert!(whole.windows(2).all(|w| (w[1] - w[0]).abs() < 0.01), "never a jump");
    let mut b = StepBack::default();
    let mut cut = vec![0.0; total];
    let (mut i, mut k) = (0, 0);
    while i < total { let n = [64, 256, 100, 1, 511][k % 5].min(total - i); let own: Vec<_> = evs.iter().filter(|e| e.0 >= i && e.0 < i + n).map(|e| (e.0 - i, e.1)).collect(); b.run(&own, 0, &mut cut[i..i + n], sr); i += n; k += 1; }
    assert_eq!(whole, cut);
    // the breath stops with the key still down (a slow fall of the plate): over, so it comes back sooner; a note let go too
    let mut c = StepBack::default();
    let mut o = vec![0.0; at(0.5)];
    c.run(&[(0, [0x90, 60, 100]), (at(0.05), [0xB0, 2, 0])], 0, &mut o, sr);
    assert!(o[at(0.049)] > 0.99 && o[at(0.45)] < 0.05, "{}", o[at(0.45)]);
    // a trill on a held key: the note gone back to is a new one
    let mut d = StepBack::default();
    let mut o = vec![0.0; at(2.0)];
    d.run(&[(0, [0x90, 60, 100]), (at(1.0), [0x90, 62, 100]), (at(1.8), [0x80, 62, 0])], 0, &mut o, sr);
    assert!(o[at(1.79)] < 0.2 && o[at(1.85)] > 0.99, "{} {}", o[at(1.79)], o[at(1.85)]);
}

/// LEAPS WAIT (2026-12-23): a step plays at once, a leap when the fingers have settled; off to begin with, and then nothing waits.
#[test]
fn a_leap_waits_for_the_fingers_when_switched_on() {
    use noteline_core::rig::{MOVE_WAIT_ON, STEP_WAIT_ON, WAIT_ON};
    const SR: f64 = 48000.0;
    const N: usize = 128;
    let mut a = app();
    a.go_to(Area::Rig(EWI as u8));
    let e = a.shell.rigs[EWI].clone();
    // what plays, each with how many samples after `evs` came (all in one go, before a block)
    let play = |evs: &[[u8; 3]], blocks: usize| {
        let mut got = vec![];
        let mut out = Vec::with_capacity(64);
        for m in evs { e.play(*m); }
        for b in 0..blocks { out.clear(); assert!(e.take_block(&mut out, N, SR)); got.extend(out.iter().map(|(at, m)| (b * N + at, *m))); }
        got
    };
    let slur = |a: u8, b: u8| [[0x90, b, 100], [0x80, a, 0]];
    play(&[[0x90, 72, 100]], 1);
    assert_eq!(play(&slur(72, 79), 1), [(0, [0x90, 67, 100]), (0, [0x80, 60, 0])], "off: at once (an octave down, as the page has it)");
    to_row(&mut a, set_of("wait"));
    tap(&mut a);
    assert_eq!(a.rigs[EWI].wait, WAIT_ON);
    frame(&a, "293_leaps_wait");
    let got = play(&slur(79, 72), 8);
    let samples = (WAIT_ON as f64 / 1000.0 * SR) as usize;
    assert_eq!(got.iter().map(|g| g.1).collect::<Vec<_>>(), [[0x90, 60, 100], [0x80, 67, 0]]);
    // (it counts from when the note came, so what the block took to ask for it is off the wait; it goes out at the start of the
    // next block, when all the fingers did until then is known)
    assert!(got[0].0 <= samples + N && got[0].0 > samples / 2, "{got:?}, {samples}");
    assert_eq!(play(&slur(72, 74), 1), [(0, [0x90, 62, 100]), (0, [0x80, 60, 0])], "a step at once");
    // half way, then the note: only the note
    let got: Vec<_> = [play(&slur(74, 67), 1), play(&slur(67, 64), 1), play(&slur(64, 69), 8)].concat();
    assert_eq!(got.iter().map(|g| g.1).collect::<Vec<_>>(), [[0x90, 57, 100], [0x80, 62, 0]]);
    // the breath doesn't wait, and the note let go stops
    assert_eq!(play(&[[0xB0, 2, 90]], 1), [(0, [0xB0, 2, 90])]);
    assert_eq!(play(&[[0x80, 69, 0]], 2).len(), 1);
    assert_eq!(play(&[[0x90, 84, 100]], 1), [(0, [0x90, 72, 100])], "after silence: at once");
    // switched off with a leap waiting: it plays
    assert!(play(&slur(84, 72), 1).is_empty());
    tap(&mut a);
    assert_eq!(a.rigs[EWI].wait, 0.0);
    assert_eq!(play(&[], 1).iter().map(|g| g.1).collect::<Vec<_>>(), [[0x90, 60, 100], [0x80, 72, 0]]);
    // the steps' own
    to_row(&mut a, set_of("stepwait"));
    tap(&mut a);
    assert_eq!((a.rigs[EWI].step_wait, a.rigs[EWI].wait), (STEP_WAIT_ON, 0.0));
    let samples = (STEP_WAIT_ON as f64 / 1000.0 * SR) as usize;
    let got = play(&slur(72, 74), 4);
    assert_eq!(got.iter().map(|g| g.1).collect::<Vec<_>>(), [[0x90, 62, 100], [0x80, 60, 0]]);
    assert!(got[0].0 > samples / 2 && got[0].0 <= samples + N, "{got:?}");
    // while the fingers are moving: a second note before the first has played waits longer
    to_row(&mut a, set_of("movewait"));
    tap(&mut a);
    assert_eq!(a.rigs[EWI].move_wait, MOVE_WAIT_ON);
    frame(&a, "294_while_moving");
    let samples = (MOVE_WAIT_ON as f64 / 1000.0 * SR) as usize;
    let got: Vec<_> = [play(&slur(74, 76), 1), play(&slur(76, 77), 12)].concat();
    assert_eq!(got.iter().map(|g| g.1).collect::<Vec<_>>(), [[0x90, 65, 100], [0x80, 62, 0]]);
    assert!(got[0].0 > samples / 2 && got[0].0 <= samples + N, "{got:?}");
    tap(&mut a);
    to_row(&mut a, set_of("stepwait"));
    tap(&mut a);
    assert_eq!((a.rigs[EWI].step_wait, a.rigs[EWI].move_wait), (0.0, 0.0));
    to_row(&mut a, set_of("wait"));
    // its amount, kept in the rig's text; the SL88 has none
    with_edit(&mut a, Key::Right);
    assert_eq!(a.rigs[EWI].wait, 1.0);
    a.rigs[EWI].wait = 12.0;
    assert_eq!(Rig::from_text(&a.rigs[EWI].to_text()).unwrap(), a.rigs[EWI]);
    a.go_to(Area::Rig(SL88 as u8));
    assert!(!a.rig_rows().contains(&set_of("wait")) && !a.rig_rows().contains(&set_of("stepwait")) && !a.rig_rows().contains(&set_of("movewait")));
}

/// The phrase that goes round goes the same way: the half-way notes kept in it are gone while leaps wait, and every note is let go.
#[test]
fn a_phrase_going_round_waits_too() {
    let mut a = app();
    let e = a.shell.rigs[EWI].clone();
    let ev = [(0.0f32, [0x90, 72, 100]), (0.2, [0x90, 65, 100]), (0.2, [0x80, 72, 0]), (0.204, [0x90, 69, 100]), (0.204, [0x80, 65, 0]), (0.4, [0x80, 69, 0])];
    for (wait, notes) in [(0.0, vec![60, 53, 57]), (8.0, vec![60, 57])] {
        a.rigs[EWI].wait = wait;
        a.rigs_changed();
        e.go_round(&ev);
        let (mut on, mut down) = (vec![], std::collections::BTreeSet::new());
        for _ in 0..200 {
            let mut out = Vec::with_capacity(64);
            e.take_block(&mut out, 128, 48000.0);
            for (_, m) in out { match m[0] { 0x90 => { on.push(m[1]); down.insert(m[1]); } 0x80 => { down.remove(&m[1]); } _ => {} } }
        }
        assert_eq!(on, notes, "{wait}");
        assert!(down.is_empty(), "{wait}: {down:?}");
        e.stop();
        e.take_block(&mut Vec::with_capacity(64), 128, 48000.0);
    }
}

/// NOTELINE_NOTES (2026-12-23, "are the waits working?"): each note as it came and as it played, with the waits it had; nothing kept when it is off.
#[test]
fn a_diary_of_the_notes_shows_what_waited() {
    use noteline_core::rig::{Rig, RigIn};
    let e = RigIn::new(&Rig { wait: 8.0, step_wait: 4.0, ..Rig::default() });
    let mut out = Vec::with_capacity(64);
    let mut play = |evs: &[[u8; 3]]| { for m in evs { e.play(*m); } for _ in 0..10 { out.clear(); assert!(e.take_block(&mut out, 128, 48000.0)); } };
    play(&[[0x90, 60, 100], [0x80, 60, 0]]);
    assert!(e.diary().is_empty());
    e.keep_diary();
    play(&[[0x90, 60, 100], [0xB0, 2, 90]]);
    play(&[[0x90, 67, 100], [0x80, 60, 0]]);
    let d = e.diary();
    let of = |played: bool| d.iter().filter(|n| n.0 == played).map(|n| (n.2[0], n.2[1])).collect::<Vec<_>>();
    assert_eq!(of(false), [(0x90, 60), (0x90, 67), (0x80, 60)]);
    assert_eq!(of(true), of(false));
    let t = |played: bool, n: u8| d.iter().find(|x| x.0 == played && x.2[1] == n).unwrap().1;
    assert!((t(true, 67) - t(false, 67) - 0.008).abs() < 1e-6 && (t(true, 60) - t(false, 60)).abs() < 1e-9);
    assert_eq!(d[0].3, [4.0, 8.0, 0.0]);
    assert!(e.diary().is_empty());
}

/// The instrument the list says is picked.
fn picked(a: &App) -> String { let (n, at) = a.rig_choices(); n[at].clone() }
/// D + arrows until the list says so.
fn pick(a: &mut App, name: &str) {
    to_row(a, RigRow::Inst);
    let (n, at) = a.rig_choices();
    let to = n.iter().position(|x| x == name).unwrap_or_else(|| panic!("{name} is not in {n:?}"));
    for _ in 0..to.abs_diff(at) { with_edit(a, if to > at { Key::Right } else { Key::Left }); }
    assert_eq!(picked(a), name);
}

#[test]
fn a_patch_of_ones_own_stays_in_the_list_of_instruments() {
    let mut a = app();
    let ch = rig_ch(EWI);
    a.shell.au_info.insert("aumu:SgXT:VmbA".into(), noteline_core::sound::AuInfo { presets: vec![(0, "Init Saw".into()), (1, "Init Sine".into())], ..Default::default() });
    a.go_to(Area::Rig(EWI as u8));
    const MINE: &str = "breath lead · Surge XT";
    assert_eq!(a.rig_choices().0, ["none", MINE, "Pianoteq 9", "Surge XT"]);
    assert_eq!(picked(&a), MINE);
    let mine = a.rigs[EWI].chain[0].clone();
    // one of the plugin's presets in its place: the plain plugin plays, the patch is still there as it was
    to_row(&mut a, RigRow::Inst);
    press(&mut a, Key::Right);
    with_edit(&mut a, Key::Right);
    assert_eq!((a.rigs[EWI].chain[0].preset, a.rigs[EWI].chain[0].state.as_str()), (Some(0), ""));
    press(&mut a, Key::Left);
    assert_eq!((picked(&a), a.rigs[EWI].patches.clone()), ("Surge XT".into(), vec![mine.clone()]));
    a.act_down(Key::X, Mods::default(), false, 1.0);
    frame(&a, "296_rig_patch_in_the_list");
    a.act_up(Key::X);
    // the same after a relaunch, and picked again it is what it was; the plain one keeps its preset meanwhile
    let r = Rig::from_text(&a.rigs[EWI].to_text()).unwrap();
    assert_eq!(r, a.rigs[EWI]);
    let mut a = app_with([r, Rig::default()]);
    a.go_to(Area::Rig(EWI as u8));
    pick(&mut a, MINE);
    assert_eq!((&a.rigs[EWI].chain[0], a.rigs[EWI].chain.len()), (&mine, 2), "the effects stay");
    frame(&a, "297_rig_patch_plays");
    let back = Rig::from_text(&a.rigs[EWI].to_text()).unwrap();
    assert_eq!((back.patch, &back), (Some(0), &a.rigs[EWI]));
    pick(&mut a, "Surge XT");
    assert_eq!(a.rigs[EWI].chain[0].preset, Some(0));
    // what the window makes of the plain one is a patch too; what it changes in a patch is that one's
    a.window_closed(ch, "aumu:SgXT:VmbA");
    a.shell.au_open = Some((ch, 0));
    let p = a.window_closed(ch, "aumu:SgXT:VmbA").unwrap();
    (p.state, p.preset) = ("2".into(), None);
    a.rigs_changed();
    assert_eq!(picked(&a), "your patch · Surge XT");
    pick(&mut a, MINE);
    a.shell.au_open = Some((ch, 0));
    pick(&mut a, "Pianoteq 9");                                    // away with the window open: it closes, and says so to its own patch
    a.window_closed(ch, "aumu:SgXT:VmbA").unwrap().state = "3".into();
    a.rigs_changed();
    assert_eq!(a.rigs[EWI].patches.iter().map(|p| p.state.as_str()).collect::<Vec<_>>(), ["3", "2"]);
    // BKSP: none, the patch stays; again: off the list. Another key in between: it stays
    pick(&mut a, "your patch · Surge XT");
    press(&mut a, Key::Backspace);
    assert_eq!((picked(&a), a.rigs[EWI].patches.len()), ("none".into(), 2));
    frame(&a, "298_rig_patch_taken_out");
    press(&mut a, Key::Down); press(&mut a, Key::Up);
    press(&mut a, Key::Backspace);
    assert_eq!(a.rigs[EWI].patches.len(), 2);
    pick(&mut a, "your patch · Surge XT");
    press(&mut a, Key::Backspace); press(&mut a, Key::Backspace);
    assert_eq!(a.rig_choices().0, ["none", MINE, "Pianoteq 9", "Surge XT"]);
    pick(&mut a, MINE);
    assert_eq!(a.rigs[EWI].chain[0].state, "3");
}

#[test]
fn a_patch_put_aside_by_an_older_build_is_in_the_list() {
    let mut a = app_with([Rig::from_text("rig 1\nplugin 0 aumu:Pt9q:Mdrt Pianoteq 9\ngone plugin 0 aumu:SgXT:VmbA Surge XT\ngone plugstate 0 0 a1\ngone plugcalled 0 0 emph *\n").unwrap(), Rig::default()]);
    a.go_to(Area::Rig(EWI as u8));
    assert_eq!((a.rig_choices().0, picked(&a)), (vec!["none".to_string(), "emph · Surge XT".into(), "Pianoteq 9".into(), "Surge XT".into()], "Pianoteq 9".into()));
    assert!(a.rigs[EWI].gone.is_empty());
}
