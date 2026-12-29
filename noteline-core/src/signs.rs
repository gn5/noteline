//! The symbols SIGNS on the PLAY line writes instead of numbers (2026-12-28), drawn in code: a degree as an eclipse (solid; a
//! flat is its degree, in its degree's colour, over a small cradle in a colour of its own), an octave as a ripple (a dot is
//! octave 5, an arch above it, a bowl under it, wider and in another colour the further out; past three a small ring says three
//! more), a velocity as a galaxy being born (a spark, a bar, a spiral, then stars thrown off round it).
//! Shapes are in units of the symbol's size `s` (about its half height), made once a size as a mask and kept.
use crate::font::Glyph;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sign {
    /// A pitch class from the root, 0–11 (1 2b 2 3b 3 4 5b 5 6b 6 7b 7).
    Degree(u8),
    /// The curve under a flat (drawn at the same place and size as its degree).
    Cradle,
    /// An octave, -1 to 9, and which part of it, each in its own colour (same place and size): 0 its dot or ring, 1 its curve.
    Octave(i8, u8),
    /// A velocity, 0–100.
    Vel(u8),
    /// The pin top left of an octave (drawn at its place and size): the line turns up here.
    Pin,
}

/// How far out an octave's curve is, 1 to 3 (0: it has none).
pub fn curves(oct: i8) -> u8 { match (oct - 5).unsigned_abs() { far @ 0..=3 => far, far => (far - 3).min(3) } }

/// How far a symbol reaches from its middle, in sizes.
const REACH: f32 = 1.8;

/// A mask being drawn: `n` pixels a side, the symbol's middle in its middle, `k` pixels a size.
struct Pen { a: Vec<f32>, n: usize, k: f32, x: f32, y: f32 }
impl Pen {
    fn each(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), f: impl Fn(f32, f32, f32) -> f32) {
        let to = |v: f32| ((v * self.k + self.n as f32 / 2.0).max(0.0) as usize).min(self.n);
        let (px0, px1, py0, py1) = (to(x0 - 2.0 / self.k), to(x1 + 2.0 / self.k), to(y0 - 2.0 / self.k), to(y1 + 2.0 / self.k));
        for py in py0..py1 { for px in px0..px1 {
            let at = |p: usize| (p as f32 + 0.5 - self.n as f32 / 2.0) / self.k;
            let i = py * self.n + px;
            self.a[i] = f(at(px), at(py), self.a[i]);
        } }
    }
    fn disc(&mut self, x: f32, y: f32, r: f32) { let (x, y) = (x + self.x, y + self.y); let k = self.k; self.each((x - r, y - r, x + r, y + r), |u, v, a| a.max(((r - (u - x).hypot(v - y)) * k + 0.5).clamp(0.0, 1.0))); }
    fn cut(&mut self, x: f32, y: f32, r: f32) { let (x, y) = (x + self.x, y + self.y); let k = self.k; self.each((x - r, y - r, x + r, y + r), |u, v, a| a.min(((((u - x).hypot(v - y)) - r) * k + 0.5).clamp(0.0, 1.0))); }
    /// Takes away a band `w` wide along the line through (x, y) leaning by `lean` (its rise a unit of width).
    fn band(&mut self, x: f32, y: f32, lean: f32, w: f32) {
        let (x, y, k, l) = (x + self.x, y + self.y, self.k, (1.0 + lean * lean).sqrt());
        self.each((-REACH, -REACH, REACH, REACH), |u, v, a| a.min(((((v - y) - (u - x) * lean).abs() / l - w / 2.0) * k + 0.5).clamp(0.0, 1.0)));
    }
    /// The half of a disc on one `side` (-1 left, 1 right) of its middle.
    fn half(&mut self, x: f32, y: f32, r: f32, side: f32) {
        let (x, y, k) = (x + self.x, y + self.y, self.k);
        self.each((x - r, y - r, x + r, y + r), |u, v, a| a.max(((r - (u - x).hypot(v - y)).min((u - x) * side) * k + 0.5).clamp(0.0, 1.0)));
    }
    /// A stroke through `f` (0..1), as wide as it says there.
    fn stroke(&mut self, n: usize, f: impl Fn(f32) -> (f32, f32, f32)) { for i in 0..=n { let (x, y, w) = f(i as f32 / n as f32); self.disc(x, y, w / 2.0); } }
    fn arc(&mut self, x: f32, y: f32, r: f32, (a, b): (f32, f32), w: f32) { self.stroke(40, |t| { let k = (a + (b - a) * t) * PI / 180.0; (x + r * k.cos(), y + r * k.sin(), w) }); }

    fn eclipse(&mut self, pc: u8) {
        let (n, flat) = [(1, false), (2, true), (2, false), (3, true), (3, false), (4, false), (5, true), (5, false), (6, true), (6, false), (7, true), (7, false)][pc as usize % 12];
        let k = self.k;
        if flat { self.y = -0.22 / 0.88; self.k = k * 0.88; }
        match n {
            // a sun sinking in water: three gaps, wider and wider
            1 => { self.disc(0.0, 0.0, 0.92); for (y, w) in [(0.12, 0.1), (0.42, 0.13), (0.72, 0.15)] { self.band(0.0, y, 0.0, w); } }
            2 => for side in [-1.0, 1.0] { self.half(side * 0.09, side * 0.2, 0.8, side); },
            3 => { self.disc(0.0, 0.0, 0.9); self.band(0.0, 0.0, 0.0, 0.36); }
            4 => { self.disc(0.0, 0.0, 0.62); self.band(0.0, 0.0, -0.38, 0.46); self.stroke(60, |t| (-1.1 + 2.2 * t, 0.42 - 0.84 * t, 0.18)); }
            5 => { self.disc(0.0, -0.05, 0.85); let (y, k) = (-0.03 + self.y, self.k); self.each((-1.0, y, 1.0, 1.1), |_, v, a| a.min(((y - v) * k + 0.5).clamp(0.0, 1.0))); self.disc(0.0, 0.6, 0.27); }
            6 => { self.disc(0.0, 0.0, 0.92); self.cut(0.2, 0.2, 0.62); self.disc(0.26, 0.26, 0.33); }
            _ => { self.disc(0.0, 0.0, 0.92); self.cut(-0.32, 0.32, 0.86); self.disc(-0.4, 0.4, 0.36); }
        }
    }
    fn cradle(&mut self) { self.y = -0.22 / 0.88; self.k *= 0.88; self.arc(0.0, 0.75, 0.78, (40.0, 140.0), 0.2); }
    /// An octave: the dot is 5, any other one curve alone, up (an arch) or down (a bowl), wider the further out. Past three a small
    /// ring where the dot would be says three more. `part` 0: the dot or ring, 1: the curve (each has a colour of its own).
    fn ripples(&mut self, oct: i8, part: u8) {
        let (n, ring) = (curves(oct), (oct - 5).unsigned_abs() > 3);
        if n == 0 { if part == 0 { self.disc(0.0, 0.0, 0.38); } return; }
        let out = if oct > 5 { -1.0 } else { 1.0 };              // which way it goes
        let far = 0.02 + 0.6 * n as f32;                          // from the ring to it
        let dot = -out * (far + 0.1 * n as f32) / 2.0;
        if part == 0 { if ring { self.arc(0.0, dot, 0.29, (0.0, 360.0), 0.2); } return; }
        let hw = [0.92, 1.24, 1.5][n as usize - 1];
        // (without a ring it is alone: in the middle, on the note's line)
        let (y, thick, bulge, end) = (if ring { dot + out * far } else { 0.0 }, 0.46, 0.42 * hw, 0.14);
        // its outer edge a parabola, thick in the middle, thin at its ends: the same curve again and again, further in
        for i in 0..=5 {
            let w = (thick - end) * i as f32 / 5.0;
            self.stroke(48, |t| { let u = 2.0 * t - 1.0; (hw * u, y + out * (bulge * (0.5 - u * u) - w * (1.0 - u * u)), end) });
        }
    }
    fn pin(&mut self) {
        self.stroke(30, |t| (-0.93 - 0.47 * t, -0.8 - 0.46 * t, 0.2));
        self.disc(-1.4, -1.26, 0.23);
    }
    fn galaxy(&mut self, vel: u8) {
        let t = vel.min(100) as f32 / 100.0;
        if t < 0.2 { return self.disc(0.0, 0.0, 0.16 + 0.9 * t); }
        let u = ((t - 0.2) / 0.5).min(1.0);
        self.disc(0.0, 0.0, 0.27);
        for k in 0..2 { self.stroke(60, |q| { let (a, r) = (k as f32 * PI - 0.5 + 2.9 * u * q, 0.1 + (0.45 + 0.25 * u) * q); (r * a.cos(), r * a.sin(), 0.34 - 0.13 * q) }); }
        let stars = ((t - 0.7) / 0.3 * 6.0).round().max(0.0) as usize;
        for k in 0..stars { let a = (k % 2) as f32 * PI + (k / 2) as f32 * 0.62 + 2.95; self.disc(1.06 * a.cos(), 1.06 * a.sin(), 0.145); }
    }
}

/// A symbol `size` pixels big as a mask, its middle at (-left, -top): made once, then kept.
pub fn bitmap(sign: Sign, size: f32) -> Arc<Glyph> {
    type Made = HashMap<(Sign, u32), Arc<Glyph>>;
    static MADE: Mutex<Option<Made>> = Mutex::new(None);
    let key = (sign, (size * 64.0).round() as u32);
    let mut m = MADE.lock().unwrap_or_else(|e| e.into_inner());
    let m = m.get_or_insert_with(HashMap::new);
    if let Some(g) = m.get(&key) { return g.clone(); }
    let n = ((size * REACH).ceil() as usize + 1) * 2;
    let mut p = Pen { a: vec![0.0; n * n], n, k: size, x: 0.0, y: 0.0 };
    match sign { Sign::Degree(d) => p.eclipse(d), Sign::Cradle => p.cradle(), Sign::Octave(o, k) => p.ripples(o, k), Sign::Vel(v) => p.galaxy(v), Sign::Pin => p.pin() }
    let g = Arc::new(Glyph { adv: 0.0, left: -(n as i32 / 2), top: -(n as i32 / 2), w: n, h: n, data: p.a.iter().map(|a| (a * 255.0 + 0.5) as u8).collect() });
    if m.len() > 4000 { m.clear(); }
    m.insert(key, g.clone());
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    /// How different two masks are: the share of their ink that isn't the same.
    fn apart(a: &[Sign], b: &[Sign], size: f32) -> f32 {
        let all = |s: &[Sign]| s.iter().flat_map(|s| bitmap(*s, size).data.iter().map(|v| *v as f32).collect::<Vec<f32>>()).collect::<Vec<f32>>();
        let (a, b) = (all(a), all(b));
        a.iter().zip(&b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.iter().sum::<f32>().max(b.iter().sum())
    }
    #[test]
    fn symbols_differ_and_stay_in_their_mask() {
        // (the seven; a flat's own shape is its degree's, told by the cradle)
        let deg: Vec<Vec<Sign>> = [0, 2, 4, 5, 7, 9, 11].map(Sign::Degree).into_iter().chain([Sign::Cradle]).map(|s| vec![s]).collect();
        let oct: Vec<Vec<Sign>> = (-1..=9).map(|o| (0..=1).map(|k| Sign::Octave(o, k)).collect()).collect();   // (all its parts)
        let vel: Vec<Vec<Sign>> = (0..=100).step_by(10).map(|v| vec![Sign::Vel(v)]).collect();
        let pins = vec![vec![Sign::Pin]];
        for set in [&deg, &oct, &vel, &pins] {
            for size in [7.6, 22.8] {                       // a window at scale 1, a 4K screen
                for (i, a) in set.iter().enumerate() {
                    assert!(a.iter().any(|s| bitmap(*s, size).data.iter().any(|v| *v > 200)), "{a:?} drawn");
                    for g in a.iter().map(|s| bitmap(*s, size)) {
                        let edge = (0..g.w).any(|x| g.data[x] > 0 || g.data[(g.h - 1) * g.w + x] > 0 || g.data[x * g.w] > 0 || g.data[x * g.w + g.w - 1] > 0);
                        assert!(!edge, "{a:?} cut at its mask's edge");
                    }
                    for b in &set[..i] { assert!(apart(a, b, size) > 0.08, "{a:?} and {b:?} at {size}: {}", apart(a, b, size)); }
                }
            }
        }
    }
}
