//! The master's own settings and drawings (2026-11-27: EQ, GLUE's times and ratio, WIDTH, CEILING; the reverb's tail)
//! and the SOUNDS page's last page, the signal flow: every block of a sound in the order the engine runs them, lit when
//! it does something, moved by its ROUTE, the master after it. Frames 171– go to target/frames.

use noteline_core::app::{Area, Focus};
use noteline_core::model::{Song, MASTER_CH};
use noteline_core::sound::*;
use noteline_core::{view, Act, App, Canvas, Key, Mods};
use noteline_synth::{params, Synth};

const LEAD: u8 = 2;   // the metal demo's lead

struct Rig { app: App, synth: Synth, now: f64, l: Vec<f32>, r: Vec<f32> }
impl Rig {
    fn new(song: Song) -> Rig {
        let mut app = App::new(song);
        app.shell.sound_on = true;
        app.shell.sound_params = params; app.shell.sound_arts = noteline_synth::articulations; app.shell.shapes = noteline_synth::SHAPES;
        let mut synth = Synth::new(48000.0);
        synth.share_meters(&app.shell.meters);
        synth.follow(&app.song);
        Rig { app, synth, now: 1.0, l: vec![0.0; 256], r: vec![0.0; 256] }
    }
    /// The SOUNDS page on channel `ch`, the cursor on setting `key`.
    fn on(&mut self, ch: u8, key: &str) {
        self.app.go_to(Area::Sounds);
        assert_eq!(self.app.focus, Focus::Sounds);
        self.app.snd.inst = instruments(&self.app.song).iter().position(|(c, _)| *c == ch).unwrap();
        let (_, _, ps) = self.app.snd_current();
        self.app.snd.param = Some(ps.iter().position(|p| p.key == key).unwrap());
    }
    fn blocks(&mut self, n: usize, evs: &[(usize, [u8; 3])]) -> usize {
        self.synth.follow(&self.app.song);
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
    /// U / P (the pad's left stick ←→): the previous / next page.
    fn turn(&mut self, d: i32) {
        let k = if d > 0 { Key::P } else { Key::U };
        self.app.key_down(k, Mods::default(), false, self.now);
        self.app.key_up(k);
    }
    fn set(&mut self, ch: u8, sound: &str, key: &str, v: f32) { self.app.song.sound_set.insert((ch, format!("{sound}.{key}")), v); }
}

#[test]
fn the_master_has_eq_glue_width_and_ceiling_drawn() {
    let mut r = Rig::new(Song::metal_demo());
    for (k, v) in [("eq_low", 4.0), ("eq_high", -3.0), ("comp", 60.0), ("g_attack", 10.0), ("g_ratio", 6.0), ("m_width", 140.0), ("ceiling", -3.0), ("rev_type", 2.0)] {
        r.set(MASTER_CH, "master", k, v);
    }
    r.on(MASTER_CH, "room");
    r.blocks(4, &[]);
    r.blocks(20, &[(0, [0x92, 64, 120])]);
    let w = r.app.shell.meters.live.watched();
    assert_eq!(w.map(|w| w.0), Some(MASTER_CH as usize), "the master's page watches the master");
    let l = r.app.shell.meters.live.read_for(MASTER_CH);
    assert!(l.on & 1 << LIVE_MASTER != 0 && l.of(LIVE_MASTER)[0] > 0.0, "the peak into the ceiling");
    assert!(l.on & 1 << LIVE_GLUE != 0, "the glue's level");
    assert!(l.on & 1 << LIVE_REVERB != 0 && l.of(LIVE_REVERB)[0] < 0.5, "the reverb's tail started: {:?}", l.of(LIVE_REVERB));
    r.frame("171_master_page");
    for (i, key) in ["room", "eq_low", "g_attack", "ceiling"].iter().enumerate() {
        r.on(MASTER_CH, key);
        r.app.act_down(Act::Edit, Mods::default(), false, r.now);
        r.frame(&format!("17{}_master_zoom_{key}", i + 2));
        r.app.act_up(Act::Edit);
    }
}

/// The lead with a few effects on: FX's drive before the filter, FILTER 2 after it, the phaser, the delay, an LFO on the
/// cutoff, the reverb's send.
fn lead_song() -> Song {
    let mut s = Song::metal_demo();
    for (k, v) in [("od", 40.0), ("od_pre", 1.0), ("base", 200.0), ("ph_mix", 40.0), ("d_mix", 30.0), ("l1_dest", 10.0), ("l1_depth", 40.0), ("comp", 30.0)] {
        s.sound_set.insert((LEAD, format!("lead.{k}")), v);
    }
    s
}

#[test]
fn the_flow_page_follows_the_settings_and_moves_blocks_by_their_route() {
    use noteline_core::flow::{Item, STEPS};
    let mut r = Rig::new(lead_song());
    r.on(LEAD, "cutoff");
    let (_, _, ps) = r.app.snd_current();
    let pages = sound_pages(ps, r.app.snd_spot()).1;
    let last = *pages.last().unwrap();
    // P (the left stick →) past the last page: the flow page, on the block holding the setting (FILTER)
    for _ in 0..last { r.turn(1); }
    assert!(r.app.snd.flow.is_none());
    r.turn(1);
    let places = r.app.flow_places();
    let at = r.app.snd.flow.expect("past the last page: the flow page");
    // (from the modulation page: its setting isn't a block's, so the first block)
    assert_eq!(at, 0);
    r.blocks(30, &[(0, [0x92, 52, 110])]);
    r.frame("176_flow_lead");
    // FX: before the filter, so the voice lane has it and the channel lane a place for it
    let fx: Vec<usize> = places.iter().enumerate().filter(|(_, p)| matches!(p.item, Item::Step(i) if STEPS[i].label == "FX")).map(|(k, _)| k).collect();
    assert_eq!(fx.len(), 2);
    let g = |r: &Rig, k: usize| { let it = r.app.flow_places()[k].item; let Item::Step(i) = it else { panic!() }; (STEPS[i].here)(&r.app.flow_get(it)) };
    assert!(g(&r, fx[0]) && !g(&r, fx[1]), "FX runs before the filter");
    // D tapped on the channel's place: FX moves after the filter
    r.app.snd.flow = Some(fx[1]);
    r.app.key_down(Key::D, Mods::default(), false, r.now);
    r.app.key_up(Key::D);
    assert!(!g(&r, fx[0]) && g(&r, fx[1]), "FX moved after the filter");
    assert_eq!(r.app.song.sound_set.get(&(LEAD, "lead.od_pre".to_string())).copied().unwrap_or(0.0), 0.0);
    // D + → on DELAY: its mix, a popup with its drawing big
    let delay = places.iter().position(|p| matches!(p.item, Item::Step(i) if STEPS[i].label == "DELAY")).unwrap();
    r.app.snd.flow = Some(delay);
    r.app.act_down(Act::Edit, Mods::default(), false, r.now);
    r.app.act_down(Act::Right, Mods::default(), false, r.now);
    r.app.act_up(Act::Right);
    assert_eq!(r.app.song.sound_set.get(&(LEAD, "lead.d_mix".to_string())).copied(), Some(31.0));
    r.blocks(4, &[]);
    r.frame("177_flow_edit_delay");
    r.app.act_up(Act::Edit);
    // U (the left stick ←): onto DELAY's settings, the cursor on its mix
    r.turn(-1);
    assert!(r.app.snd.flow.is_none());
    let (_, _, ps) = r.app.snd_current();
    assert_eq!(ps[r.app.snd.param.unwrap()].key, "d_mix");
}

#[test]
fn the_kit_and_the_master_have_their_own_flow() {
    let mut r = Rig::new(Song::metal_demo());
    r.on(9, "kick_level");
    r.turn(1);
    assert!(r.app.snd.flow.is_some());
    r.blocks(30, &[(0, [0x99, 36, 120]), (0, [0x99, 38, 100])]);
    r.frame("178_flow_drums");
    r.on(MASTER_CH, "room");
    r.turn(1);
    assert!(r.app.snd.flow.is_some());
    r.blocks(10, &[(0, [0x92, 64, 120])]);
    r.frame("179_flow_master");
    // the paper theme (P on the pattern; the canvas turns every colour, so the page needs nothing of its own)
    r.app.paper = true;
    r.frame("179b_flow_master_paper");
}

/// D held + arrows: the popup keeps the drawing as it was when they began (grey) under the new one, and says "was … → …";
/// D let go forgets it.
#[test]
fn an_edit_shows_how_it_was_under_how_it_is() {
    let mut r = Rig::new(lead_song());
    r.on(LEAD, "cutoff");
    let (_, _, ps) = r.app.snd_current();
    let p = &ps[r.app.snd.param.unwrap()];
    let was = noteline_core::sound::value(&r.app.song, LEAD, "lead", p);
    r.app.act_down(Act::Edit, Mods::default(), false, r.now);
    for _ in 0..3 { r.app.act_down(Act::Down, Mods::default(), false, r.now); r.app.act_up(Act::Down); }
    let now = noteline_core::sound::value(&r.app.song, LEAD, "lead", p);
    assert_ne!(was, now, "the cutoff moved");
    assert_eq!(r.app.snd_before(LEAD, "cutoff"), Some(was), "the value when D + arrows began");
    r.blocks(4, &[]);
    r.frame("180_edit_ghost_cutoff");
    r.app.act_up(Act::Edit);
    assert_eq!(r.app.snd_before(LEAD, "cutoff"), None);
}

/// Every setting the flow page names (its blocks' keys, the ones D + arrows change, the sources') is one some sound has:
/// a renamed key would leave a block that never shows.
#[test]
fn every_key_the_flow_page_names_is_a_real_setting() {
    use noteline_core::flow::{SOURCES, STEPS};
    let has = |k: &str| noteline_core::model::SOUNDS.iter().chain(["master"].iter()).any(|s| params(s, 0).iter().any(|p| p.key == k));
    for s in STEPS.iter() {
        for k in s.keys.iter().chain(s.show.iter()) { assert!(has(k), "{}: no sound has {k}", s.label); }
    }
    for (label, keys, _) in SOURCES.iter() {
        for k in keys.iter() { assert!(has(k), "{label}: no sound has {k}"); }
    }
}

/// The flow page's wires follow the levels while the sound plays; when the engine stops (a plugin whose host stopped
/// processing keeps its last meters) the page goes still.
#[test]
fn the_flow_page_goes_still_when_the_engine_stops() {
    let mut r = Rig::new(lead_song());
    r.on(LEAD, "cutoff");
    for _ in 0..6 { if r.app.snd.flow.is_none() { r.turn(1); } }
    assert!(r.app.snd.flow.is_some());
    assert!(r.blocks(30, &[(0, [0x92, 52, 110])]) > 20, "the wires move with the chord");
    assert!(noteline_core::sound::meter(&r.app.shell.meters, LEAD) > 1e-4, "still ringing");
    let mut due = 0;
    for i in 1..60 { if r.app.frame_due(r.now + i as f64 / 60.0, 1.0 / 60.0) { due += 1; } }
    assert!(due < 25, "no blocks for a second: still after 0.3 s ({due} frames)");
}

#[test]
fn audio_unit_effects_show_on_the_flow_page_where_they_play() {
    // (2026-11-27) an effect after the lead's PAN, two on the master after the reverb comes back; each its own page
    let mut r = Rig::new(lead_song());
    let names = [("aufx:sMas:oDin", "ValhallaSupermassive"), ("aufx:plat:oDin", "ValhallaPlate"), ("aufx:HOLE:TIDE", "Blackhole (No MIDI)")];
    r.app.shell.au_effects = names.iter().map(|(i, n)| (i.to_string(), n.to_string())).collect();
    for (id, _) in names { r.app.shell.au_info.insert(id.into(), noteline_core::aufx::sample(id).unwrap().0); }
    assert!(r.app.takes_fx(LEAD) && r.app.takes_fx(MASTER_CH));
    r.app.add_fx(LEAD, 0);
    r.app.add_fx(MASTER_CH, 1);
    r.app.add_fx(MASTER_CH, 2);
    r.app.snd.plug = None;
    // the SOUNDS list: the lead, its effect, the add row under it
    r.on(LEAD, "cutoff");
    let lead = r.app.snd.inst;
    let rows = r.app.snd_rows();
    let at = rows.iter().position(|x| *x == (lead, None)).unwrap();
    assert_eq!(&rows[at + 1..at + 3], &[(lead, Some(0)), (lead, Some(noteline_core::app::ADD_FX))]);
    let (_, _, ps) = r.app.snd_current();
    let last = *sound_pages(ps, r.app.snd_spot()).1.last().unwrap();
    for _ in 0..=last { r.turn(1); }
    assert!(r.app.snd.flow.is_some());
    r.blocks(10, &[(0, [0x92, 52, 110])]);
    r.frame("176b_flow_au");
}
