//! A tiny software renderer: a 0RGB pixel buffer, anti-aliased shapes, text in the embedded font
//! (`font.rs`, rendered for the canvas's own scale), and a minimal PNG writer for tests. Drawing
//! calls take logical coordinates; `scale` maps them to pixels (2.0 for Retina).

use crate::font::{FaceData, Glyph};
use std::sync::{Arc, Mutex};

pub type Color = u32; // 0xRRGGBB
/// The radius of a round corner, px (`Canvas::bar`, `stroke_rect`); a bar thinner than twice that has round ends.
pub const ROUND: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face { B16 = 0, R13 = 1, B13 = 2, R12 = 3, B12 = 4, B11 = 5, B9 = 6, R14 = 7, B17 = 8, B20 = 9 }

pub struct Font { faces: Vec<FaceData>, font_scale: f32 }

impl Font {
    /// The font at `scale`, made once per scale (a window that changes size reuses it).
    pub fn at(scale: f32) -> Arc<Font> {
        static MADE: Mutex<Vec<Arc<Font>>> = Mutex::new(Vec::new());
        let mut m = MADE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(f) = m.iter().find(|f| f.font_scale == scale) { return f.clone(); }
        let f = Arc::new(Font { faces: crate::font::faces(scale), font_scale: scale });
        if m.len() >= 4 { m.remove(0); }
        m.push(f.clone());
        f
    }
    fn glyph(&self, f: Face, c: char) -> Option<&Glyph> {
        let g = &self.faces[f as usize].glyphs;
        g.iter().find(|(ch, _)| *ch == c).or_else(|| g.iter().find(|(ch, _)| *ch == '?')).map(|(_, g)| g)
    }
    /// Logical size of a face (its pixel size divided by the scale it was rendered at).
    pub fn size(&self, f: Face) -> f32 { self.faces[f as usize].px / self.font_scale }
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub scale: f32,
    pub buf: Vec<u32>,
    font: Arc<Font>,
    pub font_scale: f32,
    /// The paper theme: every colour drawn is turned into its ink-on-cream counterpart (see `paper`).
    pub paper: bool,
    /// Added to every x drawn (the pages draw right of the left strip with their own coordinates).
    pub ox: f32,
    /// Where the field being changed was drawn (left, right, middle y), for its popup: set while a frame is drawn.
    pub pop_at: Option<(f32, f32, f32)>,
    /// Recording (`record`): the drawing calls are kept as a list (colours toned, x shifted) instead of
    /// drawn, and `replay` draws them later. The screen records with the app locked and rasterizes after
    /// letting it go, so the audio thread never waits for pixels.
    rec: Option<Vec<Op>>,
    rec_text: String,
    spare: Vec<Op>,
    /// Only lines are drawn (rectangles, discs, rings, text skipped): a drawing's outline alone, as a ghost of how it
    /// was before a setting changed (the SOUNDS page's edit popups).
    pub lines_only: bool,
    /// What is drawn now, how much of its colour is left (1: all, 0: none, the background's): a column that doesn't play.
    pub fade: f32,
}

/// One recorded drawing call (already toned and shifted by `ox`).
#[derive(Clone, Copy)]
enum Op {
    Clear(Color),
    Rect(f32, f32, f32, f32, Color, f32),
    Round(f32, f32, f32, f32, [f32; 4], Color, f32),
    Outline(f32, f32, f32, f32, f32, f32, (f32, f32), Color, f32),
    Smear(f32, f32, f32, f32, Color, Color, f32, f32),
    Sign(crate::signs::Sign, f32, f32, f32, Color),
    Disc(f32, f32, f32, Color),
    Glow(f32, f32, f32, Color, f32),
    Ring(f32, f32, f32, f32, Color),
    Beam(f32, f32, f32, Color, f32, f32),
    Pie(f32, f32, f32, f32, Color, Color),
    Line(f32, f32, f32, f32, f32, Color),
    Tri([(f32, f32); 3], Color),
    Quad([(f32, f32); 4], Color),
    Text(u32, u32, f32, f32, Face, Color),
    Music(u32, f32, f32, f32, Color),
}

/// A colour for the paper theme: its lightness turned over (black → cream, white → ink) while its hue
/// and colourfulness stay, so the dark screen becomes ink on warm paper with the same colours.
pub fn paper(c: Color) -> Color {
    let f = |s: u32| ((c >> s) & 255) as f32 / 255.0;
    let (r, g, b) = (f(16), f(8), f(0));
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let ny = 0.94 - 0.84 * y;
    // warm: paper is cream (a little less blue), ink a warm near-black
    let warm = [1.0, 0.985, 0.94];
    let ch = |v: f32, w: f32| (((v - y + ny) * w).clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    (ch(r, warm[0]) << 16) | (ch(g, warm[1]) << 8) | ch(b, warm[2])
}

#[inline]
fn mix(dst: u32, src: Color, a: f32) -> u32 {
    if a >= 0.999 { return src; }
    if a <= 0.001 { return dst; }
    let ch = |s: u32| -> u32 {
        let d = (dst >> s) & 255; let c = (src >> s) & 255;
        ((d as f32) * (1.0 - a) + (c as f32) * a + 0.5) as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// `mix` with the strength in 256ths, in whole numbers: for soft light over many pixels.
#[inline]
fn mix_256(dst: u32, src: Color, a: u32) -> u32 {
    let a = a.min(256);
    let two = |d: u32, s: u32| ((d * (256 - a) + s * a + 0x0080_0080) >> 8) & 0x00ff_00ff;
    two(dst & 0x00ff_00ff, src & 0x00ff_00ff) | two(dst >> 8 & 0xff, src >> 8 & 0xff) << 8
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align { Left, Center, Right }

impl Canvas {
    /// `w`,`h` are logical; the buffer is `w*scale` x `h*scale` pixels. The font is rendered at `scale` too.
    pub fn new(w: usize, h: usize, scale: f32) -> Canvas {
        let (pw, ph) = ((w as f32 * scale) as usize, (h as f32 * scale) as usize);
        let font = Font::at(scale);
        let fs = font.font_scale;
        Canvas { w: pw, h: ph, scale, buf: vec![0; pw * ph], font, font_scale: fs, paper: false, ox: 0.0, pop_at: None,
                 rec: None, rec_text: String::new(), spare: vec![], lines_only: false, fade: 1.0 }
    }
    /// From now on keep the drawing calls instead of drawing them (see `replay`).
    pub fn record(&mut self) {
        let mut v = std::mem::take(&mut self.spare);
        v.clear();
        self.rec = Some(v);
        self.rec_text.clear();
    }
    /// Draw what was recorded since `record` (and stop recording).
    pub fn replay(&mut self) {
        let Some(ops) = self.rec.take() else { return };
        let (paper, ox) = (self.paper, self.ox);
        self.paper = false; self.ox = 0.0;
        let text = std::mem::take(&mut self.rec_text);
        for op in &ops {
            match *op {
                Op::Clear(c) => self.clear(c),
                Op::Rect(x, y, w, h, c, a) => self.rect_a(x, y, w, h, c, a),
                Op::Round(x, y, w, h, r, c, a) => self.round(x, y, w, h, r, c, a),
                Op::Outline(x, y, w, h, r, lw, open, c, a) => self.outline(x, y, w, h, r, lw, open, c, a),
                Op::Smear(x, y, reach, tall, c, far, a, ph) => self.smear(x, y, reach, tall, c, far, a, ph),
                Op::Sign(g, x, y, size, c) => self.sign(g, x, y, size, c),
                Op::Disc(x, y, r, c) => self.disc(x, y, r, c),
                Op::Glow(x, y, r, c, a) => self.glow(x, y, r, c, a),
                Op::Ring(x, y, r, lw, c) => self.ring(x, y, r, lw, c),
                Op::Beam(x, y, up, c, a, ph) => self.beam(x, y, up, c, a, ph),
                Op::Pie(x, y, r, f, on, off) => self.pie(x, y, r, f, on, off),
                Op::Line(x0, y0, x1, y1, lw, c) => self.line(x0, y0, x1, y1, lw, c),
                Op::Tri(p, c) => self.triangle(p, c),
                Op::Quad(p, c) => self.quad(p, c),
                Op::Text(a, b, x, y, f, c) => { self.text(&text[a as usize..b as usize], x, y, f, c, Align::Left); }
                Op::Music(cp, sp, x, y, c) => self.music(cp, x, y, sp, c),
            }
        }
        self.rec_text = text;
        self.spare = ops;
        self.paper = paper; self.ox = ox;
    }
    /// While recording: keep `op` (true: don't draw now).
    #[inline]
    fn keep(&mut self, op: impl FnOnce(&Self) -> Op) -> bool {
        if self.rec.is_none() { return false; }
        let o = op(self);
        if let Some(r) = self.rec.as_mut() { r.push(o); }
        true
    }

    #[inline]
    fn tone(&self, c: Color) -> Color {
        let on = |c| if self.paper { paper(c) } else { c };
        if self.fade < 1.0 { mix(on(crate::view::col::BG), on(c), self.fade) } else { on(c) }
    }
    pub fn clear(&mut self, c: Color) { if self.keep(|s| Op::Clear(s.tone(c))) { return; } let c = self.tone(c); self.buf.iter_mut().for_each(|p| *p = c); }

    #[inline]
    fn blend(&mut self, x: i32, y: i32, c: Color, a: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return; }
        let i = y as usize * self.w + x as usize;
        self.buf[i] = mix(self.buf[i], c, a);
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) { self.rect_a(x, y, w, h, c, 1.0); }
    pub fn rect_a(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color, a: f32) {
        if self.lines_only { return; }
        if self.keep(|s| Op::Rect(x + s.ox, y, w, h, s.tone(c), a)) { return; }
        let (c, x) = (self.tone(c), x + self.ox);
        let s = self.scale;
        let (x0, y0) = ((x * s).round() as i32, (y * s).round() as i32);
        let (x1, y1) = (((x + w) * s).round() as i32, ((y + h) * s).round() as i32);
        let (xa, xb) = (x0.clamp(0, self.w as i32) as usize, x1.clamp(0, self.w as i32) as usize);
        if xa >= xb || a <= 0.001 { return; }
        // row by row: a solid one is a fill (the piano, panels: millions of pixels a frame at 4K)
        for py in y0.max(0)..y1.min(self.h as i32) {
            let row = &mut self.buf[py as usize * self.w..][xa..xb];
            if a >= 0.999 { row.fill(c); } else { for p in row { *p = mix(*p, c, a); } }
        }
    }
    /// A filled bar with round ends, a panel or patch with round corners (`ROUND` px at most): what marks something on
    /// the screen. `rect` keeps its corners: for covers and for pieces laid edge to edge.
    pub fn bar(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) { self.bar_a(x, y, w, h, c, 1.0); }
    pub fn bar_a(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color, a: f32) { self.round(x, y, w, h, [ROUND; 4], c, a); }
    /// A rectangle with its own radius at each corner (top left, top right, bottom right, bottom left). Its sides are on
    /// whole pixels, as `rect`'s.
    #[allow(clippy::too_many_arguments)]
    pub fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: [f32; 4], c: Color, a: f32) {
        if self.lines_only { return; }
        if self.keep(|s| Op::Round(x + s.ox, y, w, h, r, s.tone(c), a)) { return; }
        let (c, x, s) = (self.tone(c), x + self.ox, self.scale);
        let (x0, y0, x1, y1) = ((x * s).round() as i32, (y * s).round() as i32, ((x + w) * s).round() as i32, ((y + h) * s).round() as i32);
        if x1 <= x0 || y1 <= y0 || a <= 0.001 { return; }
        let most = (x1 - x0).min(y1 - y0) as f32 / 2.0;
        let r = r.map(|r| (r * s).clamp(0.0, most));
        for py in y0.max(0)..y1.min(self.h as i32) {
            let (up, down) = (py as f32 + 0.5 - y0 as f32, y1 as f32 - py as f32 - 0.5);
            // the corner this row crosses on each side: its radius, and how far above / below its centre the row is
            let end = |top: f32, low: f32| if up < top { (top, top - up) } else if down < low { (low, low - down) } else { (0.0, 0.0) };
            let (l, rt) = (end(r[0], r[3]), end(r[1], r[2]));
            let (ln, rn) = (l.0.ceil() as i32, rt.0.ceil() as i32);
            let (ma, mb) = ((x0 + ln).min(x1), (x1 - rn).max(x0 + ln).min(x1));
            let mut edge = |px: i32, (r, dy): (f32, f32), dx: f32| {
                let (d2, inn) = (dx.max(0.0).powi(2) + dy * dy, (r - 0.5).max(0.0));
                let k = if d2 <= inn * inn { 1.0 } else { (r - d2.sqrt() + 0.5).clamp(0.0, 1.0) };
                if k > 0.0 { self.blend(px, py, c, k * a); }
            };
            for px in x0..ma { edge(px, l, l.0 - (px as f32 + 0.5 - x0 as f32)); }
            for px in mb..x1 { edge(px, rt, rt.0 - (x1 as f32 - px as f32 - 0.5)); }
            let (ma, mb) = (ma.clamp(0, self.w as i32) as usize, mb.clamp(0, self.w as i32) as usize);
            if ma < mb {
                let row = &mut self.buf[py as usize * self.w..][ma..mb];
                if a >= 0.999 { row.fill(c); } else { for p in row { *p = mix(*p, c, a); } }
            }
        }
    }
    /// A 1-logical-pixel outline with round corners.
    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) { self.outline(x, y, w, h, ROUND, 1.0, (f32::MAX, f32::MAX), c, 1.0); }
    /// An outline `lw` wide inside x, y, w, h, its corners' radius `r`. `open`: how far its arms go from each corner (along,
    /// down), thinning out at their ends; past half the box it is closed.
    #[allow(clippy::too_many_arguments)]
    pub fn outline(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, lw: f32, open: (f32, f32), c: Color, a: f32) {
        if self.lines_only { return; }
        if self.keep(|s| Op::Outline(x + s.ox, y, w, h, r, lw, open, s.tone(c), a)) { return; }
        let (c, x, s) = (self.tone(c), x + self.ox, self.scale);
        let (x0, y0, x1, y1) = ((x * s).round() as i32, (y * s).round() as i32, ((x + w) * s).round() as i32, ((y + h) * s).round() as i32);
        if x1 <= x0 || y1 <= y0 { return; }
        let lw = (lw * s).round().max(1.0);
        let r = (r * s).min((x1 - x0).min(y1 - y0) as f32 / 2.0);
        let (corner, side) = (r.max(lw).ceil() as i32 + 1, lw as i32 + 1);
        let (wide, tall) = ((x1 - x0) as f32, (y1 - y0) as f32);
        let closed = open.0 >= w / 2.0 && open.1 >= h / 2.0;
        // an arm's strength `d` pixels from its corner
        let arm = |d: f32, len: f32| ((len * s - d) / (3.0 * s)).clamp(0.0, 1.0);
        // a quarter is worked out and drawn four times, mirrored (the drum grid has a thousand of these boxes): `u`, `v` pixels
        // from the nearer side
        let (inner, outer) = ((r - lw - 0.5).max(0.0).powi(2), (r + 0.5).powi(2));
        for v in 0..(y1 - y0 + 1) / 2 {
            let reach = if v < side { x1 - x0 } else if v < corner { corner } else { side };
            for u in 0..reach.min((x1 - x0 + 1) / 2) {
                let (fx, fy) = (u as f32 + 0.5, v as f32 + 0.5);
                let (qx, qy) = (r - fx, r - fy);
                // how far inside the outer edge
                let d = if qx > 0.0 && qy > 0.0 {
                    let q = qx * qx + qy * qy;
                    if q > outer || q < inner { continue; }           // outside, or in the hole
                    r - q.sqrt()
                } else { fx.min(fy) };
                let mut k = (d + 0.5).clamp(0.0, 1.0) - (d - lw + 0.5).clamp(0.0, 1.0);
                if !closed { k *= arm(fx.min(wide), open.0) * arm(fy.min(tall), open.1); }
                if k <= 0.0 { continue; }
                let (l, rt, t, b) = (x0 + u, x1 - 1 - u, y0 + v, y1 - 1 - v);
                for (px, py, own) in [(l, t, true), (rt, t, rt > l), (l, b, b > t), (rt, b, rt > l && b > t)] { if own { self.blend(px, py, c, k * a); } }
            }
        }
    }
    /// A smear of light from (x, y), `reach` px to the right and a little to the left, `tall` px up and down: soft on every
    /// side, rising a little, turning from `c` to `far` on its way, winding and with faint rays that `phase` moves.
    #[allow(clippy::too_many_arguments)]
    pub fn smear(&mut self, x: f32, y: f32, reach: f32, tall: f32, c: Color, far: Color, a: f32, phase: f32) {
        if self.lines_only { return; }
        if self.keep(|s| Op::Smear(x + s.ox, y, reach, tall, s.tone(c), s.tone(far), a, phase)) { return; }
        let (c, far, x, s) = (self.tone(c), self.tone(far), x + self.ox, self.scale);
        let back = 34.0f32.min(reach);
        if a <= 0.01 { return; }
        let (y0, y1) = ((((y - tall * 1.6) * s) as i32).max(0), (((y + tall * 1.2) * s) as i32).min(self.h as i32));
        let (x0, x1) = ((((x - back) * s) as i32).max(0), (((x + reach) * s) as i32).min(self.w as i32));
        // worked out once for every `d` x `d` pixels on a fine screen (nothing here is sharper than that): each column (its strength,
        // how far along squared, its middle, its colour), then row by row
        let d = (s as usize).clamp(1, 3);
        let cols: Vec<(f32, f32, f32, Color)> = (x0..x1).step_by(d).map(|px| {
            let dx = (px as f32 + d as f32 / 2.0) / s - x;
            let (u, w) = (if dx < 0.0 { dx / back } else { dx / reach }, (dx / reach).max(0.0));
            (a * (0.8 + 0.2 * (dx * 0.17 - phase).sin()), 1.0 - u * u, (y - tall * w * (0.45 - 0.2 * (dx * 0.05 - phase * 0.7).sin())) / tall, mix(c, far, (w * 1.4).min(1.0)))
        }).collect();
        // less than this of the light can't be seen
        let least = (0.006 / a).cbrt();
        // a row of strengths, then the pixels: plain loops over whole rows, which the compiler does several pixels at a time
        let w = (x1 - x0).max(0) as usize;
        let hue: Vec<Color> = (0..w).map(|i| cols[i / d].3).collect();
        let mut q = vec![0u32; w];
        for top in (y0..y1).step_by(d) {
            let yy = (top as f32 + d as f32 / 2.0) / s / tall;
            let (mut from, mut to) = (w, 0);
            for (k, (light, along, mid, _)) in cols.iter().enumerate() {
                // one fall-off all round: no edge shows on any side
                let f = along - (yy - mid) * (yy - mid);
                let v = if f <= least { 0 } else { (light * f * f * f * 256.0) as u32 };
                let (i, j) = (k * d, (k * d + d).min(w));
                if v > 0 { from = from.min(i); to = j; }
                q[i..j].fill(v);
            }
            if from >= to { continue; }
            for py in top..(top + d as i32).min(y1) {
                let row = &mut self.buf[py as usize * self.w + x0 as usize..][from..to];
                for ((p, cl), v) in row.iter_mut().zip(&hue[from..to]).zip(&q[from..to]) { *p = mix_256(*p, *cl, *v); }
            }
        }
    }
    /// A symbol (`signs`) with its middle at (x, y), `size` about its half height.
    pub fn sign(&mut self, g: crate::signs::Sign, x: f32, y: f32, size: f32, c: Color) {
        if self.lines_only { return; }
        if self.keep(|s| Op::Sign(g, x + s.ox, y, size, s.tone(c))) { return; }
        let (c, x, s) = (self.tone(c), x + self.ox, self.scale);
        let g = crate::signs::bitmap(g, size * s);
        let (ox, oy) = ((x * s).round() as i32 + g.left, (y * s).round() as i32 + g.top);
        for gy in 0..g.h { for gx in 0..g.w {
            let a = g.data[gy * g.w + gx];
            if a > 0 { self.blend(ox + gx as i32, oy + gy as i32, c, a as f32 / 255.0); }
        } }
    }

    fn shape(&mut self, bx0: f32, by0: f32, bx1: f32, by1: f32, mut cov: impl FnMut(f32, f32) -> Option<(Color, f32)>) {
        let s = self.scale;
        let (x0, y0) = ((bx0 * s).floor() as i32 - 1, (by0 * s).floor() as i32 - 1);
        let (x1, y1) = ((bx1 * s).ceil() as i32 + 1, (by1 * s).ceil() as i32 + 1);
        let mut last: (Color, Color) = (u32::MAX, 0);
        for py in y0.max(0)..y1.min(self.h as i32) {
            for px in x0.max(0)..x1.min(self.w as i32) {
                if let Some((c, a)) = cov(px as f32 + 0.5, py as f32 + 0.5) {
                    if a > 0.0 {
                        // tone each colour once, not each pixel (a shape uses one or two)
                        if last.0 != c { last = (c, self.tone(c)); }
                        self.blend(px, py, last.1, a.min(1.0));
                    }
                }
            }
        }
    }
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        if self.lines_only { return; }
        if self.keep(|s| Op::Disc(cx + s.ox, cy, r, s.tone(c))) { return; }
        let cx = cx + self.ox;
        let s = self.scale; let (pcx, pcy, pr) = (cx * s, cy * s, r * s);
        self.shape(cx - r, cy - r, cx + r, cy + r, |x, y| {
            let d = ((x - pcx).powi(2) + (y - pcy).powi(2)).sqrt();
            Some((c, (pr - d + 0.5).clamp(0.0, 1.0)))
        });
    }
    /// A soft round glow: `a` at the centre fading to nothing at `r` (for notes as they play).
    pub fn glow(&mut self, cx: f32, cy: f32, r: f32, c: Color, a: f32) {
        if self.lines_only { return; }
        if self.keep(|s| Op::Glow(cx + s.ox, cy, r, s.tone(c), a)) { return; }
        let cx = cx + self.ox;
        let s = self.scale; let (pcx, pcy, pr) = (cx * s, cy * s, r * s);
        self.shape(cx - r, cy - r, cx + r, cy + r, |x, y| {
            let d = (((x - pcx).powi(2) + (y - pcy).powi(2)).sqrt() / pr).min(1.0);
            Some((c, a * (1.0 - d) * (1.0 - d)))
        });
    }
    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, lw: f32, c: Color) {
        if self.lines_only || r.is_nan() || r <= 0.0 { return; }
        if self.keep(|s| Op::Ring(cx + s.ox, cy, r, lw, s.tone(c))) { return; }
        let cx = cx + self.ox;
        let s = self.scale; let (pcx, pcy, pr, hw) = (cx * s, cy * s, r * s, lw * s / 2.0);
        // only where the ring is, a row's left and right part: a wide one costs its line, not its box
        let (out, inn, c) = (pr + hw + 0.5, (pr - hw - 0.5).max(0.0), self.tone(c));
        for py in ((pcy - out).floor() as i32).max(0)..((pcy + out).ceil() as i32 + 1).min(self.h as i32) {
            let dy = py as f32 + 0.5 - pcy;
            if dy.abs() >= out { continue; }
            let (xo, xi) = ((out * out - dy * dy).sqrt(), (inn * inn - dy * dy).max(0.0).sqrt());
            let (l0, l1) = ((pcx - xo).floor() as i32 - 1, (pcx - xi).ceil() as i32 + 1);
            let (r0, r1) = (((pcx + xi).floor() as i32 - 1).max(l1), (pcx + xo).ceil() as i32 + 1);
            for px in (l0.max(0)..l1.min(self.w as i32)).chain(r0.max(0)..r1.min(self.w as i32)) {
                let d = ((px as f32 + 0.5 - pcx).powi(2) + dy * dy).sqrt();
                let a = (hw - (d - pr).abs() + 0.5).clamp(0.0, 1.0);
                if a > 0.0 { self.blend(px, py, c, a); }
            }
        }
    }
    /// A light rising `up` px from (cx, y): soft at its sides, fading upwards, in long rays that `phase` moves.
    pub fn beam(&mut self, cx: f32, y: f32, up: f32, c: Color, a: f32, phase: f32) {
        if self.lines_only { return; }
        if self.keep(|s| Op::Beam(cx + s.ox, y, up, s.tone(c), a, phase)) { return; }
        let (c, cx, s) = (self.tone(c), cx + self.ox, self.scale);
        let (x0, x1) = ((((cx - 34.0) * s) as i32).max(0), (((cx + 34.0) * s) as i32).min(self.w as i32));
        // how strong each pixel column is, once; then row by row
        let cols: Vec<f32> = (x0..x1).map(|px| { let x = (px as f32 + 0.5) / s; a * (-((x - cx) / 17.0).powi(2)).exp() * (0.75 + 0.25 * (x * 0.22 + phase).sin()) }).collect();
        for py in (((y - up) * s) as i32).max(0)..((y * s).round() as i32).min(self.h as i32) {
            let k = (1.0 - (y - (py as f32 + 0.5) / s) / up).clamp(0.0, 1.0).powi(2);
            for (px, f) in (x0..x1).zip(&cols) { if f * k > 0.004 { self.blend(px, py, c, f * k); } }
        }
    }
    /// A disc filled clockwise from 12 o'clock: `frac` of it in `on`, the rest in `off`.
    pub fn pie(&mut self, cx: f32, cy: f32, r: f32, frac: f32, on: Color, off: Color) {
        if self.keep(|s| Op::Pie(cx + s.ox, cy, r, frac, s.tone(on), s.tone(off))) { return; }
        let cx = cx + self.ox;
        let s = self.scale; let (pcx, pcy, pr) = (cx * s, cy * s, r * s);
        let lim = frac * std::f32::consts::TAU;
        self.shape(cx - r, cy - r, cx + r, cy + r, |x, y| {
            let (dx, dy) = (x - pcx, y - pcy);
            let d = (dx * dx + dy * dy).sqrt();
            let mut ang = dx.atan2(-dy); if ang < 0.0 { ang += std::f32::consts::TAU; }
            Some((if ang < lim { on } else { off }, (pr - d + 0.5).clamp(0.0, 1.0)))
        });
    }
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, lw: f32, c: Color) {
        if self.keep(|s| Op::Line(x0 + s.ox, y0, x1 + s.ox, y1, lw, s.tone(c))) { return; }
        let (x0, x1) = (x0 + self.ox, x1 + self.ox);
        let s = self.scale;
        let (ax, ay, bx, by, hw) = (x0 * s, y0 * s, x1 * s, y1 * s, lw * s / 2.0);
        let (vx, vy) = (bx - ax, by - ay); let l2 = (vx * vx + vy * vy).max(1e-6);
        // as `shape` over the bounding box, but each row only where the line can reach (within `reach` of the part of
        // it at that row's height): a long diagonal costs its length, not its box (the SOUNDS page's live drawings)
        let (bx0, by0, bx1, by1) = (x0.min(x1) - lw, y0.min(y1) - lw, x0.max(x1) + lw, y0.max(y1) + lw);
        let (px0, py0) = ((bx0 * s).floor() as i32 - 1, (by0 * s).floor() as i32 - 1);
        let (px1, py1) = ((bx1 * s).ceil() as i32 + 1, (by1 * s).ceil() as i32 + 1);
        let reach = hw + 1.5;
        let c = self.tone(c);
        for py in py0.max(0)..py1.min(self.h as i32) {
            let y = py as f32 + 0.5;
            let (lo, hi) = if vy.abs() < 1e-6 { (0.0, 1.0) } else {
                let (ta, tb) = ((y - reach - ay) / vy, (y + reach - ay) / vy);
                (ta.min(tb).clamp(0.0, 1.0), ta.max(tb).clamp(0.0, 1.0))
            };
            let (xa, xb) = (ax + lo * vx, ax + hi * vx);
            let (rx0, rx1) = (((xa.min(xb) - reach).floor() as i32).max(px0), ((xa.max(xb) + reach).ceil() as i32).min(px1));
            for px in rx0.max(0)..rx1.min(self.w as i32) {
                let x = px as f32 + 0.5;
                let t = (((x - ax) * vx + (y - ay) * vy) / l2).clamp(0.0, 1.0);
                let (qx, qy) = (ax + t * vx, ay + t * vy);
                let d = ((x - qx).powi(2) + (y - qy).powi(2)).sqrt();
                let a = (hw - d + 0.5).clamp(0.0, 1.0);
                if a > 0.0 { self.blend(px, py, c, a.min(1.0)); }
            }
        }
    }
    pub fn triangle(&mut self, p: [(f32, f32); 3], c: Color) {
        if self.keep(|s| Op::Tri(p.map(|(x, y)| (x + s.ox, y)), s.tone(c))) { return; }
        let p = p.map(|(x, y)| (x + self.ox, y));
        let s = self.scale;
        let q: Vec<(f32, f32)> = p.iter().map(|(x, y)| (x * s, y * s)).collect();
        let (minx, maxx) = (p.iter().map(|v| v.0).fold(f32::MAX, f32::min), p.iter().map(|v| v.0).fold(f32::MIN, f32::max));
        let (miny, maxy) = (p.iter().map(|v| v.1).fold(f32::MAX, f32::min), p.iter().map(|v| v.1).fold(f32::MIN, f32::max));
        let edge = |a: (f32, f32), b: (f32, f32), x: f32, y: f32| (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0);
        let area = edge(q[0], q[1], q[2].0, q[2].1);
        self.shape(minx, miny, maxx, maxy, |x, y| {
            let mut n = 0;
            for (ox, oy) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
                let (sx, sy) = (x + ox, y + oy);
                let w0 = edge(q[1], q[2], sx, sy) * area.signum();
                let w1 = edge(q[2], q[0], sx, sy) * area.signum();
                let w2 = edge(q[0], q[1], sx, sy) * area.signum();
                if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 { n += 1; }
            }
            Some((c, n as f32 / 4.0))
        });
    }

    /// A four-sided shape (convex, its corners in turn) as one: two triangles would show a seam where they meet.
    pub fn quad(&mut self, p: [(f32, f32); 4], c: Color) {
        if self.keep(|s| Op::Quad(p.map(|(x, y)| (x + s.ox, y)), s.tone(c))) { return; }
        let s = self.scale;
        let q = p.map(|(x, y)| ((x + self.ox) * s, y * s));
        let (minx, maxx) = (p.iter().map(|v| v.0).fold(f32::MAX, f32::min) + self.ox, p.iter().map(|v| v.0).fold(f32::MIN, f32::max) + self.ox);
        let (miny, maxy) = (p.iter().map(|v| v.1).fold(f32::MAX, f32::min), p.iter().map(|v| v.1).fold(f32::MIN, f32::max));
        let edge = |a: (f32, f32), b: (f32, f32), x: f32, y: f32| (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0);
        let turn = edge(q[0], q[1], q[2].0, q[2].1).signum();
        self.shape(minx, miny, maxx, maxy, |x, y| {
            let n = [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)].iter()
                .filter(|(ox, oy)| (0..4).all(|i| edge(q[i], q[(i + 1) % 4], x + ox, y + oy) * turn >= 0.0)).count();
            Some((c, n as f32 / 4.0))
        });
    }

    /// A music font glyph (`music.rs`, SMuFL code point) with its origin at (`x`, `y`), `space` logical pixels a staff space.
    pub fn music(&mut self, cp: u32, x: f32, y: f32, space: f32, c: Color) {
        if self.lines_only { return; }
        if self.keep(|s| Op::Music(cp, space, x + s.ox, y, s.tone(c))) { return; }
        let (c, x, s) = (self.tone(c), x + self.ox, self.scale);
        let g = crate::music::bitmap(cp, space * s);
        let (ox, oy) = ((x * s).round() as i32 + g.left, (y * s).round() as i32 + g.top);
        for gy in 0..g.h { for gx in 0..g.w {
            let a = g.data[gy * g.w + gx];
            if a > 0 { self.blend(ox + gx as i32, oy + gy as i32, c, a as f32 / 255.0); }
        } }
    }

    pub fn measure(&self, t: &str, f: Face) -> f32 {
        t.chars().map(|c| self.font.glyph(f, c).map_or(0.0, |g| g.adv)).sum::<f32>() / self.font_scale
    }
    /// Draws text vertically centred on `y` (like canvas textBaseline = middle). Returns its logical width.
    pub fn text(&mut self, t: &str, x: f32, y: f32, f: Face, c: Color, align: Align) -> f32 {
        if self.lines_only { return self.measure(t, f); }
        let c = self.tone(c);
        let w = self.measure(t, f);
        let x = self.ox + match align { Align::Left => x, Align::Center => x - w / 2.0, Align::Right => x - w };
        if let Some(r) = self.rec.as_mut() {
            let a = self.rec_text.len() as u32;
            self.rec_text.push_str(t);
            r.push(Op::Text(a, self.rec_text.len() as u32, x, y, f, c));
            return w;
        }
        let size = self.font.size(f);
        let k = self.scale / self.font_scale;           // font pixels -> canvas pixels
        let baseline = (y + 0.36 * size) * self.scale;
        let mut pen = x * self.scale;
        let (bw, bh) = (self.w as i32, self.h as i32);
        let Canvas { buf, font, .. } = self;
        let mut put = |x: i32, y: i32, a: u8| {
            if x >= 0 && y >= 0 && x < bw && y < bh { let i = y as usize * bw as usize + x as usize; buf[i] = mix(buf[i], c, a as f32 / 255.0); }
        };
        for ch in t.chars() {
            let Some(g) = font.glyph(f, ch) else { continue };
            if (k - 1.0).abs() < 1e-3 {
                let ox = (pen + g.left as f32).round() as i32; let oy = (baseline + g.top as f32).round() as i32;
                for gy in 0..g.h { for gx in 0..g.w {
                    let a = g.data[gy * g.w + gx]; if a > 0 { put(ox + gx as i32, oy + gy as i32, a); }
                } }
            } else {
                // scaled rendering (e.g. 1x): nearest sample of the 2x glyph
                let (ox, oy) = (pen + g.left as f32 * k, baseline + g.top as f32 * k);
                let (dw, dh) = ((g.w as f32 * k).ceil() as i32, (g.h as f32 * k).ceil() as i32);
                for dy in 0..dh { for dx in 0..dw {
                    let (sx, sy) = (((dx as f32 + 0.5) / k) as usize, ((dy as f32 + 0.5) / k) as usize);
                    if sx < g.w && sy < g.h { let a = g.data[sy * g.w + sx]; if a > 0 { put(ox as i32 + dx, oy as i32 + dy, a); } }
                } }
            }
            pen += g.adv * k;
        }
        w
    }

    /// Encode the buffer as a PNG (uncompressed deflate, no dependencies). Used by tests.
    pub fn to_png(&self) -> Vec<u8> {
        fn crc32(data: &[u8]) -> u32 {
            let mut c = 0xFFFF_FFFFu32;
            for &b in data { c ^= b as u32; for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; } }
            !c
        }
        fn chunk(out: &mut Vec<u8>, ty: &[u8], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes()); let mut c = ty.to_vec(); c.extend(data);
            out.extend(&c); out.extend(crc32(&c).to_be_bytes());
        }
        let mut raw = Vec::with_capacity(self.h * (self.w * 3 + 1));
        for y in 0..self.h {
            raw.push(0);
            for x in 0..self.w { let p = self.buf[y * self.w + x]; raw.extend([(p >> 16) as u8, (p >> 8) as u8, p as u8]); }
        }
        let mut z = vec![0x78, 0x01];
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &raw { a = (a + x as u32) % 65521; b = (b + a) % 65521; }
        for (i, block) in raw.chunks(65535).enumerate() {
            let last = (i + 1) * 65535 >= raw.len();
            z.push(last as u8);
            z.extend((block.len() as u16).to_le_bytes()); z.extend((!(block.len() as u16)).to_le_bytes());
            z.extend(block);
        }
        z.extend(((b << 16) | a).to_be_bytes());
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut ihdr = vec![]; ihdr.extend((self.w as u32).to_be_bytes()); ihdr.extend((self.h as u32).to_be_bytes()); ihdr.extend([8, 2, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr); chunk(&mut out, b"IDAT", &z); chunk(&mut out, b"IEND", &[]);
        out
    }
}
