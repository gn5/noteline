//! The delay patches Allan Holdsworth made for Yamaha's UD Stomp, eight delays side by side, as Yamaha published them (the
//! pedal's patch list, "by Allan Holdsworth": all 27; what each number means: its owner's manual). Read by the engine
//! (`Delay::tick_bands`) and by the delay's drawing. Times, feedback, taps, sides and levels are the published numbers; the
//! manual gives no unit for SPEED and DEPTH, so `HZ` and `SWEEP` are guesses.

/// One of the eight delays: its time (ms), FEEDBACK (0 none .. 10 for ever), TAP (% of its time: where its sound is taken
/// out; the repeats come the whole time apart), SPEED and DEPTH of its sine (0..10), PAN (10 left .. -10 right), LEVEL
/// (10 as loud as the note; under 0: turned over).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Band { pub ms: f32, pub back: f32, pub tap: f32, pub speed: f32, pub depth: f32, pub pan: f32, pub level: f32 }
const fn b(ms: f32, back: f32, tap: f32, speed: f32, depth: f32, pan: f32, level: f32) -> Band { Band { ms, back, tap, speed, depth, pan, level } }
/// A patch: its name here, its family, EFFECT LEVEL and DIRECT LEVEL (0..10), its delays (those switched on).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Patch { pub name: &'static str, pub sub: &'static str, pub effect: f32, pub direct: f32, pub bands: &'static [Band] }

/// Hz for each 1.0 of SPEED, and seconds for each 1.0 of DEPTH (how much longer the delay gets at the top of its sine).
pub const HZ: f32 = 0.1;
pub const SWEEP: f32 = 0.00044;

/// Append only: songs keep the place (after DELAY MODE's own `PLAIN`).
pub static PATCHES: [Patch; 27] = [
    Patch { name: "lead 1", sub: "lead", effect: 8.5, direct: 8.5, bands: &[
        b(29.7, 0.0, 100.0, 0.0, 0.0, 10.0, 10.0), b(40.0, 0.0, 100.0, 0.0, 0.0, -10.0, 10.0), b(96.0, 0.0, 100.0, 0.0, 0.0, 5.0, 4.0), b(110.0, 0.0, 100.0, 0.0, 0.0, -5.0, 4.0),
        b(300.0, 4.5, 100.0, 0.0, 0.0, 10.0, 5.0), b(400.0, 4.0, 100.0, 0.0, 0.0, -10.0, 5.0), b(355.0, 3.5, 100.0, 0.0, 0.0, 10.0, 5.0), b(461.0, 3.0, 100.0, 0.0, 0.0, -10.0, 5.0)
    ] },
    Patch { name: "lead 2", sub: "lead", effect: 8.5, direct: 8.5, bands: &[
        b(25.0, 0.0, 100.0, 0.0, 0.0, 10.0, 10.0), b(36.8, 0.0, 100.0, 0.0, 0.0, -10.0, 10.0), b(96.0, 0.0, 100.0, 0.0, 0.0, 7.5, 7.0), b(110.0, 0.0, 100.0, 0.0, 0.0, -7.5, 7.0),
        b(276.0, 4.5, 100.0, 0.0, 0.0, 10.0, 5.0), b(370.0, 4.0, 100.0, 0.0, 0.0, -10.0, 5.0), b(355.0, 3.5, 100.0, 0.0, 0.0, 10.0, 5.0), b(461.0, 3.0, 100.0, 0.0, 0.0, -10.0, 5.0)
    ] },
    Patch { name: "lead 3", sub: "lead", effect: 8.1, direct: 8.5, bands: &[
        b(36.1, 0.0, 100.0, 0.0, 0.0, 10.0, 10.0), b(45.4, 0.0, 100.0, 0.0, 0.0, -10.0, 10.0), b(92.0, 0.0, 100.0, 0.0, 0.0, 7.5, 8.5), b(112.0, 0.0, 100.0, 0.0, 0.0, -7.5, 8.5),
        b(300.0, 4.5, 100.0, 0.0, 0.0, 10.0, 4.0), b(400.0, 4.0, 100.0, 0.0, 0.0, -10.0, 4.0), b(355.0, 4.0, 100.0, 0.0, 0.0, 10.0, 4.0), b(455.0, 3.5, 100.0, 0.0, 0.0, -10.0, 4.0)
    ] },
    Patch { name: "lead 4", sub: "lead", effect: 8.5, direct: 8.5, bands: &[
        b(36.1, 0.0, 100.0, 0.0, 0.0, 10.0, 10.0), b(45.0, 0.0, 100.0, 0.0, 0.0, -10.0, 10.0), b(134.0, 0.0, 100.0, 0.0, 0.0, 0.0, 5.0), b(300.0, 2.5, 100.0, 0.0, 0.0, 10.0, 4.0),
        b(400.0, 2.0, 100.0, 0.0, 0.0, -10.0, 4.0), b(355.0, 1.7, 100.0, 0.0, 0.0, 10.0, 4.0), b(455.0, 1.0, 100.0, 0.0, 0.0, -10.0, 4.0)
    ] },
    Patch { name: "lead 5", sub: "lead", effect: 8.5, direct: 8.5, bands: &[
        b(20.5, 0.0, 100.0, 0.0, 0.0, 10.0, 10.0), b(37.7, 0.0, 100.0, 0.0, 0.0, -10.0, 10.0), b(96.0, 0.0, 100.0, 0.0, 0.0, 5.0, 4.5), b(110.0, 0.0, 100.0, 0.0, 0.0, -5.0, 4.5),
        b(300.0, 4.5, 100.0, 0.0, 0.0, 10.0, 4.0), b(400.0, 4.0, 100.0, 0.0, 0.0, -10.0, 4.0), b(355.0, 3.5, 100.0, 0.0, 0.0, 10.0, 4.0), b(461.0, 3.0, 100.0, 0.0, 0.0, -10.0, 4.0)
    ] },
    Patch { name: "lead 6", sub: "lead", effect: 8.5, direct: 8.5, bands: &[
        b(29.7, 0.0, 100.0, 0.0, 0.0, 10.0, 10.0), b(40.0, 0.0, 100.0, 0.0, 0.0, -10.0, 10.0), b(96.0, 0.0, 100.0, 0.0, 0.0, 5.0, 6.0), b(110.0, 0.0, 100.0, 0.0, 0.0, -5.0, 6.0),
        b(300.0, 4.5, 100.0, 0.0, 0.0, 10.0, 5.5), b(400.0, 4.0, 100.0, 0.0, 0.0, -10.0, 5.5), b(355.0, 3.5, 100.0, 0.0, 0.0, 10.0, 5.5), b(461.0, 3.0, 100.0, 0.0, 0.0, -10.0, 5.5)
    ] },
    Patch { name: "lead 7", sub: "lead", effect: 8.5, direct: 8.5, bands: &[
        b(23.1, 0.0, 100.0, 0.0, 0.0, 10.0, 10.0), b(33.1, 0.0, 100.0, 0.0, 0.0, -10.0, 10.0), b(110.0, 0.0, 100.0, 0.0, 0.0, 0.0, 7.5), b(300.0, 4.5, 100.0, 0.0, 0.0, 10.0, 5.0),
        b(400.0, 4.0, 100.0, 0.0, 0.0, -10.0, 5.0)
    ] },
    Patch { name: "lead 8", sub: "lead", effect: 8.5, direct: 8.5, bands: &[
        b(31.8, 0.0, 100.0, 0.0, 0.0, 10.0, 10.0), b(42.1, 0.0, 100.0, 0.0, 0.0, -10.0, 10.0), b(95.0, 0.0, 100.0, 0.0, 0.0, 0.0, 6.0), b(333.0, 4.0, 100.0, 0.0, 0.0, 10.0, 4.5),
        b(445.0, 3.8, 100.0, 0.0, 0.0, -10.0, 4.5)
    ] },
    Patch { name: "lead 9", sub: "lead", effect: 8.5, direct: 8.5, bands: &[
        b(21.2, 0.0, 100.0, 0.0, 0.0, 10.0, 10.0), b(32.1, 0.0, 100.0, 0.0, 0.0, -10.0, 10.0), b(300.0, 5.0, 100.0, 0.0, 0.0, 10.0, 4.0), b(400.0, 4.0, 100.0, 0.0, 0.0, -10.0, 4.0)
    ] },
    Patch { name: "chorus 1", sub: "chorus", effect: 8.5, direct: 5.0, bands: &[
        b(23.6, 0.0, 100.0, 3.5, 2.5, 10.0, 10.0), b(30.0, 0.0, 100.0, 4.0, 2.5, -10.0, 10.0), b(38.1, 0.0, 100.0, 4.2, 2.5, -10.0, 10.0), b(47.6, 0.0, 100.0, 3.7, 2.5, 10.0, 10.0),
        b(300.0, 4.5, 100.0, 3.5, 2.5, 10.0, 6.5), b(400.0, 3.5, 100.0, 3.8, 2.5, -10.0, 6.5), b(341.0, 4.3, 100.0, 4.7, 2.5, 10.0, 6.5), b(450.0, 3.4, 100.0, 3.3, 2.5, -10.0, 6.5)
    ] },
    Patch { name: "chorus 2", sub: "chorus", effect: 10.0, direct: 6.5, bands: &[
        b(25.1, 0.0, 100.0, 3.0, 2.5, 10.0, 10.0), b(33.4, 0.0, 100.0, 4.0, 2.5, -10.0, 10.0), b(43.1, 0.0, 100.0, 3.4, 2.5, -10.0, 10.0), b(50.0, 0.0, 100.0, 4.2, 2.5, 10.0, 10.0),
        b(300.0, 4.5, 100.0, 3.5, 2.5, 10.0, 6.0), b(400.0, 3.5, 100.0, 3.8, 2.5, -10.0, 6.0), b(341.0, 4.3, 100.0, 4.7, 2.5, 10.0, 6.0), b(450.0, 3.4, 100.0, 3.3, 2.5, -10.0, 6.0)
    ] },
    Patch { name: "chorus 3", sub: "chorus", effect: 10.0, direct: 6.5, bands: &[
        b(25.1, 0.0, 100.0, 3.0, 2.5, 10.0, 10.0), b(33.4, 0.0, 100.0, 4.5, 2.5, -10.0, 10.0), b(95.6, 0.0, 100.0, 3.4, 2.5, -7.0, 7.0), b(120.0, 0.0, 100.0, 4.2, 2.5, 7.0, 5.7),
        b(300.0, 4.5, 100.0, 3.5, 2.5, 10.0, 4.5), b(400.0, 3.5, 100.0, 3.8, 2.5, -10.0, 4.5), b(341.0, 4.3, 100.0, 4.7, 2.5, 10.0, 4.5), b(450.0, 3.4, 100.0, 3.3, 2.5, -10.0, 4.5)
    ] },
    Patch { name: "chorus 4", sub: "chorus", effect: 8.0, direct: 7.5, bands: &[
        b(15.1, 0.0, 100.0, 3.8, 2.7, 10.0, 10.0), b(29.0, 0.0, 100.0, 4.3, 2.7, -10.0, 10.0), b(41.1, 0.0, 100.0, 5.0, 2.7, 10.0, 10.0), b(37.0, 0.0, 100.0, 5.6, 2.7, -10.0, 10.0),
        b(300.0, 6.0, 100.0, 3.5, 2.7, 10.0, 4.0), b(400.0, 5.2, 100.0, 3.8, 2.7, -10.0, 4.0), b(355.0, 5.8, 100.0, 4.7, 2.7, 10.0, 4.0), b(463.0, 5.0, 100.0, 3.3, 2.7, -10.0, 4.0)
    ] },
    Patch { name: "chorus 5", sub: "chorus", effect: 8.0, direct: 8.0, bands: &[
        b(21.6, 0.0, 100.0, 3.5, 2.5, 10.0, 10.0), b(29.0, 0.0, 100.0, 4.0, 2.5, -10.0, 10.0), b(50.0, 0.0, 100.0, 4.2, 2.5, 10.0, 10.0), b(40.0, 0.0, 100.0, 3.7, 2.5, -10.0, 10.0),
        b(300.0, 5.0, 100.0, 3.5, 2.5, 10.0, 5.0), b(400.0, 4.0, 100.0, 3.8, 2.5, -10.0, 5.0), b(341.0, 5.0, 100.0, 4.7, 2.5, 10.0, 5.0), b(450.0, 3.8, 100.0, 3.3, 2.5, -10.0, 5.0)
    ] },
    Patch { name: "chorus 6", sub: "chorus", effect: 8.5, direct: 6.5, bands: &[
        b(21.6, 0.0, 100.0, 3.5, 2.5, 10.0, 10.0), b(29.0, 0.0, 100.0, 4.0, 2.5, -10.0, 10.0), b(43.2, 0.0, 100.0, 4.3, 2.5, 10.0, 10.0), b(37.0, 0.0, 100.0, 3.7, 2.5, -10.0, 10.0),
        b(301.0, 6.0, 100.0, 3.4, 2.5, 10.0, 4.5), b(400.0, 5.2, 100.0, 2.3, 2.5, -10.0, 4.5)
    ] },
    Patch { name: "chorus 7", sub: "chorus", effect: 8.0, direct: 8.0, bands: &[
        b(31.5, 0.0, 25.4, 4.5, 2.5, 10.0, 10.0), b(22.6, 0.0, 25.4, 5.2, 2.5, -10.0, 10.0), b(40.0, 0.0, 25.4, 4.0, 2.5, 10.0, 10.0), b(48.0, 0.0, 25.4, 4.9, 2.5, -10.0, 5.0),
        b(250.0, 5.0, 100.0, 3.8, 2.5, 10.0, 4.0), b(361.0, 4.0, 100.0, 4.2, 2.5, -10.0, 4.0), b(300.0, 5.0, 100.0, 3.5, 2.5, 10.0, 4.0), b(400.0, 3.0, 100.0, 5.0, 2.5, -10.0, 4.0)
    ] },
    Patch { name: "chorus 8", sub: "chorus", effect: 7.5, direct: 8.5, bands: &[
        b(31.5, 0.0, 100.0, 4.7, 3.0, 10.0, 10.0), b(22.6, 0.0, 100.0, 4.8, 3.0, -10.0, 10.0), b(40.0, 0.0, 100.0, 6.2, 1.7, 10.0, 10.0), b(48.0, 0.0, 100.0, 7.1, 1.7, -10.0, 10.0),
        b(250.0, 5.0, 100.0, 3.8, 2.7, 10.0, 5.0), b(351.0, 4.0, 100.0, 4.2, 2.7, -10.0, 5.0), b(300.0, 5.0, 100.0, 3.5, 2.7, 10.0, 5.0), b(400.0, 3.0, 100.0, 5.0, 2.7, -10.0, 5.0)
    ] },
    Patch { name: "chorus 9", sub: "chorus", effect: 7.5, direct: 8.2, bands: &[
        b(31.5, 0.0, 25.4, 4.5, 5.0, 10.0, 10.0), b(22.6, 0.0, 25.4, 5.2, 5.0, -10.0, 10.0), b(40.0, 0.0, 25.4, 4.0, 5.0, 10.0, 10.0), b(48.0, 0.0, 25.4, 4.9, 5.0, -10.0, 10.0),
        b(250.0, 5.0, 100.0, 3.8, 3.5, 10.0, 4.0), b(341.0, 4.0, 100.0, 4.2, 3.2, -10.0, 4.0), b(300.0, 5.0, 100.0, 3.5, 3.5, 10.0, 4.0), b(400.0, 4.0, 100.0, 5.0, 3.2, -10.0, 4.0)
    ] },
    Patch { name: "chorus 10", sub: "chorus", effect: 8.5, direct: 6.0, bands: &[
        b(19.4, 0.0, 25.4, 4.5, 2.7, 10.0, 10.0), b(15.0, 0.0, 25.4, 5.2, 2.7, -10.0, 10.0), b(250.0, 5.0, 100.0, 3.8, 3.0, 10.0, 3.5), b(351.0, 4.0, 100.0, 4.2, 3.0, -10.0, 3.5),
        b(300.0, 5.0, 100.0, 3.5, 3.0, 10.0, 3.5), b(400.0, 3.0, 100.0, 5.0, 3.0, -10.0, 3.5)
    ] },
    Patch { name: "chorus 11", sub: "chorus", effect: 8.0, direct: 8.0, bands: &[
        b(23.6, 0.0, 25.4, 3.9, 5.0, 10.0, 10.0), b(30.0, 0.0, 25.4, 5.2, 5.0, -10.0, 10.0), b(40.9, 0.0, 25.4, 4.0, 3.5, 10.0, 10.0), b(48.2, 0.0, 25.4, 4.9, 3.5, -10.0, 10.0)
    ] },
    Patch { name: "chorus 12", sub: "chorus", effect: 7.5, direct: 7.5, bands: &[
        b(22.0, 0.0, 100.0, 4.7, 2.3, 10.0, 10.0), b(27.1, 0.0, 100.0, 5.8, 2.3, -10.0, 10.0), b(30.0, 0.0, 100.0, 6.8, 1.0, 10.0, 10.0), b(40.0, 0.0, 100.0, 7.2, 1.0, -10.0, 10.0),
        b(300.0, 5.0, 100.0, 3.5, 3.2, 10.0, 4.5), b(400.0, 3.0, 100.0, 5.0, 3.2, -10.0, 4.5)
    ] },
    Patch { name: "swell 1", sub: "swell", effect: 7.5, direct: 5.0, bands: &[
        b(21.6, 0.0, 100.0, 3.5, 2.5, 10.0, 10.0), b(29.0, 0.0, 100.0, 4.0, 2.5, -10.0, 10.0), b(350.0, 4.0, 100.0, 4.2, 2.5, 10.0, 10.0), b(463.0, 3.0, 100.0, 3.7, 2.5, -10.0, 10.0),
        b(250.0, 5.4, 100.0, 3.5, 2.5, 10.0, 10.0), b(347.0, 4.2, 100.0, 3.8, 2.5, -10.0, 10.0), b(300.0, 5.8, 100.0, 4.7, 2.5, -10.0, 10.0), b(400.0, 5.0, 100.0, 3.3, 2.5, 10.0, 10.0)
    ] },
    Patch { name: "swell 2", sub: "swell", effect: 7.5, direct: 0.0, bands: &[
        b(23.1, 0.0, 100.0, 3.5, 2.5, 10.0, 10.0), b(33.6, 0.0, 100.0, 4.0, 2.5, -10.0, 10.0), b(43.3, 0.0, 100.0, 4.2, 2.5, 10.0, 10.0), b(51.1, 0.0, 100.0, 3.7, 2.5, -10.0, 10.0),
        b(300.0, 6.0, 100.0, 3.5, 2.5, 10.0, 10.0), b(400.0, 5.2, 100.0, 3.8, 2.5, -10.0, 10.0), b(345.0, 5.8, 100.0, 4.7, 2.5, 10.0, 10.0), b(465.0, 5.0, 100.0, 3.3, 2.5, -10.0, 10.0)
    ] },
    Patch { name: "two mics", sub: "echo", effect: 10.0, direct: 8.0, bands: &[
        b(5.25, 0.0, 100.0, 0.0, 0.0, 10.0, 7.0), b(5.48, 0.0, 100.0, 0.0, 0.0, -10.0, -10.0), b(250.0, 4.0, 100.0, 0.0, 0.0, 10.0, 3.7), b(341.0, 3.5, 100.0, 0.0, 0.0, -10.0, 3.7),
        b(300.0, 4.0, 100.0, 0.0, 0.0, 10.0, 3.7), b(400.0, 3.5, 100.0, 0.0, 0.0, -10.0, 3.7)
    ] },
    Patch { name: "echo 1", sub: "echo", effect: 8.5, direct: 8.5, bands: &[
        b(321.0, 4.7, 100.0, 3.7, 2.3, 10.0, 5.5), b(429.0, 4.0, 100.0, 4.1, 2.3, -10.0, 5.5), b(360.0, 3.5, 100.0, 4.6, 2.3, 0.0, 5.0)
    ] },
    Patch { name: "echo 2", sub: "echo", effect: 8.5, direct: 8.5, bands: &[
        b(300.0, 4.5, 100.0, 4.5, 2.0, 10.0, 5.5), b(400.0, 3.7, 100.0, 5.4, 2.0, -10.0, 5.5), b(355.0, 3.5, 100.0, 3.9, 2.0, 10.0, 5.5), b(461.0, 2.7, 100.0, 3.4, 2.0, -10.0, 5.5)
    ] },
    Patch { name: "echo 3", sub: "echo", effect: 8.5, direct: 8.5, bands: &[
        b(250.0, 4.5, 100.0, 3.5, 2.0, 10.0, 5.0), b(330.0, 4.0, 100.0, 4.1, 2.0, -10.0, 5.0), b(300.0, 3.5, 100.0, 3.1, 2.0, 10.0, 5.0), b(401.0, 3.0, 100.0, 4.5, 2.0, -10.0, 5.0)
    ] },
];
/// How many of DELAY MODE's choices come before the patches.
pub const PLAIN: usize = 5;
/// The patch DELAY MODE `mode` is, if it is one.
pub fn patch(mode: usize) -> Option<&'static Patch> { PATCHES.get(mode.checked_sub(PLAIN)?) }
/// The settings a patch answers itself, so they do nothing while one is on.
pub const ITS_OWN: [&str; 5] = ["d_time", "d_ms", "d_fb", "bbd_spread", "bbd_drive"];
/// The second patch (`SECOND`: 0 none, then the patches): it repeats what comes out of the first (in a row), or takes the note as the
/// first does (side by side).
pub const SECOND: &str = "d2_patch";
pub const SECOND_WAYS: [&str; 2] = ["in a row", "side by side"];
/// The patch that choice `i` of setting `key` is, if it is one.
pub fn of(key: &str, i: usize) -> Option<&'static Patch> {
    match key { "d_mode" => patch(i), SECOND => PATCHES.get(i.checked_sub(1)?), _ => None }
}
/// Two delays side by side: how much of each one's output and of the note goes out, from how much note each has in its own (`dry`,
/// 0..1, the whole as loud as the note) and its MIX: each one's echoes as loud against the note as alone, the note there once,
/// the whole as loud as the note. (One with no note of its own, a swell, is taken as mostly echo.)
pub fn beside(dry1: f32, mix1: f32, dry2: f32, mix2: f32) -> (f32, f32, f32) {
    let (a2, a1) = (dry1.max(0.25 * mix2), dry2.max(0.25 * mix1));      // the first is taken `a1` times, the second `a2` times
    let over = (a1 * dry1).min(a2 * dry2);
    let note = (a1 * dry1).max(a2 * dry2);
    let k = 1.0 / (note * note + a1 * a1 * (1.0 - dry1 * dry1) + a2 * a2 * (1.0 - dry2 * dry2)).sqrt().max(1e-3);
    (a1 * k, a2 * k, over * k)
}
impl Band {
    /// How loud it is on the left and on the right, 1 as loud as the note, the same on the whole at every PAN.
    pub fn sides(&self) -> (f32, f32) {
        let a = (1.0 - self.pan / 10.0) * std::f32::consts::FRAC_PI_4;
        let g = self.level / 10.0 * std::f32::consts::SQRT_2;
        (g * a.cos(), g * a.sin())
    }
}
impl Patch {
    /// How much of the note and of the delays at `mix` (0..1: 1 as the patch has them), and what keeps the whole as loud as
    /// the note alone.
    pub fn balance(&self, mix: f32) -> (f32, f32) {
        let top = self.effect.max(self.direct);
        let (dry, wet) = (1.0 - mix * (1.0 - self.direct / top), mix * self.effect / top);
        let power: f32 = self.bands.iter().map(|b| (b.level / 10.0).powi(2) / (1.0 - (b.back / 10.0).min(0.95).powi(2))).sum();
        let k = 1.0 / (dry * dry + wet * wet * power).sqrt().max(1e-3);
        (dry * k, wet * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Side by side: each one's echoes as loud against the note as alone; one at 0 leaves the other as it is.
    #[test]
    fn two_side_by_side() {
        for (d1, d2) in [(0.7f32, 0.7f32), (0.5, 0.9), (1.0, 0.6), (0.3, 0.3)] {
            let (a, b, less) = beside(d1, 1.0, d2, 1.0);
            let note = a * d1 + b * d2 - less;
            for (k, d) in [(a, d1), (b, d2)] { assert!((k / note - 1.0 / d).abs() < 1e-4, "{d1} {d2}"); }
            let whole = note * note + a * a * (1.0 - d1 * d1) + b * b * (1.0 - d2 * d2);
            assert!((whole - 1.0).abs() < 1e-4);
        }
        for d in [0.0f32, 0.4, 0.7] {
            let (a, b, less) = beside(d, 1.0, 1.0, 0.0);
            assert!((a - 1.0).abs() < 1e-4 && (b - less).abs() < 1e-4, "{d}: the first alone");
            let (a, b, less) = beside(1.0, 0.0, d, 1.0);
            assert!((b - 1.0).abs() < 1e-4 && (a - less).abs() < 1e-4, "{d}: the second alone");
        }
        for (d1, d2) in [(0.0f32, 0.7f32), (0.7, 0.0), (0.0, 0.0)] { let (a, b, l) = beside(d1, 1.0, d2, 1.0); assert!(a > 0.1 && b > 0.1 && l >= 0.0 && a.is_finite() && b.is_finite()); }
    }
}
