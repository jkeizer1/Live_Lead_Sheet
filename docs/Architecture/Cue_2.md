# Live Lead Sheet — Cue Language, second design

Revision 1 — 17 Dec 2026 (first version: cue tracks aimed at a device, song-wide cue definitions, values at the use, functions with `_stop`)

This document specifies the second design of cues. It replaces the cue
syntax of `Cue.md`, which describes what the program reads today. Its
content will later move into the Experience Functional Specification
(section 4, "Control tracks and phrase cues") and `Song Notation.md`.

A cue is written in four places:

1. **The song, `cue_definitions`:** each cue is defined once, by name,
   with the message it sends.
2. **The song, track block:** a `cue_control` track is declared by name.
3. **The song, section:** a line for that track places cues in rhythm
   notation, each with its own value or function where needed.
4. **The studio:** the cue track is given one port, and a channel when its
   cues need one.

## What changes from the first design

1. **The cue track names the device, not each cue.** In the first design
   each cue named a destination, and the studio's `destination` blocks
   mapped those names to ports. Now the studio gives each cue track one
   port and channel, as it does for a voice track. `destination` blocks
   and `destination track "Keys"` are gone.
2. **Cue definitions are written once for the whole song.** In the first
   design each cue track listed its own cues. Now one `cue_definitions`
   list serves every cue track, and a cue name is unique in the song.
3. **A cue can be a function with parameters.** In the first design a cue
   was one fixed message. Now a cue sends either one message or a function
   (`lfo_sin`, `lfo_square`, `<`, `>`, …) whose parameters set its shape
   and how often it sends.
4. **A function runs from its cue to its `_stop`.** In the first design a
   cue's effect ended with its element: one message, or a note held for
   the element's length. Now a function keeps running across elements and
   bars until its `_stop` cue. A cue track carries running state.
5. **One cue can send a stream of messages.** A function sends a message
   at each step, at a note value or at each clock pulse, instead of one
   message per element.
6. **Several cue tracks per song,** to keep cues apart by purpose and to
   let two cues fire at the same moment.

## 1. Cue definitions

```
cue_definitions
  cue "Start"       start
  cue "Stop"        stop
  cue "Pattern 3"   program 3
  cue "LPF"         cc 74
  cue "LPF open"    cc 74 value 100
  cue "Reset"       note 36 velocity 100
```

- `cue_definitions` is written once in the song, outside any track.
- A cue name is in quotes, not empty, and unique in the song.
- A definition names the message and, where the message carries one, may
  give its value. A value given here is the default: a use may override it
  (section 3). A definition that gives no value requires every use to
  write one.

### Messages

| Message | Written | Value | Sends |
|---|---|---|---|
| Start | `start` | none | MIDI Start (FA) |
| Stop | `stop` | none | MIDI Stop (FC) |
| Continue | `continue` | none | MIDI Continue (FB) |
| Program change | `program 3`, or `program` | program 0 to 127 | Program Change on the track's channel |
| Control change | `cc 74 value 64`, or `cc 74` | value 0 to 127 | Control Change on the track's channel |
| Note | `note 36 velocity 100`, or `note 36` | velocity 1 to 127 | Note On at the cue, Note Off at the end of the element |

- The controller number (`cc 74`) and the note number (`note 36`) are
  always in the definition. The value (program number, controller value,
  velocity) may be in the definition, at the use, or both.
- Numbers are whole numbers. A value out of range is refused with a
  message naming the value and its range.
- `start`, `stop` and `continue` carry no value and no channel; they reach
  every device on the track's port.

## 2. The cue control track

```
track "SQ-1 cues"
  type cue_control
```

- `type cue_control` makes the track a cue control track. A song may have
  several.
- A cue control track is aimed at one device: its port and channel are set
  in the studio (section 5). Any cue in `cue_definitions` may be placed on
  any cue track.
- A cue aimed at a voice track's device is placed on a cue track that the
  studio gives the same port and channel as that voice track.

## 3. Placing cues in a section

```
section "Verse"
  key C major  meter 4/4
  line "SQ-1 cues"  | "Pattern 3":q "Start":h. | "LPF":w | "LPF" 30:w | r:w |
```

- **An element** is the cue's name in quotes, an optional value or
  function, a colon, and a length. The length is written on every element,
  with the note values and dots of rhythm notation (`w h q e sx tx`, up
  to three dots). A rest is `r` with its length.
- **A cue fires at the start of its element.** Each bar's elements fill
  the bar, as on any line.
- **For a note cue, the element's length is the note's length:** a short
  element is a trigger, a long one a gate.
- **One cue line per cue control track per section.** Repeats are the
  rhythm's: a cue inside a repeat fires on each pass.

### Values at the use

| Definition | Written on the line | Sends |
|---|---|---|
| `cue "LPF open"  cc 74 value 100` | `"LPF open":q` | CC 74, value 100 (the definition's) |
| `cue "LPF open"  cc 74 value 100` | `"LPF open" 30:q` | CC 74, value 30 (the use overrides) |
| `cue "LPF"  cc 74` | `"LPF" 64:q` | CC 74, value 64 |
| `cue "LPF"  cc 74` | `"LPF":q` | refused: the definition gives no value, so the use must |
| `cue "Pattern 3"  program 3` | `"Pattern 3" 5:q` | Program Change 5 |
| `cue "Reset"  note 36` | `"Reset" 90:tx` | Note 36, velocity 90, for a thirty-second note |
| `cue "Start"  start` | `"Start" 30:q` | refused: Start carries no value |

### Functions at the use

A function takes the place of the value on a `cc` or `note` cue. It
starts at its element and runs until the same cue's `_stop`:

```
line "SQ-1 cues"  | "LPF" <(start:20, end:100, step:q):w | r:w | "LPF" <_stop:q r:h. |
line "SQ-1 cues"  | "LPF" lfo_square(center:64, range:20, period:q, duty:20%):w | r:w | "LPF" lfo_square_stop:w |
```

- **A function runs from its element to its `_stop` element,** across
  elements and bars. The `:w` on the function's element only places the
  next element.
- **The `_stop` names the cue,** so two functions running on one track
  (on different controllers) stop separately.
- **Other cues may be placed on the track while a function runs.**
- **A function at the use overrides any value in the definition.**

## 4. Functions

Each function is a name and its parameters in parentheses, every
parameter named. The parameters below are rough: each function's full
specification is still to be written (see Open questions).

| Function | Parameters (rough) | Sends |
|---|---|---|
| `<`, `>` | `start`, `end`, `step` | A ramp from `start` to `end`, rising (`<`) or falling (`>`), reaching `end` at its `_stop` |
| `lfo_sin` | `center`, `range`, `period`, `step` | A sine wave, `center` ± `range` |
| `lfo_tri` | `center`, `range`, `period`, `step` | A triangle wave |
| `lfo_saw` | `center`, `range`, `period`, `step` | A sawtooth wave |
| `lfo_square` | `center`, `range`, `period`, `duty` | A square wave, high for `duty` of each period; sends at each change |

- **`step`** is how often a message is sent: a note value (`q`, `sx`, …),
  or `clock` for every clock pulse (24 clock pulses/q).
- **`period`** is the length of one cycle, in note values or bars.
- The values a function sends are whole numbers from 0 to 127.
- If the receiving device needs smoother values, it smooths them itself.

## 5. The studio: cue track ports

```
track "SQ-1 cues"
  port "SQ1"  channel 1

track "Transport cues"
  port "Clock"
```

- Each cue control track of the song has a `track` entry with a `port`,
  as a voice track does.
- `channel` is 1 to 16. A cue track whose line places only `start`, `stop`
  or `continue` needs no channel; one that places a `note`, `cc` or
  `program` cue must have one.
- `delay_trigger` does not apply to cue tracks.
- There are no `destination` blocks.

## 6. Refused when the song loads

| Written | Why |
|---|---|
| `"Stop":q` with no `cue "Stop"` in `cue_definitions` | The cue is not defined. |
| Two `cue "LPF"` lines | A cue name is unique in the song. |
| `"LPF":q` where the definition is `cc 74` with no value | The use must give the value. |
| `"Start" 30:q` | Start, Stop and Continue carry no value. |
| `"LPF" 130:q` | A value is 0 to 127. |
| `"Start" <(start:20, end:100, step:q):w` | A function belongs on a `cc` or `note` cue. |
| A `_stop` with no running function of that cue | Nothing to stop. |
| `Start:q` (no quotes) | A cue is placed by its name in quotes. |
| `"Start"` with no length | Every element writes its length. |
| `C4:q`, `I:q`, `p:q`, `/:q`, `?:q` | Notes, chords, dynamics and the sample function belong on voice and dynamics lines. |

With the studio, the pair is refused when a cue track has no `track`
entry, or a track that places `note`, `cc` or `program` cues has no
channel.

## 7. A complete example

Song:

```
cue_definitions
  cue "Start"       start
  cue "Stop"        stop
  cue "Pattern 3"   program 3
  cue "LPF"         cc 74
  cue "LPF open"    cc 74 value 100
  cue "Organ"       program 17

track "Keys"
  type poly_voice
  notes pitched
  clef treble
  lead

track "Transport cues"
  type cue_control

track "SQ-1 cues"
  type cue_control

track "Keys cues"
  type cue_control

section "Verse"
  key C major  meter 4/4
  line "Keys"            | I:w | V7:w | I:w | I:w |
  line "Transport cues"  | r:q "Start":h. | r:w | r:w | r:h. "Stop":q |
  line "SQ-1 cues"       | "Pattern 3":w | "LPF" <(start:20, end:100, step:e):w | r:w | "LPF" <_stop:q "LPF open":h. |
  line "Keys cues"       | "Organ":w | r:w | r:w | r:w |
```

Studio:

```
port "Clock"
port "SQ1"
port "Harmony"

track "Keys"
  port "Harmony"  channel 1

track "Transport cues"
  port "Clock"

track "SQ-1 cues"
  port "SQ1"  channel 1

track "Keys cues"
  port "Harmony"  channel 1
```

The ramp on "SQ-1 cues" starts at CC 74 value 20 on bar 2, sends a value
every eighth note, and reaches 100 at its `_stop` on bar 4. "LPF open"
then sets 100.

## 8. Feasibility

All of the above can be built on the existing code.

- **Player:** turns each function into a series of messages at score
  positions, from its element to its `_stop`; the ALSA tick queue sends
  them like any other event. At the clock step, one controller sends
  about 48 messages per second at 120 beats/min, well inside a MIDI
  port's capacity. When playing starts inside a running function, the
  player computes the value in effect there (EFS-4.5).
- **Data model:** the song gains one song-wide list of cue definitions; a
  cue track no longer holds a list; a placed cue carries an optional value
  or a function with its parameters, or a `_stop`. The studio drops
  `destination` blocks and gives cue tracks a port and channel.
- **Documents and code affected:** EFS-3.1 and EFS-4.3 (cues name
  destinations; a V1 cue sends one plain message), EFS-3.8 (the deferred
  automation control track overlaps the functions), Song Notation's cue
  and destination sections and Q44, the cue dialogs (F3 E, F6) and their
  Cheat Sheet rows, and every canonical song that uses `destination`.

## 9. Not yet in the language

- **Passes:** limiting a cue in a repeated section to chosen passes
  (EFS-4.4). Today a cue fires on every pass.
- **Pulse bursts:** a cue that starts a burst of fast notes (EFS-4.7,
  later).

## To do

- **Highlight colour of a selected cue line:** a selected cue line is
  highlighted in a different colour from a selected voice track. Use the
  same highlight for both. (Found while testing, 17 Dec 2026.)

## Open questions

**OPEN_QUESTION Q1 (raised 17 Dec 2026 23:31):** The full specification of each function's parameters.
- Context: section 4 gives rough parameters only. Each function needs its parameters, their units and their ranges written out.
- To settle: `period` in note values and in bars; a rule tying `period` to `step`, since a period shorter than about two steps no longer shows the shape when sampled; whether `<` and `>` both stay, since `start` and `end` already give the direction.
- Raised: Jim and Claude, on the second cue design, 17 Dec 2026.

**OPEN_QUESTION Q2 (raised 17 Dec 2026 23:31):** What value holds after a function's `_stop`?
- Options: the last value sent holds; or the cue's definition value is sent at the stop.
- Needed for playing from a section (EFS-4.5), which sends the value in effect.
- Raised: Claude, 17 Dec 2026.

**OPEN_QUESTION Q3 (raised 17 Dec 2026 23:31):** What does a function vary on a `note` cue?
- Options: the velocity of a repeated note 36; or the note number.
- Raised: Claude, 17 Dec 2026.

**OPEN_QUESTION Q4 (raised 17 Dec 2026 23:31):** Parentheses or braces around a function's parameters?
- Context: Jim's first examples used braces (`lfo_sin {center:64, …}`). Song Notation writes functions with parentheses and no space before them: `trp(q q q)`, `euclid(3,8)`. This document uses parentheses, following Song Notation.
- Raised: Jim, 17 Dec 2026.

**Q5 (CLOSED, Jim, 17 Dec 2026):** Where is a cue for a voice track's device rendered?
- Conclusion: no notation is needed for cues aimed at a voice track. A cue control track can be given any port and channel, including a voice track's, so it covers that need. Where a cue line is rendered on screen is a separate question (Q6).
- Context: EFS-4.2 renders a cue aimed at a voice track above that track's staff. With `destination track "Keys"` gone, a cue track on the same port and channel as "Keys" sends the same MIDI, but nothing ties it to the "Keys" staff.
- Found: the requirement comes from the Concept Brief ("A voice track can carry cues too, for its own instrument (*e.g.* a patch change at section B), drawn above its staff"), added 4 Nov 2026, and was carried into EFS-4.1 to 4.3, Architecture.md, Data Model.md and Song Notation. Rendering above the staff was never built (Inventory, Step 5).
- Raised: Claude, 17 Dec 2026.

**OPEN_QUESTION Q6 (raised 17 Dec 2026 23:42):** Where is a cue line rendered on screen?
- Context: today every cue line is rendered at the top, above the lead line. That does not follow EFS-4.2 (a cue aimed at a voice track is rendered above that track's staff).
- Jim's suggestion: the musician chooses the place. A cue line added with N goes by default below the track that was selected when N was pressed. The dialog asks whether the line is song level (at the top, above all tracks, as today) or follows that track (below the track, as a dynamics line is). Several cue lines may be song level, above all tracks (F3).
- Affects: the EFS (EFS-4.2, the cue line rows), the Editor Keys Cheat Sheet (N and its dialog), and possibly the song or studio file, which would need to record the place.
- Raised: Jim, 17 Dec 2026.
