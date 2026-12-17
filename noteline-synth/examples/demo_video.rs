//! The README's demo video, made with no screen and no window: a scripted session of Xbox controller presses, each
//! frame drawn by the app's own renderer (1920×1080, 30 fps) and its sound by the built-in synth.
//! `cargo run --release -p noteline-synth --example demo_video` → target/video/frames.raw (piped to the encoder) and
//! target/video/audio.wav; `swift docs/make_video.swift` (run by this example) makes docs/demo.mp4 from them.
use noteline_core::{app::Area, canvas::{Align, Face}, model::{Song, BACH}, pad::Button, view, App, Canvas};
use noteline_synth::{params, Synth};
use std::io::Write;
use std::process::{Child, Command, Stdio};
use Button::*;

const FPS: usize = 30;
const RATE: usize = 48000;
const SUB: usize = 5;                       // app steps a frame (6.7 ms each)
const SCALE: f32 = 1.4;                     // 1280×720 drawn at 1792×1008, the captions in a strip under it
const VW: usize = 1920;
const VH: usize = 1080;

struct Video { app: App, synth: Synth, now: f64, enc: Child, clip: Option<Child>, audio: Vec<i16>, caption: String, keys: String, title: Option<(String, String)>, frames: usize }

impl Video {
    fn new(song: Song) -> Video {
        std::env::set_var("NOTELINE_LIBRARY", concat!(env!("CARGO_MANIFEST_DIR"), "/../target/test-songs/video"));
        let (w, h) = (VW, VH);
        let enc = Command::new("swift").args([concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/make_video.swift"), "frames",
            &w.to_string(), &h.to_string(), &FPS.to_string(), concat!(env!("CARGO_MANIFEST_DIR"), "/../target/video/video.mov")])
            .stdin(Stdio::piped()).spawn().expect("swift (the Xcode command line tools)");
        let mut v = Video { app: App::new(song.clone()), synth: Synth::new(RATE as f32), now: 1.0, enc, clip: None, audio: vec![], caption: String::new(),
            keys: String::new(), title: None, frames: 0 };
        v.song(song);
        v
    }
    fn song(&mut self, song: Song) {
        if self.app.player.playing { self.app.toggle_play(self.now); self.run(0.3); }
        let mut app = App::new(song);
        app.shell.sound_on = true;
        app.shell.sound_params = params; app.shell.sound_arts = noteline_synth::articulations; app.shell.shapes = noteline_synth::SHAPES;
        self.synth.share_meters(&app.shell.meters);
        app.go_to(Area::Pattern);
        self.app = app;
    }
    fn say(&mut self, caption: &str) { self.caption = caption.into(); }
    /// The buttons shown in the corner while they are pressed.
    fn shows(&mut self, keys: &str) { self.keys = keys.into(); }
    fn down(&mut self, b: Button) { self.app.pad_down(b, self.now); }
    fn up(&mut self, b: Button) { self.app.pad_up(b, self.now); }
    /// Tap `taps` one after another, `gap` seconds apart, while `holds` are held.
    fn press(&mut self, holds: &[Button], taps: &[Button], gap: f64, label: &str) {
        self.shows(label);
        for h in holds { self.down(*h); self.run(0.08); }
        for t in taps { self.down(*t); self.run(0.08); self.up(*t); self.run(gap); }
        for h in holds.iter().rev() { self.up(*h); self.run(0.05); }
        self.shows("");
    }
    /// `secs` of the session: the app, the player and the synth stepped together, a frame drawn every 1/30 s.
    fn run(&mut self, secs: f64) {
        let block = RATE / FPS / SUB;
        let (mut l, mut r) = (vec![0.0f32; block], vec![0.0f32; block]);
        let mut t = 0.0;
        while t < secs - 1e-9 {
            for _ in 0..SUB {
                self.now += 1.0 / (FPS * SUB) as f64;
                self.app.pad_tick(self.now);
                self.app.update(self.now);
                self.synth.follow(&self.app.song);
                let ev: Vec<(usize, [u8; 3])> = self.app.player.drain(self.now).iter().map(|e| (0, e.msg)).collect();
                self.synth.render_events(&mut l, &mut r, &ev);
                for i in 0..block { for s in [l[i], r[i]] { self.audio.push((s.clamp(-1.0, 1.0) * 32767.0) as i16); } }
            }
            self.frame();
            t += 1.0 / FPS as f64;
        }
    }
    fn frame(&mut self) {
        self.app.frame_due(self.now, 0.0);
        let mut out = vec![0u32; VW * VH];
        let mut snap = None;
        if let Some((big, small)) = &self.title {
            let (tw, th) = (view::W / 2, view::H / 2);   // drawn at 3x: twice the size of the app's words
            let mut c = Canvas::new(tw, th, 3.0);
            c.text(big, tw as f32 / 2.0, th as f32 / 2.0 - 12.0, Face::B20, 0xffffff, Align::Center);
            c.text(small, tw as f32 / 2.0, th as f32 / 2.0 + 14.0, Face::R12, 0x4ad8e0, Align::Center);
            out.copy_from_slice(&c.buf[..VW * VH]);
            snap = Some(c);
        } else {
            let mut c = Canvas::new(view::W, view::H, SCALE);
            view::draw(&mut c, &self.app, self.now);
            let x0 = (VW - c.w) / 2;
            for y in 0..c.h { out[y * VW + x0..y * VW + x0 + c.w].copy_from_slice(&c.buf[y * c.w..(y + 1) * c.w]); }
            // the strip under it: what is happening, and the buttons held
            let band_h = (VH - c.h) as f32 / 1.5;
            let mut b = Canvas::new(view::W, band_h as usize, 1.5);
            b.rect(0.0, 0.0, view::W as f32, band_h, 0x0b1a1d);
            b.text(&self.caption, 24.0, band_h / 2.0 + 6.0, Face::R14, 0xe8e8e8, Align::Left);
            if !self.keys.is_empty() {
                let kw = self.keys.chars().count() as f32 * 10.5 + 28.0;
                b.rect(view::W as f32 - kw - 16.0, band_h / 2.0 - 15.0, kw, 30.0, 0x4ad8e0);
                b.text(&self.keys, view::W as f32 - kw / 2.0 - 16.0, band_h / 2.0 + 6.0, Face::B17, 0x000000, Align::Center);
            }
            let y0 = c.h;
            for y in 0..b.h.min(VH - y0) { out[(y0 + y) * VW..(y0 + y) * VW + b.w.min(VW)].copy_from_slice(&b.buf[y * b.w..y * b.w + b.w.min(VW)]); }
        }
        let mut bytes = Vec::with_capacity(out.len() * 4);
        for p in &out { bytes.extend([*p as u8, (*p >> 8) as u8, (*p >> 16) as u8, 255]); }   // BGRA
        self.enc.stdin.as_mut().unwrap().write_all(&bytes).expect("the encoder");
        if let Some(clip) = self.clip.as_mut().filter(|_| self.frames % 3 == 0) {   // the README's clip: half size, 10 fps
            let (cw, ch) = (VW / 2, VH / 2);
            let mut half = Vec::with_capacity(cw * ch * 4);
            for y in 0..ch { for x in 0..cw {
                let px = |dx: usize, dy: usize| out[(2 * y + dy) * VW + 2 * x + dx];
                let ps = [px(0, 0), px(1, 0), px(0, 1), px(1, 1)];
                for sh in [0, 8, 16] { half.push((ps.iter().map(|p| (p >> sh) & 255).sum::<u32>() / 4) as u8); }
                half.push(255);
            } }
            clip.stdin.as_mut().unwrap().write_all(&half).expect("the clip encoder");
        }
        if self.frames % (FPS * 2) == 0 && std::env::var_os("SNAPS").is_some() {   // SNAPS=1: a still every 2 s, to check the script
            let _ = snap; let mut c = Canvas::new(view::W, view::H, 1.5);
            let n = c.buf.len(); c.buf.copy_from_slice(&out[..n]);
            let p = format!(concat!(env!("CARGO_MANIFEST_DIR"), "/../target/video/snap_{:03}.png"), self.frames / FPS);
            std::fs::write(&p, c.to_png()).unwrap();
            let _ = Command::new("sips").args(["-Z", "960", &p, "--out", &p]).output();
        }
        self.frames += 1;
    }

    fn finish(mut self) {
        drop(self.enc.stdin.take());
        assert!(self.enc.wait().expect("the encoder").success(), "the video encoder failed");
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../target/video");
        let wav = format!("{dir}/audio.wav");
        let data: Vec<u8> = self.audio.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut f = Vec::new();
        f.extend(b"RIFF"); f.extend((36 + data.len() as u32).to_le_bytes()); f.extend(b"WAVEfmt ");
        f.extend(16u32.to_le_bytes()); f.extend(1u16.to_le_bytes()); f.extend(2u16.to_le_bytes());
        f.extend((RATE as u32).to_le_bytes()); f.extend((RATE as u32 * 4).to_le_bytes()); f.extend(4u16.to_le_bytes()); f.extend(16u16.to_le_bytes());
        f.extend(b"data"); f.extend((data.len() as u32).to_le_bytes()); f.extend(data);
        std::fs::write(&wav, f).unwrap();
        let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/demo.mp4");
        let ok = Command::new("swift").args([concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/make_video.swift"), "mux",
            &format!("{dir}/video.mov"), &wav, out]).status().is_ok_and(|s| s.success());
        assert!(ok, "the mux failed");
        println!("{} frames ({:.1} s) → docs/demo.mp4", self.frames, self.frames as f64 / FPS as f64);
    }
}

/// A fresh song to write in: a bass on keys, and an empty melody column on the electric piano.
fn blank() -> Song {
    let rows = (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ");
    let text = format!("tracker 1\ntk 63000\nbpm 96\nloop -\nseq 0\ntrack 0 0 0 sound bass\ntrack 0 0 1 sound keys\nset 1 keys.preset 1\n\
        pattern\nvoice\nrows {rows}\nnote 0 36 90 12.5 0\nnote 4 36 70 6.25 0\nnote 8 41 90 12.5 0\nnote 12 43 80 12.5 0\nvoice\nrows {rows}\n");
    Song::from_text(&text).expect("the blank song")
}

fn bach(name: &str) -> Song { Song::from_text(BACH.iter().find(|(n, _)| n.starts_with(name)).unwrap().1).unwrap() }

fn main() {
    std::fs::create_dir_all(concat!(env!("CARGO_MANIFEST_DIR"), "/../target/video")).unwrap();
    let mut v = Video::new(bach("Invention 04"));
    // 1. title
    v.title = Some(("NOTELINE".into(), "a music tracker played with an Xbox controller · no mouse".into()));
    v.run(2.5);
    v.title = None;
    // 2. Bach, the score shown and hidden
    v.say("Bach's Invention 4, one of the 59 Bach pieces it comes with. Menu plays");
    v.press(&[], &[Menu], 0.1, "MENU");
    v.run(2.5);
    v.say("R3: the score, drawn as it plays");
    v.press(&[], &[R3], 0.1, "R3");
    v.run(7.0);
    v.say("R3 again: the score away, the columns of scale degrees full size");
    v.press(&[], &[R3], 0.1, "R3");
    v.run(4.0);
    v.say("And back");
    v.press(&[], &[R3], 0.1, "R3");
    v.run(3.0);
    // 3. one bar written live
    v.song(blank());
    v.clip_start();
    v.say("A bar from nothing: hold A, the left stick and the bumpers type degrees 1 to 7");
    v.press(&[], &[Right], 0.3, "D-PAD →");
    v.press(&[], &[Up; 12], 0.03, "D-PAD ↑");
    for (k, label) in [(LDown, "A + L-STICK ↓  1"), (LRight, "A + L-STICK →  3"), (LB, "A + LB  5"), (LRight, "A + L-STICK →  3"),
                       (LLeft, "A + L-STICK ←  2"), (LUp, "A + L-STICK ↑  4"), (RB, "A + RB  6"), (LB, "A + LB  5")] {
        v.shows(label);
        v.down(A); v.run(0.1); v.down(k); v.run(0.15); v.up(k); v.run(0.05); v.up(A); v.run(0.15);
        v.press(&[], &[Down, Down], 0.08, "D-PAD ↓ ↓");
    }
    v.say("Menu: hear it");
    v.press(&[], &[Up; 16], 0.03, "D-PAD ↑");
    v.press(&[], &[Menu], 0.1, "MENU");
    v.run(4.5);
    v.say("Hold RB + B and push the D-pad: a beat divided into 3, 5, 7…");
    v.press(&[], &[Menu], 0.1, "MENU");
    v.press(&[], &[Down, Down, Down, Down], 0.08, "D-PAD ↓");
    v.shows("RB + B, D-PAD ↑ →");
    v.down(RB); v.run(0.1); v.down(B); v.run(0.6);
    for d in [Up, Right] { v.down(d); v.run(0.1); v.up(d); v.run(0.9); }
    v.up(B); v.run(0.1); v.up(RB); v.run(0.4);
    v.shows("");
    v.press(&[], &[Menu], 0.1, "MENU");
    v.run(3.0);
    v.clip_end();
    // 4. the whole demo song, then its drum grid
    v.song(Song::drum_demo());
    v.say("A whole song: the drum and band demo");
    v.press(&[], &[Menu], 0.1, "MENU");
    v.run(4.0);
    v.say("RB steps through the views, to the drum grid: twelve drums over six bars");
    v.press(&[], &[RB, RB, RB, RB], 0.35, "RB");
    v.run(4.5);
    // 5. around the other pages, the song playing on
    for (holds, taps, label, cap, secs) in [
        (&[LB][..], &[Up][..], "LB + D-PAD ↑", "LB + D-pad: the pages. Up: the sounds, every setting drawn live", 4.0),
        (&[LB][..], &[Down][..], "LB + D-PAD ↓", "Back to the pattern", 1.5),
        (&[LB][..], &[Right][..], "LB + D-PAD →", "The tracks: each column's channel, key, sound", 3.0),
        (&[LB][..], &[Down][..], "LB + D-PAD ↓", "The mixer, its meters moving", 3.5),
        (&[View][..], &[][..], "VIEW", "View: the help, a drawing of every button", 3.5),
    ] {
        v.say(cap);
        if taps.is_empty() { v.press(&[], holds, 0.1, label); } else { v.press(holds, taps, 0.2, label); }
        v.run(secs);
    }
    // 6. end
    v.title = Some(("NOTELINE".into(), "free · macOS app + VST3 · github.com/gn5/noteline".into()));
    v.run(3.5);
    v.finish();
}

impl Video {
    /// From here the frames also go into docs/clip.gif (until `clip_end`).
    fn clip_start(&mut self) {
        self.clip = Some(Command::new("swift").args([concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/make_video.swift"), "gif",
            &(VW / 2).to_string(), &(VH / 2).to_string(), "10", concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/clip.gif")])
            .stdin(Stdio::piped()).spawn().expect("swift"));
    }
    fn clip_end(&mut self) {
        if let Some(mut c) = self.clip.take() { drop(c.stdin.take()); assert!(c.wait().unwrap().success(), "the clip encoder failed"); }
    }
}
