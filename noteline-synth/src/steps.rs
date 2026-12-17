//! Step tables: how the old chip drivers (the NES's, FamiTracker's, LSDJ's) shaped a sound. Not an envelope but short
//! lists of values, one taken each step (a 60 Hz frame, or a note value of the song's tempo: SPEED), for the volume,
//! the pulse's width, the pitch, the filter, the wave. A list either holds its last value or loops back to a step.
//!
//! The tables are fixed, picked by name (TABLE, any tonal sound; the chip's presets pick theirs), never edited: as
//! the presets, pick, never tweak.

/// One list: its values and where it loops back to when it runs out (`None`: it holds the last).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seq { pub v: &'static [i16], pub lp: Option<usize> }

impl Seq {
    /// None (the list is empty: it leaves that thing alone).
    pub const NONE: Seq = Seq { v: &[], lp: None };
    /// Step `i`'s value.
    pub fn at(&self, i: usize) -> Option<i16> {
        let n = self.v.len();
        if n == 0 { return None; }
        if i < n { return Some(self.v[i]); }
        Some(match self.lp { Some(s) if s < n => self.v[s + (i - n) % (n - s)], _ => self.v[n - 1] })
    }
}
const fn hold(v: &'static [i16]) -> Seq { Seq { v, lp: None } }
const fn lp(v: &'static [i16], from: usize) -> Seq { Seq { v, lp: Some(from) } }

/// A table: what each step does. `vol` 0..15 (× the level: 15 full), `duty` the pulse's width in %, `note` semitones
/// from the note, `cents` more, `cut` semitones the filter's cutoff moves, `wave` a wave (`params::WAVES`; -1 the
/// sound's own).
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]   // `name` is TABLE's name (`NAMES`, a const list for the page; a test keeps the two the same)
pub(crate) struct Steps { pub name: &'static str, pub vol: Seq, pub duty: Seq, pub note: Seq, pub cents: Seq, pub cut: Seq, pub wave: Seq }

const OFF: Steps = Steps { name: "off", vol: Seq::NONE, duty: Seq::NONE, note: Seq::NONE, cents: Seq::NONE, cut: Seq::NONE, wave: Seq::NONE };

// waves by their place in `params::WAVES`
const SQUARE: i16 = 1;
const TRI: i16 = 5;
const NOISE: i16 = 6;
const METAL: i16 = 7;

/// Table `t`'s step `i` for the SOUNDS page's drawings: what it sets there (level 0..1, note + cents in semitones, the
/// pulse's width 0..1, the cutoff in semitones).
pub fn step_at(t: u8, i: usize) -> noteline_core::sound::StepAt {
    let Some(s) = STEPS.get(t as usize) else { return Default::default() };
    let note = match (s.note.at(i), s.cents.at(i)) { (None, None) => None, (n, c) => Some(n.unwrap_or(0) as f32 + c.unwrap_or(0) as f32 / 100.0) };
    noteline_core::sound::StepAt { vol: s.vol.at(i).map(|v| v as f32 / 15.0), note, duty: s.duty.at(i).map(|d| d as f32 / 100.0), cut: s.cut.at(i).map(|c| c as f32) }
}

/// Every table, TABLE's list in this order (append only: songs keep the place).
pub(crate) static STEPS: &[Steps] = &[
    OFF,
    // the volume falls fast to nothing: plucks and arpeggio notes
    Steps { name: "pluck", vol: hold(&[15, 13, 11, 9, 7, 6, 5, 4, 3, 2, 1, 0]), ..OFF },
    // the volume falls to half and stays: a lead that settles
    Steps { name: "settle", vol: hold(&[15, 15, 14, 14, 13, 12, 12, 11, 10, 10, 9, 9, 8]), ..OFF },
    // the volume grows in: a soft entry, a pad
    Steps { name: "swell", vol: hold(&[3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]), ..OFF },
    // the "pew" of an NES lead: the pulse opens from thin to square
    Steps { name: "duty sweep", vol: hold(&[15, 15, 14, 13, 12, 12, 11]), duty: hold(&[12, 12, 25, 25, 37, 50]), ..OFF },
    // the width cycles thin – square – thin: a chorus-like shimmer
    Steps { name: "duty wobble", duty: lp(&[12, 18, 25, 37, 50, 37, 25, 18], 0), ..OFF },
    // the volume pulses in a loop: tremolo on the step clock
    Steps { name: "tremolo", vol: lp(&[15, 15, 12, 9, 7, 9, 12, 15], 0), ..OFF },
    // vibrato that waits: straight for a third of a second, then a wobble (60 Hz: 20 frames)
    Steps { name: "late vibrato", cents: lp(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 15, 20, 15, 8, 0, -8, -15, -20, -15, -8, 0], 20), ..OFF },
    // the chord in turn, a step each: major, minor, octave (the 0xy arpeggio)
    Steps { name: "arp major", note: lp(&[0, 4, 7], 0), ..OFF },
    Steps { name: "arp minor", note: lp(&[0, 3, 7], 0), ..OFF },
    Steps { name: "arp octave", note: lp(&[0, 12], 0), ..OFF },
    // a kick on the triangle: the pitch drops two octaves in a few frames, then silence
    Steps { name: "tri kick", vol: hold(&[15, 15, 14, 12, 9, 6, 3, 0]), note: hold(&[24, 16, 10, 5, 1, -3, -7, -10]), wave: hold(&[TRI]), ..OFF },
    // a snare: a burst of noise, then a short square body
    Steps { name: "snare", vol: hold(&[15, 13, 11, 9, 7, 5, 4, 3, 2, 1, 0]), note: hold(&[24, 12, 12, 10, 10, 8]), wave: hold(&[NOISE, NOISE, SQUARE, NOISE]), ..OFF },
    // a closed hat: a few frames of high noise
    Steps { name: "hat", vol: hold(&[12, 7, 3, 1, 0]), note: hold(&[36]), wave: hold(&[NOISE]), ..OFF },
    // an open hat: high noise ringing out
    Steps { name: "open hat", vol: hold(&[12, 11, 10, 9, 8, 7, 6, 6, 5, 5, 4, 4, 3, 3, 2, 2, 1, 1, 0]), note: hold(&[36]), wave: hold(&[NOISE]), ..OFF },
    // a crash: long noise falling slowly
    Steps { name: "crash", vol: hold(&[15, 14, 14, 13, 13, 12, 12, 12, 11, 11, 11, 10, 10, 10, 9, 9, 9, 8, 8, 8, 7, 7, 7, 6, 6, 6, 5, 5, 5, 4, 4, 4, 3, 3, 3, 2, 2, 2, 1, 1, 1, 0]), note: hold(&[30]), wave: hold(&[NOISE]), ..OFF },
    // an explosion: noise sliding down two octaves as it fades
    Steps { name: "explosion", vol: hold(&[15, 15, 15, 14, 14, 13, 13, 12, 12, 11, 11, 10, 10, 9, 9, 8, 8, 7, 7, 6, 6, 5, 5, 4, 4, 3, 3, 2, 2, 1, 1, 0]),
        note: hold(&[12, 10, 8, 7, 6, 5, 4, 3, 2, 1, 0, -1, -2, -3, -4, -5, -6, -7, -8, -9, -10, -11, -12]), wave: hold(&[NOISE]), ..OFF },
    // a laser: a thin pulse falling three octaves
    Steps { name: "laser", vol: hold(&[15, 14, 13, 12, 11, 10, 9, 8, 6, 4, 2, 0]), duty: hold(&[12]), note: hold(&[36, 31, 26, 21, 17, 13, 9, 6, 3, 0]), ..OFF },
    // a coin: the note, then a fourth up held, ringing out
    Steps { name: "coin", vol: hold(&[15, 15, 15, 15, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0]), note: hold(&[0, 0, 0, 0, 5]), ..OFF },
    // a power-up: arpeggios climbing
    Steps { name: "power up", note: hold(&[0, 4, 7, 2, 6, 9, 4, 8, 11, 5, 9, 12, 7, 11, 14, 12]), vol: hold(&[15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 14, 12, 10, 8, 6, 4, 2, 0]), ..OFF },
    // a bass that starts with a noise hit: drums and bass on one channel, as on the old consoles
    Steps { name: "hit bass", vol: hold(&[15, 15, 13, 12, 12, 11]), note: hold(&[24, 12, 0]), wave: hold(&[NOISE, -1]), ..OFF },
    // the metallic short noise as a tone: a buzzing bass or lead
    Steps { name: "metal buzz", vol: hold(&[15, 14, 13, 12, 11, 11, 10]), wave: hold(&[METAL]), ..OFF },
    // the C64 squelch: the filter falls three octaves at the start of each note
    Steps { name: "squelch", cut: hold(&[36, 30, 25, 20, 16, 12, 9, 6, 4, 2, 0]), ..OFF },
    // the filter opens and closes in a loop: a wah on the step clock
    Steps { name: "wah", cut: lp(&[0, 4, 8, 12, 16, 20, 24, 20, 16, 12, 8, 4], 0), ..OFF },
    // an echo built in: the note again quieter, three times, as FamiTracker's echo
    Steps { name: "echo", vol: hold(&[15, 15, 15, 15, 0, 0, 9, 9, 9, 0, 0, 5, 5, 5, 0, 0, 2, 2, 2, 0]), ..OFF },
];

/// TABLE's names, as `STEPS` (a test keeps the two the same).
pub const NAMES: [&str; 25] = ["off", "pluck", "settle", "swell", "duty sweep", "duty wobble", "tremolo", "late vibrato", "arp major", "arp minor",
    "arp octave", "tri kick", "snare", "hat", "open hat", "crash", "explosion", "laser", "coin", "power up", "hit bass", "metal buzz", "squelch", "wah", "echo"];

/// SPEED: how fast the steps go (and CHORD's arpeggio, and the articulations' arpeggios): frames a second, or a note
/// value of the song's tempo.
pub const SPEED_NAMES: [&str; 7] = ["60 Hz", "50 Hz", "120 Hz", "1/16", "1/32", "1/16 t", "1/64"];
/// Steps a second at `speed` (SPEED's place), a beat lasting `beat` seconds.
pub fn rate(speed: u8, beat: f32) -> f32 {
    match speed {
        0 => 60.0, 1 => 50.0, 2 => 120.0,
        3 => 4.0 / beat, 4 => 8.0 / beat, 5 => 6.0 / beat, _ => 16.0 / beat,
    }
}

/// CHORD: notes held together on the channel play one at a time, a step each (one voice, as a chip channel): up,
/// down, up and down, or in the order they were played. Off: chords as chords.
pub const CHORD_NAMES: [&str; 5] = ["off", "up", "down", "up down", "played"];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lists_hold_or_loop() {
        let h = hold(&[1, 2, 3]);
        assert_eq!((0..6).map(|i| h.at(i).unwrap()).collect::<Vec<_>>(), [1, 2, 3, 3, 3, 3]);
        let l = lp(&[1, 2, 3], 1);
        assert_eq!((0..7).map(|i| l.at(i).unwrap()).collect::<Vec<_>>(), [1, 2, 3, 2, 3, 2, 3]);
        assert_eq!(Seq::NONE.at(4), None);
        for s in STEPS {
            assert!(s.name.len() <= 12, "{}", s.name);
            assert!(s.vol.v.iter().all(|v| (0..=15).contains(v)), "{}", s.name);
            assert!(s.wave.v.iter().all(|w| (-1..crate::params::WAVES.len() as i16).contains(w)), "{}", s.name);
            assert!(s.duty.v.iter().all(|d| (5..=95).contains(d)), "{}", s.name);
            assert!([s.vol, s.duty, s.note, s.cents, s.cut, s.wave].iter().all(|q| q.lp.is_none_or(|p| p < q.v.len())), "{}", s.name);
        }
        assert!(STEPS.iter().enumerate().all(|(i, s)| STEPS[..i].iter().all(|t| t.name != s.name)));
        assert_eq!(STEPS.iter().map(|s| s.name).collect::<Vec<_>>(), NAMES);
    }
}
