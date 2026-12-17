//! The songs the app ships with. Each is song text in `noteline-core/songs/`, built into the program; editing one is
//! editing its file (or making it in the app and saving it there). `tests/demo_text.rs` checks each loads and saves
//! back to the same text (`WRITE_DEMOS=dir` writes them out again, after a change to the song text).
use super::*;

fn load(name: &str, text: &str) -> Song { Song::from_text(text).unwrap_or_else(|| panic!("the {name} song text does not load")) }

impl Song {
    /// The demo song the prototype starts with.
    pub fn demo() -> Song { load("demo", include_str!("../../songs/demo.song")) }

    /// A one-bar metal groove for the built-in sounds: kick gallop, snare on 2 and 4, crash and hats
    /// (drums: 1 kick, 2 snare, 5 closed hat, 7 crash; `sound::DRUM_KINDS`),
    /// power-chord chugs (root + fifth, a chord group), the bass on the root and a lead, in E minor, 140 bpm.
    pub fn metal_demo() -> Song { load("metal demo", include_str!("../../songs/metal_demo.song")) }

    /// A piano piece for Audio Units (the standalone app on macOS): one bar in Db major looping, four columns all on
    /// channel 1, which plays Pianoteq 9 (preset "Steinway B Warm") into ValhallaSupermassive. The left hand, a two-note
    /// chord (two columns chained: IV maj7, then I add9, a half bar each) and a melody. Where those plugins aren't
    /// there (the VST3 plugin, another Mac) channel 1 goes out as MIDI. "piano demo.song" on the files page.
    pub fn piano_demo() -> Song { load("piano demo", include_str!("../../songs/piano_demo.song")) }

    /// The piano demo on the built-in sounds only (the keys sound's "piano" preset, the master reverb): what the files
    /// page's "piano demo.song" is, so it plays on any Mac. `piano_demo` keeps the Audio Units, for the plugin tests.
    pub fn piano_demo_built_in() -> Song {
        let mut s = Song::piano_demo();
        s.plugins.clear();
        let keys = SOUNDS.iter().position(|x| *x == "keys").unwrap() as u8;
        let mut chs = vec![];
        for t in s.tracks.iter_mut().filter(|t| t.kind == TrackKind::Notes) { t.sound = keys; if !chs.contains(&t.ch) { chs.push(t.ch); } }
        for ch in chs { s.sound_set.insert((ch, "keys.preset".into()), PIANO_PRESET); }
        s
    }

    /// Twelve drum columns, one for each kind of the built-in kit (`sound::DRUM_KINDS`), in two views of six
    /// (the drum grid shows both at once): kick snare clap stick tom conga | hat ride crash china shaker bell.
    /// Four bars, 100 bpm: a groove, a break with triplets and a tom fill, a half-time bar, and a fill.
    /// The variations (an octave up or down) and nudged ghost notes are in use, to show off the grid.
    /// A third view: seven melodic columns in D minor over it (bass, clean arpeggio, a three-voice string section (the wave
    /// sound) as a chord group, a macro lead, a choir (wave, choir aah) on the chords' thirds), so the harmonic view has chords to show.
    pub fn drum_demo() -> Song { load("drum demo", include_str!("../../songs/drum_demo.song")) }

    /// Three bars to improvise over, in C major at 92 bpm on the built-in sounds: Dm9, G13, Cmaj9, a chord a bar held all
    /// through it (four pad voices without the root, a chord group; the bass on the root), under a plain rock beat. Made for
    /// HOLD: a bar looped rings on at a steady level (the sounds sustain at 100 %, nothing in them beats or wobbles), and round
    /// the three the notes two chords share ring through (only C goes to B from Dm9 to G13). "2-5-1 loop.song" on the files page.
    pub fn two_five_one() -> Song { load("2-5-1 loop", include_str!("../../songs/2-5-1_loop.song")) }

    /// A short piece in E minor for the built-in sounds, 140 bpm, to show the sequence, views, chords and key changes.
    /// Seven slots: intro, verse, verse, chorus, verse, chorus, bridge (a key fx turns every pitched column to G major;
    /// the loop back starts in E minor again). Thirteen columns in three views: the band (drums, guitars, bass, lead),
    /// the harmony (clean arpeggio, a three-voice synth pad chord, fretless, bass) and the melodies (lead, the CC
    /// sweeping its cutoff, arpeggio, fretless).
    pub fn showcase() -> Song { load("showcase", include_str!("../../songs/showcase.song")) }
}

/// Bach's two-part inventions and six cello suites, on the built-in harpsichord and cellos (2026-12-17): from the
/// Mutopia Project's editions, checked against print (`songs/bach/README.md` names each one's licence).
/// (file name on the files page, song text); written into `Bach/` in the library the first time the app runs.
pub const BACH: &[(&str, &str)] = &[
    ("Cello Suite 1 BWV 1007 - 1 Prelude.song", include_str!("../../songs/bach/Cello Suite 1 BWV 1007 - 1 Prelude.song")),
    ("Cello Suite 1 BWV 1007 - 2 Allemande.song", include_str!("../../songs/bach/Cello Suite 1 BWV 1007 - 2 Allemande.song")),
    ("Cello Suite 1 BWV 1007 - 3 Courante.song", include_str!("../../songs/bach/Cello Suite 1 BWV 1007 - 3 Courante.song")),
    ("Cello Suite 1 BWV 1007 - 4 Sarabande.song", include_str!("../../songs/bach/Cello Suite 1 BWV 1007 - 4 Sarabande.song")),
    ("Cello Suite 1 BWV 1007 - 5 Menuet I.song", include_str!("../../songs/bach/Cello Suite 1 BWV 1007 - 5 Menuet I.song")),
    ("Cello Suite 1 BWV 1007 - 6 Menuet II.song", include_str!("../../songs/bach/Cello Suite 1 BWV 1007 - 6 Menuet II.song")),
    ("Cello Suite 1 BWV 1007 - 7 Gigue.song", include_str!("../../songs/bach/Cello Suite 1 BWV 1007 - 7 Gigue.song")),
    ("Cello Suite 2 BWV 1008 - 1 Prelude.song", include_str!("../../songs/bach/Cello Suite 2 BWV 1008 - 1 Prelude.song")),
    ("Cello Suite 2 BWV 1008 - 2 Allemande.song", include_str!("../../songs/bach/Cello Suite 2 BWV 1008 - 2 Allemande.song")),
    ("Cello Suite 2 BWV 1008 - 3 Courante.song", include_str!("../../songs/bach/Cello Suite 2 BWV 1008 - 3 Courante.song")),
    ("Cello Suite 2 BWV 1008 - 4 Sarabande.song", include_str!("../../songs/bach/Cello Suite 2 BWV 1008 - 4 Sarabande.song")),
    ("Cello Suite 2 BWV 1008 - 5 Menuet I.song", include_str!("../../songs/bach/Cello Suite 2 BWV 1008 - 5 Menuet I.song")),
    ("Cello Suite 2 BWV 1008 - 6 Menuet II.song", include_str!("../../songs/bach/Cello Suite 2 BWV 1008 - 6 Menuet II.song")),
    ("Cello Suite 2 BWV 1008 - 7 Gigue.song", include_str!("../../songs/bach/Cello Suite 2 BWV 1008 - 7 Gigue.song")),
    ("Cello Suite 3 BWV 1009 - 1 Prelude.song", include_str!("../../songs/bach/Cello Suite 3 BWV 1009 - 1 Prelude.song")),
    ("Cello Suite 3 BWV 1009 - 2 Allemande.song", include_str!("../../songs/bach/Cello Suite 3 BWV 1009 - 2 Allemande.song")),
    ("Cello Suite 3 BWV 1009 - 3 Courante.song", include_str!("../../songs/bach/Cello Suite 3 BWV 1009 - 3 Courante.song")),
    ("Cello Suite 3 BWV 1009 - 4 Sarabande.song", include_str!("../../songs/bach/Cello Suite 3 BWV 1009 - 4 Sarabande.song")),
    ("Cello Suite 3 BWV 1009 - 5 Bourree I.song", include_str!("../../songs/bach/Cello Suite 3 BWV 1009 - 5 Bourree I.song")),
    ("Cello Suite 3 BWV 1009 - 6 Bourree II.song", include_str!("../../songs/bach/Cello Suite 3 BWV 1009 - 6 Bourree II.song")),
    ("Cello Suite 3 BWV 1009 - 7 Gigue.song", include_str!("../../songs/bach/Cello Suite 3 BWV 1009 - 7 Gigue.song")),
    ("Cello Suite 4 BWV 1010 - 1 Prelude.song", include_str!("../../songs/bach/Cello Suite 4 BWV 1010 - 1 Prelude.song")),
    ("Cello Suite 4 BWV 1010 - 2 Allemande.song", include_str!("../../songs/bach/Cello Suite 4 BWV 1010 - 2 Allemande.song")),
    ("Cello Suite 4 BWV 1010 - 3 Courante.song", include_str!("../../songs/bach/Cello Suite 4 BWV 1010 - 3 Courante.song")),
    ("Cello Suite 4 BWV 1010 - 4 Sarabande.song", include_str!("../../songs/bach/Cello Suite 4 BWV 1010 - 4 Sarabande.song")),
    ("Cello Suite 4 BWV 1010 - 5 Bourree I.song", include_str!("../../songs/bach/Cello Suite 4 BWV 1010 - 5 Bourree I.song")),
    ("Cello Suite 4 BWV 1010 - 6 Bourree II.song", include_str!("../../songs/bach/Cello Suite 4 BWV 1010 - 6 Bourree II.song")),
    ("Cello Suite 4 BWV 1010 - 7 Gigue.song", include_str!("../../songs/bach/Cello Suite 4 BWV 1010 - 7 Gigue.song")),
    ("Cello Suite 5 BWV 1011 - 1 Prelude.song", include_str!("../../songs/bach/Cello Suite 5 BWV 1011 - 1 Prelude.song")),
    ("Cello Suite 5 BWV 1011 - 2 Fugue part 1.song", include_str!("../../songs/bach/Cello Suite 5 BWV 1011 - 2 Fugue part 1.song")),
    ("Cello Suite 5 BWV 1011 - 3 Fugue part 2.song", include_str!("../../songs/bach/Cello Suite 5 BWV 1011 - 3 Fugue part 2.song")),
    ("Cello Suite 5 BWV 1011 - 4 Allemande.song", include_str!("../../songs/bach/Cello Suite 5 BWV 1011 - 4 Allemande.song")),
    ("Cello Suite 5 BWV 1011 - 5 Courante.song", include_str!("../../songs/bach/Cello Suite 5 BWV 1011 - 5 Courante.song")),
    ("Cello Suite 5 BWV 1011 - 6 Sarabande.song", include_str!("../../songs/bach/Cello Suite 5 BWV 1011 - 6 Sarabande.song")),
    ("Cello Suite 5 BWV 1011 - 7 Gavotte I.song", include_str!("../../songs/bach/Cello Suite 5 BWV 1011 - 7 Gavotte I.song")),
    ("Cello Suite 5 BWV 1011 - 8 Gavotte II.song", include_str!("../../songs/bach/Cello Suite 5 BWV 1011 - 8 Gavotte II.song")),
    ("Cello Suite 5 BWV 1011 - 9 Gigue.song", include_str!("../../songs/bach/Cello Suite 5 BWV 1011 - 9 Gigue.song")),
    ("Cello Suite 6 BWV 1012 - 1 Prelude.song", include_str!("../../songs/bach/Cello Suite 6 BWV 1012 - 1 Prelude.song")),
    ("Cello Suite 6 BWV 1012 - 2 Allemande.song", include_str!("../../songs/bach/Cello Suite 6 BWV 1012 - 2 Allemande.song")),
    ("Cello Suite 6 BWV 1012 - 3 Courante.song", include_str!("../../songs/bach/Cello Suite 6 BWV 1012 - 3 Courante.song")),
    ("Cello Suite 6 BWV 1012 - 4 Sarabande.song", include_str!("../../songs/bach/Cello Suite 6 BWV 1012 - 4 Sarabande.song")),
    ("Cello Suite 6 BWV 1012 - 5 Gavotte I.song", include_str!("../../songs/bach/Cello Suite 6 BWV 1012 - 5 Gavotte I.song")),
    ("Cello Suite 6 BWV 1012 - 6 Gavotte II.song", include_str!("../../songs/bach/Cello Suite 6 BWV 1012 - 6 Gavotte II.song")),
    ("Cello Suite 6 BWV 1012 - 7 Gigue.song", include_str!("../../songs/bach/Cello Suite 6 BWV 1012 - 7 Gigue.song")),
    ("Invention 01 BWV 772.song", include_str!("../../songs/bach/Invention 01 BWV 772.song")),
    ("Invention 02 BWV 773.song", include_str!("../../songs/bach/Invention 02 BWV 773.song")),
    ("Invention 03 BWV 774.song", include_str!("../../songs/bach/Invention 03 BWV 774.song")),
    ("Invention 04 BWV 775.song", include_str!("../../songs/bach/Invention 04 BWV 775.song")),
    ("Invention 05 BWV 776.song", include_str!("../../songs/bach/Invention 05 BWV 776.song")),
    ("Invention 06 BWV 777.song", include_str!("../../songs/bach/Invention 06 BWV 777.song")),
    ("Invention 07 BWV 778.song", include_str!("../../songs/bach/Invention 07 BWV 778.song")),
    ("Invention 08 BWV 779.song", include_str!("../../songs/bach/Invention 08 BWV 779.song")),
    ("Invention 09 BWV 780.song", include_str!("../../songs/bach/Invention 09 BWV 780.song")),
    ("Invention 10 BWV 781.song", include_str!("../../songs/bach/Invention 10 BWV 781.song")),
    ("Invention 11 BWV 782.song", include_str!("../../songs/bach/Invention 11 BWV 782.song")),
    ("Invention 12 BWV 783.song", include_str!("../../songs/bach/Invention 12 BWV 783.song")),
    ("Invention 13 BWV 784.song", include_str!("../../songs/bach/Invention 13 BWV 784.song")),
    ("Invention 14 BWV 785.song", include_str!("../../songs/bach/Invention 14 BWV 785.song")),
    ("Invention 15 BWV 786.song", include_str!("../../songs/bach/Invention 15 BWV 786.song")),
];

/// The keys sound's "piano" preset, by its place in the list (a test in noteline-synth holds it to the name).
pub const PIANO_PRESET: f32 = 4.0;
