//! Bug hunt 3: the sequence (SEQ list, sections, loops, locks, PLAY from modes).

use noteline_core::app::Area;
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::player::PlayMode;
use noteline_core::{App, Key, Mods};

fn seq_app(song: Song) -> App { let mut a = App::new(song); a.go_to(Area::Sequence); a }
fn act(a: &mut App, k: Key) { a.act_down(k, Mods::default(), false, 1.0); a.act_up(k); }

/// Copying a slot (D on the SEQ list) moves a lock below it one slot on, so it stays on its bar.
/// Undo takes the slot away again but leaves the lock moved: it now sits on another bar.
#[test]
fn undo_of_seq_copy_puts_the_lock_back_on_its_bar() {
    let mut a = seq_app(Song::showcase());
    let len = a.song.seq.len();
    a.player.lock_start = Some((3, key(0.0)));
    a.seq_cur = 0;
    act(&mut a, Key::D);                                    // a copy of slot 0 under it
    assert_eq!(a.song.seq.len(), len + 1);
    assert_eq!(a.player.lock_start, Some((4, key(0.0))), "the lock follows its bar");
    a.undo();
    assert_eq!(a.song.seq.len(), len);
    assert_eq!(a.player.lock_start, Some((3, key(0.0))), "after undo the lock should be back on slot 3, its bar");
}

/// The same through the pad's SEQUENCE cross (RB + B, ↓ copy below ×1, A).
#[test]
fn undo_of_sequence_cross_puts_the_lock_back_on_its_bar() {
    let mut a = seq_app(Song::showcase());
    a.player.lock_end = Some((2, key(4.0)));
    a.seq_cur = 0;
    a.pad_down(Button::RB, 1.0);
    a.pad_down(Button::B, 1.0);
    a.pad_down(Button::Down, 1.0); a.pad_up(Button::Down, 1.0);
    a.pad_up(Button::B, 1.0);                               // the held button's release does it
    a.pad_up(Button::RB, 1.0);
    assert_eq!(a.player.lock_end, Some((3, key(4.0))), "the cross copied a slot above the lock");
    a.undo();
    assert_eq!(a.player.lock_end, Some((2, key(4.0))), "after undo the lock should be back on slot 2");
}

/// Deleting a slot above a lock moves the lock up a slot; undo brings the slot back but not the lock.
#[test]
fn undo_of_slot_delete_puts_the_lock_back_on_its_bar() {
    let mut a = seq_app(Song::showcase());
    a.player.lock_start = Some((5, key(0.0)));
    a.seq_cur = 1;
    act(&mut a, Key::Backspace);
    assert_eq!(a.player.lock_start, Some((4, key(0.0))));
    a.undo();
    assert_eq!(a.player.lock_start, Some((5, key(0.0))), "after undo the lock should be back on slot 5, its bar");
}

/// Deleting one slot inside the loop range drops the whole loop (inserting one inside it widens it).
#[test]
fn deleting_a_slot_inside_the_loop_shrinks_it() {
    let mut s = Song::showcase();
    s.loop_range = Some((2, 5));
    let mut ins = s.clone();
    ins.insert_slots(3, &[0], true);
    assert_eq!(ins.loop_range, Some((2, 6)), "insert inside: the loop widens");
    s.remove_slots(3, 3);
    assert_eq!(s.loop_range, Some((2, 4)), "delete inside: the loop should shrink, not vanish");
}

/// Deleting the slots both locks are on clears them, but the PLAY from stays "locks" with no locks
/// (the rule: clearing both goes back to bar start).
#[test]
fn deleting_the_locked_slot_leaves_locks_mode_with_no_locks() {
    let mut a = seq_app(Song::showcase());
    a.seq_cur = 2;
    act(&mut a, Key::I);                                    // start lock on slot 2: PLAY from = locks
    assert_eq!(a.play_mode, PlayMode::Locks);
    act(&mut a, Key::Backspace);                            // slot 2 goes, its lock with it
    assert_eq!(a.player.lock_start, None);
    assert_eq!(a.play_mode, PlayMode::BarStart, "no locks left: back to bar start, as when I clears it");
}

/// Loading a song clears the locks but leaves PLAY from on "locks".
#[test]
fn loading_a_song_leaves_locks_mode_with_no_locks() {
    let mut a = seq_app(Song::showcase());
    act(&mut a, Key::I);
    assert_eq!(a.play_mode, PlayMode::Locks);
    a.load_song(Song::metal_demo(), 1.0);
    assert_eq!(a.player.lock_start, None);
    assert_eq!(a.play_mode, PlayMode::BarStart, "a new song has no locks: back to bar start");
}

/// A session whose lock points past the end of the sequence keeps it (only its time is checked).
#[test]
fn restored_lock_past_the_end_is_dropped() {
    let mut a = App::new(Song::metal_demo());               // one slot
    a.player.lock_start = Some((0, key(0.0)));
    let text = a.session_text();
    assert!(text.contains("locks 0 0 - -"), "{text}");
    let text = text.replace("locks 0 0 - -", "locks 9 0 - -");
    let mut b = App::new(Song::metal_demo());
    assert!(b.restore_session(&text, 1.0, &|_| None));
    assert!(b.player.lock_start.is_none_or(|l| l.0 < b.song.seq.len()), "lock on slot {:?} of a {}-slot sequence", b.player.lock_start, b.song.seq.len());
}

/// The slots playback goes through from `t0` for `secs`, each change once.
fn slots_played(a: &mut App, t0: f64, secs: f64) -> Vec<usize> {
    let mut out: Vec<usize> = vec![];
    let mut t = t0;
    while t < t0 + secs {
        a.update(t);
        if let Some(e) = a.player.now_playing(t) { if !e.pre && out.last() != Some(&e.slot) { out.push(e.slot); } }
        let _ = a.player.drain(t + 0.1);
        t += 0.01;
    }
    out
}

/// loop seq plays the SEQ loop round and round, from its start when the cursor is outside it, and from the
/// cursor's section when there is no loop.
#[test]
fn loop_seq_plays_the_loop_or_the_section() {
    let mut a = App::new(Song::showcase());
    a.follow = false;
    a.song.loop_range = Some((2, 3));
    a.play_mode = PlayMode::LoopSeq;
    a.seq_cur = 0;
    a.toggle_play(1.0);
    let bar = a.song.bar_dur();
    let s = slots_played(&mut a, 1.0, bar * 5.0);
    assert_eq!(&s[..4], &[2, 3, 2, 3], "{s:?}");
    a.toggle_play(50.0);
    a.song.loop_range = None;
    a.seq_cur = 2;                                          // section 1 = slots 1..=2
    a.toggle_play(60.0);
    let s = slots_played(&mut a, 60.0, bar * 4.0);
    assert_eq!(&s[..4], &[2, 1, 2, 1], "{s:?}");
}

/// A slot added above the SEQ loop while loop seq plays: the song's loop moves down with its slots, but playback
/// keeps looping the old slot numbers (the copy taken at Space), so it now plays the new slot and drops the loop's last.
#[test]
fn loop_seq_follows_the_loop_when_a_slot_is_added_above_while_playing() {
    let mut a = seq_app(Song::showcase());
    a.follow = false;
    a.song.loop_range = Some((3, 4));
    a.play_mode = PlayMode::LoopSeq;
    a.seq_cur = 0;
    a.toggle_play(1.0);
    let bar = a.song.bar_dur();
    let s = slots_played(&mut a, 1.0, bar * 2.5);
    assert_eq!(&s[..2], &[3, 4], "{s:?}");
    // a new empty slot above slot 0 (pad: RB + B, ← new above, let go)
    a.seq_cur = 0;
    a.pad_down(Button::RB, 2.0); a.pad_down(Button::B, 2.0);
    a.pad_down(Button::Left, 2.0); a.pad_up(Button::Left, 2.0);
    a.pad_up(Button::B, 2.0); a.pad_up(Button::RB, 2.0);
    assert_eq!(a.song.loop_range, Some((4, 5)));
    let s = slots_played(&mut a, 1.0 + bar * 2.5, bar * 6.0);
    assert!(s.iter().all(|x| (4..=5).contains(x)), "plays {s:?}, the loop is now 4..=5");
}

/// Delete (Z + X, keyboard X + D) on the SEQ list's "+" row: Backspace is guarded there, Z + X is not, and the
/// selection there is (len, len), one past the last slot.
#[test]
fn delete_on_the_add_row_does_not_panic() {
    let mut a = seq_app(Song::showcase());
    let len = a.song.seq.len();
    a.seq_cur = len;                                        // the "+" row
    a.act_down(Key::Z, Mods::default(), false, 1.0);
    a.act_down(Key::X, Mods::default(), false, 1.0);
    a.act_up(Key::X); a.act_up(Key::Z);
    assert_eq!(a.song.seq.len(), len, "nothing to delete on the + row");
}

/// The same from the keyboard: walk down onto "+" and press X + D.
#[test]
fn keyboard_delete_on_the_add_row_does_not_panic() {
    let mut a = seq_app(Song::showcase());
    let len = a.song.seq.len();
    for _ in 0..len { a.key_down(Key::K, Mods::default(), false, 1.0); a.key_up(Key::K); }
    assert_eq!(a.seq_cur, len);
    a.key_down(Key::X, Mods::default(), false, 1.0);
    a.key_down(Key::D, Mods::default(), false, 1.0);
    a.key_up(Key::D); a.key_up(Key::X);
    assert_eq!(a.song.seq.len(), len);
}
