//! The SOUNDS page's live drawings (2026-11-26): each LFO's shape, the envelopes, the vibrato, the phaser's and
//! flanger's sweeps and the rotary, with a dot where the sound is in it now. The engine stores only what the page
//! watches (nothing off the page), the page animates only while one of its drawings moves, and a still page stays
//! still. Frames 159–161 go to target/frames.

use std::sync::atomic::Ordering::Relaxed;
use noteline_core::app::{Area, Focus};
use noteline_core::model::Song;
use noteline_core::sound::*;
use noteline_core::{view, App, Canvas};
use noteline_synth::{params, Synth};

const LEAD: u8 = 2;   // the metal demo's lead

/// The metal demo with the lead's LFO 1 free on the cutoff (a triangle), LFO 2 trig on the pitch (a sine at 4 Hz),
/// LFO 3 off, ENV 1 on the cutoff, vibrato, the phaser and the rotary mixed in.
fn song() -> Song {
    let mut s = Song::metal_demo();
    for (k, v) in [("l1_dest", 10.0), ("l1_shape", 1.0), ("l1_mode", 0.0), ("l1_speed", 5.0), ("l1_depth", 40.0),
                   ("l2_dest", 2.0), ("l2_shape", 0.0), ("l2_mode", 1.0), ("l2_speed", 19.0), ("l2_depth", 30.0),
                   ("e1_dest", 10.0), ("e1_attack", 400.0), ("e1_decay", 400.0), ("e1_sustain", 50.0), ("e1_release", 300.0), ("e1_depth", 50.0),
                   ("vibrato", 20.0), ("ph_mix", 40.0), ("rot_mix", 50.0), ("rot_speed", 100.0)] {
        s.sound_set.insert((LEAD, format!("lead.{k}")), v);
    }
    s
}

struct Rig { app: App, synth: Synth, now: f64, l: Vec<f32>, r: Vec<f32> }
impl Rig {
    fn new() -> Rig {
        let mut app = App::new(song());
        app.shell.sound_on = true;
        app.shell.sound_params = params; app.shell.sound_arts = noteline_synth::articulations; app.shell.shapes = noteline_synth::SHAPES;
        let mut synth = Synth::new(48000.0);
        synth.share_meters(&app.shell.meters);
        synth.follow(&app.song);
        Rig { app, synth, now: 1.0, l: vec![0.0; 256], r: vec![0.0; 256] }
    }
    /// The SOUNDS page on the lead, the cursor on setting `key` (its page shown).
    fn on(&mut self, key: &str) {
        self.app.go_to(Area::Sounds);
        assert_eq!(self.app.focus, Focus::Sounds);
        self.app.snd.inst = instruments(&self.app.song).iter().position(|(c, _)| *c == LEAD).unwrap();
        let (_, _, ps) = self.app.snd_current();
        self.app.snd.param = Some(ps.iter().position(|p| p.key == key).unwrap());
    }
    /// `n` blocks of 256 frames, with what the shell does around them (frame_due at 60 a second, roughly).
    fn blocks(&mut self, n: usize, evs: &[(usize, [u8; 3])]) -> usize {
        let mut due = 0;
        for i in 0..n {
            self.synth.render_events(&mut self.l, &mut self.r, if i == 0 { evs } else { &[] });
            self.now += 256.0 / 48000.0;
            if self.app.frame_due(self.now, 1.0 / 60.0) { due += 1; }
        }
        due
    }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
    /// The page drawn (at 2×) in the dark theme or on paper.
    fn pixels(&mut self, paper: bool) -> Vec<u32> {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.paper = paper;
        view::draw(&mut c, &self.app, self.now);
        self.app.paper = false;
        c.buf
    }
    /// The things shown, moving, and their values.
    fn live(&self) -> (u64, u64, [f32; LIVE_VALS]) { let l = self.app.shell.meters.live.read_for(LEAD); (l.on, l.moving, l.v) }
}

#[test]
fn the_page_watches_only_what_it_shows() {
    let mut r = Rig::new();
    // off the page: nothing watched, the engine stores nothing
    r.app.frame_due(r.now, 0.0);
    assert_eq!(r.app.shell.meters.live.watched(), None);
    let b = r.app.shell.meters.live.blocks.load(Relaxed);
    r.blocks(20, &[(0, [0x90 | LEAD, 64, 100])]);
    assert_eq!(r.app.shell.meters.live.blocks.load(Relaxed), b, "the engine stored while nobody watched");
    // the LFO page: the lead's channel and the LFOs + ENVs on it (whichever page they are on, those of the cursor's)
    r.on("l1_dest");
    r.app.frame_due(r.now, 0.0);
    let (_, _, ps) = r.app.snd_current();
    let mask = live_on_page(ps, r.app.snd_spot());
    assert!(mask & 0b111 == 0b111, "LFO 1-3 on the page: {mask:b}");
    assert_eq!(r.app.shell.meters.live.watched(), Some((LEAD as usize, mask)));
    // the first page: the vibrato alone; the second the phaser, the flanger and the rotary
    r.on("preset");
    r.app.frame_due(r.now, 0.0);
    let first = r.app.shell.meters.live.watched().unwrap().1;
    for k in [LIVE_VIB, LIVE_AMP_ENV, LIVE_FILTER, LIVE_FILTER2, LIVE_PITCH, LIVE_FM, LIVE_OSC, LIVE_OSC3] { assert!(first & 1 << k != 0, "{} on page 1", LIVE_GROUPS[k]); }
    assert_eq!(first & (0b111111 | 1 << LIVE_PHASER | 1 << LIVE_ROTARY), 0, "the LFOs, ENVs and effects aren't");
    r.on("ph_mix");
    r.app.frame_due(r.now, 0.0);
    let second = r.app.shell.meters.live.watched().unwrap().1;
    let fx = 1 << LIVE_PHASER | 1 << LIVE_FLANGER | 1 << LIVE_ROTARY;
    assert_eq!(second & fx, fx);
    assert_eq!(second & (0b111111 | 1 << LIVE_VIB | 1 << LIVE_FILTER), 0);
    // the master (2026-11-27): its own drawings only (reverb, EQ, glue, master)
    r.app.snd.inst = instruments(&r.app.song).len() - 1;
    r.app.frame_due(r.now, 0.0);
    let (ch, m) = r.app.shell.meters.live.watched().expect("the master's drawings");
    assert_eq!(ch, noteline_core::model::MASTER_CH as usize);
    let own = 1u64 << LIVE_REVERB | 1 << LIVE_EQ | 1 << LIVE_GLUE | 1 << LIVE_MASTER;
    assert!(m & own != 0 && m & !own == 0, "{m:b}");
    // the help: nothing
    r.app.help.open = true;
    r.app.frame_due(r.now, 0.0);
    assert_eq!(r.app.shell.meters.live.watched(), None);
}

#[test]
fn a_note_moves_the_dots_then_the_page_goes_still() {
    let mut r = Rig::new();
    r.on("l1_dest");
    r.app.frame_due(r.now, 0.0);
    // nothing playing: the channel asleep, nothing shown, no frames
    assert_eq!(r.blocks(30, &[]), 0, "a still page animates");
    assert_eq!(r.live().0, 0);
    // a note: the free LFO, the note's trig LFO and its envelope shown and moving; LFO 3 (off) not
    let due = r.blocks(40, &[(0, [0x90 | LEAD, 64, 100])]);
    assert!(due >= 38, "frames while it plays: {due}");
    let (on, moving, v) = r.live();
    for k in [LIVE_LFO, LIVE_LFO + 1, LIVE_ENV] { assert!(on & 1 << k != 0 && moving & 1 << k != 0, "{k}: {on:b}"); }
    assert_eq!(on & 1 << (LIVE_LFO + 2), 0, "LFO 3 is off");
    // values in range: phases 0..1, the trig LFO 2 at 4 Hz ~0.21 s in (its own clock from the strike), the envelope rising
    for k in 0..3 { assert!((0.0..=1.0).contains(&v[LIVE_PER * k])); }
    let t = 40.0 * 256.0 / 48000.0;
    let (ph, val) = (v[LIVE_PER], v[LIVE_PER + 1]);
    assert!(((ph - (t * 4.0f32).fract()).abs()) < 0.02, "trig LFO's phase {ph} vs {}", (t * 4.0f32).fract());
    assert!((val - (ph * std::f32::consts::TAU).sin()).abs() < 0.02, "its value is the sine's");
    assert_eq!(v[LIVE_PER + 2], 1.0, "no FADE: all of it");
    assert_eq!(v[LIVE_PER * LIVE_ENV + 1], 1.0, "ENV 1 in its attack (400 ms)");
    assert!((v[LIVE_PER * LIVE_ENV] - t / 0.4).abs() < 0.03, "its level {} at {t} s", v[LIVE_PER * LIVE_ENV]);
    r.frame("159_sounds_live_lfos");
    // what the engine's values change: the dots on the groups' header lines (the LFOs', the ENVs') and, in the target
    // columns beside them, where the modulation takes the setting now (the page's six columns: from x 362 to 1256)
    let col_of = |x: f32| ((x - 362.0) / ((1256.0 - 362.0) / 6.0)).floor() as i32;
    for paper in [false, true] {
        let with = r.pixels(paper);
        let on = r.app.shell.meters.live.on.swap(0, Relaxed);
        let without = r.pixels(paper);
        r.app.shell.meters.live.on.store(on, Relaxed);
        let at: Vec<(f32, f32)> = (0..with.len()).filter(|i| with[*i] != without[*i])
            .map(|i| ((i % (2 * view::W)) as f32 / 2.0, (i / (2 * view::W)) as f32 / 2.0)).collect();
        let (lfo_y, env_y) = (SND_TOP, SND_TOP + SND_LINE_GAP + 8.0 * 24.0);
        let head = |y: f32| (y - lfo_y).abs() <= 14.0 || (y - env_y).abs() <= 14.0;
        assert!(at.iter().filter(|(_, y)| head(*y)).count() > 40, "the dots drawn (paper {paper})");
        // LFO 1's and ENV 1's CUTOFF, LFO 2's fine pitch: each target column moves
        for (k, y) in [(1, lfo_y), (3, lfo_y), (1, env_y)] {
            assert!(at.iter().any(|&(px, py)| col_of(px) == k && py > y + 14.0 && py < y + 8.0 * 24.0), "target column {k} at {y} moves (paper {paper})");
        }
        for (x, y) in at { assert!(head(y) || col_of(x) % 2 == 1, "a pixel changed at {x}, {y} (paper {paper})"); }
    }
    r.app.paper = true;
    r.frame("159_sounds_live_lfos_paper");
    r.app.paper = false;
    // the next block moves the dots on
    let p0 = v[0];
    r.blocks(4, &[]);
    assert!(r.live().2[0] != p0, "the free LFO's dot stays put");
    // let go: the envelope in its release; when the channel is asleep nothing is shown and the frames stop
    r.blocks(1, &[(0, [0x80 | LEAD, 64, 0])]);
    assert_eq!(r.live().2[LIVE_PER * LIVE_ENV + 1], 3.0, "ENV 1 releasing");
    let mut secs = 0;
    while r.live().0 != 0 && secs < 10 { r.blocks(48000 / 256, &[]); secs += 1; }
    assert_eq!(r.live().0, 0, "the channel asleep shows nothing");
    assert_eq!(r.blocks(30, &[]), 0, "a still page animates after the note");
}

#[test]
fn the_vibrato_and_the_effects() {
    let mut r = Rig::new();
    r.on("preset");
    r.app.frame_due(r.now, 0.0);
    r.blocks(60, &[(0, [0x90 | LEAD, 64, 100])]);   // 0.32 s: the vibrato swelling in
    let (on, moving, v) = r.live();
    assert!(on & 1 << LIVE_VIB != 0 && moving & 1 << LIVE_VIB != 0, "{on:b}");
    assert!(v[LIVE_PER * LIVE_VIB + 1] > 0.0 && v[LIVE_PER * LIVE_VIB + 1] < 1.0, "the vibrato's swell {}", v[LIVE_PER * LIVE_VIB + 1]);
    r.frame("160_sounds_live_vibrato");
    r.on("ph_mix");
    r.app.frame_due(r.now, 0.0);
    r.blocks(2, &[]);
    let (on, moving, v) = r.live();
    for k in [LIVE_PHASER, LIVE_ROTARY] { assert!(on & 1 << k != 0 && moving & 1 << k != 0, "{k}: {on:b}"); }
    assert_eq!(on & 1 << LIVE_FLANGER, 0, "the flanger isn't mixed in");
    // the rotary at full speed: the horn turns ~6.7 times a second once it is up to speed
    let h0 = v[LIVE_PER * LIVE_ROTARY];
    r.frame("161_sounds_live_effects");
    r.blocks(2, &[]);
    assert!(r.live().2[LIVE_PER * LIVE_ROTARY] != h0);
}

#[test]
fn a_host_that_stops_processing_stops_the_frames() {
    let mut r = Rig::new();
    r.on("l1_dest");
    r.app.frame_due(r.now, 0.0);
    r.blocks(10, &[(0, [0x90 | LEAD, 64, 100])]);
    assert!(r.app.frame_due(r.now, 1.0 / 60.0));
    // no more blocks (a plugin whose host suspended it): the values stay, the frames stop within 0.3 s
    for _ in 0..30 { r.now += 1.0 / 60.0; r.app.frame_due(r.now, 1.0 / 60.0); }
    assert!(!r.app.frame_due(r.now, 1.0 / 60.0), "frames go on with nothing coming in");
}

#[test]
fn another_channel_s_values_are_not_shown() {
    let mut r = Rig::new();
    r.on("l1_dest");
    r.app.frame_due(r.now, 0.0);
    r.blocks(10, &[(0, [0x90 | LEAD, 64, 100])]);
    assert!(r.live().0 != 0);
    // the guitar's page now: what is stored is still the lead's until the next block
    r.app.snd.inst = instruments(&r.app.song).iter().position(|(c, _)| *c == 0).unwrap();
    assert_eq!(r.app.shell.meters.live.read_for(0).on, 0);
}

/// Changing a setting (edit held) of a group with a drawing shows it big beside the group, the part it moves lit; not
/// for a setting that picks from a list (that shows its list instead). Frames 163–166.
#[test]
fn changing_a_setting_shows_its_drawing_big() {
    use noteline_core::{Key, Mods};
    let mut r = Rig::new();
    for (k, v) in [("fm", 30.0), ("fm_env", 60.0), ("fm_decay", 400.0), ("sync", 7.0), ("sync_env", 12.0), ("p_env", -5.0), ("ftype", 0.0), ("reso", 70.0)] {
        r.app.song.sound_set.insert((LEAD, format!("lead.{k}")), v);
    }
    r.synth.follow(&r.app.song);
    r.on("cutoff");
    r.app.frame_due(r.now, 0.0);
    r.blocks(30, &[(0, [0x90 | LEAD, 64, 100])]);
    for (key, frame) in [("cutoff", "163_sounds_zoom_filter"), ("decay", "164_sounds_zoom_envelope"), ("fm", "165_sounds_zoom_fm"), ("sync", "166_sounds_zoom_pitch")] {
        r.on(key);
        r.app.frame_due(r.now, 0.0);
        r.blocks(2, &[]);
        let plain = r.pixels(false);
        r.app.act_down(Key::X, Mods::default(), false, r.now);
        let big = r.pixels(false);
        r.frame(frame);
        r.app.act_up(Key::X);
        let changed = big.iter().zip(&plain).filter(|(a, b)| a != b).count();
        assert!(changed > 20_000, "{key}: the big drawing ({changed} pixels)");
    }
}

/// The third round (2026-11-26): TIMBRE, FX, AMP, MIX, CHORUS, DELAY, BBD, FORMANT, DRIFT, STEPS, VOICE, MOD and MOD 2
/// drawn (each its own drawing, redrawn as its settings change), the delay's ball bouncing from echo to echo after a
/// note, and each drum's ring with a dot on its newest hit. Frames 167–170.
#[test]
fn every_group_has_a_drawing_and_the_echoes_bounce() {
    use noteline_core::{Key, Mods};
    let mut r = Rig::new();
    for (k, v) in [("fold", 40.0), ("pd", 30.0), ("sub", 50.0), ("bits", 60.0), ("srr", 40.0), ("od", 30.0), ("comp", 60.0), ("gate", 30.0),
                   ("ch_mix", 50.0), ("d_mix", 40.0), ("d_fb", 60.0), ("d_time", 1.0), ("bbd_wow", 60.0), ("bbd_tone", 40.0), ("bbd_spread", 50.0),
                   ("fo_mix", 50.0), ("fo_vowel", 1.0), ("dr_pitch", 50.0), ("dr_filter", 40.0), ("table", 4.0), ("unison", 3.0),
                   ("vel_dest", 10.0), ("vel_depth", 50.0), ("key_dest", 10.0), ("key_depth", 40.0), ("mw_dest", 3.0), ("mw_depth", 50.0)] {
        r.app.song.sound_set.insert((LEAD, format!("lead.{k}")), v);
    }
    r.synth.follow(&r.app.song);
    r.on("fold");
    r.app.frame_due(r.now, 0.0);
    // every group on the page shown, its values in
    let page = |r: &Rig| r.live().0;
    r.blocks(20, &[(0, [0x90 | LEAD, 64, 100])]);
    for k in [LIVE_TIMBRE, LIVE_FORMANT, LIVE_DRIFT, LIVE_MOD, LIVE_MOD2] {
        assert!(page(&r) & 1 << k != 0, "{} shown", LIVE_GROUPS[k]);
    }
    r.frame("167_sounds_page2_live");
    r.on("ch_mix");
    r.app.frame_due(r.now, 0.0);
    r.blocks(2, &[]);
    for k in [LIVE_DELAY, LIVE_BBD, LIVE_VOICE, LIVE_MIX, LIVE_CHORUS, LIVE_STEPS] {
        assert!(page(&r) & 1 << k != 0, "{} shown", LIVE_GROUPS[k]);
    }
    // the delay: seconds since the note and its time; the ball moves until the echoes are done
    let [age, secs, _] = r.app.shell.meters.live.read_for(LEAD).of(LIVE_DELAY);
    assert!((age - 22.0 * 256.0 / 48000.0).abs() < 0.01, "{age}");
    assert!(secs > 0.0);
    assert!(r.live().1 & 1 << LIVE_DELAY != 0, "bouncing");
    r.frame("168_sounds_page1_live");
    // each big drawing differs from the small page
    for key in ["fold", "bits", "drive", "comp", "ch_depth", "d_fb", "bbd_wow", "fo_shift", "dr_pitch", "unison", "vel_depth", "key_depth"] {
        r.on(key);
        r.app.frame_due(r.now, 0.0);
        r.blocks(1, &[]);
        let plain = r.pixels(false);
        r.app.act_down(Key::X, Mods::default(), false, r.now);
        let big = r.pixels(false);
        r.frame(&format!("zz_zoom_{key}"));
        r.app.act_up(Key::X);
        let changed = big.iter().zip(&plain).filter(|(a, b)| a != b).count();
        assert!(changed > 15_000, "{key}: the big drawing ({changed} pixels)");
    }
    // the drums: a dot on each drum hit, none on the others
    const DRUMS: u8 = 9;
    r.app.go_to(Area::Sounds);
    r.app.snd.inst = instruments(&r.app.song).iter().position(|(c, _)| *c == DRUMS).unwrap();
    let (_, _, ps) = r.app.snd_current();
    r.app.snd.param = Some(ps.iter().position(|p| p.key == "kick_decay").unwrap());
    r.app.song.sound_set.insert((DRUMS, "drums.kick_delay".into()), 40.0);
    r.synth.follow(&r.app.song);
    r.app.frame_due(r.now, 0.0);
    r.blocks(6, &[(0, [0x90 | DRUMS, 36, 120]), (0, [0x90 | DRUMS, 38, 100]), (0, [0x90 | DRUMS, 43, 90])]);
    let l = r.app.shell.meters.live.read_for(DRUMS);
    for (k, hit) in [(0, true), (2, true), (7, true), (4, false)] { assert_eq!(l.shown(LIVE_DRUM + k), hit, "{}", DRUM_KINDS[k]); }
    assert!(l.shown(LIVE_KIT), "the kit's echoes");
    r.frame("169_sounds_drums_live");
    r.app.act_down(Key::X, Mods::default(), false, r.now);
    r.frame("170_sounds_zoom_kick");
    r.app.act_up(Key::X);
}
