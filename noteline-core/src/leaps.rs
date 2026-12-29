//! LEAPS WAIT (2026-12-23, Guillaume: a key delay cleverer than the EWI's own, "not with learning"). Fingers never land all
//! at once, so between two notes a wind controller plays the ones half way for a few ms. Its own key delay holds every note
//! back alike; this one goes by a fixed rule: a step (up to a tone) from the note that sounds plays at once, and so does a
//! note after silence; a leap (`LEAP` or more) waits, and plays when it is still there. On the cello suites with simulated
//! valve fingers (3 ms apart) 8 ms leaves 3 far-off notes in a hundred changes where there were 40, half the notes not late
//! at all; holding every note 4 ms, the same on average, leaves 9.
//!
//! STEPS WAIT (the same day) is a wait of their own for the steps, usually shorter: with 4 ms there, 10 half-way notes of any kind are
//! left in a hundred where 28 were; a note after silence never waits.
//!
//! WHILE MOVING (the same day, from his own playing: half the changes clean, the others through one to four half-way notes, settled
//! after 20–35 ms): a note that comes while another waits, or this soon after the one before it, says the fingers are still on
//! their way, so it waits this long at least; a clean change only its own wait. `--example waits_replay` tries values on a recording.
//!
//! For one note at a time. It runs on the audio thread, between what the instrument sent and what plays it (`RigIn::take_block`):
//! no allocation. Times are seconds on the audio's own clock.

/// From this many semitones on it is a leap.
pub const LEAP: u8 = 3;
/// A note-off with no note after it yet waits this long (s): an instrument may let the old note go just before the new one.
const GRACE: f64 = 0.002;

/// How long a slurred note waits (s).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Waits { pub step: f64, pub leap: f64, /** at least this while the fingers are still moving */ pub moving: f64 }
impl Waits {
    fn any(self) -> bool { self.step > 0.0 || self.leap > 0.0 || self.moving > 0.0 }
    /// A note this many semitones from the one that sounds, the fingers still moving or not; None: at once.
    fn of(self, semitones: u8, moving: bool) -> Option<f64> {
        let w = if semitones >= LEAP { self.leap } else { self.step };
        Some(if moving { w.max(self.moving) } else { w }).filter(|w| *w > 0.0)
    }
    /// The longest a change may take before something plays.
    fn most(self) -> f64 { 2.0 * self.step.max(self.leap).max(self.moving) }
}

#[derive(Clone, Copy)]
struct Held { note: u8, vel: u8, due: f64 }

#[derive(Default)]
pub struct Leaps {
    /// where the audio is (s): the start of the block being filled
    pub clock: f64,
    /// the notes sent and not let go, a bit each
    on: u128,
    /// the newest of them; its note-off came and is kept back, until then (None: until the note that waits is played)
    heard: Option<u8>,
    up: Option<Option<f64>>,
    /// the leap that waits, and when the first one of this change came
    held: Option<Held>,
    from: Option<f64>,
    /// when the last note came
    last: f64,
}

impl Leaps {
    /// A message `m` that came at `t`, with the waits `wait` in seconds (all 0: all goes straight through); `out` gets (when, what),
    /// in order. At most four messages.
    pub fn hear(&mut self, t: f64, m: [u8; 3], wait: Waits, out: &mut impl FnMut(f64, [u8; 3])) {
        self.until(if wait.any() { t } else { f64::INFINITY }, t, out);
        let (kind, n) = (m[0] & 0xF0, m[1] & 127);
        match kind {
            0x90 if m[2] > 0 => {
                let moving = self.from.is_some() || t - self.last < wait.moving;
                self.last = t;
                let Some(was) = self.heard.filter(|_| wait.any()) else { return self.strike(t, m, out) };
                if n == was {
                    // back on the note that sounds: it never stopped; let go and struck again: so it is
                    let half_way = self.from.is_some();
                    self.held = None;
                    self.from = None;
                    if half_way { self.up = None; } else { self.let_go(t, out); self.strike(t, m, out); }
                } else if let Some(w) = wait.of(n.abs_diff(was), moving) {
                    let from = *self.from.get_or_insert(t);
                    self.held = Some(Held { note: n, vel: m[2], due: (t + w).min(from + wait.most()).max(t) });
                    if self.up.is_some() { self.up = Some(None); }
                } else { self.over(t, m, out); }
            }
            0x80 | 0x90 => {
                if self.held.is_some_and(|h| h.note == n) {
                    // half way, and gone again
                    self.held = None;
                    if self.up.is_some() { self.up = Some(Some(t + GRACE)); } else { self.from = None; }
                    // (struck before too, and sounding under the newest one: no other note-off comes for it)
                    if self.on >> n & 1 == 1 { self.on &= !(1 << n); out(t, m); }
                } else if self.heard == Some(n) && wait.any() {
                    self.up = Some(self.held.is_none().then_some(t + GRACE));
                } else if !wait.any() || self.on >> n & 1 == 1 {
                    self.on &= !(1 << n);
                    if self.heard == Some(n) { self.heard = None; }
                    out(t, m);
                }
            }
            0xA0 if wait.any() && self.on >> n & 1 == 0 => {}
            _ => out(t, m),
        }
    }
    /// What was kept back until `end`, for a block that ends there.
    pub fn run(&mut self, end: f64, wait: Waits, out: &mut impl FnMut(f64, [u8; 3])) {
        self.until(if wait.any() { end } else { f64::INFINITY }, self.clock, out);
    }
    /// What is due before `end`; what is kept back with no time of its own goes at `now`.
    fn until(&mut self, end: f64, now: f64, out: &mut impl FnMut(f64, [u8; 3])) {
        let at = |due: f64| if end.is_finite() { due } else { now.min(due) };
        if let Some(h) = self.held.filter(|h| h.due < end) { self.over(at(h.due), [0x90, h.note, h.vel], out); }
        if let Some(due) = self.up.flatten().filter(|d| *d < end) { self.let_go(at(due), out); }
    }
    /// A new note over the one that sounds: slurred, the old one's note-off after it if it came already.
    fn over(&mut self, t: f64, m: [u8; 3], out: &mut impl FnMut(f64, [u8; 3])) {
        let old = self.heard.filter(|_| self.up.is_some());
        self.strike(t, m, out);
        if let Some(o) = old.filter(|o| *o != m[1]) { self.on &= !(1 << o); out(t, [0x80, o, 0]); }
    }
    fn strike(&mut self, t: f64, m: [u8; 3], out: &mut impl FnMut(f64, [u8; 3])) {
        (self.heard, self.up, self.held, self.from) = (Some(m[1] & 127), None, None, None);
        self.on |= 1 << (m[1] & 127);
        out(t, m);
    }
    /// The note that sounds goes, if its note-off was kept back.
    fn let_go(&mut self, t: f64, out: &mut impl FnMut(f64, [u8; 3])) {
        if self.up.take().is_none() { return; }
        if let Some(n) = self.heard.take() { self.on &= !(1 << n); out(t, [0x80, n, 0]); }
        self.from = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: Waits = Waits { step: 0.0, leap: 0.008, moving: 0.0 };
    const BOTH: Waits = Waits { step: 0.004, leap: 0.008, moving: 0.0 };
    const MOVING: Waits = Waits { step: 0.004, leap: 0.008, moving: 0.02 };
    const OFF: Waits = Waits { step: 0.0, leap: 0.0, moving: 0.0 };
    /// (ms, note, on) as it came → (ms, note, on) as it plays.
    fn play(evs: &[(f64, u8, bool)], wait: Waits) -> Vec<(f64, u8, bool)> {
        let (mut l, mut got) = (Leaps::default(), vec![]);
        let mut out = |t: f64, m: [u8; 3]| got.push(((t * 1e4).round() / 10.0, m[1], m[0] & 0xF0 == 0x90 && m[2] > 0));
        for (t, n, on) in evs { l.hear(t / 1000.0, [if *on { 0x90 } else { 0x80 }, *n, 100], wait, &mut out); }
        l.run(10.0, wait, &mut out);
        got
    }
    #[test]
    fn a_step_and_a_first_note_at_once_a_leap_when_it_stays() {
        assert_eq!(play(&[(0.0, 60, true), (100.0, 62, true), (100.0, 60, false)], W), [(0.0, 60, true), (100.0, 62, true), (100.0, 60, false)]);
        // (either order of the two)
        for evs in [[(0.0, 60, true), (100.0, 67, true), (100.5, 60, false)], [(0.0, 60, true), (100.0, 60, false), (100.0, 67, true)]] {
            assert_eq!(play(&evs, W), [(0.0, 60, true), (108.0, 67, true), (108.0, 60, false)]);
        }
        // let go for good, then a leap: tongued, at once
        assert_eq!(play(&[(0.0, 60, true), (50.0, 60, false), (100.0, 72, true)], W), [(0.0, 60, true), (52.0, 60, false), (100.0, 72, true)]);
        // the same note tongued fast is struck again
        assert_eq!(play(&[(0.0, 60, true), (50.0, 60, false), (51.0, 60, true)], W), [(0.0, 60, true), (51.0, 60, false), (51.0, 60, true)]);
    }
    #[test]
    fn notes_half_way_are_never_heard() {
        // C to A by way of G and E, on before off and off before on
        let on_first = [(0.0, 60, true), (100.0, 55, true), (100.0, 60, false), (103.0, 52, true), (103.0, 55, false), (105.0, 57, true), (105.0, 52, false)];
        let off_first = [(0.0, 60, true), (100.0, 60, false), (100.0, 55, true), (103.0, 55, false), (103.0, 52, true), (105.0, 52, false), (105.0, 57, true)];
        for evs in [on_first, off_first] { assert_eq!(play(&evs, W), [(0.0, 60, true), (113.0, 57, true), (113.0, 60, false)]); }
        // to a step by way of a leap: the step the moment it comes
        assert_eq!(play(&[(0.0, 60, true), (100.0, 72, true), (100.0, 60, false), (104.0, 62, true), (104.0, 72, false)], W), [(0.0, 60, true), (104.0, 62, true), (104.0, 60, false)]);
        // a finger slips and comes back: the note goes on
        assert_eq!(play(&[(0.0, 60, true), (100.0, 65, true), (100.0, 60, false), (104.0, 60, true), (104.0, 65, false)], W), [(0.0, 60, true)]);
        // fingers that never settle: no longer than twice the wait
        let mut evs = vec![(0.0, 60, true)];
        for k in 0..20 { evs.push((100.0 + k as f64 * 5.0, if k % 2 == 0 { 70 } else { 80 }, true)); }
        let got = play(&evs, W);
        assert!(got[1].0 <= 116.0, "{got:?}");
    }
    #[test]
    fn steps_have_a_wait_of_their_own() {
        let slur = |a: u8, b: u8, t: f64| [(t, b, true), (t, a, false)];
        let line = |s: &[[(f64, u8, bool); 2]]| [vec![(0.0, 60, true)], s.concat()].concat();
        assert_eq!(play(&line(&[slur(60, 62, 100.0), slur(62, 69, 200.0)]), BOTH), [(0.0, 60, true), (104.0, 62, true), (104.0, 60, false), (208.0, 69, true), (208.0, 62, false)]);
        // B to C by way of A (steps all): the C alone; to a step by way of a leap: the step's wait from when it came
        assert_eq!(play(&line(&[slur(60, 58, 100.0), slur(58, 61, 102.0)]), BOTH), [(0.0, 60, true), (106.0, 61, true), (106.0, 60, false)]);
        assert_eq!(play(&line(&[slur(60, 72, 100.0), slur(72, 62, 104.0)]), BOTH), [(0.0, 60, true), (108.0, 62, true), (108.0, 60, false)]);
        // after silence at once, and a trill at 20 notes a second keeps every note
        assert_eq!(play(&[(0.0, 60, true), (50.0, 60, false), (100.0, 62, true)], BOTH)[2], (100.0, 62, true));
        let trill: Vec<_> = (1..20).map(|k| slur(if k % 2 == 1 { 60 } else { 62 }, if k % 2 == 1 { 62 } else { 60 }, k as f64 * 50.0)).collect();
        assert_eq!(play(&line(&trill), BOTH).iter().filter(|e| e.2).count(), 20);
        // for the steps alone: leaps at once
        assert_eq!(play(&line(&[slur(60, 72, 100.0), slur(72, 71, 200.0)]), Waits { step: 0.004, ..OFF })[1..], [(100.0, 72, true), (100.0, 60, false), (204.0, 71, true), (204.0, 72, false)]);
    }
    #[test]
    fn fingers_still_moving_wait_longer_a_clean_change_does_not() {
        let slur = |a: u8, b: u8, t: f64| [(t, b, true), (t, a, false)];
        let line = |s: &[[(f64, u8, bool); 2]]| [vec![(0.0, 60, true)], s.concat()].concat();
        // clean ones: their own wait
        assert_eq!(play(&line(&[slur(60, 62, 100.0), slur(62, 69, 200.0)]), MOVING), play(&line(&[slur(60, 62, 100.0), slur(62, 69, 200.0)]), BOTH));
        // by way of two others, 6 and 12 ms long: the second would have been heard
        let through = line(&[slur(60, 72, 100.0), slur(72, 71, 106.0), slur(71, 64, 118.0)]);
        assert_eq!(play(&through, BOTH).iter().filter(|e| e.2).map(|e| e.1).collect::<Vec<_>>(), [60, 71, 64]);
        assert_eq!(play(&through, MOVING), [(0.0, 60, true), (138.0, 64, true), (138.0, 60, false)]);
        // one that was heard, and the next right after it: still the same change
        let late = line(&[slur(60, 72, 100.0), slur(72, 71, 110.0), slur(71, 64, 125.0)]);
        assert_eq!(play(&late, MOVING).iter().filter(|e| e.2).map(|e| (e.0, e.1)).collect::<Vec<_>>(), [(0.0, 60), (108.0, 72), (145.0, 64)]);
        // never more than twice the longest
        let restless: Vec<_> = (0..20).map(|k| slur(60 + k, 61 + k, 100.0 + k as f64 * 5.0)).collect();
        assert!(play(&line(&restless), MOVING)[1].0 <= 140.0);
        // a trill at 20 notes a second keeps every note
        let trill: Vec<_> = (1..20).map(|k| slur(if k % 2 == 1 { 60 } else { 62 }, if k % 2 == 1 { 62 } else { 60 }, k as f64 * 50.0)).collect();
        assert_eq!(play(&line(&trill), MOVING).iter().filter(|e| e.2).count(), 20);
    }
    #[test]
    fn off_it_changes_nothing_and_switched_off_it_lets_all_go() {
        let evs = [(0.0, 60, true), (100.0, 72, true), (100.0, 60, false), (101.0, 60, false), (110.0, 72, false)];
        assert_eq!(play(&evs, OFF), evs);
        let (mut l, mut got) = (Leaps::default(), vec![]);
        l.hear(0.0, [0x90, 60, 100], W, &mut |_, m| got.push(m));
        l.hear(0.1, [0x90, 72, 90], W, &mut |_, m| got.push(m));
        l.hear(0.1, [0x80, 60, 0], W, &mut |_, m| got.push(m));
        assert_eq!(got.len(), 1);
        l.clock = 0.102;
        l.run(0.103, OFF, &mut |_, m| got.push(m));
        assert_eq!(got[1..], [[0x90, 72, 90], [0x80, 60, 0]]);
    }
    /// Anything at all, the wait changed too: in order, every note let go in the end, none let go that wasn't struck, the one left is the last.
    #[test]
    fn nothing_hangs() {
        let mut x = 7u32;
        let mut r = |n: u32| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x % n };
        for _ in 0..3000 {
            let (mut l, mut got, mut t, mut down) = (Leaps::default(), vec![], 0.0, None::<u8>);
            let mut wait = W;
            for _ in 0..40 {
                t += [0.0, 0.0005, 0.003, 0.02, 0.1][r(5) as usize];
                if r(12) == 0 { wait = [OFF, BOTH, W, Waits { step: 0.02, ..OFF }, MOVING, Waits { moving: 0.02, ..OFF }][r(6) as usize]; }
                let n = 55 + r(20) as u8;
                let mut out = |t: f64, m: [u8; 3]| got.push((t, m));
                match (down, r(5)) {
                    (Some(d), 0) => { l.hear(t, [0x80, d, 0], wait, &mut out); down = None; }
                    (Some(d), k) if n != d => {
                        let (a, b) = ([0x90, n, 100], [0x80, d, 0]);
                        for m in if k % 2 == 0 { [a, b] } else { [b, a] } { l.hear(t, m, wait, &mut out); }
                        down = Some(n);
                    }
                    (None, _) => { l.hear(t, [0x90, n, 100], wait, &mut out); down = Some(n); }
                    _ => { l.clock = t; l.run(t + 0.0027, wait, &mut out); t += 0.0027; }
                }
            }
            l.clock = t;
            l.run(t + 1.0, wait, &mut |t, m| got.push((t, m)));
            let mut on = std::collections::BTreeSet::new();
            let mut at = 0.0;
            for (t, m) in &got {
                assert!(*t >= at - 1e-9, "in order: {got:?}");
                at = *t;
                if m[0] == 0x90 { assert!(on.insert(m[1]), "{got:?}"); } else { assert!(on.remove(&m[1]), "{got:?}"); }
            }
            assert_eq!(on.into_iter().collect::<Vec<_>>(), down.into_iter().collect::<Vec<_>>());
        }
    }
    /// A key held on the instrument while a phrase goes round has its note struck twice: the second one waits and is gone again
    /// (half way), and that note-off is the only one the first will get (2026-12-28: it hung).
    #[test]
    fn a_note_that_sounds_and_waits_again_is_let_go_with_it() {
        let evs = [(0.0, 76, true), (100.0, 61, true), (200.0, 76, true), (203.0, 76, false), (300.0, 61, false)];
        assert_eq!(play(&evs, W), [(0.0, 76, true), (108.0, 61, true), (203.0, 76, false), (302.0, 61, false)]);
    }
    /// Several keys at a time, struck again while down, the waits changed: once every key is up nothing sounds.
    #[test]
    fn nothing_hangs_with_several_keys_down() {
        let mut x = 11u32;
        let mut r = |n: u32| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x % n };
        for round in 0..5000 {
            let (mut l, mut got, mut came, mut t) = (Leaps::default(), vec![], vec![], 0.0);
            let mut wait = [W, BOTH, MOVING][r(3) as usize];
            for k in 0..60 {
                t += [0.0, 0.0005, 0.003, 0.02, 0.1][r(5) as usize];
                if r(15) == 0 { wait = [OFF, BOTH, W, MOVING][r(4) as usize]; }
                // (the end: every key up)
                let m = if k >= 52 { [0x80, 60 + 3 * (k - 52), 0] } else { [if r(2) == 0 { 0x90 } else { 0x80 }, 60 + 3 * r(8) as u8, 100] };
                came.push((t, m));
                l.hear(t, m, wait, &mut |t, m| got.push((t, m)));
                if r(4) == 0 { l.clock = t; l.run(t + 0.0027, wait, &mut |t, m| got.push((t, m))); t += 0.0027; }
            }
            l.clock = t;
            l.run(t + 1.0, wait, &mut |t, m| got.push((t, m)));
            let (mut on, mut at) = (std::collections::BTreeSet::new(), 0.0);
            for (t, m) in &got {
                assert!(*t >= at - 1e-9, "in order: {got:?}");
                at = *t;
                if m[0] == 0x90 { on.insert(m[1]); } else { on.remove(&m[1]); }
            }
            assert!(on.is_empty(), "round {round}: {on:?} left on\n{came:?}\n{got:?}");
        }
    }
}
