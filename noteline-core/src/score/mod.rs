//! The score view's music (2026-12-14): the song as a pianist would expect it printed. Every tuned note column is
//! a voice; the voices go onto a grand staff (treble / bass by their range), at most two to a staff (stems up / down),
//! columns with the same rhythm share stems as chords. Times become note values by the meter's rules (beats shown,
//! ties across beats and barlines, rests a beat at a time, tuplets where a beat's rows aren't on its binary grid),
//! pitches are spelt on the line of fifths around the key (the columns' own root and scale, or found from the notes
//! when every column is still in C major: imported pieces), accidentals last to the barline. Times here are written
//! times (`Meter::w`: compound meters write a beat as a dotted quarter), in `Tk`. `layout.rs` places it, the view draws it.

pub mod layout;
mod spell;

use crate::model::{Song, StaffLayout, Tk, MAX_STAFF_OCT, TK, SCALES};

/// The written meter: `num` / `den`, a bar, a beat and the beaming / rest group (a half bar in 4/4), in written Tk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meter { pub num: u32, pub den: u32, pub bar: Tk, pub beat: Tk, pub group: Tk, pub compound: bool, pub mul: Tk, pub div: Tk }

impl Meter {
    /// The song's meter as a score writes it: beats of 3 ticks (or 6, 9) are compound (4 beats × 3 ticks = 12/8, a beat a
    /// dotted quarter); an odd number of beats of 2 ticks is x/8, each tick a 16th (3 × 2 = 3/8, the bar one dotted quarter
    /// beat); the rest x/4.
    pub fn of(song: &Song) -> Meter { Meter::of_beats(song.beats_per_bar, song.ticks) }
    /// A bar of `beats` (its own meter: 2026-12-18) in a song of `ticks` a beat, as `of`.
    pub fn of_beats(beats: u32, ticks: u32) -> Meter {
        let b = beats.clamp(1, 16) as Tk;
        let group = |beat: Tk| if b == 4 { 2 * beat } else { beat };
        if ticks.is_multiple_of(3) {
            let beat = 6 * TK;
            Meter { num: b as u32 * 3, den: 8, bar: beat * b, beat, group: group(beat), compound: true, mul: 3, div: 2 }
        } else if ticks == 2 && b % 2 == 1 {
            let bar = 2 * TK * b;
            let (beat, compound) = if b % 3 == 0 { (6 * TK, true) } else { (2 * TK, false) };
            Meter { num: b as u32, den: 8, bar, beat, group: beat, compound, mul: 1, div: 2 }
        } else {
            let beat = 4 * TK;
            Meter { num: b as u32, den: 4, bar: beat * b, beat, group: group(beat), compound: false, mul: 1, div: 1 }
        }
    }
    /// A time in the song (Tk) as written.
    pub fn w(&self, t: Tk) -> Tk { t * self.mul / self.div }
}

/// The key signature: sharps (> 0) or flats (< 0), and the key it is for (tonic pitch class, minor).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key { pub fifths: i32, pub tonic: i32, pub minor: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clef { Treble, Bass }

impl Clef {
    /// The diatonic step (C4 = 28) on the middle line.
    pub fn mid(self) -> i32 { match self { Clef::Treble => 34, Clef::Bass => 22 } }
}

/// One note head: its pitch, spelt (`step`: C0 = 0, C4 = 28; `alter` −2..2), the accidental drawn before it (if
/// any), whether it is tied to the same pitch in the next event of its layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Head { pub midi: i32, pub step: i32, pub alter: i32, pub acc: Option<i32>, pub tie: bool, pub vi: usize }

/// A note, chord or rest in a layer: `at` its place in the bar and `span` how long it lasts (written Tk, used for
/// spacing), `value` (0 whole, 1 half, 2 quarter, 3 8th … 7 128th) and `dots` how it is written (in a tuplet: the
/// tuplet's notes), its beam group, its tuplet, where its first note is in the song (column, row) for the cursor.
#[derive(Clone, Debug, PartialEq)]
pub struct Ev {
    pub at: Tk, pub span: Tk, pub value: u8, pub dots: u8, pub rest: bool, pub heads: Vec<Head>,
    pub beam: Option<u32>, pub tuplet: Option<u32>, pub src: Option<(usize, Tk)>, pub whole_bar: bool,
}

/// A tuplet: its events (indices in the layer), the number drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuplet { pub from: usize, pub to: usize, pub num: u32 }

/// One voice of a staff in a bar: `up` = Some(stems up / down) when the staff has two, None: by position; `sparse` = a
/// few notes of a chordal texture that don't fit the chords' rhythm (its rests aren't drawn, as engravers hide them).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Layer { pub up: Option<bool>, pub evs: Vec<Ev>, pub tuplets: Vec<Tuplet>, pub sparse: bool }

#[derive(Clone, Debug, PartialEq)]
/// A staff in a bar: its clef, its layers, and `ott` = the 8va / 8vb line over it (its notes written that many octaves
/// higher: −1 = 8va, −2 = 15ma, 1 = 8vb, 2 = 15mb; 0 none).
pub struct StaffBar { pub clef: Clef, pub layers: Vec<Layer>, pub ott: i8 }

#[derive(Clone, Debug, PartialEq)]
pub struct Bar { pub slot: usize, pub staves: Vec<StaffBar>, pub meter: Meter }

#[derive(Clone, Debug, PartialEq)]
/// `oct`: each staff's octave fixed by hand (its notes written that many octaves higher, its clef marked 8vb / 8va).
pub struct Score { pub meter: Meter, pub key: Key, pub bars: Vec<Bar>, pub staves: usize, pub clefs: Vec<Clef>, pub oct: Vec<i8> }

/// A note value: (value, dots) for a written length, if it has one.
pub fn value_of(d: Tk) -> Option<(u8, u8)> {
    (0..8u8).find_map(|v| {
        let base = (16 * TK) >> v;
        if d == base { Some((v, 0)) } else if d == base * 3 / 2 && v < 7 { Some((v, 1)) } else if d == base * 7 / 4 && v < 6 { Some((v, 2)) } else { None }
    })
}

/// Does [s, e) cross a multiple of `u` (strictly inside)?
fn crosses(s: Tk, e: Tk, u: Tk) -> bool { u > 0 && (s.div_euclid(u) + 1) * u < e }

/// Can [s, s + d) in the bar be one note (or rest) as a pianist reads it?
fn one_value(m: &Meter, s: Tk, d: Tk, rest: bool) -> bool {
    if value_of(d).is_none() { return false; }
    let e = s + d;
    // a bar's halves (4/4, 12/8) show, but for a note from the bar's start (a whole note, a dotted half) or a note of
    // whole beats on a beat (quarter, half, quarter)
    let on_beats = !rest && s % m.beat == 0 && d % m.beat == 0;
    if m.group > m.beat && crosses(s, e, m.group) && !on_beats && (s != 0 || (rest && d != m.bar)) { return false; }
    if crosses(s, e, m.beat) {
        // a quarter from the middle of a beat to the middle of the next (8th, quarter, 8th; its group's middle is not
        // crossed), in 3/4 too
        if !rest && !m.compound && d == m.beat && s % m.beat == m.beat / 2 { return true; }
        // a note shorter than a beat never crosses one; a longer one starts on a beat, in compound time it is whole beats
        // (no half note over a 9/8 beat and a third); rests are whole beats, one each unless the bar has halves (3/4, 9/8)
        if d < m.beat || s % m.beat != 0 { return false; }
        if (rest || m.compound) && d % m.beat != 0 { return false; }
        if rest && m.group == m.beat && d != m.bar { return false; }
    }
    // a rest of a beat or more starts on a beat, a dotted one too (in simple time: 16th + 8th rest, not a dotted 8th)
    if rest && d >= m.beat && s % m.beat != 0 { return false; }
    if rest && !m.compound && value_of(d).is_some_and(|v| v.1 > 0) && s % m.beat != 0 { return false; }
    // compound time: a rest longer than an 8th inside a beat only from the beat's start (8th, 8th rest, 8th rest)
    if rest && m.compound && d < m.beat && d > m.beat / 3 && s % m.beat != 0 { return false; }
    true
}

/// [s, s + d) as note values, split at the strongest boundary inside it where it can't be one.
fn pieces(m: &Meter, s: Tk, d: Tk, rest: bool, out: &mut Vec<(Tk, Tk)>) {
    if d <= 0 { return; }
    if one_value(m, s, d, rest) { out.push((s, d)); return; }
    let e = s + d;
    // a bar without halves (3/4, 9/8): from a beat on, as many whole beats as one value holds (9/8 full: dotted half, dotted
    // quarter), then the rest of it
    if !rest && m.group == m.beat && s % m.beat == 0 {
        if let Some(n) = (2..=d / m.beat).rev().map(|k| k * m.beat).find(|&n| n < d && one_value(m, s, n, rest)) {
            out.push((s, n)); pieces(m, s + n, d - n, rest, out); return;
        }
    }
    // boundaries from strong to weak: groups, beats, then halving (a compound beat: its thirds first)
    let mut units = vec![m.group, m.beat];
    let mut u = if m.compound { m.beat / 3 } else { m.beat / 2 };
    while u >= TK / 8 { units.push(u); u /= 2; }
    for u in units {
        let cut = (s.div_euclid(u) + 1) * u;
        if cut < e && cut > s { pieces(m, s, cut - s, rest, out); pieces(m, cut, e - cut, rest, out); return; }
    }
    // no boundary inside and no single value: the longest value that fits first
    let first = (0..8).map(|v| (16 * TK) >> v).find(|&v| v <= d).unwrap_or(d);
    if first >= d { out.push((s, d)); return; }
    pieces(m, s, first, rest, out); pieces(m, s + first, d - first, rest, out);
}

// ---------------------------------------------------------------------------------------------------------- the key

/// Pitch class on the line of fifths: C 0, G 1 … B 5, F# 6; the flat spelling is 12 less.
fn lof(pc: i32) -> i32 { (pc.rem_euclid(12) * 7) % 12 }

/// Krumhansl–Kessler: the key the notes (pitch class, weight) fit best; the bass note it ends on breaks near ties, and
/// how it opens and closes (`edges`) counts too: a gigue in C that spends most of its time in G is still in C.
fn find_key(weights: &[f64; 12], edges: &[f64; 12], last_bass: Option<i32>) -> (i32, bool) {
    const MAJ: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
    const MIN: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];
    let corr_of = |weights: &[f64; 12], p: &[f64; 12], t: usize| {
        let (mx, my) = (weights.iter().sum::<f64>() / 12.0, p.iter().sum::<f64>() / 12.0);
        let (mut num, mut dx, mut dy) = (0.0, 0.0, 0.0);
        for i in 0..12 { let (x, y) = (weights[(i + t) % 12] - mx, p[i] - my); num += x * y; dx += x * x; dy += y * y; }
        num / (dx * dy).sqrt().max(1e-9)
    };
    // what lies outside the key's scale counts against it (a minor key has its raised 6th and 7th): a short
    // passage's profile alone can take the dominant's major key for the piece's minor one
    const IN_MAJ: [bool; 12] = [true, false, true, false, true, true, false, true, false, true, false, true];
    const IN_MIN: [bool; 12] = [true, false, true, true, false, true, false, true, true, true, true, true];
    let total = weights.iter().sum::<f64>().max(1e-9);
    let mut best = (f64::MIN, 0, false);
    for t in 0..12 { for minor in [false, true] {
        let scale = if minor { &IN_MIN } else { &IN_MAJ };
        let out = (0..12).filter(|&i| !scale[i]).map(|i| weights[(i + t) % 12]).sum::<f64>() / total;
        let p = if minor { &MIN } else { &MAJ };
        let mut r = corr_of(weights, p, t) - out + 0.5 * corr_of(edges, p, t);
        if last_bass == Some(t as i32) { r += 0.15; }
        if r > best.0 { best = (r, t as i32, minor); }
    } }
    (best.1, best.2)
}

/// The signature of a key: its major (or relative major) on the line of fifths, F# rather than Gb, Db rather than C#.
fn fifths_of(tonic: i32, minor: bool) -> i32 { let q = lof(tonic + if minor { 3 } else { 0 }); if q <= 6 { q } else { q - 12 } }

/// The alteration the key signature gives a letter (C=0 … B=6).
pub fn key_alter(fifths: i32, letter: i32) -> i32 {
    const SHARPS: [i32; 7] = [3, 0, 4, 1, 5, 2, 6];      // F C G D A E B
    const FLATS: [i32; 7] = [6, 2, 5, 1, 4, 0, 3];       // B E A D G C F
    if fifths > 0 { SHARPS[..fifths.min(7) as usize].contains(&letter) as i32 } else { -(FLATS[..(-fifths).min(7) as usize].contains(&letter) as i32) }
}

// ------------------------------------------------------------------------------------------------- notes → layers

/// A note of a column in a bar, in written time: [s, e), its pitch, tied in from the bar before / on into the next.
#[derive(Clone, Debug)]
struct N { s: Tk, e: Tk, midi: i32, tie_out: bool, vi: usize, src: Option<Tk> }

impl Score {
    /// The score of the whole sequence (each slot a bar, in sequence order), as heard (the global transpose counted).
    pub fn of(song: &Song) -> Score { Score::of_as(song, true) }
    /// Only which staff each column goes on (cheap: no layers), for the PLAY line and the keys.
    pub fn plan_of(song: &Song, heard: bool) -> Plan {
        let m = Meter::of(song);
        let (cols, per) = gather(song, heard, &m);
        plan(song, &cols, &per)
    }
    /// The same, `heard`: with the global transpose, else as written (the notes and keys before it).
    pub fn of_as(song: &Song, heard: bool) -> Score {
        let shift = |vi: usize| if heard { song.shift_of(vi) } else { 0 };
        let m = Meter::of(song);
        let (cols, mut per) = gather(song, heard, &m);
        let nbars = per.len();
        // each bar in its own meter (2026-12-18), and where each starts (written)
        let mb = |b: usize| Meter::of_beats(song.slot_beats(b), song.ticks);
        let starts: Vec<Tk> = (0..nbars).scan(0, |a, b| { let s = *a; *a += mb(b).bar; Some(s) }).collect();
        let m = if nbars > 0 { mb(0) } else { m };
        // the key: the columns' own when any column was given one, else found from the notes
        let declared = cols.iter().find(|&&vi| song.tracks[vi].root != 0 || song.tracks[vi].scale != 0);
        let key = if let Some(&vi) = declared {
            let t = &song.tracks[vi];
            let minor = matches!(SCALES.get(t.scale).map(|s| s.0), Some("minor" | "dorian" | "phrygian" | "locrian" | "min pent"));
            let tonic = t.root + shift(vi);
            Key { fifths: fifths_of(tonic, minor), tonic: tonic.rem_euclid(12), minor }
        } else {
            let add = |w: &mut [f64; 12], bar: &Vec<Vec<N>>| for n in bar.iter().flatten() { w[n.midi.rem_euclid(12) as usize] += (n.e - n.s) as f64; };
            let mut w = [0.0f64; 12];
            for bar in &per { add(&mut w, bar); }
            // the bass note the piece ends on: the lowest of those that end last
            let last = per.iter().rev().find_map(|bar| bar.iter().flatten().min_by_key(|n| (-n.e, n.midi)).map(|n| n.midi.rem_euclid(12)));
            // how it opens and closes: the first two bars with notes (past an upbeat of less than half a bar) and the last two
            let full: Vec<&Vec<Vec<N>>> = per.iter().filter(|b| b.iter().any(|c| !c.is_empty())).collect();
            let short = full.first().is_some_and(|b| 2 * b.iter().flatten().map(|n| n.e - n.s).sum::<Tk>() < m.bar);     // (bar 1's meter)
            let from = (short && full.len() > 3) as usize;
            let mut edges = [0.0f64; 12];
            for bar in full.iter().skip(from).take(2).chain(full.iter().skip(full.len().saturating_sub(2).max(from + 2))) { add(&mut edges, bar); }
            let (tonic, minor) = find_key(&w, &edges, last);
            Key { fifths: fifths_of(tonic, minor), tonic, minor }
        };
        let set = song.score_set;
        let mut plan = plan(song, &cols, &per);
        // a staff count fixed by hand with one column only: its notes split at middle C, the lower ones on a column of
        // their own on the lower staff
        if let Some(ci) = plan.split {
            for bar in per.iter_mut() {
                let (hi, lo): (Vec<N>, Vec<N>) = bar[ci].drain(..).partition(|n| n.midi >= 60);
                bar[ci] = hi;
                bar.push(lo);
            }
            plan.staff.push(1);
        }
        let nc = per.first().map_or(cols.len(), |b| b.len());
        // an upbeat: a first bar silent for half of it or more; the last bar is then as much shorter, as printed, when
        // nothing sounds there
        let upbeat = per.first().filter(|_| nbars > 1).and_then(|b| b.iter().flatten().map(|n| n.s).min()).filter(|&t| 2 * t >= m.bar);
        let last_end = upbeat.filter(|&t| per[nbars - 1].iter().flatten().all(|n| n.e <= t) && per[nbars - 1].iter().any(|c| !c.is_empty())).unwrap_or(mb(nbars.saturating_sub(1)).bar);
        // spelling: the whole song's notes in time order (what is tied in over a barline keeps its note's spelling)
        let mut order: Vec<(usize, usize, usize)> = (0..nbars).flat_map(|b| per[b].iter().enumerate().flat_map(move |(ci, c)| (0..c.len()).map(move |k| (b, ci, k)))).collect();
        order.sort_by_key(|&(b, ci, k)| { let n = &per[b][ci][k]; (b, n.s, -n.midi) });
        let notes: Vec<spell::Note> = order.iter().map(|&(b, ci, k)| {
            let n = &per[b][ci][k];
            spell::Note { t: starts[b] + n.s, dur: n.e - n.s, midi: n.midi, col: ci }
        }).collect();
        let mut spelt: Vec<Vec<Vec<(i32, i32)>>> = per.iter().map(|b| b.iter().map(|c| vec![(0, 0); c.len()]).collect()).collect();
        let mut last: Vec<(i32, (i32, i32))> = vec![(i32::MIN, (0, 0)); nc];
        for (&(b, ci, k), sp) in order.iter().zip(spell::spell(&notes, key.fifths, key.minor)) {
            let n = &per[b][ci][k];
            let sp = if n.src.is_none() && last[ci].0 == n.midi { last[ci].1 } else { sp };
            last[ci] = (n.midi, sp);
            spelt[b][ci][k] = sp;
        }
        let mut bars = Vec::with_capacity(nbars);
        for (b, bar_notes) in per.iter().enumerate() {
            let mut sb = vec![];
            for (st, &clef) in plan.clefs.iter().enumerate() {
                let mine: Vec<usize> = (0..nc).filter(|&ci| plan.staff[ci] == st && !bar_notes[ci].is_empty()).collect();
                let mut layers = layers_of(&mb(b), &mine, bar_notes, &spelt[b], if b + 1 == nbars { last_end } else { mb(b).bar });
                accidentals(&mut layers, key.fifths);
                sb.push(StaffBar { clef, layers, ott: 0 });
            }
            bars.push(Bar { slot: b, staves: sb, meter: mb(b) });
        }
        // an upbeat: its bar shows only its notes, no rests before them
        if let Some(t) = upbeat {
            for l in bars[0].staves.iter_mut().flat_map(|s| &mut s.layers).filter(|l| l.evs.iter().any(|e| !e.rest)) { drop_rests(l, |e| e.at >= t); }
        }
        // a part on one staff: a second voice shows no rests before its first note or after its last, while
        // the other plays on (a piano's hands keep theirs)
        if plan.clefs.len() == 1 {
            for sb in bars.iter_mut().flat_map(|b| &mut b.staves).filter(|sb| sb.layers.len() == 2) {
                let plays: Vec<Vec<(Tk, Tk)>> = sb.layers.iter().map(|l| l.evs.iter().filter(|e| !e.rest).map(|e| (e.at, e.at + e.span)).collect()).collect();
                for (li, l) in sb.layers.iter_mut().enumerate() {
                    let (Some(a), Some(z)) = (plays[li].first(), plays[li].last()) else { continue };
                    let other = &plays[1 - li];
                    drop_rests(l, |e| {
                        let outside = e.at + e.span <= a.0 || e.at >= z.1;
                        !(outside && other.iter().any(|o| o.0 < e.at + e.span && o.1 > e.at))
                    });
                }
            }
        }
        // each staff's written octave by hand: its notes moved on the staff (their pitches stay)
        let fixed: Vec<i8> = (0..plan.clefs.len()).map(|st| set.oct[st].unwrap_or(0)).collect();
        for bar in &mut bars {
            for (st, sb) in bar.staves.iter_mut().enumerate() { if fixed[st] != 0 { move_heads(sb, fixed[st] as i32); } }
        }
        // clef changes (automatic staves only): a staff's bar takes the other clef when that saves many ledger lines (each
        // note costs its ledger lines squared), keeps it while it still saves some, and goes home when that costs no more
        if set.layout == StaffLayout::Auto {
            for (st, &home) in plan.clefs.iter().enumerate() {
                let mut cur = home;
                for bar in &mut bars {
                    let steps = steps_of(&bar.staves[st]);
                    if !steps.is_empty() {
                        let other = if cur == Clef::Treble { Clef::Bass } else { Clef::Treble };
                        let (now, alt) = (ledger_cost(&steps, cur.mid()), ledger_cost(&steps, other.mid()));
                        let n = steps.len() as f64;
                        if cur == home && worst_ledgers(&steps, other.mid()) >= 3 { bar.staves[st].clef = cur; continue; }
                        if cur == home { if alt + 4.0 + 1.0 * n < now { cur = other; } } else if now >= alt { cur = other; }
                    }
                    bar.staves[st].clef = cur;
                }
            }
        }
        // 8va / 8vb (a staff's octave left automatic): a passage high over a treble clef is written an octave (two: 15ma)
        // lower under an 8va line, one low under a bass clef an octave higher over 8vb, as a pianist reads it; taken where
        // that saves many ledger lines, kept while it still saves some
        for st in 0..plan.clefs.len() {
            if set.oct[st].is_some() { continue; }
            let mut cur = 0i32;
            for bar in &mut bars {
                let sb = &mut bar.staves[st];
                let steps = steps_of(sb);
                let mid = sb.clef.mid();
                let dir = if sb.clef == Clef::Treble { -1 } else { 1 };
                if steps.is_empty() { if cur != 0 && cur.signum() != dir { cur = 0; } sb.ott = cur as i8; continue; }
                if cur != 0 && cur.signum() != dir { cur = 0; }
                let cost = |o: i32| ledger_cost(&steps.iter().map(|s| s + 7 * o).collect::<Vec<_>>(), mid);
                let n = steps.len() as f64;
                // the line that leaves few notes past two ledger lines, 8va before 15ma when both do
                let soft = |o: i32| steps.iter().map(|&s| { let l = (ledgers(s + 7 * o, mid) - 2).max(0); (l * l) as f64 }).sum::<f64>();
                let least = (1..=MAX_STAFF_OCT).map(|k| soft(k * dir)).fold(f64::MAX, f64::min);
                let best = (1..=MAX_STAFF_OCT).map(|k| k * dir).find(|&o| soft(o) <= least + 0.5 * n).unwrap();
                cur = if cur == 0 {
                    if worst_ledgers(&steps, mid) >= 4 && cost(best) + 4.0 + 2.0 * n < cost(0) { best } else { 0 }
                } else if cost(cur) <= cost(0) {
                    // in a line already: to 15ma / back to 8va where that is clearly better
                    if best != cur && cost(best) + 2.0 * n < cost(cur) { best } else { cur }
                } else { 0 };
                if cur != 0 { move_heads(sb, cur); }
                sb.ott = cur as i8;
            }
        }
        Score { meter: m, key, bars, staves: plan.clefs.len(), clefs: plan.clefs, oct: fixed }
    }
}

/// Each tuned column's notes, bar by bar (sounding pitches, written times), with what rings on over a barline carried
/// into the next bar.
fn gather(song: &Song, heard: bool, m: &Meter) -> (Vec<usize>, Vec<Vec<Vec<N>>>) {
    let shift = |vi: usize| if heard { song.shift_of(vi) } else { 0 };
    let cols: Vec<usize> = (0..song.tracks.len()).filter(|&i| song.tuned(i)).collect();
    // each column's notes, bar by bar, with what rings on over a barline carried into the next bar
    let nbars = song.seq.len();
    let mut per: Vec<Vec<Vec<N>>> = vec![vec![vec![]; cols.len()]; nbars];
    for (ci, &vi) in cols.iter().enumerate() {
        let mut carry: Option<(i32, Tk)> = None;
        // the root in force, carried from bar to bar (asked for afresh at each note it walked every bar before: a long song's
        // every edit took as many times longer as it had bars)
        let (mut root, up) = (song.tracks[vi].root, shift(vi));
        for b in 0..nbars {
            let Some(v) = song.patterns.get(song.seq[b]).and_then(|p| p.get(vi)) else { carry = None; continue };
            let end = m.w(v.end);
            let notes: Vec<(Tk, Tk, i32)> = v.notes.iter().filter_map(|(&t, n)| {
                if let (false, (Some(r), _)) = (n.fx.is_empty(), n.tonality_fx()) { root = r; }
                (!n.is_blank()).then_some((t, n.len, n.midi + root + up))
            }).collect();
            let first = notes.first().map_or(end, |n| m.w(n.0));
            let mut out = vec![];
            if let Some((midi, left)) = carry.take() {
                let e = left.min(first);
                if e > 0 {
                    out.push(N { s: 0, e, midi, tie_out: false, vi, src: None });
                    // held through this whole bar: on into the one after
                    if notes.is_empty() && left > end && b + 1 < nbars { carry = Some((midi, left - end)); }
                }
                // a new note right on the barline ends it there: nothing to tie to
                else if let Some(l) = b.checked_sub(1).and_then(|p| per[p][ci].last_mut()) { l.tie_out = false; }
            }
            for (i, &(t, len, midi)) in notes.iter().enumerate() {
                let s = m.w(t);
                let next = notes.get(i + 1).map_or(end, |n| m.w(n.0));
                let mut e = s + m.w(len);
                // a note ending a little before the next is written up to it (a gap shorter than a quarter of
                // the note's room and a 32nd); one past it stops there
                let room = next - s;
                if e < next && next - e <= (room / 4).min(TK / 2) { e = next; }
                if notes.get(i + 1).is_some() { e = e.min(next); }
                if e > end {
                    if i + 1 == notes.len() && b + 1 < nbars { carry = Some((midi, e - end)); }
                    e = end;
                }
                out.push(N { s, e, midi, tie_out: false, vi, src: Some(t) });
            }
            if carry.is_some() { if let Some(l) = out.last_mut() { l.tie_out = true; } }
            per[b][ci] = out;
        }
    }
    (cols, per)
}

/// What the score puts on which staff: the staves' clefs (top first) and each column's staff, `split` = the one column a
/// staff count fixed at two splits at middle C (its lower notes go on a column of their own, last).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan { pub clefs: Vec<Clef>, pub staff: Vec<usize>, pub cols: Vec<usize>, pub split: Option<usize> }

impl Plan {
    /// The staff a column's note (its sounding pitch) is written on.
    pub fn staff_of(&self, vi: usize, midi: Option<i32>) -> usize {
        let Some(ci) = self.cols.iter().position(|&c| c == vi) else { return 0 };
        if self.split == Some(ci) { return midi.map_or(0, |m| (m < 60) as usize); }
        self.staff.get(ci).copied().unwrap_or(0)
    }
}

/// The staves and which column goes on each, by the song's score settings: automatic = one staff or two by the columns'
/// average pitch (each MIDI channel its staff when two hands come on two), else as fixed by hand.
fn plan(song: &Song, cols: &[usize], per: &[Vec<Vec<N>>]) -> Plan {
    let avg: Vec<f64> = (0..cols.len()).map(|ci| {
        let (mut s, mut n) = (0.0, 0.0);
        for bar in per { for x in &bar[ci] { s += x.midi as f64 * (x.e - x.s) as f64; n += (x.e - x.s) as f64; } }
        if n > 0.0 { s / n } else { f64::NAN }
    }).collect();
    let used: Vec<usize> = (0..cols.len()).filter(|&ci| !avg[ci].is_nan()).collect();
    let mut staff = vec![0usize; cols.len()];
    let fixed = song.score_set.layout.trebles();
    // the notes' places on a staff (spelt roughly), by column; what they cost on a clef, a note
    let steps = |cis: &[usize], oct: Option<i8>| -> Vec<i32> {
        cis.iter().flat_map(|&ci| per.iter().flat_map(move |b| b[ci].iter().map(move |n| rough_step(n.midi) + 7 * oct.unwrap_or(0) as i32))).collect()
    };
    let mean_cost = |s: &[i32], c: Clef| ledger_cost(s, c.mid()) / s.len().max(1) as f64;
    // several columns on one channel that all sit on one staff (a melody and its chords, say) need no second one
    let chans: std::collections::BTreeSet<u8> = used.iter().map(|&ci| song.tracks[cols[ci]].ch).collect();
    let all = steps(&used, song.score_set.oct[0]);
    let one_fits = chans.len() == 1 && [Clef::Treble, Clef::Bass].into_iter().any(|c| worst_ledgers(&all, c.mid()) <= 2 && mean_cost(&all, c) <= 0.25);
    let staves = match fixed {
        Some(t) => t.len(),
        None => if used.len() >= 2 && !one_fits { 2 } else { 1 },
    };
    let mut split = None;
    if staves == 2 && used.len() == 1 && fixed.is_some() { split = Some(used[0]); }
    // two hands on two MIDI channels (as a file made from a score has them): each channel its staff
    let mut chs: Vec<u8> = used.iter().map(|&ci| song.tracks[cols[ci]].ch).collect();
    chs.sort(); chs.dedup();
    if staves == 2 && split.is_none() && chs.len() == 2 {
        let mean = |ch: u8| { let v: Vec<f64> = used.iter().filter(|&&ci| song.tracks[cols[ci]].ch == ch).map(|&ci| avg[ci]).collect(); v.iter().sum::<f64>() / v.len() as f64 };
        let low = if mean(chs[0]) < mean(chs[1]) { chs[0] } else { chs[1] };
        for &ci in &used { staff[ci] = (song.tracks[cols[ci]].ch == low) as usize; }
    } else if staves == 2 && split.is_none() && !used.is_empty() {
        for &ci in &used { staff[ci] = (avg[ci] < 59.5) as usize; }
        let (hi, lo) = (used.iter().copied().max_by(|a, b| avg[*a].total_cmp(&avg[*b])).unwrap(), used.iter().copied().min_by(|a, b| avg[*a].total_cmp(&avg[*b])).unwrap());
        if used.iter().all(|&ci| staff[ci] == 0) { staff[lo] = 1; }
        if used.iter().all(|&ci| staff[ci] == 1) { staff[hi] = 0; }
    }
    let clefs: Vec<Clef> = match fixed {
        Some(t) => t.iter().map(|&tr| if tr { Clef::Treble } else { Clef::Bass }).collect(),
        // the usual clef of each staff, unless its notes clearly sit on the other all along
        None => (0..staves).map(|st| {
            let mine: Vec<usize> = used.iter().copied().filter(|&ci| staff[ci] == st).collect();
            let s = steps(&mine, song.score_set.oct[st]);
            let usual = if staves == 2 { if st == 0 { Clef::Treble } else { Clef::Bass } } else if !mine.is_empty() && mine.iter().all(|&ci| avg[ci] < 57.0) { Clef::Bass } else { Clef::Treble };
            let other = if usual == Clef::Treble { Clef::Bass } else { Clef::Treble };
            if 2.0 * mean_cost(&s, other) + 0.5 < mean_cost(&s, usual) { other } else { usual }
        }).collect(),
    };
    // two staves of one instrument that come out in the same clef (a cello's line and its double stops, low all along) are
    // one: a second staff is for another range
    if fixed.is_none() && chans.len() == 1 && clefs.len() == 2 && clefs[0] == clefs[1] {
        return Plan { clefs: vec![clefs[0]], staff: vec![0; cols.len()], cols: cols.to_vec(), split: None };
    }
    Plan { clefs, staff, cols: cols.to_vec(), split }
}

/// A pitch's place on a staff without spelling it (C4 = 28; black keys as the sharp or flat nearest).
fn rough_step(midi: i32) -> i32 { 7 * (midi.div_euclid(12) - 1) + [0, 0, 1, 2, 2, 3, 3, 4, 5, 5, 6, 6][midi.rem_euclid(12) as usize] }
/// Every note head's step on a staff in a bar.
fn steps_of(sb: &StaffBar) -> Vec<i32> { sb.layers.iter().flat_map(|l| l.evs.iter().flat_map(|e| e.heads.iter().map(|h| h.step))).collect() }
/// Takes out the rests that `keep` says no to (none inside a tuplet), its tuplets still at their events.
fn drop_rests(l: &mut Layer, keep: impl Fn(&Ev) -> bool) {
    let stays: Vec<bool> = l.evs.iter().map(|e| !e.rest || e.tuplet.is_some() || keep(e)).collect();
    let before = |i: usize| stays[..i.min(stays.len())].iter().filter(|s| **s).count();
    for t in &mut l.tuplets { t.from = before(t.from); t.to = before(t.to); }
    let mut it = stays.iter();
    l.evs.retain(|_| *it.next().unwrap());
}
/// The ledger lines a step needs on a staff whose middle line is `mid`.
fn ledgers(step: i32, mid: i32) -> i32 { let p = (step - mid).abs(); if p >= 6 { (p - 4) / 2 } else { 0 } }
/// What a bar's notes cost on a staff: each its ledger lines squared.
fn ledger_cost(steps: &[i32], mid: i32) -> f64 { steps.iter().map(|&s| { let n = ledgers(s, mid); (n * n) as f64 }).sum() }
fn worst_ledgers(steps: &[i32], mid: i32) -> i32 { steps.iter().map(|&s| ledgers(s, mid)).max().unwrap_or(0) }
/// A staff's notes in a bar written `oct` octaves higher (their pitches unchanged).
fn move_heads(sb: &mut StaffBar, oct: i32) {
    for l in &mut sb.layers { for e in &mut l.evs { for h in &mut e.heads { h.step += 7 * oct; } } }
}

/// A staff's columns in a bar as at most two layers (stems up for the upper, down for the lower): columns whose notes
/// line up go together as chords.
fn layers_of(m: &Meter, mine: &[usize], notes: &[Vec<N>], spelt: &[Vec<(i32, i32)>], end: Tk) -> Vec<Layer> {
    // the columns from the highest in this bar down (by their notes' average pitch, weighted by length)
    let here = |ci: usize| { let (s, n) = notes[ci].iter().fold((0.0, 0.0), |a, x| (a.0 + x.midi as f64 * (x.e - x.s) as f64, a.1 + (x.e - x.s) as f64)); s / n.max(1.0) };
    let mut order = mine.to_vec();
    order.sort_by(|a, b| here(*b).total_cmp(&here(*a)));
    // (s, e, heads) per layer
    let mut groups: Vec<Vec<Chord>> = vec![];
    let mut sparse = false;
    // a third voice that fitted neither layer: a note left out, or written longer or shorter than it is
    let mut lossy = false;
    let column = |ci: usize| -> Vec<Chord> {
        notes[ci].iter().enumerate().map(|(k, n)| {
            let (step, alter) = spelt[ci][k];
            (n.s, n.e, vec![Head { midi: n.midi, step, alter, acc: None, tie: n.tie_out, vi: n.vi }], n.src.map(|t| (n.vi, t)))
        }).collect()
    };
    for &ci in &order {
        let col = column(ci);
        // into the first layer it lines up with (same spans where both have notes, none overlapping otherwise)
        let fits_one = |c: &Chord, g: &Vec<Chord>| g.iter().all(|d| (c.0 == d.0 && c.1 == d.1) || c.1 <= d.0 || d.1 <= c.0);
        let fits = |g: &Vec<Chord>| col.iter().all(|c| fits_one(c, g));
        let add = |g: &mut Vec<Chord>, c: Chord| match g.iter_mut().find(|d| d.0 == c.0) { Some(d) => d.2.extend(c.2), None => g.push(c) };
        // a chordal column: most of its notes are the top layer's chords' notes; the few that aren't make a sparse layer
        let chordal = groups.first().is_some_and(|g| {
            let same = col.iter().filter(|c| g.iter().any(|d| c.0 == d.0 && c.1 == d.1)).count();
            same * 4 >= col.len() * 3 && same > 0
        });
        let first = groups.iter().position(fits).filter(|&gi| gi == 0 || !chordal);
        match first {
            Some(gi) => for c in col { add(&mut groups[gi], c) },
            None if chordal => for c in col {
                if fits_one(&c, &groups[0]) { add(&mut groups[0], c); }
                else if groups.len() < 2 { groups.push(vec![c]); sparse = true; }
                else if fits_one(&c, &groups[1]) { add(&mut groups[1], c); }
                else { lossy = true; if let Some(d) = groups[1].iter_mut().find(|d| d.0 == c.0) { d.2.extend(c.2); } }
            },
            None if groups.len() < 2 => { groups.push(col); sparse = false; }
            None => {
                // a third voice: into the lower layer where it doesn't overlap, else dropped from the picture
                let g = groups.last_mut().unwrap();
                for c in col {
                    if let Some(d) = g.iter_mut().find(|d| d.0 == c.0) { lossy |= d.1 != c.1; d.2.extend(c.2); }
                    else if g.iter().all(|d| c.1 <= d.0 || d.1 <= c.0) { g.push(c); }
                    else { lossy = true; }
                }
            }
        }
    }
    if lossy {
        if let Some(g) = two_layers(order.iter().flat_map(|&ci| column(ci)).collect()) { groups = g; sparse = false; }
    }
    let two = groups.len() == 2;
    let mut layers: Vec<Layer> = groups.into_iter().enumerate().map(|(i, mut g)| {
        g.sort_by_key(|c| c.0);
        for c in &mut g { c.2.sort_by_key(|h| h.step); }
        let mut l = layer(m, &g, if two { Some(i == 0) } else { None }, end);
        l.sparse = i == 1 && sparse;
        l
    }).collect();
    // a lower layer whose notes are all written with one of the upper's (a chord under a note that is held on, tied):
    // one layer, the chord on one stem, no rests under it
    if two {
        let at = |l: &Layer, e: &Ev| l.evs.iter().position(|x| !x.rest && (x.at, x.span, x.value, x.dots) == (e.at, e.span, e.value, e.dots));
        let to: Option<Vec<usize>> = layers[1].evs.iter().filter(|e| !e.rest).map(|e| at(&layers[0], e)).collect();
        if let Some(to) = to {
            let low = layers.pop().unwrap();
            for (i, e) in to.into_iter().zip(low.evs.into_iter().filter(|e| !e.rest)) {
                layers[0].evs[i].heads.extend(e.heads);
                layers[0].evs[i].heads.sort_by_key(|h| h.step);
            }
            layers[0].up = None;
        }
    }
    if layers.is_empty() {
        layers.push(Layer { up: None, evs: vec![Ev { at: 0, span: m.bar, value: 0, dots: 0, rest: true, heads: vec![], beam: None, tuplet: None, src: None, whole_bar: true }], tuplets: vec![], sparse: false });
    }
    layers
}

/// A bar whose columns don't go into two layers, sorted note by note instead: notes of the same span share a stem, two that
/// overlap otherwise go on different layers. None when that needs three. Where either could be the upper one, the one with
/// the highest note is.
fn two_layers(all: Vec<Chord>) -> Option<Vec<Vec<Chord>>> {
    let mut spans: Vec<Chord> = vec![];
    for c in all { join(&mut spans, c); }
    // three struck together that no two layers can hold (a double stop held over an 8th): the longest is written as
    // long as the next one, on its stem, and tied on (`cut_longest`), until they fit or nothing is left to cut
    loop {
        if let Some(g) = sides(&spans) { return Some(g); }
        if !cut_longest(&mut spans) { return None; }
    }
}

/// A chord into the list: onto the one of the same span, else its own.
fn join(spans: &mut Vec<Chord>, c: Chord) {
    match spans.iter_mut().find(|d| d.0 == c.0 && d.1 == c.1) { Some(d) => d.2.extend(c.2), None => spans.push(c) }
}

/// Of the spans that start together (two or more), the longest cut at the next longest's end: its first part joins that
/// chord, tied, the rest goes on as a span of its own (tied in: no source of its own). False when no two start together.
fn cut_longest(spans: &mut Vec<Chord>) -> bool {
    let Some(i) = (0..spans.len()).filter(|&i| spans.iter().any(|d| d.0 == spans[i].0 && d.1 < spans[i].1)).max_by_key(|&i| spans[i].1 - spans[i].0) else { return false };
    let c = spans.remove(i);
    let to = spans.iter().filter(|d| d.0 == c.0 && d.1 < c.1).map(|d| d.1).max().unwrap();
    let head = c.2.iter().map(|h| Head { tie: true, ..h.clone() }).collect();
    join(spans, (c.0, to, head, c.3));
    spans.push((to, c.1, c.2, None));
    true
}

/// Each span on one of two sides, so that no two on a side overlap (None if that can't be), the side with the higher
/// notes first.
fn sides(spans: &[Chord]) -> Option<Vec<Vec<Chord>>> {
    let mut spans = spans.to_vec();
    spans.sort_by_key(|c| (c.0, c.1));
    let meets = |a: &Chord, b: &Chord| a.0 < b.1 && b.0 < a.1;
    let mut side: Vec<Option<usize>> = vec![None; spans.len()];
    for i in 0..spans.len() {
        if side[i].is_some() { continue; }
        // all that hangs together with this one by overlaps, on alternate sides
        side[i] = Some(0);
        let (mut part, mut at) = (vec![i], 0);
        while at < part.len() {
            let a = part[at];
            at += 1;
            for b in 0..spans.len() {
                if b == a || !meets(&spans[a], &spans[b]) { continue; }
                match side[b] {
                    None => { side[b] = side[a].map(|s| 1 - s); part.push(b); }
                    Some(s) if Some(s) == side[a] => return None,
                    _ => {}
                }
            }
        }
        let top = |s: usize| part.iter().filter(|&&k| side[k] == Some(s)).flat_map(|&k| spans[k].2.iter().map(|h| h.midi)).max();
        if top(1) > top(0) { for &k in &part { side[k] = side[k].map(|s| 1 - s); } }
    }
    let mut out = vec![vec![], vec![]];
    for (c, s) in spans.into_iter().zip(side) { out[s.unwrap_or(0)].push(c); }
    out.retain(|g: &Vec<Chord>| !g.is_empty());
    Some(out)
}

/// A chord being gathered: its span, heads and the note it comes from.
type Chord = (Tk, Tk, Vec<Head>, Option<(usize, Tk)>);

/// One layer's chords (sorted, not overlapping) as note values and rests, tuplets, beams.
fn layer(m: &Meter, chords: &[Chord], up: Option<bool>, end: Tk) -> Layer {
    // spans with rests between
    let mut spans: Vec<(Tk, Tk, Option<usize>)> = vec![];
    let mut t = 0;
    for (i, c) in chords.iter().enumerate() {
        if c.0 > t { spans.push((t, c.0, None)); }
        spans.push((c.0, c.1, Some(i)));
        t = c.1;
    }
    if t < end { spans.push((t, end, None)); }
    // tuplets: a beat whose times aren't on its own grid (binary, or thirds in compound time)
    let base = if m.compound { m.beat / 3 } else { m.beat / 2 };
    let on_grid = |x: Tk| { let mut u = base; while u >= TK / 8 { if x % u == 0 { return true; } u /= 2; } false };
    // each a stretch (from, to, number): the shortest part of the beat (a quarter, a half; in compound time a sixth, a third)
    // that holds all the beat's odd times with no note across its ends, else the whole beat
    let mut tups: Vec<(Tk, Tk, u32)> = vec![];
    for bi in 0..m.bar / m.beat {
        let (b0, b1) = (bi * m.beat, (bi + 1) * m.beat);
        let xs: Vec<Tk> = spans.iter().flat_map(|s| [s.0, s.1]).filter(|&x| x > b0 && x < b1).collect();
        let odd: Vec<Tk> = xs.iter().copied().filter(|&x| !on_grid(x - b0)).collect();
        if odd.is_empty() { continue; }
        let num = |a: Tk, z: Tk| [3u32, 5, 6, 7, 9, 10, 12].into_iter().find(|&k| xs.iter().filter(|&&x| x > a && x < z).all(|&x| ((x - a) * 4 * k as Tk) % (z - a) == 0));
        let parts = if m.compound { [6, 3] } else { [4, 2] };
        let short = parts.into_iter().find_map(|p| {
            let len = m.beat / p;
            let a = b0 + (odd[0] - b0) / len * len;
            let z = a + len;
            let holds = odd.iter().all(|&x| x > a && x < z) && spans.iter().all(|&(s, e, _)| !(s < a && e > a) && !(s < z && e > z));
            if holds { num(a, z).map(|k| (a, z, k)) } else { None }
        });
        if let Some(t) = short.or_else(|| num(b0, b1).map(|k| (b0, b1, k))) { tups.push(t); }
    }
    let tup_at = |x: Tk| tups.iter().position(|t| t.0 <= x && x < t.1);
    let mut evs: Vec<Ev> = vec![];
    let mut tuplets: Vec<Tuplet> = vec![];
    let mut tup_open: Option<(usize, u32, usize)> = None;     // (which, num, first ev)
    for (s, e, ci) in spans {
        // cut where tuplets start and end
        let mut cuts = vec![s];
        for x in tups.iter().flat_map(|t| [t.0, t.1]) { if x > s && x < e && !cuts.contains(&x) { cuts.push(x); } }
        cuts.push(e);
        for w in cuts.windows(2) {
            let (a, z) = (w[0], w[1]);
            let rest = ci.is_none();
            let mut parts = vec![];
            let tup = tup_at(a);
            if let Some(bi) = tup {
                let (b0, _, k) = tups[bi];
                // inside a tuplet: written in the tuplet's values (k in the time of the power of two below k)
                let normal = 1 << (31 - k.leading_zeros()) as Tk;
                let (wa, wz) = ((a - b0) * k as Tk / normal, (z - b0) * k as Tk / normal);
                let mut ps = vec![];
                let mut x = wa;
                while x < wz {
                    let left = wz - x;
                    let v = (0..8).map(|v| (16 * TK) >> v).find(|&v| v <= left && (x % v == 0 || v * 3 / 2 <= left)).unwrap_or(left);
                    let d = if value_of(left).is_some() { left } else { v };
                    ps.push(d); x += d;
                }
                let mut at = a;
                for d in ps { let real = d * normal / k as Tk; parts.push((at, real, d)); at += real; }
                match tup_open { Some((b, _, _)) if b == bi => {}, _ => {
                    if let Some((_, num, from)) = tup_open.take() { if evs.len() > from { tuplets.push(Tuplet { from, to: evs.len() - 1, num }); } }
                    tup_open = Some((bi, k, evs.len()));
                } }
            } else {
                if let Some((_, num, from)) = tup_open.take() { if evs.len() > from { tuplets.push(Tuplet { from, to: evs.len() - 1, num }); } }
                let mut ps = vec![];
                pieces(m, a, z - a, rest, &mut ps);
                parts.extend(ps.into_iter().map(|(at, d)| (at, d, d)));
            }
            let n = parts.len();
            for (j, (at, span, d)) in parts.into_iter().enumerate() {
                let (value, dots) = value_of(d).unwrap_or((7, 0));
                let mut heads = ci.map_or(vec![], |i| chords[i].2.clone());
                let last_piece = j + 1 == n && w[1] == e;
                for h in &mut heads { if !last_piece { h.tie = true; } }
                let first_piece = j == 0 && a == s;
                let src = if first_piece { ci.and_then(|i| chords[i].3) } else { None };
                let tuplet = tup.map(|_| tuplets.len() as u32);
                evs.push(Ev { at, span, value, dots, rest, heads, beam: None, tuplet, src, whole_bar: false });
            }
        }
    }
    if let Some((_, num, from)) = tup_open.take() { if evs.len() > from { tuplets.push(Tuplet { from, to: evs.len() - 1, num }); } }
    // a bar of rest alone: the whole rest in the middle
    if evs.iter().all(|e| e.rest) {
        evs = vec![Ev { at: 0, span: m.bar, value: 0, dots: 0, rest: true, heads: vec![], beam: None, tuplet: None, src: None, whole_bar: true }];
        tuplets.clear();
    }
    beams(m, &mut evs);
    Layer { up, evs, tuplets, sparse: false }
}

/// Beam groups: notes shorter than a quarter within a beat, eighths in 4/4 by half bars when the half bar is all
/// eighths, in 3/4 over the whole bar when it has nothing shorter; rests break them.
fn beams(m: &Meter, evs: &mut [Ev]) {
    let waltz = m.num == 3 && m.den == 4 && evs.iter().all(|e| e.value <= 3 && (e.value < 3 || e.dots == 0) && e.tuplet.is_none());
    let group_of = |e: &Ev| -> Tk { if waltz { 0 } else { e.at / m.beat } };
    // 4/4: a half bar of only eighths (no rests, no shorter notes) is one group
    let halves: Vec<bool> = (0..(m.bar / m.group).max(1)).map(|h| !m.compound && m.group == 2 * m.beat && {
        let inside: Vec<&Ev> = evs.iter().filter(|e| e.at >= h * m.group && e.at < (h + 1) * m.group).collect();
        inside.len() == 4 && inside.iter().all(|e| !e.rest && e.value == 3 && e.dots == 0 && e.tuplet.is_none())
    }).collect();
    let half_eighths = |h: Tk| halves.get(h as usize).copied().unwrap_or(false);
    let mut next = 0u32;
    let mut i = 0;
    while i < evs.len() {
        if evs[i].rest || evs[i].value < 3 { i += 1; continue; }
        let g = if half_eighths(evs[i].at / m.group) { 1000 + evs[i].at / m.group } else { group_of(&evs[i]) };
        let mut j = i + 1;
        while j < evs.len() && !evs[j].rest && evs[j].value >= 3 && (if g >= 1000 { 1000 + evs[j].at / m.group } else { group_of(&evs[j]) }) == g { j += 1; }
        if j - i >= 2 { for e in &mut evs[i..j] { e.beam = Some(next); } next += 1; }
        i = j;
    }
}

/// Accidentals in a staff's bar: shown where a note's alteration differs from what the key signature or an earlier
/// accidental on that line or space (in the bar, any layer) says; a note tied in from the bar before shows none.
fn accidentals(layers: &mut [Layer], fifths: i32) {
    let mut order: Vec<(Tk, usize, usize, usize)> = vec![];
    for (li, l) in layers.iter().enumerate() { for (ei, e) in l.evs.iter().enumerate() { for hi in 0..e.heads.len() { order.push((e.at, li, ei, hi)); } } }
    order.sort();
    let mut state: std::collections::HashMap<i32, i32> = std::collections::HashMap::new();
    // which heads continue a tie (from the event before in their layer)
    for (_, li, ei, hi) in order {
        let tied_in = ei > 0 && {
            let h = &layers[li].evs[ei].heads[hi];
            layers[li].evs[ei - 1].heads.iter().any(|p| p.tie && p.midi == h.midi)
        };
        let first_tied = ei == 0 && layers[li].evs[ei].src.is_none() && !layers[li].evs[ei].rest;
        let h = &mut layers[li].evs[ei].heads[hi];
        let now = *state.get(&h.step).unwrap_or(&key_alter(fifths, h.step.rem_euclid(7)));
        if tied_in || first_tied { continue; }
        if h.alter != now { h.acc = Some(h.alter); state.insert(h.step, h.alter); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m44() -> Meter { Meter { num: 4, den: 4, bar: 16 * TK, beat: 4 * TK, group: 8 * TK, compound: false, mul: 1, div: 1 } }
    fn split(s: Tk, d: Tk, rest: bool) -> Vec<(Tk, Tk)> { let mut v = vec![]; pieces(&m44(), s * TK, d * TK, rest, &mut v); v.into_iter().map(|(a, b)| (a / TK, b / TK)).collect() }
    #[test]
    fn note_values_by_the_meter() {
        assert_eq!(split(0, 16, false), vec![(0, 16)], "a whole note");
        assert_eq!(split(0, 12, false), vec![(0, 12)], "a dotted half from the start");
        assert_eq!(split(4, 8, false), vec![(4, 8)], "quarter, half, quarter: a half on beat 2");
        assert_eq!(split(6, 4, false), vec![(6, 2), (8, 2)], "a quarter off the beat over the middle: tied");
        assert_eq!(split(4, 8, true), vec![(4, 4), (8, 4)], "rests show the middle");
        assert_eq!(split(2, 4, false), vec![(2, 4)], "8th, quarter, 8th inside a half bar: one quarter, as printed");
        assert_eq!(split(3, 4, false), vec![(3, 1), (4, 3)], "a quarter a 16th off the beat shows the beat");
        assert_eq!(split(1, 2, false), vec![(1, 2)], "16th-8th-16th");
        assert_eq!(split(0, 6, false), vec![(0, 6)], "dotted quarter on the beat");
        assert_eq!(split(4, 12, true), vec![(4, 4), (8, 8)], "rests: a beat, then a half on beat 3");
        assert_eq!(split(1, 7, true), vec![(1, 1), (2, 2), (4, 4)], "rests fill up to the beat");
    }
    #[test]
    fn keys_and_their_signatures() {
        assert_eq!(fifths_of(0, true), -3, "C minor: three flats");
        assert_eq!(fifths_of(4, false), 4, "E major");
        assert_eq!(fifths_of(3, false), -3, "Eb major");
        assert_eq!(key_alter(-3, 6), -1); assert_eq!(key_alter(-3, 3), 0); assert_eq!(key_alter(2, 0), 1);
    }
}
