//! Bug hunt 13 (2026-12-28): a multisample playing in the browser and on SOUNDS is drawn as it moves.

use std::path::PathBuf;
use noteline_core::app::Area;
use noteline_core::model::{Song, SOUNDS};
use noteline_core::App;
use noteline_synth::Synth;

const SR: u32 = 48000;

fn hz(n: f32) -> f32 { 440.0 * 2f32.powf((n - 69.0) / 12.0) }

/// A sine at `freq` (soft: half as loud), `secs` long, as a stereo WAV.
fn sine(freq: f32, amp: f32, secs: f32) -> Vec<u8> {
    let n = (secs * SR as f32) as usize;
    let l: Vec<f32> = (0..n).map(|i| amp * (i as f32 * freq / SR as f32 * std::f32::consts::TAU).sin()).collect();
    noteline_synth::wav(&l, &l, SR)
}

/// The library, made once for all the tests here (they run at once).
fn make_library() -> PathBuf {
    static LIB: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    LIB.get_or_init(build_library).clone()
}

/// Two packs under `<lib>/Multisamples`: "Test Sines" (keys 48 60 72, layers 1.0 / 0.5, two takes, the top zone
/// looped) and "Other Pack" with one instrument.
fn build_library() -> PathBuf {
    let lib = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-songs/hunt13-multi");
    let root = noteline_core::multis::root(&lib);
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("Test Sines/Sines");
    std::fs::create_dir_all(&dir).unwrap();
    let mut text = String::from("# ELEKTRON MULTI-SAMPLE MAPPING FORMAT\nversion = 0\nname = 'Test Sines'\n\n");
    for (k, key) in [48u8, 60, 72].into_iter().enumerate() {
        text += &format!("[[key-zones]]\npitch = {}\nkey-center = {key}.0\n\n", if k == 0 { 0 } else { key - 6 });
        for (vel, amp) in [(1.0, 0.8), (0.5, 0.4)] {
            text += &format!("[[key-zones.velocity-layers]]\nvelocity = {vel}\nstrategy = 'Forward'\n\n");
            for take in 0..2 {
                let f = format!("s{key}-{vel}-{take}.wav");
                std::fs::write(dir.join(&f), sine(hz(key as f32), amp, 1.0)).unwrap();
                text += &format!("[[key-zones.velocity-layers.sample-slots]]\nsample = '{f}'\n");
                text += if key == 72 { "loop-mode = 'Forward'\nkeep-looping-on-release = false\nloop-start = 4800\nloop-end = 43200\nloop-crossfade = 480\n\n" } else { "loop-mode = 'Off'\n\n" };
            }
        }
    }
    std::fs::write(dir.join("Sines.elmulti"), text).unwrap();
    let other = root.join("Other Pack/Low");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("low.wav"), sine(hz(36.0), 0.8, 1.0)).unwrap();
    std::fs::write(other.join("Low.elmulti"), "version = 0\nname = 'Low'\n[[key-zones]]\npitch = 0\nkey-center = 36.0\n[[key-zones.velocity-layers]]\nvelocity = 1.0\n[[key-zones.velocity-layers.sample-slots]]\nsample = 'low.wav'\nloop-mode = 'Off'\n").unwrap();
    noteline_synth::multi::bank::set_root(root);
    lib
}

const SINES: &str = "Test Sines/Sines/Sines.elmulti";

#[test]
fn the_multi_sounds_playheads_follow_to_another_instrument() {
    let lib = make_library();
    noteline_synth::multi::bank::load_now(SINES).unwrap();
    let mut s = Song::metal_demo();
    let mul = SOUNDS.iter().position(|x| *x == "multi").unwrap() as u8;
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = mul; s.tracks[0].ch = 0;
    s.tracks[1].sound = mul; s.tracks[1].ch = 5;
    s.multis.insert(0, SINES.into()); s.multis.insert(5, SINES.into());
    let mut a = App::new(s);
    a.shell.sound_on = true;
    a.shell.sound_params = noteline_synth::params; a.shell.sound_arts = noteline_synth::articulations; a.shell.shapes = noteline_synth::SHAPES;
    a.set_library(lib); a.rescan_multis(); a.go_to(Area::Sounds);
    let list = noteline_core::sound::instruments(&a.song);
    let (i0, i5) = (list.iter().position(|x| x.0 == 0).unwrap(), list.iter().position(|x| x.0 == 5).unwrap());
    let mut syn = Synth::new(SR as f32);
    syn.share_meters(&a.shell.meters); syn.follow(&a.song);
    a.snd.inst = i0; a.snd.param = None;
    let mut now = 1.0;
    let mut run = |a: &App, n: usize, ev: &[(usize, [u8; 3])]| { let mut lost = 0; for k in 0..n {
        now += 1.0 / 60.0;
        a.frame_due(now, 0.016);
        let (mut l, mut r) = (vec![0.0; 800], vec![0.0; 800]);
        syn.render_events(&mut l, &mut r, if k == 0 { ev } else { &[] });
        if a.shell.meters.smp.read(a.smp_shown().unwrap()).is_empty() { lost += 1; }
    } lost };
    let lost0 = run(&a, 30, &[(0, [0x90, 72, 100]), (0, [0x95, 72, 100])]);
    a.snd.inst = i5; a.snd.param = None;
    let c5 = run(&a, 60, &[]);
    eprintln!("frames without a playhead: first instrument {lost0} of 30, the next {c5} of 60; engine told to watch {}", a.shell.meters.smp.watch.load(std::sync::atomic::Ordering::Relaxed));
    assert!(c5 < 5, "the note sounds on the instrument shown, its playhead isn't drawn");
}
