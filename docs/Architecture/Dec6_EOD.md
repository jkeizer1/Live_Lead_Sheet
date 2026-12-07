# Dec 6 end of day — handoff for the next session

Revision 1 — 6 Dec 2026

Written for Claude, to start the next session. Branch `f3-editing`; Jim
commits. Read CLAUDE.md first. The Editor Keys Cheat Sheet is Jim's primary
reference: any key or control change updates it in the same step.

## 1. Done on Dec 6 (in the working tree)

- F1 K dialog (entry key): Plays radio group (`entry`, `section`,
  `current_song_key`), Entry Key and Section Key lines, each chosen in the
  key grid (grey until opened; ← → along a row, ↑ major, ↓ minor), Accept
  and Cancel reached with the arrows. A key of the other mode makes a new
  section on Accept, with a one-line notice.
- `use_song_key`: a new entry word. `current_song_key` in the K dialog
  writes it; the entry plays the key line above it, else the song's
  starting key. An entry that writes nothing plays its section's key (or
  the key line above), as before.
- F1 T dialog (entry tempo): the same model, tempos typed in place.
- E: "Add an Entry to the Song": Key or Tempo change first (a form: key from
  the grid, tempo typed), then the sections.
- F1 sections list under the composition ("Song Composition" title, first
  column "Entries"): Enter, K, T, S open the section settings form on that
  field; Shift+Delete deletes (Delete alone does not); D copies a section
  under a new name; Alt+↑ ↓ reorder sections; Ins or N make one. Lines at
  the top and bottom say how many rows are out of sight.
- Section settings and new-section form: arrows reach Accept and Cancel;
  the key is chosen in the key grid; a new section's key starts as the key
  it will write.
- New-section form: a Bars field, how many empty bars the section starts
  with (1 or more).
- Delete-section question: arrows between Delete and Cancel.
- Save As: the song's title becomes the new file's name.
- F2 and F4 follow the playing section during play.

## 2. Next: the meter sprint

Changing a section's meter barely works today. The work:

- **Sections no entry plays.** The meter change reads the section as the
  song built it, and the song file's reader builds a section only for an
  entry that plays it (each entry may play it in its own key and tempo).
  A section with no entry is refused ("plays in no entry"). F1 makes and
  edits sections whether or not an entry plays them, so the editor needs
  each section built once on its own, in its own key, entry or not.
- **Sections that hold music.** Today the meter changes only while the
  section holds nothing but rests; otherwise F1 sends the musician to F3,
  where bars cannot be re-metered either. Decide what happens to written
  bars when the meter changes.
- **Mixed meters.** The notation has `meter_control` lines (Song Notation,
  "Meter Control": one repeating pattern per section, e.g. `| mp [3_4 4_4] |`,
  one beat for every bar). The new-section form and the section settings
  form offer one meter only.
- **The meter picker's keys.** ← → change the lower figure (1, 2, 4, 8,
  16); ↑ ↓ (or + −) the upper. Nothing on screen says so, and in the
  section form ↑ ↓ move between fields. Make it match the other dialogs
  and say what each arrow does.

## 3. Other open items

- Song Notation section 5 and the Data Model: add `use_song_key`. One
  document at a time, with Jim's yes on each wording (CLAUDE.md).
- Song Notation Q35, revised 6 Dec: remove the rule that a key override
  keeps major or minor. On hold at Jim's request until F1 and K are
  debugged. It was never a technical limit: `composer/src/mode_section.rs`
  already moves every note to its scale step in the other mode and maps
  each chord to its degree there, but it writes the result as a new
  section's text. The work: do the same mapping in the song reader's
  transposition, while the song is read (as a same-mode override already
  moves notes), so an override or a key line may change major or minor
  with no copy; then drop the same-mode refusals, the new-section path and
  its notice from the K dialog, and carry it into Song Notation, the Data
  Model and the Editor Draft, one document at a time.

## 4. How Jim wants to work today

- Build what Jim specifies; do not add rules or limits he did not ask for.
- One plain command per Bash call (`sed`, `grep`, `cargo`); chained
  commands with pipes or `$( … )` ask Jim for permission every time.
- Use the test song Jim is working in (`songs/BothSidesNow`) when he names a
  section, and never write to his song files.
