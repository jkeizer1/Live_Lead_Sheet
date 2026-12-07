//! A chord numeral moved between major and natural minor at the same tonic
//! (Song Notation, section 5, "An override may be major or minor"; Q42).
//!
//! A chord of the source scale (its triad, seventh chord or ninth chord on
//! the degree) becomes the target scale's chord of the same size on the
//! same degree: in C, `ii7` (D F A C) becomes `iiø7` (D F A♭ C), and `V7`
//! becomes `v7`, with no exception for the dominant. Any other chord keeps
//! its kind and its root's distance from the tonic, written on its degree as
//! the song's `chord_numeral_standard` counts: `V7` in C minor (G7) stays
//! `V7` in C major. A colour chord (sus, sixth, add9, power) is not in the
//! table, so it is one of these.
//!
//! Where a numeral's root lies is counted here once, for the mapping and
//! for the player's voicing alike, so the two never disagree.

use std::fmt;

use crate::key::Mode;
use crate::numeral_standard::NumeralStandard;
use crate::pitch::Accidental;
use crate::roman_chord::{ChordKind, RomanChord, ScaleDegree};

/// Semitones above the tonic of each degree of the major scale.
const MAJOR_SCALE_SEMITONES: [i16; 7] = [0, 2, 4, 5, 7, 9, 11];
/// And of the natural minor scale.
const NATURAL_MINOR_SCALE_SEMITONES: [i16; 7] = [0, 2, 3, 5, 7, 8, 10];

/// The leading tone, the raised seventh degree of a minor key: 11
/// semitones above the tonic.
const LEADING_TONE_SEMITONES: i16 = 11;

/// The triads and seventh chords built on each degree of the major scale.
const MAJOR_TRIADS: [ChordKind; 7] = [
    ChordKind::Major,
    ChordKind::Minor,
    ChordKind::Minor,
    ChordKind::Major,
    ChordKind::Major,
    ChordKind::Minor,
    ChordKind::Diminished,
];
const MAJOR_SEVENTHS: [ChordKind; 7] = [
    ChordKind::MajorSeventh,
    ChordKind::MinorSeventh,
    ChordKind::MinorSeventh,
    ChordKind::MajorSeventh,
    ChordKind::DominantSeventh,
    ChordKind::MinorSeventh,
    ChordKind::HalfDiminishedSeventh,
];
/// And of the natural minor scale.
const MINOR_TRIADS: [ChordKind; 7] = [
    ChordKind::Minor,
    ChordKind::Diminished,
    ChordKind::Major,
    ChordKind::Minor,
    ChordKind::Minor,
    ChordKind::Major,
    ChordKind::Major,
];
const MINOR_SEVENTHS: [ChordKind; 7] = [
    ChordKind::MinorSeventh,
    ChordKind::HalfDiminishedSeventh,
    ChordKind::MajorSeventh,
    ChordKind::MinorSeventh,
    ChordKind::MinorSeventh,
    ChordKind::MajorSeventh,
    ChordKind::DominantSeventh,
];

/// The sizes the table of section 5 maps: a triad stays a triad, a seventh
/// chord a seventh chord, a ninth chord a ninth chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChordSize {
    Triad,
    Seventh,
    Ninth,
}

/// The size of a chord a scale builds on its degrees; `None` for a chord
/// no scale degree builds (sus, sixth, add9, power, altered dominants).
const fn size_of(kind: ChordKind) -> Option<ChordSize> {
    match kind {
        ChordKind::Major | ChordKind::Minor | ChordKind::Diminished | ChordKind::Augmented => {
            Some(ChordSize::Triad)
        }
        ChordKind::DominantSeventh
        | ChordKind::MajorSeventh
        | ChordKind::MinorSeventh
        | ChordKind::DiminishedSeventh
        | ChordKind::HalfDiminishedSeventh
        | ChordKind::AugmentedSeventh
        | ChordKind::MinorMajorSeventh => Some(ChordSize::Seventh),
        ChordKind::DominantNinth | ChordKind::MajorNinth | ChordKind::MinorNinth => {
            Some(ChordSize::Ninth)
        }
        ChordKind::DominantSeventhFlatNinth
        | ChordKind::DominantSeventhSharpNinth
        | ChordKind::DominantThirteenth
        | ChordKind::SuspendedSecond
        | ChordKind::SuspendedFourth
        | ChordKind::MajorSixth
        | ChordKind::MinorSixth
        | ChordKind::AddedNinth
        | ChordKind::DominantSeventhSuspendedFourth
        | ChordKind::PowerChord => None,
    }
}

/// The ninth chord of a seventh chord's quality. The half-diminished
/// seventh has no ninth chord in the notation, so it stays as it is: `ii9`
/// in major becomes `iiø7` in minor.
const fn ninth_of(seventh: ChordKind) -> ChordKind {
    match seventh {
        ChordKind::MajorSeventh => ChordKind::MajorNinth,
        ChordKind::MinorSeventh => ChordKind::MinorNinth,
        ChordKind::DominantSeventh => ChordKind::DominantNinth,
        other => other,
    }
}

fn degree_index(degree: ScaleDegree) -> usize {
    usize::from(degree.number()) - 1
}

/// The key's own scale: major, or natural minor.
const fn scale_of(mode: Mode) -> [i16; 7] {
    match mode {
        Mode::Major => MAJOR_SCALE_SEMITONES,
        Mode::Minor => NATURAL_MINOR_SCALE_SEMITONES,
    }
}

/// The chord of `size` the scale of `mode` builds on degree `index`.
fn scale_chord(size: ChordSize, index: usize, mode: Mode) -> ChordKind {
    let sevenths: [ChordKind; 7] = match mode {
        Mode::Major => MAJOR_SEVENTHS,
        Mode::Minor => MINOR_SEVENTHS,
    };
    match (size, mode) {
        (ChordSize::Triad, Mode::Major) => MAJOR_TRIADS[index],
        (ChordSize::Triad, Mode::Minor) => MINOR_TRIADS[index],
        (ChordSize::Seventh, _) => sevenths[index],
        (ChordSize::Ninth, _) => ninth_of(sevenths[index]),
    }
}

/// The semitones from the tonic to the step a numeral names, before its
/// flat or sharp. A major key counts in the major scale. A minor key counts
/// as the song's `chord_numeral_standard` says: `major_referential` in the
/// major scale on the tonic (`bIII` is E♭ in C minor), `key_dependent` in
/// the natural minor scale (`III` is E♭), except that a diminished chord on
/// step 7 is the leading-tone chord and takes the raised seventh (`vii°` is
/// B in C minor, as in classical harmony).
#[must_use]
pub fn step_semitones_above_tonic(
    degree: ScaleDegree,
    kind: ChordKind,
    mode: Mode,
    numeral_standard: NumeralStandard,
) -> i16 {
    let index: usize = degree_index(degree);
    match (mode, numeral_standard) {
        (Mode::Major, _) | (Mode::Minor, NumeralStandard::MajorReferential) => {
            MAJOR_SCALE_SEMITONES[index]
        }
        (Mode::Minor, NumeralStandard::KeyDependent) => {
            let leading_tone_chord: bool = degree == ScaleDegree::Seventh
                && matches!(
                    kind,
                    ChordKind::Diminished
                        | ChordKind::DiminishedSeventh
                        | ChordKind::HalfDiminishedSeventh
                );
            if leading_tone_chord {
                LEADING_TONE_SEMITONES
            } else {
                NATURAL_MINOR_SCALE_SEMITONES[index]
            }
        }
    }
}

/// The semitones from the tonic to the chord's root: its step, plus its
/// flat or sharp.
#[must_use]
pub fn root_semitones_above_tonic(
    chord: RomanChord,
    mode: Mode,
    numeral_standard: NumeralStandard,
) -> i16 {
    step_semitones_above_tonic(chord.degree(), chord.kind(), mode, numeral_standard)
        + chord.accidental().semitone_offset()
}

/// The numeral `chord`, written in a key of mode `from`, becomes in a key
/// of mode `to` on the same tonic. The same chord when the modes are the
/// same.
///
/// # Errors
///
/// When the chord's root is more than a flat or a sharp from its degree's
/// step in the new mode, so no numeral on that degree writes it.
pub fn chord_in_mode(
    chord: RomanChord,
    from: Mode,
    to: Mode,
    numeral_standard: NumeralStandard,
) -> Result<RomanChord, ModeChangeError> {
    if from == to {
        return Ok(chord);
    }
    let index: usize = degree_index(chord.degree());
    let root_semitones: i16 = root_semitones_above_tonic(chord, from, numeral_standard);
    if let Some(size) = size_of(chord.kind())
        && root_semitones == scale_of(from)[index]
        && chord.kind() == scale_chord(size, index, from)
    {
        return written(
            chord,
            scale_chord(size, index, to),
            scale_of(to)[index],
            to,
            numeral_standard,
        );
    }
    written(chord, chord.kind(), root_semitones, to, numeral_standard)
}

/// A chord of `kind` on `chord`'s degree with its root `root_semitones`
/// above the tonic, written as a numeral in a key of `mode`.
fn written(
    chord: RomanChord,
    kind: ChordKind,
    root_semitones: i16,
    mode: Mode,
    numeral_standard: NumeralStandard,
) -> Result<RomanChord, ModeChangeError> {
    let step_semitones: i16 =
        step_semitones_above_tonic(chord.degree(), kind, mode, numeral_standard);
    Accidental::from_semitone_offset(root_semitones - step_semitones)
        .map(|accidental: Accidental| RomanChord::new(accidental, chord.degree(), kind))
        .ok_or(ModeChangeError::RootTooFarFromStep { chord, mode })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeChangeError {
    /// The chord's root would need two flats or two sharps on its degree.
    RootTooFarFromStep { chord: RomanChord, mode: Mode },
}

impl fmt::Display for ModeChangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModeChangeError::RootTooFarFromStep { chord, mode } => write!(
                f,
                "{chord} cannot be written in a {} key: its root is two semitones from step {}. \
                 Write the chord on a neighbouring step",
                mode.text(),
                chord.degree().number()
            ),
        }
    }
}

impl std::error::Error for ModeChangeError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn numeral(accidental: Accidental, degree: ScaleDegree, kind: ChordKind) -> RomanChord {
        RomanChord::new(accidental, degree, kind)
    }

    fn natural(degree: ScaleDegree, kind: ChordKind) -> RomanChord {
        numeral(Accidental::Natural, degree, kind)
    }

    fn moved(chord: RomanChord, from: Mode, to: Mode, standard: NumeralStandard) -> String {
        chord_in_mode(chord, from, to, standard)
            .unwrap()
            .to_string()
    }

    /// The table of Song Notation, section 5, from major to minor, written
    /// in each standard.
    #[test]
    fn the_scales_chords_follow_the_table_into_minor() {
        let cases: [(ScaleDegree, ChordKind, &str, &str); 10] = [
            (ScaleDegree::First, ChordKind::Major, "i", "i"),
            (ScaleDegree::Second, ChordKind::Minor, "ii°", "ii°"),
            (ScaleDegree::Third, ChordKind::Minor, "III", "bIII"),
            (ScaleDegree::Fourth, ChordKind::Major, "iv", "iv"),
            (ScaleDegree::Fifth, ChordKind::Major, "v", "v"),
            (ScaleDegree::Sixth, ChordKind::Minor, "VI", "bVI"),
            (ScaleDegree::Seventh, ChordKind::Diminished, "VII", "bVII"),
            (ScaleDegree::First, ChordKind::MajorSeventh, "i7", "i7"),
            (ScaleDegree::Second, ChordKind::MinorSeventh, "iiø7", "iiø7"),
            (ScaleDegree::Fifth, ChordKind::DominantSeventh, "v7", "v7"),
        ];
        for (degree, kind, key_dependent, major_referential) in cases {
            let chord: RomanChord = natural(degree, kind);
            assert_eq!(
                moved(
                    chord,
                    Mode::Major,
                    Mode::Minor,
                    NumeralStandard::KeyDependent
                ),
                key_dependent,
                "{chord}"
            );
            assert_eq!(
                moved(
                    chord,
                    Mode::Major,
                    Mode::Minor,
                    NumeralStandard::MajorReferential
                ),
                major_referential,
                "{chord}"
            );
        }
    }

    #[test]
    fn the_scales_chords_follow_the_table_into_major() {
        let into_major = |chord: RomanChord, standard: NumeralStandard| {
            moved(chord, Mode::Minor, Mode::Major, standard)
        };
        let key_dependent: NumeralStandard = NumeralStandard::KeyDependent;
        let major_referential: NumeralStandard = NumeralStandard::MajorReferential;
        assert_eq!(
            into_major(natural(ScaleDegree::Third, ChordKind::Major), key_dependent),
            "iii"
        );
        assert_eq!(
            into_major(
                numeral(Accidental::Flat, ScaleDegree::Third, ChordKind::Major),
                major_referential
            ),
            "iii"
        );
        assert_eq!(
            into_major(
                natural(ScaleDegree::Seventh, ChordKind::Major),
                key_dependent
            ),
            "vii°"
        );
        assert_eq!(
            into_major(
                natural(ScaleDegree::Second, ChordKind::HalfDiminishedSeventh),
                key_dependent
            ),
            "ii7"
        );
        assert_eq!(
            into_major(
                natural(ScaleDegree::Fifth, ChordKind::MinorSeventh),
                key_dependent
            ),
            "V7"
        );
    }

    #[test]
    fn a_chord_outside_the_scale_keeps_its_kind_and_root() {
        let key_dependent: NumeralStandard = NumeralStandard::KeyDependent;
        // G7 in C minor stays G7 in C major.
        assert_eq!(
            moved(
                natural(ScaleDegree::Fifth, ChordKind::DominantSeventh),
                Mode::Minor,
                Mode::Major,
                key_dependent
            ),
            "V7"
        );
        // B♭ major in C major is B♭ major in C minor.
        let flat_seven: RomanChord =
            numeral(Accidental::Flat, ScaleDegree::Seventh, ChordKind::Major);
        assert_eq!(
            moved(flat_seven, Mode::Major, Mode::Minor, key_dependent),
            "VII"
        );
        assert_eq!(
            moved(
                flat_seven,
                Mode::Major,
                Mode::Minor,
                NumeralStandard::MajorReferential
            ),
            "bVII"
        );
        // The leading-tone chord of C minor (B diminished) is vii° in C major.
        assert_eq!(
            moved(
                natural(ScaleDegree::Seventh, ChordKind::Diminished),
                Mode::Minor,
                Mode::Major,
                key_dependent
            ),
            "vii°"
        );
        // A colour chord keeps its kind and root: C6 stays C6 in C minor;
        // A minor 6 in C major is a raised sixth step in C minor.
        assert_eq!(
            moved(
                natural(ScaleDegree::First, ChordKind::MajorSixth),
                Mode::Major,
                Mode::Minor,
                key_dependent
            ),
            "I6"
        );
        assert_eq!(
            moved(
                natural(ScaleDegree::Sixth, ChordKind::MinorSixth),
                Mode::Major,
                Mode::Minor,
                key_dependent
            ),
            "#vi6"
        );
    }

    #[test]
    fn the_same_mode_changes_nothing() {
        let chord: RomanChord = natural(ScaleDegree::Second, ChordKind::MinorSeventh);
        assert_eq!(
            chord_in_mode(
                chord,
                Mode::Major,
                Mode::Major,
                NumeralStandard::KeyDependent
            ),
            Ok(chord)
        );
    }

    #[test]
    fn a_root_two_semitones_from_its_step_is_refused() {
        // #VI in C major is A♯; in C minor, key dependent, step 6 is A♭.
        let sharp_six: RomanChord =
            numeral(Accidental::Sharp, ScaleDegree::Sixth, ChordKind::Major);
        assert!(
            chord_in_mode(
                sharp_six,
                Mode::Major,
                Mode::Minor,
                NumeralStandard::KeyDependent
            )
            .is_err()
        );
    }

    #[test]
    fn a_leading_tone_chord_counts_from_the_raised_seventh() {
        let leading: RomanChord = natural(ScaleDegree::Seventh, ChordKind::Diminished);
        assert_eq!(
            root_semitones_above_tonic(leading, Mode::Minor, NumeralStandard::KeyDependent),
            11
        );
        let subtonic: RomanChord = natural(ScaleDegree::Seventh, ChordKind::Major);
        assert_eq!(
            root_semitones_above_tonic(subtonic, Mode::Minor, NumeralStandard::KeyDependent),
            10
        );
    }
}
