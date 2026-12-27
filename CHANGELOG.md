# Changelog

## 0.2.0

Meter per bar, sounds for wind controllers, and fixes. The source of 0.1.0 didn't build; this one does.

**Songs**

- Each bar can have its own meter. A song that has a bar longer than its main meter needs this version or a newer one.
- Play mode: notes can stop by themselves, 0.25 to 8 seconds after you let go; Y held keeps going back.
- RHY page: FOLLOW, in its settings, turns the large bar with the chain as it plays.

**Sounds**

- "wind", an instrument for songs: 118 sounds of the app's own, made for wind controllers. Saws, legato and fusion leads,
  bowed strings, reeds, brass, voices; "warm" and "glow" are single voices through a warm amp, "singing" is matched to
  recordings of a sustained fusion guitar and of a guitar synth.
- New engine parts for them: a bow on a string and a reed on a pipe, played by breath, and two delay modes with eight lines
  side by side (DELAY MODE).
- 27 delay patches: the ones Allan Holdsworth made for Yamaha's UD Stomp, with the published times, feedback, levels and
  sides. DELAY MODE puts one on any instrument.
- BODY in the amp of every synth and guitar sound: a guitar's body, rich low notes and nearly pure high ones.
- STEP BACK (in BBD): the echoes step back at each new note and come back on a held one. SLUR EDGE (in ENVELOPE): a slurred
  note starts a touch brighter.
- On SOUNDS, PARA is now in STEPS and SPACING in MIX (as F SPACING).

**EWI and SL88 pages**

- The 118 wind sounds are on the EWI page too, tried with the arrows while a phrase goes round. They keep steady at a soft
  breath, and are clear and even from the lowest octave to the highest, as a piano is.
- Their settings are under them. WAVE and SECOND WAVE put any of the 27 waves in any of the sounds, ECHO PATCH and SECOND
  PATCH one or two of the delay patches, in a row or side by side. The left stick (I / O) goes down to the settings and back up.
- KEEP ON ALL SOUNDS and KEEP IN THIS SOUND: what you change goes along to every sound you try, or stays with its own sound
  for when you come back to it.
- STEPS WAIT, LEAPS WAIT and WHILE MOVING: a key delay for slurs, so half-way fingerings aren't heard, with a time for steps,
  one for leaps and a longer one for when the fingers are still moving. A note after silence plays at once. Off to begin with.
- FX STEP BACK: the reverb of a Valhalla effect steps back at each new note, with any instrument. Off to begin with.
- Your own patches have their own lines in the list of instruments: trying a plugin's presets no longer loses them. A plugin
  you replace comes back as you had it, after a restart too.
- A Yamaha P-45 plugged in by USB plays the SL88 page by itself.

**Fixed**

- Building from source (0.1.0 was missing the Bach songs' files).
- A crash with the cursor on a note's effect while following a song that plays.
- The kick ticked about a second after each hit, and clicked when struck again while it still rang. The other drums end
  smoothly too.
- Sessions: a song is asked for before it leaves the session it is in.
- Score: a piece keeps its key signature through a long passage in another key, double stops held over moving notes are
  written as printed, and an 8th, quarter, 8th in 3/4 is no longer split.
- The web address on the SETUP page led nowhere; it is now the release's page.

## 0.1.0 — first public release

Noteline is a keyboard- and game-controller-driven music tracker for macOS: a standalone app and a VST3 plugin with
the same screen and keys.

- Notes written as scale degrees from each column's key; tuplets and nudges at any time, not a fixed grid.
- Four views of a song (columns, one column across bars, harmony, drum grid), a split view and a score view.
- Built-in sounds: lead, guitar, bass, keys, synth, chip, wavetable, macro, a drum kit and a multisample player, with
  hundreds of presets; MIDI out to any other app, and Audio Units in the app.
- Play mode, hold and cue for practising and improvising, sessions to come back to where you were.
- Songs to start from: demos on the built-in sounds, and Bach's fifteen two-part inventions and six cello suites.
