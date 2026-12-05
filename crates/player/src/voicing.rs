//! Which notes a chord numeral sounds (EFS-5.5; Song Notation, section 4):
//! close position unless an open voicing is written, the inversion's note
//! lowest (the root in root position), that note placed by the clef at the
//! lowest place its letter has at or above the clef's floor, moved an
//! octave when `+P8` or `-P8` is written, and then moved with the line's
//! notes as the entry transposes the section. Each note is spelled with the
//! letter its place in the chord calls for: in C major `ii7` is D F A C, and
//! in E♭ major `V7` is B♭ D F A♭, never A♯.
//!
//! This is score logic, so it is the player's and not the notation's: the
//! text says `ii7` and a key, and this says which notes sound. The staff
//! draws what this gives, so what is shown is what is sent.

use std::fmt;

use vocabulary::interval::IntervalError;
use vocabulary::key::{Key, Mode};
use vocabulary::numeral_standard::NumeralStandard;
use vocabulary::pitch::{Accidental, NoteLetter, NoteName, Pitch};
use vocabulary::roman_chord::{ChordKind, OpenVoicing, RomanChord, ScaleDegree, VoicedChord};
use vocabulary::song::{ChordPlace, Clef};

const SEMITONES_PER_OCTAVE: i16 = 12;
const LETTERS_PER_OCTAVE: usize = 7;

/// The octave of the tonic the close voicing is first spelled from. The
/// clef then places the chord, so any octave gives the same result.
const SPELLING_OCTAVE: i8 = 4;

const LETTERS: [NoteLetter; LETTERS_PER_OCTAVE] = [
    NoteLetter::C,
    NoteLetter::D,
    NoteLetter::E,
    NoteLetter::F,
    NoteLetter::G,
    NoteLetter::A,
    NoteLetter::B,
];

/// The chord's notes as the entry plays them, lowest first: placed by the
/// clef in the key the section is composed in, then transposed with the
/// line's notes.
///
/// # Errors
///
/// When a minor key gives no numeral standard, or a note cannot be written
/// after the transposition.
pub fn sounding_chord(
    voiced: VoicedChord,
    place: ChordPlace,
    numeral_standard: Option<NumeralStandard>,
) -> Result<Vec<Pitch>, VoicingError> {
    placed_chord(voiced, place.own_key, numeral_standard, place.clef)?
        .into_iter()
        .map(|pitch: Pitch| {
            place
                .transposition
                .apply(pitch)
                .map_err(|error: IntervalError| VoicingError::NotWritten {
                    chord: voiced.chord(),
                    error,
                })
        })
        .collect()
}

/// The chord's notes in `key`, lowest first, where `clef` places them: the
/// lowest note at the lowest place its letter has at or above the clef's
/// floor, the others above it, the whole moved by the chord's octave shift.
///
/// # Errors
///
/// When a minor key gives no numeral standard.
pub fn placed_chord(
    voiced: VoicedChord,
    key: Key,
    numeral_standard: Option<NumeralStandard>,
    clef: Clef,
) -> Result<Vec<Pitch>, VoicingError> {
    let close: Vec<Pitch> = close_pitches(voiced.chord(), key, numeral_standard)?;
    let lowest_tone: usize = voiced
        .inversion()
        .map_or(0, |inversion| usize::from(inversion.number()));
    let mut notes: Vec<Pitch> = match voiced.open() {
        None => rotated(&close, lowest_tone),
        Some(open) => opened(&close, lowest_tone, open),
    };
    notes.sort_by_key(|pitch: &Pitch| pitch.semitones_above_c_minus_1());
    let Some(lowest) = notes.first().copied() else {
        return Ok(notes);
    };
    let move_octaves: i8 =
        clef.placed(lowest.name()).octave() - lowest.octave() + voiced.octave_shift_octaves();
    Ok(notes
        .iter()
        .map(|pitch: &Pitch| Pitch::new(pitch.name(), pitch.octave() + move_octaves))
        .collect())
}

/// `close` with its first `count` notes moved up an octave, after the
/// others: the close voicing with note `count` lowest. `[C E G]` rotated by
/// 1 is `[E G C]`.
fn rotated(close: &[Pitch], count: usize) -> Vec<Pitch> {
    let (below, rest): (&[Pitch], &[Pitch]) = close.split_at(count.min(close.len()));
    let mut notes: Vec<Pitch> = rest.to_vec();
    notes.extend(
        below
            .iter()
            .map(|pitch: &Pitch| Pitch::new(pitch.name(), pitch.octave() + 1)),
    );
    notes
}

/// The open voicing with chord tone `lowest_tone` lowest: from the close
/// voicing in which that tone stands where the lowest of the dropped notes
/// stands, the dropped notes go down an octave. Each dropped note goes below
/// every note that stays, since a close voicing spans less than an octave,
/// so the lowest dropped note becomes the lowest note.
fn opened(close: &[Pitch], lowest_tone: usize, open: OpenVoicing) -> Vec<Pitch> {
    let count: usize = close.len();
    let dropped: Vec<usize> = open
        .dropped_from_top()
        .iter()
        .filter_map(|from_top: &usize| count.checked_sub(*from_top))
        .collect();
    let lowest_dropped: usize = dropped.iter().copied().min().unwrap_or(0);
    // The rotation that puts `lowest_tone` at `lowest_dropped`.
    let rotation: usize = (lowest_tone + count - lowest_dropped) % count.max(1);
    let mut notes: Vec<Pitch> = rotated(close, rotation);
    for index in dropped {
        if let Some(note) = notes.get_mut(index) {
            *note = Pitch::new(note.name(), note.octave() - 1);
        }
    }
    notes
}

/// The chord in close position, root position, lowest first, spelled from
/// the key's tonic in `SPELLING_OCTAVE`.
fn close_pitches(
    chord: RomanChord,
    key: Key,
    numeral_standard: Option<NumeralStandard>,
) -> Result<Vec<Pitch>, VoicingError> {
    let tonic: Pitch = Pitch::new(key.tonic(), SPELLING_OCTAVE);
    let step_semitones: i16 = step_semitones_above_tonic(chord, key.mode(), numeral_standard)?;
    // Semitones above C−1, as MIDI counts them: the tonic's, plus the
    // step's, plus the numeral's flat or sharp.
    let root: i16 =
        tonic.semitones_above_c_minus_1() + step_semitones + chord.accidental().semitone_offset();
    let tonic_index: usize = letter_index(key.tonic().letter());
    let root_index: usize = tonic_index + usize::from(chord.degree().number()) - 1;
    let prefers_flats: bool = key_prefers_flats(key);
    Ok(semitones_above_root(chord.kind())
        .iter()
        .zip(letter_steps(chord.kind()))
        .map(|(above_root, step): (&i16, &usize)| {
            let note: i16 = root + above_root;
            let letter: NoteLetter = LETTERS[(root_index + step) % LETTERS_PER_OCTAVE];
            spelled_as(note, letter).unwrap_or_else(|| by_pitch_class(note, prefers_flats))
        })
        .collect())
}

/// The semitones from the tonic to the step a numeral names, before its
/// flat or sharp. A major key counts in the major scale. A minor key counts
/// as the song's `chord_numeral_standard` says: `major_referential` in the
/// major scale on the tonic (`bIII` is E♭ in C minor), `key_dependent` in
/// the natural minor scale (`III` is E♭), except that a diminished chord on
/// step 7 is the leading-tone chord and takes the raised 7th (`vii°` is B in
/// C minor, as in classical harmony).
fn step_semitones_above_tonic(
    chord: RomanChord,
    mode: Mode,
    numeral_standard: Option<NumeralStandard>,
) -> Result<i16, VoicingError> {
    if mode == Mode::Major {
        return Ok(major_semitones_above_tonic(chord.degree()));
    }
    match numeral_standard {
        None => Err(VoicingError::MinorKeyNeedsNumeralStandard { chord }),
        Some(NumeralStandard::MajorReferential) => Ok(major_semitones_above_tonic(chord.degree())),
        Some(NumeralStandard::KeyDependent) => {
            let leading_tone_chord: bool = chord.degree() == ScaleDegree::Seventh
                && matches!(
                    chord.kind(),
                    ChordKind::Diminished
                        | ChordKind::DiminishedSeventh
                        | ChordKind::HalfDiminishedSeventh
                );
            if leading_tone_chord {
                return Ok(major_semitones_above_tonic(chord.degree()));
            }
            Ok(natural_minor_semitones_above_tonic(chord.degree()))
        }
    }
}

/// The natural minor scale: I 0, II 2, III 3, IV 5, V 7, VI 8, VII 10
/// semitones above the tonic.
fn natural_minor_semitones_above_tonic(degree: ScaleDegree) -> i16 {
    match degree {
        ScaleDegree::First => 0,
        ScaleDegree::Second => 2,
        ScaleDegree::Third => 3,
        ScaleDegree::Fourth => 5,
        ScaleDegree::Fifth => 7,
        ScaleDegree::Sixth => 8,
        ScaleDegree::Seventh => 10,
    }
}

/// The major scale: I 0, II 2, III 4, IV 5, V 7, VI 9, VII 11 semitones
/// above the tonic.
fn major_semitones_above_tonic(degree: ScaleDegree) -> i16 {
    match degree {
        ScaleDegree::First => 0,
        ScaleDegree::Second => 2,
        ScaleDegree::Third => 4,
        ScaleDegree::Fourth => 5,
        ScaleDegree::Fifth => 7,
        ScaleDegree::Sixth => 9,
        ScaleDegree::Seventh => 11,
    }
}

/// Semitones above the root, in close position.
fn semitones_above_root(kind: ChordKind) -> &'static [i16] {
    match kind {
        ChordKind::Major => &[0, 4, 7],
        ChordKind::Minor => &[0, 3, 7],
        ChordKind::Diminished => &[0, 3, 6],
        ChordKind::Augmented => &[0, 4, 8],
        ChordKind::DominantSeventh => &[0, 4, 7, 10],
        ChordKind::MajorSeventh => &[0, 4, 7, 11],
        ChordKind::MinorSeventh => &[0, 3, 7, 10],
        ChordKind::DiminishedSeventh => &[0, 3, 6, 9],
        ChordKind::HalfDiminishedSeventh => &[0, 3, 6, 10],
        ChordKind::DominantSeventhFlatNinth => &[0, 4, 7, 10, 13],
        ChordKind::SuspendedSecond => &[0, 2, 7],
        ChordKind::SuspendedFourth => &[0, 5, 7],
        ChordKind::MajorSixth => &[0, 4, 7, 9],
        ChordKind::MinorSixth => &[0, 3, 7, 9],
        ChordKind::DominantNinth => &[0, 4, 7, 10, 14],
        ChordKind::MajorNinth => &[0, 4, 7, 11, 14],
        ChordKind::MinorNinth => &[0, 3, 7, 10, 14],
        ChordKind::AddedNinth => &[0, 4, 7, 14],
        ChordKind::DominantSeventhSuspendedFourth => &[0, 5, 7, 10],
        ChordKind::DominantSeventhSharpNinth => &[0, 4, 7, 10, 15],
        ChordKind::AugmentedSeventh => &[0, 4, 8, 10],
        ChordKind::MinorMajorSeventh => &[0, 3, 7, 11],
        ChordKind::PowerChord => &[0, 7],
        ChordKind::DominantThirteenth => &[0, 4, 10, 14, 21],
    }
}

/// Letters above the root for each note of the close voicing, in its
/// order: third 2, fifth 4, seventh 6, sixth 5; the second (or ninth, an
/// octave up) is 1 letter above, the fourth 3, the thirteenth 5 letters above.
fn letter_steps(kind: ChordKind) -> &'static [usize] {
    match kind {
        ChordKind::Major | ChordKind::Minor | ChordKind::Diminished | ChordKind::Augmented => {
            &[0, 2, 4]
        }
        ChordKind::DominantSeventh
        | ChordKind::MajorSeventh
        | ChordKind::MinorSeventh
        | ChordKind::DiminishedSeventh
        | ChordKind::HalfDiminishedSeventh
        | ChordKind::AugmentedSeventh
        | ChordKind::MinorMajorSeventh => &[0, 2, 4, 6],
        ChordKind::DominantSeventhFlatNinth
        | ChordKind::DominantNinth
        | ChordKind::MajorNinth
        | ChordKind::MinorNinth
        | ChordKind::DominantSeventhSharpNinth => &[0, 2, 4, 6, 1],
        ChordKind::SuspendedSecond => &[0, 1, 4],
        ChordKind::SuspendedFourth => &[0, 3, 4],
        ChordKind::MajorSixth | ChordKind::MinorSixth => &[0, 2, 4, 5],
        ChordKind::AddedNinth => &[0, 2, 4, 1],
        ChordKind::DominantSeventhSuspendedFourth => &[0, 3, 4, 6],
        ChordKind::PowerChord => &[0, 4],
        ChordKind::DominantThirteenth => &[0, 2, 6, 1, 5],
    }
}

fn letter_index(letter: NoteLetter) -> usize {
    match letter {
        NoteLetter::C => 0,
        NoteLetter::D => 1,
        NoteLetter::E => 2,
        NoteLetter::F => 3,
        NoteLetter::G => 4,
        NoteLetter::A => 5,
        NoteLetter::B => 6,
    }
}

/// `note` (semitones above C−1) written with `letter`, when one sharp, one
/// flat or none does it. The octave is the one that makes the written pitch
/// sound as `note`.
fn spelled_as(note: i16, letter: NoteLetter) -> Option<Pitch> {
    let pitch_class: i16 = note.rem_euclid(SEMITONES_PER_OCTAVE);
    // Semitones from the plain letter to the note, folded to −6 … +5.
    let difference: i16 =
        (pitch_class - letter.semitones_above_c() + 6).rem_euclid(SEMITONES_PER_OCTAVE) - 6;
    let accidental: Accidental = match difference {
        -1 => Accidental::Flat,
        0 => Accidental::Natural,
        1 => Accidental::Sharp,
        _ => return None,
    };
    pitch_sounding_as(note, NoteName::new(letter, accidental))
}

/// A chord note that would need a double sharp or flat with its own letter
/// (V1 has neither), spelled by its sound: flats in a flat key, else sharps.
fn by_pitch_class(note: i16, prefers_flats: bool) -> Pitch {
    const SHARP_NAMES: [(NoteLetter, Accidental); 12] = [
        (NoteLetter::C, Accidental::Natural),
        (NoteLetter::C, Accidental::Sharp),
        (NoteLetter::D, Accidental::Natural),
        (NoteLetter::D, Accidental::Sharp),
        (NoteLetter::E, Accidental::Natural),
        (NoteLetter::F, Accidental::Natural),
        (NoteLetter::F, Accidental::Sharp),
        (NoteLetter::G, Accidental::Natural),
        (NoteLetter::G, Accidental::Sharp),
        (NoteLetter::A, Accidental::Natural),
        (NoteLetter::A, Accidental::Sharp),
        (NoteLetter::B, Accidental::Natural),
    ];
    const FLAT_NAMES: [(NoteLetter, Accidental); 12] = [
        (NoteLetter::C, Accidental::Natural),
        (NoteLetter::D, Accidental::Flat),
        (NoteLetter::D, Accidental::Natural),
        (NoteLetter::E, Accidental::Flat),
        (NoteLetter::E, Accidental::Natural),
        (NoteLetter::F, Accidental::Natural),
        (NoteLetter::G, Accidental::Flat),
        (NoteLetter::G, Accidental::Natural),
        (NoteLetter::A, Accidental::Flat),
        (NoteLetter::A, Accidental::Natural),
        (NoteLetter::B, Accidental::Flat),
        (NoteLetter::B, Accidental::Natural),
    ];
    // 0 … 11 by rem_euclid, so the conversion cannot fail and the
    // fallback is never taken.
    let pitch_class: usize = usize::try_from(note.rem_euclid(SEMITONES_PER_OCTAVE)).unwrap_or(0);
    let (letter, accidental): (NoteLetter, Accidental) = if prefers_flats {
        FLAT_NAMES[pitch_class]
    } else {
        SHARP_NAMES[pitch_class]
    };
    // These names never cross an octave line (no C flat or B sharp), so the
    // octave is the note's own: 60 semitones above C−1 is C4. A chord
    // spelled from octave 4 lies well inside an i8; the fallback is never
    // taken.
    let octave: i8 = i8::try_from(note.div_euclid(SEMITONES_PER_OCTAVE) - 1).unwrap_or(i8::MAX);
    Pitch::new(NoteName::new(letter, accidental), octave)
}

/// The written pitch `name` in the octave that sounds as `note` semitones
/// above C−1: note = 12 × (octave + 1) + letter + accidental.
fn pitch_sounding_as(note: i16, name: NoteName) -> Option<Pitch> {
    let above_octave_c: i16 =
        name.letter().semitones_above_c() + name.accidental().semitone_offset();
    let octave: i16 = (note - above_octave_c).div_euclid(SEMITONES_PER_OCTAVE) - 1;
    i8::try_from(octave)
        .ok()
        .map(|octave: i8| Pitch::new(name, octave))
}

/// Flat keys spell a chord note that needs a double sharp or flat by its
/// sound with flats, the others with sharps. A major key is flat when its
/// tonic is written with a flat, and F major. A minor key takes its relative
/// major's signature (C minor has the three flats of E-flat major), so it is
/// flat when its tonic is written with a flat, and C, D, F and G minor.
fn key_prefers_flats(key: Key) -> bool {
    let natural_tonic: bool = key.tonic().accidental() == Accidental::Natural;
    let flat_natural_tonic: bool = match key.mode() {
        Mode::Major => key.tonic().letter() == NoteLetter::F,
        Mode::Minor => matches!(
            key.tonic().letter(),
            NoteLetter::C | NoteLetter::D | NoteLetter::F | NoteLetter::G
        ),
    };
    key.tonic().accidental() == Accidental::Flat || (natural_tonic && flat_natural_tonic)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoicingError {
    MinorKeyNeedsNumeralStandard {
        chord: RomanChord,
    },
    /// A note of the chord that the transposition cannot write.
    NotWritten {
        chord: RomanChord,
        error: IntervalError,
    },
}

impl fmt::Display for VoicingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VoicingError::MinorKeyNeedsNumeralStandard { chord } => write!(
                f,
                "the chord {chord} is in a minor key and the song does not say how its numerals \
                 are counted. Add chord_numeral_standard key_dependent or \
                 chord_numeral_standard major_referential on the line after song"
            ),
            VoicingError::NotWritten { chord, error } => {
                write!(f, "the chord {chord} cannot be played in this key: {error}")
            }
        }
    }
}

impl std::error::Error for VoicingError {}

#[cfg(test)]
mod tests {
    use super::*;
    use vocabulary::roman_chord::Inversion;
    use vocabulary::transposition::Transposition;

    fn major(letter: NoteLetter, accidental: Accidental) -> Key {
        Key::new(NoteName::new(letter, accidental), Mode::Major)
    }

    fn minor(letter: NoteLetter, accidental: Accidental) -> Key {
        Key::new(NoteName::new(letter, accidental), Mode::Minor)
    }

    fn c_major() -> Key {
        major(NoteLetter::C, Accidental::Natural)
    }

    fn chord(accidental: Accidental, degree: ScaleDegree, kind: ChordKind) -> RomanChord {
        RomanChord::new(accidental, degree, kind)
    }

    fn natural(degree: ScaleDegree, kind: ChordKind) -> RomanChord {
        chord(Accidental::Natural, degree, kind)
    }

    fn names(pitches: &[Pitch]) -> Vec<String> {
        pitches.iter().map(ToString::to_string).collect()
    }

    /// `voiced` in `key` on `clef`, as written pitches.
    fn placed(voiced: VoicedChord, key: Key, clef: Clef) -> Vec<String> {
        names(&placed_chord(voiced, key, Some(NumeralStandard::KeyDependent), clef).unwrap())
    }

    fn plain(degree: ScaleDegree, kind: ChordKind) -> VoicedChord {
        VoicedChord::plain(natural(degree, kind))
    }

    #[test]
    fn the_clef_places_the_root_from_its_floor() {
        // Treble from C4: I on C4, V on G4, vi on A4; IV in G major on C4.
        let treble = |degree, kind| placed(plain(degree, kind), c_major(), Clef::Treble);
        assert_eq!(
            treble(ScaleDegree::First, ChordKind::Major),
            ["C4", "E4", "G4"]
        );
        assert_eq!(
            treble(ScaleDegree::Fifth, ChordKind::Major),
            ["G4", "B4", "D5"]
        );
        assert_eq!(
            treble(ScaleDegree::Sixth, ChordKind::Minor),
            ["A4", "C5", "E5"]
        );
        assert_eq!(
            placed(
                plain(ScaleDegree::Fourth, ChordKind::Major),
                major(NoteLetter::G, Accidental::Natural),
                Clef::Treble
            ),
            ["C4", "E4", "G4"]
        );
        // Bass from C2: vi on A2.
        assert_eq!(
            placed(
                plain(ScaleDegree::Sixth, ChordKind::Minor),
                c_major(),
                Clef::Bass
            ),
            ["A2", "C3", "E3"]
        );
    }

    #[test]
    fn an_inversion_puts_its_note_at_the_floor() {
        let first: Inversion = Inversion::new(1, ChordKind::Major).unwrap();
        let v_first: VoicedChord = VoicedChord::new(
            natural(ScaleDegree::Fifth, ChordKind::Major),
            Some(first),
            None,
            0,
        )
        .unwrap();
        assert_eq!(placed(v_first, c_major(), Clef::Treble), ["B4", "D5", "G5"]);
        let third: Inversion = Inversion::new(3, ChordKind::MinorSeventh).unwrap();
        let ii7_third: VoicedChord = VoicedChord::new(
            natural(ScaleDegree::Second, ChordKind::MinorSeventh),
            Some(third),
            None,
            0,
        )
        .unwrap();
        assert_eq!(
            placed(ii7_third, c_major(), Clef::Treble),
            ["C4", "D4", "F4", "A4"]
        );
    }

    #[test]
    fn the_open_voicings_of_song_notation_section_4() {
        let imaj7: RomanChord = natural(ScaleDegree::First, ChordKind::MajorSeventh);
        let open = |inversion: Option<u8>, open: OpenVoicing| {
            let inversion: Option<Inversion> =
                inversion.map(|number| Inversion::new(number, imaj7.kind()).unwrap());
            placed(
                VoicedChord::new(imaj7, inversion, Some(open), 0).unwrap(),
                c_major(),
                Clef::Treble,
            )
        };
        assert_eq!(open(None, OpenVoicing::Drop2), ["C4", "G4", "B4", "E5"]);
        assert_eq!(open(None, OpenVoicing::Drop3), ["C4", "B4", "E5", "G5"]);
        assert_eq!(open(None, OpenVoicing::Drop2And4), ["C4", "G4", "E5", "B5"]);
        assert_eq!(open(Some(1), OpenVoicing::Drop2), ["E4", "B4", "C5", "G5"]);
        let i_open: VoicedChord = VoicedChord::new(
            natural(ScaleDegree::First, ChordKind::Major),
            None,
            Some(OpenVoicing::Open),
            0,
        )
        .unwrap();
        assert_eq!(placed(i_open, c_major(), Clef::Treble), ["C4", "G4", "E5"]);
    }

    #[test]
    fn a_shift_moves_the_whole_chord_an_octave() {
        let vi_up: VoicedChord = plain(ScaleDegree::Sixth, ChordKind::Minor)
            .shifted(1)
            .unwrap();
        assert_eq!(placed(vi_up, c_major(), Clef::Treble), ["A5", "C6", "E6"]);
        assert!(vi_up.shifted(1).is_err());
    }

    #[test]
    fn the_chord_moves_with_the_transposition() {
        // Composed in C major, played in B major: a semitone down.
        let place: ChordPlace = ChordPlace {
            clef: Clef::Treble,
            own_key: c_major(),
            transposition: Transposition::between(
                c_major(),
                major(NoteLetter::B, Accidental::Natural),
            ),
        };
        let pitches: Vec<Pitch> =
            sounding_chord(plain(ScaleDegree::First, ChordKind::Major), place, None).unwrap();
        assert_eq!(names(&pitches), ["B3", "D#4", "F#4"]);
    }

    #[test]
    fn chords_are_spelled_with_their_letters() {
        let in_c = |kind| placed(plain(ScaleDegree::First, kind), c_major(), Clef::Treble);
        assert_eq!(in_c(ChordKind::SuspendedFourth), ["C4", "F4", "G4"]);
        assert_eq!(in_c(ChordKind::MinorSixth), ["C4", "Eb4", "G4", "A4"]);
        assert_eq!(
            in_c(ChordKind::DominantNinth),
            ["C4", "E4", "G4", "Bb4", "D5"]
        );
        assert_eq!(
            in_c(ChordKind::DominantSeventhSharpNinth),
            ["C4", "E4", "G4", "Bb4", "D#5"]
        );
        assert_eq!(
            in_c(ChordKind::AugmentedSeventh),
            ["C4", "E4", "G#4", "Bb4"]
        );
        assert_eq!(
            in_c(ChordKind::DominantThirteenth),
            ["C4", "E4", "Bb4", "D5", "A5"]
        );
        assert_eq!(
            placed(
                plain(ScaleDegree::Fifth, ChordKind::DominantSeventh),
                major(NoteLetter::E, Accidental::Flat),
                Clef::Treble
            ),
            ["Bb4", "D5", "F5", "Ab5"]
        );
        assert_eq!(
            placed(
                VoicedChord::plain(chord(
                    Accidental::Flat,
                    ScaleDegree::Seventh,
                    ChordKind::Major
                )),
                c_major(),
                Clef::Bass
            ),
            ["Bb2", "D3", "F3"]
        );
    }

    #[test]
    fn minor_keys_count_as_the_numeral_standard_says() {
        let c_minor: Key = minor(NoteLetter::C, Accidental::Natural);
        assert_eq!(
            placed(
                plain(ScaleDegree::Third, ChordKind::Major),
                c_minor,
                Clef::Treble
            ),
            ["Eb4", "G4", "Bb4"]
        );
        // The leading-tone chord takes the raised seventh.
        assert_eq!(
            placed(
                plain(ScaleDegree::Seventh, ChordKind::Diminished),
                minor(NoteLetter::A, Accidental::Natural),
                Clef::Treble
            ),
            ["G#4", "B4", "D5"]
        );
        assert!(matches!(
            placed_chord(
                plain(ScaleDegree::Third, ChordKind::Major),
                c_minor,
                None,
                Clef::Treble
            ),
            Err(VoicingError::MinorKeyNeedsNumeralStandard { .. })
        ));
    }

    #[test]
    fn a_minor_key_is_flat_or_sharp_by_its_relative_major() {
        let flat = |letter, accidental| key_prefers_flats(minor(letter, accidental));
        assert!(flat(NoteLetter::C, Accidental::Natural));
        assert!(flat(NoteLetter::G, Accidental::Natural));
        assert!(flat(NoteLetter::B, Accidental::Flat));
        assert!(!flat(NoteLetter::A, Accidental::Natural));
        assert!(!flat(NoteLetter::F, Accidental::Sharp));
    }
}
