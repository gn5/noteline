//! What a frame costs to draw (the software renderer), playing the demo on the pattern page, at the
//! scales the window uses (and how long of it the app is locked: the drawing calls, recorded): `cargo run --release -p noteline-core --example draw_cost`.
use std::time::Instant;
use noteline_core::{model::Song, view, App, Canvas};

fn main() {
    for scale in std::env::var("SCALE").ok().and_then(|v| v.parse().ok()).map_or(vec![1.0f32, 2.0, 2.4, 3.0], |s| vec![s]) {
        let mut app = App::new(Song::metal_demo());
        if let Some(p) = std::env::var_os("NOTELINE_SESSION") { app.restore_session(&std::fs::read_to_string(p).unwrap(), 0.0, &|_| None); app.go_to(noteline_core::app::Area::Pattern); }
        app.player.start_at(&app.song, 0, 0.0, 0.0);
        let mut c = Canvas::new(view::W, view::H, scale);
        let n: usize = std::env::var("FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(120);
        let t0 = Instant::now();
        let mut locked = 0.0f64;
        for i in 0..n {
            let now = i as f64 / 60.0;
            let tl = Instant::now();
            c.record();
            app.update(now);
            view::draw(&mut c, &app, now);
            locked = locked.max(tl.elapsed().as_secs_f64());
            c.replay();
        }
        let ms = t0.elapsed().as_secs_f64() * 1e3 / n as f64;
        println!("scale {scale}: {:.2} ms a frame ({:.0} % of one core at 60 fps); the app locked at most {:.3} ms of it", ms, ms * 6.0, locked * 1e3);
    }
}
