//! What the RHY page comes with (2026-12-16: rhythms to learn where you are in the bar, for fusion lines): eight pages of
//! eight chains, the bars written as text. A beat is a word: one character a hit (x) or none (.), as many as the beat is divided
//! into: `xx.x` 16ths, `xxx` 8th triplets, `xxxxxx` 16th triplets, `xxxxx` five to the beat, `x` the beat itself.
//! A page's bars are numbered as its chains first use them (`app/rhythm.rs`, `starter_song`).

pub(super) type PageSet = [&'static [&'static str]; 8];

const ONE: &str = "x . . .";
const REST: &str = ". . . .";
const ALL16: &str = "xxxx xxxx xxxx xxxx";

pub(super) const SET: [PageSet; 8] = [
    // 1: the bar by few hits, then by threes, fives and sevens, then filled
    [
        &[ONE, ".... ..x. .... ....", ".... .... .... ..x.", ".... ..x. .... ..x."],                          // 1, the and of 2, the and of 4
        &["x... ..x. .... ....", "..x. .... x... ....", ".... x... ..x. ....", ".... ..x. .... x..."],            // the Charleston, an 8th later each bar
        &["x... .x.. ..x. ...x", ".... x... .x.. ..x.", "...x .... x... .x..", "..x. ...x .... x..."],            // every five 16ths, running on
        &["x... ...x .... ..x.", ".... .x.. .... x...", "...x .... ..x. ....", ".x.. .... x... ...x"],            // every seven
        &["x..x ..x. .x.. x..x", "..x. .x.. x..x ..x.", ".x.. x..x ..x. .x.."],                                  // every three
        &[".xxx xxxx x... ....", ".... .... ..xx xxxx"],                                                         // runs: to 3, to the barline
        &[".xxx .xxx .xxx .xxx", "xxxx .xxx x.xx xx.x", ".xxx .xxx .xxx .xxx", ALL16],
        &["x... ..x. .... ....", ".xxx xxxx x... ....", ".... .... .... ..x.", ".... .... ..xx xxxx",
          "x... .x.. ..x. ...x", "xxxx .xxx x.xx xx.x", ".... ..x. .... ..x.", ALL16],                             // few and many, in turn
    ],
    // 2: two hits, one miss, in 16ths
    [
        &["xx.x x.xx .xx. xx.x"],                                                                               // from the 1st 16th of beat 1
        &[".xx. xx.x x.xx .xx."],                                                                               // from the 2nd
        &["..xx .xx. xx.x x.xx"],                                                                               // the 3rd
        &["...x x.xx .xx. xx.x"],                                                                               // the 4th
        &["xx.x x.xx .xx. xx.x", ".xx. xx.x x.xx .xx.", "..xx .xx. xx.x x.xx", "...x x.xx .xx. xx.x"],            // a 16th later each bar
        &["xx.x x.xx .xx. xx.x", "x.xx .xx. xx.x x.xx", ".xx. xx.x x.xx .xx."],                                  // never starting again: three bars round
        &["xx.x x.xx .xx. xx.x", ONE, ".xx. xx.x x.xx .xx.", ONE, "..xx .xx. xx.x x.xx", ONE, "...x x.xx .xx. xx.x", ONE],   // and land on 1
        &["xx.x x.xx .... ....", ".... .... xx.x x.xx", ".xx. xx.x .... ....", ".... .... .xx. xx.x"],            // half a bar of it, half silent
    ],
    // 3: the other 16th cells
    [
        &["xxx. xxx. xxx. xxx.", "xx.x xx.x xx.x xx.x", "x.xx x.xx x.xx x.xx", ".xxx .xxx .xxx .xxx"],            // three and a miss, the miss moving
        &[".x.. .x.. .x.. .x..", "..x. ..x. ..x. ..x.", "...x ...x ...x ...x"],                                  // one 16th of the beat: 2nd, 3rd, 4th
        &["xx.. xx.. xx.. xx..", ".xx. .xx. .xx. .xx.", "..xx ..xx ..xx ..xx"],                                  // two together, moving
        &["xx.x .xx. x.xx .x.x", "x.x. xx.x .xx. x.xx", ".x.x x.x. xx.x .xx.", "x.xx .x.x x.x. xx.x", ".xx. x.xx .x.x x.x."],   // xx.x. (a five) running: five bars round
        &["xx.x x..x x.xx ..xx"],                                                                               // xx.xx.. (a seven) from 1
        &["x..x ..x. x..x ..x.", "x..x ..x. ..x. x...", ".x.. x..x .x.. x..x"],                                  // the tresillo, the son clave, the tresillo a 16th late
        &["xxxx x.xx xxx. xxxx", "x.xx xxx. xxxx x.xx", "xxx. xxxx x.xx xxx."],                                  // five and a breath, running: three bars round
        &["xxxx xxxx xxxx .xxx", "xxxx .xxx xxxx xxxx"],                                                         // full lines but for beat 4, beat 2
    ],
    // 4: 8th note triplets
    [
        &["xxx xxx xxx xxx"],
        &["xx. xx. xx. xx.", ".xx .xx .xx .xx", "x.x x.x x.x x.x"],                                              // two and a miss, the miss moving
        &[".x. .x. .x. .x.", "..x ..x ..x ..x"],                                                                 // only the 2nd, only the 3rd
        &["x.x .x. x.x .x.", ".x. x.x .x. x.x"],                                                                 // quarter note triplets, and the ones between
        &["x.. .x. ..x ...", ".x. ..x ... x..", "..x ... x.. .x.", "... x.. .x. ..x"],                            // half note triplets, a triplet later each bar
        &["xxx .xx x.x xx.", "xx. .xx ..x x.."],                                                                 // in fours: three and a miss, two and two
        &["x.. ..x ... .x.", "... x.. ..x ...", ".x. ... x.. ..x", "... .x. ... x..", "..x ... .x. ..."],          // every five triplets, running: five bars round
        &["xxx x.. ... ...", "... ... .xx x..", ".xx xxx x.. ...", "... .xx xxx xx."],                            // short lines
    ],
    // 5: 16th note triplets
    [
        &["xxxxxx x x x", "x xxxxxx x x", "x x xxxxxx x", "x x x xxxxxx"],                                       // a beat of six, moving
        &["x..xxx x..xxx x..xxx x..xxx", "xxxx.. xxxx.. xxxx.. xxxx.."],                                         // an 8th and three, three and an 8th
        &["xx.xx. xx.xx. xx.xx. xx.xx.", ".xx.xx .xx.xx .xx.xx .xx.xx", "x.xx.x x.xx.x x.xx.x x.xx.x"],          // two and a miss, the miss moving
        &["xxx.xx x.xxx. xxx.xx x.xxx.", ".xxx.x xx.xxx .xxx.x xx.xxx"],                                         // in fours: three and a miss
        &["xxxx.x xxx.xx xx.xxx x.xxxx"],                                                                       // in fives: four and a miss
        &[". . . xxxxxx", ONE, ". . xxxxxx xxxxxx", ONE],                                                        // runs into 1
        &["...xxx x ...xxx x", "x ...xxx x ...xxx"],                                                             // from the and onto the beat
        &["xxxxxx xxxxxx x .", "x . xxxxxx xxxxxx", "xxxxxx xxxxxx xxxxxx xxxxxx", ONE],
    ],
    // 6: changing from one division to another
    [
        &["x x x x", "x.x. x.x. x.x. x.x.", "xxx xxx xxx xxx", ALL16, "xxx xxx xxx xxx", "x.x. x.x. x.x. x.x."],     // 1 2 3 4 3 2 to the beat, a bar each
        &["x xx xxx xxxx", "xxxx xxx xx x"],                                                                     // the same in one bar, and back
        &["xxxx xxx xxxx xxx", "xxx xxxx xxx xxxx"],
        &["xxx xxxx xxxxxx x", "x xxxxxx xxxx xxx"],
        &["xxxxx x x x", "x x xxxxx x", "xxxxx xxxxx xxxxx xxxxx"],                                              // fives
        &["xxxx xxxxx xxxxxx x", "x xxxx xxxxx xxxxxx"],                                                         // 4 5 6
        &["xxxxxxx x x x", "x x xxxxxxx x"],                                                                     // sevens
        &["xxx xxx xxxx xxxx", "xxxx xxxx xxx xxx"],
    ],
    // 7: lines, two bars each (the last: four)
    [
        &[".xxx x..x .x.. ....", "..xx .x.. x... ...."],
        &["..x. .xxx x..x ..x.", ".... x.xx .x.. x..."],
        &[".... ..xx xxxx ..x.", "...x .xx. x... ...."],
        &[".xxx xxxx xxxx xxxx", "xxxx xxx. .x.. ...."],
        &["x.x. xxx x..x ....", ".xxx xxx xxxx x..."],
        &["x... .... ..xx xxxx", "x... ..x. .... ...."],
        &["xx.x .... .xx. x...", "..xx .x.. ...x x.x."],                                                         // one motif every nine 16ths
        &[".xxx x..x ..x. ....", "..xx xxxx x... ....", "xxx xxx x..x ..x.", ".... .... ...x x..."],
    ],
    // 8: silence to count through
    [
        &[ONE, REST],
        &[ONE, REST, REST, REST],
        &[".... .... .... ...x", REST],                                                                          // the last 16th
        &[".x.. .... .... ....", REST],                                                                          // the 2nd
        &[".... .... .... ..x.", REST, "..x. .... .... ....", REST],                                              // the and of 4, the and of 1
        &[ALL16, ONE, REST, ".... .... .... ...x"],
        &[ONE, "..x. .... .... ....", ".... x... .... ....", ".... ..x. .... ....", ".... .... x... ....", ".... .... ..x. ....", ".... .... .... x...", ".... .... .... ..x."],   // an 8th later each bar
        &[ONE, "...x .... .... ....", ".... ..x. .... ....", ".... .... .x.. ....", ".... .... .... x...", ".... .... .... ...x"],   // a dotted 8th later
    ],
];

/// A bar's beats: (how many it is divided into, which of them are hit).
pub(super) fn beats(bar: &str) -> Vec<Vec<bool>> { bar.split(' ').map(|b| b.chars().map(|c| c == 'x').collect()).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_beats_each_and_bars_enough() {
        for (p, page) in SET.iter().enumerate() {
            let mut bars: Vec<&str> = vec![];
            for (c, chain) in page.iter().enumerate() {
                assert!((1..=16).contains(&chain.len()), "page {} chain {}", p + 1, c + 1);
                for b in *chain {
                    assert_eq!(b.split(' ').count(), 4, "{b}");
                    assert!(b.split(' ').all(|w| (1..=7).contains(&w.len()) && w.chars().all(|x| x == 'x' || x == '.')), "{b}");
                    if !bars.contains(b) { bars.push(b); }
                }
            }
            assert!(bars.len() <= 24, "page {}: {} bars", p + 1, bars.len());
        }
    }
    /// The running ones really run: a cell goes on over the barline, and comes out even at the chain's end.
    #[test]
    fn the_cells_run_on() {
        let flat = |p: usize, c: usize| -> Vec<bool> { SET[p - 1][c - 1].iter().flat_map(|b| beats(b)).flatten().collect() };
        let cell = |v: &[bool], s: &str, from: usize| { let c: Vec<char> = s.chars().collect(); for (i, x) in v.iter().enumerate() { assert_eq!(*x, i >= from && c[(i - from) % c.len()] == 'x', "{s} at {i}"); } };
        for (p, c, n) in [(1, 5, 3), (2, 6, 3), (3, 4, 5), (3, 7, 6), (4, 7, 5)] { assert!(flat(p, c).len().is_multiple_of(n), "page {p} chain {c} comes out even"); }
        cell(&flat(2, 6), "xx.", 0);
        for k in 0..4 { cell(&flat(2, k + 1), "xx.", k); }
        for (c, s) in [(4, "xx.x."), (7, "xxxxx.")] { cell(&flat(3, c), s, 0); }
        cell(&flat(1, 3)[..48], "x....", 0);
        cell(&flat(1, 5), "x..", 0);
        cell(&flat(4, 7), "x....", 0);
        cell(&flat(4, 6)[..12], "xxx.", 0);
        cell(&flat(4, 6)[12..], "xx..", 0);
        cell(&flat(5, 4)[..24], "xxx.", 0);
        cell(&flat(5, 4)[24..], "xxx.", 1);
        let five: Vec<bool> = flat(5, 5); cell(&five[..20], "xxxx.", 0);
        for k in 0..4 { let v = flat(4, 5); for (i, x) in v[k * 12..k * 12 + 12].iter().enumerate() { assert_eq!(*x, i >= k && (i - k).is_multiple_of(4) && i < k + 12, "{k} {i}"); } }
    }
}
