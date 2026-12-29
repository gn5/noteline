//! Multisamples in Elektron's Tonverk format (2026-11-28): a folder holding an `.elmulti` text file (TOML-like:
//! `[[key-zones]]` pitch / key-center, `[[key-zones.velocity-layers]]` velocity / strategy,
//! `[[key-zones.velocity-layers.sample-slots]]` sample / loop-mode / loop-start / loop-end / loop-crossfade /
//! keep-looping-on-release) and its WAV or FLAC files. Elektron publishes no spec: the keys are the ones found in the
//! packs (Bejensed, RMR, VSCO, community ones); anything else is skipped. Loaded whole into memory, off the audio
//! thread (`bank`); the voice reads it (`play`).

pub mod bank;
mod flac;
pub mod play;
mod wav;

use std::path::Path;

/// A sound read from a file: f32, interleaved, `chans` 1 or 2 (more: the first two).
pub struct Audio { pub data: Vec<f32>, pub chans: usize, pub rate: u32 }

impl Audio {
    pub fn new(mut data: Vec<f32>, chans: usize, rate: u32) -> Audio {
        // (one NaN in a float file would stay in every filter and echo after it: silence till a restart)
        for x in &mut data { if !x.is_finite() { *x = 0.0; } }
        if chans <= 2 { return Audio { data, chans, rate }; }
        let data = data.chunks_exact(chans).flat_map(|f| [f[0], f[1]]).collect();
        Audio { data, chans: 2, rate }
    }
    pub fn frames(&self) -> usize { self.data.len() / self.chans }
    /// Frame `i` as (left, right); past either end: silence.
    #[inline]
    pub fn at(&self, i: isize) -> (f32, f32) {
        if i < 0 || i as usize >= self.frames() { return (0.0, 0.0); }
        let i = i as usize;
        if self.chans == 2 { (self.data[2 * i], self.data[2 * i + 1]) } else { let x = self.data[i]; (x, x) }
    }
}

/// A WAV or FLAC file (by its first bytes).
pub fn read_audio(path: &Path) -> Result<Audio, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if b.starts_with(b"fLaC") { flac::read(&b) } else { wav::read(&b) }.map_err(|e| format!("{}: {e}", path.display()))
}

/// How a sample loops (`loop-mode`): not at all, or forward between its loop points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LoopMode { Off, Forward }

/// One sample of a layer (`sample-slots`: a layer's samples take turns, round robin).
pub struct Slot {
    pub file: String,
    pub audio: std::sync::Arc<Audio>,
    pub looping: LoopMode,
    /// loop points in frames (end exclusive), crossfade in frames, and whether it keeps looping once let go
    pub loop_start: usize, pub loop_end: usize, pub xfade: usize, pub keep: bool,
}

/// One velocity layer of a zone.
pub struct Layer { pub vel: f32, pub slots: Vec<Slot> }

/// One key zone: from `pitch` up to the next zone's (the lowest zone also below), its samples recorded at `center`.
pub struct Zone { pub pitch: u8, pub center: f32, pub layers: Vec<Layer> }

/// One multisampled instrument, read whole.
pub struct Multi { pub name: String, pub zones: Vec<Zone>, pub bytes: usize }

impl Multi {
    /// The zone a note plays: the highest whose `pitch` is at or under it, else the lowest.
    pub fn zone_of(&self, note: u8) -> Option<usize> {
        if self.zones.is_empty() { return None; }
        Some(self.zones.iter().rposition(|z| z.pitch <= note).unwrap_or(0))
    }
    /// The layer a velocity (0..1) plays in zone `z`. Packs disagree on what `velocity` means: from 0.0 upwards (VSCO,
    /// elmconv) each layer's lowest velocity; else (MiniFreak: 1.0, 0.8 …) its highest. Either way the right one.
    pub fn layer_of(&self, z: usize, vel: f32) -> Option<usize> {
        let ls = &self.zones.get(z)?.layers;
        if ls.is_empty() { return None; }
        let lowest = ls.iter().map(|l| l.vel).fold(f32::MAX, f32::min);
        let mut best: Option<usize> = None;
        for (i, l) in ls.iter().enumerate() {
            let ok = if lowest <= 0.0 { l.vel <= vel + 1e-6 } else { l.vel + 1e-6 >= vel };
            let better = best.is_none_or(|b| if lowest <= 0.0 { l.vel > ls[b].vel } else { l.vel < ls[b].vel });
            if ok && better { best = Some(i); }
        }
        // nothing fits (a velocity under every lower bound / over every upper one): the nearest
        best.or_else(|| (0..ls.len()).min_by(|a, b| (ls[*a].vel - vel).abs().total_cmp(&(ls[*b].vel - vel).abs())))
    }
    pub fn samples(&self) -> usize { self.zones.iter().flat_map(|z| &z.layers).map(|l| l.slots.len()).sum() }
}

/// What an `.elmulti` file says, before its samples are read.
#[derive(Default, Debug, PartialEq)]
pub struct Map { pub name: String, pub zones: Vec<MapZone> }
#[derive(Default, Debug, PartialEq)]
pub struct MapZone { pub pitch: u8, pub center: f32, pub layers: Vec<MapLayer> }
#[derive(Default, Debug, PartialEq)]
pub struct MapLayer { pub vel: f32, pub slots: Vec<MapSlot> }
#[derive(Default, Debug, PartialEq)]
pub struct MapSlot { pub sample: String, pub looping: bool, pub loop_start: usize, pub loop_end: usize, pub xfade: usize, pub keep: bool }

/// An `.elmulti` file's text (forgiving: blank lines, comments, keys it doesn't know, either quote).
pub fn parse(text: &str) -> Map {
    let mut m = Map::default();
    let mut in_zone = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        match line {
            "[[key-zones]]" => { m.zones.push(MapZone::default()); in_zone = true; continue; }
            "[[key-zones.velocity-layers]]" => { if let Some(z) = m.zones.last_mut() { z.layers.push(MapLayer { vel: 1.0, ..Default::default() }); } continue; }
            "[[key-zones.velocity-layers.sample-slots]]" => {
                if let Some(l) = m.zones.last_mut().and_then(|z| z.layers.last_mut()) { l.slots.push(MapSlot::default()); }
                continue;
            }
            _ if line.starts_with('[') => { in_zone = false; continue; }
            _ => {}
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        let s = v.trim_matches(|c| c == '\'' || c == '"').to_string();
        let num = v.parse::<f64>().unwrap_or(0.0);
        if !in_zone { if k == "name" { m.name = s; } continue; }
        let Some(z) = m.zones.last_mut() else { continue };
        let slot = z.layers.last_mut().and_then(|l| l.slots.last_mut());
        match (k, slot) {
            ("pitch", _) => z.pitch = num.clamp(0.0, 127.0) as u8,
            ("key-center", _) => z.center = num as f32,
            ("velocity", _) => if let Some(l) = z.layers.last_mut() { l.vel = num.clamp(0.0, 1.0) as f32 },
            ("sample", Some(sl)) => sl.sample = s,
            ("loop-mode", Some(sl)) => sl.looping = !s.eq_ignore_ascii_case("off"),
            ("loop-start", Some(sl)) => sl.loop_start = num.max(0.0) as usize,
            ("loop-end", Some(sl)) => sl.loop_end = num.max(0.0) as usize,
            ("loop-crossfade", Some(sl)) => sl.xfade = num.max(0.0) as usize,
            ("keep-looping-on-release", Some(sl)) => sl.keep = v == "true",
            _ => {}
        }
    }
    // a zone without a key-center plays its samples at its pitch
    for z in &mut m.zones { if z.center == 0.0 && z.pitch > 0 { z.center = z.pitch as f32; } }
    m
}

/// An `.elmulti` file and its samples read whole (a sample used twice read once). Samples that can't be read are left
/// out (a zone left with none goes too); none at all is an error.
pub fn load(path: &Path) -> Result<Multi, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let map = parse(&text);
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut cache: std::collections::HashMap<String, std::sync::Arc<Audio>> = Default::default();
    let mut bytes = 0;
    let mut zones = vec![];
    for mz in map.zones {
        let mut layers = vec![];
        for ml in mz.layers {
            let mut slots = vec![];
            for ms in ml.slots {
                let audio = match cache.get(&ms.sample) {
                    Some(a) => a.clone(),
                    None => match read_audio(&dir.join(&ms.sample)) {
                        Ok(a) => { bytes += a.data.len() * 4; let a = std::sync::Arc::new(a); cache.insert(ms.sample.clone(), a.clone()); a }
                        Err(_) => continue,
                    },
                };
                let n = audio.frames();
                let end = if ms.loop_end == 0 || ms.loop_end > n { n } else { ms.loop_end };
                let start = ms.loop_start.min(end.saturating_sub(1));
                let looping = if ms.looping && end > start + 1 { LoopMode::Forward } else { LoopMode::Off };
                slots.push(Slot { file: ms.sample, audio, looping, loop_start: start, loop_end: end, xfade: ms.xfade.min(start).min(end - start), keep: ms.keep });
            }
            if !slots.is_empty() { layers.push(Layer { vel: ml.vel, slots }); }
        }
        if !layers.is_empty() { zones.push(Zone { pitch: mz.pitch, center: mz.center, layers }); }
    }
    if zones.is_empty() { return Err(format!("{}: no samples could be read", path.display())); }
    zones.sort_by_key(|z| z.pitch);
    let name = if map.name.is_empty() { path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() } else { map.name };
    Ok(Multi { name, zones, bytes })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# ELEKTRON MULTI-SAMPLE MAPPING FORMAT\nversion = 0\nname = 'Test'\n\n[[key-zones]]\npitch = 36\nkey-center = 36.0\n\n\
        [[key-zones.velocity-layers]]\nvelocity = 1.00000000\nstrategy = 'Forward'\n\n[[key-zones.velocity-layers.sample-slots]]\n\
        sample = 'a.wav'\nloop-mode = 'Forward'\nkeep-looping-on-release = true\nloop-start = 100\nloop-end = 900\nloop-crossfade = 32\n\n\
        [[key-zones.velocity-layers.sample-slots]]\nsample = \"b.wav\"\nloop-mode = 'Off'\n[[key-zones]]\npitch = 48\nkey-center = 48.5\n";

    #[test]
    fn parses_zones_layers_slots_and_loops() {
        let m = parse(TEXT);
        assert_eq!(m.name, "Test");
        assert_eq!(m.zones.len(), 2);
        let z = &m.zones[0];
        assert_eq!((z.pitch, z.center, z.layers.len(), z.layers[0].slots.len()), (36, 36.0, 1, 2));
        assert_eq!(z.layers[0].slots[0], MapSlot { sample: "a.wav".into(), looping: true, loop_start: 100, loop_end: 900, xfade: 32, keep: true });
        assert_eq!(z.layers[0].slots[1].sample, "b.wav");
        assert!(!z.layers[0].slots[1].looping);
        assert_eq!(m.zones[1].center, 48.5);
    }

    fn multi(vels: &[f32]) -> Multi {
        let a = std::sync::Arc::new(Audio::new(vec![0.0; 10], 1, 48000));
        let layers = vels.iter().map(|&vel| Layer { vel, slots: vec![Slot { file: String::new(), audio: a.clone(), looping: LoopMode::Off, loop_start: 0, loop_end: 10, xfade: 0, keep: false }] }).collect();
        Multi { name: String::new(), zones: vec![Zone { pitch: 36, center: 36.0, layers }, Zone { pitch: 48, center: 48.0, layers: vec![] }], bytes: 0 }
    }

    #[test]
    fn velocity_layers_read_either_way_round() {
        // upper bounds (MiniFreak): 1.0 0.8 0.6 0.4
        let m = multi(&[1.0, 0.8, 0.6, 0.4]);
        assert_eq!(m.layer_of(0, 1.0), Some(0));
        assert_eq!(m.layer_of(0, 0.7), Some(1));
        assert_eq!(m.layer_of(0, 0.1), Some(3));
        // lower bounds (VSCO): 0.0 0.33 0.66
        let m = multi(&[0.0, 0.33, 0.66]);
        assert_eq!(m.layer_of(0, 0.2), Some(0));
        assert_eq!(m.layer_of(0, 0.5), Some(1));
        assert_eq!(m.layer_of(0, 1.0), Some(2));
    }

    #[test]
    fn zones_cover_from_their_pitch_up() {
        let m = multi(&[1.0]);
        assert_eq!(m.zone_of(20), Some(0));
        assert_eq!(m.zone_of(47), Some(0));
        assert_eq!(m.zone_of(48), Some(1));
        assert_eq!(m.zone_of(127), Some(1));
    }
}
