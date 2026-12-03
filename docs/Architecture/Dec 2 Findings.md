# Dec 2 Findings — F3 bar editing, and how to restart

Revision 1 — 2 Dec 2026

## What was built on 2 Dec

All of the "Bar editing in F3" section of the Editor Cheat Sheet was
built in one batch, except the library pane. The work is kept on the
branch `f3-editing`; `main` stays as it was before.

The base of the work is sound and worth keeping whatever is decided
about the rest: an edit changes only the elements it touches and leaves
comments, functions and repeat signs as composed. The song text reader
reports where each element is written (`song_text/src/line_places.rs`).
The editor changes a work copy of the line and writes back only the
changed tokens (`composer/src/line_edit.rs`). Every written result is
read back and compared with what was edited, so a wrong edit is refused
rather than kept.

On top of that base came lengths, insert and delete, marks, octave
annotations, bar insert, delete, duplicate and move, repeat signs,
copy, cut and paste, wrapping in a function, editing an element as
text, and the over-full bar held in the editor. The choices made along
the way are Q6 to Q19 in the Editor Cheat Sheet, none of them confirmed.

The colour fix (the renderer now always draws in an sRGB format) does
work on Jim's screen.

All 661 tests pass. They did not catch what Jim found, because they test
each function on its own, not a musician working through a piece.

## What Jim found when he tried it

As Jim reported them, in his words where possible. The kind given for
each is Claude's reading, not yet checked against the code.

| Finding | Kind (inferred) |
|---|---|
| A rest at the end of a bar cannot be deleted | Bug in the 2 Dec work |
| Cycling keys moves the notes ever upwards | Bug; not known whether from 2 Dec |
| The sample source lines cannot be edited | Missing specification: no way to edit a rhythm line and its sample source is described |
| No clear way to select bars | Discoverability, or missing function |
| Alt+arrows in F3 do not move between sections consistently | Bug |
| Zoom is only horizontal | Missing specification |
| The lead line is always rendered in full, not only its harmony, so the musician scrolls up and down too much | Missing specification |
| K (change key) does not always open its dialog | Bug |
| Entering a function gives errors instead of widening the bars while it is edited | Design choice made on 2 Dec (refuse) that does not match the musician's intent |
| Adding a bar, then notes, plays silence | Bug; not known whether in the editor or the player |
| Adding marcato says it was added, but it is not | Bug in the 2 Dec work |
| Adding repeats shows no repeat sign on the bar, and there is no visible way to enter the number of plays | Bug in rendering, and discoverability |
| Adding a new section goes through the libraries instead of adding a blank section | Missing function |
| The box that marks a selected note does not scale, so a short note looks selected when it is not | Rendering bug |
| Switching from coupled to uncoupled leaves the rhythm line rendered as if coupled | Bug |
| "Etc." — more than can be listed | — |

## Why the batch failed

Functions were built and tested one by one, never along a musician's
work from an empty bar to a finished line. Nothing checked that every
part of the data model can be reached from the screen; the coupled
rhythm and sample source lines show that whole parts have no editing
described at all. And fourteen choices were made without a walkthrough
to test them against. The batch was too large, and it was checked at
the wrong level.

## How to restart

### 1. A coverage table from the data model

Every part and attribute in `Data Model.md` (Song down to Element and
Function Group) becomes a row. The columns say how the musician creates
it, sees it, changes it and removes it; which user story covers it; and
its state: not specified, specified, built, checked. An empty cell is a
gap found before anyone runs the program.

### 2. User stories in one shape

Each story holds:

- **Intent**, in musical terms ("I want bar 2 to end on a dotted half G").
- **Starting song**, a file under `songs_canonical/`.
- **How the musician finds out how**: on screen (the F3 help line)
  first, then the cheat sheet. A step that cannot be found is a finding,
  even if its key works.
- **Steps**, as key presses.
- **Acceptance**, checked three ways: the `.song` text afterwards,
  exactly; what plays (notes and lengths); what is rendered.
- **Rows covered** in the coverage table.

Each finding is sorted as a missing specification, a missing function,
a bug, or a discoverability problem. Every finding in the table above
becomes a story, so that once fixed it stays fixed.

### 3. Stages along the musician's work

Each stage goes: stories, then the specification Jim approves, then the
code, then Claude's checks, then Jim plays it. The next stage starts
only when this one passes.

1. **A lead line in treble clef, one section.** Notes into empty bars;
   lengths, dots, ties; rests in and out at the start, middle and end of
   a bar; marks; moving notes by step and octave; adding and removing
   bars; repeat signs with a play count that can be set and seen;
   selecting bars; moving with the arrows and Alt+arrows; undo; hearing
   the result.
2. **Chords on a poly lead**: voicings and inversions; how much of the
   lead is rendered when only its harmony matters.
3. **More voices**: a mono bass, a poly keys part, a second voice layer
   on the poly track, the dynamics line.
4. **Rhythm lines and their sample source**: coupled and uncoupled,
   editing each.
5. **Sections and the song composition**: a blank new section, play
   order, entry repeats, key changes (K), tempo marks.
6. **Cue lines and meter control lines.**

Functions (`trp`, `euclid`, …) belong in stage 1 or 2, specified as the
musician expects them: the bars widen while the function is edited.

### 4. Who checks what

Claude builds a story runner, a `_test` example that plays each story's
key presses through the same key map as the window and checks the song
text, what plays, and what the screen is told to render, and also looks
at `screen_preview` frames. Jim checks what only a person can: how the
screen reads at a glance, and how it sounds.

### 5. Today's work

Keep the `f3-editing` branch. The stage 1 stories will show which parts
of it stand. If most do not, dropping the branch costs nothing.

## Settled on 2 Dec, before the restart

- Stories and the coverage table are written before any code, and Jim
  reviews them.
- The `line_places` tests read their cases from
  `songs_canonical/line_places/line_places.song`.

## Still to settle at the restart

- Where the stories and coverage table live; proposed: one new document,
  `docs/Specifications/Editor User Stories.md`.
- Whether Jim reviews all of stage 1's stories at once, or two or three
  first to agree the shape.
- Q6 to Q19 in the Editor Cheat Sheet, which the stage 1 stories will
  confirm or overturn.
