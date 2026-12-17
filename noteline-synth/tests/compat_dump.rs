//! Compat check: renders each patch's default sound (a note, a chord, a release) and writes the raw f32 samples to
//! $COMPAT_OUT/<patch>.f32, so the same file built at an older commit can be compared. Without COMPAT_OUT: nothing.
use noteline_synth::{Patch, Synth};

#[test]
fn dump() {
    let Ok(dir) = std::env::var("COMPAT_OUT") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let pats = [("lead", Patch::Lead, 64u8), ("guitar", Patch::Guitar, 40), ("bass", Patch::Bass, 33), ("clean", Patch::Clean, 52),
        ("fretless", Patch::Fretless, 33), ("synth", Patch::Synth, 72), ("macro", Patch::Macro, 60), ("wave", Patch::Wave, 60), ("drums", Patch::Drums, 36)];
    for (name, p, n) in pats {
        let mut s = Synth::new(48000.0);
        s.set_patch(0, p);
        let len = 48000 * 2;
        let (mut l, mut r) = (vec![0.0f32; len], vec![0.0f32; len]);
        let ev = [(10, [0x90, n, 100]), (20, [0x90, n + 4, 90]), (30, [0x90, n + 7, 80]), (24000, [0x80, n, 0]), (24000, [0x80, n + 4, 0]), (24000, [0x80, n + 7, 0]),
            (36000, [0x90, n + 12, 120]), (36000, [0x90, 38, 120]), (60000, [0x80, n + 12, 0])];
        s.render_events(&mut l, &mut r, &ev);
        let mut out = Vec::with_capacity(len * 8);
        for i in 0..len { out.extend(l[i].to_le_bytes()); out.extend(r[i].to_le_bytes()); }
        std::fs::write(format!("{dir}/{name}.f32"), out).unwrap();
    }
}

/// Every preset of every sound (a chord struck, the mod wheel, aftertouch and a bend moving it, a legato note, the
/// release), and the master's reverb types: $COMPAT_OUT/<sound>_presets.f32, master.f32. A refactor of the engine should
/// leave these bit for bit as they were.
#[test]
fn dump_presets() {
    let Ok(dir) = std::env::var("COMPAT_OUT") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    use noteline_core::model::{Song, SOUNDS, MASTER_CH};
    let render = |song: &Song, note: u8, out: &mut Vec<u8>| {
        let mut s = Synth::new(48000.0);
        s.follow(song);
        let len = 48000;
        let (mut l, mut r) = (vec![0.0f32; len], vec![0.0f32; len]);
        let ev = [(0, [0x90, note, 110]), (5, [0x90, note + 7, 70]), (8000, [0xB0, 1, 100]), (9000, [0xD0, 90, 0]), (12000, [0xE0, 0, 80]),
            (16000, [0xB0, 22, 4]), (16010, [0x90, note + 12, 100]), (20000, [0x80, note, 0]), (30000, [0x80, note + 7, 0]), (30000, [0x80, note + 12, 0])];
        s.render_events(&mut l, &mut r, &ev);
        for i in 0..len { out.extend(l[i].to_le_bytes()); out.extend(r[i].to_le_bytes()); }
    };
    let base = |sound: &str| {
        let mut song = Song::demo();
        for t in &mut song.tracks { t.sound = 0; }
        song.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
        song.tracks[0].ch = 0;
        song.sound_set.clear();
        song
    };
    for sound in SOUNDS.iter().filter(|s| **s != "midi") {
        let n = noteline_synth::params(sound, 0)[0].max as usize + 1;
        let mut out = vec![];
        for k in 0..n {
            let mut song = base(sound);
            song.sound_set.insert((0, format!("{sound}.preset")), k as f32);
            render(&song, if *sound == "drums" { 36 } else { 57 }, &mut out);
        }
        std::fs::write(format!("{dir}/{sound}_presets.f32"), out).unwrap();
    }
    let mut out = vec![];
    for kind in 0..5 {
        let mut song = base("lead");
        song.sound_set.insert((MASTER_CH, "master.rev_type".into()), kind as f32);
        song.sound_set.insert((MASTER_CH, "master.predelay".into()), 30.0);
        render(&song, 57, &mut out);
    }
    std::fs::write(format!("{dir}/master.f32"), out).unwrap();
}
