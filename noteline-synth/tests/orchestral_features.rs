//! Warm, vocal and orchestral (2026-11-25) through the real engine: the instrument waves (a source through a body whose
//! resonances stay put whatever the note), FORMANT, DRIFT, BREATH, the BBD's DRIVE and the master reverb's types. All off
//! by default (the room reverb as before): older songs are unchanged.

use noteline_core::model::{Song, SOUNDS};
use noteline_synth::Synth;

const SR: f32 = 48000.0;

fn song(set: &[(&str, f32)], master: &[(&str, f32)]) -> Song {
    let mut s = Song::metal_demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == "lead").unwrap() as u8;
    s.tracks[0].ch = 0;
    s.bpm = 120 as _;
    s.sound_set.clear();
    for (k, v) in set { s.sound_set.insert((0, format!("lead.{k}")), *v); }
    for (k, v) in master { s.sound_set.insert((16, format!("master.{k}")), *v); }
    s
}
// one bare wave, nothing after it moving the sound
const BARE: [(&str, f32); 19] = [("wave", 4.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("square", 0.0), ("fm", 0.0), ("cutoff", 12000.0), ("env", 0.0),
    ("reso", 0.0), ("drive", 1.0), ("attack", 0.0), ("sustain", 100.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 0.0), ("comp", 0.0),
    ("cabinet", 16000.0), ("tight", 20.0)];
fn with(extra: &[(&'static str, f32)]) -> Vec<(&'static str, f32)> { let mut v = BARE.to_vec(); v.extend_from_slice(extra); v }
fn play_m(set: &[(&str, f32)], master: &[(&str, f32)], secs: f32, events: &[(f32, [u8; 3])]) -> (Vec<f32>, Vec<f32>) {
    let mut s = Synth::new(SR);
    s.follow(&song(set, master));
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    let ev: Vec<(usize, [u8; 3])> = events.iter().map(|(t, m)| ((t * SR) as usize, *m)).collect();
    s.render_events(&mut l, &mut r, &ev);
    assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() <= 1.0));
    (l, r)
}
fn play(set: &[(&str, f32)], secs: f32, events: &[(f32, [u8; 3])]) -> Vec<f32> { play_m(set, &[], secs, events).0 }
fn win(x: &[f32], a: f32, b: f32) -> &[f32] { &x[(a * SR) as usize..(b * SR) as usize] }
fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }
/// The high part: the rms of the second difference.
fn hi(x: &[f32]) -> f32 { rms(&x.windows(3).map(|p| p[2] - 2.0 * p[1] + p[0]).collect::<Vec<_>>()) }
/// How much of `hz` there is (one DFT bin over the whole window, as an amplitude).
fn tone_at(x: &[f32], hz: f32) -> f32 {
    let w = std::f32::consts::TAU * hz / SR;
    let (c, s) = x.iter().enumerate().fold((0.0f32, 0.0f32), |(c, s), (i, v)| (c + v * (w * i as f32).cos(), s + v * (w * i as f32).sin()));
    2.0 * (c * c + s * s).sqrt() / x.len() as f32
}
/// The pitch over [a, b) by autocorrelation.
fn pitch(x: &[f32], a: f32, b: f32) -> f32 {
    let w = win(x, a, b);
    let c = |d: usize| w.iter().zip(&w[d..]).map(|(p, q)| p * q).sum::<f32>() / (w.len() - d) as f32;
    let cs: Vec<f32> = (24..1000).map(c).collect();
    let best = cs.iter().cloned().fold(f32::MIN, f32::max);
    let i = (1..cs.len() - 1).find(|&i| cs[i] > 0.9 * best && cs[i] >= cs[i - 1] && cs[i] >= cs[i + 1]).unwrap();
    let (l, m, r) = (cs[i - 1], cs[i], cs[i + 1]);
    SR / ((i + 24) as f32 + 0.5 * (l - r) / (l - 2.0 * m + r))
}
const A3: [u8; 3] = [0x90, 57, 100];   // 220 Hz
const AAH: f32 = 18.0;   // params::WAVES

#[test]
fn an_instrument_s_resonances_stay_put_whatever_the_note() {
    // "aah" sung on A2, E3 and A3: the loudest harmonic sits in the vowel's first formant (about 800 Hz) each time, a
    // different harmonic each time
    let mut loudest = vec![];
    for note in [45u8, 52, 57] {
        let f0 = 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0);
        let x = play(&with(&[("wave", AAH)]), 0.6, &[(0.0, [0x90, note, 100])]);
        let w = win(&x, 0.1, 0.5);
        let k = (1..=20).max_by(|&a, &b| tone_at(w, a as f32 * f0).total_cmp(&tone_at(w, b as f32 * f0))).unwrap();
        assert!((550.0..1150.0).contains(&(k as f32 * f0)), "note {note}: harmonic {k} at {} Hz", k as f32 * f0);
        loudest.push(k);
    }
    assert!(loudest[0] > loudest[2], "a lower note, a higher harmonic: {loudest:?}");
    // every instrument plays in tune and steady
    for w in 11..=20 {
        let x = play(&with(&[("wave", w as f32)]), 0.5, &[(0.0, A3)]);
        let p = pitch(&x, 0.1, 0.4);
        assert!((p / 220.0 - 1.0).abs() < 0.02 || (p / 110.0 - 1.0).abs() < 0.02, "wave {w}: {p} Hz");
        assert!(rms(win(&x, 0.1, 0.4)) > 0.02, "wave {w}");
    }
}

#[test]
fn formant_puts_a_vowel_on_any_sound() {
    // a saw on A2 (harmonics every 110 Hz): "a" has its second formant at 1150 Hz, "i" at 1700 Hz
    let a2 = [0x90, 45, 100];
    let saw = [("wave", 0.0), ("fo_mix", 100.0)];
    let mut va = saw.to_vec(); va.push(("fo_vowel", 0.0));
    let mut vi = saw.to_vec(); vi.push(("fo_vowel", 4.0));
    let (xa, xi) = (play(&with(&va), 0.6, &[(0.0, a2)]), play(&with(&vi), 0.6, &[(0.0, a2)]));
    let ratio = |x: &[f32]| { let w = win(x, 0.1, 0.5); tone_at(w, 1100.0) / tone_at(w, 1650.0) };
    assert!(ratio(&xa) > 3.0 * ratio(&xi), "a: {} i: {}", ratio(&xa), ratio(&xi));
    // SHIFT an octave up: "a"'s first formant from 800 to 1600 Hz
    let mut up = va.clone(); up.push(("fo_shift", 12.0));
    let xu = play(&with(&up), 0.6, &[(0.0, a2)]);
    let at = |x: &[f32], hz: f32| tone_at(win(x, 0.1, 0.5), hz);
    assert!(at(&xu, 1650.0) / at(&xu, 770.0) > 3.0 * at(&xa, 1650.0) / at(&xa, 770.0));
}

#[test]
fn drift_lets_the_pitch_wander_and_phase_random_starts_each_note_anew() {
    let still = play(&with(&[]), 3.0, &[(0.0, A3)]);
    let drifting = play(&with(&[("dr_pitch", 100.0), ("dr_speed", 60.0)]), 3.0, &[(0.0, A3)]);
    let spread = |x: &[f32]| {
        let ps: Vec<f32> = (0..12).map(|i| pitch(x, 0.2 + 0.2 * i as f32, 0.35 + 0.2 * i as f32)).collect();
        let (lo, hi) = ps.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        1200.0 * (hi / lo).log2()
    };
    assert!(spread(&still) < 0.5, "no drift: steady ({} cents)", spread(&still));
    let s = spread(&drifting);
    assert!(s > 3.0 && s < 35.0, "drift: it wanders a few cents ({s})");
    // PHASE: fixed starts every note the same, random each anew
    let notes = [(0.0, A3), (0.2, [0x80, 57, 0]), (1.0, A3)];
    let same = |x: &[f32]| win(x, 0.0, 0.005).iter().zip(win(x, 1.0, 1.005)).all(|(a, b)| (a - b).abs() < 1e-4);
    assert!(same(&play(&with(&[("release", 5.0)]), 1.1, &notes)));
    assert!(!same(&play(&with(&[("release", 5.0), ("dr_phase", 1.0)]), 1.1, &notes)));
}

#[test]
fn breath_adds_air_on_its_own_envelope() {
    let plain = play(&with(&[]), 0.8, &[(0.0, A3)]);
    let air = play(&with(&[("br_level", 100.0), ("br_tone", 3000.0), ("br_focus", 40.0), ("br_attack", 10.0), ("br_decay", 150.0), ("br_sustain", 20.0)]), 0.8, &[(0.0, A3)]);
    assert!(hi(win(&air, 0.03, 0.08)) > 5.0 * hi(win(&plain, 0.03, 0.08)), "noise in the highs");
    // the breath falls to its sustain; the note doesn't
    let (early, late) = (hi(win(&air, 0.03, 0.08)), hi(win(&air, 0.5, 0.7)));
    assert!(late < 0.6 * early && late > 2.0 * hi(win(&plain, 0.5, 0.7)), "{early} then {late}");
}

#[test]
fn the_bbd_s_drive_lets_feedback_sing_without_running_away() {
    let blip = [("wave", 0.0), ("decay", 5.0), ("sustain", 0.0), ("release", 5.0), ("d_mix", 100.0), ("d_time", 0.0), ("d_mode", 1.0), ("d_fb", 105.0)];
    let notes = [(0.0, A3), (0.02, [0x80, 57, 0])];
    // no drive: 105 % is held under 100 %, the repeats die away
    let clean = play(&with(&blip), 6.0, &notes);
    assert!(rms(win(&clean, 5.0, 6.0)) < 0.2 * rms(win(&clean, 0.1, 1.0)));
    // driven: they build up and stay, bounded
    let mut d = blip.to_vec(); d.extend([("bbd_drive", 100.0), ("bbd_tone", 60.0)]);
    let sing = play(&with(&d), 6.0, &notes);
    assert!(rms(win(&sing, 5.0, 6.0)) > 0.5 * rms(win(&sing, 0.1, 1.0)), "{} vs {}", rms(win(&sing, 5.0, 6.0)), rms(win(&sing, 0.1, 1.0)));
}

#[test]
fn the_reverb_types_ring_and_predelay_holds_the_room_back() {
    let blip = [("wave", 0.0), ("decay", 5.0), ("sustain", 0.0), ("release", 5.0), ("reverb", 100.0)];
    let notes = [(0.0, A3), (0.02, [0x80, 57, 0])];
    for kind in 0..5 {
        let (l, r) = play_m(&with(&blip), &[("rev_type", kind as f32)], 2.0, &notes);
        let tail = rms(win(&l, 0.3, 0.8)) + rms(win(&r, 0.3, 0.8));
        assert!(tail > 1e-4, "type {kind} rings: {tail}");
    }
    // PREDELAY: the hall starts 150 ms later
    let soon = play_m(&with(&blip), &[("rev_type", 2.0)], 1.0, &notes).0;
    let late = play_m(&with(&blip), &[("rev_type", 2.0), ("predelay", 150.0)], 1.0, &notes).0;
    assert!(rms(win(&late, 0.08, 0.14)) < 0.3 * rms(win(&soon, 0.08, 0.14)));
    assert!(rms(win(&late, 0.25, 0.4)) > 0.3 * rms(win(&soon, 0.25, 0.4)));
}
