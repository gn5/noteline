//! The music font: Bravura (Steinberg, SIL Open Font License 1.1 with the Reserved Font Name "Bravura",
//! `assets/Bravura-OFL.txt`), embedded unmodified, for the score view's clefs, note heads, flags, rests and
//! accidentals. Its glyphs follow SMuFL: code points in the private use area (`G_CLEF` …), one em = four staff
//! spaces, a note head's origin on its line or space. Std only: a small reader for the font's CFF outlines
//! (Type 2 charstrings, curves flattened into lines) and `font::render` for the anti-aliased bitmaps, made
//! once per glyph and size and kept (`bitmap`).

use crate::font::{render_contours, Glyph};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

const BRAVURA: &[u8] = include_bytes!("../assets/Bravura.otf");

pub const G_CLEF: u32 = 0xE050;
pub const F_CLEF: u32 = 0xE062;
pub const HEAD_BLACK: u32 = 0xE0A4;
pub const HEAD_HALF: u32 = 0xE0A3;
pub const HEAD_WHOLE: u32 = 0xE0A2;
pub const FLAG_UP: [u32; 4] = [0xE240, 0xE242, 0xE244, 0xE246];   // 8th 16th 32nd 64th
pub const FLAG_DOWN: [u32; 4] = [0xE241, 0xE243, 0xE245, 0xE247];
pub const SHARP: u32 = 0xE262;
pub const FLAT: u32 = 0xE260;
pub const NATURAL: u32 = 0xE261;
pub const DOUBLE_SHARP: u32 = 0xE263;
pub const DOUBLE_FLAT: u32 = 0xE264;
pub const REST_WHOLE: u32 = 0xE4E3;
pub const REST_HALF: u32 = 0xE4E4;
pub const REST_QUARTER: u32 = 0xE4E5;
pub const REST_8TH: u32 = 0xE4E6;      // then 16th 32nd 64th
pub const DOT: u32 = 0xE1E7;
pub const TIME_0: u32 = 0xE080;       // the digits 0–9
pub const TIME_COMMON: u32 = 0xE08A;
pub const BRACE: u32 = 0xE000;
pub const SEGNO: u32 = 0xE047;
pub const CODA: u32 = 0xE048;
/// A quarter note, stem up, for a metronome mark (♩ = 80).
pub const MET_QUARTER: u32 = 0xECA5;
pub const MET_EIGHTH: u32 = 0xECA7;
pub const MET_DOT: u32 = 0xECB7;
/// Clefs marked an octave / two off (gClef15mb 8vb 8va 15ma, the same for the F clef), by `oct` + 2 = 0..4 (2: plain).
pub const G_CLEFS: [u32; 5] = [0xE054, 0xE053, G_CLEF, 0xE052, 0xE051];
pub const F_CLEFS: [u32; 5] = [0xE066, 0xE065, F_CLEF, 0xE064, 0xE063];
/// The 8va / 8vb line's words: ottavaAlta, quindicesimaAlta, ottavaBassaVb, quindicesimaBassaMb.
pub const OTTAVA_ALTA: u32 = 0xE511;
pub const QUINDICESIMA_ALTA: u32 = 0xE515;
pub const OTTAVA_BASSA: u32 = 0xE51C;
pub const QUINDICESIMA_BASSA: u32 = 0xE51D;
pub const PED: u32 = 0xE650;
pub const PED_UP: u32 = 0xE655;
pub const TUPLET_0: u32 = 0xE880;     // the tuplet digits 0–9

/// Bravura's engraving defaults (its metadata), in staff spaces.
pub const STAFF_LINE: f32 = 0.13;
pub const STEM: f32 = 0.12;
pub const BEAM: f32 = 0.5;
pub const BEAM_SPACING: f32 = 0.25;
pub const LEGER: f32 = 0.16;
pub const LEGER_EXT: f32 = 0.4;
pub const THIN_BAR: f32 = 0.16;
pub const THICK_BAR: f32 = 0.5;
pub const TIE_MID: f32 = 0.22;
/// A black / half note head's width and where its stem joins (stemUpSE, stemDownNW), in staff spaces.
pub const HEAD_W: f32 = 1.18;
pub const STEM_UP_Y: f32 = 0.168;
pub const WHOLE_W: f32 = 1.688;

struct Cff { cmap: HashMap<u32, u16>, upem: f32, chars: Vec<(usize, usize)>, gsubrs: Vec<(usize, usize)>, lsubrs: Vec<(usize, usize)>, adv: (usize, usize) }

fn u16_at(b: &[u8], p: usize) -> usize { u16::from_be_bytes([b[p], b[p + 1]]) as usize }
fn u32_at(b: &[u8], p: usize) -> usize { u32::from_be_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]]) as usize }
fn off(b: &[u8], p: usize, size: usize) -> usize { (0..size).fold(0, |a, i| a << 8 | b[p + i] as usize) }

/// A CFF INDEX at `p`: its items' (start, end) and where it ends.
fn index(b: &[u8], p: usize) -> (Vec<(usize, usize)>, usize) {
    let n = u16_at(b, p);
    if n == 0 { return (vec![], p + 2); }
    let os = b[p + 2] as usize;
    let base = p + 3 + (n + 1) * os - 1;
    let items = (0..n).map(|i| (base + off(b, p + 3 + i * os, os), base + off(b, p + 3 + (i + 1) * os, os))).collect();
    (items, base + off(b, p + 3 + n * os, os))
}

/// A CFF DICT's operators and their operands.
fn dict(b: &[u8], (mut p, end): (usize, usize)) -> HashMap<u16, Vec<f64>> {
    let mut out = HashMap::new(); let mut args = vec![];
    while p < end {
        let b0 = b[p];
        match b0 {
            0..=21 => { let op = if b0 == 12 { p += 1; 1200 + b[p] as u16 } else { b0 as u16 }; out.insert(op, std::mem::take(&mut args)); p += 1; }
            28 => { args.push(i16::from_be_bytes([b[p + 1], b[p + 2]]) as f64); p += 3; }
            29 => { args.push(i32::from_be_bytes([b[p + 1], b[p + 2], b[p + 3], b[p + 4]]) as f64); p += 5; }
            30 => { p += 1; loop { let x = b[p]; p += 1; if x & 15 == 15 || x >> 4 == 15 { break; } } args.push(0.0); }
            32..=246 => { args.push(b0 as f64 - 139.0); p += 1; }
            247..=250 => { args.push(((b0 as f64 - 247.0) * 256.0) + b[p + 1] as f64 + 108.0); p += 2; }
            251..=254 => { args.push(-((b0 as f64 - 251.0) * 256.0) - b[p + 1] as f64 - 108.0); p += 2; }
            _ => p += 1,
        }
    }
    out
}

impl Cff {
    fn open(b: &'static [u8]) -> Cff {
        let n = u16_at(b, 4);
        let mut tables = HashMap::new();
        for i in 0..n { let r = 12 + 16 * i; tables.insert([b[r], b[r + 1], b[r + 2], b[r + 3]], u32_at(b, r + 8)); }
        let upem = u16_at(b, tables[b"head"] + 18) as f32;
        let c = tables[b"CFF "];
        let (_, p) = index(b, c + b[c + 2] as usize);
        let (top, p) = index(b, p);
        let (_, p) = index(b, p);
        let (gsubrs, _) = index(b, p);
        let td = dict(b, top[0]);
        let (chars, _) = index(b, c + td[&17][0] as usize);
        let pv = &td[&18];
        let (psize, poff) = (pv[0] as usize, c + pv[1] as usize);
        let pd = dict(b, (poff, poff + psize));
        let lsubrs = pd.get(&19).map_or(vec![], |s| index(b, poff + s[0] as usize).0);
        // cmap format 4 (the private use area is in the basic plane)
        let cm = tables[b"cmap"];
        let mut cmap = HashMap::new();
        for i in 0..u16_at(b, cm + 2) {
            let r = cm + 4 + 8 * i;
            let s = cm + u32_at(b, r + 4);
            if u16_at(b, s) != 4 { continue; }
            let segs = u16_at(b, s + 6) / 2;
            let (ends, starts, deltas, ranges) = (s + 14, s + 16 + 2 * segs, s + 16 + 4 * segs, s + 16 + 6 * segs);
            for k in 0..segs {
                let (e, st, d, ro) = (u16_at(b, ends + 2 * k), u16_at(b, starts + 2 * k), u16_at(b, deltas + 2 * k) as u16, u16_at(b, ranges + 2 * k));
                if st == 0xffff { continue; }
                for cp in st..=e {
                    let g = if ro == 0 { (cp as u16).wrapping_add(d) } else {
                        let g = u16_at(b, ranges + 2 * k + ro + 2 * (cp - st)) as u16; if g == 0 { 0 } else { g.wrapping_add(d) }
                    };
                    cmap.insert(cp as u32, g);
                }
            }
            break;
        }
        let hm = tables[b"hmtx"]; let nhm = u16_at(b, tables[b"hhea"] + 34);
        Cff { cmap, upem, chars, gsubrs, lsubrs, adv: (hm, nhm) }
    }
    fn advance(&self, g: u16) -> f32 { u16_at(BRAVURA, self.adv.0 + 4 * (g as usize).min(self.adv.1 - 1)) as f32 }
    /// A glyph's outline as closed polygons in font units (y up), curves flattened.
    fn outline(&self, g: u16) -> Vec<Vec<(f32, f32, bool)>> {
        let Some(&cs) = self.chars.get(g as usize) else { return vec![] };
        let mut t = T2 { out: vec![], cur: vec![], x: 0.0, y: 0.0, st: vec![], stems: 0, width_done: false, done: false };
        t.run(self, cs, 0);
        t.close();
        t.out
    }
}

fn bias(n: usize) -> i32 { if n < 1240 { 107 } else if n < 33900 { 1131 } else { 32768 } }

/// The Type 2 charstring interpreter.
struct T2 { out: Vec<Vec<(f32, f32, bool)>>, cur: Vec<(f32, f32, bool)>, x: f32, y: f32, st: Vec<f32>, stems: usize, width_done: bool, done: bool }

impl T2 {
    fn close(&mut self) { if self.cur.len() > 1 { self.out.push(std::mem::take(&mut self.cur)); } else { self.cur.clear(); } }
    fn move_to(&mut self, dx: f32, dy: f32) { self.close(); self.x += dx; self.y += dy; self.cur.push((self.x, self.y, true)); }
    fn line_to(&mut self, dx: f32, dy: f32) { self.x += dx; self.y += dy; self.cur.push((self.x, self.y, true)); }
    fn curve(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32)) {
        let p0 = (self.x, self.y);
        let p1 = (p0.0 + a.0, p0.1 + a.1); let p2 = (p1.0 + b.0, p1.1 + b.1); let p3 = (p2.0 + c.0, p2.1 + c.1);
        let len = a.0.hypot(a.1) + b.0.hypot(b.1) + c.0.hypot(c.1);
        let n = ((len / 10.0).ceil() as usize).clamp(2, 32);
        for i in 1..=n {
            let t = i as f32 / n as f32; let u = 1.0 - t;
            let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.cur.push((w0 * p0.0 + w1 * p1.0 + w2 * p2.0 + w3 * p3.0, w0 * p0.1 + w1 * p1.1 + w2 * p2.1 + w3 * p3.1, true));
        }
        self.x = p3.0; self.y = p3.1;
    }
    /// Drop the width argument the first stack-clearing operator may carry.
    fn width(&mut self, even: bool, n: usize) {
        if !self.width_done { self.width_done = true; if (even && self.st.len() % 2 == 1) || (!even && self.st.len() > n) { self.st.remove(0); } }
    }
    fn run(&mut self, f: &Cff, (mut p, end): (usize, usize), depth: u32) {
        let b = BRAVURA;
        if depth > 10 { return; }
        while p < end && !self.done {
            let b0 = b[p];
            match b0 {
                28 => { self.st.push(i16::from_be_bytes([b[p + 1], b[p + 2]]) as f32); p += 3; continue; }
                32..=246 => { self.st.push(b0 as f32 - 139.0); p += 1; continue; }
                247..=250 => { self.st.push((b0 as f32 - 247.0) * 256.0 + b[p + 1] as f32 + 108.0); p += 2; continue; }
                251..=254 => { self.st.push(-(b0 as f32 - 251.0) * 256.0 - b[p + 1] as f32 - 108.0); p += 2; continue; }
                255 => { self.st.push(i32::from_be_bytes([b[p + 1], b[p + 2], b[p + 3], b[p + 4]]) as f32 / 65536.0); p += 5; continue; }
                _ => {}
            }
            p += 1;
            let s = std::mem::take(&mut self.st);
            self.st = s;
            match b0 {
                1 | 3 | 18 | 23 => { self.width(true, 0); self.stems += self.st.len() / 2; self.st.clear(); }
                19 | 20 => { self.width(true, 0); self.stems += self.st.len() / 2; self.st.clear(); p += self.stems.div_ceil(8); }
                21 => { self.width(false, 2); let (a, c) = (self.st[0], self.st[1]); self.move_to(a, c); self.st.clear(); }
                22 => { self.width(false, 1); let a = self.st[0]; self.move_to(a, 0.0); self.st.clear(); }
                4 => { self.width(false, 1); let a = self.st[0]; self.move_to(0.0, a); self.st.clear(); }
                5 => { let v = std::mem::take(&mut self.st); for c in v.chunks(2) { if c.len() == 2 { self.line_to(c[0], c[1]); } } }
                6 | 7 => {
                    let v = std::mem::take(&mut self.st); let mut h = b0 == 6;
                    for &d in &v { if h { self.line_to(d, 0.0) } else { self.line_to(0.0, d) } h = !h; }
                }
                8 => { let v = std::mem::take(&mut self.st); for c in v.chunks(6) { if c.len() == 6 { self.curve((c[0], c[1]), (c[2], c[3]), (c[4], c[5])); } } }
                24 => {
                    let v = std::mem::take(&mut self.st); let n = (v.len() - 2) / 6;
                    for c in v[..n * 6].chunks(6) { self.curve((c[0], c[1]), (c[2], c[3]), (c[4], c[5])); }
                    self.line_to(v[n * 6], v[n * 6 + 1]);
                }
                25 => {
                    let v = std::mem::take(&mut self.st); let n = (v.len() - 6) / 2;
                    for c in v[..n * 2].chunks(2) { self.line_to(c[0], c[1]); }
                    let c = &v[n * 2..]; self.curve((c[0], c[1]), (c[2], c[3]), (c[4], c[5]));
                }
                26 => {
                    let mut v = std::mem::take(&mut self.st); let mut dx = if v.len() % 4 == 1 { v.remove(0) } else { 0.0 };
                    for c in v.chunks(4) { if c.len() == 4 { self.curve((dx, c[0]), (c[1], c[2]), (0.0, c[3])); dx = 0.0; } }
                }
                27 => {
                    let mut v = std::mem::take(&mut self.st); let mut dy = if v.len() % 4 == 1 { v.remove(0) } else { 0.0 };
                    for c in v.chunks(4) { if c.len() == 4 { self.curve((c[0], dy), (c[1], c[2]), (c[3], 0.0)); dy = 0.0; } }
                }
                30 | 31 => {
                    let v = std::mem::take(&mut self.st); let mut h = b0 == 31; let mut i = 0;
                    while i + 4 <= v.len() {
                        let last = if i + 5 == v.len() { v[i + 4] } else { 0.0 };
                        if h { self.curve((v[i], 0.0), (v[i + 1], v[i + 2]), (last, v[i + 3])); }
                        else { self.curve((0.0, v[i]), (v[i + 1], v[i + 2]), (v[i + 3], last)); }
                        h = !h; i += 4;
                    }
                }
                10 | 29 => {
                    let Some(k) = self.st.pop() else { continue };
                    let subrs = if b0 == 10 { &f.lsubrs } else { &f.gsubrs };
                    let i = k as i32 + bias(subrs.len());
                    if let Some(&r) = subrs.get(i as usize) { self.run(f, r, depth + 1); }
                }
                11 => return,
                14 => { self.width(false, 0); self.st.clear(); self.close(); self.done = true; return; }
                12 => {
                    let op = b[p]; p += 1;
                    let v = std::mem::take(&mut self.st);
                    match op {
                        35 if v.len() >= 12 => { self.curve((v[0], v[1]), (v[2], v[3]), (v[4], v[5])); self.curve((v[6], v[7]), (v[8], v[9]), (v[10], v[11])); }
                        34 if v.len() >= 7 => { self.curve((v[0], 0.0), (v[1], v[2]), (v[3], 0.0)); self.curve((v[4], 0.0), (v[5], -v[2]), (v[6], 0.0)); }
                        36 if v.len() >= 9 => { self.curve((v[0], v[1]), (v[2], v[3]), (v[4], 0.0)); self.curve((v[5], 0.0), (v[6], v[7]), (v[8], -(v[1] + v[3] + v[7]))); }
                        37 if v.len() >= 11 => {
                            let (dx, dy) = (v[0] + v[2] + v[4] + v[6] + v[8], v[1] + v[3] + v[5] + v[7] + v[9]);
                            self.curve((v[0], v[1]), (v[2], v[3]), (v[4], v[5]));
                            if dx.abs() > dy.abs() { self.curve((v[6], v[7]), (v[8], v[9]), (v[10], -dy)); } else { self.curve((v[6], v[7]), (v[8], v[9]), (-dx, v[10])); }
                        }
                        _ => {}
                    }
                }
                _ => self.st.clear(),
            }
        }
    }
}

fn font() -> &'static Cff { static F: OnceLock<Cff> = OnceLock::new(); F.get_or_init(|| Cff::open(BRAVURA)) }

/// A glyph's advance in staff spaces.
pub fn advance(cp: u32) -> f32 { let f = font(); f.cmap.get(&cp).map_or(0.0, |&g| f.advance(g) / f.upem * 4.0) }

/// A glyph as a bitmap for `space` pixels a staff space (made once, then kept). Its origin: the pen on the glyph's
/// baseline (y down in the bitmap: `top` is its offset from the baseline).
pub fn bitmap(cp: u32, space: f32) -> Arc<Glyph> {
    type Made = HashMap<(u32, u32), Arc<Glyph>>;
    static MADE: Mutex<Option<Made>> = Mutex::new(None);
    let key = (cp, (space * 64.0).round() as u32);
    let mut m = MADE.lock().unwrap_or_else(|e| e.into_inner());
    let m = m.get_or_insert_with(HashMap::new);
    if let Some(g) = m.get(&key) { return g.clone(); }
    let f = font();
    let k = space * 4.0 / f.upem;
    let g = f.cmap.get(&cp).copied().unwrap_or(0);
    let glyph = Arc::new(render_contours(&f.outline(g), k, f.advance(g) * k));
    if m.len() > 4000 { m.clear(); }
    m.insert(key, glyph.clone());
    glyph
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_bravura() {
        assert!((advance(G_CLEF) - 2.684).abs() < 0.01, "{}", advance(G_CLEF));
        let g = bitmap(HEAD_BLACK, 20.0);
        // a black note head is 1.18 spaces wide and one space tall
        assert!((g.w as f32 - 23.6).abs() < 3.0 && (g.h as f32 - 20.0).abs() < 3.0, "{} × {}", g.w, g.h);
        let ink: u32 = g.data.iter().map(|&a| a as u32).sum();
        assert!(ink > 255 * 200, "filled: {ink}");
        for cp in [G_CLEF, F_CLEF, SHARP, FLAT, NATURAL, REST_QUARTER, REST_8TH + 1, FLAG_UP[0], BRACE, TIME_0 + 4] {
            assert!(bitmap(cp, 10.0).data.iter().any(|&a| a > 200), "glyph {cp:x} drawn");
        }
    }
}
