# Live Lead Sheet — Song Notation

Revision 62 — 23 Dec 2026 (section 5, cue definitions: a `hint` of at most 20 characters and a `cue_notes` block per cue; the example cue is ArpDiv)

Revision 61 — 23 Dec 2026 (cues as in `Cue_Spec.md`: cue lines of a voice track, `cue_line n`; `cue_definitions` with the four fixed names and named `cc` cues; `cue_control` and studio `destination` blocks refused; a voice track's `delay_trigger` applies to its cue lines; Q44 closed; Q19 notes "1st repeat only")

Revision 60 — 22 Dec 2026 (`notes midi_note`: never transposed is the one difference from `notes pitched`; a chord the editor puts on such a track is written as its notes; such a track may be sampled)

Revision 59 — 16 Dec 2026 (Q44 opened: a cue whose controller value changes, ramps)

Revision 58 — 16 Dec 2026 (meter patterns: a section's `meter` or a meter mark may name several meters the bars take in turn; a meter mark takes no beat grouping)

Revision 57 — 16 Dec 2026 (meter marks on the lead line in place of the `meter_control` track and its pattern; a section's meters may mix beats)

Revision 56 — 14 Dec 2026 (repeat signs play the bars at least twice: `|%` for twice; `|%0` and `|%1` refused)

Revision 55 — 14 Dec 2026 (how the song is rendered and edited on screen is left to the Experience Functional Specification: key signatures, meter signs, tempo marks and ramps, cues, the editor's keys)

Revision 54 — 14 Dec 2026 (how the dynamics line is rendered is the Experience Functional Specification's, EFS-5.12)

Revision 53 — 14 Dec 2026 (tempos are written in beats/min only)

Revision 52 — 13 Dec 2026 (the first bar shows the tempo the view plays at; a ramp shows its starting tempo)

Revision 51 — 13 Dec 2026 (`meter C` and `meter CC` for common and cut time)

Revision 50 — 13 Dec 2026 (the thirteenth leaves out the fifth and the eleventh)

Revision 49 — 13 Dec 2026 (marcato described as a strong accent)

Revision 48 — 13 Dec 2026 (beat grouping is for the eye and plays no accent)

Revision 47 — 13 Dec 2026 (the built list brought up to date for the softer marks)

Revision 46 — 13 Dec 2026 (`mf` described as mezzo-forte, moderately loud)

Revision 45 — 13 Dec 2026 (in a minor key the raised 6th and 7th belong to the key and are not marked)

Revision 44 — 13 Dec 2026 (`| % |` plays the bar before it again, drawn as the one-bar repeat sign; not across a repeat sign or a section's start)

Revision 43 — 12 Dec 2026 (a section's lines place their repeat signs alike; where they differ, the editor asks for the bars written out before editing or playing)

Revision 42 — 12 Dec 2026 (each track's velocity line may give a velocity range, 6 to 121 when not written, with pp and ff at its ends; marks are measured from the velocity in force inside that range; the studio may give all four marks a velocity, used only at mf)

Revision 41 — 12 Dec 2026 (softer and still softer drawn as `<` and `<<`; tempo marks and ramps drawn as in standard engraving)

Revision 40 — 7 Dec 2026 (section 5: every song declares chord_numeral_standard; a key of the other mode moves notes and chords as Q42 settled; an entry's key and tempo are its modifiers)

Revision 39 — 7 Dec 2026 (Q43 opened: whether a sixth chord takes the new scale's third when a section moves between major and minor)

Revision 38 — 7 Dec 2026 (Q42 closed: a key change between major and minor keeps a note that already sounds the target step, maps chords outside the scale by their root, is made in the key dialog, and edits go to a section in its own key)

Revision 37 — 7 Dec 2026 Addresses Mode Changes without Copy; see "An override may be major or minor, whatever the section's own mode." and 
"Chord numerals in a minor key" updated specifications.

Revision 36 — 6 Dec 2026 (Q35 revised: a key override may be major or minor whatever the section's mode, each note on its scale step, no copy; the specification text is still to follow)

Revision 35 — 5 Dec 2026 (Q41: an entry plays its own tempo, else with `use_section_tempo_default` its section's, else the current song tempo; the count-in plays the current song tempo)

Revision 34 — 5 Dec 2026 (Q38: notes written as named notes, chords stay numerals, chosen element by element; the lead line sets the harmony with its chords and may hold notes; voice layers 2 and up hold notes; every section has a key, the count-in the song's; a key override transposes while the song is read. Q39: the clef places a chord; `[+P8]` moves one chord an octave; `tonic_octave` is gone. Q40: open voicings `open`, `drop2`, `drop3`, `drop2and4`)

Revision 33 — 4 Dec 2026 (no short forms on a song line: every element writes its length and its colon, dots end the length; `/` repeats a chord only; a rhythm line writes `?:q`; `trp` is its own function)

Revision 32 — 1 Dec 2026 (`use_section_key_default` replaces `key section`; chord numerals placed from `tonic_octave`, required on every pitched line with notes or chords; a new line's `tonic_octave` is the tonic nearest the middle of the clef's staff; `tempo_control` is not a track type)

Revision 31 — 29 Nov 2026 (`sample_source from_lead`: a line takes the lead's sample source)

Revision 30 — 27 Nov 2026 (Q35: pitched lines written as intervals from the section's key; key overrides keep the intervals; `notes pitched` and `notes midi_note` tracks. Q36: a key line overrides the entries below it; `key section`. Q37: an override's tonic is the one nearest the section's)

**Status: draft for trial.** *Decided* marks what Jim has decided;
everything else is a proposal to try with a working player. Every open
question is labelled OPEN_QUESTION (search for it); the full list, with
context, is in section 9. Terms (bar, beat, pulse, tick, score position) are
those of `Musical Time and Clock.md`. In this document a rhythm's
**element** is one note or rest; a **sounding element** is a note.

## 1. The model in brief

The plain-text notation for songs, studio configurations and the two
libraries (EFS-6.1 to 6.5), kept in an adapter at the edge (A-3). It is
meant for hand editing, and for testing the player without the screen:
the full capability from text first, the user interface on top.

There are four kinds of file, each with its own extension.

| File | Extension | What it holds | Written by |
|---|---|---|---|
| Song (the composition) | `.song` | Tracks, sections, and for each track (or each voice layer of a track), bar by bar, the notes or chords it plays and their lengths. Cues and tempo marks. Nothing about ports, channels or devices. | Apply, then the musician by hand |
| Studio configuration | `.studio` | Which output ports exist, and for each track of a song: port, channel, octave offset, velocity levels, device timing. | The musician, once per studio |
| Rhythm library | `.library` | Rhythm patterns, in groups. | Starter file, and the musician |
| Progression library | `.library` | Chord progressions in Roman numerals, in groups. | Starter file, and the musician |

A song needs a studio configuration to be played, and one song can be
played through several studios: the composition says *what*, the
configuration says *where*. The two are matched by track name (section 6).

The editor action **apply** puts a progression and a rhythm onto the bars
of a section: the chords land on the rhythm's elements, and a bass line
can start from the chords' roots. Its result is written into the song.

*Overall Design Principles*

- **A song is self-contained** A song file stands alone independetntly of
  any Libraries used in its composition editting. 
-- The libraries are catalogues that will be edited and expanded; a song, once composed, stands alone.
- **Voice tracks play what is written**. A chord element carries a chord name, voiced
  plainly unless changed; a note element carries its own pitch, which may
  be any note. Filling in roots is a convenience of the editor.
-- Functions (see below) are alterations to what is written.
- **A note sounds for its written duration** with no
  gate-length percentage. Two marks change this per note: staccato
  shortens it and legato joins it to the next (section 4). A note that
  touches the next one on its track is shortened by 5 ms at the output, so
  the receiver sees a note off before the next note on.
- **Composition and studio configuration are separate** as above.
- **A song's pitches are staff pitches as shown in the GUI editor** written
  in the track's clef, so most notes sit on the staff and not on ledger lines.
  The device's own octave placement is the studio configuration's job.
- **Marks are annotated on the score** accents, staccato and
  legato, may apply on any sounding element. How hard an accent plays
  is set per device in the studio configuration, not in the song.
- **Cues are written in rhythm notation** so the author never
  counts bars including repeats. A meter change and a tempo change are
  marks on the lead line (section 5, "Meter marks on the lead line" and
  "Tempo marks on the lead line").
- **What an element plays comes first, then its length** 
  `Eb4:sx`, `I:q`, `r:h`. Every element writes its length and its colon;
  nothing is carried from the element before, so what is written is what
  plays. `/` plays the chord before it again, as slash notation does in a
  lead sheet (section 4). The rhythm library keeps the note value first,
  since a rhythm plays nothing.
- **Voice part layers** A voice track may hold several
  independent lines in a section, its voice layers, numbered 1, 2, 3 and
  so on, each filling its bars by itself. They share the track's port,
  channel and timbre and are drawn on its staff; a layer may be given a
  name, and is otherwise called by its number (section 5). This is how two
  voices on one staff are written (the soprano and alto of an organ's
  right hand).
- **Rests are written in full; engraving stays out of the song**
  Each line and each voice layer writes all its rests, even
  where printed music leaves them out to reduce clutter: the rest is what
  places the next note. Hidden rests, stem directions and other
  engraving choices are not in the song file; different engravers may
  draw the same song differently later.
- **Coupled and uncoupled lines** In a modular
  synthesizer, pitch, rhythm and loudness are separate streams; the
  "note" that couples them comes from standard notation. A track's line
  may be written coupled, as before (`I:q`), or uncoupled: a
  `sample_source` line holds the chords or notes, and a rhythm line
  beneath it holds `?` and a length (`?:q`) and takes what it plays from the source
  (section 5, "Sample sources and uncoupled lines"). Standard music must
  work first; the uncoupled lines are what make this a modular sequencer
  and not one more notation program.
- **Phrase dynamics on their own line** `pp`, `p`, `mp`, `mf`,
  `f`, `ff` and the crescendo and diminuendo marks, written in rhythm
  notation and taken up by each sounding element (section 5, "Dynamics,
  in rhythm notation"). Marks on single notes stay in the note line.
- **Every source line has its own play head**  At first
  all play heads move together at the track's tempo. Separate play
  heads, so a source can run at its own tempo, are part of this
  program's first version and come before the GUI (section 8).

## 2. Rules shared by all files

- **Plain text, line by line.** Indentation is for the reader. A line
  whose first character, after indentation, is `#` is a comment, and the
  whole line is left out. After content, `---` starts a comment to the end
  of the line (`| r |  --- fires on each pass`), except inside a quoted
  name. Any other `#` is a sharp (`F#3`, `C#4:q`, `#iv°`, `key F# major`),
  never a comment; a sharp in the wrong place is reported with where a
  sharp goes.
- **Blocks.** A file holds blocks opened by a keyword and a quoted name:
  `rhythm "Charleston"`, `progression "12-bar blues"`, `song "Demo"`,
  `studio "Jim's studio"`. A library file holds only `rhythm` blocks or
  only `progression` blocks.
- **Bars** are written between `|`, as in a chord chart.
- **Units stay in the file** where a number is a quantity: `tempo 120
  beats/min`, `octave_offset -1 octaves`.
- **Pitches** are written as a letter, an accidental (`#` or `b`) and an
  octave, with C4 the middle C of the piano: `C2`, `F#2`, `Bb1`. They are
  positions on the staff of the track's clef, not MIDI note numbers.
- **Chord names** use `#` and `b` for sharps and flats. The symbols `°` and
  `ø` are accepted, and so are ASCII spellings: `dim` and `dim7` for `°`
  (`viidim`), `m7b5` for `ø` (`iim7b5`). 
- **Chord Types** are Roman numerals, upper case for major-type and lower
  case for minor-type, followed by what the table gives. Written in C major
  on the first step (the chord on step I; any step takes the same suffix):

  | Written | Name | Notes above C |
  |---|---|---|
  | `I` | major | C E G |
  | `i` | minor | C E♭ G |
  | `I+` | augmented | C E G♯ |
  | `i°` or `idim` | diminished | C E♭ G♭ |
  | `I5` | power chord | C G |
  | `Isus2` | suspended second | C D G |
  | `Isus4` | suspended fourth | C F G |
  | `I6` | major sixth | C E G A |
  | `i6` | minor sixth | C E♭ G A |
  | `I7` | dominant seventh | C E G B♭ |
  | `IM7` or `Imaj7` | major seventh | C E G B |
  | `i7` | minor seventh | C E♭ G B♭ |
  | `iM7` or `imaj7` | minor-major seventh | C E♭ G B |
  | `i°7` or `idim7` | diminished seventh | C E♭ G♭ A |
  | `iø7` or `im7b5` | half-diminished seventh | C E♭ G♭ B♭ |
  | `I+7`, `I7#5` or `Iaug7` | augmented seventh | C E G♯ B♭ |
  | `I7sus4` | dominant seventh, suspended fourth | C F G B♭ |
  | `Iadd9` | added ninth (no seventh) | C E G D |
  | `I9` | dominant ninth | C E G B♭ D |
  | `IM9` or `Imaj9` | major ninth | C E G B D |
  | `i9` | minor ninth | C E♭ G B♭ D |
  | `I7b9` | dominant seventh, flat ninth | C E G B♭ D♭ |
  | `I7#9` | dominant seventh, sharp ninth | C E G B♭ D♯ |
  | `I13` | dominant thirteenth, the fifth and eleventh left out | C E B♭ D A |

  A suspended chord and the power chord have no third, so they are written
  with an upper case numeral only. A ninth or thirteenth is voiced with the
  ninth (or thirteenth) above the other notes. An inversion (section 4)
  may be asked for up to one less than the chord's number of notes: the
  power chord has a first inversion only.
- **Mistakes** are reported as in EFS-6.3: the file, the line, what is
  wrong and what to type instead. A file with a mistake does not load,
  not even partly, but **the program still starts**. It shows the errors, 
  plays nothing from the bad file, and checks the file again each time 
  it is saved. The editor includes a plain text pane, so the file can be
  fixed, saved and reloaded without leaving the program. If a song that 
  is playing is edited into error, the last good version keeps playing
  while the errors  are shown. This is Strudel's convention: a playing 
  song is changed only  by a valid edit; the editor keeps allowing edits,
  and a correct edit is then applied to the playing song. 
  Example:

  ```
  14:02:11 WARNING: demo.song is not valid; nothing was applied.
           Issue 1: demo.song line 14: "IV9b" is not a chord. Try IV9 or IV7b9.
           NOT PLAYING: fix demo.song and save it; the program checks it each time.
  ```

## 3. Rhythm notation

A rhythm is one to eight whole bars of one time signature, written as
note values and rests. This section spells them as the rhythm library
does, note value first (`q. e hr`); a song's lines write the same values
after what each element plays (section 4).

| Letter | Value |
|---|---|
| `w` | whole |
| `h` | half |
| `q` | quarter |
| `e` | eighth |
| `sx` | sixteenth |
| `tx` | thirty-second |

A dot after the letter lengthens the note by half (`q.` is a dotted
quarter). A second dot adds half of what the first dot added, and a third
half of the second (`q..` is 1¾ quarters, `q...` 1⅞ quarters), as in
standard notation. An `r` makes a rest (`qr`); the `r` and the dots follow
the letter in either order, so `hr.` and `h.r` are the same dotted half rest.

```
rhythm "Quarter pulses"
  meter 4/4
  | q q q q |

rhythm "Charleston"
  meter 4/4
  | q. e hr |

rhythm "Rest, half, quarter"
  meter 4/4
  | qr h q |

rhythm "Quarter triplets"
  meter 4/4
  | trp(q q q) trp(q q q) |
```

A bar must add up exactly. Charleston is 1½ + ½ + 2 = 4 quarters, a full
4/4 bar.

**Functions.** A function writes a rhythm for you. You give its name, then
its parameters in parentheses, with no space before the `(`: `trp(q q q)`,
`fitBar(q e e h)`, `euclid(3,8)`.

| Function | You give it | It plays | Example |
|---|---|---|---|
| `trp` | lengths, each with what it plays if it plays its own | The lengths three in the time of two | `trp(q q q)`: three quarters in the time of a half note |
| `fitQ`, `fitE`, `fitH`, `fitW` | lengths, each with what it plays if it plays its own | The lengths squeezed or stretched into one quarter, eighth, half or whole note, keeping their proportions | `fitQ(e e e e e)`: five equal eighths in one quarter |
| `fitBar` | lengths, each with what it plays if it plays its own | The lengths fitted into the whole bar, keeping their proportions | `fitBar(q e e h)` |
| `euclid` | hits, steps | The hits spread as evenly as possible over the steps, the first step a hit, the other steps rests; the steps fill the bar | `euclid(3,8)`: hits on steps 1, 4 and 7 of 8 |

A triplet puts three notes in the time of two of their own value:
`trp(q q q)` lasts a half note and `trp(e e e)` a quarter note. `trp` is a
function of its own, not a short way of writing a `fit`: `fitH` always fits
into a half note. A `fit` over
a bar puts notes off the beat: seven hits spread evenly over a bar fall on
no quarter or eighth. In 4/4 the 8 steps of `euclid(3,8)` are eighth notes,
and in 3/4 the same 8 steps are spread evenly over the bar. `euclid` fills
the whole bar, so it is the only thing in its bar.

**Writing a function.** A function is written where a length is written. In
a rhythm library entry it stands as an element: `| trp(q q q) trp(q q q) |`.
On a song line it follows the colon, and what is written before the colon
plays on every sounding element the function gives. `C2:trp(q q q)` plays
C2 three times, in the time of a half note. `r` inside the parentheses is a
rest: `C2:trp(q r q)`. Marks after the `)` apply to every note the function
gives, in the order set out under "Order inside an element". On a line that
follows a `sample_source`, write `?`, the colon and the function:
`?:trp(q q q)` takes what each element plays from the source.

**Notes inside a function.** An element inside the parentheses may say what
it plays as well as its length, written as on any song line: what it plays,
a colon, the length. `trp(F2:q A2:q C2:q)` plays F2, A2 and C2, three
quarters in the time of a half note. The function fits the lengths as it
always does, keeping their proportions, so `trp(F2:q A2:e C2:e)` keeps the
quarter twice as long as each eighth. Inside the parentheses either every
element writes its length or none does. When none does, in a `fit`
function, the elements are equal parts: `fitH(D2 F1 A1 D3 A2 F1)` is six
equal notes in a half note. This is the function's own work, not a length
carried from another element; today's functions are placeholders until
they are designed in full. `trp` needs lengths, since they say how long the
three are together. The
elements can be notes, chords or `r`, and the same works in `fitQ`, `fitE`,
`fitH`, `fitW` and `fitBar`.

Such a function stands as an element of its own, with nothing before it:
`| trp(F2:q A2:q C2:q) D2:h |`. A function that fills the bar, such as
`fitBar(C2:q D2:e E2:e F2:h)`, is the only thing in its bar, as `euclid` is.
Marks written after the `)` apply to every note the group gives:
`fitQ(D4 E4 F4 G4)>>` is four marcato notes. A mark written inside the
parentheses on a single note is allowed here too, and the mark after the `)`
replaces it.

A function may also mix the two ways. What is written before the colon plays
on every element that gives only a length, and an element with its own note
plays that: `C2:trp(q E2:q q)` plays C2, E2, C2. In this form marks and ties
go after the `)`, where they apply to every note the function gives. If every
element has its own note, nothing is left for what is before the colon, so
write the function alone.

**Repeating.** A function played again is written again. In 4/4,
`| C2:trp(q q q) C2:trp(q q q) |` is two triplets, each in the time of a
half note, which fills the bar; `| C2:trp(q q q) D2:trp(q q q) |` has D2 in
the second triplet; `| trp(F2:q A2:q C2:q) trp(F2:q A2:q C2:q) |` is F2,
A2, C2 twice. `/` repeats a chord only (section 4).

**Ties.** `~` joins an element to the one after it into a single note of
the combined duration. It may stand before a barline (here in the rhythm
library's spelling):

```
rhythm "Anticipation"
  meter 4/4
  | hr qr er e~ | q hr. |
```

The eighth on the "and" of beat 4 is held across the barline into
beat 1 of the next bar: one note an eighth plus a quarter long, a dotted
quarter. The rhythm line draws the tie across the barline (EFS-1.5). A tie
belongs to the rhythm, so every voice track can use it.

- **`~` is the tie mark.** Strudel uses `~` for a rest; here a rest is
  `r`. *Decided (Jim, 11 Nov 2026).*
- **A tie may not lead out of the last bar** of the bar range a rhythm is
  assigned to, of a section, or of a repeated group of bars. The loader
  refuses the song with a message. Jim accepts this limitation so that
  development can proceed; it is looked at again only if it proves to be
  a problem. *Decided (Jim, 11 Nov 2026).*

**Marks.** Written after the length (in the rhythm library, after the
letter, the dots and `r`), and before a tie.
They apply to a sounding element. Each
mark changes only the element it is written after. The spellings are
decided (Jim, 11 Nov 2026). The mark `>>` is marcato, a strong accent.
`<` and `<<` are the same
kind of mark in the other direction: the note is sent at a lower
velocity, and the staff draws them as `<` and `<<` at the note, as it
draws accent and marcato.

| Mark | Meaning | In the MIDI | On the staff |
|---|---|---|---|
| `>` | accent | velocity half way up from the velocity in force to the track's maximum; at `mf`, the track's `accent` velocity if the studio gives one | accent sign |
| `>>` | marcato | the track's maximum velocity; at `mf`, the track's `marcato` velocity if the studio gives one | marcato sign |
| `<` | a softer note | velocity half way down from the velocity in force to the track's minimum; at `mf`, the track's `softer` velocity if the studio gives one | `<` sign |
| `<<` | a still softer note | velocity three quarters of the way down to the track's minimum; at `mf`, the track's `still_softer` velocity if the studio gives one | `<<` sign |
| `'` | staccato | sounds for half its written duration | dot |
| `_` | legato: joined to the next note | the next note on is sent before this note's note off, so the two overlap; a mono receiver set to legato keeps its gate high | slur |

**How legato works in MIDI**  MIDI 1.0 has no
message that changes the pitch of a sounding note; a note's pitch is
fixed by its note on. Legato is therefore sent as a keyboard sends it
when a second key is pressed while the first is held: the second note on
first, then the first note off. Whether that makes a new gate is the
receiving device's setting. A mono receiver set to legato keeps its gate
high and only moves the pitch; set to retrigger, it drops the gate
briefly. If a device cannot do legato from overlapping notes, that is
the device's limitation. This is the opposite order to the 5 ms lead the
player gives a note off before a touching note on.

For a part a human plays (section 5, `musician_voice`) the marks are the
usual interpretation marks, shown and not sent. The accent levels belong to the device (section
6); the rhythm only says where the accents fall, so a backbeat on beats 2
and 4 is part of a rhythm pattern, e.g. `| q q> q q> |`.

**Assigned to a bar range** (EFS-5.4): more bars than the pattern has, it
repeats from its first bar; fewer, it is cut after the last bar that
fits. A rhythm is refused for a section of a different meter, with a
message naming both.

**Not in a rhythm:** pitches and velocities. A rhythm's accent marks are
part of it: where the accent falls (beat 1 in 4/4; beats 1 and 2 in 6/8)
is written with `>`, so no meter has a rule of its own.

Example message: `charleston.rhythm line 3: bar 1 is short by an eighth
note. Add e or er would become charleston.rhythm line 3: bar 1 is 4/4 and short by an eighth note.`

*How it maps to the clock.* Every element's place is a whole number of
ticks (1 tick = 1/5040 of a quarter note, D-7). The place of an element
inside a group is worked out from the start of the group, never by adding
rounded steps, so nothing drifts. A place that is not a whole number of
ticks is rounded to the nearest tick. The error is at most
half a tick: at 120 q/min a quarter lasts 0.5 s/q, so one tick lasts 0.5
s/q ÷ 5040 ticks/q ≈ 0.099 ms/tick and half a tick is about 0.05 ms.
Besides groups such as eleven elements over a bar, a triple-dotted
sixteenth and a double-dotted thirty-second also fall on half ticks.

## 4. Elements, contents and marks in a line

A song line writes, for each element, **what it plays first, then its
length**, then its marks, then a tie: `Eb4:sx`, `C5:e.>`, `I:q`, `r:h`,
`D4:e~`. This is the order musicians name a note in ("E-flat, a
sixteenth"), and the order LilyPond and ABC notation write it in.

**What an element plays:**

- **Poly voice** (a track that can play chords): a chord, a note, or
  several notes, chosen element by element.
  - A **chord** is a numeral in the section's key (in a minor key, see
    “Chord numerals in a minor key” in section 5) (`ii7` in C major is D
    minor seventh), voiced plainly. The plain voicing (EFS-5.5) is in root
    position, meaning the root is the lowest note, and in close position,
    meaning the other notes are stacked directly above the root within one
    octave. The track's clef places it ("Where a chord is placed", below).
    A chord name followed by an inversion, `ii7[1stInversion]`,
    `ii7[2ndInversion]` and so on, is that inversion as standard music uses
    the term: the third is the lowest note in the first inversion, the
    fifth in the second. A chord name followed by notes (`ii7[F4 A4 C5]`)
    is a chord with its own voicing, for example without the root. A chord
    name followed by a voicing word, `V7[drop2]`, is that open voicing
    ("Open voicings", below). The words in the brackets combine in the
    order inversion, voicing, octave shift: `ii7[1stInversion drop2 +P8]`.
  - **Several notes** sounding together are written in brackets:
    `[D4 F4 A4 C5]`.
  - The lead track's voice layer 1 sets the harmony with its chords: the
    chord symbols show them, and the other lines may follow them or depart
    from them. It may hold notes too, as a bass or a melody that leads
    does; where it holds notes no chord symbol is shown, and a bass that
    plays the lead's roots takes them only from its chords. Voice layers 2
    and up of any poly voice hold notes only (section 5, "Voice layers").
- **Mono voice** (a track that can play one note at a time): one note,
  written by its name with its octave (`C2`, `F#2`, `Bb1`). Two sounding
  elements may not overlap.
- **A cue line of a voice track:** a cue's name in quotes, as defined in
  `cue_definitions` (`"start"`, `"LPF" 64`), with its options, value or
  function (section 5, "Cues, in rhythm notation").
- **A rest:** `r`.
- **The sample function:** `?:q`, `?` in place of what is played. This is
  an element of an uncoupled rhythm line; it takes what it plays from the
  track's `sample_source` line (section 5, "Sample sources and uncoupled
  lines"). `?` leaves room for modifiers later (sample and hold, track and
  hold).
- **The chord again:** `/` plays the chord of the chord element before it
  again, as slash notation does in a lead sheet, so the chord symbol is not
  repeated and the rendering stays uncluttered for playing; rests in
  between do not count. It follows a chord name, with its voicing or
  inversion if written (`I:q /:q /:q /:q`, a strum of one chord), and
  writes its own length and marks (`/:e`, `/:q>`). `/` is never used at
  note level: a note played again is written again (`C2:q C2:q`). A `/`
  with no chord before it is refused, and so is a `/` on a rhythm line or a
  cue line.
  - A beat pulse needs no section of its own: it is a mono voice on a
  `notes midi_note` track, e.g. `| C4:q> C4:q C4:q C4:q |`.

**Notes.** A note is written by its name: a letter, an accidental (`#` or
`b`) and an octave, with C4 the middle C of the piano (section 2). The name
gives the spelling: `F#4` and `Gb4` are one key on a piano but different
places on the staff.

- **Diatonic** means in the section's key: the major scale in a major
  key; in a minor key, natural minor together with the raised 6th and 7th
  of harmonic and melodic minor (A♮ and B♮ in C minor). Every other note
  of a `notes pitched` line is non-diatonic, and the staff marks it
  (EFS-1.9a).
- **Under a key override** the notes are transposed while the song is read
  (section 5, "Sections"). The file keeps them as composed.

**Where a chord is placed.** A numeral names a chord in the key but no
octave; the track's clef gives it one. The chord's lowest note (the root in
root position, the third in the first inversion, the fifth in the second)
takes the lowest place its letter has at or above the clef's floor, and the
other notes are stacked above it. So a chord's lowest note always falls
between the floor and the B above it.

| Clef | Floor | On the staff |
|---|---|---|
| treble | C4 | middle C, the first ledger line below the staff |
| alto | C3 | the space below the first ledger line below the staff |
| tenor | C3 | the space just below the staff |
| bass | C2 | the second ledger line below the staff |
| grand | C4 | middle C, between the staves |

In C major on a treble staff, `I` is C4 E4 G4, `V` is G4 B4 D5, and
`V[1stInversion]` is B4 D5 G5. On a bass staff, `vi` is A2 C3 E3.

- **One chord an octave up or down** writes the shift in its brackets, in
  the words musicians use: `vi[+P8]:h`, `iii[1stInversion -P8]:q.`. Every
  note of the chord moves.
- **The octave signs** `+8va`, `-8va` and `loco` are not a move of the
  chord. They are the print signs (section 5, "Octave annotations"): the
  written notes stay where they are, and sound an octave away.

**Open voicings.** A voicing word spreads a chord over more than an
octave, as the standard drop voicings do: from a close voicing, `drop2`
lowers the second note from the top an octave, `drop3` the third, and
`drop2and4` the second and the fourth. `open` is the classical open triad.
The inversion still names the lowest note, as drop voicings are named by
theirs, and the clef places that note as it places a close chord's. In C
major on a treble staff:

| Written | Notes |
|---|---|
| `IM7[drop2]` | C4 G4 B4 E5 |
| `IM7[drop3]` | C4 B4 E5 G5 |
| `IM7[drop2and4]` | C4 G4 E5 B5 |
| `IM7[1stInversion drop2]` | E4 B4 C5 G5 |
| `I[open]` | C4 G4 E5 |

`drop2`, `drop3` and `drop2and4` are for chords of four notes; `open` and
`drop2`, which give the same voicing, are for triads. A voicing word on any
other chord, or on a chord written with its own notes, is refused.

**Lengths.** The note values and dots of section 3: `w h q e sx tx`, and up
to three dots, which end the length (`G4:q.`, `r:h.`). **Every element
writes its length**; nothing is carried from the element before, so an
element reads the same wherever it stands. Marks and ties belong to one
element.

**The colon** separates what an element plays from its length, and is
always written: `Eb4:sx`, `[D4 F4]:q`, `"start":w`, `r:q`, `/:q`,
`I:q`, `?:q`. `Eb4sx` or `Iq` is refused, with the advice to write
`Eb4:sx` or `I:q`.

**Order inside an element** (fixed by the parser): what it plays, then `:`
and the length with its dots, then the marks, then `~` (`C2:q>>`,
`ii7:e'~`, `D4:e~`). An element ends at the next space, except inside `[...]`,
`(...)` or a quoted cue name.

**Examples**, in the order of Revision 14 and in this one:

| | Revision 14 | Revision 15 |
|---|---|---|
| A melodic line (BWV 610, alto, bar 1) | `sx:Eb4 sx:D4 e~:Eb4 sx:Eb4 sx:F4 sx:Eb4 sx:D4 e:C4 e~:D4 e:D4 e:C4` | `Eb4:sx D4 Eb4:e~ Eb4:sx F4 Eb4 D4 C4:e D4~ D4 C4` |
| Every length changes (BWV 610, soprano, bar 5) | `e.:C5 sx:D5 q:Eb5 q.:D5 e:D5` | `C5:e. D5:sx Eb5:q D5:q. D5:e` |
| Rests (BWV 610, pedal, bar 1, first half) | `er sx:C3 sx:D3 sx:Eb3 sx:D3 e~:Eb3` | `r:e C3:sx D3 Eb3 D3 Eb3:e~` |
| Chords, the same again | `q:I q q q` then `qr h:ii7 q:V7` | `I:q / / /` then `r ii7:h V7:q` |
| A beat pulse | `q>:C4 q q q` then `q> q q q` | `C4:q> / / /` then `/> / / /` |
| A bass with rests | `h:C2 qr q:G2` then `q:G2 q:B2 q:D2 q:G2` | `C2:h r:q G2` then `G2 B2 D2 G2` |
| A mark with no length (3/8) | `sx:C6 sxr sx>:C5 sxr sx:C4 sx:C5` | `C6:sx r C5> r C4 C5` |
| A cue | `w:"Start SQ-1"` then `wr` | `"Start SQ-1":w` then `r` |

The table records the change of order in Revision 15, so it keeps the note
names and the short forms of that time; Revision 33 removed the short
forms. Today, with every length written, the bass with rests is
`C2:h r:q G2:q` then `G2:q B2:q D2:q G2:q`, the beat pulse is
`C4:q> C4:q C4:q C4:q`, and the melodic line is
`Eb4:sx D4:sx Eb4:e~ Eb4:sx F4:sx Eb4:sx D4:sx C4:e D4:e~ D4:e C4:e`.

The Debussy case, a half note on beat 3 of an inner voice printed with no
half rest before it, is written with the rest: `| r:h A4:h~ | A4:h … |`
(section 1).

A line written in the order of Revision 14 is refused, with a message
giving the new spelling:

```
line "Keys": "q:I": a song line writes what it plays first, then its length, e.g. C4:q, I:q or r:q, not q:C4
line "Bass": "C2" has no length. Write it after a colon, e.g. C2:q
```

## 5. The song (`.song`)

A song names its tracks and its sections. A section holds, for each track,
a *line*: the track's rhythm, bar by bar, with the notes each sounding
element plays. Apply writes these lines. Nothing in a song names a port,
a channel or a device.

```
song "Demo"

track "Clock"
  type clock_and_transport

track "Beat"
  type mono_voice
  notes midi_note
  clef treble

track "Keys"
  type poly_voice
  notes pitched
  clef grand
  lead

track "Bass"
  type mono_voice
  notes pitched
  clef bass

track "SQ-1"
  type mono_voice
  notes midi_note
  clef treble

cue_definitions
  cue "start"     start       symbol "fad-play"
  cue "stop"      stop        symbol "fad-stop"
  cue "continue"  continue    symbol "fad-forward"
  cue "program"   program     symbol "fad-preset-a"

section "Count-in"  count-in
  meter 4/4  tempo 120 beats/min
  line "Beat"  | C4:q> C4:q C4:q C4:q |

section "Verse"
  key C major  meter 4/4
  line "Beat"  | C4:q> C4:q C4:q C4:q | C4:q> C4:q C4:q C4:q |
  line "Keys"  | I:q /:q /:q /:q | r:q ii7:h V7:q |
  line "Bass"  | C2:q C2:q C2:q C2:q | r:q D2:h G2:q |
  line "SQ-1"  cue_line  | "start":w | r:w |   --- sent each time the section plays

song_composition
  key C major  meter 4/4  tempo 120 beats/min
  "Count-in"
  "Verse"  repeat 2
song_composition_close
```


**Chord numerals in a minor key.** A numeral (`III`, `VI`, `bVII`) names
a step of a scale on the key's tonic. In a minor key two practices count
that step differently. Any section may be played in a minor key, even a
major one through a key override in `song_composition`, so every song
declares which practice its numerals follow: `chord_numeral_standard`,
written once, on the line after `song`. A song without it is refused at
its `song` line, and the message says to add it.

    song "Minor blues"
    chord_numeral_standard key_dependent

- `key_dependent` counts the step in the key's own natural minor scale. In
  C minor the chords on E♭, A♭ and B♭ are written `III`, `VI` and `VII`.
- `major_referential` counts the step in the major scale on the tonic, and
  writes a flat for a lowered step. The same chords are `bIII`, `bVI` and
  `bVII`.
- The chords on steps 1, 2, 4 and 5, and the leading-tone chord (`vii°`),
  are written the same in both.


### Tracks and their types

A track has a name (unique in the song; lines and the studio
configuration refer to it), a `type`, and for voices a `clef`. The order
the tracks are written is the order they are shown. The name states the
intended voice ("Keys", "Bass"); the type states what the track can do,
and so what a receiving device must be able to do.

| `type` | What it is | In V1 |
|---|---|---|
| `poly_voice` | Notes and chords to a device that can play several notes at once. | Yes |
| `mono_voice` | One note at a time, to a mono device (an analogue oscillator, a bass synth). The loader refuses overlapping notes, in hand-written files as well as the editor's. | Yes |
| `clock_and_transport` | Timing Clock from Play to Stop, and Stop. Exactly one per song. Its output has a port but no channel, because Timing Clock, Start, Continue, Stop and Song Position Pointer carry no channel. | Yes |
| `cue_control` | Not a track type: cues are placed on the cue lines of a voice track (below, "Cues, in rhythm notation"). The loader refuses this type. | No |
| `tempo_control` | Not a track type: a tempo change inside a section is a tempo mark on the lead line (below, "Tempo marks on the lead line"). The loader refuses this type. | No |
| `meter_control` | Not a track type: a meter change inside a section is a meter mark on the lead line (below, "Meter marks on the lead line"). The loader refuses this type. | No |
| `musician_voice` | A part composed for a person to read and play, in the clef of that instrument. Sends no MIDI; drawn on its own staff, with marks as interpretation. | Deferred (Jim, 15 Nov 2026). It is written in the `.song` file and rendered; in the visual player it is a first-class track that can be focused and shown with a play head. The display details are settled with the UI. |
| `automation_control` | Continuous curves sent as controllers (a filter sweep, a crescendo on a VCA). | Deferred (Jim, 15 Nov 2026) |

**Every voice is the same on the wire:** a note-on with a velocity at the
start of an element and a note-off at its end. The written length is the
note's length, which at a CV and gate output is the gate length (staccato
halves it), so a short element is a trigger and a long one a held gate. How
the receiver turns the note into signals is the receiver's setting, and
neither file records it. An FH-2 output can be a velocity gate, a CV and
gate, or a CV, gate and velocity; the Disting NT can take the same MIDI
directly, from the FH-2's forwarding or from its own port; in a velocity
gate the velocity is the gate's level, so the accent levels in the studio
file matter most there. The `retrigger_gap` of the studio file drops the
gate between two notes.

**A beat pulse is a mono voice on a `notes midi_note` track**, with `>`
where the accent falls: `| C4:q> C4:q C4:q C4:q |`. Its notes are MIDI notes like
any other (with `octave_offset` to suit the device, and the pitch CV they
make at a CV and gate output), and it needs no transport. It can clock a
divider, or voice a metronome in the modular. It may use any number of
different notes, as a sample player does when each note selects a sample.

**Track Attributes: (Attributes of a Voice Track)**

- `notes pitched or midi` — required on every voice track, with no default, since the
  program cannot tell the two kinds apart from the notes:
  - `notes pitched`: the notes are music. Lines are written as note names
    and chord numerals, are transposed by a key override (section 5,
    "Sections"), and may be sample sources of chord numerals.
  - `notes midi_note`: the notes are MIDI note numbers the receiver uses,
    for example to select a sample or a gate. They are never transposed, by
    a key override or by a change of the section's key; that is the one
    difference from `notes pitched`. Lines are written as note names
    (`C2`), in a coupled line or a sample source, and are not marked
    diatonic or non-diatonic. A chord numeral written on such a track is
    refused, and the message says to write the notes. A chord the editor
    puts there (a library progression, R, a paste) is placed by the clef in
    the key the section plays in, as on a pitched track, and written as its
    notes: `[G4 B4 D5]` on a chord track, its root on a single-note track.
- `clef` — `treble`, `bass`, `alto`, `tenor`, `percussion`, or `grand`
  (treble and bass braced, for chords that run well below middle C). The
  composer composes in the clef; the music stays on the staff and not on
  ledger lines. The clef places a chord (section 4, "Where a chord is
  placed"). A percussion staff takes the treble positions. The rhythm line
  always uses the percussion clef (EFS-1.5).
- `lead` — exactly one voice track carries it: it is the song's
  harmony track, and the chord symbols show its chords. When the lead track has several
  voice layers, the chords are read from voice layer 1 (proposed; nothing
  reads chord symbols yet).
- `voice_layer n "Name"` — optional, one line per name: a name for one of
  the track's voice layers, e.g. `voice_layer 2 "Inner"`. A layer without
  a name is called by its number, and the editor shows the number until a
  name is given. Numbers and names may not repeat within a track.
- **Octave annotations.** `+8va` and `-8va` are the print octave signs:
  the notes after them are written where they stand on the staff and sound
  an octave higher or lower. Their purpose is fewer ledger lines. One may be
  written before any element, most often at the start of a bar or section,
  on any track with notes or chords, and it stays in effect until it is
  changed, so `| I:e r:e V:q -8va viidim:h |` plays the viidim chord an
  octave below where it is written, and so does everything after it, until
  a `+8va` or `loco`. `loco`, the word print uses, returns to sounding as
  written. The staff draws an 8va line above, or an 8vb line below, dashed
  with a hook. To move a chord itself an octave, see section 4. The register of a
  device is a different matter, set by `octave_offset` in the studio
  configuration (section 6). 
- `instrument` — for `musician_voice`: a label, typed freely at the
  musician's discretion. The clef follows standard notation; Appendix C
  gives examples only. The track states its own clef and written
  transposition; that spelling is designed when `musician_voice` tracks
  are built.

**Pitch is stored as sounding pitch.** A written note is the pitch that
sounds, an octave sign aside. A `musician_voice` for a trumpet
is stored as the concert pitch that sounds, and drawn a major second
higher, as notation software does. Transposing instruments (Appendix C)
are the only place a written pitch differs from a sounding one.

### Voice layers

A voice track's line in a section may name its voice layer after the
track's name; a line that names none is voice layer 1. A section holds at
most one line per track and layer, and every layer fills its bars by
itself, with its rests written (section 1). The layers of one track share
its port, channel and timbre: they are independent rhythms on one
instrument, not separate instruments. A mono voice has only voice layer 1.
Voice layer 1 of a poly voice holds notes or chords; voice layers 2 and up,
each with its own note ons and note offs, hold notes only.

```
track "Manual"
  type poly_voice
  clef grand
  lead

section "Stollen"
  key C minor
  line "Manual"  voice_layer 1  | G4:q G4:q F4:q Eb4:q | …
  line "Manual"  voice_layer 2  | Eb4:sx D4:sx Eb4:e~ Eb4:sx F4:sx Eb4:sx D4:sx C4:e D4:e~ D4:e C4:e | …
  line "Manual"  voice_layer 3  | C4:sx B3:sx C4:e~ C4:sx B3:sx C4:sx G3:sx A3:e G3:e~ G3:sx G3:sx Ab3:sx Eb3:sx | …
```

(In C minor, B♮ and A♮ are the raised 7th and 6th of the minor scale:
they belong to the key, and the staff does not mark them.)

((This is the opening of BWV 610, in C minor. The whole piece is
`songs/LilyPond/bwv610.song`.)

In the vocabulary a line has a **role** for its track: a voice layer with
its number, a sample source, the dynamics line, or a cue line with its
number. A track may
hold several lines of different roles. More roles, for the decorating
streams of `docs/Concept/concept_idea.md`, are to come.

Two voice layers of one track may hold the same pitch at once (BWV 610
does this seven times between its chorale and inner voices). On one MIDI
channel a note is known only by its pitch, so the two cannot be told
apart, and a note off for one would end both. The player therefore sends
one note: a note on at the first start, no second note on when the other
voice layer strikes the pitch while it sounds (the effect is legato,
with no new gate), and the note off only when the longest of the notes
has finished, ties honoured. A short note against a long note of the
same pitch in another voice layer is a composer's error; the longest
note has priority. 

### Sections

A section is a definition: `section "Name"` and its lines, with `count-in`
if it is the count-in, and `key`, `meter` or `tempo` if it needs its own.
Section names are unique. A section plays only when the song's
`song_composition` names it (below); a section the composition does not
name is read and checked but never plays. A key change happens at a
section boundary.

A section's meter and tempo may change at a bar (meter marks and tempo marks on the lead line); see below.

- **Section length** is the number of bars in its lines. In V1 all lines
  in a section, voice layers included, have the same number of bars, and a track with no line in a
  section rests. That is how the voices rest in the count-in section
  (D-10). *Polymeter* (a line that is a shorter cycle repeated to fill
  the section) is deferred; if it is added, such a line must be marked as a
  cycle, so a line left short by mistake stays an error.
- **The song_composition** is the song's one block that says what plays,
  in what order, like `main` in a C program. Every song has exactly one.
  It may stand anywhere in the file, before or after the sections it
  names. Its first lines give the key, meter and tempo the song starts in;
  all three are required. The tempo is in beats per minute, so the meter
  there only says which beat it counts; each section still writes its own
  meter. Each entry then names a section in quotes:

  ```
  song_composition
    key C major  meter 4/4  tempo 100 beats/min
    "Count-in"
    "A"  repeat 2
    "B"  repeat 2
    "A"  repeat 2
    "Bridge"  key D major  tempo 120 beats/min
    key E major  tempo 140 beats/min
    "A"
    "B"  repeat 0
  song_composition_close
  ```

  - `repeat n` is the total number of times the entry plays: `repeat 2`
    plays it twice. With no `repeat` it plays once. `repeat 0` leaves the
    entry out. The section is still read and checked, but it plays nothing
    and changes nothing for the entries after it. A composition whose entries all have
    `repeat 0`, or that lists no entries, is refused.
  - A section may be named by several entries, so a song takes a form such
    as AABBAA.
  - An entry may also write `key` and `tempo`, which apply to that entry
    only, so one section is reused in another key or at another tempo; the
    entry after it is back to what it was. An entry may not change the
    meter: the meter belongs to the section, because the bars are written
    for it. An entry's `key` and `tempo` are its modifiers: the section is
    composed once, and each entry plays it through its own modifiers. The
    editor writes every edit into the section as composed.
  - **A key override transposes the section while it is read.** The
    section is composed once, in its own key. A song composition entry that
    overrides the key plays the same section moved by the interval from the
    section's key to the override's. The player and the staff move every
    note of a `notes pitched` line by that interval, chromatic notes
    included, and spell it in the new key. A chord is placed by the clef in
    the section's own key and moves with the notes. The move goes to the
    nearest tonic, up or down; a tritone, equally far either way, goes
    down. So a C major section overridden with B major plays a semitone
    lower, and with E major a major third higher. The key signature is the
    override's. `notes midi_note` lines do not move. The song file never
    changes and no copy of the section is made, so an edit of the section
    is heard in every song composition entry that names it.
  - **An override may be major or minor, whatever the section's own
    mode.** When an entry (or a key line above it) overrides a section
    with a key of the other mode, the section is transposed in two steps
    while the song is read: first to the target key's tonic in the
    section's original mode (to the nearest tonic, up or down; a tritone
    goes down), then between major and natural minor at that tonic:
    - **Pitched notes (`notes pitched`):** each note moves to the same
      scale step (1 to 7) in the target key's natural scale. A note that
      already sounds the new scale's step keeps its pitch, in both
      directions: `B♮` in C minor (the raised seventh) is `B` in C major;
      `B♭` in C major (a blue seventh) stays `B♭` in C minor, never `B𝄫`;
      `E♮` in C minor (a Picardy third) is `E` in C major, not `E♯`. Any
      other chromatic note keeps its alteration on its step (`F#4` on
      step 4 in C major becomes `F#4` on step 4 in C minor).
    - **Chord numerals:** each chord of the source scale moves to the
      chord on the same scale step of the target natural scale (pure
      natural minor: `I` ↔ `i`, `ii` ↔ `ii°`, `iii` ↔ `♭III`, `IV` ↔
      `iv`, `V` ↔ `v`, `vi` ↔ `♭VI`, `vii°` ↔ `♭VII`, keeping sevenths
      and extensions on the new quality: `IM7` ↔ `i7`, `ii7` ↔ `iiø7`,
      `V7` ↔ `v7`). Any other chord, colour chords included, keeps its
      kind and its root's distance from the tonic, and is written on its
      degree as the song's `chord_numeral_standard` counts: `V7` in C
      minor (G7) stays `V7` in C major; `bVII` in C major (B♭ major) is
      B♭ major in C minor, written `VII` (`key_dependent`) or `bVII`
      (`major_referential`). Whether a sixth chord should instead take the
      new scale's third is open, Q43 in section 9. The clef places the
      resulting chord in the target key and keeps it in the register it
      moved to (section 4, "Where a chord is placed").
  - To change the key or the tempo for everything that follows, write
    `key` and `tempo` on a line of their own between entries (as `key E
    major  tempo 140 beats/min` above). Every entry below that line takes
    them as the new default, until another such line. The meter cannot be
    changed here either. A key line is an override for each song
    composition entry below it, as if written on the entry, so it
    transposes each section.
  - **The key a song composition entry plays in**, in order:
    - the entry's own override (`"Chorus"  key F major`);
    - `use_section_key_default` on the entry: its section's own key, the
      Section Key, whatever key line stands above it
      (`"Bridge"  use_section_key_default`); an entry writes either this
      or its own `key`, not both;
    - else the key of the last key line between entries above it;
    - else, with no key line above it, its section's own key;
    - else, for the count-in, the key the song composition starts in.

    The starting key of `song_composition` is not an override: it is the key
    the song starts in, and the entries above the first key line play their
    sections' own keys. So in

    ```
    song_composition
      key C major  meter 4/4  tempo 100 beats/min
      "Verse"
      key E minor
      "Chorus"  key F major
      "Interlude"
      "Bridge"  use_section_key_default
    song_composition_close
    ```

    "Verse" plays in its own key, "Chorus" in F major, "Interlude" in E
    minor and "Bridge" in its own key.
  - **The tempo a song composition entry plays at**, in order:
    - the entry's own `tempo` (`"Chorus"  tempo 150 beats/min`);
    - `use_section_tempo_default` on the entry: its section's own tempo
      (`"Bridge"  use_section_tempo_default`); an entry writes either this
      or its own `tempo`, not both;
    - else the current song tempo: the tempo the composition starts in, or
      that of the last `tempo` line above the entry.

    A section's own tempo plays only where an entry asks for it. The
    count-in plays the current song tempo. A section's own key, tempo and
    tempo marks affect that section only; they do not change what the
    composition passes to the entries below.
  - `count-in` stays on the section, and is allowed only on the section of
    the first entry that plays.
  - A section written with `repeat n`, or a section with no lines to
    play it again, is refused; the message says to name the section in the
    composition instead.
- **Repeat signs inside a section.** `|%` opens and `%|` closes a group
  of bars that is played again, as the repeat signs of standard notation
  do: `|% I:w | V %|` plays the two bars twice. A number after the
  opening sign is the total number of times the bars play, counted as
  for `repeat n`: `|%3` is three times. Repeat signs play the bars at
  least twice, so twice is written without a number; `|%2` reads the
  same, and `|%0` and `|%1` are refused. A section's lines should place their repeat signs
  alike, repeating the same bars the same number of times. Where one line
  repeats bars that another writes out, the song still reads and plays as
  written; how the section editor settles such a section is EFS-5.12's.
- **The bar again.** `| % |` is the one-bar repeat sign of standard
  notation: it plays the bar before it again.
  - It stands alone in its bar. Touching a bar line, as `|%` and `%|`,
    it is a repeat sign.
  - After another `%`, it plays the last bar written out.
  - It belongs to its own line; the other lines write their own bars.
  - It is refused in a section's first bar, and in the first bar inside
    or after repeat signs:
    `line "Bass", bar 5: % has no bar before it here. Write the bar out.`
- **Carrying on.** A section may write a `tempo` of its own; it plays
  where an entry asks for it with `use_section_tempo_default`. Every section
  except the count-in writes its own `key`:
  its notes are composed in that key and its numerals name chords in it.
  A section must write its own
  `meter`, the meter of its first bar: it never takes the meter of
  the section played before it, so it can be edited without knowing the
  order of play. A section with no meter is refused.
- A count-in section writes no key: it takes the song's key, the key
  `song_composition` starts in. `count-in` is for the first section played only, one or two
  bars.
- **Tempo counts beats**, as the meter defines them (`Musical Time and
  Clock.md`, sections 2 and 13): `tempo 120 beats/min`. The number may be fractional (`tempo 112.5 beats/min`) and is
  held exactly, with no rounding. No note  value is written. In simple time a
  beat is the lower figure's note; in compound time (6, 9 or 12 on top) it
  is three of them, a dotted note. So `meter 3/8  tempo 30 beats/min` is
  30 eighths a minute, and `meter 6/8  tempo 60 beats/min` is 60 dotted
  quarters a minute: 60 beats/min × 3 eighths/beat = 180 eighths a minute.
  `q/min`, `e/min` and the like are refused, with a message saying what to
  write.
  - **A tempo keeps the beats per minute across meters.** An entry that
    plays the current song tempo plays it in beats per minute whatever its
    section's meter, so the beat feel is the same. With the composition at `tempo 120
    beats/min`, a section with `meter 3/4` still plays 120 beats/min. Each beat is a quarter 
    note in both, so the notes keep their speed and the bar is three beats
    instead of four. In 6/8 the beat is each group of three eighths, 
    falling on the 1 and the 4.
- **Meters** are n/d with d = 1, 2, 4, 8 or 16. `meter C` is common time,
  the sign C, and `meter CC` is cut time, the sign ¢: they play exactly as
  4/4 and 2/2. Compound meters stop at
  12 on top: 15/8, 18/8 and other multiples of 3 above 12 are refused when
  the song is read, with a message, until their beats are decided
  (`Musical Time and Clock.md`, section 2). Other figures above 12 (13/8)
  are simple time.
- **Beat grouping.** A meter such as 7/8 or 5/4 may state how its bar is
  grouped: `meter 7/8  grouping 2+2+3`, `meter 5/4  grouping 3+2`. The
  grouping says how the bar is felt: it is for the eye, as in a count
  that stresses the first pulse of each group (ONE two three FOUR five
  six for 6 pulses grouped 3+3), and for beaming. It plays nothing by
  itself; an accent that plays is written with `>`. The beat stays the lower figure's note (the eighth note in 7/8), so the
  tempo and the counter are unchanged. With no grouping written, the beat
  and the pulse are identical. 
- **Order in the file.** All `track` blocks come before the first
  `section`; a `line` names a track already declared. Settings (`key`,
  `meter`, `tempo`, `count-in`) may stand on the section line or
  on lines after it, in any order.
- **A long line goes on over several text lines.** A text line that starts
  with `|` adds its bars to the `line` directly above it, as bars do in a
  rhythm (section 3). Comment lines may stand between; a setting ends the
  line, so bars after a setting, or before any `line`, are refused with a
  message. The track's name may stand alone, with all its bars below:

  ```
  line "Keys"  | I:h /:h | V:h /:h | vi:h /:h | IV:w |
  # second phrase
               | I:h /:h | V:h /:h | I:w     | /:w  |
  line "Bass"
    | C2:q C2:q C2:q C2:q | G2:q G2:q G2:q G2:q | A2:q A2:q A2:q A2:q | F2:q F2:q F2:q F2:q |
    | C2:q C2:q C2:q C2:q | G2:q G2:q G2:q G2:q | C2:w                | C2:w                |
  ```

  Bars are numbered along the whole line, and a message names the text
  line the bar is on: `line 34: line "Keys": bar 7 is 4/4 and short by a quarter note.`.

### Sample sources and uncoupled lines


What a track plays and when it plays it can be written on two lines of
the same track. Each track can be written coupled or uncoupled.

- **Coupled line.** Each element says what it plays and for how long
  (`I:q`, `C2:h`). This is the line described so far; it stays valid and
  needs no source.
- **Uncoupled lines.** A line marked `sample_source` holds chords or
  notes with no lengths. A plain line beneath it is the rhythm: each
  element writes `?`, the sample function, and its length (`?:q`).

```
line "Keys"  sample_source  | I           | IV IV V         |
line "Keys"                 | ?:h ?:q ?:q | ?:q ?:q ?:q ?:q |
```

- **The source shares each bar evenly.** In 4/4, `I` fills the first bar,
  and `IV IV V` each last a third of the second bar, 1⅓ quarter notes.
  Four chords in a 4/4 bar last a quarter note each; two chords in a 3/4
  bar last a dotted quarter note each.
- **The rhythm is the gate.** Every rhythm element sounds. When it
  starts, it plays what the source holds at that moment, with a new
  gate. In the example the four quarter notes of the second bar play IV,
  IV, IV, V.
- **Each element reads the source at its own place.** `| ?:q ?:q ?:q ?:q |`
  over `| D2 A2 F2 D2 |` plays D2, A2, F2, D2. `/` is not used on a
  rhythm line.
- **Track and hold.** If the source changes while an element is still
  sounding, the element changes to the new chord or note legato: the new
  notes are sent before the old ones are released, with no new gate and
  so no new envelope. With the rhythm `| ?:h ?:h |` over `| IV IV V |`, the
  half note on beat 3 starts on the second IV and moves to V two thirds
  of the way through beat 3. The resolving chord is heard. A chord is
  never skipped while the track is sounding, because losing a resolving
  chord would change how the progression is heard.
- **During a rest the gate is closed.** A change of the source that falls
  wholly inside a rest is not heard.
- **Legato depends on the receiver.** A mono receiver set to legato keeps
  its gate high. A poly receiver gives each new note its own voice and
  envelope, so a change between chords with no notes in common is heard
  with new attacks. That is the device's behaviour.
- **Marked, not guessed.** A line is a source only when it says
  `sample_source`. On any other line a note or chord without a length is
  still an error, so that typing mistake is still caught.
- **Taking the lead's source.** Every uncoupled line has its own
  `sample_source` line. Instead of holding chords or notes, that line may
  say `from_lead`: the whole line then takes the lead line's sample source.
  From a chord it takes the chord's root, placed by the line's clef as a
  chord's lowest note is (section 4); from a note, that note.
  In a section where the lead line has no `sample_source` line, the song
  does not load, and the message names the section and says to give the
  line a source of its own. Not built yet.

  ```
  line "Bass"  sample_source  from_lead
  line "Bass"                 | ?:q ?:q ?:h | ?:h. ?:q |
  ```

- **One play head at first.** The source and the rhythm move together,
  bar for bar, at the track's tempo, so "what the source holds at that
  moment" is the same bar and beat of the source. A source line later
  gets its own play head and may run at its own tempo, keeping the
  track's time signature.

In modular terms the rhythm is the gate and the source is the voltage
being tracked: a track and hold, whose input is the sample source.

### Dynamics, in rhythm notation

*Loudness and Dynamics*

Loudness over a phrase is written on a line of its own, marked
`dynamics`. It is separate from the marks on single notes (section 3,
"Rhythm notation", under "Marks"), which still change only the note they
are written after: the backbeat `| q q> q q> |` is unchanged.

```
line "Keys"            | I:w | IV:w | V:w | I:w  |
line "Keys"  dynamics  | p:w | <:w  | f:w | mf:w |
```

This reads: quiet, grow through the second bar, loud at the third,
normal from the fourth.

Inside one bar, the levels on either side of a crescendo or diminuendo
need no lengths: `| pp < ff |` is `pp` on the first beat, a crescendo
through the bar, and `ff` on the last beat. The notes of the bar run the
whole way from `pp` to `ff`, and `ff` holds after it. Lengths still work: `| pp:q <:h ff:q |` is a quarter at `pp`, a crescendo
through a half note, and `ff` on the last beat.

| Mark | Meaning |
|---|---|
| `pp` | pianissimo |
| `p` | piano |
| `mp` | mezzo-piano, between `p` and `mf` |
| `mf` | mezzo-forte, moderately loud; it plays at the track's normal velocity: 64, or the track's `velocity mezzo_forte` if the studio gives one |
| `f` | forte |
| `ff` | fortissimo |
| `<` | crescendo, growing through its element's length |
| `>` | diminuendo, falling through its element's length |

- **Written like the cue line.** Each mark is an element with a length,
  and `r` is a stretch with no change. A crescendo over the second half of
  a bar is `| r:h <:h |`.
- **A `<` or `>` with no length fills what is left of the bar.** The
  other elements keep their lengths; if two ramps have no length they share
  what is left equally. If the other elements already fill the bar, the
  ramp has no time and the song is refused.
- **A level with no length beside a `<` or `>` is a point.** It marks
  where the ramp starts (the level before it) or ends (the level after it).
  The level that ends the bar takes the last beat, so the notes of the bar
  cover the whole range and the last one sounds at that level. Any other
  point takes one tick, the shortest length a score can have. The ramp gives
  up the time a point takes. A level beside a ramp that writes its own
  length takes the length written; a level anywhere else writes its
  length.
- **A level holds until the next mark,** as in print. There is no "back
  to normal" sign: the normal level is written, `mf`.
- **A song with no dynamics line plays at `mf` throughout.**
- **The levels are relative to `mf`, and `pp` to `ff` span the range.**
  `pp` and `p` lie below the track's normal velocity and `f` and `ff`
  above it. `pp` and `ff` always reach the ends of the track's velocity
  range (6 and 121 unless the studio's `velocity` line gives `minimum` and
  `maximum`), and `p`, `mp` and `f` shift when the studio gives the track
  another `velocity mezzo_forte` or another range (section 6).
- **Each sounding element takes its loudness from the dynamics line** at
  the moment it starts, as a rhythm takes its chord from a sample
  source. Inside a crescendo or diminuendo the level moves in a straight
  line in time, from the level before it to the level written after it
  (decisions in section 8, "Decided for the marks and the dynamics line").
  That level is the *velocity in force* at the element. Where no dynamics
  line is in force, which includes the notes before a dynamics line's
  first level, it is the normal velocity. A mark on the note is measured
  from it (section 6).
- **`<` and `>` have two homes.** On a dynamics line they are the crescendo and the diminuendo.
  After a note in a note line they are the marks for a single note.
- **One play head at first.** The dynamics line moves with the track.
  Like a sample source, it can later have its own play head and tempo,
  for example a crescendo cycle of a different length to the harmony
  beneath it.

### Cues, in rhythm notation

A cue is a MIDI message, or a stream of messages, sent at a point in a
section. Each cue is defined once for the song, by name, under
`cue_definitions`. It is then *placed* on a cue line of a voice track, in
rhythm notation, where an element that would carry a note carries the
cue's name. `Cue_Spec.md` is the full specification; this section gives
the syntax and the loader's rules.

```
cue_definitions
  cue "start"     start                                symbol "fad-play"
  cue "stop"      stop                                 symbol "fad-stop"
  cue "continue"  continue                             symbol "fad-forward"
  cue "program"   program 14                           symbol "fad-preset-a"
  cue "LPF"       cc 74                                symbol "fad-filter-lowpass"
  cue "LPF open"  cc 74 value 100                      symbol "fad-filter-lowpass"
  cue "ArpType"   cc 49                                symbol "fad-arpupdown"
  cue "ArpDiv"    cc 50 value 82   delay_cue 20 ms     symbol "fad-arpplayorder"  hint "Arp division"

cue_notes "ArpDiv"
  The Korg Volca FM arpeggiator division is controlled via MIDI CC 50,
  the 0–127 range divided into 11 rhythmic subdivisions:

  Division    Decimal CC Range
  1/12        0 – 11
  1/8         12 – 23
  ...
cue_notes_close

section "Verse"
  key C major  meter 4/4
  line "VolcaFM"               | C4:q E4:q G4:q E4:q |
  line "VolcaFM"  cue_line     | "ArpType" 40:q r:q "ArpType" 0:q r:q |
  line "VolcaFM"  cue_line 2   | "ArpDiv"(delay_cue:20ms) 82:q r:h. |
```

On beat 1, cue line 1 sends CC 49 value 40 and cue line 2 sends CC 50
value 82, both on the Volca FM's channel. The CC 50 message is sent
20 ms after beat 1.

**Cue definitions**

- `cue_definitions` is written once, before the sections (before or
  between the track blocks). A second block is refused.
- **A cue is used only through its definition.** A line names the cue; a
  message written directly on a line (`"cc 74" 64:q`) is refused.
- **Four fixed names:** `start`, `stop`, `continue` and `program`. Each
  is defined under its own name with its own message: `start`, `stop` and
  `continue` send MIDI Start (FA), Stop (FC) and Continue (FB); `program`
  sends a Program Change on the track's channel. A fixed name cannot be
  renamed or deleted, and `cue "start"  stop` is refused.
- **Every other definition is a named `cc` cue,** sending a Control
  Change on the track's channel. Its name is in quotes, not empty, and
  unique in the song. It may not be one of the four fixed names or `cc`,
  and it may not read as a message: a message word (`start`, `stop`,
  `continue`, `program`, `cc`) followed only by numbers or `value`.
  `"start pad"` is a name; `"cc 74"` is not. A named program cue
  (`cue "Organ"  program 3`) is refused: a program change uses `"program"`.
- **Default value:** a `cc` definition may give a controller value
  (`value 100`); `program` may give a program number (`program 14`). A
  definition that gives no value requires every use to write one.
- **Default delay:** every definition has a default `delay_cue` in ms:
  0 ms unless the definition writes one (`delay_cue 20 ms`).
- **Symbol:** every definition names its cue symbol by its fontaudio
  glyph name (`symbol "fad-play"`), as listed in
  `assets/fonts/fontaudio/fontaudio.json`. A definition without a symbol
  is refused.
- Numbers are whole numbers. A controller value or program number is 0 to
  127; a value out of range is refused with a message naming the value
  and its range. There are no note cues: notes are played by voice tracks.
- **Hint:** a definition may end with a short hint in quotes, at most 20
  characters (`hint "Arp division"`). A longer hint is refused.
- **Notes:** a definition may have notes, any text over as many lines as
  needed, in a `cue_notes "<name>"` block that ends with
  `cue_notes_close`. The blocks come after `cue_definitions`, at most one
  per cue, and each names a defined cue. The block's lines are kept as
  written, less their common indent; nothing inside is read as notation,
  so `#`, `|` and `---` there are text, not a comment or a barline. A
  block with no `cue_notes_close` is refused.

**Cue lines**

- **A cue line is a line type of a voice track,** as the dynamics line
  is. It names its track and its number after `cue_line`; `cue_line` with
  no number is line 1. A track has no cue lines in a section until one is
  written, and may have several.
- Each cue line is a rhythm of its own: rests and cues, one at a time,
  filling each bar. Counting and repeats are the rhythm's, so no bar
  numbers are written. A cue inside repeat signs is sent on each pass,
  unless it is marked `"1st repeat only"`.
- **Every cue line of a track goes to that track's port and channel** in
  the studio (section 6). There is no port or channel per line.
  `start`, `stop` and `continue` carry no channel; they reach every
  device listening on the track's port.
- **The track's studio `delay_trigger` applies to its cue lines,** as to
  its notes. A cue's `delay_cue` adds to it.
- **Cues at one instant** on one track's cue lines are sent top line
  first, so the order of the cue lines sets the order of the messages
  (for example, a Bank Select before the Program Change it applies to).

**An element on a cue line** is the cue's name in quotes, then
optionally its options in parentheses, then optionally a value or a
function, then a colon and a length (`"LPF open":q`, `"LPF" 30:q`,
`"ArpDiv"(delay_cue:20ms) 82:q`). A rest is `r` with its length. A cue is
sent at the start of its element, plus its delay.

- **Options** follow the name directly and share one pair of parentheses
  when both are written: `"LPF"("1st repeat only", delay_cue:20ms) 30:q`.
  - `delay_cue:<n>ms` overrides the definition's default delay for this
    use. Like `delay_trigger`, it is clock time in ms, not ticks.
  - `"1st repeat only"` sends the cue on the first pass through a repeat
    only; a later pass holds a rest there. It is written only in a bar
    inside repeat signs (`|% … %|`); elsewhere it is refused. When the
    section plays again, the repeat starts over and the cue is sent again
    on its first pass.
- **A value** at the use overrides the definition's default: `"program" 3:q`
  sends Program Change 3 whatever the definition gives. `start`, `stop`
  and `continue` take no value.
- **A function** takes the place of the value on a `cc` cue only: `<` and
  `>` (a ramp with `start`, `end` and `step`), and `<Rhythm` and
  `>Rhythm` (a ramp with one value on each note of a named line, with
  `start`, `end` and `line`). It runs from its element to the same cue's
  `_stop` element (`"LPF" <_stop:q`), across elements and bars, in the
  same section; a function with no `_stop` in its section is refused.
  After the `_stop` the last value sent holds.

  ```
  line "SQ-1"  cue_line  | "LPF" <(start:20, end:100, step:q):w | r:w | "LPF" <_stop:q r:h. |
  ```

- Notes, chords, dynamics marks, `/` and `?` on a cue line are refused.
  `Cue_Spec.md`, section 9, lists every refusal.

### Meter and tempo changes inside a section

**Meter marks on the lead line**

- A meter change inside a section is written on the lead track's line, in
  the bar where it starts, as a tempo mark is. There is no meter track.
- A bar starts with `meter 5/4` before its first element, taking the same
  meter words as a section's `meter` (`meter C`, `meter 4/4 3/4`), but no
  beat grouping: `| meter 5/4 I:w I:q |`. A grouping on a mark is an
  error. With a tempo mark in the same bar, the meter
  mark comes first: `| meter 3/4 tempo 90 beats/min I:h. |`.
- The meter applies from the start of that bar and holds until the next
  meter mark or the end of the section. The section's first bar has the
  section's `meter`; a mark there is an error.
- Inside repeat signs, a mark holds to the repeat's last bar at most: the
  bars after the repeat have the meter in force before the repeat, unless
  they carry a mark of their own.
- **Meter patterns.** A section's `meter`, or a meter mark, may name
  several meters: the bars take them in turn, the first meter in the first
  bar, the second in the next, and so on, starting again after the last.
  `meter 4/4 3/4` in a section makes its bars 4/4, 3/4, 4/4, 3/4, …;
  `| I:w | meter 4/4 3/4 V:w | IV:h. | I:w |` makes bars 2 to 4 4/4, 3/4,
  4/4. A pattern is written in figures, not C or CC, and holds as a single
  meter does: to the next meter mark or the end of the section, and inside
  repeat signs to the repeat's last bar at most. The time signatures of a
  pattern are drawn once, side by side, where it starts.
- A section's meters may be any meters: 4/4 with a bar of 7/8, 3/4 with a
  bar of 6/8. The tempo counts the beat of the section's `meter`, so that
  beat keeps its length in every bar: at ♩ = 120 a bar of 7/8 lasts 3.5
  quarter notes.
- A bar holds at most one meter mark. Only the first voice layer of the
  lead track takes meter marks; a mark on any other line or layer is an
  error, and so is a mark in a section that has no lead line.
- Every line of the section fills each bar exactly as the bar's meter
  requires. A bar has one meter, and every line of the section agrees on
  it.

  Example: a section of four bars in 3/4 whose second and fourth bars are
  5/4:

      line "Keys"  | I:h. | meter 5/4 IV:w IV:q | meter 3/4 V:h. | meter 5/4 I:w I:q |

  This Bass line is refused:

      line "Bass"  | C2:h. | F2:w | G2:h. | C2:w C2:q |

  Bar 2 is 5/4 and holds a whole note, so the line is short by a quarter
  note. The same holds for every other line of the section: the dynamics
  line, a sample source and any further voice layer.

**Tempo marks on the lead line**

- A tempo change inside a section is written on the lead track's line, in the
  bar where it starts. There is no tempo track.
- A bar starts with `tempo 130 beats/min` before its first element:
  `| tempo 130 beats/min I:q /:q /:q /:q |`. The unit is written, as for a section's
  `tempo`.
- The tempo applies from the start of that bar and holds until the next mark.
- When a section repeats, the tempo its entry plays it at applies again from
  its first bar. The first mark of the section then takes effect when its
  bar is reached, as on the first play.
- A section's marks affect that section only: the next entry plays at the
  composition's tempo, not at the tempo in force at the end of the section.
- A bar holds at most one tempo mark.
- Only the first voice layer of the lead track takes marks. A mark on any other
  line or layer is an error, and so is a mark in a section that has no lead line.
- The beat is the beat of the section's `meter`, as for `tempo`, in every
  bar of the section, whatever meter marks it has.
- A tempo mark is the metronome mark of standard notation: the beat's
  note = the tempo (♩ = 130, or ♩. = 90 in 6/8).

**Marks in a repeated group of bars**

- A group between repeat signs is written out in full, so a mark inside it
  applies on every play of the group.
- `|%2 tempo 90 beats/min I:w | IV:w %|` plays both bars at 90 beats/min, twice.

**Tempo ramp**

- `| tempo 110 ramp_to 130 beats/min 2_bars I:q /:q /:q /:q |` starts at 110 beats/min
  and moves in a straight line to 130 beats/min over two bars, then holds 130.
  The unit is written once, after the second number, and applies to both.
- The tempo changes smoothly, without jumps. A ramp is played as a series of very
  small steps, one for each MIDI clock pulse (`Musical Time and Clock.md`,
  section 8).
- A ramp must finish inside the section. `2_bars` on bar 8 of a section of eight
  bars is an error, because it needs bar 9. The message names the bar and says
  how many bars are left.
- A mark in a bar that a ramp covers is an error.
- A ramp is the `accel.` of standard notation, or `rit.` when it slows,
  from its starting tempo to the tempo it reaches.


### What the song does not say

Chord symbols read the chords carried by the lead track (the harmony
track), at the element where each chord starts. A bass line is free: it
plays the roots in the example, but nothing requires it.

**Not in the song at all:** engraving choices, such as rests left out
to reduce clutter, stem directions and where a voice layer crosses to the
other staff of a grand staff. The renderer decides them.

## 6. The studio configuration (`.studio`)

The configuration is the realisation of a song in one studio: which ports
exist, and what each track of the song is sent to. It is written once and
used for any song whose track names it covers.

```
studio "Jim's studio"

port "Clock"
port "Harmony"
port "Bass"
port "Beat pulse"
port "To SQ-1"

track "Clock"
  port "Clock"

track "Beat"
  port "Beat pulse"  channel 15
  velocity mezzo_forte 64  accent 127  maximum 127

track "Keys"
  port "Harmony"  channel 1
  velocity mezzo_forte 90  accent 105  marcato 120

track "Bass"
  port "Bass"  channel 2
  octave_offset -1 octaves
  velocity mezzo_forte 100  accent 115
  retrigger_gap 2 ms
  delay_trigger 20 ms

track "SQ-1"
  port "To SQ-1"  channel 1
```

- **Ports** are declared first, one `port "Name"` line each, before the
  first `track` block; inside a block `port` chooses
  which declared port the block uses. Ports are the program's named MIDI
  output ports (EFS-3.1). Exactly
  one is the clock output (EFS-2.5): the port of the `clock_and_transport`
  track. Connecting ports to devices is not here: that is the studio's job
  (a MIDI router, `aconnect`).
- **A track block** is matched to the song's track of the same name. It
  gives the port and, except for the clock track, the channel (1 to 16).
  Every track of the song that sends MIDI must have one, or the song does
  not load, with a message naming the track and the file. A voice track's
  cue lines use the track's block: their cues go to its port and channel.
  The studio holds nothing else for cues. A voice
  track's block may give a `velocity` line: the track's velocity range,
  its `mezzo_forte` velocity and a velocity for each mark its lines use
  (see `velocity` below). A block for a
  track the song lacks is ignored, so one configuration serves many songs.
- **`octave_offset`** shifts every note sent, in octaves, to where this
  device places the pitch (the manufacturers disagree where C0 is, and an
  oscillator may sit in a different register). Omitted, it is 0 octaves, a
  harmless default: the note is sent as written.
- **`velocity`** gives the track's velocity range, `minimum` and
  `maximum`: the softest and the loudest velocity any level or mark
  sends. Omitted, they are 6 and 121 (see "How loud each level is"
  below). The minimum is at least 1, because velocity 0 is a note off in
  MIDI, and the maximum is at most 127. The line also gives `mezzo_forte`,
  the velocity for a note at the mezzo-forte level, and, if wanted, a
  velocity for each mark: `accent` for `>`, `marcato` for `>>`, `softer`
  for `<` and `still_softer` for `<<`. The words may come in any order,
  but written softest to loudest the line reads as the track's scale:
  `velocity minimum 20  still_softer 30  softer 50  mezzo_forte 90  accent 105  marcato 115  maximum 121`.
  `mezzo_forte` is 64 when not written, the word for `>>` is `marcato`,
  and `strong` is refused with a message saying to write `marcato`;
  `normal`, the old word for `mezzo_forte`, is refused the same way. A
  studio block need not give a velocity for any mark: without one, the
  mark is relative (see below).
  - `mezzo_forte` is the track's reference level, the velocity of `mf`.
    When it is not written it is 64, the value the MIDI 1.0 specification
    gives for a mezzo-forte note.
  - The marks `<<`, `<`, `>` and `>>` are relative to the velocity in
    force at the note. A velocity the block gives for a mark (`accent`,
    `marcato`, `softer`, `still_softer`) is absolute, and is used only
    where no dynamics line is in force or the level in force is `mf`.
    Under any other level, and part way through a crescendo or
    diminuendo, the mark stays relative.
  - The levels `p`, `mp` and `f` of a dynamics line are relative to the
    normal level, and shift with it; `pp` and `ff` are the ends of the
    track's range.
  - **How loud each level is.** `pp` to `ff` span the track's velocity
    range: `pp` is the minimum and `ff` the maximum, whatever the normal
    velocity. Omitted, the range is 6 to 121: the whole range of MIDI
    velocities, 1 to 127, less a safety gap of about 5% at each end. The
    gap keeps a level off 1, where a device may not sound, and off 127,
    where it may clip. `mf` is the normal velocity itself. The other levels
    move from it a share of the way toward the minimum or the maximum,
    rounded to the nearest whole velocity; a value exactly half way
    between two velocities rounds up.

    | Level on a dynamics line | Share of the way from the normal velocity |
    |---|---|
    | `ff` | all the way up to the maximum |
    | `f` | half way up to the maximum |
    | `mp` | a quarter of the way down to the minimum |
    | `p` | half way down to the minimum |
    | `pp` | all the way down to the minimum |

    The levels for three normal velocities in the range 6 to 121:

    | Normal velocity | `pp` | `p` | `mp` | `mf` | `f` | `ff` |
    |---|---|---|---|---|---|---|
    | 64 | 6 | 35 | 50 | 64 | 93 | 121 |
    | 90 | 6 | 48 | 69 | 90 | 106 | 121 |
    | 100 | 6 | 53 | 77 | 100 | 111 | 121 |

    Worked for a normal velocity of 100 in the range 6 to 121: the room
    above is 121 − 100 = 21, so `f` is 100 + 1/2 × 21 = 110.5, which rounds to 111, and `ff` is 121; the
    room below is 100 − 6 = 94, so `p` is 100 − 1/2 × 94 = 53, `mp` is
    100 − 1/4 × 94 = 76.5, which rounds to 77, and `pp` is 6. All of these are
    MIDI velocities.
  - **How loud each mark on a note is.** A relative mark moves the
    velocity in force at the note a share of the way toward the track's
    maximum (louder) or minimum (softer), rounded as the levels are. The
    velocity in force is the level the dynamics line has reached at that
    note, part way through a crescendo or diminuendo included, or the
    normal velocity where no dynamics line is in force.

    | Mark on a single note | Share of the way from the velocity in force at that note |
    |---|---|
    | `>>` | all the way up to the maximum |
    | `>` | half way up to the maximum |
    | `<` | half way down to the minimum |
    | `<<` | three quarters of the way down to the minimum |

    Worked for a velocity in force of 88 in the range 6 to 121: the room
    above is 121 − 88 = 33, so `>` is 88 + 1/2 × 33 = 104.5, which rounds
    to 105, and `>>` is 121; the room below is 88 − 6 = 82, so `<` is
    88 − 1/2 × 82 = 47 and `<<` is 88 − 3/4 × 82 = 26.5, which rounds to 27.
  - **What the loader refuses.** The studio file is refused, with a
    message saying what to change, when the minimum is below 1 or the
    maximum above 127, or when the velocities on a `velocity` line are out
    of order. From softest to loudest the order is `minimum`,
    `still_softer`, `softer`, `mezzo_forte`, `accent`, `marcato`,
    `maximum`; two may be equal, except that the minimum must lie below the
    maximum. When `mezzo_forte` is not written and its 64 lies outside the
    range, the message says to write a `mezzo_forte` inside the range.
    Example:
    `Track "Beat": accent 127 is above maximum 121. Lower accent or raise maximum.`
  - **No loudness curve is applied.** The song and the player send
    velocities, and the studio configuration says nothing about how a
    device turns a velocity into loudness. That is the receiving
    device's business.
- **Device timing**, optional and omitted when not needed: `retrigger_gap`
  (a stopgap that raises the 5 ms lead of a note off before the next note
  on above its floor; Q11). It is a duration in ms, sent as clock time
  where the MIDI is sent, not in ticks: a device's response time does not
  change with tempo (A-7). Omitted, it is 0 ms, a harmless default: no
  change to the timing. More such device settings are expected as they are found.
  `delay_trigger n ms` sends every event of a voice track (notes on and
  off, and the cues of its cue lines) n ms later than its instant, so the
  track lines up with a device
  on a slower path. For example, a synthesiser played straight into a
  mixer and a drum played through a computer whose audio return adds
  20 ms: give the synthesiser's track `delay_trigger 20 ms` and the two
  sounds arrive together. Like `retrigger_gap` it is clock time in ms, not
  ticks. It moves only the sending: the score positions, the counter, the
  display and the Timing Clock are unchanged. A cue's `delay_cue` adds to
  it (section 5, "Cues, in rhythm notation"). It does not apply to the
  clock and transport track; the player says so when that track has it.
- **No destinations.** A `destination` block is refused: cues go to their
  voice track's port and channel.
- Staccato sounds for half the written duration, fixed in V1; it can move
  into the configuration if listening shows a device needs another value.

## 7. The libraries (`.library`), and apply

The libraries hold what the editor applies, in plain text in the same
notation (EFS-6.5). There are two files, one for rhythms and one for
progressions. Each entry has a `group`, so the editor can offer a tree and
a file stays one list.

```
rhythm "Charleston"
  group "Swing"
  meter 4/4
  | q. e hr |

rhythm "Backbeat"
  group "Rock"
  meter 4/4
  | q q> q q> |

progression "12-bar blues"
  group "Blues" "Full form"
  mode major
  meter 4/4
  | I7 | I7 | I7 | I7 | IV7 | IV7 | I7 | I7 | V7 | IV7 | I7 | V7 |

progression "ii-V"
  group "Jazz" "Cadence"
  mode major
  meter 4/4
  | ii7 V7 |
```

- **Rhythms** are grouped first by meter (it is the entry's `meter`, so it
  is not written again), then by `group`, a genre or family: *Pulses*,
  *Swing*, *Rock*, *Latin*, and a compound-meter family for 6/8. The
  starter set is the one in EFS-7.2; the musician adds groups.
- **Progressions** have two `group` names: an idiom, then a kind. The
  starter set (EFS-7.1) is grouped as *Blues* (full form: 12-bar blues,
  quick-change, jazz blues, minor blues, 8-bar blues), *Jazz* (cadence:
  ii–V–I major and minor; turnaround: I–vi–ii–V), *Pop and rock* (loop:
  I–V–vi–IV). Classical material, such as the harmonic transitions Jim
  will take from composers like Fernando Sor, is added later as its own
  group.
- **A progression** is its chords bar by bar, in Roman numerals following
  the naming of EFS-1.5a (`I7`, `IM7`, `ii7`, `vii°`, `bVII7`, `V7b9`). It
  has no key, and it carries no rhythm or timing, only the sequence: the
  chords in each bar, over one or more bars. The chords of a bar share
  the bar evenly.
- **A rhythm** is as in section 3, with its marks.

**Apply** takes a progression, a rhythm, a bar range and a track, and
returns the track's line for those bars. Its rules are conveniences, and
everything it writes can be changed by hand.

Apply writes a coupled line: each element carries its chord (`IV:e`),
as before there were sample sources. A coupled line holds its chords
itself and is never sampled from a source. Only an element written with
the sample function (`?:e`) looks at the track's `sample_source` line, and
such uncoupled lines are written by hand, with nothing for apply to
place.

The rules:

1. The bar's first chord goes on the bar's first sounding element, and the
   later elements carry it on. For `| qr h q |` and the chord `ii7` the
   chord goes on the half note. The rhythm's marks are copied onto the
   elements.
2. Each later sounding element takes the chord in effect when it
   starts, the bar's chords sharing the bar evenly (*decided, Jim,
   11 Nov 2026*). A tie keeps the chord of the element it continues.
3. A bass line starts with the root of the chord in effect at each
   element, placed by the line's clef as a chord's lowest note is (section
   4, "Where a chord is placed"). It may then be changed to any note, including the root in
   another octave.
4. A bar with more chords than sounding elements is reported, naming the
   bar and the chords. The extra chords are left off for the musician to
   place.
5. A harmony line can be written with each chord's root left out (the
   notes in brackets, section 4), for a studio where the bass plays the
   root.
6. The song keeps the result and no link to the library entries.

*Example.* The progression `ii-V` and the rhythm `Rest, half, quarter` in
C major give `| r:q ii7:h V7:q |` for the harmony track and
`| r:q D2:h G2:q |` for the bass. The same progression under `q q q q` gives
`| ii7:q /:q V7:q /:q |`. How the editor snaps to a grid, and what it asks when rule 4
applies, are decided with the editor.

## 8. Build order, tests and where the code lives

The player comes first: a working player is how these ideas are tried.
Each test has an example under `examples/<what>_test/` and its
`explainer.md`.

1. `rhythm_notation_test`: loads the starter rhythms, prints each element
   in the musician's terms (for example "bar 1 beat 2: a half note"), checks the
   error messages, then plays a chosen rhythm through the beat-pulse port
   at a chosen tempo, for Jim to hear on the FH-2.
2. `song_notation_test` (built): loads `songs/Demo.song` and
   `songs/Demo.studio`, prints the song in the musician's terms, checks
   that the studio covers every track and cue destination the song uses,
   and checks the messages for nine kinds of mistake.
3. `song_play_test` (built): loads `Demo.song` and `Demo.studio` and plays them:
   count-in, beat pulse, harmony, bass and the SQ-1 Start cue. The player
   turns a song and a studio into note tracks and cue tracks
   (`player::song_plan`, with the chords voiced by `player::voicing`); it is
   the first time Jim hears a composed song. Accents are tried here;
   staccato and legato need the retrigger gap (Q11) and are tried after it.
4. `apply_test`: from the terminal, choose progressions and rhythms and
   bar ranges and repeats, apply them to a song structure, write the
   song, and hand it to `song_play_test`'s player. This is the test Jim
   described: select, apply, hear.
5. `retrigger_gap_test`, the spike of Q11, can run at any time.
6. The editor, with its text pane, once these work from text.



**Decided for the marks and the dynamics line** (*Jim, 11 Nov 2026*). These
fill what the sections above leave unsaid. The words are musical:
**crescendo** is `<` on a dynamics line and **diminuendo** is `>`.

- **Straight line.** A crescendo or diminuendo moves the level in a
  straight line in time over its written length, from the level before
  it to the level written after it. A sounding element takes the level at
  the moment it starts, rounded to the nearest whole velocity. Example:
  halfway through a crescendo from `p` (35) to `f` (93) at a normal
  velocity of 64, the level is 64.
- **The author writes the target.** A crescendo or diminuendo ends where
  the next level mark begins (`pp`, `p`, `mp`, `mf`, `f`, `ff`), which may be
  bars later (a crescendo over two bars is `<:w` for two bars, then the
  target level). A crescendo or diminuendo with no level written after
  it, or followed directly by another crescendo or diminuendo, is refused
  with a message that says to write the target level.
- **No level before it.** A crescendo or diminuendo at the start of a
  line starts from `mf`, the normal velocity.
- **A mark on a note inside a crescendo or diminuendo** (`>`, `>>`, `<`,
  `<<`) is measured from the level the line has reached at that note,
  even when the studio gives the mark a velocity.
- **A studio mark velocity is absolute only at `mf`.** A studio
  `accent`, `marcato`, `softer` or `still_softer` velocity is used where
  no dynamics line is in force or the level in force is `mf`. Under any
  other level the mark is measured from that level, as if the studio gave
  no velocity for it.

**To confirm before the item is built:**

- The code names for the accent levels of `<` and `<<`: `Softer` and
  `StillSofter`, matching the studio words `softer` and `still_softer`.
- Whether `?:euclid(3,8)` may carry marks like any other element:
  proposed yes.

**To check against the Co-work decisions** (choices Claude made when it
built `sample_source`; neither is stated above): a `sample_source` line
may not hold a rest, and a source pairs with the rhythm line of its own
voice layer (`voice_layer 2 sample_source` with the layer 2 rhythm line).

**Built:**

- The `trp` and `fit` groups (`crates/song_text/src/rhythm_bar.rs`).
- A tie with no note after it, at the end of a rhythm pattern or of a
  song line, is refused (`crates/vocabulary/src/rhythm_pattern.rs`). This
  was already so before 11 Nov 2026.
- `sample_source` lines, rhythm-only elements (`?:q`; `:q` until Revision 33) and track and hold,
  at the track's tempo with one play head (11 Nov 2026;
  `crates/song_text/src/rhythm_bar.rs`, `crates/vocabulary/src/song.rs`,
  `crates/player/src/sample_source.rs`; tested by
  `crates/song_text/tests/sample_source_plan.rs`, and `songs/Sample_source.song`
  to hear). When the source changes inside a sounding element, the new
  notes start before the old ones end, with no new gate (a legato note
  off, `crates/player/src/schedule.rs`); a pitch both chords play is held
  through, not struck again. One note for the same pitch in two voice
  layers still uses none of this. The `_` legato mark uses it from
  14 Nov 2026 (below). The LilyPond
  export refuses a song with a sample source.
- The `_` legato mark (14 Nov 2026; `crates/player/src/note_track.rs`,
  `crates/player/src/song_plan.rs`; tested by
  `crates/song_text/tests/legato_mark_plan.rs`). A note marked `_` whose
  next note on the same track starts where it ends is released after that
  next note starts, at the same instant, with no gap (the legato note off
  of the sample source follow). A marked note with no note starting where
  it ends (a rest follows, or staccato cut it short) ends as written. A
  marked note followed by a note of the same pitch becomes one longer
  note, because a note off for that pitch right after the second note on
  would end the second note. Until 14 Nov 2026 the mark was read and
  drawn but not sent.
- Fractional tempos (11 Nov 2026): `tempo 112.5 beats/min`, up to three
  decimals, held exactly as whole milli-beats; a tempo that does not make
  a whole number of milli-quarters per minute is refused
  (`crates/vocabulary/src/tempo.rs`, `crates/song_text/src/song_file.rs`).
- `marcato` in place of `strong`, and `velocity mezzo_forte` 64 when not
  written (11 Nov 2026; `crates/song_text/src/studio_file.rs`,
  `crates/player/src/studio_configuration.rs`).

- Relative velocities and the marks `<` and `<<` (11 Nov 2026): a mark
  on a note moves the level in force 3/8 or 3/4 of the way toward 127 or
  1, rounded to the nearest whole velocity; studio `accent` and
  `marcato` are absolute overrides; `<` and `<<` are drawn as `<` and
  `<<` at the note (`crates/vocabulary/src/midi_values.rs`,
  `crates/player/src/studio_configuration.rs`,
  `crates/song_text/src/rhythm_bar.rs`). The velocity range, shares and
  studio mark velocities of section 6 replace these rules, and are built.


**Where the code lives.** The vocabulary crate holds the musical types
(`RhythmPattern`, `VoiceLine`, `Song` and their parts). The studio
configuration is not music, and A-1 keeps devices out of the vocabulary,
so its type (`StudioConfiguration`) lives in the `player` crate, which
configures ports for a song (*decided*, Q18), together with the check of
what a song needs against what a studio gives. The workspace crate
`song_text` holds the parser (and, later, the writer) for all four kinds of
file, by hand, with no new external crate (A-3); it depends on `player`
only to build a `StudioConfiguration` from a `.studio` file. Apply is authoring logic, not the player's, and
where it lives is settled when it is built.

## 9. Open questions

Every open question in this document is here, labelled OPEN_QUESTION.
When a question is decided,
its block is replaced by the decision, written into sections 1 to 8.

Each block gives the question, its context, why it matters, the options
(with a recommendation, which is not used until Jim confirms it),
and where and when it was raised.

On 11 Nov 2026 Jim answered Q4, Q13 to Q17, Q20, Q21, Q23 to Q27 and
Q29 to Q33. Those decisions are now in sections 1 to 8, marked
"11 Nov 2026".

**OPEN_QUESTION Q19:** How does a song drive a queued device such as the
Korg SQ-1? *Required, not yet designed.*
- Context: a cue that only starts it (`| "Start SQ-1":w | r:w |`) is not
  enough. The device is clocked, so the song must make explicit the
  Timing Clock it sends to that device in relation to the device's
  documented step resolution (the SQ-1 has six settings: quarter, 8th or
  16th note, at SYNC ×1 or ×2; see the router project's
  `SQ-1 Observations.md`). Cues must be able to start and stop it, once
  or looped for n loops. At high tempi the device is an oscillator
  (22000 q/min was reached on 4 Nov 2026).
- Why it matters: until it exists the SQ-1 has no place in the song
  tests.
- Options: none proposed yet. The device knowledge, including the step
  resolutions, belongs in a device profile (EFS-4.6).
- Status (Jim, 11 Nov 2026): left open so that development is not
  stalled. Cue tracks lack enough definition to be implemented and will
  be taken up as a whole. Limiting a cue to chosen passes of a repeated
  section is part of that work.
- Scope (Jim, 26 Nov 2026 15:13): the wider subject is running each kind
  of external sequencer once (one shot) or N times (N runs of its current
  sequence length), from cue markers, with reset, gates or Timing Clock
  as each device needs. Devices differ: the SQ-1's step resolution is
  configurable; the Volcas follow Timing Clock and transport; the
  Behringer 182 advances only on a gate, with a sequence length set by
  hand on the device. This needs device profiles that generalise these
  behaviours. Lower priority than the player's and the window's
  functional gaps.
- Findings from the code, 26 Nov 2026 15:13 (read, not run; no test plays
  a cue track through the sending loop):
  - The `clock_and_transport` track sends Start on the clock port at the
    first position (the count-in's first bar) and Stop at the end
    (`player::song_plan::transport_track`). A play from a later position
    also sends Start on the clock port at its first Timing Clock
    (`sender::send_loop`). For devices with no song position (the FH-2,
    the disting NT's Clock algorithm) this Start means "run from here",
    and they need it after a Stop. Musical Time and Clock, section 9,
    says instead that Play sends only Timing Clock and that Start comes
    only from phrase cues; the two disagree until this question is
    settled.
  - A Start cue on a port of its own (D-10) does not meet the clock
    port's Start. Playing from the beginning, or from the cue's own
    section, the device starts at the cue's bar. Playing from after the
    cue's bar, nothing before the start position is sent, so the device
    gets no Start: the state in effect at the start position (D-10,
    EFS-4.5) is not built, and D-10 does not say whether that state
    includes transport.
  - A Start cue on the clock port, through a router that passes the
    clock port's transport to the device, is defeated: the device starts
    with the count-in at the automatic Start, then the cue's Start
    restarts it at the cue's bar. This contradicts D-10's "a transport
    cue on the music's first bar starts the followers, so they never play
    the count-in".
  - On Stop, MIDI Stop is sent only on the clock port. A device started
    on its own port gets no Stop, so the next Start cue reaches a device
    that was never stopped (the SQ-1 is recorded as resetting on Stop
    then Start; Start alone is not recorded). EFS-2.1 reads "Stop sends
    MIDI Stop ... on every output port in use".
  - Stop now sends a Note Off for each sounding note before MIDI Stop
    (Musical Time and Clock, section 8), so a note-driven device (a gate
    from a note) is left with no gate held, whatever its transport does.
- Finding, 23 Dec 2026: limiting a cue to the first pass of a repeat is
  now written `"1st repeat only"` (`Cue_Spec.md`, section 3), so that part
  of the Status above is done. The device profiles remain open.
- Raised: Jim, 5 Nov 2026.

**Q34 (CLOSED, Jim, 14 Nov 2026 — see Status below):** How does a track send pitch to a device that
gates on every note on, to be heard as **legato**?

- **Context**: legato is built as overlapping notes (the new note on, then
  the old note off).The Disting NT gates on every Note On, so no legato is heard.
- Why it matters: with track and hold (section 5, "Sample sources and
  uncoupled lines") the rhythm must drive the gates and the source must
  drive only the pitch. The `_` mark, a tie, and one note for the same
  pitch in two voice layers need the same thing.
- **Decision (Jim, 14 Nov 2026): closed. Legato is solved in the player
  as it is.** The `_` mark and the sample-source follow send legato as
  overlapping notes (the new note on, then the old note off). A receiver
  that cannot make legato from that, such as the Disting NT's own MIDI
  algorithms, is fed through a MIDI to CV and gate converter (the FH-2, or
  the Behringer CM1A on the System 35), which the tests above show works.
- **Correct Legato Approach Disting NT**.  Use the Poly CV algorithm to output
  CV/Gates to an Aux bus, then let the receiving algorithm process CV/Gates instead of MIDI. Jim/Nov 15.
  **See Nov15_PolyCVLegato in Live_LeadSheet_MySongs*
- **Findings** (Jim, 12 Nov 2026, with `held_notes_test`: Bass note on at
  beat 1, a second note on at beat 3 with the first still held, both
  note offs at the end of the bar; logged 12 Nov 2026 19:05 local time):
  - FH-2 making gate and CV, into an analog voice (CV to the oscillator,
    gate to the envelope, envelope to the amplifier): a hard gate at
    beat 1 and a legato change of pitch at beat 3. The gate stayed high.
    So the held-note sequence works with a MIDI to CV converter.
  - Disting NT, Macro Oscillator 2, driven by that same CV and gate from
    the FH-2: the note at beat 1 sounds, and there is no pitch change at
    beat 3. Disting NT, Poly FM driven by CV and gate: a gate at beat 1
    only and no pitch change at beat 3. The later entry below shows
    Poly FM following the pitch, so the cause here is not known.
  - Disting NT under MIDI control: Macro Oscillator 1 and Poly FM both
    gate their envelopes at beat 1 and again at beat 3.
  - 12 Nov 2026 19:17 (local time, Jim): the player's own sequence,
    `song_play_test` with `songs/Legato_test.song` and `songs/Demo.studio`
    (note on at beat 1; at beat 3 the second note on and then the first
    note off at the same instant; the second note off 5 ms before the bar
    ends), FH-2 CV and gate into the Disting NT's Poly FM with MIDI
    switched off in Poly FM: the pitch change at beat 3 is a clear
    legato note, like an analog oscillator. Under MIDI control the same
    song gives two gates.
  - So the same FH-2 and the same NT algorithm gave no pitch change with
    `held_notes_test` (both keys held until the end of the bar) and a
    legato change with the player's sequence (the first key released at
    the change). Jim ran it across several NT algorithms and does not
    think the setup differed. The cause is not known. A spurious gate
    from the FH-2 when the first key is released was considered and
    judged very unlikely (an envelope triggers only on a rising edge, and
    a release would not make one), so it is not being pursued.
  - Every NT algorithm tested so far emulates a Yamaha or Mutable
    Instruments instrument. Jim will keep testing across NT algorithms to
    see whether the behaviour is common, and can ask Os at Expert Sleepers
    directly. Still to test: the System 35's MIDI converter and the ARP
    2600 (whose dual mono mode plays a second note legato).
  - 14 Nov 2026 (Jim): System 35 chain: player to the Behringer CM1A
    (MIDI to CV), its S-trig to the 911 envelope generator, the 911 to the
    902 VCA, the CM1A's CV to the VCO and the VCO through the VCA to the
    mixer. Played from the keyboard (NK), the CM1A takes the lowest held
    note: a second note above the held one is ignored; a second note below
    it changes the pitch with no new gate; after the first key is released
    the second note sounds, with no new gate. The CM1A's manual says
    nothing about this. The rear mono/duophonic switch was not looked at.
    With the `_` mark built that day, the player's legato is heard on this
    chain, with `retrigger_gap` at 100 ms and at 2 ms. (Before the mark was
    built the player sent `_` notes like any others, so earlier listening
    on that chain heard no difference.) So the System 35's MIDI converter
    works with the player's legato, and that receiver is done.
  - 14 Nov 2026 (Jim): Disting NT, Poly FM under MIDI control, with the
    `_` mark built: no legato, with `retrigger_gap` at 100 ms and at 2 ms.
    The player's MIDI went straight to the NT's MIDI input, with no FH-2
    in the path. This agrees with the 12 Nov finding that the NT's own MIDI mode gates
    again on every note on. Other NT MIDI algorithms are being retested.
  - 14 Nov 2026 (Jim): the player's MIDI to the FH-2 alone, the FH-2's CV
    and gate into the Disting NT's Poly FM with the NT's MIDI path
    disabled, with the `_` mark built: legato works, with `retrigger_gap`
    at 100 ms and at 2 ms. So on 14 Nov 2026 legato from the `_` mark works
    on the System 35 chain (CM1A, 911, 902) and on the FH-2's CV and gate
    into Poly FM, and does not work in the NT's own MIDI mode (Poly FM).

**Q35 (CLOSED, Jim, 27 Nov 2026; revised, Jim, 6 Dec 2026):** When the editor changes the key
an entry or a section plays in, how should it move the section's written
notes with the key?
- **Revision (Jim, 6 Dec 2026):** a key override may be major or minor,
  whatever the section's own mode. The rule below that an override keeps
  the section's major or minor, and the new section F1 made for an
  override of the other mode, rested on a belief that the program could
  not change a section's tonality. That belief was wrong: each note simply
  keeps its scale step in the new key, as the F1 copy already does (Editor
  Draft, "A key override in F1"). Some results may sound poor; that is an
  aesthetic matter for the musician, not a technical limit. So an override
  of the other mode plays the one section, each note on its scale step,
  with no copy, like any other override, and a key line may change the
  mode too. This replaces the two bullets below on keeping major or minor
  and on the F1 prompt. Still to do: carry it into the specifications, one
  document at a time.
- **Conclusion (Jim, 27 Nov 2026):** a section is composed once, in its own
  key, and a song composition entry that overrides the key plays the same
  section, keeping its interval structure. There is no copy.
  - Every section with pitched lines states its own key (a count-in section
    excepted); its intervals are measured from that key's tonic.
  - A track declares what its notes are, with no default: `notes pitched`
    or `notes midi_note`.
  - A `notes pitched` line is written as intervals from the section's
    tonic, by their full names, so the spelling survives (A1 is not m2):
    P1, m3, P5, compound intervals above the octave (M9), a minus sign
    below the tonic (`-P4`), and a `tonic_octave n` on the line for its
    register. It follows every key override, chromatic notes included, and
    F3 marks non-diatonic notes (outside the key signature's scale; natural
    minor for minor) in a soft amber.
  - A `notes midi_note` line is written as note names (C2), any number of
    different notes, and is never transposed: its notes select samples or
    gates on the receiver. Otherwise it is composed and edited as a
    `notes pitched` line is, and it may be sampled (Track Attributes).
  - Absolute notes and intervals are never mixed in one line ("A4" would be
    both the note and the augmented fourth).
  - A key override keeps the section's major or minor and changes only the
    tonic; the loader refuses a major section overridden with a minor key,
    and the reverse.
  - In F1, choosing an override of the other mode (major to minor, or minor
    to major) prompts for a name for a new section; the program creates it
    in the new key with a reasonable diatonic transposition of the notes
    (each note kept on its scale step), and the musician then views and
    edits the new section.
  - The F3 header shows `Section Key: C major`, and below it each key a song
    composition entry overrides it with, listed once (`Transposition: E
    major`); clicking one draws the section in that key. Edits always go to
    the one section.
  - Changing a section's own key (F2) no longer rewrites its notes.
  - The canonical song files are converted in the same step as the loader.
- Context: a key written in `song_composition` (on an entry, or on a key
  line between entries) sets the key signature and what a chord numeral
  means; the section's written notes are not transposed (section 5). That
  is right for the text file and stays so. The editor could offer more: a
  key change that also rewrites the written notes of the coupled lines.
  Each note would be read as a scale step of the original key (with its
  alteration, if it has one) and written again on the same step in the new
  key, so the intervals of every line keep their place in the scale. This
  applies to all coupled lines, not only the bass line.
- Why it matters: a section can be reused in another key with its melody
  and inner voices following the harmony. Typing in the text file cannot
  do this; it is a feature of the editor.
- Open points: what happens to a chromatic note; whether a change from
  major to minor moves the 3rd, 6th and 7th steps or keeps their pitches;
  whether a beat pulse (one fixed pitch, section 5) is left alone, as the
  editor's F2 key change does now; whether the rewrite goes into the
  section (every entry that plays it) or needs a copy of the section.
- Options: none chosen yet.
- Raised earlier as Editor Draft Q1 (23 Nov 2026), which offered moving the
  notes by the interval between the keys, notes written as scale degrees, or
  keeping them and warning.
- Raised: Jim, 26 Nov 2026, while redesigning F1 (Arrange Song Sections).

**Q36 (CLOSED, Jim, 27 Nov 2026):** Should a `key` line in
`song_composition` (the starting key, or a key line between song
composition entries) transpose the sections below it?
- **Conclusion (Jim, 27 Nov 2026):** yes. A key line between song
  composition entries sets a new default key, which holds until the next key
  line: each entry below it is overridden with that key, as if the entry
  wrote it, unless the entry writes its own override (which prevails) or
  `key section` (which plays its section's own key). The starting key of
  `song_composition` is not an override; the entries above the first key
  line play their sections' own keys. Written into section 5.
- Context: the key an entry plays in is taken from the song composition
  entry, else the section's own, else the composition's current key
  (section 5). Q35 made a key required on every section with a `notes
  pitched` line. So for those sections the composition's key is never
  used, and "key E major for everything that follows" changes nothing
  they play. Before Q35 the same was already true of any section that
  wrote its own key.
- Options: (a) keep it: composition key lines apply only to sections with
  no key of their own; (b) a key line between song composition entries is
  an override for every entry below it, like an entry's own override
  (keeping each section's major or minor), while the starting key stays a
  default only; (c) remove key lines between entries, so every
  transposition is written on a song composition entry.
- Found: three canonical files write a key line between song composition
  entries (`composer/arrange_song.song`, `composer/arrange_song_after_f1.song`,
  `song_file/composition_rebase.song`); they were not checked for which
  reading their tests rely on.
- Raised: Claude, 27 Nov 2026, carrying Q35 into section 5.

**Q37 (CLOSED, Jim, 27 Nov 2026):** Under a key override, which
octave is the new tonic in?
- **Conclusion (Jim, 27 Nov 2026):** option (b), the override's tonic
  nearest the section's own tonic in the line's `tonic_octave`; a tritone,
  equally far either way, goes below. Written into section 4.
- Context: a pitched line measures its intervals from the tonic in its
  `tonic_octave` (section 4). The loader takes the override's tonic in the
  same octave number: a C major section with `tonic_octave 2` overridden
  with B major plays from B2, eleven semitones above C2, not B1, one below.
  Octave numbers start at C, so the overrides to A, A♭, B♭ and B move a line
  up by most of an octave. F2's change of the section's own key already
  moves by the semitones asked for: it rewrites `tonic_octave` where the new
  tonic crosses into another octave.
- Options: (a) keep it: the override's tonic in the line's `tonic_octave`;
  (b) the override's tonic nearest the section's own tonic (B1 for C2), so
  an override moves a line at most a tritone; (c) the override names its
  direction (`key B major down`).
- Raised: Claude, 27 Nov 2026, building the interval loader.

**Q38 (CLOSED, Jim, 4 Dec 2026):** Should notes be written as intervals
from the section's tonic, or as named notes?
- **Conclusion:** named notes (`D3`, `F#4`, `Bb2`), as `notes midi_note`
  tracks already write them; chords stay numerals. The choice between a
  note and a chord is made element by element, not line by line: any
  sounding element on any voice track may be a note, notes, or a chord (a
  bass plays notes and then a chord). Only the lead line is purely chords:
  it sets the harmony the other lines may follow or depart from. Every
  section has a key signature; a count-in section takes the song's key
  (the key of `song_composition`), and the Section Editor (F3) renders the
  key signature of every section, the count-in included. Voice layers 2 and up of a poly voice (its
  parts, each with its own note ons and offs) always hold notes; voice
  layer 1 may hold notes or chords. B (a bass's selected bars play the
  lead's chord roots) stays, as an accelerator. A chord's register, and a
  chord an octave up or down, are Q39.
- Why: intervals put a conversion into everything that shows, plays or
  edits a note (an interval to a pitch, and back when writing), and a
  concept that exists only for them: `tonic_octave` on every pitched line,
  its default, and its nearest-tonic rule under a key override (Q37).
  They are hard to read and to fix by hand (`M9:q. P12:q` against
  `D3:q. G3:q`), and `A4` is both a note and an interval. What they gave,
  a section composed once and played in any key, stays: a section keeps
  its key, and the player and the staff transpose its notes by the
  interval from the section's key to the entry's while reading, in one
  place, choosing up or down as Q37 does. The file never changes.
- Cost: the reader and writer of note contents, the editor's note edits,
  every canonical song and every song in `songs/` (by a one-off converter),
  the tests that check intervals, and section 4 of this document, the
  Data Model and the EFS where they describe notes as intervals.
- Revised (Jim, 5 Dec 2026): the lead's voice layer 1 may hold notes too,
  not chords only. The named notes converter found notes there in 27
  canonical files and most of `songs/` (a bass that leads, BWV 610's
  chorale). Chord symbols show only where it holds chords, and B takes
  roots only from those chords.
- Raised: Jim, 4 Dec 2026, from the chord octave question (Q39), after
  the interval form had cost much of the editor's work.

**Q39 (CLOSED, Jim, 5 Dec 2026):** With named notes, where is a
chord voiced, and how is one chord written an octave up or down?
- **Conclusion:** the clef places a chord. Its lowest note (the root, or
  the inversion's bass note) takes the lowest place its letter has at or
  above the clef's floor, and the other notes are stacked above: treble
  C4, alto C3, bass C2, nothing four ledger lines below a staff. One chord
  moves an octave by a shift in its brackets, option (d): `vi[+P8]`,
  `iii[1stInversion -P8]`; Alt+↑/↓ writes and removes it. `+8va`, `-8va`
  and `loco` stay the print signs: the written notes stay, and sound an
  octave away. `tonic_octave` is gone. Written into sections 4 and 5.
- The issue: a numeral (`vi`, `iii[1stInversion]`) names a chord in the
  key but no octave. Today a chord's root stands at its degree above the
  tonic in the line's `tonic_octave`. Named notes (Q38) remove
  `tonic_octave` from notes, but a chord still needs a register. And
  Alt+↑/↓ must move a chord an octave as it moves a note (its root and
  every chord tone, shown moved on the staff), not write `+8va`, which is
  the print sign: written notes stay, and sound an octave away. Today
  Alt+↑/↓ on a chord writes `+8va` because a chord has nowhere to keep its
  own octave.
- Options for the register: (a) keep `tonic_octave` on a line only as the
  octave its chords are voiced from; (b) each chord names its root's
  octave; (c) the register comes from the clef (the tonic nearest the
  middle of the staff, as a new line's default is today), with no setting.
- Options for one chord an octave away: (d) a shift inside the chord's
  brackets, in the interval words musicians use, `vi[+P8]:h`,
  `iii[1stInversion -P8]:q.`; (e) the root's octave written on the chord,
  which (b) gives anyway; a number after the numeral is ruled out, since it
  reads as figured bass (`V4`).
- Proposed (Claude): (a) with (d): the least change, and a chord moved by
  Alt+↑/↓ reads as the same chord with a shift.
- Raised: Jim, 4 Dec 2026, testing O and Alt+↑/↓ on the lead's chords
  in F3.
- Dec 5 Jim's Response: 1) the +-8va changes how the written notes sound
  when played, whether a chord or a note. So that is not really part of 
  the decision. 2) Every chord will be on a line with a clef, the clef
  establishes the ocatave (for bass and treble that really is the point of them).
  So the root of the chord should be placed on the lowest available ledger line,
  space, or at most 1 ledger line and space below the clef. Inversions work
  the same, the lowest note is written in the lowest ledger position for that
  note and the upper notes are added; now they fit in the clef.  3) Back 
  to +-8va, when played the notes sounded are adjusted by the octave offest.

**Q40 (CLOSED, Jim, 5 Dec 2026):** How is a chord written in an open
voicing?
- **Conclusion:** by a voicing word in the chord's brackets, beside the
  inversion and the octave shift: `open`, `drop2`, `drop3`, `drop2and4`
  (`V7[drop2]`, `ii7[1stInversion drop2 +P8]`). The words are the standard
  drop voicings: from a close voicing, the second note from the top
  (`drop2`), the third (`drop3`), or the second and the fourth
  (`drop2and4`) is lowered an octave. The inversion still names the lowest
  note, as drop voicings are named by their lowest note, so `IM7[drop2]` in
  C major is C G B E and `I[open]` is C G E, the classical open triad;
  `open` on a triad is the same as `drop2`. The voicing is placed by the
  clef as a close chord is: its lowest note at or above the clef's floor,
  the other notes above it. No track or line setting: each chord says its
  own voicing.
- Context: today every chord is voiced plainly, in close position (all
  notes within an octave above the lowest), unless it is written with its
  own notes (`ii7[D3 A3 C4 F4]`). Notes written that way are fixed
  pitches: a scale step (Ctrl+↑/↓) cannot move the chord to the next
  degree, and no inversion word can be added. A voicing word keeps the
  chord a numeral and says how it is spread.
- Found (online rudiments, 5 Dec 2026): close position stacks the notes as
  tightly as possible; open position spreads them over more than an
  octave; drop 2 lowers the second note from the top of a four-note close
  voicing an octave, drop 3 the third, drop 2 and 4 the second and fourth.
  Sources differ on whether a drop 2 voicing is called open or close; the
  procedure is the same everywhere.
- Options: (1) which voicings: the drop names with `open` for the
  classical triad, or `open` alone; (2) where written: in the chord's
  brackets, or as a track or line setting, or both; (3) placement: the clef
  rule of Q39, or another register for open voicings.
- Proposed (Claude) and taken: the drop names and `open`; in the
  brackets; the clef rule.
- Raised: Jim, 5 Dec 2026, before the named notes rewrite of the software.

**Q41 (CLOSED, Jim, 5 Dec 2026):** Which tempo does a song
composition entry play at: the song's, its section's, or its own?
- **Conclusion:** an entry plays its own `tempo`; else, with
  `use_section_tempo_default`, its section's own tempo (an entry writes
  one or the other, not both); else the current song tempo: the tempo the
  composition starts in, or that of the last `tempo` line above the entry.
  The count-in plays the song's tempo. In F1 each entry's tempo carries
  its source as a tag: `entry`, `section` or `current_song_tempo`; the key
  column the same: `entry`, `section` or `current_song_key`. F3 shows the
  section's tempo, and S opens the section settings form there. Existing
  songs are left as they are: their entries follow the song's latest tempo
  statement.
- The issue: section 5 says an entry plays its own tempo, else its
  section's own, else the composition's current tempo (the starting tempo,
  or that of the last `tempo` line above the entry). Most songs write a
  tempo on every section (Demo1: 140 beats/min on each), so the song's
  tempo in F1 changes nothing they play, and F1 shows each entry at its
  section's tempo. Jim: the song's tempo should be used unless an entry
  overrides it, so an entry has three choices: the song's, the section's,
  or its own.
- Proposed (Claude), mirroring the key (`use_section_key_default`):
  - the entry's own `tempo` (`"Chorus"  tempo 150 beats/min`);
  - else `use_section_tempo_default` on the entry: its section's own tempo
    (`"Bridge"  use_section_tempo_default`); an entry writes either this or
    its own `tempo`, not both;
  - else the composition's current tempo: the starting tempo, or that of
    the last `tempo` line above the entry.
  A section's own tempo then plays only where an entry asks for it (and in
  F3, which plays the section as written). Tempo marks on the lead line
  are unchanged: they act inside the section from their bar.
- In F1 each entry's Beats/min shows the tempo it plays with the faint word
  for where it comes from ("entry", "section", or nothing for the song), as
  the key does now. The tempo cell offers "Use Section Tempo Default" (S),
  as the key picker offers "Use Section Key Default", and Delete takes the
  entry's choice off so it follows the song.
- Songs today: an entry with no tempo of its own that plays a section with
  one changes tempo, to the song's. The converter would write
  `use_section_tempo_default` on those entries so they sound as before, or
  the songs are left to play at the song's tempo.
- To decide: (1) the proposal, or another order; (2) the word
  `use_section_tempo_default`; (3) whether existing songs keep their
  section tempos by the converter, or move to the song's tempo.
- Raised: Jim, 5 Dec 2026, testing F1 after the named notes rewrite.
- Jim, 5 Dec 2026: (a) the count-in demands a tempo, so it cannot use the
  song's tempo; (b) no tag for the song's tempo is not explicit: tag it
  "current song tempo"; (c) F3 does not show the section's tempo, and S
  (section settings) is disabled there.
- Claude, 5 Dec 2026: on (a), neither the notation nor the reader asks a
  count-in for a tempo today (section 5: "`key`, `meter` or `tempo` if it
  needs its own"); Demo1's count-in writes 140 beats/min by choice. Asked
  Jim which is meant: the count-in always writes its own tempo, or the
  count-in plays at the tempo of the entry after it, so it counts the
  music's tempo.
- Jim, 5 Dec 2026: the count-in plays the song's tempo.

**Q42 (CLOSED, Jim, 7 Dec 2026):** When a key changes between major and minor, what happens to the notes and chords that section 5 does not cover, which editor sets a section's own key in the other mode, and where may a musician edit a section that an entry plays in the other mode?
- **Conclusion (Jim, 7 Dec 2026):**
  - **Where the mode changes.** The key dialog, shared across the editors, may set any key, major or minor, for an entry or as a section's own key, and the section is transposed to it. When the mode differs, the major ↔ natural minor rules of section 5 apply to the section's notes and chord numerals. There is no F2 key for changing the mode: `K` and `F` in F2 move the Section Key by a semitone or a fifth and keep its major or minor.
  - **A note that already sounds the target scale's step keeps its pitch**, in both directions. B♮ in C minor is B in C major. B♭ in C major (a blue seventh) is B♭ in C minor, not B𝄫. E♮ in C minor (a Picardy third) is E in C major, not E♯. Any other chromatic note keeps its alteration on its step: F♯ in C major is F♯ in C minor. This includes the rule for a raised sixth or seventh already in section 5.
  - **A chord outside the source scale** keeps its kind and its root's distance from the tonic, and is written on its step with the song's `chord_numeral_standard`. `V7` in C minor (G7) is `V7` in C major. `bVII` in C major (B♭ major) is B♭ major in C minor, written `VII` or `bVII` as the standard says. A chord of the source scale follows the table in section 5, pure natural minor, with no exception for the dominant: `V` ↔ `v`, `V7` ↔ `v7`.
  - **Edits go to a section in its own key.** F3 may draw a section in the key of an entry of the other mode (a `Transposition:` line under `Section Key:`), for looking and listening. Typing or pasting notes or chords in that view is refused, with a short message saying to edit the section in its Section Key. Copying out of such a view takes the section's notes as composed.
  - **Every song file declares the standard.** On 7 Dec 2026 every song (the canonical songs and the musician's songs) was given `chord_numeral_standard key_dependent` on the line after `song`, and a new song is made with that line.
- Context: Revision 37 lets a key override be major or minor, whatever the section's own mode. Each pitched note moves to its scale step keeping its alteration, and each chord of the source scale moves to the chord on the same step of the target scale. It names `K` and `F` in F2 as the editor's way to move a section's own key across modes. A survey of the code on 7 Dec 2026 found four gaps:
  - `K` and `F` in F2 never change the mode. Only the key dialog and the section settings form in F1 can give a section a key of the other mode, and the dialog then made a copy of the section.
  - Keeping the alteration of a lowered third, sixth or seventh going into minor needs a double flat, which the notation does not write, so the song would be refused when it loads.
  - Chords outside the source scale were not covered.
  - The editor's copy code kept `V` and `V7` unchanged going into minor.
- Why edits go to the section in its own key: the move into the other mode is not one-to-one. In a C minor view of a C major section, the section's B shows as B♭, and so does its B♭. Only B♯ would show as B♮. A B♮ typed in that view (the leading tone, common in minor) therefore has no plain note in the C major section that shows as B♮. Chords behave the same way: a `V7` typed in the view would come back as `v7`. Same-mode views reverse exactly and are not affected.
- Options considered for edits in a view of the other mode: (a) refuse typing and pasting there, with a message; (b) write back through the reverse mapping and accept that the view may then show another note than the one typed; (c) write back whatever note reproduces what was typed (B♮ → B♯), which puts strange spellings, and sometimes double sharps, in the section. Jim chose (a).
- Still to do: carry the conclusion into the specifications, one document at a time: Song Notation section 5 (the "In the editor" bullet names `K` and `F` in F2; the key-line bullet still says a key line must keep its major or minor; the rules above for altered notes and for chords outside the scale), Editor Keys Cheat Sheet (the entry key dialog's copy of a section in the other mode), and Editor Draft ("A key override in F1"). Carried into Song Notation, the Experience Functional Specification, the Data Model, Editor Draft, the two editor cheat sheets, the README and Architecture.md on 7 Dec 2026.
- Raised 7 Dec 2026, while planning the cross-mode transposition after Song Notation Revision 37.

**OPEN_QUESTION Q43 (raised 7 Dec 2026 12:28):** When a section moves between major and minor, should a sixth chord take the new scale's third?
- Context: Q42 maps a chord of the source scale (its triad, seventh chord or ninth chord on the degree) to the new scale's chord on the same degree, and keeps any other chord's kind and root. A colour chord (sus, sixth, add9, power) is in none of those sizes, so it keeps its kind and root. Today `I6` (C E G A) in C major stays a C major sixth in C minor. `vi6` (A C E F♯) stays an A minor sixth in C minor, written `#vi6` under `key_dependent`. That is how `vocabulary/src/mode_change.rs` was written on 7 Dec 2026, and Jim accepted it for now.
- The option: let a sixth chord follow its triad into the new scale. `I6` would become `i6` in minor, and `iv6`, and the reverse into major. The difficulty: the minor sixth chord `i6` (C E♭ G A) takes its A♮ from melodic minor. Over natural minor the chord would be C E♭ G A♭, which is a major seventh chord on A♭ with C in the bass, not a sixth chord. So the option needs a decision on which sixth a minor-key sixth chord takes. The same question applies to `add9` over a minor triad, for which the notation has no kind.
- Jim has no clear preference; the option is kept so it is not lost. Nothing is blocked by it.
- Raised 7 Dec 2026 while building step 1 of the cross-mode transposition (vocabulary crate).

**Q44 (CLOSED, Jim, 23 Dec 2026):** How does a cue send a controller value that changes, such as a ramp of CC 74 from 20 to 100?
- Conclusion: values are given at the use, and ramps (`<`, `>`, `<Rhythm`, `>Rhythm`) run to a `_stop`, as `Cue_Spec.md` sections 3 and 4 specify.
- Context: a cue declaration fixes the whole message, controller and value: `cue "cue_74"  destination "SQ1"  cc 74 value 64` always sends 64 ("Cues, in rhythm notation"). A ramp needs a value that changes over time, which a fixed cue cannot describe; one declared cue per value is not workable.
- Proposal (Claude): follow the dynamics and tempo lines. The declaration names the control only, `cue "Cutoff"  destination "SQ1"  cc 74`; the cue line gives the value where the cue is placed, `| "Cutoff" 64:q r:h. |`; a ramp runs from one value to the next as a hairpin does, `| "Cutoff" 20:h < | "Cutoff" 100:w |`, and the player sends a series of CC 74 messages from 20 to 100 across the bars between. Messages whose value is their meaning (`start`, `stop`, `program 3`, a `note` trigger) keep it in the declaration; `cc 74 value 64` may stay valid as a fixed preset.
- Still open: the exact syntax; how often a ramp sends a step (each tick, each clock pulse, or a set rate); whether a ramp has only a straight line or also curves.
- Found: F3 E on a cue line (16 Dec 2026) declares a cue named by its message (`"cc 74 value 64"`), which assumes the fixed-value form; it changes with the syntax chosen here.
- Raised: Jim, on cue editing, 16 Dec 2026.

### Deferred (Jim, 11 Nov 2026)

These are decisions to wait, not open questions. Each becomes its own
OPEN_QUESTION when its design starts.

- **Navigation marks** (D.C., coda and the like): deferred (Jim, 15 Nov
  2026). The song's structure is set in the user interface, and the
  sections that result encode it.
- **Pressure and pitch bend:** deferred. They need a focused discussion
  of control tracks, cue tracks and continuous-value tracks. They come with a
  MIDI record function if one is added; otherwise with `automation_control`.
- **More functions** from Strudel (repeat a step, play a group faster,
  weights): can be added later as features, in the sprint on functions.
  The `fit` functions cover them for now.
- **The Disting NT losing a touching note off and note on** (was Q27):
  long closed. It is reopened only if the problem occurs again.

### Settled here, to be moved into sections 1 to 8

- **Q11.** Retrigger gap. *Settled 5 Nov 2026.* Two notes that touch put a
  note off and a note on at the same instant, and the Disting NT, fed over
  USB, loses the gate of the second note. In 2-minute runs of 480 notes
  (`retrigger_gap_test`), 5 ms and 20 ms lost none and 1500 µs lost 17.
  The ALSA output therefore sends the note off of any note that touches
  the next note on its track (a bass line or a chord alike, any pitch) at
  least 5 ms before it, and the note on stays on its beat. The studio's
  `retrigger_gap` can raise that lead above 5 ms as a stopgap. A legato
  mark is a connected gate, with no gap (built 14 Nov 2026, see the
  `_` entry below).
- **Q22.** `#` is both the comment sign and the sharp. *Settled (Jim,
  8 Nov 2026):* a comment is a whole line starting with `#`, or the rest
  of a line after `---`; every other `#` is a sharp (section 2). Found
  writing BWV 610, whose sharps were cut off.

## Appendix A — A chord's intended place inside a library bar

Withdrawn on 11 Nov 2026. A progression carries no rhythm or timing
(section 7, "The libraries (`.library`), and apply"), so there is no
intended place to write, and the `@` spelling is not used. Git keeps the
earlier text.

## Appendix B — What Strudel's mini-notation offers

Read on 4 Nov 2026 from strudel.cc (mini-notation, cycles, time modifiers
and voicings pages), summarised in our words. Strudel is a pattern
language for live coding; it has no bars.

| Subject | Strudel | This notation | Take |
|---|---|---|---|
| Unit of time | A cycle; the steps written in it share it equally | A bar of the song's meter | Keep bars: the counter, cues and ties all need them |
| Grouping | `[ ]` fits a group into one slot | `trp (...)`, `fitQ(...)`, `fitBar(...)` | Borrowed, with a named length so a group can span a note or a bar |
| Unequal lengths | `@` weight: `a@3 b` is 3 to 1 | Dotted values, ties, and the proportions inside a `fit` | Printed-music spelling, which the rhythm line draws |
| Rest | `~` | `r` (`r:q`) | `~` is a tie here |
| Repeat | `*2` plays a group twice as fast; `!` repeats a step | A rhythm repeats over a bar range | Same need, different tools |
| Euclidean rhythms | `bd(3,8)` spreads 3 hits over 8 steps | `euclid(3,8)`, the steps filling the bar | Adopted (Jim, 11 Nov 2026) |
| Chords | Symbols like `Am7`, with `voicing()` choosing notes that move least | Chord names carried by elements, voiced plainly unless the musician changes them (A-9, EFS-5.5) | Do not adopt automatic voicing |
| Exactness of time | Not stated on the pages read | Whole ticks | Ours |

What the pages did not show: any form for triplets, dotted values or ties
across a cycle boundary; polymeter (`{ }`, `%`); and what `_` means, which
appears in an example without explanation. From general knowledge, not
verified here, `_` holds the previous step and `{ }%` is Tidal's
polymeter. The page also contradicts itself about how long the default
steps last (a "quarter second" against a 2-second cycle), so I would not
rely on its timing statements.

## Appendix C — Instruments, clefs and transposition

For `musician_voice` tracks (later). From common practice. "Sounds" is the
interval of the sounding pitch from the written pitch. These rows are
examples only (*Jim, 11 Nov 2026*): the clefs come from standard
notation, and an instrument's label is typed freely by the musician.
Claude found no error in the table on 11 Nov 2026, but did not check it
against a named reference.

| Instrument | Usual clef | Sounds |
|---|---|---|
| Violin | treble | as written |
| Viola | alto (treble for high passages) | as written |
| Cello | bass (tenor, treble for high passages) | as written |
| Tenor trombone | bass (tenor for high passages) | as written |
| Flute | treble | as written |
| Trumpet in B♭ | treble | a major second lower |
| Clarinet in B♭ | treble | a major second lower |
| Alto saxophone in E♭ | treble | a major sixth lower |
| French horn in F | treble | a perfect fifth lower |
| Classical guitar | treble | an octave lower |
| Double bass, bass guitar | bass | an octave lower |
