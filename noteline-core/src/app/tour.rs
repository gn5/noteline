//! The first launch's tour (2026-12-17, for the public release): six steps on the status line, each done by doing it,
//! in the controller's words while a pad is in use, else the keyboard's. The standalone starts it once (`App::start_tour`).
use super::*;

/// What each step asks, (pad, keyboard), and when it is done.
const STEPS: [(&str, &str); 6] = [
    ("MENU plays the song (MENU again stops it)", "SPACE plays the song (SPACE again stops it)"),
    ("R3 (the right stick pressed in) shows the score; R3 again hides it", "the score: M goes down to the PLAY line, → to the clef box, D + an arrow turns it on"),
    ("RB tapped: the next way to see the song", "V tapped: the next way to see the song"),
    ("hold A and push the left stick: a note (↓ 1, → 3, ↑ 4, LB 5)", "the number row types notes: 1 to 7 are the degrees of the scale"),
    ("hold LB and push the D-pad up: the sounds (down: back)", "the page map: , goes up to the sounds (M back down)"),
    ("VIEW: help, with every button drawn", "/ : help, every key"),
];

#[derive(Clone, Debug, Default)]
pub struct Tour {
    pub step: usize,
    /// what the step started from (score shown, layout, notes in the song)
    score: bool, layout: Option<(Layout, bool)>, notes: usize,
}

fn notes_in(song: &Song) -> usize { song.patterns.iter().map(|p| p.iter().map(|v| v.notes.len()).sum::<usize>()).sum() }

impl App {
    /// Start the tour (the first launch).
    pub fn start_tour(&mut self) { self.tour = Some(Tour::default()); self.tour_mark(); }
    fn tour_mark(&mut self) {
        let (score, layout, notes) = (self.score, (self.layout, self.seam), notes_in(&self.song));
        if let Some(t) = &mut self.tour { t.score = score; t.layout = Some(layout); t.notes = notes; }
    }
    /// After every key and button: the step done → the next one.
    pub fn tour_settle(&mut self) {
        let Some(t) = &self.tour else { return };
        let done = match t.step {
            0 => self.player.playing,
            1 => self.score != t.score,
            2 => Some((self.layout, self.seam)) != t.layout,   // the seam view is a switch of its own
            3 => notes_in(&self.song) != t.notes,
            4 => self.focus == Focus::Sounds,
            _ => self.help.open,
        };
        if !done { return; }
        let next = t.step + 1;
        if next >= STEPS.len() { self.tour = None; return; }
        if let Some(t) = &mut self.tour { t.step = next; }
        self.tour_mark();
    }
    /// The status line's words while the tour is on.
    pub fn tour_text(&self) -> Option<String> {
        let t = self.tour.as_ref()?;
        let (pad, key) = STEPS[t.step];
        Some(format!("WELCOME {}/{} · {}", t.step + 1, STEPS.len(), if self.pad.active { pad } else { key }))
    }
}
