//! Bug hunt 6 (2026-11-26, one blind agent): the synth bugs it found, pinned. Run with --nocapture to see what each measures.

use noteline_core::model::{Song, SOUNDS};
use noteline_synth::Synth;

fn song_on(sound: &str, ch: u8, set: &[(&str, f32)]) -> Song {
    let mut s = Song::metal_demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
    s.tracks[0].ch = ch;
    s.bpm = 120 as _;
    s.sound_set.clear();
    for (k, v) in set { s.sound_set.insert((ch, format!("{sound}.{k}")), *v); }
    s
}
const SINE: [(&str, f32); 18] = [("wave", 4.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("square", 0.0), ("fm", 0.0), ("cutoff", 12000.0), ("env", 0.0), ("reso", 0.0),
    ("drive", 1.0), ("attack", 0.0), ("sustain", 100.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 0.0), ("comp", 0.0), ("cabinet", 16000.0)];
fn with(extra: &[(&'static str, f32)]) -> Vec<(&'static str, f32)> { let mut v = SINE.to_vec(); v.extend_from_slice(extra); v }
fn render(s: &mut Synth, sr: f32, secs: f32, ev: &[(f32, [u8; 3])]) -> (Vec<f32>, Vec<f32>) {
    let n = (secs * sr) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    let ev: Vec<(usize, [u8; 3])> = ev.iter().map(|(t, m)| ((t * sr) as usize, *m)).collect();
    s.render_events(&mut l, &mut r, &ev);
    (l, r)
}
fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }
fn bright(x: &[f32]) -> f32 { rms(&x.windows(2).map(|p| p[1] - p[0]).collect::<Vec<_>>()) / rms(x).max(1e-9) }
/// The level of `hz` in `x` (Goertzel), as an amplitude.
fn tone_at(x: &[f32], hz: f32, sr: f32) -> f32 {
    let w = std::f32::consts::TAU * hz / sr;
    let (c, mut s1, mut s2) = (2.0 * w.cos(), 0.0f32, 0.0f32);
    for v in x { let s0 = v + c * s1 - s2; s2 = s1; s1 = s0; }
    (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0).sqrt() * 2.0 / x.len() as f32
}

/// CRUSH and RATE hold each sample a fixed number of SAMPLES (1 + 25 cr², 1 + 47 r²), so the held rate in Hz follows the
/// sample rate. A 220 Hz sine held at 48 kHz / 26 = 1846 Hz has an image at 1626 Hz; at 96 kHz the image moves to 3472 Hz.
#[test]
fn crush_and_rate_do_not_depend_on_the_sample_rate() {
    let mut bad = vec![];
    for (what, set, samples) in [("crush", with(&[("crush", 100.0)]), 26.0f32), ("rate post", with(&[("srr", 100.0)]), 48.0)] {
        let image = 48000.0 / samples - 220.0;
        let mut lv = vec![];
        for sr in [44100.0f32, 48000.0, 96000.0] {
            let mut s = Synth::new(sr);
            s.follow(&song_on("lead", 0, &set));
            let (l, _) = render(&mut s, sr, 0.5, &[(0.0, [0x90, 57, 100])]);
            let w = &l[(0.1 * sr) as usize..(0.4 * sr) as usize];
            lv.push(tone_at(w, image, sr) / tone_at(w, 220.0, sr));
        }
        println!("{what}: the 48 kHz image at {image} Hz against the note: {lv:?} at 44.1 / 48 / 96 kHz");
        if lv[2] < 0.3 * lv[1] { bad.push(what); }
    }
    assert!(bad.is_empty(), "the held rate follows the sample rate: {bad:?}");
}

/// A CC that drives a setting (CC 74: CUTOFF) overrides it until the next song load (CC 121); changing the setting on
/// the SOUNDS page after that (song.sound_set) does nothing audible.
#[test]
fn a_cc_driven_setting_still_follows_the_sounds_page_afterwards() {
    let sr = 48000.0;
    let dark = with(&[("wave", 0.0), ("cutoff", 200.0)]);
    let open = with(&[("wave", 0.0), ("cutoff", 12000.0)]);
    let mut s = Synth::new(sr);
    s.follow(&song_on("lead", 0, &dark));
    s.midi([0xB0, 74, 0]);                                   // a CC column once set the cutoff (to its lowest)
    s.follow(&song_on("lead", 0, &open));                    // then the player opens CUTOFF on the SOUNDS page
    let (l, _) = render(&mut s, sr, 0.5, &[(0.0, [0x90, 57, 100])]);
    let mut fresh = Synth::new(sr);
    fresh.follow(&song_on("lead", 0, &open));
    let (f, _) = render(&mut fresh, sr, 0.5, &[(0.0, [0x90, 57, 100])]);
    let (a, b) = (bright(&l[4800..]), bright(&f[4800..]));
    println!("brightness after CC then a page edit: {a}, without the CC: {b}");
    assert!((a / b - 1.0).abs() < 0.2, "the page's CUTOFF is ignored after a CC drove it: {a} vs {b}");
}

/// What `follow` costs on the audio thread when one setting changes with 16 tonal channels, and one CC → setting.
#[test]
fn applying_settings_is_cheap_enough_for_the_audio_thread() {
    let sr = 48000.0;
    let mut song = song_on("lead", 0, &[]);
    let t0 = song.tracks[0].clone();
    song.tracks.clear();
    for ch in 0..16u8 { let mut t = t0.clone(); t.ch = ch; song.tracks.push(t); }
    let mut s = Synth::new(sr);
    s.follow(&song);
    let mut worst = 0f64;
    for i in 0..50 {
        song.sound_set.insert((0, "lead.cutoff".into()), 1000.0 + i as f32);
        let t = std::time::Instant::now();
        s.follow(&song);
        worst = worst.max(t.elapsed().as_secs_f64());
    }
    let mut cc_worst = 0f64;
    for v in 0..100u8 {
        let t = std::time::Instant::now();
        s.midi([0xB0, 74, v]);
        cc_worst = cc_worst.max(t.elapsed().as_secs_f64());
    }
    let block = 128.0 / sr as f64;
    println!("follow after one setting changed: worst {:.3} ms; one CC: worst {:.3} ms; a 128-frame block lasts {:.2} ms", worst * 1e3, cc_worst * 1e3, block * 1e3);
}

/// A long held note: `Voice.t` is an f32 summed 1/sr at a time, so after ~32 s its steps round to 5 or 6 ulps and the
/// time-based things (TREMOLO, vibrato, step tables, LFO fades) run at the wrong rate.
#[test]
fn a_long_note_keeps_its_tremolo_rate() {
    let sr = 48000.0;
    let mut s = Synth::new(sr);
    s.follow(&song_on("lead", 0, &with(&[("tremolo", 100.0), ("vib_rate", 5.0)])));
    let (l, _) = render(&mut s, sr, 42.0, &[(0.0, [0x90, 57, 100])]);
    // the tremolo's dips: the rms over 2 ms windows, the minima counted over 4 s
    let dips = |a: f32| {
        let w = (0.002 * sr) as usize;
        let env: Vec<f32> = l[(a * sr) as usize..((a + 4.0) * sr) as usize].chunks(w).map(rms).collect();
        let mx = env.iter().cloned().fold(0.0, f32::max);
        let mut n = 0; let mut low = false;
        for e in env { if !low && e < 0.2 * mx { n += 1; low = true; } else if low && e > 0.6 * mx { low = false; } }
        n as f32 / 4.0
    };
    let (early, late) = (dips(2.0), dips(37.0));
    println!("tremolo: {early} Hz at 2 s, {late} Hz at 37 s");
    assert!((late / early - 1.0).abs() < 0.03, "the tremolo's rate drifts on a long note: {early} → {late} Hz");
}

/// Settings a preset sets that can do nothing because the thing they belong to is off in that preset (its MIX / LEVEL /
/// DEST 0, or FM 2 stacked on an FM of 0). Lists them; fails if any.
#[test]
fn presets_only_set_what_sounds() {
    let mut bad = vec![];
    for sound in ["lead", "guitar", "bass", "clean", "fretless", "synth", "chip", "keys"] {
        let own = noteline_synth::params(sound, 0);
        let n = own[0].max as usize + 1;
        for i in 0..n {
            let l = noteline_synth::params(sound, i);
            let v = |k: &str| l.iter().find(|p| p.key == k).map(|p| p.default).unwrap();
            let set: Vec<&str> = l.iter().zip(own).filter(|(a, b)| a.default != b.default && a.key != "preset").map(|(a, _)| a.key).collect();
            let name = match l[0].fmt { noteline_core::sound::Fmt::Pick(ns) => ns[i], _ => "?" };
            let gate = |prefix: &str, on: &str| -> Vec<String> {
                if v(on) != 0.0 { return vec![]; }
                set.iter().filter(|k| k.starts_with(prefix) && **k != on).map(|k| k.to_string()).collect()
            };
            let mut dead = vec![];
            dead.extend(gate("ph_", "ph_mix")); dead.extend(gate("fl_", "fl_mix")); dead.extend(gate("wah_", "wah_mix"));
            dead.extend(gate("rot_", "rot_mix")); dead.extend(gate("o4_", "o4_level")); dead.extend(gate("fo_", "fo_mix"));
            dead.extend(gate("br_", "br_level")); dead.extend(gate("bbd_", "d_mix")); dead.extend(gate("sub_", "sub"));
            dead.extend(gate("ch_", "ch_mix"));
            for k in ["l1", "l2", "l3", "e1", "e2", "e3"] { dead.extend(gate(&format!("{k}_"), &format!("{k}_dest"))); }
            if v("dr_pitch") == 0.0 && v("dr_filter") == 0.0 && set.contains(&"dr_speed") { dead.push("dr_speed".into()); }
            if v("fm") == 0.0 && v("fm_env") == 0.0 && v("fm2_route") == 0.0 && set.iter().any(|k| k.starts_with("fm2")) { dead.push("fm2 (stacked on FM 0)".into()); }
            if v("fm") == 0.0 && v("fm_env") == 0.0 && set.contains(&"fm_fb") { dead.push("fm_fb (FM 0)".into()); }
            if v("fm") == 0.0 && v("fm_env") == 0.0 && set.contains(&"fm_ratio") { dead.push("fm_ratio (FM 0)".into()); }
            let modded = |d: f32| ["l1_dest", "l2_dest", "l3_dest", "e1_dest", "e2_dest", "e3_dest", "vel_dest", "at_dest", "key_dest", "rnd_dest", "mw_dest"].iter().any(|k| v(k) == d);
            if v("square") == 0.0 && v("ring") == 0.0 && !modded(5.0) && !modded(7.0) && set.iter().any(|k| *k == "o3_wave" || *k == "sq_oct") { dead.push("o3_wave/sq_oct (OSC 3 off)".into()); }
            if v("d_mix") == 0.0 && set.iter().any(|k| ["d_fb", "d_time", "d_mode"].contains(k)) { dead.push("delay settings (MIX 0)".into()); }
            if !dead.is_empty() { bad.push(format!("{sound} #{i} {name}: {dead:?}")); }
        }
    }
    for b in &bad { println!("{b}"); }
    assert!(bad.is_empty(), "{} presets set settings that do nothing", bad.len());
}

/// EQ (FILTER TYPE eq): RESONANCE 50 % is documented as flat (no boost, no cut).
#[test]
fn eq_at_fifty_percent_is_flat() {
    let sr = 48000.0;
    let level = |set: Vec<(&'static str, f32)>| {
        let mut s = Synth::new(sr);
        s.follow(&song_on("lead", 0, &set));
        let (l, _) = render(&mut s, sr, 0.5, &[(0.0, [0x90, 57, 100])]);
        rms(&l[4800..])
    };
    // a 220 Hz sine through a bell at 220 Hz
    let flat = level(with(&[]));
    let eq = level(with(&[("ftype", 10.0), ("reso", 50.0), ("cutoff", 220.0)]));
    let db = 20.0 * (eq / flat).log10();
    println!("EQ at 50 %: {db:+.2} dB at its centre");
    assert!(db.abs() < 0.3, "EQ at 50 % is not flat: {db:+.2} dB");
}

/// A channel stopped being rendered 6 s after its last voice ended (`Chan.idle`), with its delay still ringing: the echoes
/// were cut dead, and the delay's buffer kept as it was, so the next note on the channel brought the old echoes back.
/// Now it sleeps only once nothing has come out of it for longer than its delay's longest time, and empties its effects.
#[test]
fn a_long_delay_tail_is_neither_cut_nor_brought_back_later() {
    let sr = 48000.0;
    // a sine at 440 Hz, a 1/2-note delay (1 s at 120 bpm), ping-pong
    let run = |fb: f32, second: f32| {
        let set = with(&[("d_mix", 100.0), ("d_fb", fb), ("d_time", 5.0)]);
        let mut s = Synth::new(sr);
        s.follow(&song_on("lead", 0, &set));
        let (l, r) = render(&mut s, sr, 30.0, &[(0.0, [0x90, 69, 127]), (0.1, [0x80, 69, 0]), (second, [0x90, 69, 1]), (second + 0.05, [0x80, 69, 0])]);
        move |a: f32| { let w = |x: &[f32]| rms(&x[(a * sr) as usize..((a + 0.5) * sr) as usize]); w(&l).max(w(&r)) }
    };
    // feeding back 95 %: the echoes go on past 6 s, falling as they should
    let lv = run(95.0, 29.0);
    let (e5, e9, e20) = (lv(5.0), lv(9.0), lv(20.0));
    assert!(e9 > 0.6 * e5 && e20 > 0.2 * e5 && e20 < e9, "the echoes go on: {e5} at 5 s, {e9} at 9 s, {e20} at 20 s");
    // feeding back 50 %: gone under -100 dB by about 12 s, the channel asleep; a note at velocity 1 (-55 dB) at 20 s brings
    // back nothing of the old tail
    let lv = run(50.0, 20.0);
    let (first, back) = (lv(0.0), (21..29).map(|k| lv(k as f32)).fold(0.0, f32::max));
    assert!(back < 0.01 * first, "the old echoes return after the next (quiet) note: {back} against {first}");
}

/// A legato note (the legato articulation) taking over a voice just let go holds BREATH's envelope again, as it does the
/// level's: the air doesn't fade out under a run of slurred notes.
#[test]
fn a_legato_note_keeps_the_breath_going() {
    let sr = 48000.0;
    let set = with(&[("br_level", 100.0), ("br_attack", 5.0), ("br_decay", 100.0), ("br_sustain", 50.0), ("release", 300.0)]);
    let mut s = Synth::new(sr);
    s.follow(&song_on("lead", 0, &set));
    // A3 let go at 0.5 s, B3 played legato (CC 22 = 4, ARTS 3) 10 ms later: a slide on the same voice; held on to 1.5 s
    let (l, _) = render(&mut s, sr, 1.5, &[(0.0, [0x90, 57, 100]), (0.5, [0x80, 57, 0]), (0.505, [0xB0, 22, 4]), (0.51, [0x90, 59, 100])]);
    let hi = |a: f32, b: f32| { let w = &l[(a * sr) as usize..(b * sr) as usize]; rms(&w.windows(3).map(|p| p[2] - 2.0 * p[1] + p[0]).collect::<Vec<_>>()) };
    let (before, after) = (hi(0.3, 0.45), hi(1.2, 1.45));
    assert!(after > 0.7 * before, "the breath fades under a legato note: {before} then {after}");
}

/// CC 120 (all sound off) silences the channel now; CC 123 (all notes off) lets its notes ring out their release.
#[test]
fn all_sound_off_is_silent_at_once() {
    let sr = 48000.0;
    let set = with(&[("release", 2000.0)]);
    let tail = |cc: u8| {
        let mut s = Synth::new(sr);
        s.follow(&song_on("lead", 0, &set));
        let (l, _) = render(&mut s, sr, 0.8, &[(0.0, [0x90, 57, 100]), (0.5, [0xB0, cc, 0])]);
        rms(&l[(0.55 * sr) as usize..(0.8 * sr) as usize])
    };
    let (off, notes) = (tail(120), tail(123));
    assert!(notes > 0.01, "all notes off: the release rings ({notes})");
    assert!(off < 1e-4, "all sound off: silent ({off})");
}
