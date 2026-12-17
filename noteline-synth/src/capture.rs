//! The SAMPLE page's renderer for the built-in sounds (`noteline_core::capture`): a synth of its own following a copy of
//! the song, played only on the channels captured (together: their sounds mixed), off the audio thread.

use noteline_core::capture::Render;
use noteline_core::model::{Song, MASTER_CH};

struct Built { synth: crate::Synth, song: Song, multis: Vec<String> }

impl Render for Built {
    fn render(&mut self, evs: &[(usize, [u8; 3])], l: &mut [f32], r: &mut [f32]) {
        l.fill(0.0);
        r.fill(0.0);
        self.synth.render_events(l, r, evs);
    }
    /// The multi channels: their samples loaded (asked for until they are).
    fn ready(&mut self) -> bool {
        self.synth.follow(&self.song);
        self.multis.iter().all(|p| crate::multi::bank::get(p).is_some())
    }
}

/// The song as a capture plays it: dry (`master` off) = the master's settings dropped and its reverb off.
pub fn capture_song(song: &Song, master: bool) -> Song {
    let mut song = song.clone();
    if !master {
        song.sound_set.retain(|(c, _), _| *c != MASTER_CH);
        song.sound_set.insert((MASTER_CH, "master.rev_on".to_string()), 0.0);
    }
    song
}

/// Channels `chs` (their built-in sounds, played together) at `rate`, with the master's reverb, EQ, glue and limiter
/// (`master`) or dry.
pub fn capture_render(song: &Song, chs: &[u8], rate: u32, master: bool) -> Result<Box<dyn Render>, String> {
    let patches = crate::patches(song);
    if let Some(ch) = chs.iter().find(|c| patches.get(**c as usize).is_none_or(|p| *p == crate::Patch::Off)) {
        return Err(format!("channel {} plays no built-in sound", ch + 1));
    }
    let song = capture_song(song, master);
    let mut synth = crate::Synth::new(rate as f32);
    synth.follow(&song);
    let multis = chs.iter().filter(|c| patches[**c as usize] == crate::Patch::Multi).filter_map(|c| song.multis.get(c).cloned()).collect();
    Ok(Box::new(Built { synth, song, multis }))
}
