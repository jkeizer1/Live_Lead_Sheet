# Live Lead Sheet — Cue Language, second design

Revision 2 — 18 Dec 2026 (section 6 studio refusals rewritten; section 10, the cue dialog proposal; note cues removed; "1st repeat only" added; defined cues edited in the dialog's menu)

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
   with parameters that, for example, set its value and how often it sends.
4. **A function runs from its cue to its `_stop`.** In the first design a
   cue's effect ended with its element: one message, or a note held for
   the element's length. Now a function keeps running across elements and
   bars until its `_stop` cue. A cue track carries running state.
5. **One cue can send a stream of messages.** A function sends a message
   at each step, at a note value or note event or at each clock pulse, instead of one
   message per element.
6. **Several cue tracks per song,** to keep cues apart by purpose and to
   let two cues fire at the same moment.

## 1. Cue definitions

```
cue_definitions
  cue "Start"       start
  cue "Stop"        stop
  cue "Organ"       program 3
  cue "LPF"         cc 74
  cue "LPF open"    cc 74 value 100
```

- `cue_definitions` is written once in the song, outside any track.
- A cue name is in quotes, not empty, and unique in the song.
- A definition names the message and, where the message carries one, may
  give its value. A value given here is the default: a use may override it
  (section 3). A definition that gives no value requires every use to
  write one.
- A cue definition may not be the same as the message types (user cannot define "cc" as its name since cc may be written as the cue directly):
  so cue "start", cue "stop", cue "continue", cue "program", cue "cc" are all refused since they are already defined by Midi 
  and written directly into the cue line.

### Messages

| Message | Written | Value | Sends |
|---|---|---|---|
| Start | `start` | none | MIDI Start (FA) |
| Stop | `stop` | none | MIDI Stop (FC) |
| Continue | `continue` | none | MIDI Continue (FB) |
| Program change | `program 3`, or `program` | program 0 to 127 | Program Change on the track's channel |
| Control change | `cc 74 value 64`, or `cc 74` | value 0 to 127 | Control Change on the track's channel |

- There are no note cues: notes are played by voice tracks.
- The controller number (`cc 74`) is always in the definition. The value
  (program number, controller value) may be in the definition, at the
  use, or both.
- Numbers are whole numbers. A value out of range is refused with a
  message naming the value and its range.
- `start`, `stop` and `continue` carry no value and no channel; they reach
  every device listening on the track's port.

## 2. The cue control track

```
track "cues_track"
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
  line "cues_track"  | "Pattern 3":q "Start":h. | "LPF":w | "LPF" 30:w | r:w |
```

- **An element** is the cue's name in quotes, an optional value or
  function, a colon, and a length. The length is written on every element,
  with the note values and dots of rhythm notation (`w h q e sx tx`, up
  to three dots). A rest is `r` with its length.
- **A cue fires at the start of its element.** Each bar's elements fill
  the bar, as on any line.
- **One cue line per cue control track per section.** Repeats are the
  rhythm's: a cue inside a repeat fires on each pass.

### Values at the use

| Definition | Written on the line | Sends |
|---|---|---|
| `cue "LPF open"  cc 74 value 100` | `"LPF open":q` | CC 74, value 100 (the definition's) |
| `cue "LPF open"  cc 74 value 100` | `"LPF open" 30:q` | CC 74, value 30 (the use overrides) |
| `cue "LPF"  cc 74` | `"LPF" 64:q` | CC 74, value 64 |
| `cue "LPF"  cc 74` | `"LPF":q` | refused: the definition gives no value, so the use must |
| `cue "Organ"  program 3` | `"Organ":q` | Program Change 3 |
| `cue "Organ"  program 3` | `"Organ" 4:q` | refused: program carries no value |
| `cue "Start"  start` | `"Start" 30:q` | refused: Start carries no value |

As well as user defined cues, the cue messages may be used directly:
| Definition | Written on the line | Sends |
|---|---|---|
| `none` | `"start":q` | MIDI Start (FA) |
| `none` | `"stop":q` | MIDI Stop (FC) |
| `none` | `"continue":q` | MIDI Continue (FB) |
| `none` | `"program 3":q` | Program 3 |
| `none` | `"program" 3:q` | Program 3 |
| `none` | `"cc 74 value 64":q` | sends the cc and value |
| `none` | `"cc 74":q` | refused, incomplete with no value |
| `none` | `"cc 74" 64:q` | cc 74 value 64 |
| `none` | `"cc" 74 64:q` | cc 74 value 64 |

- Program numbers, controller numbers and controller values must be in MIDI range or refused.

### First repeat only

```
line "cues_track"  |% "Organ"("1st repeat only"):w | r:w %|
```

- `("1st repeat only")` follows the cue's name directly, before any
  value or function: `"LPF"("1st repeat only") 30:q`.
- The cue is sent on the first pass through the repeat only, not on the
  later passes.
- It is written only in a bar inside repeat signs; elsewhere it is
  refused.
- It is not about the section's plays: when the section plays again, the
  repeat starts over, and the cue is sent again on its first pass.
- A cue without it is sent on every pass.

### Functions at the use


A function takes the place of the value on a `cc` cue. It starts at its
element and runs until the same cue's `_stop`:

```
line "cues_track"  | "LPF" <(start:20, end:100, step:q):w | r:w | "LPF" <_stop:q r:h. |
line "cues_track"  | "cc 74" <(start:20, end:100, step:q):w | r:w | "LPF" <_stop:q r:h. |
line "cues_track"  | "LPF" lfo_square(center:64, range:20, period:q, duty:20%):w | r:w | "LPF" lfo_square_stop:w |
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
parameter named. 

| Function | Parameters | Sends |
|---|---|---|
| `<`, `>` | `start`, `end`,`step` | A ramp from `start` to `end`, rising (`<`) or falling (`>`), reaching `end` at its `_stop` |
| `<Rhythm`, `>Rhythm` | `start`, `end`, `line` | A ramp from `start` to `end`, rising (`<`) or falling (`>`), reaching `end` at its `_stop` |

- **`step`** is how often a message is sent: a note value (`q`, `sx`, …),
  or `clock` for every clock pulse (24 clock pulses/q).
- **`line`** is a line containing rhythms in the section; now the rhythm notes divide the ramp. 
  The number of notes is counted, and each such note event increments the ramp value till the _end.
  Each note from the named rhythm line triggers the cue with the new value.
- The values a function sends are whole numbers from 0 to 127.
- If the receiving device needs smoother values, it smooths them itself.

## 5. The studio: cue track ports

```
track ""cues_track"
  port "SQ1"  channel 1

track "Transport cues"
  port "Clock"
```

- Each cue control track of the song has a `track` entry with a `port`,
  as a voice track does.
- `channel` is 1 to 16. A cue track whose line places only `start`, `stop`
  or `continue` needs no channel; one that places a `cc` or `program` cue
  must have one.
- `delay_trigger` does not apply to cue tracks.
- There are no `destination` blocks.

## 6. Refused when the song loads

| Written | Why |
|---|---|
| `"Stop":q` with no `cue "Stop"` in `cue_definitions` | The cue is not defined. |
| Two `cue "LPF"` lines in cue_definitions | A cue name is unique in the song. |
| `"LPF":q` where the definition is `cc 74` with no value | The use must give the value. |
| `"Start" 30:q` | Start, Stop and Continue carry no value. |
| `"LPF" 130:q` | A value is 0 to 127. |
| `"Start" <(start:20, end:100, step:q):w` | A function belongs on a `cc` cue. |
| `"Organ"("1st repeat only"):w` in a bar outside repeat signs | "1st repeat only" belongs inside a repeat. |
| A `_stop` with no running function of that cue | Nothing to stop. |
| `Start:q` (no quotes) | A cue is placed by its name in quotes. |
| `"Start"` with no length | Every element writes its length. |
| `C4:q`, `I:q`, `p:q`, `/:q`, `?:q` | Notes, chords, dynamics and the sample function belong on voice and dynamics lines. |

When the song is loaded with its studio, both are refused if:

- a cue control track of the song has no `track` entry in the studio, so
  its cues have no port to go to; or
- a cue control track's line places a `cc` or `program` cue, and
  the track's studio entry gives no `channel` for that message.


## 7. A complete example

Song:

```
cue_definitions
  cue "Start"       start
  cue "Stop"        stop
  cue "Organ"       program 3
  cue "LPF"         cc 74
  cue "LPF open"    cc 74 value 100
  cue "Piano"       program 17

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
  line "SQ-1 cues"       | "Organ":w | "LPF" <(start:20, end:100, step:e):w | r:w | "LPF" <_stop:q "LPF open":h. |
  line "Keys cues"       | "Piano":w | r:w | r:w | r:w |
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
  Dec 18: Jim's Response: A cue annotation may stipulate per EFS-4.4.
  Example: | "My Cue"("1st repeat only"):w | may be written, but only iside a bar inside a repeat.
  If the section plays > 1 the cues are again played (and the first cue in a repeated bar is again issued, once).
  A cue without ("1st repeat only") is issued regularly (and so each time within repeated bars).
  Do not confuse EFS-4.4 to repeated section plays or repeated use of the cue in a line.
 
- **Pulse bursts:** a cue that starts a burst of fast notes (EFS-4.7,
  later). 
  Dec 18: Jim's Response: EFS-4.7 is out of scope (as it says); Do not implement, do not ask again, it is a deferred idea.

## 10. The cue dialog (proposal, 18 Dec 2026)

Opened by Enter on a cue line's selected bar in the Section Editor (F3).
The dialog places one cue in that bar. Nothing is written before Accept.

```
┌ Cue on "SQ-1 cues", bar 2 ──────────────────────────────────────────────┐
│ Defined cues            │ "LPF"   cc 74, no value in the definition       │
│   Start      start      │                                                 │
│   Stop       stop       │ At        beat  1  2  3  4    then  –  e  +  a  │
│   Organ      program 3  │ Length    w  h  q  e  sx  tx     dots 0  1  2  3 │
│ ▸ LPF        cc 74      │ Sends     value   ramp   ramp on a line   stop  │
│   LPF open   cc 74 100  │ Value     [ 64 ]                                │
│   + New cue             │ Start     [ 20 ]    End  [ 100 ]                │
│ Plain message           │ Step      q  e  sx  tx  clock                   │
│   start                 │ Line      "Keys"  "Bass"                        │
│   stop                  │ Passes    every pass   1st repeat only          │
│   continue              │                                                 │
│   program               │ Writes    "LPF" <(start:20, end:100, step:e):w  │
│   cc                    │                                                 │
│                         │ [ Accept ]   [ Remove ]   [ Cancel ]            │
└─────────────────────────┴─────────────────────────────────────────────────┘
```

A defined cue being changed, in its own row of the menu:

```
│ ▸ Name     [ LPF  ]     │
│   Message  [ ] start    │
│            [ ] stop     │
│            [ ] continue │
│            [ ] program  │
│            [X] cc       │
│   Number   [ 74 ]       │
│   Value    [ none ]     │
```

- **Left, the menu:** the song's `cue_definitions` with their messages,
  a "+ New cue" row, then the five plain messages. ↑ ↓ move in the menu;
  → enters the fields.
- **The defined cues are edited in the menu,** without leaving the
  dialog:
  - Ins, or Enter on "+ New cue": a new definition, opened in its row.
  - E on a defined cue: its name and message opened in its row.
  - In an opened row:
    - Name: typed between the brackets.
    - Message: five check boxes, one marked at a time. A click or Enter
      marks a box with X and clears the others.
    - Number: the program number when `program` is marked, the
      controller number when `cc` is marked. A program's Number may be
      `none` (every use must then give it); a controller's may not.
    - Value: the controller's value when `cc` is marked, or `none` when
      the definition gives no value (every use must then give one).
    - A field the marked message does not take shows `[not applicable]`:
      Value for `program`; Number and Value for `start`, `stop` and
      `continue`. (The MIDI 1.0 specification calls a Program Change's
      one data byte its program number, and a Control Change's two data
      bytes its controller number and value.)
    - Enter on the last field writes the definition to
      `cue_definitions`; Esc drops the change.
  - Delete on a defined cue: removes its definition, the first press
    asking. When lines place the cue, the question says where, e.g.
    `"LPF" is placed 3 times: Verse bars 2 and 4, Chorus bar 1. Delete
    again removes the cue and every use (each becomes a rest); Esc keeps
    it.`
  - A renamed cue is renamed on every line that places it.
  - Refused, with the reason in the row: a name already used or a
    message name (section 1); a change that a placed use
    no longer fits (a value at a use when the message is now `start`).
  - A definition edit is written when Enter closes its row, apart from
    Accept, which places a cue in the bar.
- **Right, the fields** shown are only those the chosen cue takes:

| Chosen | Fields |
|---|---|
| a defined `start`, `stop`, `continue`; plain `start`, `stop`, `continue` | At, Length |
| a defined `program` | At, Length, Program (filled with the definition's; changeable only when the definition gives none) |
| plain `program` | At, Length, Program |
| a defined `cc` | At, Length, Sends; then Value, or Start End Step, or Start End Line |
| plain `cc` | At, Length, Controller, Sends; as above |

- **Passes** is shown for every cue, only when the bar is inside repeat
  signs: `1st repeat only` writes `("1st repeat only")` after the name.

- **Sends** (cc only): `value` sends one message; `ramp` writes `<` or `>`
  with a step; `ramp on a line` writes `<Rhythm` or `>Rhythm` with a line
  of the section; `stop` writes the `_stop` of the ramp running at this
  point (offered only when one runs).
- **`<` or `>` is chosen from Start and End:** End above Start writes `<`,
  below writes `>`.
- **Writes** shows the exact element text Accept puts in the bar.
- **At and Length:** At is a beat of the bar, then on that beat (`–`),
  a sixteenth after (`e`), an eighth after (`+`) or three sixteenths after
  (`a`). The cue starts there and its element
  has the chosen length. Accept writes the element there and makes the
  rest of the bar rests, keeping the other cues of the bar that do not
  overlap the new one. When the dialog opens on a beat where a cue starts,
  that cue is loaded into the dialog; Remove makes it a rest.
- Accept refuses, with the reason in the dialog, what the loader refuses
  (section 6): a value out of range, a value missing, a stop with no ramp.

### Assumptions in the proposal

1. **`<Rhythm` is written** `"LPF" <Rhythm(start:20, end:100, line:"Bass"):w`,
   and stopped with `"LPF" <Rhythm_stop:q`. The line's notes from the cue
   to the stop are counted; the first sends `start`, the last `end`.
2. **A `<` ramp** sends `start` at its cue, a value at each step, and
   `end` at its `_stop`.

### Build order

1. The language: `cue_definitions`, values at the use, plain messages,
   `("1st repeat only")`, studio `track` entries for cue tracks (port and
   channel), `destination` and note cues gone; canonical songs changed to
   suit.
2. The dialog, with the definitions edited in its menu.
3. The ramps (`<`, `>`, `<Rhythm`, `>Rhythm`) in the player.

## Step 1 built (18 Dec 2026): notes for the document updates

What the code now does, where this document left it open or the docs
will need it:

1. **`cue_definitions` is written once, before the sections** (before or
   between the track blocks). A second block is refused.
2. **A cue's name may not read as a message:** a message word (`start`,
   `stop`, `continue`, `program`, `cc`), then only numbers or `value`.
   `"start"` and `"cc 74"` are refused as names; `"Start"` and
   `"start pad"` are names.
3. **A `cue` line inside a track block is refused,** with the advice to
   move it under `cue_definitions` and drop its destination. A
   `destination` block in a studio is refused the same way.
4. **Repeat signs in Song Notation are `|% ... %|`;** the example in
   section 3 ("First repeat only") writes `|: ... :|`. Dec 18th: Corrected the typo, no |: :| remain.
5. **A later pass of a repeat holds a rest** where the first pass has a
   cue written `("1st repeat only")`.
6. **R on a cue line** makes a rest the song's first defined cue (it was
   the track's first cue).
7. **F6, studio pane:** a cue control track shows its port and channel;
   the "Cue destinations" rows are gone. A cue track whose line places a
   `program` or `cc` cue and has no channel is listed as unable to play.
8. **Note cues are gone from the language;** the player's message type
   still has a note variant, which no cue produces.
9. **Jim's own songs in `songs/`** that still write `destination` or a
   `cue` line in a track block no longer load until converted.

Documents to update at the end: Song Notation (cue and destination
sections), the EFS (section 4 and EFS-3.1), README (new canonical folder
`cue_plan/`, the new `song_file/` and `studio_file/` cases), the
song_notation_test explainer, the Editor Keys Cheat Sheet (R and E on a
cue line).

## Step 2 built (18 Dec 2026): the dialog, notes for the document updates

Keys as built (for the Cheat Sheet and EFS at the end):

- **Enter** on a cue line's bar opens the dialog, on the bar's first cue
  if it has one.
- **Menu:** Up/Down choose; Right or Enter go to the fields (Enter on
  "+ New cue" opens a new definition); Ins a new definition; E changes the
  chosen definition; Delete asks, Delete again deletes it and its uses;
  Esc closes (after the first Delete, Esc keeps the definition).
- **Fields:** Up/Down move (Up from At goes back to the menu); Left/Right
  move At by a sixteenth, change the length, switch Passes, or move
  between the buttons; digits type a number; `.` adds a dot to the length
  (after three, none); Enter on a field accepts, on a button does it.
- **An opened definition:** Up/Down rows; type the name and numbers;
  Enter on Name or Number moves down, on a check box marks it, on Value
  writes the definition; Esc drops the change.
- **Clicks** work on every menu row, choice, check box, field label and
  button.
- When At moves to where a cue starts, that cue is loaded, so Remove and
  Accept act on it.
- Ramps (Sends) come with step 3.

## Step 3 plan (18 Dec 2026): ramps

Decided by Jim before starting:

1. **A ramp and its `_stop` are in the same section.** A ramp with no
   `_stop` in its section is refused.
2. **No value in effect partway through a ramp yet.** Playing starts at
   a section's start, so it never starts inside a ramp. When playing from
   inside a section is added, it computes the ramp's value there.

Parts: the language (`<`, `>`, `<Rhythm`, `>Rhythm` and their `_stop`s,
on `cc` cues only, with canonical files for each refusal); the player (a
cc message at each step or clock pulse, or on each note of the named
line, the last sending exactly `end`, with a test asserting it); the
dialog's Sends row and its Start, End, Step and Line fields.

## To do

- **A missing track line drawn without repeat signs:** in a section with
  repeat signs, a track that has no line there is drawn in F3 as a rest
  line without the repeat signs. The song reads correctly; only the
  drawing is wrong. (Found in f3_marks.song, 18 Dec 2026.)

- **Highlight colour of a selected cue line:** a selected cue line is
  highlighted in a different colour from a selected voice track. Use the
  same highlight for both. (Found while testing, 17 Dec 2026.)

- **All documents still need to be updated**
  (song notation, anything in EFS, the editor guides and cheet sheets, architecture)

## Open questions

**Q1 (CLOSED, Jim, 18 Dec 2026):** The full specification of each function's parameters.
- Conclusion: the functions are `<`, `>`, `<Rhythm` and `>Rhythm` only, with the parameters of section 4; all LFO functions are removed. A `<` ramp sends `start` at its cue, a value at each step and `end` at its `_stop`; a `<Rhythm` ramp sends `start` on the first note of the named line after its cue and `end` on the last before its `_stop` (section 10).
- Context: section 4 gives rough parameters only. Each function needs its parameters, their units and their ranges written out.
- To settle: `period` in note values and in bars; a rule tying `period` to `step`, since a period shorter than about two steps no longer shows the shape when sampled; whether `<` and `>` both stay, since `start` and `end` already give the direction.
- Raised: Jim and Claude, on the second cue design, 17 Dec 2026.
- Answered Dec 18 by Jim: the above specification is now complete (ask for clarifications)
  All LFO style functions are now excluded (they were a bad idea).  Only the functions named above are to be implemented.
  So the "rough" paramters should now be fully specified; ask if they are not complete or if they contradict.

**Q2 (CLOSED, Jim, 18 Dec 2026):** What value holds after a function's `_stop`?
- Conclusion: a ramp reaches its `end` value at its `_stop`, and the last value sent holds. Not reaching `end` is a bug, caught by a test that asserts the last value sent is `end`; when playing, no correcting jump is sent.
- Options: the last value sent holds; or the cue's definition value is sent at the stop.
- Needed for playing from a section (EFS-4.5), which sends the value in effect.
- Raised: Claude, 17 Dec 2026.
- Dec 18: Jim's Response: If the functions are implemented correctly the final value is the value given.
  If the final value is not reached that indicates a miscalculation in the program or a bug.
  For test cases, if the final value is not reached provide an Assert test to find it.
  For playing, the value holds the last value so that there is no jarring "big jump" to a final value.
  Testing should have caught this not the musician.

**Q3 (CLOSED, Jim, 18 Dec 2026):** What does a function vary on a `note` cue?
- Conclusion: note cues are removed altogether, with note ramps and velocity ramps. Notes are played by voice tracks, which already do this.
- Options: the velocity of a repeated note 36; or the note number.
- Raised: Claude, 17 Dec 2026.
- Dec 18: Jim's Response: We already have a dynamics capability to vary the the velocity.
  See the updated example above. The idea is that we can step the note pitch over a time period without 
  the composer (person) having to write it out. The stepping would be diatonic or chromatic as noted as
  a paramter.
  If this is a requirement that involves edge cases or is expensive in tokens to implement just
  drop the whole requirement to step notes in some sort of ramp.  
  If there are any more than about two questions by you on this I prefer we defer this feature priotitizing
  everything else.
  

**Q4 (CLOSED, Jim, 18 Dec 2026):** Parentheses or braces around a function's parameters?
- Conclusion: parentheses, as in Song Notation: `<(start:20, end:100, step:q)`.
- Context: Jim's first examples used braces (`lfo_sin {center:64, …}`). Song Notation writes functions with parentheses and no space before them: `trp(q q q)`, `euclid(3,8)`. This document uses parentheses, following Song Notation.
- Raised: Jim, 17 Dec 2026.
- Dec 18, Jim: yes to () and that lfo_sin reference is only for decision context, lfos are no longer specified at all.

**Q5 (CLOSED, Jim, 17 Dec 2026):** Where is a cue for a voice track's device rendered?
- Conclusion: no notation is needed for cues aimed at a voice track. A cue control track can be given any port and channel, including a voice track's, so it covers that need. Where a cue line is rendered on screen is a separate question (Q6).
- Context: EFS-4.2 renders a cue aimed at a voice track above that track's staff. With `destination track "Keys"` gone, a cue track on the same port and channel as "Keys" sends the same MIDI, but nothing ties it to the "Keys" staff.
- Found: the requirement comes from the Concept Brief ("A voice track can carry cues too, for its own instrument (*e.g.* a patch change at section B), drawn above its staff"), added 4 Nov 2026, and was carried into EFS-4.1 to 4.3, Architecture.md, Data Model.md and Song Notation. Rendering above the staff was never built (Inventory, Step 5).
- Raised: Claude, 17 Dec 2026.

**Q6 (CLOSED, Jim, 18 Dec 2026):** Where is a cue line rendered on screen?
- Conclusion: every cue line is rendered at the very top, above all tracks, one smaller line under another, as today. The musician cannot place a cue line below a track.
- Context: today every cue line is rendered at the top, above the lead line. That does not follow EFS-4.2 (a cue aimed at a voice track is rendered above that track's staff).
- Jim's suggestion: the musician chooses the place. A cue line added with N goes by default below the track that was selected when N was pressed. The dialog asks whether the line is song level (at the top, above all tracks, as today) or follows that track (below the track, as a dynamics line is). Several cue lines may be song level, above all tracks (F3).
- Affects: the EFS (EFS-4.2, the cue line rows), the Editor Keys Cheat Sheet (N and its dialog), and possibly the song or studio file, which would need to record the place.
- Raised: Jim, 17 Dec 2026.
- Dec 18: Jim: keep it as is with the smaller cue lines one by one at the very top; provide no option for the user to position
  it below a given track; this should keep the UI visual layout more consistent.

**OPEN_QUESTION Q7 (raised 18 Dec 2026 12:51):** Do the program's other deletes follow the cue delete?
- Context: deleting a defined cue that lines still place now names every use; a second Delete removes the cue and every use (section 10). Jim: this should be the standard for every delete of something in use, instead of refusing and leaving the musician to find each use.
- To do once the cue work is done: list the deletes that refuse while their item is in use (likely a track in F6 that lines still use, a section the song composition plays), and for each propose the same Delete, Delete behaviour.
- Raised: Jim, on the cue dialog, 18 Dec 2026.
