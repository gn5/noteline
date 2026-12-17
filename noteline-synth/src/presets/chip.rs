//! Presets and articulations: chip (see `presets/mod.rs`).
//!
//! Chiptune: bare pulses, a triangle, PWM and sync as on the NES, Game Boy and C64. Kept raw: one oscillator copy,
//! no chorus, drive 1, a little echo and room at most. Most presets have a small vibrato that comes in after a
//! quarter second (as the old sound drivers did), which the vibrato articulation deepens from the start.

use super::{Art, PresetDef, PLAIN};

pub(crate) static CHIP: &[PresetDef] = &[
    // the NES pulse at 25 %: the classic nasal chip lead, a late vibrato on long notes
    PresetDef { name: "nes pulse 25", set: &[("vibrato", 12.0)] },
    // the NES pulse at 50 %: a hollow square, rounder than 25 %
    PresetDef { name: "nes square", set: &[("pw", 50.0), ("vibrato", 12.0), ("volume", -1.0)] },
    // the NES pulse at 12.5 %: thin and buzzy, cuts through a mix
    PresetDef { name: "nes pulse 12", set: &[("pw", 12.5), ("vibrato", 12.0), ("volume", 2.0)] },
    // the NES triangle as a bass: soft, no echo, steady (play it low)
    PresetDef { name: "tri bass", set: &[("wave", 3.0), ("sustain", 100.0), ("release", 25.0), ("vibrato", 6.0),
        ("tight", 30.0), ("d_mix", 0.0), ("reverb", 0.0), ("volume", 3.0)] },
    // a C64 lead: a pulse whose width sweeps with the LFO, a resonant SID-like low pass, a quick glide
    PresetDef { name: "c64 pwm", set: &[("pw", 50.0), ("pwm", 75.0), ("vib_rate", 4.0), ("vibrato", 15.0), ("glide", 30.0),
        ("cutoff", 2600.0), ("reso", 35.0), ("env", 3000.0), ("fdecay", 250.0), ("volume", 0.5)] },
    // a C64 sync lead: a saw hard-synced, the sync falling after the attack (a "yow"), glide and vibrato
    PresetDef { name: "c64 sync", set: &[("wave", 0.0), ("sync", 5.0), ("sync_env", 19.0), ("fdecay", 220.0), ("glide", 40.0),
        ("vibrato", 18.0), ("cutoff", 6000.0), ("volume", 5.0)] },
    // the Game Boy's wave channel: a square rounded off by a low pass, soft and woody
    PresetDef { name: "gameboy wave", set: &[("wave", 1.0), ("cutoff", 1800.0), ("reso", 0.0), ("vibrato", 10.0), ("volume", 1.0)] },
    // a short chip pluck for arpeggios: the pulse dies in about a tenth of a second, the filter closing with it
    PresetDef { name: "chip pluck", set: &[("cutoff", 2500.0), ("env", 7000.0), ("fdecay", 90.0), ("decay", 140.0), ("sustain", 0.0),
        ("release", 30.0), ("vibrato", 8.0), ("d_mix", 22.0), ("volume", 6.5)] },
    // effects: a square that drops two octaves fast with a little noise (lasers, jumps, hits)
    PresetDef { name: "zap fx", set: &[("wave", 1.0), ("p_env", 24.0), ("p_decay", 70.0), ("noise", 25.0), ("decay", 220.0),
        ("sustain", 25.0), ("release", 60.0), ("vibrato", 10.0), ("d_mix", 10.0), ("volume", 2.5)] },
    // a chip lead for melodies: a 35 % pulse, a wide vibrato from early on, glide, a dotted-8th echo
    PresetDef { name: "vibrato lead", set: &[("pw", 35.0), ("vibrato", 35.0), ("vib_rate", 6.0), ("glide", 25.0), ("d_mix", 22.0),
        ("d_fb", 35.0), ("d_time", 2.0), ("volume", -0.5)] },
    // --- these use TREMOLO on the tempo, CRUSH, MONO, the FM envelope, the LFO on the tempo ---
    // a pulse chopped in 16ths of the tempo: a held chord or note becomes a stream of notes
    PresetDef { name: "gated pulse", set: &[("tremolo", 100.0), ("lfo_sync", 5.0), ("sustain", 100.0), ("vibrato", 0.0), ("volume", 3.0)] },
    // a pulse crushed down to a few bits: the 4-bit console
    PresetDef { name: "crushed pulse", set: &[("crush", 55.0), ("vibrato", 10.0), ("volume", 1.0)] },
    // one voice, portamento between overlapping notes: the C64 lead
    PresetDef { name: "portamento", set: &[("mono_on", 1.0), ("glide", 60.0), ("pw", 40.0), ("pwm", 30.0), ("vibrato", 18.0), ("volume", -1.0)] },
    // a sine with an FM strike: a chime for arpeggios
    PresetDef { name: "fm chime", set: &[("wave", 4.0), ("fm_ratio", 3.0), ("fm_env", 70.0), ("fm_decay", 120.0), ("decay", 500.0),
        ("sustain", 0.0), ("release", 200.0), ("vibrato", 0.0), ("d_mix", 25.0), ("volume", 4.2)] },
    // a pulse whose width sweeps over a half note of the tempo
    PresetDef { name: "synced pwm", set: &[("pw", 50.0), ("pwm", 80.0), ("lfo_sync", 2.0), ("vibrato", 0.0), ("volume", 0.0)] },
    // --- 2026-11-24: step tables (TABLE at SPEED), CHORD as an arpeggio, the NES's pitch and mix, its noise and
    // triangle, the C64's ring and combined waves, the delay's MODE ---
    // the NES lead: the pulse opens from thin to square ("pew"), NES pitch and mix
    PresetDef { name: "nes lead", set: &[("table", 4.0), ("nes", 1.0), ("vibrato", 12.0), ("volume", 3.7)] },
    // a pluck the old way: the volume stepping down to nothing in a fifth of a second
    PresetDef { name: "nes pluck", set: &[("table", 1.0), ("nes", 1.0), ("sustain", 100.0), ("d_mix", 22.0), ("volume", 6.3)] },
    // a chord plays as a fast arpeggio on one voice, a 60 Hz frame a note (write the chord in a chord group)
    PresetDef { name: "chord arp", set: &[("chord", 1.0), ("nes", 1.0), ("sustain", 100.0), ("volume", 3.0)] },
    // the same in 32nds of the tempo: an arpeggio that grooves
    PresetDef { name: "chord arp 32", set: &[("chord", 1.0), ("speed", 4.0), ("nes", 1.0), ("sustain", 100.0), ("volume", 3.0)] },
    // up and down in 16ths, a little echo: the chord as a melody
    PresetDef { name: "chord up down", set: &[("chord", 3.0), ("speed", 3.0), ("table", 1.0), ("nes", 1.0), ("sustain", 100.0), ("d_mix", 25.0), ("volume", 3.7)] },
    // a kick on the triangle: its pitch drops two octaves (play it around C3)
    PresetDef { name: "tri kick", set: &[("wave", 5.0), ("table", 11.0), ("sustain", 100.0), ("release", 10.0), ("d_mix", 0.0), ("reverb", 0.0), ("volume", 6.0)] },
    // the NES snare: a burst of noise, a square body
    PresetDef { name: "nes snare", set: &[("table", 12.0), ("pw", 50.0), ("sustain", 100.0), ("release", 10.0), ("d_mix", 0.0), ("volume", 6.0)] },
    // a closed hat: a few frames of high noise
    PresetDef { name: "nes hat", set: &[("wave", 6.0), ("table", 13.0), ("sustain", 100.0), ("release", 10.0), ("d_mix", 0.0), ("volume", 6.0)] },
    // an open hat
    PresetDef { name: "nes open hat", set: &[("wave", 6.0), ("table", 14.0), ("sustain", 100.0), ("release", 10.0), ("d_mix", 0.0), ("volume", 6.0)] },
    // a crash
    PresetDef { name: "nes crash", set: &[("wave", 6.0), ("table", 15.0), ("sustain", 100.0), ("release", 10.0), ("d_mix", 0.0), ("volume", 5.0)] },
    // the noise as an instrument, by pitch: higher notes hiss brighter (your own drums, wind, rain)
    PresetDef { name: "nes noise", set: &[("wave", 6.0), ("decay", 300.0), ("sustain", 40.0), ("release", 80.0), ("d_mix", 0.0), ("volume", 4.0)] },
    // the short noise: a metallic buzz that plays the note (basses, robots)
    PresetDef { name: "metal buzz", set: &[("wave", 7.0), ("table", 21.0), ("sustain", 100.0), ("d_mix", 0.0), ("volume", 6.0)] },
    // an explosion: noise sliding down as it fades
    PresetDef { name: "explosion", set: &[("table", 16.0), ("wave", 6.0), ("sustain", 100.0), ("release", 10.0), ("d_mix", 0.0), ("volume", 4.0)] },
    // a laser: a thin pulse falling three octaves
    PresetDef { name: "laser", set: &[("table", 17.0), ("sustain", 100.0), ("release", 10.0), ("d_mix", 10.0), ("volume", 7.0)] },
    // a coin: the note, then a fourth above, ringing out
    PresetDef { name: "coin", set: &[("table", 18.0), ("pw", 50.0), ("sustain", 100.0), ("release", 10.0), ("d_mix", 0.0), ("volume", -0.3)] },
    // a power-up: arpeggios climbing
    PresetDef { name: "power up", set: &[("table", 19.0), ("pw", 50.0), ("sustain", 100.0), ("release", 10.0), ("d_mix", 0.0), ("volume", -0.5)] },
    // a triangle bass whose notes start with a noise hit: drums and bass on one channel
    PresetDef { name: "hit bass", set: &[("wave", 5.0), ("table", 20.0), ("sustain", 100.0), ("release", 25.0), ("d_mix", 0.0), ("reverb", 0.0), ("volume", 3.0)] },
    // the NES triangle as a bass, its stairs heard
    PresetDef { name: "nes tri bass", set: &[("wave", 5.0), ("nes", 1.0), ("sustain", 100.0), ("release", 25.0), ("d_mix", 0.0), ("reverb", 0.0), ("volume", 3.8)] },
    // the C64 bass: a resonant low pass falling at each note, one voice sliding
    PresetDef { name: "sid squelch", set: &[("wave", 0.0), ("table", 22.0), ("cutoff", 350.0), ("reso", 70.0), ("mono_on", 1.0), ("glide", 30.0), ("sustain", 100.0),
        ("d_mix", 0.0), ("volume", 2.0)] },
    // the C64's ring modulation: metallic, bell-like
    PresetDef { name: "sid ring", set: &[("wave", 3.0), ("ring", 100.0), ("o3_wave", 0.0), ("sq_oct", 1.0), ("decay", 600.0), ("sustain", 20.0), ("release", 300.0),
        ("d_mix", 25.0), ("volume", 11.0)] },
    // the C64's saw and triangle combined: thin and gritty
    PresetDef { name: "sid saw+tri", set: &[("wave", 8.0), ("vibrato", 15.0), ("glide", 25.0), ("volume", 6.0)] },
    // the C64's pulse and triangle combined, its width swept
    PresetDef { name: "sid pulse+tri", set: &[("wave", 9.0), ("pw", 50.0), ("pwm", 40.0), ("vibrato", 12.0), ("volume", 4.0)] },
    // a lead with an echo an 8th later, in the middle and not repeating: the FamiTracker echo
    PresetDef { name: "echo lead", set: &[("nes", 1.0), ("d_mode", 2.0), ("d_time", 1.0), ("d_mix", 50.0), ("d_fb", 0.0), ("vibrato", 15.0), ("volume", 2.3)] },
    // the echo built into the table: each note comes back three times, quieter
    PresetDef { name: "echo steps", set: &[("table", 24.0), ("speed", 3.0), ("nes", 1.0), ("sustain", 100.0), ("d_mix", 0.0), ("volume", 3.5)] },
    // the filter opening and closing in a loop on the step clock
    PresetDef { name: "wah pulse", set: &[("table", 23.0), ("speed", 4.0), ("cutoff", 700.0), ("reso", 55.0), ("sustain", 100.0), ("volume", -0.8)] },
    // the pulse's width cycling: a shimmer
    PresetDef { name: "duty wobble", set: &[("table", 5.0), ("pw", 50.0), ("nes", 1.0), ("volume", 2.8)] },
    // a lead whose vibrato waits a third of a second
    PresetDef { name: "late vib lead", set: &[("table", 7.0), ("pw", 35.0), ("nes", 1.0), ("glide", 20.0), ("d_mix", 22.0), ("volume", 1.5)] },
    // --- 2026-11-25: on the Digitakt-style modulation, filters and FX ---
    // the pitch jumps at random each 16th while a key is held: a computer thinking
    PresetDef { name: "s&h bleeps", set: &[("l1_dest", 1.0), ("l1_shape", 6.0), ("l1_mode", 0.0), ("l1_speed", 10.0), ("l1_depth", 50.0), ("volume", 0.0)] },
    // ENV 1 on pitch: each note starts an octave up and falls onto itself in a quarter second: pew
    PresetDef { name: "laser env", set: &[("e1_dest", 1.0), ("e1_attack", 0.0), ("e1_decay", 250.0), ("e1_sustain", 0.0), ("e1_depth", 100.0),
        ("volume", 0.0)] },
    // ENV 1 takes the bits away over a second while the note is held: it decays into noise
    PresetDef { name: "bit drop", set: &[("bits", 10.0), ("e1_dest", 16.0), ("e1_attack", 1000.0), ("e1_decay", 500.0), ("e1_sustain", 100.0),
        ("e1_depth", 80.0), ("volume", 0.0)] },
    // the SID's ring modulation swept in and out in half notes: a bell that turns metallic and back
    PresetDef { name: "ring sweep", set: &[("o3_wave", 1.0), ("sq_oct", 1.0), ("l1_dest", 7.0), ("l1_shape", 1.0), ("l1_mode", 0.0),
        ("l1_speed", 3.0), ("l1_depth", 70.0), ("volume", 1.2)] },
    // the pulse width swept in quarter notes, and a vibrato fading in over half a second: a C64 lead
    PresetDef { name: "vib pulse", set: &[("l1_dest", 3.0), ("l1_shape", 1.0), ("l1_speed", 5.0), ("l1_depth", 40.0), ("l2_dest", 2.0),
        ("l2_speed", 20.0), ("l2_depth", 30.0), ("l2_fade", -35.0), ("volume", -0.7)] },

    // 2026-11-25: the NES pulse over a square an octave down; a falling zap that keeps falling while held (ENV 1 looping on
    // pitch); a pulse lead through a flanger
    PresetDef { name: "sub pulse", set: &[("vibrato", 0.0), ("sub", 50.0), ("volume", -1.3)] },
    PresetDef { name: "zap loop", set: &[("pw", 50.0), ("vibrato", 0.0), ("e1_dest", 1.0), ("e1_attack", 0.0), ("e1_decay", 80.0), ("e1_sustain", 0.0),
        ("e1_depth", 40.0), ("e1_loop", 1.0), ("volume", -1.2)] },
    PresetDef { name: "jet pulse", set: &[("pw", 35.0), ("vibrato", 25.0), ("vib_rate", 6.0), ("fl_mix", 60.0), ("fl_rate", 0.3), ("fl_depth", 80.0),
        ("fl_fb", 70.0), ("volume", 0.8)] },

    // 2026-12-16, pads to improvise over for a long time (tabs "pad still": nothing moves; "pad slow": one slow breath): soft on top, levelled on a held Dm9 (example pad_check)
    // the NES triangle with its steps filtered off: a soft organ
    PresetDef { name: "still nes tri", set: &[("d_mix", 0.0), ("wave", 5.0), ("cutoff", 1500.0), ("attack", 300.0),
        ("sustain", 100.0), ("release", 1200.0), ("reverb", 40.0), ("volume", 5.0)] },
    // a square, dark, spread by the filter
    PresetDef { name: "still square", set: &[("d_mix", 0.0), ("wave", 1.0), ("ftype", 5.0), ("cutoff", 700.0), ("key", 50.0),
        ("f_space", 1.0), ("attack", 400.0), ("sustain", 100.0), ("release", 1300.0), ("reverb", 40.0), ("volume", 3.0)] },
    // the C64's pulse width, ten seconds a turn, behind a dark filter
    PresetDef { name: "slow pwm", set: &[("d_mix", 0.0), ("wave", 2.0), ("pw", 45.0), ("ftype", 5.0), ("cutoff", 850.0),
        ("key", 40.0), ("l1_dest", 3.0), ("l1_shape", 0.0), ("l1_mode", 0.0), ("l1_speed", 13.0), ("l1_depth", 45.0),
        ("attack", 600.0), ("sustain", 100.0), ("release", 1500.0), ("reverb", 45.0), ("volume", 3.0)] },
];

/// One 60 Hz frame, the step of an old tracker's 0xy arpeggio.
const FRAME: f32 = 16.7;

pub(crate) static CHIP_ARTS: &[Art] = &[
    // a major chord as one fast arpeggio (root, 3rd, 5th, a frame each)
    Art { name: "arp major", arp: &[0, 4, 7], arp_ms: FRAME, ..PLAIN },
    // a minor chord as one fast arpeggio
    Art { name: "arp minor", arp: &[0, 3, 7], arp_ms: FRAME, ..PLAIN },
    // a power chord arpeggio: root, 5th, octave
    Art { name: "arp power", arp: &[0, 7, 12], arp_ms: FRAME, ..PLAIN },
    // the note and its octave in turn
    Art { name: "arp octave", arp: &[0, 12], arp_ms: FRAME, ..PLAIN },
    // a sus4 arpeggio: root, 4th, 5th
    Art { name: "arp sus", arp: &[0, 5, 7], arp_ms: FRAME, ..PLAIN },
    // a diminished arpeggio: root, minor 3rd, flat 5th
    Art { name: "arp dim", arp: &[0, 3, 6], arp_ms: FRAME, ..PLAIN },
    // a laser: starts two octaves up and drops onto the note, falls an octave when let go
    Art { name: "zap", scoop: 24.0, scoop_ms: 90.0, fall: 12.0, decay: 0.7, sustain: 0.6, ..PLAIN },
    // a very short blip, gone in a few tens of milliseconds
    Art { name: "blip", decay: 0.15, sustain: 0.0, release: 0.4, vel: 1.1, ..PLAIN },
    // the vibrato deeper and from the start (needs the preset's VIBRATO above 0)
    Art { name: "vibrato", vib: 2.0, vib_cents: 25.0, vib_now: true, ..PLAIN },
    // a portamento up into the note from a fifth below
    Art { name: "slide in", scoop: -7.0, scoop_ms: 80.0, ..PLAIN },
    // a trill: the note and a whole tone up, three frames each
    Art { name: "trill", arp: &[0, 2], arp_ms: 3.0 * FRAME, ..PLAIN },
];

/// The PRESET list's subgroups (the popup's tabs): each preset in one, the subgroups in the order of their first preset.
pub(crate) static CHIP_GROUPS: super::Groups = &[
    ("nes", &["nes pulse 25", "nes square", "nes pulse 12", "nes lead", "nes pluck"]),
    ("bass", &["tri bass", "hit bass", "nes tri bass", "sub pulse"]),
    ("sid", &["c64 pwm", "c64 sync", "synced pwm", "sid squelch", "sid ring", "sid saw+tri", "sid pulse+tri", "ring sweep", "vib pulse"]),
    ("lead", &["gameboy wave", "chip pluck", "vibrato lead", "gated pulse", "crushed pulse", "portamento", "fm chime", "echo lead", "echo steps",
        "wah pulse", "duty wobble", "late vib lead", "bit drop", "jet pulse"]),
    ("sfx", &["zap fx", "metal buzz", "explosion", "laser", "coin", "power up", "s&h bleeps", "laser env", "zap loop"]),
    ("arp", &["chord arp", "chord arp 32", "chord up down"]),
    ("drums", &["tri kick", "nes snare", "nes hat", "nes open hat", "nes crash", "nes noise"]),
    ("pad still", &["still nes tri", "still square"]),
    ("pad slow", &["slow pwm"]),
];
