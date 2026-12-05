//! How a song composition entry moves a section from the key it is composed
//! in to the key the entry plays it in (Song Notation, section 5, "A key
//! override transposes the section while it is read"). The section's file
//! never changes; its notes and chords are moved as they are read, by the
//! interval from the section's tonic to the entry's, the nearest way: up
//! or down, a tritone going down. Each note keeps its place against the
//! tonic, so it is spelled in the new key (C♯ in C major is E♮ in E♭ major).

use crate::interval::{Interval, IntervalError, nearest_tonic};
use crate::key::Key;
use crate::pitch::Pitch;

/// The octave the two tonics are measured in. Any octave gives the same
/// move; this one is the middle of the piano.
const MEASURING_OCTAVE: i8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transposition {
    /// The section's own tonic.
    from: Pitch,
    /// The entry's tonic, nearest `from`.
    to: Pitch,
}

impl Transposition {
    /// No move: the entry plays the section in its own key.
    #[must_use]
    pub fn none(key: Key) -> Transposition {
        let tonic: Pitch = Pitch::new(key.tonic(), MEASURING_OCTAVE);
        Transposition {
            from: tonic,
            to: tonic,
        }
    }

    /// The move from `own_key`, the key the section is composed in, to
    /// `entry_key`, the key the entry plays it in.
    #[must_use]
    pub fn between(own_key: Key, entry_key: Key) -> Transposition {
        let from: Pitch = Pitch::new(own_key.tonic(), MEASURING_OCTAVE);
        Transposition {
            from,
            to: nearest_tonic(from, entry_key.tonic()),
        }
    }

    /// The move from `own_key` to `new_key` by exactly `semitones`, up or
    /// down as given: a section's own key moved by the editor (K, F), which
    /// may go further than the nearest way.
    ///
    /// # Errors
    ///
    /// When `new_key`'s tonic is not `semitones` from `own_key`'s.
    pub fn by_semitones(
        own_key: Key,
        new_key: Key,
        semitones: i16,
    ) -> Result<Transposition, TranspositionError> {
        let from: Pitch = Pitch::new(own_key.tonic(), MEASURING_OCTAVE);
        let wanted: i16 = from.semitones_above_c_minus_1() + semitones;
        // The new tonic's octave: what is left after its letter and
        // accidental, (semitones − letter − accidental) ÷ 12 semitones/octave − 1.
        let within_octave: i16 = new_key.tonic().letter().semitones_above_c()
            + new_key.tonic().accidental().semitone_offset();
        let octave: i8 = i8::try_from((wanted - within_octave).div_euclid(12) - 1)
            .ok()
            .filter(|octave: &i8| {
                Pitch::new(new_key.tonic(), *octave).semitones_above_c_minus_1() == wanted
            })
            .ok_or(TranspositionError::NotThatFar {
                own_key,
                new_key,
                semitones,
            })?;
        Ok(Transposition {
            from,
            to: Pitch::new(new_key.tonic(), octave),
        })
    }

    /// Whether the entry plays the section as composed.
    #[must_use]
    pub fn is_none(self) -> bool {
        self.from == self.to
    }

    /// The semitones every note moves: negative down.
    #[must_use]
    pub fn semitones(self) -> i16 {
        self.to.semitones_above_c_minus_1() - self.from.semitones_above_c_minus_1()
    }

    /// `pitch` as the entry plays it: the same interval from the entry's
    /// tonic as from the section's.
    ///
    /// # Errors
    ///
    /// When the moved note would need a double sharp or double flat, which
    /// the notation does not write.
    pub fn apply(self, pitch: Pitch) -> Result<Pitch, IntervalError> {
        if self.is_none() {
            return Ok(pitch);
        }
        Interval::between(self.from, pitch)?.from_tonic(self.to)
    }

    /// `pitch` as the section composes it, from a pitch as the entry plays
    /// it: the move undone, so an edit made in a transposition is written
    /// in the section's own key.
    ///
    /// # Errors
    ///
    /// When the note would need a double sharp or double flat.
    pub fn undo(self, pitch: Pitch) -> Result<Pitch, IntervalError> {
        if self.is_none() {
            return Ok(pitch);
        }
        Interval::between(self.to, pitch)?.from_tonic(self.from)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranspositionError {
    NotThatFar {
        own_key: Key,
        new_key: Key,
        semitones: i16,
    },
}

impl std::fmt::Display for TranspositionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TranspositionError::NotThatFar {
                own_key,
                new_key,
                semitones,
            } => write!(
                f,
                "{new_key} is not {semitones} semitones from {own_key}, so the notes cannot follow"
            ),
        }
    }
}

impl std::error::Error for TranspositionError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::Mode;
    use crate::pitch::{Accidental, NoteLetter, NoteName};

    fn major(letter: NoteLetter, accidental: Accidental) -> Key {
        Key::new(NoteName::new(letter, accidental), Mode::Major)
    }

    fn pitch(letter: NoteLetter, accidental: Accidental, octave: i8) -> Pitch {
        Pitch::new(NoteName::new(letter, accidental), octave)
    }

    #[test]
    fn the_nearest_way_and_a_tritone_down() {
        let c: Key = major(NoteLetter::C, Accidental::Natural);
        let move_to =
            |letter, accidental| Transposition::between(c, major(letter, accidental)).semitones();
        assert_eq!(move_to(NoteLetter::B, Accidental::Natural), -1);
        assert_eq!(move_to(NoteLetter::E, Accidental::Natural), 4);
        assert_eq!(move_to(NoteLetter::A, Accidental::Natural), -3);
        assert_eq!(move_to(NoteLetter::F, Accidental::Sharp), -6);
        assert_eq!(move_to(NoteLetter::C, Accidental::Natural), 0);
    }

    #[test]
    fn a_note_is_respelled_in_the_new_key() {
        let to_e_flat: Transposition = Transposition::between(
            major(NoteLetter::C, Accidental::Natural),
            major(NoteLetter::E, Accidental::Flat),
        );
        let moved = |letter, accidental, octave| {
            to_e_flat
                .apply(pitch(letter, accidental, octave))
                .unwrap()
                .to_string()
        };
        assert_eq!(moved(NoteLetter::C, Accidental::Sharp, 2), "E2");
        assert_eq!(moved(NoteLetter::G, Accidental::Natural, 2), "Bb2");
        assert_eq!(moved(NoteLetter::D, Accidental::Natural, 3), "F3");
    }

    #[test]
    fn undo_gives_the_composed_note_back() {
        let to_b: Transposition = Transposition::between(
            major(NoteLetter::C, Accidental::Natural),
            major(NoteLetter::B, Accidental::Natural),
        );
        let e4: Pitch = pitch(NoteLetter::E, Accidental::Natural, 4);
        let played: Pitch = to_b.apply(e4).unwrap();
        assert_eq!(played.to_string(), "D#4");
        assert_eq!(to_b.undo(played).unwrap(), e4);
    }
}
