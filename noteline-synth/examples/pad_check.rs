//! Pads to improvise over, in numbers: each one holds a Dm9 (D2 A2 F3 C4 E4) for 24 seconds, as a looped chord with HOLD on does.
//!
//!     cargo run --release -p noteline-synth --example pad_check                 the "pad still" / "pad slow" presets of every sound
//!     SOUND=synth PRESET="warm pad" cargo run …                                one preset (any), or all of one sound
//!     MULTI="<path under Multisamples>;…" cargo run …                          multisamples, through the multi sound's first preset
//!
//! Printed: the level held (dBFS, seconds 4 to 24), HIGH: what is above 2 kHz and above 5 kHz (dB under the whole), MOVES: how far
//! the level wanders (dB, quarter-second windows), FAST: the most it changes within half a second, and TONE: how far the part above
//! 800 Hz wanders. `WAV=1` writes target/frames/pads_<sound>.wav: each chord, then three more from a ii-V-I.
use noteline_core::model::{Song, SOUNDS};
use noteline_core::sound::Fmt;
use noteline_synth::{params, Synth};

const SR: f32 = 48000.0;
const CHORDS: [[u8; 5]; 4] = [[38, 45, 53, 60, 64], [43, 47, 53, 57, 64], [36, 47, 52, 55, 62], [45, 48, 55, 59, 64]];

struct Hp { a: [f32; 2], k: f32 }
impl Hp {
    fn new(hz: f32) -> Hp { Hp { a: [0.0; 2], k: 1.0 - (-std::f32::consts::TAU * hz / SR).exp() } }
    fn run(&mut self, x: f32) -> f32 { let mut y = x; for a in &mut self.a { *a += (y - *a) * self.k; y -= *a; } y }
}
fn db(x: f32) -> f32 { 20.0 * x.max(1e-9).log10() }
fn wander(x: &[f32]) -> f32 { x.iter().fold(-200.0f32, |m, v| m.max(*v)) - x.iter().fold(200.0f32, |m, v| m.min(*v)) }

fn main() {
    let var = |k: &str| std::env::var(k).ok();
    let (only, pick) = (var("SOUND"), var("PRESET"));
    // CHORD="43 47 53 57 64": that one in place of the Dm9; SET="vowel=20 bright=-40": settings on top of the preset
    let first: Vec<u8> = var("CHORD").map(|s| s.split_whitespace().filter_map(|n| n.parse().ok()).collect()).unwrap_or_else(|| CHORDS[0].to_vec());
    let over: Vec<(String, f32)> = var("SET").map(|s| s.split_whitespace().filter_map(|k| { let (a, b) = k.split_once('=')?; Some((a.to_string(), b.parse().ok()?)) }).collect()).unwrap_or_default();
    let multis: Vec<String> = var("MULTI").map(|s| s.split(';').map(str::to_string).collect()).unwrap_or_default();
    if !multis.is_empty() {
        let root = std::path::PathBuf::from(var("MULTIS").unwrap_or_else(|| format!("{}/Documents/Noteline/{}", var("HOME").unwrap_or_default(), noteline_core::multis::DIR)));
        noteline_synth::multi::bank::set_root(root);
    }
    println!("{:<32} {:>6} {:>6} | {:>6} {:>6} | {:>5} {:>5} {:>5}", "", "held", "peak", ">2k", ">5k", "moves", "fast", "tone");
    for (idx, sound) in SOUNDS.iter().enumerate() {
        if idx == 0 || *sound == "drums" || only.as_ref().is_some_and(|o| o != sound) || (!multis.is_empty() && *sound != "multi") { continue; }
        let Some(q) = params(sound, 0).first().copied() else { continue };
        let Fmt::Pick(names) = q.fmt else { continue };
        let (mut wl, mut wr) = (vec![], vec![]);
        for (p, name) in names.iter().enumerate() {
            let pad = q.sub.get(p).is_some_and(|s| s.starts_with("pad "));
            if match &pick { Some(w) => w != name, None => only.is_none() && !pad && multis.is_empty() || (!multis.is_empty() && p > 0) } { continue; }
            for m in if *sound == "multi" { multis.iter().map(Some).collect::<Vec<_>>() } else { vec![None] } {
                let mut song = Song::demo();
                song.bpm = 92.0 as _;
                for t in &mut song.tracks { t.sound = 0; }
                song.tracks[0].sound = idx as u8; song.tracks[0].ch = 0;
                song.sound_set.clear();
                if p > 0 { song.sound_set.insert((0, format!("{sound}.preset")), p as f32); }
                for (k, v) in &over { song.sound_set.insert((0, format!("{sound}.{k}")), *v); }
                if let Some(m) = m {
                    if let Err(e) = noteline_synth::multi::bank::load_now(m) { println!("{m}: {e}"); continue; }
                    song.multis.insert(0, m.clone());
                }
                let mut s = Synth::new(SR);
                s.follow(&song);
                let (mut l, mut r) = (vec![], vec![]);
                let mut play = |s: &mut Synth, secs: f32| {
                    let n = (secs * SR) as usize;
                    let (mut a, mut b) = (vec![0.0; n], vec![0.0; n]);
                    s.render(&mut a, &mut b);
                    l.extend(a); r.extend(b);
                };
                for (i, c) in std::iter::once(first.as_slice()).chain(CHORDS[1..].iter().map(|c| c.as_slice())).enumerate() {
                    for n in c { s.midi([0x90, *n, 95]); }
                    play(&mut s, if i == 0 { 24.0 } else { 5.0 });
                    for n in c { s.midi([0x80, *n, 0]); }
                    if var("WAV").is_none() { break; }
                }
                play(&mut s, 3.0);
                let (from, to) = ((4.0 * SR) as usize, (24.0 * SR) as usize);
                let win = (SR / 4.0) as usize;
                // each band's level in quarter-second windows
                let band = |hz: f32| -> Vec<f32> {
                    let (mut a, mut b) = (Hp::new(hz), Hp::new(hz));
                    let sq: Vec<f32> = (0..to).map(|i| { let (x, y) = (a.run(l[i]), b.run(r[i])); x * x + y * y }).collect();
                    sq[from..to].chunks(win).map(|c| (c.iter().sum::<f32>() / (2 * c.len()) as f32).sqrt()).collect()
                };
                let mean = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
                let (all, b800, b2, b5) = (band(1.0), band(800.0), band(2000.0), band(5000.0));
                let lv: Vec<f32> = all.iter().map(|x| db(*x)).collect();
                let tone: Vec<f32> = b800.iter().map(|x| db(*x)).collect();
                let fast = lv.windows(3).map(|w| (w[2] - w[0]).abs()).fold(0.0, f32::max);
                let held = db(mean(&all));
                let peak = db(l.iter().chain(&r).fold(0.0f32, |m, x| m.max(x.abs())));
                println!("{:<32} {held:>6.1} {peak:>6.1} | {:>6.1} {:>6.1} | {:>5.1} {fast:>5.1} {:>5.1}{}", match m { Some(m) => m.rsplit('/').next().unwrap().chars().take(31).collect(), None => format!("{sound} {name}") },
                    db(mean(&b2)) - held, db(mean(&b5)) - held, wander(&lv), wander(&tone), if peak > -0.5 { "  ! clips" } else if held < -50.0 { "  ! silent" } else { "" });
                wl.extend(l); wr.extend(r);
            }
        }
        if var("WAV").is_some() && !wl.is_empty() {
            std::fs::create_dir_all("target/frames").unwrap();
            let path = format!("target/frames/pads_{sound}.wav");
            std::fs::write(&path, noteline_synth::wav(&wl, &wr, SR as u32)).unwrap();
            println!("wrote {path}");
        }
    }
}
