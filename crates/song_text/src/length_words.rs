//! Lengths in the musician's words, for messages ("an eighth note") and for
//! the spelling that would write them ("e").

use vocabulary::bar_meters::BarMeters;
use vocabulary::ticks::{TICKS_PER_QUARTER_NOTE, TICKS_PER_WHOLE_NOTE};
use vocabulary::time_signature::TimeSignature;

/// Letter, name and length of each plain note value.
const NOTE_VALUES: [(&str, &str, u64); 6] = [
    ("w", "whole", TICKS_PER_WHOLE_NOTE),
    ("h", "half", TICKS_PER_WHOLE_NOTE / 2),
    ("q", "quarter", TICKS_PER_QUARTER_NOTE),
    ("e", "eighth", TICKS_PER_QUARTER_NOTE / 2),
    ("sx", "sixteenth", TICKS_PER_QUARTER_NOTE / 4),
    ("tx", "thirty-second", TICKS_PER_QUARTER_NOTE / 8),
];

/// Most dots the notation accepts: `q...`.
pub const MAX_DOTS: u32 = 3;

/// The length in ticks of a note value with dots: each dot adds half of
/// what the one before added, so n dots give (2ⁿ⁺¹ − 1) ÷ 2ⁿ times the
/// plain value. Returned in eighths of a tick, which keeps a double-dotted
/// thirty-second note (1102.5 ticks) exact.
///
/// `base_ticks × 8 subticks/tick × (2^(n+1) − 1) ÷ 2^n` → subticks.
#[must_use]
pub fn dotted_length_subticks(base_ticks: u64, dots: u32, subticks_per_tick: u64) -> u64 {
    let dotted_numerator: u64 = (1_u64 << (dots + 1)) - 1;
    base_ticks * subticks_per_tick * dotted_numerator / (1_u64 << dots)
}

/// How to say and write a length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LengthWords {
    /// "an eighth note", "a dotted quarter note", or "7/12 of a quarter note".
    pub description: String,
    /// The notation that writes it (`e`, `q.`), when it is one note value.
    pub letters: Option<String>,
}

/// Names a length given in ticks.
#[must_use]
pub fn describe_length(length_ticks: u64) -> LengthWords {
    for (letter, name, base_ticks) in NOTE_VALUES {
        for dots in 0..=2_u32 {
            let numerator: u64 = base_ticks * ((1_u64 << (dots + 1)) - 1);
            let denominator: u64 = 1_u64 << dots;
            if !numerator.is_multiple_of(denominator) || numerator / denominator != length_ticks {
                continue;
            }
            let dotted_name: String = match dots {
                0 => name.to_string(),
                1 => format!("dotted {name}"),
                _ => format!("double-dotted {name}"),
            };
            let article: &str = if dotted_name.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            return LengthWords {
                description: format!("{article} {dotted_name} note"),
                letters: Some(format!("{letter}{}", ".".repeat(dots as usize))),
            };
        }
    }
    // A triplet value: two thirds of a plain note value.
    // base ticks × 2 ÷ 3 → ticks.
    for (_, name, base_ticks) in NOTE_VALUES {
        if (base_ticks * 2).is_multiple_of(3) && base_ticks * 2 / 3 == length_ticks {
            return LengthWords {
                description: format!("a triplet {name} note"),
                letters: None,
            };
        }
    }
    // Not one note value: say it as a fraction of a quarter note.
    // length_ticks ÷ 5040 ticks/q → quarter notes, reduced.
    let common: u64 = greatest_common_divisor(length_ticks, TICKS_PER_QUARTER_NOTE);
    let quarters_numerator: u64 = length_ticks / common;
    let quarters_denominator: u64 = TICKS_PER_QUARTER_NOTE / common;
    let description: String = if quarters_denominator == 1 {
        format!("{quarters_numerator} quarter notes")
    } else {
        format!("{quarters_numerator}/{quarters_denominator} of a quarter note")
    };
    LengthWords {
        description,
        letters: None,
    }
}

/// Where a place is, in the words the counter uses: "bar 2 beat 3", and in
/// compound time the pulse within the beat as well, "bar 1 beat 2 pulse 2".
/// A place between pulses is named by the pulse it falls in: the message
/// says what is wrong there, which is enough to find it (Jim, 7 Nov 2026).
#[must_use]
pub fn describe_place(start_ticks: u64, time_signature: TimeSignature) -> String {
    describe_place_after_bars(start_ticks, time_signature, 0)
}

/// The same, for a place in a section that follows `bars_before` bars of the
/// song, which may be in other meters: `start_ticks` counts from the start of
/// the section, and the bar number goes on from the bars before it.
#[must_use]
pub fn describe_place_after_bars(
    start_ticks: u64,
    time_signature: TimeSignature,
    bars_before: u64,
) -> String {
    let bar_length_ticks: u64 = time_signature.bar_length().ticks();
    let beat_length_ticks: u64 = time_signature.beat_length().ticks();
    let pulse_length_ticks: u64 = time_signature.pulse_length().ticks();
    // ticks ÷ ticks/bar → bars; the rest ÷ ticks/beat → beats into the bar;
    // what is left ÷ ticks/pulse → pulses into the beat. Each counts from 1.
    let bar: u64 = bars_before + start_ticks / bar_length_ticks + 1;
    let within_bar_ticks: u64 = start_ticks % bar_length_ticks;
    let beat: u64 = within_bar_ticks / beat_length_ticks + 1;
    let pulse: u64 = within_bar_ticks % beat_length_ticks / pulse_length_ticks + 1;
    if time_signature.is_compound() {
        format!("bar {bar} beat {beat} pulse {pulse}")
    } else {
        format!("bar {bar} beat {beat}")
    }
}

/// The same, for a place `start_ticks` into a section whose bars have the
/// meters `bar_meters`, which may differ from bar to bar. `bars_before` is
/// the number of bars of the song before the section.
#[must_use]
pub fn describe_place_in_bars(
    start_ticks: u64,
    bar_meters: &BarMeters,
    bars_before: u64,
) -> String {
    let (bar_index, within_bar_ticks): (usize, u64) = bar_meters.bar_at(start_ticks);
    describe_place_after_bars(
        within_bar_ticks,
        bar_meters.meter_of_bar(bar_index),
        bars_before + bar_index as u64,
    )
}

fn greatest_common_divisor(first: u64, second: u64) -> u64 {
    let (mut larger, mut smaller): (u64, u64) = (first.max(second), first.min(second));
    while smaller != 0 {
        (larger, smaller) = (smaller, larger % smaller);
    }
    larger
}

#[cfg(test)]
mod tests {
    use super::*;
    use vocabulary::ticks::{
        TICKS_PER_EIGHTH_NOTE, TICKS_PER_HALF_NOTE, TICKS_PER_QUARTER_NOTE,
        TICKS_PER_SIXTEENTH_NOTE, TICKS_PER_THIRTY_SECOND_NOTE, TICKS_PER_WHOLE_NOTE,
    };

    const QUARTER_TICKS: u64 = TICKS_PER_QUARTER_NOTE;
    const EIGHTH_TICKS: u64 = TICKS_PER_EIGHTH_NOTE;
    const SIXTEENTH_TICKS: u64 = TICKS_PER_SIXTEENTH_NOTE;

    #[test]
    fn names_plain_and_dotted_values() {
        assert_eq!(describe_length(EIGHTH_TICKS).description, "an eighth note");
        assert_eq!(describe_length(EIGHTH_TICKS).letters.as_deref(), Some("e"));
        assert_eq!(
            describe_length(3 * EIGHTH_TICKS).description,
            "a dotted quarter note"
        );
        assert_eq!(
            describe_length(3 * EIGHTH_TICKS).letters.as_deref(),
            Some("q.")
        );
        assert_eq!(
            describe_length(7 * SIXTEENTH_TICKS).description,
            "a double-dotted quarter note"
        );
    }

    #[test]
    fn says_other_lengths_as_a_fraction_of_a_quarter_note() {
        // A septuplet sixteenth, 7 in a quarter: no plain name.
        assert_eq!(
            describe_length(QUARTER_TICKS / 7).description,
            "1/7 of a quarter note"
        );
        assert_eq!(
            describe_length(5 * QUARTER_TICKS).description,
            "5 quarter notes"
        );
    }

    #[test]
    fn names_triplet_values() {
        // 3 in a half, and 3 in a quarter.
        assert_eq!(
            describe_length(TICKS_PER_HALF_NOTE / 3).description,
            "a triplet quarter note"
        );
        assert_eq!(
            describe_length(QUARTER_TICKS / 3).description,
            "a triplet eighth note"
        );
    }

    #[test]
    fn says_a_place_in_beats() {
        let four_four: TimeSignature = TimeSignature::new(4, 4).unwrap();
        assert_eq!(describe_place(0, four_four), "bar 1 beat 1");
        // An eighth after beat 4: named by its beat.
        assert_eq!(
            describe_place(3 * QUARTER_TICKS + EIGHTH_TICKS, four_four),
            "bar 1 beat 4"
        );
        assert_eq!(
            describe_place(TICKS_PER_WHOLE_NOTE + QUARTER_TICKS, four_four),
            "bar 2 beat 2"
        );
    }

    #[test]
    fn says_a_compound_place_in_beats_and_pulses() {
        let six_eight: TimeSignature = TimeSignature::new(6, 8).unwrap();
        // The fifth eighth, 4 eighths in: beat 2 (from 3 eighths), its pulse 2.
        assert_eq!(
            describe_place(4 * EIGHTH_TICKS, six_eight),
            "bar 1 beat 2 pulse 2"
        );
        // A sixteenth later is still in that pulse.
        assert_eq!(
            describe_place(4 * EIGHTH_TICKS + SIXTEENTH_TICKS, six_eight),
            "bar 1 beat 2 pulse 2"
        );
        // Bar 2 (from 6 eighths), beat 1, pulse 1.
        assert_eq!(
            describe_place(6 * EIGHTH_TICKS, six_eight),
            "bar 2 beat 1 pulse 1"
        );
    }

    #[test]
    fn double_dotted_thirty_second_is_a_half_tick() {
        // 630 ticks × 8 subticks/tick × 7 ÷ 4 = 8820 subticks = 1102.5 ticks.
        const SUBTICKS_PER_TICK: u64 = 8;
        let length_subticks: u64 =
            dotted_length_subticks(TICKS_PER_THIRTY_SECOND_NOTE, 2, SUBTICKS_PER_TICK);
        assert_eq!(length_subticks / SUBTICKS_PER_TICK, 1102);
        // The half tick left over.
        assert_eq!(length_subticks % SUBTICKS_PER_TICK, SUBTICKS_PER_TICK / 2);
    }
}
