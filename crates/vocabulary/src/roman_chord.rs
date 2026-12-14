//! A chord written as a Roman numeral against the key (EFS-1.5a): upper case
//! for a major-type chord, lower case for a minor-type one, with an optional
//! flat or sharp before it (`bVII7`). Turning it into notes in a key is the
//! voicing's job, not this type's.

use std::fmt;

use crate::pitch::Accidental;

/// The seven degrees of the scale, I to VII.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScaleDegree {
    First,
    Second,
    Third,
    Fourth,
    Fifth,
    Sixth,
    Seventh,
}

impl ScaleDegree {
    /// 1 to 7.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            ScaleDegree::First => 1,
            ScaleDegree::Second => 2,
            ScaleDegree::Third => 3,
            ScaleDegree::Fourth => 4,
            ScaleDegree::Fifth => 5,
            ScaleDegree::Sixth => 6,
            ScaleDegree::Seventh => 7,
        }
    }

    /// The numeral in upper case.
    #[must_use]
    pub const fn numeral(self) -> &'static str {
        match self {
            ScaleDegree::First => "I",
            ScaleDegree::Second => "II",
            ScaleDegree::Third => "III",
            ScaleDegree::Fourth => "IV",
            ScaleDegree::Fifth => "V",
            ScaleDegree::Sixth => "VI",
            ScaleDegree::Seventh => "VII",
        }
    }
}

/// The chords V1 knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordKind {
    Major,
    Minor,
    Diminished,
    Augmented,
    DominantSeventh,
    MajorSeventh,
    MinorSeventh,
    DiminishedSeventh,
    HalfDiminishedSeventh,
    DominantSeventhFlatNinth,
    /// Root, second, fifth (`Isus2`). No third, so it has no major or minor
    /// form: only an upper case numeral writes it.
    SuspendedSecond,
    /// Root, fourth, fifth (`Isus4`); upper case only, like the second.
    SuspendedFourth,
    /// Major triad with the sixth (`I6`).
    MajorSixth,
    /// Minor triad with the sixth (`i6`).
    MinorSixth,
    /// Dominant seventh with the ninth (`I9`).
    DominantNinth,
    /// Major seventh with the ninth (`IM9`).
    MajorNinth,
    /// Minor seventh with the ninth (`i9`).
    MinorNinth,
    /// Major triad with the ninth and no seventh (`Iadd9`).
    AddedNinth,
    /// Dominant seventh with the fourth in place of the third (`I7sus4`).
    DominantSeventhSuspendedFourth,
    /// Dominant seventh with the sharp ninth (`I7#9`).
    DominantSeventhSharpNinth,
    /// Augmented triad with the minor seventh (`I+7`).
    AugmentedSeventh,
    /// Minor triad with the major seventh (`iM7`).
    MinorMajorSeventh,
    /// Root and fifth only, the power chord (`I5`); upper case only.
    PowerChord,
    /// Root, third, minor seventh, ninth and thirteenth, with the fifth and
    /// the eleventh left out, as players voice it (`I13`).
    DominantThirteenth,
}

impl ChordKind {
    /// Written in lower case numerals.
    #[must_use]
    pub const fn is_minor_type(self) -> bool {
        matches!(
            self,
            ChordKind::Minor
                | ChordKind::Diminished
                | ChordKind::MinorSeventh
                | ChordKind::DiminishedSeventh
                | ChordKind::HalfDiminishedSeventh
                | ChordKind::MinorSixth
                | ChordKind::MinorNinth
                | ChordKind::MinorMajorSeventh
        )
    }

    /// How many notes the chord has in the plain voicing: a triad 3, a
    /// seventh chord 4, a ninth chord 5; the power chord 2.
    #[must_use]
    pub const fn note_count(self) -> u8 {
        match self {
            ChordKind::PowerChord => 2,
            ChordKind::Major
            | ChordKind::Minor
            | ChordKind::Diminished
            | ChordKind::Augmented
            | ChordKind::SuspendedSecond
            | ChordKind::SuspendedFourth => 3,
            ChordKind::DominantSeventh
            | ChordKind::MajorSeventh
            | ChordKind::MinorSeventh
            | ChordKind::DiminishedSeventh
            | ChordKind::HalfDiminishedSeventh
            | ChordKind::MajorSixth
            | ChordKind::MinorSixth
            | ChordKind::AddedNinth
            | ChordKind::DominantSeventhSuspendedFourth
            | ChordKind::AugmentedSeventh
            | ChordKind::MinorMajorSeventh => 4,
            ChordKind::DominantSeventhFlatNinth
            | ChordKind::DominantNinth
            | ChordKind::MajorNinth
            | ChordKind::MinorNinth
            | ChordKind::DominantSeventhSharpNinth
            | ChordKind::DominantThirteenth => 5,
        }
    }

    /// What follows the numeral, as EFS-1.5a spells it.
    #[must_use]
    pub const fn suffix(self) -> &'static str {
        match self {
            ChordKind::Major | ChordKind::Minor => "",
            ChordKind::Diminished => "°",
            ChordKind::Augmented => "+",
            ChordKind::DominantSeventh | ChordKind::MinorSeventh => "7",
            ChordKind::MajorSeventh | ChordKind::MinorMajorSeventh => "M7",
            ChordKind::DiminishedSeventh => "°7",
            ChordKind::HalfDiminishedSeventh => "ø7",
            ChordKind::DominantSeventhFlatNinth => "7b9",
            ChordKind::SuspendedSecond => "sus2",
            ChordKind::SuspendedFourth => "sus4",
            ChordKind::MajorSixth | ChordKind::MinorSixth => "6",
            ChordKind::DominantNinth | ChordKind::MinorNinth => "9",
            ChordKind::MajorNinth => "M9",
            ChordKind::AddedNinth => "add9",
            ChordKind::DominantSeventhSuspendedFourth => "7sus4",
            ChordKind::DominantSeventhSharpNinth => "7#9",
            ChordKind::AugmentedSeventh => "+7",
            ChordKind::PowerChord => "5",
            ChordKind::DominantThirteenth => "13",
        }
    }
}

/// An inversion as standard music uses the term: the third (or fifth, ...)
/// is the lowest note, and the notes that were below it move up one octave
/// (Song Notation, section 4). 1 is the first inversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Inversion {
    number: u8,
}

impl Inversion {
    /// # Errors
    ///
    /// When the number is 0, or the chord has no such inversion: a chord of
    /// `n` notes has inversions 1 to `n - 1`.
    pub fn new(number: u8, kind: ChordKind) -> Result<Inversion, InversionError> {
        let highest: u8 = kind.note_count() - 1;
        if number == 0 || number > highest {
            return Err(InversionError { number, highest });
        }
        Ok(Inversion { number })
    }

    /// 1 for the first inversion.
    #[must_use]
    pub const fn number(self) -> u8 {
        self.number
    }

    /// As written in a chord's brackets: `1stInversion`, `2ndInversion`,
    /// `3rdInversion`, `4thInversion`.
    #[must_use]
    pub fn word(self) -> String {
        let suffix: &str = match self.number {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        };
        format!("{}{suffix}Inversion", self.number)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InversionError {
    number: u8,
    highest: u8,
}

impl fmt::Display for InversionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "inversion {} does not exist for this chord: the highest is {}. Write an \
             inversion from 1 to {}, e.g. [1stInversion]",
            self.number, self.highest, self.highest
        )
    }
}

impl std::error::Error for InversionError {}

/// An open voicing: the chord spread over more than an octave, as the
/// standard drop voicings do (Song Notation, section 4, "Open voicings").
/// From a close voicing, notes counted from the top are lowered an octave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpenVoicing {
    /// The classical open triad: the same as `Drop2` on a triad.
    Open,
    /// The second note from the top lowered an octave.
    Drop2,
    /// The third note from the top lowered an octave.
    Drop3,
    /// The second and the fourth notes from the top lowered an octave.
    Drop2And4,
}

impl OpenVoicing {
    /// As written in the files: `open`, `drop2`, `drop3`, `drop2and4`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            OpenVoicing::Open => "open",
            OpenVoicing::Drop2 => "drop2",
            OpenVoicing::Drop3 => "drop3",
            OpenVoicing::Drop2And4 => "drop2and4",
        }
    }

    #[must_use]
    pub fn from_word(word: &str) -> Option<OpenVoicing> {
        match word {
            "open" => Some(OpenVoicing::Open),
            "drop2" => Some(OpenVoicing::Drop2),
            "drop3" => Some(OpenVoicing::Drop3),
            "drop2and4" => Some(OpenVoicing::Drop2And4),
            _ => None,
        }
    }

    /// The notes lowered, counted from the top of the close voicing: 2 is
    /// the second note from the top.
    #[must_use]
    pub const fn dropped_from_top(self) -> &'static [usize] {
        match self {
            OpenVoicing::Open | OpenVoicing::Drop2 => &[2],
            OpenVoicing::Drop3 => &[3],
            OpenVoicing::Drop2And4 => &[2, 4],
        }
    }

    /// Whether the voicing suits a chord of `note_count` notes: the drop
    /// voicings are for chords of four notes, `open` and `drop2` for
    /// triads too.
    #[must_use]
    pub const fn suits(self, note_count: u8) -> bool {
        match self {
            OpenVoicing::Open => note_count == 3,
            OpenVoicing::Drop2 => note_count == 3 || note_count == 4,
            OpenVoicing::Drop3 | OpenVoicing::Drop2And4 => note_count == 4,
        }
    }
}

/// A chord numeral as an element writes it, with what its brackets say:
/// `ii7`, `V7[1stInversion]`, `IM7[drop2]`, `vi[+P8]`,
/// `ii7[1stInversion drop2 +P8]` (Song Notation, section 4). The clef
/// places it; this says which chord tone is lowest, how it is spread and
/// whether it moves an octave from the clef's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VoicedChord {
    chord: RomanChord,
    inversion: Option<Inversion>,
    open: Option<OpenVoicing>,
    /// `+P8` is 1, `-P8` is -1, none is 0.
    octave_shift_octaves: i8,
}

impl VoicedChord {
    /// The chord in close position, root position, where the clef places
    /// it.
    #[must_use]
    pub const fn plain(chord: RomanChord) -> VoicedChord {
        VoicedChord {
            chord,
            inversion: None,
            open: None,
            octave_shift_octaves: 0,
        }
    }

    /// # Errors
    ///
    /// When the open voicing does not suit the chord's number of notes, or
    /// the shift is more than one octave.
    pub fn new(
        chord: RomanChord,
        inversion: Option<Inversion>,
        open: Option<OpenVoicing>,
        octave_shift_octaves: i8,
    ) -> Result<VoicedChord, VoicedChordError> {
        if let Some(open) = open
            && !open.suits(chord.kind().note_count())
        {
            return Err(VoicedChordError::OpenVoicingDoesNotSuit { chord, open });
        }
        if !(-1..=1).contains(&octave_shift_octaves) {
            return Err(VoicedChordError::ShiftTooFar {
                octave_shift_octaves,
            });
        }
        Ok(VoicedChord {
            chord,
            inversion,
            open,
            octave_shift_octaves,
        })
    }

    #[must_use]
    pub const fn chord(self) -> RomanChord {
        self.chord
    }

    #[must_use]
    pub const fn inversion(self) -> Option<Inversion> {
        self.inversion
    }

    #[must_use]
    pub const fn open(self) -> Option<OpenVoicing> {
        self.open
    }

    #[must_use]
    pub const fn octave_shift_octaves(self) -> i8 {
        self.octave_shift_octaves
    }

    /// The same chord with another numeral, keeping its brackets; `None`
    /// when an inversion or open voicing does not suit the new chord.
    #[must_use]
    pub fn with_chord(self, chord: RomanChord) -> Option<VoicedChord> {
        let inversion: Option<Inversion> = match self.inversion {
            None => None,
            Some(inversion) => Some(Inversion::new(inversion.number(), chord.kind()).ok()?),
        };
        VoicedChord::new(chord, inversion, self.open, self.octave_shift_octaves).ok()
    }

    /// The same chord moved `octaves` further from the clef's place.
    ///
    /// # Errors
    ///
    /// When the shift would be more than one octave.
    pub fn shifted(self, octaves: i8) -> Result<VoicedChord, VoicedChordError> {
        VoicedChord::new(
            self.chord,
            self.inversion,
            self.open,
            self.octave_shift_octaves + octaves,
        )
    }

    /// The same chord in `inversion` (none for root position).
    #[must_use]
    pub const fn with_inversion(self, inversion: Option<Inversion>) -> VoicedChord {
        VoicedChord { inversion, ..self }
    }

    /// The words in its brackets, in the order inversion, voicing, shift:
    /// `1stInversion drop2 +P8`; empty when it has none.
    #[must_use]
    pub fn bracket_words(self) -> String {
        let mut words: Vec<String> = Vec::new();
        if let Some(inversion) = self.inversion {
            words.push(inversion.word());
        }
        if let Some(open) = self.open {
            words.push(open.word().to_string());
        }
        match self.octave_shift_octaves {
            1 => words.push(String::from("+P8")),
            -1 => words.push(String::from("-P8")),
            _ => {}
        }
        words.join(" ")
    }
}

impl From<RomanChord> for VoicedChord {
    fn from(chord: RomanChord) -> VoicedChord {
        VoicedChord::plain(chord)
    }
}

/// As written in a song line: `ii7`, `V7[1stInversion drop2 +P8]`.
impl fmt::Display for VoicedChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words: String = self.bracket_words();
        if words.is_empty() {
            write!(f, "{}", self.chord)
        } else {
            write!(f, "{}[{words}]", self.chord)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoicedChordError {
    OpenVoicingDoesNotSuit {
        chord: RomanChord,
        open: OpenVoicing,
    },
    ShiftTooFar {
        octave_shift_octaves: i8,
    },
}

impl fmt::Display for VoicedChordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VoicedChordError::OpenVoicingDoesNotSuit { chord, open } => write!(
                f,
                "{chord} has {} notes, and {} is for chords of {}. Write drop2, drop3 or \
                 drop2and4 on a chord of four notes, open or drop2 on a triad",
                chord.kind().note_count(),
                open.word(),
                match open {
                    OpenVoicing::Open => "three notes",
                    OpenVoicing::Drop2 => "three or four notes",
                    OpenVoicing::Drop3 | OpenVoicing::Drop2And4 => "four notes",
                }
            ),
            VoicedChordError::ShiftTooFar {
                octave_shift_octaves,
            } => write!(
                f,
                "a chord moves at most one octave from the clef's place (+P8 or -P8), not \
                 {octave_shift_octaves}"
            ),
        }
    }
}

impl std::error::Error for VoicedChordError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RomanChord {
    /// Flat or sharp before the numeral (`bVII`); natural otherwise.
    accidental: Accidental,
    degree: ScaleDegree,
    kind: ChordKind,
}

impl RomanChord {
    #[must_use]
    pub const fn new(accidental: Accidental, degree: ScaleDegree, kind: ChordKind) -> RomanChord {
        RomanChord {
            accidental,
            degree,
            kind,
        }
    }

    #[must_use]
    pub const fn accidental(self) -> Accidental {
        self.accidental
    }

    #[must_use]
    pub const fn degree(self) -> ScaleDegree {
        self.degree
    }

    #[must_use]
    pub const fn kind(self) -> ChordKind {
        self.kind
    }
}

impl fmt::Display for RomanChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let numeral: &str = self.degree.numeral();
        let numeral: String = if self.kind.is_minor_type() {
            numeral.to_lowercase()
        } else {
            numeral.to_string()
        };
        write!(
            f,
            "{}{}{}",
            self.accidental.text(),
            numeral,
            self.kind.suffix()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_as_in_the_specification() {
        let name = |accidental, degree, kind| RomanChord::new(accidental, degree, kind).to_string();
        assert_eq!(
            name(Accidental::Natural, ScaleDegree::First, ChordKind::Major),
            "I"
        );
        assert_eq!(
            name(
                Accidental::Natural,
                ScaleDegree::Second,
                ChordKind::MinorSeventh
            ),
            "ii7"
        );
        assert_eq!(
            name(
                Accidental::Flat,
                ScaleDegree::Seventh,
                ChordKind::DominantSeventh
            ),
            "bVII7"
        );
        assert_eq!(
            name(
                Accidental::Natural,
                ScaleDegree::Seventh,
                ChordKind::Diminished
            ),
            "vii°"
        );
    }
}
