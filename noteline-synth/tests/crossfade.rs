//! CROSSFADE (2026-12-16): another preset, sound or sample, a setting turned, a chord into the next: no cut, no click, no hole,
//! no note left behind; nothing of it while MODE is off or HOLD is.
use std::path::PathBuf;
use noteline_core::model::{Fx, FxKind, Song, SOUNDS};
use noteline_synth::Synth;

const SR: f32 = 48000.0;
const BLOCK: usize = 256;
const CHORD: [u8; 5] = [50, 60, 65, 69, 76];

/// One channel playing `sound` `preset`, as the shells drive it: the song followed before each block.
struct Play { song: Song, synth: Synth, out: Vec<f32>, ev: Vec<(usize, [u8; 3])> }
fn one(sound: &str) -> Song {
    let mut s = Song::from_text("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows 0 4 8 12\n").unwrap();
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
    s
}
impl Play {
    fn new(sound: &str, preset: usize) -> Play {
        let mut p = Play { song: one(sound), synth: Synth::new(SR), out: vec![], ev: vec![] };
        p.preset(sound, preset);
        p
    }
    fn sound(&mut self, sound: &str) { self.song.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8; }
    fn preset(&mut self, sound: &str, preset: usize) { noteline_core::sound::set_preset(&mut self.song, 0, sound, preset); }
    fn set(&mut self, key: &str, v: f32) { self.song.sound_set.insert((0, key.to_string()), v); }
    /// CROSSFADE always on, with these times (ms).
    fn cross(&mut self, sound: &str, a: f32, b: f32, n: f32) { for (k, v) in [("mode", 2.0), ("sound", a), ("set", b), ("notes", n)] { self.set(&format!("{sound}.xf_{k}"), v); } }
    fn on(&mut self, notes: &[u8]) { for n in notes { self.ev.push((0, [0x90, *n, 90])); } }
    fn off(&mut self, notes: &[u8]) { for n in notes { self.ev.push((0, [0x80, *n, 0])); } }
    fn block(&mut self) {
        self.synth.follow(&self.song);
        let (mut l, mut r) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
        self.synth.render_events(&mut l, &mut r, &self.ev);
        self.ev.clear();
        for i in 0..BLOCK { self.out.push((l[i] + r[i]) * 0.5); }
    }
    fn secs(&mut self, s: f32) -> usize { let a = self.out.len(); for _ in 0..(s * SR) as usize / BLOCK { self.block(); } a }
    /// The level of the last `s` seconds (dB).
    fn level(&self, s: f32) -> f32 { let n = (s * SR) as usize; db(&self.out[self.out.len() - n..]) }
}
fn db(x: &[f32]) -> f32 { 10.0 * (x.iter().map(|v| (v * v) as f64).sum::<f64>() / x.len() as f64).max(1e-12).log10() as f32 }
/// The levels every 100 ms from `a` to `b`: (lowest, highest).
fn range(x: &[f32]) -> (f32, f32) { x.as_chunks::<4800>().0.iter().map(|c| db(c)).fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v))) }
/// The sharpest corner (a click: the waveform's second difference).
fn corner(x: &[f32]) -> f32 { x.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f32::max) }
fn pad(sound: &str, name: &str) -> usize {
    let list = noteline_synth::params(sound, 0);
    let noteline_core::sound::Fmt::Pick(names) = list.iter().find(|p| p.key == "preset").unwrap().fmt else { panic!() };
    names.iter().position(|n| *n == name).unwrap_or_else(|| panic!("{sound} {name}"))
}
/// The first `pad still` preset of a sound.
fn still(sound: &str) -> usize {
    let p = noteline_synth::params(sound, 0).iter().find(|p| p.key == "preset").unwrap();
    p.sub.iter().position(|s| *s == "pad still").unwrap()
}
const PADS: [&str; 10] = ["lead", "guitar", "bass", "clean", "fretless", "synth", "macro", "wave", "chip", "keys"];

/// A chord held while the channel goes from one instrument's pad to the next one's, round all of them: never a hole, never a
/// click, the new one as loud as if it had played alone, and nothing left when the chord is let go.
#[test]
fn one_sound_gives_way_to_the_next_under_a_held_chord() {
    for (i, a) in PADS.iter().enumerate() {
        let b = PADS[(i + 1) % PADS.len()];
        let mut alone = Play::new(b, still(b));
        alone.on(&CHORD); alone.secs(6.0);
        let mut p = Play::new(a, still(a));
        p.cross(a, 1000.0, 0.0, 0.0);
        p.on(&CHORD); let s0 = p.secs(5.0);
        let before = p.level(2.0);
        p.sound(b); p.preset(b, still(b)); p.cross(b, 1000.0, 0.0, 0.0);
        let at = p.secs(1.2);
        p.secs(2.0);
        let after = p.level(1.0);
        assert!((after - alone.level(2.0)).abs() < 3.0, "{a} > {b}: {after} alone {}", alone.level(2.0));
        let (lo, hi) = range(&p.out[at..at + (1.2 * SR) as usize]);
        assert!(lo > before.min(after) - 4.0 && hi < before.max(after) + 4.0, "{a} > {b}: {lo}..{hi} between {before} and {after}");
        let calm = corner(&p.out[s0 + (2.0 * SR) as usize..at]).max(corner(&alone.out[(3.0 * SR) as usize..]));
        let crossing = corner(&p.out[at - 10..at + (1.2 * SR) as usize]);
        assert!(crossing < calm * 1.6 + 0.002, "{a} > {b}: a corner of {crossing}, {calm} before and after");
        p.off(&CHORD); p.secs(12.0);
        assert!(p.level(0.5) < -90.0, "{a} > {b}: silent after: {}", p.level(0.5));
        assert!(!p.synth.busy(), "{a} > {b}: all asleep");
    }
}

/// Off (or HOLD's mode without HOLD) is what it was: the same samples as with no crossfade at all.
#[test]
fn off_changes_nothing_and_hold_turns_it_on() {
    let run = |mode: Option<f32>, hold: bool| {
        let mut p = Play::new("synth", still("synth"));
        if let Some(m) = mode { p.set("synth.xf_mode", m); }
        p.set("synth.xf_notes", 500.0);
        p.synth.set_hold(hold);
        p.on(&CHORD); p.secs(1.0);
        p.preset("synth", 0); p.secs(0.5);
        p.off(&CHORD); p.on(&[48, 55, 64]); p.secs(0.5);
        p.out
    };
    let off = run(Some(0.0), true);
    assert!(off == run(None, false), "hold's mode without HOLD is off");
    assert!(off != run(None, true), "with HOLD it crosses");
    assert!(run(Some(2.0), false) == run(None, true), "always is the same without HOLD");
}

/// A number turned glides to its new value in SETTINGS, and gets there; one turned again on the way goes on from there.
#[test]
fn settings_glide() {
    let mut p = Play::new("synth", 0);
    for (k, v) in [("wave", 4.0), ("fm", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 0.0), ("vibrato", 0.0), ("unison", 1.0), ("square", 0.0)] { p.set(&format!("synth.{k}"), v); }
    p.cross("synth", 0.0, 500.0, 0.0);
    p.on(&[69]); p.secs(1.0);
    let a = p.level(0.2);
    p.set("synth.volume", -20.0);
    let at = p.secs(1.0);
    let mid = db(&p.out[at + 11000..at + 13000]);
    let end = p.level(0.2);
    assert!((end - (a - 20.0)).abs() < 0.5, "{a} to {end}");
    assert!(mid < a - 5.0 && mid > end + 5.0, "half way: {mid} between {a} and {end}");
    assert!(corner(&p.out[at - 10..]) < corner(&p.out[at - 9600..at]) * 1.1 + 1e-4, "no step heard");
    p.set("synth.volume", 0.0); p.secs(0.2);
    p.set("synth.volume", -10.0); p.secs(1.0);
    assert!((p.level(0.2) - (a - 10.0)).abs() < 0.5);
}

/// NOTES: a chord struck as the last is let go comes in while that goes out; without it there is the strike and the release.
#[test]
fn a_chord_crosses_into_the_next() {
    let next = [43u8, 59, 64, 69, 76];
    for s in PADS {
        let mut p = Play::new(s, still(s));
        p.cross(s, 0.0, 0.0, 800.0);
        p.on(&CHORD); p.secs(4.0);
        let before = p.level(1.0);
        p.off(&CHORD); p.on(&next);
        let at = p.secs(1.0);
        p.secs(2.0);
        let after = p.level(1.0);
        let (lo, hi) = range(&p.out[at..at + SR as usize]);
        assert!(lo > before.min(after) - 4.5 && hi < before.max(after) + 4.5, "{s}: {lo}..{hi} between {before} and {after}");
        // many chords on: the voices taken are given back, nothing hangs
        let mut was = next;
        for k in 0..12u8 { let n = next.map(|x| x + k % 5); p.off(&was); p.on(&n); p.secs(0.25); was = n; }
        p.off(&was); p.secs(10.0);
        assert!(p.level(0.5) < -90.0, "{s}: {}", p.level(0.5));
    }
}

/// Going through the presets quickly (D held): no click, no NaN, the first sound still under them, the last one all there.
#[test]
fn through_a_list_of_presets() {
    let (n, first) = (noteline_synth::params("synth", 0)[0].max as usize, still("synth"));
    let mut p = Play::new("synth", first);
    p.cross("synth", 1500.0, 200.0, 0.0);
    p.on(&CHORD); p.secs(3.0);
    for k in 0..n.min(40) { p.preset("synth", k); p.secs(0.055); assert!(p.out.iter().rev().take(2000).all(|x| x.is_finite() && x.abs() <= 1.0)); }
    let last = pad("synth", "warm pad");
    p.preset("synth", last); p.secs(4.0);
    let mut alone = Play::new("synth", last);
    alone.on(&CHORD); alone.secs(6.0);
    assert!((p.level(2.0) - alone.level(2.0)).abs() < 2.5, "{} {}", p.level(2.0), alone.level(2.0));
    p.off(&CHORD); p.secs(14.0);
    assert!(!p.synth.busy(), "asleep");
}

/// The kit too: its hits ring out in the old kit while the new one takes over.
#[test]
fn a_kit_rings_out_under_the_next() {
    let run = |mode: f32| { let mut p = Play::new("drums", 0); p.cross("drums", 1000.0, 0.0, 0.0); p.set("drums.xf_mode", mode); p.on(&[47]); p.secs(0.1); p.preset("drums", 3); p.secs(0.4); p.level(0.3) };
    assert!(run(2.0) > -60.0, "the crash rings on: {}", run(2.0));
}

// ----- multisamples -----
fn library() -> &'static PathBuf {
    static LIB: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    LIB.get_or_init(|| {
        let root = noteline_core::multis::root(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/tmp/crossfade"));
        let _ = std::fs::remove_dir_all(&root);
        for (name, amp, harm) in [("A", 0.5f32, 1.0f32), ("B", 0.5, 2.0), ("C", 0.5, 3.0)] {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            let hz = 440.0 * 2f32.powf((60.0 - 69.0) / 12.0);
            let l: Vec<f32> = (0..96000).map(|i| amp * (i as f32 * hz * harm / SR * std::f32::consts::TAU).sin()).collect();
            std::fs::write(dir.join("s.wav"), noteline_synth::wav(&l, &l, 48000)).unwrap();
            std::fs::write(dir.join(format!("{name}.elmulti")), "version = 0\nname = 'X'\n[[key-zones]]\npitch = 0\nkey-center = 60.0\n[[key-zones.velocity-layers]]\nvelocity = 1.0\nstrategy = 'Forward'\n[[key-zones.velocity-layers.sample-slots]]\nsample = 's.wav'\nloop-mode = 'Forward'\nkeep-looping-on-release = true\nloop-start = 24000\nloop-end = 90000\nloop-crossfade = 480\n").unwrap();
        }
        noteline_synth::multi::bank::set_root(root.clone());
        root
    })
}

/// Another multisample under a held note: the old one plays on while the new one loads (it is not in the bank yet), then
/// they cross. Without CROSSFADE the note is cut.
#[test]
fn one_sample_gives_way_to_the_next() {
    library();
    noteline_synth::multi::bank::load_now("A/A.elmulti").unwrap();
    for (mode, to) in [(2.0, "B/B.elmulti"), (0.0, "C/C.elmulti")] {
        let mut p = Play::new("multi", 0);
        p.cross("multi", 500.0, 0.0, 0.0); p.set("multi.xf_mode", mode);
        p.song.multis.insert(0, "A/A.elmulti".into());
        p.secs(0.05);
        p.on(&[60]); p.secs(1.0);
        let before = p.level(0.3);
        assert!(before > -30.0, "{before}");
        p.song.multis.insert(0, to.into());
        // the loader is a thread of its own: in real time
        let at = p.out.len();
        for _ in 0..250 { p.block(); std::thread::sleep(std::time::Duration::from_millis(2)); }
        let (lo, _) = range(&p.out[at..]);
        if mode == 0.0 { assert!(lo < -80.0, "cut without it: {lo}"); continue; }
        assert!(lo > before - 4.0, "no hole: {lo} {before}");
        p.secs(1.0);
        // the new one now: an octave higher (twice the zero crossings)
        let x = &p.out[p.out.len() - 48000..];
        let crossings = x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!((500..550).contains(&crossings), "{crossings}");
        p.off(&[60]); p.secs(6.0);
        assert!(!p.synth.busy() && p.level(0.2) < -90.0);
    }
}

/// A setting of the sample that can only jump (START, the loop's LENGTH) crosses too, and XFADE reaches half the loop.
#[test]
fn a_samples_points_cross_and_its_loop_fades_over_half_of_itself() {
    library();
    noteline_synth::multi::bank::load_now("A/A.elmulti").unwrap();
    let mut p = Play::new("multi", 0);
    p.cross("multi", 400.0, 0.0, 0.0);
    p.song.multis.insert(0, "A/A.elmulti".into());
    p.secs(0.05);
    p.on(&[60]); p.secs(1.0);
    let calm = corner(&p.out[24000..]);
    for (k, v) in [("s_start", 20.0), ("s_len", 60.0), ("s_xfade", 1000.0)] { p.set(&format!("multi.{k}"), v); let at = p.secs(0.6); assert!(corner(&p.out[at - 10..]) < calm * 1.5 + 1e-4, "{k}"); }
    use noteline_core::multis::{part, PartSet, PART_PLAIN};
    let xf = |x: f32| part(96000.0, 48000, Some((24000.0, 48000.0, 480.0)), &PartSet { xfade: x, ..PART_PLAIN }, &mut |a, _| a).xf;
    assert_eq!((xf(1.0), xf(4.0), xf(10.0)), (480.0, 1920.0, 12000.0));
    assert!(xf(7.0) > 1920.0 && xf(7.0) < 12000.0);
}

/// The CROSSFADE settings are the channel's: another preset keeps them, another instrument takes them along.
#[test]
fn presets_and_instruments_keep_the_crossfade() {
    let mut app = noteline_core::App::new(one("synth"));
    app.shell.sound_on = true;
    app.shell.sound_params = noteline_synth::params;
    app.song.sound_set.insert((0, "synth.xf_mode".into()), 2.0);
    app.song.sound_set.insert((0, "synth.cutoff".into()), 900.0);
    noteline_core::sound::set_preset(&mut app.song, 0, "synth", 4);
    assert_eq!(app.song.sound_set.get(&(0, "synth.xf_mode".into())), Some(&2.0));
    assert_eq!(app.song.sound_set.get(&(0, "synth.cutoff".into())), None);
    app.set_sound_choice(0, SOUNDS.iter().position(|s| *s == "multi").unwrap());
    assert_eq!(app.song.sound_set.get(&(0, "multi.xf_mode".into())), Some(&2.0));
}

/// The crossfade fx: its time goes out before the note (only with one), survives the song's text, and makes that chord cross
/// on a sound whose own NOTES is 0.
#[test]
fn the_crossfade_fx() {
    let mut s = one("lead");
    let mut song = String::new();
    for l in s.to_text().lines() { song += l; song.push('\n'); if l.starts_with("rows") { song += "note 0 57 80 50 0\nnote 8 60 80 50 0 F 8\n"; } }
    s = Song::from_text(&song).unwrap();
    let n = &s.patterns[0][0].notes.values().last().unwrap();
    assert_eq!(n.fx, vec![Fx { kind: FxKind::Xfd, val: 8 }]);
    assert_eq!(Song::from_text(&s.to_text()).unwrap().patterns[0][0].notes, s.patterns[0][0].notes);
    let mut app = noteline_core::App::new(s);
    app.shell.sound_on = true;
    app.player.built_in_sounds = true;
    app.player.start(&app.song, 0, 0, noteline_core::player::PlayMode::BarStart, 0, 0.0);
    let mut ev = vec![];
    for k in 0..40 { let t = k as f64 * 0.05; app.update(t); ev.extend(app.player.drain(t + 0.05).iter().map(|e| e.msg)); }
    let on = |n: u8| ev.iter().position(|m| m[0] == 0x90 && m[1] == n && m[2] > 0).unwrap();
    let at: Vec<usize> = ev.iter().enumerate().filter(|(_, m)| m[0] == 0xB0 && m[1] == 23).map(|(i, _)| i).collect();
    assert_eq!(at.len(), 1, "{ev:?}");
    assert!(at[0] > on(57) && at[0] < on(60) && ev[at[0]][2] == 8);

    let run = |own: bool| {
        let mut p = Play::new("wave", still("wave"));
        p.set("wave.xf_mode", 0.0);
        p.on(&[60]); p.secs(3.0);
        p.off(&[60]);
        if own { p.ev.push((0, [0xB0, 23, 8])); }
        p.on(&[67]); p.secs(0.4);
        let a = p.out.clone();
        p.off(&[67]); p.secs(12.0);
        assert!(!p.synth.busy());
        a
    };
    assert!(run(true) != run(false));
}

/// Bug hunt 12: a crossfade fx on a legato note (it slides: nothing crosses) was kept for the next plain note, which came in slowly.
#[test]
fn a_legato_notes_crossfade_is_not_the_next_ones() {
    let legato = noteline_core::sound::ARTS.iter().position(|a| a.1 == "legato").unwrap() as u8 + 1;
    let run = |fx: bool| {
        let mut p = Play::new("lead", 0);
        p.on(&[60]); p.secs(0.5);
        p.ev.push((0, [0xB0, 22, legato]));
        if fx { p.ev.push((0, [0xB0, 23, 20])); }
        p.on(&[62]); p.secs(0.5);
        p.ev.push((0, [0xB0, 22, 0]));
        p.off(&[60, 62]); p.on(&[67]);
        p.secs(0.5);
        p.out
    };
    assert!(run(true) == run(false));
}

/// Bug hunt 12: the wait for a multisample to load counted on from the one before: stepping through a few slow ones, the old sound
/// was cut after four seconds in all.
#[test]
fn each_sample_is_waited_for() {
    library();
    noteline_synth::multi::bank::load_now("A/A.elmulti").unwrap();
    let mut p = Play::new("multi", still("multi"));
    p.cross("multi", 300.0, 0.0, 0.0);
    p.song.multis.insert(0, "A/A.elmulti".into());
    p.on(&[60]); p.secs(1.0);
    let was = p.level(0.3);
    for k in 0..3 {
        p.song.multis.insert(0, format!("not there {k}.elmulti"));
        p.secs(2.0);
        assert!((p.level(0.3) - was).abs() < 3.0, "{k}: {} then {}", was, p.level(0.3));
    }
    p.secs(12.0);
    assert!(p.level(0.3) < -60.0, "and one that never comes is given up ({} dB)", p.level(0.3));
}

/// HOLD through the player, two bars of one long note each on a sound that starts and stops at once: at the barline the
/// second comes in slowly and the first goes out as slowly; with NOTES at 0 both are there and gone at once.
#[test]
fn hold_crosses_one_bar_into_the_next() {
    let run = |notes: f32| {
        let mut s = Song::from_text("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0 1\ntrack 0 0 0 sound synth\npattern\nvoice\nrows 0 8\nnote 0 57 80 100 0\npattern\nvoice\nrows 0 8\nnote 0 64 80 100 0\n").unwrap();
        for (k, v) in [("attack", 5.0), ("release", 10.0), ("reverb", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("vibrato", 0.0), ("unison", 1.0), ("square", 0.0), ("fm", 0.0), ("xf_notes", notes)] { s.sound_set.insert((0, format!("synth.{k}")), v); }
        let bar = s.step_dur() * 16.0;
        let mut app = noteline_core::App::new(s);
        app.shell.sound_on = true;
        app.player.hold = true;
        let mut y = Synth::new(SR);
        app.player.start(&app.song, 0, 0, noteline_core::player::PlayMode::BarStart, 0, 0.0);
        let mut out = vec![];
        while out.len() < ((2.0 * bar) as f32 * SR) as usize {
            let t0 = out.len() as f64 / SR as f64;
            app.update(t0);
            y.set_hold(app.player.hold);
            y.follow(&app.song);
            let ev: Vec<(usize, [u8; 3])> = app.player.drain(t0 + (BLOCK as f64 - 0.5) / SR as f64).iter().map(|e| ((((e.t - t0) * SR as f64).round().max(0.0) as usize).min(BLOCK - 1), e.msg)).collect();
            let (mut l, mut r) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
            y.render_events(&mut l, &mut r, &ev);
            for i in 0..BLOCK { out.push((l[i] + r[i]) * 0.5); }
        }
        // how much of key `n` there is around `at` seconds after the barline (150 ms: a semitone told from the next)
        let of = |n: u8, at: f64| {
            let (mid, w) = (((bar + 0.05 + at) * SR as f64) as usize, 7200);
            let k = 440.0 * 2f64.powf((n as f64 - 69.0) / 12.0) * std::f64::consts::TAU / SR as f64;
            let (mut a, mut b) = (0.0f64, 0.0f64);
            for i in 0..w { let x = out[mid - w / 2 + i] as f64 * (0.5 - 0.5 * (i as f64 / w as f64 * std::f64::consts::TAU).cos()); a += x * (k * i as f64).cos(); b += x * (k * i as f64).sin(); }
            10.0 * (a * a + b * b).log10()
        };
        (of(64, 0.1) - of(64, 1.5), of(57, 0.3) - of(57, -0.5))
    };
    let (b, c) = run(800.0);
    assert!(b < -9.0 && b > -22.0 && c > -5.0, "in {b:.1}, out {c:.1}");
    let (b, c) = run(0.0);
    assert!(b > -4.0 && c < -15.0, "at once: in {b:.1}, out {c:.1}");
}

/// The SOUNDS page: the CROSSFADE group with its drawing (frame 270: the lead; 271: the multi sound, beside its sample's
/// groups; 272: D held on SOUND, the drawing big), the fx on the kinds map (273).
#[test]
fn the_page_shows_the_crossfade() {
    use noteline_core::{app::Area, view, Canvas, Key, Mods};
    let frame = |app: &mut noteline_core::App, name: &str| {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        app.update(1.0);
        view::draw(&mut c, app, 1.0);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    };
    for (sound, name) in [("synth", "270_crossfade"), ("multi", "271_crossfade_multi"), ("wave", "271_crossfade_wave"), ("drums", "271_crossfade_drums")] {
        let mut app = noteline_core::App::new(one(sound));
        app.shell.sound_on = true;
        app.shell.sound_params = noteline_synth::params; app.shell.sound_arts = noteline_synth::articulations; app.shell.shapes = noteline_synth::SHAPES;
        app.player.hold = true;
        app.go_to(Area::Sounds);
        let (ch, s, ps) = app.snd_current();
        assert_eq!((ch, s), (0, sound));
        app.snd.param = Some(ps.iter().position(|p| p.key == "xf_sound").unwrap());
        frame(&mut app, name);
        app.key_down(Key::D, Mods::default(), false, 1.0);
        app.key_down(Key::Right, Mods::default(), false, 1.0); app.key_up(Key::Right);
        assert_eq!(app.song.sound_set.get(&(0, format!("{sound}.xf_sound"))), Some(&1550.0));
        if sound == "synth" { frame(&mut app, "272_crossfade_big"); }
        app.key_up(Key::D);
    }
}

/// Anything at any moment: sounds, presets, settings, notes, the fx, CCs, bends, HOLD, blocks of any size. Never past full
/// scale, never NaN, and once the keys are up everything falls asleep. `SEEDS=200` for a long run.
#[test]
fn random_changes_never_leave_anything_behind() {
    library();
    for n in ["A", "B", "C"] { noteline_synth::multi::bank::load_now(&format!("{n}/{n}.elmulti")).unwrap(); }
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
    let sounds = ["lead", "guitar", "synth", "macro", "wave", "keys", "chip", "multi", "drums", "midi"];
    for seed in 0..seeds {
        let mut s = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(seed + 1);
        let mut rnd = move |n: usize| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s >> 33) as usize % n };
        let mut p = Play::new(sounds[rnd(8)], 0);
        for x in sounds { for (k, v) in [("mode", 2.0), ("sound", 300.0), ("set", 100.0), ("notes", 200.0)] { p.set(&format!("{x}.xf_{k}"), v); } }
        let mut down: Vec<u8> = vec![];
        let mut now = "lead";
        for step in 0..400 {
            match rnd(12) {
                0 => { now = sounds[rnd(sounds.len())]; p.sound(now); }
                1 | 2 => { let n = noteline_synth::params(now, 0); if let Some(q) = n.first() { let k = rnd(q.max as usize + 1); p.preset(now, k); } }
                3 => { let l = noteline_synth::params(now, 0); if !l.is_empty() { let q = &l[1 + rnd(l.len() - 1)]; if q.key != "multi" && q.key != "volume" { p.set(&format!("{now}.{}", q.key), q.min + (q.max - q.min) * rnd(101) as f32 / 100.0); } } }
                4 => { let m = ["A/A.elmulti", "B/B.elmulti", "C/C.elmulti"][rnd(3)]; p.song.multis.insert(0, m.into()); }
                5..=7 => { let n = 36 + rnd(50) as u8; if !down.contains(&n) { if rnd(4) == 0 { p.ev.push((0, [0xB0, 23, rnd(100) as u8])); } p.on(&[n]); down.push(n); } }
                8 | 9 => if !down.is_empty() { let n = down.swap_remove(rnd(down.len())); p.off(&[n]); if rnd(2) == 0 { let m = 36 + rnd(50) as u8; if !down.contains(&m) { p.on(&[m]); down.push(m); } } },
                10 => p.ev.push((0, [[0xB0, 74, rnd(128) as u8], [0xE0, 0, rnd(128) as u8], [0xD0, rnd(128) as u8, 0], [0xB0, 1, rnd(128) as u8]][rnd(4)])),
                _ => { let h = rnd(2) == 0; p.synth.set_hold(h); if rnd(2) == 0 { p.ev.push((0, [0xB0, 22, rnd(40) as u8])); } }
            }
            p.synth.follow(&p.song);
            let n = 1 + rnd(700);
            let (mut l, mut r) = ([0.0f32; 700], [0.0f32; 700]);
            let ev = std::mem::take(&mut p.ev);
            p.synth.render_events(&mut l[..n], &mut r[..n], &ev);
            assert!(l.iter().chain(&r).all(|x| x.is_finite() && x.abs() <= 1.0), "seed {seed} step {step} {now}");
        }
        // an ordinary sound again, the keys up
        p.preset("lead", 0); p.sound("lead");
        for k in noteline_synth::params("lead", 0) { p.song.sound_set.remove(&(0, format!("lead.{}", k.key))); }
        p.secs(0.5);
        for n in 0..128u8 { p.ev.push((0, [0x80, n, 0])); }
        p.secs(20.0);
        assert!(!p.synth.busy(), "seed {seed}: something still sounds ({} dB)", p.level(0.5));
    }
}
