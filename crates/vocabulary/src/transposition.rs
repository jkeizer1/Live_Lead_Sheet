//! How a song composition entry moves a section from the key it is composed
//! in to the key the entry plays it in (Song Notation, section 5, "A key
//! override transposes the section while it is read"). The section's file
//! never changes; its notes and chords are moved as they are read.
//!
//! The move goes in two steps. First the tonic moves to the entry's, the
//! nearest way: up or down, a tritone going down. Each note keeps its place
//! against the tonic, so it is spelled in the new key (C♯ in C major is E♮
//! in E♭ major). Then, when the entry's key is of the other mode, each note
//! moves to its scale step in the new scale and each chord numeral to the
//! new scale's chord (Song Notation, section 5, "An override may be major or
//! minor"; Q42; `mode_change`).

use std::fmt;

use crate::interval::{Interval, IntervalError, nearest_tonic};
use crate::key::{Key, Mode};
use crate::mode_change::{ModeChangeError, chord_in_mode};
use crate::numeral_standard::NumeralStandard;
use crate::pitch::Pitch;
use crate::roman_chord::{RomanChord, VoicedChord};

/// The octave the two tonics are measured in. Any octave gives the same
/// move; this one is the middle of the piano.
const MEASURING_OCTAVE: i8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transposition {
    /// The key the section is composed in.
    own_key: Key,
    /// The section's own tonic.
    from: Pitch,
    /// The entry's tonic, nearest `from`.
    to: Pitch,
    /// The mode the entry plays the section in.
    to_mode: Mode,
}

impl Transposition {
    /// No move: the entry plays the section in its own key.
    #[must_use]
    pub fn none(key: Key) -> Transposition {
        let tonic: Pitch = Pitch::new(key.tonic(), MEASURING_OCTAVE);
        Transposition {
            own_key: key,
            from: tonic,
            to: tonic,
            to_mode: key.mode(),
        }
    }

    /// The move from `own_key`, the key the section is composed in, to
    /// `entry_key`, the key the entry plays it in.
    #[must_use]
    pub fn between(own_key: Key, entry_key: Key) -> Transposition {
        let from: Pitch = Pitch::new(own_key.tonic(), MEASURING_OCTAVE);
        Transposition {
            own_key,
            from,
            to: nearest_tonic(from, entry_key.tonic()),
            to_mode: entry_key.mode(),
        }
    }

    /// The move from `own_key` to `new_key` by exactly `semitones`, up or
    /// down as given: a section's own key moved by the editor (K, F, the key
    /// dialog), which may go further than the nearest way.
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
            own_key,
            from,
            to: Pitch::new(new_key.tonic(), octave),
            to_mode: new_key.mode(),
        })
    }

    /// Whether the entry plays the section as composed.
    #[must_use]
    pub fn is_none(self) -> bool {
        self.from == self.to && !self.changes_mode()
    }

    /// Whether the entry plays the section in the other mode: major for a
    /// minor section, or minor for a major one.
    #[must_use]
    pub fn changes_mode(self) -> bool {
        self.own_key.mode() != self.to_mode
    }

    /// The key the section is composed in.
    #[must_use]
    pub fn own_key(self) -> Key {
        self.own_key
    }

    /// The key the entry plays the section in.
    #[must_use]
    pub fn entry_key(self) -> Key {
        Key::new(self.to.name(), self.to_mode)
    }

    /// The key a chord numeral of the section is placed in before the
    /// tonic moves: the section's own tonic in the entry's mode. A chord
    /// numeral, moved to that mode by [`Transposition::chord`], is placed
    /// there by its clef, then moved with [`Transposition::move_with_tonic`],
    /// so it keeps the register it moved to.
    #[must_use]
    pub fn placing_key(self) -> Key {
        Key::new(self.own_key.tonic(), self.to_mode)
    }

    /// The semitones the tonic moves: negative down.
    #[must_use]
    pub fn semitones(self) -> i16 {
        self.to.semitones_above_c_minus_1() - self.from.semitones_above_c_minus_1()
    }

    /// A written note as the entry plays it: the same interval from the
    /// entry's tonic as from the section's, then, in the other mode, on its
    /// scale step in the new scale.
    ///
    /// # Errors
    ///
    /// When the moved note would need a double sharp or double flat, which
    /// the notation does not write.
    pub fn apply(self, pitch: Pitch) -> Result<Pitch, IntervalError> {
        if self.is_none() {
            return Ok(pitch);
        }
        let interval: Interval = Interval::between(self.from, pitch)?;
        let interval: Interval = if self.changes_mode() {
            interval.in_mode(self.own_key.mode(), self.to_mode)?
        } else {
            interval
        };
        interval.from_tonic(self.to)
    }

    /// A note already in the entry's mode, at the section's own tonic (a
    /// chord placed in [`Transposition::placing_key`]), moved with the tonic
    /// only. Its scale step is not moved again, so a chromatic chord tone
    /// stays as the chord has it.
    ///
    /// # Errors
    ///
    /// When the moved note would need a double sharp or double flat.
    pub fn move_with_tonic(self, pitch: Pitch) -> Result<Pitch, IntervalError> {
        if self.from == self.to {
            return Ok(pitch);
        }
        Interval::between(self.from, pitch)?.from_tonic(self.to)
    }

    /// A chord numeral as the entry plays it, with its brackets: the same
    /// numeral in the same mode, else the new scale's chord (`mode_change`).
    ///
    /// # Errors
    ///
    /// When the chord has no numeral in the new mode, or its inversion or
    /// open voicing does not suit the chord it becomes.
    pub fn chord(
        self,
        voiced: VoicedChord,
        numeral_standard: NumeralStandard,
    ) -> Result<VoicedChord, TranspositionError> {
        if !self.changes_mode() {
            return Ok(voiced);
        }
        let moved: RomanChord = chord_in_mode(
            voiced.chord(),
            self.own_key.mode(),
            self.to_mode,
            numeral_standard,
        )
        .map_err(TranspositionError::ModeChange)?;
        voiced
            .with_chord(moved)
            .ok_or(TranspositionError::BracketsDoNotSuit { voiced, moved })
    }

    /// `pitch` as the section composes it, from a pitch as the entry plays
    /// it: the move undone, so an edit made in a transposition is written
    /// in the section's own key. Only a move within one mode is undone: in
    /// the other mode two different notes can come from one composed note,
    /// so an edit there is refused and made in the section's own key (Q42).
    ///
    /// # Errors
    ///
    /// When the entry plays the section in the other mode, or the note
    /// would need a double sharp or double flat.
    pub fn undo(self, pitch: Pitch) -> Result<Pitch, TranspositionError> {
        if self.changes_mode() {
            return Err(TranspositionError::OtherModeView {
                own_key: self.own_key,
                entry_key: self.entry_key(),
            });
        }
        if self.is_none() {
            return Ok(pitch);
        }
        Interval::between(self.to, pitch)
            .and_then(|interval: Interval| interval.from_tonic(self.from))
            .map_err(TranspositionError::Interval)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranspositionError {
    NotThatFar {
        own_key: Key,
        new_key: Key,
        semitones: i16,
    },
    /// A note the notation cannot write in the new key.
    Interval(IntervalError),
    /// An edit in a view of the section in the other mode (Q42).
    OtherModeView {
        own_key: Key,
        entry_key: Key,
    },
    ModeChange(ModeChangeError),
    /// A chord whose inversion or open voicing does not suit the chord it
    /// becomes in the other mode.
    BracketsDoNotSuit {
        voiced: VoicedChord,
        moved: RomanChord,
    },
}

impl fmt::Display for TranspositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TranspositionError::NotThatFar {
                own_key,
                new_key,
                semitones,
            } => write!(
                f,
                "{new_key} is not {semitones} semitones from {own_key}, so the notes cannot follow"
            ),
            TranspositionError::Interval(error) => write!(f, "{error}"),
            TranspositionError::OtherModeView { own_key, entry_key } => write!(
                f,
                "this view is {entry_key} and the section is {own_key}. Edit it in its Section Key"
            ),
            TranspositionError::ModeChange(error) => write!(f, "{error}"),
            TranspositionError::BracketsDoNotSuit { voiced, moved } => write!(
                f,
                "{voiced} becomes {moved} in the other mode, which its brackets do not suit. \
                 Remove the inversion or voicing from {voiced}"
            ),
        }
    }
}

impl std::error::Error for TranspositionError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::{Accidental, NoteLetter, NoteName};
    use crate::roman_chord::{ChordKind, Inversion, ScaleDegree};

    fn major(letter: NoteLetter, accidental: Accidental) -> Key {
        Key::new(NoteName::new(letter, accidental), Mode::Major)
    }

    fn minor(letter: NoteLetter, accidental: Accidental) -> Key {
        Key::new(NoteName::new(letter, accidental), Mode::Minor)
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
    fn a_note_keeps_its_octaves_above_the_tonic() {
        // A bass line pasted from G major into C major: the bass clef
        // places the tonics at G2 and C2, 7 semitones apart, going down.
        let g_to_c: Transposition = Transposition::by_semitones(
            major(NoteLetter::G, Accidental::Natural),
            major(NoteLetter::C, Accidental::Natural),
            -7,
        )
        .unwrap();
        let natural = Accidental::Natural;
        assert_eq!(
            g_to_c.apply(pitch(NoteLetter::G, natural, 2)).unwrap(),
            pitch(NoteLetter::C, natural, 2)
        );
        // G3, an octave above the tonic, stays an octave above it.
        assert_eq!(
            g_to_c.apply(pitch(NoteLetter::G, natural, 3)).unwrap(),
            pitch(NoteLetter::C, natural, 3)
        );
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

    #[test]
    fn a_major_section_in_a_minor_key_moves_each_note_to_its_step() {
        // C major played in E minor: up a major third, then to natural minor.
        let to_e_minor: Transposition = Transposition::between(
            major(NoteLetter::C, Accidental::Natural),
            minor(NoteLetter::E, Accidental::Natural),
        );
        assert!(to_e_minor.changes_mode());
        let moved = |letter, accidental| {
            to_e_minor
                .apply(pitch(letter, accidental, 4))
                .unwrap()
                .to_string()
        };
        // E (step 3) is G in E minor; A (step 6) is C; B (step 7) is D.
        assert_eq!(moved(NoteLetter::E, Accidental::Natural), "G4");
        assert_eq!(moved(NoteLetter::A, Accidental::Natural), "C5");
        assert_eq!(moved(NoteLetter::B, Accidental::Natural), "D5");
        // G (step 5) is B; F♯ (a raised step 4) is A♯.
        assert_eq!(moved(NoteLetter::G, Accidental::Natural), "B4");
        assert_eq!(moved(NoteLetter::F, Accidental::Sharp), "A#4");
        // B♭ in C major already sounds C minor's step 7: D in E minor.
        assert_eq!(moved(NoteLetter::B, Accidental::Flat), "D5");
    }

    #[test]
    fn a_minor_section_in_a_major_key_keeps_its_raised_seventh() {
        let to_c_major: Transposition = Transposition::between(
            minor(NoteLetter::C, Accidental::Natural),
            major(NoteLetter::C, Accidental::Natural),
        );
        let moved = |letter, accidental| {
            to_c_major
                .apply(pitch(letter, accidental, 4))
                .unwrap()
                .to_string()
        };
        assert_eq!(moved(NoteLetter::B, Accidental::Natural), "B4");
        assert_eq!(moved(NoteLetter::B, Accidental::Flat), "B4");
        assert_eq!(moved(NoteLetter::E, Accidental::Flat), "E4");
        assert_eq!(moved(NoteLetter::G, Accidental::Natural), "G4");
    }

    #[test]
    fn a_chord_numeral_takes_the_new_scales_chord_and_keeps_its_brackets() {
        let to_a_minor: Transposition = Transposition::between(
            major(NoteLetter::C, Accidental::Natural),
            minor(NoteLetter::A, Accidental::Natural),
        );
        let ii7: RomanChord = RomanChord::new(
            Accidental::Natural,
            ScaleDegree::Second,
            ChordKind::MinorSeventh,
        );
        let inverted: VoicedChord = VoicedChord::plain(ii7)
            .with_inversion(Some(Inversion::new(1, ChordKind::MinorSeventh).unwrap()));
        let moved: VoicedChord = to_a_minor
            .chord(inverted, NumeralStandard::KeyDependent)
            .unwrap();
        assert_eq!(moved.to_string(), "iiø7[1stInversion]");
        // Same mode: the numeral is unchanged.
        let to_g: Transposition = Transposition::between(
            major(NoteLetter::C, Accidental::Natural),
            major(NoteLetter::G, Accidental::Natural),
        );
        assert_eq!(
            to_g.chord(inverted, NumeralStandard::KeyDependent),
            Ok(inverted)
        );
    }

    #[test]
    fn a_chord_note_moves_with_the_tonic_only() {
        // D7 placed in C minor (D F♯ A C): its A is not moved to A♭ again.
        let to_e_minor: Transposition = Transposition::between(
            major(NoteLetter::C, Accidental::Natural),
            minor(NoteLetter::E, Accidental::Natural),
        );
        assert_eq!(
            to_e_minor.placing_key(),
            minor(NoteLetter::C, Accidental::Natural)
        );
        let a4: Pitch = pitch(NoteLetter::A, Accidental::Natural, 4);
        assert_eq!(to_e_minor.move_with_tonic(a4).unwrap().to_string(), "C#5");
    }

    #[test]
    fn an_edit_in_the_other_mode_is_refused() {
        let to_c_minor: Transposition = Transposition::between(
            major(NoteLetter::C, Accidental::Natural),
            minor(NoteLetter::C, Accidental::Natural),
        );
        let b4: Pitch = pitch(NoteLetter::B, Accidental::Natural, 4);
        assert_eq!(
            to_c_minor.undo(b4),
            Err(TranspositionError::OtherModeView {
                own_key: major(NoteLetter::C, Accidental::Natural),
                entry_key: minor(NoteLetter::C, Accidental::Natural),
            })
        );
    }
}
