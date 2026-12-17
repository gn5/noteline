//! What the built-in sounds cost, as the app's audio callback does it (player, follow, render), per
//! 256-frame block at 48 kHz: playing, then stopped. `cargo run --release -p noteline-synth --example cpu`
//! (a song file as the argument, else the metal demo; NOTELINE_SESSION=path uses an app session's song).
use std::time::Instant;
use noteline_core::model::Song;
use noteline_core::App;
use noteline_synth::Synth;

fn main() {
    let song = if let Some(p) = std::env::args().nth(1) {
        Song::from_text(&std::fs::read_to_string(p).expect("read the song")).expect("a song")
    } else if let Some(p) = std::env::var_os("NOTELINE_SESSION") {
        let mut a = App::new(Song::metal_demo());
        a.restore_session(&std::fs::read_to_string(p).expect("read the session"), 0.0, &|_| None);
        a.song
    } else { Song::metal_demo() };
    let mut app = App::new(song);
    app.shell.sound_on = true;
    app.shell.sound_params = noteline_synth::params; app.shell.sound_arts = noteline_synth::articulations; app.shell.shapes = noteline_synth::SHAPES;
    let sr = 48000.0;
    let n = 256;
    let mut synth = Synth::new(sr as f32);
    synth.share_meters(&app.shell.meters);
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    let block = n as f64 / sr;
    let mut t = 0.0;
    app.player.start_at(&app.song, 0, 0.0, 0.01);
    let mut run = |app: &mut App, secs: f64, label: &str, t: &mut f64| {
        let (mut follow, mut render, mut worst) = (0.0, 0.0, 0.0f64);
        let blocks = (secs / block) as usize;
        for _ in 0..blocks {
            let t1 = *t + block;
            let s = Instant::now();
            app.update(*t);
            synth.follow(&app.song);
            let evs: Vec<(usize, [u8; 3])> = app.player.drain(t1).into_iter()
                .filter(|e| synth.takes(&e.msg))
                .map(|e| ((((e.t - *t) * sr).round().max(0.0) as usize).min(n - 1), e.msg)).collect();
            let m = Instant::now();
            l.fill(0.0); r.fill(0.0);
            synth.render_events(&mut l, &mut r, &evs);
            let e = Instant::now();
            follow += (m - s).as_secs_f64();
            render += (e - m).as_secs_f64();
            worst = worst.max((e - s).as_secs_f64());
            *t = t1;
        }
        let total = blocks as f64 * block;
        println!("{label:>16}: player+follow {:5.1} %  render {:5.1} %  worst block {:5.1} %",
            100.0 * follow / total, 100.0 * render / total, 100.0 * worst / block);
    };
    run(&mut app, 10.0, "playing", &mut t);
    app.player.stop(t);
    run(&mut app, 2.0, "just stopped", &mut t);
    run(&mut app, 10.0, "stopped, later", &mut t);
    // the SOUNDS page's live drawings (2026-11-26): the lead with its LFOs, envelopes, vibrato and effects on, played
    // with nothing watched, then with the page watching all of them (the engine's stores after each block)
    if app.song.tracks.iter().any(|t| t.ch == 2) {
        for (k, v) in [("l1_dest", 10.0), ("l2_dest", 2.0), ("l2_mode", 1.0), ("l3_dest", 3.0), ("l3_mode", 3.0), ("e1_dest", 10.0),
                       ("e2_dest", 9.0), ("e2_loop", 1.0), ("vibrato", 20.0), ("ph_mix", 40.0), ("fl_mix", 40.0), ("rot_mix", 40.0)] {
            app.song.sound_set.insert((2, format!("lead.{k}")), v);
        }
        let watch = |app: &App, on: bool| app.shell.meters.live.watch.store(
            noteline_core::sound::watch_word(on.then_some(2), (1 << noteline_core::sound::LIVE_KINDS) - 1), std::sync::atomic::Ordering::Relaxed);
        for on in [false, true, false, true] {
            watch(&app, on);
            app.player.start_at(&app.song, 0, 0.0, t + 0.01);
            run(&mut app, 10.0, if on { "lead, watched" } else { "lead, unwatched" }, &mut t);
            app.player.stop(t);
            run(&mut app, 1.0, "(stopping)", &mut t);
        }
    }
    // the wave sound at its heaviest: eight held notes of a choir (five copies each, through formants)
    let mut s = Synth::new(sr as f32);
    s.set_patch(0, noteline_synth::Patch::Wave);
    let mut song = Song::demo();
    for t in &mut song.tracks { t.sound = 0; }
    song.tracks[0].sound = noteline_core::model::SOUNDS.iter().position(|x| *x == "wave").unwrap() as u8;
    song.tracks[0].ch = 0;
    song.sound_set.insert((0, "wave.preset".into()), 8.0);
    s.follow(&song);
    let on: Vec<(usize, [u8; 3])> = [48u8, 52, 55, 59, 62, 65, 69, 72].iter().map(|p| (0, [0x90, *p, 100])).collect();
    let blocks = (5.0 / block) as usize;
    let st = Instant::now();
    for b in 0..blocks { l.fill(0.0); r.fill(0.0); s.render_events(&mut l, &mut r, if b == 0 { &on } else { &[] }); }
    println!("{:>16}: render {:5.1} %", "8-note choir", 100.0 * st.elapsed().as_secs_f64() / (blocks as f64 * block));
    // the heaviest of the orchestral presets (instrument waves, unison, breath, drift, formants), eight notes each, through
    // the reverb types
    for (sound, name, rev) in [("synth", "violins", 0.0), ("synth", "brass section", 0.0), ("lead", "choir aah", 0.0), ("synth", "warm pad", 0.0),
        ("synth", "violins", 1.0), ("synth", "violins", 2.0), ("synth", "violins", 4.0)] {
        let noteline_core::sound::Fmt::Pick(names) = noteline_synth::params(sound, 0)[0].fmt else { unreachable!() };
        let k = names.iter().position(|n| *n == name).unwrap();
        let mut s = Synth::new(sr as f32);
        let mut song = Song::demo();
        for t in &mut song.tracks { t.sound = 0; }
        song.tracks[0].sound = noteline_core::model::SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
        song.tracks[0].ch = 0;
        song.sound_set.insert((0, format!("{sound}.preset")), k as f32);
        song.sound_set.insert((noteline_core::model::MASTER_CH, "master.rev_type".into()), rev);
        s.follow(&song);
        let st = Instant::now();
        for b in 0..blocks { l.fill(0.0); r.fill(0.0); s.render_events(&mut l, &mut r, if b == 0 { &on } else { &[] }); }
        let label = format!("{name} {}", ["room", "plate", "hall", "chamber", "cathedral"][rev as usize]);
        println!("{label:>24}: render {:5.1} %", 100.0 * st.elapsed().as_secs_f64() / (blocks as f64 * block));
    }
}
