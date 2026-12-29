# Developing Noteline

How it is built, tested and laid out.

## Layout

- `noteline-core/` — everything except the platform, **no dependencies**: song model, editing, MIDI
  scheduling, software renderer with an embedded bitmap font (JetBrains Mono, OFL, see `assets/`).
- `noteline-standalone/` — the macOS shell: window, keyboard, virtual MIDI port.
- `noteline-vst3/` — the VST3 plugin. **No dependencies** besides `noteline-core`: the few VST3
  interfaces it needs are written by hand (`src/vst3.rs`, from Steinberg's MIT-licensed SDK headers) and
  the window is a native NSView made through the Objective-C runtime (`src/editor.rs`).
- The font (JetBrains Mono TTFs in `noteline-core/assets`) is rasterized at run time at the screen's own scale (`font.rs`). Ctrl+Cmd+F (View menu or the green button): full screen.

Everything is MIT licensed (see `LICENSE`); the only crate is `midir` (CoreMIDI) for the standalone
app, MIT. The window and keyboard are our own macOS view (`noteline-mac`), shared by the app and the plugin.

## Tests

`./test.sh` runs them all in about 14 seconds: the test programs side by side (4 at once, `JOBS=10` for ten); one that fails is
run again alone before it counts. `cargo test --workspace` runs the same ones, one program after another, in about 40 seconds
(compiling them the first time takes about as long): they
are built optimized, with the debug assertions and overflow checks on. A test that saves songs takes a folder from
`noteline-core/tests/scratch/mod.rs`, emptied at the start of each run.

`cargo test -p noteline-core` drives the app with key presses only, checks the song state and the MIDI
it sends (channels, timing, nudges), and writes screenshots to `target/frames/`.

`cargo test -p noteline-vst3` acts as a host: creates the plugin through its factory, runs audio blocks
with a playing transport and checks the note events and their sample offsets.
`cargo run -p noteline-vst3 --example window_check` opens the plugin's window hidden, types on it with
real key events and saves what it drew to `target/frames/vst3_editor.png`.

The audio thread's work allocates nothing (an allocation can wait on a lock inside the allocator: a dropout).
`tests/realtime.rs` in noteline-core and noteline-synth, and `regress_review.rs` in the plugin, count allocations
while songs play (fx of every kind, tempo changes, a host jumping, CCs, a sound changed while playing) and fail on one.
They also check that a key costs the same in a song of 64 columns × 99 patterns as in a short one.

The standard stress test, `noteline-core/tests/stress_play.rs` (its songs and conditions are in `tests/hard/mod.rs`), plays random
songs under a tempo ramp, high latency (0.25 s, Bluetooth), a busy app, an audio restart, a very long song (64 columns, 480
bars) and a host's transport, each alone and in every combination: every note has to be heard once, on time (1 ms) and
for its length, and the playhead, the page and the RHY page's chain with it. `noteline-synth/tests/stress_sound.rs` plays the same
runs through the built-in sounds. Whatever plays or times something new goes into `Piece::new` (what the song
has, and the `Want`s it should sound like) or `Run::hands` (what is done meanwhile). Both run with `./test.sh` (about 5
seconds); a long run, and one run alone with every note it handed out:

```sh
SEEDS=50 cargo test --release -p noteline-core --test stress_play
```

```sh
TRACE=1 HARD=45 SEED=134 cargo test --release -p noteline-core --test stress_play -- --nocapture
```

The fuzzers run short by default; a long run, in release:

```sh
SEEDS=300 LEN=1500 FUZZ_N=3000 cargo test --release -p noteline-core --test fuzz_midi --test fuzz_keys --test fuzz_text --test regress_hunt3_fuzz
```

`cargo clippy --workspace --all-targets` (and with `--no-default-features`) is clean; keep it so.

## Licence

MIT (`LICENSE`). Everything it uses is permissive: the JetBrains Mono font (SIL Open Font License 1.1) and, in the
standalone app only, ten MIT / Apache-2.0 crates for MIDI; the plugin uses none. Audio Units are hosted through macOS's
system frameworks (AudioToolbox, CoreFoundation), linked like CoreAudio: no third-party code; the plugins a song names are
the user's own installs, never part of the app. `THIRD_PARTY_NOTICES.txt` lists them with
their licence texts, and the build scripts copy it with `LICENSE` into each bundle's `Contents/Resources`.

## Next

- Ticks a beat per bar (the meter can change per bar, the ticks are the whole song's).


## Building without the sounds

The built-in sounds are an optional add-on (cargo feature `sound`, on by default). To build MIDI only:

```sh
cargo build --release -p noteline-standalone --no-default-features
cargo build --release -p noteline-vst3 --no-default-features
```

## Examples

- `cargo run --release -p noteline-synth --example screenshots` remakes every image in `docs/screenshots` (the README's
  and the manual's) from the app itself, songs playing through the built-in sounds; `sips` compresses each (~150 KB).
- `cargo run --release -p noteline-synth --example demo_video` makes `docs/demo.mp4` and the README's `docs/clip.gif` with no screen:
  a scripted session of controller presses, drawn by the app's renderer, its sound by the built-in synth, encoded by
  `docs/make_video.swift` (AVFoundation, ImageIO). `SNAPS=1` also writes a still every two seconds to check it.
- `cargo run --release -p noteline-core --example icon` draws the icon: `noteline-standalone/Noteline.icns` (full square: macOS rounds the corners) (the app and the
  plugin bundles take it: Dock, Spotlight, Finder), `noteline-standalone/NotelineDock.png` (the running app sets it as its Dock tile), `docs/icon.png` (the README) and `docs/social.png` (1280×640, for
  GitHub's Settings → Social preview, which only takes it by hand). Needs macOS (`sips`, `iconutil`).
- `cargo run --release -p noteline-synth --example render_demo` renders the metal demo to `target/frames/metal_demo.wav`
  (`SONG=showcase`: the showcase); `macro_tour`, `wave_tour` and `drum_tour` play every model, preset and drum.
- `cargo run --release -p noteline-synth --example multi_check` reads every multisample in the library (`CHECK_FLAC=1`: each FLAC
  against `afconvert`); `--example hold_multi` makes instruments to hold for ever out of samples that end (manual, Multisamples);
  `--example xfade_cost` times a crossfade; `--example pad_check` holds a chord on every pad preset and prints its level, brightness and movement; `--example multi_tour` plays each pack's first instrument into `target/frames/multi_tour.wav`.
- `SONG=path BARS=0,4 cargo run --release -p noteline-core --example score_shot` draws a song with SCORE on, the cursor in
  each bar named, into `target/frames/score_<song>_<bar>.png` (and `_panel.png`, the score alone); `DUMP=n` prints bar
  n's staves, voices and note values. `cargo run -p noteline-core --example midi_song -- in.mid out.song [detect]` turns a
  MIDI file into a song (each MIDI track's columns on a channel of their own, bars of its time signature, the columns in
  its key, or C major with `detect`), to check the score against the printed edition the MIDI was made from.
- `cargo run --release -p noteline-core --example draw_cost` times a frame; `-p noteline-synth --example cpu` the sounds; `-p noteline-synth --example sounds_draw_cost` a frame of the SOUNDS page with its live drawings, and a key there.
- The demo songs are text in `noteline-core/songs/`; `WRITE_DEMOS=dir cargo test -p noteline-core --test demo_text` writes
  them out again after a change to the song text.
