//! Bug hunt 13 (2026-12-28): a frame drawn whenever what is on screen changed, and what a dense one costs.
use noteline_core::app::Area;
use noteline_core::canvas::{Align, Face};
use noteline_core::model::*;
use noteline_core::signs::Sign;
use noteline_core::{view, App, Canvas};

struct Rng(u64);
impl Rng {
    fn n(&mut self, m: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % m }
    fn f(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.n(100_000) as f32 / 100_000.0 }
}
fn op(c: &mut Canvas, r: &mut Rng, wild: bool) {
    let sz = |r: &mut Rng| if wild { [0.0, -5.0, 0.01, 0.4, 1.0, 3.0, 2000.0, f32::NAN, 12.0][r.n(9) as usize] } else { r.f(0.3, 60.0) };
    let (x, y) = if wild { (r.f(-500.0, 1800.0), r.f(-500.0, 1300.0)) } else { (r.f(-20.0, 330.0), r.f(-20.0, 200.0)) };
    let (w, h, a) = (sz(r), sz(r), if wild { sz(r) } else { r.f(0.0, 1.0) });
    let cl = r.n(0x1000000) as u32;
    match r.n(18) {
        0 => c.rect_a(x, y, w, h, cl, a), 1 => c.bar_a(x, y, w, h, cl, a),
        2 => c.round(x, y, w, h, [w, h, 3.0, 0.0], cl, a), 3 => c.stroke_rect(x, y, w, h, cl),
        4 => c.outline(x, y, w, h, 4.0, 1.25, (w * 0.3, h * 0.4), cl, a), 5 => c.smear(x, y, w, h, cl, !cl & 0xffffff, a, 3.0),
        6 => c.sign([Sign::Degree(3), Sign::Cradle, Sign::Octave(9, 1), Sign::Vel(77), Sign::Pin][r.n(5) as usize], x, y, w.min(60.0), cl),
        7 => c.disc(x, y, w, cl), 8 => c.triangle([(x, y), (x + w, y + h), (x, y + w)], cl), 9 => c.glow(x, y, w, cl, a), 10 => c.ring(x, y, w, h, cl),
        11 => c.beam(x, y, w, cl, a, 1.0), 12 => c.pie(x, y, w, a, cl, 0x222222), 13 => c.line(x, y, x + w, y + h, 1.4, cl),
        14 => c.triangle([(x, y), (x + w, y), (x, y + h)], cl), 15 => c.quad([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], cl),
        16 => { c.text("a–1♪", x, y, Face::B12, cl, Align::Center); } _ => c.music(0xE050, x, y, w.min(40.0), cl),
    }
}
#[test]
fn every_op_replays_the_same_and_junk_sizes_never_panic() {
    for scale in [0.5, 1.0, 1.37, 1.5, 2.0, 2.613, 3.0] { for paper in [false, true] { for wild in [false, true] {
        for k in 0..if wild { 250 } else { 120 } {
            let one = |rec: bool| {
                let mut r = Rng(k * 7 + wild as u64);
                let mut c = Canvas::new(320, 180, scale);
                if rec { c.record(); }
                c.paper = paper; c.clear(0); c.ox = 11.3;
                for _ in 0..6 { op(&mut c, &mut r, wild); }
                if rec { c.replay(); }
                c
            };
            assert!(one(false).buf == one(true).buf, "scale {scale} paper {paper} wild {wild} seed {k}");
        }
    } } }
}
#[test]
fn a_zero_or_nan_op_draws_nothing() {
    let mut bad = vec![];
    for z in [0.0f32, -4.0, f32::NAN] {
        let ops: Vec<(&str, Box<dyn Fn(&mut Canvas)>)> = vec![
            ("bar", Box::new(move |c| c.bar(50.0, 50.0, z, 10.0, 0xffffff))), ("outline", Box::new(move |c| c.stroke_rect(50.0, 50.0, z, 20.0, 0xffffff))),
            ("smear", Box::new(move |c| c.smear(50.0, 50.0, z, 20.0, 0xffffff, 0xffffff, 1.0, 0.0))), ("smear tall", Box::new(move |c| c.smear(50.0, 50.0, 40.0, z, 0xffffff, 0xffffff, 1.0, 0.0))),
            ("smear a", Box::new(move |c| c.smear(50.0, 50.0, 40.0, 20.0, 0xffffff, 0xffffff, z, 0.0))),
            ("disc", Box::new(move |c| c.disc(50.0, 50.0, z, 0xffffff))),
            ("glow", Box::new(move |c| c.glow(50.0, 50.0, z, 0xffffff, 1.0))), ("beam", Box::new(move |c| c.beam(50.0, 50.0, z, 0xffffff, 1.0, 0.0))),
            ("ring", Box::new(move |c| c.ring(50.0, 50.0, z, 1.0, 0xffffff))), ("sign", Box::new(move |c| c.sign(Sign::Degree(0), 50.0, 50.0, z, 0xffffff))),
        ];
        for (n, f) in ops { let mut c = Canvas::new(120, 100, 2.0); f(&mut c); let k = c.buf.iter().filter(|p| **p != 0).count(); if k > 0 { bad.push(format!("{n} {z}: {k} px")); } }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
#[test]
fn lines_only_draws_only_lines() {
    let mut r = Rng(5);
    let mut bad = std::collections::BTreeMap::new();
    for _ in 0..3000 {
        let mut c = Canvas::new(320, 180, 1.0); c.lines_only = true; c.record();
        let s = r.0; op(&mut c, &mut r, false); c.replay();
        if c.buf.iter().any(|p| *p != 0) { let mut q = Rng(s); for _ in 0..6 { q.n(2); } *bad.entry(q.n(18)).or_insert(0) += 1; }
    }
    eprintln!("ops that draw with lines_only (13 = line, 12 pie, 14 tri, 15 quad): {bad:?}");
}

// ---- what is on screen is what a new frame would show
fn draw(c: &mut Canvas, a: &App, now: f64) {
    c.record(); view::draw(c, a, now);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.replay()));
    if r.is_err() { eprintln!("DRAW PANIC: {:?} help {} field {:?} layout {:?} seam {} score {} names {} signs {} snd {:?} status {:?} pops {:?} view {:?} beats {} ticks {} bars {} ox {}", a.focus, a.help.open, a.seq_field, a.layout, a.seam, a.score, a.names, a.signs, (a.snd.inst, a.snd.param, a.snd.plug), a.ms_msg, view::popup(a).is_some(), a.view, a.song.beats_per_bar, a.song.ticks, a.song.bars_shown, c.ox); eprintln!("{}", a.session_text().lines().filter(|l| !l.starts_with("note")).take(40).collect::<Vec<_>>().join("\n")); panic!("draw"); }
}
/// pixels that differ clearly
fn off(a: &Canvas, b: &Canvas, by: u32) -> (usize, Option<(usize, usize)>) {
    let mut n = 0; let mut at = None;
    for (i, (p, q)) in a.buf.iter().zip(&b.buf).enumerate() {
        if p == q { continue; }
        if [16, 8, 0].iter().any(|s| (p >> s & 255).abs_diff(q >> s & 255) > by) { n += 1; if at.is_none() { at = Some((i % a.w, i / a.w)); } }
    }
    (n, at)
}
struct Shell { a: App, now: f64, drawn: Canvas, fresh: Canvas, at: f64, frames: usize, lead: f64 }
impl Shell {
    fn new(song: Song) -> Shell {
        let mut a = App::new(song); a.go_to(Area::Pattern);
        let mut s = Shell { a, now: 1.0, drawn: Canvas::new(view::W, view::H, 1.0), fresh: Canvas::new(view::W, view::H, 1.0), at: 1.0, frames: 0, lead: 0.02 };
        s.show(); s
    }
    fn show(&mut self) { draw(&mut self.drawn, &self.a, self.now); self.at = self.now; self.frames += 1; }
    /// The timer; says what is stale on screen when it draws nothing.
    fn tick(&mut self, check: bool) -> Option<(usize, Option<(usize, usize)>)> {
        self.now += 1.0 / 60.0;
        self.a.pad_tick(self.now);
        self.a.update(self.now); self.a.player.drain(self.now + self.lead);
        if self.a.frame_due(self.now, self.now - self.at) { self.show(); return None; }
        if !check { return None; }
        draw(&mut self.fresh, &self.a, self.now);
        let (n, at) = off(&self.drawn, &self.fresh, 40);
        (n > 0).then_some((n, at))
    }
}
#[test]
fn the_host_stops_and_the_playhead_leaves() {
    let s = "tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\nnote 0 60 80 6.25 0\n";
    for area in [Area::Pattern, Area::Tracks] {
        let mut u = Shell::new(Song::from_text(s).unwrap());
        u.a.go_to(area); u.show();
        u.a.toggle_play(u.now);
        for _ in 0..95 { u.tick(false); }          // in the bar's silent part
        assert!(u.a.player.playing);
        let now = u.now; u.a.player.stop(now);      // `Transport::host_stopped`: no key, the plugin's process
        let mut stale = None;
        for _ in 0..200 { stale = u.tick(true); }
        if area == Area::Pattern { std::fs::create_dir_all("../target/frames").unwrap(); std::fs::write("../target/frames/h13_stale.png", u.drawn.to_png()).unwrap(); }
        eprintln!("{area:?}: stale {stale:?}");
        assert!(stale.is_none(), "{area:?}: the screen still shows it playing 3 s later: {stale:?}");
    }
}

#[test]
fn a_dense_passage_at_4k_costs() {
    for (n, ch) in [(1usize, 7usize), (7, 7)] {
        let mut s = "tracker 1\ntk 63000\nbpm 160\nloop -\nseq 0\n".to_string();
        for i in 0..n { s += &format!("track 0 0 {i}\n"); }
        s += "pattern\n";
        for _ in 0..n { s += "voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n"; for i in 0..16 { s += &format!("note {i} {} 100 6.25 0\n", 50 + i); } }
        let mut u = Shell::new(Song::from_text(&s).unwrap());
        u.a.toggle_play(u.now);
        let mut c = Canvas::new(view::W, view::H, 3.0);
        for _ in 0..120 { u.now += 1.0 / 60.0; u.a.update(u.now); u.a.player.drain(u.now + 0.02); }
        let still = { let b = App::new(u.a.song.clone()); let t = std::time::Instant::now(); for _ in 0..30 { draw(&mut c, &b, 1.0); } t.elapsed().as_secs_f64() / 30.0 * 1e3 };
        let t = std::time::Instant::now();
        for _ in 0..60 { u.now += 1.0 / 60.0; u.a.update(u.now); u.a.player.drain(u.now + 0.02); draw(&mut c, &u.a, u.now); }
        eprintln!("{n} columns of 16ths ({ch}): {:.1} ms a frame playing, {still:.1} still; {} sounding", t.elapsed().as_secs_f64() / 60.0 * 1e3, u.a.player.sounding.len());
        std::fs::write("../target/frames/h13_dense.png", c.to_png()).unwrap();
    }
}
