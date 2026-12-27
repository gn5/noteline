//! The "pad still" / "pad slow" presets (2026-12-16): chords to improvise over for minutes. A Dm9 held on each: it stays at one
//! level, dark, and the still ones stay still. `--example pad_check` prints the numbers.
use noteline_core::model::{Song, SOUNDS};
use noteline_core::sound::Fmt;
use noteline_synth::{multi::bank, params, Synth};

#[path = "../../noteline-core/tests/scratch/mod.rs"]
mod scratch;

const SR: f32 = 48000.0;
const CHORD: [u8; 5] = [38, 45, 53, 60, 64];

fn song(sound: &str, preset: usize) -> Song {
    let mut s = Song::demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.bpm = 92.0 as _;
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
    s.tracks[0].ch = 0;
    s.sound_set.clear();
    s.sound_set.insert((0, format!("{sound}.preset")), preset as f32);
    s
}
/// (preset, name, tab) of a sound's pads.
fn pads(sound: &str) -> Vec<(usize, &'static str, &'static str)> {
    let q = params(sound, 0)[0];
    let Fmt::Pick(names) = q.fmt else { panic!("{sound} has no presets") };
    names.iter().enumerate().filter(|(p, _)| q.sub[*p].starts_with("pad ")).map(|(p, n)| (p, *n, q.sub[p])).collect()
}
fn db(x: f32) -> f32 { 20.0 * x.max(1e-9).log10() }

struct Held { level: f32, over_2k: f32, over_5k: f32, moves: f32, fast: f32 }
/// The chord held for `secs`, from its fourth second on.
fn hold(song: &Song, secs: f32) -> Held {
    let mut s = Synth::new(SR);
    s.follow(song);
    for n in CHORD { s.midi([0x90, n, 95]); }
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    s.render(&mut l, &mut r);
    let from = (4.0 * SR) as usize;
    // what is above `hz` (two one-pole filters), in quarter-second windows
    let band = |hz: f32| -> Vec<f32> {
        let k = 1.0 - (-std::f32::consts::TAU * hz / SR).exp();
        let mut a = [[0.0f32; 2]; 2];
        let sq: Vec<f32> = (0..n).map(|i| {
            [l[i], r[i]].iter().zip(&mut a).map(|(x, a)| { let mut y = *x; for a in a { *a += (y - *a) * k; y -= *a; } y * y }).sum()
        }).collect();
        sq[from..].chunks((SR / 4.0) as usize).map(|c| c.iter().sum::<f32>() / (2 * c.len()) as f32).collect()
    };
    let mean = |v: Vec<f32>| 10.0 * (v.iter().sum::<f32>() / v.len() as f32).max(1e-18).log10();
    let lv: Vec<f32> = band(1.0).iter().map(|x| db(x.sqrt())).collect();
    let level = mean(band(1.0));
    Held { level, over_2k: mean(band(2000.0)) - level, over_5k: mean(band(5000.0)) - level,
        moves: lv.iter().fold(-200.0f32, |m, v| m.max(*v)) - lv.iter().fold(200.0f32, |m, v| m.min(*v)),
        fast: lv.windows(3).map(|w| (w[2] - w[0]).abs()).fold(0.0, f32::max) }
}

#[test]
fn every_sound_has_pads_that_hold() {
    let mut list = vec![];
    // (the wind sound plays one line, held by the breath: no chords to hold)
    for sound in SOUNDS.iter().skip(1).filter(|s| !["drums", "wind"].contains(s)) {
        let p = pads(sound);
        for tab in ["pad still", "pad slow"] { assert!(p.iter().any(|x| x.2 == tab), "{sound}: nothing under {tab}"); }
        if *sound != "multi" { list.extend(p.into_iter().map(|x| (*sound, x))); }
    }
    params(list[0].0, 0);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let bad = std::sync::Mutex::new(vec![]);
    std::thread::scope(|t| for _ in 0..4 {
        t.spawn(|| while let Some((sound, (p, name, tab))) = list.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let h = hold(&song(sound, *p), 12.0);
            let (moves, fast) = if *tab == "pad still" { (3.0, 2.0) } else { (5.0, 3.0) };
            if (h.level + 19.0).abs() > 2.0 || h.over_2k > -22.0 || h.over_5k > -36.0 || h.moves > moves || h.fast > fast {
                bad.lock().unwrap().push(format!("{sound} {name}: level {:.1}, over 2k {:.1}, over 5k {:.1}, moves {:.1}, fast {:.1}", h.level, h.over_2k, h.over_5k, h.moves, h.fast));
            }
        });
    });
    let bad = bad.into_inner().unwrap();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The multi sound's: a sample that ends after three seconds, and says nothing of looping, is held all the same.
#[test]
fn the_multi_sounds_pads_hold_a_sample_that_ends() {
    let root = scratch::scratch("pads");
    let dir = root.join("Multisamples/Short/Short");
    std::fs::create_dir_all(&dir).unwrap();
    let x: Vec<f32> = (0..(3.0 * SR) as usize).map(|i| { let t = i as f32 / SR; (1..4).map(|k| (std::f32::consts::TAU * 220.0 * k as f32 * t).sin() / k as f32).sum::<f32>() * 0.15 }).collect();
    std::fs::write(dir.join("a.wav"), noteline_synth::wav(&x, &x, SR as u32)).unwrap();
    std::fs::write(dir.join("Short.elmulti"), "version = 0\nname = 'Short'\n\n[[key-zones]]\npitch = 0\nkey-center = 57.0\n\n[[key-zones.velocity-layers]]\nvelocity = 0.0\n\n[[key-zones.velocity-layers.sample-slots]]\nsample = 'a.wav'\nloop-mode = 'Off'\n").unwrap();
    bank::set_root(root.join("Multisamples"));
    let rel = "Short/Short/Short.elmulti";
    bank::load_now(rel).unwrap();
    let played = |p: usize| { let mut s = song("multi", p); s.multis.insert(0, rel.to_string()); hold(&s, 16.0) };
    assert!(played(0).moves > 60.0, "the plain preset lets it end");
    for (p, name, _) in pads("multi") {
        let h = played(p);
        assert!(h.level > -35.0 && h.moves < 6.0, "{name}: level {:.1}, moves {:.1}", h.level, h.moves);
    }
}
