//! How the score spells its notes: G sharp or A flat. Each pitch has a place on the line of fifths (… Bb F C G D A E B F# …)
//! and two more a comma away; taken is the one that fits best (2026-12-15):
//! - near the music around it, before and after, and a little near the key;
//! - a semitone step between two letters (F# G, not Gb G), from the note before in its column and to the next time the
//!   music has the note a semitone up or down, within two bars or so (a leading note's G# and, later, its A);
//! - as the key has it, when it is one of the key's notes (a chromatic G G# A, not F## G# A).
//!
//! Tried on 50 pieces of Bach as printed (cello suites 1, 2 and 4, the inventions and most sinfonias: 24,142 notes): 11 are
//! spelt another way than in print, where the rule before this one had 394.

use super::lof;
use crate::model::{Tk, TK};

/// A note to spell: when it starts and how long it lasts (written Tk, from the song's start), its pitch, its column.
pub struct Note { pub t: Tk, pub dur: Tk, pub midi: i32, pub col: usize }

const QUARTER: f64 = (4 * TK) as f64;
/// How fast the music around a note counts for less (quarters), how much the key counts beside it.
const TAU: f64 = 4.0;
const KEY: f64 = 0.12;
/// What a semitone on one letter costs (in fifths): from the column's note before, to the note it goes to, from where it came.
const STEP: f64 = 2.0;
const TO: f64 = 2.0;
const FROM: f64 = 1.0;
/// What another name for one of the key's own notes costs.
const OWN: f64 = 1.0;
/// How far ahead and back the semitones are looked for.
const REACH: Tk = 32 * TK;

/// The notes' spellings, (diatonic step (C4 = 28), alter); the notes in time order, the highest first.
pub fn spell(notes: &[Note], fifths: i32, minor: bool) -> Vec<(i32, i32)> {
    let n = notes.len();
    let q: Vec<f64> = notes.iter().map(|x| lof(x.midi) as f64).collect();
    let weight: Vec<f64> = notes.iter().map(|x| (x.dur as f64 / TK as f64).clamp(0.25, 4.0)).collect();
    // a first guess: near a centre that starts at the key's and follows the music
    let home = |lean: f64| fifths as f64 + 2.0 + if minor { lean } else { 0.0 };
    let mut x = vec![0.0; n];
    let mut centre = home(1.5);
    for i in 0..n {
        x[i] = near(q[i], centre);
        let w = weight[i] * 0.06;
        centre = centre * (1.0 - w) + (0.5 * home(1.5) + 0.5 * x[i]) * w;
    }
    // where each note's semitone is: the next one (any octave), the last one before it (its own octave)
    let to: Vec<Option<usize>> = (0..n).map(|i| {
        (i + 1..n).take_while(|&j| notes[j].t <= notes[i].t + REACH)
            .find(|&j| notes[j].t > notes[i].t && matches!((notes[j].midi - notes[i].midi).rem_euclid(12), 1 | 11))
    }).collect();
    let from: Vec<Option<usize>> = (0..n).map(|i| {
        (0..i).rev().take_while(|&j| notes[j].t >= notes[i].t - REACH).find(|&j| notes[j].t < notes[i].t && (notes[j].midi - notes[i].midi).abs() == 1)
    }).collect();
    // the name the key signature gives a pitch, if it has it
    let own_name = |q: f64| (0..3).map(|k| place(q, k)).find(|y| (fifths as f64 - 1.0..=fifths as f64 + 5.0).contains(y));
    let cols = notes.iter().map(|x| x.col + 1).max().unwrap_or(0);
    let mut by_col: Vec<Vec<usize>> = vec![vec![]; cols];
    for (i, x) in notes.iter().enumerate() { by_col[x.col].push(i); }
    let home = home(2.0);
    for _ in 0..3 {
        // the music before and after each note, the nearer the more
        let mut around = vec![(0.0, 0.0); n];
        let mut sweep = |order: &mut dyn Iterator<Item = usize>| {
            let (mut a, mut b, mut last) = (0.0, 0.0, None::<Tk>);
            for i in order {
                let k = (-((notes[i].t - last.unwrap_or(notes[i].t)).abs() as f64) / QUARTER / TAU).exp();
                last = Some(notes[i].t);
                a *= k; b *= k;
                around[i].0 += a; around[i].1 += b;
                a += weight[i] * x[i]; b += weight[i];
            }
        };
        sweep(&mut (0..n));
        sweep(&mut (0..n).rev());
        let mut new = x.clone();
        for col in &by_col {
            // the cheapest way through the column: each note's three places, (cost, which of the note before's)
            let mut best: Vec<[(f64, usize); 3]> = Vec::with_capacity(col.len());
            for (j, &i) in col.iter().enumerate() {
                let (a, b) = around[i];
                let c = KEY * home + (1.0 - KEY) * if b > 0.0 { a / b } else { home };
                let semi = |o: Option<usize>, y: f64, cost: f64| o.map_or(0.0, |o| if (y - x[o]).abs() > 6.0 { cost } else { 0.0 });
                best.push([0, 1, 2].map(|k| {
                    let y = place(q[i], k);
                    let own = (y - c).abs() + if own_name(q[i]).is_some_and(|n| n != y) { OWN } else { 0.0 } + semi(to[i], y, TO) + semi(from[i], y, FROM);
                    let Some(&p) = j.checked_sub(1).and_then(|p| col.get(p)) else { return (own, 0) };
                    let step = (notes[i].midi - notes[p].midi).abs() == 1 && notes[i].t - notes[p].t - notes[p].dur <= 4 * TK;
                    let way = |z: usize| best[j - 1][z].0 + if step && (y - place(q[p], z)).abs() > 6.0 { STEP } else { 0.0 };
                    let z = (0..3).min_by(|&a, &b| way(a).total_cmp(&way(b))).unwrap();
                    (own + way(z), z)
                }));
            }
            let Some(last) = best.last() else { continue };
            let mut k = (0..3).min_by(|&a, &b| last[a].0.total_cmp(&last[b].0)).unwrap();
            for (j, &i) in col.iter().enumerate().rev() { new[i] = place(q[i], k); k = best[j][k].1; }
        }
        if new == x { break; }
        x = new;
    }
    notes.iter().zip(x).map(|(n, x)| written(n.midi, x as i32)).collect()
}

/// A pitch's three places: flat, middle (C … B on the line from C), sharp.
fn place(q: f64, k: usize) -> f64 { q + 12.0 * (k as f64 - 1.0) }
fn near(q: f64, centre: f64) -> f64 { (0..3).map(|k| place(q, k)).min_by(|a, b| (a - centre).abs().total_cmp(&(b - centre).abs())).unwrap() }

/// A place on the line as a note: (diatonic step, alter).
fn written(midi: i32, x: i32) -> (i32, i32) {
    const LETTER: [i32; 7] = [0, 4, 1, 5, 2, 6, 3];     // x mod 7 (C G D A E B F) → C=0 … B=6
    let alter = (x + 1).div_euclid(7);
    ((midi - alter).div_euclid(12) * 7 - 7 + LETTER[x.rem_euclid(7) as usize], alter)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A line of 8ths, as names.
    fn line(ps: &[i32], fifths: i32, minor: bool) -> String {
        let n: Vec<Note> = ps.iter().enumerate().map(|(i, &midi)| Note { t: 2 * TK * i as Tk, dur: 2 * TK, midi, col: 0 }).collect();
        spell(&n, fifths, minor).into_iter().map(|(step, a)| {
            let acc = match a { -2 => "bb", -1 => "b", 0 => "", 1 => "#", _ => "x" };
            format!("{}{acc}", b"CDEFGAB"[step.rem_euclid(7) as usize] as char)
        }).collect::<Vec<_>>().join(" ")
    }
    #[test]
    fn single_notes_in_their_key() {
        assert_eq!(spell(&[Note { t: 0, dur: TK, midi: 60, col: 0 }], 0, false), vec![(28, 0)], "C4");
        assert_eq!(line(&[66], 0, false), "F#"); assert_eq!(line(&[70], 0, false), "Bb"); assert_eq!(line(&[59], -3, true), "B");
        assert_eq!(spell(&[], 0, false), vec![]);
    }
    #[test]
    fn chromatic_lines_keep_the_keys_notes() {
        assert_eq!(line(&[67, 68, 69], 0, false), "G G# A");
        assert_eq!(line(&(60..73).collect::<Vec<_>>(), 0, false), "C C# D D# E F F# G G# A Bb B C");
        assert_eq!(line(&(60..73).rev().collect::<Vec<_>>(), 0, false), "C B Bb A Ab G Gb F E Eb D Db C");
        assert_eq!(line(&[60, 63, 65, 66, 67, 70, 72], 0, false), "C Eb F F# G Bb C", "a blues run");
        assert_eq!(line(&(63..76).collect::<Vec<_>>(), -3, false), "Eb E F F# G Ab A Bb B C Db D Eb");
    }
}
