//! Ties and legato slurs on a pitch staff (Song Notation, section 3;
//! EFS-1.5c), drawn as engraving draws them: thin curves, thickest in the
//! middle (Bravura's engraving defaults: 0.1 staff spaces at the ends, 0.22
//! in the middle).
//!
//! A tie joins a note to the same note that follows it, across a barline if
//! need be, and curves away from the stem; in a chord the upper notes' ties
//! curve up and the lower ones down. A legato slur spans a run of notes
//! joined by `_`, from its first note to the note after the last `_`. It
//! goes on the notehead side when every stem in the run points the same way,
//! else above, and arches high enough to clear the notes it spans. A tie or
//! slur whose next note lies beyond the strip runs to the strip's right end.

use crate::canvas::Canvas;
use crate::staff_marks::MarkAnchor;

/// Bravura's engraving defaults, in staff spaces.
const ENDPOINT_THICKNESS_SPACES: f32 = 0.1;
const MIDPOINT_THICKNESS_SPACES: f32 = 0.22;
/// Bravura's noteheadBlack width, in staff spaces.
const NOTEHEAD_SPACES: f32 = 1.18;
/// Straight pieces a curve is drawn with.
const SEGMENTS: u16 = 16;
/// A tie starts and ends this far from the noteheads, across, and this far
/// from their middles, up or down, in staff spaces.
const TIE_END_GAP_SPACES: f32 = 0.15;
const TIE_END_OFFSET_SPACES: f32 = 0.45;
/// How high a tie arches: a share of its length, within these bounds, in
/// staff spaces.
const TIE_RISE_SHARE: f32 = 0.15;
const TIE_RISE_LEAST_SPACES: f32 = 0.35;
const TIE_RISE_MOST_SPACES: f32 = 0.8;
/// A slur's ends sit this far beyond the notes' outer edges, and it clears
/// the notes it spans by this much, in staff spaces.
const SLUR_END_GAP_SPACES: f32 = 0.5;
const SLUR_CLEARANCE_SPACES: f32 = 0.5;
const SLUR_RISE_SHARE: f32 = 0.1;
const SLUR_RISE_LEAST_SPACES: f32 = 0.6;
const SLUR_RISE_MOST_SPACES: f32 = 4.0;
/// Steps are half spaces.
const STEPS_PER_SPACE: f32 = 2.0;

/// One staff's share of an element: where its marks go, and its notes.
#[derive(Debug, Clone, PartialEq)]
pub struct StaffNotes {
    /// Which staff of the track (0 is the top one).
    pub staff_index: usize,
    pub anchor: MarkAnchor,
    /// The notes, in steps from the bottom line.
    pub steps: Vec<i32>,
    /// The lowest point the element reaches: the bottom of a down stem, or
    /// of the bottom notehead, in pixels.
    pub low_y: f32,
    /// Whether the stem goes up; `None` for a whole note or a rest.
    pub stem_up: Option<bool>,
}

/// An element as drawn, for the ties and slurs that join it to the next.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedElement {
    /// The staves holding its notes, top first; empty for an element no
    /// staff holds.
    pub staves: Vec<StaffNotes>,
    pub rest: bool,
    pub tied_to_next: bool,
    pub legato: bool,
}

impl PlacedElement {
    fn top(&self) -> Option<&StaffNotes> {
        self.staves.first()
    }

    fn bottom(&self) -> Option<&StaffNotes> {
        self.staves.last()
    }
}

fn step_y(anchor: &MarkAnchor, step: i32) -> f32 {
    // Steps are small counts, exact in f32.
    #[allow(clippy::cast_precision_loss)]
    let steps: f32 = step as f32;
    anchor.bottom_y - steps * anchor.space / STEPS_PER_SPACE
}

fn notehead_left_x(anchor: &MarkAnchor) -> f32 {
    anchor.centre_x - NOTEHEAD_SPACES * anchor.space / 2.0
}

fn notehead_right_x(anchor: &MarkAnchor) -> f32 {
    anchor.centre_x + NOTEHEAD_SPACES * anchor.space / 2.0
}

/// Whether the tie of the note at `position` (0 the lowest) of a chord of
/// `count` notes curves up: away from the stem for a single note; in a
/// chord the upper half curves up and the lower half down, the middle note
/// away from the stem.
fn tie_curves_up(position: usize, count: usize, notehead_side_above: bool) -> bool {
    if 2 * position + 1 == count {
        notehead_side_above
    } else {
        2 * position + 1 > count
    }
}

/// Whether a slur goes above its notes: on the notehead side when every
/// stem in the run points the same way (`Some(true)` is up), else above.
fn slur_above(stems: &[Option<bool>]) -> bool {
    match stems.first().copied().flatten() {
        Some(up) if stems.iter().all(|stem: &Option<bool>| *stem == Some(up)) => !up,
        _ => true,
    }
}

/// A curve from `start` to `end` whose middle stands `rise` pixels off the
/// straight line between them, upward for a positive `rise`. Drawn as a
/// quadratic Bézier: at the fraction t of the way along, the curve stands
/// 4 × t × (1 − t) × rise off the line, `rise` at the middle.
fn draw_curve(
    canvas: &mut Canvas<'_>,
    start: (f32, f32),
    end: (f32, f32),
    rise: f32,
    space: f32,
    color: [f32; 4],
) {
    let point = |t: f32| -> (f32, f32) {
        let x: f32 = start.0 + (end.0 - start.0) * t;
        let line_y: f32 = start.1 + (end.1 - start.1) * t;
        // Screen y grows downward, so a rise is subtracted.
        (x, line_y - 4.0 * t * (1.0 - t) * rise)
    };
    let segments: f32 = f32::from(SEGMENTS);
    for index in 0..SEGMENTS {
        let t0: f32 = f32::from(index) / segments;
        let t1: f32 = f32::from(index + 1) / segments;
        let middle_t: f32 = f32::midpoint(t0, t1);
        // Thickest at the middle: 4 × t × (1 − t) is 1 there, 0 at the ends.
        let thickness_spaces: f32 = ENDPOINT_THICKNESS_SPACES
            + (MIDPOINT_THICKNESS_SPACES - ENDPOINT_THICKNESS_SPACES)
                * 4.0
                * middle_t
                * (1.0 - middle_t);
        canvas.line(point(t0), point(t1), thickness_spaces * space, color);
    }
}

/// How high a tuplet's curve arches over its notes, and the room left open
/// at its middle for the number, in staff spaces.
const TUPLET_RISE_SPACES: f32 = 0.7;
const TUPLET_GAP_SPACES: f32 = 1.3;
/// The tuplet number's size, and how far its baseline stands below the
/// top of the curve, so the number is centred on that top, in staff spaces.
const TUPLET_NUMBER_SPACES: f32 = 1.3;
const TUPLET_NUMBER_DROP_SPACES: f32 = 0.47;

/// A tuplet as engraving marks it: a curve over its notes, from the left
/// edge of the first notehead to the right edge of the last, its ends at
/// `ends_y`, and the number (`3` for a triplet) at the middle of the curve,
/// in a gap left open for it. `first_x` and `last_x` are where the first
/// and last noteheads start.
///
/// # Errors
///
/// When the atlas lacks a digit of the number.
pub fn draw_tuplet(
    canvas: &mut Canvas<'_>,
    (first_x, last_x): (f32, f32),
    ends_y: f32,
    number: &str,
    space: f32,
    color: [f32; 4],
) -> Result<(), crate::error::RenderError> {
    let start: (f32, f32) = (first_x, ends_y);
    let end: (f32, f32) = (last_x + NOTEHEAD_SPACES * space, ends_y);
    let rise: f32 = TUPLET_RISE_SPACES * space;
    let middle_x: f32 = f32::midpoint(start.0, end.0);
    let half_gap: f32 = TUPLET_GAP_SPACES * space / 2.0;
    // The curve as in `draw_curve`, less the pieces in the number's gap.
    let point = |t: f32| -> (f32, f32) {
        let x: f32 = start.0 + (end.0 - start.0) * t;
        // Screen y grows downward, so a rise is subtracted.
        (x, ends_y - 4.0 * t * (1.0 - t) * rise)
    };
    let segments: f32 = f32::from(SEGMENTS);
    for index in 0..SEGMENTS {
        let t0: f32 = f32::from(index) / segments;
        let t1: f32 = f32::from(index + 1) / segments;
        let (from, to): ((f32, f32), (f32, f32)) = (point(t0), point(t1));
        if (f32::midpoint(from.0, to.0) - middle_x).abs() < half_gap {
            continue;
        }
        canvas.line(from, to, ENDPOINT_THICKNESS_SPACES * space * 1.5, color);
    }
    canvas.text(
        number,
        middle_x,
        ends_y - rise + TUPLET_NUMBER_DROP_SPACES * space,
        TUPLET_NUMBER_SPACES * space,
        crate::canvas::Align::Center,
        color,
    )?;
    Ok(())
}

/// The ties and slurs of a track's elements, in the order the strip shows
/// them. `strip_right_x` is where the strip ends, for a tie or slur whose
/// next note is not shown.
pub fn draw_ties_and_slurs(
    canvas: &mut Canvas<'_>,
    elements: &[PlacedElement],
    strip_right_x: f32,
    color: [f32; 4],
) {
    // Rests and elements no staff holds are skipped: a tie or slur joins
    // notes.
    let notes: Vec<&PlacedElement> = elements
        .iter()
        .filter(|element: &&PlacedElement| !element.rest && !element.staves.is_empty())
        .collect();
    for (index, element) in notes.iter().enumerate() {
        let next: Option<&PlacedElement> = notes.get(index + 1).copied();
        if element.tied_to_next {
            draw_ties(canvas, element, next, strip_right_x, color);
        }
        let starts_run: bool = element.legato
            && (index == 0 || !notes.get(index - 1).is_some_and(|before| before.legato));
        if starts_run {
            // The run is this note and every one after while each is joined
            // to the next, and then the note after the last join.
            let run_end: usize = notes[index..]
                .iter()
                .position(|later: &&PlacedElement| !later.legato)
                .map_or(notes.len(), |offset: usize| index + offset);
            let run: &[&PlacedElement] = &notes[index..notes.len().min(run_end + 1)];
            draw_slur(canvas, run, run_end >= notes.len(), strip_right_x, color);
        }
    }
}

/// Each tied note's tie: from the note to the same note in `next`, on the
/// same staff, or to the strip's end when `next` is not shown.
fn draw_ties(
    canvas: &mut Canvas<'_>,
    element: &PlacedElement,
    next: Option<&PlacedElement>,
    strip_right_x: f32,
    color: [f32; 4],
) {
    for staff in &element.staves {
        let anchor: &MarkAnchor = &staff.anchor;
        let space: f32 = anchor.space;
        let end_x: f32 = next
            .and_then(|next| {
                next.staves
                    .iter()
                    .find(|other: &&StaffNotes| other.staff_index == staff.staff_index)
            })
            .map_or(strip_right_x, |other: &StaffNotes| {
                notehead_left_x(&other.anchor) - TIE_END_GAP_SPACES * space
            });
        let start_x: f32 = notehead_right_x(anchor) + TIE_END_GAP_SPACES * space;
        if end_x <= start_x {
            continue;
        }
        let mut steps: Vec<i32> = staff.steps.clone();
        steps.sort_unstable();
        let count: usize = steps.len();
        for (position, step) in steps.iter().enumerate() {
            let direction: f32 = if tie_curves_up(position, count, anchor.notehead_side_above) {
                1.0
            } else {
                -1.0
            };
            // Screen y grows downward: up is a smaller y.
            let y: f32 = step_y(anchor, *step) - direction * TIE_END_OFFSET_SPACES * space;
            let rise: f32 = (TIE_RISE_SHARE * (end_x - start_x))
                .clamp(TIE_RISE_LEAST_SPACES * space, TIE_RISE_MOST_SPACES * space);
            draw_curve(
                canvas,
                (start_x, y),
                (end_x, y),
                direction * rise,
                space,
                color,
            );
        }
    }
}

/// A slur over `run`, its first note to its last; `open_end` when the run
/// goes on past the strip, so the slur runs to the strip's end.
fn draw_slur(
    canvas: &mut Canvas<'_>,
    run: &[&PlacedElement],
    open_end: bool,
    strip_right_x: f32,
    color: [f32; 4],
) {
    let (Some(first), Some(last)) = (run.first(), run.last()) else {
        return;
    };
    let stems: Vec<Option<bool>> = run
        .iter()
        .map(|element: &&PlacedElement| element.top().and_then(|staff| staff.stem_up))
        .collect();
    let above: bool = slur_above(&stems);
    let side = |element: &PlacedElement| -> Option<StaffNotes> {
        if above {
            element.top().cloned()
        } else {
            element.bottom().cloned()
        }
    };
    let (Some(first_staff), Some(last_staff)) = (side(first), side(last)) else {
        return;
    };
    let space: f32 = first_staff.anchor.space;
    let direction: f32 = if above { 1.0 } else { -1.0 };
    // The outer edge of a note on the slur's side, and the slur's end there.
    let outer_y = |staff: &StaffNotes| -> f32 {
        let anchor: &MarkAnchor = &staff.anchor;
        let step: i32 = if above {
            anchor.highest_step
        } else {
            anchor.lowest_step
        };
        step_y(anchor, step) - direction * (0.5 + SLUR_END_GAP_SPACES) * space
    };
    let start: (f32, f32) = (first_staff.anchor.centre_x, outer_y(&first_staff));
    let end: (f32, f32) = if open_end {
        (strip_right_x, outer_y(&last_staff))
    } else {
        (last_staff.anchor.centre_x, outer_y(&last_staff))
    };
    // The notes between the ends; with an open end, the last shown note is
    // one of them.
    let between: &[&PlacedElement] = if open_end {
        &run[1..]
    } else {
        &run[1..run.len().saturating_sub(1).max(1)]
    };
    let length: f32 = end.0 - start.0;
    if length <= 0.0 {
        return;
    }
    let mut rise: f32 = (SLUR_RISE_SHARE * length).clamp(
        SLUR_RISE_LEAST_SPACES * space,
        SLUR_RISE_MOST_SPACES * space,
    );
    // High enough to clear every note between the ends, and its stem when
    // the stem points the slur's way.
    for element in between {
        let Some(staff) = side(element) else {
            continue;
        };
        let t: f32 = (staff.anchor.centre_x - start.0) / length;
        if !(0.0..=1.0).contains(&t) {
            continue;
        }
        let line_y: f32 = start.1 + (end.1 - start.1) * t;
        let must_reach_y: f32 = if above {
            staff.anchor.top_y - SLUR_CLEARANCE_SPACES * space
        } else {
            staff.low_y + SLUR_CLEARANCE_SPACES * space
        };
        // How far off the line the curve must stand here, and so at the
        // middle: the curve stands 4 × t × (1 − t) × rise off the line.
        let needed: f32 = direction * (line_y - must_reach_y);
        let shape: f32 = 4.0 * t * (1.0 - t);
        if needed > 0.0 && shape > 0.0 {
            rise = rise.max(needed / shape);
        }
    }
    rise = rise.min(SLUR_RISE_MOST_SPACES * space);
    draw_curve(canvas, start, end, direction * rise, space, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_tie_curves_away_from_the_stem() {
        // Stem down: the notehead side is above.
        assert!(tie_curves_up(0, 1, true));
        assert!(!tie_curves_up(0, 1, false));
    }

    #[test]
    fn in_a_chord_upper_ties_curve_up_and_lower_ones_down() {
        // Four notes: the lower two down, the upper two up.
        let four: Vec<bool> = (0..4)
            .map(|position| tie_curves_up(position, 4, false))
            .collect();
        assert_eq!(four, vec![false, false, true, true]);
        // Three notes with the stem up: the middle one curves down, away
        // from the stem.
        let three: Vec<bool> = (0..3)
            .map(|position| tie_curves_up(position, 3, false))
            .collect();
        assert_eq!(three, vec![false, false, true]);
    }

    #[test]
    fn a_slur_takes_the_notehead_side_only_when_every_stem_agrees() {
        assert!(!slur_above(&[Some(true), Some(true), Some(true)]));
        assert!(slur_above(&[Some(false), Some(false)]));
        // Mixed stems, or a whole note among them: above.
        assert!(slur_above(&[Some(true), Some(false)]));
        assert!(slur_above(&[Some(true), None]));
    }
}
