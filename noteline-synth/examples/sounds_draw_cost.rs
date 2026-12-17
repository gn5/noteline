//! What a frame of the SOUNDS page costs to draw (2026-11-26, its live drawings: the LFOs' and envelopes' dots), as
//! `draw_cost` does for the pattern page: the lead's modulation page with a chord held through the built-in sounds,
//! its drawings live, then with the page watching nothing (no dots). And a key's cost there: the key, then its frame.
//! `cargo run --release -p noteline-synth --example sounds_draw_cost` (AU=aufx:sMas:oDin: an Audio Unit effect's face; SCALE=3 for one scale, FRAMES=n, KEY=preset the
//! first page, KEY=room the master's first page; FLOW=1 the sound's signal flow page).
use std::time::Instant;
use noteline_core::app::Area;
use noteline_core::model::Song;
use noteline_core::{view, App, Canvas, Key, Mods};
use noteline_synth::{params, Synth};

fn main() {
    let mut song = Song::metal_demo();
    for (k, v) in [("l1_dest", 10.0), ("l1_shape", 1.0), ("l1_mode", 0.0), ("l2_dest", 3.0), ("l2_shape", 2.0), ("l3_dest", 2.0), ("l3_shape", 4.0),
                   ("l3_mode", 3.0), ("e1_dest", 10.0), ("e1_sustain", 40.0), ("e2_dest", 9.0), ("e2_loop", 1.0)] {
        song.sound_set.insert((2, format!("lead.{k}")), v);
    }
    let mut app = App::new(song);
    app.shell.sound_on = true;
    app.shell.sound_params = params; app.shell.sound_arts = noteline_synth::articulations; app.shell.shapes = noteline_synth::SHAPES;
    let mut synth = Synth::new(48000.0);
    synth.share_meters(&app.shell.meters);
    app.go_to(Area::Sounds);
    app.snd.inst = noteline_core::sound::instruments(&app.song).iter().position(|(c, _)| *c == 2).unwrap();
    // KEY=preset: the first page (the oscillators, the filter, the envelope …), else the modulation page
    let key = std::env::var("KEY").unwrap_or("l1_dest".into());
    if params("master", 0).iter().any(|p| p.key == key) {
        app.snd.inst = noteline_core::sound::instruments(&app.song).iter().position(|(c, _)| *c == noteline_core::model::MASTER_CH).unwrap();
        app.snd.param = params("master", 0).iter().position(|p| p.key == key);
    } else {
        app.snd.param = params("lead", 0).iter().position(|p| p.key == key);
    }
    // FLOW=1: past the last page, the signal flow
    if std::env::var("FLOW").is_ok() {
        for _ in 0..8 { if app.snd.flow.is_none() { app.key_down(Key::P, Mods::default(), false, 1.0); app.key_up(Key::P); } }
        assert!(app.snd.flow.is_some());
    }
    // AU=aufx:HOLE:TIDE (any face's id): that Audio Unit effect on the lead, its face shown (its sample settings)
    if let Some(id) = std::env::var("AU").ok().filter(|s| !s.is_empty()) {
        let (info, said) = noteline_core::aufx::sample(&id).expect("an id with a face");
        app.shell.au_effects = vec![(id.clone(), id.clone())];
        app.shell.au_values.insert((2, 0), info.params.iter().map(|p| p.default).collect());
        app.shell.au_texts.insert((2, 0), said);
        app.shell.au_info.insert(id.clone(), info);
        app.add_fx(2, 0);
        app.snd.param = None;
        app.key_down(Key::Right, Mods::default(), false, 1.0); app.key_up(Key::Right);
        assert!(app.plug_here().is_some() && app.snd.param.is_some());
    }
    app.frame_due(1.0, 0.0);
    synth.follow(&app.song);
    let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
    synth.render_events(&mut l, &mut r, &[(0, [0x92, 64, 100]), (0, [0x92, 67, 100]), (0, [0x92, 71, 100])]);
    // what the 60 fps timer's question costs on this page (it says what the page watches, with the app locked)
    let t0 = Instant::now();
    for i in 0..10_000 { std::hint::black_box(app.frame_due(1.0 + i as f64 * 1e-4, 0.0)); }
    println!("frame_due on the SOUNDS page: {:.1} µs", t0.elapsed().as_secs_f64() * 1e6 / 10_000.0);
    let n: usize = std::env::var("FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(120);
    for scale in std::env::var("SCALE").ok().and_then(|v| v.parse().ok()).map_or(vec![1.0f32, 2.0, 2.4, 3.0], |s| vec![s]) {
        let mut c = Canvas::new(view::W, view::H, scale);
        for live in [true, false] {
            let (t0, mut locked, mut due) = (Instant::now(), 0.0f64, 0);
            for i in 0..n {
                let now = 1.0 + i as f64 / 60.0;
                synth.render(&mut l, &mut r);   // a block between frames: the dots move on
                if !live { app.shell.meters.live.on.store(0, std::sync::atomic::Ordering::Relaxed); app.shell.meters.live.moving.store(0, std::sync::atomic::Ordering::Relaxed); }
                let tl = Instant::now();
                if app.frame_due(now, 1.0 / 60.0) { due += 1; }
                c.record();
                view::draw(&mut c, &app, now);
                locked = locked.max(tl.elapsed().as_secs_f64());
                c.replay();
            }
            let ms = t0.elapsed().as_secs_f64() * 1e3 / n as f64;
            println!("scale {scale} {}: {ms:.2} ms a frame ({:.0} % of one core at 60 fps), the app locked at most {:.3} ms; {due}/{n} frames due",
                if live { "live    " } else { "no dots " }, ms * 6.0, locked * 1e3);
        }
        // a key (↓ then ↑ on the settings) and its frame, as the shells do it
        let (t0, mut worst) = (Instant::now(), 0.0f64);
        for i in 0..n {
            let k = Instant::now();
            let key = if i % 2 == 0 { Key::Down } else { Key::Up };
            app.act_down(key, Mods::default(), false, 2.0 + i as f64 * 0.01);
            app.act_up(key);
            c.record();
            view::draw(&mut c, &app, 2.0);
            c.replay();
            worst = worst.max(k.elapsed().as_secs_f64());
        }
        println!("scale {scale} key → drawn: {:.2} ms (worst {:.2})", t0.elapsed().as_secs_f64() * 1e3 / n as f64, worst * 1e3);
    }
}
