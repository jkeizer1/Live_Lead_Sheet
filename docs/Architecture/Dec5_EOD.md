# Dec 5 end of day — handoff for the next session

Revision 1 — 5 Dec 2026, 18:15

Written for Claude, to start the next session. Branch `f3-editing`; Jim
commits (he is committing the Dec 4 and Dec 5 work tonight). At the end of
Dec 5 the workspace builds, clippy is clean and all 682 tests pass. Jim
resumes testing in the program next session.

Read CLAUDE.md first. It now says: **the Editor Keys Cheat Sheet
(`docs/Architecture/Editor Keys Cheat Sheet.md`) is Jim's primary
reference; any change to a key or control updates it in the same step and
bumps its revision, as for README.md, with no proposal needed.** On Dec 5
it fell three rounds of key changes behind and Jim was rightly angry. Do
not let it happen again.

## 1. Done on Dec 5 (all in the working tree)

### Named notes (Song Notation Q38, Q39, Q40, closed)

The notation went from intervals to named notes (`D3`, `F#4`, `Bb2`) on
every voice track; chords stay numerals. Every document, every song file
(canonical and `songs/`) and the code that reads, writes, shows, plays and
edits notes were converted. A recording of every note of the 89 playable
songs before and after the conversion was identical.

- **Where a chord is placed (Q39):** by the clef. Its lowest note goes at
  or above the clef's floor: treble C4, alto C3, tenor C3, bass C2, grand
  C4. Nothing sits four ledger lines below a staff.
  `Clef::floor_octave()`, `player::voicing::{placed_chord, sounding_chord}`
  (the one place that decides a chord's notes).
- **One chord an octave away:** `vi[+P8]`, `iii[1stInversion -P8]`. Alt+↑/↓
  on a chord writes it. `+8va` / `-8va` / `loco` (key O) are only the print
  sign: written notes stay, and sound an octave away.
- **Open voicings (Q40):** `open`, `drop2`, `drop3`, `drop2and4` in the
  chord's brackets, in the order inversion, voicing, shift; triads and
  four-note chords only; the inversion still names the lowest note.
- **Lead rule:** the lead's voice layer 1 may hold notes too; chord
  symbols show only where it holds chords, and B takes roots only from
  those.
- **Every section except the count-in writes a key;** the count-in may not.
- **Transposition:** `vocabulary::transposition::Transposition`. The
  reader transposes an entry's notes while reading; the writer undoes it.
  K/F in F2/F3 transpose a section's composed notes
  (`composer/src/section_transpose.rs`).
- `tonic_octave` is gone; a file that writes it, or an interval as a note,
  is refused with a message saying what to write instead.

### Tempo of an entry (Song Notation Q41, closed)

- An entry plays its own `tempo`; else, with `use_section_tempo_default`,
  its section's own tempo; else the current song tempo (the start's, or the
  last tempo line above). **The count-in plays the song tempo.**
- F1 shows a faint word beside each entry's key and tempo: `entry`,
  `section`, `current_song_key` / `current_song_tempo`. No "from here on /
  row n" words: Jim called that clutter.
- F3's header shows `Section Tempo:`; S in F3 opens F1's section settings
  form, and F3 comes back when it closes.

### F1 keys (late Dec 5): K key, T tempo, S section — everywhere

Jim's rule: **K is always key, T always tempo, S always the full section
settings form.** Built in F1:

- **K / T** (Shift makes no difference in F1; Enter or a click on the cell
  opens the same) open the selected row's key or tempo dialog. On an entry,
  Up/Down chooses one of four:
  - *Entry Key / Entry Tempo*: the entry's own value.
  - *Section Key / Section Tempo*: `use_section_key_default` /
    `use_section_tempo_default`; closed (greyed, skipped) when the section
    has none.
  - *Current Song Key / Current Song Tempo*: nothing on the entry.
  - *Song Key from here / Song Tempo from here*: the key or tempo line just
    above the entry is written, or one is added, and the entry's own value
    goes, so the song has that value **from this entry on, this entry
    included**.
  - Picking a key or typing a tempo while on Section or Current Song moves
    the choice to Entry.
- **First entry:** Song Key from here is refused with a message. Song
  Notation: the start's key transposes no entry, and entries above the
  first key line play their sections' own keys; a change line cannot go
  before the first entry. For the same reason Current Song Key there shows
  the section's key, "(no key line above)". Song Tempo from here on the
  first entry changes the start's tempo.
- On the start row or a change line, K and T edit that line's own value
  (the old picker; Delete on a change line's key: "No key on this line").
- The old ways are gone: K adding a bare change line, S inside the pickers,
  S stepping an entry's tempo.
- Code: `crates/composer/src/arrange_editor.rs` (`EntryValueChoice`,
  `EntryChoices`, `confirm_entry_key`, `confirm_entry_tempo`),
  `arrange_writer.rs` (`SongKeyFromHere`, `SongTempoFromHere`,
  `song_value_above`), `composition_edits.rs` (`add_change_after` takes a
  key, a tempo or both), `crates/render/src/screen_form.rs`
  (`draw_entry_choices`), `crates/app/src/key_map.rs`. Tests in
  `session.rs`: `t_and_k_on_an_entry_offer_its_choices_and_s_in_f3_opens_the_settings`,
  `song_key_and_tempo_from_here_write_the_line_above_the_entry`.
- Two choices Claude made that Jim has not yet confirmed in the program:
  "from here" puts the line **above** the entry (the earlier mock-up said
  after it), and the first-entry refusal for Song Key from here.

### Documents at the end of Dec 5

Song Notation Revision 35, Data Model 4, Experience Functional
Specification 26, Editor Cheat Sheet 11, Editor Draft 10, Editor Keys
Cheat Sheet 3, README current (F1 rows and the `screen_preview` steps
`f1=key`, `f1=tempo`).

## 2. What Jim does next: test in the program

`cargo run --release -p app`, then in F1:

- Select an entry, press K, then T: four choices, the right one marked,
  the section's and the song's values shown.
- Song Key from here on a later entry: a key line appears above it and
  the entry's tag becomes `current_song_key`. On the first entry: the
  refusal message.
- Song Tempo from here on an entry under an existing change line: that
  line takes the tempo and keeps its key.
- S from any cell opens the section settings form.

Jim reports one gap at a time. Fix it, update the Editor Keys Cheat Sheet
if a key changes, run clippy and the tests, and tell him what to look at.

## 3. Open, to come

- **Editor Cheat Sheet Q42 (open):** K and T in F2 and F3. Today K / Shift+K
  move the section key a semitone, F / Shift+F a fifth, T / Shift+T the
  tempo by 5 beats/min. Jim finds these cumbersome and poor choices. He
  wants K and T to open proper graphical key and tempo dialogs there too,
  consistent with F1: when F3 shows an entry's override, K or T changes
  that override; when it shows the section as defined, the section's own
  key or tempo. F2/F3 stay as they are until then. Jim: the tempo dialogs
  are terse and "just" good enough for now.
- Editor Cheat Sheet Q21 (open): a chord dialog (degree, quality,
  inversion), and Ctrl+Shift+↑/↓ meaning next chord tone on a note but
  next inversion on a chord.
- minor_key_treatment_decision.md: five old OPEN_QUESTIONs (modes, a chord
  over a named bass note, how a library entry states its numerals).
- From Dec 4, still open: the thirty-second rest glyph (atlas lacks
  U+E4E8), bar widening (Q9), staying on an over-full bar (Q10), Q12, Q13,
  an octave line over notes far above the staff.

## 4. How Jim wants to work (read with CLAUDE.md)

- `ls`, `cat`, `grep` and `sed` through Bash are approved (they save
  tokens); `rm` and `mv` still ask. Claude cannot write `.claude/settings*`
  or its memory folder: the sandbox blocks them, so standing rules go in
  CLAUDE.md, which Jim edits.
- Work on its own once a decision is made; ask only for real decisions,
  with a recommendation, and show a mock-up when the choice is visual.
  Jim rejected a question once because the mock-up "vanished": put the
  picture in the chat itself.
- Use the exact words Jim gives for labels ("Song Key from here", not
  "change from here on"). Be precise.
- Plain musical words, no coined shorthand; name the thing each time.
- At the end of Dec 5 every new file was added to git except this
  handoff.
