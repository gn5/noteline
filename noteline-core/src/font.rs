//! The font: JetBrains Mono (SIL Open Font License, `assets/JetBrainsMono-OFL.txt`), Regular for the
//! plain faces and SemiBold for the bold ones, embedded as TrueType files and turned into anti-aliased
//! glyphs at whatever pixel scale a canvas draws at (2 on a Retina screen, 3 on a 4K one in full
//! screen), so text is always sharp. Std only: a small TrueType reader (cmap, glyf with composites,
//! hmtx) and an exact-area coverage rasterizer.

use std::collections::HashMap;
use std::sync::OnceLock;

const REGULAR: &[u8] = include_bytes!("../assets/JetBrainsMonoNL-Regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../assets/JetBrainsMonoNL-SemiBold.ttf");

/// (logical px, bold), in the order of `canvas::Face`. 17.5: the note numbers, as big as fits the cursor box.
const FACES: [(f32, bool); 10] = [(16.0, true), (13.0, false), (13.0, true), (12.0, false), (12.0, true), (11.0, true), (9.0, true), (14.0, false), (17.5, true), (20.0, true)];
const CHARS: &str = "·–—←↑↓→▶…±×";

/// One glyph at a scale: advance in pixels, the bitmap's offset from the pen on the baseline, coverage 0–255.
pub struct Glyph { pub adv: f32, pub left: i32, pub top: i32, pub w: usize, pub h: usize, pub data: Vec<u8> }
/// One face at a scale: its size in pixels and its glyphs.
pub struct FaceData { pub px: f32, pub glyphs: Vec<(char, Glyph)> }

/// Every face at `scale` pixels per logical pixel.
pub fn faces(scale: f32) -> Vec<FaceData> {
    static FONTS: OnceLock<(Ttf, Ttf)> = OnceLock::new();
    let (fr, fb) = FONTS.get_or_init(|| (Ttf::open(REGULAR), Ttf::open(SEMIBOLD)));
    // ASCII, Latin-1 (accented letters in file names), and the symbols the screen uses
    let chars: Vec<char> = (32u8..127).chain(0xA1..=0xFF).map(|c| c as char).chain(CHARS.chars()).collect();
    FACES.iter().map(|&(size, bold)| {
        let f = if bold { fb } else { fr };
        let px = size * scale; let k = px / f.upem;
        let glyphs = chars.iter().map(|&ch| {
            let g = f.cmap.get(&(ch as u32)).copied().unwrap_or(0);
            let bm = render(&f.contours(g, 0), k);
            (ch, Glyph { adv: f.advance(g) * k, left: bm.left as i32, top: bm.top as i32, w: bm.w as usize, h: bm.h as usize, data: bm.data })
        }).collect();
        FaceData { px, glyphs }
    }).collect()
}

fn u16_at(b: &[u8], p: usize) -> u16 { u16::from_be_bytes([b[p], b[p + 1]]) }
fn i16_at(b: &[u8], p: usize) -> i16 { u16_at(b, p) as i16 }
fn u32_at(b: &[u8], p: usize) -> u32 { u32::from_be_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]]) }

struct Ttf { data: &'static [u8], tables: HashMap<[u8; 4], usize>, upem: f32, long_loca: bool, n_hm: usize, cmap: HashMap<u32, u16> }

/// One contour: points (x, y, on-curve) in font units.
type Contour = Vec<(f32, f32, bool)>;

impl Ttf {
    fn open(data: &'static [u8]) -> Ttf {
        let n = u16_at(data, 4) as usize;
        let mut tables = HashMap::new();
        for i in 0..n {
            let r = 12 + 16 * i;
            tables.insert([data[r], data[r + 1], data[r + 2], data[r + 3]], u32_at(data, r + 8) as usize);
        }
        let head = tables[b"head"];
        let upem = u16_at(data, head + 18) as f32;
        let long_loca = i16_at(data, head + 50) == 1;
        let n_hm = u16_at(data, tables[b"hhea"] + 34) as usize;
        let mut t = Ttf { data, tables, upem, long_loca, n_hm, cmap: HashMap::new() };
        t.read_cmap();
        t
    }
    fn read_cmap(&mut self) {
        let b = self.data; let c = self.tables[b"cmap"];
        let n = u16_at(b, c + 2) as usize;
        let (mut f4, mut f12) = (None, None);
        for i in 0..n {
            let r = c + 4 + 8 * i;
            let (pid, eid, off) = (u16_at(b, r), u16_at(b, r + 2), c + u32_at(b, r + 4) as usize);
            match (pid, eid, u16_at(b, off)) {
                (3, 10, 12) | (0, 4, 12) => f12 = Some(off),
                (3, 1, 4) | (0, 3, 4) => f4 = Some(off),
                _ => {}
            }
        }
        if let Some(s) = f12 {
            let groups = u32_at(b, s + 12) as usize;
            for g in 0..groups {
                let r = s + 16 + 12 * g;
                let (a, z, gid) = (u32_at(b, r), u32_at(b, r + 4), u32_at(b, r + 8));
                for cp in a..=z.min(0x2fff) { self.cmap.insert(cp, (gid + cp - a) as u16); }
            }
        } else if let Some(s) = f4 {
            let segs = u16_at(b, s + 6) as usize / 2;
            let (ends, starts, deltas, ranges) = (s + 14, s + 16 + 2 * segs, s + 16 + 4 * segs, s + 16 + 6 * segs);
            for i in 0..segs {
                let (e, st, d, ro) = (u16_at(b, ends + 2 * i) as u32, u16_at(b, starts + 2 * i) as u32, u16_at(b, deltas + 2 * i), u16_at(b, ranges + 2 * i) as usize);
                if st == 0xffff { continue; }
                for cp in st..=e {
                    let g = if ro == 0 { (cp as u16).wrapping_add(d) } else {
                        let p = ranges + 2 * i + ro + 2 * (cp - st) as usize;
                        let g = u16_at(b, p); if g == 0 { 0 } else { g.wrapping_add(d) }
                    };
                    self.cmap.insert(cp, g);
                }
            }
        } else { panic!("no usable cmap"); }
    }
    fn advance(&self, g: u16) -> f32 {
        let i = (g as usize).min(self.n_hm - 1);
        u16_at(self.data, self.tables[b"hmtx"] + 4 * i) as f32
    }
    fn glyph_range(&self, g: u16) -> (usize, usize) {
        let (l, g) = (self.tables[b"loca"], g as usize);
        let (a, z) = if self.long_loca { (u32_at(self.data, l + 4 * g) as usize, u32_at(self.data, l + 4 * g + 4) as usize) }
            else { (u16_at(self.data, l + 2 * g) as usize * 2, u16_at(self.data, l + 2 * g + 2) as usize * 2) };
        let base = self.tables[b"glyf"];
        (base + a, base + z)
    }
    /// The glyph's contours, with composites resolved.
    fn contours(&self, g: u16, depth: u32) -> Vec<Contour> {
        let (a, z) = self.glyph_range(g);
        if z <= a || depth > 8 { return vec![]; }
        let b = self.data;
        let nc = i16_at(b, a);
        if nc >= 0 {
            let nc = nc as usize;
            let ends: Vec<usize> = (0..nc).map(|i| u16_at(b, a + 10 + 2 * i) as usize).collect();
            let np = ends.last().map_or(0, |e| e + 1);
            let mut p = a + 10 + 2 * nc;
            p += 2 + u16_at(b, p) as usize;                       // skip the instructions
            let mut flags = Vec::with_capacity(np);
            while flags.len() < np {
                let f = b[p]; p += 1; flags.push(f);
                if f & 8 != 0 { let r = b[p]; p += 1; for _ in 0..r { flags.push(f); } }
            }
            let mut read = |short: u8, same: u8| -> Vec<f32> {
                let mut v = 0i32; let mut out = Vec::with_capacity(np);
                for &f in &flags {
                    if f & short != 0 { let d = b[p] as i32; p += 1; v += if f & same != 0 { d } else { -d }; }
                    else if f & same == 0 { v += i16_at(b, p) as i32; p += 2; }
                    out.push(v as f32);
                }
                out
            };
            let xs = read(2, 16); let ys = read(4, 32);
            let mut out = vec![]; let mut s = 0;
            for e in ends { out.push((s..=e).map(|i| (xs[i], ys[i], flags[i] & 1 != 0)).collect()); s = e + 1; }
            out
        } else {
            let mut out = vec![]; let mut p = a + 10;
            loop {
                let (fl, gi) = (u16_at(b, p), u16_at(b, p + 2)); p += 4;
                let (dx, dy) = if fl & 1 != 0 { let v = (i16_at(b, p) as f32, i16_at(b, p + 2) as f32); p += 4; v }
                    else { let v = (b[p] as i8 as f32, b[p + 1] as i8 as f32); p += 2; v };
                let f2 = |p: usize| i16_at(b, p) as f32 / 16384.0;
                let (mut xx, mut xy, mut yx, mut yy) = (1.0, 0.0, 0.0, 1.0);
                if fl & 8 != 0 { xx = f2(p); yy = xx; p += 2; }
                else if fl & 0x40 != 0 { xx = f2(p); yy = f2(p + 2); p += 4; }
                else if fl & 0x80 != 0 { xx = f2(p); xy = f2(p + 2); yx = f2(p + 4); yy = f2(p + 6); p += 8; }
                // (point-matched components, fl & 2 == 0, do not occur in this font)
                for c in self.contours(gi, depth + 1) {
                    out.push(c.into_iter().map(|(x, y, on)| (xx * x + yx * y + dx, xy * x + yy * y + dy, on)).collect());
                }
                if fl & 0x20 == 0 { break; }
            }
            out
        }
    }
}

/// Coverage accumulation (exact signed area per pixel, then a running sum along each row).
struct Raster { w: usize, h: usize, a: Vec<f32> }

impl Raster {
    fn line(&mut self, p0: (f32, f32), p1: (f32, f32)) {
        if (p0.1 - p1.1).abs() < 1e-6 { return; }
        let (dir, p0, p1) = if p0.1 < p1.1 { (1.0, p0, p1) } else { (-1.0, p1, p0) };
        let dxdy = (p1.0 - p0.0) / (p1.1 - p0.1);
        let mut x = p0.0;
        let y0 = p0.1.max(0.0) as usize;
        if p0.1 < 0.0 { x -= p0.1 * dxdy; }
        for y in y0..self.h.min(p1.1.ceil() as usize) {
            let row = y * self.w;
            let dy = ((y + 1) as f32).min(p1.1) - (y as f32).max(p0.1);
            let xnext = x + dxdy * dy;
            let d = dy * dir;
            let (x0, x1) = if x < xnext { (x, xnext) } else { (xnext, x) };
            let (x0f, x1c) = (x0.floor(), x1.ceil());
            let (x0i, x1i) = (x0f as usize, x1c as usize);
            if x1i <= x0i + 1 {
                let xm = 0.5 * (x + xnext) - x0f;
                self.a[row + x0i] += d - d * xm;
                self.a[row + x0i + 1] += d * xm;
            } else {
                let s = (x1 - x0).recip();
                let fr0 = x0 - x0f;
                let a0 = 0.5 * s * (1.0 - fr0) * (1.0 - fr0);
                let fr1 = x1 - x1c + 1.0;
                let am = 0.5 * s * fr1 * fr1;
                self.a[row + x0i] += d * a0;
                if x1i == x0i + 2 { self.a[row + x0i + 1] += d * (1.0 - a0 - am); } else {
                    let a1 = s * (1.5 - fr0);
                    self.a[row + x0i + 1] += d * (a1 - a0);
                    for xi in x0i + 2..x1i - 1 { self.a[row + xi] += d * s; }
                    let a2 = a1 + (x1i - x0i - 3) as f32 * s;
                    self.a[row + x1i - 1] += d * (1.0 - a2 - am);
                }
                self.a[row + x1i] += d * am;
            }
            x = xnext;
        }
    }
    fn quad(&mut self, p0: (f32, f32), c: (f32, f32), p1: (f32, f32)) {
        let dev = ((p0.0 - 2.0 * c.0 + p1.0).powi(2) + (p0.1 - 2.0 * c.1 + p1.1).powi(2)).sqrt();
        let n = (1 + (dev * 3.0).sqrt() as usize).min(32);
        let mut prev = p0;
        for i in 1..=n {
            let t = i as f32 / n as f32; let u = 1.0 - t;
            let p = (u * u * p0.0 + 2.0 * u * t * c.0 + t * t * p1.0, u * u * p0.1 + 2.0 * u * t * c.1 + t * t * p1.1);
            self.line(prev, p); prev = p;
        }
    }
}

struct Bitmap { left: i16, top: i16, w: u16, h: u16, data: Vec<u8> }

/// Closed outlines (points in font units, y up, `true` = on the curve; quadratic control points otherwise) as a
/// glyph at `k` pixels a font unit (the music font's, `music.rs`).
pub(crate) fn render_contours(cs: &[Vec<(f32, f32, bool)>], k: f32, adv: f32) -> Glyph {
    let bm = render(cs, k);
    Glyph { adv, left: bm.left as i32, top: bm.top as i32, w: bm.w as usize, h: bm.h as usize, data: bm.data }
}

fn render(cs: &[Contour], k: f32) -> Bitmap {
    let pts = cs.iter().flatten();
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y, _) in pts { x0 = x0.min(x * k); x1 = x1.max(x * k); y0 = y0.min(y * k); y1 = y1.max(y * k); }
    if x0 > x1 { return Bitmap { left: 0, top: 0, w: 0, h: 0, data: vec![] }; }
    let (left, top) = (x0.floor() as i32, y1.ceil() as i32);
    let w = (x1.ceil() as i32 - left + 2) as usize; let h = (top - y0.floor() as i32) as usize;
    let mut r = Raster { w, h, a: vec![0.0; w * h + 4] };
    let tf = |(x, y, on): (f32, f32, bool)| ((x * k - left as f32, top as f32 - y * k), on);
    for c in cs {
        if c.len() < 2 { continue; }
        let p: Vec<((f32, f32), bool)> = c.iter().map(|q| tf(*q)).collect();
        let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        // start on an on-curve point (or between two off-curve ones)
        let s = p.iter().position(|q| q.1);
        let (start, rot): ((f32, f32), usize) = match s { Some(i) => (p[i].0, i), None => (mid(p[0].0, p[1].0), 0) };
        let n = p.len();
        let mut cur = start; let mut ctrl: Option<(f32, f32)> = None;
        for j in 1..=n {
            let (q, on) = p[(rot + j) % n];
            match (on, ctrl) {
                (true, None) => { r.line(cur, q); cur = q; }
                (true, Some(c)) => { r.quad(cur, c, q); cur = q; ctrl = None; }
                (false, None) => ctrl = Some(q),
                (false, Some(c)) => { let m = mid(c, q); r.quad(cur, c, m); cur = m; ctrl = Some(q); }
            }
        }
        if let Some(c) = ctrl { r.quad(cur, c, start); } else if cur != start { r.line(cur, start); }
    }
    let mut acc = 0.0; let mut data = vec![0u8; w * h];
    for i in 0..w * h { acc += r.a[i]; data[i] = (acc.abs().min(1.0) * 255.0 + 0.5) as u8; }
    Bitmap { left: left as i16, top: -top as i16, w: w as u16, h: h as u16, data }
}

