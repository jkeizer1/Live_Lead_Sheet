//! A track's velocity range (Song Notation, section 6): the softest and the
//! loudest velocity any dynamics level or mark sends. `pp` is the minimum
//! and `ff` the maximum; a mark on a note moves the velocity in force a
//! share of the way toward one end.

use std::fmt;

use crate::midi_values::Velocity;
use crate::rhythm_pattern::AccentLevel;

/// The shares a mark moves, in sixteenths of the room to the end of the
/// range, so the arithmetic stays in whole numbers: 1/2 = 8/16, 3/4 = 12/16.
const HALF_WAY_SIXTEENTHS: u8 = 8;
const THREE_QUARTERS_SIXTEENTHS: u8 = 12;

/// The softest and the loudest velocity of one track. The minimum is always
/// below the maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityRange {
    minimum: Velocity,
    maximum: Velocity,
}

impl VelocityRange {
    /// The range when the studio gives none: 6 to 121.
    pub const DEFAULT: VelocityRange = VelocityRange {
        minimum: Velocity::DEFAULT_MINIMUM,
        maximum: Velocity::DEFAULT_MAXIMUM,
    };

    /// # Errors
    ///
    /// When `minimum` is not below `maximum`.
    pub fn new(minimum: Velocity, maximum: Velocity) -> Result<VelocityRange, VelocityRangeError> {
        if minimum >= maximum {
            return Err(VelocityRangeError { minimum, maximum });
        }
        Ok(VelocityRange { minimum, maximum })
    }

    #[must_use]
    pub const fn minimum(self) -> Velocity {
        self.minimum
    }

    #[must_use]
    pub const fn maximum(self) -> Velocity {
        self.maximum
    }

    /// Whether `velocity` lies inside the range, its ends included.
    #[must_use]
    pub fn contains(self, velocity: Velocity) -> bool {
        self.minimum <= velocity && velocity <= self.maximum
    }

    /// The velocity a relative mark sends on a note whose velocity in force
    /// is `in_force` (Song Notation, section 6, "How loud each mark on a note
    /// is"): `>` half way up to the maximum, `>>` the maximum, `<` half way
    /// down to the minimum, `<<` three quarters of the way down. No mark
    /// sends `in_force` itself. Rounded to the nearest whole velocity, a tie
    /// rounding up.
    #[must_use]
    pub fn relative_mark_velocity(self, in_force: Velocity, level: AccentLevel) -> Velocity {
        // The studio loader keeps the normal velocity, and so every dynamics
        // level, inside the range. Should a velocity in force lie outside it,
        // these keep a mark from moving the wrong way.
        let loudest: Velocity = self.maximum.max(in_force);
        let softest: Velocity = self.minimum.min(in_force);
        match level {
            AccentLevel::Normal => in_force,
            AccentLevel::Accent => {
                in_force.sixteenths_of_the_way_toward(loudest, HALF_WAY_SIXTEENTHS)
            }
            AccentLevel::Marcato => loudest,
            AccentLevel::Softer => {
                in_force.sixteenths_of_the_way_toward(softest, HALF_WAY_SIXTEENTHS)
            }
            AccentLevel::StillSofter => {
                in_force.sixteenths_of_the_way_toward(softest, THREE_QUARTERS_SIXTEENTHS)
            }
        }
    }
}

/// A range whose minimum is not below its maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityRangeError {
    pub minimum: Velocity,
    pub maximum: Velocity,
}

impl fmt::Display for VelocityRangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "minimum {} is not below maximum {}. Lower minimum or raise maximum",
            self.minimum.value(),
            self.maximum.value()
        )
    }
}

impl std::error::Error for VelocityRangeError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn velocity(value: u8) -> Velocity {
        Velocity::new(value).unwrap()
    }

    fn marks(range: VelocityRange, in_force: u8) -> [u8; 5] {
        [
            AccentLevel::StillSofter,
            AccentLevel::Softer,
            AccentLevel::Normal,
            AccentLevel::Accent,
            AccentLevel::Marcato,
        ]
        .map(|level: AccentLevel| {
            range
                .relative_mark_velocity(velocity(in_force), level)
                .value()
        })
    }

    #[test]
    fn the_default_range_is_6_to_121() {
        assert_eq!(VelocityRange::DEFAULT.minimum().value(), 6);
        assert_eq!(VelocityRange::DEFAULT.maximum().value(), 121);
    }

    #[test]
    fn marks_match_the_worked_example_in_song_notation() {
        // Velocity in force 88, range 6 to 121: `<<` 26.5 → 27, `<` 47,
        // `>` 104.5 → 105, `>>` 121.
        assert_eq!(marks(VelocityRange::DEFAULT, 88), [27, 47, 88, 105, 121]);
    }

    #[test]
    fn marks_at_the_default_normal_velocity() {
        // Normal 64: room above 57, so `>` is 64 + 28.5 = 92.5 → 93; room
        // below 58, so `<` is 64 − 29 = 35 and `<<` 64 − 43.5 = 20.5 → 21.
        assert_eq!(marks(VelocityRange::DEFAULT, 64), [21, 35, 64, 93, 121]);
    }

    #[test]
    fn marks_follow_a_range_the_studio_gives() {
        // Range 20 to 127, in force 90: room above 37, below 70.
        let range: VelocityRange = VelocityRange::new(velocity(20), velocity(127)).unwrap();
        assert_eq!(marks(range, 90), [38, 55, 90, 109, 127]);
    }

    #[test]
    fn marcato_is_never_softer_than_accent() {
        for in_force in 6..=121_u8 {
            let [_, _, _, accent, marcato] = marks(VelocityRange::DEFAULT, in_force);
            assert!(accent <= marcato, "{in_force}");
        }
    }

    #[test]
    fn a_minimum_not_below_the_maximum_is_refused() {
        assert!(VelocityRange::new(velocity(100), velocity(100)).is_err());
        assert_eq!(
            VelocityRange::new(velocity(121), velocity(100))
                .unwrap_err()
                .to_string(),
            "minimum 121 is not below maximum 100. Lower minimum or raise maximum"
        );
    }

    #[test]
    fn contains_includes_both_ends() {
        let range: VelocityRange = VelocityRange::DEFAULT;
        assert!(range.contains(velocity(6)));
        assert!(range.contains(velocity(121)));
        assert!(!range.contains(velocity(5)));
        assert!(!range.contains(velocity(122)));
    }
}
