//! The meter of each bar of a section (Song Notation, section 5, "Meter
//! marks on the lead line"): the section's meter, changed from a bar on by
//! a meter mark. The meters may be any meters; the section's tempo counts
//! the beat of its first meter in every bar.

use crate::time_signature::TimeSignature;

/// The meters of the bars of a section, counted from 0 along the section as
/// played: the first bar's meter, and each bar where it changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarMeters {
    first: TimeSignature,
    /// (bar index, the meter from that bar on), in bar order, each bar after
    /// 0 and after the one before.
    changes: Vec<(usize, TimeSignature)>,
    /// Where a meter, or a pattern of meters the bars take in turn, is
    /// written to start: (bar index, its meters), in bar order, the first
    /// at bar 0. This is where the time signatures are drawn.
    pattern_starts: Vec<(usize, Vec<TimeSignature>)>,
}

impl BarMeters {
    /// Every bar in `time_signature`.
    #[must_use]
    pub fn uniform(time_signature: TimeSignature) -> BarMeters {
        BarMeters {
            first: time_signature,
            changes: Vec::new(),
            pattern_starts: vec![(0, vec![time_signature])],
        }
    }

    /// The first bar in `first`, and from each bar index in `changes` on,
    /// its meter. A change to the meter already in force, or at bar 0, is
    /// left out, so each change kept is a real one; changes are taken in
    /// bar order.
    #[must_use]
    pub fn with_changes(first: TimeSignature, changes: &[(usize, TimeSignature)]) -> BarMeters {
        let mut sorted: Vec<(usize, TimeSignature)> = changes.to_vec();
        sorted.sort_by_key(|(bar_index, _): &(usize, TimeSignature)| *bar_index);
        let mut kept: Vec<(usize, TimeSignature)> = Vec::new();
        let mut in_force: TimeSignature = first;
        for (bar_index, meter) in sorted {
            if bar_index == 0 || meter == in_force {
                continue;
            }
            kept.push((bar_index, meter));
            in_force = meter;
        }
        BarMeters {
            first,
            changes: kept,
            pattern_starts: vec![(0, vec![first])],
        }
    }

    /// The same meters, with where each meter or pattern of meters is
    /// written to start (`pattern_starts`, in bar order, the first at bar
    /// 0). Starts are only where the time signatures are drawn; the meter
    /// of each bar is `changes`'.
    #[must_use]
    pub fn with_pattern_starts(
        self,
        pattern_starts: Vec<(usize, Vec<TimeSignature>)>,
    ) -> BarMeters {
        BarMeters {
            pattern_starts,
            ..self
        }
    }

    /// Where each meter or pattern of meters is written to start.
    #[must_use]
    pub fn pattern_starts(&self) -> &[(usize, Vec<TimeSignature>)] {
        &self.pattern_starts
    }

    /// The meter or pattern in force at bar `bar_index`: the last one
    /// written to start at or before it.
    #[must_use]
    pub fn pattern_in_force(&self, bar_index: usize) -> Vec<TimeSignature> {
        self.pattern_starts
            .iter()
            .take_while(|(start, _): &&(usize, Vec<TimeSignature>)| *start <= bar_index)
            .last()
            .map_or_else(|| vec![self.first], |(_, pattern)| pattern.clone())
    }

    /// The meter of the first bar, whose beat the section's tempo counts.
    #[must_use]
    pub fn first(&self) -> TimeSignature {
        self.first
    }

    /// Whether every bar has the first bar's meter.
    #[must_use]
    pub fn is_uniform(&self) -> bool {
        self.changes.is_empty()
    }

    /// The bars where the meter changes, with the meter from there on.
    #[must_use]
    pub fn changes(&self) -> &[(usize, TimeSignature)] {
        &self.changes
    }

    /// The meter of the bar at `bar_index`, counted from 0 along the section.
    #[must_use]
    pub fn meter_of_bar(&self, bar_index: usize) -> TimeSignature {
        self.changes
            .iter()
            .take_while(|(changed_at, _): &&(usize, TimeSignature)| *changed_at <= bar_index)
            .last()
            .map_or(self.first, |(_, meter): &(usize, TimeSignature)| *meter)
    }

    /// Ticks from the start of the section to the start of the bar at
    /// `bar_index`: the sum of the lengths of the bars before it.
    #[must_use]
    pub fn bar_start_ticks(&self, bar_index: usize) -> u64 {
        (0..bar_index)
            .map(|before: usize| self.bar_length_ticks(before))
            .sum()
    }

    /// The length of the bar at `bar_index`, in ticks.
    #[must_use]
    pub fn bar_length_ticks(&self, bar_index: usize) -> u64 {
        self.meter_of_bar(bar_index).bar_length().ticks()
    }

    /// The length of the first `bar_count` bars of the section, in ticks.
    #[must_use]
    pub fn length_ticks(&self, bar_count: u32) -> u64 {
        self.bar_start_ticks(bar_count as usize)
    }

    /// The bar a place falls in, counted from 0, and the ticks into that
    /// bar. `place_ticks` counts from the start of the section.
    #[must_use]
    pub fn bar_at(&self, place_ticks: u64) -> (usize, u64) {
        let mut remaining_ticks: u64 = place_ticks;
        let mut bar_index: usize = 0;
        loop {
            let bar_ticks: u64 = self.bar_length_ticks(bar_index);
            if remaining_ticks < bar_ticks {
                return (bar_index, remaining_ticks);
            }
            remaining_ticks -= bar_ticks;
            bar_index += 1;
        }
    }
}

/// One meter for every bar.
impl From<TimeSignature> for BarMeters {
    fn from(time_signature: TimeSignature) -> BarMeters {
        BarMeters::uniform(time_signature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ticks::{TICKS_PER_QUARTER_NOTE, TICKS_PER_WHOLE_NOTE};

    const QUARTER_TICKS: u64 = TICKS_PER_QUARTER_NOTE;
    const EIGHTH_TICKS: u64 = TICKS_PER_QUARTER_NOTE / 2;
    const THREE_FOUR_TICKS: u64 = 3 * QUARTER_TICKS;
    const FIVE_FOUR_TICKS: u64 = 5 * QUARTER_TICKS;

    fn meter(pulses_per_bar: u8, pulses_per_whole_note: u8) -> TimeSignature {
        TimeSignature::new(pulses_per_bar, pulses_per_whole_note).unwrap()
    }

    #[test]
    fn one_meter_is_the_same_in_every_bar() {
        let meters: BarMeters = BarMeters::uniform(meter(4, 4));
        assert!(meters.is_uniform());
        assert_eq!(meters.meter_of_bar(7), meter(4, 4));
        assert_eq!(meters.bar_start_ticks(3), 3 * TICKS_PER_WHOLE_NOTE);
    }

    #[test]
    fn a_change_holds_until_the_next() {
        // 3/4, then 5/4 from bar 2 (index 1), 3/4 again from bar 3.
        let meters: BarMeters =
            BarMeters::with_changes(meter(3, 4), &[(1, meter(5, 4)), (2, meter(3, 4))]);
        assert_eq!(meters.meter_of_bar(0), meter(3, 4));
        assert_eq!(meters.meter_of_bar(1), meter(5, 4));
        assert_eq!(meters.meter_of_bar(2), meter(3, 4));
        assert_eq!(meters.meter_of_bar(9), meter(3, 4));
        assert_eq!(meters.bar_start_ticks(1), THREE_FOUR_TICKS);
        assert_eq!(
            meters.bar_start_ticks(3),
            2 * THREE_FOUR_TICKS + FIVE_FOUR_TICKS
        );
    }

    #[test]
    fn meters_of_any_beat_mix() {
        // 4/4 with one bar of 7/8: 7 eighths, 3.5 quarter notes.
        let meters: BarMeters =
            BarMeters::with_changes(meter(4, 4), &[(1, meter(7, 8)), (2, meter(4, 4))]);
        assert_eq!(meters.bar_length_ticks(1), 7 * EIGHTH_TICKS);
        assert_eq!(
            meters.bar_start_ticks(2),
            TICKS_PER_WHOLE_NOTE + 7 * EIGHTH_TICKS
        );
    }

    #[test]
    fn a_change_to_the_meter_in_force_is_no_change() {
        let meters: BarMeters =
            BarMeters::with_changes(meter(4, 4), &[(0, meter(3, 4)), (2, meter(4, 4))]);
        assert!(meters.is_uniform());
    }

    #[test]
    fn a_place_is_found_in_its_bar() {
        let meters: BarMeters = BarMeters::with_changes(
            meter(3, 4),
            &[(1, meter(5, 4)), (2, meter(3, 4)), (3, meter(5, 4))],
        );
        let two_bars_ticks: u64 = THREE_FOUR_TICKS + FIVE_FOUR_TICKS;
        assert_eq!(meters.bar_at(0), (0, 0));
        // The last tick of bar 1, and the first of bar 2.
        assert_eq!(
            meters.bar_at(THREE_FOUR_TICKS - 1),
            (0, THREE_FOUR_TICKS - 1)
        );
        assert_eq!(meters.bar_at(THREE_FOUR_TICKS), (1, 0));
        assert_eq!(meters.bar_at(two_bars_ticks), (2, 0));
        // Beat 2 of bar 4.
        assert_eq!(
            meters.bar_at(two_bars_ticks + THREE_FOUR_TICKS + QUARTER_TICKS),
            (3, QUARTER_TICKS)
        );
    }
}
