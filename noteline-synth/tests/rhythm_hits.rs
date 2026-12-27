//! The RHY page with the sounds (2026-12-15): what a hit can sound like, picked on the page; the metronome's tick is heard over
//! the demos' drums without covering them. Frames 260–261.
#[path = "../../noteline-core/tests/scratch/mod.rs"]
mod scratch;
use noteline_core::{app::{App, Area, Key, Mods, HITS}, model::Song, player::MidiEvent, sound::{self, Fmt}, view, Canvas};
use noteline_synth::{params, Synth};

const CH: u8 = 9;
fn app() -> App {
    let mut a = App::new(Song::two_five_one());
    a.set_library(scratch::scratch("rhythm_hits_lib"));
    a.shell.sound_on = true;
    a.shell.sound_params = params;
    a.shell.shapes = noteline_synth::SHAPES;
    a.update(0.0);
    a.go_to(Area::Rhythm);
    a
}
fn key(a: &mut App, k: Key) { a.key_down(k, Mods::default(), false, 0.0); a.key_up(k); }
fn hold(a: &mut App, h: Key, k: Key) { a.key_down(h, Mods::default(), false, 0.0); key(a, k); a.key_up(h); }
fn shot(a: &App, name: &str) {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    view::draw(&mut c, a, 0.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
}
fn settings(a: &mut App, row: usize) { key(a, Key::J); for _ in 0..row { key(a, Key::K); } }

/// The page's synth playing one hit: its peak, and its strength from 2 to 4 kHz over the first 43 ms (dB).
fn hit(a: &App) -> (f32, f64) {
    let song = a.rhythm_song().unwrap();
    let n = song.patterns[0][0].notes.values().next().unwrap();
    let mut y = Synth::new(48000.0);
    y.follow(song);
    let (mut l, mut r) = (vec![0.0f32; 24000], vec![0.0f32; 24000]);
    y.render_events(&mut l, &mut r, &[(0, MidiEvent::on(0.0, CH, n.midi as u8, 127).msg), (6000, MidiEvent::off(0.0, CH, n.midi as u8).msg)]);
    (l.iter().fold(0.0, |m: f32, x| m.max(x.abs())), band(&l[..2048]))
}
fn band(x: &[f32]) -> f64 {
    let n = x.len() as f64;
    let e: f64 = (0..).map(|k| 2000.0 + k as f64 * 48000.0 / n).take_while(|f| *f < 4000.0).map(|f| {
        let w = std::f64::consts::TAU * f / 48000.0;
        let (a, b) = x.iter().enumerate().fold((0.0, 0.0), |(a, b), (i, v)| (a + *v as f64 * (w * i as f64).cos(), b + *v as f64 * (w * i as f64).sin()));
        (a * a + b * b) / (n * n)
    }).sum();
    10.0 * (e + 1e-12).log10()
}

#[test]
fn every_sound_of_a_hit_is_there_and_heard() {
    let mut a = app();
    settings(&mut a, 1);
    for (i, h) in HITS.iter().enumerate() {
        assert_eq!(a.rhythm.as_ref().unwrap().rhythm_hit(), i);
        if !h.3.is_empty() {
            let Fmt::Pick(names) = params(h.2, 0).iter().find(|p| p.key == sound::PRESET_KEY).unwrap().fmt else { panic!() };
            let k = names.iter().position(|n| *n == h.3).unwrap_or_else(|| panic!("no preset {}", h.3));
            assert_eq!(sound::preset_of(a.rhythm_song().unwrap(), CH, h.2), k, "{}", h.1);
        } else { assert_eq!(sound::DRUM_KINDS[h.4 as usize % 12], if h.1 == "stick" { "stick" } else { h.1 }, "a drum's own note"); }
        let (pk, _) = hit(&a);
        assert!((0.04..0.8).contains(&pk), "{}: {pk}", h.1);
        hold(&mut a, Key::D, Key::L);                          // D+↑: the next one
    }
}

#[test]
fn the_tick_cuts_through_the_drums_and_stays_under_them() {
    let (pk, at) = hit(&app());
    // the drum demo: how loud it gets, and how strong from 2 to 4 kHz most of the time
    let song = Song::drum_demo();
    let mut y = Synth::new(48000.0);
    y.follow(&song);
    let mut p = noteline_core::player::Player::new();
    p.built_in_sounds = true;
    p.start_at(&song, 0, 0.0, 0.0);
    let (mut all, mut t) = (vec![], 0.0);
    for _ in 0..600 {
        p.schedule(&song, t);
        let mut ev = vec![];
        p.drain_into(t + 512.0 / 48000.0, &mut ev);
        let ev: Vec<_> = ev.iter().map(|e| ((((e.t - t) * 48000.0).max(0.0) as usize).min(511), e.msg)).collect();
        let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
        y.render_events(&mut l, &mut r, &ev);
        all.extend(l);
        t += 512.0 / 48000.0;
    }
    let loud = all.iter().fold(0.0, |m: f32, x| m.max(x.abs()));
    let mut b: Vec<f64> = all.as_chunks::<2048>().0.iter().map(|c| band(c)).collect();
    b.sort_by(f64::total_cmp);
    let most = b[b.len() * 8 / 10];
    assert!(pk < loud * 0.7, "not over them: {pk} of {loud}");
    assert!(at > most && at < most + 6.0, "heard where they leave room: {at:.1} dB, theirs under {most:.1} dB most of the time");
}

#[test]
fn the_settings_make_the_hit() {
    let mut a = app();
    settings(&mut a, 1);
    a.key_down(Key::D, Mods::default(), false, 0.0);
    key(&mut a, Key::L);
    shot(&a, "260_rhythm_sound");
    key(&mut a, Key::Semicolon);                               // →: the drums
    a.key_up(Key::D);
    let show = |a: &App| { let r = a.rhythm.as_ref().unwrap(); r.rhythm_rows().iter().map(|x| r.rhythm_show(*x)).collect::<Vec<_>>() };
    assert_eq!(show(&a)[1..7], ["kick", "C2", "100", "6.25%", "0.0 dB", "4"]);
    // a drum's note says which drum: SOUND goes with it, the octave its variation
    key(&mut a, Key::K);
    hold(&mut a, Key::D, Key::Semicolon);
    assert_eq!(show(&a)[1..3], ["stick", "Db2"]);
    hold(&mut a, Key::D, Key::L);
    assert_eq!(show(&a)[1..3], ["stick", "Db3"]);
    // LEVEL: 6 steps of half a dB; heard
    let before = hit(&a).0;
    for _ in 0..3 { key(&mut a, Key::K); }
    for _ in 0..2 { hold(&mut a, Key::D, Key::K); }
    let after = hit(&a).0;
    assert_eq!(show(&a)[5], "-6.0 dB");
    assert!((20.0 * (after / before).log10() + 6.0).abs() < 1.0, "{before} → {after}");
    // BKSP: each as it came; an undo step each; the song beside it untouched
    for _ in 0..5 { key(&mut a, Key::Backspace); key(&mut a, Key::L); }
    assert_eq!(show(&a)[1..7], ["tick", "E5", "100", "6.25%", "0.0 dB", "4"]);
    assert!(a.song == Song::two_five_one());
    shot(&a, "261_rhythm_settings");
    // kept with the session, the sound too
    let text = a.session_text();
    let mut b = app();
    assert!(b.restore_session(&text, 0.0, &|_| None));
    assert!(b.rhythm_song().unwrap() == a.rhythm_song().unwrap());
}
