//! The built-in sounds' presets and articulations: fixed in the program (nothing here is ever saved or changed
//! by the player). A preset is a name and the values it gives some of its sound's settings (the rest keep the
//! sound's own defaults); the SOUNDS page shows them as that sound's defaults, and the song keeps only what the
//! player turned away from them. An articulation (the `ART` fx on a note, `noteline_core::sound::ARTS`) changes how
//! one note is struck: each instrument lists those it plays and what each does to its envelope, filter, pitch…
//!
//! One file per family of instruments, so each can be worked on alone: `lead` (lead, synth), `guitar` (guitar,
//! clean), `bass` (bass, fretless), `chip`, `keys`, `wave` (wave, macro), `drums`. The first preset of a sound
//! that was there before presets is the sound as it was (no values): old songs sound the same.

mod bass;
mod chip;
mod drums;
mod guitar;
mod keys;
mod lead;
mod multi;
mod wave;
pub(crate) mod wind;

/// A preset: its name (the PRESET list) and the values it sets, by setting key (`params.rs`).
pub(crate) struct PresetDef { pub name: &'static str, pub set: &'static [(&'static str, f32)] }

/// What an articulation does to a note. Multipliers are 1.0 and amounts 0.0 when it leaves something alone
/// (`PLAIN`); write one as `Art { name: "ghost", vel: 0.35, decay: 0.4, ..PLAIN }`.
///
/// Tonal sounds use all but the `flam` fields; the drum kit uses `vel`, `decay`, `pitch`, `click*` and `flam*`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Art {
    /// its name in `noteline_core::sound::ARTS` ("ghost", "slap", …)
    pub name: &'static str,
    /// × the velocity (after the curve: 0.4 is about -8 dB)
    pub vel: f32,
    /// × the amp envelope's attack, decay, sustain level, release
    pub attack: f32, pub decay: f32, pub sustain: f32, pub release: f32,
    /// × the filter's cutoff and its envelope amount; `sweep`: octaves the cutoff moves over the note (+ opens,
    /// − closes), most of the way in `sweep_ms` (a wah, a swell into brightness)
    pub cutoff: f32, pub fenv: f32, pub sweep: f32, pub sweep_ms: f32,
    /// semitones the note sounds away from its pitch (a harmonic: 12, 19, 24)
    pub pitch: f32,
    /// another copy of the main wave `layer_st` semitones away, at this level (0..1): octave, fifth, sub, a pinch squeal
    pub layer: f32, pub layer_st: f32,
    /// it starts `scoop` semitones off and slides on in `scoop_ms` (a slide in); after its release it falls `fall` semitones
    pub scoop: f32, pub scoop_ms: f32, pub fall: f32,
    /// × the vibrato depth, then `vib_cents` more (so a sound with none gets some); `vib_now`: from the start (not
    /// after a quarter second)
    pub vib: f32, pub vib_cents: f32, pub vib_now: bool,
    /// a fast arpeggio (chiptune): semitones above the note in turn, `arp_ms` each (empty: none). A trill is [0, 2].
    pub arp: &'static [i8], pub arp_ms: f32,
    /// tremolo picking: the level dips by `trem` (0..1) and comes back `trem_hz` times a second, each a fresh pick
    pub trem: f32, pub trem_hz: f32,
    /// a transient on top, after the filter: half noise, half a sine at `click_hz`, gone in `click_ms` (pick, slap,
    /// key click, a stick on the rim)
    pub click: f32, pub click_ms: f32, pub click_hz: f32,
    /// × the FM amount; semitones of hard sync added; noise added (0..1)
    pub fm: f32, pub sync: f32, pub noise: f32,
    /// legato: no new attack when a note is still sounding on the channel: that voice slides over in `glide_ms`
    /// (a hammer-on, a slurred lead line)
    pub legato: bool, pub glide_ms: f32,
    /// drums: `flam` grace hits `flam_ms` apart at `flam_vel` × the velocity, then the hit itself
    pub flam: u8, pub flam_ms: f32, pub flam_vel: f32,
    /// the whammy bar: the pitch goes down `dive` semitones over `dive_ms` while held (a dive bomb); it wobbles
    /// `flutter` semitones `flutter_hz` times a second (a flutter)
    pub dive: f32, pub dive_ms: f32, pub flutter: f32, pub flutter_hz: f32,
}

pub(crate) const PLAIN: Art = Art {
    name: "", vel: 1.0, attack: 1.0, decay: 1.0, sustain: 1.0, release: 1.0,
    cutoff: 1.0, fenv: 1.0, sweep: 0.0, sweep_ms: 120.0, pitch: 0.0, layer: 0.0, layer_st: 12.0,
    scoop: 0.0, scoop_ms: 60.0, fall: 0.0, vib: 1.0, vib_cents: 0.0, vib_now: false, arp: &[], arp_ms: 0.0, trem: 0.0, trem_hz: 12.0,
    click: 0.0, click_ms: 4.0, click_hz: 2500.0, fm: 1.0, sync: 0.0, noise: 0.0, legato: false, glide_ms: 45.0,
    flam: 0, flam_ms: 25.0, flam_vel: 0.5, dive: 0.0, dive_ms: 800.0, flutter: 0.0, flutter_hz: 8.0,
};

/// A sound's presets, in the PRESET list's order (at least one).
pub(crate) fn presets(sound: &str) -> &'static [PresetDef] {
    match sound {
        "lead" => lead::LEAD, "synth" => lead::SYNTH, "guitar" => guitar::GUITAR, "clean" => guitar::CLEAN,
        "bass" => bass::BASS, "fretless" => bass::FRETLESS, "chip" => chip::CHIP, "keys" => keys::KEYS,
        "wave" => wave::WAVE, "macro" => wave::MACRO, "drums" => drums::DRUMS,
        "multi" => multi::MULTI, "wind" => wind::WIND,
        _ => &[PresetDef { name: "default", set: &[] }],
    }
}

/// A sound's presets in subgroups (2026-11-25): (subgroup, its presets' names), the PRESET popup's tabs. Only how the
/// list is shown: a song keeps a preset by its place in `presets`, so new presets still go on the end of that.
pub(crate) type Groups = &'static [(&'static str, &'static [&'static str])];

/// A sound's subgroups (none: an empty list).
pub(crate) fn groups(sound: &str) -> Groups {
    match sound {
        "lead" => lead::LEAD_GROUPS, "synth" => lead::SYNTH_GROUPS, "guitar" => guitar::GUITAR_GROUPS, "clean" => guitar::CLEAN_GROUPS,
        "bass" => bass::BASS_GROUPS, "fretless" => bass::FRETLESS_GROUPS, "chip" => chip::CHIP_GROUPS, "keys" => keys::KEYS_GROUPS,
        "wave" => wave::WAVE_GROUPS, "macro" => wave::MACRO_GROUPS, "drums" => drums::DRUMS_GROUPS,
        "multi" => multi::MULTI_GROUPS, "wind" => wind::WIND_GROUPS,
        _ => &[],
    }
}

/// The subgroup a sound's preset is in ("" if none).
pub(crate) fn sub_of(sound: &str, name: &str) -> &'static str {
    groups(sound).iter().find(|(_, v)| v.contains(&name)).map_or("", |(g, _)| g)
}

/// A sound's articulations, in the order the fx kinds map shows them.
pub(crate) fn arts(sound: &str) -> &'static [Art] {
    match sound {
        "lead" => lead::LEAD_ARTS, "synth" => lead::SYNTH_ARTS, "guitar" => guitar::GUITAR_ARTS, "clean" => guitar::CLEAN_ARTS,
        "bass" => bass::BASS_ARTS, "fretless" => bass::FRETLESS_ARTS, "chip" => chip::CHIP_ARTS, "keys" => keys::KEYS_ARTS,
        "wave" => wave::WAVE_ARTS, "macro" => wave::MACRO_ARTS, "drums" => drums::DRUMS_ARTS, "wind" => lead::LEAD_ARTS,
        _ => &[],
    }
}

/// The articulation a sound plays for `ARTS` place `k` (`None`: it has none by that name: the note plays plain).
pub(crate) fn art_for(sound: &str, k: usize) -> Option<&'static Art> {
    let name = noteline_core::sound::ARTS.get(k)?.1;
    arts(sound).iter().find(|a| a.name == name)
}

/// The articulations each sound plays, as places in `ARTS`, for the app (`App::shell.sound_arts`). Made once.
pub fn articulations(sound: &str) -> &'static [u8] {
    static ALL: std::sync::OnceLock<Vec<(&'static str, Vec<u8>)>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| crate::params::SOUND_NAMES.iter().map(|&s| {
        (s, arts(s).iter().filter_map(|a| noteline_core::sound::art_index(a.name).map(|i| i as u8)).collect())
    }).collect());
    all.iter().find(|(s, _)| *s == sound).map_or(&[], |(_, v)| v.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{params, SOUND_NAMES};

    #[test]
    fn every_preset_sets_settings_its_sound_has_within_their_ranges() {
        for s in SOUND_NAMES {
            let own = params(s, 0);
            assert!(!presets(s).is_empty(), "{s}");
            for (i, d) in presets(s).iter().enumerate() {
                assert!(!d.name.is_empty() && d.name.len() <= 14, "{s} preset {i} name '{}' (1–14 characters)", d.name);
                assert!(presets(s)[..i].iter().all(|e| e.name != d.name), "{s}: two presets named {}", d.name);
                for (k, v) in d.set {
                    let p = own.iter().find(|p| p.key == *k).unwrap_or_else(|| panic!("{s} preset {}: no setting {k}", d.name));
                    assert!(*v >= p.min && *v <= p.max, "{s} preset {}: {k} = {v} outside {}..{}", d.name, p.min, p.max);
                    assert!(k != &noteline_core::sound::PRESET_KEY, "{s} preset {} sets PRESET", d.name);
                }
                // every preset's list: the same settings in the same order
                let l = params(s, i);
                assert_eq!(l.len(), own.len());
                assert!(l.iter().zip(own).all(|(a, b)| a.key == b.key));
            }
        }
    }

    #[test]
    fn every_preset_is_in_one_subgroup_listed_as_the_popup_shows_them() {
        for s in SOUND_NAMES {
            let (defs, gs) = (presets(s), groups(s));
            assert!(!gs.is_empty(), "{s} has no subgroups");
            for d in defs {
                let n = gs.iter().filter(|(_, v)| v.contains(&d.name)).count();
                assert_eq!(n, 1, "{s}: preset {} is in {n} subgroups", d.name);
            }
            let place = |name: &str| defs.iter().position(|d| d.name == name).unwrap_or_else(|| panic!("{s}: no preset {name}"));
            // the subgroups in the order their first preset comes, each one's names in the list's order
            let firsts: Vec<usize> = gs.iter().map(|(_, v)| place(v[0])).collect();
            assert!(firsts.windows(2).all(|w| w[0] < w[1]), "{s}: subgroups out of order {firsts:?}");
            for (g, v) in gs {
                assert!(!v.is_empty() && g.len() <= 10, "{s}: subgroup {g}");
                assert!(v.windows(2).all(|w| place(w[0]) < place(w[1])), "{s} {g}: names out of the list's order");
            }
        }
    }

    #[test]
    fn every_articulation_is_in_the_shared_list_once() {
        for s in SOUND_NAMES {
            let a = arts(s);
            for (i, x) in a.iter().enumerate() {
                assert!(noteline_core::sound::art_index(x.name).is_some(), "{s}: '{}' is not in noteline_core::sound::ARTS", x.name);
                assert!(a[..i].iter().all(|y| y.name != x.name), "{s}: {} twice", x.name);
            }
            assert_eq!(articulations(s).len(), a.len());
        }
        let codes: Vec<&str> = noteline_core::sound::ARTS.iter().map(|a| a.0).collect();
        for (i, c) in codes.iter().enumerate() { assert!(!codes[..i].contains(c), "label {c} twice"); }
    }
}
