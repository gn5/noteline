//! The app's own sound under a wind instrument's page (2026-12-23): a synth of its own playing the "wind" sound, whose breath
//! starts closed (no key sounds before it is blown). What comes out goes on through the page's effects, as a plugin's would.
use crate::Synth;
use noteline_core::model::Song;

/// Its level into the page's effects: about what the synth plugins there give, so going from one to the other isn't a jump.
const OUT: f32 = 4.84;

pub struct Blown { synth: Synth, on: bool, l: Vec<f32>, r: Vec<f32> }
impl Blown {
    /// For blocks of up to `max` samples: nothing is allocated later.
    pub fn new(sr: f32, max: usize) -> Blown {
        let mut synth = Synth::new(sr);
        synth.blown = true;
        Blown { synth, on: false, l: vec![0.0; max], r: vec![0.0; max] }
    }
    /// What it plays (`App::own_playing`); None: a plugin plays there instead, this one falls silent.
    pub fn follow(&mut self, song: Option<&Song>) {
        if let Some(s) = song { self.synth.follow(s); }
        self.on = song.is_some();
    }
    /// A block of `n` samples with its messages (each at its sample), all on the first channel; None: not its turn.
    pub fn play(&mut self, evs: &[(usize, [u8; 3])], n: usize) -> Option<(&[f32], &[f32])> {
        if !self.on {
            if self.synth.busy() { self.synth.midi([0xB0, 120, 0]); self.synth.render(&mut self.l[..1], &mut self.r[..1]); }
            return None;
        }
        let n = n.min(self.l.len());
        self.l[..n].fill(0.0); self.r[..n].fill(0.0);
        if !evs.is_empty() || self.synth.busy() {
            self.synth.render_events(&mut self.l[..n], &mut self.r[..n], evs);
            for x in self.l[..n].iter_mut().chain(&mut self.r[..n]) { *x *= OUT; }
        }
        Some((&self.l[..n], &self.r[..n]))
    }
}
