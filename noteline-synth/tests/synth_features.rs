//! The tonal sounds' MONO, tempo-synced LFO, TREMOLO, FM envelope and CRUSH (and the kit's CRUSH), heard through the
//! real engine: each does what the SOUNDS page says, and is off unless asked for (older songs sound the same).

use noteline_core::model::{Song, SOUNDS};
use noteline_synth::Synth;

const SR: f32 = 48000.0;

/// A song whose first column plays `sound` on channel 0 with these settings (the rest silent).
fn song(sound: &str, set: &[(&str, f32)], bpm: f64) -> Song {
    let mut s = Song::metal_demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
    s.tracks[0].ch = 0;
    s.bpm = bpm as _;
    s.sound_set.clear();
    for (k, v) in set { s.sound_set.insert((0, format!("{sound}.{k}")), *v); }
    s
}

/// A plain sine, no effects: what the tests can measure.
const SINE: [(&str, f32); 16] = [("wave", 4.0), ("unison", 1.0), ("detune", 0.0), ("square", 0.0), ("fm", 0.0), ("cutoff", 12000.0), ("env", 0.0), ("reso", 0.0),
    ("drive", 1.0), ("attack", 0.0), ("sustain", 100.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 0.0), ("comp", 0.0)];

fn play(song: &Song, secs: f32, events: &[(f32, [u8; 3])]) -> Vec<f32> {
    let mut s = Synth::new(SR);
    s.follow(song);
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    let ev: Vec<(usize, [u8; 3])> = events.iter().map(|(t, m)| ((t * SR) as usize, *m)).collect();
    s.render_events(&mut l, &mut r, &ev);
    l
}

fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }
/// Hz by upward zero crossings over [a, b) seconds.
fn hz(x: &[f32], a: f32, b: f32) -> f32 {
    let w = &x[(a * SR) as usize..(b * SR) as usize];
    let ups = w.windows(2).filter(|p| p[0] <= 0.0 && p[1] > 0.0).count();
    ups as f32 / (b - a)
}
/// Brightness: the RMS of the change from sample to sample over the RMS.
fn bright(x: &[f32], a: f32, b: f32) -> f32 {
    let w = &x[(a * SR) as usize..(b * SR) as usize];
    rms(&w.windows(2).map(|p| p[1] - p[0]).collect::<Vec<_>>()) / rms(w)
}
fn midi_hz(n: f32) -> f32 { 440.0 * 2f32.powf((n - 69.0) / 12.0) }

#[test]
fn mono_plays_one_note_at_a_time_slides_over_and_goes_back_to_the_key_still_held() {
    let ev = [(0.0, [0x90, 57, 100]), (0.3, [0x90, 64, 100]), (0.6, [0x80, 64, 0]), (0.9, [0x80, 57, 0])];
    let mut set = SINE.to_vec();
    set.push(("mono_on", 1.0));
    let mono = play(&song("lead", &set, 120.0), 1.2, &ev);
    // A, then E (the A still held: no second voice), then back to the A
    let (a, e) = (midi_hz(57.0), midi_hz(64.0));
    assert!((hz(&mono, 0.05, 0.28) - a).abs() < 6.0, "{}", hz(&mono, 0.05, 0.28));
    assert!((hz(&mono, 0.35, 0.58) - e).abs() < 6.0, "{}", hz(&mono, 0.35, 0.58));
    assert!((hz(&mono, 0.65, 0.88) - a).abs() < 6.0, "back to A: {}", hz(&mono, 0.65, 0.88));
    // one voice: as loud with two keys down as with one (two voices would beat and add up)
    let (one, two) = (rms(&mono[(0.1 * SR) as usize..(0.28 * SR) as usize]), rms(&mono[(0.35 * SR) as usize..(0.58 * SR) as usize]));
    assert!((two / one - 1.0).abs() < 0.15, "{one} {two}");
    // with GLIDE it slides: half way through the glide it is between the two
    set.push(("glide", 300.0));
    let slide = play(&song("lead", &set, 120.0), 1.2, &ev);
    let mid = hz(&slide, 0.33, 0.37);
    assert!(mid > a + 5.0 && mid < e - 5.0, "sliding: {mid}");
    // off (the default): both keys sound
    let poly = play(&song("lead", &SINE, 120.0), 1.2, &ev);
    let both = rms(&poly[(0.35 * SR) as usize..(0.58 * SR) as usize]);
    assert!(both > one * 1.2, "two voices: {both} vs {one}");
}

#[test]
fn the_lfo_follows_the_tempo_and_tremolo_pulses_the_level() {
    // TREMOLO 100 at a quarter note: full at the strike, silent half a beat later, full again on the beat
    let mut set = SINE.to_vec();
    set.extend([("tremolo", 100.0), ("lfo_sync", 3.0)]);
    let at = |x: &[f32], t: f32| rms(&x[((t - 0.01) * SR) as usize..((t + 0.01) * SR) as usize]);
    let q = play(&song("lead", &set, 120.0), 2.0, &[(0.0, [0x90, 69, 100])]);
    assert!(at(&q, 0.25) < at(&q, 0.5) * 0.1, "{} {}", at(&q, 0.25), at(&q, 0.5));
    assert!(at(&q, 0.75) < at(&q, 1.0) * 0.1);
    // at half the tempo the beat is twice as long
    let slow = play(&song("lead", &set, 60.0), 2.0, &[(0.0, [0x90, 69, 100])]);
    assert!(at(&slow, 0.5) < at(&slow, 1.0) * 0.1 && at(&slow, 0.25) > at(&slow, 0.5) * 3.0);
    // free: RATE in Hz (2 Hz: a dip every half second whatever the tempo)
    set.retain(|(k, _)| *k != "lfo_sync");
    set.push(("vib_rate", 2.0));
    let free = play(&song("lead", &set, 60.0), 2.0, &[(0.0, [0x90, 69, 100])]);
    assert!(at(&free, 0.25) < at(&free, 0.5) * 0.1);
    // none by default
    let plain = play(&song("lead", &SINE, 120.0), 2.0, &[(0.0, [0x90, 69, 100])]);
    assert!((at(&plain, 0.25) / at(&plain, 0.5) - 1.0).abs() < 0.05);
}

#[test]
fn the_fm_envelope_brightens_the_strike_only() {
    let mut set = SINE.to_vec();
    set.extend([("fm", 0.0), ("fm_ratio", 3.5), ("fm_env", 90.0), ("fm_decay", 60.0)]);
    let x = play(&song("synth", &set, 120.0), 1.0, &[(0.0, [0x90, 69, 100])]);
    let plain = play(&song("synth", &SINE, 120.0), 1.0, &[(0.0, [0x90, 69, 100])]);
    assert!(bright(&x, 0.005, 0.03) > bright(&plain, 0.005, 0.03) * 2.0, "a bright strike");
    assert!((bright(&x, 0.6, 0.9) / bright(&plain, 0.6, 0.9) - 1.0).abs() < 0.1, "then the plain sine");
}

#[test]
fn crush_steps_the_sound_on_tonal_sounds_and_the_kit() {
    // held, coarse samples: much brighter (the steps), through the amp's filters too
    let mut open = SINE.to_vec();
    open.push(("cabinet", 16000.0));                  // (crush comes before the amp: its cabinet would smooth the steps)
    let mut set = open.clone();
    set.push(("crush", 70.0));
    let crushed = play(&song("bass", &set, 120.0), 0.5, &[(0.0, [0x90, 40, 100])]);
    let clean = play(&song("bass", &open, 120.0), 0.5, &[(0.0, [0x90, 40, 100])]);
    assert!(bright(&crushed, 0.05, 0.4) > bright(&clean, 0.05, 0.4) * 3.0, "{} {}", bright(&crushed, 0.05, 0.4), bright(&clean, 0.05, 0.4));
    // the kick (nearly a sine: the steps show; on noise the lower rate dulls it instead)
    let kit = play(&song("drums", &[("crush", 90.0)], 120.0), 0.5, &[(0.0, [0x90, 36, 110])]);
    let kit_clean = play(&song("drums", &[], 120.0), 0.5, &[(0.0, [0x90, 36, 110])]);
    assert!(bright(&kit, 0.03, 0.2) > bright(&kit_clean, 0.03, 0.2) * 1.3, "{} {}", bright(&kit, 0.03, 0.2), bright(&kit_clean, 0.03, 0.2));
}
