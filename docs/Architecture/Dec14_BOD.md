# Dec 14 beginning of day — restart notes for the next session

Revision 4 — 14 Dec 2026 (end of day: inventory updated and the order agreed; B R and the other whole-line edits keep repeat signs; a repeat plays at least twice; gap 5, the one-bar repeat sign, done; next: the dynamics row depth; new item: lead chords shifted by more than one octave)

Revision 3 — 14 Dec 2026 (end of day: gap 4, the dynamics line, accepted by Jim; next session updates the inventory and sets priorities)

Revision 2 — 14 Dec 2026 (gap 3 finished: keys and dialogs for tempo marks, the section's tempo and key in F3; beats/s dropped; the dynamics placement decided)

Revision 1 — 14 Dec 2026

Written for Claude, to start a fresh session after Jim clears the context.
Branch `f3-editing`; Jim commits and pushes. Read `CLAUDE.md` first, then
this file. Do not read any `docs/` file whole: find the heading with
`git grep -n`, then read 50 to 100 lines around it.

## 0. Next session (from the end of Dec 14)

Jim's instruction: **start with the next item of the agreed order, the
dynamics row depth.** Bring him the plan first, and build only after his
yes.

**Done on Dec 14, after the inventory was updated** (all tested; Jim
tried the one-bar repeat sign in F3 and it works):

- B R kept the bar it changed but rewrote the whole bass line from the
  bars as played, dropping its repeat signs. B R, a library progression
  or rhythm, converting a line between coupled and sampled, and the
  edits outside F3 (interval and chord-tone moves, R, accents) now write
  back in place: repeat signs, tempo marks, octave annotations and the
  other bars stay as written. A sample source written anew takes the
  rhythm line's repeat signs.
- A repeat plays at least twice. B − stops at twice and writes the plain
  `|%`; the song reader refuses `|%0` and `|%1`, naming the bar; F3's
  bracket still spans every repeat but shows the plays only from `×3`.
- Gap 5, the one-bar repeat sign: `| % |` plays the bar before it again
  (the reader writes it out as a copy of that bar, and refuses it in a
  line's first bar and in the first bar inside or after repeat signs);
  F3 draws SMuFL `repeat1Bar` (U+E500) in its place; B / writes it on the
  selected bars of the selected line, R writes it out, note edits on it
  are refused until R; no chord symbol over a lead bar written `%`. The
  atlas is rebuilt with the glyph.
- Documents: Editor Keys Cheat Sheet Revisions 42 and 43 (the repeats row
  cut to its task and keys; "or" in place of "/" throughout), Song
  Notation Revision 56, EFS Revisions 36 and 37, the inventory
  `docs/Architecture/Dec 12 Inventory.csv` Revision 9.

**The agreed order of what is left:**

1. The dynamics row's fixed depth under a single staff (it does not
   measure the lowest ledger line, so a low note's ledger lines can meet a
   dynamic mark), with a render test for where hairpins and dynamics go.
2. The 8va, 8vb and loco signs, drawn wrong today (inventory step 6).
3. The time signature where the meter changes (inventory step 7).
4. Ins and Delete for lines.
5. Larger work, its order to be set later: cues, functions shown as
   their text, the sampled line, voice layers and the grand staff (the
   grand staff waits on its open question in the Editor Draft).
6. Documents: Q42 for F2 (K, F and T there, maybe redundant); removing
   decision history from the specifications (offered, deferred by Jim).

**New item, from Jim at the end of Dec 14: octave shifts on the chords in
the lead.** Some lead chords start too low, and the 8va sign only adds
one octave. Today Alt+↑ or Alt+↓ writes a chord's octave shift in its
brackets (`vi[+P8]`) and refuses a move of more than one octave from the
clef's place. Not yet in the inventory or the order: ask Jim where it
goes, and check how standard notation and lead sheets place such chords
before proposing anything.

**How Jim wants to work now:**

- Approve a feature's plan once, then Claude builds all of it in one step
  and comes back for him to try it; no lists of the `.rs` files changed.
- Documents: Jim decides case by case how much to review; screen and UI
  statements belong in the EFS, never in Song Notation.
- The Editor Keys Cheat Sheet says only what a key does, in a few plain
  words ("Increase or decrease the number of repeats played | B + or
  B −"): no rendering detail, limits or messages, which go to the EFS.
  Write "or", never "/", between keys or tasks.

## 1. How to restart

1. Read `CLAUDE.md` and this file (section 0 first).
2. Run `git status` and `git log -3` to see where the branch stands. The
   work listed in section 0 was not committed when this was written; ask
   Jim whether he has committed it.
3. Run `cargo build --workspace --all-targets`, then
   `cargo test --workspace`. Both passed at the end of Dec 14, and
   `cargo clippy --workspace --all-targets` was clean.
4. The glyph atlas is current, with `repeat1Bar`. If a later change adds a
   glyph, Jim rebuilds it (`cargo run --release -p atlas_tool`); the
   sandbox cannot write `assets/`.

## 2. Where the work stands: the musical-terms audit

Jim asked for a scan of every musical term against standard use, after
the fermata mistake, so that no term is built in a technically wrong way
again. The scan's corrections are all done and carried into the
documents. It left five **gaps**, things the documents promised that were
not built. All five are now done:

| Gap | What | State |
|---|---|---|
| 1 | Thirty-second rests and flags | Done |
| — | E (edit an element's text) fills a short bar with rests or holds an over-full one, and shows its refusal under the field | Done |
| 2 | Common time C and cut time ¢ (`meter C`, `meter CC`) | Done |
| 3 | Tempo marks: metronome marks, `accel.` and `rit.`, and B T to compose them | Done; Jim has seen it run |
| 4 | The dynamics line drawn on the staff, and B Y to compose it | Built and tested; done. |
| 5 | The one-bar repeat sign `| % |` and the B / key, end to end | Done; Jim has seen it run |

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

## 4. Gap 4, the dynamics line: how it was planned (done)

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
