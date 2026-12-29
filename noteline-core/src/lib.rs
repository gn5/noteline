//! noteline-core: everything except the platform. No dependencies.
//!
//! - `model`  — song data (tracks, patterns, rows with splits, notes, sequence)
//! - `app`    — editor state and keyboard handling (keyboard only, M8-style hold + arrows)
//! - `player` — turns the song into timed MIDI note on/off messages
//! - `transport` — the timing glue every shell shares: blocks, following a host, handing out events by block
//! - `canvas` — software renderer; `font` — the embedded font, rendered at any scale
//! - `view`   — draws the screen
//! - `library` — songs on disk (a folder of .song files) and MIDI file export
//! - `sound`  — what the SOUNDS page edits, as the optional sound engine describes it
//!
//! A shell (standalone app, plugin) owns a clock, forwards key events, calls `App::update`
//! and `Player::drain` for MIDI, and calls `view::draw` to fill a pixel buffer.

pub mod app;
pub mod aufx;
pub mod library;
pub mod canvas;
pub mod capture;
pub mod cue;
pub mod delays;
pub mod flow;
pub mod font;
pub mod help;
pub mod input;
pub mod keys;
pub mod leaps;
pub mod model;
pub mod music;
pub mod score;
pub mod signs;
pub mod multis;
pub mod pad;
pub mod phrase;
pub mod rig;
pub mod player;
pub mod sessions;
pub mod setup;
pub mod transport;
pub mod sound;
pub mod view;

pub use app::{Act, App, Key, Layout, Mods};

/// Runs `f`; if it panics, returns `fallback` instead. Every function a host or macOS calls into (`extern "C"`) goes
/// through it: a panic can't unwind into C (the process aborts, and the host with it), so a bug costs a key or a
/// block, never the user's session. The locks a panic poisons are taken anyway (`into_inner`) everywhere.
pub fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(fallback)
}
pub use canvas::Canvas;
pub use player::MidiEvent;
