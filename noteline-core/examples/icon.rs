//! The app's icon, drawn in code (like the screenshots: change it here, not by hand). Writes
//! `noteline-standalone/Noteline.icns` (the app bundle's icon: Dock, Spotlight, Finder, ⌘Tab) (full square: macOS rounds it),
//! `noteline-standalone/NotelineDock.png` (the running app's Dock tile, set by the app itself), `docs/icon.png` (the README)
//! and `docs/social.png` (GitHub's social preview, 1280×640: Settings → Social preview takes it by hand).
//!
//! `cargo run --release -p noteline-core --example icon` (macOS: `sips` compresses the PNGs, `iconutil` makes the .icns).
//!
//! The picture is the tracker's own screen made bold: three note columns (velocity square, then the length bar down
//! from it) in the first channel colours, the beat dots on the left, the cyan playhead gliding across, on a dark
//! squircle.

use std::path::Path;
use std::process::Command;
use noteline_core::canvas::{Align, Face};
use noteline_core::view::col;
use noteline_core::Canvas;

type Rgba = [f32; 4];

fn rgb(c: u32) -> [f32; 3] { [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0] }
fn over(dst: Rgba, c: [f32; 3], a: f32) -> Rgba {
    let oa = a + dst[3] * (1.0 - a);
    if oa <= 0.0 { return [0.0; 4]; }
    let m = |i: usize| (c[i] * a + dst[i] * dst[3] * (1.0 - a)) / oa;
    [m(0), m(1), m(2), oa]
}
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }

/// Signed distance to a rounded box (centre, half size, corner radius): < 0 inside.
fn rbox(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let (qx, qy) = ((x - cx).abs() - hw + r, (y - cy).abs() - hh + r);
    (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - r
}
/// The macOS icon shape: a superellipse (n = 5) 824 wide in the 1024 grid.
fn squircle(x: f32, y: f32) -> bool {
    let (u, v) = (((x - 512.0) / 412.0).abs(), ((y - 512.0) / 412.0).abs());
    u.powi(5) + v.powi(5) <= 1.0
}

/// A note: its velocity square (4×4 cells, `lit` of them by the Bayer order the screen uses) at (x, y), its length bar
/// down to `end`.
struct Note { x: f32, y: f32, end: f32, c: u32, lit: usize }
const HEAD: f32 = 124.0;
const BAYER: [usize; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

fn notes() -> Vec<Note> {
    let (b, p, g) = (col::TRACK[0], col::TRACK[1], col::TRACK[2]);
    vec![
        Note { x: 300.0, y: 236.0, end: 520.0, c: b, lit: 16 },
        Note { x: 300.0, y: 590.0, end: 790.0, c: b, lit: 12 },
        Note { x: 478.0, y: 372.0, end: 720.0, c: p, lit: 16 },
        Note { x: 656.0, y: 236.0, end: 400.0, c: g, lit: 10 },
        Note { x: 656.0, y: 470.0, end: 790.0, c: g, lit: 16 },
    ]
}
const PLAY_Y: f32 = 430.0;

/// The icon's colour at a point of the 1024 grid (`detail`: the velocity cells and beat dots, off at the smallest sizes,
/// where they would only blur).
fn paint(x: f32, y: f32, detail: bool, full: bool) -> Rgba {
    if !full && !squircle(x, y) { return [0.0; 4]; }
    // the background: near black, a touch lighter at the top
    let t = ((y - 100.0) / 824.0).clamp(0.0, 1.0);
    let mut px: Rgba = { let c = mix(rgb(0x23232c), rgb(0x0b0b0f), t); [c[0], c[1], c[2], 1.0] };
    let aa = |d: f32| (0.5 - d).clamp(0.0, 1.0);          // coverage of a shape by its distance (in grid units: sampled finely)
    // the beat dots on the left: beat 1 bright, then dimmer
    if detail {
        for (i, (c, r)) in [(col::BEAT1, 22.0), (col::BEAT2, 14.0), (col::BEAT3, 17.0), (col::BEAT2, 14.0)].iter().enumerate() {
            let cy = 236.0 + i as f32 * 140.0;
            px = over(px, rgb(*c), aa((x - 196.0).hypot(y - cy) - r));
        }
    }
    // the playhead's glow, under the notes
    let d = (y - PLAY_Y).abs();
    if (150.0..=880.0).contains(&x) { px = over(px, rgb(col::CYAN), 0.28 * (-(d / 46.0).powi(2)).exp()); }
    for n in notes() {
        // the length bar: down from the square, dimmed, rounded at its end
        let bar = rbox(x, y, n.x, (n.y + n.end) / 2.0, 15.0, (n.end - n.y) / 2.0, 15.0);
        px = over(px, mix(rgb(n.c), rgb(0x0b0b0f), 0.45), aa(bar));
        // the velocity square: lit cells in the colour, the rest dark (one solid square when small)
        let (x0, y0) = (n.x - HEAD / 2.0, n.y - HEAD / 2.0);
        if !detail {
            px = over(px, rgb(n.c), aa(rbox(x, y, n.x, n.y, HEAD / 2.0, HEAD / 2.0, 16.0)));
            continue;
        }
        let cell = HEAD / 4.0;
        let (i, j) = (((x - x0) / cell).floor(), ((y - y0) / cell).floor());
        if (0.0..4.0).contains(&i) && (0.0..4.0).contains(&j) {
            let k = (j as usize) * 4 + i as usize;
            let c = if BAYER[k] < n.lit { rgb(n.c) } else { rgb(0x2c2c34) };
            let (cx, cy) = (x0 + (i + 0.5) * cell, y0 + (j + 0.5) * cell);
            px = over(px, c, aa(rbox(x, y, cx, cy, cell / 2.0 - 3.5, cell / 2.0 - 3.5, 5.0)));
        }
    }
    // the playhead itself, over everything
    px = over(px, rgb(0x6fe8e8), aa(rbox(x, y, 515.0, PLAY_Y, 365.0, 6.0, 6.0)));
    px
}

/// The icon at `size` px: 4×4 samples a pixel. `full`: the squircle's inside fills the whole square, no corners (the
/// app icon: macOS 26 on rounds the corners itself, and puts artwork with its own shape on a grey plate).
fn render(size: usize, full: bool) -> Vec<Rgba> {
    let k = 1024.0 / size as f32;
    let detail = size >= 64;
    let mut out = vec![[0.0f32; 4]; size * size];
    for py in 0..size { for px in 0..size {
        let mut acc = [0.0f32; 4];
        for sy in 0..4 { for sx in 0..4 {
            let (x, y) = ((px as f32 + (sx as f32 + 0.5) / 4.0) * k, (py as f32 + (sy as f32 + 0.5) / 4.0) * k);
            let c = if full { paint(100.0 + x * 824.0 / 1024.0, 100.0 + y * 824.0 / 1024.0, detail, true) } else { paint(x, y, detail, false) };
            for i in 0..3 { acc[i] += c[i] * c[3]; }
            acc[3] += c[3];
        } }
        let a = acc[3] / 16.0;
        out[py * size + px] = if a > 0.0 { [acc[0] / acc[3], acc[1] / acc[3], acc[2] / acc[3], a] } else { [0.0; 4] };
    } }
    out
}

/// An RGBA PNG, stored (no compression: `sips` compresses it afterwards).
fn png(w: usize, h: usize, px: &[Rgba]) -> Vec<u8> {
    fn crc32(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data { c ^= b as u32; for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; } }
        !c
    }
    fn chunk(out: &mut Vec<u8>, ty: &[u8], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes()); let mut c = ty.to_vec(); c.extend(data);
        out.extend(&c); out.extend(crc32(&c).to_be_bytes());
    }
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut raw = Vec::with_capacity(h * (w * 4 + 1));
    for y in 0..h { raw.push(0); for p in &px[y * w..(y + 1) * w] { raw.extend([q(p[0]), q(p[1]), q(p[2]), q(p[3])]); } }
    let mut z = vec![0x78, 0x01];
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw { a = (a + x as u32) % 65521; b = (b + a) % 65521; }
    for (i, block) in raw.chunks(65535).enumerate() {
        z.push(((i + 1) * 65535 >= raw.len()) as u8);
        z.extend((block.len() as u16).to_le_bytes()); z.extend((!(block.len() as u16)).to_le_bytes());
        z.extend(block);
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = vec![]; ihdr.extend((w as u32).to_be_bytes()); ihdr.extend((h as u32).to_be_bytes()); ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr); chunk(&mut out, b"IDAT", &z); chunk(&mut out, b"IEND", &[]);
    out
}

/// Write a PNG and let `sips` compress it.
fn write(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap();
    let ok = Command::new("sips").args(["-s", "format", "png"]).arg(path).arg("--out").arg(path).output().is_ok_and(|o| o.status.success());
    if !ok { eprintln!("(sips not found: {} left uncompressed)", path.display()); }
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    // the iconset: each size at 1x and 2x
    let set = root.join("target/icon/Noteline.iconset");
    std::fs::create_dir_all(&set).unwrap();
    for s in [16usize, 32, 128, 256, 512] {
        for (scale, name) in [(1, format!("icon_{s}x{s}.png")), (2, format!("icon_{s}x{s}@2x.png"))] {
            let n = s * scale;
            write(&set.join(name), &png(n, n, &render(n, true)));
        }
    }
    let icns = root.join("noteline-standalone/Noteline.icns");
    let ok = Command::new("iconutil").args(["-c", "icns"]).arg(&set).arg("-o").arg(&icns).status().is_ok_and(|s| s.success());
    println!("{}", if ok { format!("wrote {}", icns.display()) } else { "iconutil failed (macOS only): the .icns was not made".into() });
    // the running app hands this to the Dock itself (noteline-mac `run_app`): the squircle with its margins, as macOS draws it
    write(&root.join("noteline-standalone/NotelineDock.png"), &png(512, 512, &render(512, false)));
    // the README's
    write(&root.join("docs/icon.png"), &png(256, 256, &render(256, false)));
    // GitHub's social preview: the icon on the left, the name and what it is beside it, on the screen's black
    let mut c = Canvas::new(512, 256, 2.5);
    c.clear(0x0b0b0f);
    c.text("Noteline", 232.0, 108.0, Face::B20, col::TEXT, Align::Left);
    c.text("scale degrees · real time · no mouse", 233.0, 138.0, Face::R12, col::DIM, Align::Left);
    c.text("Mac app + VST3 · MIDI · own sounds", 233.0, 158.0, Face::R12, col::DIM, Align::Left);
    let (n, x0, y0) = (400usize, 110usize, 120usize);
    for (i, p) in render(n, false).iter().enumerate() {
        let (x, y) = (x0 + i % n, y0 + i / n);
        let d = rgb(c.buf[y * c.w + x]);
        let m = mix(d, [p[0], p[1], p[2]], p[3]);
        c.buf[y * c.w + x] = ((m[0] * 255.0).round() as u32) << 16 | ((m[1] * 255.0).round() as u32) << 8 | (m[2] * 255.0).round() as u32;
    }
    let social = root.join("docs/social.png");
    std::fs::write(&social, c.to_png()).unwrap();
    write(&social, &std::fs::read(&social).unwrap());
    println!("wrote docs/icon.png, docs/social.png");
}
