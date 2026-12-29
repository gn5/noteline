//! The help page's content (/) and where each line sits, shared by the view (which draws it) and the
//! app (which walks it with the cursor and remaps keys from it). A key column's single capital
//! letters are keys (each one a cursor stop); in the texts, `{X}` marks a key letter. Both are
//! shown as the key that does that job now (`keys::KeyMap`).

use crate::app::Key;
use crate::keys::{char_of, of_char, KeyMap};

pub type Line = (&'static str, &'static str);
pub type Sec = (&'static str, &'static [Line]);

/// The help page's three columns of sections; SOUNDS · MIXER only with the sound engine.
pub fn columns(sound: bool) -> [&'static [Sec]; 3] {
    const C1: &[Sec] = &[
        ("MOVE · SELECT", &[("J K L ;", "← ↓ ↑ → (arrows too) · next bar"), ("U I O P", "←→ pattern, page · ↓↑ view, sound"),
            ("N M , .", "page map ←→ ↓↑ (bottom left)"), ("F+↑↓", "next / previous note in the column"), ("S+move", "select rows, across columns"),
            ("ESC  BKSP", "drop the selection · BKSP: clear it"), ("CMD+C  V", "copy the selection · paste at cursor"),
            ("CMD+Z  Y", "undo · redo"), ("V  V+U I O P", "layout map: multi split mono harm drum")]),
        ("NOTES", &[("D", "add a note (copies the one above)"), ("1 … 7", "type 1–7, near the note above"),
            ("Q W E R T", "type the flats 2b 3b 5b 6b 7b"), ("-  +", "then a note: octave below / above"),
            ("0", "blank: a trigger with no note"), ("X+D  BKSP", "delete the note (and its chord)")]),
        ("HOLD + MOVE", &[("D", "pitch: ←→ scale step · ↑↓ octave"), ("D+B", "tap: flat / natural · +←→ semitones"), ("X  F+X", "velocity ±1 ±10 · F: crescendo"), ("C", "length, to the next note · again: past"),
            ("B", "nudge ←→ small ↑↓ big · BKSP: off"), ("V", "move the column ←→"), ("Z+2…9", "divide the selection into n"),
            ("A+Z+n", "n leading into the cursor"), ("Z+1  Z+0", "merge · back to 16ths"),
            ("selection", "{D} {X} {C} {B} act on all of it")]),
        ("RHY PAGE · UNDER SEQ", &[("F+U", "its hits with the song, on / off")]),
    ];
    const C2: &[Sec] = &[
        ("CHORDS", &[("A", "link the selection to the left column"), ("A again", "unlink · the notes stay"),
            ("A+D", "add the chord above, in every column"), ("A+hold", "{D} {X} {C} {B} + move: the whole chord"),
            ("0", "leave a chord note out")]),
        ("NOTE FX · F+; ON A NOTE", &[("D on +", "add an fx"), ("D+←→  ↑↓", "value ±1 · ±10"),
            ("D  F tap", "kinds map · F+J: left col's fx"), ("key 2M", "←→ root (D am Db…) · ↑↓ scale"), ("X+D  BKSP", "delete the fx")]),
        ("CC · PEDAL · TEMPO", &[("D", "add a point on the line"), ("D+move", "value ±1 ±10 · tempo: bpm"), ("C+move", "smoothing · tempo: ramp to the next"),
            ("CC 64 66 67", "pedals: 127 down, 0 up, steps"),
            ("X+D  BKSP", "delete the point · Z+n: more rows")]),
        ("TRACKS · F+4", &[("↑↓  ←→", "column · field · above: the views"), ("D+move", "type, channel, scale, root, CC, VEL, LEN"),
            ("D on +", "add a column (up to 64)"), ("V+↑↓", "move the column"), ("X+D", "delete the column")]),
        ("FILES · F+5", &[("CMD+S  F+S", "save, from anywhere · the sessions"), ("D  →  ←", "do it · load · open a folder · up"),
            ("D+move", "rename · {Z} copy · {X}+{D} to .trash"), ("S", "sort: newest first · A–Z")]),
    ];
    const C3: &[Sec] = &[
        ("SEQUENCE · F+2", &[("← first col", "into the sequence · → back"), ("↑↓", "slot · with {S}: a range"),
            ("D on +", "new pattern"), ("D+move", "pattern number ±1 ±10"), ("Z", "copy under it, as new patterns"),
            ("A  B", "loop the slot(s) · repeat marks"), ("X+D", "delete the slot(s)"),
            ("F+→  ←", "section here (colour) · join up"), ("F+↑↓  F", "prev / next section · fold")]),
        ("PLAY · F+3", &[("SPACE H Y F+Y", "play / stop · play mode · hold · cue"), ("↓ past +", "from the sequence to the fields"),
            ("←→", "fields · bpm 4/4 ·4 snap / exact"), ("D+move", "change it · beats 1–7 · ticks 1–9"),
            ("F+I  O", "locks: start · loop back"),
            ("F+Q W E R T", "score: auto staves oct- oct+ key")]),
        ("LISTEN", &[("G  ENTER", "hear the note · held until SPACE"), ("enter  then", "fields: what it plays · then goes to")]),
        ("GENERAL", &[("TAB", "next area · {S}+TAB: back"), ("F+1…8", "pat seq PLAY trk files snd mix setup"),
            ("F+N", "solo: col+chord · view · off"), ("F+M  .  ,", "mute col · other views · all on"), ("F+P F+H /", "paper · minimal · help, files…")]),
        ("SOUNDS F+6 · MIXER F+7", &[("D+move", "change ±1 ±10 · {X}+{D} default"), ("G  D", "test note · MUTE SOLO: on / off")]),
    ];
    [C1, C2, if sound { C3 } else { &C3[..4] }]
}

/// The piano page (the help's fourth; F on SOUNDS over Pianoteq opens it): tempo, pedals, re-pedal, rolled chords and
/// crescendos, each with the keyboard's keys and the controller's buttons (pad: …).
pub const PIANO_COLUMNS: [&[Sec]; 3] = [
    &[
        ("TEMPO COLUMN · RIT. / ACCEL.", &[("make one", "tracks page: + a column, TYPE tempo"), ("tracks", "F+4 · pad: LB + →"),
            ("TYPE", "D+→ twice · pad: A held + →"), ("a point", "D · pad: A tapped"), ("its bpm", "D+arrows · pad: A held + D-pad"),
            ("its ramp", "C+arrows · pad: LT held + D-pad"), ("ramp 0", "the tempo jumps at the next point"),
            ("ramp 100", "glides all the way to the next point"), ("ramp 50", "holds, then glides the second half"),
            ("fermata", "a slow point for a beat, then back"), ("", "the next point can be in the next bar"),
            ("", "muted: off · the plugin follows the host")]),
        ("PEDAL COLUMN", &[("make one", "a CC column, CC 64 (sustain)"), ("", "66 sostenuto · 67 una corda"),
            ("CC", "D+arrows · pad: A held + D-pad"), ("a point", "D · pad: A: flips it, down / up"),
            ("its value", "127 down · 0 up · between: half"), ("", "steps exactly at its row; a band = down")]),
    ],
    &[
        ("NOTE FX · ON A NOTE", &[("fx slots", "F+; · pad: Y held + →"), ("kinds map", "F tapped on + · pad: Y tapped"),
            ("walk · pick", "arrows · D · pad: D-pad · A"), ("its value", "D+←→ ±1 ↑↓ ±10 · pad: A + D-pad"),
            ("delete it", "X+D · pad: B then A")]),
        ("RE-PEDAL · RP80", &[("kinds map", "TOUCH row, third: RP"), ("plays", "pedal up with the note,"),
            ("", "down again 80 ms later"), ("ms", "10–500, CC 64 on its channel"), ("", "with or without a pedal column")]),
        ("ROLLED CHORD · A30", &[("first", "link the chord: A · pad: LB tapped"), ("kinds map", "TIME row, last: A"),
            ("ms", "between its notes, low to high"), ("below 0", "high to low · the ends stay put")]),
    ],
    &[
        ("CRESCENDO · DIMINUENDO", &[("select", "S+arrows · pad: X held + D-pad"), ("hold", "X and F · pad: B and Y"),
            ("↑  ↓", "crescendo · diminuendo, ±10"), ("←  →", "±1"), ("", "the first notes stay, the last move,"),
            ("", "the ones between by the way along"), ("again", "a bigger hairpin · one undo a hold")]),
        ("THIS PAGE", &[("SOUNDS", "on Pianoteq: F · pad: Y tapped"), ("back", "F again · pad: Y · ESC"),
            ("pages", "TAB · ←→ · pad: VIEW"), ("", "the built-in sounds ignore the pedal")]),
    ],
];

/// The controller's combos page (the help's third): hold the first, tap the second.
pub const PAD_COLUMNS: [&[Sec]; 3] = [
    &[
        ("A THUMB PAIRS · HOLD, THEN TAP", &[("A then B", "cut: copy, then delete"), ("B then A", "delete"),
            ("A then X", "duplicate · again: the next one"), ("X then A", "the chord above (linked columns)")]),
        ("RB + A FACE BUTTON", &[("RB + B", "the DIVIDE cross"), ("RB + B + LB", "the DIVIDE cross as a lead-in"),
            ("RB + X", "copy the selection"), ("RB + A", "paste at the cursor"),
            ("RB + Y", "select: row → bar → all → none")]),
        ("BOTH TRIGGERS", &[("LT + RT", "the PLAY cross")]),
        ("ON THE SEQUENCE", &[("RB + B", "the SEQUENCE cross"), ("A then X", "copy under it"),
            ("Y + D-pad", "→ section here · ← join · ↑↓ go"), ("Y", "fold / open the section"), ("RT", "marks: repeats · endings · jumps")]),
        ("VIEW+R3 · AGAIN", &[("VIEW+R3", "the last menu, cross or combo again"), ("RB+R3", "minimal: the sequence and the pattern"),
            ("Y+R3 Y+L3 LB+L3", "score heard / written · hold · cue")]),
        ("A HELD · TYPE A DEGREE", &[("stick ↓←→↑", "1 2 3 4 (the closest octave)"), ("LB RB MENU", "5 6 7 (VIEW: 7 too)"), ("SHARE", "0 (blank)"),
            ("LT", "hear it, the cursor stays")]),
    ],
    &[
        ("A CROSS · HOLD, AIM, LET GO", &[("↑ → ↓ ←", "open that arm: its choices show"), ("same way", "the next choice along it"),
            ("back", "the one before · past the first: none"), ("let go", "of the button that opened it: do it"), ("B", "cancel")]),
        ("DIVIDE CROSS", &[("↑", "2 3 4"), ("→", "5 6 7"), ("↓", "8 9"), ("←", "merge · back to 16ths")]),
        ("SEQUENCE CROSS", &[("↑  ↓", "copy above · below ×1–4"), ("←  →", "new patterns above · below 1–4")]),
        ("PLAY CROSS", &[("↑", "play from: bar · loop · before…"), ("→", "follow on · off"), ("↓", "then: stay · next note · …"),
            ("←", "what ENTER plays: chord · tick · …")]),
        ("RHY PAGE · UNDER SEQ", &[("L stick ↑↓", "the bar · the chains · all the bars"), ("L stick ←→", "the previous / next chain, page")]),
        ("SESSIONS · L3", &[("A", "go there as you left it · keep here"), ("L stick ←→", "pages · D-pad → its songs"), ("A + D-pad", "name it · RB + ↑↓ move it"),
            ("RB+L3", "undo (it was L3 alone)")]),
    ],
    &[
        ("COMMAND MENU · VIEW + MENU", &[("↑↓", "pick"), ("→  A", "open · do it"), ("←  B", "back"), ("MENU", "close")]),
        ("IN IT", &[("NOTE", "degrees 1–7, flats, 0, octave - +"), ("DIVIDE", "and LEAD-IN"), ("EDIT", "undo redo copy paste delete save"),
            ("MIX", "solo, mute"), ("PLAY SCORE", "locks, paper · clefs, octaves"), ("PAGES", "straight to one"), ("BUTTONS", "every button, as here")]),
        ("ON THE HELP", &[("VIEW", "next page · then files, setup"), ("←→", "turn the pages"), ("LB + ↑↓", "back where you were")]),
        ("EDIT STEP · SHARE", &[("tap", "on (cyan) · off (grey) · hold:"), ("+ R stick ↑↓", "rows A steps on (turns it on)"),
            ("+ R stick ← →", "off · on, when let go"), ("on", "A let go on a note it changed: down")]),
        ("PLAY MODE · X + Y", &[("X + Y", "on · off (PLAY, green)"), ("A  B", "the column · all, on to the next"), ("MENU", "stop what still rings"),
            ("X", "again: what A / B just played"), ("Y", "back to the last A / B · held: on")]),
    ],
];

/// Where the columns start, and the width of the key column.
pub const XS: [f32; 3] = [24.0, 452.0, 880.0];
pub const KEY_W: f32 = 118.0;
pub const TOP: f32 = 64.0;
pub const LINE: f32 = 19.0;

/// The keys in a key column's text: each single capital letter (not part of a word, not after a
/// digit), as (byte offset, key). A Cmd shortcut has none: those stay on their keys.
pub fn tokens(k: &str) -> Vec<(usize, Key)> {
    if k.starts_with("CMD+") { return vec![]; }
    let b = k.as_bytes();
    (0..b.len()).filter_map(|i| {
        let alnum = |j: Option<usize>| j.and_then(|j| b.get(j)).is_some_and(|c| c.is_ascii_alphanumeric());
        let ok = b[i].is_ascii_uppercase() && !alnum(i.checked_sub(1)) && !b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic());
        ok.then(|| (i, of_char(b[i] as char).unwrap()))
    }).collect()
}

/// A key column's text with each key shown as the one that does its job now.
pub fn show_keys(k: &str, keys: &KeyMap) -> String {
    let toks = tokens(k);
    k.char_indices().map(|(i, c)| match toks.iter().find(|(o, _)| *o == i) { Some((_, l)) => char_of(keys.physical(*l)).unwrap_or(c), None => c }).collect()
}

/// A text with its `{X}` keys shown as the ones that do those jobs now.
pub fn show_text(d: &str, keys: &KeyMap) -> String { hint(d, keys, false) }

/// (2026-11-27) A hint's keys named for what is in the player's hands: the keyboard (letters as remapped) or, `pad`, the
/// controller's buttons. Markup: `{D}` a job's letter, `{BKSP}` `{ENTER}` `{ESC}` `{TAB}` `{SPACE}` `{/}` named keys; for
/// the controller the plain words BKSP ENTER ESC TAB in a hint are its buttons too, and a few pairs are one move of it
/// ({F}+{M} mute: the right stick ←).
pub fn hint(d: &str, keys: &KeyMap, pad: bool) -> String {
    let mut src = d.to_string();
    if pad {
        for (from, to) in [("{F}+{M}", "R-stick ←"), ("{F}+{N}", "R-stick →"), ("{F}+{,}", "R-stick ↑"), ("{F}+{.}", "R-stick ↓"),
            ("{X}+{D}", "B+A"), ("{F}+{I}", "Y+L-stick ←"), ("{F}+{O}", "Y+L-stick →"), ("{F}+{Y}", "LB+L3"), ("{TAB} or {ESC}", "LB+D-pad")] { src = src.replace(from, to); }
        for n in 1..=8 { src = src.replace(&format!("{{F}}+{n}"), "LB+D-pad"); }      // F+1…8 a page: the page map
    }
    let mut out = String::new();
    let mut rest = src.as_str();
    let plain = |s: &str| if pad { pad_words(s) } else { s.to_string() };
    while let Some(i) = rest.find('{') {
        out += &plain(&rest[..i]);
        let close = rest[i..].find('}').map(|j| i + j);
        let named = close.and_then(|j| key_named(&rest[i + 1..j], keys, pad).map(|t| (j, t)));
        match named {
            Some((j, t)) => { out += &t; rest = &rest[j + 1..]; }
            None => { out.push('{'); rest = &rest[i + 1..]; }
        }
    }
    out + &plain(rest)
}

/// What a `{…}` names: a job's letter (or `,` `.`) on the keyboard as remapped, or the controller's button for that job; a
/// named key. None: not markup.
fn key_named(inner: &str, keys: &KeyMap, pad: bool) -> Option<String> {
    let named = |kb: &str, pd: &str| Some(if pad { pd } else { kb }.to_string());
    match inner {
        "BKSP" => return named("BKSP", "B+A"),
        "ENTER" => return named("ENTER", "LT"),
        "ESC" => return named("ESC", "LB+D-pad"),
        "TAB" => return named("TAB", "LB+D-pad"),
        "SPACE" => return named("Space", "MENU"),
        "/" => return named("/", "VIEW"),
        "," | "." => return named(inner, "LB+D-pad"),
        _ => {}
    }
    let c = inner.chars().next().filter(|_| inner.len() == 1)?;
    let k = of_char(c)?;
    if !pad { return char_of(keys.physical(k)).map(String::from).or(Some("?".into())); }
    Some(match c {
        'D' => "A", 'X' => "B", 'S' => "X", 'F' => "Y", 'V' => "RB", 'C' | 'G' => "LT", 'B' => "RT", 'A' => "LB", 'Z' => "RB+B",
        'U' => "L-stick ←", 'P' => "L-stick →", 'I' => "L-stick ↓", 'O' => "L-stick ↑", 'N' | 'M' => "LB+D-pad",
        'J' | 'K' | 'L' => "D-pad", 'Y' => "Y+L3", 'H' => "X+Y",
        _ => return char_of(keys.physical(k)).map(String::from),
    }.to_string())
}

/// The keyboard's key words in a hint's plain text as the controller's buttons (whole words only).
fn pad_words(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut word = String::new();
    let flush = |w: &mut String, out: &mut String| {
        out.push_str(match w.as_str() { "BKSP" => "B+A", "ENTER" => "LT", "ESC" | "TAB" => "LB+D-pad", _ => w.as_str() });
        w.clear();
    };
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() { word.push(ch); } else { flush(&mut word, &mut out); out.push(ch); }
    }
    flush(&mut word, &mut out);
    out
}

/// One place the help cursor can be: a line (column, its index among that column's lines, its y),
/// on one of its keys (`tok`: which one) or, a line with none, on the line itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop { pub col: usize, pub line: usize, pub y: f32, pub tok: Option<(usize, Key)>, pub key_text: &'static str, pub desc: &'static str }

/// Every stop, column by column, top to bottom, keys left to right; and where each section title sits.
pub fn stops(sound: bool) -> Vec<Stop> {
    let mut out = vec![];
    for (ci, secs) in columns(sound).iter().enumerate() {
        let mut y = TOP;
        let mut line = 0;
        for (_, lines) in secs.iter() {
            y += 24.0;
            for (k, d) in lines.iter() {
                let toks = tokens(k);
                if toks.is_empty() { out.push(Stop { col: ci, line, y, tok: None, key_text: k, desc: d }); }
                for t in toks { out.push(Stop { col: ci, line, y, tok: Some(t), key_text: k, desc: d }); }
                y += LINE; line += 1;
            }
            y += 14.0;
        }
    }
    out
}

/// The stop an arrow leads to from stop `i`: ↑↓ the line above / below in the column (the same key
/// of it, as far as it has one), ←→ the next key on the line, past its ends the next column over
/// (the line level with it).
pub fn step(stops: &[Stop], i: usize, dx: i32, dy: i32) -> usize {
    let Some(s) = stops.get(i) else { return 0 };
    let on_line = |col: usize, line: usize| -> Vec<usize> { (0..stops.len()).filter(|j| stops[*j].col == col && stops[*j].line == line).collect() };
    let here = on_line(s.col, s.line);
    let pos = here.iter().position(|j| *j == i).unwrap_or(0);
    if dy != 0 {
        let line = s.line as i32 + dy;
        if line < 0 { return i; }
        let there = on_line(s.col, line as usize);
        return there.get(pos.min(there.len().saturating_sub(1))).copied().unwrap_or(i);
    }
    let p2 = pos as i32 + dx;
    if p2 >= 0 && (p2 as usize) < here.len() { return here[p2 as usize]; }
    let col = s.col as i32 + dx;
    if !(0..=2).contains(&col) { return i; }
    // the next column over: the line nearest in height, its first key (→) or last (←)
    let Some(near) = (0..stops.len()).filter(|j| stops[*j].col == col as usize)
        .min_by(|a, b| (stops[*a].y - s.y).abs().total_cmp(&(stops[*b].y - s.y).abs())) else { return i };
    let there = on_line(col as usize, stops[near].line);
    if dx > 0 { there[0] } else { there[there.len() - 1] }
}

/// A built-in sound's own page (F on its SOUNDS page, pad: Y; not in the help's round of pages): what the sound is
/// for, then each of its articulations in plain words. The articulations shown are the instrument's own list
/// (`Shell.sound_arts`); `arts` has a text for each by name (a test checks every one has one).
pub struct SoundHelp {
    pub sound: &'static str,
    pub about: &'static [&'static str],
    pub arts: &'static [(&'static str, &'static [&'static str])],
}

/// A sound's page, if it has one.
pub fn sound_help(sound: &str) -> Option<&'static SoundHelp> { SOUND_HELP.iter().find(|h| h.sound == sound) }

/// How to put an articulation on a note, the same for every sound (keyboard, then the controller).
pub const SOUND_HOW: &[Sec] = &[
    ("PUT ONE ON A NOTE", &[("fx slots", "{F}+; · pad: Y held + →"), ("kinds map", "{F} tapped on + · pad: Y tapped"),
        ("ART rows", "at the bottom: this sound's own"), ("pick", "arrows, {D} · pad: D-pad, A"),
        ("another", "{D}+←→ on it · pad: A held + ←→"), ("delete it", "{X}+{D} · pad: B then A"),
        ("hear it", "{G} on the note · pad: LT tapped")]),
    ("GOOD TO KNOW", &[("", "One articulation per note; it changes only that note."),
        ("", "A linked chord shares it: all its notes play it."),
        ("", "Its label shows right of the note, e.g. GH for ghost."),
        ("", "One this sound lacks plays the note plain."),
        ("", "MIDI and Audio Units ignore it (it goes out as CC 22).")]),
    ("THIS PAGE", &[("back", "{F} again · ESC · pad: Y"), ("listen", "Space · pad: MENU")]),
];

pub const SOUND_HELP: &[SoundHelp] = &[
    SoundHelp { sound: "lead", about: &["A synth lead for solos and melodies: saws, squares,", "sync, supersaw, shred and trance leads."], arts: &[
        ("legato", &["Slurred: no new attack, the sounding note slides", "over to this one. Overlap the notes for smooth runs."]),
        ("slide in", &["Starts three semitones under and bends up into the", "note. Good on the first note of a phrase."]),
        ("fall", &["When the note is let go its pitch drops seven", "semitones as it dies away. Ends a phrase."]),
        ("vibrato", &["A wide vibrato from the very first moment instead", "of creeping in. For long held notes."]),
        ("octave", &["Adds the same sound an octave higher: a fatter,", "brighter note that cuts through."]),
        ("fifth", &["Adds a fifth above: a power-chord lead from a", "single note."]),
        ("trill", &["Flutters fast between the note and the whole tone", "above it, for as long as it is held."]),
        ("pinch", &["A squealing harmonic two octaves up, brighter and", "with more vibrato: the shred-guitar squeal."]),
        ("dive", &["A dive bomb: the pitch sinks two octaves while the", "note is held. Hold it long; pinch it first for more."]),
        ("whammy", &["The whammy bar shaken: the pitch wobbles fast, half", "a semitone each way, for as long as it is held."]),
    ] },
    SoundHelp { sound: "synth", about: &["An FM synth: e-pianos, bells, brass, plucks, pads", "and FM leads."], arts: &[
        ("staccato", &["Short: the note dies away quickly and lets go fast.", "For tight, bouncy lines."]),
        ("stab", &["A hard, bright, short hit with more FM bite.", "For chord stabs and accents."]),
        ("swell", &["Fades in slowly and opens from dark to bright.", "For pads and long notes."]),
        ("bright", &["More FM and a more open filter: the same note,", "harder and shinier."]),
        ("octave", &["Adds the same sound an octave higher."]),
        ("legato", &["Slurred: no new attack, the sounding note slides", "over to this one. Overlap the notes."]),
        ("vibrato", &["A wide vibrato from the very first moment."]),
    ] },
    SoundHelp { sound: "guitar", about: &["A distorted electric guitar for riffs, chugs and", "leads. Palm mute and dead notes are fx of their own."], arts: &[
        ("pinch", &["A pinch harmonic: a squeal an octave and a fifth", "above the note, brighter. The metal squeal."]),
        ("harmonic", &["A natural harmonic: the octave above, bell-like and", "darker, ringing for a long time."]),
        ("scrape", &["A pick scrape: noise sliding down onto the note,", "then falling away. For intros and breaks."]),
        ("staccato", &["Cut short right after the pick: tight, choppy riffs."]),
        ("slide in", &["Slides up into the note from five semitones below."]),
        ("fall", &["When let go the pitch dives an octave as it rings", "out: the end-of-riff dive."]),
        ("tremolo", &["Tremolo picking: fast repicks of the note for as", "long as it is held."]),
        ("octave", &["The note and the octave above together: an octave", "chord from one note."]),
        ("dive", &["A dive bomb: the whammy bar pushed down, the pitch", "sinking two octaves while the note rings."]),
        ("whammy", &["The whammy bar shaken: a fast, wide wobble on a", "held note, the metal solo's flutter."]),
    ] },
    SoundHelp { sound: "clean", about: &["A clean electric guitar: chorus, jazz, nylon, funk,", "12-string and lute."], arts: &[
        ("harmonic", &["A natural harmonic: the octave above, bell-like,", "ringing on."]),
        ("staccato", &["Damped right after the pick: short and choppy."]),
        ("slide in", &["Slides up into the note from three semitones below."]),
        ("hammer-on", &["No new pick: a note still ringing moves to this one.", "Overlap it with the note before."]),
        ("tremolo", &["Fast repicks of the note while it is held."]),
        ("accent", &["Harder and brighter, with the pick heard."]),
        ("thumb", &["Played with the thumb: softer, darker, a rounder", "start. For warm jazz lines."]),
    ] },
    SoundHelp { sound: "bass", about: &["Electric bass: pick, finger and slap, and synth", "basses (reese, acid, sub, wobble)."], arts: &[
        ("ghost", &["A ghost note: soft, short and dull, felt more than", "heard. Put them between the main notes for groove."]),
        ("accent", &["Hit harder: louder, the filter opens more, a little", "pick on it."]),
        ("slap", &["A thumb slap: a thud, bright and short. Funk."]),
        ("pop", &["A popped string: a sharper, higher snap. Slap the", "low notes, pop the high ones."]),
        ("slide in", &["Slides up into the note from four semitones below."]),
        ("harmonic", &["An octave up, dark and round, ringing on long."]),
        ("octave", &["The same sound an octave up on top: a doubled riff."]),
        ("fall", &["When let go the pitch drops an octave as it dies."]),
    ] },
    SoundHelp { sound: "fretless", about: &["A fretless bass: smooth slides and a singing", "vibrato, from jazz to metal."], arts: &[
        ("slide in", &["Slides slowly up from three semitones below: the", "fretless sound."]),
        ("vibrato", &["A wide vibrato from the very start."]),
        ("harmonic", &["An octave up, softer, ringing on."]),
        ("legato", &["No new attack: a note still sounding slides over", "to this one. Overlap the notes."]),
        ("ghost", &["Soft, short and dull, felt more than heard."]),
        ("swell", &["Fades in as the filter opens, like a volume pedal."]),
        ("fall", &["When let go the pitch slides down a fifth as it dies."]),
    ] },
    SoundHelp { sound: "chip", about: &["8-bit chip sounds: NES pulses, triangle and noise,", "C64 ring and combined waves, Game Boy, zaps, drums.",
        "STEPS: a TABLE steps level, pitch, width and wave", "at SPEED (the arps' too); CHORD plays a held chord", "one note at a time, as a chip channel did."], arts: &[
        ("arp major", &["A major chord as one fast arpeggio (root, 3rd, 5th):", "the classic chiptune chord from a single note."]),
        ("arp minor", &["The same with a minor chord."]),
        ("arp power", &["Root, fifth and octave in turn: a power chord."]),
        ("arp octave", &["The note and its octave in turn."]),
        ("arp sus", &["Root, fourth and fifth in turn: a sus4 chord."]),
        ("arp dim", &["Root, minor third, flat fifth: a tense chord."]),
        ("zap", &["A laser: starts two octaves up and drops onto the", "note, then falls again when let go."]),
        ("blip", &["A tiny, very short blip, gone at once: coins, ticks."]),
        ("vibrato", &["A deeper vibrato from the start (the preset needs", "some VIBRATO for it)."]),
        ("slide in", &["A portamento up into the note from a fifth below."]),
        ("trill", &["The note and a whole tone above in turn, slower", "than the arps."]),
    ] },
    SoundHelp { sound: "keys", about: &["Keyboards: harpsichord, organs, pianos, e-pianos,", "clavinet, music box and bells."], arts: &[
        ("staccato", &["Short and detached: the note dies fast."]),
        ("accent", &["A little harder and brighter."]),
        ("soft", &["Quiet and darker: a gentle touch."]),
        ("percussion", &["An organ's key click on top of the attack."]),
        ("octave", &["An octave coupler: the same sound an octave up too."]),
        ("sforzando", &["Struck hard, then drops quickly to a quiet hold."]),
        ("legato", &["Each note rings on into the next, struck a little", "softer: connected playing."]),
    ] },
    SoundHelp { sound: "wave", about: &["Orchestra and voices from wavetables: strings, brass,", "woodwinds, choirs and pads."], arts: &[
        ("pizzicato", &["Plucked with a finger: no sustain, a bright start", "that closes fast."]),
        ("staccato", &["Short bow strokes: a quicker start, a quick stop."]),
        ("marcato", &["Accented and separated: louder, a hard bright", "start, then it settles."]),
        ("sforzando", &["A sudden loud start that drops right back to quiet."]),
        ("swell", &["Swells in slowly and opens up as it does."]),
        ("legato", &["Slurred: a note still sounding slides over to this", "one, no new attack. Overlap the notes."]),
        ("tremolo", &["Fast repeated bow strokes on the note: tension."]),
        ("trill", &["The note and a whole tone above in turn: a", "baroque trill."]),
    ] },
    SoundHelp { sound: "macro", about: &["A macro oscillator: folds, phase, FM, plucks, sync", "and swarms, shaped by TIMBRE and COLOR."], arts: &[
        ("staccato", &["Short and clipped."]),
        ("accent", &["Louder, and so brighter (velocity pushes TIMBRE)."]),
        ("legato", &["Slurred: a note still sounding slides over to this", "one, no new attack. For fast runs."]),
        ("slide in", &["Slides up into the note from three semitones under."]),
        ("soft", &["Played gently: quieter and rounder."]),
        ("dark", &["Muffled: the top taken off."]),
        ("fall", &["When let go the pitch drops five semitones."]),
        ("trill", &["The note and a whole tone above in turn."]),
    ] },
    SoundHelp { sound: "drums", about: &["The drum kit: each note is a drum (the drum grid).", "An articulation changes that one hit."], arts: &[
        ("ghost", &["A light, shorter tap: snare ghost notes between the", "backbeats."]),
        ("accent", &["Hit harder, with a stick click on top."]),
        ("flam", &["One soft grace hit just before the stroke: a fatter", "hit."]),
        ("drag", &["Two quick grace hits before the stroke (a ruff)."]),
        ("buzz", &["A press roll: a run of quick soft bounces into the", "stroke."]),
        ("rim", &["The stick catches the rim: a crack on top, higher", "and a little shorter."]),
        ("choke", &["Grabbed right after the hit: a cymbal stopped short;", "on a drum, a dead, muffled hit."]),
        ("soft", &["A lighter touch, a hair lower, the same length."]),
    ] },
    SoundHelp { sound: "wind", about: &["Leads for a wind controller: breath (CC 2) opens them,", "the thumb plate (CC 11) bends up a little: vibrato."], arts: &[
        ("legato", &["Slurred: no new attack, the sounding note slides", "over to this one. Overlap the notes for smooth runs."]),
        ("slide in", &["Starts three semitones under and bends up into the", "note. Good on the first note of a phrase."]),
        ("fall", &["When the note is let go its pitch drops seven", "semitones as it dies away. Ends a phrase."]),
        ("vibrato", &["A wide vibrato from the very first moment instead", "of creeping in. For long held notes."]),
        ("octave", &["Adds the same sound an octave higher: a fatter,", "brighter note that cuts through."]),
        ("fifth", &["Adds a fifth above: a power-chord lead from a", "single note."]),
        ("trill", &["Flutters fast between the note and the whole tone", "above it, for as long as it is held."]),
        ("pinch", &["A squealing harmonic two octaves up, brighter and", "with more vibrato: the shred-guitar squeal."]),
        ("dive", &["A dive bomb: the pitch sinks two octaves while the", "note is held. Hold it long; pinch it first for more."]),
        ("whammy", &["The whammy bar shaken: the pitch wobbles fast, half", "a semitone each way, for as long as it is held."]),
    ] },
];
