//! The built-in sounds allocate nothing once made: songs playing through them (CC columns driving settings), a CC
//! message, a channel switched to another sound while playing, the first wave note (its tables are made with the
//! synth, not on the audio thread). Allocations are counted on this thread only.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use noteline_core::model::*;
use noteline_core::transport::Transport;
use noteline_core::App;
use noteline_synth::Synth;

struct Counting;
thread_local! {
    static COUNT: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { note(); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { note(); System.realloc(p, l, n) }
}
fn note() { let _ = COUNT.try_with(|c| if c.get() { ALLOCS.with(|a| a.set(a.get() + 1)) }); }
#[global_allocator]
static A: Counting = Counting;

fn allocs(f: impl FnOnce()) -> usize {
    ALLOCS.with(|a| a.set(0));
    COUNT.with(|c| c.set(true));
    f();
    COUNT.with(|c| c.set(false));
    ALLOCS.with(|a| a.get())
}

const N: usize = 256;
const SR: f64 = 48000.0;

/// What the shells do each block: follow the song, run the transport, render what plays here.
struct Shell { app: App, synth: Synth, tr: Transport<()>, t: f64, evs: Vec<(usize, [u8; 3])>, l: Vec<f32>, r: Vec<f32> }
impl Shell {
    fn new(song: Song) -> Shell {
        let mut app = App::new(song);
        app.shell.sound_on = true; app.shell.sound_params = noteline_synth::params;
        let synth = Synth::new(SR as f32);
        Shell { app, synth, tr: Transport::new(), t: 1.0, evs: Vec::with_capacity(4096), l: vec![0.0; N], r: vec![0.0; N] }
    }
    fn blocks(&mut self, n: usize) {
        for _ in 0..n {
            let (t0, t1) = (self.t, self.t + N as f64 / SR);
            self.synth.follow(&self.app.song);
            let synth = &self.synth;
            self.tr.block(&mut self.app, t0, t1, 0.5 / SR, None, Some(0.01), 0.0, |e| synth.takes(&e.msg).then_some(()));
            self.evs.clear();
            for (e, _) in &self.tr.here { self.evs.push(((((e.t - t0) * SR).round().max(0.0) as usize).min(N - 1), e.msg)); }
            self.synth.render_events(&mut self.l, &mut self.r, &self.evs);
            self.t = t1;
        }
    }
    fn round(&self) -> usize { (self.app.song.seq.len() as f64 * self.app.song.step_dur() * 16.0 / (N as f64 / SR)) as usize + 50 }
}

#[test]
fn songs_play_through_the_sounds_allocating_nothing() {
    for song in [Song::showcase(), Song::drum_demo(), Song::metal_demo()] {
        let mut s = Shell::new(song);
        s.app.toggle_play(s.t);
        let round = s.round();
        s.blocks(round);                                   // once round: the lists grow to what the song needs
        assert_eq!(allocs(|| s.blocks(round)), 0, "playing");
    }
}

/// The RHY page's chain through a synth of its own (2026-12-15): as loud as the same hits in the song, quiet when off,
/// and nothing allocated.
#[test]
fn the_rhythm_chain_plays_through_its_own_synth() {
    use noteline_synth::Beside;
    let mut s = Shell::new(Song::two_five_one());
    for t in &mut s.app.song.tracks { t.mute = true; }
    let mut b = Beside::new(SR as f32, N);
    let mut peak = [0.0f32; 2];
    let go = |s: &mut Shell, b: &mut Beside, n: usize| {
        let mut p = 0.0f32;
        for _ in 0..n {
            let (t0, t1) = (s.t, s.t + N as f64 / SR);
            s.synth.follow(&s.app.song); b.follow(s.app.rhythm_song(), s.app.song.bpm);
            s.tr.block(&mut s.app, t0, t1, 0.5 / SR, None, Some(0.01), 0.0, |_| Some(()));
            b.take(s.tr.rhythm(), t0, N);
            s.l.fill(0.0); s.r.fill(0.0);
            s.synth.render_events_rigs(&mut s.l, &mut s.r, &[], None, None, b.play(N));
            p = s.l.iter().chain(&s.r).fold(p, |m, x| m.max(x.abs()));
            s.t = t1;
        }
        p
    };
    s.app.toggle_play(s.t);
    let off = go(&mut s, &mut b, 400);
    s.app.toggle_rhythm(s.t);
    peak[0] = go(&mut s, &mut b, 2500);
    assert_eq!(allocs(|| { go(&mut s, &mut b, 2500); }), 0, "the chain beside the song");
    assert_eq!(off, 0.0);
    // another chain picked, back: still nothing
    assert_eq!(allocs(|| { for c in [1, 7, 0] { s.app.rhythm.as_mut().unwrap().inner.as_mut().unwrap().chain = c; go(&mut s, &mut b, 400); } }), 0, "chains switched");
    // the same tick played by the synth itself, at the same velocity
    let mut own = Synth::new(SR as f32);
    own.follow(s.app.rhythm_song().unwrap());
    for k in 0..40 { s.l.fill(0.0); s.r.fill(0.0); own.render_events(&mut s.l, &mut s.r, if k == 0 { &[(0, [0x99, 76, 127])] } else { &[] }); peak[1] = s.l.iter().chain(&s.r).fold(peak[1], |m, x| m.max(x.abs())); }
    assert!(peak[0] > 0.05 && (peak[0] / peak[1] - 1.0).abs() < 0.1, "{peak:?}");
}

#[test]
fn a_cc_a_new_sound_and_the_first_wave_note_allocate_nothing() {
    let mut s = Shell::new(Song::showcase());
    s.blocks(4);
    let wave = SOUNDS.iter().position(|n| *n == "wave").unwrap() as u8;
    let ch = s.app.song.tracks[0].ch;
    let n = allocs(|| {
        // CCs that drive settings, on a tonal channel and on the drums
        for v in 0..100u8 { s.synth.midi([0xB0 | ch, 74, v]); s.synth.midi([0xB9, 74, v]); }
        // another sound on a channel while playing, then its first notes (the wave sound's tables)
        s.app.song.tracks[0].sound = wave;
        s.blocks(2);
        s.synth.render_events(&mut s.l, &mut s.r, &[(0, [0x90 | ch, 60, 100]), (100, [0x90 | ch, 64, 100])]);
        s.blocks(2);
    });
    assert_eq!(n, 0, "allocations");
    assert_eq!(s.synth.patch(ch as usize), noteline_synth::Patch::Wave);
    assert!(s.l.iter().any(|x| *x != 0.0), "the wave note sounds");
}

#[test]
fn the_sounds_page_watching_allocates_nothing() {
    // the SOUNDS page's live drawings: the engine stores where each LFO, envelope and effect of the watched channel is
    let mut song = Song::metal_demo();
    for (k, v) in [("l1_dest", 10.0), ("l2_dest", 2.0), ("l2_mode", 1.0), ("l3_dest", 3.0), ("l3_mode", 3.0), ("e1_dest", 10.0),
                   ("e2_dest", 9.0), ("e2_loop", 1.0), ("vibrato", 20.0), ("ph_mix", 40.0), ("fl_mix", 40.0), ("rot_mix", 40.0)] {
        song.sound_set.insert((2, format!("lead.{k}")), v);
    }
    let mut s = Shell::new(song);
    s.synth.share_meters(&s.app.shell.meters);
    s.app.shell.meters.live.watch.store(noteline_core::sound::watch_word(Some(2), (1 << noteline_core::sound::LIVE_KINDS) - 1), std::sync::atomic::Ordering::Relaxed);
    s.app.toggle_play(s.t);
    let round = s.round();
    s.blocks(round);
    let before = s.app.shell.meters.live.blocks.load(std::sync::atomic::Ordering::Relaxed);
    assert_eq!(allocs(|| s.blocks(round)), 0, "playing, watched");
    assert!(s.app.shell.meters.live.blocks.load(std::sync::atomic::Ordering::Relaxed) > before, "the engine stored nothing");
    assert!(s.app.shell.meters.live.read_for(2).on != 0, "nothing shown");
}

/// CROSSFADE (2026-12-16): presets, instruments, settings and samples crossing while a song plays, HOLD on: nothing allocated.
#[test]
fn crossfades_allocate_nothing() {
    let mut song = Song::two_five_one();
    for k in ["sound", "set", "notes"] { for s in ["synth", "bass", "keys", "wave"] { for ch in [0, 1] { song.sound_set.insert((ch, format!("{s}.xf_{k}")), 400.0); } } }
    let mut songs = vec![];
    // what the app would have made of the song, key by key (the app's own edits aren't on the audio thread)
    for k in 0..24usize {
        let mut s = song.clone();
        match k % 4 {
            0 => noteline_core::sound::set_preset(&mut s, 1, "synth", k),
            1 => { for t in s.tracks.iter_mut().filter(|t| t.ch == 1) { t.sound = SOUNDS.iter().position(|n| *n == ["keys", "wave"][k / 4 % 2]).unwrap() as u8; } }
            2 => { s.sound_set.insert((1, "synth.cutoff".into()), 300.0 * k as f32); s.sound_set.insert((0, "bass.volume".into()), -6.0); }
            _ => {}
        }
        songs.push(s);
    }
    let mut s = Shell::new(song);
    s.synth.set_hold(true);
    s.app.player.hold = true;
    s.app.toggle_play(s.t);
    let round = s.round();
    s.blocks(round);
    for (k, v) in songs.into_iter().enumerate() {
        let old = std::mem::replace(&mut s.app.song, v);
        assert_eq!(allocs(|| s.blocks(if k % 2 == 0 { 20 } else { 120 })), 0, "change {k}");
        drop(old);
    }
}

/// The EWI page's own sounds: the phrase going round, another sound on every block or so, the breath and the plate, let go.
#[test]
fn the_apps_own_wind_sounds_allocate_nothing() {
    use noteline_core::rig::{Rig, EWI};
    let mut a = App::new(Song::demo());
    a.shell.sound_params = noteline_synth::params;
    let mut rig = Rig::default();
    rig.own.on = true;
    a.set_rigs([rig, Rig::default()]);
    let e = a.shell.rigs[EWI].clone();
    let mut b = noteline_synth::Blown::new(SR as f32, N);
    let mut evs = Vec::with_capacity(2048);
    let n = a.own_columns().iter().map(|c| c.1.len()).sum::<usize>();
    let ev = noteline_core::phrase::demo(2, 0);
    let mut count = 0;
    a.rigs_changed();
    b.follow(a.own_playing());
    for i in 0..n {
        a.rigs[EWI].own.preset = i;
        // (the published delay patches in turn, a second one after the first or beside it)
        a.rigs[EWI].own.set = [("d_mode".to_string(), (5 + i % 27) as f32), ("d_mix".to_string(), 100.0), ("d2_patch".to_string(), (i % 28) as f32), ("d2_way".to_string(), (i / 2 % 2) as f32)].into();
        a.rigs_changed();                                          // (the app's thread: may allocate)
        count += allocs(|| {
            if i == 0 { e.go_round(&ev); }
            if i == n / 2 { e.play([0x90, 60, 127]); }
            if i == n / 2 + 1 { e.play([0x80, 60, 0]); e.go_round(&ev); }
            for _ in 0..12 { b.follow(a.own_playing()); evs.clear(); e.take_block(&mut evs, N, SR); assert!(b.play(&evs, N).is_some()); }
            if i == n - 1 { e.stop(); }
        });
    }
    assert_eq!(count, 0);
}
