# Live Lead Sheet — Editor Cheat Sheet
Revision 26 — 17 Dec 2026 (F3: Changed S key; E now edits the Section (was enter); and ESC or enter or ESC returns 

Revision 25 — 16 Dec 2026 (F3: Ins and Delete for cue lines)

Revision 24 — 16 Dec 2026 (F3: 1 2 4 8 6 3 compose the note with no dot; Q7 closed on option (a))

Revision 23 — 14 Dec 2026 (F3: B Y the dynamics dialog)

Revision 22 — 14 Dec 2026 (F3: B T the tempo mark dialog, T the section tempo dialog, K the section's key grid)

Revision 21 — 13 Dec 2026 (the `^` key is gone from F3)

Revision 20 — 13 Dec 2026 (B I: the other arrow takes back the last bar added)

Revision 19 — 13 Dec 2026 (keys in line with Editor Keys Cheat Sheet Revision 34, not yet built: B R bass roots, B % repeat signs, B / one-bar repeat, `"` copies, D deletes, B I inserts bars, Ins / Delete for lines, U in the over-full prompt)

Revision 18 — 12 Dec 2026 (B Alt+Ins: a bar inside a repeat, before its first bar)

Revision 17 — 12 Dec 2026 (F3 keys: B then a key for bars, S then a key for the section, Ctrl+Left / Right step bars, Shift+B bass from roots; Shift+B named in Copy, cut and paste)

Revision 16 — 12 Dec 2026 (repeated bars move inside the repeat)

Revision 15 — 12 Dec 2026 (the Bars keys as a quick reference: inserting, deleting, duplicating and moving, for plain and repeated bars)

Revision 14 — 12 Dec 2026 (a bar added before a repeat group's first bar stands outside it; after its last bar, inside)

Revision 13 — 9 Dec 2026 (keys that type a symbol are written as the symbol alone, `>` rather than `>` (Shift+.))

Revision 12 — 7 Dec 2026 (a key may change major to minor, moving the notes; the section as composed from F1's sections list and F3's Section Key line; Play and Ctrl+Left / Right there; the numeral standard row)

The keys and buttons of the editor draft as built today
(`cargo run --release -p app`). Each one either **only changes what you
see**, or **changes the composed score**. Only the second kind changes the
song, and Ctrl+Z undoes it. The song file on disk changes only with Ctrl+S.

## The screen, top to bottom

| Part | What it is |
|---|---|
| Header | The song's name (`*` when there are unsaved edits); the five mode buttons F1 to F5; **Editing: …**, what an edit changes now; the play state and the MIDI ports. |
| Form strip | Every entry of the composition, as wide as it lasts, coloured by its key, with the playhead. A click selects the entry and shows it as it plays; on the staff it moves to the left edge. While a section is shown as composed, no block is selected. |
| Main view | The view of the mode. On the staff each track is labelled *coupled* or *sampled*; the label is also the control that changes it. |
| Library (right) | Progressions and Rhythms. Moving through it shows each row on the selected bars as a PREVIEW; nothing changes until you apply it. |
| Message line | What just happened, or what went wrong (red). Problems are also printed in the terminal, to copy whole. |
| Help lines | The keys of the current mode, and the keys that work in every mode. |

## The five modes

In the order of the song's hierarchy. Pressing a mode key or button never
changes the score.

| Key | Mode | Works on | View | Library tab |
|---|---|---|---|---|
| F1 | Arrange Song Sections | the song_composition block, and nothing else edits it: the song's starting key, meter and tempo, key and tempo change lines, the entries (section, plays, the entry's own key and tempo); new sections are made and named here, not composed | one row per line of the block; each entry's bars and harmony to the right, in green, as derived values | Progressions |
| F2 | Compose Sections | one section: its key and tempo, its lines' forms | the section's lines as lanes | Progressions (onto the selected line, as F5; to revisit) |
| F3 | Section Editor | the music on a section's lines, note by note, and its bars | the staff | Rhythms |
| F4 | Song Harmony | the lead line's chords | every entry's bars with chord symbols and numerals | Progressions |
| F5 | Track Harmony | one track's own harmony: a sampled line's source, or a chord track's chords | the staff, the selected bars shaded | Progressions |

F1's cursor decides what F2, F3 and F4 show. On an entry row: that entry as
it plays, in its key and tempo. On a row of F1's sections list: that section
as composed, in its own key with its notes as written, whether or not an
entry plays it. Every edit is written into the section as composed. In a
view of an entry whose key is the other mode (major for a minor section, or
minor for a major one), edits and Ctrl+C are refused, because one note shown
there can stand for two composed notes; the message says to edit the
section as composed (click `Section Key` above the staff, or select it in
F1's sections list). In the composed view no entry is selected, so the keys
that act on an entry (repeats, M, moving or writing the entry again, its key
or tempo) say to select an entry row in F1 first.

F3's header has a `Section Key: C major` line: a click shows the section as
composed, and the line then ends `(as composed)`. Below it, one
`Transposition: E minor` line for each other key the composition's entries
play the section in; a click shows the first entry that plays it so. When no
entry plays the section in its own key, the Section Key line says "(every
entry transposes it)".

Not built yet in F2: a section's name, its meter, adding and removing lines,
voice part layers.

## When there is more than fits

There are no scroll bars. What does not fit is hidden, never squeezed, and
always named in red at the bottom right of the view: "Hidden for room: …".

| Where | What is kept in view | To see something hidden |
|---|---|---|
| F2 Compose Sections | The selected line and the lead, then the other tracks in the song's order; whole rows of bars, the selected bar's row kept in view | Up / Down to select a hidden track; Left / Right to a hidden bar |
| F3 Section Editor, F5 Track Harmony | The selected track and the lead, then the others in order; the bars across the staff, the selected section at the left edge | Up / Down to select a hidden track; Ctrl+`-` for more bars across |
| F1 Arrange Song Sections, the library | The list follows the selection as it nears the bottom | Up / Down |

## Only changes what you see

| Key | Does |
|---|---|
| F1 to F5 | The mode |
| Left / Right | Next cell (F1), bar (F2, F4, F5), note (F3: round the section, last to first and back) |
| Ctrl+Left / Ctrl+Right | Previous / next section, in every mode but F3: between the composition's entries; in the composed view, along F1's sections list, still as composed. In F3 they step bars, and S then Left / Right steps sections |
| Up / Down | Next row (F1), entry (F4), line or track (F2, F3, F5) |
| Shift+Left / Right | Widen / narrow the selection: note by note in F3, bar by bar in the other modes |
| Ctrl+`-` / Ctrl+`=`, or Ctrl+wheel | Staff: more / fewer bars across |
| Click | Select a cell (F1), entry, bar, track, note, mode, tab or library row |
| Tab | Between the main view and the library |
| Up / Down in the library, or the wheel over it | Browse; each row shows as a PREVIEW |
| Esc | Drop the preview, or go back to one selected bar and note |
| Esc in an F1 dialog | Close it; nothing changes |
| Space | Play from the selected entry, or stop; plays the preview if one is shown. From the composed view: go to the first entry that plays the section and play it; with none, "Add the section to an entry to play." |
| Shift+Space, L | Play from the start (this leaves the composed view); loop the selected entry |
| Ctrl+Q | Quit; asks again if there are unsaved edits |

## Changes the composed score

Apply from the library:

| Key | Does |
|---|---|
| Enter, or double-click a library row | Apply the preview to the selected bars |
| N | A new section after the entry, from the progression under the library cursor (F2 to F5; in F1, N opens the new-section form) |

Move by intervals; what moves depends on the mode:

| Key | F1 | F2 | F3 | F4 | F5 |
|---|---|---|---|---|---|
| Shift+Up / Down | entry key, a semitone | section key, a semitone, notes with it | the note, a semitone | the lead's chords, a semitone | the track's harmony, a semitone |
| Ctrl+Up / Down | entry key, a fifth | section key, a fifth, notes with it | the note, a scale step | the lead's chords, a degree | the track's harmony, a scale step or degree |
| Alt+Up / Down | — | — | the note, an octave | the lead's chords, an octave | the track's harmony, an octave |
| Ctrl+Shift+Up / Down | — | — | the note, to the next tone of the lead's chord | — | — |

On a chord, Alt+Up / Down writes the chord's octave shift in its brackets
(`vi[+P8]`), and the staff shows the chord moved.

One note at a time (F3):

| Key | Does |
|---|---|
| R | Rest to note (the lead's chord root there, placed by the clef; the chord on a chord track; the section's tonic, placed the same way, where the lead has no chord), or note to rest; same length |
| A | Accent, marcato, none |
| B R | The selected bars of a mono voice play the lead's chord roots (F3 only) |
| B T | A tempo mark at the selected bar: a tempo, a ramp to another tempo over some bars, or none; on a bar inside a ramp, that ramp (F3 only) |
| B Y | The selected track's dynamics in the selected bar: a level at its start, then holding or a crescendo or diminuendo to a level at its end; the track's dynamics line is made when it has none (F3 only) |

Sections and lines:

| Key | Does |
|---|---|
| C, then C again | Change the track's line in this section between coupled and sampled; the first press only asks. Every note sounds as before. |
| K / Shift+K | F2: section key up / down a semitone, keeping major or minor; its pitched notes are transposed with it. F3: F1's key grid for the section's own key; the key chosen moves its notes and chord numerals (F1: K opens the key dialog on an entry, the section settings form on a section row, see below; see Q42) |
| F / Shift+F | Section key up / down round the circle of fifths, its notes with it |
| T / Shift+T | F2: section tempo up / down 5 beats/min. F3: the section tempo dialog, for the section's own tempo however the section was reached (F1: T opens the tempo dialog, see below; see Q42) |
| Shift+Delete | Any mode: go to F1 on the selected entry and ask whether to delete its section and its entries; Esc goes back to the mode it was asked from. Delete alone does nothing outside F1 and F3 |
| Ins | F3: Insert a cue line in the section, from a menu of the cue control tracks with no line here (EFS-5.14) |
| Delete | F3: Delete the selected cue line, asking first. Refused on a voice track's only line: "A voice track keeps one line." |

The composition (F1). The rows are the lines of `song_composition` in the
order written: "Song starts in", "From here on" (a key or tempo change for
every entry below it), and the entries. Each entry's key and tempo show what
it plays, with a faint word for where the value comes from: `entry`,
`section`, or `current_song_key` and `current_song_tempo` (the song's
starting value, or the key or tempo line above it). The song file's reader
takes them in that order. An entry's meter is its section's; F1 changes it only while the
section holds nothing but rests. Below the composition, F1's sections list
has a row for every section, played or not, with its bars counted from the
section as composed; with the cursor on one, F2, F3 and F4 show that
section as composed.

| Key | Does |
|---|---|
| Enter, or a click on Key, Meter or Beats/min | Edit the cell: the key dialog (as K), the meter picker, or the tempo dialog (as T) |
| Double-click, or a second click, on a section's name | Rename the section and every entry that plays it |
| + / − | Plays (at 0 the entry is left out), or the tempo by 1 beat/min |
| `[` / `]` | One repeat fewer / more |
| Delete | On an entry's key or tempo: take off its own value, or its use of the section's, so it follows the current song key or tempo. On a change line's value: take it off (with neither left, the line goes). On a name: remove the row; the section is kept |
| Alt+Up / Down | Move the row up / down |
| N | The new-section form: name, meter, its own key and tempo (or the composition's), count-in. The section gets a line for every voice track, each one bar of rest, and an entry after the selected row; its bars are composed in the Section Editor (F3) |
| S | The section settings form for the selected entry's section, or the section of the selected row of the sections list, as written: name, meter, its own key, its own tempo, count-in. Enter writes what changed; the meter changes only while the section holds rests. A new key, major or minor, moves the section's notes and chord numerals with it, as the key dialog does; giving a key to a section that had none, or taking its key off, writes only the key. S then E opens the same form in the Section Editor (F3) |
| Shift+Delete | Delete the selected entry's section and every entry that plays it (asks first) |
| E | Add an entry for a section the song already has |
| K / T | The selected row's key or tempo dialog. On an entry, Up/Down chooses: Entry Key or Tempo (its own: pick the key, major or minor, or type the tempo, fractions allowed, + and − by 1), Section Key or Tempo (`use_section_key_default`, `use_section_tempo_default`; closed when the section has none; a new Section Key, major or minor, moves the section with its notes and chord numerals, and no copy of the section is made), Current Song Key or Tempo (nothing on the entry), or Song Key or Tempo from here (the key or tempo line just above the entry, written or added; the entry's own value goes). No Song Key from here on the first entry, since the start's key transposes no entry; its Song Tempo from here is the start's tempo. On the start or a change line: its key or tempo. On a section row: the section settings form, on Key or Tempo |
| `"` | Compose the entry again after itself. On a section row: asks a name, then composes a copy of the section after it, with no entry playing it yet |
| M | Leave the entry out (repeat 0), or put it back |

The settings dialog (F6, or File, Settings...): the song on the left, the
studio on the right, Tab between them.

| Key | Does |
|---|---|
| Up / Down, Enter | Choose a row; edit it (type, Enter accepts, Esc cancels). The song's numeral standard row switches between key dependent and major referential; it cannot be emptied or removed |
| T, C, P | The choice of type, clef or notes (`pitched` or `midi_note`) for the chosen track; a track with lines keeps its notes |
| L, V | Make the track the lead; name one of its voice layers (`2 Inner`) |
| Ctrl+Up / Down, N, Delete | Move the track; add a track; delete it (asks first) |
| In the studio pane | Enter edits the chosen setting (the studio's name, a port, the chosen track's output, a destination); Delete removes it (asks first) |

Undo and save:

| Key | Does |
|---|---|
| Ctrl+Z, Ctrl+Y (or Ctrl+Shift+Z) | Undo, redo any change to the score |
| Ctrl+S | Write the song file to disk |

## Watch out: where composed notes are replaced

- **B** replaces the notes of the selected bars with the lead's roots; that
  is its purpose.
- **Applying a progression** replaces the chords of the selected bars: the
  lead's in F4, the selected track's in F2 and F5.
- **K and F** (and the interval keys in F2) change the section's own key
  and transpose the notes of every pitched line with it; MIDI note tracks
  do not move. A new Section Key in F1's key dialog, or a new key in the
  section settings form (S), does the same and may change major to minor or
  back: each note moves to its scale step in the new key, and each chord
  numeral to the new key's chord on its degree. In F1, a key picked for an
  entry or a key change line, major or minor, plays the section transposed
  to that key while it is read, without changing the section.
- **In F3 an edit changes only the notes it touches** in the song text;
  comments, functions and repeat signs around them stay. A note that took
  its length, or with `/` its notes, from a note that changed is written
  out in full. An edit that would change notes around it is refused, and
  the message says to edit the bar as text (E).
- **Applying a library row, B and C still rewrite the whole line** in the
  song text: comments between that line's text lines are lost, and repeat
  signs and `euclid` come back written out. Other lines are left as
  composed.

Applying a rhythm no longer replaces composed notes: it plays the line's own
notes or chords. Only a track whose line holds nothing but rests takes the
lead's harmony.

## How a track is rendered on the staff

| Form | Rendered as |
|---|---|
| Coupled (each note with its own length, `C2:h G2`) | One staff: the notes and their values |
| Sampled (a sample source and a rhythm line) | Three rows: the source as composed, labelled "source: own, static"; the rhythm line; the staff of derived notes, in green, labelled "derived" |

| Colour | Means |
|---|---|
| Blue box | The selected note (F3) |
| Lighter blue | The selected bars |
| Faint yellow | The bars of the selected section |

## Bar editing in F3

**Status: built on 2 Dec 2026, then revised.** The keys below describe the
behaviour settled in Q6 to Q14, Q16 and Q17 under Open questions. Where
that differs from the 2 Dec build (the rests at the end of a bar, Delete, dots, the copied
tie, cut, bars inside repeats, the over-full bar, `)`), the code is still
to be changed. Keys are those of a US keyboard.

### The pattern

- **Plain key: the note. B, then a key: the bars. S, then a key: the
  section.** Shift adds to the
  selection or, on a mark, takes its second form.
- **A mark is typed as it is written in the song file:** `>` `<` `'` `_` `^`
  `~` `.`.
- **A length is its value's number:** 1 whole, 2 half, 4 quarter, 8 eighth,
  6 sixteenth, 3 thirty-second.
- **Pitch is never typed by letter.** A new note copies the selected one and
  is moved with the interval keys already built (Shift, Ctrl, Alt, Ctrl+Shift
  with Up and Down).
- **Every edit changes only the element it touches** in the song text; the
  functions, repeat signs and comments around it stay as composed.

### Moving and selecting

| Key | Does | Now |
|---|---|---|
| Left / Right | Previous / next note, round the section | Built |
| Ctrl+Left / Right | First note of the previous / next bar, round the section | Built |
| S Left / Right | Previous / next section (in the composed view, along F1's sections list) | Built |
| Home / End | First / last note of the bar | Built |
| Ctrl+Home / End | First / last note of the section | Built |
| Up / Down | Previous / next line | Built |
| Shift+Left / Right | Widen / narrow the selection note by note | Built |
| Ctrl+Shift+Left / Right | Widen / narrow the selection bar by bar | Built |

A library row applied in F3 goes to the bars the selection covers. In F2, F4
and F5, which work bar by bar, Shift+Left / Right still widens by bars.
| Esc | Back to one selected note | Built |

### Lengths

| Key | Does |
|---|---|
| 1 2 4 8 6 3 | 1 whole note, 2 half note, 4 quarter note, 8 eighth note, 6 sixteenth note, 3 thirty-second note; `.` adds a dot |
| `.` | Dots: none, one, two, three, round again |
| `-` / `=` | Half / twice as long |

A shorter note gives its time back to the rests at the end of the bar; a
longer one takes time from them, and overfills the bar when they run out
("What the bar does", below).

### Inserting and deleting

| Key | Does |
|---|---|
| `"` Right | Insert a copy of the selected note after it (same pitch or chord, length, marks and tie); it becomes the selected note. The notes after it move later, taking the time from the rests at the end of the bar. On a bar's last note, the copy goes at the start of the next bar, which must exist |
| `"` Left | The same, before the selected note. On a bar's first note, the copy goes at the end of the bar before, which must exist |
| R | Rest to note, note to rest, same length (built). The only key that turns a note into a rest. On a bar drawn as `%`, R first renders its notes and drops the sign; other note keys there are refused until then |
| D, or Backspace | Delete the selected notes or function: the notes after them move earlier, and the freed time joins the rests at the end of the bar. Backspace then selects the note before |
| Shift+Delete | Delete the section (built, asks first) |

`"` is pressed and released, then the arrow: it waits for the arrow as B
does, and Esc or any other key ends it.

On a sampled line, `"` Right inserts a rhythm element (`?:q`) on the rhythm line.
Composing the sample source note by note is left to F5.

### Composing into empty bars

- **A new bar is rests:** one rest when one value fills the bar (a whole
  rest in 4/4, a dotted half in 3/4); in 5/4 a whole rest and a quarter.
- **Every voice track has a line in every section**, so every track is
  rendered in every section, silent or not, as in a band score. A new
  section gets a line for each voice track, and a track added in the
  settings gets one in every section. When the editor reads a song in
  which a section lacks a voice track's line (a song opened, or reloaded
  after an edit by hand), it adds the line without asking. An added line
  is rests throughout the section, and reaches the file with the next
  Ctrl+S.
- **A length on a rest splits it:** 4 on a whole rest leaves a quarter rest,
  and the rest of the bar is padded with rests after it.
- **R turns the rest into a note** of its length: the lead's chord root
  there on a single-note track, placed by the clef as a chord's lowest note
  is (Song Notation, section 4), the chord on a chord track. Where the lead
  has no chord (a new section, or the lead itself before it has any), the
  section's tonic: the I chord on a chord track, its root on a single-note
  track, placed the same way, and on a MIDI note track, which has no key, the note on the clef's
  middle line. Then the interval keys move it.
- So a bar is composed left to right: a length, R, a pitch move, Right to the
  next rest, and again. `"` Right copies the note just made, for a run of notes.

### Bars

The bar keys act on every line of the section: press B, then the key.

**Inserting bars**
- Plain bars: B I Left inserts a bar of rests before the selected bar; B I Right inserts one after. The arrow may be pressed again (B I Right Right inserts two bars); the other arrow then takes the last bar added back.
- Repeated bars: the same keys; the new bar is in the repeat. At the repeat's first bar (B I Left) or last bar (B I Right) it asks: % inside the repeat, Enter outside.
- The section's start or end: B I Home / B I End insert a bar of rests there, a plain bar, outside any repeat.

**Deleting bars**
- Plain bars: B D.
- Repeated bars: B D deletes the bar from the repeat. Deleting the repeat's only bar deletes the repeat.

**Duplicating bars**
- Plain bars: B `"` duplicates the selected bars after themselves.
- Repeated bars: B `"`; the copies are in the repeat.

**Moving bars**
- Plain bars: B Left moves earlier; B Right moves later.
- Repeated bars: B Left / Right, inside the repeat; not across a repeat sign.

### Copy, cut and paste

| Key | Does |
|---|---|
| Ctrl+C | Copy the selected notes or bars of the selected line; refused, like any edit, in a view of an entry whose key is the other mode |
| Ctrl+X | Copy them, then remove them as D does (B D for bars) |
| Ctrl+V | Paste: copied bars replace as many bars from the selected bar on; copied notes go in after the selected note and the notes after move later, and a bar that overfills is over full ("What the bar does") |

What is copied follows the keys used to select: a selection made with
Ctrl+Shift+Left / Right is bars, one made with Shift+Left / Right is notes.

Paste works into another line, another section or another song open later.
Notes are pasted as composed, by their names, whatever the new section's key.
Chords pasted into a single-note line become their roots, as B R does (Q5).
Copying also puts the notes on the system clipboard as song text
(`C2:q G2:q A2:h`), for a text editor.

### Marks

| Key | Does | In the file |
|---|---|---|
| `>` | Accent, marcato, none | `>` `>>` |
| A | The same (built) | |
| `<` | Softer, still softer, none | `<` `<<` |
| `'` | Staccato on / off | `'` |
| `_` | Legato on / off | `_` |
| `~` | Tie to the next note on / off, across a barline too | `~` |
| O | Octave annotation at the selected note: none, `+8va`, `-8va`, `loco` | `+8va` |

A mark on several selected notes is set on all of them, or taken off all of
them when every one has it. `>` and `<` have three steps: they take the step
after the first selected note's and set it on all. An octave annotation (O)
is the print sign: every note after it stays where it is written and sounds
an octave away, until the next annotation, as in standard notation. To move
a chord itself an octave, use Alt+Up / Down.

### Functions

| Key | Does |
|---|---|
| `(` | Wrap the selected notes in a function, chosen along the bottom of the screen: `trp`, `fitQ`, `fitE`, `fitH`, `fitW`, `fitBar`, `euclid` (asks hits and steps). The notes keep their pitches; the function fits their lengths. Like a note, the function takes time from the rests at the end of the bar, and overfills the bar when they run out |
| E | Edit the selected element as text, in the song's notation (`G4:q.>`, `trp(C4:q E4:q G4:q)`), one element or several in its place. Enter writes it: shorter, the bar's end fills with rests; longer, the bar is held over full. On a note inside a function, the whole function, which must fit the bar. Text that does not read stays to fix, with the reason under it. Esc drops it |

Left and Right step into a function and through its notes, as through any
other notes. The staff renders the function as its text (Editor Draft, Q5).
A function is never turned back into plain notes: each of its notes plays at
its own instant, and the song file keeps the function. Delete removes a
function as it removes a note; E changes its text.

### Repeats

| Key | Does |
|---|---|
| B % | Put repeat signs around the selected bars (`\|%` … `%\|`, twice), or take them off when the selection is a repeat group |
| B − / B + | One play fewer / more of the repeat group the selection is in (`\|%3`) |
| B / | The selected bars play the bar before them again, in this line only. Each bar is drawn as the one-bar repeat sign (`%` in the song text), steps as one place under Left / Right, and follows the bar before it when that bar is edited. Refused on a section's first bar, and on the first bar inside or after repeat signs. R on such a bar first renders its notes and drops the sign |

Entry repeats are not changed from F3.

### What the bar does

- **Notes take their time from the rests after the last note of the bar.**
  A new bar is all rests. A note made longer, inserted or pasted, or a
  function wrapped, takes its time from those rests; the notes after it move
  later. Rests between notes are never touched, since taking them would
  change the music.
- **Delete on a rest after the last note** removes it: the rests before it
  stay, and the time from there to the end of the bar is written again on
  the beat (`r:q r:q r:e r:e r:q`, Delete on the first eighth rest, gives
  `r:q r:q r:h`).
- **A bar is padded at its end.** After a delete or a shorter length, the
  notes after move earlier and the time left at the end of the bar is filled
  with rests written on the beat, as a score writes them (after a quarter on
  beat 1 of 4/4: `r:q r:h`, never `r:h.`), so the song file stays valid and
  the next bar does not move.
- **An overfull bar is held in the editor, never written.** When the rests
  at the end run out, the notes past the bar's normal end are drawn in red
  and can still be selected, shortened, moved or deleted. The song file keeps
  the bar as it was until the bar fits again, so the song still loads and
  plays. The header says `Bar 3 is over by a quarter note`.
- **A bar widens when its elements would overlap** at the current zoom, an
  overfull bar or any other; the bars after it move. Bar widths on screen
  are for reading, not timing.
- **Editing a bar ends in a properly formed bar.** While a bar is over
  full, the editor says what is wrong. Leaving it asks:
  - X cuts the notes past the bar's end;
  - U undoes the changes to the bar;
  - Esc keeps editing. Ctrl+Z undoes the last action.
- **Every change is one step for Ctrl+Z.**

### Colour, in the same round

- Non-diatonic notes (outside the key; in a minor key, natural minor with
  its raised 6th and 7th) are drawn in a soft violet on the staff, accidentals included
  (EFS-1.9a). Notes of a `notes midi_note` track never are.
- Many colours did not show as chosen (Jim, 1 Dec 2026). A likely cause is
  found and fixed; see Q19.

### Not in this proposal

Voice layers above 1, dynamics lines, cue lines and the meter control
pattern: each needs its own rows on the staff first. Changing a section's
meter when it has music. Composing a sample source note by note.

## Open questions

**Q1 (CLOSED, Jim, 1 Dec 2026):** May an overfull bar be held in the
editor and not written to the song file until it fits?
- **Conclusion:** yes, option (a). An overfull bar is never written to the
  file. The editor widens the space between its barlines and draws the notes
  past its normal end in red, so they can be edited.
- Context: Editor Draft says every edit is written as song text and read
  back, so the file always loads. An overfull bar does not load.
- Options: (a) hold it in the editor, as proposed, the file keeping the last
  good bar; (b) write the extra notes into the next bar, pushing the rest of
  the line along, as engraving programs do; (c) refuse an insert or a longer
  length that does not fit.
- Recommendation: (a), which is what Jim described. (b) changes bars that
  were not touched.
- Raised: Claude, proposing bar editing, 1 Dec 2026.

**Q2 (CLOSED, Jim, 1 Dec 2026):** Shift+Left / Right selects bars today,
and the library applies to the selected bars. May it select note by note in
F3, with Alt+Shift+Left / Right selecting bars?
- **Conclusion:** yes. Shift+arrow extending the selection by the unit
  edited is the usual convention: note by note in F3, bar by bar in the
  modes that edit bars. The library applies to the bars the selection
  covers.
- Context: deleting, marking and wrapping several notes in a function need a
  selection of notes, and Alt for the bar keeps one pattern.
- Options: (a) as proposed, in F3 only; (b) in F3 and F5; (c) keep bars on
  Shift, and give notes another key.
- Raised: Claude, proposing bar editing, 1 Dec 2026.

**Q3 (CLOSED, Jim, 4 Dec 2026):** How are a short bar's rests written?
- **Conclusion:** as standard notation writes them, so the rests show the
  beat; the song file holds those rests and the staff draws them. The rests
  finish the beat they start in, then take whole beats; beats join into
  one rest only from a strong beat (in 4/4 a half rest on beats 1–2 or 3–4,
  never across beat 3); no dotted rest in simple time unless it fills the
  bar; in 6/8, 9/8 and 12/8 the beat is a dotted quarter. An empty bar is
  one rest when one value fills it; in 5/4 or 7/4 it is the longest values
  in turn (`r:w r:q`), not a rest on every beat. After an eighth on beat 1
  of 4/4 the bar is `r:e r:q r:h`.
- Earlier conclusion (1 Dec 2026), replaced: the fewest rests, dotted
  values included, no rule of beats. Its aim was to keep a bar from being
  cluttered with small rests, but it wrote rests no score writes (`r:h..`
  after an eighth).
- Context: padding fills the end of a bar with rests.
- Options: (a) the fewest rests, each starting on a beat of the meter (a
  bar of 4/4 short by a dotted half after beat 1's quarter gets `r:q r:h`);
  (b) one rest per beat; (c) one rest of the whole remaining time when a
  plain or dotted value fits it.
- Recommendation: (a), as printed music does.
- Raised: Claude, proposing bar editing, 1 Dec 2026.

**Q4 (CLOSED, Jim, 1 Dec 2026):** The mark keys (`>` `<` `'` `_` `^` `~`
`%` `{` `}`) are where a US keyboard has them. Is that the keyboard in use?
- **Conclusion:** a US keyboard. Localization is not an objective of the
  project, and is not started from one detail.
- Context: on other layouts these characters sit on other keys, and some
  need AltGr.
- Options: (a) bind them by the character typed, so any layout works; (b) by
  the key's place, so the US places hold everywhere.
- Recommendation: (a).
- Raised: Claude, proposing bar editing, 1 Dec 2026.

**Q5 (CLOSED, Jim, 1 Dec 2026):** What does a paste do between lines of
different kinds?
- **Conclusion:** as proposed below.
- Context: copied notes may be pasted into a line whose track takes other
  notes.
- Options, as proposed: pitched notes are carried as intervals, so they keep
  their scale steps in the new section's key; into a `notes midi_note` line
  they become the note names they sound as in the section copied from, and
  the reverse; chords pasted into a single-note line become their roots, as
  B does; into a sampled line's rhythm line only the lengths and marks go.
- Alternative: refuse a paste between lines of different kinds, with a
  message.
- Raised: Claude, proposing bar editing, 1 Dec 2026.

Q6 to Q19 come from building bar editing on 2 Dec 2026 (branch
`f3-editing`). Where this cheat sheet left a behaviour open, Claude chose
one so the editor could be built. Each question states the issue, what was
built, the other options and what each means while composing, and why the
choice is Jim's. Rewritten 4 Dec 2026; Jim's notes of 4 Dec are kept as he
wrote them.

**Q6 (CLOSED, Jim, 4 Dec 2026):** When a note is made longer, or a
note is inserted or pasted, where does the extra time in the bar come from?
- **Conclusion:** from the rests at the end of the bar only, the bar's rest
  pool: a new bar is all rests, time to be given to notes. Notes after the
  change move later; rests between notes are never touched, since taking
  them would change the music. When the pool runs out the bar is over
  full, and the musician decides what to delete. Delete removes the
  selected elements: the notes after them move earlier and the freed time
  returns to the pool at the end of the bar. R alone turns a note into a
  rest and back. Delete not working in testing is a bug.
- The issue: a bar of 4/4 holds four quarter notes of time. Making a note
  longer (a length key, `=` or `.`), inserting a copy with I, or pasting
  notes adds time, so something in the bar must give way, or the bar
  becomes over full. This cheat sheet's "Lengths" section says only "a
  longer one may overfill it", and "What the bar does" says an over-full
  bar is held in the editor (Q1). Neither says whether the rests after the
  note give way first.
- Example: bar 1 is a quarter note C on beat 1, then a dotted half rest.
  The musician presses I to add a second C.
- Option (a), as built: the time is taken from the rests after the note in
  the same bar, nearest first; any notes between them move later. In the
  example, bar 1 becomes two quarter-note Cs and a half rest, and is still
  full. The bar goes over full only when those rests are not enough.
  Meaning: composing left to right into a bar of rests needs no clean-up.
  But notes after the change move to later beats: in a bar of quarter
  notes C D E and a quarter rest, making C a half note moves D to beat 3
  and E to beat 4.
- Option (b): the bar always goes over full; no rest is touched. In the
  example, two Cs and the dotted half rest, over by a quarter note, the
  extra rendered in red until the musician shortens or deletes the rest.
  Meaning: nothing moves unless asked, but every insert into a bar of
  rests takes a second step.
- Option (c): overwrite, as notation programs such as MuseScore do when a
  note's length is changed: the longer note covers whatever follows it,
  notes or rests, and the notes it covers are shortened or removed;
  nothing after it moves. I and paste would still push, as in (a).
  Meaning: later notes keep their beats, but lengthening a note can
  remove notes already composed.
- Why Claude cannot settle it: it is how the musician wants composing to
  behave, keeping later notes on their beats or keeping every note
  composed, and no document states it.
- Raised: Claude, building bar editing, 2 Dec 2026.
- Dec 4 Jim: The software should shorten rests at the END of the current
  bar and leave any other rests as they are; taking the "closest" rest 
  means the software has changed the music.  An initialzed bar is full of
  rests and treated as time to be allocated to notes.   Inserting notes
  dimishes the "rest pool" at the and of the bar.   Overextending a measure
  means that the human can then decide what to delete.  Note that this 
  means there must be a delete key not just the ability to change a note
  to a rest and vice versa. I didn't find a working delete key in testing so
  this could be just a bug or missing feature.
**Q7 (CLOSED, Jim, 16 Dec 2026):** When a length key (1 2 4 8 6 3)
is pressed on a dotted note, does the note keep its dot?
- **Conclusion:** no, option (a): 4 on a dotted half note composes a
  quarter note; `.` adds a dot.
- 16 Dec Jim: option (a). With option (b), entering a quarter note after a
  dotted half note in 3/4 took 4 and then `.` three times.
- The issue: on a dotted half note, pressing 4 can give a plain quarter or
  a dotted quarter. The "Lengths" section does not say which.
- Option (a): 4 makes a dotted half note a quarter note, with no dot;
  `.` adds a dot.
- Option (b): keep the dot, so a dotted half becomes a dotted quarter;
  `.` cycles round to no dot. Meaning: one key press when changing
  between dotted values.
- Why Claude cannot settle it: a choice of working style. Jim's note below
  answers (b); the question closes on his confirmation, and the editor is
  then changed to keep the dots.
- Raised: Claude, building bar editing, 2 Dec 2026.
- Dec 4 Jim: keep the dots

**Q8 (CLOSED, Jim, 4 Dec 2026):** When I inserts a copy of a tied
note, does the copy carry the tie (`~`) too?
- **Conclusion:** yes, option (a): I copies everything on the selected
  note, its marks and its tie included.
- The issue: I puts a copy of the selected note right after it, so the
  selected note's tie now leads into the copy, not into the note it was
  tied to. Example: a quarter-note C tied to a quarter-note C on the next
  beat, heard as one half note. The musician selects the first C and
  presses I.
- Option (a), copy everything, the tie included (Jim's note below): C~ C~
  C. All three are tied and heard as one C held for three beats; the copy
  lengthens the held note but is never heard as a new note.
- Option (b), as built: copy without the tie: C~ C C. The first C ties into
  the copy (heard as one half note), and the C it was tied to is played
  again as a new note.
- Why Claude cannot settle it: Jim's note answers (a); the old question
  left out what each option sounds like. If (a) is what is wanted, the
  question closes with (a).
- Raised: Claude, building bar editing, 2 Dec 2026.
- Dec 4 Jim: "Does I copy the tie"; this is english???? Answer copy whatever
  has been selected. Clearly this includes any marks and why woud a tie be
  a special case.

**Q9 (CLOSED, Jim, 4 Dec 2026):** Is the widening rule for an
over-full bar the rule for every bar on the staff?
- **Conclusion:** yes, option (a). Bars keep consistent widths for easy
  reading, but any bar whose elements would overlap at the current zoom is
  rendered wider, and the bars after it move. A bar's width on screen is
  not timing.
- The issue: Q1 settled that an over-full bar is held in the editor with
  the notes past its end rendered in red, and "What the bar does" says the
  space between its barlines widens to show every note. The build does
  not widen it: it squeezes all the notes into the bar's usual width and
  renders a red line where the bar should end, so the bars after it do
  not move. That reason does not stand: Jim's note below says the bar
  widens when its notes would overlap at the current zoom, and the bars
  after it move.
- What is left: the same overlap can happen in a bar that is not over
  full, such as a bar of thirty-second notes at a small zoom.
- Option (a): one rule for every bar: any bar whose notes would overlap
  at the current zoom is rendered wider, and the bars after it move.
- Option (b): only the over-full bar widens; a full bar keeps the usual
  width even if its notes overlap.
- Why Claude cannot settle it: Jim's note speaks of the held bar; (a)
  extends it to every bar, which changes how the staff is rendered
  everywhere.
- Raised: Claude, building bar editing, 2 Dec 2026.
- Dec 4 Jim: It is shown to fit the extra notes; the bar may need to be
  wider if the rendered elements within it overlap (kind of obvious); what
  is the actual question here? Also obvious the other bars shift; bar on 
  screen rendering is NOT a timing control and relative widths being 
  consistent is a convenience and an objective for easy reading; however 
  of course if elements do not fit within the bar at the given zoom scale
  then the bar will need to be wider.    

**Q10 (CLOSED, Jim, 4 Dec 2026):** While a bar is over full, which
actions stop and ask the musician to resolve it first?
- **Superseded (13 Dec 2026):** leaving an over-full bar asks X (cut the
  notes past the bar's end), U (undo the changes to the bar) or Esc (keep
  editing), as the Editor Keys Cheat Sheet says. The conclusion below is
  kept as history.
- **Conclusion:** editing a bar must end in a properly formed bar. While
  it is not, the editor says what is wrong (`Bar 3 is over by a quarter
  note`) and does not move away from the bar; there is no three-choice
  prompt. Inside the bar the musician keeps editing, may delete the whole
  bar, and Ctrl+Z undoes the last action.
- The issue: an over-full bar exists only in the editor; the song file
  still holds the bar as it was before it overfilled (Q1), and playback
  plays that old bar. "What the bar does" says leaving an over-full bar
  asks three choices (keep editing, cut the notes past the end, or drop
  the changes to the bar), and names three ways of leaving it: Ctrl+Left
  / Right to another section, another mode, and saving. Many other actions
  either move away from the bar or change the song file, and the cheat
  sheet does not say whether they ask too.
- Option (a), as built: every action that moves away from the bar or
  changes the song file asks: the three above, plus moving to another
  track (Up / Down or a click), selecting a bar or note in another
  section, K and F (section key), C, B, N, applying a library row, and
  Ctrl+Y (redo). Meaning: a held bar is never lost by accident, but the
  question comes up often; clicking another track just to look at it
  asks.
- Option (b): only actions that change the song file ask (saving, K, F,
  C, B, N, applying a library row, redo). The musician may move to other
  tracks and sections to look and listen; the held bar stays red until
  they come back. Meaning: fewer interruptions, but a held bar can be
  forgotten, and playback meanwhile plays the old bar.
- Why Claude cannot settle it: how often the editor interrupts the
  musician is the musician's call, and the cheat sheet names only three
  cases.
- Built, with no question unless Jim objects: Ctrl+Z steps back through
  the changes to the held bar; quitting counts a held bar as unsaved; the
  bar keys, O, `(` and E do nothing while a bar is held, and the message
  line says "Make it fit first". Cutting keeps the part of a note that
  falls inside the bar when that part is a plain or dotted value.
- Raised: Claude, building bar editing, 2 Dec 2026.
- Dec 4 Jim: Ask me a question and I will answer you.   What do you mean "What counts"
  how am I supposed to infer the meaning of this; it is followed by a series
  of fact statements without stating the issue or implications.
- Dec 4 Jim Second Response: I still dont know what you mean  - you say "every
  action .. that moves away from the bar or changes the song asks: "the three above""
  Seriously what are you referring to. Let's simplify this the broken bar
  must be resolved before it may be navigated away from.   The delete bar function
  is still available since that may be a common way to delete a bar
  that has become into an error state. Going backwards in the history state
  simply does what it is supposed to do and undoes the last action. 
  This whole question is still verbose and riddled with detail that clouds
  what the option and implications are.  MY ANSWER IS SIMPLY: EDITING 
  A BAR IS AN OPERATION THAT MUST RESULT IN A PROPERLY FORMED BAR.  wHILE
  EDITTING VARIOUS "ERROR STATES" ARE COMMUNICATED TO THE HUMAN SO THAT
  THEY CAN RESOLVE THEM (ALL THE SHORT BY DURATION AND OVER BY DURATION, ETC 
  MESSAGES)

**Q11 (CLOSED, Jim, 4 Dec 2026):** Do pasted notes replace the
notes from the selected note on, or go in after it?
- **Conclusion:** option (b), insert and shift, as built: pasting over
  notes irritates. A bar that overfills is resolved by selecting and
  deleting the extra notes (Q10). Whether a copy is bars or notes follows
  the keys used to select. Cut (Ctrl+X) copies, then removes, as Delete
  does (Q6). A chord pasted into a single-note line keeping its lowest note
  instead of its root is a bug.
- The issue: Jim's note below says "notes paste over notes, bars over
  bars". Bars already do: pasted bars replace as many bars from the
  selected bar on. Notes do not: this cheat sheet's "Copy, cut and paste"
  table, and the build, put pasted notes in after the selected note and
  push the rest of the bar later (taking time from rests, Q6, or holding
  the bar over full). "Paste over" reads as replace, so the table or the
  note must change.
- Option (a), replace: the pasted notes take the place of the notes and
  rests from the selected note on, for as long as the pasted notes last;
  nothing after them moves. Example: two eighth notes copied, a quarter
  rest on beat 3 selected: the eighths fill beat 3. Pasted notes that run
  past the bar's end make it over full, as Q1 settled.
- Option (b), insert, as built: the pasted notes go in after the selected
  note, and the notes after move later.
- Why Claude cannot settle it: Jim's note and the cheat sheet disagree.
- Also from Jim's note, to change without a question: the build decides
  bars or notes by where the selection starts and ends. It will instead
  follow the keys used: a selection made with Alt+Shift+Left / Right is
  bars, one made with Shift+Left / Right is notes.
- A defect, not a question: chords pasted into a single-note line keep
  their lowest note, but Q5 settled that they become their roots, as B
  does. For an inverted chord these differ; to be fixed.
- Raised: Claude, building bar editing, 2 Dec 2026.
- Dec 4 Jim: Use Option B - Insert and shift.  Pasting over other notes
  is a source of irritation. The handling above for overfull bars gives
  the person a chance to quickly select the extra notes/rests and delete
  them. 

**Q12 (CLOSED, Jim, 4 Dec 2026):** May bars be added, removed,
duplicated or moved inside repeat signs?
- **Conclusion:** yes, option (b): bars may be added and deleted inside a
  repeat group, and the section's other lines are adjusted to match. A new
  bar on a sample source line takes the clef's default note, never a copy
  of the bar before: on a pitched track the tonic (`P1`) at the line's
  `tonic_octave`; on a MIDI note track the note on the clef's middle line
  (B4 treble, D3 bass). The musician copies another source bar in if
  wanted.
- The issue: the bar keys (Alt+I add a bar, Alt+Delete remove, Alt+D
  duplicate, Ctrl+Alt+Left / Right move) act on every line of the section
  at once, since a section's bars are the same in every line. The build
  refuses them on bars inside repeat signs: the key leaves the song
  unchanged, and the message line says "take them off first (%)". To add
  a bar inside a repeated passage, the musician removes the repeat signs,
  adds the bar, and puts the signs back. Example: bars 3 and 4 between
  repeat signs, played twice; Alt+I on bar 3.
- Option (a), as built: refuse. Meaning: three steps for a common edit,
  but a repeat group never changes without the musician seeing it.
- Option (b): the bar keys work inside the group. In the example, a new
  bar after bar 3 is inside the group and plays each time through;
  removing the last bar of a group removes its signs too. Meaning: one
  step, as for any other bar.
- Why Claude cannot settle it: the "Bars" section does not mention repeat
  signs.
- Other refusals, with no question unless Jim objects: the bar keys do
  nothing in a section with a `meter_control` line, which is left out of
  this proposal ("Not in this proposal"); the last bar of a section
  cannot be removed. `{` and `}` (plays of a repeat group) and `%` (signs
  off) do nothing unless every line of the section has the same repeat
  group, since a line that composes those bars out in full would fall
  out of step.
- Built, with no question unless Jim objects: a new bar on a sample
  source line copies the chords of the bar before it, since a sample
  source cannot hold rests. A new bar on a dynamics line is a whole rest;
  a following dynamics element that took its length from the bar before
  may then read differently, in which case the song file check refuses
  the edit with a message, and nothing is lost. Dynamics lines come in
  stage 3 of Dec 2 Findings.
- Raised: Claude, building bar editing, 2 Dec 2026.
- Dec 4 Jim: Enable inserting and deleting bars within a repeat; 
  adjust other lines to match.   Sample lines Raises question:
  how are sample lines initialized (since they cannot contain rests)?. 
  I believe sample lines should be initialized to the default note
  from the clef; this way there is always a default; now new bars
  always use the default NOT THE PRIOR BAR.  User then can copy
  and paste from any other sample source bar.

**Q13 (CLOSED, Jim, 4 Dec 2026):** When wrapping notes in a
function makes the bar longer, is the bar held over full or the wrap
refused?
- **Conclusion:** option (a). A function is entered as a note is: it takes
  time from the rest pool at the end of the bar (Q6), and when that is not
  enough the bar is over full and widens until the musician resolves it
  (Q9, Q10). It is not a special case.
- The issue: `(` wraps the selected notes in a function (`trp`, a `fit`
  function, `euclid`). A `fit` function can change how long the notes
  last; `fitH` on three quarter notes makes them last a half note, and
  `fitW` makes them last a whole note, which may no longer fit the bar.
  The build refuses a wrap that would make the bar longer, with a
  message. Jim's finding in Dec 2 Findings is that entering a function
  gave errors where the bars should have widened while the function is
  edited, and Dec 2 Findings asks for functions to work that way.
- Option (a): the bar is held over full and rendered wider, as for any
  note made longer (Q1, Q9), until the musician makes it fit.
- Option (b), as built: refuse.
- Why Claude cannot settle it: Dec 2 Findings points to (a), but functions
  are not specified yet; this question records that (b) was built and
  should change.
- Built, with no question unless Jim objects: the selected notes must lie
  in one bar and have no ties; `fitBar` and `euclid` need the whole bar
  selected; the bar's time left over after the function is filled with
  rests.
- Raised: Claude, building bar editing, 2 Dec 2026.
- Dec 4 Jim: Just follow the overfull bar rule - the function is added
  just as it were a note. This should not have been a special case - the
  answer is to to let the person enter the function and then consume 
  spaces at the end of the bar and then widen the bar to support editing
  and resolution, per above.

**Q14 (CLOSED, Jim, 4 Dec 2026):** When `)` unwraps a triplet, what
lengths do its notes get?
- **Conclusion:** none of the options: a function is never replaced by
  plain notes. Functions exist for rhythms standard notation struggles
  with; each note plays at its exact instant, the staff renders the
  function, and the song file composes it as the function. The `)` key
  (unwrap) is removed. A function is removed with Delete, like a note
  (Q6), and its text is changed with E. The unwrap rule came from this
  cheat sheet's "Functions" table, proposed by Claude on 1 Dec 2026.
- The issue: `)` removes a function and leaves its notes as plain notes.
  A triplet plays three notes in the time of two: `trp(q q q)` is three
  quarter notes in the time of a half note. Plain notes cannot keep that
  rhythm, since a third of a half note is not a plain or dotted value, so
  the rhythm must change somehow.
- Option (a), as built: each note keeps the value it is composed with:
  three plain quarter notes, lasting a dotted half instead of a half. The
  extra quarter note of time comes from the rests after them (Q6), or the
  bar goes over full.
- Option (b): the notes share the triplet's half note of time in the
  nearest plain values, such as a quarter and two eighths. The bar keeps
  its length; the rhythm is approximated.
- Option (c): `)` refuses on a triplet, and the musician recomposes the
  notes or edits the triplet as text (E).
- Why Claude cannot settle it: every option changes the rhythm, and which
  change surprises the musician least is the musician's call. The same
  choice applies to a `fit` function whose notes last no plain or dotted
  value; the build refuses those, as in (c).
- Raised: Claude, building bar editing, 2 Dec 2026.
- Dec 4 Jim: The whole point of the functions is to enable rhythms that
  standard notation struggles with.   The point of the nano second clock
  is that notes can be placed at any instant.   The function DOES NOT
  REMOVE ITSELF AND REPLACE IT WITH PLAIN NOTES (THIS IS AN ERROR WHEREEVER
  THAT RULES WAS WRITTEN).   A PRIMARY design objective for this software
  is to blend traditional scoring with software enabled unusual timing and 
  to make that easy by expressing the intent through the functions. The
  function is even rendered on the staff and IS NOT REPLACED BY STANDARD
  NOTES. So in your example the q's would be set at their instant. The 
  song file must also write the function - just like it does today.

**Q15 (CLOSED, Jim, 4 Dec 2026):** When an edit changes a note, may
the editor compose that note in full in the song file, even where Jim
composed it in a short form?
- **Conclusion:** the short forms are removed from the song notation:
  explicit over inferred. On a song line every element composes its own
  length (none carried from the element before); the colon is always
  written; dots end the duration (`r:h.`, `P5:q.`). `/` repeats a chord
  only, as slash notation does in standard lead sheets, to save repeating
  the chord symbol and to keep the rendering uncluttered; it is never used
  at note level or on a rhythm line. A rhythm line names its elements
  `?:duration` (`| ?:q ?:q ?:h |`): `?` stands for the sample function,
  and is left room for modifiers later (sample and hold, track and hold).
  Functions stay: they are functionality, not short forms, and `trp` is
  its own function (a triplet condenses into any duration, not only a
  half note). Today's functions are placeholders until a sprint on
  functions; the equal-parts form (`fitH(D2 F1 A1)`) stays until then.
  The rhythm library keeps its own notation (`q. e hr`), since it never
  names what is played; its review stays deferred. Song Notation is kept
  current with these changes now.
- The issue: the notation lets a note leave its length off (taking the
  previous note's length) or be composed short (`P5q`). After an edit,
  the build composes the changed note in full (`P5:q>`), so the song file
  reads differently from how it was composed, though it plays the same.
  Only the changed note is affected.
- Option (a), as built: compose the changed note in full. Meaning: the
  editor need not work out which short form was used, and a note never
  changes length by accident because the note before it changed.
- Option (b): keep the short form the note was composed in, wherever it
  still gives the same music.
- Why Claude cannot settle it: it is about how Jim's song files read.
- Built, with no question unless Jim objects: a note inside a function or
  given by `euclid` keeps the function's text; its pitch and marks can be
  changed, its length cannot (see Q13 for how functions are to be edited).
- Raised: Claude, building bar editing, 2 Dec 2026.
- DEc 4 Jim: - I am more than happy with doing away with (removing) all 
  the short composition notations since they all represent "special cases"
  leading to bugs and / or misunderstanding and unwanted suprises.  Can
  we simplificy the notation and the software - yes.   I strongly prefer
  explicit and obvious over inferred and gain the advantages of simpler
  software, simpler UI, simpler understanding over saving a little notation.
  So this is a big change: Just get rid of any of the silly short forms
  introduced. I did not introduce at any time the notation P5q; this was
  brought in by Claude and I just lived with it as noise to be dealt with 
  later. Now the implications are happening and we should clean up by
  removing them.  Special cases are looked at poorly by me. 
- Still to settle (Claude, 4 Dec 2026): which short forms go, and when.
  Candidates: a length left off (carried from the element before, across
  barlines); the colon left off after a pitch, bracket, `r` or `/`
  (`P5q`); `/` (the same again); a `fit` function whose elements leave
  their lengths off (equal parts); `trp(…)` as the short way to write
  `fitH(…)`; `r` and dots in either order in the rhythm library (`hr.`,
  `h.r`). The change is to the notation, so it may belong to the Song
  Notation rewrite rather than come sooner.

**Q16 (CLOSED, Jim, 4 Dec 2026):** Does O move only the selected
notes an octave, or every note from the selected one on?
- **Conclusion:** option (a), as in standard notation: the annotation
  moves every note after it until it is changed.
- The issue: in the song file an octave annotation (`+8va`, `-8va`) is not
  a mark on one note: it moves every note after it an octave, until the
  next annotation; `loco` ends it. The "Marks" table lists O beside marks
  that act on one note, which suggests O acts on the selected notes only.
- Option (a), as built: O puts the annotation before the selected note,
  cycling none, `+8va`, `-8va`, `loco`. Every note after it moves, to the
  end of the line or the next annotation. Meaning: one key press can move
  the rest of the line; the musician ends it with a second O and `loco`.
- Option (b): O puts `+8va` (or `-8va`) before the first selected note and
  `loco` after the last, so only the selected notes move, as a printed 8va
  bracket does. Meaning: the effect stays within the selection.
- Why Claude cannot settle it: the notation defines the annotation; how
  the key should use it is the musician's call.
- Raised: Claude, building bar editing, 2 Dec 2026.
- Dec 4: Option a is how +-8va works in standard notation; I do not understand
  why this is a question.   The octave modifier modifies all notes until
  it is changed. You are confusing where something is recorded in a table
  with the understanding of what the O is to do?  How would it work otherwise
  if piecemeal by note?

**Q17 (CLOSED, Jim, 4 Dec 2026):** When the selected notes have
different accent levels, what does `>` (or `<`) set them to?
- **Conclusion:** option (a): the next step after the first selected
  note's step, set on all of them.
- The issue: "Marks" says a mark on several selected notes is set on all
  of them, or taken off all when every one has it. That fits the on / off
  marks (staccato, legato, tie). Accent and softer have three
  steps (none, accent, marcato; none, softer, still softer), and the
  selected notes may be on different steps.
- Option (a), as built: the next step after the first selected note's
  step, set on all.
- Option (b): the next step after the highest step among the selected
  notes, set on all.
- Recommendation: (a); the musician sees the first note's mark and
  predicts the result from it.
- Why Claude cannot settle it: the cheat sheet covers only the on / off
  marks.
- Built, with no question unless Jim objects: rests in the selection are
  skipped.
- Raised: Claude, building bar editing, 2 Dec 2026.
- Dec 4 Jim; Option A.  This was resolved already in the text player
  so why is it now raised again.

**Q18 (CLOSED, Jim, 4 Dec 2026):** Which octave does a new line get
(its `tonic_octave`)?
- **Conclusion:** the default Song Notation, section 4 gives: the tonic
  nearest the middle line of the clef's staff. This was never open; the
  question came from the code adding `tonic_octave` late, when a line's
  first note is composed.
- The issue: composing the first note on a track that has no line in the
  section makes the editor compose the line, and a line needs a
  `tonic_octave`: the octave of the key's tonic, from which its intervals
  become pitches. "Composing into empty bars" says "at the clef's
  default".
- As built: Song Notation, section 4 gives the default for any new line:
  the tonic nearest the middle line of the clef's staff. In C major on the
  bass clef that is C3, next to D3 on the middle line.
- Nothing to choose: the build follows Song Notation and no document
  disagrees. Claude recommends closing.
- Raised: Claude, building bar editing, 2 Dec 2026.

**Q19 (CLOSED, Jim, 4 Dec 2026):** Why did many colours not render as
chosen on Jim's screen?
- **Conclusion:** the renderer took a frame format that is not sRGB; it now
  always renders in an sRGB format, and the colours render as chosen on
  Jim's screen.
- Found: every colour is given in linear light and needs the frame
  rendered in an sRGB format to look as chosen. The renderer took the
  graphics driver's default format, which on some drivers is a plain one
  (`Bgra8Unorm`); then every colour renders darker and greyer, and a
  faint see-through colour turns grey, as Jim saw.
- Fixed: the renderer now always renders in an sRGB format. Dec 2
  Findings records that the fix works on Jim's screen.
- Nothing to choose: Claude recommends closing.
- Raised: Jim, trying the editor, 1 Dec 2026.

**Q20 (CLOSED, Jim, 4 Dec 2026):** Does every voice track have a line in
every section?
- **Conclusion:** yes. A new section gets a line for every voice track
  (voice layer 1): whole rests through the section's length, with
  `tonic_octave` at the clef's default. When the editor reads a song in
  which a section lacks a voice track's line (opened, or reloaded after an
  edit by hand), it adds the line the same way, without asking; the added
  line reaches the file with the next Ctrl+S. A song file that leaves a
  line out stays valid, and the missing voice rests.
- Why: the musician sees what every track does in every section, silence
  included, as in a band score, and never has to find out how to add a
  line. In the code, "an empty section" was spread over three places (a
  new section composed with the lead line only, rests made up in memory
  for the other tracks in F3, `tonic_octave` added when the first note
  arrived), which is where Q18 came from.
- Options considered: (a) the notation requires every line, and the
  reader refuses a file that lacks one; (b) the editor adds missing lines.
  (a) was rejected: it stops the musician to do by hand what the software
  would do anyway.
- Scope: voice tracks only. The clock and transport track has no line, and
  a meter control line holds a meter pattern, not rests.
- Raised: Jim, from Q18, 4 Dec 2026.

**Q21 OPEN_QUESTION (4 Dec 2026 21:00):** How does the musician choose a
chord, and its inversion, for the selected element?
- The issue: a chord has four separate choices: its degree (I, ii,
  iii…), its quality and size (major, minor, diminished, augmented,
  seventh, ninth, sus…), its inversion (which chord tone is in the bass)
  and its octave. The keys reach only some of them. Ctrl+↑/↓ steps the
  degree and gives it the quality the key has there (I becomes ii); an
  inversion the chord has is kept. Alt+↑/↓ moves the octave. Nothing sets
  a quality the key does not give (a major II, a seventh added) except
  typing it (E). The inversion is reached only through Ctrl+Shift+↑/↓,
  which moves every note to the next tone of the lead's chord: on a single
  note that is "the next chord tone", a melodic move; on the lead's own
  chord it happens to be the next inversion, a change of voicing. One key
  means two things, depending on what is selected.
- Found: Jim, trying Demo1 in F3: Ctrl on a bass note moves it a scale
  step, while on the lead's chord an inversion changed; there is no chord
  dialog to choose a chord.
- Proposed (Claude): Ctrl+↑/↓ stays the scale step for notes and chords,
  as now. Ctrl+Shift+↑/↓ stays "next chord tone" on notes, and on any
  chord is plainly "next inversion". A chord dialog sets degree, quality
  and inversion of the selected element in one place, showing the chord
  symbol and numeral as they change; Enter writes it, Esc cancels. It is
  built later.
- To decide: (1) which qualities the dialog offers: those a chord symbol
  names (major, minor, diminished, augmented, the seventh kinds, sus,
  add9…), or everything the song notation can write; (2) whether it also
  works on a sample source in F5, and in F4 on the lead's chords; (3)
  which key opens it (C and H are taken in F3).
- Raised: Jim, 4 Dec 2026.

**Q42 OPEN_QUESTION (5 Dec 2026 17:36):** How should the key and tempo
of a section be set in F2 and F3?

- Context: in F1, K and T open the selected entry's key and tempo
  dialogs, and S always opens the section settings form. In F2 and F3,
  K / Shift+K still move the section key a semitone, F / Shift+F a fifth,
  and T / Shift+T change the tempo by 5 beats/min.
- Found: Jim, 5 Dec 2026: the key combinations are cumbersome; moving a
  section key by a semitone is a poor choice, and so is a tempo in steps
  of 5 beats/min. F2 and F3 are kept as they are for now.
- Direction (Jim): K and T in F2 and F3 open proper graphical key and
  tempo dialogs for the section, consistent with F1. What they change
  follows what the view shows: when F3 shows an entry's override (its own
  key or tempo from F1), K or T changes that override; when it shows the
  section as defined, K or T changes the section's own key or tempo.
- To decide: the look of those dialogs, how the view says which of the
  two it is showing, and what becomes of K/F/T's present steps.
- Raised: Jim, 5 Dec 2026.
- Decided for F3 (Jim, 14 Dec 2026): T opens a dialog for the section's
  own tempo, however the section was reached (from an entry with a tempo
  of its own too); the dialog says what the selected entry plays. K opens
  F1's key grid for the section's own key, and the key chosen moves the
  section's notes and chord numerals. Stepping by 5 beats/min and by a
  semitone is gone from F3; F still steps a fifth. Built 14 Dec 2026.
- Still open: F2's K, F and T.

