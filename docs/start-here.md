# Start here

Short guides, one for each thing people come to Noteline for. Each step gives the **controller** button first and the
**keyboard** key after it. Back to the [front page](../README.md); every key is in the [manual](manual.md).

**The controller in one line.** A, B, X, Y are the four face buttons. LB and RB are the bumpers on top, LT and RT the
triggers under them. L3 and R3 mean pressing the left or right stick in, like a button. Menu (≡) and View (⧉) are the
two small buttons in the middle. "Hold A + D-pad" means keep A down and press the D-pad.

**Moving around.** The screen is a set of pages on a small map (bottom left): the music (PAT) in the middle, the sounds
above, the PLAY settings below, the tracks to the right. Hold LB and press the D-pad to step to another page (keyboard:
N M , . = left, down, up, right). View opens the help, then the files page, then SETUP (keyboard: `/`).

- [Practise a piece](#practise-a-piece)
- [Improvise over chords](#improvise-over-chords)
- [Make a beat](#make-a-beat)
- [Write a tune](#write-a-tune)
- [Coming from another tracker](#coming-from-another-tracker)
- [With a DAW](#with-a-daw)

## Practise a piece

The fifteen two-part inventions and the six cello suites of Bach come with Noteline, in the **Bach** folder on the
files page.

1. **Open one.** View until the files page shows (keyboard `/` twice), D-pad onto the Bach folder, A to open it, A on a
   piece (keyboard: arrows, then D).
2. **See the score.** R3 shows it under the music, R3 again hides it (keyboard: on the PLAY page, the box with the
   treble clef, D to turn it on).
3. **Hear it.** Menu plays and stops (keyboard Space).
4. **Slower.** On the PLAY page (LB + D-pad down; keyboard M), D-pad right to **bpm** at the right end, then hold A and
   press the D-pad down: 10 slower each time (keyboard: D + ↓). Up again is faster; left and right go by 1.
5. **Loop a few bars.** Put the cursor where the passage starts, hold Y and push the left stick left: the start lock.
   At its end, Y + left stick right: the end lock. Play now goes round between them (keyboard F + I and F + O).
   The same again takes a lock off.
6. **One hand at a time.** Each hand is a column. On the left hand's column, flick the right stick left to mute it
   (keyboard F + M), then play the right hand yourself on your digital piano while Noteline plays the left.
7. **At your own pace.** X and Y together turn on play mode (keyboard H): A plays the cursor's next note, B the next
   notes of every hand, and the music waits for you between presses. Y goes back one note.

**Your digital piano.** Plug it in over USB: it plays right away, through the sound of the column the cursor is on.
SETUP (tap View until it shows; keyboard `/` three times) shows what it sends; set BUFFER to 128 there for the quickest response.

## Improvise over chords

1. **Open "2-5-1 loop"** on the files page (it is also what Noteline opens on the first time): three chords, a pad, a
   bass and a light beat, in C major.
2. **Make the chords ring.** Turn on **HOLD**: hold Y and press L3 (keyboard Y). Chords that go on into the next bar
   aren't struck again; they just keep sounding.
3. **One chord or all three.** On the PLAY page, the first field (**from**): hold A + D-pad to pick "loop bar" for one
   chord going round, or "loop seq" for the three.
4. **Let it wait for you.** Turn on **CUE**: hold LB and press L3 (keyboard F + Y). The music stays on the chord
   until you give the cue, then goes to the next. LT gives the cue (keyboard G), or better, your instrument: on SETUP,
   press A on **SIGNAL** and touch what you want to use, an EWI's thumb plate, a pedal, a key you never play.
5. **Play.** Any MIDI instrument plugged in plays right away.

**Another key.** On the PLAY page, **TRANSPOSE** moves everything up or down in semitones (hold A + D-pad), for a Bb
or Eb instrument or to go round the keys.

**Your own chords.** For now, chords are written note by note: one column per voice, each note a number in the key
(see [write a tune](#write-a-tune)). Changing a column's key (tracks page) moves its chords with it.

## Make a beat

1. **Open "demo"** on the files page: a drum kit and a band.
2. **The drum grid.** Tap RB until the drum grid shows: one lane per drum (kick, snare, hats…), six bars side by side
   (keyboard: tap V).
3. **Move.** The D-pad walks the lanes and the steps.
4. **Add a hit.** A on an empty square puts that lane's drum there. On a hit, hold B and press A to take it away
   (keyboard D to add, Backspace to take away).
5. **Louder or softer.** Hold B and press the D-pad on a hit (keyboard X + arrows).
6. **Hear it.** Menu.

The sounds of each drum (tune, length, punch) are on the sounds page: LB + D-pad up.

## Write a tune

**Numbers, not letters.** A note is written as a number: 1 is the home note of the column's key, 2 to 7 the other notes
of its scale. They always fit the key, and changing the key (the tracks page) moves the tune with it. The small number
after it is the octave. If you'd rather see C, E♭, G: turn on **NOTES** on the PLAY page.

1. **A new song:** on the files page, NEW SONG.
2. **Type a note:** hold A and push the left stick: down 1, left 2, right 3, up 4; with A still held, LB 5, RB 6, Menu 7.
   Keyboard: the number keys 1 to 7.
3. **Change it:** hold A + D-pad: left and right a step of the scale, up and down an octave (keyboard D + arrows).
4. **Longer, louder, off the beat:** hold LT, B or RT + D-pad (keyboard C, X, B + arrows).
5. **Triplets and other divisions:** hold RB and press B, then the D-pad to choose (keyboard: Z + a number, 3 for three).
6. **Chords:** a chord is several columns side by side. Tapping LB on a column links it to the one on its left, so they
   move together.
7. **The sounds:** LB + D-pad up. Each column plays a built-in sound, or goes out as MIDI to your synths.

Everything is saved as you go; undo is RB + L3 (keyboard ⌘Z).

## Coming from another tracker

What is the same: patterns, a sequence of them (SEQ, left), columns scrolling down through time, the cursor and
hold-and-press editing in the M8's style.

What changes:

| In Renoise or the M8 | In Noteline |
|---|---|
| C-4, D#5 | a degree of the column's scale (1–7, flats 2b 3b 5b 6b 7b) and an octave. A chromatic scale is there for absolute pitches, NOTES shows the names |
| lines per beat, ticks, delay column | real time: a beat divides into 1 to 9, any range of rows into any number (tuplets), and any note can be nudged off the grid by a fraction |
| tracks | columns (up to 64, seven on screen), each with a MIDI channel or a built-in sound, its own key and scale |
| effect commands (0Rxx, 0Yxx…) | up to three fx per note, by name: retrigger, chance, key change, bend, glide, roll, arpeggio, articulation |
| automation, M8 tables | CC columns: points with curves between them, sent as CC or moving a built-in sound's setting |
| phrases, chains | views (which seven columns are on screen), chord groups, and on the RHY page chains of one-bar rhythms |
| instruments | SOUNDS: a page per channel's sound, its presets and every setting |

Also: a score under the pattern, four layouts (columns, one column across six bars, the harmony of every column, a drum
grid), plain-text songs, and a [manual](manual.md) with every key.

## With a DAW

There are two ways to use Noteline with other music software:

- **The app's MIDI port.** While the app runs, it is a MIDI input called **Noteline** in any program. Set the same tempo
  in both: the app doesn't follow another program's clock.
- **The VST3 plugin** (install it from the [download](../README.md#get-it)). It follows the host's tempo and
  play / stop, saves the song in the host's project, and plays the built-in sounds through its audio output.

| Host | How |
|---|---|
| Renoise | the plugin, tested (Renoise 3.5, Pianoteq 9): route its MIDI output to another instrument. Steps in the [manual](manual.md#renoise--pianoteq) |
| Bitwig, Reaper | the plugin should work the same way (they pass a plugin's notes on), but is untested: please [tell us](../../../issues) |
| Ableton Live | Live doesn't pass a plugin's notes on: the plugin's built-in sounds play, but for your other instruments use the app's MIDI port |
| Logic | no VST3 in Logic: the app's MIDI port |

Your own Audio Unit synths and effects (Valhalla, Pianoteq…) load in the app, not inside the plugin. Their windows are
the one place a mouse is useful.
