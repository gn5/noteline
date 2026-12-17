//! A standard MIDI file as a song, to check the score view against printed scores of the same music:
//! `cargo run -p noteline-core --example midi_song -- in.mid out.song [detect]`. Each MIDI track's notes go into
//! columns of single notes (a chord or a second voice: more columns, by pitch, as voices are kept apart), each bar of
//! the file's time signature a pattern (4/4 → 4 beats of 4 ticks, 6/8 → 2 × 3, 3/8 → 3 × 2), every column in the file's
//! key signature (its root and major / minor) unless `detect`: C major, for the score to find the key itself. Each
//! MIDI track's columns get a MIDI channel of their own (a score's staves usually are tracks).
use noteline_core::model::{time_of, Song, Tk, TK, WHOLE};

fn vlq(b: &[u8], p: &mut usize) -> u32 { let mut v = 0u32; loop { let x = b[*p]; *p += 1; v = (v << 7) | (x & 0x7f) as u32; if x & 0x80 == 0 { return v; } } }

struct Ev { tick: u64, on: bool, key: i32, vel: i32, track: usize }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let b = std::fs::read(&a[1]).expect("midi file");
    let detect = a.get(3).is_some_and(|x| x == "detect");
    assert_eq!(&b[0..4], b"MThd");
    let ntracks = u16::from_be_bytes([b[10], b[11]]) as usize;
    let div = u16::from_be_bytes([b[12], b[13]]) as u64;
    let (mut p, mut evs) = (14usize, vec![]);
    let (mut num, mut den, mut sf, mut minor, mut tempo) = (4u32, 4u32, 0i32, false, 500_000u32);
    for tr in 0..ntracks {
        assert_eq!(&b[p..p + 4], b"MTrk");
        let len = u32::from_be_bytes([b[p + 4], b[p + 5], b[p + 6], b[p + 7]]) as usize;
        let (mut q, end) = (p + 8, p + 8 + len);
        let (mut t, mut status) = (0u64, 0u8);
        while q < end {
            t += vlq(&b, &mut q) as u64;
            let mut s = b[q];
            if s & 0x80 != 0 { q += 1; status = s; } else { s = status; }
            match s {
                0xff => {
                    let ty = b[q]; q += 1; let l = vlq(&b, &mut q) as usize;
                    match ty {
                        0x58 if t == 0 => { num = b[q] as u32; den = 1 << b[q + 1]; }
                        0x59 if t == 0 => { sf = b[q] as i8 as i32; minor = b[q + 1] == 1; }
                        0x51 if t == 0 => tempo = u32::from_be_bytes([0, b[q], b[q + 1], b[q + 2]]),
                        _ => {}
                    }
                    q += l;
                }
                0xf0 | 0xf7 => { let l = vlq(&b, &mut q) as usize; q += l; }
                _ => {
                    let kind = s & 0xf0;
                    let n = if kind == 0xc0 || kind == 0xd0 { 1 } else { 2 };
                    if kind == 0x90 || kind == 0x80 {
                        let (key, vel) = (b[q] as i32, b[q + 1] as i32);
                        evs.push(Ev { tick: t, on: kind == 0x90 && vel > 0, key, vel, track: tr });
                    }
                    q += n;
                }
            }
        }
        p = end;
    }
    // notes: (start, end, key, vel, track) in Tk (a quarter = 4 16ths)
    let tk = |t: u64| (t as i128 * 4 * TK as i128 / div as i128) as Tk;
    let mut notes: Vec<(Tk, Tk, i32, i32, usize)> = vec![];
    let mut open: Vec<(u64, i32, i32, usize)> = vec![];
    evs.sort_by_key(|e| (e.tick, e.on));
    for e in &evs {
        if e.on { open.push((e.tick, e.key, e.vel, e.track)); }
        else if let Some(i) = open.iter().position(|o| o.1 == e.key && o.3 == e.track) { let o = open.remove(i); notes.push((tk(o.0), tk(e.tick), o.1, o.2, o.3)); }
    }
    notes.sort_by_key(|n| (n.0, -n.2));
    // the meter: written bar length; the song's beats and ticks and how song time relates to written time
    let (beats, ticks, wmul, wdiv) = match (num, den) {
        (n, 8) if n % 3 == 0 && n > 3 => (n / 3, 3, 3, 2),   // compound: a song beat = a dotted quarter
        (n, 8) => (n, 2, 1, 2),                               // 3/8, 5/8: a song beat = an 8th
        (n, 2) => (n * 2, 4, 1, 1),
        (n, _) => (n, 4, 1, 1),
    };
    let wbar = WHOLE * num as Tk / den as Tk;
    let song_t = |w: Tk| w * wdiv / wmul;                         // written → song time
    let bar_song = song_t(wbar);
    // columns: per track, each note into the column it continues best (free by then, nearest pitch), new ones as needed
    type Col = (usize, Vec<(Tk, Tk, i32, i32)>);   // (MIDI track, its notes: start, end, key, velocity)
    let mut cols: Vec<Col> = vec![];
    for &(s, e, key, vel, tr) in &notes {
        let free = cols.iter().enumerate().filter(|(_, c)| c.0 == tr && c.1.last().is_none_or(|l| l.1 <= s + TK / 8))
            .min_by_key(|(_, c)| c.1.last().map_or(0, |l| (l.2 - key).abs())).map(|(i, _)| i);
        let i = free.unwrap_or_else(|| { cols.push((tr, vec![])); cols.len() - 1 });
        cols[i].1.push((s, e, key, vel));
    }
    // upper columns first within a track, tracks in file order
    cols.sort_by_key(|c| (c.0, -(c.1.iter().map(|n| n.2).sum::<i32>() / c.1.len().max(1) as i32)));
    let last = notes.iter().map(|n| n.1).max().unwrap_or(0);
    let nbars = ((song_t(last) + bar_song - 1) / bar_song).max(1) as usize;
    let (root, scale) = if detect { (0, 0) } else {
        let tonic = ((sf * 7) + if minor { 9 } else { 0 }).rem_euclid(12);
        (tonic, minor as usize)
    };
    let mut s = format!("tracker 1\ntk 63000\nbpm {}\nloop -\nmeter {beats} {ticks}\nseq {}\n", (60_000_000.0 / tempo as f64 * if wmul == 3 { 2.0 / 3.0 } else if wdiv == 2 { 2.0 } else { 1.0 }).round(),
        (0..nbars).map(|i| i.to_string()).collect::<Vec<_>>().join(" "));
    let mut trs: Vec<usize> = cols.iter().map(|c| c.0).collect();
    trs.dedup();
    for (i, c) in cols.iter().enumerate() { s += &format!("track {scale} {root} {} name V{}\n", trs.iter().position(|&t| t == c.0).unwrap() % 16, i + 1); }
    let grid = 4 * TK / ticks as Tk;
    for bar in 0..nbars {
        s += "pattern\n";
        let (b0, b1) = (bar as Tk * bar_song, (bar as Tk + 1) * bar_song);
        for (_, c) in &cols {
            s += "voice\n";
            let mine: Vec<&(Tk, Tk, i32, i32)> = c.iter().filter(|n| song_t(n.0) >= b0 && song_t(n.0) < b1).collect();
            let mut rows: Vec<Tk> = (0..bar_song / grid).map(|k| k * grid).collect();
            rows.extend(mine.iter().map(|n| song_t(n.0) - b0));
            rows.sort(); rows.dedup();
            s += "rows"; for r in &rows { s += &format!(" {}", time_of(*r)); } s += "\n";
            for n in mine {
                let len = song_t(n.1) - song_t(n.0);
                s += &format!("note {} {} {} {} 0\n", time_of(song_t(n.0) - b0), n.2 - root, (n.3 * 100 / 127).max(1), len as f64 * 100.0 / WHOLE as f64);
            }
        }
    }
    let song = Song::from_text(&s).expect("the song reads back");
    std::fs::write(&a[2], song.to_text()).unwrap();
    println!("{} notes, {} columns, {} bars, {num}/{den}, key {sf} {}", notes.len(), cols.len(), nbars, if minor { "minor" } else { "major" });
}
