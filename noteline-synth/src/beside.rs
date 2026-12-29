//! The drums the RHY page's chain plays beside the song (2026-12-15): a synth of their own, so a kit of theirs on channel 10 and
//! the song's own drums never meet; mixed in at the master's level, past its reverb, so MIXER's master volume holds for both.
use crate::{Rigs, Synth, MASTER};
use noteline_core::{model::Song, player::MidiEvent};

pub struct Beside { synth: Synth, evs: Vec<(usize, [u8; 3])>, l: Vec<f32>, r: Vec<f32>, none: Vec<f32> }
impl Beside {
    /// For blocks of up to `max` samples: nothing is allocated later.
    pub fn new(sr: f32, max: usize) -> Beside { Beside { synth: Synth::new(sr), evs: Vec::with_capacity(2048), l: vec![0.0; max], r: vec![0.0; max], none: vec![0.0; max] } }
    pub fn room(&mut self, max: usize) { if self.l.len() < max { for b in [&mut self.l, &mut self.r, &mut self.none] { b.resize(max, 0.0); } } }
    /// `bpm`: the tempo heard now.
    pub fn follow(&mut self, song: Option<&Song>, bpm: f64) { if let Some(s) = song { self.synth.follow_at(s, bpm); } }
    /// This block's hits (it starts at `t0`, `n` samples).
    pub fn take<'a>(&mut self, events: impl Iterator<Item = &'a MidiEvent>, t0: f64, n: usize) {
        let sr = self.synth.sample_rate() as f64;
        self.evs.clear();
        self.evs.extend(events.map(|e| ((((e.t - t0) * sr).round().max(0.0) as usize).min(n.saturating_sub(1)), e.msg)));
    }
    pub fn busy(&self) -> bool { !self.evs.is_empty() || self.synth.busy() }
    /// Its sound this block, for `Synth::render_events_rigs` (what the rigs play is added by `add`); None: quiet.
    pub fn play(&mut self, n: usize) -> Option<Rigs<'_>> {
        if !self.busy() { return None; }
        let n = n.min(self.l.len());
        self.l[..n].fill(0.0); self.r[..n].fill(0.0);
        self.synth.render_events(&mut self.l[..n], &mut self.r[..n], &self.evs);
        self.evs.clear();
        // (the song's master takes its own level off again)
        for x in self.l[..n].iter_mut().chain(&mut self.r[..n]) { *x /= MASTER; }
        Some(Rigs { send: [&self.none[..n], &self.none[..n]], past: [&self.l[..n], &self.r[..n]] })
    }
    /// The same, added to what else goes past the song's master effects.
    pub fn add(&mut self, l: &mut [f32], r: &mut [f32]) {
        let Some(b) = self.play(l.len()) else { return };
        for (o, x) in l.iter_mut().zip(b.past[0]) { *o += x; }
        for (o, x) in r.iter_mut().zip(b.past[1]) { *o += x; }
    }
}
