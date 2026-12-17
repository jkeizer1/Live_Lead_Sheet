# Live Lead Sheet — Cue Language

Revision 1 — 17 Dec 2026 (first version: the cue syntax as the song and studio files read it today)

This guide lists every piece of cue syntax the program reads. The full rules
are in `Song Notation.md` (section 4, "Elements, contents and marks in a
line"; section 5, "Cues, in rhythm notation"; section 6, "Destinations"); the
required behaviour is in the Experience Functional Specification, section 4
("Control tracks and phrase cues").

A cue is written in three places:

1. **The song, track block:** a `cue_control` track declares each cue by
   name: where it goes and what message it sends.
2. **The song, section:** a line for that track places the cues in rhythm
   notation, one cue name per element.
3. **The studio:** a `destination` block maps each destination name to a
   port, and a channel when the message needs one.

## 1. The cue control track

```
track "Cues"
  type cue_control
  cue "Start SQ-1"    destination "SQ-1"         start
  cue "SQ-1 pattern"  destination "SQ-1"         program 3
  cue "Reset divider" destination "FH-2"         note 36 velocity 100
  cue "Cutoff mid"    destination "SQ-1"         cc 74 value 64
  cue "Keys patch"    destination track "Keys"   program 12
```

- `type cue_control` makes the track a cue control track. A song may have
  several.
- A track with no `cue` lines is allowed; a line that places a cue on it is
  then refused, since no cue is defined.
- `cue` lines belong only on a `cue_control` track. On any other track type
  the song does not load.

### A cue declaration

```
cue "<cue name>"  destination <destination>  <message>
```

| Part | Written | Rule |
|---|---|---|
| Cue name | `"Start SQ-1"` | In quotes, not empty. Unique within its track. |
| `destination` | the word `destination` | Always written. |
| Destination | `"SQ-1"` | A name the studio's `destination` block maps to a port. |
| | `track "Keys"` | A voice track of the song: the cue goes to that track's own port and channel. |
| Message | one of the forms below | |

### Messages

| Message | Written | Values | Sends |
|---|---|---|---|
| Start | `start` | none | MIDI Start (FA) |
| Stop | `stop` | none | MIDI Stop (FC) |
| Continue | `continue` | none | MIDI Continue (FB) |
| Program change | `program 3` | program 0 to 127 | Program Change on the destination's channel |
| Control change | `cc 74 value 64` | controller 0 to 127, value 0 to 127 | Control Change on the destination's channel |
| Note | `note 36 velocity 100` | note 0 to 127 (60 is middle C), velocity 1 to 127 | Note On at the cue, Note Off at the end of the element |

- Numbers are whole numbers. A value out of range is refused with a message
  naming the value and its range.
- `start`, `stop` and `continue` are System Real-Time messages: they have no
  channel and reach every device on the destination's port.
- A program number is the number sent (0 to 127). Many devices show it as
  1 to 128.
- A control change cue sends one fixed value. A value that changes over
  time (a ramp) cannot be written yet; see "Not yet in the language" below.

## 2. Placing cues in a section

A section places cues with a line for the cue control track, in rhythm
notation, as a voice track's line places notes:

```
section "Verse"
  key C major  meter 4/4
  line "Cues"  | "Start SQ-1":w | r:w |
  line "Cues2" | "SQ-1 pattern":q r:q "Reset divider":e r:e r:q |
```

- **An element** is the cue's name in quotes, a colon, and a length:
  `"Start SQ-1":w`. The length is written on every element, with the note
  values and dots of rhythm notation (`w h q e sx tx`, up to three dots).
- **A rest** is `r` with its length: `r:w`, `r:q.`.
- **A cue fires at the start of its element.** Each bar's elements fill the
  bar, as on any line.
- **For a note cue, the element's length is the note's length:** a short
  element (`"Reset divider":tx`) is a trigger, a long one (`"Gate":h`) a
  gate held for that time. For every other message the length only places
  the next element.
- **One cue line per cue control track per section.** A cue line names no
  voice layer and is not a `dynamics` or `sample_source` line.
- **Repeats** (`|%` … `%|`, section repeat counts) are the rhythm's: a cue
  inside a repeat fires on each pass.

Refused on a cue line, with a message:

| Written | Why |
|---|---|
| `"Stop":q` with no `cue "Stop"` on the track | The cue is not defined on this track. |
| `Start:q` (no quotes) | A cue is placed by its name in quotes. |
| `/:q` | The chord-again sign belongs to chords on a voice track. |
| `?:q` | The sample function belongs to a voice track. |
| `C4:q`, `I:q`, `p:q` | Notes, chords and dynamics belong on voice and dynamics lines. |
| `"Start SQ-1"` with no length | Every element writes its length. |

## 3. The studio: destinations

```
destination "SQ-1"
  port "SQ1"  channel 1

destination "SQ-1 transport"
  port "Clock"
```

- `destination "<name>"` matches the name a cue declaration uses.
- `port "<name>"` names a port the studio declares with `port`.
- `channel` is 1 to 16. A destination used only by `start`, `stop` or
  `continue` cues needs no channel; one used by a `note`, `cc` or `program`
  cue must have one.
- A cue to `track "Keys"` needs no destination block: it uses the studio's
  `track "Keys"` port and channel.
- `delay_trigger` does not apply to cue tracks.

The player refuses a song and studio pair, with a message, when:

- a cue names a destination the studio does not list;
- a destination receiving `note`, `cc` or `program` has no channel;
- a cue names `track "…"` and the song has no voice track of that name.

## 4. A complete example

Song:

```
track "Keys"
  type poly_voice
  notes pitched
  clef treble
  lead

track "Cues"
  type cue_control
  cue "Start SQ-1"   destination "SQ-1 transport"  start
  cue "Stop SQ-1"    destination "SQ-1 transport"  stop
  cue "Pattern 3"    destination "SQ-1"            program 3
  cue "Open filter"  destination "SQ-1"            cc 74 value 100
  cue "Keys organ"   destination track "Keys"      program 17

section "Verse"
  key C major  meter 4/4
  line "Keys"  | I:w | V7:w | I:w | I:w |
  line "Cues"  | "Pattern 3":q "Start SQ-1":h. | "Open filter":w | "Keys organ":w | r:h. "Stop SQ-1":q |
```

Studio:

```
port "Clock"
port "SQ1"
port "Harmony"

track "Keys"
  port "Harmony"  channel 1

destination "SQ-1"
  port "SQ1"  channel 1

destination "SQ-1 transport"
  port "Clock"
```

## 5. Not yet in the language

These are required or proposed but have no syntax yet. Each will be added
to this guide when it is settled.

- **Controller ramps:** a control change whose value moves over time, as a
  dynamics hairpin moves loudness (Song Notation, Q44).
- **Passes:** limiting a cue in a repeated section to chosen passes
  (EFS-4.4). Today a cue fires on every pass.
- **Pulse bursts:** a cue that starts a burst of fast notes (EFS-4.7,
  later).
