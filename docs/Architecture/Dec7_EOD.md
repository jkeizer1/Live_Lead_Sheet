# Dec 7 end of day — handoff for the next session

Revision 2 — 7 Dec 2026 (section 2a: next is the F3 marks review; the meter sprint waits)

Revision 1 — 7 Dec 2026

Written for Claude, to start the next session. Branch `f3-editing`; Jim
commits (last commit today: "Completion of Modes Transposition Capability
and All Documentation Updates"). Read CLAUDE.md first. The Editor Keys
Cheat Sheet is Jim's primary reference: any key or control change updates
it in the same step.

## 1. Done on Dec 7 (committed)

- **Every song declares `chord_numeral_standard`.** A song without the line
  is refused at its `song` line, with a message saying what to add. Every
  canonical song and every song in `songs/` was given
  `chord_numeral_standard key_dependent`; a new song is made with it. The
  song settings' numerals row switches between the two standards and can no
  longer be "not set". Progression libraries keep their own optional line.
- **A key may change between major and minor** (Song Notation section 5;
  Q42, closed). An entry's key override, a key line, the key dialog's
  Section Key and the section settings form's key may each be major or
  minor, whatever the section's own mode. Notes move to their scale steps;
  a note that already sounds the new scale's step keeps its pitch (B♮ in C
  minor is B in C major; B♭ in C major stays B♭ in C minor). Triads, seventh
  and ninth chords of the source scale become the new scale's chord on the
  same degree (`ii7` → `iiø7`, `V7` → `v7`, no dominant exception); any
  other chord, colour chords included, keeps its kind and root. Built in
  `vocabulary` (`interval::in_mode`, the new `mode_change`, a mode-aware
  `Transposition`), the song reader (maps chords as it reads), the player
  (places a chord at the section's own tonic in the entry's mode, then moves
  it with the tonic) and the LilyPond export (tested).
- **No copies of sections.** The key dialog writes a key of either mode;
  the copy flow (`mode_section.rs`, the "New section" notice, the
  composer's old `chord_in_mode`) is gone. `K`/`F` in F2 keep the mode.
- **The section settings form (S) moves the notes** with a new key, in
  either mode, as the key dialog does. Adding or removing a key (the
  count-in) writes the key words only.
- **Modifiers** (Architecture D-12). An entry passes parameters to the
  player and the editor's views: its modifiers, today key and tempo
  (`vocabulary::modifier`: `Modifier`, `Modifiers`; `Section::modifiers`).
  The song keeps every section as composed, played or not
  (`Song::composed_sections`). Every edit is written into the section as
  composed; in an entry's view only when every modifier can take the edit
  back exactly. Today a key of the other mode cannot, so that view refuses
  edits and Ctrl+C, saying where to edit.
- **The composed view.** F1's cursor on a row of the sections list makes F2,
  F3 and F4 show that section as composed, entry or not; an entry row shows
  that entry as it plays. F3's `Section Key:` line shows the composed view
  ("(as composed)"); a `Transposition:` line shows the first entry that
  plays that key. Ctrl+←/→ in the composed view move along the sections
  list. Play from the composed view goes to the first entry that plays the
  section, or says "Add the section to an entry to play."; Shift+Space
  leaves the composed view. Commands that act on an entry say to select an
  entry row in F1 first. The form strip and F1 always show the whole
  composition. Jim's quick test of this worked.
- **Documents updated:** Song Notation 40 (Q42 closed and carried out; Q43
  opened), EFS 27, Data Model 5, Architecture 28 (D-12), Editor Draft 11,
  Editor Keys Cheat Sheet 22, Editor Cheat Sheet 12, README 22.

## 2a. Next: F3 marks — do they render and edit?

Jim's focus for Dec 8, before the meter sprint: basic F3 functionality.
Check every mark Song Notation defines, on the staves and on the dynamics
line, and the rendering of repeat signs (a gap appears today).

1. **Inventory.** List each mark from Song Notation, with where it is
   specified, whether F3 renders it, and whether F3 edits it. At least:
   - accents and marcato;
   - ties;
   - the legato mark `_`;
   - the other marks of section 4, "Elements, contents and marks in a line";
   - octave signs (`+8va`, `-8va`, `loco`);
   - dynamics lines (levels, crescendo and diminuendo ramps);
   - cues;
   - tempo marks on the lead line;
   - repeat signs (`|%2`) and their gap.
2. **One test song** in `songs_canonical/` with every mark, one bar per mark
   where possible, so Jim can open and look at it.
3. **Render without a window:** the `render` example `screen_preview` draws
   F3 for that song, so Claude can check each mark is placed; Jim judges the
   look on screen.
4. **Editing:** for each mark, the key that adds, changes or removes it,
   checked against the Editor Keys Cheat Sheet.

The result is a table of what renders and what edits; the gaps are fixed in
order, with Jim.

## 2. Effect on the meter sprint (Dec 6, section 2)

The first item there, "Sections no entry plays", has its foundation now:
the reader builds every section as composed (`Song::composed_section(name)`),
and F3 can show and edit it. The meter change can read the section as
composed instead of refusing a section that "plays in no entry". The other
three items (sections that hold music, mixed meters, the meter picker's
keys) are unchanged.

## 3. Other open items

- **Song Notation Q43 (open):** when a section moves between major and
  minor, should a sixth chord take the new scale's third (`I6` → `i6`)?
  Today a colour chord keeps its kind and root. Jim has no preference yet.
- **Editor Cheat Sheet Q42 (open, its own Q42):** how K and T should behave
  in F2 and F3. Its context predates today: F3 can now show the section as
  composed. Jim will review it later. Editor Cheat Sheet Q21 (a chord
  dialog) is also still open.
- **Library and song standards.** Applying a minor progression from a
  library reads its numerals with the song's standard, not the library's.
  Every file here is `key_dependent`, so nothing is wrong today; a
  `major_referential` library would put `bIII` a semitone low in a
  `key_dependent` song. The apply step could convert numerals.
- **The two editor cheat sheets** stay for now: the Keys sheet is the key
  reference; the Editor Cheat Sheet holds the F3 bar-editing rules, which
  code comments cite, and the Q1–Q42 records. A later task may move its
  rules and questions into Editor Draft and drop its key tables.
- **Copying from a view of the other mode** is refused; copy from the
  composed view instead (Q42 had said copying out would take the notes as
  composed).
- `crates/song_text/examples/song_notation_test` exits 1 because its
  default `songs/Demo.song` does not exist (older than today); its eight
  mistake cases pass.

## 4. How Jim wants to work

- Build what Jim specifies; do not add rules or limits he did not ask for.
  A choice that is genuinely his (an editor behaviour, a UI rule) is asked
  first, with a recommendation.
- No Grep or Glob tool has been available: search with read-only
  `git grep`; read with offset and limit. Bash is for `cargo` and read-only
  `git` only, so files are deleted by Jim; say which.
- Documents are read and edited by subagents. Carrying a conclusion into
  the specifications is one document at a time unless Jim asks for all at
  once (he did today); a fact sheet shared by the subagents keeps them
  consistent.
- Name things exactly: `S` opens the section settings form; F3 is the
  Section Editor.
- Use the test song Jim is working in (`songs/BothSidesNow`) when he names a
  section; its entries write `use_song_key`, so they play the song key, not
  the section's own.
