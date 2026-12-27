//! The SOUNDS page with the real engine: keys change the song's settings, undo / text keep them, the
//! synth plays them, and frames of the page go to target/frames.

use noteline_core::app::{Area, Focus};
use noteline_core::model::{Song, MASTER_CH};
use noteline_core::sound::{instruments, value};
use noteline_core::{view, App, Canvas, Key, Mods};
use noteline_synth::{params, Synth};

struct User { app: App, now: f64 }
impl User {
    fn new() -> User {
        let mut app = App::new(Song::metal_demo());
        app.shell.sound_on = true;
        app.shell.sound_params = params; app.shell.sound_arts = noteline_synth::articulations; app.shell.shapes = noteline_synth::SHAPES;
        User { app, now: 1.0 }
    }
    fn press_m(&mut self, k: Key, m: Mods) { self.app.act_down(k, m, false, self.now); self.app.act_up(k); self.now += 0.01; }
    fn press(&mut self, k: Key) { self.press_m(k, Mods::default()); }
    fn alt(&mut self, k: Key) { self.press_m(k, Mods { alt: true, ..Mods::default() }); }
    fn hold(&mut self, h: Key, keys: &[Key]) {
        self.app.act_down(h, Mods::default(), false, self.now);
        for k in keys { self.press(*k); }
        self.app.act_up(h);
    }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
    /// The setting under the cursor and its value.
    fn here(&self) -> (&'static str, f32) {
        let (ch, name, ps) = self.app.snd_current();
        let p = &ps[self.app.snd.param.unwrap()];
        (p.key, value(&self.app.song, ch, name, p))
    }
}

fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt() }

/// One note on `ch` through a synth following `song`, its level.
fn level(song: &Song, ch: u8, note: u8) -> f32 {
    let mut s = Synth::new(48000.0);
    s.follow(song);
    let (mut l, mut r) = (vec![0.0; 24000], vec![0.0; 24000]);
    s.render_events(&mut l, &mut r, &[(0, [0x90 | ch, note, 110]), (12000, [0x80 | ch, note, 0])]);
    rms(&l).max(rms(&r))
}

#[test]
fn the_demo_lists_its_instruments_then_the_master() {
    let song = Song::metal_demo();
    assert_eq!(instruments(&song), vec![(9, "drums"), (0, "guitar"), (1, "bass"), (2, "lead"), (MASTER_CH, "master")]);
    for s in ["lead", "guitar", "bass", "drums", "master"] {
        for p in params(s, 0) {
            assert!(p.min <= p.default && p.default <= p.max, "{s}.{}", p.key);
            assert!(p.step > 0.0);
        }
    }
}

#[test]
fn alt6_opens_the_page_and_x_arrows_change_a_setting() {
    let mut u = User::new();
    u.alt(Key::Digit(6));
    assert_eq!(u.app.focus, Focus::Sounds);
    u.frame("60_sounds_drums");
    u.press(Key::Down);                                  // the guitar
    assert_eq!(u.app.snd_current().1, "guitar");
    u.press(Key::Right);                                 // PRESET first
    assert_eq!(u.here(), ("preset", 0.0));
    u.press(Key::Right);                                 // OSC: WAVE
    assert_eq!(u.here(), ("wave", 0.0));
    u.press(Key::Down); u.press(Key::Down);              // DETUNE
    assert_eq!(u.here(), ("detune", 12.0));
    for _ in 0..3 { u.press(Key::Down); }               // past WIDTH and DOUBLE, on into ENVELOPE below
    assert_eq!(u.here().0, "attack");
    u.press(Key::Left);                                  // FILTER 2 (five groups to a line)
    assert_eq!(u.here().0, "base");
    for _ in 0..6 { u.press(Key::Down); }               // through FILTER 2, on into AMP below
    assert_eq!(u.here(), ("drive", 45.0));
    u.hold(Key::X, &[Key::Left, Key::Left, Key::Down]);   // -0.5 -0.5 -5
    assert_eq!(u.here(), ("drive", 39.0));
    assert!(u.app.song.to_text().contains("set 0 guitar.drive 39"));
    u.frame("61_sounds_guitar");
    // one undo step for the whole hold, and it comes back with redo
    u.press_m(Key::Z, Mods { cmd: true, ..Mods::default() });
    assert_eq!(u.here().1, 45.0);
    assert!(u.app.song.sound_set.is_empty());
    u.press_m(Key::Z, Mods { cmd: true, shift: true, ..Mods::default() });
    assert_eq!(u.here().1, 39.0);
    // the text keeps it
    assert_eq!(Song::from_text(&u.app.song.to_text()).unwrap(), u.app.song);
    // Backspace: the default again (dropped from the song)
    u.press(Key::Backspace);
    assert_eq!(u.here().1, 45.0);
    assert!(u.app.song.sound_set.is_empty());
    // the walk: down the AMP group, on below it to TIMBRE (the second page: the page turns), LFO 1 under it, and back up
    for _ in 0..4 { u.press(Key::Down); }
    assert_eq!(u.here().0, "cabinet");
    u.press(Key::Down);
    assert_eq!(u.here().0, "body");
    u.press(Key::Down);
    assert_eq!(u.here().0, "fold", "TIMBRE under AMP, on the next page");
    // TIMBRE · FM 2 · PHASER · FLANGER · WAH on one line, ROTARY · OSC 4 · WIND · FORMANT · DRIFT under it (BBD went up
    // beside DELAY, 2026-11-27), BREATH · FX under that, then the LFOs
    for k in ["fm2", "ph_mix", "fl_mix", "wah_mix"] { u.press(Key::Right); assert_eq!(u.here().0, k); }
    for _ in 0..4 { u.press(Key::Left); }
    for _ in 0..5 { u.press(Key::Down); }
    assert_eq!(u.here().0, "rot_mix", "ROTARY under TIMBRE");
    for k in ["o4_level", "wi_level", "fo_mix", "dr_pitch"] { u.press(Key::Right); assert_eq!(u.here().0, k); }
    for _ in 0..4 { u.press(Key::Left); }
    for _ in 0..4 { u.press(Key::Down); }
    assert_eq!(u.here().0, "br_level", "BREATH under ROTARY");
    u.frame("61_sounds_guitar_page2");
    // FX, CROSSFADE, MOD and MOD 2 beside it (the modulation page keeps to the LFOs, the envelopes and their targets)
    for k in ["bits", "xf_mode", "vel_dest", "key_dest"] { u.press(Key::Right); assert_eq!(u.here().0, k); }
    for _ in 0..4 { u.press(Key::Left); }
    for _ in 0..7 { u.press(Key::Down); }
    assert_eq!(u.here().0, "l1_dest", "LFO 1 under BREATH");
    u.frame("61_sounds_guitar_page3");
    // LFO 1 · → · LFO 2 · → · LFO 3 · → on one line, the envelopes on the next; the targets go nowhere (DEST off): passed over
    for _ in 0..6 { u.press(Key::Down); }
    assert_eq!(u.here().0, "e1_dest", "ENV 1 under LFO 1");
    u.press(Key::Up);
    for k in ["l2_fade", "l3_fade", "l3_fade"] { u.press(Key::Right); assert_eq!(u.here().0, k); }
    u.press(Key::Down);                                  // the line below: the same place across
    assert_eq!(u.here().0, "e3_dest");
    u.press(Key::Left); u.press(Key::Left);
    assert_eq!(u.here().0, "e1_dest");
    for _ in 0..6 { u.press(Key::Up); }
    assert_eq!(u.here().0, "l1_dest");
    u.press(Key::Up);
    assert_eq!(u.here().0, "br_sustain");
    for _ in 0..7 { u.press(Key::Up); }
    assert_eq!(u.here().0, "rot_width");
    for _ in 0..3 { u.press(Key::Up); }
    u.press(Key::Up);
    assert_eq!(u.here().0, "sub_wave");
    for _ in 0..5 { u.press(Key::Up); }
    assert_eq!(u.here().0, "body");
    u.press(Key::Right);                                 // CHORUS, as far down as it goes
    assert_eq!(u.here().0, "ch_depth");
    u.press(Key::Left); u.press(Key::Left);
    assert_eq!(u.app.snd.param, None, "back on the list");
    u.press(Key::Escape);
    assert_eq!(u.app.focus, Focus::Pattern);
}

#[test]
fn the_synth_plays_the_settings() {
    let base = Song::metal_demo();
    let mut quiet = base.clone();
    quiet.sound_set.insert((0, "guitar.volume".into()), -20.0);
    let (a, b) = (level(&base, 0, 40), level(&quiet, 0, 40));
    assert!((b / a - 0.1).abs() < 0.03, "-20 dB: {a} → {b}");
    let mut no_kick = base.clone();
    no_kick.sound_set.insert((9, "drums.kick_level".into()), -30.0);
    assert!(level(&no_kick, 9, 36) < level(&base, 9, 36) * 0.1);
    let mut loud = base.clone();
    loud.sound_set.insert((MASTER_CH, "master.volume".into()), -12.0);
    assert!(level(&loud, 2, 76) < level(&base, 2, 76) * 0.5);
    // a change while playing reaches the next block
    let mut s = Synth::new(48000.0);
    s.follow(&base);
    let (mut l, mut r) = (vec![0.0; 4800], vec![0.0; 4800]);
    s.render_events(&mut l, &mut r, &[(0, [0x90, 40, 110])]);
    let before = rms(&l[2400..]);
    s.follow(&quiet);
    s.render_events(&mut l, &mut r, &[]);
    assert!(rms(&l[2400..]) < before * 0.2);
}

#[test]
fn enter_holds_a_test_note_on_the_instrument() {
    let mut u = User::new();
    u.alt(Key::Digit(6));
    u.press(Key::Right); u.press(Key::Right);             // drums: past KIT (its PRESET first) to KICK LEVEL
    u.app.act_down(Key::Enter, Mods::default(), false, u.now);
    u.now += 0.1;
    u.app.update(u.now);
    let on = u.app.player.drain(u.now);
    assert_eq!(on.iter().map(|e| e.msg).collect::<Vec<_>>(), vec![[0x99, 36, 110]]);
    u.app.act_up(Key::Enter);
    let off = u.app.player.drain(u.now + 0.1);
    assert_eq!(off.iter().map(|e| e.msg[0] & 0xF0).collect::<Vec<_>>(), vec![0x80]);
    // each drum's group plays its own key: the hat, under the kick (seven groups to a line)
    for _ in 0..7 { u.press(Key::Down); }                            // past KICK's rows, on into HAT
    assert_eq!(u.here().0, "hat_level");
    u.frame("64_sounds_drum_variations");
    u.press(Key::Enter);
    let ev = u.app.player.drain(u.now + 0.1);
    assert!(ev.iter().any(|e| e.msg == [0x99, 43, 110]));
}

#[test]
fn master_page_and_tab_order() {
    let mut u = User::new();
    u.app.go_to(Area::Sounds);
    for _ in 0..4 { u.press(Key::Down); }
    assert_eq!(u.app.snd_current().1, "master");
    u.press(Key::Right);
    assert_eq!(u.here(), ("rev_on", 1.0));               // the reverb's ON first, then its TYPE
    u.press(Key::Down);
    assert_eq!(u.here(), ("rev_type", 0.0));
    u.press(Key::Down);
    u.hold(Key::X, &[Key::Down]);                        // SIZE -10
    assert_eq!(u.here(), ("room", 72.0));
    u.frame("62_sounds_master");
    assert!(u.app.song.to_text().contains("set master master.room 72"));
    // Tab: files → sounds → mixer → RHY → pattern
    u.app.go_to(Area::Files);
    u.press(Key::Tab);
    assert_eq!(u.app.focus, Focus::Sounds);
    u.press(Key::Tab);
    assert_eq!(u.app.focus, Focus::Mixer);
    u.press(Key::Tab);
    assert_eq!(u.app.focus, Focus::Rhythm);
    u.press(Key::Tab);
    assert_eq!(u.app.focus, Focus::Pattern);
}

#[test]
fn help_lists_the_sounds_page() {
    let mut u = User::new();
    u.press(Key::H);
    u.frame("63_help_with_sounds");     // debug asserts catch a line that doesn't fit
}

#[test]
fn every_wave_filter_fm_chorus_and_compressor_sounds_and_stays_in_range() {
    let base = Song::metal_demo();
    let render = |song: &Song, ch: u8, note: u8| {
        let mut s = Synth::new(48000.0);
        s.follow(song);
        let (mut l, mut r) = (vec![0.0; 24000], vec![0.0; 24000]);
        s.render_events(&mut l, &mut r, &[(0, [0x90 | ch, note, 120]), (12000, [0x80 | ch, note, 0])]);
        assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() <= 1.0));
        rms(&l).max(rms(&r))
    };
    for (key, values) in [("wave", 0..5), ("o3_wave", 0..5), ("ftype", 0..3)] {
        for v in values {
            let mut s = base.clone();
            s.sound_set.insert((2, format!("lead.{key}")), v as f32);
            assert!(render(&s, 2, 76) > 0.005, "lead {key} {v}");
        }
    }
    for (k, v) in [("lead.fm", 100.0), ("lead.ch_mix", 100.0), ("lead.comp", 100.0), ("lead.pw", 5.0)] {
        let mut s = base.clone();
        s.sound_set.insert((2, k.into()), v);
        assert!(render(&s, 2, 76) > 0.005, "{k}");
    }
    let mut s = base.clone();
    s.sound_set.insert((MASTER_CH, "master.comp".into()), 100.0);
    s.sound_set.insert((9, "drums.comp".into()), 100.0);
    assert!(render(&s, 9, 36) > 0.005);
}

#[test]
fn the_new_sounds_play_from_a_column() {
    let mut u = User::new();
    for (name, note) in [("clean", 52u8), ("fretless", 33), ("synth", 76)] {
        let mut song = Song::metal_demo();
        song.tracks[6].sound = noteline_core::model::SOUNDS.iter().position(|s| *s == name).unwrap() as u8;
        assert!(level(&song, 2, note) > 0.01, "{name}");
        assert_eq!(Song::from_text(&song.to_text()).unwrap().tracks[6].sound, song.tracks[6].sound);
        if name == "clean" {
            u.app.song = song;
            u.app.go_to(Area::Sounds);
            for _ in 0..3 { u.press(Key::Down); }
            assert_eq!(u.app.snd_current().1, "clean");
            u.press(Key::Right);
            u.frame("64_sounds_clean");
        }
    }
}

/// A plain sine on channel 2 (the demo's lead column made a "synth" with its effects off).
fn sine_song(glide_ms: f32) -> Song {
    let mut s = Song::metal_demo();
    s.tracks[6].sound = noteline_core::model::SOUNDS.iter().position(|x| *x == "synth").unwrap() as u8;
    for (k, v) in [("fm", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 0.0), ("vibrato", 0.0), ("detune", 0.0), ("drive", 1.0), ("cutoff", 12000.0), ("release", 5.0), ("glide", glide_ms)] {
        s.sound_set.insert((2, format!("synth.{k}")), v);
    }
    s
}
/// The frequency of `x` from its rising zero crossings.
fn freq(x: &[f32], sr: f32) -> f32 {
    let ups: Vec<usize> = x.windows(2).enumerate().filter(|(_, w)| w[0] <= 0.0 && w[1] > 0.0).map(|(i, _)| i).collect();
    (ups.len() - 1) as f32 / ((ups[ups.len() - 1] - ups[0]) as f32 / sr)
}

#[test]
fn pitch_bend_and_glide_move_the_pitch() {
    let sr = 48000.0;
    let mut s = Synth::new(sr);
    s.follow(&sine_song(0.0));
    let (mut l, mut r) = (vec![0.0; 9600], vec![0.0; 9600]);
    s.render_events(&mut l, &mut r, &[(0, [0x92, 69, 110])]);
    let f0 = freq(&l[4800..], sr);
    assert!((f0 - 440.0).abs() < 3.0, "{f0}");
    let up = 8192u16 + 8191 / 12 * 2;                                   // +2 semitones
    s.render_events(&mut l, &mut r, &[(0, [0xE2, (up & 127) as u8, (up >> 7) as u8])]);
    let f1 = freq(&l[4800..], sr);
    assert!((f1 / 440.0 - 2f32.powf(2.0 / 12.0)).abs() < 0.01, "bent: {f1}");
    // glide: a legato note starts near the last one and gets there
    let mut s = Synth::new(sr);
    s.follow(&sine_song(300.0));
    let (mut l, mut r) = (vec![0.0; 48000], vec![0.0; 48000]);
    s.render_events(&mut l, &mut r, &[(0, [0x92, 57, 110]), (9600, [0x82, 57, 0]), (9600, [0x92, 69, 110])]);
    let early = freq(&l[9700..10900], sr);
    let late = freq(&l[40000..], sr);
    assert!(early < 330.0, "starts low, gliding: {early}");
    assert!((late - 440.0).abs() < 3.0, "arrives: {late}");
    // without glide it jumps
    let mut s = Synth::new(sr);
    s.follow(&sine_song(0.0));
    s.render_events(&mut l, &mut r, &[(0, [0x92, 57, 110]), (9600, [0x82, 57, 0]), (9600, [0x92, 69, 110])]);
    assert!((freq(&l[9700..10900], sr) - 440.0).abs() < 8.0);
}

#[test]
fn palm_mute_chokes_and_a_dead_note_is_gone_at_once() {
    let song = Song::metal_demo();                             // channel 0: the guitar
    let tail = |pre: &[[u8; 3]]| {
        let mut s = Synth::new(48000.0);
        s.follow(&song);
        let (mut l, mut r) = (vec![0.0; 24000], vec![0.0; 24000]);
        let mut ev: Vec<(usize, [u8; 3])> = pre.iter().map(|m| (0, *m)).collect();
        ev.push((0, [0x90, 40, 110]));
        s.render_events(&mut l, &mut r, &ev);
        (rms(&l[..2400]), rms(&l[9600..19200]))                // the attack, and 200–400 ms in (still held)
    };
    let open = tail(&[]);
    let muted = tail(&[[0xB0, 20, 127]]);
    let dead = tail(&[[0xB0, 21, 127]]);
    assert!(muted.1 < open.1 * 0.6, "palm mute rings less: {open:?} {muted:?}");
    assert!(muted.0 > 0.01, "but it still hits");
    assert!(dead.1 < open.1 * 0.05 && dead.0 > 0.005, "dead: a chk, then nothing: {dead:?}");
    // the articulation sticks to the note struck, the next note is open again
    let mut s = Synth::new(48000.0);
    s.follow(&song);
    let (mut l, mut r) = (vec![0.0; 24000], vec![0.0; 24000]);
    s.render_events(&mut l, &mut r, &[(0, [0xB0, 21, 127]), (0, [0x90, 40, 110]), (100, [0xB0, 21, 0]), (100, [0x90, 47, 110])]);
    assert!(rms(&l[9600..19200]) > open.1 * 0.3, "the second note rings");
}

#[test]
fn every_drum_kind_sounds_in_all_four_octaves() {
    let song = Song::metal_demo();                             // channel 9: drums
    for note in 24u8..72 {
        let l = level(&song, 9, note);
        assert!(l > 0.002, "{} ({note}): {l}", noteline_core::sound::drum_name(note));
    }
    // a kind's level covers its variations (57: the small china)
    let mut quiet = song.clone();
    quiet.sound_set.insert((9, "drums.china_level".into()), -30.0);
    assert!(level(&quiet, 9, 57) < level(&song, 9, 57) * 0.1);
}

#[test]
fn the_mixer_page_edits_the_same_settings_mutes_channels_and_shows_live_levels() {
    use noteline_core::sound::{meter, strip_rows, MixRow};
    let mut u = User::new();
    u.alt(Key::Digit(7));
    assert_eq!(u.app.focus, Focus::Mixer);
    assert_eq!(u.app.mix_current().1, "drums");
    // a channel's strip: its mix settings, then mute and solo; the master's: its own, no mute
    let (ch, _, ps) = u.app.mix_current();
    let keys: Vec<String> = strip_rows(ch, ps).iter().map(|r| match r { MixRow::Param(i, _) => ps[*i].key.to_string(), MixRow::Mute => "mute".into(), MixRow::Solo => "solo".into() }).collect();
    assert_eq!(keys, ["volume", "pan", "reverb", "comp", "mute", "solo"]);
    let gtr = params("guitar", 0);
    assert_eq!(strip_rows(0, gtr).len(), 7, "a tonal sound has a delay too");
    let master = strip_rows(MASTER_CH, params("master", 0));
    assert!(master.iter().all(|r| matches!(r, MixRow::Param(..))) && master.len() == 4);

    // → guitar, ↓ PAN, X+→: pan right 5, the same setting as on the SOUNDS page
    u.press(Key::Right);
    assert_eq!(u.app.mix_current().1, "guitar");
    u.press(Key::Down);
    u.hold(Key::X, &[Key::Right, Key::Right]);
    assert!(u.app.song.to_text().contains("set 0 guitar.pan 10"));
    u.press(Key::Backspace);
    assert!(!u.app.song.to_text().contains("guitar.pan"));
    // ↑ VOLUME, X+↓: -5 dB; → bass keeps the row
    u.press(Key::Up);
    u.hold(Key::X, &[Key::Down]);
    assert!(u.app.song.to_text().contains("set 0 guitar.volume -5"));
    u.press(Key::Right);
    assert_eq!((u.app.mix_current().1, u.app.mix.row), ("bass", 0));
    // down to MUTE (the delay row is there on bass too), ENTER: every column on channel 2 muted
    for _ in 0..5 { u.press(Key::Down); }
    assert_eq!(strip_rows(1, params("bass", 0))[u.app.mix.row], MixRow::Mute);
    u.press(Key::Enter);
    assert!(u.app.song.tracks.iter().filter(|t| t.ch == 1).all(|t| t.mute));
    // Alt+S on any row solos it; again: off
    u.alt(Key::S);
    assert!(u.app.song.tracks.iter().filter(|t| t.ch == 1).all(|t| t.solo));
    u.alt(Key::S);
    assert!(u.app.song.tracks.iter().all(|t| !t.solo));

    // the meters: a synth sharing them shows what each channel plays, then they fall
    let mut s = Synth::new(48000.0);
    s.share_meters(&u.app.shell.meters);
    s.follow(&u.app.song);
    let (mut l, mut r) = (vec![0.0; 4800], vec![0.0; 4800]);
    s.render_events(&mut l, &mut r, &[(0, [0x99, 36, 110]), (0, [0x90, 40, 110]), (0, [0x92, 64, 100])]);
    for ch in [9u8, 0, 2, MASTER_CH] { assert!(meter(&u.app.shell.meters, ch) > 0.01, "ch {ch}: {}", meter(&u.app.shell.meters, ch)); }
    assert_eq!(meter(&u.app.shell.meters, 1), 0.0, "bass played nothing");
    u.app.go_to(Area::Mixer);
    u.press(Key::Left); u.press(Key::Up);                 // guitar, COMP
    u.frame("65_mixer");
    let before = meter(&u.app.shell.meters, 9);
    s.render_events(&mut l, &mut r, &[(0, [0x89, 36, 0]), (0, [0x80, 40, 0]), (0, [0x82, 64, 0])]);
    for _ in 0..20 { s.render_events(&mut l, &mut r, &[]); }   // 2 s of quiet
    assert!(meter(&u.app.shell.meters, 9) < before * 0.2);
}

#[test]
fn without_the_engine_there_is_no_mixer_page() {
    let mut app = App::new(Song::metal_demo());
    app.act_down(Key::Digit(7), Mods { alt: true, ..Mods::default() }, false, 1.0);
    assert_eq!(app.focus, Focus::Pattern);
}

/// Brightness: the energy of the first difference over the energy (more highs, more of it).
fn bright(x: &[f32]) -> f32 { let d: f32 = x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum(); d / x.iter().map(|v| v * v).sum::<f32>().max(1e-12) }

#[test]
fn a_cc_drives_a_built_in_sound_setting_over_its_range() {
    use noteline_core::sound::{cc_param, long_name, CC_KEYS};
    // every CC number is used once per sound, and none is 20 / 21 (palm mute, dead note) or 120+
    for s in ["lead", "guitar", "bass", "drums", "clean", "fretless", "synth"] {
        for (n, _) in CC_KEYS { assert!(n != 20 && n != 21 && n != 22 && n < 120); let _ = cc_param(params(s, 0), n); }
    }
    assert_eq!(long_name(&params("guitar", 0)[cc_param(params("guitar", 0), 94).unwrap()]), "delay mix");
    assert_eq!(params("drums", 0)[cc_param(params("drums", 0), 74).unwrap()].key, "tone");
    let song = Song::metal_demo();
    let render = |cc: &[(u8, u8)]| {
        let mut s = Synth::new(48000.0);
        s.follow(&song);
        let mut ev: Vec<(usize, [u8; 3])> = cc.iter().map(|(n, v)| (0, [0xB2, *n, *v])).collect();   // lead, ch 3
        ev.push((0, [0x92, 64, 110]));
        let (mut l, mut r) = (vec![0.0; 12000], vec![0.0; 12000]);
        s.render_events(&mut l, &mut r, &ev);
        l
    };
    let (dark, open) = (render(&[(74, 0)]), render(&[(74, 127)]));
    assert!(bright(&open) > bright(&dark) * 1.5, "cutoff: {} vs {}", bright(&open), bright(&dark));
    let quiet = render(&[(7, 0)]);
    assert!(rms(&quiet) < rms(&render(&[])) * 0.1, "CC 7 = 0: volume all the way down");
    // a CC still on the song's settings when the song changes them
    let mut s = Synth::new(48000.0);
    s.follow(&song);
    s.render_events(&mut vec![0.0; 64], &mut vec![0.0; 64], &[(0, [0xB2, 7, 0])]);
    let mut louder = song.clone();
    louder.sound_set.insert((2, "lead.drive".into()), 50.0);
    s.follow(&louder);
    let (mut l, mut r) = (vec![0.0; 12000], vec![0.0; 12000]);
    s.render_events(&mut l, &mut r, &[(0, [0x92, 64, 110])]);
    assert!(rms(&l) < rms(&render(&[])) * 0.1, "the CC'd volume stays down");
}

#[test]
fn a_cc_column_on_a_sound_channel_names_what_it_drives_and_plays_it() {
    use noteline_core::model::{Track, TrackKind, Voice};
    let mut u = User::new();
    // a CC 74 column on the lead's channel, a sweep from closed to open over the bar
    u.app.song.tracks.push(Track { kind: TrackKind::Cc(74), ..Track::notes(0, 2) });
    for p in &mut u.app.song.patterns { p.push(Voice::from_points(&[(0.0, 0, 0), (15.0, 127, 0)])); }
    let last = u.app.song.tracks.len() - 1;
    assert_eq!(u.app.cc_target(last).map(|(s, p)| (s, p.key)), Some(("lead", "cutoff")));
    u.app.song.tracks[last].kind = TrackKind::Cc(3);
    assert!(u.app.cc_target(last).is_none(), "CC 3 drives nothing");
    u.app.song.tracks[last].kind = TrackKind::Cc(74);
    u.press_m(Key::V, Mods { shift: true, ..Mods::default() });   // the 8th column: the second view
    assert_eq!(u.app.cur_v, last);
    u.frame("66_cc_drives_cutoff");
    u.app.go_to(Area::Tracks);
    u.frame("67_tracks_cc_target");
    // played: the CCs go to the synth (not out as MIDI) and open the lead's filter
    let mut s = Synth::new(48000.0);
    s.follow(&u.app.song);
    u.app.go_to(Area::Pattern);
    u.press(Key::Space);
    let mut ev = vec![];
    for i in 1..=200 { let t = u.now + i as f64 * 0.01; u.app.player.schedule(&u.app.song, t); ev.extend(u.app.player.drain(t)); }
    let ccs: Vec<_> = ev.iter().filter(|e| e.msg[0] == 0xB2 && e.msg[1] == 74).collect();
    assert!(ccs.len() > 20 && ccs.iter().all(|e| s.takes(&e.msg)));
}

#[test]
fn j_and_arrows_walk_the_page_map() {
    use noteline_core::app::TrkField;
    let mut u = User::new();
    for _ in 0..3 { u.press(Key::Right); }                    // column 4: guitar
    assert_eq!(u.app.cur_v, 3);
    u.hold(Key::J, &[Key::Right]);                            // → its row on the tracks page
    assert_eq!((u.app.focus, u.app.trk.cur, u.app.trk.field), (Focus::Tracks, 3, TrkField::Sound));
    u.hold(Key::J, &[Key::Down]);                             // ↓ its mixer strip (MIX is below TRK)
    assert_eq!((u.app.focus, u.app.mix_current().1), (Focus::Mixer, "guitar"));
    u.hold(Key::J, &[Key::Up]);                               // ↑ back to its row
    assert_eq!((u.app.focus, u.app.trk.cur), (Focus::Tracks, 3));
    u.hold(Key::J, &[Key::Left]);                             // ← the column
    assert_eq!((u.app.focus, u.app.cur_v), (Focus::Pattern, 3));
    u.hold(Key::J, &[Key::Up]);                               // SND is above PAT: the column's instrument
    assert_eq!((u.app.focus, u.app.snd_current().1), (Focus::Sounds, "guitar"));
    u.hold(Key::J, &[Key::Down]);
    assert_eq!((u.app.focus, u.app.cur_v), (Focus::Pattern, 3));
    u.hold(Key::J, &[Key::Down]);                             // ↓ PLAY, ↑ back
    assert_eq!(u.app.area(), noteline_core::app::Area::Play);
    u.hold(Key::J, &[Key::Up]);
    assert_eq!(u.app.focus, Focus::Pattern);
    u.hold(Key::J, &[Key::Left]);
    assert_eq!(u.app.focus, Focus::Sequence);
    u.hold(Key::J, &[Key::Right]);
    assert_eq!(u.app.focus, Focus::Pattern);
    // from the mixer ←: PLAY beside it; → back
    u.app.go_to(Area::Mixer);
    u.hold(Key::J, &[Key::Left]);
    assert_eq!(u.app.area(), Area::Play);
    u.hold(Key::J, &[Key::Right]);
    assert_eq!(u.app.focus, Focus::Mixer);
    // from the bass's SOUNDS page down: the bass column; from its mixer strip up: its tracks row
    u.app.go_to(Area::Sounds);
    u.app.snd.inst = 2;
    u.hold(Key::J, &[Key::Down]);
    assert_eq!((u.app.focus, u.app.song.tracks[u.app.cur_v].ch), (Focus::Pattern, 1));
    u.app.go_to(Area::Mixer);
    u.app.mix.inst = 2;
    u.hold(Key::J, &[Key::Up]);
    assert_eq!((u.app.focus, u.app.song.tracks[u.app.trk.cur].ch), (Focus::Tracks, 1));
    u.hold(Key::J, &[Key::Left]);                             // ← its column
    assert_eq!((u.app.focus, u.app.song.tracks[u.app.cur_v].ch), (Focus::Pattern, 1));
    // J alone does nothing, plain arrows while J is down don't move
    let v = u.app.cur_v;
    u.press(Key::J);
    assert_eq!((u.app.focus, u.app.cur_v), (Focus::Pattern, v));
}

#[test]
fn popups_show_the_choices_while_x_is_held() {
    use noteline_core::model::{Track, TrackKind, Voice};
    use noteline_core::view::popup;
    let mut u = User::new();
    // a CC column on the lead's channel: J+→ goes to its CC field, X shows what each number drives
    u.app.song.tracks.push(Track { kind: TrackKind::Cc(74), ..Track::notes(0, 2) });
    for p in &mut u.app.song.patterns { p.push(Voice::from_points(&[(0.0, 0, 0), (15.0, 127, 0)])); }
    let last = u.app.song.tracks.len() - 1;
    u.press_m(Key::V, Mods { shift: true, ..Mods::default() });   // the 8th column: the second view
    u.hold(Key::J, &[Key::Right]);
    assert_eq!((u.app.focus, u.app.trk.cur), (Focus::Tracks, last));
    assert!(popup(&u.app).is_none(), "only while X is held");
    u.app.act_down(Key::X, Mods::default(), false, u.now);
    let p = popup(&u.app).unwrap();
    assert_eq!(p.title, "CC → lead");
    assert_eq!(p.items[p.cur], ("74".to_string(), "cutoff".to_string()));
    assert!(p.items.iter().any(|(n, d)| n == "94" && d == "delay mix"));
    u.frame("68_popup_cc");
    u.press(Key::Up);                                         // X+↑: the next one offered
    assert_eq!(u.app.song.tracks[last].cc(), Some(75));
    u.press(Key::Down); u.press(Key::Down);
    assert_eq!(u.app.song.tracks[last].cc(), Some(73));
    u.press(Key::Right);                                      // X+→: one number, even one that drives nothing
    assert_eq!(u.app.song.tracks[last].cc(), Some(74));
    u.press(Key::Up);
    u.app.act_up(Key::X);
    // J+↑ from the CC column: the setting it drives
    u.app.go_to(Area::Pattern);
    u.app.cur_v = last;
    u.hold(Key::J, &[Key::Up]);
    assert_eq!(u.app.focus, Focus::Sounds);
    let (_, name, ps) = u.app.snd_current();
    assert_eq!((name, ps[u.app.snd.param.unwrap()].key), ("lead", "decay"));
    // a channel with no built-in sound: the usual MIDI names
    u.app.song.tracks[last].ch = 5;
    assert_eq!(u.app.cc_choices(last).iter().find(|(n, _)| *n == 64).map(|c| c.1.as_str()), Some("sustain"));

    // SOUNDS: a setting with names (the guitar's wave), X+↑↓ one name at a time
    u.app.go_to(Area::Sounds);
    u.app.snd.inst = 1; u.app.snd.param = None;
    u.press(Key::Right); u.press(Key::Right);
    assert_eq!(u.here().0, "wave");
    u.app.act_down(Key::X, Mods::default(), false, u.now);
    assert_eq!(popup(&u.app).map(|p| (p.items.len(), p.cur)), Some((27, 0)));
    u.press(Key::Up);
    assert_eq!(u.here(), ("wave", 1.0));
    u.frame("69_popup_wave");
    u.app.act_up(Key::X);

    // the pattern: an fx slot's kinds
    u.app.go_to(Area::Pattern);
    u.app.cur_v = 3; u.app.set_row(0);
    u.alt(Key::Right);
    u.press(Key::X);                                          // adds one
    u.app.act_down(Key::X, Mods::default(), false, u.now);
    assert_eq!(popup(&u.app), None, "X + arrows change the value: no list of kinds in the way");
    u.press_m(Key::Up, Mods { shift: true, ..Mods::default() });   // A+X+↑ (Shift): the next kind
    assert_eq!(u.app.note_at().unwrap().fx[0].kind, noteline_core::model::FxKind::Cha);
    u.app.act_up(Key::X);
    u.press(Key::X);                                          // X tapped on it: the kinds map
    assert_eq!(noteline_core::view::fx_map_shown(&u.app), Some((0, 2)));
    u.frame("70_popup_fx");
    u.press(Key::Escape);
    assert_eq!(u.app.fx_map, None);
}

#[test]
fn headers_name_the_columns_and_a_cc_rows_sound_field_picks_the_number() {
    use noteline_core::app::TrkField;
    use noteline_core::model::{Track, TrackKind, Voice};
    use noteline_core::view::popup;
    let mut u = User::new();
    u.frame("74_headers_sound");
    // automatic names: the sound's three letters and which one (the metal demo: drums ×3, guitar ×2, bass, lead)
    let names: Vec<String> = (0..u.app.song.tracks.len()).map(|i| u.app.song.track_name(i)).collect();
    assert_eq!(&names[..4], ["DRM1", "DRM2", "DRM3", "GTR1"]);
    u.press(Key::I);
    for _ in 0..6 { u.press(Key::Down); }
    u.press(Key::O);
    u.press(Key::V); u.press(Key::V);
    u.frame("75_overview_sounds_locks");
    u.press(Key::V);
    // a CC column: its SOUND field (what the number drives) picks the number, like the CC field
    u.app.song.tracks.push(Track { kind: TrackKind::Cc(74), ..Track::notes(0, 2) });
    for p in &mut u.app.song.patterns { p.push(Voice::from_points(&[(0.0, 0, 0)])); }
    let last = u.app.song.tracks.len() - 1;
    u.app.go_to(Area::Tracks);
    u.app.trk.cur = last; u.app.trk.field = TrkField::Sound;
    u.app.act_down(Key::X, Mods::default(), false, u.now);
    let p = popup(&u.app).unwrap();
    assert_eq!(p.items[p.cur].1, "cutoff");
    u.press(Key::Up);
    assert_eq!(u.app.song.tracks[last].cc(), Some(75));
    u.frame("76_popup_from_sound_field");
    u.app.act_up(Key::X);
}

#[test]
fn j_goes_from_a_drum_note_to_its_setting_and_back_and_from_a_cc_driven_setting_to_its_column() {
    use noteline_core::model::{Track, TrackKind, Voice};
    let mut u = User::new();
    u.app.cur_v = 1; u.app.set_row(4);                        // the snare on beat 2
    u.hold(Key::J, &[Key::Up]);                              // SND above PAT: its setting
    assert_eq!(u.app.focus, Focus::Sounds);
    let (_, _, ps) = u.app.snd_current();
    assert_eq!(ps[u.app.snd.param.unwrap()].group, "SNARE");
    u.press(Key::Down);                                      // another snare setting
    u.app.cur_v = 0; u.app.set_row(0);
    u.hold(Key::J, &[Key::Down]);
    assert_eq!(u.app.focus, Focus::Pattern);
    assert_eq!(u.app.cur_v, 1, "a column with a snare note");   // back on a snare note
    let n = u.app.note_at().unwrap();
    assert_eq!(n.midi, Song::metal_demo().patterns[0][1].notes.values().next().unwrap().midi);
    // a CC column driving the lead's cutoff: the setting says so, and ← ← lands on the column
    u.app.song.tracks.push(Track { kind: TrackKind::Cc(74), ..Track::notes(0, 2) });
    for p in &mut u.app.song.patterns { p.push(Voice::from_points(&[(0.0, 64, 0)])); }
    let cc = u.app.song.tracks.len() - 1;
    u.app.go_to(Area::Sounds);
    u.app.snd.inst = instruments(&u.app.song).iter().position(|(_, s)| *s == "lead").unwrap();
    let (ch, _, ps) = u.app.snd_current();
    let cut = ps.iter().position(|p| p.key == "cutoff").unwrap();
    u.app.snd.param = Some(cut);
    assert_eq!(u.app.cc_driving(ch, "cutoff"), Some((cc, 74)));
    u.frame("78_sounds_cc_tag");
    u.hold(Key::J, &[Key::Down]);
    assert_eq!((u.app.focus, u.app.cur_v), (Focus::Pattern, cc), "↓ the CC column driving it");
}

/// A page-map step depends only on the page: ↓ from SOUNDS is the pattern even when SOUNDS was reached from TRK.
#[test]
fn sounds_down_is_the_pattern_whichever_way_you_came() {
    let mut u = User::new();
    u.app.go_to(Area::Tracks);
    u.hold(Key::J, &[Key::Up]);
    assert_eq!(u.app.focus, Focus::Sounds);
    u.hold(Key::J, &[Key::Down]);
    assert_eq!(u.app.focus, Focus::Pattern);
}

#[test]
fn the_macro_sound_walks_its_models_and_a_cc_column_drives_timbre() {
    let mut u = User::new();
    let mac = noteline_core::model::SOUNDS.iter().position(|s| *s == "macro").unwrap() as u8;
    u.app.song.tracks[6].sound = mac;                          // the lead's column (channel 2)
    assert_eq!(u.app.song.track_name(6), "MAC1");
    assert!(level(&u.app.song, 2, 60) > 0.01);
    u.app.go_to(Area::Sounds);
    while u.app.snd_current().1 != "macro" { u.press(Key::Down); }
    u.press(Key::Right); u.press(Key::Right);
    assert_eq!(u.here(), ("model", 0.0));
    // X+↑ walks the models, and each one sounds (louder or quieter, never silent)
    for m in 1..6 {
        u.hold(Key::X, &[Key::Up]);
        assert_eq!(u.here(), ("model", m as f32));
        assert!(level(&u.app.song, 2, 60) > 0.005, "model {m}");
    }
    u.hold(Key::X, &[Key::Down, Key::Down, Key::Down, Key::Down]);   // back to fm
    assert_eq!(u.here(), ("model", 1.0));
    u.press(Key::Down);
    assert_eq!(u.here(), ("timbre", 40.0));
    u.hold(Key::X, &[Key::Up]);
    assert_eq!(u.here(), ("timbre", 50.0));
    u.frame("66_sounds_macro");
    // CC 74 drives TIMBRE, CC 71 COLOR
    let ps = params("macro", 0);
    assert_eq!(noteline_core::sound::cc_param(ps, 74).map(|i| ps[i].key), Some("timbre"));
    assert_eq!(noteline_core::sound::cc_param(ps, 71).map(|i| ps[i].key), Some("color"));
    // the settings survive the song text
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!((back.tracks[6].sound, back.sound_set.get(&(2, "macro.timbre".to_string())).copied()), (mac, Some(50.0)));
}

#[test]
fn each_drum_has_its_own_delay_and_drive() {
    let base = Song::metal_demo();
    // the snare alone, then silence: with its DELAY up, it comes back a dotted 8th later (at 140 bpm, ~0.32 s)
    let tail = |song: &Song| {
        let mut s = Synth::new(48000.0);
        s.follow(song);
        let (mut l, mut r) = (vec![0.0; 48000], vec![0.0; 48000]);
        s.render_events(&mut l, &mut r, &[(0, [0x99, 38, 110]), (100, [0x89, 38, 0])]);
        rms(&l[15000..17000])
    };
    let mut echo = base.clone();
    echo.sound_set.insert((9, "drums.snare_delay".into()), 80.0);
    assert!(tail(&echo) > tail(&base) * 3.0 + 1e-4, "{} vs {}", tail(&echo), tail(&base));
    // the kick's DELAY doesn't echo the snare
    let mut other = base.clone();
    other.sound_set.insert((9, "drums.kick_delay".into()), 80.0);
    assert!(tail(&other) < tail(&echo) * 0.3);
    // DRIVE: the kick gets brighter (more harmonics), not just louder
    let mut hot = base.clone();
    hot.sound_set.insert((9, "drums.kick_drive".into()), 100.0);
    let render = |song: &Song| {
        let mut s = Synth::new(48000.0);
        s.follow(song);
        let (mut l, mut r) = (vec![0.0; 9600], vec![0.0; 9600]);
        s.render_events(&mut l, &mut r, &[(0, [0x99, 36, 110])]);
        l
    };
    let (a, b) = (render(&base), render(&hot));
    assert!(bright(&b) > bright(&a) * 1.5, "{} vs {}", bright(&b), bright(&a));
    assert!(b.iter().all(|v| v.is_finite() && v.abs() < 1.5));
}

/// Where a sound's energy sits: the spectral centroid by zero crossings' cousin, the mean |slope| over the mean |level|.
fn slope(x: &[f32]) -> f32 { x.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / x.iter().map(|v| v.abs()).sum::<f32>().max(1e-12) }

fn wave_take(song: &Song, ch: u8, note: u8) -> Vec<f32> {
    let mut s = Synth::new(48000.0);
    s.follow(song);
    let (mut l, mut r) = (vec![0.0; 48000], vec![0.0; 48000]);
    s.render_events(&mut l, &mut r, &[(0, [0x90 | ch, note, 110]), (40000, [0x80 | ch, note, 0])]);
    l[20000..40000].to_vec()
}

#[test]
fn the_wave_sound_picks_fixed_presets_and_its_settings_move_them() {
    let mut u = User::new();
    let wave = noteline_core::model::SOUNDS.iter().position(|s| *s == "wave").unwrap() as u8;
    u.app.song.tracks[6].sound = wave;                         // the lead's column (channel 2)
    assert_eq!(u.app.song.track_name(6), "WAV1");
    u.app.go_to(Area::Sounds);
    while u.app.snd_current().1 != "wave" { u.press(Key::Down); }
    u.press(Key::Right);
    assert_eq!(u.here(), ("preset", 0.0));
    // every preset sounds (a quarter-second note: the slow ones are still swelling in, so they read quieter here;
    // `--example wave_tour` balances them over whole notes)
    // X+↑ walks them as the list shows them, subgroup by subgroup: every one comes once; the twelve tables measured
    let (mut levels, mut seen) = (vec![], vec![]);
    for i in 0..20 {
        if i > 0 { u.hold(Key::X, &[Key::Up]); }
        let p = u.here().1 as usize;
        seen.push(p);
        if p < 12 { levels.push(level(&u.app.song, 2, 62)); }
    }
    seen.sort_unstable();
    assert_eq!(seen, (0..20).collect::<Vec<_>>());
    let (lo, hi) = levels.iter().fold((f32::MAX, 0.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
    assert!(lo > 0.01 && hi / lo < 8.0, "levels {levels:?}");
    // the choir: VOWEL moves its formants (from aah towards ee the sound brightens)
    u.app.song.sound_set.insert((2, "wave.preset".into()), 8.0);   // choir aah
    assert_eq!(u.app.song.sound_set.get(&(2, "wave.preset".to_string())), Some(&8.0));
    let aah = slope(&wave_take(&u.app.song, 2, 57));
    u.app.song.sound_set.insert((2, "wave.vowel".into()), 100.0);
    let ee = slope(&wave_take(&u.app.song, 2, 57));
    assert!((ee / aah - 1.0).abs() > 0.15, "aah {aah} ee {ee}");
    u.app.song.sound_set.remove(&(2, "wave.vowel".to_string()));
    // strings: MORPH and DRIVE brighten it; BRIGHT down darkens it (its filter is open already)
    u.app.song.sound_set.insert((2, "wave.preset".into()), 0.0);
    let base = slope(&wave_take(&u.app.song, 2, 50));
    for (k, v, up) in [("bright", -100.0, false), ("morph", 100.0, true)] {
        let mut s = u.app.song.clone();
        s.sound_set.insert((2, format!("wave.{k}")), v);
        let b = slope(&wave_take(&s, 2, 50));
        assert!(if up { b > base * 1.1 } else { b < base * 0.8 }, "{k}: {base} → {b}");
    }
    // DRIVE: the soft horn (dark, no breath) gets harmonics
    let mut flute = u.app.song.clone();
    flute.sound_set.insert((2, "wave.preset".into()), 4.0);
    let clean = bright(&wave_take(&flute, 2, 62));
    flute.sound_set.insert((2, "wave.drive".into()), 100.0);
    let dirty = bright(&wave_take(&flute, 2, 62));
    assert!(dirty > clean * 2.0, "drive: {clean} → {dirty}");
    // ... at about the same loudness (the level is made up for it)
    let (quiet, loud) = { let mut c = flute.clone(); c.sound_set.remove(&(2, "wave.drive".to_string())); (level(&c, 2, 62), level(&flute, 2, 62)) };
    assert!(loud / quiet > 0.5 && loud / quiet < 2.0, "drive level: {quiet} → {loud}");
    let mut half = flute.clone();
    half.sound_set.insert((2, "wave.drive".into()), 50.0);
    let mid = level(&half, 2, 62);
    assert!(mid / quiet > 0.5 && mid / quiet < 2.0, "half drive level: {quiet} → {mid}");
    u.app.song.sound_set.insert((2, "wave.preset".into()), 8.0);
    u.press(Key::Right); u.press(Key::Down); u.press(Key::Down); u.press(Key::Down);   // SOUND: VOWEL
    assert_eq!(u.here().0, "vowel");
    u.frame("67_sounds_wave");
    // CCs: 74 BRIGHT, 71 VOWEL, 79 MORPH, 77 ENSEMBLE
    let ps = params("wave", 0);
    for (cc, key) in [(74, "bright"), (71, "vowel"), (79, "morph"), (77, "ensemble"), (70, "drive"), (91, "reverb")] {
        assert_eq!(noteline_core::sound::cc_param(ps, cc).map(|i| ps[i].key), Some(key), "CC {cc}");
    }
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(back.tracks[6].sound, wave);
}

/// One note on `ch`, then what is left a second after it ends (the effects' tails).
fn tail(song: &Song, ch: u8, note: u8) -> f32 {
    let mut s = Synth::new(48000.0);
    s.follow(song);
    let (mut l, mut r) = (vec![0.0; 96000], vec![0.0; 96000]);
    s.render_events(&mut l, &mut r, &[(0, [0x90 | ch, note, 110]), (4800, [0x80 | ch, note, 0])]);
    rms(&l[48000..]).max(rms(&r[48000..]))
}

#[test]
fn an_effects_on_switch_comes_first_and_d_flips_it() {
    let mut u = User::new();
    u.app.go_to(Area::Sounds);
    for _ in 0..4 { u.press(Key::Down); }
    assert_eq!(u.app.snd_current().1, "master");
    u.press(Key::Right);
    assert_eq!(u.here(), ("rev_on", 1.0));
    // D tapped: off (no list pops up for two choices); kept in the song, the size and the rest untouched
    u.app.key_down(Key::D, Mods::default(), false, u.now);
    assert!(view::popup(&u.app).is_none());
    u.app.key_up(Key::D);
    assert_eq!(u.here(), ("rev_on", 0.0));
    assert!(u.app.song.to_text().contains("set master master.rev_on 0"));
    u.frame("65_sounds_master_reverb_off");
    // the master reverb off: the lead's tail is all but gone (its delay off too)
    let mut dry = u.app.song.clone();
    dry.sound_set.insert((2, "lead.d_on".into()), 0.0);
    let (wet_tail, dry_tail) = (tail(&Song::metal_demo(), 2, 76), tail(&dry, 2, 76));
    assert!(dry_tail < wet_tail * 0.05, "reverb and delay off: tail {wet_tail} → {dry_tail}");
    // D again: on
    u.app.key_down(Key::D, Mods::default(), false, u.now);
    u.app.key_up(Key::D);
    assert_eq!(u.here(), ("rev_on", 1.0));
    // a sound's DELAY and CHORUS start with ON too
    let ps = params("lead", 0);
    for (on, group) in [("ch_on", "CHORUS"), ("d_on", "DELAY")] {
        let first = ps.iter().find(|p| p.group == group).unwrap();
        assert_eq!(first.key, on);
    }
}

#[test]
fn the_test_note_and_its_velocity_are_picked_on_the_test_line() {
    use noteline_core::pad::Button;
    let mut u = User::new();
    u.app.go_to(Area::Sounds);
    while u.app.snd_current().1 != "bass" { u.press(Key::Down); }
    u.press(Key::Right);                                   // PRESET, the top row
    let bass = u.app.snd_current().0;
    let auto = noteline_core::app::snd_auto_note(u.app.snd_current().2, u.app.snd.param).unwrap();
    // the note ENTER holds, and its velocity (the note-on in the player's queue)
    let heard = |u: &mut User| -> (u8, u8) {
        u.app.act_down(Key::Enter, Mods::default(), false, u.now);
        let on = u.app.player.drain(u.now + 1.0).into_iter().find(|e| e.is_on()).map(|e| (e.msg[1], e.msg[2])).unwrap();
        u.app.act_up(Key::Enter);
        u.app.player.drain(u.now + 2.0);
        u.now += 2.0;
        on
    };
    assert_eq!(heard(&mut u), (auto, 110));
    // ↑ from the top row: the TEST line; X+→ a semitone, X+↑ an octave, → its velocity, X+↓ ten less
    u.press(Key::Up);
    assert_eq!(u.app.snd.test_at, Some(0));
    u.hold(Key::X, &[Key::Right, Key::Up]);
    u.press(Key::Right);
    u.hold(Key::X, &[Key::Down, Key::Left]);
    assert_eq!(u.app.snd.test.get(&bass), Some(&(Some(auto + 13), 99)));
    assert_eq!(heard(&mut u), (auto + 13, 99));
    u.frame("153_sounds_test_note");
    // the song is untouched (no undo step, no unsaved change)
    assert!(u.app.song.sound_set.is_empty());
    // the session keeps it
    let text = u.app.session_text();
    let mut back = User::new();
    assert!(back.app.restore_session(&text, 1.0, &|_| None));
    assert_eq!(back.app.snd.test, u.app.snd.test);
    // BKSP: 110 again; on the note: auto again, and then nothing is kept
    u.press(Key::Backspace);
    u.press(Key::Left);
    u.press(Key::Backspace);
    assert!(u.app.snd.test.is_empty());
    // ↓ back into the settings where it was
    u.press(Key::Down);
    assert_eq!((u.app.snd.test_at, u.here().0), (None, "preset"));
    // the controller: LT held is the test note, let go it stops (a tap used to let it go before it sounded)
    u.app.pad_down(Button::LT, u.now);
    assert!(u.app.player.drain(u.now + 1.0).iter().any(|e| e.is_on() && e.msg[1] == auto));
    u.now += 1.0;
    u.app.pad_up(Button::LT, u.now);
    let off = u.app.player.drain(u.now + 1.0);
    assert!(off.iter().any(|e| (e.msg[0] & 0xF0 == 0x80 || e.msg[0] & 0xF0 == 0x90 && e.msg[2] == 0) && e.msg[1] == auto) && !off.iter().any(|e| e.is_on()), "{off:?}");
}

#[test]
fn enter_on_sounds_can_play_the_patterns_row_instead_of_the_test_note() {
    use noteline_core::app::{Advance, Audition};
    let mut u = User::new();
    // the pattern's cursor on a note, ENTER there plays the tick and goes on to the next note
    u.app.go_to(Area::Pattern);
    let row = (0..u.app.voice(u.app.cur_v).rows.len()).find(|s| u.app.voice(u.app.cur_v).note_at_row(*s).is_some()).unwrap();
    u.app.set_row(row);
    (u.app.listen, u.app.advance) = (Audition::Tick, Advance::Any);
    let heard: Vec<u8> = u.app.audition_notes(Audition::Tick).iter().map(|(_, n, root)| (n.midi + root) as u8).collect();
    assert!(heard.len() > 1, "a tick of several columns");
    let (v0, t0) = (u.app.cur_v, u.app.row_time());
    // on SOUNDS: ↑ from the top row, → → onto PLAYS, D tapped: the pattern
    u.app.go_to(Area::Sounds);
    while u.app.snd_current().1 != "bass" { u.press(Key::Down); }
    u.press(Key::Right);
    u.press(Key::Up);
    u.press(Key::Right); u.press(Key::Right);
    assert_eq!(u.app.snd.test_at, Some(2));
    u.app.key_down(Key::D, Mods::default(), false, u.now); u.app.key_up(Key::D);
    assert!(u.app.snd.from_pattern);
    u.frame("157_sounds_plays_pattern");
    // ENTER: the pattern's tick, latched as ENTER there (until Space), the pattern cursor on to the next note
    u.app.act_down(Key::Enter, Mods::default(), false, u.now);
    u.app.act_up(Key::Enter);
    let mut latched: Vec<u8> = u.app.player.latched.iter().map(|l| l.pitch).collect();
    latched.sort();
    let mut want = heard.clone();
    want.sort();
    assert_eq!(latched, want);
    assert!(u.app.row_time() > t0 || u.app.cur_v != v0, "the cursor went on");
    assert_eq!(u.app.focus, noteline_core::app::Focus::Sounds, "and SOUNDS stays");
    // the session keeps it; D+← back to the test note, D+→ the pattern again, BKSP the test note
    let mut back = User::new();
    assert!(back.app.restore_session(&u.app.session_text(), 1.0, &|_| None));
    assert!(back.app.snd.from_pattern);
    u.hold(Key::X, &[Key::Left]);
    assert!(!u.app.snd.from_pattern);
    u.hold(Key::X, &[Key::Right]);
    assert!(u.app.snd.from_pattern);
    u.press(Key::Backspace);
    assert!(!u.app.snd.from_pattern);
}
