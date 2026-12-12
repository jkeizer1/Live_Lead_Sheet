# Next session — start here

Revision 1 — 12 Dec 2026

## The work

Step 3 of `Dec 12 Inventory.csv`: the dynamics line in F3. The levels `pp`
to `ff`, the crescendo and the diminuendo are not rendered on screen and
have no keys.

Start with a plan for Jim to approve before writing code: where F3 renders
a track's dynamics line, which keys compose it, and how a hairpin runs
across barlines. A key change updates `Editor Keys Cheat Sheet.md` in the
same step. The rules are in Song Notation, section 5 ("Dynamics, in rhythm
notation") and section 8 ("Decided for the marks and the dynamics line").

Test song: `songs_canonical/f3_marks/f3_marks.song`, sections "Dynamics
levels" and "Dynamics ramps".

## Carry over

- **No requirement in the EFS.** No EFS requirement asks for the dynamics
  line to be rendered on screen. Raise it with Jim while planning.
- **The player already plays the dynamics line**
  (`crates/player/src/dynamics_timeline.rs`). The velocity rules are
  settled in Song Notation, section 6: a velocity range per track, marks
  measured from the velocity in force, and studio mark velocities used only
  at `mf`. Nothing there needs changing for step 3.
- **Patterns to reuse in the renderer:**
  - `crates/render/src/staff_marks.rs` places marks at the note.
  - `crates/render/src/staff_curves.rs` draws ties and slurs for a whole
    track after its bars (`PlacedElement`), so a curve can cross barlines.
    Hairpins can follow the same pattern.
- **Music-font glyphs.** Add each glyph to
  `crates/atlas_tool/src/glyph_list.rs`, then rebuild the atlas with
  `cargo run --release -p atlas_tool`. The dynamics glyphs are
  dynamicPiano U+E520, dynamicMezzo U+E521 and dynamicForte U+E522. SMuFL
  advises drawing hairpins as lines.
- **Checking a screen without the window:**
  `cargo run --release -p render --example screen_preview -- 1600 900 song=songs_canonical/f3_marks/f3_marks.song mode=3 entry=N right=N`
  writes `scratch/screen_preview.ppm`. Convert it with
  `python3 -c "from PIL import Image; Image.open('scratch/screen_preview.ppm').save('scratch/screen_preview.png')"`.
- **Known limit, left for later:** ties and slurs do not yet make room for
  marks on the same side of the note.
- **Stale document:** `Dec12_EOD.md`, lines 109–116, still describes the
  old 17-column inventory and its row ids. Fix or drop it, with Jim.
- **Two of Jim's studio files are refused on purpose:**
  `songs/jimssong1.studio` and `songs/jimssong2.studio` give `marcato 20`,
  softer than their accent. Jim chose to leave them.
- **Working note for Claude:** when Jim says STOP, halt all work at once,
  background agents included, and wait for him. It never means stop
  answering his questions.
