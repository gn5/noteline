//! Bug hunt: play mode reproductions.
use noteline_core::app::Area;
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::{App, Key, Layout, Mods};

const ROWS: &str = "rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15";
/// Two bars: col 1 60 62 64 65 on the beats (8ths), col 2 48 / 43 half notes (bar 2 an octave up).
fn song() -> Song {
    let mut s = String::from("tracker 1\ntk 63000\nbpm 120\nmeter 4 4\nloop -\nseq 0 1\ntrack 0 0 0\ntrack 0 0 1\n");
    for k in 0..2 {
        let o = 12 * k;
        s += &format!("pattern\nvoice\n{ROWS}\n");
        for (t, p) in [(0, 60), (4, 62), (8, 64), (12, 65)] { s += &format!("note {t} {} 80 12.5 0\n", p + o); }
        s += &format!("voice\n{ROWS}\n");
        for (t, p) in [(0, 48), (8, 43)] { s += &format!("note {t} {} 80 50 0\n", p + o); }
    }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song:\n{s}"))
}

struct User { app: App, now: f64 }
impl User {
    fn with(s: Song) -> User {
        let mut u = User { app: App::new(s), now: 1.0 };
        u.app.go_to(Area::Pattern);
        u.app.cur_v = 0; u.app.set_row(0);
        u
    }
    fn new() -> User { User::with(song()) }
    fn key(&mut self, k: Key) { self.app.key_down(k, Mods::default(), false, self.now); self.app.key_up(k); self.now += 0.25; }
    fn down(&mut self, b: Button) { self.app.pad_down(b, self.now); self.now += 0.1; }
    fn up(&mut self, b: Button) { self.app.pad_up(b, self.now); self.now += 0.1; }
    fn tap(&mut self, b: Button) { self.down(b); self.up(b); }
    fn held(&self) -> Vec<u8> { let mut v: Vec<u8> = self.app.player.latched.iter().map(|l| l.pitch).collect(); v.sort(); v }
    fn at(&self) -> (usize, usize, f64) { (self.app.view_slot(), self.app.cur_v, time_of(self.app.row_time())) }
    /// Note-ons sent from now on (pitches), everything due drained.
    fn ons(&mut self) -> Vec<u8> {
        self.app.player.drain(self.now + 10.0).iter().filter(|e| e.msg[0] & 0xF0 == 0x90 && e.msg[2] > 0).map(|e| e.msg[1]).collect()
    }
}

/// B on a 32nd row re-strikes the other column's note that is already ringing (Tick picks within half a 16th).
#[test]
fn b_restrikes_a_ringing_note_when_another_column_is_split_finer() {
    let mut s = String::from("tracker 1\ntk 63000\nbpm 120\nmeter 4 4\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1\n");
    s += "pattern\nvoice\nrows 0 0.5 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\nnote 0 60 80 3.125 0\nnote 0.5 62 80 3.125 0\n";
    s += &format!("voice\n{ROWS}\nnote 0 48 80 25 0\n");
    let mut u = User::with(Song::from_text(&s).unwrap());
    u.key(Key::H);
    u.tap(Button::B);
    let mut first = u.ons(); first.sort(); assert_eq!(first, vec![48, 60]);
    assert_eq!(u.at().2, 0.5, "on the 32nd");
    u.tap(Button::B);
    let ons = u.ons();
    assert_eq!(ons, vec![62], "only the 32nd's note is new (48 still rings from beat 1); got {ons:?}");
}

/// A on a muted column plays nothing and skips two notes each press.
#[test]
fn a_on_a_muted_column_skips_two_notes() {
    let mut u = User::new();
    u.app.song.tracks[0].mute = true;
    u.key(Key::H);
    u.tap(Button::A);
    assert!(u.held().is_empty());
    assert_eq!(u.at(), (0, 0, 4.0), "one note on, as on an audible column (got {:?})", u.at());
}

/// The window loses the keyboard while A is held (pad_release_all): A is dead afterwards.
#[test]
fn pad_release_all_leaves_play_mode_keys_stuck() {
    let mut u = User::new();
    u.key(Key::H);
    u.down(Button::A);
    assert_eq!(u.held(), vec![60]);
    u.app.pad_release_all();
    u.down(Button::A); u.up(Button::A);
    assert_eq!(u.held(), vec![62], "A plays again after the window came back (got {:?})", u.held());
}

/// RB held + A in play mode: RB's release counts as a tap (next layout).
#[test]
fn rb_held_with_a_in_play_mode_changes_the_layout() {
    let mut u = User::new();
    u.key(Key::H);
    let (lay, seam) = (u.app.layout, u.app.seam);
    u.down(Button::RB); u.down(Button::A); u.up(Button::A); u.up(Button::RB);
    assert_eq!(u.held(), vec![60]);
    assert!(u.app.layout == lay && u.app.seam == seam, "RB used with A is no tap: layout {:?} seam {}", u.app.layout, u.app.seam);
    let _ = Layout::Columns;
}

/// A song loaded in play mode: X plays the old song's last place in the new song, Y walks the old trail.
#[test]
fn load_song_keeps_the_old_songs_trail_and_last() {
    let mut u = User::new();
    u.key(Key::H);
    for _ in 0..5 { u.tap(Button::A); }                     // 60 62 64 65 72: cursor (1, 0, 4)
    let mut other = song();
    other.seq = vec![0, 1];
    u.app.load_song(other, u.now);
    assert_eq!(u.at(), (0, 0, 0.0));
    u.ons();
    u.tap(Button::X);
    let ons = u.ons();
    assert!(ons.is_empty(), "X right after a load: nothing played yet in this song, got {ons:?}");
    u.tap(Button::Y);
    assert_eq!(u.at(), (0, 0, 0.0), "Y right after a load: no trail in this song");
}

/// The trail keeps slot numbers: a slot inserted before them sends Y to the wrong bar.
#[test]
fn trail_not_remapped_after_a_slot_insert() {
    let mut u = User::new();
    u.key(Key::H);
    for _ in 0..5 { u.tap(Button::A); }                     // last A played at (1, 0, 0) = pattern 1's 72
    u.app.go_to(Area::Sequence);
    u.app.seq_cur = 0;
    u.key(Key::Z);                                           // a copy of slot 0 under it: pattern 1 now at slot 2
    assert_eq!(u.app.song.seq[2], 1, "pattern 1 now at slot 2");
    u.app.go_to(Area::Pattern);
    u.app.seq_cur = 2; u.app.last_slot = 2; u.app.set_row(4);
    u.tap(Button::Y);
    assert_eq!(u.at(), (2, 0, 0.0), "back to where 72 played (now slot 2), got {:?}", u.at());
}

/// Keyboard S (select) or A (chord) held + D in play mode edits the song (shift makes it skip play mode).
#[test]
fn keyboard_s_held_with_d_in_play_mode_inserts_a_note() {
    let mut u = User::new();
    u.key(Key::H);
    u.app.set_row(1);
    let before = u.app.song.clone();
    u.app.key_down(Key::S, Mods::default(), false, u.now);
    u.app.key_down(Key::D, Mods::default(), false, u.now);
    u.app.key_up(Key::D); u.app.key_up(Key::S);
    assert!(u.app.song == before, "play mode edited the song");
}

/// A nudged-late note: Y back to the spot where it played stops it (it "starts after" the row), an unnudged one rings.
#[test]
fn y_back_stops_the_nudged_note_it_just_played() {
    let mut s = String::from("tracker 1\ntk 63000\nbpm 120\nmeter 4 4\nloop -\nseq 0\ntrack 0 0 0\n");
    s += &format!("pattern\nvoice\n{ROWS}\nnote 0 60 80 25 0\nnote 8 62 80 25 0.4\nnote 12 64 80 25 0\n");
    let mut u = User::with(Song::from_text(&s).unwrap());
    u.key(Key::H);
    u.app.set_row(8);
    u.tap(Button::A);
    assert_eq!(u.held(), vec![62]);
    u.tap(Button::Y);
    assert_eq!(u.at().2, 8.0);
    assert_eq!(u.held(), vec![62], "back where it played: it rings on as an unnudged note would");
}

/// A column moved after A played on it: Y goes back to that column where it now is (the trail followed it).
#[test]
fn y_back_follows_a_moved_column() {
    let mut u = User::new();
    u.key(Key::H);
    u.tap(Button::A);                                       // column 1's beat 1, the cursor on to its beat 2
    assert_eq!(u.at(), (0, 0, 4.0));
    u.app.key_down(Key::V, Mods::default(), false, u.now);
    u.key(Key::Semicolon);                                  // V + →: the column moves right
    u.app.key_up(Key::V);
    assert_eq!(u.app.cur_v, 1, "the column moved");
    u.tap(Button::Y);
    assert_eq!(u.at(), (0, 1, 0.0), "back on the moved column's beat 1");
}
