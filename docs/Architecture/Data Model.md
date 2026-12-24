# Live Lead Sheet — Data Model

Revision 14 — 23 Dec 2026 (a cue definition's Hint, at most 20 characters, and Notes in a `cue_notes` block)

Revision 13 — 23 Dec 2026 (a cue definition's symbol is rendered small above the cue's note, and is a name in fontaudio's glyph list)

Revision 12 — 23 Dec 2026 (cues as in `Cue_Spec.md`: no cue control track and no studio Destination; the song's Cue Definitions, with name, message, default value, default delay and symbol; cue lines of a voice track; the fields of a placed cue)

Revision 11 — 16 Dec 2026 (a section's meter and a meter mark may be a meter pattern, several meters the bars take in turn; a meter mark has no beat grouping)

Revision 10 — 16 Dec 2026 (a meter mark on the lead line in place of the meter control track and its Meter Pattern)

Revision 9 — 14 Dec 2026 (tempos are written in beats/min only)

Revision 8 — 13 Dec 2026 (`meter C` and `meter CC` for common and cut time)

Revision 7 — 13 Dec 2026 (a bar may be written `%`, the one-bar repeat sign: it plays the bar before it again)

Revision 6 — 12 Dec 2026 (each track output has a velocity range, `minimum` and `maximum` on the velocity line, and an optional absolute velocity for each of the four marks, used only at mf)

Revision 5 — 7 Dec 2026 (chord numeral standard required on every song; a key override or key line may be major or minor; an entry's key and tempo are its modifiers)

The entities of the three kinds of file and their attributes: the song
(`.song`), the studio configuration (`.studio`) and the libraries
(`.library`). Each entity and attribute gives its formal name (the
keyword written in the file) and its purpose. How each is written, and
the rules for reading it, are in `Song Notation.md`; terms are those of
`Musical Time and Clock.md`.

In the tables, **Required** gives the default where an attribute may be
left out.

## Containment

```
Song
├── Track                       (1..n)
│   └── Voice Layer Name        (0..n, voice tracks)
├── Cue Definitions             (0..1)
│   └── Cue Definition          (1..n)
├── Song Composition            (exactly 1)
│   ├── Composition Entry       (1..n)
│   └── Key and Tempo Change    (0..n)
└── Section                     (1..n)
    └── Line                    (1..n)
        └── Bar                 (1..n)
            ├── Repeat Group    (0..n, spans bars)
            ├── Meter Mark      (0..1, lead line)
            ├── Tempo Mark      (0..1, lead line)
            ├── Element         (1..n)
            └── Function Group  (0..n, holds Elements)

Studio Configuration
├── Port                        (1..n)
└── Track Output                (1..n)

Rhythm Library                  Progression Library
└── Rhythm (1..n)               └── Progression (1..n)
    └── Rhythm Element              └── Chord
```

A song is matched to a studio by track name (Track ↔ Track Output). A
voice track's cue lines use the track's Track Output.

## 1. The song (`.song`)

### 1.1 Song

The composition: what plays. Names no port, channel or device, and keeps
no link to the libraries.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `song "Name"` | Identifies the song. | Quoted text | Yes |
| Chord numeral standard | `chord_numeral_standard` | How a numeral counts scale steps in a minor key; written once, on the line after `song`. | `key_dependent`, `major_referential` | Yes, no default |
| Tracks | `track` | The instruments and controls of the song. | Track (1.2) | Yes |
| Cue definitions | `cue_definitions` | The cues the song's cue lines place, each defined once; written before the sections. | Cue Definitions (1.2.4) | No; at most one block |
| Song composition | `song_composition` | What plays, in what order. | Song Composition (1.3) | Exactly one |
| Sections | `section` | The music, one passage each. | Section (1.6) | Yes |

### 1.2 Track

One staff or control stream of the song. The attributes of the type
follow in 1.2.1 to 1.2.3; the song's cue definitions follow in 1.2.4 and
1.2.5.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `track "Name"` | Unique in the song; referred to by lines and by the studio. | Quoted text | Yes |
| Type | `type` | What the track can do, and so what its receiving device must do. | `poly_voice`, `mono_voice`, `clock_and_transport` | Yes |
| Order | (position in the file) | The order the tracks are rendered on screen. | — | — |

Exactly one track is `clock_and_transport`. There is no cue track type:
cues are placed on the cue lines of a voice track (1.7), and `cue_control`
is refused.

#### 1.2.1 Voice track (`poly_voice`, `mono_voice`)

Notes and chords to a device. `poly_voice` plays several notes at once;
`mono_voice` one at a time, with no overlapping notes.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Notes | `notes` | Whether the notes are music (transposed by a key override) or MIDI note numbers (never transposed). | `pitched`, `midi_note` | Yes, no default |
| Clef | `clef` | The staff the music is composed on; its floor places a chord's lowest note (Song Notation, section 4). | `treble` (floor C4), `alto` (C3), `tenor` (C3), `bass` (C2), `grand` (C4), `percussion` (as treble) | Yes |
| Lead | `lead` | The song's harmony track: the chord symbols show the chords of its voice layer 1 (which may hold notes too), and it carries the tempo marks. | Present or absent | Exactly one voice track |
| Voice layer names | `voice_layer n "Name"` | Names for the track's voice layers. | Voice Layer Name (1.2.2) | No; a layer is called by its number |

#### 1.2.2 Voice Layer Name

A name for one independent line on a voice track's staff.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Number | `n` | The layer named. | 1, 2, 3, …; unique in the track; `mono_voice` has only 1 | Yes |
| Name | `"Name"` | What the layer is called. | Quoted text; unique in the track | Yes |

#### 1.2.3 Clock and transport track (`clock_and_transport`)

Sends Timing Clock (F8), Start and Stop. No attributes beyond the Track's.
Its port is the studio's clock output.

#### 1.2.4 Cue Definitions (`cue_definitions`)

The song's one block of cue definitions. It belongs to the song, not to a
track, and is written before the sections (before or between the track
blocks). A cue is used only through its definition.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Cues | `cue` | The cues the song's cue lines may place. | Cue Definition (1.2.5) | Yes |

The four fixed names, `start`, `stop`, `continue` and `program`, are
each defined under their own name with their own message. They cannot be
renamed or deleted. Every other definition is a named `cc` cue.

#### 1.2.5 Cue Definition

One named cue: its message, its symbol, its default value, its default
delay, and optionally a short hint and notes.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `cue "Name"` | Named by the elements of cue lines. | A fixed name, or for a `cc` cue quoted text: not empty, unique in the song, not a fixed name or `cc`, and not read as a message (`"cc 74"`) | Yes |
| Message | `start`, `stop`, `continue`, `program`, `cc n` | What is sent: MIDI Start, Stop or Continue, a Program Change, or a Control Change on controller n. A fixed name sends its own message. | controller 0–127 | Yes |
| Default value | `value v` after `cc n`; the number after `program` | The controller value or program number sent when a use gives none. | 0–127; none for `start`, `stop` and `continue` | No; then every use gives one |
| Default delay | `delay_cue n ms` | How long after its instant the cue is sent, when a use gives no delay. | Duration in ms | No; 0 ms |
| Symbol | `symbol "<glyph name>"` | The cue symbol rendered small above the cue's note. | A fontaudio glyph name listed in `assets/fonts/fontaudio/fontaudio.json` | Yes, no default |
| Hint | `hint "<text>"` | A few words on what the cue does or what its values mean, shown while the cue is selected on a cue line. | Text of at most 20 characters | No |
| Notes | `cue_notes "Name"` … `cue_notes_close` | Anything a hint cannot hold, such as a device's table of value ranges; shown in the Cue Definition Dialog only. | Text over any number of lines, kept as written | No |

#### Deferred types

`musician_voice` (a part for a person to read; adds `instrument`, a
label) and `automation_control` (continuous controllers).

### 1.3 Song Composition

The song's one block of play order, like `main` in a C program. Closed
by `song_composition_close`.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Song Composition Key | `key` | The key the song starts in. Not an override: entries above the first Key and Tempo Change play their Section Keys. | Key (1.14) | Yes |
| Starting meter | `meter` | The meter whose beat the starting tempo counts. | Meter (1.14) | Yes |
| Starting tempo | `tempo` | The tempo the song starts in. | Tempo (1.14) | Yes |
| Rows | (lines in order) | Composition Entries and Key and Tempo Changes, in play order. | 1.4, 1.5 | At least one entry that plays |

### 1.4 Composition Entry

One section to play, how often, and in what key and tempo.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Section | `"Name"` | The section played. | A section's name | Yes |
| Repeat | `repeat n` | Total number of plays. | 0 (left out), 1, 2, … | No; 1 |
| Section Key Override | `key` | Plays the section transposed to another tonic, the nearest up or down. In the other mode, each pitched note moves to its scale step and each chord numeral to the new scale's chord (Song Notation, section 5, "An override may be major or minor"). | Key (1.14), major or minor, whatever the Section Key's mode | No |
| Use Section Key Default | `use_section_key_default` | A command: play the Section Key, whatever Song Composition Key stands above. | Present or absent | No; not with Section Key Override |
| Tempo override | `tempo` | This entry's tempo only. | Tempo (1.14) | No |
| Use Section Tempo Default | `use_section_tempo_default` | A command: play the section's own tempo. | Present or absent | No; not with Tempo override |

The key an entry plays in: its Section Key Override; else, with
`use_section_key_default`, its Section Key; else the Song Composition Key
of the last Key and Tempo Change above it; else its Section Key; else,
for the count-in, the Song Composition Key it starts with.

The tempo an entry plays at: its Tempo override; else, with
`use_section_tempo_default`, its section's own tempo; else the current
song tempo, the Song Composition's starting tempo or that of the last Key
and Tempo Change above it. The count-in plays the current song tempo.

An entry's key and tempo are its modifiers: the parameters it passes to
the player and the editor. The section itself is not changed. The song
keeps every section as composed (its own key, and its own tempo if it
writes one), whether or not an entry plays it, beside each entry's
played section: the section as composed, changed by that entry's
modifiers.

### 1.5 Key and Tempo Change

A line between entries that sets a new default for every entry below
it, until the next change. The meter cannot change here.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Song Composition Key | `key` | A new Song Composition Key; overrides the Section Key of each entry below, transposing each section, as a Section Key Override does. | Key (1.14), major or minor | One of the two |
| Tempo | `tempo` | The tempo of each entry below. | Tempo (1.14) | One of the two |

### 1.6 Section

A passage of the song, composed once in its own key; plays only when an
entry names it.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `section "Name"` | Unique in the song; named by entries. | Quoted text | Yes |
| Count-in | `count-in` | Marks the count-in, played before the music. | Present or absent; 1 or 2 bars; first played section only | No |
| Section Key | `key` | The key the section is composed in; its numerals name chords in it. | Key (1.14) | Yes, except the count-in, which takes the Song Composition Key |
| Meter | `meter` | The meter of the first bar, and of every bar until a meter mark; several meters, in figures, are a pattern the bars take in turn (`meter 4/4 3/4`). | Meter (1.14) | Yes |
| Beat grouping | `grouping` | How an irregular bar is grouped, for the eye: the count shown and beaming. It plays no accent. | `2+2+3`, `3+2`, … | No; beat and pulse identical |
| Tempo | `tempo` | The section's own tempo; it plays where an entry asks for it (`use_section_tempo_default`). | Tempo (1.14) | No |
| Lines | `line` | The section's music, one line per track and role. | Line (1.7) | Yes |
| Length | (derived) | The number of bars; every line has the same. | Bars | — |

A track with no line in a section rests.

### 1.7 Line

One track's music in one section.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Track | `line "Name"` | The track the line belongs to. | A declared track's name | Yes |
| Voice layer | `voice_layer n` | Which layer of a voice track. | 1, 2, 3, … | No; 1 |
| Role | `sample_source`, `dynamics`, `cue_line`, or none | What the line does for its track (table below). | — | No; a voice layer line |
| Cue line number | `n` after `cue_line` | Which cue line of the track. Cues at one instant on one track's cue lines are sent top line first. | 1, 2, 3, …; unique in the track and section | No; 1 |
| From lead | `from_lead` | A sample source line that takes the lead line's sample source (roots of chords, notes as written). | Present or absent | No |
| Bars | `\| … \|` | The line's music. | Bar (1.8) | Yes, unless From lead |

| Role | Track type | Its elements hold |
|---|---|---|
| Voice layer line, coupled | Voice | What plays and its length (`I:q`, `G4:h`). |
| Voice layer line, rhythm | Voice | The sample function and a length (`?:q`); what plays comes from the sample source. |
| Sample source line | Voice | Chords or notes with no lengths, sharing each bar evenly. |
| Dynamics line | Voice | Dynamics marks with lengths; one per track, covering all its layers. |
| Cue line | Voice | Placed cues (1.12) and rests, with lengths; none until one is added, several allowed; every cue goes to the track's port and channel. |

### 1.8 Bar

One bar of a line, between `|` signs. Its elements add up exactly to
its meter. A bar written `%` plays the bar before it again.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Elements | (written in order) | The notes and rests of the bar. | Element (1.12), Function Group (1.13) | Yes, unless the bar is `%` |
| Meter mark | `meter …` at the bar's start, before a tempo mark | A meter change from this bar. | Meter Mark (1.11); lead track, voice layer 1 only; not the section's first bar | No |
| Tempo mark | `tempo …` at the bar's start | A tempo change from this bar. | Tempo Mark (1.10); lead track, voice layer 1 only | No |
| Repeat group | `\|%n`, `%\|` | Opens or closes a group of bars played again. | Repeat Group (1.9) | No |
| Bar again | `%`, alone in the bar | Plays the bar before it again, as the one-bar repeat sign. | Not in a section's first bar, nor the first bar inside or after a repeat group | No |

### 1.9 Repeat Group

Bars inside a section played more than once, as repeat signs do.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| First bar | `\|%` | Where the group starts. | A bar | Yes |
| Last bar | `%\|` | Where the group ends. | A bar | Yes |
| Play count | `n` after `\|%` | Total number of plays. | 2, 3, … | No; 2 |

### 1.10 Tempo Mark

A tempo change inside a section, written on the lead line.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Tempo | `tempo n beats/min` | The tempo from this bar. | Tempo (1.14) | Yes |
| Ramp target | `ramp_to n beats/min` | The tempo a gradual change reaches. | Tempo (1.14) | No |
| Ramp length | `n_bars` | How many bars the ramp takes; must end inside the section. | 1, 2, … bars | With Ramp target |

### 1.11 Meter Mark

A meter change inside a section, written on the lead line. It holds until
the next meter mark or the end of the section; inside a repeat group, to
the group's last bar at most. A mark with several meters is a meter
pattern: the bars from this one take the meters in turn.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Meter | `meter` | The meter from this bar, or the meters the bars take in turn. | Meter (1.14), any beat; several in figures for a pattern (`4/4 3/4`) | Yes |

### 1.12 Element

One note or rest of a line.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Contents | (before `:`) | What the element plays (table below). | — | Yes |
| Length | (after `:`) | Its note value. | `w`, `h`, `q`, `e`, `sx`, `tx` | Yes, on every element |
| Dots | `.`, `..`, `...`, ending the length | Lengthen the note value by half, then quarter, then eighth. | 0 to 3 | No |
| Marks | `>`, `>>`, `<`, `<<`, `'`, `_` | Accent, marcato, softer, still softer, staccato, legato. | Any of them; never carried | No |
| Tie | `~` | Joins the element to the next into one note. | Present or absent | No |
| Octave annotation | `+8va`, `-8va`, `loco` | The print octave sign: this and what follows sound an octave above or below where they are written. | Written before the element; in force until changed | No; `loco`, sounds as written |

| Contents | Written | On |
|---|---|---|
| Chord | `ii7` (Chord, 1.14) | `poly_voice`, `notes pitched`, voice layer 1 |
| Chord with voicing | `ii7[F4 A4 C5]` | `poly_voice`, `notes pitched`, voice layer 1 |
| Chord in inversion | `ii7[1stInversion]`, `[2ndInversion]`, … | `poly_voice`, `notes pitched`, voice layer 1 |
| Chord in an open voicing | `V7[drop2]`, `IM7[drop3]`, `IM7[drop2and4]`, `I[open]`; with an inversion and a shift, `ii7[1stInversion drop2 +P8]` | `poly_voice`, `notes pitched`, voice layer 1 |
| Chord an octave away | `vi[+P8]`, `iii[1stInversion -P8]` | `poly_voice`, `notes pitched`, voice layer 1 |
| Notes | `[D4 F4 A4]` | `poly_voice` |
| Note name | `C2`, `F#2`, `Bb1` (Pitch, 1.14) | Any voice track |
| Placed cue | `"LPF" 30`, `"start"` (table below) | Cue line |
| Dynamics mark | `pp`, `p`, `mp`, `mf`, `f`, `ff`, `<` (crescendo), `>` (diminuendo) | Dynamics line |
| Rest | `r` | Any line |
| The sample function | `?:q` | Rhythm line (takes from the sample source) |
| The chord again | `/:q` | After a chord element, on a `poly_voice` line |

A placed cue is written as the cue's name, then its options in
parentheses, then a value or a function, then `:` and the length
(`"ArpDiv"(delay_cue:20ms) 82:q`). It is sent at the start of its
element, plus its delay.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Cue | `"Name"` | The cue definition used. | A name in Cue Definitions (1.2.4) | Yes |
| Delay | `delay_cue:n ms`, in the parentheses | Overrides the definition's default delay for this use. | Duration in ms | No; the definition's |
| First repeat only | `"1st repeat only"`, in the parentheses | Sends the cue on the first pass through a repeat only. | Present or absent; only in a bar inside a Repeat Group | No; every pass |
| Value | `n`, after the name | Overrides the definition's default value for this use. | 0–127; none for `start`, `stop` and `continue` | No; the definition's, which must then exist |
| Function | `<`, `>`, `<Rhythm`, `>Rhythm` with named parameters, after the name; or the cue's `<_stop`, `>_stop`, `<Rhythm_stop`, `>Rhythm_stop` | A ramp in place of the value, from this element to the same cue's `_stop` in the same section. | `cc` cues only; `start`, `end` (0–127) and `step` (a note value or `clock`) or `line` (a line of the section) | No |

### 1.13 Function Group

A group of elements whose lengths a function sets.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Function | `trp`, `fitQ`, `fitE`, `fitH`, `fitW`, `fitBar`, `euclid` | How the lengths are fitted: three in the time of two; into a quarter, eighth, half, whole or bar; hits spread over steps. | — | Yes |
| Contents | (before `:`) | Played on every inner element that gives only a length. | As Element | No |
| Inner elements | `( … )` | The lengths, each with its own contents if it has them. | Element (1.12); for `euclid`, hits and steps | Yes |
| Marks | after `)` | Apply to every note of the group. | As Element | No |
| Tie | `~` after `)` | Ties the group's last note to the next. | Present or absent | No |

`fitBar` and `euclid` fill the bar alone.

### 1.14 Value types

Values that several attributes take.

| Value type | Formal name | Purpose | Values |
|---|---|---|---|
| Key | `key C major` | A tonic and a mode. | Tonic: letter and accidental; mode `major`, `minor` (natural minor) |
| Meter | `meter n/d`, `meter C`, `meter CC` | The bar's pulses and pulse note. `C` is 4/4 drawn as C; `CC` is 2/2 drawn as ¢. | d = 1, 2, 4, 8, 16; compound up to 12 on top |
| Tempo | `tempo n beats/min` | Beats per minute; the beat is the meter's. | More than 0; up to three decimals |
| Chord | `bVII7`, `iiø7` | A Roman numeral step and a chord kind; the track's clef places its lowest note (Song Notation, section 4). | Step `I`–`VII` with optional `b` or `#`; case for major or minor type; suffix from Song Notation, section 2 |
| Pitch | `C4`, `F#2` | A note by its name: a staff position (C4 is middle C). | Letter, accidental `#` or `b`, octave |

## 2. The studio configuration (`.studio`)

### 2.1 Studio Configuration

Where a song plays: the ports, and what each track is sent to. Serves any
song whose track names it covers.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `studio "Name"` | Identifies the studio. | Quoted text | Yes |
| Ports | `port "Name"` | The program's MIDI output ports. | Port (2.2); declared before any block | Yes |
| Track outputs | `track "Name"` | Where each track is sent, its cue lines included. | Track Output (2.3) | Every song track that sends MIDI |

The studio holds nothing else for cues. A `destination` block is refused.

### 2.2 Port

One named MIDI output port of the program. Connecting it to a device is
the studio's job (a MIDI router, `aconnect`).

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `port "Name"` | Chosen by track outputs. | Quoted text; unique | Yes |
| Clock output | (derived) | The port of the clock and transport track's output. | Exactly one | — |

### 2.3 Track Output

What one track of a song is sent to, matched by name. An output for a
track the song lacks is ignored.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Track | `track "Name"` | The song's track it serves. | A track name | Yes |
| Port | `port "Name"` | The port it sends on. | A declared port | Yes |
| Channel | `channel n` | The MIDI channel. | 1–16 | Yes, except the clock and transport track |
| Octave offset | `octave_offset n octaves` | Shifts every note to where the device places the pitch. | Whole octaves | No; 0 octaves |
| Minimum velocity | `velocity minimum n` | The softest velocity any level or mark sends; the velocity of `pp`. | 1–127, below the maximum | No; 6 |
| Still softer velocity | `still_softer n` | An absolute velocity for `<<`, used only at `mf`. | Inside the range | No; relative |
| Softer velocity | `softer n` | An absolute velocity for `<`, used only at `mf`. | Inside the range | No; relative |
| Normal velocity | `mezzo_forte n` | The velocity of `mf`; the other levels and marks are relative to it. | Inside the range | No; 64 |
| Accent velocity | `accent n` | An absolute velocity for `>`, used only at `mf`. | Inside the range | No; relative |
| Marcato velocity | `marcato n` | An absolute velocity for `>>`, used only at `mf`. | Inside the range | No; relative |
| Maximum velocity | `maximum n` | The loudest velocity any level or mark sends; the velocity of `ff`. | 1–127, above the minimum | No; 121 |
| Retrigger gap | `retrigger_gap n ms` | Raises the note off's lead before a touching note on, so a gate drops. | Duration in ms | No; 0 ms |
| Delay trigger | `delay_trigger n ms` | Sends every event later, notes and the cues of the track's cue lines, to line up with a device on a slower path. A cue's delay adds to it. | Duration in ms; voice tracks only | No; 0 ms |

The velocities share one `velocity` line, and the words may be written in any order; written from softest to loudest, the line reads as the track's scale. The loader refuses a velocity outside the range, or values that do not rise from softest to loudest: `minimum`, `still_softer`, `softer`, `mezzo_forte`, `accent`, `marcato`, `maximum`, where two may be equal (Song Notation, section 6).

## 3. The libraries (`.library`)

Catalogues the editor applies from. One file holds only rhythms or only
progressions.

### 3.1 Rhythm

A rhythm pattern: lengths and marks, no pitches.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `rhythm "Name"` | Identifies the rhythm. | Quoted text | Yes |
| Group | `group "Name"` | Its genre or family, under its meter. | Quoted text | Yes |
| Meter | `meter n/d` | The meter of its bars; it applies only to sections of that meter. | Meter (1.14) | Yes |
| Bars | `\| … \|` | The pattern. | 1 to 8 bars of Rhythm Elements | Yes |

### 3.2 Rhythm Element

One note or rest of a rhythm, note value first (`q.>`, `hr`).

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Length | `w`, `h`, `q`, `e`, `sx`, `tx` | Its note value. | — | Yes |
| Dots | `.`, `..`, `...` | As in Element. | 0 to 3 | No |
| Rest | `r` | Makes it a rest. | Present or absent | No |
| Marks | `>`, `>>`, `<`, `<<`, `'`, `_` | As in Element. | — | No |
| Tie | `~` | As in Element. | Present or absent | No |
| Function | `trp(…)`, `fit…(…)`, `euclid(h,s)` | As in Function Group, lengths only. | — | No |

### 3.3 Progression

A sequence of chords, bar by bar, with no key and no rhythm.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `progression "Name"` | Identifies the progression. | Quoted text | Yes |
| Groups | `group "Idiom" "Kind"` | Its idiom, then its kind. | Two quoted texts | Yes |
| Mode | `mode` | The mode its numerals are written for. | `major`, `minor` | Yes |
| Meter | `meter n/d` | The meter of its bars. | Meter (1.14) | Yes |
| Bars | `\| … \|` | The chords of each bar, sharing the bar evenly. | Chord (1.14) | Yes |
