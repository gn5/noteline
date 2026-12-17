//! Bug hunt: score marks on the sequence and how the song is routed through them.
use noteline_core::model::*;
use noteline_core::player::{PlayMode, Player};

/// `n` slots, each its own pattern with one note 60 + slot on row 0; marks as "slot tokens…".
fn song(n: usize, marks: &[&str]) -> Song {
    let seq: Vec<String> = (0..n).map(|i| i.to_string()).collect();
    let mut s = format!("tracker 1\ntk 63000\nbpm 120\nloop -\nseq {}\ntrack 0 0 0\n", seq.join(" "));
    for m in marks { s += &format!("mark {m}\n"); }
    for i in 0..n { s += &format!("pattern\nvoice\nrows 0 4 8 12\nnote 0 {} 80 25 0\n", 60 + i); }
    Song::from_text(&s).unwrap()
}

/// The slots the player plays bar by bar (`bars` of them), from a start already made at `t0`.
fn player_slots(p: &mut Player, s: &Song, t0: f64, bars: usize) -> Vec<usize> {
    let bar = s.step_dur() * 16.0;
    let mut out = vec![];
    for i in 0..bars { let t = t0 + i as f64 * bar + bar / 2.0; p.schedule(s, t); out.push(p.now_playing(t).unwrap().slot); }
    out
}

// ---------------------------------------------------------------------------------------------------------------------
// 1. ×3 with a :‖ on the 2nd ending: |: 0 [1. 1 :‖] [2. 2 :‖] [3. 3]
#[test]
fn x3_repeat_second_ending_goes_back_to_the_start() {
    let s = song(4, &["0 |:", "1 e1 :|3", "2 e2 :|3", "3 e3"]);
    assert_eq!(s.route(), vec![0, 1, 0, 2, 0, 3], "the 2nd ending's :‖ goes back to ‖:, not to itself");
}

// 2. An ending that is not the :‖'s own bar ("first time only" inside the repeat): the route never ends.
#[test]
fn ending_inside_a_repeat_body_never_ends() {
    let s = song(4, &["0 |:", "1 e1", "2 :|2"]);
    assert!(s.route_len() < 20, "route_len = {} (ROUTE_MAX)", s.route_len());
}

#[test]
fn two_endings_then_more_body_never_ends() {
    let s = song(5, &["0 |:", "1 e1", "2 e2", "3 :|2"]);
    assert!(s.route_len() < 20, "route_len = {} (ROUTE_MAX)", s.route_len());
}

// 3. A host's bar with marks AND a loop range: place_for_bar plays the slots before the range straight, the player follows
// the marks there.
#[test]
fn host_bar_with_loop_range_and_marks_agrees_with_playback() {
    let mut s = song(5, &["0 :|2"]);
    s.loop_range = Some((2, 3));
    let mut p = Player::new();
    p.start_at(&s, 0, 0.0, 0.0);
    let played = player_slots(&mut p, &s, 0.0, 7);
    let want: Vec<usize> = (0..7).map(|b| p.slot_for_bar(&s, b)).collect();
    assert_eq!(played, want);
}

// 4. A pre-roll that walks back into a slot with a :‖ (or a D.C.) is played as the song's repeat: it goes back instead of
// on to the slot the play started from.
#[test]
fn pre_roll_through_a_repeat_end_reaches_the_start_slot() {
    let s = song(4, &["1 :|2"]);
    let mut p = Player::new();
    p.start(&s, 2, 0, PlayMode::BeforeBar, 4, 0.0);   // one bar of pre-roll: slot 1, then 2
    let got = player_slots(&mut p, &s, 0.05, 3);
    assert_eq!(got, vec![1, 2, 3], "pre-roll on slot 1, then the start slot 2");
}

#[test]
fn pre_roll_through_a_dc_reaches_the_start_slot() {
    let s = song(4, &["1 dc"]);
    let mut p = Player::new();
    p.start(&s, 2, 0, PlayMode::BeforeBar, 4, 0.0);
    let got = player_slots(&mut p, &s, 0.05, 3);
    assert_eq!(got, vec![1, 2, 3]);
}

// 5. Player vs route vs host bars, many random mark sets.
fn rnd(x: &mut u64) -> u64 { *x ^= *x << 13; *x ^= *x >> 7; *x ^= *x << 17; *x }
const TOK: [&str; 16] = ["|:", ":|2", ":|3", ":|4", "e1", "e2", "e3", "segno", "coda", "tocoda", "fine", "dc", "dc-fine", "dc-coda", "ds", "ds-coda"];
fn random_song(seed: u64) -> Song {
    let mut x = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    let n = 2 + (rnd(&mut x) % 6) as usize;
    let mut marks = vec![];
    for _ in 0..(rnd(&mut x) % 5) {
        let slot = rnd(&mut x) as usize % n;
        marks.push(format!("{slot} {}", TOK[rnd(&mut x) as usize % TOK.len()]));
    }
    let refs: Vec<&str> = marks.iter().map(|m| m.as_str()).collect();
    song(n, &refs)
}

#[test]
fn fuzz_player_follows_route_at() {
    let mut bad = vec![];
    for seed in 0..400 {
        let s = random_song(seed);
        let len = s.route_len();
        if len >= 200 || len == 0 || s.mark(0).ending != 0 { continue; }
        let n = (len * 2 + 3).min(60);
        let mut p = Player::new();
        p.start_at(&s, 0, 0.0, 0.0);
        let got = player_slots(&mut p, &s, 0.0, n);
        let want: Vec<usize> = (0..n as u64).map(|b| s.route_at(b).0).collect();
        if got != want { bad.push(format!("{:?}\n  player {got:?}\n  route  {want:?}", s.marks)); }
    }
    assert!(bad.is_empty(), "{} songs:\n{}", bad.len(), bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn fuzz_host_start_mid_song_follows_route_at() {
    let mut bad = vec![];
    for seed in 0..300 {
        let s = random_song(seed);
        let len = s.route_len();
        if len >= 200 || len == 0 || s.mark(0).ending != 0 { continue; }
        for b in 0..(len as u64 + 2) {
            let mut p = Player::new();
            let (slot, r) = p.place_for_bar(&s, b);
            p.set_start_route(r);
            p.start_at(&s, slot, 0.0, 0.0);
            let got = player_slots(&mut p, &s, 0.0, len + 2);
            let want: Vec<usize> = (0..len as u64 + 2).map(|k| s.route_at(b + k).0).collect();
            if got != want { bad.push(format!("{:?} from bar {b}\n  player {got:?}\n  route  {want:?}", s.marks)); break; }
        }
    }
    assert!(bad.is_empty(), "{} songs:\n{}", bad.len(), bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn fuzz_route_len_matches_route_and_text_round_trips() {
    let mut huge = vec![];
    for seed in 0..2000 {
        let s = random_song(seed);
        assert_eq!(s.route_len(), s.route().len(), "{:?}", s.marks);
        assert_eq!(Song::from_text(&s.to_text()).unwrap().marks, s.marks);
        if s.route_len() > 200 { huge.push(format!("{:?} → {}", s.marks, s.route_len())); }
    }
    assert!(huge.is_empty(), "{} songs route past 200 bars:\n{}", huge.len(), huge.iter().take(8).cloned().collect::<Vec<_>>().join("\n"));
}

// 6. The export plays as long as the route says: pitches = route
#[test]
fn fuzz_export_matches_route() {
    fn midi_pitches(b: &[u8]) -> Vec<u8> {
        let mut i = 14 + 8;
        let mut out = vec![];
        let mut status = 0u8;
        let vlq = |i: &mut usize| { let mut v = 0u32; loop { let x = b[*i]; *i += 1; v = (v << 7) | (x & 0x7f) as u32; if x & 0x80 == 0 { return v; } } };
        while i < b.len() {
            vlq(&mut i);
            if b[i] == 0xFF { i += 2; let n = vlq(&mut i); i += n as usize; continue; }
            if b[i] & 0x80 != 0 { status = b[i]; i += 1; }
            let n = if matches!(status & 0xF0, 0xC0 | 0xD0) { 1 } else { 2 };
            if status & 0xF0 == 0x90 && b[i + 1] > 0 { out.push(b[i]); }
            i += n;
        }
        out
    }
    let mut bad = vec![];
    for seed in 0..150 {
        let s = random_song(seed);
        if s.route_len() >= 60 || s.mark(0).ending != 0 { continue; }
        // one note a slot, 4 rows: the first row's note
        let got: Vec<usize> = midi_pitches(&noteline_core::library::export_midi(&s)).into_iter().map(|p| p as usize - 60).collect();
        if got != s.route() { bad.push(format!("{:?}\n  export {got:?}\n  route  {:?}", s.marks, s.route())); }
    }
    assert!(bad.is_empty(), "{} songs:\n{}", bad.len(), bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
}

/// Endings put only where a score would (a run of endings right after... nowhere): without any ending, does any song route
/// forever or diverge from the player?
#[test]
fn fuzz_no_endings_dense_marks() {
    let mut bad = vec![];
    for seed in 0..3000u64 {
        let mut x = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
        let n = 2 + (rnd(&mut x) % 7) as usize;
        let mut marks = vec![];
        for _ in 0..(rnd(&mut x) % 9) {
            let slot = rnd(&mut x) as usize % n;
            let t = TOK[rnd(&mut x) as usize % TOK.len()];
            if t.starts_with('e') { continue; }
            marks.push(format!("{slot} {t}"));
        }
        let refs: Vec<&str> = marks.iter().map(|m| m.as_str()).collect();
        let s = song(n, &refs);
        let len = s.route_len();
        if len > 200 { bad.push(format!("{marks:?} → {len}")); continue; }
        if seed % 10 != 0 { continue; }
        let k = (len * 2 + 3).min(60);
        let mut p = Player::new();
        p.start_at(&s, 0, 0.0, 0.0);
        let got = player_slots(&mut p, &s, 0.0, k);
        let want: Vec<usize> = (0..k as u64).map(|b| s.route_at(b).0).collect();
        if got != want { bad.push(format!("{marks:?}\n  player {got:?}\n  route  {want:?}")); }
    }
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.iter().take(8).cloned().collect::<Vec<_>>().join("\n"));
}

// 7. A one-bar repeat (‖: and :‖ on one slot) and a later :‖ with no ‖: of its own: that :‖ goes back to the one-bar
// repeat's ‖: (start is checked before the end on an earlier slot), and the shared pass counter makes it loop forever.
#[test]
fn one_bar_repeat_then_a_plain_repeat_end() {
    let s = song(4, &["0 |: :|2", "2 :|2"]);
    assert!(s.route_len() < 30, "route_len {}", s.route_len());
    assert_eq!(s.route(), vec![0, 0, 1, 2, 1, 2, 3], "slot 2's :‖ goes back to just after slot 0's :‖");
}

#[test]
fn one_bar_repeat_x3_then_x4() {
    let s = song(4, &["1 |: :|3", "2 :|4"]);
    assert!(s.route_len() < 30, "route_len {}", s.route_len());
    assert_eq!(s.route(), vec![0, 1, 1, 1, 2, 2, 2, 2, 3]);
}

// 8. A song starting with an ending: the route skips slot 0, the player (and the export) plays it.
#[test]
fn slot_0_an_ending_not_for_the_first_pass() {
    let s = song(3, &["0 e2"]);
    assert_eq!(s.first_slot(), 1);
    let mut p = Player::new();
    p.start_at(&s, s.first_slot(), 0.0, 0.0);              // as the export and Space from the top do
    let got = player_slots(&mut p, &s, 0.0, s.route_len());
    assert_eq!(got, s.route());
}

// 9. A mark on slot 4096 or later is written but refused on reading: the whole song fails to load.
#[test]
fn mark_past_slot_4095_makes_the_song_unloadable() {
    let mut s = song(1, &[]);
    s.insert_slots(1, &vec![0; 4100], false);
    s.mark_mut(4097).read("fine");
    let text = s.to_text();
    assert!(Song::from_text(&text).is_some(), "a song with 4101 slots and a mark on 4097 doesn't load");
}

// 10. What the endless route costs where it is read: a host's start on the audio thread (route_at = route_len + walk).
#[test]
fn endless_route_cost_on_host_start() {
    let s = song(4, &["0 |: :|2", "2 :|2"]);
    let p = Player::new();
    let t = std::time::Instant::now();
    let _ = p.place_for_bar(&s, 65535);
    let ms = t.elapsed().as_secs_f64() * 1e3;
    assert!(ms < 1.0, "place_for_bar took {ms:.2} ms");
}

// 11. After a D.C., a repeat with only a 1st-ending bracket (the 2nd time just goes on): the 1st ending is played.
#[test]
fn after_a_jump_a_lone_first_ending_is_skipped() {
    let s = song(4, &["0 |:", "1 e1 :|2", "3 dc"]);
    assert_eq!(s.route(), vec![0, 1, 0, 2, 3, 0, 2, 3]);
}
