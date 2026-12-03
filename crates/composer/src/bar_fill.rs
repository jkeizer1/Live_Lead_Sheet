//! Filling time with rests: the fewest rests that fill it, dotted values
//! included (Editor Cheat Sheet, Q3), so a 4/4 bar short by a dotted half
//! after its first quarter gets `r:h.`, and an empty 4/4 bar one whole rest.

use note_spelling::note_value::{BaseValue, NoteValue};

/// Every value a rest may take that is a whole number of ticks: the six
/// note values with up to three dots. (A thirty-second with two dots is
/// 1102.5 ticks, so it is not among them.)
fn rest_values() -> Vec<NoteValue> {
    let bases: [BaseValue; 6] = [
        BaseValue::Whole,
        BaseValue::Half,
        BaseValue::Quarter,
        BaseValue::Eighth,
        BaseValue::Sixteenth,
        BaseValue::ThirtySecond,
    ];
    let mut values: Vec<NoteValue> = Vec::new();
    for base in bases {
        for dots in 0..=3_u8 {
            let value: NoteValue = NoteValue::new(base, dots);
            // A value whose ticks do not come back as itself is not whole ticks.
            if NoteValue::from_ticks(value.ticks()) == Some(value) {
                values.push(value);
            }
        }
    }
    values
}

/// The lengths of the fewest rests that fill `length_ticks`, longest first;
/// among equally few, the one whose first rest is longest. Empty for no
/// time.
///
/// # Errors
///
/// When no rests fill the time exactly (a time left by a triplet or a
/// `fit` function), with the time in words for the message.
pub fn fewest_rests(length_ticks: u64) -> Result<Vec<u64>, String> {
    if length_ticks == 0 {
        return Ok(Vec::new());
    }
    let mut values_ticks: Vec<u64> = rest_values().iter().map(|value| value.ticks()).collect();
    values_ticks.sort_unstable_by(|first, second| second.cmp(first));
    values_ticks.dedup();
    // Every value is a whole number of this unit (315 ticks, a dotted
    // thirty-second's third), so the search runs in units, not ticks.
    let unit_ticks: u64 = values_ticks
        .iter()
        .copied()
        .fold(0, greatest_common_divisor);
    if unit_ticks == 0 || !length_ticks.is_multiple_of(unit_ticks) {
        return Err(not_fillable(length_ticks));
    }
    let units: usize =
        usize::try_from(length_ticks / unit_ticks).map_err(|_| not_fillable(length_ticks))?;
    let value_units: Vec<usize> = values_ticks
        .iter()
        .filter_map(|ticks: &u64| usize::try_from(ticks / unit_ticks).ok())
        .collect();
    // fewest[n]: the fewest rests filling n units, and the longest first
    // rest that does it (values are tried longest first, so the first to
    // reach the count is kept).
    let mut fewest: Vec<Option<(usize, usize)>> = vec![None; units + 1];
    fewest[0] = Some((0, 0));
    for filled in 1..=units {
        for &value in &value_units {
            if value > filled {
                continue;
            }
            if let Some((count, _)) = fewest[filled - value] {
                let better: bool = fewest[filled].is_none_or(|(best, _)| count + 1 < best);
                if better {
                    fewest[filled] = Some((count + 1, value));
                }
            }
        }
    }
    let mut rests: Vec<u64> = Vec::new();
    let mut left: usize = units;
    while left > 0 {
        let Some((_, value)) = fewest[left] else {
            return Err(not_fillable(length_ticks));
        };
        rests.push(value as u64 * unit_ticks);
        left -= value;
    }
    rests.sort_unstable_by(|first, second| second.cmp(first));
    Ok(rests)
}

fn greatest_common_divisor(first: u64, second: u64) -> u64 {
    if second == 0 {
        first
    } else {
        greatest_common_divisor(second, first % second)
    }
}

fn not_fillable(length_ticks: u64) -> String {
    format!(
        "{} cannot be filled with rests of plain or dotted values",
        song_text::length_words::describe_length(length_ticks).description
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use vocabulary::ticks::TICKS_PER_QUARTER_NOTE;

    const QUARTER_TICKS: u64 = TICKS_PER_QUARTER_NOTE;

    #[test]
    fn a_dotted_value_is_one_rest() {
        assert_eq!(
            fewest_rests(3 * QUARTER_TICKS).unwrap(),
            vec![3 * QUARTER_TICKS]
        );
        assert_eq!(
            fewest_rests(4 * QUARTER_TICKS).unwrap(),
            vec![4 * QUARTER_TICKS]
        );
    }

    #[test]
    fn five_quarters_are_a_whole_and_a_quarter() {
        assert_eq!(
            fewest_rests(5 * QUARTER_TICKS).unwrap(),
            vec![4 * QUARTER_TICKS, QUARTER_TICKS]
        );
    }

    #[test]
    fn a_triplet_remainder_is_refused() {
        assert!(fewest_rests(QUARTER_TICKS * 2 / 3).is_err());
    }
}
