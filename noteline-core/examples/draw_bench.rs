//! How long a frame takes: `cargo run --release -p noteline-core --example draw_bench`.
use std::time::Instant;
use noteline_core::{app::Area, model::Song, view, App, Canvas, Key, Mods};

fn main() {
    let mut app = App::new(Song::demo());
    let mut c = Canvas::new(view::W, view::H, 2.0);
    for (name, area) in [("pattern", Area::Pattern), ("tracks", Area::Tracks), ("files", Area::Files)] {
        app.go_to(area);
        let n = 60;
        let t = Instant::now();
        for _ in 0..n { view::draw(&mut c, &app, 1.0); }
        println!("{name}: {:.2} ms per frame", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
    }
    app.go_to(Area::Pattern);
    let t = Instant::now();
    for _ in 0..100 { app.act_down(Key::Tab, Mods::default(), false, 1.0); app.act_up(Key::Tab); }
    println!("Tab key: {:.3} ms", t.elapsed().as_secs_f64() * 10.0);
    let t = Instant::now();
    for _ in 0..100 { app.act_down(Key::Down, Mods::default(), false, 1.0); app.act_up(Key::Down); }
    println!("Down key: {:.3} ms", t.elapsed().as_secs_f64() * 10.0);
    let t = Instant::now();
    for _ in 0..100 { std::hint::black_box(app.session_text()); }
    println!("session text (autosave): {:.3} ms, {} bytes", t.elapsed().as_secs_f64() * 10.0, app.session_text().len());
    // a big song: 16 columns, 64 patterns full of notes
    let mut big = Song::demo();
    while big.tracks.len() < 16 { big.add_track(big.tracks.len() - 1); }
    for i in 0..64 { let mut p = big.patterns[0].clone(); while p.len() < 16 { let v = p[0].clone(); p.push(v); } big.patterns.push(p); big.seq.push(i + 1); }
    let app = App::new(big);
    let t = Instant::now();
    for _ in 0..20 { std::hint::black_box(app.session_text()); }
    println!("big song session text: {:.3} ms, {} bytes", t.elapsed().as_secs_f64() * 50.0, app.session_text().len());
    big_keys(app);
    views();
}

fn ms(t: Instant, n: usize) -> f64 { t.elapsed().as_secs_f64() * 1000.0 / n as f64 }
fn press(app: &mut App, k: Key, now: f64) { app.act_down(k, Mods::default(), false, now); app.act_up(k); }

/// Every layout and state a frame can be in, worst case first: playing (glows, playhead), halo, paper.
fn views() {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    let mut app = App::new(Song::demo());
    let mut worst: f64 = 0.0;
    let mut run = |name: &str, app: &mut App, now: f64| {
        let n = 60; let t = Instant::now();
        for i in 0..n { app.update(now + i as f64 / 60.0); view::draw(&mut c, app, now + i as f64 / 60.0); }
        let m = ms(t, n); worst = worst.max(m);
        println!("{name}: {m:.2} ms per frame");
    };
    run("columns", &mut app, 1.0);
    press(&mut app, Key::Space, 1.0); run("columns playing", &mut app, 1.2); press(&mut app, Key::Space, 2.5);
    press(&mut app, Key::G, 3.0); run("seam", &mut app, 3.0); press(&mut app, Key::G, 3.0);
    press(&mut app, Key::V, 3.0); run("bars (halo)", &mut app, 3.0);
    press(&mut app, Key::Space, 4.0); run("bars playing", &mut app, 4.2); press(&mut app, Key::Space, 5.5);
    press(&mut app, Key::V, 6.0); run("overview", &mut app, 6.0);
    press(&mut app, Key::Space, 7.0); run("overview playing", &mut app, 7.2); press(&mut app, Key::Space, 8.5);
    press(&mut app, Key::V, 9.0); press(&mut app, Key::P, 9.0); run("paper", &mut app, 9.0);
    press(&mut app, Key::Space, 10.0); run("paper playing", &mut app, 10.2); press(&mut app, Key::Space, 11.5); press(&mut app, Key::P, 12.0);
    press(&mut app, Key::H, 12.0); run("help", &mut app, 12.0); press(&mut app, Key::H, 12.0);
    let mut three = Song::demo(); three.set_meter(3);
    let mut a3 = App::new(three); run("3/4", &mut a3, 1.0);
    println!("worst frame: {worst:.2} ms (60 fps = 16.7 ms)");
}

/// Key handling in a big song: each key also checks unsaved changes and makes the undo step.
fn big_keys(mut app: App) {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    for (name, keys) in [("Down", vec![Key::Down]), ("X (add a note)", vec![Key::X]), ("Z+X delete", vec![Key::Z, Key::X])] {
        let n = 50; let t = Instant::now();
        for i in 0..n {
            let now = 1.0 + i as f64 * 0.1;
            for k in &keys { app.act_down(*k, Mods::default(), false, now); }
            for k in keys.iter().rev() { app.act_up(*k); }
            view::draw(&mut c, &app, now);
            std::hint::black_box(app.session_text());
        }
        println!("big song, {name} + draw + autosave text: {:.2} ms", ms(t, n));
    }
}
