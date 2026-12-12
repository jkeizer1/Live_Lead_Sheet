# Dec 12 end of day — handoff for the next session

Revision 1 — 12 Dec 2026

Written for Claude, to start the next session. Branch `f3-editing`; Jim
commits. Read CLAUDE.md first. The Editor Keys Cheat Sheet is Jim's primary
reference: any key or control change updates it in the same step.

Today settled the six items Dec 9 left for Jim (`DEC12_Start_Day.MD`), then
built the first item of the F3 marks sprint, repeat signs, and with it the
bar keys inside repeats and a new key scheme for F3. Nothing is committed.

## 1. Done on Dec 12 (not yet committed)

**Decisions** (record: `docs/Architecture/DEC12_Start_Day.MD`, Q1 to Q4,
all closed).

- Softer and still softer (`<`, `<<`) are drawn as the signs `<` and `<<`
  at the note, as accent and marcato are. Song Notation section 3 says so
  (Revision 41). Not built yet.
- Same-again (`/`) needs nothing: the song reader gives it the chord before
  it, and F3 draws that chord. Writing a line back turns a repeated chord
  into `/`.
- An octave sign that changes nothing (`loco` with no line running, a
  second `+8va`) is a rendering gap: F3 draws every octave sign where it is
  composed. Not built yet.
- Tempo marks are drawn as standard engraving does: a metronome mark (the
  beat's note = the tempo) at the section's first bar and where the tempo
  changes; a ramp as `accel.` or `rit.` with a dashed line to the mark it
  reaches. Song Notation section 5 says so. Not built yet.
- A repeat's play count: first "nothing for twice", then changed by Jim
  after trying it: every repeat has a bracket with its plays, `×2`
  included (see below).

**Repeat signs in F3** (built, tested, seen in `screen_preview` frames).

- F3 draws a repeat's bars once, between repeat barlines (thick and thin
  lines, Bravura's repeat dots), back-to-back repeats sharing the thick
  line. The play strip still writes repeats out (EFS-1.6, the strip in
  play order).
- Over every repeat, a teal bracket from the opening to the closing sign,
  hooks at both ends, the plays (`×2`, `×3`) in the line at its right end.
  While playing, the playhead returns into the repeat and `2 of 3` stands
  above the opening sign in the playhead's amber.
- Where a section's lines have different repeat signs, F3 writes that
  section out and says which two tracks differ, bottom left of the staff.
- The selection steps through a repeat's bars once; a selection stops at
  the closing sign (it would otherwise take in later times through, not
  drawn).
- Code: `crates/composer/src/composed_bars.rs` (the section's bars as
  composed, carried in each `EntryView` as `bars_as_composed`),
  `EntryView::bars_drawn_once` and `drawn_bar_of` in `timeline.rs`, the
  selection in `session.rs` and `session/note_editing.rs`, the drawing in
  `crates/render/src/screen_staff.rs` (`play_order`, `draw_repeat_barline`,
  `draw_repeat_brackets`). `Timeline::build` now takes the song text. The
  atlas gained `repeatDots`, `repeatDot` and `×` (`atlas_tool` rerun).

**Bar keys inside repeats** (built, tested). Insert, delete, duplicate and
move work inside a repeat, in every line together. They are planned on the
bars as written (`section_bars.rs`, `WrittenPlan`), and the result is read
back and checked time through time. A bar inserted before a repeat's first
bar stands outside it; after its last bar, inside. Deleting a repeat's end
bar moves its sign to the bar now at that end; deleting its only bar
deletes the repeat. Moving a bar across a repeat sign is refused (no rule
yet). Every line must have the same repeat signs, or the bar keys refuse
and name the two lines.

**New sample source bars** take the clef's default note (the I chord on a
chord track, the tonic placed by the clef on a single-note track, the
clef's middle line on a MIDI note track), the same note R gives with no
lead chord (`work_music::clef_default`).

**F3 key scheme** (built, tested; Jim chose it, modelled on Blender's
operators). Linux Mint (Cinnamon) takes Ctrl+Alt+arrows for workspaces,
which had made moving bars impossible.

- B, then a key, for the selected bars: Left/Right move, Ins / Shift+Ins
  insert after / before (before a repeat's first bar: outside it), Alt+Ins
  insert before, inside the repeat (the repeat's new first bar), Del delete, D duplicate, R repeat signs on/off,
  + / − plays. S, then a key, for the section: Left/Right previous / next,
  Enter the settings form. While the letter waits, the bottom hint line
  lists its keys; Left, Right, + and − may be pressed again; Esc or any
  other key ends it, and that key does nothing.
- Ctrl+Left/Right step bars in F3, Ctrl+Shift+Left/Right select by bars;
  in the other modes Ctrl+Left/Right still step sections.
- Bass from the lead's roots is Shift+B in every mode.
- Removed from F3: `%`, `{ }`, the Alt bar keys and Ctrl+Alt+arrows; F3
  swallows them (and Shift+D, which reached "duplicate entry").
- Code: `Operator` and `operator_command` in `session.rs`, `operator_key`
  and `unused_in_section_editor` in `crates/app/src/key_map.rs`, hint lines
  in `crates/render/src/screen.rs`. The key map now has tests (the first).

**Documents changed today**: Song Notation (Revision 41), Editor Keys Cheat
Sheet (to Revision 30), Editor Cheat Sheet (Bars section as a quick
reference, then the new keys, to Revision 17; one stale mention left, see
section 3), Editor Draft (a **Bars.** paragraph with the detail,
Revision 13), README (F3 keys), CLAUDE.md (search with `git grep
--untracked` when the Grep tool is missing), `DEC12_Start_Day.MD`.

**Tests and canonical files**: new `songs_canonical/composed_bars/` (one
section per case, including a sampled section); the composer's two library
files name the key map tests as a reader. 186 composer tests, 11 app tests;
clippy pedantic clean.

## 2. Not done, in order

1. Jim tries the build: repeats drawn once with brackets, the bar keys
   inside repeats, and the B / S keys on Mint.
2. The rest of the F3 marks sprint (Dec 9 handoff, section 4, and `Dec 12
   Inventory.csv`, whose last column says where each row stands; keep the
   inventory as a dated CSV, not Markdown, since it has 17 columns): softer and still softer as `<` `<<` (A3, A4); legato
   slur and fermata (A6 to A8); ties across barlines and on the rhythm line
   (T1, T2); accent, marcato and staccato as glyphs at the note (A1, A2,
   A5); the dynamics line (D1 to D3); tempo marks and ramps (M1, M2); cues
   (Q1, Q2); octave sign placement, and drawing a sign that changes nothing
   (O1 to O3). `/` (C1) needs nothing.
3. Symbol keys by the character typed (Dec 9 handoff, section 4, "Also
   tomorrow"): not started. The mark keys still read the US keyboard's
   physical keys.
4. Time signatures where the meter changes (X1), before the meter sprint.

## 3. Open, and settled late

- Settled at the end of the day (Jim): a bar does not move across a repeat
  sign; the refusal stays. The letter-then-key pattern may grow to other
  objects, but each one is analysed for clarity and convenience before it
  changes (UI optimisation work), never by default.
- The Editor Cheat Sheet's "as B does" (Copy, cut and paste) now reads "as
  Shift+B does".
- Carried from Dec 7 and Dec 9: Song Notation Q43 (a sixth chord between
  major and minor), Editor Cheat Sheet Q42 and Q21, the library numeral
  standard, `song_notation_test` exiting 1 (no `songs/Demo.song`).

## 4. The environment

- No Grep or Glob tool in this setup (for about two months). Search with
  `git grep -n --untracked` and list files with `git ls-files --cached
  --others --exclude-standard` (CLAUDE.md now says so).
- `~/.claude` is denied, so Claude's memory folder and the status line
  cannot be written. Lessons carry over only through CLAUDE.md and these
  handoffs. Work with this as it is.
- `screen_preview` has no step that presses B or S; the operator keys are
  tested in `key_map.rs`, and on screen only by Jim.

## 5. How Jim wants to work (learned today)

- State the issue and its implications plainly; no hedged questions that
  the documents or Jim's earlier decisions already answer. Where standard
  engraving decides, apply it and say which convention.
- Never name a document code without saying what it requires.
- Quick reference documents (the cheat sheets) hold keys only; the detail
  goes in Editor Draft.
- Plain words: "deleted", not "goes".
- Proposals for a whole scheme are welcome when keys grow awkward; Jim
  decides, then the code and the documents change together.
