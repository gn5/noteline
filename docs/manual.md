# Noteline manual

Everything in detail: every key and button, the pages, the sounds, Audio Units, songs on disk and timing. The
[README](../README.md) is the short tour.

| | |
|---|---|
| ![Tracks page: views, and each column's type, channel, scale, root, CC, new-note velocity / length and sound](screenshots/tracks.png) | ![Help page: every key](screenshots/help.png) |
| Tracks page (F+4): views, channels, scales, sounds | Help (/): every key, and remapping |
| ![The paper theme: ink on cream](screenshots/paper.png) | |
| Paper theme (F+P) | |

## Build and run on your Mac

1. Install Rust once (if you don't have it): https://rustup.rs
2. In this folder:

   ```sh
   ./run-mac.sh        # builds, wraps it as Noteline.app, opens it
   # or: cargo run --release -p noteline-standalone   (a test copy: songs and session in target/test-songs)
   ```

The first build downloads ten small crates (`midir`, for CoreMIDI, and what it needs) and takes a minute.

**SETUP page (F+8, the app only; in the plugin the host does this)**: on the right, what runs now (device, rate, buffer, device latency, CPU) and APP: the version and build number, when it was built, the commit it was built from (marked when there were changes not yet committed) and that commit's GitHub page (a downloaded release: the release's page), all filled in at every build. On the left, the audio OUTPUT device (system
default or any output; the first time a USB interface such as a Scarlett 2i2 when one is plugged in), its SAMPLE
RATE and BUFFER (frames and ms of latency; what you play on an instrument is heard within about two buffers: on a
Scarlett 2i2 at 44.1 kHz 12 to 24 ms after the key at 512 frames, 4 to 7 ms at 128), the MIDI OUT port (the virtual **Noteline** port, or straight to a
device), MIDI OUT TIMING (on time, or up to 20 ms earlier / later than the sound in 1 ms steps, for gear that is
slow to sound), the INSTRUMENTS plugged in and the CUE (both below). ↑↓ setting,
D+←→ / D+↑↓ choose (from a popup), applied when D is let go and kept in `~/Documents/Noteline/.setup` (by
name, so a device gets its settings back when plugged in again). The lists are read again each time the page
opens. On the right: what runs now and the CPU the sound engine takes. The sample rate is the device's, so it
changes for every app using it (as in Renoise or Pianoteq); an interface's own settings (a Scarlett's gain,
Air, direct monitor) stay in Focusrite Control.

**INSTRUMENTS and CUE (on SETUP).** Every MIDI instrument plugged in has a row, as many at once as you like. They are
found as you plug them in or out, on any page (the status line says "EWI-USB plugged in"), and play at once. The light by the
name flashes when it sends something, and the last message is written at the right ("pitch bend up · 118", "CC 64 · 127",
"note C4 (60) · 88"), so you see what each pedal, wheel or plate really sends. The row's value is where it plays: the
cursor's column (its channel, so it plays the column's built-in sound or goes out on its channel), its own channel, channel
1 to 16, only the cue (it plays nothing, it only gives the cue) or off. Other apps' ports and the IAC bus are listed too, off
until you choose. An instrument unplugged lets its notes go, and gets its setting back when it returns. An Akai EWI and a
Studiologic SL88 start on their own pages (next); the SL88's two side ports, DAW and LINK, start off. A Yamaha
P-45 (listed as "Digital Piano", the name it gives itself) starts on the SL88 page too.

**The EWI and SL88 pages (the app, with sound).** Two live instruments with a page each at the top of the page map, EWI and
SL88, there once the instrument has been plugged in or its page set up. What one plays goes to a chain of its own: an Audio Unit instrument, then any effects. The chain belongs to
the app, not to the song: it is kept in `.ewi` and `.sl88` in the songs folder (the plugins' own settings in `.plugstates`), stays
the same whichever song is open, and no song, undo or unsaved mark ever notices it. Plug the instrument in and it plays; its
plugins are loaded the first time it is plugged in or its page is opened.

On the left of the page: INSTRUMENT (D+arrows another one, → its settings, D its window), its effects (the same pages,
presets, locks and drawings as on SOUNDS; "+ effect" adds one, BKSP takes it out), then ON, TRANSPOSE (semitones), INTO FX (the
level into the first effect), STEPS WAIT, LEAPS WAIT, WHILE MOVING and FX STEP BACK (the EWI's: below), VOLUME, PAN, MAIN REVERB, SEND and MUTE. D flips a switch, D+←→ / D+↑↓ change by 1 / 10, BKSP the
default, ENTER (pad: LT held) plays a test note. On the right: the chain, the notes held (for a transposed one also the
note fingered) and what it sends: breath (CC 2), expression, aftertouch, bend, sustain, whatever moves, then its level.
The notes held show on the piano too.

A patch of your own (whatever you make in a plugin's window) has its own line in INSTRUMENT's list, before the plugins: "emph · Surge
XT" beside the plain "Surge XT". Trying the plugin's presets, another plugin or Noteline's sounds leaves it as it was, after a restart
too; what you change while it plays is kept in it. BKSP on INSTRUMENT takes the instrument out and leaves the patch in the list; BKSP
again right after takes it off the list too.

STEPS WAIT, LEAPS WAIT and WHILE MOVING, on the EWI's page, are a key delay for clean slurs. Fingers never land all at once, so between two notes a wind controller plays
the ones half way for a few thousandths of a second. With these on, a slurred note waits that long, and only the note your fingers settle on is played: STEPS WAIT for
one or two semitones, LEAPS WAIT for a third or more, where most of the notes in between are and the ugliest. WHILE MOVING is for the changes
that go through several: a note that comes while another still waits, or right after one, shows the fingers are on their way, so it waits this long, while a clean change
keeps its own short wait. A note after silence always plays at once. D switches each on (8, 15 and 25 ms: good to start from), D+←→ / D+↑↓ change it (up to 50). For the quickest response bring the steps down, to 0 if you like; if you still hear notes in between, raise WHILE MOVING or the leaps. They are for one note at a time, work with every instrument on the page, plugins too, and are off to begin with. The
EWI's own key delay holds every note back alike: leave that at 0 with these on.

FX STEP BACK, on the EWI's page, keeps a fast line clear in a long reverb: the effects' reverb and echoes drop by that much at each new
note and come back when you hold one or stop. The note itself never changes, nor do the plugin's own settings. Off to begin
with; D switches it on (80 %) and off, D+arrows set how far. It works with any instrument on the page, and with the Valhalla
effects (Supermassive, Delay, Plate, FutureVerb), whose mix the app knows how to take apart; others play on as they are.

**The app's own sounds for the EWI.** D+arrows on INSTRUMENT, "Noteline's sounds" (first in the list, before your patches and the Audio Units):
118 lead sounds made for breath, in place of the plugin and through the same effects after it. The plugin you had stays behind
them, loaded and as it was: D+→ goes back to it (one you only pass on the way through the list doesn't take its place, and one you
replace comes back as you had it, after a restart too).

→ goes into them: all of them on one screen, side by side by family. The arrows go from one to the next, and it is the one that
plays from then on, even in the middle of a note (they fade into each other). ENTER (pad: LT) has a phrase go round while your
hands are on the keys, through every change of sound, until ENTER again or until you blow a note.
PHRASE, under the sounds, says which: the last one you played (it is remembered as you play: at least three notes, over when you
stop for a second and a half), the opening of Bach's first cello suite, a slow line, or one long note.

- A (pad: LB) stars a sound, D (pad: A) goes to the next star: a short list of your own to compare.
- Left stick ↓ (keyboard: I), from any sound: the settings worth a turn, on the one you left; left stick ↑ (O) back to the sounds. Left
  stick ←→ (U / P) goes from family to family, and among the settings from column to column. (↓ from the last sound of a column gets
  there too.) D+←→ / D+↑↓ change by 1 / 10, BKSP gives the sound's own back
  (on the sounds: all of them), A locks one, so every sound you go to has it as you set it.
- Another sound starts as it came, without what you changed in the last one. Two switches at the foot of the settings say otherwise (D flips them):
  KEEP ON ALL SOUNDS locks every setting you changed, so they go along to every sound (the number beside it: how many are locked; "2 of 3": one more
  was changed since, D takes it in; D again lets them all go). KEEP IN THIS SOUND has the sound keep your changes, also those you make later:
  come back to it, after a restart too, and it is as you left it. It has a padlock in the list then, and BKSP on it changes nothing until the switch is off.
  With both, a locked setting goes over a kept sound's own, which is there again once you unlock it.
- In all of them the breath (CC 2) is the volume and opens the filter, and the plate under the thumb (CC 11) pushes the pitch a
  little up, 15 cents at most: rocked, it is the vibrato. BREATH → LEVEL, BREATH → FILTER and PLATE VIBRATO set how much.
  Blown softly, the tone holds steady (a breath that trembles by a step or two isn't heard as a flutter) and a note comes from
  nothing and goes back to it.
- WAVE is what the breath opens, and any of the sounds can have another: *simple* (saw, square, pulse, triangle, sine …), *instrument*
  (violin, cello, flute, clarinet, oboe, horn, trumpet, voices), *bow reed* (a modelled bow or reed) and *noise* (two noises, and a
  plucked string that dies away): D+←→ the kind, D+↑↓ one after the other, while you play. The rest of the sound stays as it is, its filter, breath, amp and echoes.
  SECOND WAVE is the one beside it, SECOND LEVEL how much of it there is (0 %: none, whatever the wave). PULSE WIDTH is for the pulse.
  Most waves are about as loud as the one they replace; the bowed cellos get quieter on another one: VOLUME evens it out.
- ECHO PATCH puts one of the 27 delay patches Allan Holdsworth made for Yamaha's UD Stomp on any of the sounds, in the list's tabs
  (D+←→ the kind, D+↑↓ one after the other, the times of its delays beside each): *lead* 1–9 (still echoes left and right),
  *chorus* 1–12 (swept slowly, for clean sounds and long notes), *swell* 1–2 (loud echoes under slow breath; 2 has the echoes alone,
  without the note) and *echo* (two mics, echo 1–3). ECHOES goes to 100 %: the note against the echoes as he had them, all in all as
  loud as before; less of it, and there is more of the note. ECHO TONE darkens the repeats (100 %: not at all, as he had them). A on ECHO PATCH keeps the patch, and how
  much of it, on every sound you go to; BKSP gives the sound's own echoes back. BODY, beside them, is the amp's guitar body.
- SECOND PATCH puts another of the 27 on top of the first, or the same one again; SECOND ECHOES is how much of it. THE TWO GO says how: "in a row", the second
  repeats what comes out of the first, its echoes too (a wide lead patch into a chorus); "side by side", both repeat the note and not each other, which
  stays clearer. Either way the whole is about as loud as before. ECHO TONE and ECHOES STEP BACK work on both; A on SECOND PATCH keeps it with its amount and its way.
- Echoes blur a line more than anything: the note before still rings under the new one. ECHOES STEP BACK turns them down by that much
  at each change of note, and they come back when you hold a note or stop (0 %: they never do; echoes under 150 ms, which only make a
  note wide, stay). SLUR EDGE starts each slurred note a touch brighter and louder, for a few hundredths of a second; lighter in
  a fast run, and hardly at all after the half-way fingerings a wind controller sends between two notes.
- The reverb is the effects on the left, the same for every sound; FX STEP BACK there does for them what ECHOES STEP BACK does for the echoes.
- They keep their level and their clearness from the lowest octave to the highest, getting brighter evenly on the way up, as a
  piano does (their filters follow the note: KEY, on the SOUNDS page). For a darker or a brighter one: CUTOFF, locked with A it
  holds for all of them.

The families: *saw* (one saw the breath opens, and its relatives), *legato* (sung guitar lines, dark on top, eight echoes side by
side), *soft*, *axe synth* (the horns and reeds of a guitar synth played with breath: two reeds, far horn, shy sax), *smooth*
(round leads with nothing sharp in them), *fusion* (synth solos: glides, sync, wah, rotary), *bowed* (cello, viola, violin and
bass, from a model of a bow on a string: more breath presses the bow), *winds* (reeds, brass, voices; the saxophones and the
clarinets from a model of a reed), *stacked* (a fifth, a fourth, an octave along with each
note), *warm* (six more
around warm saw and hot saw, each with one thing changed: hotter, darker, slurred, echoing), *singing*, matched to recordings of two fusion lead sounds: the *hollow* ones are a sustained guitar (rich low notes, high
ones nearly pure, by the amp's BODY), the *pure* ones a guitar synth (a sine and a saw together: clear,
never buzzy) and *glow*, the warm recipe from anything but a saw (pulses, sines the breath fills in, a horn, a bow). The same sounds are the
instrument **wind** (WND) on the tracks page, where notes sound at full breath unless a CC 2 column gives them some.

Cmd+Z doesn't reach these pages, so a plugin you take out or step past is remembered, as it was set, after a restart too: pick it
again and it comes back so. BKSP on a setting gives back the preset's own value. Program and bank changes the instrument
sends are ignored: the preset is the one picked here.

MAIN REVERB off (to start with): past the main reverb and the master's Audio Unit effects, straight to the master's EQ, volume and glue, so
the instrument sounds as its own plugins make it. On: through them like the song's sounds, with SEND % into the main reverb.
ON off: its plugins are taken out of memory and it plays nothing; on again loads them as they were.

To play a column of the song instead, choose where the instrument plays on SETUP: the cursor's column, a channel, only the
cue, or off. With cue mode on, the cue's signal gives the cue here too.

CUE is what moves the cue mode on (PLAY line, cue). SIGNAL: ENTER or D on it, then touch what you want to use: the first
thing touched is the cue and FROM becomes that instrument; or pick it from the list (D+arrows): pitch bend up (to start with: the
EWI USB's thumb plate as it comes), pitch bend down, aftertouch, any CC, any note, or none. TOUCH: how far it must go: light,
half way, all the way; it counts once, until let go. FROM: any instrument or one of them. While cue mode is on, the signal only
gives the cue (the plate doesn't bend, the key doesn't sound); with it off it plays as usual.

**The RHY page (rhythm practice).** Under SEQ on the page map (RHY): one-bar programs of hits, and chains of them that play
beside the song, to practise placements over any chords. It belongs to the app, not to the song: every song finds the
same pages (the plugin keeps them with the host's project). It only follows the song's tempo and number of beats.

There are eight pages, each with eight chains and 24 bars of its own. On screen: the settings, one bar shown large, the list of pages,
the chains of the page picked, and its bars small. I / O (pad: left stick ↓↑) go round the bar, the chains and the small bars; ←→
also step from the settings to the bar to the pages to the chains, and ↓ past the last chain is the small bars. U / P (pad: left
stick ←→) pick the previous / next chain from anywhere, on from a page's last chain into the next page; 1 to 8 off the large bar one by
its number.

*The pages*: ↑↓ another one (or 1 to 8), → its chains. Each remembers the chain last picked on it. Picking one while the song
plays takes its chain in from the next bar; the arrow in the list marks the page that plays.

*The bar* is the one the cursor is on, wherever you are on the page. Every key of the pattern works in it: D adds a hit, Z + n
tuplets, B nudges, S selects, Cmd+C / V copies (to and from the song's columns too), fx, G hears, Cmd+Z undoes (the page's own steps).
The cursor stays in the bar.

*FOLLOW*, the last of the settings on the left (D on it): while the chain plays, the large bar is always the one that
sounds, and the cursor goes along in it. On the chains and the small bars the cursor stays where it is, and D, G and the others still mean its
step or bar. Off to begin with: the large bar is then the cursor's. The app remembers it, and so does each session.

*The small bars*, 01 to 24, show where the hits fall, the beats as lines under them; those the chain picked plays are bright. The
arrows walk them, each shown large as you come onto it. D puts the bar on the chain's step the cursor was last on; on its +
it adds a step, so D, D, D builds a chain. Z copies the bar to a free one and goes there (a variation to edit; the page needs an empty bar no chain plays), X + D empties it, G plays it
once (while the song is stopped).

*What comes filled* (a page of 24 bars and eight chains from an earlier version stays yours, as page 1). Chains 1 to 8 of each page, the beats
written as 16ths, triplets and so on, x a hit, . a miss:

| Page | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 few, then many | 1 · and of 2 · and of 4 | the Charleston, an 8th later each bar | every five 16ths | every seven | every three | runs to 3, to the barline | dense 16ths | sparse and dense in turn |
| 2 xx. in 16ths | from the 1st 16th | the 2nd | the 3rd | the 4th | a 16th later each bar | running over the barline, three bars round | a bar of it, then only 1 | half a bar of it, half silent |
| 3 16th cells | xxx. the miss moving | only the 2nd, 3rd, 4th 16th | two together, moving | xx.x. running, five bars round | xx.xx.. | tresillo, son clave, tresillo a 16th late | xxxxx. running | all but beat 4, all but beat 2 |
| 4 8th triplets | all of them | xx. the miss moving | only the 2nd, the 3rd | quarter note triplets, the ones between | half note triplets, moving | in fours: xxx. then xx.. | every five, running | short lines |
| 5 16th triplets | a beat of six, moving | an 8th and three, three and an 8th | xx. the miss moving | in fours: xxx. | in fives: xxxx. | runs into 1 | from the "and" onto the beat | two beats, two beats, a bar |
| 6 divisions | 1 2 3 4 3 2 to the beat, a bar each | 1 2 3 4 in a bar, and back | 4 3 4 3 | 3 4 6 1 | fives | 4 5 6 | sevens | half a bar of triplets, half of 16ths |
| 7 lines | two bars each | | | | | | one motif every nine 16ths | four bars |
| 8 silence | 1 every two bars | every four | the last 16th | the 2nd | and of 4, and of 1 | a full bar, 1, silence | an 8th later each bar | a dotted 8th later |

*The chains* have up to 16 steps, a bar each. ←→ the steps, ↑↓ the chains. D + ←→ another bar of the page on the step (↑↓ six further), Z the
same again after it, X + D deletes it, A loops the step or the steps selected with S (A again: no loop), D on + adds the bar you were last on.
Without a loop the whole chain goes round; an empty chain is silent. The arrow marks the chain that plays. Picking another while it plays, or
changing its steps or its loop, counts from the next bar.

*The settings* are the page's, the same for every hit of every bar: ON, SOUND, NOTE, VEL, LENGTH (% of a whole note, as on the pattern), LEVEL,
TICKS (the grid of all the bars, 1 to 9 a beat; hits keep their time) and FOLLOW (above). On a hit, D, X and C with the arrows change NOTE, VEL and LENGTH there
too: every hit changes. SOUND (D held: the list; D + ←→ its two groups) is a metronome's, tick, wood, clave, click or beep, or one of the
twelve drums of the kit, where NOTE picks the drum and its variation as usual. The tick is short, dry and high, and steady from hit to hit;
BKSP brings it back. They are the page's own: the song's drums are not touched. The hits go into the mix at the master, so
the MIXER's master volume turns both. In a build without sounds they go out as MIDI on channel 10 (76, General MIDI's high wood block, unless NOTE says otherwise).

ON (D on it; F + U from any page; the controller's command menu, PLAY, rhythm) makes the chain picked start with the song, on its
first bar, after any pre-roll. Then it goes round in whole bars whatever the song does: one bar looped, locks, repeats. Turned on while
the song plays, it comes in on the next bar; off, it stops at once. A dot by RHY on the page map says it is on. With
cue on, each cue takes the chain to its next step with the song's bar; in the plugin it follows the host. Space on the page plays
and stops the song, as everywhere. Mute, solo, layouts, locks, play mode and the score don't apply there. The MIDI export
leaves it out.

**Timing.** Audio and MIDI come first: a note at time t comes out of the speakers at t and goes out as MIDI for
t, together. Each audio block is placed by CoreAudio's own time stamp plus the device's latency (seamless from one
block to the next); every MIDI message carries its exact time, so CoreMIDI sends it to a port at that moment
(the virtual **Noteline** port hands it over when due, stamped). The screen never makes the sound wait: a frame
only notes its drawing calls with the song locked (~0.05 ms) and makes the pixels after. When the app is busy longer (a
long folder listed, a song saved or loaded), the notes of the next 0.1 s are already known and play on time. Space
starts as soon as the audio can with the first note as exact as the rest: 27 ms after the key at 512 frames, 9 ms at
128. A plugin's setting reaches the plugin within 10 ms of the key. `NOTELINE_TIMING=8` plays a 16th pulse for 8 s with no window,
listens to its own MIDI out and prints how close it keeps time (`NOTELINE_TIMING_WINDOW=1`: with the window
drawing; `NOTELINE_TIMING_BUSY=20`: with the app busy for 20 ms six times a second; `NOTELINE_TRACE=1` prints the same line every 2 s while you play). On this Mac: every time stamp exactly
on the grid, handed over 0.04–0.13 ms after it, no audio block late, also at 4K full screen.

## Hear it in Renoise

The app creates a virtual MIDI output port called **Noteline** (or sends straight to a port chosen on the SETUP page). Each column sends on its own MIDI channel (columns 1, 2, 3 on channels 1, 2, 3 to start with; change them on the tracks page, F+4).

- Quickest: in Renoise, Preferences → MIDI, select **Noteline** as a MIDI input. Notes go to the selected instrument.
- One instrument per track: in each instrument's MIDI settings, set the input device to **Noteline** and the channel to that column’s channel.

## VST3 plugin (tested in Renoise)

```sh
./build-vst3-mac.sh   # builds Noteline.vst3 and installs it in ~/Library/Audio/Plug-Ins/VST3
```

Same screen and keys as the app. It is an instrument plugin with an audio output (the built-in sounds play there; columns without one are silent) and a
**MIDI output** (each column on its own MIDI channel, set on the tracks page). It follows the host: tempo always, and when the
host plays, the tracker plays from the host's bar (bar 1 = first sequence slot, loop range respected).
Space still plays/stops on its own while the host is stopped. The song is saved inside the host's project.

### Renoise → Pianoteq

Tested with Renoise 3.5.4 (Apple Silicon) and Pianoteq 9:

1. Plugins are rescanned at startup; Noteline is listed under VST3 → Guillaume Noell.
2. Load **Pianoteq 9** into one instrument slot and **Noteline** into another (Plugin tab → plugin chooser).
3. In Noteline's Plugin tab, set **MIDI Routing** to the Pianoteq instrument. Renoise asks to move the
   instruments so the source comes first: answer Yes.
4. Leave **Auto suspend** off (the default): with only MIDI columns Noteline's audio is silent, so Renoise would
   otherwise stop running it.
5. In Noteline's window, tick **Enable Keyboard** and click the window once: the keys now go to the tracker.
   Press play in Renoise, or Space in the tracker to play it on its own.

Ableton Live doesn't pass plugins' MIDI output on to other tracks (as far as I know, up to Live 12), so
there only its built-in sounds play; for other instruments use the standalone app's virtual MIDI port into Live.

## Built-in sounds (optional)

Columns can also play built-in synth sounds instead of sending MIDI: synthesis (leads, guitars, basses, keys, pads, strings, choirs, chip, drums) and multisamples.
On the tracks page (F+4), each column's VEL and LEN are what a new note gets when no note above it has any (D+←→ ±1 / a
16th, D+↑↓ ±10 / a beat, BKSP back to the instrument's own: 80 and a 16th, Pianoteq 40 and a beat, set when you pick it; a song
whose Pianoteq columns have none saved loads at those).
The note numbers are drawn in the degree colours of the harmonic view in every layout (the octave stays lavender).

On the tracks page (F+4), the SOUND field (D+←→) picks one per column:

| Sound | What |
|---|---|
| midi | none: the notes go out as MIDI (the default) |
| lead | wide detuned saw lead, a little drive, dotted-8th delay, reverb |
| guitar | double-tracked rhythm guitar: high gain, tight low end, scooped mids, cabinet; short notes chug |
| bass | saw + sub square, gritty, tight |
| clean | chorused pulse-wave fusion guitar for extended chords, soft pluck, a little delay |
| fretless | resonant "mwah" bass with a sine octave below and a slow vibrato |
| synth | FM synth lead: sines with a modulator an octave up, vibrato, delay |
| macro | one sound, six models, few settings that each change a lot (below) |
| wave | orchestral and vocal sounds from wavetables and formant filters: strings, brass, woodwinds, choirs, a voice (below) |
| wind | lead sounds for a wind controller: breath is the volume and opens the filter (the EWI page has them side by side); a bowed-string and a reed model among its waves |
| chip | NES / C64 / Game Boy style: pulse waves with pulse-width sweeps, triangle bass, noise drums, sync, ring, step tables, chords as arpeggios |
| keys | harpsichord, lute, organs, pianos, clavinet, music box, bells |
| drums | twelve kinds, one on each note of the octave (below), each played four ways by its octave |

**Presets**: every sound comes with a list of presets, fixed in the program: you pick one, you never build or save
one. PRESET is the first setting on the SOUNDS page (D+↑↓ walks the list, the list shows while D is held). The
preset's values become that sound's defaults, so everything after it can still be turned, and the song keeps only
what you turned away from the preset (`set 1 bass.preset 3`, then `set 1 bass.drive 30`); BKSP on a setting gives it
back to the preset's value, BKSP on PRESET goes back to the first preset. A new preset starts clean: picking one
forgets the channel's turned settings, except the ones you locked: A (pad: LB) tapped on a setting puts a padlock
by it, and every preset after that leaves it as it is (the delay's mix, the volume…); A again unlocks it. The first preset of each older sound is that sound as it was, so older songs
sound the same.
Each sound's presets come in subgroups (bass: heavy, electric, synth, moving): while D is held the list shows one
subgroup, its tabs above it; D+←→ goes to the previous / next subgroup (its first preset), D+↑↓ walks the presets in
the order the list shows them, on into the next subgroup. A song keeps a preset by its place in the sound's whole list,
so subgroups only change how the list is shown.
Many presets show off a setting described below: MONO (play overlapping notes, they slide), the LFOs on the song's
tempo, TREMOLO, the FM envelope, CRUSH; on the chip STEPS (write a chord in a chord group on the arp ones: it plays as
an arpeggio; play the drum ones as notes around C3–C5), the chip waves, RING and the delay's MODE; for metal the string
wave, DOUBLE, GATE, the kick's CLICK and CHOKE (lead and guitar also have the whammy bar's dive and whammy as
articulations); the newest ones LFO 1–3 and ENV 1–3 (filter swell, s&h lead, auto wah, acid 303, fm wobble…), velocity
and aftertouch (fm vel keys, vel chug, pressure lead: press harder on a held key), the comb, EQ and legacy filters (comb
lead, comb harp, eq twang, legacy fuzz) and BITS / RATE / OVERDRIVE (bit drop, crush wall); then TIMBRE's fold, PD and sub
(fold lead, cz lead, west bass, sub chug, pedal organ), FM's feedback and FM 2 (fb brass, stack bell, tine piano, dx bass,
fm tine), the phaser and the flanger (phase 90, jet wall, phased rhodes, jet clav), RND and the mod wheel (fm dice, human
pluck, wheel lead: move CC 1) and a looping envelope (zap loop).
Each sound but chip, wave and macro has a **fusion** subgroup, sounds that play together: leads (fusion legato on guitar or lead:
smooth and dark, lots of gain with the top taken off, a soft attack so no note sounds picked, MONO so overlapping notes
slide; burn lead hotter; moog solo, the mod wheel bringing in its vibrato; wind synth, opened by aftertouch; scoop lead,
each note scooping up into pitch; gtr synth horn, a guitar synth played like a trumpet; weather lead on synth, long
portamento), wahs (wah lead, wah comp, mutron clav, mutron bass: envelope filters; pedal wah: move CC 1), rotating
speakers (jazz organ, rotary chords, rotary lead: CC 1 switches slow / fast; scream organ fast and driven), chords (fusion
swell, faded in as with a volume pedal, softer notes slower; fusion chords, breakup comp, octave jazz, suitcase with its
stereo tremolo, ob brass, string machine), basses (fusion bass, solo bass, slap fusion with the slap and pop articulations,
odyssey bass, dark fretless) and a fusion kit.
Lead, synth and bass have a **matriarch** subgroup, after Moog's paraphonic Matriarch: saws stacked in octaves and a fifth
(OSC 3, OSC 4) through the 24 dB ladder (low 4), a clean amp, the analog delay's dark, wobbling repeats (four osc lead,
ladder squeal near self-oscillation, stereo ladder with its filters spaced, ladder sync), chords through one filter (para
pad, para brass, para strings, para pluck: play a chord and each new note opens the filter again for all of it; fifth stab,
a fifth on every key), a slowly breathing spaced drone, and basses (ladder bass, deep ladder, ladder pluck, bbd dub bass,
growl ladder).
Synth has an **orchestra** subgroup on the instrument waves, each with its own breath or bow noise, a little drift and a
hall (violins, cellos and tremolo strings in sections of detuned copies, a solo violin with a delayed vibrato, pizzicato, flute,
clarinet, oboe, french horn, trumpet, a brass section; human violin, human cellos and human flute with a player's vibrato,
HUMAN), and a **warm** one (warm pad, analog strings, dream pad, warm brass:
drifting saws through the ladder, the BBD and a long hall). Lead has **voice**: choirs on the voice waves (choir aah, choir
ooh, hum choir), a vocal lead, a talk lead whose LFO walks the vowels, a vowel wheel the mod wheel moves through them and a human vocal
(the vocal lead with a singer's vibrato).
Every sound but the drums has **pads to improvise over**, for a chord that stays there for minutes: soft, with little above
2 kHz, all at one loudness, so you can change pad under a solo. The ones under **pad still** don't move at all: one steady
tone a note, no detune, no vibrato, no chorus (two notes of a chord close together still beat a little against each other,
as they do on any instrument). The ones under **pad slow** breathe: two copies a few cents apart, or the filter (a vowel,
the wave's width) going up and down once in four bars. Put HOLD on (the PLAY line) and the loop doesn't strike the
chord again. The multi sound's four work on any instrument: they loop a sample whose pack doesn't. A sample of a few
seconds that dies away comes back at each turn of its loop, though: for long chords pick one that lasts, such as the Soft
Pads (see Multisamples).

| Sound | Presets, by subgroup |
|---|---|
| lead | **classic**: saw lead · supersaw · square lead · glide lead · octave sub · soaring delay · drift lead · pressure lead · sub lead · wheel lead — **sync**: sync lead · lofi sync — **shred**: solo guitar · shred pulse · mono shredder · shred vib · gated double — **motion**: trance gate · wobble lead · filter swell · s&h lead · zap lead · vowel lead · jet lead — **texture**: comb lead · legacy growl · fold lead · cz lead — **fusion**: fusion legato · moog solo · wind synth · scoop lead · gtr synth horn · wah lead — **matriarch**: four osc lead · ladder squeal · stereo ladder · ladder sync — **voice**: choir aah · choir ooh · hum choir · vocal lead · talk lead · vowel wheel · human vocal — **pad still**: still square · still hum — **pad slow**: slow analog · slow aah |
| synth | **lead**: fm lead · fm brass · fm growl · digi lead · mono fm lead · fb brass — **bell**: fm bell · tubular bell · comb bell · stack bell — **keys**: dx piano · dx e piano · fm vel keys · tine piano — **pluck**: metal pluck · fm pluck — **pad**: glass pad · fm swell pad · phase pad — **motion**: fm s&h · fm wobble · fm dice — **fusion**: ob brass · string machine · weather lead — **matriarch**: para pad · para brass · para strings · para pluck · spaced drone · fifth stab — **orchestra**: violins · cellos · solo violin · tremolo strs · pizzicato · flute · clarinet · oboe · french horn · trumpet · brass section · human violin · human cellos · human flute — **warm**: warm pad · analog strings · dream pad · warm brass — **pad still**: still warm · still glass · still cello · still ooh · still tine — **pad slow**: slow warm · slow tide · slow ensemble · slow bloom · slow vowels |
| guitar | **rhythm**: dual saw · quad wall · square crunch · supersaw buzz · octave heavy · double wall · legacy fuzz · doom swell · fold fuzz — **chug**: tight chug · thrash scoop · djent · chainsaw · string chug · vel chug · sub chug — **texture**: sync growl · stutter wall · lofi crunch · auto wah · crush wall · phase crunch · jet wall — **lead**: harmony lead · mono lead gtr · string lead · pressure lead — **fusion**: fusion legato · burn lead · pedal wah · rotary lead — **pad still**: still ebow — **pad slow**: slow ebow |
| clean | **chorus**: chorus pulse · glassy arp · 80s chorus · 12-string · tremolo amp · vibe · volume swell · phase 90 · flanged clean — **warm**: jazz warm · nylon pluck · baroque lute · comb harp — **pluck**: funk stab · bell pluck · 8-bit clean · funk wah · eq twang · human pluck — **fusion**: fusion swell · fusion chords · breakup comp · octave jazz · rotary chords · wah comp — **pad still**: still ebow · still amber — **pad slow**: slow chorus · slow swell |
| bass | **heavy**: grit saw · metal growl · crushed bass · doom fuzz · vel growl — **electric**: pick bass · finger bass · string bass · comb pluck — **synth**: reese · fm growl · sub · nes triangle · square punch · fm slap · mono slide · reese drift · sub reese · west bass · dx bass — **moving**: acid · wobble bass · acid 303 · s&h bass · phase bass — **fusion**: fusion bass · solo bass · slap fusion · mutron bass · odyssey bass — **matriarch**: ladder bass · deep ladder · ladder pluck · bbd dub bass · growl ladder — **pad still**: still low — **pad slow**: slow low |
| fretless | **electric**: fretless · jaco mwah · chorus fret · metal fretless · mono fretless · mwah sweep · dub sub · sub fretless · phased fret — **upright**: warm upright · upright comb — **solo**: fusion lead · fm fretless · pressure solo — **fusion**: dark fretless — **pad still**: still round — **pad slow**: slow round |
| chip | **nes**: nes pulse 25 · nes square · nes pulse 12 · nes lead · nes pluck — **bass**: tri bass · hit bass · nes tri bass · sub pulse — **sid**: c64 pwm · c64 sync · synced pwm · sid squelch · sid ring · sid saw+tri · sid pulse+tri · ring sweep · vib pulse — **lead**: gameboy wave · chip pluck · vibrato lead · gated pulse · crushed pulse · portamento · fm chime · echo lead · echo steps · wah pulse · duty wobble · late vib lead · bit drop · jet pulse — **sfx**: zap fx · metal buzz · explosion · laser · coin · power up · s&h bleeps · laser env · zap loop — **arp**: chord arp · chord arp 32 · chord up down — **drums**: tri kick · nes snare · nes hat · nes open hat · nes crash · nes noise — **pad still**: still nes tri · still square — **pad slow**: slow pwm |
| keys | **early**: harpsichord · lute stop · clavinet · comb clav · jet clav — **organ**: church organ · rock organ · leslie organ · organ perc · pedal organ — **piano**: piano · e piano · fm e piano · lofi piano · wurli trem · eq piano · phased rhodes · fm tine — **mallet**: music box · bells · fm marimba · vibraphone — **fusion**: suitcase · mutron clav · jazz organ · scream organ — **metronome**: tick · wood block · clave · click · beep — **pad still**: still flutes · still pipes · still reeds — **pad slow**: slow harmonium |
| wave | **strings**: strings · slow strings · pizzicato · staccato str · epic strings — **brass**: brass · soft horn · brass stab · cinematic horn — **winds**: flute · clarinet · oboe — **choir**: choir aah · choir ooh · voice · epic choir · dark choir · 8-bit choir — **pad**: glass pad · synth pad — **pad still**: still horns · still winds · still bells — **pad slow**: slow section · slow oohs · slow choir · slow glass |
| wind | **saw**: breath saw · warm saw · early saw · twin saw · wide saw · octave saw · saw square · singing saw · hot saw · drift saw · slow saw · super saw — **legato**: legato lead · liquid lead · violin lead · chorus lead · echo swells · solo voice · outside lines — **soft**: sine lead · ocarina · triangle lead · round saw · soft pulse · dream lead — **axe synth**: axe horn · axe pulse · soft brass · glass lead · vocal lead · two reeds · bassoon · far horn · sad horn · a tone apart · panned pair · amped synth · shy sax · ballad flute · tine lead — **smooth**: velvet lead · cream lead · silk lead · late night · neck pickup · round solo · honey lead · smoke lead · warm wire · moon lead · felt brass · amber lead — **fusion**: ladder glide · three osc solo · biting solo · square solo · sync solo · eighties wind · wah solo · talking solo · rotary solo · fuzz solo · phased solo · reedy solo — **bowed**: suite cello · dark cello · close cello · slow bow · solo viola · solo violin · bass bow · old viol · cello pair · cello octaves · cello choir · cello lead · viola echoes · bowed saw · glass bow — **winds**: soft horn · trumpet · flugelhorn · saxophone · clarinet · flute · oboe · dark tenor · soprano · bass clarinet · wood pipe · hum · sung aah — **stacked**: fifths · fourths · fourths wide · octaves · ninths · minor thirds · sub saw — **warm**: ember saw · hotter saw · darker saw · ember echoes · slurred saw · hot echoes — **singing**: hollow lead · hollow saw · pure saw · pure lead — **glow**: warm pulse · hot pulse · pulse echoes · hot square · warm sine · folded sine · hot horn · hot bow · warm string |
| macro | **lead**: classic · sync scream · phase lead · 8-bit lead — **pluck**: harpsichord · kalimba · fm bell — **pad**: supersaw pad — **bass**: fold bass — **pad still**: still fold · still phase · still fm — **pad slow**: slow fold |
| drums | **rock**: classic · arena — **metal**: tight metal · blast beat · doom · crushed metal · click metal — **electronic**: industrial · synthwave 80s · 808 machine — **lofi**: 8-bit chip · lofi crush · 8-bit crushed — **fusion**: fusion kit |
| multi | **plain**: init · pluck · swell — **filter**: dark · sweep — **colour**: tape · lofi · reverse — **space**: space — **pad still**: still · still dark — **pad slow**: slow · slow haze |

**Articulations**: the ART fx on a note (below, in the fx keys) changes how that one note is played, and each
instrument has its own list. A note without one plays plain; a note whose articulation its instrument doesn't have
(after a sound change) plays plain too, and the status line says so. In a chord group the whole chord shares it.

| Sound | Articulations |
|---|---|
| lead | legato · slide in · fall · vibrato · octave · fifth · trill · pinch · dive · whammy |
| wind | legato · slide in · fall · vibrato · octave · fifth · trill · pinch · dive · whammy |
| synth | staccato · stab · swell · bright · octave · legato · vibrato |
| guitar | pinch · harmonic · scrape · staccato · slide in · fall · tremolo · octave · dive · whammy |
| clean | harmonic · staccato · slide in · hammer-on · tremolo · accent · thumb |
| bass | ghost · accent · slap · pop · slide in · harmonic · octave · fall |
| fretless | slide in · vibrato · harmonic · legato · ghost · swell · fall |
| chip | arp major · arp minor · arp power · arp octave · arp sus · arp dim · zap · blip · vibrato · slide in · trill |
| keys | staccato · accent · soft · percussion · octave · sforzando · legato |
| wave | pizzicato · staccato · marcato · sforzando · swell · legato · tremolo · trill |
| macro | staccato · accent · legato · slide in · soft · dark · fall · trill |
| drums | ghost · accent · flam · drag · buzz · rim · choke · soft |

Legato (and hammer-on) plays no new attack when a note is still sounding on the channel: it slides over. The arps
run up their chord in 16ths of a few milliseconds each, chip style. `SOUND=bass cargo run --release -p noteline-synth
--example preset_tour` plays a sound's presets and then its articulations into `target/frames/preset_tour_bass.wav` and
prints their levels.

**macro** is made for exploring without fine-tuning. MODEL picks how it makes sound, and two macros,
TIMBRE and COLOR, move it a long way. MOVE lets the envelope push TIMBRE at each note (negative: it rises), velocity
brightens it, CRUSH lowers the sample rate and bit depth. CC 74 drives TIMBRE, CC 71 COLOR, CC 70 CRUSH, CC 79 MOVE,
so a CC column can play them. ATTACK fades a note in, up to two seconds.

| Model | TIMBRE | COLOR |
|---|---|---|
| fold | how hard a sine is folded: soft → snarling | symmetry: hollow at 50 %, buzzier either side |
| phase | bends a sine into a saw (Casio-style phase distortion) | fades in the resonant shape, whose peak TIMBRE sweeps: a filter sweep without a filter |
| fm | 2-operator FM index: pure → bell → metal | the ratio: ½ 1 1.5 2 3 3.5 4 5 7 |
| pluck | a plucked string's brightness | where it is plucked: near the bridge (thin) → the middle (hollow) |
| sync | hard sync: the hidden oscillator's ratio, the tearing sweep | saw → square |
| swarm | seven detuned saws across the stereo field: the detune | an octave above fading in |

![the macro sound on the SOUNDS page](screenshots/sounds.png)

**wave** plays twelve tables: strings, slow strings, pizzicato, brass, soft horn, flute, clarinet, oboe, choir aah,
choir ooh, voice and glass pad (TABLE; its first twelve presets are these, the rest set them up further). Each reads a wavetable (seven spectra, built in code when
it first plays, each from dark to bright, with no harmonics above what a note can carry, so high notes stay clean),
swells and drifts through it over the note, and plays it as an ensemble of up to five detuned copies across the stereo
field; the choirs and the voice go through formant filters at a vowel's resonances (a o u e i), the voice's moving
from aah to oh as it sings. The settings move a preset rather than build one, and each is worth sequencing with a CC
column:

| Setting | What it does | CC |
|---|---|---|
| TABLE | which one (D+↑↓ walks them) | |
| MORPH | darker or brighter frame of its wavetable: a softer or harder bow, breath, lip | 79 |
| BRIGHT | the filter, three octaves down or up | 74 |
| VOWEL | the choirs' and the voice's vowel (left: aah, right: ee); on the others it fades formants in: strings that talk | 71 |
| ENSEMBLE | how wide the section is: 0 one player, 200 % a wide, detuned crowd | 77 |
| ATTACK, RELEASE | the preset's own, shorter or longer | 73, 72 |
| VIBRATO | the preset's own, less or more | 1 |
| HUMAN | a player's vibrato: each note its own, wandering (see the tonal sounds' VIBRATO) | |
| GLIDE | between legato notes | 5 |
| DRIVE, CRUSH | the amp from clean to clipped (at about the same loudness), lower rate and bits | 70 |
| VOLUME, PAN, DELAY, REVERB, COMPRESS, CHORUS | the mix | 7, 10, 94, 91, 87, 93 |


**drums** has a kind of drum on each note of the octave, typed as the degrees of the C chromatic scale a drum
column starts in. Its octave picks the variation: the kit's own octave (octave 2, MIDI 36–47), one below, one or two
above. Notes further out play the nearest.

| Degree (note) | Kind | Octave 1 · 2 (own) · 3 · 4 |
|---|---|---|
| 1 (C) | kick | sub kick · kick · tight kick · beater |
| 2b (C#) | stick | low block · cross stick · high block · claves |
| 2 (D) | snare | fat snare · snare · rimshot · brush |
| 3b (D#) | clap | room clap · clap · snap · tight clap |
| 3 (E) | tom | floor tom · low tom · mid tom · high tom |
| 4 (F) | conga | low conga · high conga · bongo · timbale |
| 5b (F#) | ride | ride wash · ride · ride bell · ride ping |
| 5 (G) | hat | pedal hat · closed hat · open hat · half-open hat |
| 6b (G#) | shaker | long shaker · shaker · tambourine · tambourine roll |
| 6 (A) | china | big china · china · small china · stack |
| 7b (A#) | bell | low cowbell · cowbell · agogo · triangle |
| 7 (B) | crash | big crash · crash · splash · choked crash |

A closed hat chokes an open one; the other kinds ring on under each other. `cargo run --release -p noteline-synth
--example drum_tour` plays them all into `target/frames/drum_tour.wav`. Songs from before 2026-11-20 used 4 for a
high tom and 6 for the open hat: those now play a conga and a china.

A sound plays a whole MIDI channel: columns on the same channel share it (two columns of power-chord notes
on one guitar channel). One reverb for everything (five types on the master); distortion and delay per channel.
A new install starts with the **2-5-1 loop** and a short tour. **demo**, on the files page, is on the drum grid: twelve drum columns, one for each kind of
the kit, in two views of six, six bars over four patterns at 100 bpm (a groove, a break with triplets and a tom fill, a
half-time bar, a fill), using the variations and some nudged ghost notes. A third view (O twice) is a band over it in
D minor, seven columns: bass, a clean arpeggio, three-voice wave strings (a chord group), a macro lead and a wave choir (choir aah),
made to be seen in the harmonic view (V). **showcase** is a short song in E minor at
140 bpm for the built-in sounds, seven slots (intro, verse, verse, chorus, verse, chorus, bridge) over four patterns, 13 columns in three views
(U / P): the band (drums, power chords, bass, lead), the harmony (a clean arpeggio, a three-voice synth pad chord, fretless,
bass) and the melodies (the lead, the CC sweeping its filter, arpeggio, fretless). The bridge turns every pitched column to
G major with a key fx on its first note; the loop back starts in E minor again. **metal demo** is one bar of kick gallop,
snare, crash and hats, power-chord chugs, bass and a lead. **2-5-1 loop** is three bars to improvise over, C major at 92 bpm:
Dm9, G13, Cmaj9, one chord a bar held all through it (a soft pad in four voices without the root, the bass on the root), under
a plain rock beat. With hold on (Y), PLAY from loop bar holds one chord and its bass at a steady level until you stop;
loop seq goes round the three, the notes two chords share ringing through (only one voice moves from Dm9 to G13). C major fits
all three bars.

**SOUNDS page (F+6)**: each instrument (a channel playing a built-in sound) and the MASTER on the left,
its settings on the right in groups. Every sound starts with PRESET (drums: in KIT). Tonal sounds (fourteen groups,
five to a line):
VOICE (PRESET; MONO: one voice at a time, a note played while another is still held slides into it in GLIDE time
without a new attack, and letting go goes back to the key still held, so overlapping notes make legato runs and trills;
GLIDE; UNISON: 1–7 detuned copies; CRUSH: lower rate and fewer bits), OSC (wave: saw, square, pulse, triangle, sine, and the
chip waves: NES TRI the NES triangle with its 32 raw steps, NOISE the NES noise (a hiss whose colour the note sets: higher
notes hiss brighter), METAL its short mode (a buzzing, metallic noise that plays the note), SAW+TRI and PULSE+TRI the C64's
combined waves (thin, gritty), and STRING: a plucked string (Karplus-Strong), struck at every note, brighter the harder it is
picked and darker under palm mute, ringing down on its own however long the note is held; PULSE WIDTH sets where it is
plucked: low near the bridge, twangy, 50 % in the middle, hollow; then ten instruments: VIOLIN, CELLO, FLUTE, CLARINET,
OBOE, HORN, TRUMPET and three voices AAH, OOH and HUM, each a source (the bow's saw, the reed's odd harmonics, the voice)
through the body of the instrument, whose resonances stay where they are whatever note is played, as on the real one: a
high note still sounds like a violin and a voice, not sped up; OSC 3 can play them too; pulse width, detune, stereo width, DOUBLE: double tracking,
the part on the left and a second take on the right about 16 ms late, its timing drifting slowly as two real takes
do, the metal wall of guitars from one column), OSC 3 (wave, level, octave, NOISE, RING: the main wave
multiplied by OSC 3's, the C64's ring modulation: metallic, bell-like, at 100 % two sines an octave apart give the
octave and the sum), PITCH (SYNC: hard
sync, semitones, and SYNC ENV that many more at the start, falling with the filter envelope; ENV and ENV TIME: the note
starts that many semitones off and falls onto its pitch: zaps, kicks, blips), FILTER (low / band / high / notch / peak; LOW 4: a 4-pole low pass, twice as steep, the
resonance on its first half; LEGACY LP / HP: a driven, rounder low / high pass that screams before it whistles; COMB + / −:
a short echo tuned to the cutoff with RESONANCE as its feedback, + rings at the cutoff and all its harmonics (a plucked,
metallic tone), − an octave under the cutoff, odd harmonics only (hollow, like a clarinet: set the cutoff an octave above the note, with KEY 100); EQ: a bell at the cutoff, RESONANCE its gain, 50 % flat, 0
cuts 18 dB, 100 boosts 18 dB; cutoff, resonance, envelope), FILTER 2 (as on Elektron's synths: each voice's second filter, a high pass at BASE and a low pass
WIDTH octaves above it, so the two make a band; 20 Hz and 10 octaves: open. ROUTE post puts it after the filter, bounding
what comes out; pre before it, as the Digitakt has it, so it shapes what goes in: with the legacy types, which drive their
input, that is a different sound, with the others hardly. KEY: the filter follows the note, 100 % an octave an octave from
middle C, so high notes stay as bright as low ones (FILTER 2 stays put). ENV DELAY: the filter envelope waits that long
before it opens. ENV RESET off: a note played while another still sounds carries on that one's filter envelope instead
of starting it again, so fast notes don't each get the opening sweep),
ENVELOPE (attack, decay, sustain, release, SLUR EDGE: a slurred note starts a touch brighter and louder; TREMOLO: the VIBRATO group's LFO dips the level, full at the strike: at 100 % and a 16th it
chops held notes into a trance gate), VIBRATO (the sound's own LFO, as before; TEMPO: free, the LFO at RATE in Hz, or a note value of the song's tempo
from 1/1 to 1/16 with triplets and a dotted 8th, restarting with each note; RATE, DEPTH: the vibrato (it comes in after a quarter
second and carries on over legato and MONO notes), HUMAN: a player's vibrato rather than an LFO's (each note its own rate,
depth, onset and phase, the rate and depth wandering while it holds, a little slow at first and swelling in smoothly; 0: the
plain one, every note alike), PWM: the pulse width swept,
FILTER: the cutoff wobbled, e.g. 1/8 for a wobble bass), FM (amount, ratio, ENV and ENV TIME: that much more FM at the
strike, gone in that time: e-piano barks, bells, plucks; FEEDBACK: the FM sine bends its own phase, from a sine to a
saw-like wave to noise, as on the DX7), STEPS (how the old chip drivers shaped a sound: TABLE picks a
fixed list of steps, one taken each step, for the level, the pulse width, the pitch, the filter and the wave: pluck, settle,
swell, duty sweep (the NES "pew"), duty wobble, tremolo, late vibrato, arp major / minor / octave, tri kick, snare, hat, open
hat, crash, explosion, laser, coin, power up, hit bass (a noise hit, then the note: drums and bass on one channel), metal
buzz, squelch (the C64 bass's falling filter), wah, echo; SPEED: a step each 60 Hz, 50 Hz or 120 Hz frame, or a 16th, 32nd,
16th triplet or 64th of the song's tempo (the articulations' arpeggios step at it too: at 60 Hz as before); CHORD: the
notes held together on the channel play one at a time on one voice, a step each, up, down, up and down or in the order
played, so a chord written in a chord group comes out as the chip arpeggio, and a key going down while it plays joins the
turns; NES: pitches as the NES's timer plays them (high notes a little out of tune, as on the console) and its mix, where
loud voices squash each other a little), AMP (drive, tight low end, mids, presence, cabinet; BODY: a guitar's body, off, dark, round, guitar, light or open: full up to about 1.2 kHz whatever note is played, then suddenly less, so low notes are rich and high ones nearly pure), CHORUS, DELAY (mix,
feedback up to 105 % (over 100 the repeats grow: with BBD's DRIVE they sing and stay, without it they are held just under),
time synced to the tempo, or free (TIME: straight 1/64, 1/32, 1/16, 1/8, 1/4, 1/2; dotted 32nd, 16th, 8th, quarter;
triplet 32nd, 16th, 8th, quarter, half; free, FREE's 1–2000 ms whatever the tempo, from a short doubling to a slap; while D
is held the list shows them in those four tabs, D+←→ the next tab, D+↑↓ the next time), MODE: ping-pong (the repeats bounce left and right), stereo (each side repeats on its
own side), mono (the repeats in the middle: with no feedback, the FamiTracker echo), eight lines (eight delays side by side, none feeding another: four short ones that make the note wide, four long ones that each repeat on their own; TIME is the longest, a second at most, and the others keep their share of it: how Allan Holdsworth set his) or eight chorus (the same, all swept slowly, for clean sounds; BBD's TONE darkens both, WOW sweeps them deeper), or one of 27 delay patches (below); the delay
patches are those Allan Holdsworth made for Yamaha's UD Stomp (lead 1–9, chorus 1–12, swell 1–2, two mics, echo 1–3), up to
eight delays side by side with the times, feedback, levels and sides Yamaha published: TIME, FREE, FEEDBACK, SPREAD and DRIVE
say "patch", as it has its own, MIX 100 is the note against the echoes as he had them (picking one while MIX is at 0 puts it there), TONE darkens
the repeats and WOW sweeps them deeper; BBD's STEP BACK turns the late echoes down at each new note and back up on a held one, 70 % on the breath sounds, off elsewhere (how fast and how deep the choruses are swept isn't published in Hz or ms, so that is a guess);
CHORUS and DELAY start with ON, D tapped switches the effect off and on with its
settings kept; the dot by the group's name says which: filled on, a ring off) and MIX (volume, pan, reverb, compression, GATE: a noise gate after the amp, closing under a threshold that rises
with it (about -70 dB to -20 dB): hiss and tails go, the chugs stop dead between notes), FX (as on Elektron's Digitakt: BITS fewer bits, gritty; RATE the sample rate
reduced, aliasing, hollow; OVERDRIVE a warm drive; each with a ROUTE: post, after the filter on the whole channel, or pre,
before the filter on each voice, so the filter tames what they add). A tonal sound has three pages (the cursor going down
past a page's last line turns it, and U / P (pad: left stick ←→) turn them directly, each page keeping where the cursor
was; I / O (pad: left stick ↓↑) go to the next / previous sound, the cursor staying on the same setting when it has one;
the top right corner says which page and what is on the next). Page 1 ends with AMP, CHORUS, DELAY, BBD right beside it
(it colours the delay: see below) and MIX; FX sits on page 2, after BREATH. Page 2 starts with TIMBRE
(FOLD: the main wave into a wavefolder, more harmonics as it goes up, the West-Coast sound without a filter; PD: its phase
bent as on Casio's CZ, a sine leaning over into a saw: best on sine and triangle; SUB, SUB OCT, SUB WAVE: a square, sine,
triangle or saw one or two octaves under the note, untouched by FM, sync and FOLD), FM 2 (a second FM sine: AMOUNT, RATIO,
ROUTE stack: it bends FM's sine, a chain of three as on a DX, nothing when FM's AMOUNT is 0; parallel: it bends the
oscillators beside FM; ENV and ENV TIME as FM's: a very high ratio and a very short time is an e-piano's tine), PHASER
(MIX, RATE, DEPTH, FEEDBACK: six all-pass stages swept wide, after the amp) and FLANGER (MIX, RATE, DEPTH, FEEDBACK, negative
for the hollow jet, TIME the shortest delay) and WAH (MIX; SENS: how far the channel's loudness opens it, the
envelope filter on clav and bass, 0 for a pedal alone; BASE, RANGE in octaves above it, RESONANCE; MODE band or low pass,
opening (up) or closing (down) as it plays louder; send the mod wheel, a CC 1 column or an LFO to DEST wah and it is a pedal
wah: 0 at BASE, 100 % at the top of the RANGE; it sits before the amp, as a pedal), on one line; ROTARY under them (a rotating
speaker after the chorus: MIX, SPEED 0 slow .. 100 fast, DEPTH, WIDTH: a horn for the highs and a drum for the lows spinning,
pitch and level swinging between two mics; the rotors take a second or more to get up to a new speed, so the mod wheel sent to
DEST rotary switches it as an organist would), then OSC 4 (LEVEL, WAVE saw, square, pulse, triangle or
sine, INTERVAL in semitones from the note: 7 a fifth, 12 an octave, -12 under; FINE in cents: a fourth oscillator as on the
Matriarch, through the same FM and pulse width as the others), PARA (in STEPS, beside CHORD; on: the voices go through the channel's one filter,
which the newest note drives: its cutoff, its key tracking, its envelope, so each new note opens the filter again for the whole
chord, as on a paraphonic synth; each note keeps its own level envelope), F SPACING (in MIX: the left filter half that many octaves lower,
the right half higher, the Matriarch's stereo filters, also without PARA) and BBD (the delay as a bucket-brigade chip, when
DELAY's MIX is up: TONE 100 % clear, lower each repeat darker; SPREAD the right side's time up to half as long again; WOW the
time wobbling a few milliseconds, the repeats bending in pitch; DRIVE the chip's saturation inside the loop: the repeats
warm up and thicken as they go round, and with FEEDBACK over 100 % they build into a held, singing tail that never runs
away; with BBD on, changing the delay's TIME glides it, the repeats sliding in pitch as on a tape or analog delay) and
FORMANT (a vowel put on any sound, four resonances of a singing voice after the channel's mix: MIX, VOWEL a, o, u, e or i,
SHIFT moves them up or down to 12 semitones, a smaller or larger throat, RESONANCE how sharp they are; send an LFO, an envelope
or the mod wheel to DEST vowel and it sweeps from one vowel to the next: a talking lead); under that DRIFT (each voice's
pitch and filter wandering slowly on their own, as on an analog synth whose oscillators never quite sit still: PITCH up to
about 15 cents either way, FILTER, SPEED; PHASE fixed starts every note's waves the same, random each anew, so no two notes
strike alike) and BREATH (air on each note: noise through a band pass at TONE, FOCUS from a wide hiss to a narrow, whistling
band, KEY how far TONE follows the note, and its own ATTACK, DECAY and SUSTAIN, so a flute's chiff or a bow's scrape comes at
the start and settles under the note; DEST breath moves it), with CROSSFADE, MOD and MOD 2 (below) at the end of that line. Page 3
is the modulation page: LFO 1, LFO 2 and LFO 3 (three more
LFOs, each sent anywhere: DEST pitch (an octave either way at 100 %), fine pitch (a semitone), pulse width, detune, osc 3,
noise, ring, sync, fm, cutoff (4 octaves), resonance, base, width, level, pan, bits, rate, overdrive, the depth of
another LFO, attack, decay, release (the level envelope's times: 16 times longer or shorter at 100 %: notes struck harder
open slower, or end sooner), fm 2, feedback, fold, pd, sub, wah (its pedal), rotary (its speed), vowel (FORMANT's vowel) or breath (BREATH's level) (LFO 2 and 3 can move LFO 1's, LFO 3 LFO 2's: a vibrato that swells and fades); SHAPE sine, triangle, square,
saw (falling), ramp (rising), exp (a fast fall), random (a new value each cycle, held: sample and hold); MODE free (runs on
its own, never restarted: all notes share it), trig (each note starts it at the top), hold (runs free, each note keeps the
value it found when it started), one (one cycle with the note, then stops: with ramp or exp an extra envelope), half (half a
cycle, then stops); SPEED 4 bars to 1/32 of the song's tempo (dotted and triplet values too), or 0.1 to 30 Hz; DEPTH -100
to 100 %; FADE in or out over up to 4 s from the note's start), each with its target beside it (see below). MOD (BREATH DEST / DEPTH on the wind sound: the breath sent anywhere too; VEL DEST / DEPTH: how hard the note is struck sent
to any of the same places, e.g. the cutoff for notes that are brighter played harder; AT DEST / DEPTH the same for
aftertouch: channel pressure, or a key's own pressure, from a MIDI keyboard played into the tracker) and MOD 2 (KEY DEST / DEPTH: the note, from middle C, four octaves either
way the whole depth: notes brighter or shorter the higher they are; RND DEST / DEPTH: a new random value at each note, held
while it sounds, so no two notes are quite alike; WHEEL DEST / DEPTH: CC 1, the mod wheel (a CC 1 column, or a keyboard's
wheel through MIDI in): while it has a DEST, CC 1 no longer moves VIBRATO). Under the LFOs on page 3: ENV 1, ENV 2 and ENV 3 (three more envelopes,
each struck with the note and let go with it: DEST any of the same places (an envelope can move any LFO's depth: a
vibrato that comes in as the envelope rises), ATTACK, DECAY, SUSTAIN, RELEASE, DEPTH -100 to 100 %, LOOP (on: while the note is held, the envelope starts its attack again each time
it reaches its sustain, a one-way LFO with its own shape): on pitch, a drop or a
rise into each note; on the cutoff, a filter sweep of its own shape; on pan, notes that swing across). All of it is off until DEST is set, so older songs sound as they did. Drums: one group for each of the twelve drums (KICK STICK SNARE CLAP TOM CONGA RIDE HAT SHAKER
CHINA BELL CRASH, seven to a line, in their drum grid colours), each with LEVEL, TUNE, DECAY, its own DRIVE and its own DELAY send
(the kick also PUNCH and CLICK, the beater's click on top for fast double bass, the snare SNAP); KIT (the preset, the kit's amp drive and tone, the delay's time, feedback and MODE, CRUSH, CHOKE: cymbals choke
each other, a ride or china cuts a ringing crash short and so on, as a drummer grabbing it) and MIX (with
compression). On a drum's group a line underneath names its four variations by the note that plays each (HAT: 51 pedal hat,
52 closed hat, 53 open hat, 54 half-open hat). Master: REVERB (ON; TYPE room, the reverb as it always was, plate, a bright, dense plate with no early echoes, hall, a
concert hall's long, smooth tail, chamber, a small, warm room, or cathedral, a very long, darker one; SIZE how long it
rings; DAMPING how fast the highs die; PREDELAY up to 200 ms before it starts, so the note stays clear in front of its
space; MOVEMENT the tail's slow shimmer, keeping long tails from ringing metallic; WIDTH from mono to full stereo; LOW CUT the
lows kept out of it, so it doesn't muddy the bass; LEVEL), EQ (LOW and HIGH: two gentle shelves, ±12 dB, at LOW FREQ and
HIGH FREQ: the whole mix warmer, brighter or less boomy), GLUE (AMOUNT: the bus compressor that pulls the parts together;
ATTACK: how fast it grabs, slow lets the drums' hits through; RELEASE: how fast it lets go, fast pumps; RATIO: how hard it
squeezes past its threshold) and MASTER (VOLUME; WIDTH: 0 mono, 100 as it is, up to 200 wider; CEILING: the soft limiter's
top, down to -12 dB, so the loudest peaks round off there instead of at full scale). In that order: the dry sounds and the
reverb summed, then EQ, VOLUME, GLUE, WIDTH, CEILING. EQ, WIDTH and CEILING change nothing at their defaults. ↑↓ pick an instrument, → into its settings (arrows walk them), D+←→ change by one step,
D+↑↓ by ten (frequencies and times step by ratio), Backspace back to the default (on the list: all of the
instrument's), ENTER (pad: LT held) plays a test note while held (a drum's setting plays that drum; each drum group names the note it is on, e.g. SNARE 22, as typed in a column). The TEST line above the settings (↑ from their top row) picks that note and its velocity per channel: TEST NOTE (auto: the setting's own, as above) D+←→ a semitone, D+↑↓ an octave, VEL D+←→ 1, D+↑↓ 10, BKSP back to auto / 110, ↓ back to the settings; kept with the session, not in the song (MIXER plays it too). Its third field, PLAYS (D tapped or D+←→, BKSP back), switches every sound from the test note to the pattern: ENTER (pad: LT) then is exactly ENTER on the pattern, at the pattern's cursor and with the PLAY line's enter and then settings, so a row can be auditioned, and stepped through, while the sound is shaped. F (pad: Y) tapped on a built-in sound opens its own page: what each of its articulations does, in plain words, and how to put one on a note; F again, ESC or pad Y / VIEW goes back (it is not one of the help's pages). Settings are saved
in the song (`set 0 guitar.drive 30`; only what differs from the defaults) and every change is an undo step.

**Every group is drawn.** Beside the name of each group that shapes the sound, the SOUNDS page draws what it does, and
redraws it as its settings change, so turning a knob shows what it does (as on an Elektron box):
- OSC, OSC 3, OSC 4: the wave (UNISON's copies faint under it, RING's product in the big view); PITCH: the wave hard-synced
  and the pitch envelope; FM, FM 2: the wave bent by its modulator and the amount's envelope; TIMBRE: the wave through PD and
  FOLD with SUB under it.
- FILTER, FILTER 2, WAH, FORMANT: the response over 20 Hz–20 kHz (the resonance's peak, the comb's teeth, the vowel's four
  bands; a tick where the filter envelope opens it to; WAH a bar where its pedal sweeps).
- ENVELOPE, ENV 1–3, BREATH: the ADSR, each stage as long as its time (TREMOLO ripples the sustain).
- AMP: the drive's curve and the tone (TIGHT, MIDS, PRESENCE, CABINET, BODY); FX: a sine through OVERDRIVE, BITS and RATE; MIX:
  the level in to the level out (VOLUME, the compressor bending it over its threshold, the gate's cliff).
- DELAY, BBD, the kit's delay: the echoes over four beats, each as loud as it is (ping-pong left up, right down in the big
  view; BBD's darker each time, its right side later by SPREAD).
- LFO 1–3: the SHAPE; VIBRATO, CHORUS, PHASER, FLANGER: the sweep, as deep as DEPTH; ROTARY: its horn and drum from above;
  DRIFT: the pitch's and filter's wander; STEPS: the table's levels and notes step by step; VOICE: a cell per voice;
  MOD, MOD 2: how each source moves its DEST; each drum (KICK … CRASH): its ring as long as DECAY, the kick's pitch drop.

A group that does something is drawn in the instrument's colour (a drum's in its own), one that does nothing in grey.
While the instrument plays, the drawings move with the sound: a white dot rides each LFO, envelope and sweep where the sound
is in it now, the filter's curve slides with its envelope and LFOs, the waves change as FM, sync, fold or the pulse width
are modulated, a ball bounces from echo to echo after each note (each echo flashing as it lands), the compressor's dot sits
on its curve at the level coming in, the step table's step lights, the voices' cells fill as they sound, each drum's dot
falls down its ring after a hit. A test note held with ENTER (pad: LT) or the pattern playing shows them; once the
instrument is silent the page is still again. Only the page shown is watched, and only while it is shown: the sound engine
reports nothing otherwise, and the drawings cost nothing.

**Changing a setting draws its group big.** While D is held on a setting (pad: A), its group's drawing opens big beside it,
with a scale (frequencies, times, levels) and the numbers now, and the part that setting moves drawn bright: the decay's
stage while DECAY changes, the curve while CUTOFF or RESONANCE does, the echoes while FEEDBACK does. A setting that picks from
a list shows its list instead. Once D + arrows have changed it, the drawing as it was when they began stays under it in grey,
and the popup's head says "CUTOFF was 1400 Hz → 590 Hz": what the change did, at a glance, till D goes up. The master's
groups are drawn too: REVERB its tail (as long as it rings, darker with DAMPING, after PREDELAY; a dot falls down it after
each note), EQ its two shelves, GLUE its curve with a dot where the mix's level sits and, big, how much it is squeezing now,
MASTER the ceiling's curve and the stereo width as a fan.

**Each LFO and envelope has its target beside it.** On the modulation page every LFO and ENV takes two columns: itself,
then a copy of the group its DEST moves, headed by an arrow and the group's name (LFO 1 on cutoff: → FILTER, its TYPE,
CUTOFF, RESONANCE …). The setting it moves has its name in the instrument's colour and, while the sound plays, a white
mark on its bar where the modulation takes it now (beside the value's own fill, so you see both how far it reaches and
where it sits); its source's tag (L1, E2 …) follows the name where there is room (on its own page too, without the mark:
only the page shown is watched). The copy is the real thing: → from an LFO or envelope steps into it, ↑↓ walk it, D+←→ changes the setting
itself (it is the same value as on its own page, an undo step like any other), ← goes back. A DEST with no setting of its
own (pitch, fine pitch) shows NOW and how many semitones it bends this moment; wah shows the WAH group with its PEDAL. A
source with DEST off leaves an empty column, "→ no target", which the arrows pass over; set its DEST and the group
appears there. When two sources move one setting (LFO 1 and ENV 1 both on the cutoff), both columns show it and its mark
adds the two.

**The signal flow.** Past a sound's last page (P, the pad's left stick →, or ↓ under its last line) is its SIGNAL FLOW:
every block the sound goes through, in the order the engine runs them, so what comes before what is no longer a guess.
On top the sources (OSC, OSC 3, FM, the wave …) feed a bus into the VOICE lane, what each note goes through on its own:
FX when routed pre, FILTER 2 pre, FILTER, FILTER 2 post, ENVELOPE, BREATH; the notes added (+) go into the CHANNEL lane, what
the sound's notes go through together: PARA, NES, FORMANT, CRUSH, FX post, WAH, AMP, VOLUME, COMP, GATE, DOUBLE, PHASER,
FLANGER, CHORUS, ROTARY, DELAY, PAN, and its SEND to the reverb; then the MASTER lane: the reverb added back, EQ, VOLUME,
GLUE, WIDTH, CEILING, OUT with its meter. A block that does something is drawn filled in its group's colour, one that does
nothing grey and hollow; a block that can sit in two places (FX, FILTER 2: their ROUTE) shows where it isn't dotted
("now after"). The wires light up with the sound passing through them; an LFO or envelope moving a block is tagged on it
(L1, E2). The arrows walk the blocks; D tapped switches a block with an ON on or off, or moves a routed block to the place
under the cursor; D + arrows changes the block's main setting (the filter's cutoff, the delay's mix …) with its drawing big
beside it; U (left stick ←) or ↑ from the top goes back to the block's settings, the cursor on that setting. The kit's flow
has its drums for sources, and the master's lists every instrument going into it, with its level and send.

![the modulation page while a chord sounds: the synth's two random LFOs and its envelope, each with its dot](screenshots/sounds_mod.png)

**CC columns drive the built-in sounds**: a CC column on a channel that plays a built-in sound moves one of its
settings over its whole range (the column header and the tracks page name it, e.g. "CC 74 cutoff", "→ lead cutoff"):
1 vibrato · 5 glide · 7 volume · 16 sync · 17 PWM · 18 LFO filter · 19 noise · 80 crush · 81 FM envelope · 82 tremolo · 10 pan · 70 drive · 71 resonance · 72 release · 73 attack · 74 cutoff (drums: tone) ·
75 decay · 76 FM amount · 77 detune · 78 pulse width · 79 filter envelope · 85 mids · 86 presence · 87 compression ·
88 tight · 91 reverb · 93 chorus mix · 94 delay mix · 95 delay feedback. The SOUNDS page keeps showing the song's
value; the CC wins while the sound plays (until the channel's sound changes).

**MIXER page (F+7, Tab after SOUNDS)**: a strip per instrument and the master, side by side: a live level
meter (red over 0, its peak in dB under it) with the volume as a mark beside it, then VOLUME, PAN, REVERB, DELAY and COMP (the
master: VOLUME, REVERB level, ROOM, GLUE), the same settings as on the SOUNDS page, and MUTE / SOLO for every
column on that channel (a dot: filled when on, red for mute, yellow for solo). ←→ strip (on the same row), ↑↓ row, D+←→ / D+↑↓ change by 1 / 10, Backspace default,
D (or ENTER) on MUTE / SOLO toggles it (F+M / F+N work on any row), elsewhere G or ENTER plays a test note. The EWI and the SL88 have their strips before the master's once they have an instrument or are plugged in: VOLUME, PAN, REVERB (its send), MAIN REV (D: through the main reverb, or past it), MUTE and ON (off: plugins not loaded). An Audio Unit instrument (Pianoteq) has its strip and meter too, and plays through the master like the built-in sounds: the master VOLUME and GLUE act on it.

In the app the sound comes out of the output chosen on the SETUP page; in the plugin, out of the plugin's audio output
(the MIDI output still carries the other columns). To build without any of it, MIDI only:

```sh
cargo build --release -p noteline-standalone --no-default-features
cargo build --release -p noteline-vst3 --no-default-features
```

`cargo run --release -p noteline-synth --example macro_tour` plays each macro model at three TIMBREs into
`target/frames/macro_tour.wav`. `cargo run --release -p noteline-synth --example render_demo` renders the metal demo to `target/frames/metal_demo.wav`
(`SONG=showcase` before it: the showcase song, to `showcase.wav`; `SONG=2-5-1` the 2-5-1 loop).

### Crossfade: one sound into the next

![A pad giving way to another while the 2-5-1 loop's chord is held: the CROSSFADE group's drawing big, a dot how far it has come](screenshots/sounds_crossfade.png)

Without it, picking another preset while a chord rings cuts it, and a looped chord stops as the next one starts. Every
built-in sound has a CROSSFADE group on SOUNDS (beside PLAY on the multi sound; the kit has XFADE, XF KIT and XF SET in its
MIX group):

| Setting | What it does |
| --- | --- |
| MODE | off; hold (the default: only while hold is on, on the PLAY line); always |
| SOUND | how long another preset, instrument or multisample takes to come in, 0 to 10 s. The notes you hold go on in the new sound as the old one, with its echoes, fades out. So do settings that can only jump: a wave, a filter type, a switch, a sample's START, END or loop |
| SETTINGS | how long a setting you turn takes to get where you put it, 0 to 5 s |
| NOTES | how long a chord takes to come in when it is struck as another is let go, 0 to 10 s; the one let go fades out as slowly. 800 ms on the pad presets, 0 (off) on the others: on a bass line or a lead it would soften every attack |

With hold on, a loop of chords goes: the notes two chords share ring on, the others cross. Your choices stay with the channel:
another preset keeps them and another instrument takes them along. Going through a list with D held, the sound you came from
stays until you stop on one.

On one note, the crossfade fx (XF, under TOUCH on the fx kinds map; XF1.5 is a second and a half, 0.1 to 10 s) gives that note
or chord a time of its own, whatever MODE and NOTES say: it fades in, and the notes let go as it starts fade out.

A sound that dies away (a pluck, a piano) is struck again as it comes in. What CCs and LFOs move isn't
slowed down. Audio Unit plugins keep their own way of changing: these settings are for the built-in sounds. While two sounds
cross, the processor plays both.

### Multisamples (the multi sound)

Put Elektron Tonverk packs (`.elmulti` files beside their WAV or FLAC samples) in `~/Documents/Noteline/Multisamples`, one
folder per pack; the app lists them at launch. Pick the sound "multi" for a column on the tracks page, then on SOUNDS:

- MULTI: D + ↑↓ the next / previous instrument (on into the next pack), D + ←→ the next / previous pack's first. BKSP: none.
- D tapped on MULTI opens the browser: PACK, INSTRUMENT and what it holds (keys, velocity layers, takes, size; the key
  zones always on the piano's A0–C8 scale, C1 … C8 marked, so instruments compare at a glance). The lower half shows what
  plays now (ENTER, the pattern, MIDI in): the sample the newest note picked, big, with its part and loop and a playhead
  for each voice; the line over it (`E4 → zone D4 · layer 2 of 2 · take 2 of 4 · vel 93`); the zone's velocity layers
  across 0–127, soft to loud, the one playing lit and each voice's velocity marked; the layer's takes, the one playing
  lit. With nothing playing it shows what the TEST note would play. ↑↓ instruments, ←→ packs, each put in the song as you land on it (ENTER plays it); D keeps it, ESC puts back
  what was there, BKSP none.
- X + D in the browser moves the instrument under the cursor to the trash (a failed capture, say), after asking: NO is
  chosen first, ←→ to YES, then D or ENTER (ESC: no). Its folder (with its samples) goes to `Multisamples/Trash`, kept
  where it was under it; an instrument sharing its folder with others goes alone (its `.elmulti`, the samples stay).
  Nothing is ever deleted.
- The Trash is listed as a pack, right under Captured at the top of the browser: its instruments play like any (hear one
  before taking it back), and X + D on one asks to restore it (NO first): a folder goes back into the top level of
  Captured ("… 2" if the name is taken), a map trashed alone goes back beside its samples. The Finder shows the Trash
  folder too (`~/Documents/Noteline/Multisamples/Trash`).
Every setting acts on all the instrument's samples alike, from the points the pack gives each (the Tonverk edits them
sample by sample in its Trim/Loop editor; here the pack stays as it is and the song keeps the settings).

- SAMPLE: TUNE (semitones), FINE (cents), START and END (% of each sample: the part that plays).
- LOOP: LOOP (file = as the pack says; off; hold = as the pack says and on past the release, like the Tonverk's LOOP ON
  RELEASE; on = always: a sample the pack doesn't loop loops its second half), MOVE (the loop moved by a share of its
  length), LENGTH (its length, 5–200 %), XFADE (its crossfade, % of the pack's; a loop with none: of 5 % of the loop;
  equal power; past 400 % it goes on to half the loop at 1000 %, whatever the pack's: for a pad held for minutes), SNAP (the points MOVE, LENGTH, START and END move go to the nearest zero crossing).
- PLAY: DIRECTION (forward, reverse: reverse loops too, between the same points), ROBIN (in turn, random, ping-pong,
  reverse, no repeat: the Tonverk's five), KEY TRACK (on = each key at its pitch, off = every key at the zone's), VEL LEVEL
  (how much softer a soft note plays, on top of its layer).
- Holding D on a SAMPLE or LOOP setting opens the sample editor beside it (the TEST note's sample): the whole sample with
  what doesn't play dimmed, the loop shaded with its crossfade ramps, START / END as handles (the one changing lit), the
  times, and under it a close-up: the loop's end running back into its start (the crossfade shaded), or for START / END
  that point and its fade.
- On SOUNDS (the multi sound or its browser) the piano at the bottom shows the instrument: each key zone a bar over the keys,
  and on each recorded key a mark per velocity layer, soft at the bottom; they light while they play. The small SAMPLE / LOOP
  drawings show a playhead for each voice too.
- No clicks: a voice that starts inside the sound (START, reverse) fades in over 2 ms, and one that stops before the end of
  the sound (END, the end of the file) fades out over 2 ms.
- CROSSFADE, beside PLAY: another multisample, or another START, END or loop, comes in over the one you hear (below); the old
  instrument plays on while the new one loads.
- The rest is the tonal synth after the oscillators: filters, FILTER 2, envelopes, LFOs, MOD, effects, as on the other sounds.

A sample loads the first time a song uses it (silent until it is in), and is let go a minute after nothing plays it. The
song keeps the instrument's path under Multisamples; a song whose pack is missing shows "not found" over SAMPLE.

**Pads that hold for ever.** Few packs loop, so a held chord ends after some seconds, and a short loop pumps. The example
`hold_multi` makes an instrument to hold out of one that ends, from an `.elmulti`, an `.sfz`, or a folder of WAV / FLAC files
with the note in their names: each note tuned, kept at one level, its top softened, then looped over several seconds with
a long crossfade (it prints each note's tuning and how loud its octaves are: a file named an octave off shows there, `OCT=1`
puts it right):

```bash
cargo run --release -p noteline-synth --example hold_multi -- "$HOME/Documents/Noteline/Multisamples/Soft Pads" "Quiet Organ" 2500 path/to/OrganQuiet.elmulti
```

Good sources, all CC0 (public domain): FreePats' [synth pads](https://freepats.zenvoid.org/Synthesizer/synth-pad.html), [synth
strings](https://freepats.zenvoid.org/Synthesizer/synth-strings.html) and
[soundtrack](https://freepats.zenvoid.org/Synthesizer/synth-effects.html) (the SFZ + FLAC archives), the
[Versilian Community Sample Library](https://github.com/sgossner/VCSL) (a Renaissance organ, a bowed vibraphone) and
[VSCO 2 Community Edition](https://versilian-studios.com/vsco-community/) (quiet organ, string sections, horns, winds).

### Sampling your own (the SAMPLE page)

Any instrument the song plays, a built-in sound or an Audio Unit (a Kontakt patch, Pianoteq, anything), can be captured
as a multisample of its own, which the multi sound then plays like any pack. SAMPLE is the page above SOUNDS on the page
map (`,` from SOUNDS: it lands on the instrument you were on, and `M` goes back down to it). The standalone app captures
Audio Units too; the plugin, the built-in sounds.

- Left, the instruments. D tapped picks one (a dot on the right); pick several and they are captured together as one
  sound: every note played on all of them at once, mixed into one instrument (a layered sound, named after them all). None
  picked: the one under the cursor. ENTER plays them as the capture would.
- Right, the settings, D + arrows to change them as on SOUNDS (←→ one step, ↑↓ ten; a note an octave), BKSP the default, D
  tapped on a choice the next one:
  - NOTES: FROM, TO and how many notes a PER OCTAVE (1, 2, 3, 4, 6 or 12). Each note covers the keys halfway to the next.
  - VELOCITY: LAYERS (1–8) spread from SOFTEST to LOUDEST.
  - TIME: HOLD (how long each note is held), TAIL (the most it rings on after), SILENCE (the level a take ends at).
  - TAKES: ROUND ROBIN (1–5 takes of each, played in turn), LOOP auto (a loop found in what is held, on whole cycles, with
    its XFADE) or pad (to hold for minutes: what is held is brought to one level, starts softly, and its end is crossfaded
    into its beginning over two fifths of it, 2.5 s at most. Give it a HOLD of 5 to 10 s; under 1.5 s it does as auto).
    The tuning and the top stay as played.
  - OUTPUT: RECORD the channel alone (dry: no master reverb or glue) or + master; LEVEL as played or normalized (one gain
    for the whole instrument, so the layers keep their difference); FORMAT 48 / 44.1 kHz, 24 / 16 bit; GAP the silence
    between notes; TRIM START.
  - Each group says what it comes to: notes, layers, seconds a take, takes, megabytes.
- CAPTURE: D starts it, D (or BKSP) stops it (nothing is kept then). Each capture shows how far it is, the note and velocity
  it records with its sound as it comes, then "done".
- PLAN, under them: every take on the C1–C8 keys by velocity layer (soft at the bottom), as wide as the keys it will play,
  lit as it is recorded, cyan the one being recorded; a mark per round-robin take.

A capture goes to `~/Documents/Noteline/Multisamples/Captured/<instrument and preset>` (an `.elmulti` with its WAVs, "… 2"
when the name is taken), there for the multi sound as soon as it is done. Captures from libraries you bought are for your
own use: keep them out of anything you share. The page keeps its settings and picks in the session.

## Audio Units (the standalone app)

The app plays Audio Units installed on the Mac: an instrument (Pianoteq, Vital, Surge XT…) and effects (a reverb…)
on a MIDI channel, mixed with the built-in sounds. On the tracks page (F+4) the SOUND field lists the built-in sounds
and then the Audio Unit instruments, and AU FX picks an effect after the instrument (hold D on a field for the list).
Every column on that channel plays through them. The song keeps them by their codes, with a preset and settings by the
plugin's own names:

```
plugin 0 aumu:Pt9q:Mdrt Pianoteq 9
plugpreset 0 0 7
plugin 0 aufx:sMas:oDin ValhallaSupermassive
plugparam 0 1 0.35 Mix
```

On the SOUNDS page (F+6) such a channel is listed by its instrument's name. → goes into the instrument's PRESET and
settings. Then PRESET (D+arrows: the previous / next factory preset; the list while D is held), then every setting the
plugin offers with its value and range: D+←→ a hundredth of the range, D+↑↓ ten. A setting you change is bright and kept
in the song; the others are dim and show what the plugin plays. BKSP gives a setting back to the plugin (its preset's
value, or its default), ENTER holds a test note.

**Effects, as the tracker's own** (2026-11-27). Each instrument's effects are rows of their own on the list, under it,
the master's under the master. Effects can go after an Audio Unit instrument, after a built-in sound (after its PAN; its
reverb and delay sends are taken before them) and on the master (after the reverb comes back, before the EQ). Under the
cursor's instrument the last row reads "+ effect": ←→ there choose among the effects installed (the row shows the one
chosen, the page beside lists them all, round from the last to the first) and D tapped puts it in; or hold D (the list
pops up), choose with the arrows and let go. D+←→ / D+↑↓ on an effect's row swaps it for the previous / next one
installed (the list shows while D is held). BKSP on an effect's row takes it out. A dot
by its name shows it on (filled) or bypassed (a ring). The flow page (past a sound's last page) draws the channel's effects
right of REVERB, "AU · after PAN", and the master's, "MASTER · after the reverb", each with its level.

→ on an effect opens its own page, apart from the built-in sound's. ValhallaSupermassive, ValhallaDelay, ValhallaPlate
and ValhallaFutureVerb are one page: their settings in columns of groups, as a built-in sound's (MAIN: ON, PRESET and
the lists along the window's foot (MODE, ERA, TYPE, COLOR); then one group for each panel of the window, named as it is
(MIX, DELAY, FEEDBACK, ECHO, REVERB, MOD, EQ) or by its first knob; then MORE, what the window doesn't show (Delay's
right side, pitch and frequency shift, ducking), going on into the next column), and under the columns the plugin's
window drawn small, the setting the cursor is on lit there too, its meters moving. ↑↓ walk a column, ←→ go to the
nearest setting in the next one, ← from the first column back to the list; D+arrows, D tapped, BKSP and the popups as
below. For Strymon BigSky and Eventide Blackhole the page is the plugin's face, drawn in the tracker's colours after
the plugin's own window: the same knobs, switches and lists in the same places, Valhalla's flat discs, the Strymon
pedal's ridged knobs, Blackhole's ring arcs. The arrows go from control to control by where they sit; the line at the top
names the one under the cursor and its value. D+←→ turns it a step, D+↑↓ ten (a list: the next name); D tapped flips a
switch or steps a row of lights (on a knob it opens the plugin's own window); while D is held on a list (a mode, a
type, the preset) its names pop up, the effect's own, never the instrument's; BKSP gives it back to the preset; ENTER holds a
test note. Values read as the plugin shows them: milliseconds, seconds, hertz, notes when synced, the mode's name (Valhalla's
own texts are only numbers, so the tracker reads them as its window does). BigSky's knobs follow its machine: pick HALL
and DECAY is HALL's decay, the machine's own settings laid out in its panel. ← past the left edge goes back to the list.
↓ past the bottom (or U / P) is the effect's settings page: ON, PRESET and every setting in columns of 17, the
face's hidden "Reserved" ones left out; ↑ from the top goes back to the face. Any other effect opens straight onto that
page. (A Valhalla's one page has its settings on it already: U / P do nothing there.) The meters on a face move with what goes in and out of the effect after a built-in sound or on the master.

The Valhalla plugins tell a host about none of their presets: their own browser reads preset files from
`/Library/Application Support/Valhalla DSP, LLC/<plugin>/Presets` (and the same under your home folder). The tracker
reads those files when it starts, so PRESET on a Valhalla face (or its settings page) walks the plugin's whole library: D+↑↓
the next / previous, D+←→ the next / previous group's first, each heard as you land on it; while D is held the list pops up,
the groups (ECHOES, REVERBS, LATE 2024, a designer's name…) as tabs over it and the folder under each preset beside its
name. Choosing one sets every setting it has; the song keeps its name with those settings (`plugfile 16 0
Factory/ECHOES/Dotted/Carousel`), so it plays the same on a Mac without the files. Change a setting afterwards and the name
reads "Carousel *". Nothing of the presets is copied into the tracker.

Locks: A (pad: LB) tapped on a built-in sound's setting (any but PRESET; the master's and the kit's too) or on any setting of a plugin's page (an effect's, or an instrument's such as Pianoteq's) locks it,
and a padlock shows by it, in the columns and on the drawing. Another preset, a Valhalla's preset file or a plugin's own,
then leaves it as it is, so the mix (or a delay time, a level…) stays where you set it while you go through the presets;
a locked setting is left out of the "*". You can still change it yourself, and BKSP still gives it the preset's value. A
again unlocks it. The song keeps the locks (`lock 0 guitar.d_mix`, `pluglock 16 0 Mix`).

The one place the mouse is used: a plugin's own window. D tapped on SOUNDS opens the plugin under the cursor (on
the list: the instrument) in a floating window over the tracker, even in full screen; D again, or the window's close
button, closes it. The window never takes the keyboard, so the tracker's keys keep working while it is open (SOUNDS
marks it WINDOW). When it closes, everything the plugin keeps (what a DAW saves in a project) is saved for the song,
and PRESET then reads "as saved". The state is far too big for the song's text (Pianoteq's is about 760 KB), so it
goes in a file of its own in `.plugstates` in the songs folder, and the song names it (`plugstate 0 0 866b7afa9f07d2a1`).
Copy that folder along with a song you share.

"piano demo" on the files page is one bar in Db major on four columns (left hand, a two-note chord, the melody) through
Pianoteq 9 ("Steinway B Warm") into ValhallaSupermassive. Where a plugin isn't installed, or in the VST3 plugin (the
host has its own), the channel goes out as MIDI instead. The plugins' own windows aren't opened (no mouse): presets
and settings come from the song for now. `NOTELINE_AU=list` (and `NOTELINE_AU_DETAIL=<name>` for one plugin's settings and
presets) prints what is installed; `NOTELINE_AU=render` plays the piano demo through its plugins into
`target/frames/piano_demo.wav` without the audio device. Hosting is done through macOS's own AudioToolbox, called
directly: no extra library, nothing of the plugins is shipped with the app.

## Keys

Press **/** in the window for the full list. No Alt or Shift needed. The right hand stays on three rows of arrows, one
finger per direction (index ←, middle ↓, ring ↑, little →): J K L ; move the cursor (the arrow keys work too), U I O P the
song (views, patterns), N M , . the page map; Space plays. The left hand types the notes on the number row and holds the verbs on
the home row: A chord, S select, D edit (pitch; tapped: add, do it), F the extra layer (solo, mute, locks, paper, pages, fx),
G hear; below: Z divide, X velocity (X+D deletes), C length, V column, B nudge. The essentials:

| Keys | What |
|---|---|
| J K L ; or the arrows | move: J ←, K ↓, L ↑, ; → (↑↓ continue into the next / previous pattern) |
| U I O P | the song: U / P previous / next pattern in the sequence (in the bars view: the previous / next bar), I / O next / previous view (in the bars view, which shows one column: the next / previous column). Left of the columns, under the sequence, the views list shows them: a row per view with each column's colour and number, a number bright where the pattern you are in has notes in that column, yours lit (a row too wide for the strip shows its numbers alone in their colours, or just the colour bars); I / O go down / up it. A song longer than the sequence list gets a thin bar beside it: its height is the whole sequence, the lit part is what the list shows, the cyan tick is your slot |
| / | the pages you rarely need, HELP FILE SET, a little map of their own above the page map: / opens help from any page, / again goes on to files, then setup, and the next / back to the page you were on. ESC, or any step on the page map, goes back to the page you pressed / on |
| N M , . | step on the page map, the little map of pages (M8 style) at the foot of the left strip, the page you are on lit:<br>`EWI   SMP   SL88`<br>`      SND`<br>`SEQ   PAT   TRK`<br>`RHY   PLAY  MIX`<br>N / . left / right, M / `,` down / up. Up or down goes to the nearest page in that row, the same step from a page wherever you came from (↓ from SND is always PAT). On any map a step to an empty place goes to the closest cell that way, and with nothing that way it goes round (up from SMP: PLAY; down from MIX: SMP). Each step takes along what the cursor is on (below) |
| V (tapped) · V+U I O P | the next layout: multitrack · split · mono · harmonic, or V held + U I O P to step on the layout map, drawn in the left strip under the views list:<br>`      HARM`<br>`MONO  MULTI  SPLIT`<br>`      DRUM`<br>multitrack in the middle, mono (one column) left, the split bar right, harmonic (six bars as degrees) on top, the drum grid under it (only on drum views: elsewhere it is faint and steps pass it by). Left / right from HARM: MONO / SPLIT; down from the bottom row: round to HARM. The split view shows half a bar + half of the next one instead of one bar, to edit across the end of a pattern. Cursor in the second half of its pattern: that half on top and the next pattern's first half below; in the first half: the previous pattern's second half, then this one. The pattern numbers sit left of each half; editing works as usual (the cursor is always in one real pattern) |
| F + P | paper theme on / off: ink on cream instead of the dark screen (kept when the app reopens) |
| F + H | minimal on / off: the pattern screen shows only the sequence as dots (a slot each, the big one is yours, their colour the view on screen: views 1 to 7 in the symbols' colours of degrees 1 to 7, champagne, turquoise, green, pink, orange, blue, violet, any after that grey; its numbers and + are back while the cursor is in it) and the pattern: no names or colours over the columns, no PLAY line, no piano, no status line, no maps, no views list, a chord group's purple line only while the cursor is in that chord, and no messages (a save that failed, a mute, play mode, a pre-roll's count: F + H shows them again). While the cursor is in the PLAY fields their line and the status line are there. Other pages stay as they are; kept when the app reopens; controller: RB held + R3 |
| F + T | the score as heard (the global transpose counted) or as written (the notes before it); also the PLAY line's box right of the score's; controller: Y held + R3 |
| F + W · R · E · Q | the score's staves: the next staves and clefs · the cursor's staff written an octave higher · lower · all automatic again; also the PLAY line's staves box and the controller's command menu, SCORE |
| I / O | next / previous view: the up to 7 columns shown together (views are set on the tracks page; a song without any gets one per 7 columns).  The cursor stays on its column if the view has it, else goes where it last was there |
| layouts | multitrack (every column, one bar) · split (above) · mono (the cursor's column across six bars; ←→ bar, I / O column) · harmonic (six bars × the view's note columns, all seven, each note as two characters: degree with flats as a b x y z, in its own colour (twelve, round the circle of fifths, so 1 and 5 sit close and b2 / b5 stand apart), and octave in grey; empty steps are blank, with faint dashes a few rows up and down from the cursor as in the other layouts; ←→ walk the columns into the next bar) · drum grid (below). The cursor stays on its note, and lights up for a moment so you find it |
| drum grid | on a view made only of drum columns: that view and the next one (views of drums pair up in order, the first with the second, the third with the fourth) as up to twelve lanes, six bars side by side. ←→ walk the lanes and on into the next bar, ↑↓ the 16ths and on into the next bar. Each lane has its own colour, one per drum kind (the kick always red, the snare yellow…), and every step is an outlined square. A hit fills it at its true time: its velocity lights the same dithered 4x4 cells as a note's, always at full brightness, a nudge moves it off its step, a tuplet's hits sit at their own times. The variation (the octave) is drawn as lines: one above the square an octave up, two for two octaves up, one under it an octave down. A hit of another drum than the lane's own has a grey outline. D adds the lane's own drum, D+↑↓ changes its octave (its variation), and every other key works as in the other layouts: the lanes are ordinary columns. Try the files page's **demo** |
| D | add a note (copies the note above: in this bar, else the last one in the slots before it; the nudge only from one in this bar. No note above anywhere: the column's own velocity and length, VEL / LEN on the tracks page, at the pitch of the note below). It plays legato: it stops at the next note, the note before it now ends where it starts, and in a tuplet it lasts exactly its row, so filling a tuplet gives touching notes |
| 1 … 7 | type the degrees 1–7 on the number row; Q W E R T type the flats 2b 3b 5b 6b 7b. The note lands in the octave closest to the note above (or below, if none above): after a 7, a 1 is the 1 above |
| - or + (=), then a note | put it in the octave below / above the previous note’s: type what the screen shows, e.g. `-` `1` |
| D + arrows | pitch: ←→ scale step, ↑↓ octave |
| D + B | tapped: flat ↔ natural (3 → 3b → 3) · held + ←→: semitones, every note in between |
| X + arrows / C + arrows | velocity / length, ±1 and ±10. A note grows only up to the next note in its column; press again there and it runs over it (overlapping holds); held down with the key repeating, it stops there. The last note of a bar grows to a whole note (100 %) the same way: press again and it goes on, up to eight whole notes (800 %), held into the bars after |
| B + move | nudge (←→ small, ↑↓ big; a step that would cross the grid stops on it). B + Backspace or B + 0: no nudge (on the selection too) |
| scale + root | each column's, on the tracks page (D + arrows). Notes are degrees from the root: 1 in Eb sends an Eb, so changing the root transposes the column (a key fx does it from that note on). On the piano each column shows both in its colour: the whole key is the number as if the root were C (1 = C), the top quarter the MIDI note sent (1 in Eb = Eb); a filled marker sits over the first, an outlined one over the second. What the keys' shapes say, and the track numbers on them: see piano strip. The status line says "sends Eb5" (spelt in the key, as NOTES writes it; "not sent" when the transpose takes it past 0–127) |
| S + move | select rows, across columns too (Backspace clears the selection). With a selection, D / X / C / B + move change pitch / velocity / length / nudge of every note in it (on CC columns D changes the points' values, C their smoothing), X+D deletes it all; each hold is one undo step and undo brings the selection back |
| Z + 2…9 | divide the selection into n, in every selected column (Z+1 merge, Z+0: back to 16ths); while Z is down the digits divide, they type no notes |
| A + Z + 2…9 | lead-in tuplet: n equal rows ending on the cursor's row, over the beat before it (or from the start of the selection), e.g. a triplet or quintuplet into the note you are on |
| A (tapped) | chord group: chain the selected columns over the selected time (each to the column on its left; with one column selected, the cursor's column to its left neighbour). They then share the rows and every trigger (a note typed in one gives the others a blank), the nudge, retrigger and chance; each note keeps its own pitch, velocity and length. A held with D / X / C / B + move changes every note of the chord at once; A+D on an empty row adds the chord above, each column copying its own note above (pitch, velocity, length), so a voicing with e.g. a louder top note an octave up carries on. A again on that span turns it off; the notes stay. A purple bracket beside its dots marks the span, empty rows included (HARM: a thin line between the two columns; drum grid: a line between the lanes) |
| 0 | blank: a trigger with no note, so a chord can leave a note out (shown as a dim 0, sends nothing) |
| V + ←→ | move the column left / right (in a view of your own, its place in the view) |
| F + ; on a note | onto its fx slots, up to 3 (plain ←→ go note to note, column to column; on the slots ←→ walk them, ← from the first back to the note); ↑↓ stay in that fx column, over empty rows too, landing on a note's + when it has fewer: D adds one (a copy of the fx above in that slot, the nearest note up the column that has one), D+←→ value ±1, D+↑↓ ±10, X+D deletes. D tapped on one (F tapped: on + too, pad Y) opens the kinds map (M8 style, a row per family: TIME retrigger roll chance rolled-chord, PITCH bend glide key, TOUCH palm mute dead note re-pedal crossfade, then ART: the articulations of the column's instrument, five to a row): arrows walk it, D picks (pad: A), X leaves it as it was (pad: B); G or ENTER (pad: LT) plays the note with the kind under the cursor, as picking it would make it, the map staying open and the song untouched, to try kinds quickly. Each cell shows the value it would get: the slot's own if it has that kind, else the column's last one of that kind (this bar or earlier in the sequence), else the default (key: the key in force); picking keeps it. A chance always sounds when heard, and a re-pedal is not heard (it would leave the pedal down); A+D+↑↓ still steps the kind. R retrigger (n hits over the note), % chance, B bend (±1–12 semitones over the start of the note, then held: B+2 a whole-tone bend), G glide in (starts ±1–12 semitones off and slides onto the note; B and G go out as MIDI pitch bend, range set to ±12 by RPN; the built-in sounds follow it, and their GLIDE setting slides between legato notes), RL roll (n hits per 16th, 2 = 32nds, for the whole note, swelling up to its velocity: snare and tom rolls), PM palm mute (0–100 %) and × dead note: the built-in guitar, bass and clean sounds close up and choke, or play a muffled chk (MIDI devices never get these), key: root + scale from that note on, e.g. 2M D major, 2m D minor, aM Db major, 5dor G dorian, 1C chromatic, 1M3 Messiaen mode 3 (root as a degree from C: 1 a 2 b 3 4 x 5 y 6 z 7); D+←→ root, D+↑↓ scale; ART an articulation (GH ghost, SP slap, PH pinch, FLM flam, A47 arp major…: see Built-in sounds), D+←→ the instrument's next / previous one; built-in sounds only: the player sends it as CC 22 (0 none, then the list's number + 1) with CC 20 / 21 before the note. A rolled chord (A30): the chord group's notes start that many ms apart, lowest first (A-30: highest first); the notes still end where written. Re-pedal (RP80): the sustain pedal (CC 64) lifts as the note starts and goes down again that many ms later, on the note's channel; a pedal for Pianoteq or any MIDI piano, with or without a pedal column |
| CC column | D adds a point on the line, D+←→ / ↑↓ its value ±1 / ±10 (moves it left / right), C+arrows the smoothing into the next point, X+D or Backspace deletes. The curve wraps round the bar like an LFO and goes out as MIDI CC |
| pedal column | a CC column on 64 (sustain, PED), 66 (sostenuto, SOST) or 67 (una corda, UNA): it steps, each point going out exactly at its row and holding until the next (no curve, no wrap round the bar); 127 down, 0 up, between: half-pedal. D adds a point that turns the pedal over (down where it was up). Drawn as a band, as wide as the pedal is pressed |
| tempo column | type tempo on the tracks page (D + arrows on TYPE: notes, CC, tempo). Its points are tempos in bpm (D + arrows ±1 / ±10, 20–300); C + arrows its ramp into the next point: 0 holds until the next point (a plain tempo change), 100 glides all the way there (ritardando / accelerando), 50 holds for the first half then glides. The next point may be in the next bar. Before a bar's first point the tempo carries on from the bar before; before the song's first, the PLAY line's bpm. The first unmuted tempo column plays (solo elsewhere doesn't silence it); a fermata is a slow point for a beat, then back. Rolls, echoes, LFOs and steps set to the tempo follow it, and Audio Unit effects timed in notes. In the VST3 plugin the host's tempo rules and the column is ignored. MIDI export writes its tempo changes |
| F on SOUNDS (pad: Y) | on a channel Pianoteq plays (the hint says so at the top), opens the help's PIANO page: tempo column, pedal column, re-pedal, rolled chords and crescendos, each with its keys and its controller buttons. F (pad: Y) again, or ESC, goes back. The page is also the fourth help page (TAB from the others) |
| F + X + arrows | on a selection: a crescendo (↑) or diminuendo (↓): the first notes keep their velocity, the last move ±10 (←→ ±1), the ones between by how far along they are. Press again for a bigger hairpin; one undo step a hold |
| Y | hold on / off: a chord held to the end of its loop rings on, not struck again (see hold below); controller: Y held + L3 |
| F + S | the sessions, from any page: your songs and your place in each (see sessions below); again, X or Esc closes; controller: L3 |
| F + U | rhythm on / off, from any page: the RHY page's chain of hits plays with the song; controller: the command menu, PLAY, rhythm |
| F + Y | cue on / off: each bar of the loop goes round until you give the cue (see cue below); G gives it; controller: LB held + L3, LT gives it |
| H | play mode on / off: D then plays the column, X every column, each on to the next note; C again, F tapped back up to the last note played, held on back note after note (see edit / play) |
| G or Enter | hear: what the PLAY line's enter field says, held until Space (a column's next ENTER note stops its previous one), with the notes' fx as in playback: retriggers, rolls, bends, glides, palm mute, dead notes |
| PLAY line icons | each field that picks from a few shows its choices as small icons before the value, the current one lit: from (\|▶ bar start, ↻ loop bar, \|↻\| loop seq, [ ] locks, ··\| before bar, ··▯ before cursor), enter (a stacked chord, a tick line, held notes = all sounding), then (a ring = stay, down and across = next note, straight down = next in column), follow. Waves and filter types on the SOUNDS page, and a column's type on the tracks page, have small pictures too. Holding D on one of them opens a list of the choices with what each does (as on the tracks page: channel, kind, root, scale, sound; a key fx: its scales) |
| enter field | (PLAY line, D + arrows) what ENTER plays: chord (the note and the rest of its chord group) · tick (every note on that tick, in all columns, nudged ones within half a 16th) · all sounding (the note and, in every other column, the last note at or above the cursor). Muted columns stay quiet |
| then field | (PLAY line) what the cursor does after ENTER: stay · next note (the next time any column on screen has a note, tuplets included: the cursor moves to that note's column if its own has no row there) · next in column; both run on into the next bar |
| Cmd+C / Cmd+V | copy the selection / paste it at the cursor (several columns paste into the cursor’s and the ones to its right) |
| Cmd+Z / Cmd+Y | undo / redo (Cmd+Shift+Z redoes too) (edits made while one hold key stays down undo together) |
| / (help) | the keys, in three columns. Arrows walk the keys; ENTER on one, then the key you want for it, remaps it (only letter keys move). If that key already has a job it says which, and ENTER again swaps the two (ESC leaves it). BKSP puts a key back on its own. Remapped keys show in green, and the help page shows every key where it is now. The map is kept in `~/Documents/Noteline/.keys`, shared by the app and the plugin. Cmd shortcuts stay put. The status line's hints follow the remaps |
| across the map | M8 style: from a note column ↑ its instrument on the SOUNDS page (a drum note: that drum's settings; a CC column: the setting it drives), from a column → its row on the tracks page, ↓ its MIXER strip. ↓ from SOUNDS goes back onto the column (from a setting a CC column moves, that column; from a drum's setting, a column with a note that plays it), ↑ from the mixer onto the strip's tracks row |
| D held on a list | a popup beside the field shows what D+↑↓ chooses from, the current one level with the field: the CC numbers and what each drives in the channel's sound (or, with no built-in sound there, the usual MIDI meanings: 1 mod wheel, 64 sustain, 74 brightness…; D+↑↓ jumps between those, D+←→ goes one number at a time), the scales, the sounds, a note fx's kinds, a SOUNDS setting's names (wave, filter type, delay time) |
| Tab / S+Tab | next / previous area: pattern, sequence (left of the columns: ← from the first column, → back), PLAY fields (the line above the piano), tracks page, files page, SOUNDS and MIXER (with the built-in sounds), SETUP (the app) |
| F + 1…8 | go straight to the pattern / sequence / PLAY fields / tracks page / files page / SOUNDS / MIXER / SETUP |
| Cmd+S | save the song (standalone app; in a plugin Cmd+S saves the host project, which holds the song) |
| files page | SAVE · SAVE AS NEW · NEW SONG (same columns) · EXPORT MIDI on the top line (←→, D or ENTER). Below: the songs in ~/Documents/Noteline, folders first, then newest first (S: A–Z, "song 2" before "song 10"), with age, bpm, slots, patterns, columns. D, ENTER or → loads a song (twice if the one you have has unsaved changes, marked *; a copy of those goes to autosaves first) or opens a folder, ← goes up. The song already open, unchanged, isn't loaded again (undo stays). D + arrows renames (←→ character, ↑↓ letter, let go of D; ESC first leaves the name as it was), Z copies, X+D moves to the "trash" folder (the first folder of the library: songs can be loaded back from it; saving one from trash or autosaves writes it to the library) |
| F + N | solo, in three steps: the column under the cursor with its chord group (the columns chained to it, e.g. a power chord's voices; with a selection: the selected columns) → the whole view (in the drum grid: both drum views, the whole kit) → solo off. The status line says what is soloed and what comes next |
| F + M | mute the column under the cursor, or every selected column; again: unmute |
| F + . | mute every column outside the view on screen (the drum grid: outside its two views); again: unmute them |
| F + , | all back on (no mutes, no solos) |
| mute / solo marks | a muted column's number on red, a soloed one's on yellow, in every layout (multi, split, mono: also the boxed M / S; harm: the number on top; drum: the lane's number, a silent lane's colour bar dimmed); the views list colours each column number the same way and dims a view none of whose columns plays; silent columns are dimmed. On the tracks page F+M / F+N toggle the row's track, on the MIXER the strip's channel. Not undo steps, saved with the song |
| tracks page | a row per column: its name, type (notes or CC), MIDI channel, scale, root, CC number (D + arrows). The name is what the column's header shows: automatic until you give it one (the sound's three letters and which one: DRM1 DRM2 GTR1 SYN1, MID1 for plain MIDI, CC74 for a CC column); D + arrows on NAME spells one, up to 8 letters (←→ the letter, ↑↓ change it), BKSP goes back to the automatic name. D on + adds a column (up to 64), V+↑↓ moves one, X+D deletes one. Above them, the views: up to 7 columns shown together (a column can be in several); ↑ from the first column, D on + adds a view or a column, D+arrows picks another, X+D takes it out, ENTER shows it |
| F + I / F + O | start / end lock at the cursor (again: off), drawn as pale ice blue brackets. Setting one switches the PLAY line's from field to **locks** (both off: back to bar start); only that choice uses them. Play starts exactly at the start lock and at the end lock jumps back to where it started: a loop over any rows, also inside the sequence's loop. Everything stops at the end lock: notes held over from earlier bars, a pedal still down (with hold on, a note that goes on into the start rings on). The brackets are on the timelines and by the slots; the from field shows them |
| signs | (PLAY line, right end, left of "C4": a small moon in a box, outlined grey while off, filled cyan while on) writes notes as symbols instead of numbers and squares, in every view but the drum grid. Solid shapes are the degrees, in seven colours (1 champagne, 2 turquoise, 3 green, 4 pink, 5 orange, 6 blue, 7 violet): 1 a sun sinking in water (a disc, its lower half cut by three lines), 2 a disc cut down the middle, its halves slid apart, 3 a disc split by a band, 4 a planet with its ring, 5 a dome over a moon, 6 an eye, 7 a great crescent and its moon; a flat is its degree, same shape and colour, over a small white curve (black on paper). Beside it the octave: a dot is 5, an arch is higher, a bowl lower, one alone, wider the further it is: bronze one octave away, silver two, gold three; past three a small ring says three more (9 = a ring and the bronze arch, 1 = a ring and the bronze bowl). The velocity is a galaxy: an empty grey ring at 0 (silent), a spark that grows (under 20), a bar that winds into a spiral (up to 70), then up to six stars round it. A velocity and an octave are written only where they differ from the note above, and on the first note shown (the velocity also while X is held on it). No + / - before the degree: a small pin top left of an octave, in the colour of its degree, says that the octaves turn up there (it is higher than the note above's in its column, the last one of an earlier bar too, and the last change before it went down); going on up has none, going down neither. While the cursor is on this field a legend shows every symbol with its number; the status line gives the cursor's note in numbers. Kept in the session |
| notes | (PLAY line, right end, left of the bars: "C4" in a box, outlined grey while off, filled cyan while on) writes each note's name as it is heard, D5, Cb3, F#4 (C4 = MIDI 60), where its fx labels go: the column's root, its key fx and the transpose are all in, so it shows where a key change or a modulation takes the notes and which key to play on an instrument, while the degrees stay the main notation. A name is spelt in its key: the letter counts up from the root's by the degree (3b in D minor is F, 6b in Eb minor is Cb, the raised 7th of C# minor B#); roots are spelt as keys usually are (Db Eb Ab Bb major, C# F# G# minor); a lydian or whole-tone 4th is sharp (F# in C lydian), and a name never takes a double flat or sharp (the next letter instead: A, not Bbb). A green dot after a name says the note has fx; with the cursor on a column's fx (→ from a note) that column shows its fx again. Drum columns (any column on the built-in kit's channel, or on MIDI channel 10 when nothing there has a sound) keep their fx. In the PLAY fields it comes after signs (→): D+←→ turns it on or off. Kept with the session, not in the song |
| score | (PLAY line, right end, between the "C4" box and the bars: a treble clef in a box, filled cyan while on) the song as a piano score over the lower half of the pattern screen: the line of bars holding the cursor's bar (the playing one while it plays), as many as fit. It is worked out from the song as a pianist would expect to read it: the time signature from the meter (three beats of two ticks is 3/8, of three ticks 6/8 or 9/8, else x/4); the key signature from the columns' own root and scale, or, when every column is in C major, found from the notes (Bach written in C major / A minor columns reads in the key it is in); a grand staff, each column on the staff its pitch suits (when the columns use two MIDI channels, one staff each); columns moving in step as chords on one stem, two independent voices on a staff with stems up and down; note values split at the beat (and the half bar) with ties, tied on through as many bars as a note is held, a quarter between two 8ths inside a half bar as one quarter, in 9/8 and 12/8 by the dotted beat, rests by the beat (in 3/4 and 9/8 one a beat); 8ths and 16ths beamed by the beat (in 4/4 8ths by the half bar, in 3/4 a bar of nothing shorter than 8ths under one beam), tuplets with their number, as short as they are (a triplet of 32nds after a dotted 8th); an upbeat (a first bar silent for its first half or more) without rests before it, the last bar then as much shorter; on a single staff no rests where a second voice is silent before or after its notes; accidentals for the bar, spelt by the music around them (a note that leads up to A is G♯, one that falls to G is A♭) and, for the key's own notes, as the key has them; a clef change where a hand stays high or low for a bar or more. A passage far above a treble staff is written an octave lower under an 8va line (15ma: two), one far below a bass staff an octave higher over 8vb (15mb). The cursor's column's note there is green, a green line at the cursor's time while stopped, a cyan line at the playhead while playing (as on the pattern), gliding through the bar and over the barline on to the next bar's first note. The play locks are a pale ice blue bracket through the staves at their time. In green, as on the rest of the screen, and without taking room from the notes: the sequence's loop range (a line over its bars), the marks map's repeats and jumps as a score writes them (repeat barlines with their dots and ×3 / ×4, 1st / 2nd endings over their bars, Segno and Coda signs, To Coda, Fine, D.C. / D.S. under the bar they end), a key fx's new key where it happens ("E min"), and the tempo (♩ = 80 over bar 1, a dotted quarter in 6/8, an 8th in 3/8: the beat the bpm counts; a tempo column's changes where they come). It only shows: the keys go on editing the pattern above it. The pattern above keeps its rows at their usual size and shows half of its page: half the bar (with BARS above 1, half of the bars it stacks), the half holding the cursor; the cursor walking into the other half turns to it, and with follow on it turns with the playhead. The split (seam) layout shows as MULTI while the score is on. With a global transpose the score shows the notes as heard (the transpose counted, so a piece written in A minor and transposed +2 reads in B minor), or as written: the box right of the score's on the PLAY line (the clef with the transpose's arrows: filled cyan as heard, outlined grey as written; D+←→), F+T, the controller's Y held + R3 or the command menu's SCORE → transpose switch between them. On the controller R3 (the right stick pressed in) turns it on and off from any page; in the PLAY fields it comes after notes (→): D+←→ turns it on or off. Kept with the session, not in the song |
| staves | (PLAY line, right end, after the two score boxes: the clefs the score uses, the one of the cursor's staff brighter; outlined grey while all automatic, filled cyan once set by hand) which staves and clefs the score is written on, and in which octave. Automatic: columns on one MIDI channel that all sit on one staff get one (a cello's line and its double stops too), else two (a channel each when there are two); each staff takes the clef its notes sit on, changes it where a hand stays high or low, and puts an 8va / 8vb line over passages that would need many ledger lines. D+←→ goes through automatic, grand staff, treble staff, bass staff, two treble staves, two bass staves: those keep their clefs all along; a single column on two staves splits at middle C. D+↑↓ writes the cursor's staff (the one its column is on) an octave higher / lower than it sounds, up to two, its clef marked 8 or 15 (under it: it sounds lower than written; over it: higher); going back through the middle leaves it as played, with no 8va lines. BKSP: all automatic again. Keyboard: F+W, F+R / F+E, F+Q; controller: the command menu's SCORE. Only the writing changes, never what plays. Kept in the song (`score grand a 1`: the layout, then each staff's octave, a = automatic); Cmd+Z takes it back |
| bars | (PLAY line, right end, left of the transpose: two stacked boxes, then how many; grey while 1) how many bars the columns layout shows at once, 1 to 4, one under the other: the song's next patterns in its sequence, each with its pattern number left of its first row, the beats starting again at each bar, the playhead running down through them. For a song in a short meter (3/8 written as three beats of two ticks: six rows a bar) two bars still fit the room of 16 rows; more than 16 rows squeeze in as a dense bar does. Pages turn by whole pages (two bars: 1–2, 3–4 …): the cursor walking off the last row goes on into the next bar, on the same page or the next one, and every edit lands on the real pattern under it. In the PLAY fields it comes after the staves (→): D+arrows one more / one less, BKSP back to 1. The mono and harmonic views stack them too: each of their six places holds that many bars one under the other (a faint line and the slot number where the next starts), so at 2 they show twelve bars; their pages turn by six times that, while ←→ (and U / P in mono) still step bar by bar. The split view and the drum grid show one bar as before. Kept in the song (`shown 2`); Cmd+Z takes it back |
| hold | (PLAY line, left of edit / play: two notes under a tie; outlined grey off, filled cyan on) for improvising over a held chord. On, a note that lasts until its own row of the next bar played, where the same pitch comes again on the same channel, rings on: no note-off, no new note-on. So a chord as long as its bar, looped (loop bar, the SEQ loop, the locks, or a pattern repeated in the sequence), is struck once and sounds until it changes, is muted or playback stops; between two chords, the notes they share ring through and the others are struck. Everything else is struck as without it: notes that stop earlier (C+→ to 100 % first), a pulse of repeated notes, notes with a retrigger, roll, bend, glide, re-pedal, palm mute, dead note or articulation, and drums. On the pad presets the others cross from chord to chord rather than being struck, and another sound picked meanwhile fades in (CROSSFADE, under Sounds). A different velocity on the ringing note is not heard until it is struck again. Sounds that die away by themselves (plucks, pianos) still do: pick one that sustains. D+←→ on the field, Y, the controller's Y held + L3 or the command menu's PLAY → hold switch it, while playing too: it counts from the next time round. The MIDI export strikes every note. In the plugin, when the host itself loops, its jump back strikes the chord again. Kept with the session, not in the song |
| cue | (PLAY line, left of hold: an arrow hopping over a bar line; outlined grey off, filled cyan on) for improvising over a progression at your own pace. On, Space starts at the loop's first bar and goes round that bar until the cue: a touch on an instrument (chosen on SETUP), or G / ENTER on the pattern or the sequence (controller: LT). The bar is cut there and then and the loop's next bar starts from its top; after the last, the first. The loop is the one set in the sequence (A on its slots), else the bars between the play locks when from is locks, else the cursor's section; from shows it ("cue 01–03"). With hold on, a note both bars have at the same place rings through the cue; off, every note is struck. The status line says which bar comes next. Repeats and endings are not followed while it waits. D+←→ on the field, F+Y, LB held + L3 or the command menu's PLAY → cue switch it, while playing too (off: the song goes on from where it is, round the same loop when from is loop seq or locks). In the plugin, while the host plays, the host's bars are followed and nothing waits. Kept with the session, not in the song |
| on the pattern | down the left of the first column, the beats as green triangles pointing at their rows: big on beat 1, medium on the middle beat (in an even meter), small on the others. Another column shows only what you need: the beat closest to the cursor, above or below it, and the 16th closest to a lock or to a note off the grid (its small ring is where the note really is), a grey dot, or the beat's triangle. In the mono view the first bar has the beats, and any bar in another meter. A note's length shows only where the note is cut: a dot in the note's colour where it stops; a note that lasts until the next one (or to within a sixth of a 16th of it) shows nothing. While C is held the cursor's note shows its end in cyan, wherever it is on the page. Velocities are white on every track. The playhead is a thin cyan line on each column's timeline, the cursor the four corners of a box, green like the beats, while you edit and in play mode. Every track keeps its full colours wherever the cursor is; only what doesn't play is dimmed |
| the night sky | (only to look at; still when nothing sounds) a note leaves a faint smear of colour as it is struck, brighter the harder it is: it spreads to the right, turning from the track's colour to violet, stays while the note sounds and melts away in about a second (all views but the harmonic one and the drum grid). A chord group struck together shows a small star above each of its notes, higher for a higher note, joined by a thread, for as long as it sounds, at most two and a half seconds (multitrack and split views). A soft light in the track's colour rises over each piano key that sounds. |
| piano strip | the piano at the bottom, each track in its colour with its number on the key. Stopped, a filled key sounds right now; a dark one with an outline is on the cursor's tick, with a marker over it for the cursor's column and its chord group (what A plays in play mode), a fainter outline and no marker for the other columns in view (B plays them too); filled inside the outline is both. In edit mode a faint fill is a note begun before the cursor whose written length lasts past it. Muted columns aren't shown (but the cursor's own while editing). Two tracks on one key share it side by side; where their numbers don't fit, they stand one above the other, + for more than fit. While playing: only what sounds |
| edit / play | (PLAY line, right end, left of the bars: EDIT outlined in grey, PLAY filled green) play mode, for playing a written piece rather than writing it. Pad X and Y pressed together (either first), the keyboard's H, or D+arrows on the field turn it on and off (the box says PLAY while it is on; the minimal screen doesn't show it). On the pattern, A (keyboard D) plays the cursor's column with its chord group and B (keyboard X) every column in view on that tick, each ringing on after it is let go, until the cursor plays at or past the note's written end (its length), a step back goes before its start, or its column plays its next note (a column sounds one note at a time): when only one voice moves, a note held in another still sounds under it, and A plays legato. Menu / Space stops them all, as leaving play mode does; the cursor then already waits on the next note, A: that column's next, B: the next in any column that plays, on into the next bars of the sequence. On a row with nothing to play it goes to the next note first and plays that. Muted columns (or those outside a solo) stay quiet and B skips them. Around them: X (keyboard C) plays again what the last A / B played, ringing the same way, the cursor staying where it waits (a wrong note, or one to hear again); Y tapped (keyboard F tapped) puts the cursor back up on where the last A / B played, without playing, so A / B plays it again; tapped again, the one before, and so on back up what you played (A / B there go on from it, and Y comes back up to it), and past the first of them to the notes written before it (in the column if A played last, else in any), bar after bar. Held (0.4 s), Y keeps going back, ten notes a second, until you let go; another button meanwhile stops it, so Y held + D-pad is still the next / previous note. Nothing is edited, and A, B and X start no combos; the D-pad, the sticks, LB, RB and the other buttons work as in edit mode. Kept in the session |
| stop after | (PLAY line, right beside EDIT / PLAY: a note running into a bar, outlined in grey; filled cyan with the time once set) how long a note played in play mode rings on after you let go of its button. Off (as it starts): it rings on as above, until its written end, its column's next note or Menu / Space. D+arrows pick 0.25, 0.5, 1, 2, 4 or 8 s: each note A, B or X plays sounds for as long as the button is held, then stops by itself that long after you let go, or sooner where it would have stopped anyway (its column's next note, its written end once you play on past it, Menu / Space). BKSP (X+D) back to off. ENTER's notes, the test notes and playback don't follow it. Kept in the session |
| transpose | (PLAY line, right end, left of the bpm: an up and down arrow, then the semitones; grey while 0) the whole song moved by that many semitones when it plays, −24 to +24, for playing a finished song in another key without touching a note. In the PLAY fields it comes after bars (→): D+←→ ±1, D+↑↓ ±12, BKSP back to 0; it can change while playing (the notes struck from then on move). It goes on top of everything: each column's root and its key fx, so the final MIDI note is what it was plus the transpose. Every note column moves, ENTER and the edit previews too, the SOUNDS page's test note, the MIDI export and the piano strip's top marks (the note sent); drum columns never move (any column on the built-in kit's channel, a MIDI column moved onto it too, and MIDI channel 10 when nothing there has a sound: General MIDI's drums), nor CC and tempo columns. The screen still shows the degrees as written. A note pushed below 0 or above 127 is not sent (as when a root pushes it there). Kept in the song (`transpose -2`), so it travels with it; Cmd+Z takes it back |
| bpm · 4/4 · ticks · snap | the right end of the PLAY line, always shown (dim while 120, 4/4, ·4, snap): the tempo, the meter (beats a bar / 4: the cursor's bar's) and the ticks a beat (·4). In the PLAY fields they come last, after the transpose (→): D+←→ changes each, when stopped. Beats 1–7: fewer hide each bar's last beats (more bring them back as they were; kept in the song), more add empty ones. Each bar can have its own meter (a transcription going from 3/4 to 5/4 and back): on the meter D+←→ sets the bar the cursor is in (its pattern, so every slot that plays it), D+↑↓ every bar at once; a new pattern starts in the song's meter (the last one D+↑↓ set). The bars play one after the other each its own length (pre-roll, locks, a host's bars, the MIDI export with a time signature at each change), the bars view, the overview and BARS stack them each at its own length with its own beats, and the score writes a time signature where the meter changes. Kept in the song (`pattern meter 5`). A build from before 18 December 2026 reads a bar shorter than the song's meter as a full one, empty at its end, and can't read a song with a bar longer than the song's meter at all: update the app to open it. Ticks 1–9 a beat, as the last field says: **snap** puts every note on the tick nearest where it is heard, nudge 0; **exact** keeps every note where it is heard, nudged off its tick where needed (a note with no tick near it free gets a row of its own, CC points between ticks too); tuplets are cleared either way (Cmd+Z takes it back). N+arrows nudge up to half a tick. Up to 16 ticks a bar keep the usual row height (fewer sit in the middle of the screen); more squeeze into the room 16 take. A new song is one pattern in 4/4, 4 ticks a beat |
| copy 2×4 | left of the tempo, once something is copied: what the copy buffer holds, rows × columns (one note: 1×1), in cyan |
| Space | note-offs for the notes ENTER holds; with none held, play / stop (start mode and BPM: in the PLAY fields under the sequence; with "before cursor" or "before bar" the playhead runs through the pre-roll beats first) |

The screen stays quiet: the status line and the PLAY line are always there, but in minimal (F + H) (the PLAY line with every field, the
controller's edit step first as a note with an arrow down and its rows), the status line reads in two
levels: what things are dim, their values and the keys to press bright, empty rows show only near the cursor, headers are
just the column's number and its name in its colour (the scale line on the cursor's column or where an fx changed it), the mono and harmonic views head each bar with its place in the sequence (a repeated pattern still reads as a new bar).
The left strip has the sequence on top (eleven slots; longer songs scroll) and under it four small labelled blocks:
VIEWS, LAYOUT, SETTINGS (help, files, setup) and PAGES, their names in one grid of columns, the page map's last row on
the PLAY line. Every on / off is the same dot: filled when on (an effect's ON, a plugin's, MUTE, SOLO),
a grey ring when off. The degree reads first, its octave a step darker beside it.

### Game controller (Xbox, over Bluetooth)

Pair the controller with the Mac (System Settings → Bluetooth) and it works at once, in the app and in the plugin,
next to the keyboard. M8 style: hold a button and the D-pad does something else. Each button is a key of the
keyboard, so everything else (taps and holds, remaps) works the same.

| Button | Tapped | Held + D-pad |
|---|---|---|
| D-pad | cursor (repeats when held) | — |
| Left stick | the song: ←→ pattern, ↑↓ view (on SOUNDS: ←→ the sound's page, ↑↓ the sound) · Y held: ← start lock, → end lock | — |
| L3 / R3 (sticks pressed in) | the sessions (see sessions below) / the score on and off (Y held + R3: the score as heard or as written) · RB held + R3: minimal on / off · RB held (or A held) + L3: undo · Y held + L3: hold on / off · LB held + L3: cue on / off · View held: redo (L3) / the last menu entry, cross or combo again (R3: divide by 3, move, View + R3: by 3 again) · R3 held, then L3: quit the app | — |
| X + Y (together, either first) | play mode on / off: A then plays the column, B every column, each on to the next note; X again, Y tapped back up to the last note played, held on back note after note (see edit / play) | — |
| A | add a note · do it (D) | edit: ←→ small, ↑↓ big (pitch: ←→ the scale, ↑↓ the octave; RT tapped: flat ↔ natural, RT held + ←→: semitones) · type a degree: left stick ↓ 1 ← 2 → 3 ↑ 4, LB 5, RB 6, Menu (or View) 7, Share 0, in the octave closest to the note it replaces (on an empty row: to the note above) · LT: hear it, the cursor stays |
| B | — | velocity · B+A delete (X) |
| X | — | select (S) |
| Y | on an fx slot (+ too): the kinds map | the extra layer (F): Y+→ onto a note's fx, Y+← onto the left column's fx, Y+↓ / Y+↑ the next / previous note in the cursor's column |
| LB | link (A) | the page map (N M , ., SHIFT on the M8) · with A B LT RT: the whole chord |
| RB | next layout (V) | move the column |
| LT | hear the note (ENTER) | length (C) · on SOUNDS / MIXER: the test note while held · in the fx kinds map: hear the kind under the cursor |
| RT | — | nudge (B) |
| Menu | play / stop | — |
| Share | edit step on (cyan) / off (grey), shown where the PLAY line starts as a note with an arrow down, then its rows | held + right stick: ↑↓ its rows (and on), ← off, → on, when let go |
| View | help, on the controller pages (again: the next page, then files, setup, back) | the song: ←→ pattern, ↑↓ view (U I O P) |
| Right stick (flick) | ← mute the column · → solo (column, view, off) · ↓ mute the other views · ↑ all back on | — |
| View + Menu | the command menu | — |

**Combos** (hold the first, tap the second; only ones that did nothing more before, so every tap above stays as
it is; only pairs a thumb reaches, the rest go with RB):

| Combo | Does |
|---|---|
| A then B | cut (copy, then delete) · B then A still deletes |
| A then X | duplicate the note or selection right after itself (again: the next one) |
| RB + B | the DIVIDE cross (LB held too: lead-in) |
| RB + X | copy the selection |
| RB + A | paste at the cursor |
| RB + Y | select: the row → the whole bar → every column → none |
| LT + RT | the PLAY cross: play from, follow, then, enter plays |

**On the sequence** (the SEQ list, left): its slots are numbered from 01, so slot 01 is bar 1, as the score counts
(the second number is the pattern each plays, from 01 too). Sections are coloured bookmarks, a line down the left of their slots. Every
song has at least one. Y + → (keyboard F + →) starts a section at the cursor's slot (again: its next colour), Y + ← joins
the cursor's section to the one above, Y + ↑↓ goes to the previous / next one, Y tapped (F) folds it into one row (a
triangle and how many slots) or opens it; a folded section moves, selects, copies and deletes as a whole. RB + B opens
the SEQUENCE cross: ↑ / ↓ copy the slot or selection above / below (×1–4, as new patterns), ← / → add 1–4 empty
patterns above / below. A then X (keyboard Z) copies under it. LB tapped (keyboard A) loops the slot or the selection
(green; again on the same: off); the PLAY line's from field on **loop seq** plays that loop round and round (with no loop
set: the cursor's section), from the cursor's bar if it is in it.

**Repeats and jumps** (marks on the sequence's slots, written once as on a score): RT tapped on a slot (keyboard B) opens
the marks map beside it. ↑↓ ←→ walk it, A (D) puts the mark under its cursor on the slot or takes it off, BKSP clears the
slot's marks (so does B then A, keyboard X then D), B (X) or ESC closes it; any other key closes it and does its own job, and it closes when its slots change under it (a fold, a section step, help, a song loaded, an undo). While it is open playback no longer moves the SEQ cursor. A panel on its right explains the
mark under the cursor and how to use it (in the controller's buttons or the keyboard's keys, whichever was used last),
and lists the bars in the order the song plays them now and as it would with that mark put on (or taken off), in cyan. With slots selected, `‖:`, Segno and
Coda go on the first, `:‖`, To Coda, Fine and the jumps on the last, an ending on each. Its rows:

| row | marks |
|---|---|
| REPEAT | `‖:` start · `:‖` end, played twice, ×3 or ×4 in all (both on one slot: that bar repeats). A `:‖` goes back to the nearest of a `‖:` before it or just after an earlier `:‖` (past that repeat's endings), else to the start: a binary dance needs only its two `:‖`. Each repeat counts its own passes, so repeats one inside another work |
| ENDING | 1. to 4. time: the slot plays only on those passes of the repeat it ends (the first `:‖` from its run of endings on; a 1st ending carries the `:‖`, the 2nd follows it). A slot may be in several (1. and 2.); endings with no `:‖` after them play only the first time. A song whose first slot is a later ending starts at the first slot it plays |
| SIGN | Segno, Coda (where the coda starts), To Coda, Fine |
| D.C. / D.S. | back to the first slot / to the Segno, taken once: plain (on to the end), al Fine (the song ends at Fine) or al Coda (To Coda goes on at the Coda). Fine and To Coda do nothing before the jump; after it, repeats play once and the last ending is taken |

The marks are drawn in cream beside each slot of the SEQ list (a folded section: those of its slots, as far as they fit),
by each bar's number in the mono, harmonic and drum views and at the right end of the line between stacked bars (where they fit without covering a note), and named on the status line. Where there isn't room for all of a slot's marks they stop at the first that doesn't fit.
Playback, the MIDI export and a host's bars follow them (after the song's end it starts again from the first slot), and so
does play mode: A / B go back at a `:‖` the first time and on the second, Y back up the same way. A loop (the
sequence's, loop bar, the play locks) plays its slots straight, ignoring the marks; with a loop range set on the SEQ list the
whole song plays straight (a host's bars count that way too), and so do the bars a pre-roll plays before the start. Song text: `mark 3 :|2 e1` (one line a
slot with marks; older builds skip it and play the sequence straight).

**Edit step**: while it is on, letting go of A on a note it made or changed moves the cursor that many rows down
(tuplet rows count one each). While Share is held, the step shows what its release makes it: cyan on, orange off.

A cross is a popup in four directions: ↑ → ↓ ← open an arm (its choices are all shown), the same direction
again goes on along it, back goes back; letting go of the button that opened it does it, B cancels. DIVIDE: ↑ 2 3 4, → 5 6 7, ↓ 8 9,
← merge / 16ths. PLAY: ↑ play from (and play), → follow, ↓ then, ← what ENTER plays.

The command menu is a popup with submenus for what has no button: NOTE (the degrees 1–7, the flats, 0, − / + for the
octave), DIVIDE, LEAD-IN, EDIT (undo, redo, copy, paste, delete, hear, save), MIX (solo, mute), PLAY (locks, TAB, ESC,
hold, cue, rhythm, paper, minimal), SCORE (staves, octaves, automatic, transpose), PAGES and BUTTONS (this table). ↑↓ pick, → or A open / do it, ← or B back, Menu closes. While View is held the
status line says what the D-pad does.

Every hint on screen (the status line, the SOUNDS and flow pages, an effect's page, the popups, "TAB or ESC: back") names
the keys of what you used last: a controller button and they name buttons (A + arrows, L-stick ← its settings, VIEW
help, B + A to delete), a key on the keyboard and they name keys again (as remapped).

The help has four pages: KEYBOARD, CONTROLLER (a drawing of the pad, every button labelled with what it does), COMBOS (the combos, both crosses, the command menu) and PIANO (tempo columns, the pedal, chords, hairpins). TAB turns them (←→ too on the two controller pages; on the keyboard page ←→ walk the keys), ESC goes back; on the pad, View opens the help on the controller page from any page, each View tap after it turns the page, and past the last one it goes on as / does: files, setup, then back where you were. While the help waits for a remap's new key, B or View on the pad leaves it as it was.
## Sessions

For going from one thing to another and back without looking for the song: eight pages of eight sessions, each with its songs and
your place in each. L3 (the left stick pressed in) or F + S opens them over any page, the help too; again, B (X, Esc) closes.

What a session keeps of each song: the song with the changes you haven't saved, the cursor (bar, column, row), the page you were on,
the view and layout, the score, note names, symbols, play mode, the PLAY line's settings, hold, cue, the locks, the test notes, and which chain
of the RHY page is picked and whether it plays along. What stays the same in every session: the bars and chains of the RHY page, the
EWI and SL88 pages, the SAMPLE page, SETUP, your keys, the paper theme. Going to another session or song starts with no undo.

| | |
|---|---|
| ↑↓ ←→ | the pages · the page's sessions · the session's songs; U / P (left stick ←→) the previous / next page from anywhere |
| D or G (A, LT) on a session | go there, on the song you left it in, as you left it; on an empty one: the open song goes in it (asked first, as below, if it is in another session) |
| D on one of its songs | go to that song |
| D on "+" under its songs | the open song into this session. If it is in another one it would leave that one: the page says which, press D again to move it. A song never saved gets a file first (song 1, song 2 …) |
| D + arrows | name the session or the page: ←→ the letter, ↑↓ change it, kept when D is let go (Esc: left as it was). A session without a name shows its song's |
| V + ↑↓ (RB) | move the session, on into the next page; on a song: move it in the list |
| X + D or Backspace (B + A) | on a song: take it out of the session; on a session: empty it (press again to confirm); on a page: its name. Song files are never deleted here |
| Space (Menu) | play / stop |
| Cmd+S | save the song to its file |
| N M , . and / (LB + D-pad) | close it and go to that page |

Your place is kept by itself when you open the sessions, go to another session, load a song, start a new one or quit. The song's file
only changes when you save it: a session whose song has changes not in its file says "unsaved", and has them when you come back. Going
to a session from a song that is in none, with unsaved changes, asks first; the changes also go to `autosaves`.

The files page knows about sessions: a song of a session loads as you left it there (load it again for the saved version), a rename
is followed, a song moved to the trash leaves its session. SAVE AS NEW leaves the session on the song as last saved; the new song is
in no session yet. An open plugin window closes when the sessions or the files page opens, so its settings are in the song first. A song whose file was deleted outside the app is written again from its
session. All of it is in `~/Documents/Noteline/.sessions`; the app and the plugin share it.

## Songs on disk

Songs are plain text files (`.song`, the same text a plugin stores in the host project) in
`~/Documents/Noteline`; any subfolders you make there show up on the files page. Export MIDI writes a
standard MIDI file (type 0, 480 ticks per beat, tempo + 4/4) of the sequence played once from the top,
as the player plays it (retriggers, chance, CC curves, mute / solo), to `~/Documents/Noteline/exports/`.
To import a song, drop its `.song` file into the folder.
Times inside a bar are exact (63000 steps a 16th: every tick setting and every tuplet of up to ten land on whole
steps; deeper ones are kept to the nearest step and written exactly), so notes on triplet or quintuplet rows stay exactly on them through edits, saves and re-ticking. Songs saved by
older builds (times to 1/10000 of a 16th) load onto their rows; older builds still open new files. While playing, the
song is read again a moment before each note is heard, so edits and tempo changes count right away.

The standalone app autosaves everything after every key (the song, which file it belongs to, unsaved
changes, the cursor, the page you were on, the view and PLAY settings, the undo / redo history) to `~/Documents/Noteline/.session`,
in the background, and opens exactly there next time — even after a crash. Saving into a song file is
still SAVE / Cmd+S; the autosave never overwrites your song files.

On top of that, each time the app starts and quits it leaves a copy of the song in `~/Documents/Noteline/autosaves`
("2026-11-21 14.32.05 quit groove.song": the time, start or quit, the song's file name or "unsaved"). It is a folder on
the files page like any other, so an older state loads like a song. No copy when the newest one there is the same song;
