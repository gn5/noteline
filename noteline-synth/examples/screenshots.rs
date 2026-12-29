//! The README's screenshots, made from the app itself: `cargo run --release -p noteline-synth --example screenshots`
//! writes them to docs/screenshots (1920×1080). Songs play through the built-in sounds for the glows and the meters.
use noteline_core::app::{Area, Focus, PIANO_PAGE};
use noteline_core::sound::Fmt;
use noteline_core::model::Song;
use noteline_core::pad::Button::{self, *};
use noteline_core::{view, App, Canvas, Key, Layout, Mods};
use noteline_synth::{params, Synth};

const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/screenshots");

/// The piano shot's bar: LEFT (re-pedalled), a two-column chord (rolled), a MELODY getting louder, PED (CC 64), TEMPO.
/// A short two-hand piece in 3/8 (written as three beats of an 8th, two ticks each), shown two bars a page: a left hand
/// in 8ths, a right hand in 16ths answering it, the second bar's last beat in 32nds (a split tick).
fn eighths_piece() -> String {
    let mut t = String::from("tracker 1\ntk 63000\nbpm 132\nmeter 3 2\nshown 2\nloop -\nseq 0 1 2 3\ntrack 0 0 0 sound keys\ntrack 0 0 0 sound keys\n");
    let left = [[45, 52, 57], [44, 52, 59], [45, 52, 57], [40, 47, 52]];
    let right: [&[i32]; 4] = [&[72, 71, 72, 76, 74, 72], &[71, 69, 71, 74, 72, 71, 69, 71], &[72, 74, 76, 77, 79, 76], &[74, 71, 68, 71, 69, 69]];
    for k in 0..4 {
        t += "pattern\nvoice\nrows 0 2 4 6 8 10\n";
        for (i, p) in left[k].iter().enumerate() { t += &format!("note {} {p} 40 25 0\n", 4 * i); }
        if right[k].len() == 8 {
            t += "voice\nrows 0 2 4 6 8 9 10 11\nsplit 8 10 2\nsplit 10 12 2\n";
            for (i, p) in right[k].iter().enumerate() { let at = if i < 4 { 2 * i } else { 8 + (i - 4) }; t += &format!("note {at} {p} 45 {} 0\n", if i < 4 { 12.5 } else { 6.25 }); }
        } else {
            t += "voice\nrows 0 2 4 6 8 10\n";
            for (i, p) in right[k].iter().enumerate() { t += &format!("note {} {p} 45 12.5 0\n", 2 * i); }
        }
    }
    t
}

const PIANO: &str = "tracker 1\nbpm 72\nmeter 4 4\nloop -\nseq 0
track 0 0 0 name LEFT\ntrack 0 0 0 name CHORD\ntrack 0 0 0 name CHORD\ntrack 0 0 0 name MELODY\ntrack 0 0 0 cc 64\ntrack 0 0 0 tempo
pattern
voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\nnote 0 36 70 25 0 E 80\nnote 4 43 55 25 0\nnote 8 33 70 25 0 E 80\nnote 12 40 55 25 0
voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\nnote 0 60 55 50 0 A 40\nnote 8 60 60 50 0 A 40
voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\nlink 0 16\nnote 0 64 55 50 0\nnote 8 64 60 50 0
voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\nnote 0 72 45 12.5 0\nnote 2 74 52 12.5 0\nnote 4 76 60 25 0\nnote 8 79 70 12.5 0\nnote 10 77 80 12.5 0\nnote 12 76 95 25 0
voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\npoint 0 127 0\npoint 7 0 0\npoint 8 127 0\npoint 15 0 0
voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\npoint 0 72 0\npoint 8 72 100\npoint 15 54 0
";

struct Shot { app: App, synth: Synth, now: f64 }

impl Shot {
    fn new(song: Song) -> Shot {
        std::env::set_var("NOTELINE_LIBRARY", concat!(env!("CARGO_MANIFEST_DIR"), "/../target/test-songs/screenshots"));
        let mut app = App::new(song);
        app.shell.sound_on = true;
        app.shell.sound_params = params; app.shell.sound_arts = noteline_synth::articulations; app.shell.shapes = noteline_synth::SHAPES;
        let mut synth = Synth::new(48000.0);
        synth.share_meters(&app.shell.meters);
        app.go_to(Area::Pattern);
        Shot { app, synth, now: 1.0 }
    }
    /// Space, then `secs` of playback through the built-in sounds (in 10 ms blocks).
    fn play(&mut self, secs: f64) {
        self.app.toggle_play(self.now);
        self.run(secs);
    }
    /// Go on playing for `secs`.
    fn run(&mut self, secs: f64) {
        let (mut l, mut r) = (vec![0.0; 480], vec![0.0; 480]);
        let end = self.now + secs;
        while self.now < end {
            self.now += 0.01;
            self.app.update(self.now);
            self.synth.follow(&self.app.song);
            let ev: Vec<(usize, [u8; 3])> = self.app.player.drain(self.now).iter().map(|e| (0, e.msg)).collect();
            self.synth.render_events(&mut l, &mut r, &ev);
        }
    }
    /// Hold `notes` on channel `ch` for `secs` through the built-in sounds, with the SOUNDS page watching (its live
    /// drawings: the dots where each LFO and envelope is).
    fn hold(&mut self, ch: u8, notes: &[u8], secs: f64) {
        self.app.frame_due(self.now, 0.0);                 // the page says what it watches, as the shells' timer does
        self.synth.follow(&self.app.song);
        let (mut l, mut r) = (vec![0.0; 480], vec![0.0; 480]);
        let on: Vec<(usize, [u8; 3])> = notes.iter().map(|n| (0, [0x90 | ch, *n, 100])).collect();
        self.synth.render_events(&mut l, &mut r, &on);
        let end = self.now + secs;
        while self.now < end { self.now += 0.01; self.synth.render(&mut l, &mut r); }
    }
    fn pad(&mut self, holds: &[Button], taps: &[Button]) {
        for h in holds { self.app.pad_down(*h, self.now); }
        for t in taps { self.app.pad_down(*t, self.now); self.app.pad_up(*t, self.now); }
        for h in holds.iter().rev() { self.app.pad_up(*h, self.now); }
    }
    fn save(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 1.5);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        let path = format!("{OUT}/{name}.png");
        std::fs::write(&path, c.to_png()).unwrap();
        // the canvas writes its PNG stored (no compression, 6 MB): macOS' sips compresses it (~30x smaller), as the icon example does
        let packed = std::process::Command::new("sips").args(["-s", "format", "png", &path, "--out", &path]).output().is_ok_and(|o| o.status.success());
        println!("{name}.png{}", if packed { "" } else { " (sips not found: left uncompressed)" });
    }
}

fn main() {
    std::fs::create_dir_all(OUT).unwrap();

    // the pattern: seven columns on one bar, fx, a CC curve, tuplets
    let mut s = Shot::new(Song::demo());
    s.app.cur_v = 3;
    s.save("columns");
    s.app.paper = true;
    s.save("paper");

    // the controller: its help page, a cross, the command menu
    let mut s = Shot::new(Song::metal_demo());
    s.pad(&[], &[View]);
    s.save("controller");
    let mut s = Shot::new(Song::metal_demo());
    s.pad(&[], &[Down, Down]);
    s.app.pad_down(RB, s.now);
    s.app.pad_down(B, s.now);
    s.pad(&[], &[Right]);
    s.save("pad_divide");
    let mut s = Shot::new(Song::metal_demo());
    s.pad(&[], &[Down, Down, Down]);
    s.pad(&[View], &[Menu]);
    s.pad(&[], &[Right, Down, Down, Down, Down]);
    s.save("pad_menu");

    // the drum grid, playing
    let mut s = Shot::new(Song::drum_demo());
    s.app.show_drums();
    s.play(2.3);
    s.save("drums");

    // the harmonic view: the drum demo's band (its third view)
    let mut s = Shot::new(Song::drum_demo());
    s.app.view = 2;
    s.app.cur_v = s.app.song.views()[2][0];
    s.app.layout = Layout::Overview;
    s.save("overview");

    // the showcase: playing in columns, one column across the bars, the mixer, the tracks page
    let mut s = Shot::new(Song::showcase());
    s.app.seq_cur = 3; s.app.last_slot = 3;                 // the chorus
    s.play(1.7);
    s.save("playing");
    let mut s = Shot::new(Song::showcase());
    s.app.cur_v = 3;
    s.app.layout = Layout::Bars;
    s.save("bars");
    let mut s = Shot::new(Song::showcase());
    s.app.seq_cur = 3; s.app.last_slot = 3;
    s.play(1.2);
    s.app.go_to(Area::Mixer);
    s.save("mixer");
    let mut s = Shot::new(Song::showcase());
    s.app.go_to(Area::Tracks);
    s.save("tracks");

    // SOUNDS: the macro sound (the drum demo's lead)
    let mut s = Shot::new(Song::drum_demo());
    s.app.go_to(Area::Sounds);
    let list = noteline_core::sound::instruments(&s.app.song);
    s.app.snd.inst = list.iter().position(|(_, name)| *name == "macro").unwrap_or(0);
    s.app.snd.param = Some(0);
    s.save("sounds");

    // SOUNDS, the pads to improvise over (2026-12-16): the 2-5-1 loop's chords on the synth's "slow tide", its presets listed
    let mut song = Song::two_five_one();
    let (ch, _) = *noteline_core::sound::instruments(&song).iter().find(|(_, name)| *name == "synth").expect("its pads play the synth");
    let preset = match params("synth", 0)[0].fmt { Fmt::Pick(names) => names.iter().position(|n| *n == "slow tide").unwrap(), _ => 0 };
    noteline_core::sound::set_preset(&mut song, ch, "synth", preset);
    let mut s = Shot::new(song);
    s.app.go_to(Area::Sounds);
    s.app.snd.inst = noteline_core::sound::instruments(&s.app.song).iter().position(|(c, _)| *c == ch).unwrap();
    s.app.snd.param = Some(0);
    s.hold(ch, &[53, 57, 60, 64], 3.0);
    s.app.act_down(Key::X, Mods::default(), false, s.now);
    s.hold(ch, &[], 0.05);
    s.save("sounds_pads");

    // SOUNDS, a pad giving way to another under the 2-5-1 loop's held chord (HOLD on), D held on CROSSFADE's SOUND
    let mut s = Shot::new(Song::two_five_one());
    s.app.player.hold = true;
    s.synth.set_hold(true);
    s.app.go_to(Area::Sounds);
    let list = noteline_core::sound::instruments(&s.app.song);
    let (ch, _) = *list.iter().find(|(_, name)| *name == "synth").expect("the 2-5-1 loop has a synth");
    let place = |name: &str| match params("synth", 0)[0].fmt { Fmt::Pick(names) => names.iter().position(|n| *n == name).unwrap(), _ => 0 };
    noteline_core::sound::set_preset(&mut s.app.song, ch, "synth", place("still glass"));
    s.app.song.sound_set.insert((ch, "synth.xf_sound".into()), 2500.0);
    s.app.snd.inst = list.iter().position(|(c, _)| *c == ch).unwrap();
    s.app.snd.param = params("synth", 0).iter().position(|p| p.key == "xf_sound");
    s.hold(ch, &[53, 57, 60, 64], 2.0);
    noteline_core::sound::set_preset(&mut s.app.song, ch, "synth", place("still cello"));
    s.app.act_down(Key::X, Mods::default(), false, s.now);
    s.hold(ch, &[], 1.0);
    s.save("sounds_crossfade");

    // SOUNDS, the modulation page: the synth on "fm s&h" (two random LFOs on the FM amount and the cutoff)
    let mut s = Shot::new(Song::showcase());
    s.app.go_to(Area::Sounds);
    let list = noteline_core::sound::instruments(&s.app.song);
    let (ch, _) = *list.iter().find(|(_, name)| *name == "synth").expect("the showcase has a synth");
    let preset = match params("synth", 0)[0].fmt { Fmt::Pick(names) => names.iter().position(|n| *n == "fm s&h").unwrap(), _ => 0 };
    noteline_core::sound::set_preset(&mut s.app.song, ch, "synth", preset);
    s.app.snd.inst = list.iter().position(|(c, _)| *c == ch).unwrap();
    s.app.snd.param = params("synth", preset).iter().position(|p| p.key == "l1_dest");
    s.hold(ch, &[48, 55, 64], 1.3);
    s.save("sounds_mod");
    // SOUNDS, drawn live: the metal demo's lead with three LFO shapes (free, a note's own, one that stops at the end of
    // its cycle) and two envelopes (one looping), a chord held: a dot where each one is
    let mut song = Song::metal_demo();
    let lead = 2u8;
    for (k, v) in [("l1_dest", 10.0), ("l1_shape", 1.0), ("l1_mode", 0.0), ("l1_speed", 3.0), ("l1_depth", 40.0),
                   ("l2_dest", 3.0), ("l2_shape", 2.0), ("l2_mode", 1.0), ("l2_speed", 18.0), ("l2_depth", 30.0),
                   ("l3_dest", 2.0), ("l3_shape", 4.0), ("l3_mode", 3.0), ("l3_speed", 15.0), ("l3_depth", 50.0),
                   ("e1_dest", 10.0), ("e1_attack", 300.0), ("e1_decay", 900.0), ("e1_sustain", 40.0), ("e1_release", 600.0), ("e1_depth", 60.0),
                   ("e2_dest", 9.0), ("e2_attack", 40.0), ("e2_decay", 250.0), ("e2_sustain", 0.0), ("e2_release", 200.0), ("e2_depth", 50.0), ("e2_loop", 1.0)] {
        song.sound_set.insert((lead, format!("lead.{k}")), v);
    }
    song.sound_locks.insert((lead, "lead.d_mix".into()));     // the delay's mix locked against presets: a padlock by it
    let mut s = Shot::new(song);
    s.app.go_to(Area::Sounds);
    s.app.snd.inst = noteline_core::sound::instruments(&s.app.song).iter().position(|(c, _)| *c == lead).unwrap();
    s.app.snd.param = params("lead", 0).iter().position(|p| p.key == "l1_dest");
    s.hold(lead, &[64, 67, 71], 0.7);
    s.save("sounds_live");
    // SOUNDS, every group drawn (2026-11-26): the lead's first page with the delay's echoes, the compressor and gate, the
    // step table, the drive, FX and the voices, a chord just struck (the ball bouncing over the echoes); then the filter
    // big while its cutoff is being changed
    let mut song = Song::metal_demo();
    for (k, v) in [("reso", 70.0), ("env", 3000.0), ("fdecay", 500.0), ("d_mix", 40.0), ("d_fb", 55.0), ("d_time", 1.0), ("comp", 60.0), ("gate", 30.0),
                   ("table", 4.0), ("unison", 3.0), ("bits", 50.0), ("srr", 30.0), ("od", 30.0), ("ch_mix", 40.0), ("drive", 12.0), ("mids", -5.0),
                   ("sync", 5.0), ("fm", 20.0), ("tremolo", 30.0), ("l1_dest", 10.0), ("l1_depth", 30.0), ("l1_speed", 5.0)] {
        song.sound_set.insert((lead, format!("lead.{k}")), v);
    }
    song.sound_locks.insert((lead, "lead.d_mix".into()));     // the delay's mix locked against presets: a padlock by it
    let mut s = Shot::new(song);
    s.app.go_to(Area::Sounds);
    s.app.snd.inst = noteline_core::sound::instruments(&s.app.song).iter().position(|(c, _)| *c == lead).unwrap();
    s.app.snd.param = params("lead", 0).iter().position(|p| p.key == "d_fb");
    s.hold(lead, &[52, 59, 64], 0.62);
    s.save("sounds_drawings");
    s.app.snd.param = params("lead", 0).iter().position(|p| p.key == "cutoff");
    s.hold(lead, &[], 0.05);
    s.app.act_down(Key::X, Mods::default(), false, s.now);
    // (2026-11-27) brought down a little: the curve as it was stays grey under it, "was … → …"
    for _ in 0..3 { s.app.act_down(Key::Down, Mods::default(), false, s.now); s.app.act_up(Key::Down); }
    s.hold(lead, &[], 0.05);
    s.save("sounds_zoom");
    s.app.act_up(Key::X);
    // the signal flow (2026-11-27): past the lead's last page, every block in the order the sound runs through, a chord
    // ringing: FX's drive before the filter (its place after it dotted), the delay, the reverb's send, the master
    s.app.snd.param = params("lead", 0).iter().position(|p| p.key == "cutoff");
    for _ in 0..4 { s.app.key_down(Key::P, Mods::default(), false, s.now); s.app.key_up(Key::P); }
    assert!(s.app.snd.flow.is_some(), "past the last page: the flow");
    s.hold(lead, &[52, 59, 64], 0.5);
    s.save("sounds_flow");
    // the master: reverb, EQ, glue, width, ceiling (a song playing into it)
    let mut song = Song::metal_demo();
    for (k, v) in [("eq_low", 3.0), ("eq_high", -2.0), ("comp", 50.0), ("g_ratio", 4.0), ("m_width", 130.0), ("ceiling", -2.0), ("rev_type", 2.0)] {
        song.sound_set.insert((noteline_core::model::MASTER_CH, format!("master.{k}")), v);
    }
    let mut s = Shot::new(song);
    s.app.go_to(Area::Sounds);
    s.app.snd.inst = noteline_core::sound::instruments(&s.app.song).iter().position(|(c, _)| *c == noteline_core::model::MASTER_CH).unwrap();
    s.app.snd.param = params("master", 0).iter().position(|p| p.key == "comp");
    s.app.frame_due(s.now, 0.0);                           // the page watches the master
    s.play(1.6);
    s.save("sounds_master");
    // Audio Unit effects as the tracker's own (2026-11-27): Supermassive after the lead, Blackhole on the master, each its
    // own page drawn after the plugin's window and edited with the same keys (the plugins stood in for by what they
    // reported, `aufx::sample`); then the lead's flow page with its effect after PAN and the master's after the reverb
    let fx = [("aufx:sMas:oDin", "ValhallaSupermassive"), ("aufx:HOLE:TIDE", "Blackhole (No MIDI)")];
    let mut s = Shot::new(Song::metal_demo());
    s.app.shell.au_effects = fx.iter().map(|(i, n)| (i.to_string(), n.to_string())).collect();
    for (id, _) in fx { s.app.shell.au_info.insert(id.into(), noteline_core::aufx::sample(id).unwrap().0); }
    s.app.add_fx(lead, 0);
    s.app.add_fx(noteline_core::model::MASTER_CH, 1);
    for (ch, slot, id) in [(lead, 0, fx[0].0), (noteline_core::model::MASTER_CH, 0, fx[1].0)] {
        let (info, said) = noteline_core::aufx::sample(id).unwrap();
        s.app.shell.au_values.insert((ch, slot), info.params.iter().map(|p| p.default).collect());
        s.app.shell.au_texts.insert((ch, slot), said);
    }
    s.app.go_to(Area::Sounds);
    s.app.snd.inst = noteline_core::sound::instruments(&s.app.song).iter().position(|(c, _)| *c == lead).unwrap();
    s.app.snd.plug = Some(0);
    s.app.act_down(Key::Right, Mods::default(), false, s.now); s.app.act_up(Key::Right);
    // its one page (a Valhalla's): its settings in groups, the face small under them; the cursor on DELAY, turned up
    s.app.snd.fx_at = s.app.plug_panel(lead, 0).unwrap().into_iter().flat_map(|g| g.items).position(|i| i.label == "DELAY").unwrap();
    s.app.act_down(Key::X, Mods::default(), false, s.now);
    for _ in 0..2 { s.app.act_down(Key::Up, Mods::default(), false, s.now); s.app.act_up(Key::Up); }
    s.app.act_up(Key::X);
    // its MIX locked (A tapped on it): the presets leave it as it is; the padlock by it
    let mix = s.app.shell.au_info["aufx:sMas:oDin"].params.iter().position(|p| p.name == "Mix").unwrap();
    s.app.song.plugins.get_mut(&lead).unwrap()[0].locks.push("Mix".into());
    assert!(s.app.plug_locked(lead, 0, mix));
    s.save("sounds_au_supermassive");
    s.app.snd.inst = noteline_core::sound::instruments(&s.app.song).iter().position(|(c, _)| *c == noteline_core::model::MASTER_CH).unwrap();
    s.app.snd.plug = Some(0);
    s.app.snd.param = None;
    s.app.act_down(Key::Right, Mods::default(), false, s.now); s.app.act_up(Key::Right);
    s.save("sounds_au_blackhole");
    s.app.snd.inst = noteline_core::sound::instruments(&s.app.song).iter().position(|(c, _)| *c == lead).unwrap();
    s.app.snd.plug = None;
    s.app.snd.param = params("lead", 0).iter().position(|p| p.key == "cutoff");
    for _ in 0..4 { s.app.key_down(Key::P, Mods::default(), false, s.now); s.app.key_up(Key::P); }
    assert!(s.app.snd.flow.is_some(), "past the last page: the flow");
    s.hold(lead, &[52, 59, 64], 0.5);
    s.save("sounds_flow_au");
    // a sound's own page: the guitar's articulations (F on SOUNDS)
    let mut s = Shot::new(Song::showcase());
    s.app.open_sound_help("guitar");
    s.save("sound_help");

    // the piano: a left hand, a rolled chord with re-pedals, a melody swelling, a pedal column and a tempo column slowing
    let mut s = Shot::new(Song::from_text(PIANO).expect("the piano shot's song"));
    s.app.cur_v = 1; s.app.set_row(0);
    s.app.song.transpose = -2;                              // the PLAY line's TRANSPOSE: the piece a tone down, notes as written
    s.save("piano");
    let mut s = Shot::new(Song::piano_demo());
    s.app.open_help(PIANO_PAGE);
    s.save("piano_help");

    // BARS on the PLAY line: a 3/8 piece (a beat an 8th, two ticks: six rows a bar) shows two bars a page, playing the second
    let mut s = Shot::new(Song::from_text(&eighths_piece()).expect("the 3/8 shot's song"));
    s.app.cur_v = 1; s.app.set_row(0);
    s.play(2.1);
    s.save("bars_shown");
    s.app.toggle_play(s.now);

    // the same piece in the harmonic view: six cells of two bars, twelve bars a page
    let mut s = Shot::new(Song::from_text(&eighths_piece()).expect("the 3/8 shot's song"));
    s.app.layout = Layout::Overview;
    s.app.cur_v = 1; s.app.set_row(0);
    s.save("bars_shown_harm");

    // HOLD on the PLAY line: the 2-5-1 demo's first bar looped, the third time round, its chord still ringing from its first strike
    let mut s = Shot::new(Song::two_five_one());
    s.app.play_mode = noteline_core::player::PlayMode::LoopBar;
    s.app.player.hold = true;
    s.play(6.0);
    assert_eq!(s.app.player.sent_notes().iter().filter(|n| n.0 != 9).count(), 5);
    s.save("hold");

    // SIGNS on the PLAY line: the showcase playing in symbols; and the legend while the cursor is on the field
    let mut s = Shot::new(Song::showcase());
    s.app.signs = true;
    s.play(5.0);
    s.save("signs");
    s.app.minimal = true;
    s.save("minimal");
    s.app.minimal = false;
    let mut s = Shot::new(Song::two_five_one());
    s.app.signs = true;
    s.app.go_to(noteline_core::app::Area::Play);
    s.app.seq_field = Some(noteline_core::app::Field::Signs);
    s.save("signs_legend");

    // CUE: the same song waiting on its second bar (the EWI's thumb plate gave the cue), and SETUP with two instruments plugged in
    s.app.toggle_play(s.now);
    s.app.player.cue.set_on(true);
    s.play(1.0);
    s.app.player.cue.fire();
    s.run(1.4);
    s.save("cue");
    s.app.toggle_play(s.now);

    // the RHY page: its second page, a chain looping two of its bars beside the 2-5-1
    {
        let mut s = Shot::new(Song::two_five_one());
        s.app.go_to(Area::Rhythm);
        s.pad(&[], &[Button::Left]);
        s.pad(&[], &[Button::Down; 7]);                         // FOLLOW on, the last setting
        s.pad(&[], &[Button::A, Button::Right]);
        s.now += 0.1;
        s.pad(&[], &[Button::Right, Button::Down, Button::Right]);      // the pages: the second, its chains
        s.pad(&[], &[Button::Down; 4]);                         // two hits, one miss, a 16th later each bar
        s.pad(&[], &[Button::Right]);
        s.pad(&[Button::X], &[Button::Right]);                  // steps 2 and 3
        s.pad(&[], &[Button::LB]);                              // loop
        s.app.toggle_rhythm(s.now);
        s.now += 3.0;
        s.play(8.2);
        s.save("rhythm");
    }
    {
        use noteline_core::{cue::Signal, setup::{device_key, Ear, Row, Setup}};
        let v = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let mut p = Setup::default();
        for (g, k, l, c) in [("AUDIO", "out", "OUTPUT", "Scarlett 2i2 USB"), ("AUDIO", "rate", "SAMPLE RATE", "48000 Hz"), ("AUDIO", "buffer", "BUFFER", "256 frames · 5.3 ms"),
            ("MIDI OUT", "midi_out", "OUT", "Noteline (virtual port)"), ("MIDI OUT", "midi_offset", "OUT TIMING", "on time")] { p.rows.push(Row::new(g, k, l, v(&[c]), 0)); }
        for (n, to, msg) in [("SL CTRL", "the SL88 page", [0x90, 62, 71]), ("EWI-USB", "the EWI page", [0xE0, 0, 118])] {
            let ear = Ear::default();
            ear.heard(&msg);
            p.rows.push(Row::new("INSTRUMENTS", device_key(n), n, v(&[to]), 0));
            p.ears.push((device_key(n), ear));
        }
        p.rows.push(Row::new("CUE", "cue", "SIGNAL", Signal::all().iter().map(|s| s.name()).collect(), 1));
        p.rows.push(Row::new("CUE", "cue_touch", "TOUCH", v(&["light"]), 0));
        p.rows.push(Row::new("CUE", "cue_from", "FROM", v(&["EWI-USB"]), 0));
        p.info = v(&["audio: Scarlett 2i2 USB · 48000 Hz · 256 frames = 5.3 ms · device latency 1.4 ms", "MIDI out: Noteline (virtual port)"]);
        s.app.setup = Some(p);
        s.app.go_to(noteline_core::app::Area::Setup);
        s.app.setup_row = 7;
        s.save("setup");
    }

    // the EWI and SL88 pages, each instrument playing its own plugins, and their strips on the MIXER beside the song's
    {
        use noteline_core::{model::Plug, rig::{rig_ch, Rig}, sound::AuInfo};
        let mut s = Shot::new(Song::showcase());
        let (mut reed, mut space, mut piano) = (Plug::new("aumu:SgXT:VmbA", "Surge XT"), Plug::new("aufx:sMas:oDin", "ValhallaSupermassive"), Plug::new("aumu:Pt9q:Mdrt", "Pianoteq 9"));
        (reed.state, reed.called) = ("1".into(), "breath lead".into());
        (space.state, space.called) = ("2".into(), "small space".into());
        piano.preset = Some(0);
        s.app.shell.au_info.insert(piano.id.clone(), AuInfo { presets: vec![(0, "K2 Basic".into())], ..Default::default() });
        s.app.shell.au_instruments = vec![(piano.id.clone(), piano.name.clone()), (reed.id.clone(), reed.name.clone())];
        s.app.shell.au_effects = vec![(space.id.clone(), space.name.clone())];
        s.app.set_rigs([Rig { chain: vec![reed, space], transpose: -12, volume: 3.0, ..Rig::default() }, Rig { chain: vec![piano], main: true, reverb: 20.0, ..Rig::default() }]);
        let [ewi, sl] = [0, 1].map(|k| s.app.shell.rigs[k].clone());
        ewi.plug(vec!["EWI-USB".into()]);
        sl.plug(vec!["SL CTRL".into()]);
        for m in [[0x90u8, 79, 101], [0xB0, 2, 88], [0xD0, 70, 0], [0xE0, 0, 92]] { ewi.heard(&m); }
        for m in [[0x90u8, 48, 70], [0x90, 60, 64], [0x90, 63, 60], [0x90, 67, 66], [0x90, 70, 72], [0xB0, 64, 127]] { sl.heard(&m); }
        s.app.seq_cur = 3; s.app.last_slot = 3;
        s.play(1.2);
        for (k, v) in [(0, 0.45f32), (1, 0.28)] { s.app.shell.meters.peaks[rig_ch(k) as usize].store(v.to_bits(), std::sync::atomic::Ordering::Relaxed); }
        s.app.go_to(Area::Rig(0));
        s.save("ewi");
        // the same page with the app's own sounds: the browser, a phrase going round, a few starred
        let was = s.app.rigs[0].own.clone();
        s.app.rigs[0].own.on = true;
        s.app.rigs[0].duck = noteline_core::rig::DUCK_ON;
        s.app.rigs[0].own.stars = [0, 13, 37, 56, 77].into();
        s.app.rigs[0].own.preset = s.app.own_columns().iter().find(|c| c.0 == "glow").map_or(0, |c| c.1[0]);
        s.app.rigs[0].own.mine = [(1, Default::default()), (56, Default::default())].into();
        s.app.rigs[0].own.set = [("attack".to_string(), 12.0), ("release".to_string(), 90.0)].into();
        s.app.rigs[0].own.locks = ["attack".to_string(), "release".to_string()].into();
        s.app.snd.param = Some(0);
        s.app.rigs_changed();
        let ev = noteline_core::phrase::demo(2, -12);
        ewi.go_round(&ev);
        s.save("ewi_sounds");
        // ECHO PATCH and a second one after it, its list open
        s.app.rigs[0].own.set = [("d_mode".to_string(), 7.0), ("d_mix".to_string(), 70.0), ("d2_patch".to_string(), 12.0)].into();
        s.app.rigs[0].own.locks = ["d_mode".to_string()].into();
        s.app.rig_page.own_at = noteline_core::app::OWN_ROWS.iter().position(|r| r.0 == "d2_patch");
        s.app.rigs_changed();
        s.app.act_down(Key::X, Mods::default(), false, s.now);
        s.save("ewi_echoes");
        s.app.act_up(Key::X);
        s.app.rig_page.own_at = None;
        ewi.stop();
        s.app.snd.param = None;
        s.app.rigs[0].own = was;
        s.app.rigs[0].duck = 0.0;
        s.app.rigs_changed();
        s.app.go_to(Area::Rig(1));
        s.save("sl88");
        s.app.go_to(Area::Mixer);
        s.app.mix.inst = s.app.mix_list().len() - 2;
        s.app.mix.row = 3;
        s.save("mixer_live");
    }

    // play mode (X + Y): A has played the right hand's notes one by one; B now holds both hands' notes on the tick,
    // the cursor already waiting on the next note
    let mut s = Shot::new(Song::from_text(&eighths_piece()).expect("the 3/8 shot's song"));
    s.app.cur_v = 1; s.app.set_row(0);
    s.pad(&[X], &[Y]);
    assert!(s.app.perform);
    s.app.ring = 3;                                            // each note stops by itself a second after the button is let go
    for _ in 0..3 { s.pad(&[], &[A]); s.now += 0.3; }
    s.app.pad_down(B, s.now);
    s.now += 0.08;
    s.save("play_mode");
    s.app.pad_up(B, s.now);

    // NOTES on the PLAY line: the piano piece's notes named beside their degrees, transposed a tone down
    let mut s = Shot::new(Song::from_text(PIANO).expect("the piano shot's song"));
    s.app.cur_v = 1; s.app.set_row(0);
    s.app.song.transpose = -2;
    s.app.names = true;
    s.save("note_names");

    // repeats and jumps: the 3/8 piece's first two bars repeated, the last two with a 1st and 2nd ending, a D.C. al Fine;
    // the marks map open on the last slot (RT on the SEQ list)
    let mut s = Shot::new(Song::from_text(&eighths_piece()).expect("the 3/8 shot's song"));
    for (slot, t) in [(0, "|:"), (1, ":|2"), (1, "fine"), (2, "e1"), (2, ":|2"), (3, "e2"), (3, "dc-fine")] { s.app.song.mark_mut(slot).read(t); }
    s.app.layout = Layout::Overview;
    s.app.go_to(Area::Sequence);
    s.app.seq_cur = 3; s.app.last_slot = 3;
    s.pad(&[], &[RT]);
    s.app.marks_map = Some((4 - 1, 1));
    s.save("marks");

    // SCORE on the PLAY line: the 3/8 piece as a piano score under the pattern, playing in its second bar
    let mut s = Shot::new(Song::from_text(&eighths_piece()).expect("the 3/8 shot's song"));
    s.app.song.bars_shown = 1;
    s.app.score = true;
    s.app.cur_v = 1; s.app.set_row(0);
    s.play(1.4);
    s.save("score");

    // a meter per bar: 3/4, 5/4, 4/4, 3/4 (a tune of our own, a bass note a bar), the score over the columns with a time
    // signature where it changes, the cursor in the 5/4 bar on the PLAY line's meter field
    let bars: [(u32, &[(u32, i32, f64)], i32); 4] = [
        (3, &[(0, 64, 25.0), (4, 67, 12.5), (6, 69, 12.5), (8, 72, 25.0)], 48),
        (5, &[(0, 71, 12.5), (2, 69, 12.5), (4, 67, 25.0), (8, 64, 12.5), (10, 62, 12.5), (12, 64, 50.0)], 43),
        (4, &[(0, 65, 25.0), (4, 69, 25.0), (8, 72, 12.5), (10, 71, 12.5), (12, 69, 25.0)], 41),
        (3, &[(0, 67, 75.0)], 48)];
    let mut t = String::from("tracker 1\ntk 63000\nbpm 92\nloop -\nseq 0 1 2 3\ntrack 0 0 0 name TUNE\ntrack 0 0 0 name BASS\n");
    for (b, tune, bass) in bars {
        let rows: String = (0..4 * b).map(|r| format!(" {r}")).collect();
        t += &format!("pattern meter {b}\nvoice\nrows{rows}\n");
        for (at, p, len) in tune { t += &format!("note {at} {p} 80 {len} 0\n"); }
        t += &format!("voice\nrows{rows}\nnote 0 {bass} 70 {} 0\n", b as f64 * 25.0);
    }
    let mut s = Shot::new(Song::from_text(&t).expect("the meter shot's song"));
    s.app.score = true;
    s.app.song.bars_shown = 2;
    s.app.seq_cur = 1; s.app.last_slot = 1; s.app.set_row(0);
    s.app.go_to(Area::Play);
    s.app.seq_field = Some(noteline_core::app::Field::Meter);
    s.save("meter_per_bar");

    // the score's staves: a run up to the top of the piano under an 8va line, the left hand's staff written an octave
    // higher by hand (its clef marked 8vb), the STAFF box on the PLAY line
    let bars = [([72, 76, 79, 84, 83, 79, 76, 74], [36, 43, 48, 43]), ([72, 76, 79, 84, 88, 91, 96, 95], [33, 40, 45, 40]),
        ([96, 98, 100, 103, 100, 98, 96, 93], [29, 36, 41, 36]), ([84, 83, 79, 76, 74, 71, 74, 79], [31, 38, 43, 47])];
    let line = |ps: &[i32], step: usize, len: f64| { let mut v = String::from("voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n"); for (i, p) in ps.iter().enumerate() { v += &format!("note {} {p} 80 {len} 0\n", i * step); } v };
    let mut t = String::from("tracker 1\ntk 63000\nbpm 96\nloop -\nscore grand a 1\nseq 0 1 2 3\ntrack 0 0 0 name RH\ntrack 0 0 1 name LH\n");
    for (rh, lh) in &bars { t += "pattern\n"; t += &line(rh, 2, 12.5); t += &line(lh, 4, 25.0); }
    let mut s = Shot::new(Song::from_text(&t).expect("the staves shot's song"));
    s.app.score = true;
    s.app.seq_cur = 2; s.app.cur_v = 1; s.app.set_row(0);
    s.app.go_to(Area::Play);
    s.app.seq_field = Some(noteline_core::app::Field::Staff);
    s.save("score_staves");

    // the keyboard help
    let mut s = Shot::new(Song::demo());
    s.app.help.open = true;
    s.app.help.page = 0;
    assert!(s.app.focus == Focus::Pattern);
    s.save("help");

    // the sessions: a few uses of the app, each with its songs (made up, in a library of their own), over the 2-5-1 loop
    {
        use noteline_core::sessions::{Book, Held};
        let mut s = Shot::new(Song::drum_demo());
        let lib = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../target/test-songs/screenshots-sessions"));
        let _ = std::fs::remove_dir_all(&lib);
        std::fs::create_dir_all(&lib).unwrap();
        let (mut book, now) = (Book::default(), noteline_core::sessions::now());
        for (i, n) in ["practice", "writing"].iter().enumerate() { book.pages[i] = n.to_string(); }
        let mut put = |slot: usize, name: &str, songs: &[(&str, usize, f64, u64, bool)]| {
            book.slots[slot].name = name.to_string();
            for (song, bar, bpm, ago, dirty) in songs {
                let path = std::path::PathBuf::from(format!("{song}.song"));
                let id = book.put(slot, &path);
                let k = book.slots[slot].songs.len() - 1;
                book.slots[slot].songs[k] = Held { id, path, when: now - ago, bpm: *bpm, slot: *bar, dirty: *dirty };
            }
        };
        put(0, "piano", &[("menuet in g", 2, 92.0, 90000, false), ("invention 1", 6, 60.0, 4000, false)]);
        put(1, "ewi", &[("slow blues", 3, 66.0, 7500, false), ("long notes", 0, 60.0, 190000, false)]);
        put(2, "improvising", &[("one chord vamp", 0, 100.0, 180000, false), ("2-5-1 loop", 1, 92.0, 0, false)]);
        put(3, "reading", &[("etude 3", 11, 80.0, 440000, false)]);
        put(8, "new tune", &[("new tune", 4, 140.0, 20000, true)]);
        put(9, "", &[("sketch 4", 0, 118.0, 600000, false)]);
        book.save(&lib).unwrap();
        noteline_core::library::save(&lib.join("2-5-1 loop.song"), &Song::two_five_one()).unwrap();
        s.app.set_library(lib.clone());
        s.app.load_song(Song::two_five_one(), s.now);
        s.app.files.file = Some(lib.join("2-5-1 loop.song"));
        s.app.seq_cur = 1; s.app.last_slot = 1;
        s.pad(&[], &[Button::L3]);
        s.save("sessions");
    }

    // the SAMPLE page: the showcase's synth and fretless bass layered into one sound, caught part way through
    let mut s = Shot::new(Song::showcase());
    s.app.shell.capture = Some(noteline_synth::capture_render);
    let lib = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../target/test-songs/screenshots-capture"));
    let _ = std::fs::remove_dir_all(&lib);
    std::fs::create_dir_all(&lib).unwrap();
    s.app.set_library(lib);
    s.app.go_to(Area::Capture);
    let list = s.app.cap_list();
    for want in ["synth", "fretless"] { if let Some(i) = list.iter().position(|x| x.1 == want) { s.app.cap.inst = i; s.app.cap.on.insert(list[i].0); } }
    for (k, v) in [("from", 36.0), ("to", 84.0), ("layers", 3.0), ("vel_lo", 50.0), ("robins", 2.0), ("hold", 0.4), ("tail", 0.6), ("gap", 0.05), ("loop", 1.0)] {
        let i = noteline_core::capture::SETTINGS.iter().position(|p| p.key == k).unwrap();
        s.app.cap.vals[i] = v;
    }
    s.app.cap.param = Some(noteline_core::app::CAP_GO);
    s.app.cap_go();
    let job = s.app.cap.jobs.last().unwrap().clone();
    while job.done.load(std::sync::atomic::Ordering::Relaxed) < job.total * 3 / 5 && !job.over() { std::thread::sleep(std::time::Duration::from_micros(200)); }
    s.save("sample");
    for j in s.app.cap.jobs.clone() { j.stop(); }

    // the multi sound: a multisample from VS Chamber Orchestra (CC0, the only pack shown: others' names stay out of the
    // docs), if it is in ~/Documents/Noteline/Multisamples; its SOUNDS page with a chord held, then its browser
    let root = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Documents/Noteline").join(noteline_core::multis::DIR);
    let vsco: Vec<_> = noteline_core::multis::scan(&root).into_iter().filter(|e| e.pack == "VSCO Community Edition").collect();
    if let Some(piano) = vsco.iter().find(|e| e.name == "UprightPiano").cloned() {
        noteline_synth::multi::bank::set_root(root);
        noteline_synth::multi::bank::load_now(&piano.rel).unwrap();
        let mut song = Song::showcase();
        let multi = noteline_core::model::SOUNDS.iter().position(|x| *x == "multi").unwrap() as u8;
        let ch = song.tracks[0].ch;
        for t in song.tracks.iter_mut().filter(|t| t.ch == ch) { t.sound = multi; }
        song.multis.insert(ch, piano.rel.clone());
        let mut s = Shot::new(song);
        s.app.shell.multis = vsco;
        s.app.go_to(Area::Sounds);
        s.app.snd.inst = noteline_core::sound::instruments(&s.app.song).iter().position(|(c, _)| *c == ch).unwrap();
        s.app.snd.param = params("multi", 0).iter().position(|p| p.key == noteline_core::sound::MULTI_KEY);
        s.hold(ch, &[48, 55, 64], 0.4);
        s.save("sounds_multi");
        s.app.key_down(Key::D, Mods::default(), false, s.now); s.app.key_up(Key::D);
        for _ in 0..3 { s.app.key_down(Key::Up, Mods::default(), false, s.now); s.app.key_up(Key::Up); }
        // the one it lands on, loaded (the bank's thread does it in the app)
        let at = s.app.multi_of(ch).unwrap().to_string();
        noteline_synth::multi::bank::load_now(&at).unwrap();
        // a chord on it: what plays shows under the lists, its zones and layers on the piano
        s.hold(ch, &[48, 55, 64], 0.5);
        s.save("sounds_multi_browser");
        s.app.key_down(Key::Escape, Mods::default(), false, s.now); s.app.key_up(Key::Escape);
        // the sample editor: the cello ensemble looped (LOOP on, a shorter loop), XFADE being changed
        if let Some(cello) = s.app.shell.multis.iter().find(|e| e.name == "CelloEnsSusVib").cloned() {
            noteline_synth::multi::bank::load_now(&cello.rel).unwrap();
            s.app.song.multis.insert(ch, cello.rel.clone());
            let ps = params("multi", 0);
            let set = |s: &mut Shot, k: &str, v: f32| { let p = ps.iter().find(|p| p.key == k).unwrap(); noteline_core::sound::set_value(&mut s.app.song, ch, "multi", p, v); };
            set(&mut s, "s_loop", 3.0);
            set(&mut s, "s_len", 40.0);
            set(&mut s, "s_xfade", 200.0);
            s.app.snd.test.insert(ch, (Some(48), 110));
            s.app.snd.param = ps.iter().position(|p| p.key == "s_xfade");
            s.hold(ch, &[48], 0.6);
            s.app.key_down(Key::D, Mods::default(), false, s.now);
            s.app.key_down(Key::Right, Mods::default(), false, s.now); s.app.key_up(Key::Right);
            s.save("sounds_multi_loop");
            s.app.key_up(Key::D);
        }
    } else { println!("sounds_multi*.png skipped: no VSCO Community Edition in {}", root.display()); }
}
