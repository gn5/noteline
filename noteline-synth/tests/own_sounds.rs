//! The app's own sounds on the EWI's page (2026-12-23): picked in their browser, tried by a phrase going round, played by
//! breath and thumb; the plugin that was there before is kept.
use noteline_core::app::{Act, App, Area, Mods, RigRow, own_spot, OWN_ROWS};
use noteline_core::canvas::Canvas;
use noteline_core::model::{Plug, Song};
use noteline_core::phrase::{demo, PHRASES};
use noteline_core::rig::{Rig, EWI, OWN_NAME};
use noteline_core::view;
use noteline_synth::Blown;
use std::sync::atomic::Ordering::Relaxed;

const SR: f32 = 48000.0;
const N: usize = 256;

fn app(rig: Rig) -> App {
    let mut a = App::new(Song::demo());
    a.shell.sound_on = true;
    a.shell.sound_params = noteline_synth::params;
    a.shell.sound_arts = noteline_synth::articulations;
    a.shell.shapes = noteline_synth::SHAPES;
    a.shell.au_instruments = vec![("aumu:SgXT:VmbA".into(), "Surge XT".into())];
    a.shell.au_effects = vec![("aufx:sMas:oDin".into(), "ValhallaSupermassive".into())];
    a.set_rigs([rig, Rig::default()]);
    a.shell.rigs[EWI].wanted.store(true, Relaxed);
    a.go_to(Area::Rig(0));
    a
}
fn surge() -> Rig {
    let mut r = Rig::default();
    let mut p = Plug::new("aumu:SgXT:VmbA", "Surge XT");
    p.state = "abc123".into();
    r.chain = vec![p, Plug::new("aufx:sMas:oDin", "ValhallaSupermassive")];
    r.transpose = -12;
    r
}
fn press(a: &mut App, k: Act) { a.act_down(k, Mods::default(), false, 1.0); a.act_up(k); }
fn with_edit(a: &mut App, k: Act) { a.act_down(Act::Edit, Mods::default(), false, 1.0); press(a, k); a.act_up(Act::Edit); }
/// D tapped, as on the keyboard.
fn tap(a: &mut App) { use noteline_core::app::Key; a.key_down(Key::D, Mods::default(), false, 1.0); a.key_up(Key::D); }
fn frame(a: &App, name: &str) {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, a, 1.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
}
/// On the page, the app's own sounds picked, in their browser.
fn browser(rig: Rig) -> App {
    let mut a = app(rig);
    assert_eq!(a.rig_row(), RigRow::Inst);
    for _ in 0..3 { if a.own().on { break; } with_edit(&mut a, Act::Right); }
    for _ in 0..3 { if a.own().on { break; } with_edit(&mut a, Act::Left); }
    assert!(a.own().on, "{:?}", a.rig_choices());
    press(&mut a, Act::Right);
    assert_eq!(a.snd.param, Some(0));
    a
}
/// `secs` of what the page plays now, block by block as the audio callback does; its samples (left).
fn hear(a: &App, b: &mut Blown, secs: f32) -> Vec<f32> {
    let mut out = vec![];
    let mut evs = Vec::with_capacity(2048);
    for _ in 0..(secs * SR) as usize / N {
        b.follow(a.own_playing());
        evs.clear();
        a.shell.rigs[EWI].take_block(&mut evs, N, SR as f64);
        match b.play(&evs, N) { Some((l, _)) => out.extend_from_slice(l), None => out.resize(out.len() + N, 0.0) }
    }
    out
}
/// The same, left and right one after the other.
fn both(a: &App, b: &mut Blown, secs: f32) -> Vec<f32> {
    let mut out = vec![];
    let mut evs = Vec::with_capacity(2048);
    for _ in 0..(secs * SR) as usize / N {
        b.follow(a.own_playing());
        evs.clear();
        a.shell.rigs[EWI].take_block(&mut evs, N, SR as f64);
        if let Some((l, r)) = b.play(&evs, N) { out.extend_from_slice(l); out.extend_from_slice(r); }
    }
    out
}
fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }

#[test]
fn the_plugin_stays_behind_the_apps_own_sounds_and_comes_back_as_it_was() {
    let mut a = browser(surge());
    assert!(a.rig_choices().0.contains(&OWN_NAME.to_string()));
    assert_eq!(a.rigs[EWI].chain, surge().chain, "nothing of the plugins changed");
    press(&mut a, Act::Down);
    let was = a.rigs[EWI].clone();
    assert_eq!(was.own.preset, 1);
    assert_eq!(Rig::from_text(&was.to_text()).unwrap(), was, "kept in the rig's file");
    press(&mut a, Act::Back);
    with_edit(&mut a, Act::Right);
    assert!(!a.own().on && a.rigs[EWI].chain == surge().chain, "back to the plugin, its state too");
    assert!(a.own_playing().is_none());
    // another plugin between the two in the list: passed on the way, it doesn't take the place of the one the arrows left
    // (a plugin with only settings of its own: a patch has its own place in the list, beside the app's sounds)
    let mut plain = surge();
    (plain.chain[0].state, plain.chain[0].called, plain.chain[0].preset) = (String::new(), String::new(), Some(3));
    let mut a = app(plain.clone());
    a.shell.au_instruments.insert(0, ("aumu:Pt9q:Mdrt".into(), "Pianoteq 9".into()));
    a.act_down(Act::Edit, Mods::default(), false, 1.0);
    press(&mut a, Act::Left);
    assert_eq!(a.rigs[EWI].chain[0].name, "Pianoteq 9");
    press(&mut a, Act::Left);
    a.act_up(Act::Edit);
    assert!(a.own().on && a.rigs[EWI].chain == plain.chain, "{:?}", a.rigs[EWI].chain);
    with_edit(&mut a, Act::Right);
    assert!(!a.own().on && a.rigs[EWI].chain == plain.chain, "one key back to it");
    // and one that was replaced comes back as it was set, after a relaunch too
    with_edit(&mut a, Act::Left);
    let mut b = app(Rig::from_text(&a.rigs[EWI].to_text()).unwrap());
    assert_eq!(b.rigs[EWI], a.rigs[EWI]);
    assert_eq!(b.rigs[EWI].chain[0].name, "Pianoteq 9");
    b.shell.au_instruments = a.shell.au_instruments.clone();
    with_edit(&mut b, Act::Right);
    assert_eq!(b.rigs[EWI].chain, plain.chain);
    // and a rig that never had a plugin
    let a = browser(Rig::default());
    assert!(a.rigs[EWI].chain.is_empty() && a.own_playing().is_some());
}

#[test]
fn arrows_reach_every_sound_and_the_settings_under_them() {
    let mut a = browser(Rig::default());
    let all: Vec<usize> = a.own_columns().into_iter().flat_map(|c| c.1).collect();
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..a.own_page().len() {
        while a.rig_page.own_at.is_none() { seen.insert(a.own().preset); press(&mut a, Act::Down); }
        press(&mut a, Act::Up);
        assert!(a.rig_page.own_at.is_none(), "↑ from the settings: back on the sound");
        for _ in 0..20 { press(&mut a, Act::Up); }
        press(&mut a, Act::Right);
    }
    assert_eq!(seen.len(), all.len(), "every sound under the arrows");
    // a setting changed: marked, kept; A locks it, so the next sound has it too; without, it goes
    for _ in 0..20 { press(&mut a, Act::Down); }
    let row = a.rig_page.own_at.unwrap();
    while own_spot(a.rig_page.own_at.unwrap()).1 != 1 { press(&mut a, Act::Up); }
    let i = a.rig_page.own_at.unwrap();
    assert!(row < OWN_ROWS.len());
    let key = OWN_ROWS[i].0;
    with_edit(&mut a, Act::Right);
    let v = a.own_value(a.own_param(i).unwrap());
    assert!(a.own().set.contains_key(key) && a.own_name().ends_with(" *"));
    press(&mut a, Act::Link);
    while a.rig_page.own_at.is_some() { press(&mut a, Act::Up); }
    press(&mut a, Act::Left);
    assert_eq!(a.own_value(a.own_param(i).unwrap()), v, "locked: the next sound has it");
    assert!(!a.own_name().ends_with('*'), "a locked one isn't a change of the sound's");
    // stars: A here, D goes from one to the next
    let first = a.own().preset;
    press(&mut a, Act::Link);
    press(&mut a, Act::Left);
    press(&mut a, Act::Left);
    press(&mut a, Act::Link);
    let second = a.own().preset;
    frame(&a, "282_own_sounds");
    tap(&mut a);
    assert_eq!(a.own().preset, first);
    tap(&mut a);
    assert_eq!(a.own().preset, second);
}

/// KEEP ON ALL SOUNDS and KEEP IN THIS SOUND (2026-12-23): what was changed goes along to every sound, or stays with its own.
#[test]
fn changes_go_along_or_stay_with_their_sound() {
    let mut a = browser(surge());
    let val = |a: &App, label: &str| { let i = OWN_ROWS.iter().position(|r| r.1 == label).unwrap(); a.own_value(a.own_param(i).unwrap()) };
    let change = |a: &mut App, label: &str, n: usize| { row(a, label); for _ in 0..n { with_edit(a, Act::Right); } };
    let next = |a: &mut App, k: Act| { a.rig_page.own_at = None; press(a, k); };
    let text = |a: &App| assert_eq!(Rig::from_text(&a.rigs[EWI].to_text()).unwrap(), a.rigs[EWI]);
    let base = (val(&a, "RESONANCE"), val(&a, "DRIVE"));
    let home = a.own().preset;
    // neither: gone with the next sound
    change(&mut a, "RESONANCE", 3);
    next(&mut a, Act::Down);
    next(&mut a, Act::Up);
    assert_eq!((a.own().preset, val(&a, "RESONANCE")), (home, base.0));
    // kept in the sound: back as it was left, also what is changed after the switch; the others don't have it
    change(&mut a, "RESONANCE", 3);
    let mine = val(&a, "RESONANCE");
    assert!(mine != base.0 && a.own_name().ends_with(" *"));
    row(&mut a, "KEEP IN THIS SOUND");
    tap(&mut a);
    assert!(!a.own_name().ends_with('*'));
    change(&mut a, "DRIVE", 2);
    let drive = val(&a, "DRIVE");
    next(&mut a, Act::Down);
    assert!(a.own().set.is_empty());
    text(&a);
    next(&mut a, Act::Up);
    assert_eq!((val(&a, "RESONANCE"), val(&a, "DRIVE")), (mine, drive));
    // BKSP on the sound doesn't take it away
    press(&mut a, Act::Delete);
    assert_eq!(val(&a, "RESONANCE"), mine);
    assert!(a.ms_msg.as_ref().is_some_and(|m| m.1.contains("KEEP IN THIS SOUND")));
    // on all sounds: every changed setting, over a kept sound's own too, which comes back with the lock off
    next(&mut a, Act::Down);
    let there = val(&a, "DRIVE");
    change(&mut a, "RESONANCE", 6);
    change(&mut a, "ATTACK", 4);
    let (all, attack) = (val(&a, "RESONANCE"), val(&a, "ATTACK"));
    assert_ne!(all, mine);
    assert_eq!(a.own_locked(), (0, 2));
    row(&mut a, "KEEP ON ALL SOUNDS");
    tap(&mut a);
    assert_eq!(a.own_locked(), (2, 0));
    frame(&a, "295_keep");
    next(&mut a, Act::Up);
    assert_eq!((val(&a, "RESONANCE"), val(&a, "ATTACK"), val(&a, "DRIVE")), (all, attack, drive));
    text(&a);
    next(&mut a, Act::Down);
    assert_eq!((val(&a, "RESONANCE"), val(&a, "DRIVE")), (all, there));
    // one more changed: not all of them any more; a tap takes it in, another lets all go
    change(&mut a, "DRIVE", 1);
    assert_eq!(a.own_locked(), (2, 1));
    row(&mut a, "KEEP ON ALL SOUNDS");
    tap(&mut a);
    assert_eq!(a.own_locked(), (3, 0));
    tap(&mut a);
    assert_eq!(a.own().locks.len(), 0);
    next(&mut a, Act::Up);
    assert_eq!((val(&a, "RESONANCE"), val(&a, "DRIVE")), (mine, drive), "the sound's own again");
    // the switch off: still here now, as it came the next time
    row(&mut a, "KEEP IN THIS SOUND");
    with_edit(&mut a, Act::Left);
    assert_eq!(val(&a, "RESONANCE"), mine);
    next(&mut a, Act::Down);
    next(&mut a, Act::Up);
    assert_eq!((val(&a, "RESONANCE"), val(&a, "DRIVE")), base);
    text(&a);
}

/// The settings' row `label`, the cursor on it.
fn row(a: &mut App, label: &str) {
    let i = OWN_ROWS.iter().position(|r| r.1 == label).unwrap();
    a.rig_page.own_at = Some(i);
}
fn pick(a: &mut App, name: &str) {
    let Some(p) = a.own_list() else { panic!() };
    let noteline_core::sound::Fmt::Pick(names) = p.fmt else { panic!() };
    a.rigs[EWI].own.preset = names.iter().position(|n| *n == name).unwrap();
}

/// ECHO PATCH: the published delay patches on any sound; ECHOES comes along, A keeps both, BKSP gives the sound's own back.
#[test]
fn a_delay_patch_goes_on_any_sound_and_stays_with_a() {
    use noteline_core::delays::{patch, PATCHES, PLAIN};
    let mut a = browser(surge());
    pick(&mut a, "warm saw");
    row(&mut a, "ECHO PATCH");
    let val = |a: &App, label: &str| { let i = OWN_ROWS.iter().position(|r| r.1 == label).unwrap(); a.own_value(a.own_param(i).unwrap()) };
    let was = (val(&a, "ECHO PATCH"), val(&a, "ECHOES"));
    assert!(patch(was.0 as usize).is_none());
    // the families by ←→, the patches by ↑↓: all of them are reached
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..6 { with_edit(&mut a, Act::Right); for _ in 0..14 { seen.insert(val(&a, "ECHO PATCH") as usize); with_edit(&mut a, Act::Up); } seen.insert(val(&a, "ECHO PATCH") as usize); with_edit(&mut a, Act::Down); }
    for _ in 0..40 { seen.insert(val(&a, "ECHO PATCH") as usize); with_edit(&mut a, Act::Down); }
    for _ in 0..40 { seen.insert(val(&a, "ECHO PATCH") as usize); with_edit(&mut a, Act::Up); }
    assert!((PLAIN..PLAIN + PATCHES.len()).all(|m| seen.contains(&m)), "{seen:?}");
    // the first one as it was made; how much is the player's from then on
    press(&mut a, Act::Delete);
    assert_eq!((val(&a, "ECHO PATCH"), val(&a, "ECHOES")), was, "BKSP: the sound's own, its amount too");
    while patch(val(&a, "ECHO PATCH") as usize).is_none_or(|p| p.name != "lead 1") { let k = if patch(val(&a, "ECHO PATCH") as usize).is_none() { Act::Right } else { Act::Up }; with_edit(&mut a, k); }
    assert_eq!(val(&a, "ECHOES"), 100.0);
    row(&mut a, "ECHOES");
    for _ in 0..4 { with_edit(&mut a, Act::Down); }
    row(&mut a, "ECHO PATCH");
    with_edit(&mut a, Act::Up);
    assert_eq!((patch(val(&a, "ECHO PATCH") as usize).unwrap().name, val(&a, "ECHOES")), ("lead 2", 60.0), "another patch: as much of it");
    // A: on the next sound too, as much of it
    press(&mut a, Act::Link);
    a.act_down(Act::Edit, Mods::default(), false, 1.0);
    frame(&a, "284_echo_patch");
    a.act_up(Act::Edit);
    while a.rig_page.own_at.is_some() { press(&mut a, Act::Up); }
    press(&mut a, Act::Down);
    if a.rig_page.own_at.is_some() { press(&mut a, Act::Up); press(&mut a, Act::Up); }
    assert_eq!((patch(val(&a, "ECHO PATCH") as usize).unwrap().name, val(&a, "ECHOES")), ("lead 2", 60.0));
    assert!(!a.own_name().ends_with('*'), "{}", a.own_name());
    assert_eq!(Rig::from_text(&a.rigs[EWI].to_text()).unwrap(), a.rigs[EWI]);
}

/// On SOUNDS: DELAY MODE has them too, by their kinds; picked while MIX is at 0 it is heard at once.
#[test]
fn a_delay_patch_on_the_sounds_page() {
    use noteline_core::delays::patch;
    let mut song = Song::metal_demo();
    let ch = song.tracks.iter().find(|t| t.sound == 1).unwrap().ch;
    song.sound_set.insert((ch, "lead.d_mix".into()), 0.0);
    let mut a = app(Rig::default());
    a.load_song(song, 1.0);
    a.go_to(Area::Sounds);
    let ps = noteline_synth::params("lead", 0);
    let at = |k: &str| ps.iter().position(|p| p.key == k).unwrap();
    a.snd.inst = noteline_core::sound::instruments(&a.song).iter().position(|(c, _)| *c == ch).unwrap();
    a.snd.param = Some(at("d_mode"));
    let v = |a: &App, k: &str| noteline_core::sound::value(&a.song, ch, "lead", &ps[at(k)]);
    with_edit(&mut a, Act::Right);
    with_edit(&mut a, Act::Right);
    assert_eq!((patch(v(&a, "d_mode") as usize).unwrap().name, v(&a, "d_mix")), ("lead 1", 100.0));
    with_edit(&mut a, Act::Right);
    a.act_down(Act::Edit, Mods::default(), false, 1.0);
    frame(&a, "285_echo_patch_sounds");
    a.act_up(Act::Edit);
    assert_eq!(patch(v(&a, "d_mode") as usize).unwrap().name, "chorus 1");
}

/// A patch makes a sound wide and long, never louder or much softer than the sound alone, on every note of a scale.
#[test]
fn a_delay_patch_keeps_the_sound_as_loud() {
    use noteline_core::delays::{PATCHES, PLAIN};
    let mut a = browser(Rig::default());
    let level = |a: &mut App, set: Option<usize>| {
        a.rigs[EWI].own.set = set.map(|m| [("d_mode".to_string(), (PLAIN + m) as f32), ("d_mix".to_string(), 100.0)].into()).unwrap_or([("d_mix".to_string(), 0.0)].into());
        a.rigs_changed();
        let mut b = Blown::new(SR, N);
        let e = a.shell.rigs[EWI].clone();
        hear(a, &mut b, 0.05);
        e.play([0xB0, 2, 100]);
        let mut pow = 0.0;
        let mut peak = 0.0f32;
        for n in [48u8, 55, 62, 64, 69, 71, 76] {
            e.play([0x90, n, 100]);
            let x = both(a, &mut b, 0.7);
            e.play([0x80, n, 0]);
            pow += x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32;
            peak = x.iter().fold(peak, |p, v| p.max(v.abs()));
        }
        (10.0 * (pow / 7.0).log10(), peak)
    };
    for name in ["warm saw", "hot saw", "warm sine"] {
        pick(&mut a, name);
        let alone = level(&mut a, None);
        for (m, p) in PATCHES.iter().enumerate() {
            let (db, peak) = level(&mut a, Some(m));
            if std::env::var("LOUD").is_ok() { println!("{name} {}: {:+.1} dB, peak {peak:.2} (alone {:.2})", p.name, db - alone.0, alone.1); }
            assert!((db - alone.0).abs() < 3.0 && peak < 2.0, "{name}, {}: {:+.1} dB, peak {peak:.2}", p.name, db - alone.0);
        }
    }
}

/// SECOND PATCH: any of them on top of the first, after it or beside it; A takes it along to every sound with its amount and its way.
#[test]
fn a_second_delay_patch_on_top_of_the_first() {
    let mut a = browser(surge());
    let val = |a: &App, label: &str| { let i = OWN_ROWS.iter().position(|r| r.1 == label).unwrap(); let p = a.own_param(i).unwrap(); p.show(a.own_value(p)) };
    pick(&mut a, "warm saw");
    row(&mut a, "ECHO PATCH");
    while val(&a, "ECHO PATCH") != "lead 1" { with_edit(&mut a, Act::Right); }
    row(&mut a, "SECOND PATCH");
    assert_eq!(val(&a, "SECOND PATCH"), "off");
    while val(&a, "SECOND PATCH") != "chorus 1" { with_edit(&mut a, Act::Right); }
    assert_eq!((val(&a, "ECHO PATCH").as_str(), val(&a, "SECOND ECHOES").as_str(), val(&a, "THE TWO GO").as_str()), ("lead 1", "100 %", "in a row"));
    press(&mut a, Act::Link);
    a.act_down(Act::Edit, Mods::default(), false, 1.0);
    frame(&a, "291_second_patch");
    a.act_up(Act::Edit);
    row(&mut a, "THE TWO GO");
    with_edit(&mut a, Act::Right);
    assert_eq!(val(&a, "THE TWO GO"), "side by side");
    frame(&a, "292_second_patch_way");
    row(&mut a, "SECOND ECHOES");
    with_edit(&mut a, Act::Down);
    assert_eq!(val(&a, "SECOND ECHOES"), "90 %");
    let back = Rig::from_text(&a.rigs[EWI].to_text()).unwrap();
    assert_eq!(back, a.rigs[EWI]);
    a.rig_page.own_at = None;
    press(&mut a, Act::Down);
    assert_eq!(a.own_name(), "early saw");
    assert_eq!((val(&a, "SECOND PATCH").as_str(), val(&a, "SECOND ECHOES").as_str(), val(&a, "THE TWO GO").as_str()), ("chorus 1", "90 %", "side by side"));
    assert_eq!(val(&a, "ECHO PATCH"), "ping-pong", "the first wasn't locked");
    row(&mut a, "SECOND PATCH");
    press(&mut a, Act::Delete);
    assert_eq!(val(&a, "SECOND PATCH"), "off");
}

/// Two patches, either way, are about as loud as the sound alone; one with its amount at 0 or with ON off is the first alone.
#[test]
fn two_delay_patches_keep_the_sound_as_loud() {
    use noteline_core::delays::{PATCHES, PLAIN};
    let of = |n: &str| PATCHES.iter().position(|p| p.name == n).unwrap();
    let mut a = browser(Rig::default());
    let play = |a: &mut App, set: &[(&str, f32)]| {
        a.rigs[EWI].own.set = set.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        a.rigs_changed();
        let mut b = Blown::new(SR, N);
        let e = a.shell.rigs[EWI].clone();
        hear(a, &mut b, 0.05);
        e.play([0xB0, 2, 100]);
        [48u8, 55, 62, 64, 69].iter().flat_map(|n| { e.play([0x90, *n, 100]); let x = both(a, &mut b, 0.6); e.play([0x80, *n, 0]); x }).collect::<Vec<f32>>()
    };
    pick(&mut a, "warm saw");
    let alone = play(&mut a, &[("d_mix", 0.0)]);
    for (one, two) in [("lead 1", "chorus 1"), ("lead 1", "lead 1"), ("chorus 1", "echo 1"), ("swell 2", "lead 1"), ("lead 3", "swell 2"), ("swell 1", "swell 2"), ("two mics", "lead 9")] {
        for way in [0.0, 1.0] {
            let x = play(&mut a, &[("d_mode", (PLAIN + of(one)) as f32), ("d_mix", 100.0), ("d2_patch", (1 + of(two)) as f32), ("d2_way", way)]);
            let (d, peak) = (20.0 * (rms(&x) / rms(&alone)).log10(), x.iter().fold(0.0f32, |p, v| p.max(v.abs())));
            println!("{one} + {two}, {way}: {d:+.1} dB, peak {peak:.2}");
            // (a swell into a swell takes longer than these notes to come up)
            assert!(d.abs() < if two == "swell 2" && one == "swell 1" { 6.0 } else { 2.5 } && peak < 2.0, "{one} + {two}, {way}: {d:+.1} dB, peak {peak:.2}");
        }
    }
    let first = [("d_mode", (PLAIN + of("lead 1")) as f32), ("d_mix", 100.0)];
    let one = play(&mut a, &first);
    for way in [0.0, 1.0] {
        let x = play(&mut a, &[first[0], first[1], ("d2_patch", 3.0), ("d2_mix", 0.0), ("d2_way", way)]);
        assert!(x == one, "at 0: not there");
        // a little of it: a little change
        let x = play(&mut a, &[first[0], first[1], ("d2_patch", 3.0), ("d2_mix", 1.0), ("d2_way", way)]);
        let off = x.iter().zip(&one).map(|(a, b)| (a - b).powi(2)).sum::<f32>() / one.iter().map(|v| v * v).sum::<f32>();
        assert!(off < 0.01, "{way}: {off}");
    }
}

#[test]
fn a_phrase_goes_round_until_enter_a_note_blown_or_another_page() {
    let mut a = browser(surge());
    let mut b = Blown::new(SR, N);
    assert!(rms(&hear(&a, &mut b, 0.3)) < 1e-6, "nothing blown: nothing heard");
    press(&mut a, Act::Hear);
    let e = a.shell.rigs[EWI].clone();
    assert!(e.round());
    frame(&a, "283_own_phrase");
    let one = hear(&a, &mut b, 3.0);
    assert!(rms(&one) > 0.02, "{}", rms(&one));
    // another sound while it goes round: no gap
    press(&mut a, Act::Down);
    assert!(e.round());
    let two = hear(&a, &mut b, 0.5);
    assert!(two.chunks(4800).all(|c| rms(c) > 0.003), "it plays on through the change");
    // ENTER: over
    press(&mut a, Act::Hear);
    assert!(!e.round());
    hear(&a, &mut b, 4.0);
    assert!(rms(&hear(&a, &mut b, 0.3)) < 1e-4, "let go");
    // a note from the instrument stops it
    press(&mut a, Act::Hear);
    hear(&a, &mut b, 1.0);
    e.play([0x90, 80, 127]);
    assert!(!e.round());
    let mut out = Vec::with_capacity(512);
    e.take(&mut out);
    let mut on = std::collections::BTreeSet::new();
    for (_, m) in &out { if m[0] == 0x90 { on.insert(m[1]); } }
    assert_eq!(on.into_iter().collect::<Vec<_>>(), vec![68], "the phrase's notes let go before, the player's struck");
    e.play([0x80, 80, 0]);
    // another page
    press(&mut a, Act::Hear);
    a.go_to(Area::Pattern);
    press(&mut a, Act::Down);
    assert!(!e.round());
}

#[test]
fn what_was_played_last_goes_round_with_its_breath() {
    let mut a = browser(Rig::default());
    let e = a.shell.rigs[EWI].clone();
    assert!(e.phrase().is_none());
    assert_ne!(a.own_phrase(), 0);
    e.play([0xB0, 2, 60]);
    for n in [60, 62, 64] { e.play([0x90, n, 127]); e.play([0xB0, 2, 70 + n]); e.play([0x80, n, 0]); }
    let p = e.phrase().expect("three notes are a phrase");
    assert_eq!(p[0].1, [0xB0, 2, 60], "the breath it began on");
    assert_eq!(p.iter().filter(|x| x.1[0] == 0x90).count(), 3);
    assert_eq!(a.own_phrase(), 0, "ENTER plays the player's own from now on");
    // the test note isn't one, nor is a phrase going round heard as played
    press(&mut a, Act::Hear);
    let mut out = Vec::with_capacity(2048);
    for _ in 0..100 { e.take_block(&mut out, N, SR as f64); out.clear(); }
    press(&mut a, Act::Hear);
    assert_eq!(e.phrase().unwrap(), p);
}

#[test]
fn the_built_in_phrases_are_slurred_end_let_go_and_sound_at_their_pitch() {
    for which in 1..PHRASES.len() {
        for tr in [-12, 0, 5] {
            let ev = demo(which, tr);
            assert!(ev.len() < noteline_core::phrase::MOST && ev.windows(2).all(|w| w[0].0 <= w[1].0), "{}", PHRASES[which]);
            let mut down = vec![];
            for (_, m) in &ev { match m[0] { 0x90 => down.push(m[1]), 0x80 => down.retain(|n| *n != m[1]), _ => {} } assert!(down.len() <= 2); }
            assert!(down.is_empty());
            let first = ev.iter().find(|e| e.1[0] == 0x90).unwrap().1[1] as i32 + tr;
            assert_eq!(first, [0, 43, 57, 62][which]);
        }
    }
}

/// The breath is the volume, the plate a small push upwards, on every sound of the list.
#[test]
fn every_sound_answers_the_breath_and_the_plate_and_changes_without_a_click() {
    let mut a = browser(Rig::default());
    let n = a.own_columns().iter().map(|c| c.1.len()).sum::<usize>();
    let mut b = Blown::new(SR, N);
    let e = a.shell.rigs[EWI].clone();
    e.play([0x90, 62, 127]);
    for i in (0..n).step_by(3) {
        a.rigs[EWI].own.preset = i;
        a.rigs_changed();
        e.play([0xB0, 2, 120]);
        hear(&a, &mut b, 0.5);
        let loud = rms(&hear(&a, &mut b, 0.2));
        e.play([0xB0, 2, 40]);
        hear(&a, &mut b, 0.8);
        let soft = rms(&hear(&a, &mut b, 0.2));
        assert!(loud > 0.08 && loud < 1.1 && soft < loud * 0.6 && soft > 1e-4, "{}: {soft} .. {loud}", a.own_name());
    }
}

/// The user's vibrato: the lower plate (CC 11) bends up only, 15 cents at most, on a plain and on a bowed sound.
#[test]
fn the_plate_pushes_the_pitch_a_little_up() {
    let mut a = browser(Rig::default());
    let find = |a: &mut App, name: &str| { let all: Vec<usize> = a.own_columns().into_iter().flat_map(|c| c.1).collect(); for i in all { a.rigs[EWI].own.preset = i; if a.own_name() == name { a.rigs_changed(); return; } } panic!("{name}"); };
    // the pitch by the phase of the note's own sine over a second, against the note's
    let cents = |x: &[f32], hz: f32| {
        let ph = |from: usize| { let (mut c, mut s) = (0.0f64, 0.0f64); for (i, v) in x[from..from + 9600].iter().enumerate() { let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / 9600.0).cos(); let p = std::f64::consts::TAU * hz as f64 * (from + i) as f64 / SR as f64; c += *v as f64 * w * p.cos(); s += *v as f64 * w * p.sin(); } s.atan2(c) };
        let (a, b) = (ph(0), ph(4800));
        let d = (a - b + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        1200.0 * (1.0 + d / (std::f64::consts::TAU * hz as f64 * 0.1)).log2()
    };
    for name in ["breath saw", "suite cello", "two reeds"] {
        find(&mut a, name);
        let mut b = Blown::new(SR, N);
        let e = a.shell.rigs[EWI].clone();
        for m in [[0xB0, 11, 0], [0xB0, 2, 110], [0x90, 57, 127]] { e.play(m); }
        hear(&a, &mut b, 2.0);
        let still = cents(&hear(&a, &mut b, 0.5), 220.0);
        e.play([0xB0, 11, 127]);
        hear(&a, &mut b, 0.5);
        let pushed = cents(&hear(&a, &mut b, 0.5), 220.0);
        e.play([0xB0, 11, 0]);
        e.play([0x80, 57, 0]);
        println!("{name}: {still:.1} -> {pushed:.1} cents");
        assert!((pushed - still - 15.0).abs() < 5.0, "{name}: {still} -> {pushed}");
    }
}

/// Random keys on the page while the instrument plays: the sound stays a sound, nothing hangs once all is let go.
/// SEEDS=60 LEN=600 in --release for a long run.
#[test]
fn random_keys_while_it_plays() {
    let env = |n: &str, d: u64| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    for seed in 0..env("SEEDS", 4) {
        let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut r = move |m: usize| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((s >> 33) % m as u64) as usize };
        let mut a = browser(if seed % 2 == 0 { surge() } else { Rig::default() });
        // (STEPS WAIT and LEAPS WAIT on in some)
        a.rigs[EWI].step_wait = [0.0, 4.0, 50.0, 0.0][seed as usize % 4];
        a.rigs[EWI].move_wait = [0.0, 25.0, 0.0, 50.0][seed as usize % 4];
        a.rigs[EWI].wait = [0.0, 8.0, 0.0, 20.0][seed as usize % 4];
        a.rigs_changed();
        let mut b = Blown::new(SR, N);
        let e = a.shell.rigs[EWI].clone();
        let mut down: Vec<u8> = vec![];
        for _ in 0..env("LEN", 150) {
            let k = [Act::Up, Act::Down, Act::Left, Act::Right, Act::Link, Act::Hear, Act::Delete, Act::Back, Act::Down, Act::Right][r(10)];
            match r(8) {
                0..=2 => press(&mut a, k),
                3 => with_edit(&mut a, k),
                4 => tap(&mut a),
                5 => { let n = 50 + r(40) as u8; if down.contains(&n) { down.retain(|x| *x != n); e.play([0x80, n, 0]); } else { down.push(n); e.play([0x90, n, 127]); } }
                6 => e.play([0xB0, [2, 11, 1][r(3)], r(128) as u8]),
                _ => e.play([0xE0, r(128) as u8, r(128) as u8]),
            }
            let x = hear(&a, &mut b, 0.02);
            assert!(x.iter().all(|v| v.is_finite() && v.abs() < 8.0), "seed {seed}: {}", a.own_name());
            assert_eq!(Rig::from_text(&a.rigs[EWI].to_text()).unwrap(), a.rigs[EWI]);
        }
        for n in down.drain(..) { e.play([0x80, n, 0]); }
        e.stop();
        assert!(e.down().is_empty());
        let left = (0..12).map(|_| rms(&hear(&a, &mut b, 1.0))).last().unwrap();
        assert!(left < 1e-4, "seed {seed}: {} still sounds ({left})", a.own_name());
    }
}

/// A key held on the instrument while a phrase goes round that passes by the same note on its way (LEAPS WAIT keeps it back):
/// let go, it doesn't sound on (`random_keys_while_it_plays` met it once on a busy Mac, 2026-12-28).
#[test]
fn a_key_held_under_a_phrase_that_passes_by_it_is_let_go() {
    let mut a = browser(Rig::default());
    pick(&mut a, "silk lead");
    a.rigs[EWI].wait = 8.0;
    a.rigs_changed();
    let mut b = Blown::new(SR, N);
    let e = a.shell.rigs[EWI].clone();
    for m in [[0xB0, 2, 100], [0x90, 76, 100]] { e.play(m); }
    assert!(rms(&hear(&a, &mut b, 0.3)) > 1e-3);
    e.go_round(&[(0.0, [0x90, 61, 100]), (0.1, [0x90, 76, 100]), (0.1, [0x80, 61, 0]), (0.103, [0x80, 76, 0]), (0.103, [0x90, 64, 100]), (0.3, [0x80, 64, 0])]);
    hear(&a, &mut b, 0.4);
    e.play([0x80, 76, 0]);
    e.stop();
    // (still blowing: `stop` takes the breath down)
    e.play([0xB0, 2, 100]);
    let left = (0..12).map(|_| rms(&hear(&a, &mut b, 1.0))).last().unwrap();
    assert!(left < 1e-4, "still sounds ({left})");
}

/// The settings' last column is a short one: the arrows stay on what is there, and every one is reached.
#[test]
fn every_setting_under_the_sounds_is_reached() {
    let mut a = browser(surge());
    let mut seen = std::collections::BTreeSet::new();
    for r in OWN_ROWS { if r.0.is_empty() { continue; } row(&mut a, r.1); seen.insert(a.rig_page.own_at.unwrap()); assert!(a.own_param(a.rig_page.own_at.unwrap()).is_some(), "{}", r.1); }
    assert_eq!(seen.len(), OWN_ROWS.len() - 3, "but for the phrase and the two switches");
    for _ in 0..9 { press(&mut a, Act::Right); }
    for _ in 0..9 { press(&mut a, Act::Down); }
    assert_eq!(a.rig_page.own_at, Some(OWN_ROWS.len() - 1));
    frame(&a, "286_own_settings_end");
}

/// The left stick: from any sound straight onto the settings and back, to the setting left there; family to family. On the
/// keyboard U I O P do the same, and the song behind the page stays as it is.
#[test]
fn the_left_stick_goes_down_to_the_settings_and_back() {
    use noteline_core::pad::Button::{self, *};
    let stick = |a: &mut App, b: Button| { a.pad_down(b, 1.0); a.pad_up(b, 1.0); };
    let mut a = browser(surge());
    let at = (a.seq_cur, a.layout);
    pick(&mut a, "legato lead");
    stick(&mut a, LDown);
    assert_eq!(a.rig_page.own_at, Some(0));
    for _ in 0..2 { stick(&mut a, LRight); }
    press(&mut a, Act::Down);
    let i = a.rig_page.own_at.unwrap();
    assert_eq!(own_spot(i), (2, 1));
    stick(&mut a, LUp);
    assert!(a.rig_page.own_at.is_none() && a.own_name() == "legato lead");
    stick(&mut a, LRight);
    let fams = a.own_columns();
    let fam = |a: &App| fams.iter().position(|f| f.1.contains(&a.own().preset)).unwrap();
    assert_eq!((fam(&a), a.own().preset), (2, fams[2].1[0]), "the next family's first");
    stick(&mut a, LDown);
    assert_eq!(a.rig_page.own_at, Some(i), "where it was left");
    for _ in 0..9 { stick(&mut a, LRight); }
    assert_eq!(own_spot(a.rig_page.own_at.unwrap()).0, own_spot(OWN_ROWS.len() - 1).0);
    stick(&mut a, LUp);
    for _ in 0..30 { stick(&mut a, LRight); }
    assert_eq!(fam(&a), fams.len() - 1);
    for _ in 0..30 { stick(&mut a, LLeft); }
    assert!(a.snd.param.is_none(), "past the first family: the list on the left");
    stick(&mut a, LRight);
    assert!(a.snd.param.is_some());
    assert_eq!((a.seq_cur, a.layout), at);
}

/// WAVE and SECOND WAVE: every wave can be blown on any of the sounds, about as loud as the sound's own (but for the noises), in
/// the middle of a held note too; A keeps it for the next sound.
#[test]
fn any_wave_on_any_sound() {
    let mut a = browser(surge());
    let i = OWN_ROWS.iter().position(|r| r.1 == "WAVE").unwrap();
    let p = a.own_param(i).unwrap();
    let noteline_core::sound::Fmt::Pick(names) = p.fmt else { panic!() };
    assert_eq!((p.pick_order().len(), p.sub.len()), (names.len(), names.len()));
    assert_eq!(p.subs(), ["simple", "instrument", "bow reed", "noise"]);
    for name in ["warm saw", "suite cello", "liquid lead", "warm sine"] {
        pick(&mut a, name);
        a.rigs[EWI].own.set.clear();
        a.rigs_changed();
        let mut b = Blown::new(SR, N);
        let e = a.shell.rigs[EWI].clone();
        for m in [[0xB0, 2, 100], [0x90, 69, 100]] { e.play(m); }
        hear(&a, &mut b, 0.8);
        let own = rms(&hear(&a, &mut b, 0.4));
        row(&mut a, "WAVE");
        // to the first of them, then through them all, as the hand does it
        for _ in 0..40 { with_edit(&mut a, Act::Down); }
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..names.len() {
            let w = a.own_value(a.own_param(i).unwrap()) as usize;
            seen.insert(w);
            let x = hear(&a, &mut b, 0.5);
            assert!(x.iter().all(|v| v.is_finite() && v.abs() < 8.0), "{name} on {}", names[w]);
            let step = x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            assert!(step < 2.0, "{name} to {}: a click ({step})", names[w]);
            let d = 20.0 * (rms(&x[x.len() / 2..]) / own).log10();
            // (a sound made on the bow is loud: 8 dB down on some; the others within 7)
            if p.sub[w] != "noise" { assert!(d.abs() < if name == "suite cello" { 9.0 } else { 7.0 }, "{name} on {}: {d:.1} dB", names[w]); }
            with_edit(&mut a, Act::Up);
        }
        assert_eq!(seen.len(), names.len(), "{name}: {seen:?}");
        e.play([0x80, 69, 0]);
    }
    // the list in its kinds, and A: the next sound has it
    pick(&mut a, "warm saw");
    row(&mut a, "WAVE");
    press(&mut a, Act::Delete);
    with_edit(&mut a, Act::Right);
    let w = a.own_value(a.own_param(i).unwrap());
    assert_eq!(names[w as usize], "violin");
    a.act_down(Act::Edit, Mods::default(), false, 1.0);
    frame(&a, "287_own_wave");
    a.act_up(Act::Edit);
    press(&mut a, Act::Link);
    a.rig_page.own_at = None;
    press(&mut a, Act::Down);
    assert_eq!(a.own_value(a.own_param(i).unwrap()), w);
    frame(&a, "288_own_sounds_hint");
}
