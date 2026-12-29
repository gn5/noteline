<img src="docs/icon.png" alt="" width="112" align="right">

# Noteline

**Write music, practise it, and improvise over it, from the sofa with an Xbox controller or at the Mac's keyboard.**
A free app for the Mac, with its own sounds, that also plays your MIDI instruments and plugins.

![A Bach invention playing: the tracker columns on top, the same music as a score below](docs/screenshots/score.png)

**[▶ Watch the one-minute demo, with sound](docs/demo.mp4)** · **[Download](#get-it)** · **[Start here](docs/start-here.md)** · **[Everything it does](docs/features.md)**

## What is it?

Noteline is a **tracker**: a music program where time runs down the screen, one column per instrument, and each line is a
moment you can put a note on. You see every note at once and move between them with a few buttons, so writing is quick
and needs no mouse. Under it, Noteline can draw the same music as a **score**, so you can read it the usual way too.

What sets it apart:

- **Notes are numbered by the key you're in.** 1 is the key's home note, 1 to 7 are the notes of its scale, so they fit
  together, and changing the key moves the whole tune with it. The note names (C, E♭…) can be shown too.
- **Your thumbs or your fingers.** Made for an Xbox controller first; the keyboard does everything as well (press `/` for
  every key). The mouse is never needed, except inside a plugin's own window and to load the plugin in a DAW.
- **Real time, not just a grid.** Triplets and other tuplets are one press, and any note can be pushed a little early or
  late for feel.
- **Ready to play.** Built-in sounds (piano-like keys, strings, pads, guitars, synths, drums), all fifteen of Bach's
  two-part inventions and his six cello suites, a drum and band demo, and a chord loop to improvise over.
- **Plays along on a wind controller.** Plug in an EWI: 118 sounds made for breath, from warm saws and sung fusion leads
  to bowed cellos, steady when blown softly and clear in every octave, their echoes stepping back while you play, tried with the arrows while a phrase goes round. Allan Holdsworth's
  27 published delay patches go on any of them, two at a time if you like. Notes half way
  between two fingerings can be left out without slowing your attacks ([more](docs/features.md)).

![A bar written live on the controller: hold A and push the left stick to type notes, then hear it](docs/clip.gif)

![The EWI page: 118 sounds for breath side by side by family, the one playing and its settings under them](docs/screenshots/ewi_sounds.png)

## Who it's for

Noteline was made for people who already know their way round a tracker and some music theory, and want to
write in scale degrees: thinking "the 4 chord, then the 5" rather than "F, then G". If that's you, it should feel at home
within minutes. If you're new to trackers or to theory, you're welcome, the guides below start from zero, but expect
a learning curve: it is a tool for going fast once you know it, not a simplified one.

## Start here

Pick what you came for: each guide is a few steps, with the controller's buttons and the keys side by side.

- **[I want to practise a piece](docs/start-here.md#practise-a-piece)**: a Bach invention as a score, slower, one hand at a time, with your digital piano.
- **[I want to improvise](docs/start-here.md#improvise-over-chords)**: a chord loop that rings on, and that waits for you to move on.
- **[I want to make a beat](docs/start-here.md#make-a-beat)**: the drum grid of the band demo.
- **[I want to write a tune](docs/start-here.md#write-a-tune)**: notes, chords, the sounds.
- **[I know trackers (M8, Renoise)](docs/start-here.md#coming-from-another-tracker)**: what is the same and what changes.
- **[I make music in a DAW](docs/start-here.md#with-a-daw)**: which hosts it works with and how.

The first time you open it, a six-step tour on the bottom line shows the basics, one at a time.

## Four ways to see the music

| | |
|---|---|
| ![Columns: seven columns on one bar, with effects, a CC curve and triplets](docs/screenshots/columns.png) | ![Harmonic view: every column over six bars, each note a coloured degree](docs/screenshots/overview.png) |
| **Columns**: up to seven columns of one bar, every detail | **Harmonic**: the chords over six bars, each degree in its own colour |
| ![Drum grid: twelve drum lanes over six bars, playing](docs/screenshots/drums.png) | ![Bars view: one guitar column across six bars of the song](docs/screenshots/bars.png) |
| **Drum grid**: up to twelve drum lanes over six bars | **Bars**: one column across the song |

There is also a split view (half of one bar and half of the next) and a light "paper" theme (F+P).

### Or almost nothing at all

![The minimal screen: a song playing as coloured symbols on black, nothing else](docs/screenshots/minimal.png)

**Symbols** write each note as a small sign instead of numbers: a coloured shape for the degree, an arch or a bowl for the
octave, a galaxy for how hard it is played. They take some learning, so a [legend](docs/features.md#symbols) is one step
away, and the bottom line still gives the numbers. **Minimal** (F+H, or RB + R3) hides everything but the music. Use either or both.

There is a score too, drawn under any of these views. **[Everything it does →](docs/features.md)**: the controller in full, the piano
(tempo and pedal columns), the sounds, Audio Units, multisamples, sessions, the mixer.

## Get it

**You need** a Mac with macOS 11 or later (Apple silicon or Intel). An Xbox controller (Bluetooth) is the nicest way
to play, but the keyboard does everything too. A MIDI keyboard or other instrument is optional.

1. From [Releases](../../releases), download `Noteline-…-mac.zip`, unzip it and drag **Noteline** into Applications.
2. Open it. macOS says it can't check the app: click **Done**. This is because Noteline is free and not registered with
   Apple (that costs $99 a year); it isn't a sign that anything is wrong.
3. Open **System Settings → Privacy & Security**, scroll down to "Noteline was blocked" and click **Open Anyway**.
   From then on it opens like any other app.

The first time, Noteline puts its songs in `~/Documents/Noteline` (the Bach pieces are in a folder of their own) and
starts a short tour on the bottom line.

<details>
<summary>The plugin, the Terminal way, and building it yourself</summary>

- **The VST3 plugin:** download `Noteline-…-vst3-mac.zip`, unzip it into `~/Library/Audio/Plug-Ins/VST3`, then in Terminal
  `xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/Noteline.vst3` (macOS has no Open Anyway button for
  plugins) and rescan plugins in your host. Which hosts work: [with a DAW](docs/start-here.md#with-a-daw).
- **If Open Anyway doesn't show:** in Terminal, `xattr -dr com.apple.quarantine /Applications/Noteline.app`.
- **Build it yourself** (about a minute): install Rust from https://rustup.rs, then in this folder `./run-mac.sh` (the
  app, left here as `Noteline.app`) and `./build-vst3-mac.sh` (the plugin, installed for you). `git pull && ./run-mac.sh`
  gets the newest.

</details>

**Your songs are plain text** (`.song` files), saved after every button press with your undo history, and exported to
MIDI files from the files page.

## What it doesn't do (yet)

- **Mac only.** No Windows, Linux or iPad version.
- **No audio recording** and no audio tracks: it writes notes, and plays them on its sounds, your plugins or over MIDI.
- **No chord symbols**: chords are written note by note (as numbers in the key), not typed as "Dm7 G7".
- **No import of your own scores** from the app: MusicXML isn't read, and MIDI files only through a developer tool.
- **It doesn't listen for the right note**: a MIDI keyboard plays along, but the music doesn't wait for you to find
  each note (it can wait for a cue: see [improvising](docs/start-here.md#improvise-over-chords)).
- **The plugin is tested only in Renoise.** Ableton Live doesn't pass a plugin's notes on, so there the app's MIDI port
  is the way (see [with a DAW](docs/start-here.md#with-a-daw)).
- **Audio Unit plugins** (your synths and effects) load in the app, not inside the VST3.
- **One person's project**, version 0.3: expect rough edges, and please [report them](../../issues).

## More

- [Start here](docs/start-here.md): short guides for practising, improvising, beats, tunes, trackers and DAWs.
- [Everything it does](docs/features.md): every page, with pictures.
- [Manual](docs/manual.md): every key and button, all the sounds, Audio Units, timing.
- [Developing](docs/developing.md): how the code is laid out, tests, how these pictures and the video are made.
- [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

## Licence

MIT (`LICENSE`). The font is JetBrains Mono (SIL Open Font License). The few dependencies are all permissive; see
`THIRD_PARTY_NOTICES.txt`.

## Trademarks

Noteline is not affiliated with or endorsed by any company named here. Valhalla DSP, Strymon, Eventide, Modartt
(Pianoteq), Akai, Studiologic, Renoise, Dirtywave (M8), Elektron, Moog, Apple and Microsoft (Xbox) products are named
only to say what Noteline works with or was inspired by; their names are their owners' trademarks. Noteline draws
third-party plugins in its own look and ships none of their code, presets, artwork or sounds.
