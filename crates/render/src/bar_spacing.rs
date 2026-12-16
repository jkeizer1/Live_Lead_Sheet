//! Spacing the music within a bar as engravers do: the room after each note
//! grows with its duration, but less than in proportion. Each doubling of a
//! duration adds a fixed amount of room (Gould, "Behind Bars", spacing; the
//! same rule as LilyPond's default spacing: the shortest note's slot is 2.0
//! and each doubling adds 1.2). So a half note has less than twice a quarter
//! note's room, and short notes are not crowded together while long ones
//! spread out.
//!
//! The places are shared by every track of the bar: a note that sounds at
//! the same time on two staves stands at the same place on both.

/// The room after the shortest note of the bar, in spacing units.
const SHORTEST_NOTE_ROOM_UNITS: f32 = 2.0;
/// The room each doubling of a duration adds, in spacing units.
const ROOM_PER_DOUBLING_UNITS: f32 = 1.2;
/// The room after the barline before the first note of a bar that changes
/// neither key nor meter, in staff spaces: enough for an accidental.
const PLAIN_LEAD_IN_SPACES: f32 = 2.2;

/// Where the starts in a bar stand, as fractions of the bar's music width.
#[derive(Debug, Clone, PartialEq)]
pub struct BarSpacing {
    /// The ticks the bar spreads its music over: its length, or more while
    /// a bar is held over full.
    span_ticks: u64,
    /// Each start in ticks from the bar's start, and its place (0 to 1),
    /// in order, the first at 0.
    places: Vec<(u64, f32)>,
    /// The room after the barline before the first note, in staff spaces:
    /// for an accidental, and for a key or time signature where the bar
    /// changes key or meter.
    lead_in_spaces: f32,
}

impl BarSpacing {
    /// The spacing of a bar whose elements start at `starts_ticks` (from
    /// the bar's start, on any track), spread over `span_ticks`.
    #[must_use]
    pub fn of(starts_ticks: &[u64], span_ticks: u64) -> BarSpacing {
        let span_ticks: u64 = span_ticks.max(1);
        let mut starts: Vec<u64> = starts_ticks
            .iter()
            .copied()
            .filter(|start: &u64| *start < span_ticks)
            .collect();
        starts.push(0);
        starts.sort_unstable();
        starts.dedup();
        // Each start lasts until the next start, the last to the bar's end.
        let durations_ticks: Vec<u64> = starts
            .iter()
            .enumerate()
            .map(|(index, start)| starts.get(index + 1).copied().unwrap_or(span_ticks) - start)
            .collect();
        let shortest_ticks: u64 = durations_ticks.iter().copied().min().unwrap_or(1).max(1);
        // Room = shortest room + room per doubling × log₂(duration ÷ shortest);
        // ticks ÷ ticks leaves a pure number of doublings.
        let rooms_units: Vec<f32> = durations_ticks
            .iter()
            .map(|duration_ticks: &u64| {
                // Tick counts within a bar are well within f32 for a ratio.
                #[allow(clippy::cast_precision_loss)]
                let doublings: f32 = (*duration_ticks as f32 / shortest_ticks as f32).log2();
                SHORTEST_NOTE_ROOM_UNITS + ROOM_PER_DOUBLING_UNITS * doublings
            })
            .collect();
        let total_units: f32 = rooms_units.iter().sum::<f32>().max(f32::EPSILON);
        let mut before_units: f32 = 0.0;
        let places: Vec<(u64, f32)> = starts
            .iter()
            .zip(&rooms_units)
            .map(|(start, room_units)| {
                let place: (u64, f32) = (*start, before_units / total_units);
                before_units += room_units;
                place
            })
            .collect();
        BarSpacing {
            span_ticks,
            places,
            lead_in_spaces: PLAIN_LEAD_IN_SPACES,
        }
    }

    /// The same spacing with `extra_spaces` more room before the first
    /// note, for a key or time signature drawn there.
    #[must_use]
    pub fn with_signatures_spaces(self, extra_spaces: f32) -> BarSpacing {
        BarSpacing {
            lead_in_spaces: PLAIN_LEAD_IN_SPACES + extra_spaces,
            ..self
        }
    }

    /// The room after the barline before the first note, in staff spaces.
    #[must_use]
    pub fn lead_in_spaces(&self) -> f32 {
        self.lead_in_spaces
    }

    /// The place (0 at the bar's first start, 1 at its end) of a time in
    /// the bar: a start stands at its own place; a time between two starts
    /// (a chord change, the play position) in proportion between them.
    #[must_use]
    pub fn fraction_at(&self, ticks: u64) -> f32 {
        if ticks >= self.span_ticks {
            return 1.0;
        }
        let index: usize = self
            .places
            .iter()
            .rposition(|(start, _): &(u64, f32)| *start <= ticks)
            .unwrap_or(0);
        let (start_ticks, start_place): (u64, f32) = self.places[index];
        let (end_ticks, end_place): (u64, f32) = self
            .places
            .get(index + 1)
            .copied()
            .unwrap_or((self.span_ticks, 1.0));
        // Ticks within a bar are well within f32 for a proportion.
        #[allow(clippy::cast_precision_loss)]
        let within: f32 = (ticks - start_ticks) as f32 / (end_ticks - start_ticks).max(1) as f32;
        start_place + within * (end_place - start_place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vocabulary::ticks::{TICKS_PER_QUARTER_NOTE, TICKS_PER_SIXTEENTH_NOTE};

    const QUARTER_TICKS: u64 = TICKS_PER_QUARTER_NOTE;
    const SIXTEENTH_TICKS: u64 = TICKS_PER_SIXTEENTH_NOTE;
    const BAR_TICKS: u64 = 4 * QUARTER_TICKS;

    fn near(first: f32, second: f32) -> bool {
        (first - second).abs() < 1e-4
    }

    #[test]
    fn equal_notes_are_evenly_spaced() {
        let spacing: BarSpacing = BarSpacing::of(
            &[0, QUARTER_TICKS, 2 * QUARTER_TICKS, 3 * QUARTER_TICKS],
            BAR_TICKS,
        );
        assert!(near(spacing.fraction_at(QUARTER_TICKS), 0.25));
        assert!(near(spacing.fraction_at(3 * QUARTER_TICKS), 0.75));
        assert!(near(spacing.fraction_at(BAR_TICKS), 1.0));
    }

    #[test]
    fn a_short_note_gets_more_than_its_share_of_time() {
        // A dotted quarter, a sixteenth, a sixteenth rest and a half rest:
        // by time the sixteenth would have 1/16 of the bar.
        let starts: [u64; 4] = [
            0,
            6 * SIXTEENTH_TICKS,
            7 * SIXTEENTH_TICKS,
            8 * SIXTEENTH_TICKS,
        ];
        let spacing: BarSpacing = BarSpacing::of(&starts, BAR_TICKS);
        let sixteenth_room: f32 = spacing.fraction_at(starts[2]) - spacing.fraction_at(starts[1]);
        assert!(sixteenth_room > 1.0 / 16.0 * 1.5, "{sixteenth_room}");
        // The half rest has less room than half the bar.
        let half_room: f32 = 1.0 - spacing.fraction_at(starts[3]);
        assert!(half_room < 0.5, "{half_room}");
    }

    #[test]
    fn a_time_between_starts_is_in_proportion_between_them() {
        let spacing: BarSpacing = BarSpacing::of(&[0, 2 * QUARTER_TICKS], BAR_TICKS);
        let middle: f32 = spacing.fraction_at(QUARTER_TICKS);
        assert!(near(middle, spacing.fraction_at(2 * QUARTER_TICKS) / 2.0));
    }
}
