//! Bug hunt 13 (2026-12-28): random keys with the real sounds, the screen never stale (SEEDS=12 for a longer run).
#[path = "../../noteline-core/tests/scratch/mod.rs"] mod scratch;
use noteline_core::app::Area;
use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Mods};
struct Rng(u64);
impl Rng {
    fn n(&mut self, m: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % m }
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
struct Shell { syn: noteline_synth::Synth, a: App, now: f64, drawn: Canvas, fresh: Canvas, at: f64, frames: usize, lead: f64 }
impl Shell {
    fn new(song: Song) -> Shell {
        let mut a = App::new(song); a.shell.sound_on = true;
        a.shell.sound_params = noteline_synth::params; a.shell.sound_arts = noteline_synth::articulations; a.shell.shapes = noteline_synth::SHAPES;
        a.go_to(Area::Pattern);
        let mut syn = noteline_synth::Synth::new(48000.0); syn.share_meters(&a.shell.meters);
        let mut s = Shell { syn, a, now: 1.0, drawn: Canvas::new(view::W, view::H, 1.0), fresh: Canvas::new(view::W, view::H, 1.0), at: 1.0, frames: 0, lead: 0.02 };
        s.show(); s
    }
    fn show(&mut self) { draw(&mut self.drawn, &self.a, self.now); self.at = self.now; self.frames += 1; }
    fn key(&mut self, k: Key) { self.a.key_down(k, Mods::default(), false, self.now); self.a.key_up_at(k, self.now); self.show(); }
    /// The timer; says what is stale on screen when it draws nothing.
    fn tick(&mut self, check: bool) -> Option<(usize, Option<(usize, usize)>)> {
        self.now += 1.0 / 60.0;
        self.a.pad_tick(self.now);
        self.a.update(self.now); let ev: Vec<(usize, [u8; 3])> = self.a.player.drain(self.now + self.lead).iter().map(|e| (0, e.msg)).collect();
        self.syn.follow(&self.a.song);
        let (mut l, mut r) = (vec![0.0; 800], vec![0.0; 800]);
        self.syn.render_events(&mut l, &mut r, &ev);
        if self.a.frame_due(self.now, self.now - self.at) { self.show(); return None; }
        if !check { return None; }
        draw(&mut self.fresh, &self.a, self.now);
        let (n, at) = off(&self.drawn, &self.fresh, 40);
        (n > 0).then_some((n, at))
    }
}
#[test]
fn random_use_never_leaves_an_old_screen() {
    const KEYS: &[Key] = &[Key::J, Key::K, Key::L, Key::Semicolon, Key::U, Key::I, Key::O, Key::P, Key::N, Key::M, Key::Comma, Key::Period, Key::Space, Key::Space, Key::G, Key::G, Key::G, Key::V, Key::H, Key::Y, Key::Digit(1), Key::Digit(3), Key::Digit(0), Key::D, Key::X, Key::Tab, Key::Escape, Key::Slash, Key::A, Key::B, Key::Backspace, Key::Enter];
    const HOLD: &[Key] = &[Key::D, Key::X, Key::C, Key::S, Key::B, Key::V, Key::A, Key::F, Key::G];
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
    let mut found: std::collections::BTreeMap<String, usize> = Default::default();
    for seed in 0..seeds {
        let mut r = Rng(seed * 991 + 3);
        let mut u = Shell::new([Song::demo(), Song::drum_demo(), Song::two_five_one(), Song::showcase()][seed as usize % 4].clone());
        u.a.set_library(scratch::scratch("hunt13_canvas"));
                u.a.paper = seed % 5 == 4; if seed % 6 == 5 { u.a.go_to(Area::Rhythm); } u.a.signs = seed % 2 == 1;
        for step in 0..60 {
            let hold = (r.n(4) == 0).then(|| HOLD[r.n(HOLD.len() as u64) as usize]);
            if let Some(h) = hold { u.a.key_down(h, Mods::default(), false, u.now); u.show(); }
            let k = KEYS[r.n(KEYS.len() as u64) as usize];
            u.key(k);
            if let Some(h) = hold { u.a.key_up_at(h, u.now); u.show(); }
            if r.n(12) == 0 { let now = u.now; u.a.player.stop(now); }       // the host
            let n = [3, 10, 40, 130][r.n(4) as usize];
            for i in 0..n {
                let late = u.now - u.at > 0.12;
                if let Some((n, at)) = u.tick(late && (i % 7 == 0 || i == n - 1)) {
                    let e = format!("{:?} help {} playing {}", u.a.focus, u.a.help.open, u.a.player.playing);
                    if !found.contains_key(&e) { eprintln!("seed {seed} step {step} {k:?} tick {i}: {e}: {n} px, first {at:?}"); let f = format!("../target/frames/h13_{}", found.len()); std::fs::write(f.clone() + "_a.png", u.drawn.to_png()).unwrap(); std::fs::write(f + "_b.png", u.fresh.to_png()).unwrap(); }
                    *found.entry(e).or_insert(0) += 1;
                    u.show();
                    break;
                }
            }
        }
        // at rest nothing is drawn
        for k in [Key::Escape, Key::Escape] { u.key(k); }
        let now = u.now; u.a.release_keys(&[Key::G]); u.a.player.stop(now); u.a.shell.redraw.set(false);
        if let Some(rh) = u.a.rhythm.as_deref_mut() { rh.player.stop(now); }
        for _ in 0..200 { u.tick(false); }
        let f = u.frames; for _ in 0..60 { u.tick(false); }
        if u.frames - f > 0 { eprintln!("seed {seed}: {} frames a second at rest on {:?}", u.frames - f, u.a.focus); }
    }
    assert!(found.is_empty(), "{found:#?}");
}
