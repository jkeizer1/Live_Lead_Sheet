# Live Lead Sheet — Cue Specification

Revision 4 — 23 Dec 2026 (sections 1, 5, 8 and 9: a cue's hint of at most 20 characters and its notes in a `cue_notes` block; the example cue is ArpDiv)

Revision 3 — 23 Dec 2026 (section 6: the cue R places is the nearest cue before the rest on the line)

Revision 2 — 23 Dec 2026 (section 5: a cue is a standard note with its small symbol above it; section 9: a symbol name fontaudio does not list is refused)

Revision 1 — 23 Dec 2026 (first version: `Cue_2.md` and `Cue_3.md` combined, with the decisions of the 23 Dec 2026 review)

This document specifies cues: what a cue sends, how the song holds cues,
how cue lines are rendered and composed, and the two cue dialogs. It
replaces `Cue_2.md` and `Cue_3.md`, which stay in git as the record of
how the design came about. It is the reference for carrying cues into
the Experience Functional Specification (section 4), `Song Notation.md`,
`Data Model.md` and the Editor Keys Cheat Sheet.

## Overview

A cue is a MIDI message, or a stream of messages, sent at a point in a
section. Cues are held in two places in the song:

1. **`cue_definitions`:** each cue is defined once for the whole song, by
   name, with its message, its symbol, its default value (if any) and its
   default delay.
2. **Cue lines:** a voice track may have cue lines in a section. A cue
   line places cues in rhythm notation, each with its own value, function
   or delay where needed.

A cue line belongs to its voice track. Its cues go to the voice track's
port and channel, set in the studio. The studio holds nothing else for
cues.

## 1. Cue definitions

```
cue_definitions
  cue "start"     start                                symbol "fad-play"
  cue "stop"      stop                                 symbol "fad-stop"
  cue "continue"  continue                             symbol "fad-forward"
  cue "program"   program 14                           symbol "fad-preset-a"
  cue "LPF"       cc 74                                symbol "fad-filter-lowpass"
  cue "LPF open"  cc 74 value 100                      symbol "fad-filter-lowpass"
  cue "ArpDiv"    cc 50 value 82   delay_cue 20 ms     symbol "fad-arpplayorder"  hint "Arp division"

cue_notes "ArpDiv"
  The Korg Volca FM arpeggiator division is controlled via MIDI CC 50,
  the 0–127 range divided into 11 rhythmic subdivisions:

  Division    Decimal CC Range
  1/12        0 – 11
  1/8         12 – 23
  ...
cue_notes_close
```

- `cue_definitions` is written once in the song, before the sections
  (before or between the track blocks). A second block is refused.
- **A cue is used only through its definition.** A line names the cue;
  no message is written directly on a line.
- **Four fixed names:** `start`, `stop`, `continue` and `program`. Each
  is defined under its own name with its own message. They cannot be
  renamed or deleted.
- **Every other definition is a named `cc` cue.** Its name is in quotes,
  not empty, and unique in the song. It may not be one of the four fixed
  names or `cc`, and it may not read as a message: a message word
  (`start`, `stop`, `continue`, `program`, `cc`) followed only by numbers
  or `value`. `"start pad"` and `"Start"` are names; `"cc 74"` is not.
- **The controller number** (`cc 74`) is always in a `cc` definition.
- **Default value:** a `cc` definition may give a controller value
  (`value 100`); `program` may give a program number (`program 14`). A
  use may override the default (section 3). A definition that gives no
  value requires every use to write one.
- **Default delay:** every definition, the four fixed names included, has
  a default `delay_cue` in ms: 0 ms unless the definition writes one
  (`delay_cue 20 ms`). A use may override the default (section 3).
- **Symbol:** every definition names its cue symbol (section 5). There
  is no default symbol: a definition without one is refused. The song
  names a symbol by its fontaudio glyph name (`symbol "<glyph name>"`),
  which stays valid as more glyphs are added.
- **Hint:** a definition may give a short hint, at most 20 characters
  (`hint "Arp division"`). It says in a few words what the cue does or
  what its values mean.
- **Notes:** a definition may have notes: any text, over as many lines as
  needed, for what a hint cannot hold, such as a device's table of value
  ranges. They are written in a `cue_notes "<name>"` block ending with
  `cue_notes_close`, after `cue_definitions`, at most one block per cue.
  The block's lines are kept as written, less their common indent; nothing
  inside is read as notation, so `#`, `|` and `---` are text. Renaming or
  deleting a cue renames or deletes its notes.

### Messages

| Message | Defined as | Value | Sends |
|---|---|---|---|
| Start | `cue "start" start` | none | MIDI Start (FA) |
| Stop | `cue "stop" stop` | none | MIDI Stop (FC) |
| Continue | `cue "continue" continue` | none | MIDI Continue (FB) |
| Program change | `cue "program" program 14`, or `cue "program" program` | program number 0 to 127 | Program Change on the track's channel |
| Control change | `cue "LPF" cc 74 value 64`, or `cue "LPF" cc 74` | value 0 to 127 | Control Change on the track's channel |

- There are no note cues: notes are played by voice tracks.
- Numbers are whole numbers. A value out of range is refused with a
  message naming the value and its range.
- `start`, `stop` and `continue` carry no value and no channel; they
  reach every device listening on the track's port. A track that holds
  only these cues still has a channel in the studio, which they do not
  use.

## 2. Cue lines

- **A cue line is a line type of a voice track,** as a dynamics line is.
  There is no cue track type.
- In a section, a voice track has no cue lines until one is added. The
  musician adds cue lines and removes them. A track may have several cue
  lines in a section, so that several cues for one device can be sent at
  one instant: for example, the Volca FM's Arp Type (cc 49) and Arp
  Division (cc 50) on the same beat.
- Each cue line is a rhythm of its own: rests and cues, one at a time,
  filling each bar, as on any line. Repeats are the rhythm's: a cue
  inside a repeat is sent on each pass, unless it is marked "1st repeat
  only" (section 3).
- **Every cue line of a track goes to that track's port and channel.**
  There is no port or channel per line.
- **The track's studio `delay_trigger` applies to its cue lines,** as to
  its notes. A cue's `delay_cue` adds to it.
- **Order at one instant:** cues of one track's cue lines that are sent at
  the same instant go top line first. The order of the cue lines sets the
  order of the messages (for example, a Bank Select before the Program
  Change it applies to).
- Removing a cue line removes its cues.

### In the song text

A cue line names its voice track and its number, after `cue_line`.
`cue_line` with no number is line 1.

```
section "Verse"
  key C major  meter 4/4
  line "VolcaFM"               | C4:q E4:q G4:q E4:q |
  line "VolcaFM"  cue_line     | "ArpType" 40:q r:q "ArpType" 0:q r:q |
  line "VolcaFM"  cue_line 2   | "ArpDiv"(delay_cue:20ms) 82:q r:h. |
```

On beat 1, cue line 1 sends cc 49 value 40 and cue line 2 sends cc 50
value 82, both on the Volca FM's channel. The cc 50 message is sent
20 ms after beat 1.

## 3. Placing cues

- **An element** is the cue's name in quotes, then optionally its
  options in parentheses, then optionally a value or function, then a
  colon and a length. The length is written on every element, with the
  note values and dots of rhythm notation (`w h q e sx tx`, up to three
  dots). A rest is `r` with its length.
- **A cue is sent at the start of its element,** plus its delay.

### Options in parentheses

The options follow the cue's name directly, before any value or
function. Two options exist; when both are written they share the
parentheses:

```
"ArpDiv"(delay_cue:20ms) 82:q
"LPF"("1st repeat only") 30:q
"LPF"("1st repeat only", delay_cue:20ms) 30:q
```

**`delay_cue`** overrides the definition's default delay for this use.

- The cue is sent that many ms after its instant.
- Like `delay_trigger`, the delay is clock time in ms, not ticks,
  because a device's response time does not change with tempo. Some
  devices may need time between control changes.

**`"1st repeat only"`** sends the cue on the first pass through a repeat
only.

- It is written only in a bar inside repeat signs (`|% … %|`);
  elsewhere it is refused.
- A later pass holds a rest where the first pass has the cue.
- It is not about the section's plays: when the section plays again, the
  repeat starts over, and the cue is sent again on its first pass.
- A cue without it is sent on every pass.

```
line "Keys"  cue_line  |% "program"("1st repeat only") 3:w | r:w %|
```

### Values at the use

| Definition | On the line | Sends |
|---|---|---|
| `cue "LPF open"  cc 74 value 100` | `"LPF open":q` | CC 74, value 100 (the definition's) |
| `cue "LPF open"  cc 74 value 100` | `"LPF open" 30:q` | CC 74, value 30 (the use overrides) |
| `cue "LPF"  cc 74` | `"LPF" 64:q` | CC 74, value 64 |
| `cue "LPF"  cc 74` | `"LPF":q` | refused: the definition gives no value, so the use must |
| `cue "program"  program 14` | `"program":q` | Program Change 14 (the definition's) |
| `cue "program"  program 14` | `"program" 3:q` | Program Change 3 (the use overrides) |
| `cue "program"  program` | `"program":q` | refused: the definition gives no program number, so the use must |
| `cue "start"  start` | `"start" 30:q` | refused: Start carries no value |

### Functions at the use

A function takes the place of the value on a `cc` cue. It starts at its
element and runs until the same cue's `_stop`:

```
line "SQ-1"  cue_line  | "LPF" <(start:20, end:100, step:q):w | r:w | "LPF" <_stop:q r:h. |
line "SQ-1"  cue_line  | "LPF" <Rhythm(start:20, end:100, line:"Bass"):w | r:w | "LPF" <Rhythm_stop:q r:h. |
```

- **A function runs from its element to its `_stop` element,** across
  elements and bars. The length on the function's element only places
  the next element.
- **A function and its `_stop` are in the same section.** A function
  with no `_stop` in its section is refused.
- **The `_stop` names the cue,** so two functions running on one track
  (on different controllers) stop separately.
- **Other cues may be placed on the track while a function runs.**
- **A function at the use overrides any value in the definition.**

## 4. Functions

Each function is a name and its parameters in parentheses, every
parameter named.

| Function | Parameters | Sends |
|---|---|---|
| `<`, `>` | `start`, `end`, `step` | A ramp from `start` to `end`, rising (`<`) or falling (`>`): `start` at its cue, a value at each step, and `end` at its `_stop` |
| `<Rhythm`, `>Rhythm` | `start`, `end`, `line` | A ramp from `start` to `end`, rising (`<`) or falling (`>`): one value on each note of the named line from the cue to the `_stop`; the first note sends `start`, the last `end` |

- **`step`** is how often a message is sent: a note value (`q`, `sx`, …),
  or `clock` for every clock pulse (24 clock pulses/q) or divisions of
  the clock (every n clock pulses) or issued each note on the control line.
- **`line`** names a line of the section that holds a rhythm. Its notes
  from the cue to the `_stop` are counted, and each note sends the next
  value of the ramp.
- The values a function sends are whole numbers from 0 to 127. If the
  receiving device needs smoother values, it smooths them itself.
- **After the `_stop`, the last value sent holds.** A ramp sends exactly
  its `end` value last; a test asserts it. When playing, no correcting
  jump is sent.
- **Playing starts at a section's start,** so it never starts inside a
  ramp. When playing from inside a section is added, the player computes
  the value in effect there (EFS-4.5).

## 5. On screen

- **A track's cue lines are rendered below its notes line,** under its
  dynamics line, one under another. Every track shows its own cue lines.
- Each cue line is rendered as any line, on one staff line: rests, and
  each cue as a note in standard notation, with the notehead, stem, flags
  and dots of its note value. Stems go down, leaving the room above the
  note for its cue symbol.
- **Cue symbols** come from the fontaudio font
  (`assets/fonts/fontaudio/`). A cue's symbol is drawn small, above its
  note. Each definition names its symbol (section 1). V1 offers no way to
  add symbols from the program.
- Cue names are not rendered as text on the line: on a line of short
  notes, text labels overlap.
- The use's value (controller value or program number) is rendered in
  small text above the cue symbol.
- The delay is not rendered.
- **While a cue is selected on a cue line,** the message line shows its
  name, value and hint: `"ArpDiv" 82: Arp division`. A cue with no hint
  shows its name and value.

### Hiding lines

- **H hides the selected line,** of any type: a notes line, a dynamics
  line or a cue line. H on a hidden line shows it again.
- **A hidden line is rendered as one short dashed row** with its name at
  the start, one row per hidden line. The purpose is to free rows of the
  view for editing other lines while showing that the line exists.
- ↑ and ↓ stop on the dashed row, so a hidden line can always be
  selected.
- Hiding changes the screen only: a hidden line still plays.
- Hiding is not composing: it is never written to the song file and is
  not an edit (nothing to save or undo), as for mute (EFS-5.16). A song
  always opens with every line shown.
- There is no key that hides every cue line at once.

### Moving lines and tracks

- **A click on a line's name, or Alt+Home, selects the line itself,** not
  a note. On a track's notes line this selects the track.
- **Alt+↑ or Alt+↓ then moves what is selected:**
  - A track moves among the tracks, with its dynamics and cue lines. This
    changes the order of the tracks in the song.
  - A cue line moves among its track's cue lines. This changes the cue
    line numbers in the song, and so the order of the messages sent at
    one instant (section 2).
- ← or → returns to selecting notes; Alt+↑ or Alt+↓ then move the
  selected notes an octave, as before.

## 6. Composing a cue line

A cue line takes the same keys in the Section Editor (F3) as any line:

- ← and → move from element to element; bar and note keys work as on
  voice lines.
- ↑ and ↓ move among the cue lines and the other lines.
- R makes a rest a cue of the same length, and a cue a rest. The cue R
  places is the nearest cue before the rest on the line, by its name and
  value, without its options; when no cue comes before it, the song's
  first definition. In `"LPF" 40:q r:q "LVL" 90:q r:q`, R on beat 2 places
  `"LPF" 40` and R on beat 4 places `"LVL" 90`.
- 1 2 4 8 6 3 set the length (whole note to thirty-second note), and `.`
  adds a dot.
- D or Delete deletes; Ctrl+C, Ctrl+X and Ctrl+V copy, cut and paste.
- ( puts a function on the selected elements, as on any line: trp makes
  the selected time a triplet.
- **E** replaces the selected elements with typed text, as on any line.
  Along the bottom it offers the defined cue names, each with its default
  value or "no value". Picking one puts the name and its default into the
  text, to be edited. A cue with no default needs its value typed.
- **Ins** opens the menu of lines the section can take. "cue line" adds
  the next cue line to the selected voice track, below its last cue line.
- **Shift+Delete** deletes the selected line, a cue line too.

### The * key

- **\* or Enter on a cue line** opens the Cue Apply Dialog for the
  selected element. The element's place and length are the line's; the
  dialog does not set them.
- **\* on a voice track's note, when the track has cue lines,** moves the
  selection to the track's first cue line, at that note. The cue line's
  rest there is split so that a rest starts on the note's beat with the
  note's length, and that rest is selected. For example, against a
  quarter note on beat 2, a whole rest becomes a quarter rest, the
  selected quarter rest on beat 2, and a half rest.
- **\* on a voice track's note, when the track has no cue line,** opens
  the Cue Apply Dialog for that note. The cue line is created only on
  Apply, with the cue placed as above.

## 7. The Cue Apply Dialog

```
┌ Cue Definitions ──────────────────────┬── Cue applied on "VolcaFM" ───────────────┐
│                                       │                                           │
│   LVL      <symbol>  cc 41 32         │ Placement                                 │
│   SPD      <symbol>  cc 43            │      cue line 2, bar 1                    │
│   Vel      <symbol>  cc 45 32         │      beat 1, quarter note                 │
│   ArpType  <symbol>  cc 49 15         │ ArpDiv                                    │
│ ▸ ArpDiv   <symbol>  cc 50 82         │    Value      [ 25 ]                      │
│   program  <symbol>  14               │    Sends      value  ramp  ramp on a line │
│   start    <symbol>                   │    Cue delay  [ 0 ] ms                    │
│   stop     <symbol>                   │    Passes     every pass  1st repeat only │
│   continue <symbol>                   │                                           │
│                                       │  Writes    "ArpDiv" 25:q                  │
│                                       │                                           │
│ [New]   [Edit]   [Delete]             │  [Apply]   [Cancel]                       │
└───────────────────────────────────────┴───────────────────────────────────────────┘
```

- Two panels. Tab moves between them. Moving to the left panel puts the
  cursor on the definition chosen on the right.
- Opened on an element that is a cue, the dialog starts with that cue
  chosen and its values filled in. Opened on a rest, it starts with the
  cue R would place (section 6).

### Left panel: the cue definitions

- Lists the song's `cue_definitions`: each cue's name, symbol, CC number
  and default value. The four fixed names are listed too.
- ↑ and ↓ move ▸.
- **Enter** chooses the cue under ▸: the right panel takes its fields, and
  the cursor moves to the right panel's first field, or to Apply for
  `start`, `stop` and `continue`. A value the use already writes is kept.
- **New** and **Edit** open the Cue Definition Dialog (section 8).
- **Delete** removes the definition under ▸, the first press asking. When
  lines place the cue, the question says where, e.g. `"LPF" is placed 3
  times: Verse bars 2 and 4, Chorus bar 1. Delete again removes the cue
  and every use (each becomes a rest); Esc keeps it.` The four fixed
  names cannot be deleted.

### Right panel: the cue applied

- **Placement:** the cue line, bar, beat and note value of the selected
  element. Shown only; the line sets them.
- **The chosen cue's name,** then only the fields that cue takes:
  - **Value:** for a `cc` cue, the controller value; for `program`, the
    field is labelled **Program number**. Filled with the definition's
    default. Required when the definition gives none. `start`, `stop`
    and `continue` have no value field.
  - **Sends** (`cc` only): `value` sends one message; `ramp` writes `<`
    or `>` with Start, End and Step; `ramp on a line` writes `<Rhythm` or
    `>Rhythm` with Start, End and Line; `stop` writes the `_stop` of the
    ramp running at this point (offered only when one runs). End above
    Start writes `<`, below writes `>`.
  - **Cue delay** in ms: filled with the definition's default; a changed
    value writes `delay_cue` on the use.
  - **Passes:** only on a bar inside repeat signs: every pass, or 1st
    repeat only.
- **Writes** shows the element exactly as the song will hold it.
- **Apply** writes the element. Apply refuses, with the reason in the
  dialog, what the loader refuses (section 9): a value out of range, a
  value missing, a stop with no ramp.
- **Cancel** or Esc writes nothing.

## 8. The Cue Definition Dialog

Opened by New or Edit in the Cue Apply Dialog's left panel. It shows only
the fields of the one definition being made or changed. It never places a
cue.

| Definition | Fields |
|---|---|
| A named `cc` cue | Name, CC number, Default value (or none), Default delay (ms), Symbol, Hint (+ notes) |
| `start`, `stop`, `continue` | Symbol, Default delay (ms), Hint (+ notes) |
| `program` | Symbol, Default program number (or none), Default delay (ms), Hint (+ notes) |

- **Symbol** opens a pop-up grid of the available cue symbols.
- **Default delay** starts at 0 ms.
- **Hint** takes at most 20 characters: typing stops at 20, and a longer
  paste is cut at 20.
- **+** beside Hint opens the Notes window: the cue's notes, typed or
  pasted (Ctrl+V) over as many lines as needed. Enter starts a new line;
  Done keeps the text; Esc drops the change. The notes are shown only
  here.
- **[Update]** writes the definition to `cue_definitions`, and its notes
  to their `cue_notes` block; **[Cancel]** or Esc drops the change.
- Refused, with the reason in the dialog: a name already used, a fixed
  name or a name that reads as a message (section 1), a definition with
  no symbol, and a change that a placed use no longer fits.
- A renamed cue is renamed on every line that places it.
- **Changing a default value changes only the uses that write no value
  of their own.** A use that writes its own value keeps it, as an
  entry's setting overrides its section's. The same holds for the
  default delay.

## 9. Refused when the song loads

| Written | Why |
|---|---|
| `"Stop":q` with no `cue "Stop"` in `cue_definitions` | The cue is not defined. |
| `"cc 74" 64:q`, `"start":q` with no definition | A cue is used only through its definition. |
| Two `cue "LPF"` lines in `cue_definitions` | A cue name is unique in the song. |
| A second `cue_definitions` block | It is written once. |
| `cue "LPF"  cc 74` with no `symbol` | Every definition names its symbol. |
| `hint "Arpeggiator division"`, longer than 20 characters | A hint is at most 20 characters. |
| `cue_notes "ArpDvi"` with no `cue "ArpDvi"` | Notes belong to a defined cue. |
| Two `cue_notes "ArpDiv"` blocks | A cue has at most one block of notes. |
| `cue_notes "ArpDiv"` with no `cue_notes_close` | The block ends with `cue_notes_close`. |
| `symbol "fad-plya"`, a name not in `assets/fonts/fontaudio/fontaudio.json` | A symbol is one of fontaudio's glyphs, by the name fontaudio lists. |
| `cue "Organ"  program 3` | A named cue is a `cc` cue; program changes use `"program"`. |
| `cue "start"  stop` | A fixed name sends its own message. |
| `cue "cc 74"  cc 74` | A name may not read as a message. |
| `"LPF":q` where the definition is `cc 74` with no value | The use must give the value. |
| `"start" 30:q` | Start, Stop and Continue carry no value. |
| `"LPF" 130:q` | A value is 0 to 127. |
| `"start" <(start:20, end:100, step:q):w` | A function belongs on a `cc` cue. |
| `"program"("1st repeat only"):w` in a bar outside repeat signs | "1st repeat only" belongs inside a repeat. |
| A `_stop` with no running function of that cue | Nothing to stop. |
| A function with no `_stop` in its section | A function and its `_stop` are in the same section. |
| `start:q` (no quotes) | A cue is placed by its name in quotes. |
| `"start"` with no length | Every element writes its length. |
| `C4:q`, `I:q`, `p:q`, `/:q`, `?:q` on a cue line | Notes, chords, dynamics and the sample function belong on voice and dynamics lines. |
| `type cue_control` | Cue lines belong to voice tracks. |
| A `cue` line inside a track block | Cues are defined under `cue_definitions`. |
| A `destination` block in the studio | Cues go to their voice track's port and channel. |

## 10. A complete example

Song:

```
cue_definitions
  cue "start"     start             symbol "fad-play"
  cue "stop"      stop              symbol "fad-stop"
  cue "continue"  continue          symbol "fad-forward"
  cue "program"   program           symbol "fad-preset-a"
  cue "LPF"       cc 74             symbol "fad-filter-lowpass"
  cue "LPF open"  cc 74 value 100   symbol "fad-filter-lowpass"

track "Keys"
  type poly_voice
  notes pitched
  clef treble
  lead

track "SQ-1"
  type mono_voice
  notes pitched
  clef bass

section "Verse"
  key C major  meter 4/4
  line "Keys"                | I:w | V7:w | I:w | I:w |
  line "Keys"  cue_line      | "program" 17:w | r:w | r:w | r:w |
  line "SQ-1"                | C3:w | G2:w | C3:w | C3:w |
  line "SQ-1"  cue_line      | r:q "start":h. | r:w | r:w | r:h. "stop":q |
  line "SQ-1"  cue_line 2    | "program" 3:w | "LPF" <(start:20, end:100, step:e):w | r:w | "LPF" <_stop:q "LPF open":h. |
```

Studio:

```
port "SQ1"
port "Harmony"

track "Keys"
  port "Harmony"  channel 1

track "SQ-1"
  port "SQ1"  channel 1
```

"Keys" changes to program 17 on bar 1. On "SQ-1", Start is sent on
beat 2 of bar 1 to every device on port "SQ1", and Stop on beat 4 of
bar 4. The ramp starts at CC 74 value 20 on bar 2, sends a value every
eighth note, and reaches 100 at its `_stop` on bar 4. "LPF open" then
sets 100.

## 11. Building

### Built before this specification

From the second design (`Cue_2.md`, steps 1 and 2):

- `cue_definitions`, values at the use, direct messages, `("1st repeat
  only")`, studio `track` entries for cue tracks, `destination` and note
  cues refused.
- A cue dialog with beat and sixteenth buttons for the place, note value
  buttons for the length, and definitions edited in its menu. Enter on a
  cue line's bar opens it.
- R on a cue line places the song's first defined cue.
- F6 shows a cue control track's port and channel.
- The player's message type still has a note variant, which no cue
  produces.
- Jim's songs in `songs/` that write `destination` or a `cue` line in a
  track block no longer load until converted.

### What this specification changes in the code

- The language: cue lines on voice tracks (`cue_line n`); `type
  cue_control` and cue track studio entries removed; the four fixed
  names; named cues `cc` only; `symbol` required; `delay_cue` in
  definitions and at the use; direct messages removed. Canonical songs
  changed to suit.
- The player: `delay_cue` and the track's `delay_trigger` applied to cue
  lines; cues at one instant sent top line first.
- The screen: cue lines below their track; cue symbols with stems from
  fontaudio; the value above the symbol; H and the dashed row; moving
  lines with Alt+Home and Alt+↑ or Alt+↓.
- The dialogs: the Cue Apply Dialog and the Cue Definition Dialog
  replace the cue dialog of `Cue_2.md`.
- `crates/player/src/song_plan.rs` refuses `delay_trigger` on a track
  that is not a voice track; cue lines now take it from their voice
  track.

### Ramps

Not built yet. Parts: the language (`<`, `>`, `<Rhythm`, `>Rhythm` and
their `_stop`s, on `cc` cues only, with canonical files for each
refusal); the player (a cc message at each step or clock pulse, or on
each note of the named line, the last sending exactly `end`, with a test
asserting it); the dialog's Sends row and its Start, End, Step and Line
fields. At the clock step, one controller sends about 48 messages per
second at 120 beats/min, well inside a MIDI port's capacity.

### Documents to update from this specification

One document at a time:

- `Song Notation.md`: cue lines on voice tracks, `cue_definitions`, the
  element syntax, the studio (no cue track blocks; `delay_trigger`
  applies to cue lines), the track type table (`cue_control` removed).
- Experience Functional Specification: section 4 (cues), EFS-1.4 (H
  replaces the pitch staff control), EFS-3.1 and EFS-4.3 (no cue
  destinations), EFS-3.8 (the deferred automation track overlaps the
  ramps), hiding not saved as for mute.
- `Data Model.md`: no cue track; the fields of a cue definition and of a
  placed cue.
- Editor Keys Cheat Sheet: \*, H, Alt+Home, Alt+↑ or Alt+↓ on a selected
  name, the Ins cue line, E and ( on a cue line, the dialogs' keys; when
  each key is built.
- README: canonical folders and cases, when the code changes.

## To do

- **A missing track line drawn without repeat signs:** in a section with
  repeat signs, a track that has no line there is drawn in F3 as a rest
  line without the repeat signs. The song reads correctly; only the
  drawing is wrong. (Found in f3_marks.song, 18 Dec 2026.)
- **Highlight colour of a selected cue line:** a selected cue line is
  highlighted in a different colour from a selected voice line. Use the
  same highlight for both. (Found while testing, 17 Dec 2026.)

## Not in the language

- **Pulse bursts:** a cue that starts a burst of fast notes (EFS-4.7) is
  a deferred idea, out of scope.

## Open questions

Open questions first, then the closed ones. Each closed block names the
document and number it came from.

**Q14 (CLOSED, Jim, 23 Dec 2026):** How does the song name a definition's cue symbol, and how are the symbols with stems made?
- Conclusion: the song names a symbol by its fontaudio glyph name, which stays valid as more glyphs are added. `atlas_tool` adds the fontaudio glyphs to the atlas under those names. F3 draws the cue symbol in place of the notehead, with the stem and flags it already draws for a note; no stemmed symbols are generated. Before the names are fixed, check that fontaudio publishes a list of its glyph names.
- REVISED: Dec 23: Standard note headers will be used with the symbol drawn above it with its value, if any
- Found: the atlas (`assets/atlas/glyphs.txt`) indexes each glyph by font, codepoint and name (`bravura E050 gClef`); its place in the image (row and column) changes whenever the atlas is rebuilt. F3 draws a note as a notehead glyph, a stem line and a Bravura flag glyph.
- Context: every definition must name its symbol (section 1); the examples write `symbol "…"` as a placeholder. The symbols come from the fontaudio font, each generated with the note value's stem attached (section 5). The Cue Definition Dialog offers them in a pop-up grid.
- To settle: the name the song writes for a symbol (the fontaudio glyph name, or a name of our own); whether the stemmed symbols are generated into the glyph atlas (`assets/atlas/`) by a tool, or drawn at run time from the glyph and a stem; how eighth and shorter values are drawn (flags, or beams as on other lines).
- Raised: Claude, combining `Cue_2.md` and `Cue_3.md`, 23 Dec 2026.
- Answered: The program must already have a means to index the glyphs; the definition symbol ".." may use a representation of this; 
    - I am assuming it is an index of some sort (row,col).


**Q13** (Closed, Jim 23 Dec 2026). Raised 18 Dec 2026 12:51; was Cue_2 Q7):** Do the program's other deletes follow the cue delete?
- Conclusion: The program should warn that cues exist, then offer to delete them all to delete the line. No need to list each cue.
- Context: deleting a defined cue that lines still place names every use; a second Delete removes the cue and every use (section 7). Jim: this should be the standard for every delete of something in use, instead of refusing and leaving the musician to find each use.
- To do once the cue work is done: list the deletes that refuse while their item is in use (likely a track in F6 that lines still use, a section the song composition plays), and for each propose the same Delete, Delete behaviour.
- Raised: Jim, on the cue dialog, 18 Dec 2026.


**Q1 (CLOSED, Jim, 18 Dec 2026; was Cue_2 Q1):** The full specification of each function's parameters.
- Conclusion: the functions are `<`, `>`, `<Rhythm` and `>Rhythm` only, with the parameters of section 4; all LFO functions are removed. A `<` ramp sends `start` at its cue, a value at each step and `end` at its `_stop`; a `<Rhythm` ramp sends `start` on the first note of the named line after its cue and `end` on the last before its `_stop`.
- Context: the first draft gave rough parameters only.
- Raised: Jim and Claude, on the second cue design, 17 Dec 2026.

**Q2 (CLOSED, Jim, 18 Dec 2026; was Cue_2 Q2):** What value holds after a function's `_stop`?
- Conclusion: a ramp reaches its `end` value at its `_stop`, and the last value sent holds. Not reaching `end` is a bug, caught by a test that asserts the last value sent is `end`; when playing, no correcting jump is sent.
- Options were: the last value sent holds; or the cue's definition value is sent at the stop.
- Raised: Claude, 17 Dec 2026.

**Q3 (CLOSED, Jim, 18 Dec 2026; was Cue_2 Q3):** What does a function vary on a `note` cue?
- Conclusion: note cues are removed altogether, with note ramps and velocity ramps. Notes are played by voice tracks, which already do this.
- Raised: Claude, 17 Dec 2026.

**Q4 (CLOSED, Jim, 18 Dec 2026; was Cue_2 Q4):** Parentheses or braces around a function's parameters?
- Conclusion: parentheses, as in Song Notation: `<(start:20, end:100, step:q)`.
- Raised: Jim, 17 Dec 2026.

**Q5 (CLOSED, Jim, 17 Dec 2026; was Cue_2 Q5; superseded by Q15):** Where is a cue for a voice track's device rendered?
- Conclusion at the time: no notation is needed for cues aimed at a voice track; a cue control track can be given any port and channel, including a voice track's.
- Superseded: Q15 makes cue lines a line type of the voice track itself.
- Raised: Claude, 17 Dec 2026.

**Q6 (CLOSED, Jim, 18 Dec 2026; was Cue_2 Q6; superseded by Q16):** Where is a cue line rendered on screen?
- Conclusion at the time: every cue line is rendered at the very top, above all tracks, one smaller line under another.
- Superseded: Q16 renders a track's cue lines below its notes line.
- Raised: Jim, 17 Dec 2026.

**Q7 (CLOSED, Jim, 22 Dec 2026; was Cue_3 Q1):** How does the song write a track's second and later cue lines in a section?
- Conclusion: a line names its number after `cue_line`, as voice layers do: `line "VolcaFM"  cue_line 2  | … |`. With cue lines on voice tracks (Q15), `cue_line` with no number is line 1.
- Options were: (a) a number; (b) a name per line declared in the track block; (c) the track's name written again, lines told apart by order.
- Raised: Claude, 22 Dec 2026.

**Q8 (CLOSED, Jim, 22 Dec 2026; was Cue_3 Q2):** Which cue does R place on a rest of a cue line?
- Conclusion: the cue last placed on the line, or the first definition when the line has none.
- Raised: Claude, 22 Dec 2026.

**Q9 (CLOSED, Jim, 23 Dec 2026; was Cue_3 Q3):** Which keys add a cue line, hide and show lines, move lines, and open the Cue Apply Dialog?
- Conclusion:
  - \* or Enter on a cue line opens the Cue Apply Dialog; \* on a voice note goes to the track's first cue line, or opens the dialog when the track has none (section 6).
  - Ins, "cue line": the next cue line of the selected voice track. Shift+Delete deletes the selected line.
  - H hides or shows the selected line, of any type. No key hides every cue line at once.
  - A click on a line's name, or Alt+Home, selects the line or track; Alt+↑ or Alt+↓ then moves it. Alt+Home was tried in F3 on Linux Mint: the desktop does not take it. Alt+↑ and Alt+↓ keep their octave meaning when notes are selected.
  - Tab moves between the dialog's two panels.
- Raised: Claude, 22 Dec 2026. Answered by Jim in Cue_3, 23 Dec 2026, and settled in the review the same day.

**Q10 (CLOSED, Jim, 22 Dec 2026; was Cue_3 Q4):** In what order are cues sent that start at the same moment on different lines of one track?
- Conclusion: top line first, so the musician sets the order by the order of the lines.
- Context: MIDI sends one message after another. For some devices the order matters: a Bank Select (cc 0 and cc 32) must come before the Program Change it applies to.
- Raised: Claude, 22 Dec 2026.

**Q11 (CLOSED, Jim, 23 Dec 2026; was Cue_3 Q5):** Where is a cue's delay offset held?
- Conclusion: per use. Each definition gives a default delay, 0 ms unless set; a use may override it. Written `delay_cue`: `delay_cue 20 ms` in a definition, `"AroDiv"(delay_cue:20ms) 82:q` at the use, sharing the parentheses with `"1st repeat only"`. The studio holds no cue delays. The track's studio `delay_trigger` applies to its cue lines as well.
- History: first written on the section's line (`cue_delay 5 ms`, 22 Dec); then held in the studio per line number (22 Dec, late); then per use (23 Dec). A per-use setting was chosen because the need is rare and still a hypothesis about device behaviour; there is no way to know in advance which device needs it.
- Raised: Claude, from Jim's delay offset, 22 Dec 2026.

**Q12 (CLOSED, Jim, 23 Dec 2026; was Cue_3 Q6):** How is a hidden line rendered, and how do ↑ and ↓ move past it?
- Conclusion: one short dashed row per hidden line, its name at the start. ↑ and ↓ stop on the row; H on the row shows the line again. Written first for hidden cue tracks; it covers any line.
- Raised: Jim, on the hide control, 22 Dec 2026.

**Q15 (CLOSED, Jim, 23 Dec 2026):** Is a cue control track needed?
- Conclusion: no. A cue control track adds nothing the voice tracks do not already have (a port and a channel). Cue lines are a line type of a voice track and go to its port and channel. Start, Stop and Continue go on any voice track; a track made only for them has a channel in the studio that they do not use, which is accepted.
- Raised: Claude, in the review of `Cue_3.md`, 23 Dec 2026.

**Q16 (CLOSED, Jim, 23 Dec 2026):** Where are a track's cue lines rendered?
- Conclusion: below the track's notes line, under its dynamics line. Every track shows its own cue lines.
- Why: a cue line is a line type of the track, as the dynamics line is; above the staff the chord symbols and the cue values would collide; the cue stands under the notes it lines up with.
- Raised: Jim, in the review of `Cue_3.md`, 23 Dec 2026.

**Q17 (CLOSED, Jim, 23 Dec 2026):** Are line order and hidden lines saved in a workspace file or section?
- Conclusion: no workspace values are saved in V1. Line order is in the song already (track order, cue line numbers). Hiding works as mute: not saved, every line shown when the song opens. A workspace section may come later, holding mutes and hidden lines together.
- Raised: Jim, in `Cue_3.md`, 23 Dec 2026.

**Q18 (CLOSED, Jim, 23 Dec 2026):** Where are the settings of `start`, `stop`, `continue` and `program` stored, and are messages still written directly on a line?
- Conclusion: the four are definitions in `cue_definitions` with fixed names, like any cue; each stores its symbol and default delay, and `program` its default program number. Every other definition is a named `cc` cue; named program cues are gone. Messages are no longer written directly on a line. Every definition must name its symbol; the loader refuses one without. E on a cue line offers the defined names with their defaults.
- Raised: Claude, in the review of `Cue_3.md`, 23 Dec 2026.

**Q19 (CLOSED, Jim, 23 Dec 2026):** What does the Cue Definition Dialog show?
- Conclusion: only the fields of the one definition being made or changed (section 8). The Cue Apply Dialog keeps the Sends row for ramps. H replaces the pitch staff control of EFS-1.4, which was never built.
- Raised: Claude, in the review of `Cue_3.md`, 23 Dec 2026.
