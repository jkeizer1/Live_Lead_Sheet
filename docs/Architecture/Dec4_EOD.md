# Dec 4 end of day — handoff for the next session

Revision 1 — 4 Dec 2026, 22:30

Written for Claude, to start the next session. Branch `f3-editing`; Jim
commits. At the end of Dec 4 the workspace builds, clippy is clean and every
test passes. Nothing from Dec 4 is committed yet.

## 1. The decision of the day: named notes (Song Notation Q38, closed)

The notation changes from intervals to named notes. This is a significant
rewrite of the notation, its documents, every song file, and the code that
reads, writes, shows, plays and edits notes. Read Q38 and Q39 in
`docs/Architecture/Song Notation.md`, section 9, before anything else.

What Jim decided:

- **Notes are written as named pitches**, `D3`, `F#4`, `Bb2`, on every
  voice track, as `notes midi_note` tracks already write them. Intervals
  (`P1`, `M9`, `-P4`) go.
- **Chords stay numerals** (`vi`, `V7`, `iii[1stInversion]`).
- **Note or chord is chosen element by element, not line by line.** Any
  sounding element of any voice track may be a note, several notes, or a
  chord: a bass plays notes and then a chord.
- **Only the lead line is purely chords.** It sets the harmony; the other
  lines may follow it or depart from it.
- **Every section has a key signature.** A count-in section takes the
  song's key (the key of `song_composition`). The Section Editor (F3)
  renders the key signature of every section, the count-in included.
- **Voice layers 2 and up of a poly voice** (its parts, each with its own
  note ons and offs) **always hold notes.** Voice layer 1 holds notes or
  chords.
- **B stays**: a bass's selected bars play the lead's chord roots. It is a
  useful accelerator.
- **Transposition stays free for the musician.** A section keeps its key;
  an entry in F1 plays it in another key. The player and the staff
  transpose the section's notes by the interval from the section's key to
  the entry's key while reading, in one function in one place, choosing up
  or down by the rule Q37 gives today (nearest; a tritone goes below), and
  respelling in the new key. The song file never changes for a
  transposition.

Why (Jim): he had insisted that composed music be key-independent, but a
song in a known key can always be transposed to another named key. The
interval form put a conversion into everything (interval to pitch, and back
when writing) and a concept that exists only for it (`tonic_octave` on every
pitched line, its default, its nearest-tonic rule). Files are hard to read
and fix by hand, and `A4` is both a note and an interval.

## 2. What Jim does first tomorrow: Q39 (open)

Q39 asks where a chord is voiced now that notes no longer need
`tonic_octave`, and how one chord is written an octave up or down.

- Jim's rule: **Alt+↑/↓ moves a chord an octave exactly as it moves a
  note.** The root and every chord tone move, and the staff shows the
  chord moved. It must not write `+8va`.
- **`+8va`, `-8va`, `loco` (key O) are the print octave sign:** the
  written notes stay where they are on the staff, and they sound an octave
  away. Their purpose is fewer ledger lines. As of Dec 4 the staff engraves
  them this way (8va line above, 8vb below, dashed, with a hook; `loco`
  where the line returns).
- **Known bug until Q39 is built:** Alt+↑/↓ on a chord writes `+8va` and
  `loco` into the song file (`session_music.rs`, `moved()`, the `shift` it
  returns for chords). With the new engraving the chord no longer moves on
  the staff; it gets an 8va line. Alt+↑/↓ on a note is right already.
- Claude proposed (a) with (d): keep `tonic_octave` on a line only as the
  octave its chords are voiced from, and give one chord an octave shift in
  its brackets, `vi[+P8]:h`, `iii[1stInversion -P8]:q.`. Not decided.

## 3. How to carry the decisions into the documents

Follow CLAUDE.md, "Carrying a conclusion into the specifications": one
document at a time, Jim picks the order, Claude proposes the exact wording
for that document alone, waits for Jim's yes, edits, reports, and asks
which document is next. The documents touched, with what changes:

- **Song Notation**, the largest. Section 4 defines notes as intervals from
  the tonic in `tonic_octave` (compound and negative intervals, the default
  octave, the override rule). Section 5's examples and the voice layer
  example (BWV 610) are intervals. The octave annotation text says "from
  the line's `tonic_octave`". The Q38 rules (element-level chords, layers,
  every section keyed, count-in in the song's key) and the Q39 answer go
  here. Claude suggested doing this one first, after Q39.
- **Data Model**: the `tonic_octave` row, notes as intervals, the section
  key becoming required.
- **Experience Functional Specification**: sections "whose notes are
  intervals from its tonic", transposition "with its intervals kept", the
  `fitQ(P4:e …)` example; F3 renders every section's key signature.
- **Editor Draft** and **Editor Cheat Sheet**: wherever an edit writes
  intervals or a new line gets `tonic_octave` (Q18, Q20, R's "the tonic
  where the lead has no chord").
- **Musical Time and Clock**: its 7 mentions are probably "interval" in the
  sense of time; check, likely nothing changes.
- **minor_key_treatment_decision.md**: written in intervals; perhaps only
  examples, or nothing if it is a record.
- **README**: one example.
- Concept Brief and Architecture: nothing.

## 4. The order of the rewrite

1. Q39 decided by Jim.
2. The documents, one at a time (section 3).
3. A one-off converter in `scratch/`, as `scratch/full_forms/` was for the
   full forms: it reads each song with the current reader and writes named
   notes. It converts every canonical song (`songs_canonical/`, changed with
   the tests that read them, said in chat) and every song in `songs/`
   (Jim's working copies; Demo1 is `songs/Demo1/Demo1.song`, Demo is
   `songs/Demo/Demo.song`).
4. The reader and writer of note contents (`song_text`: `contents_text.rs`,
   `song_line.rs`, `song_file.rs`; `composer`: `line_text.rs`).
5. The editor: note moves (`session_music.rs`), R, B, paste (no more
   "keeps scale steps"), new lines and `voice_lines.rs` (no `tonic_octave`
   for notes), `mode_section.rs`, `session/bar_editing.rs`, `timeline.rs`.
6. The one transposition function for the player and the staff.
7. Tests, README, the `explainer.md` of affected `_test` examples.

Where intervals live today: `vocabulary/src/interval.rs` and 9 other files
(`line_text.rs`, `mode_section.rs`, `session/bar_editing.rs`,
`session_music.rs`, `timeline.rs`, `contents_text.rs`, `song_file.rs`,
`song_line.rs`, an ALSA measurement example). `tonic_octave` and the tonic
appear in 25 files.

## 5. Done on Dec 4 (for reference; all in the working tree)

- Rests written by the beat, as standard notation writes them (Editor
  Cheat Sheet Q3, reopened and closed again): finish the beat, then whole
  beats, join beats only from a strong beat, no dotted rests in simple time
  except a full bar, compound time by dotted beats; an empty 5/4 bar is
  `r:w r:q`. `crates/composer/src/bar_fill.rs`.
- Delete works on the rests after a bar's last note: the rests before stay,
  the rest of the bar is written again on the beat. The coined words "pool"
  and "free time" are gone from the code and the sheets.
- Every bare tick number in the code became a named note value
  (`TICKS_PER_HALF_NOTE` and the others added in `vocabulary/src/ticks.rs`).
- The keys sheet: one row per action for insert note and add bar.
- F3 shows the lead's chord numeral under each chord symbol; the program
  opens every song in F1.
- A rest filling a bar is drawn as a whole rest centred in the bar, in any
  meter.
- Engraving spacing in a bar (`crates/render/src/bar_spacing.rs`): room
  grows with duration but less than in proportion (shortest 2.0, each
  doubling 1.2). Jim: "somewhat better; enough for now". Bars do not widen
  yet (Editor Cheat Sheet Q9).
- The octave sign is engraved (section 2 above).
- Editor Cheat Sheet Q21 (open, for later): a chord dialog for degree,
  quality and inversion, and Ctrl+Shift+↑/↓ meaning "next chord tone" on a
  note but "next inversion" on a chord.

## 6. Still open, not urgent

- The thirty-second rest is drawn with the sixteenth rest's glyph; the
  atlas lacks U+E4E8 (`atlas_tool/src/glyph_list.rs`, then rebuild).
- Editor Cheat Sheet Q9 (bar widening), Q10 (stay on an over-full bar,
  replacing the X/D prompt), Q12, Q13: concluded, not built.
- An octave line does not rise over notes far above the staff.

## 7. How Jim wants to work (read with CLAUDE.md)

- Plain musical words; no coined shorthand ("pool", "free time" were
  rejected). Name the thing each time.
- Read files with the Read tool; Bash only for `cargo` and read-only `git`
  (no `grep`, `sed`, `python` through Bash).
- Do the work asked without stopping to ask for permission at every step;
  ask only for real decisions, and give a recommendation.
- Jim tests in the program and reports one gap at a time; tell him the
  exact command and what to look for.
