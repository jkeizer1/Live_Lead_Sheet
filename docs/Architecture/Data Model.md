# Live Lead Sheet — Data Model

Revision 1 — 1 Dec 2026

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
│   ├── Voice Layer Name        (0..n, voice tracks)
│   └── Cue Definition          (1..n, cue control tracks)
├── Song Composition            (exactly 1)
│   ├── Composition Entry       (1..n)
│   └── Key and Tempo Change    (0..n)
└── Section                     (1..n)
    └── Line                    (1..n)
        └── Bar                 (1..n)
            ├── Repeat Group    (0..n, spans bars)
            ├── Tempo Mark      (0..1)
            ├── Meter Pattern   (meter control line only)
            ├── Element         (1..n)
            └── Function Group  (0..n, holds Elements)

Studio Configuration
├── Port                        (1..n)
├── Track Output                (1..n)
└── Destination                 (0..n)

Rhythm Library                  Progression Library
└── Rhythm (1..n)               └── Progression (1..n)
    └── Rhythm Element              └── Chord
```

A song is matched to a studio by track name (Track ↔ Track Output) and
by destination name (Cue Definition ↔ Destination).

## 1. The song (`.song`)

### 1.1 Song

The composition: what plays. Names no port, channel or device, and keeps
no link to the libraries.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `song "Name"` | Identifies the song. | Quoted text | Yes |
| Chord numeral standard | `chord_numeral_standard` | How a numeral counts scale steps in a minor key. | `key_dependent`, `major_referential` | When a minor-key section writes chord numerals |
| Tracks | `track` | The instruments and controls of the song. | Track (1.2) | Yes |
| Song composition | `song_composition` | What plays, in what order. | Song Composition (1.3) | Exactly one |
| Sections | `section` | The music, one passage each. | Section (1.6) | Yes |

### 1.2 Track

One staff or control stream of the song. The attributes of the type
follow in 1.2.1 to 1.2.6.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `track "Name"` | Unique in the song; referred to by lines and by the studio. | Quoted text | Yes |
| Type | `type` | What the track can do, and so what its receiving device must do. | `poly_voice`, `mono_voice`, `clock_and_transport`, `cue_control`, `meter_control` | Yes |
| Order | (position in the file) | The order the tracks are rendered on screen. | — | — |

Exactly one track is `clock_and_transport`.

#### 1.2.1 Voice track (`poly_voice`, `mono_voice`)

Notes and chords to a device. `poly_voice` plays several notes at once;
`mono_voice` one at a time, with no overlapping notes.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Notes | `notes` | Whether the notes are music (follow the key) or MIDI note numbers (never transposed). | `pitched`, `midi_note` | Yes, no default |
| Clef | `clef` | The staff the music is composed on; its middle sets a new line's default Tonic octave. | `treble` (middle B4), `bass` (D3), `alto` (C4), `tenor` (A3), `percussion` (as treble), `grand` (C4, between the staves) | Yes |
| Lead | `lead` | The song's harmony track; the chord symbols show its chords, and it carries the tempo marks. | Present or absent | Exactly one voice track |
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

#### 1.2.4 Cue control track (`cue_control`)

Phrase cues to devices, placed by a cue placement line.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Cues | `cue` | The cues the track can fire. | Cue Definition (1.2.5) | No |

#### 1.2.5 Cue Definition

One named message and where it goes.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `cue "Name"` | Referred to by the cue placement line. | Quoted text | Yes |
| Destination | `destination "Name"` or `destination track "Name"` | Where the message goes: a studio Destination, or a voice track's own port and channel. | Destination name, or voice track name | Yes |
| Message | `note n velocity v`, `cc n value v`, `program n`, `start`, `stop`, `continue` | What is sent. | note 0–127, velocity 1–127, controller 0–127, value 0–127, program 0–127 | Yes |

#### 1.2.6 Meter control track (`meter_control`)

Carries each section's repeating meter pattern. Sends no MIDI. No
attributes beyond the Track's.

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
| Section Key Override | `key` | Plays the section on another tonic, keeping its intervals. | Key (1.14), same mode as the Section Key | No |
| Use Section Key Default | `use_section_key_default` | A command: play the Section Key, whatever Song Composition Key stands above. | Present or absent | No; not with Section Key Override |
| Tempo override | `tempo` | This entry's tempo only. | Tempo (1.14) | No |

The key an entry plays in: its Section Key Override; else, with
`use_section_key_default`, its Section Key; else the Song Composition Key
of the last Key and Tempo Change above it; else its Section Key; else,
for a section with none, the Song Composition Key it starts with.

### 1.5 Key and Tempo Change

A line between entries that sets a new default for every entry below
it, until the next change. The meter cannot change here.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Song Composition Key | `key` | A new Song Composition Key; overrides the Section Key of each entry below, keeping each section's mode. | Key (1.14) | One of the two |
| Tempo | `tempo` | The tempo of each entry below. | Tempo (1.14) | One of the two |

### 1.6 Section

A passage of the song, composed once in its own key; plays only when an
entry names it.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `section "Name"` | Unique in the song; named by entries. | Quoted text | Yes |
| Count-in | `count-in` | Marks the count-in, played before the music. | Present or absent; 1 or 2 bars; first played section only | No |
| Section Key | `key` | The key the section is composed in; its intervals and numerals are measured from its tonic. | Key (1.14) | When the section has a `notes pitched` line |
| Meter | `meter` | The meter of every bar. | Meter (1.14) | Yes, unless a meter control line is given |
| Beat grouping | `grouping` | How an irregular bar is grouped, for accents and beaming. | `2+2+3`, `3+2`, … | No; beat and pulse identical |
| Tempo | `tempo` | The section's own tempo. | Tempo (1.14) | No; the composition's tempo |
| Lines | `line` | The section's music, one line per track and role. | Line (1.7) | Yes |
| Length | (derived) | The number of bars; every line has the same. | Bars | — |

A track with no line in a section rests.

### 1.7 Line

One track's music in one section.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Track | `line "Name"` | The track the line belongs to. | A declared track's name | Yes |
| Voice layer | `voice_layer n` | Which layer of a voice track. | 1, 2, 3, … | No; 1 |
| Role | `sample_source`, `dynamics`, or none | What the line does for its track (table below). | — | No; a voice layer line |
| Tonic octave | `tonic_octave n` | The octave of the tonic a pitched line's intervals and chord numerals are measured from. The editor writes it for a new line: the tonic nearest the middle of the clef's staff. | Octave number | On a `notes pitched` line with notes or chords |
| From lead | `from_lead` | A sample source line that takes the lead line's sample source (roots of chords, intervals as written). | Present or absent | No |
| Bars | `\| … \|` | The line's music. | Bar (1.8) | Yes, unless From lead |

| Role | Track type | Its elements hold |
|---|---|---|
| Voice layer line, coupled | Voice | What plays and its length (`I:q`, `P5:h`). |
| Voice layer line, rhythm | Voice | Lengths only (`:q`); what plays comes from the sample source. |
| Sample source line | Voice | Chords or notes with no lengths, sharing each bar evenly. |
| Dynamics line | Voice | Dynamics marks with lengths; one per track, covering all its layers. |
| Cue placement line | Cue control | Cue names with lengths. |
| Meter control line | Meter control | One Meter Pattern for the whole section. |

### 1.8 Bar

One bar of a line, between `|` signs. Its elements add up exactly to
its meter.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Elements | (written in order) | The notes and rests of the bar. | Element (1.12), Function Group (1.13) | Yes |
| Tempo mark | `tempo …` at the bar's start | A tempo change from this bar. | Tempo Mark (1.10); lead track, voice layer 1 only | No |
| Repeat group | `\|%n`, `%\|` | Opens or closes a group of bars played again. | Repeat Group (1.9) | No |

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

### 1.11 Meter Pattern

The repeating meters of a section, on its meter control line.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Meters | `mp [3_4 5_4 …]` | The meter of each bar in turn, repeated over the section. | Meters with one beat; one denominator; compound not mixed with simple | Yes |

The section's bar count is a multiple of the pattern's.

### 1.12 Element

One note or rest of a line.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Contents | (before `:`) | What the element plays (table below). | — | No on a rhythm line; else Yes |
| Length | (after `:`) | Its note value. | `w`, `h`, `q`, `e`, `sx`, `tx` | First element of a line; else carried from the one before |
| Dots | `.`, `..`, `...` | Lengthen the note value by half, then quarter, then eighth. | 0 to 3 | No; carried with Length |
| Marks | `>`, `>>`, `<`, `<<`, `'`, `_`, `^` | Accent, marcato, softer, still softer, staccato, legato, fermata. | Any of them; never carried | No |
| Tie | `~` | Joins the element to the next into one note. | Present or absent | No |
| Octave annotation | `+8va`, `-8va`, `loco` | Moves this and what follows an octave from the line's Tonic octave. | Written before the element; in force until changed | No; `loco`, no move |

| Contents | Written | On |
|---|---|---|
| Chord | `ii7` (Chord, 1.14) | `poly_voice`, `notes pitched` |
| Chord with voicing | `ii7[P4 M6 m7]` | `poly_voice`, `notes pitched` |
| Chord in inversion | `ii7[1stInversion]`, `[2ndInversion]`, … | `poly_voice`, `notes pitched` |
| Notes | `[M2 P4 M6]` | `poly_voice` |
| Interval | `P5`, `-P4`, `M9` (Interval, 1.14) | `notes pitched` |
| Note name | `C2`, `F#2`, `Bb1` (Pitch, 1.14) | `notes midi_note` |
| Cue name | `"Start SQ-1"` | Cue placement line |
| Dynamics mark | `pp`, `p`, `mp`, `mf`, `f`, `ff`, `<` (crescendo), `>` (diminuendo) | Dynamics line |
| Rest | `r` | Any line |
| Nothing | `:q` | Rhythm line (takes from the sample source) |
| The same again | `/` | Any line but a cue placement line |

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
| Meter | `meter n/d` | The bar's pulses and pulse note. | d = 1, 2, 4, 8, 16; compound up to 12 on top |
| Tempo | `tempo n beats/min`, `tempo n beats/s` | Beats per unit of time; the beat is the meter's. | More than 0; up to three decimals |
| Chord | `bVII7`, `iiø7` | A Roman numeral step and a chord kind; its root sounds at that step above the line's tonic, in its Tonic octave. | Step `I`–`VII` with optional `b` or `#`; case for major or minor type; suffix from Song Notation, section 2 |
| Interval | `P5`, `-m3` | A note's distance from the section's tonic, keeping its spelling. | Quality `P`, `M`, `m`, `A`, `d`; number 1, 2, …; `-` for below |
| Pitch | `C4`, `F#2` | A staff position (C4 is middle C). | Letter, accidental `#` or `b`, octave |

## 2. The studio configuration (`.studio`)

### 2.1 Studio Configuration

Where a song plays: the ports, and what each track is sent to. Serves any
song whose track names it covers.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `studio "Name"` | Identifies the studio. | Quoted text | Yes |
| Ports | `port "Name"` | The program's MIDI output ports. | Port (2.2); declared before any block | Yes |
| Track outputs | `track "Name"` | Where each track is sent. | Track Output (2.3) | Every song track that sends MIDI |
| Destinations | `destination "Name"` | Where cues are sent. | Destination (2.4) | Every destination a song's cues name |

### 2.2 Port

One named MIDI output port of the program. Connecting it to a device is
the studio's job (a MIDI router, `aconnect`).

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `port "Name"` | Chosen by track outputs and destinations. | Quoted text; unique | Yes |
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
| Normal velocity | `velocity mezzo_forte n` | The velocity of `mf`; the other levels and marks are relative to it. | 1–127 | No; 64 |
| Accent velocity | `accent n` | An absolute velocity for `>`. | 1–127 | No; relative |
| Marcato velocity | `marcato n` | An absolute velocity for `>>`. | 1–127 | No; relative |
| Retrigger gap | `retrigger_gap n ms` | Raises the note off's lead before a touching note on, so a gate drops. | Duration in ms | No; 0 ms |
| Delay trigger | `delay_trigger n ms` | Sends every event later, to line up with a device on a slower path. | Duration in ms; voice tracks only | No; 0 ms |

### 2.4 Destination

Where a named cue destination goes.

| Attribute | Formal name | Purpose | Values | Required |
|---|---|---|---|---|
| Name | `destination "Name"` | Named by cue definitions. | Quoted text | Yes |
| Port | `port "Name"` | The port it sends on. | A declared port | Yes |
| Channel | `channel n` | The MIDI channel. | 1–16 | No, for Start, Stop and Continue only |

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
| Marks | `>`, `>>`, `<`, `<<`, `'`, `_`, `^` | As in Element. | — | No |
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
