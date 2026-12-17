//! Filling time in a bar with rests, as standard notation writes them: a
//! rest shows where the beats are. The rests complete the beat they start
//! in first, the half-beat first; then whole beats; beats are joined into a
//! longer rest only from a strong beat (a half rest on beats 1–2 or 3–4 of
//! 4/4, never across beat 3); no dotted rest in simple time, except one
//! that fills the whole bar. In compound time (6/8, 9/8, 12/8) the beat is
//! a dotted quarter, divided in three. So in 4/4, after an eighth note on
//! beat 1, the bar is filled `r:e r:q r:h`; an empty 4/4 bar is one whole
//! rest, an empty 3/4 bar a dotted half rest.

use note_spelling::note_value::{BaseValue, NoteValue};
use vocabulary::ticks::TICKS_PER_WHOLE_NOTE;
use vocabulary::time_signature::TimeSignature;

/// The shortest rest written: a thirty-second (20160 ticks/w ÷ 32).
const THIRTY_SECOND_TICKS: u64 = TICKS_PER_WHOLE_NOTE / 32;

/// Pulses per bar of the meters whose bar is divided in two halves before
/// the beats: 4/4 (and 4/8, 4/2) and 12/8.
const PULSES_DIVIDED_IN_HALVES: [u8; 2] = [4, 12];

/// Where a span of the bar stands in the meter's levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Bar,
    /// Half of a 4/4 or 12/8 bar: two beats.
    HalfBar,
    Beat,
    /// A part of a beat: a half (a third of a compound beat), and so on.
    Division,
}

/// A span of the bar at one level, in ticks from the bar's start.
#[derive(Debug, Clone, Copy)]
struct Span {
    start_ticks: u64,
    length_ticks: u64,
    level: Level,
}

/// The lengths of the rests that fill a bar of `meter` from `from_ticks` to
/// `to_ticks` (ticks from the bar's start), in order. Empty for no time.
///
/// # Errors
///
/// When the time cannot be written with rests on the beat (a time left by
/// a triplet or a `fit` function), with the time in words for the message.
pub fn rests_in_bar(
    meter: TimeSignature,
    from_ticks: u64,
    to_ticks: u64,
) -> Result<Vec<u64>, String> {
    if from_ticks >= to_ticks {
        return Ok(Vec::new());
    }
    let bar: Span = Span {
        start_ticks: 0,
        length_ticks: meter.bar_length().ticks(),
        level: Level::Bar,
    };
    if to_ticks > bar.length_ticks {
        return Err(not_fillable(to_ticks - from_ticks));
    }
    if from_ticks == 0 && to_ticks == bar.length_ticks && !one_rest(meter, bar) {
        return Ok(empty_bar(bar.length_ticks));
    }
    let mut rests: Vec<u64> = Vec::new();
    fill(meter, bar, from_ticks, to_ticks, &mut rests)?;
    Ok(rests)
}

/// An empty bar that no single value fills (5/4, 7/4): the longest values in
/// turn (`r:w r:q` in 5/4), not a rest on every beat, which clutters the bar.
fn empty_bar(bar_length_ticks: u64) -> Vec<u64> {
    let values: [NoteValue; 6] = [
        NoteValue::new(BaseValue::Whole, 1),
        NoteValue::new(BaseValue::Whole, 0),
        NoteValue::new(BaseValue::Half, 1),
        NoteValue::new(BaseValue::Half, 0),
        NoteValue::new(BaseValue::Quarter, 0),
        NoteValue::new(BaseValue::Eighth, 0),
    ];
    let mut rests: Vec<u64> = Vec::new();
    let mut left_ticks: u64 = bar_length_ticks;
    // Every meter's bar is a whole number of eighths or sixteenths; a
    // sixteenth left over is written as one.
    while left_ticks > 0 {
        let rest_ticks: u64 = values
            .iter()
            .map(|value: &NoteValue| value.ticks())
            .find(|ticks: &u64| *ticks <= left_ticks)
            .unwrap_or(left_ticks);
        rests.push(rest_ticks);
        left_ticks -= rest_ticks;
    }
    rests
}

/// The rests for the part of `span` between `from_ticks` and `to_ticks`:
/// one rest for the whole span when it is covered and may be one rest,
/// else the rests of its parts.
fn fill(
    meter: TimeSignature,
    span: Span,
    from_ticks: u64,
    to_ticks: u64,
    rests: &mut Vec<u64>,
) -> Result<(), String> {
    let span_end_ticks: u64 = span.start_ticks + span.length_ticks;
    let start_ticks: u64 = from_ticks.max(span.start_ticks);
    let end_ticks: u64 = to_ticks.min(span_end_ticks);
    if start_ticks >= end_ticks {
        return Ok(());
    }
    let covered: bool = start_ticks == span.start_ticks && end_ticks == span_end_ticks;
    if covered && one_rest(meter, span) {
        rests.push(span.length_ticks);
        return Ok(());
    }
    let parts: Vec<Span> = parts_of(meter, span);
    if parts.is_empty() {
        return Err(not_fillable(end_ticks - start_ticks));
    }
    for part in parts {
        fill(meter, part, from_ticks, to_ticks, rests)?;
    }
    Ok(())
}

/// Whether `span` is written as one rest when the time covers it: a plain
/// value; a dotted value only for the whole bar, or for a compound beat or
/// half bar, whose beat is dotted.
fn one_rest(meter: TimeSignature, span: Span) -> bool {
    NoteValue::from_ticks(span.length_ticks).is_some_and(|value: NoteValue| {
        value.dots() == 0
            || span.level == Level::Bar
            || (meter.is_compound() && matches!(span.level, Level::Beat | Level::HalfBar))
    })
}

/// The parts of `span` one level down.
fn parts_of(meter: TimeSignature, span: Span) -> Vec<Span> {
    let split = |count: u64, level: Level| -> Vec<Span> {
        let part_ticks: u64 = span.length_ticks / count;
        (0..count)
            .map(|index: u64| Span {
                start_ticks: span.start_ticks + index * part_ticks,
                length_ticks: part_ticks,
                level,
            })
            .collect()
    };
    let beat_ticks: u64 = meter.beat_length().ticks();
    match span.level {
        Level::Bar if PULSES_DIVIDED_IN_HALVES.contains(&meter.pulses_per_bar()) => {
            split(2, Level::HalfBar)
        }
        Level::Bar | Level::HalfBar => split(span.length_ticks / beat_ticks, Level::Beat),
        Level::Beat if meter.is_compound() => split(3, Level::Division),
        Level::Beat | Level::Division => {
            if span.length_ticks.is_multiple_of(2) && span.length_ticks / 2 >= THIRTY_SECOND_TICKS {
                split(2, Level::Division)
            } else {
                Vec::new()
            }
        }
    }
}

fn not_fillable(length_ticks: u64) -> String {
    format!(
        "{} cannot be filled with rests on the beat",
        song_text::length_words::describe_length(length_ticks).description
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use vocabulary::ticks::TICKS_PER_QUARTER_NOTE;

    const QUARTER: u64 = TICKS_PER_QUARTER_NOTE;
    const EIGHTH: u64 = QUARTER / 2;
    const SIXTEENTH: u64 = QUARTER / 4;

    fn meter(upper: u8, lower: u8) -> TimeSignature {
        TimeSignature::new(upper, lower).unwrap()
    }

    #[test]
    fn an_empty_bar_is_one_rest() {
        assert_eq!(
            rests_in_bar(meter(4, 4), 0, 4 * QUARTER).unwrap(),
            vec![4 * QUARTER]
        );
        assert_eq!(
            rests_in_bar(meter(3, 4), 0, 3 * QUARTER).unwrap(),
            vec![3 * QUARTER]
        );
        assert_eq!(
            rests_in_bar(meter(6, 8), 0, 6 * EIGHTH).unwrap(),
            vec![6 * EIGHTH]
        );
    }

    #[test]
    fn the_beat_is_completed_first_then_beats_then_the_half_bar() {
        // 4/4 after an eighth: an eighth, a quarter, a half; never r:h..
        assert_eq!(
            rests_in_bar(meter(4, 4), EIGHTH, 4 * QUARTER).unwrap(),
            vec![EIGHTH, QUARTER, 2 * QUARTER]
        );
        // After a sixteenth: the half-beat first.
        assert_eq!(
            rests_in_bar(meter(4, 4), SIXTEENTH, QUARTER).unwrap(),
            vec![SIXTEENTH, EIGHTH]
        );
    }

    #[test]
    fn beats_two_and_three_are_not_joined() {
        // 4/4 after a quarter: beat 2 a quarter, beats 3 and 4 a half.
        assert_eq!(
            rests_in_bar(meter(4, 4), QUARTER, 4 * QUARTER).unwrap(),
            vec![QUARTER, 2 * QUARTER]
        );
        // Beats 2 and 3 only: two quarters, not a half across beat 3.
        assert_eq!(
            rests_in_bar(meter(4, 4), QUARTER, 3 * QUARTER).unwrap(),
            vec![QUARTER, QUARTER]
        );
    }

    #[test]
    fn three_four_and_six_eight_rest_by_their_beats() {
        // 3/4 after a quarter: two quarters, no dotted or half rest.
        assert_eq!(
            rests_in_bar(meter(3, 4), QUARTER, 3 * QUARTER).unwrap(),
            vec![QUARTER, QUARTER]
        );
        // 6/8 after an eighth: two eighths finish beat 1, then a dotted quarter.
        assert_eq!(
            rests_in_bar(meter(6, 8), EIGHTH, 6 * EIGHTH).unwrap(),
            vec![EIGHTH, EIGHTH, 3 * EIGHTH]
        );
    }

    #[test]
    fn a_triplet_remainder_is_refused() {
        assert!(rests_in_bar(meter(4, 4), QUARTER * 2 / 3, QUARTER).is_err());
    }
}
