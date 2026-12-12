# Dec 9 end of day — handoff for the next session

Revision 2 — 9 Dec 2026 (the cheat sheets name symbol keys by their symbol; the key map change to match is added for tomorrow, section 4)

Revision 1 — 9 Dec 2026

Written for Claude, to start the next session. Branch `f3-editing`; Jim
commits. Read CLAUDE.md first. The Editor Keys Cheat Sheet is Jim's
primary reference: any key or control change updates it in the same step.

Today was an analysis sprint, Dec 7 handoff section 2a ("F3 marks — do they
render and edit?"). No product code changed. Tomorrow is the coding sprint
that closes the gaps, once Jim has gone through the inventory as a whole
and decided the conflicts below.

## 1. Done on Dec 9 (not yet committed)

- **The inventory:** `docs/Architecture/Dec 9 Inventory.csv`, one row per
  mark, 16 columns: syntax, Song Notation section, other references, where
  the test song has it, whether F3 renders it, what F3 draws today (with
  code locations), the correct rendering in standard notation, the
  rendering gaps, whether F3 edits it, the key, the editing gaps, the
  conflict or decision for Jim, and a proposed priority. Jim edits it; it is
  the working list for the coding sprint. Read it before starting.
- **The rule it applies** (Jim, 9 Dec): "does F3 render it" means rendered
  well and correctly, as standard notation draws it, on the element that
  carries it. A mark that is composed is rendered: no hidden behaviour. An
  edit must be visible on the staff. What F3 shows is what is composed
  (EFS-5.12).
- **The test song:** `songs_canonical/f3_marks/f3_marks.song`. It holds
  nine sections, one per family of marks, with one bar per mark and a
  comment above each section naming its bars: Articulations, Ties, Chords,
  Octave signs, Dynamics levels, Dynamics ramps, Cues, Tempo marks, Repeat
  signs. It loads. No automated test reads it yet; its first comment line
  names `screen_preview` as its reader. A small load test would keep it
  valid when the notation changes (offer it to Jim).
- **A throwaway converter:** `scratch/ppm_to_png/` (its own Cargo project,
  no crates) turns `scratch/screen_preview.ppm` into a PNG, optionally
  cropped and scaled, so Claude can look at a frame without Python:

  ```
  cargo run --release -p render --example screen_preview -- 2560 1440 song=songs_canonical/f3_marks/f3_marks.song mode=3 entry=N [right=N]
  cargo run --release --manifest-path scratch/ppm_to_png/Cargo.toml -- scratch/screen_preview.ppm OUT.png [X Y W H [SCALE]]
  ```

  `entry=N` picks the section (1 Articulations … 9 Repeat signs); F3 shows
  about six bars with the library pane open; `right=N` moves the selected
  note on to later bars. Write OUT.png in the session's scratchpad.

## 2. What the inventory found, in short

- **Not rendered at all:** softer and still softer (`<`, `<<`), legato
  slur, fermata (on a note and on a rest), the dynamics line (levels and
  hairpins), cues (on a cue control track, and those sent to a voice
  track), tempo marks and ramps, repeat signs (the bars are written out in
  play order with no signs: the gap named on Dec 7).
- **Rendered, but not correctly:** accent, marcato and staccato are text
  characters on one fixed row above the staff, not music glyphs at the
  note; marcato is a caret `^`. Ties are a short straight dash under the
  lowest note that does not reach the next note, does not cross the
  barline, and is missing on the rhythm line. `/` is drawn exactly like the
  chord written again. Octave lines collide with low notes on a bass staff,
  stand below the bass staff of a grand staff even for treble notes, and a
  redundant `loco` or `+8va` draws nothing.
- **Correct:** a chord's octave shift in its brackets (`vi[+P8]`).
- **Edits:** every element mark has its key, and the Cheat Sheet matches
  the code. Softer, legato, fermata and repeat signs are edited blind
  today. Dynamics, cues and tempo marks have no key; their lines cannot be
  selected in F3. `/` is composed only by typing it with E.
- **Found by the same rule, outside the marks list** (code reading, not yet
  seen on screen): no time signature where the meter changes along the
  strip (matters for the meter sprint); voice layers 2 and up not drawn;
  functions drawn as their notes, not as their text (EFS-5.12).

## 3. Conflicts and decisions waiting for Jim

Jim is going through these as a whole with the gaps. Do not start a row
that depends on one until he has decided it.

1. **Softer and still softer must be rendered** (Jim, 9 Dec). 
   **Dec 12: Jim: The following claude ""finding"" is a complete miss. 
   The next 5 bullet points relate to your finding in point six in the
   immediate bullet list.
    1. Already above in section 1) it is clearly stated: 
    ` **Phrase dynamics on their own line** `pp`, `p`, `mp`, `mf`,
      `f`, `ff` and the crescendo and diminuendo marks, written in rhythm
      notation and taken up by each sounding element (section 5, "Dynamics,
      in rhythm notation"). Marks on single notes stay in the note line.`
      --> It actually says Marks on single notes stay on the note line.
    2. Obviously an example list is not the entire list!
    3. Softer is < and Softer Still is <<.  There is no notational reason
       to treat it differently than > and >>. 
       The LillyPond export is NEVER to be a limitation on this program.
       An exporter must work within its own limitations.  This has been
       discussed over many sessions, several times, yet you continue to raise
       it in the context of limiting this software.   Lillypond IS NOT EVEN
       A FEATURE OF THIS PROGRAM. IT WAS ONLY INTRODUCED AS AN EXPERIMENTAL
       IDEA.
    4. Justify your rationale for overcomplicating this.  
    5.  You are violating the working agreement by naming EFS-1.5c without
        stating it. Don't waste my time with unamed references !! You do it 
       throughout this document.
       And look at EFS-1.5c: "EFS-1.5c Marks. Accent, Marcato (meaining strong accent),
       staccato, legato and fermata marks (EFS-3.5, EFS-3.6) are drawn as in standard
       notation on the element that carries them, in the rhythm line and on the pitch staff."
       There is no conflict here - the complete list of marks is in SONG NOTATION,
       why would you confuse an example list with the exhaustive list in THE 
       specificaton?????
    6.  These points 1..4 are in reference to "This
        contradicts Song Notation section 3 ("no sign on the staff", and the
        table's "On the staff: nothing") and EFS-1.5c, which lists only accent,
        marcato, staccato, legato and fermata. The LilyPond export may still
        leave them out. Open: which sign. Standard notation has none for one
        softer note; the closest is SMuFL's unstress sign (articUnstressAbove,
        U+E4B8). The second level needs a sign visibly different from the first.
        Carrying the conclusion into Song Notation and the EFS is done one
        document at a time, with Jim (CLAUDE.md)."


2. **How F3 draws `/`.** EFS-1.5 says the pitch staff shows voicings only at
   change points; Editor Draft says a coupled line is one staff with every
   note and its value. Options: slash noteheads, or the chord with a sign
   that it is `/`.
   DEC 12 Response: JIM: ---> WHERE DOES IT SAY THAT? WHAT IS THE ISSUE
   THAT YOU ARE RAISING.  WHAT DO COUPLED LINES OR UNCOUPLED LINES HAVE
   ANYTHING TO DO WITH SAME AGAIN `/`.    THERE IS NOTHING AT ALL IN EFS 1.5
   THAT SAYS '/' MAY NOT BE RENDERED. Per the working agreement, 
   state the actual issue - do not just talk around it. 

3. **Redundant octave signs.** Print omits them; the rule says composed text
   is shown. Draw them (perhaps faintly), or have the editor not compose
   them. 
   DEC 12: JIM. AGAIN, what is the issue.  What do you mean by "print omits them"; 
   are you again confusing Lilypond with this program.  What are you even
   talking about.

4. **Tempo marks.** No document says how they are rendered: a metronome mark
   (note = number, the beat's note from the meter) or the words
   `tempo 130 beats/min`; and the keys to add and change them.
   Dec 12 Jim: STANDARD ENGRAVING CONVENTIONS (with the note = tempo) initially
   and where the change occurs.

5. **Repeat signs in F3.** F3 uses the play strip's drawing, which writes
   repeats out (EFS-1.6); EFS-5.12 and Editor Draft say F3 renders a
   repeated passage once, with its signs. Open: F3's selection and paging
   count written bars instead of played bars (recommended); how a play
   count above two is shown.

   DEC 12: I will answer this when you follow the working agreement vs
   making by decypher this poorly stated issue.   As far as I can tell
   you are conflating different rquirements.   What do you mean by "written bars";
   do you mean as they are rendered? As they are writting in the file.
   FOLLOW THE BLOODY WORKING AGREEMENT. STOP BEING VAGUE. BE CONCISE.

6. **The rows for the dynamics line and for cues:** where they stand, and
   the keys that edit them (the Editor Cheat Sheet defers both until they
   have their own rows).
   DEC 12: SAME COMPLAINT. Obviously until the dynamics line is implemented
   there is a gap here.   Not sure of what the intent of this bullet point is.

## 4. Proposed order for the coding sprint

From the CSV's priority column; Jim may reorder.

1. Repeat signs drawn once, with signs and play count (R1, R2).
2. Softer and still softer (A3, A4).
3. Legato slur and fermata (A6 to A8).
4. Ties (T1, T2).
5. Accent, marcato and staccato as glyphs, placed at the note (A1, A2, A5).
6. Dynamics line (D1 to D3).
7. Tempo marks and ramps (M1, M2).
8. Cues (Q1, Q2).
9. `/` (C1).
10. Octave sign placement (O1 to O3).

Time signatures at meter changes (X1) come before the meter sprint.

**Also tomorrow (Jim, 9 Dec): symbol keys by the character typed.** The
key map (`crates/app/src/key_map.rs`, `section_editor_key`) matches the
physical key where a US keyboard has each symbol (`KeyCode::Period` with
Shift for `>`, `Digit5` with Shift for `%`, and so on). The cheat sheets
now name the symbol alone (`>`, `<`, `'`, `_`, `^`, `~`, `(`, `%`, `{`,
`}`), so on another layout the documents and the program would disagree.
Change the key map to read the character the key types (winit's logical
key, `Key::Character`) for every symbol key, so `>` means `>` on any
keyboard; letters, digits for lengths, arrows and Ctrl/Alt combinations
stay as they are unless Jim says otherwise. Update the comment "The mark
keys are where a US keyboard has them", check the F3 hint line in
`crates/render/src/screen.rs` (it already names symbols), and test that each
symbol still reaches its command.

## 5. Notes for the code

- **Where F3 draws:** `crates/render/src/screen_staff.rs`, the staff view
  used by F3 and F5 (`Zoom::Staff`). Marks: `draw_marks` (about line 1488);
  ties: the end of `draw_notes` (about 1702); the rhythm line:
  `draw_slash` (1371); octave lines: `draw_octave_lines` (946); bar order:
  `play_order` (104); the time signature is drawn only in the header (842).
- **What F3 is given:** `crates/composer/src/timeline.rs`. It builds views
  of voice tracks only (`voice_tracks`, 332) and only their voice layer 1
  line (about 386), so dynamics lines, cue lines and voice layers 2 and up
  need new views before anything can be drawn. Chord symbols come from
  `line_bars::harmony_of_line` (`crates/composer/src/line_bars.rs:99`).
- **Repeat groups:** the reader writes a group out
  (`crates/song_text/src/song_line.rs:64`); where each written bar stands
  and its group are in `song_text::line_places` (`LinePlaces`,
  `RepeatGroup`), already used by `crates/composer/src/section_bars.rs`.
- **Editing:** keys in `crates/app/src/key_map.rs` (`section_editor_key`);
  mark toggling in `crates/composer/src/note_edits.rs` (`toggle_mark`, 343);
  octave signs in `crates/composer/src/function_text.rs`
  (`cycle_octave_annotation`, 142); edits keep tempo marks, functions and
  repeat signs as composed (`crates/composer/src/line_edit.rs`). Tests in
  `crates/composer/src/session/edit_tests.rs`; only staccato among the
  element marks has its own test.
- **Glyphs:** the atlas (`crates/atlas_tool/src/glyph_list.rs`,
  `MUSIC_GLYPHS`) holds no articulation, fermata, dynamic or repeat glyph.
  Adding them means extending the list and regenerating
  `assets/atlas/glyphs.pgm` and `glyphs.txt` with `atlas_tool` (no new
  crate). Codepoints checked on the SMuFL tables today: articAccentAbove
  U+E4A0, articStaccatoAbove U+E4A2, articTenutoAbove U+E4A4,
  articMarcatoAbove U+E4AC, articStressAbove U+E4B6, articUnstressAbove
  U+E4B8, articSoftAccentAbove U+ED40 (supplement), fermataAbove U+E4C0,
  fermataBelow U+E4C1, repeatLeft U+E040, repeatRight U+E041, repeatDots
  U+E043, dynamicPiano U+E520, dynamicMezzo U+E521, dynamicForte U+E522.
  SMuFL advises drawing repeat barlines and hairpins with lines (repeat
  dots as a glyph), not the precomposed glyphs. Each glyph's "Below" form
  is needed where a mark goes under the note.
- **Dec 2 finding not checked again:** "adding marcato says it was added,
  but it is not". Jim to try `>` twice on a note in the Articulations
  section.

## 6. Carried over from Dec 7

- Song Notation Q43 (open): should a sixth chord take the new scale's third
  when a section moves between major and minor?
- Editor Cheat Sheet Q42 (how K and T behave in F2 and F3) and Q21 (a chord
  dialog): still open.
- Library and song numeral standards: applying a progression reads its
  numerals with the song's standard, not the library's.
- `song_notation_test` exits 1 because its default `songs/Demo.song` does
  not exist.
- The meter sprint (Dec 6, section 2) follows the marks work.

## 7. How Jim wants to work

- Build what Jim specifies; ask before an editor or UI behaviour choice,
  with a recommendation.
- No Grep or Glob tool has been available: search with read-only
  `git grep`; read with offset and limit. Bash is for `cargo` and read-only
  `git` only.
- A specification changes only after Jim's conclusion, one document at a
  time, with the wording proposed first.
- Jim runs the program; Claude checks frames with `screen_preview` and the
  converter, and tells Jim what to look for on screen.
