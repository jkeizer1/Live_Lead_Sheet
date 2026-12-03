# Live Lead Sheet — Editor Cheat Sheet

Revision 7 — 2 Dec 2026

The keys and buttons of the editor draft as built today
(`cargo run --release -p app`). Each one either **only changes what you
see**, or **changes the composed score**. Only the second kind changes the
song, and Ctrl+Z undoes it. The song file on disk changes only with Ctrl+S.

## The screen, top to bottom

| Part | What it is |
|---|---|
| Header | The song's name (`*` when there are unsaved edits); the five mode buttons F1 to F5; **Editing: …**, what an edit changes now; the play state and the MIDI ports. |
| Form strip | Every entry of the composition, as wide as it lasts, coloured by its key, with the playhead. A click selects the entry; on the staff it moves to the left edge. |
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
| Ctrl+Left / Ctrl+Right | Previous / next section, in every mode |
| Up / Down | Next row (F1), entry (F4), line or track (F2, F3, F5) |
| Shift+Left / Right | Widen / narrow the selection: note by note in F3, bar by bar in the other modes |
| Ctrl+`-` / Ctrl+`=`, or Ctrl+wheel | Staff: more / fewer bars across |
| Click | Select a cell (F1), entry, bar, track, note, mode, tab or library row |
| Tab | Between the main view and the library |
| Up / Down in the library, or the wheel over it | Browse; each row shows as a PREVIEW |
| Esc | Drop the preview, or go back to one selected bar and note |
| Esc in an F1 dialog | Close it; nothing changes |
| Space | Play from the selected entry, or stop; plays the preview if one is shown |
| Shift+Space, L | Play from the start; loop the selected entry |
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

One note at a time (F3):

| Key | Does |
|---|---|
| R | Rest to note (the lead's chord root there; the chord on a chord track), or note to rest; same length |
| A | Accent, marcato, none |
| B | The selected bars of a mono track play the roots of the lead's chords |

Sections and lines:

| Key | Does |
|---|---|
| C, then C again | Change the track's line in this section between coupled and sampled; the first press only asks. Every note sounds as before. |
| K / Shift+K | Section key up / down a semitone; its notes are intervals, so they sound on the new tonic (F1: K adds a key change line; Shift+K moves the entry's own key down, and the section plays on that tonic) |
| F / Shift+F | The same, round the circle of fifths |
| T / Shift+T | Tempo up / down 5 beats/min (F1: the entry's own tempo) |
| Shift+Delete | Any mode: go to F1 on the selected entry and ask whether to delete its section and its entries; Esc goes back to the mode it was asked from. Delete alone does nothing outside F1 |

The composition (F1). The rows are the lines of `song_composition` in the
order written: "Song starts in", "From here on" (a key or tempo change for
every entry below it), and the entries. Each entry's key and tempo show what
it plays, with a faint word for where the value comes from: "entry",
"section", or nothing (the composition). The song file's reader takes them in
that order. An entry's meter is its section's; F1 changes it only while the
section holds nothing but rests.

| Key | Does |
|---|---|
| Enter, or a click on Key, Meter or Beats/min | Edit the cell: the key picker (every key, major and minor), the meter picker, or the tempo (typed, fractions allowed, or + and −) |
| Double-click, or a second click, on a section's name | Rename the section and every entry that plays it |
| + / − | Plays (at 0 the entry is left out), or the tempo by 1 beat/min |
| `[` / `]` | One repeat fewer / more |
| Delete | On an entry's key or tempo: take off its own value so it inherits. On a change line's value: take it off (with neither left, the line goes). On a name: remove the row; the section is kept |
| Alt+Up / Down | Move the row up / down |
| N | The new-section form: name, meter, its own key and tempo (or the composition's), count-in. The section gets one bar of rest on the lead track and an entry after the selected row; its bars are composed in the Section Editor (F3) |
| S | The section settings form for the selected entry's section, as written: name, meter, its own key, its own tempo, count-in. Enter writes what changed; the meter changes only while the section holds rests |
| Shift+Delete | Delete the selected entry's section and every entry that plays it (asks first) |
| E | Add an entry for a section the song already has |
| K | Add a key change line after the selected entry |
| D | Write the entry again after itself |
| M | Leave the entry out (repeat 0), or put it back |

The settings dialog (F6, or File, Settings...): the song on the left, the
studio on the right, Tab between them.

| Key | Does |
|---|---|
| Up / Down, Enter | Choose a row; edit it (type, Enter accepts, Esc cancels) |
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
- **K and F** (and the interval keys in F2) change the section's own key.
  Its notes are written as intervals, so every pitched line sounds on the new
  tonic; MIDI note tracks do not move. In F1, a key picked for an entry or a
  key change line plays the section on that tonic the same way, without
  changing the section.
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
notes or chords. Only a track with no line yet takes the lead's harmony.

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

**Status: built, to be tried.** Every key below works. The choices made
where this section left something open are Q6 to Q19 under Open questions.
Keys are those of a US keyboard.

### The pattern

- **Plain key: the note. Alt: the bar. Ctrl: the section.** Shift adds to the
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
| Alt+Left / Right | First note of the previous / next bar, round the section | Built |
| Ctrl+Left / Right | Previous / next section | Built |
| Home / End | First / last note of the bar | Built |
| Ctrl+Home / End | First / last note of the section | Built |
| Up / Down | Previous / next line | Built |
| Shift+Left / Right | Widen / narrow the selection note by note | Built |
| Alt+Shift+Left / Right | Widen / narrow the selection bar by bar | Built |

A library row applied in F3 goes to the bars the selection covers. In F2, F4
and F5, which work bar by bar, Shift+Left / Right still widens by bars.
| Esc | Back to one selected note | Built |

### Lengths

| Key | Does |
|---|---|
| 1 2 4 8 6 3 | The selected notes become whole, half, quarter, eighth, sixteenth, thirty-second |
| `.` | Dots: none, one, two, three, round again |
| `-` / `=` | Half / twice as long |

A shorter note leaves the bar short; a longer one may overfill it ("What the
bar does", below).

### Inserting and deleting

| Key | Does |
|---|---|
| I, or Insert | A note after the selected one, a copy of it (same pitch or chord, same length); it becomes the selected note |
| Shift+I | The same, before the selected note |
| R | Rest to note, note to rest, same length (built) |
| Delete, or Backspace | Remove the selected notes; Backspace then selects the note before |
| Shift+Delete | Delete the section (built, asks first) |

On a sampled line, I inserts a rhythm element (`:q`) on the rhythm line.
Composing the sample source note by note is left to F5.

### Composing into empty bars

- **A new bar is rests:** the fewest rests that fill it, so a 4/4 bar is one
  whole rest. A track with no line in the section shows its bars as rests
  too, and the first edit writes its line (with `tonic_octave` at the clef's
  default).
- **A length on a rest splits it:** 4 on a whole rest leaves a quarter rest,
  and the rest of the bar is padded with rests after it.
- **R turns the rest into a note** of its length: the lead's chord root
  there on a single-note track, the chord on a chord track (built). Then the
  interval keys move it.
- So a bar is composed left to right: a length, R, a pitch move, Right to the
  next rest, and again. I copies the note just made, for a run of notes.

### Bars

| Key | Does |
|---|---|
| Alt+I, or Alt+Insert | A bar of rests after the selected bar, in every line of the section |
| Alt+Shift+I | The same, before it |
| Alt+Delete | Remove the selected bars from every line of the section |
| Alt+D | Write the selected bars again after themselves, in every line |
| Ctrl+Alt+Left / Right | Move the selected bars one bar earlier / later, in every line |

A section's bars are the same in every line, so adding, removing, duplicating
and moving bars acts on every line together. To change one line's bars only,
copy and paste.

### Copy, cut and paste

| Key | Does |
|---|---|
| Ctrl+C | Copy the selected notes or bars of the selected line |
| Ctrl+X | Copy them, then turn them into rests (the bars stay) |
| Ctrl+V | Paste: copied bars replace as many bars from the selected bar on; copied notes go in after the selected note, and a bar that overfills is held open ("What the bar does") |

Paste works into another line, another section or another song open later.
Pitched notes are carried as intervals, so they keep their scale steps in the
new section's key (Q5). Copying also puts the notes on the system clipboard as
song text (`P1:q P5 M6:h`), for a text editor.

### Marks

| Key | Does | In the file |
|---|---|---|
| `>` (Shift+.) | Accent, marcato, none | `>` `>>` |
| A | The same (built) | |
| `<` (Shift+,) | Softer, still softer, none | `<` `<<` |
| `'` | Staccato on / off | `'` |
| `_` (Shift+-) | Legato on / off | `_` |
| `^` (Shift+6) | Fermata on / off | `^` |
| `~` (Shift+`) | Tie to the next note on / off, across a barline too | `~` |
| O | Octave annotation at the selected note: none, `+8va`, `-8va`, `loco` | `+8va` |

A mark on several selected notes is set on all of them, or taken off all of
them when every one has it.

### Functions

| Key | Does |
|---|---|
| `(` (Shift+9) | Wrap the selected notes in a function, chosen along the bottom of the screen: `trp`, `fitQ`, `fitE`, `fitH`, `fitW`, `fitBar`, `euclid` (asks hits and steps). The notes keep their pitches; the function fits their lengths |
| `)` (Shift+0) | Unwrap the function the selected note is in: its notes return as plain notes where they now fall |
| E | Edit the selected element as text, in the song's notation (`P5:q.>`, `trp(P1:q M3 P5)`); on a note inside a function, the whole function. Enter writes it if the reader accepts it, Esc drops it |

Left and Right step into a function and through its notes, as through any
other notes. The staff renders the function as its text (Editor Draft, Q5).

### Repeats

| Key | Does |
|---|---|
| `%` (Shift+5) | Put repeat signs around the selected bars (`\|%` … `%\|`, twice), or take them off when the selection is a repeat group |
| `{` / `}` | One play fewer / more of the repeat group the selection is in (`\|%3`) |
| `[` / `]` | One play fewer / more of the selected entry (built) |

### What the bar does

- **A short bar is padded at its end.** After a delete or a shorter length,
  the time left in the bar is filled with the fewest rests that fill it,
  dotted values included (a 4/4 bar short by a dotted half after its first
  quarter gets `r:h.`), so the song file stays valid and the next bar does
  not move.
- **An overfull bar is held open in the editor, never written.** After an
  insert or a longer length, the space between the bar's barlines widens to
  show every note; the notes past the bar's normal end are drawn in red and
  can still be selected, shortened, moved or deleted. The song file keeps the
  bar as it was until the bar fits again, so the song still loads and plays.
  The header says `Bar 3 is over by a quarter note`.
- **Leaving an overfull bar asks** (Ctrl+Left / Right, another mode, saving):
  keep editing, cut the notes past the end, or drop the changes to the bar.
- **Every change is one step for Ctrl+Z.**

### Colour, in the same round

- Non-diatonic notes (outside the key signature's scale; natural minor for
  minor keys) are drawn in a soft violet on the staff, accidentals included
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

**Q3 (CLOSED, Jim, 1 Dec 2026):** How are a short bar's rests written?
- **Conclusion:** the fewest rests that fill the time, dotted values
  included; no rule of beats.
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

The questions below record choices Claude made while building bar editing
(2 Dec 2026), where this sheet left something open. Each is built as
described; Jim confirms or overturns it.

**OPEN_QUESTION Q6 (2026-12-02 16:34):** Where does a longer note get its
time from?
- Built: from the rests after it in its bar, nearest first; a rest longer
  than needed is shortened (and written as the fewest rests). Notes between
  move later. Only when those rests are not enough is the bar over full and
  held. The same holds for I (insert) and for pasted notes.
- Context: the sheet says "a longer one may overfill it". Taking the time
  from rests makes composing left to right work: after `P1:q r:h.`, I gives
  `P1:q P1:q r:h` and not an over full bar.
- Option: always hold the bar over full, as the sheet's words read most
  strictly.

**OPEN_QUESTION Q7 (2026-12-02 16:34):** Do 1 2 4 8 6 3 keep a note's dots?
- Built: no. The key sets the plain value; `.` adds dots after.
- Option: keep the dots, so 4 on a dotted half gives a dotted quarter.

**OPEN_QUESTION Q8 (2026-12-02 16:34):** Does I copy the tie?
- Built: the copy has the selected note's pitch or chord, length and marks,
  but no tie; the tie belongs to the note it was written on.

**OPEN_QUESTION Q9 (2026-12-02 16:34):** How is a bar held over full shown?
- Built: all its notes are spread over the bar's usual width, a red line
  marks where the bar normally ends, and the notes past it are red. The
  header and message say `Bar 3 is over by a quarter note`.
- Context: the sheet says the space between the barlines widens. Bars on
  the staff have one width each, so a wider bar would move every bar after
  it; spreading the notes keeps the staff still.
- Option: draw the held bar wider than the others.

**OPEN_QUESTION Q10 (2026-12-02 16:34):** What counts as leaving a held bar,
and what do Ctrl+Z, Ctrl+Y and X do then?
- Built: Ctrl+Left/Right, another mode, another track (Up/Down or a click),
  another section's bar or note, F1 keys, K and F, C, B, N, Enter on a
  library row, Ctrl+Y and Ctrl+S all ask first: X cuts the notes past the
  end, D drops the changes to the over full bar, Esc keeps editing. After X
  or D, what was asked for is done (the save too).
- Ctrl+Z steps back through the held changes one by one; back at the line
  as read, nothing is held. Ctrl+Y does nothing while a bar is held.
- X keeps the part of a note that crosses the bar's end when that part is a
  plain or dotted value; otherwise the note goes and rests fill the bar.
- Quitting or opening another song counts a held bar as an unsaved edit and
  asks, as for any unsaved edit.
- Bar keys (Alt+I, Alt+Delete, Alt+D, Ctrl+Alt+arrows, %, { }), O, ( and E
  are refused while a bar is held: "Make it fit first".

**OPEN_QUESTION Q11 (2026-12-02 16:34):** What is copied as bars, and what
as notes?
- Built: when the selection starts at a bar's first note and ends at a
  bar's last note, the copy is of bars, and a paste replaces as many bars
  from the selected bar on (a bar of another meter is refused). Otherwise
  it is notes, of one bar only, and a paste puts them after the selected
  note.
- Ctrl+X turns the selected notes into rests of the same lengths (marks and
  ties taken off).
- The system clipboard gets the notes as the copied line writes them
  (`P1:h M3:h`, bars joined by ` | `), through `xclip`.
- Notes copied from a sampled line (`:q`) paste only into a sampled line.
  Notes written as a chord (`[P1 M3 P5]`) pasted into a single-note line
  keep their lowest note.
- Copied notes stay copied when another song is opened.

**OPEN_QUESTION Q12 (2026-12-02 16:34):** Where are bar keys refused?
- Built: Alt+I, Alt+Delete, Alt+D and Ctrl+Alt+arrows refuse bars inside
  repeat signs ("take them off first (%)"), a section whose bars change
  meter or that has a `meter_control` line, and removing every bar.
- A sample source's new bar copies the chords of the bar beside it (a
  sample source cannot hold rests).
- A dynamics line gets a bar `r:w`. A dynamics element after it that took
  its length from the bar before is not written out in full, so the song
  file may refuse the change or read that element differently. Dynamics
  lines are not edited in F3 yet; this was accepted to keep the step
  small.
- `%` puts signs round bars written on one text line only. `%` (off) and
  `{` `}` need the same repeat group in every line of the section, since a
  line that writes the bars out would come out of step.

**OPEN_QUESTION Q13 (2026-12-02 16:34):** What may be wrapped in a function?
- Built: single notes of one bar, none tied. The function goes where the
  notes were, each note written in full inside it; the bar's time left over
  is filled with rests after the function. A `fit` function that would make
  the bar longer is refused, not held. `fitBar` and `euclid` need the whole
  bar selected; `euclid` spreads the first selected note's pitch.

**OPEN_QUESTION Q14 (2026-12-02 16:34):** What does `)` give for a triplet?
- Built: each note of `trp` comes back at its written value (two thirds
  longer than it plays), so `trp(q q q)` gives three quarters; the bar takes
  the time from the rests after it (Q6) or is held. A `fit` note that is no
  plain or dotted value is refused, with the advice to edit as text.
- Option: keep the place each note now falls on, which a triplet's notes
  cannot do with plain values.

**OPEN_QUESTION Q15 (2026-12-02 16:34):** How does an edit write a note?
- Built: a changed note is written in full, `P5:q>`, even where it was
  written `P5q` or with its length left off. A note inside a function keeps
  its own text but what it plays or its marks (`trp(P1:q M3 P5)` →
  `trp(P1:q P4 P5)`); its length cannot change there (")" first).
- Notes given by `euclid`, or by a function played again with `/`, are not
  edited one by one: E edits them as text, or `)` writes them out.

**OPEN_QUESTION Q16 (2026-12-02 16:34):** Where does O put the octave
annotation?
- Built: on the word right before the selected note's text: none, `+8va`,
  `-8va`, `loco`, none. As the notation defines, it moves every note after
  it until the next annotation, not only the selected note.

**OPEN_QUESTION Q17 (2026-12-02 16:34):** How do the marks act on several
selected notes?
- Built: `'` `_` `^` `~` go on every selected note, or off when every one
  has the mark. `>` and `<` go round from the first selected note's level
  (none, `>`, `>>`; none, `<`, `<<`) and set that level on all. Rests in the
  selection are passed over, except for `^`.

**OPEN_QUESTION Q18 (2026-12-02 16:34):** What does a new line of a track
with no line get as its `tonic_octave`?
- Built: as Song Notation, section 4 says for any new line: the tonic
  nearest the middle of the clef's staff. In C major on a bass clef that is
  C3 (`tonic_octave 3`), next to D3, the middle line. A line written with
  rests only gets its `tonic_octave` when its first note is written.

**OPEN_QUESTION Q19 (2026-12-02 16:34):** Why did colours not show as
chosen?
- Found: every colour is given in linear light (`screen_theme::srgb`) and
  needs a frame drawn in an sRGB format to come out as chosen. The renderer
  took wgpu's default surface format, which on some Vulkan drivers is a
  plain one (`Bgra8Unorm`); then every colour shows darker and greyer, and a
  faint see-through colour turns grey, as Jim saw.
- Built: the renderer now always draws in an sRGB format: the surface's own
  sRGB format when it offers one, else an sRGB view of the plain one. The
  start-up line printed in the terminal names both (`surface format …,
  drawn as …`).
- Not tested on the screen: the CPU preview (`screen_preview`) always
  encodes to sRGB, so it showed the colours right before and after. Jim to
  check the window: if the start-up line said `Bgra8Unorm` before this
  change, this was the cause.

