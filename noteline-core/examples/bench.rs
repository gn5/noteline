//! cargo run --release --example bench : how long one full-screen frame takes to draw.
use noteline_core::{model::Song, view, App, Canvas};
fn main() {
    let app = App::new(Song::demo());
    let mut c = Canvas::new(view::W, view::H, 2.0);
    let t = std::time::Instant::now();
    for i in 0..60 { view::draw(&mut c, &app, i as f64 / 60.0); }
    println!("{:.2} ms per frame", t.elapsed().as_secs_f64() * 1000.0 / 60.0);
}
