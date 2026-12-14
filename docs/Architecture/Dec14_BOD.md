# Dec 14 beginning of day — restart notes for the next session

Revision 3 — 14 Dec 2026 (end of day: gap 4, the dynamics line, accepted by Jim; next session updates the inventory and sets priorities)

Revision 2 — 14 Dec 2026 (gap 3 finished: keys and dialogs for tempo marks, the section's tempo and key in F3; beats/s dropped; the dynamics placement decided)

Revision 1 — 14 Dec 2026

Written for Claude, to start a fresh session after Jim clears the context.
Branch `f3-editing`; Jim commits and pushes. Read `CLAUDE.md` first, then
this file. Do not read any `docs/` file whole: find the heading with
`git grep -n`, then read 50 to 100 lines around it.

## 0. Next session (from the end of Dec 14)

Jim's instruction: **update the inventory, then prioritize with him.**

- Gaps 3 (tempo marks) and 4 (the dynamics line, B Y) are done and
  accepted by Jim. Gap 5 (the one-bar repeat sign `| % |` and B %, end to
  end) is the last gap of the audit.
- The inventory is `docs/Architecture/Dec 12 Inventory.csv`. Update its
  states from this file and the work since Dec 12 (read it in parts; it
  is a table, so `git grep -n` a keyword first), add what is new, and
  bring Jim a short list of what is left, with a proposed order. Agree the
  order with him before building anything.
- Known open items to put on that list: gap 5; Ins and Delete for lines;
  Q42 for F2 (K, F and T there, maybe redundant); a render test for the
  hairpin and dynamics placement; the dynamics row's fixed depth under a
  single staff (it does not measure the lowest ledger line); removing
  decision history from the specifications (offered, deferred by Jim).
- Housekeeping Jim may not have done: `git rm` of
  `songs_canonical/song_file/tempo_before_meter_and_per_second.song` and
  `songs_canonical/song_file/fractional_tempo_per_second.song` (replaced;
  no test reads them); rebuilding the glyph atlas for the dynamics glyphs.
- How Jim wants to work now: approve a feature's plan once, then Claude
  builds all of it in one step and comes back for him to try it; no lists
  of the `.rs` files changed. Documents: Jim decides case by case how much
  to review; screen and UI statements belong in the EFS, never in Song
  Notation; the Editor Keys Cheat Sheet holds keys, not screen positions.

## 1. How to restart

1. Read `CLAUDE.md` and this file (section 0 first).
2. Run `git status` and `git diff --stat` to see the work in progress.
   Nothing since commit `0528a84` may be committed yet; ask Jim.
3. Run `cargo build --workspace --all-targets`, then
   `cargo test --workspace`. Both passed at the end of Dec 14, and
   `cargo clippy --workspace --all-targets` was clean.
4. Ask Jim whether he has rebuilt the glyph atlas
   (`cargo run --release -p atlas_tool`). The sandbox cannot write
   `assets/`. Until he does, F3 stops with "glyph atlas has no … glyph"
   for the dynamics letters.

## 2. Where the work stands: the musical-terms audit

Jim asked for a scan of every musical term against standard use, after
the fermata mistake, so that no term is built in a technically wrong way
again. The scan's corrections are all done and carried into the
documents. It left five **gaps**, things the documents promise that are
not built:

| Gap | What | State |
|---|---|---|
| 1 | Thirty-second rests and flags | Done |
| — | E (edit an element's text) fills a short bar with rests or holds an over-full one, and shows its refusal under the field | Done |
| 2 | Common time C and cut time ¢ (`meter C`, `meter CC`) | Done |
| 3 | Tempo marks: metronome marks, `accel.` and `rit.`, and B T to compose them | Done; Jim has seen it run |
| 4 | The dynamics line drawn on the staff, and B Y to compose it | Built and tested; Jim has not yet seen it run, and must rebuild the atlas (6 dynamics glyphs) |
| 5 | The one-bar repeat sign `| % |` and the B % key, end to end | Pending |

Also not built, and not part of the gaps: Ins and Delete for lines.
Offered and deferred by Jim: removing decision history from the
specifications (for example the spelling table in Song Notation
Revisions 14 and 15).

## 3. Gap 3, tempo marks: what was built

- `crates/composer/src/timeline.rs`:
  - Each `BarView` carries `tempo_mark: Option<TempoMarkView>`: the tempo
    that starts there and, for a ramp, a `TempoRampView` with the tempo it
    reaches and its bar count.
  - `tempo_marks_by_bar` builds these from the section's marks. The first
    bar falls back to the tempo the view plays at: the entry's when an
    entry is shown, the section's own when it is shown as composed.
- `crates/render/src/screen_staff.rs`:
  - `metronome_note` picks the beat's note: a quarter in 4/4, a half in
    2/2, an eighth in 3/8, and dotted in compound time.
  - `TempoMarkPlace` and `draw_tempo_mark` draw the mark on the text row
    above the staff, after the section name.
  - A ramp is drawn as the starting mark, then `accel.` or `rit.`, then a
    dashed line to the bar where it arrives, where the mark of the tempo
    it reaches is drawn. If that bar is off screen, the line runs to the
    edge.
- `crates/atlas_tool/src/glyph_list.rs` has 53 glyphs, including the
  metronome notes (whole, half, quarter, eighth, sixteenth) and the
  metronome dot.
- Tests:
  - `the_metronome_note_is_the_beat_dotted_in_compound_time` in render.
  - `bars_carry_their_tempo_marks` in composer, which reads the new song
    `songs_canonical/timeline/tempo_mark_views.song`.
  - README lists the new `timeline/` folder.
- First built without keys to compose the marks, which the plan of Dec 12
  required. Finished on Dec 14:
  - B T opens the tempo mark dialog (`session/tempo_mark_dialog.rs`,
    `tempo_mark_edit.rs`), from any bar a ramp covers too.
  - T in F3 opens the section tempo dialog (`session/section_tempo_dialog.rs`),
    and K in F3 opens F1's key grid for the section's key.
  - F3 draws an entry played several times once (`×3`, `2 of 3` while
    playing); tempo marks have a row of their own over the first note, in
    the soft colour; the section's key and tempo and the entry's tempo and
    key stand in the left column.
  - beats/s is no longer read; Song Notation, Data Model, Musical Time and
    Clock and the Editor Draft say so.
  - The Editor Keys Cheat Sheet (Revision 39), the Editor Cheat Sheet
    (Revision 22, Q42 decided for F3, still open for F2) and EFS-5.12 are
    updated.

**What Jim should see** with
`cargo run --release -p app -- songs_canonical/tempo_marks/tempo_marks.song`
in F3:

- ♩ = 100 at the start of "Steps", then ♩ = 120 at its bar 3.
- In "Ramp", ♩ = 120 rit. with a dashed line to ♩ = 60.
- Any 6/8 song shows a dotted quarter.

## 4. Next: gap 4, the dynamics line

**What the documents say.** Song Notation, section 5, under "Dynamics, in
rhythm notation":

- A track may have a line marked `dynamics`, holding the levels
  `pp p mp mf f ff`, crescendo `<` and diminuendo `>`, and the stretch `r`.
- On the screen the line is drawn above the staff (or its highest ledger
  line) and below the chords.
- The letters are drawn in italics, and the crescendo and diminuendo as
  elongated signs (hairpins).

**What exists.** Reading and playing are built:

- `crates/vocabulary/src/dynamics.rs` and `velocity_range.rs`.
- In `crates/song_text`, the parsing (`rhythm_bar.rs`, `song_line.rs`,
  `song_file.rs` and `line_places.rs`).
- Test songs in `songs_canonical/dynamics/`.

Nothing in `crates/render` or `crates/composer/src/timeline.rs` handles
dynamics yet: drawing starts from nothing.

**Placement, decided by Jim on Dec 14.** Dynamics follow standard
engraving: *below* the staff, and *between* the two staves of a grand
staff. Never above: the song has no vocal lines. Rendering is not Song
Notation's: its "On the screen" bullet is gone, and EFS-5.12 now says
where the line is rendered (Revision 33). The bullets above that quote
Song Notation on the screen are out of date.

**Then propose a plan in the same shape as gap 3**, and wait for Jim's yes:

1. What F3 draws from (timeline): each bar's dynamics, as levels at their
   places and hairpins with a start and an end, possibly running across
   bars.
2. Drawing (render), in the place Jim chose.
3. Glyphs: the SMuFL dynamics letters (`dynamicPiano`, `dynamicMezzo`,
   `dynamicForte`, and the combined `dynamicPP`, `dynamicMP`,
   `dynamicMF`, `dynamicFF`, in the U+E520 range). Hairpins are drawn as
   lines, as SMuFL advises. Check the codepoints in the SMuFL table before
   adding them. Jim rebuilds the atlas.
4. Tests: one test that the timeline carries the marks, reading
   `songs_canonical/dynamics/dynamics.song` or a new song in
   `songs_canonical/timeline/`, and a render test where there is logic to
   test.

## 5. How Jim wants to work (the reminders that matter most)

- Propose one change at a time and wait for an explicit yes. Never change
  anything while a point is being discussed. When Jim says stop, stop
  completely.
- Never contradict or question Jim's memory. State only what the code or
  document says.
- Carry a decision into the specifications one document at a time, with
  Jim's yes for each. Specifications state the result, never the history
  (no dates or "decided by Jim" in their text; revision lines are fine).
- Keep proposals short: a definition first, then bullet points.
- Task words in key tables mirror the key ("Insert…" for Ins, "Copy…" for
  `"`, "Undo…" for U).
- Any key change updates the Editor Keys Cheat Sheet and bumps its
  revision. Keys no longer go into README.
- The Editor Draft is Claude's to keep accurate.
- Musical terms must match standard use. Check a reference before using or
  building one.
- Use `cargo fmt -p <crate>`, never `--all`.
