//! The marks drawn at a note (Song Notation, section 3; EFS-1.5c): staccato,
//! accent, softer and still softer, marcato and the fermata, placed as
//! engraving places them in a single voice.
//!
//! Staccato, accent and the softer signs go on the notehead side, the side
//! away from the stem, nearest the note first: the staccato dot, then the
//! accent or softer sign. Inside the staff a mark is centred in a space,
//! never on a line. Marcato and the fermata stand above the staff whatever
//! the stem does, clear of the notes, stem and flag, the fermata outermost.
//! Glyph sizes are Bravura's (`assets/fonts/bravura/Bravura.json`), in
//! staff spaces; an "Above" glyph sits on its baseline, a "Below" glyph
//! hangs from it.

use vocabulary::rhythm_pattern::{AccentLevel, ElementMarks};

use crate::canvas::{Align, Canvas};
use crate::error::RenderError;

const ACCENT_ABOVE: char = '\u{E4A0}';
const ACCENT_BELOW: char = '\u{E4A1}';
const STACCATO_ABOVE: char = '\u{E4A2}';
const STACCATO_BELOW: char = '\u{E4A3}';
const MARCATO_ABOVE: char = '\u{E4AC}';
const FERMATA_ABOVE: char = '\u{E4C0}';

/// Heights from Bravura's bounding boxes, in staff spaces.
const ACCENT_HEIGHT_SPACES: f32 = 0.98;
const STACCATO_HEIGHT_SPACES: f32 = 0.336;
const MARCATO_HEIGHT_SPACES: f32 = 1.016;
const FERMATA_HEIGHT_SPACES: f32 = 1.33;
/// The softer signs `<` and `<<` are text: no standard sign exists. Their
/// size, and about how tall the `<` stands at that size.
const SOFTER_EM_SPACES: f32 = 1.3;
const SOFTER_HEIGHT_SPACES: f32 = 0.8;
/// The clear gap between a note and its first mark, and between two marks.
const GAP_SPACES: f32 = 0.25;
/// A notehead's half height: half a space.
const HALF_NOTEHEAD_SPACES: f32 = 0.5;
/// Steps are half spaces.
const STEPS_PER_SPACE: f32 = 2.0;
/// The top line, in steps from the bottom line.
const TOP_LINE_STEP: f32 = 8.0;
/// One em of a Bravura glyph is 4 staff spaces.
const SPACES_PER_EM: f32 = 4.0;

/// Where one staff holds an element's notes (or rest), for placing its
/// marks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkAnchor {
    /// The staff's bottom line, in pixels.
    pub bottom_y: f32,
    /// The staff space, in pixels.
    pub space: f32,
    /// The middle of the noteheads (or of the rest), across.
    pub centre_x: f32,
    /// The highest and the lowest note, in steps (half spaces) from the
    /// bottom line; for a rest, its middle.
    pub highest_step: i32,
    pub lowest_step: i32,
    /// Whether the notehead side, away from the stem, is above.
    pub notehead_side_above: bool,
    /// The highest point the element reaches: the top of an up stem with
    /// its flag, or of the top notehead or rest, in pixels.
    pub top_y: f32,
}

impl MarkAnchor {
    fn y_of_step(&self, step: f32) -> f32 {
        self.bottom_y - step * self.space / STEPS_PER_SPACE
    }

    fn top_line_y(&self) -> f32 {
        self.y_of_step(TOP_LINE_STEP)
    }
}

/// Where the centre of a mark `height_steps` tall goes, outward from
/// `edge_steps` in `direction` (+1 up, −1 down), in steps. Inside the staff
/// it moves outward to the middle of a space, which is an odd step.
fn mark_centre_steps(edge_steps: f32, height_steps: f32, direction: f32) -> f32 {
    let centre: f32 = edge_steps + direction * (GAP_SPACES * STEPS_PER_SPACE + height_steps / 2.0);
    if !(0.0..=TOP_LINE_STEP).contains(&centre) {
        return centre;
    }
    let outward: f32 = if direction > 0.0 {
        centre.ceil()
    } else {
        centre.floor()
    };
    // An even step is a line: go on to the space beyond.
    if outward.rem_euclid(2.0) < 0.5 {
        outward + direction
    } else {
        outward
    }
}

/// One mark on the notehead side: its glyph above and below, or its text.
enum NoteheadSideMark {
    Glyph {
        above: char,
        below: char,
        height_spaces: f32,
    },
    Text(&'static str),
}

/// The notehead-side marks an element carries, nearest the note first.
fn notehead_side_marks(marks: ElementMarks) -> Vec<NoteheadSideMark> {
    let mut list: Vec<NoteheadSideMark> = Vec::new();
    if marks.staccato() {
        list.push(NoteheadSideMark::Glyph {
            above: STACCATO_ABOVE,
            below: STACCATO_BELOW,
            height_spaces: STACCATO_HEIGHT_SPACES,
        });
    }
    match marks.accent() {
        AccentLevel::Accent => list.push(NoteheadSideMark::Glyph {
            above: ACCENT_ABOVE,
            below: ACCENT_BELOW,
            height_spaces: ACCENT_HEIGHT_SPACES,
        }),
        AccentLevel::Softer => list.push(NoteheadSideMark::Text("<")),
        AccentLevel::StillSofter => list.push(NoteheadSideMark::Text("<<")),
        // Marcato stands above the staff (see `draw_above_staff`).
        AccentLevel::Normal | AccentLevel::Marcato => {}
    }
    list
}

/// The marks of an element on a pitch staff. `top` is the highest staff
/// holding the element's notes and `bottom` the lowest (the same staff
/// unless on a grand staff). Returns the top of the highest mark drawn, or
/// of the element, in pixels, so what stands above can clear it.
///
/// # Errors
///
/// When a glyph is missing from the atlas.
pub fn draw_staff_marks(
    canvas: &mut Canvas<'_>,
    marks: ElementMarks,
    top: MarkAnchor,
    bottom: MarkAnchor,
    color: [f32; 4],
) -> Result<f32, RenderError> {
    let above: bool = top.notehead_side_above;
    let anchor: MarkAnchor = if above { top } else { bottom };
    let direction: f32 = if above { 1.0 } else { -1.0 };
    let em: f32 = SPACES_PER_EM * anchor.space;
    // The outer edge of the outer notehead, in steps.
    let mut edge_steps: f32 = if above {
        f32_step(anchor.highest_step) + HALF_NOTEHEAD_SPACES * STEPS_PER_SPACE
    } else {
        f32_step(anchor.lowest_step) - HALF_NOTEHEAD_SPACES * STEPS_PER_SPACE
    };
    let mut notehead_side_drawn: bool = false;
    for mark in notehead_side_marks(marks) {
        let height_spaces: f32 = match mark {
            NoteheadSideMark::Glyph { height_spaces, .. } => height_spaces,
            NoteheadSideMark::Text(_) => SOFTER_HEIGHT_SPACES,
        };
        let height_steps: f32 = height_spaces * STEPS_PER_SPACE;
        let centre_steps: f32 = mark_centre_steps(edge_steps, height_steps, direction);
        let centre_y: f32 = anchor.y_of_step(centre_steps);
        let half_height_pixels: f32 = height_spaces * anchor.space / 2.0;
        match mark {
            NoteheadSideMark::Glyph {
                above: glyph_above,
                below: glyph_below,
                ..
            } => {
                let (glyph, baseline_y): (char, f32) = if above {
                    (glyph_above, centre_y + half_height_pixels)
                } else {
                    (glyph_below, centre_y - half_height_pixels)
                };
                let left_x: f32 = anchor.centre_x - canvas.music_advance(glyph, em) / 2.0;
                canvas.music(glyph, left_x, baseline_y, em, color)?;
            }
            NoteheadSideMark::Text(text) => {
                canvas.text(
                    text,
                    anchor.centre_x,
                    centre_y + half_height_pixels,
                    SOFTER_EM_SPACES * anchor.space,
                    Align::Center,
                    color,
                )?;
            }
        }
        edge_steps = centre_steps + direction * height_steps / 2.0;
        notehead_side_drawn = true;
    }
    // Above the staff: clear of the top line, the element, and any
    // notehead-side marks drawn above.
    let mut clear_y: f32 = top.top_line_y().min(top.top_y);
    if above && notehead_side_drawn {
        clear_y = clear_y.min(anchor.y_of_step(edge_steps));
    }
    draw_above_staff(canvas, marks, top.centre_x, clear_y, top.space, color)
}

/// Marcato and the fermata, stacked upward from `clear_y`, marcato nearer.
/// Returns the top of the highest one drawn, or `clear_y` when none is.
fn draw_above_staff(
    canvas: &mut Canvas<'_>,
    marks: ElementMarks,
    centre_x: f32,
    clear_y: f32,
    space: f32,
    color: [f32; 4],
) -> Result<f32, RenderError> {
    let em: f32 = SPACES_PER_EM * space;
    let mut edge_y: f32 = clear_y;
    let mut stacked: Vec<(char, f32)> = Vec::new();
    if marks.accent() == AccentLevel::Marcato {
        stacked.push((MARCATO_ABOVE, MARCATO_HEIGHT_SPACES));
    }
    if marks.fermata() {
        stacked.push((FERMATA_ABOVE, FERMATA_HEIGHT_SPACES));
    }
    for (glyph, height_spaces) in stacked {
        let baseline_y: f32 = edge_y - GAP_SPACES * space;
        let left_x: f32 = centre_x - canvas.music_advance(glyph, em) / 2.0;
        canvas.music(glyph, left_x, baseline_y, em, color)?;
        edge_y = baseline_y - height_spaces * space;
    }
    Ok(edge_y)
}

/// The marks of an element on a rhythm line, all above it, stacked upward
/// from `clear_y` (the top of its stem and flag): staccato, then the accent
/// or softer sign, then marcato, then the fermata. The rhythm line's stems
/// always go up, so this is the stem side. Returns the top of the highest
/// mark, or `clear_y` when none is drawn.
///
/// # Errors
///
/// When a glyph is missing from the atlas.
pub fn draw_rhythm_marks(
    canvas: &mut Canvas<'_>,
    marks: ElementMarks,
    centre_x: f32,
    clear_y: f32,
    space: f32,
    color: [f32; 4],
) -> Result<f32, RenderError> {
    let em: f32 = SPACES_PER_EM * space;
    let mut edge_y: f32 = clear_y;
    for mark in notehead_side_marks(marks) {
        let baseline_y: f32 = edge_y - GAP_SPACES * space;
        match mark {
            NoteheadSideMark::Glyph {
                above,
                height_spaces,
                ..
            } => {
                let left_x: f32 = centre_x - canvas.music_advance(above, em) / 2.0;
                canvas.music(above, left_x, baseline_y, em, color)?;
                edge_y = baseline_y - height_spaces * space;
            }
            NoteheadSideMark::Text(text) => {
                canvas.text(
                    text,
                    centre_x,
                    baseline_y,
                    SOFTER_EM_SPACES * space,
                    Align::Center,
                    color,
                )?;
                edge_y = baseline_y - SOFTER_HEIGHT_SPACES * space;
            }
        }
    }
    draw_above_staff(canvas, marks, centre_x, edge_y, space, color)
}

/// A step count as a float, for placing marks between steps.
fn f32_step(step: i32) -> f32 {
    // Steps are small counts, exact in f32.
    #[allow(clippy::cast_precision_loss)]
    let steps: f32 = step as f32;
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inside_the_staff_a_mark_is_centred_in_a_space() {
        // A staccato (0.672 steps tall) above a note on the middle line
        // (step 4, its top at 5): 5 + 0.5 + 0.336 = 5.836, out to the space
        // at step 7.
        let centre: f32 = mark_centre_steps(5.0, STACCATO_HEIGHT_SPACES * 2.0, 1.0);
        assert!((centre - 7.0).abs() < 1e-6, "{centre}");
        // Below a note in the space at step 3 (its bottom at 2): 2 − 0.836 =
        // 1.164, out to the space at step 1.
        let below: f32 = mark_centre_steps(2.0, STACCATO_HEIGHT_SPACES * 2.0, -1.0);
        assert!((below - 1.0).abs() < 1e-6, "{below}");
    }

    #[test]
    fn outside_the_staff_a_mark_keeps_its_gap() {
        // Above a note at step 10 (its top at 11): 11 + 0.5 + 0.98 = 12.48.
        let centre: f32 = mark_centre_steps(11.0, ACCENT_HEIGHT_SPACES * 2.0, 1.0);
        assert!((centre - 12.48).abs() < 1e-4, "{centre}");
    }

    #[test]
    fn staccato_comes_nearest_the_note_and_marcato_is_not_on_the_notehead_side() {
        let marks: ElementMarks = ElementMarks::new(AccentLevel::Accent, true, false, false);
        let list: Vec<NoteheadSideMark> = notehead_side_marks(marks);
        assert!(matches!(
            list[0],
            NoteheadSideMark::Glyph {
                above: STACCATO_ABOVE,
                ..
            }
        ));
        assert!(matches!(
            list[1],
            NoteheadSideMark::Glyph {
                above: ACCENT_ABOVE,
                ..
            }
        ));
        let marcato: ElementMarks = ElementMarks::new(AccentLevel::Marcato, false, false, false);
        assert!(notehead_side_marks(marcato).is_empty());
    }
}
