# Everything Noteline does

The tour of every part, with pictures. Back to the [front page](../README.md); every key and button is in the [manual](manual.md).

Most trackers are pitch grids for samplers: C-4 notes, hex effects, a fixed grid of ticks. This one is built for
writing music:

- **Notes are scale degrees** (1–7, with flats) counted from each column's key. Change the key or the scale and the
  music follows, and a key change can happen halfway through a song.
- **Real time, not a fixed grid.** Any beat splits into triplets, quintuplets or 9-tuplets, and any note can be nudged
  off the grid.
- **You read it at a glance.** Velocity, length and effects are drawn, not written in hex. The same song can be seen
  four ways: columns, one column across bars, harmony, and a drum grid.
- **Chords are linked columns.** They share one rhythm, and each voice has its own pitch.
- **Written for the piano too.** A tempo column bends the time (ritardando, accelerando, a fermata), pedal columns hold
  the sustain, sostenuto and una corda, and chords can be rolled and phrases swelled into crescendos.
- **Controller first, no mouse.** Hold a button and the D-pad does something else (as on the M8): the whole app is
  under your thumbs. The only mouse you may ever touch is outside Noteline: a third-party plugin's own window (optional:
  its settings are on Noteline's own pages too) and your DAW's menus, to load the VST3.

## Four ways to see the music

| | |
|---|---|
| ![Columns: seven columns on one bar, with effects, a CC curve and triplets](screenshots/columns.png) | ![Harmonic view: every column over six bars, each note a coloured degree](screenshots/overview.png) |
| **Columns**: up to seven columns of one bar, every detail | **Harmonic**: the chords over six bars, each degree in its own colour |
| ![Drum grid: twelve drum lanes over six bars, playing](screenshots/drums.png) | ![Bars view: one guitar column across six bars of the song](screenshots/bars.png) |
| **Drum grid**: up to twelve drum lanes over six bars | **Bars**: one column across the song |

There is also a split view (half of one bar and half of the next) and a light "paper" theme (F+P).

The beats are green triangles down the left: big on beat 1, medium in the middle of the bar, small between. A note's length shows only
where it is cut: a dot in its colour where it stops. Each struck
note leaves a faint smear of colour, the notes of a chord group are joined like a constellation, and a soft light rises over the piano's sounding keys.

F+H (pad: RB + R3) hides everything but the pattern and the sequence, a dot a slot until you go there. The dots'
colour says which view (set of columns) is on screen: 1 to 7 in the colours of the seven degrees, any after that grey.

![Minimal: the sequence as dots and the symbols alone](screenshots/minimal.png)

A song in a short meter can show more than one bar at a time: BARS on the PLAY line (the two stacked boxes, 1 to 4)
puts that many bars of the song one under the other, each with its pattern number, so a 3/8 piece of six rows a bar
reads two bars a page. The mono and harmonic views stack them too: each of their six places holds that many bars, so
at 2 they show twelve bars at once. It is kept with the song.

Each bar can have its own meter, as a transcription changes from 3/4 to 5/4 and back: on the PLAY line's meter field
(4/4 at its right end) D+←→ sets the bar the cursor is in (1 to 7 beats; its pattern, wherever it plays), D+↑↓ every
bar at once. The bars play one after the other each its own length, the score writes a time signature where the meter
changes, and the MIDI export has each one.

![A tune in 3/4, 5/4, 4/4 and 3/4: the score over the columns, a time signature at each change](screenshots/meter_per_bar.png)

| | |
|---|---|
| ![Two bars of a 3/8 piece on one page, the second one playing](screenshots/bars_shown.png) | ![The harmonic view of the same piece, two bars in each of its places](screenshots/bars_shown_harm.png) |
| **Columns**, BARS at 2: two bars one under the other | **Harmonic**, BARS at 2: twelve bars of chords at once |

## Play it with an Xbox controller

This is how Noteline is meant to be played. Pair an Xbox controller with the Mac over Bluetooth and it works straight
away, in the app and in the plugin. Everything can be done from the pad: writing notes and chords, dividing beats, mixing, saving. The
hints on screen follow whichever you touched last: press a button and they name buttons ("A + arrows", "VIEW help"),
press a key and they name keys again.

![The controller help page: a drawing of the pad with every button labelled](screenshots/controller.png)

| | |
|---|---|
| ![The DIVIDE cross: hold RB and B, push the D-pad towards the number](screenshots/pad_divide.png) | ![The command menu: NOTE, DIVIDE, LEAD-IN, EDIT, MIX, PLAY, PAGES](screenshots/pad_menu.png) |
| **Crosses**: hold two buttons and push the D-pad towards a choice. Here a beat is divided into 5. | **The command menu** (View + Menu) has everything that has no button of its own. |

| Button | Tap | Hold + D-pad |
|---|---|---|
| D-pad | move the cursor | |
| A | add a note | change its pitch (with the left stick: type degrees 1–4) |
| B | | velocity |
| LT | hear the note | length |
| RT | | nudge off the grid |
| X | | select |
| RB | next layout | move the column |
| Menu | play / stop | |
| View | help, on the controller pages | the song: patterns and views |
| Left stick / L3 | patterns and views (on SOUNDS: pages and sounds) / your [sessions](#sessions-pick-up-where-you-left-off) (RB + L3: undo) | |
| Right stick | flick to mute or solo | |

Pressing View shows this drawing inside the app, and the next page lists the two-button combos (cut, copy, paste,
duplicate).

### Sessions: pick up where you left off

Press the left stick (L3, or F + S on the keyboard) on any page and your sessions come up: eight pages of eight. Each one keeps its
songs and your place in each: the bar and column you were on, the page, the view, play mode, the score, hold, cue, the rhythm chain, and
changes you haven't saved yet. Move to one, press A, and you are back there.

- **Start one:** press A on an empty session and the open song goes in, with your place in it.
- **Several songs in one:** → goes to a session's songs; A on "+" adds the open one. A song is in one session at a time, so adding it
  somewhere else moves it: the page says where it is now and waits for a second A. The session opens on the song you left it in.
- **Nothing to save before you go:** your place is kept when you go to another session, load a song or quit. The song's own file changes
  only when you save it.
- **Names:** hold A and use the D-pad, on a session or a page (one for practising, one for writing).

![The sessions page: eight pages on the left, four named sessions with the bar and tempo each was left at, the two songs of the open one](screenshots/sessions.png)

**Hold** (Y held + L3, or Y on the keyboard; the box with two tied notes on the PLAY line) is for improvising over a
chord: a chord as long as its bar, looped, rings on when the loop comes round instead of being struck again, for as long
as you play over it. Over a progression the notes two chords share ring through the change and only the others move.
Anything shorter, repeated notes, retriggers, bends and drums are struck as written. It works while playing, for the
built-in sounds, plugins and MIDI out alike. **2-5-1 loop** on the files page is made for it: Dm9, G13, Cmaj9, a soft pad
and a bass under a plain rock beat; set PLAY from to loop bar for one chord, loop seq for all three. On a pad, the chords
crossfade into each other, and so does another preset or sample picked while one rings ([crossfade](#sounds)).

![Hold on, the 2-5-1 demo's first bar looped: its chord still ringing from its first strike, its box lit on the PLAY line](screenshots/hold.png)

**Cue** (LB held + L3, or F + Y on the keyboard; the box beside hold) is for practising a progression without the clock
pushing you on: the song stays on the loop's first chord for as long as you like, and goes to the next one the moment you
touch something on your instrument, the thumb plate of an EWI, a pedal, a key you never play. After the last chord comes
the first. LT (G on the keyboard) gives the cue too. With hold on, the notes two chords share ring through the change.

![Cue on: the second chord goes round until the cue, the status line says which comes next](screenshots/cue.png)

**The RHY page** (under SEQ on the page map) is for practising where the hits fall, over any song. It has eight
pages, each with 24 one-bar programs of hits and eight chains of them, every chain with a loop of its own. One bar is shown large and
edited like any pattern; beside it are the pages and the chains, and under them every bar small, so any of them is a few D-pad steps
away (left stick ↑↓ goes between the bar, the chains and the small bars). Left stick ←→ picks another chain and runs on from page to page, also
while it plays: it takes over at the next bar. With FOLLOW on (in the settings) the large bar is always the one that plays. Switch the page on
(A on ON, or F + U on the keyboard from any page) and playing the song starts the chain too: the song plays its pattern, its loop or
all of it, while your hits go round beside it.

Every hit is the same: its sound, note, velocity and length are set once, for the page. It starts on a metronome's tick made to
be heard over a drum kit without covering it; a wood block, claves, a click, a beep and the twelve drums are there too. The pages
stay the same whichever song you open.

They come filled with 64 chains to learn where you are in the bar, for fusion lines say: play a note on each hit, or end your
phrases on them.

| Page | What it trains |
| --- | --- |
| 1 | few hits (1, the "and" of 2, of 4), the Charleston moving, hits every three, five and seven 16ths, runs |
| 2 | two 16ths and a miss, from each 16th of beat 1, then running over the barline |
| 3 | the other 16th cells: three and a miss, one, two together, fives and sevens, claves |
| 4 | 8th note triplets: two and a miss, quarter and half note triplets, fours and fives in triplets |
| 5 | 16th note triplets: a beat of six moving, cells of three, four and five, runs into 1 |
| 6 | changing division: 1 2 3 4 to the beat, 4 against 3, 4 5 6, fives and sevens |
| 7 | two-bar lines to phrase with |
| 8 | silence to count through: a hit every two or four bars, one hit moving |

![The RHY page playing: one bar large on the left, the eight pages, the second's chains by number with two steps of one looped, and its 24 bars small under them, the playhead in the one that plays](screenshots/rhythm.png)

The app finds MIDI instruments as you plug them in, several at once, and they play right away. On the **SETUP** page you
see what each one sends, choose where it plays, and teach the cue: press A on SIGNAL, then touch what you want to use.
When you play live, set BUFFER there to 128 frames: a note is heard about 5 ms after you play it, where 512 takes about 18.

![SETUP: a piano and an EWI plugged in, what each sent last, and the cue on the EWI's thumb plate](screenshots/setup.png)

**The EWI and SL88 pages** (the app only, optional: they matter only if you own one of these) are for playing along: an Akai EWI USB and a Studiologic SL88 each have a page at
the top of the page map. Plug one in and it plays its own instrument and effects, Audio Units of your choice with their
own settings, whatever song is open and whatever column the cursor is on. A Yamaha P-45 plays the SL88 page too. Try other instruments freely: one you step back
to is as you left it. The page shows the chain, the notes you hold and what your breath, plates and pedals send. Both have their strip on the MIXER, with MAIN REV to go through the main reverb or
past it, and ON: switched off, its plugins aren't even loaded.

| | |
|---|---|
| ![The EWI page: the chain from the EWI through Surge XT and Supermassive to the mixer, the note played, breath, aftertouch and bend](screenshots/ewi.png) | ![The MIXER with the song's strips, then the EWI's and the SL88's, each with MAIN REV and ON](screenshots/mixer_live.png) |
| **The EWI page**: its own plugins, and what it sends | **On the MIXER**: past the main reverb or through it, on or off |

![The EWI page's own sounds: 118 of them side by side by family, a phrase going round, the settings worth a turn under them](screenshots/ewi_sounds.png)

The EWI also has **118 sounds of the app's own**, no plugin needed: warm saws, singing leads as pure as a horn up high, sung legato leads into
eight echoes side by side, the horns and reeds of a guitar synth, round fusion leads, bowed cellos and violas, reeds, brass and voices. Breath is the volume and
opens the sound, the plate under the thumb is the vibrato. Arrows go from one to the next while a phrase goes round, the
last one you played or a built-in one, so you hear each at once; star the ones you like and flip between them.
**WAVE** swaps what is inside any of them: a saw for a violin, a horn, a bow on a string, with the same breath, filter and echoes around it.
The echoes **step back while you play and come back when you hold a note or stop**, so a fast line stays clear and a long note
still blooms; FX STEP BACK does the same for a Valhalla reverb on the page, whatever instrument plays into it.
**Keep what you change:** KEEP ON ALL SOUNDS takes your changes along to every sound you try, KEEP IN THIS SOUND has a sound come back as you left it.

**STEPS WAIT, LEAPS WAIT and WHILE MOVING** take out the notes half way between two fingerings: a slurred note waits a few milliseconds for the fingers to settle, steps less than leaps or not at all, longer only while the fingers are still moving, and a note after silence never.
ECHO PATCH puts one of the **27 delay patches Allan Holdsworth made for Yamaha's UD Stomp** on any of them, with the times, feedback, levels
and sides Yamaha published: up to eight delays side by side, still for leads, slowly swept for chords. They are in DELAY MODE on the SOUNDS page too, for any instrument.

SECOND PATCH puts another echo patch on top, in a row (it repeats the first one's echoes too) or side by side.

![The EWI page with SECOND PATCH open: the chorus patches in a list with the times of their delays, one of them on top of a lead patch](screenshots/ewi_echoes.png)

![The SL88 page: Pianoteq, the chord held named and shown on the piano, the sustain pedal down](screenshots/sl88.png)

**Play mode** (X and Y together, or H on the keyboard) is for playing a written piece rather than writing it, to learn
it at your own pace: A plays the cursor's column and B every column on that tick, and the cursor is already waiting on
the next note (A: that column's next, B: the next in any column), on into the next bars. The notes ring on after you
let go, each until the music reaches its written end or its voice plays again: when only one voice moves, the others
still sound under it, and A plays legato. Menu (Space) stops them. Muted columns stay quiet, so mute the left hand to play the right. X plays again what you just played, Y goes
back up to the last note you played (tapped again, the one before, and so on), to play it again; held, Y keeps going back,
note after note. The D-pad and the rest move as usual. The PLAY line shows PLAY in green while it is on (EDIT otherwise),
and right beside it how long a note rings on once you let go of the button: as long as it likes, or 0.25, 0.5, 1, 2, 4
or 8 seconds, then it stops by itself. Held, it never stops on its own.

The piano at the bottom keeps the two apart: keys filled with colour are ringing now, dark ones with an outline come next, with a marker over the
ones A plays. Each key has its track's number, so tracks of the same colour can be told apart.

![Play mode: B holds the notes on the tick, the cursor already on the next one, PLAY lit in green, each note stopping by itself a second after the button is let go](screenshots/play_mode.png)

## Or the keyboard

Everything also works from the keyboard alone, but the controller is how Noteline is played day to day: the keyboard
layout gets less use and may change. Press **/** for the full list of keys. You never need Shift or Alt:

- **Right hand** on three rows of arrows. J K L ; move the cursor. U I O P move through the song. N M , . move between
  pages. Space plays.
- **Left hand**:
  - The number row types the degrees, and Q W E R T the flats.
  - On the home row you hold what you want to change: A chord, S select, D edit, F more.
  - Below them: Z divide, X velocity, C length, V column, B nudge.
- Letter keys can be moved to other letters from the help page.

## For the piano

Point it at Pianoteq or any MIDI piano and it writes like a pianist plays: a tempo column that slows into a cadence,
pedal columns, chords rolled from the bass up, a melody that swells. A finished piece plays in another key with
TRANSPOSE on the PLAY line (±24 semitones, on top of every column's key and key changes); the notes stay as written,
and drum columns never move.

**Note names.** NOTES on the PLAY line (the "C4" box) writes each note's real name, D5 or Cb3, where its fx go: the
column's key, its key changes and the transpose are all counted in, spelt in the key. The degrees stay the main
notation; the names show where a modulation takes them and which key to play on an instrument. The cursor's column
shows its fx again while you edit them, and drum columns keep theirs.

![NOTES on: the piano piece's notes named beside their degrees, the piece transposed a tone down](screenshots/note_names.png)

<a id="symbols"></a>**Symbols.** SIGNS on the PLAY line (the box with a small moon) writes the notes as symbols instead of numbers. Solid
shapes are the degrees, each in its own colour: a sun sinking in water, a disc split down the middle, a planet with its ring; a flat is the same shape in the
same colour, over a small white curve. Beside it the octave, as a ripple: a dot is octave 5, an
arch is above it, a bowl below, and its colour says how far: bronze one octave, silver two, gold three. And the velocity is a galaxy being born: a spark, a bar, a spiral, then stars thrown off round it. A small pin in the note's colour on an
octave says that the octaves, going down until there, turn up. A velocity
or an octave that doesn't change isn't written again. While the cursor
is on SIGNS a legend shows them all with their numbers, and the status line has the cursor's note in numbers.

![The showcase song playing with SIGNS on: eclipses, ripples and galaxies where the numbers were](screenshots/signs.png)

![The legend while the cursor is on SIGNS: the twelve degrees, the octaves from -1 to 9, velocities from 0 to 100](screenshots/signs_legend.png)

**Score.** SCORE on the PLAY line (the box with a treble clef) shows the song as a piano score over the lower half of
the pattern: a grand staff for the bars around the cursor (or the playhead while it plays), as a pianist expects to
read it. It works out the time signature (three beats of two ticks is 3/8), the key (each column's own, or found from
the notes, so a piece written in C major columns still reads in A minor), which hand each column belongs to, chords,
two voices on a staff, beams by the beat, ties over beats and bars, accidentals and clef changes. In green over it: the
loop, repeats, endings, Segno / Coda / D.C. from the marks map, key changes and the tempo (the play locks in their pale
ice blue). Sharps and
flats are named as a composer would (the G♯ that leads to A, not an A♭), an upbeat stands alone without rests, a triplet
may fill only a part of a beat. Checked against printed editions of Bach's inventions and sinfonias, Satie, Schumann and
Chopin, and note by note against Bach's fifteen inventions and first two cello suites: the same notes, values, dots,
accidentals and ties as printed, some 13,000 of them. Drawn with the Bravura music font. A note can be held over several
bars (C + ↑ again at a whole note goes on, up to eight) and is tied all the way.
While it shows, the pattern above keeps its usual size and shows half its page (half a bar, or one bar of two with
BARS at 2): moving the cursor into the other half turns to it, and while playing it turns with the playhead.
On the controller R3 (the right stick pressed in) shows it and hides it. With a global transpose it shows the notes as
heard, or as written before the transpose: the box beside the score's on the PLAY line switches (F+T; controller: Y
held + R3).

![SCORE on: the 3/8 piece as a piano score under its pattern, playing](screenshots/score.png)

It picks the staves as a pianist would: one staff or two, treble or bass clefs (changing where a hand stays high or
low), and an 8va or 8vb line over a passage that would need many ledger lines. To choose yourself, use the box with the
clefs on the PLAY line: A + ←→ picks the staves and clefs (automatic, grand staff, one treble, one bass, two of either),
A + ↑↓ writes the staff your cursor is on an octave or two higher or lower than it sounds, its clef marked with the
small 8 or 15. On the keyboard F+W is the next staves, F+R / F+E an octave up / down, F+Q all automatic again; on the
controller they are in the command menu's SCORE too. What plays never changes, and the choice is saved in the song.

![A run up to the top of the piano under 8va and 15ma lines, the left hand's staff written an octave higher, its clef marked 8](screenshots/score_staves.png)

**Repeats and jumps** are written as on a score, once: RT (B on the keyboard) on a slot of the sequence opens the marks
map, with repeat signs (played twice, three or four times), 1st to 4th endings, Segno, Coda, To Coda, Fine, and D.C. /
D.S., plain, al Fine or al Coda; a repeat can sit inside another, or on a single bar. A panel beside it explains the mark under the cursor, with the keys to use (the
controller's or the keyboard's, whichever you are using), and shows the bars as the song plays them now and as they
would play with that mark. Playback, the MIDI export, a host's bars and play mode all follow them; the screen keeps
one bar for each printed bar, so an edit lands once and plays on every pass. A loop on the sequence plays its slots
straight, for practising one stretch. The sequence's slots and patterns are numbered from 01, so slot 01 is bar 1, as
the score counts.

![The marks map open on the last slot, its help panel beside it: the sequence shows a repeat, a Fine, 1st and 2nd endings and a D.C. al Fine](screenshots/marks.png)

| | |
|---|---|
| ![A piano bar: left hand, a rolled chord, a melody growing louder, a sustain pedal column and a tempo column slowing down](screenshots/piano.png) | ![The PIANO help page: tempo column, pedal column, re-pedal, rolled chords, crescendos](screenshots/piano_help.png) |
| **Tempo and pedal columns** beside the notes: the pedal drawn as a band, the tempo as a line. Here the piece is transposed a tone down (−2, left of the bpm); the piano's top marks show the notes it sends | **The PIANO help page** has each one's keys and controller buttons (F on SOUNDS over Pianoteq) |

## Sounds

Each column sends MIDI on its own channel, so it can play Renoise, Pianoteq, a hardware synth or anything else that
takes MIDI. Instead, a column can play one of the built-in sounds: lead, guitar, bass, clean guitar, fretless, an FM
synth, a "macro" sound with six models, orchestral and choir wavetables, chiptune, keys (harpsichord, organ, piano)
and a drum kit of twelve drums. Each comes with a list of presets to pick from (supersaw, reese, nes pulse,
harpsichord, blast beat…) instead of building a sound, and its own articulations, set per note with an fx: ghost and
slap on the bass, pinch harmonics on the guitar, arpeggios on the chip, flams on the drums. Every sound but the drums has
pads to improvise over too: soft, dark, all at one loudness, some perfectly still, some breathing once in four bars. In the app, a column can
also play any Audio Unit instrument or effect installed on the Mac.

![SOUNDS on the synth, its presets listed at the pad slow tab while the 2-5-1 loop's chord is held](screenshots/sounds_pads.png)

Change the preset, the instrument or the multisample while a chord rings and the new sound fades in over the old one, the same
notes held. CROSSFADE on SOUNDS sets when (off, while hold is on, always) and how long, each up to several seconds: SOUND for another
sound, SETTINGS for a setting you turn, NOTES for one chord into the next. An fx (XF) gives one chord a time of its own
([how it works](manual.md#crossfade-one-sound-into-the-next)).

![A pad giving way to another while the 2-5-1 loop's chord is held: CROSSFADE's drawing big, a dot how far it has come](screenshots/sounds_crossfade.png)

Under the presets is a whole synth, there when you want it: up to four oscillators with unison, FM, wavefolding and a
paraphonic mode; low, band and high pass filters, comb, formant and EQ; three LFOs and three envelopes that can move
almost any setting, as on an Elektron Digitakt; drive, wah, phaser, flanger, a rotating speaker, chorus and a warm
bucket-brigade delay on each sound; and a reverb from a small room to a cathedral. On the SOUNDS page, F opens a page
about the sound under the cursor and what each of its articulations does. Every group is drawn and redrawn as you turn
it: the waves, the filter's curve, the envelopes, the drive, the compressor, the delay's echoes, each drum's ring. While it
plays the drawings move: a dot rides each LFO and envelope, the filter's curve slides, a ball bounces from echo to echo.
Holding D on a setting draws its group big, the part that setting moves lit. Beside each LFO and envelope is the group its
DEST moves, editable right there, its setting's bar marked where the modulation takes it. While you change a setting,
how its drawing was stays under it in grey, "was 1400 Hz → 590 Hz", so you see what the change did. Past a sound's last
page is its signal flow: every block in the order the sound runs through them, from the oscillators through each note's
filter and envelope, the sound's effects, to the master's reverb, EQ, glue, width and ceiling, lit when it does something,
the wires glowing with the sound; D switches a block on or off, moves an effect before or after the filter, or changes it,
its drawing big beside it.

Audio Unit effects play like the built-in ones. On SOUNDS each instrument lists its effects under it, the master too, and
a "+ effect" row puts one in (←→ choose among those installed, D puts it in), after a built-in sound as well as after Pianoteq.
Each opens on a page of its own, edited with the same keys as the built-in settings, the values read as the plugin
shows them (300.0 ms, Gemini, 3.00 s). A Valhalla (Supermassive, Delay, Plate, FutureVerb) is one page: its settings in
columns of groups like a built-in sound's, one group for each panel of its window (MIX, DELAY, FEEDBACK, MOD, EQ), then
what the window doesn't show, and under them a map of where its controls sit, small, the setting you are on lit there too.
Their PRESET walks the preset library installed with them, in its folders, read from the plugins' own files.
A (pad: LB) tapped on any setting, a plugin's or a built-in sound's, locks it, a padlock by it: the presets then leave
it as it is, so the mix (or anything else) stays put while you explore them; A again unlocks it.
Strymon BigSky (its knobs follow the machine picked) and Eventide Blackhole get a map of their controls, arrows going from
control to control, a page of all their settings under the drawing; any other effect gets that page. The plugin's own
window never has to open; the flow page shows where each effect plays.

The built-in delay has faster times (1/64, 1/32, dotted and triplet 16ths and 32nds) and a free time in milliseconds,
out of the song's tempo; TIME lists them shortest first, in straight, dotted, triplet and free. BBD, the delay's
bucket-brigade colour, sits beside DELAY.

The multi sound plays multisamples: instruments recorded note by note at several velocities, in the Elektron Tonverk's
`.elmulti` format, from packs you put in `~/Documents/Noteline/Multisamples` (a folder per pack; many are free, VSCO's
orthestral samples for one). On its MULTI setting D + ↑↓ goes to the next instrument, D + ←→ the next pack, each
ready to play as you land on it; D tapped opens the browser: the packs, their instruments, and what the one you're
on holds (its keys, layers, takes) on the same C1–C8 scale for every instrument. Under the lists, what plays now: the
sample a note picked, big, a playhead running through it for each voice, the velocity layers with the one chosen lit and
the note's velocity marked, and which take of the round robin it is. The piano at the bottom shows the instrument too:
its zones as bars over the keys, and on each recorded key a mark per velocity layer, lit as they play. ESC puts back what
was there, D keeps the new one, X + D moves one you don't want (a failed capture) to a Trash folder beside the packs,
after asking (NO first): nothing is deleted. The Trash is listed under Captured, at the top; X + D on one there puts it
back into Captured. The sample
then goes through the same synth as the others: filters, envelopes, LFOs, effects. SAMPLE sets its TUNE and the part
that plays (START, END); LOOP moves the pack's loop, makes it shorter or longer, crossfades its seam (or loops a sample
the pack doesn't), the points it moves snapped to zero crossings; PLAY sets the direction (reverse loops too), the
Tonverk's five round robins, key tracking and how much velocity changes the level. Holding D on any of them opens a sample
editor: the whole sample, what plays, the loop and its crossfades, and a close-up of the loop's seam or of the start or
end. Nothing clicks: a start or an end inside the sound fades over 2 ms. The song keeps the
instrument's path; the samples stay in your library. Its pad presets hold a chord for as long as you like, and the
`hold_multi` example turns samples that end into ones that don't, as LOOP pad on the SAMPLE page does for what you capture ([how, and where to find free ones](manual.md#multisamples-the-multi-sound)).

The SAMPLE page, above SOUNDS on the page map, makes your own: any instrument the song plays, a built-in sound or an
Audio Unit (a Kontakt patch, Pianoteq), recorded note by note into a multisample the multi sound then plays. Pick one
instrument, or several to layer them into one sound, set the range and how many notes an octave, the velocity layers, round
robins, how long each note is held and rings, a loop found on whole cycles, with the master or dry, normalized or as
played; each group says what it comes to (notes, takes, seconds, megabytes). CAPTURE records them, a plan under the
settings lighting each take on the keys and layers as it is done; it goes to Multisamples/Captured, ready to play.

| | |
|---|---|
| ![SOUNDS page: the macro sound's settings](screenshots/sounds.png) | ![MIXER page: a strip per instrument with live meters](screenshots/mixer.png) |
| **SOUNDS**: every setting of every sound, and CC columns can move them | **MIXER**: levels, pan, reverb, delay, mute and solo |
| ![SOUNDS, the modulation page drawn live: three LFOs and two envelopes, a dot on each where the held chord is now, and beside each the group it moves](screenshots/sounds_live.png) | ![A sound's own page: the guitar's articulations, each explained](screenshots/sound_help.png) |
| **Modulation, drawn live**: each LFO and envelope with a dot riding it, and beside it the setting it moves, moving | **Each sound's own page**: what every articulation does |
| ![SOUNDS, every group drawn while a chord plays: the waves, the filter's curve, the envelope, the drive, the compressor, the delay's echoes with a ball bouncing over them, the step table, a padlock by the delay's MIX](screenshots/sounds_drawings.png) | ![SOUNDS with the cutoff being changed: the filter's response drawn big beside it, the frequencies marked](screenshots/sounds_zoom.png) |
| **Every group drawn, moving**: change a setting and see what it does | **Changing a setting**: its group drawn big, how it was in grey under it |
| ![The signal flow: the lead's blocks in the order it runs them, sources on top, each note's filter and envelope, the sound's effects, the master, lit where they do something](screenshots/sounds_flow.png) | ![The master: reverb, EQ, glue, width and ceiling, each drawn, the glue's dot where the mix sits](screenshots/sounds_master.png) |
| **The signal flow**: what comes before what, lit when it does something | **The master**: reverb, EQ, glue, width, ceiling |
| ![ValhallaSupermassive after the lead on one page: its settings in groups (MAIN, MIX, DELAY, FEEDBACK, MOD, EQ) and its window drawn small under them, DELAY lit in both, a padlock by MIX: locked against the presets](screenshots/sounds_au_supermassive.png) | ![Eventide Blackhole on the master, drawn as its window is: its knobs, ring arcs, the GRAVITY switch](screenshots/sounds_au_blackhole.png) |
| **Audio Unit effects as your own**: Supermassive on one page, its values as the plugin reads them, its mix locked | **Blackhole on the master**: every knob on the keys, no mouse |
| ![SOUNDS on the multi sound: VSCO's upright piano, its keys and waveform drawn over SAMPLE, the zones under PLAY](screenshots/sounds_multi.png) | ![The multisample browser while a chord plays: packs and instruments above, the tuba's key zones on a C1–C8 scale, and below the sample one note picked with a playhead running through it, its velocity layer and round-robin take lit; the piano shows the zones and layers](screenshots/sounds_multi_browser.png) |
| **Multisamples**: Tonverk packs played through the synth | **The browser**: what each holds, and what plays now |
| ![The sample editor while XFADE changes: VSCO's cello ensemble whole, the part that plays, its loop shaded with the crossfade ramps, and under it the loop's end running back into its start](screenshots/sounds_multi_loop.png) | ![The SAMPLE page layering two instruments into one: the synth and the fretless bass picked, the settings in groups (NOTES, VELOCITY, TIME, TAKES, OUTPUT), the capture's progress and the take being recorded, and the plan: 17 notes × 3 layers on the keys, lit as they are done](screenshots/sample.png) |
| **The sample editor**: the loop, its crossfade, its seam close up | **SAMPLE**: any instrument (or several, layered) captured as a multisample |


## Your songs

- **Plain text.** Songs are `.song` files in `~/Documents/Noteline`. You can read them, diff them, and keep them in git.
- **Autosave.** The app saves everything after every key, undo history included, and opens exactly where you left off,
  even after a crash.
- **MIDI export.** EXPORT MIDI on the files page writes a standard MIDI file.
- **Songs to start from.** A drum kit and band demo, a short showcase song, a metal groove, a piano piece and a 2-5-1 to
  improvise over are on the files page, and in its Bach folder all fifteen two-part inventions and all six cello
  suites, on the built-in harpsichord and cellos: turn on the score (R3, or the clef on the PLAY line) to read them as
  printed music while they play. Every song plays on the built-in sounds alone: no plugin or sample to install.
  ([Where the Bach comes from](../noteline-core/songs/bach/README.md).)

