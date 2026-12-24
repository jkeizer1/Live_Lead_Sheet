//! The words a line element can carry after its colon, and the words of
//! a key: chord names (`ii7`, `bVII7`) with what their brackets say
//! (`V7[1stInversion drop2 +P8]`), note names (`C2`, `F#2`, `Bb1`), notes in
//! brackets (`[D3 F3 A3]`) and cue names (`"Start SQ-1"`) (Song Notation,
//! sections 2 and 4).

use vocabulary::key::{Key, Mode};
use vocabulary::mode_change::chord_in_mode;
use vocabulary::numeral_standard::NumeralStandard;
use vocabulary::pitch::{Accidental, NoteLetter, NoteName, Pitch};
use vocabulary::roman_chord::{
    ChordKind, Inversion, InversionError, OpenVoicing, RomanChord, ScaleDegree, VoicedChord,
};
use vocabulary::song::{ElementContents, VoiceKind};
use vocabulary::transposition::Transposition;

/// How a line's notes are read, from its track's `notes` (Song Notation,
/// section 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteReading {
    /// `notes midi_note`: note names, never transposed.
    MidiNotes,
    /// `notes pitched`: note names and chord numerals, moved by
    /// `transposition` as the entry plays the section. In the other mode a
    /// chord numeral becomes the new scale's chord, written as the song's
    /// `numeral_standard` counts.
    Pitched {
        transposition: Transposition,
        numeral_standard: NumeralStandard,
    },
}

/// A chord numeral as the line's entry plays it: the same numeral, or in
/// the other mode the new scale's chord (Song Notation, section 5; Q42).
fn played_chord(voiced: VoicedChord, reading: NoteReading) -> Result<VoicedChord, String> {
    match reading {
        NoteReading::MidiNotes => Ok(voiced),
        NoteReading::Pitched {
            transposition,
            numeral_standard,
        } => transposition
            .chord(voiced, numeral_standard)
            .map_err(|error| format!("{voiced} in this entry's key: {error}")),
    }
}

/// A chord numeral written with its own notes (`ii7[D4 F4 A4 C5]`), named as
/// the entry plays it; its notes move as every note does.
fn played_numeral(chord: RomanChord, reading: NoteReading) -> Result<RomanChord, String> {
    match reading {
        NoteReading::MidiNotes => Ok(chord),
        NoteReading::Pitched {
            transposition,
            numeral_standard,
        } => chord_in_mode(
            chord,
            transposition.own_key().mode(),
            transposition.entry_key().mode(),
            numeral_standard,
        )
        .map_err(|error| format!("{chord} in this entry's key: {error}")),
    }
}

/// A note as the line's track reads it: its name, moved as the entry plays
/// the section when the track's notes are pitched.
fn parse_note(text: &str, reading: NoteReading) -> Result<Pitch, String> {
    let written: Pitch = parse_pitch(text)?;
    match reading {
        NoteReading::MidiNotes => Ok(written),
        NoteReading::Pitched { transposition, .. } => {
            let played: Pitch = transposition
                .apply(written)
                .map_err(|error| format!("{text} in this entry's key: {error}"))?;
            played
                .note_number()
                .map_err(|error| format!("{text} in this entry's key is {played}: {error}"))?;
            Ok(played)
        }
    }
}

/// `C2`, `F#2`, `Bb1` → a pitch, checked to be a note a MIDI device has.
///
/// # Errors
///
/// A message saying what is wrong and how to write it.
pub fn parse_pitch(text: &str) -> Result<Pitch, String> {
    let wrong = || {
        format!(
            "\"{text}\" is not a note. Write a letter A to G, then # or b if needed, then \
             the octave, e.g. C2, F#2 or Bb1"
        )
    };
    let mut characters = text.chars();
    let letter: NoteLetter = characters
        .next()
        .and_then(NoteLetter::from_letter)
        .ok_or_else(wrong)?;
    let rest: &str = characters.as_str();
    let (accidental, octave_text): (Accidental, &str) = if let Some(after) = rest.strip_prefix('#')
    {
        (Accidental::Sharp, after)
    } else if let Some(after) = rest.strip_prefix('b') {
        (Accidental::Flat, after)
    } else {
        (Accidental::Natural, rest)
    };
    let octave: i8 = octave_text.parse::<i8>().map_err(|_| wrong())?;
    let pitch: Pitch = Pitch::new(NoteName::new(letter, accidental), octave);
    pitch
        .note_number()
        .map_err(|error| format!("{pitch}: {error}"))?;
    Ok(pitch)
}

/// `[D3 F3 A3]` → pitches, as the track reads notes.
///
/// # Errors
///
/// When the brackets are wrong, empty, or a note is not a note.
pub fn parse_notes(text: &str, reading: NoteReading) -> Result<Vec<Pitch>, String> {
    let example: &str = "[D3 F3 A3 C4]";
    let inner: &str = text
        .strip_prefix('[')
        .and_then(|rest: &str| rest.strip_suffix(']'))
        .ok_or_else(|| format!("\"{text}\" is not a list of notes. Write e.g. {example}"))?;
    let pitches: Vec<Pitch> = inner
        .split_whitespace()
        .map(|note: &str| parse_note(note, reading))
        .collect::<Result<Vec<Pitch>, String>>()?;
    if pitches.is_empty() {
        return Err(format!("no notes between [ and ]. Write e.g. {example}"));
    }
    Ok(pitches)
}

/// `1stInversion` → 1, `2ndInversion` → 2, `3rdInversion` → 3,
/// `4thInversion` → 4. `None` when the word is not an inversion.
fn inversion_number(word: &str) -> Option<Result<u8, String>> {
    let digits: &str = word.strip_suffix("Inversion")?;
    let number_text: &str = digits
        .strip_suffix("st")
        .or_else(|| digits.strip_suffix("nd"))
        .or_else(|| digits.strip_suffix("rd"))
        .or_else(|| digits.strip_suffix("th"))?;
    Some(number_text.parse::<u8>().map_err(|_| {
        format!(
            "\"{word}\" is not an inversion. Write e.g. [1stInversion], [2ndInversion], \
             [3rdInversion]"
        )
    }))
}

/// What a chord's brackets say about it, when every word is an inversion,
/// an open voicing or an octave shift, in that order (Song Notation,
/// section 4): `1stInversion drop2 +P8`. `None` when the brackets hold
/// something else, such as notes.
fn chord_words(chord: RomanChord, inner: &str) -> Option<Result<VoicedChord, String>> {
    let words: Vec<&str> = inner.split_whitespace().collect();
    let is_chord_word = |word: &&str| {
        inversion_number(word).is_some()
            || OpenVoicing::from_word(word).is_some()
            || matches!(*word, "+P8" | "-P8")
    };
    if words.is_empty() || !words.iter().all(is_chord_word) {
        return None;
    }
    Some(voiced_chord(chord, &words))
}

/// The chord with its bracket words, each kind at most once and in the
/// order inversion, voicing, shift.
fn voiced_chord(chord: RomanChord, words: &[&str]) -> Result<VoicedChord, String> {
    let order_message = || {
        format!(
            "{chord}[{}]: write an inversion, an open voicing and an octave shift at most once \
             each, in that order, e.g. {chord}[1stInversion drop2 +P8]",
            words.join(" ")
        )
    };
    let mut inversion: Option<Inversion> = None;
    let mut open: Option<OpenVoicing> = None;
    let mut shift: Option<i8> = None;
    for word in words {
        if let Some(number) = inversion_number(word) {
            if inversion.is_some() || open.is_some() || shift.is_some() {
                return Err(order_message());
            }
            inversion = Some(
                Inversion::new(number?, chord.kind())
                    .map_err(|error: InversionError| format!("{chord}: {error}"))?,
            );
        } else if let Some(voicing) = OpenVoicing::from_word(word) {
            if open.is_some() || shift.is_some() {
                return Err(order_message());
            }
            open = Some(voicing);
        } else {
            if shift.is_some() {
                return Err(order_message());
            }
            shift = Some(if *word == "+P8" { 1 } else { -1 });
        }
    }
    VoicedChord::new(chord, inversion, open, shift.unwrap_or(0))
        .map_err(|error| format!("{chord}: {error}"))
}

/// `ii7`, `bVII7`, `viidim`, `iim7b5` → a chord.
///
/// # Errors
///
/// A message naming the chord and suggesting what to write.
pub fn parse_chord(text: &str) -> Result<RomanChord, String> {
    let not_a_chord = || {
        format!(
            "\"{text}\" is not a chord. Write a Roman numeral, with b or # before it if \
             needed, and what follows, e.g. I, ii7, V7, bVII, vii° or IV7b9"
        )
    };
    let (accidental, after_accidental): (Accidental, &str) =
        if let Some(rest) = text.strip_prefix('b') {
            (Accidental::Flat, rest)
        } else if let Some(rest) = text.strip_prefix('#') {
            (Accidental::Sharp, rest)
        } else {
            (Accidental::Natural, text)
        };
    let numeral_length: usize = after_accidental
        .find(|character: char| !"IiVv".contains(character))
        .unwrap_or(after_accidental.len());
    let (numeral, suffix): (&str, &str) = after_accidental.split_at(numeral_length);
    let degree: ScaleDegree = degree_of(&numeral.to_uppercase()).ok_or_else(not_a_chord)?;
    let is_lower: bool = numeral.chars().all(char::is_lowercase);
    let kind: ChordKind = chord_kind_of(is_lower, suffix).ok_or_else(|| {
        if is_lower {
            format!(
                "\"{text}\" is not a chord. After a lower case numeral write nothing, 6, 7, 9, \
                 M7 or maj7, ° or dim, °7 or dim7, ø7 or m7b5"
            )
        } else {
            format!(
                "\"{text}\" is not a chord. After an upper case numeral write nothing, 5, 6, 7, \
                 9, 13, M7 or maj7, M9 or maj9, add9, sus2, sus4, 7sus4, 7b9, 7#9, + or +7 \
                 (7#5)"
            )
        }
    })?;
    Ok(RomanChord::new(accidental, degree, kind))
}

fn degree_of(numeral: &str) -> Option<ScaleDegree> {
    match numeral {
        "I" => Some(ScaleDegree::First),
        "II" => Some(ScaleDegree::Second),
        "III" => Some(ScaleDegree::Third),
        "IV" => Some(ScaleDegree::Fourth),
        "V" => Some(ScaleDegree::Fifth),
        "VI" => Some(ScaleDegree::Sixth),
        "VII" => Some(ScaleDegree::Seventh),
        _ => None,
    }
}

/// Lower case numerals are minor-type chords, upper case major-type; the
/// ASCII spellings are accepted for `°` and `ø` (Song Notation, section 2).
fn chord_kind_of(is_lower: bool, suffix: &str) -> Option<ChordKind> {
    if is_lower {
        match suffix {
            "" => Some(ChordKind::Minor),
            "7" => Some(ChordKind::MinorSeventh),
            "°" | "dim" => Some(ChordKind::Diminished),
            "°7" | "dim7" => Some(ChordKind::DiminishedSeventh),
            "ø7" | "ø" | "m7b5" => Some(ChordKind::HalfDiminishedSeventh),
            "6" => Some(ChordKind::MinorSixth),
            "9" => Some(ChordKind::MinorNinth),
            "M7" | "maj7" => Some(ChordKind::MinorMajorSeventh),
            _ => None,
        }
    } else {
        match suffix {
            "" => Some(ChordKind::Major),
            "7" => Some(ChordKind::DominantSeventh),
            "M7" | "maj7" => Some(ChordKind::MajorSeventh),
            "+" => Some(ChordKind::Augmented),
            "7b9" => Some(ChordKind::DominantSeventhFlatNinth),
            "sus2" => Some(ChordKind::SuspendedSecond),
            "sus4" => Some(ChordKind::SuspendedFourth),
            "6" => Some(ChordKind::MajorSixth),
            "9" => Some(ChordKind::DominantNinth),
            "M9" | "maj9" => Some(ChordKind::MajorNinth),
            "add9" => Some(ChordKind::AddedNinth),
            "7sus4" => Some(ChordKind::DominantSeventhSuspendedFourth),
            "7#9" => Some(ChordKind::DominantSeventhSharpNinth),
            "+7" | "7#5" | "aug7" => Some(ChordKind::AugmentedSeventh),
            "5" => Some(ChordKind::PowerChord),
            "13" => Some(ChordKind::DominantThirteenth),
            _ => None,
        }
    }
}

/// `C`, `F#`, `Bb` → a note name.
///
/// # Errors
///
/// When the text is not a letter with an optional # or b.
pub fn parse_note_name(text: &str) -> Result<NoteName, String> {
    let wrong = || {
        format!(
            "\"{text}\" is not a key note. Write a letter A to G, then # or b if needed, e.g. C, F# or Bb"
        )
    };
    let mut characters = text.chars();
    let letter: NoteLetter = characters
        .next()
        .and_then(NoteLetter::from_letter)
        .ok_or_else(wrong)?;
    let accidental: Accidental = match characters.as_str() {
        "" => Accidental::Natural,
        "#" => Accidental::Sharp,
        "b" => Accidental::Flat,
        _ => return Err(wrong()),
    };
    Ok(NoteName::new(letter, accidental))
}

/// `C major` or `C minor` → a key.
///
/// # Errors
///
/// When the note or the mode is not understood.
pub fn parse_key(tonic_text: &str, mode_text: &str) -> Result<Key, String> {
    let tonic: NoteName = parse_note_name(tonic_text)?;
    match mode_text {
        "major" => Ok(Key::new(tonic, Mode::Major)),
        "minor" => Ok(Key::new(tonic, Mode::Minor)),
        other => Err(format!(
            "\"{other}\" is not a mode V1 plays. Write key C major or key C minor; a mode such \
             as dorian is an annotation, not part of the key"
        )),
    }
}

/// Whether `text` is written as an interval (`P5`, `m3`, `-P4`), as notes
/// were before they were named; `A4` is a note.
fn is_interval(text: &str) -> bool {
    let unsigned: &str = text.strip_prefix('-').unwrap_or(text);
    let mut characters = unsigned.chars();
    let quality: bool = characters.next().is_some_and(|first: char| {
        "PMmd".contains(first) || (first == 'A' && text.starts_with('-'))
    });
    let number: &str = characters.as_str();
    quality && !number.is_empty() && number.chars().all(|digit: char| digit.is_ascii_digit())
}

/// What follows a colon on a voice track, read for the kind of voice.
///
/// # Errors
///
/// When the text is not a chord, note or notes, or does not suit the voice.
pub fn parse_voice_contents(
    text: &str,
    voice: VoiceKind,
    reading: NoteReading,
) -> Result<ElementContents, String> {
    if text.starts_with('"') {
        return Err(String::from(
            "a quoted name is a cue; cues belong on a cue line, e.g. line \"Keys\" cue_line | \
             \"start\":w |",
        ));
    }
    if text.starts_with('[') {
        return Ok(ElementContents::Notes(parse_notes(text, reading)?));
    }
    // A note name starts with its letter; a chord numeral with I, V, i, v,
    // b or #.
    if text.starts_with(|character: char| "ABCDEFG".contains(character)) {
        return Ok(ElementContents::Notes(vec![parse_note(text, reading)?]));
    }
    if is_interval(text) {
        return Err(format!(
            "\"{text}\" is an interval. Notes are named now: write the note itself, e.g. G4"
        ));
    }
    if let Some(bracket) = text.find('[') {
        if voice == VoiceKind::Mono {
            return Err(String::from(
                "a mono voice plays one note at a time; write a single note such as C2",
            ));
        }
        let chord: RomanChord = parse_chord(&text[..bracket])?;
        let inner: &str = text[bracket..]
            .strip_prefix('[')
            .and_then(|rest: &str| rest.strip_suffix(']'))
            .ok_or_else(|| format!("\"{text}\": close the brackets, e.g. ii7[1stInversion]"))?;
        if let Some(voiced) = chord_words(chord, inner) {
            return Ok(ElementContents::Chord(played_chord(voiced?, reading)?));
        }
        return Ok(ElementContents::ChordWithNotes {
            chord: played_numeral(chord, reading)?,
            notes: parse_notes(&text[bracket..], reading)?,
        });
    }
    Ok(ElementContents::Chord(played_chord(
        VoicedChord::plain(parse_chord(text)?),
        reading,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitches_are_read_with_accidentals_and_octaves() {
        assert_eq!(parse_pitch("C2").unwrap().to_string(), "C2");
        assert_eq!(parse_pitch("F#2").unwrap().to_string(), "F#2");
        assert_eq!(parse_pitch("Bb1").unwrap().to_string(), "Bb1");
        assert!(parse_pitch("H2").unwrap_err().contains("not a note"));
        assert!(parse_pitch("C").unwrap_err().contains("not a note"));
    }

    #[test]
    fn chords_are_read_by_case_and_suffix() {
        let ii7: RomanChord = parse_chord("ii7").unwrap();
        assert_eq!(ii7.kind(), ChordKind::MinorSeventh);
        assert_eq!(ii7.to_string(), "ii7");
        assert_eq!(
            parse_chord("V7").unwrap().kind(),
            ChordKind::DominantSeventh
        );
        assert_eq!(parse_chord("bVII7").unwrap().to_string(), "bVII7");
        assert_eq!(parse_chord("viidim").unwrap().kind(), ChordKind::Diminished);
        assert_eq!(
            parse_chord("iim7b5").unwrap().kind(),
            ChordKind::HalfDiminishedSeventh
        );
        assert_eq!(parse_chord("I").unwrap().kind(), ChordKind::Major);
        let kind_of = |text: &str| parse_chord(text).unwrap().kind();
        assert_eq!(kind_of("Isus2"), ChordKind::SuspendedSecond);
        assert_eq!(kind_of("Vsus4"), ChordKind::SuspendedFourth);
        assert_eq!(kind_of("IV6"), ChordKind::MajorSixth);
        assert_eq!(kind_of("vi6"), ChordKind::MinorSixth);
        assert_eq!(kind_of("V9"), ChordKind::DominantNinth);
        assert_eq!(kind_of("IM9"), ChordKind::MajorNinth);
        assert_eq!(kind_of("Imaj9"), ChordKind::MajorNinth);
        assert_eq!(kind_of("ii9"), ChordKind::MinorNinth);
        assert_eq!(kind_of("Iadd9"), ChordKind::AddedNinth);
        assert_eq!(kind_of("V7sus4"), ChordKind::DominantSeventhSuspendedFourth);
        assert_eq!(kind_of("V7#9"), ChordKind::DominantSeventhSharpNinth);
        assert_eq!(kind_of("V+7"), ChordKind::AugmentedSeventh);
        assert_eq!(kind_of("V7#5"), ChordKind::AugmentedSeventh);
        assert_eq!(kind_of("iM7"), ChordKind::MinorMajorSeventh);
        assert_eq!(kind_of("I5"), ChordKind::PowerChord);
        assert_eq!(kind_of("V13"), ChordKind::DominantThirteenth);
        // A suspended chord has no third, so it has no lower case form.
        assert!(parse_chord("vsus4").is_err());
        assert!(parse_chord("IV9b").unwrap_err().contains("not a chord"));
        assert!(parse_chord("ii+").unwrap_err().contains("lower case"));
    }

    fn c_major() -> Key {
        Key::new(
            NoteName::new(NoteLetter::C, Accidental::Natural),
            Mode::Major,
        )
    }

    /// A pitched line in a C major section, played in `entry_key`.
    fn pitched_in(entry_key: Key) -> NoteReading {
        NoteReading::Pitched {
            transposition: Transposition::between(c_major(), entry_key),
            numeral_standard: NumeralStandard::KeyDependent,
        }
    }

    fn as_composed() -> NoteReading {
        pitched_in(c_major())
    }

    fn notes_of(contents: ElementContents) -> Vec<String> {
        match contents {
            ElementContents::Notes(notes) | ElementContents::ChordWithNotes { notes, .. } => {
                notes.iter().map(ToString::to_string).collect()
            }
            other => panic!("not notes: {other:?}"),
        }
    }

    fn chord_of(contents: ElementContents) -> VoicedChord {
        match contents {
            ElementContents::Chord(voiced) => voiced,
            other => panic!("not a chord: {other:?}"),
        }
    }

    #[test]
    fn contents_follow_the_kind_of_voice() {
        assert_eq!(
            chord_of(parse_voice_contents("ii7", VoiceKind::Poly, as_composed()).unwrap())
                .to_string(),
            "ii7"
        );
        assert_eq!(
            notes_of(parse_voice_contents("[D3 F3 A3]", VoiceKind::Poly, as_composed()).unwrap()),
            ["D3", "F3", "A3"]
        );
        assert_eq!(
            notes_of(
                parse_voice_contents("ii7[F3 A3 C4]", VoiceKind::Poly, as_composed()).unwrap()
            ),
            ["F3", "A3", "C4"]
        );
        assert_eq!(
            notes_of(parse_voice_contents("C2", VoiceKind::Mono, NoteReading::MidiNotes).unwrap()),
            ["C2"]
        );
        assert!(parse_voice_contents("ii7[F3]", VoiceKind::Mono, as_composed()).is_err());
    }

    #[test]
    fn a_pitched_note_moves_with_the_entry_and_a_midi_note_does_not() {
        let e_flat: Key = Key::new(NoteName::new(NoteLetter::E, Accidental::Flat), Mode::Major);
        assert_eq!(
            notes_of(parse_voice_contents("C#2", VoiceKind::Mono, pitched_in(e_flat)).unwrap()),
            ["E2"]
        );
        assert_eq!(
            notes_of(parse_voice_contents("C2", VoiceKind::Mono, NoteReading::MidiNotes).unwrap()),
            ["C2"]
        );
    }

    #[test]
    fn a_chords_brackets_give_inversion_voicing_and_shift_in_order() {
        let voiced =
            |text: &str| parse_voice_contents(text, VoiceKind::Poly, as_composed()).map(chord_of);
        let full: VoicedChord = voiced("ii7[1stInversion drop2 +P8]").unwrap();
        assert_eq!(full.inversion().map(Inversion::number), Some(1));
        assert_eq!(full.open(), Some(OpenVoicing::Drop2));
        assert_eq!(full.octave_shift_octaves(), 1);
        assert_eq!(full.to_string(), "ii7[1stInversion drop2 +P8]");
        assert_eq!(voiced("vi[-P8]").unwrap().octave_shift_octaves(), -1);
        assert_eq!(voiced("I[open]").unwrap().open(), Some(OpenVoicing::Open));
        assert!(
            voiced("ii7[+P8 drop2]")
                .unwrap_err()
                .contains("in that order")
        );
        assert!(voiced("I[drop3]").unwrap_err().contains("four notes"));
        assert!(
            voiced("I[4thInversion]")
                .unwrap_err()
                .contains("highest is 2")
        );
    }

    #[test]
    fn keys_need_a_note_and_major_or_minor() {
        assert_eq!(parse_key("C", "major").unwrap().to_string(), "C major");
        assert_eq!(parse_key("Bb", "major").unwrap().to_string(), "Bb major");
        assert!(
            parse_key("C", "dorian")
                .unwrap_err()
                .contains("not a mode V1 plays")
        );
        assert_eq!(parse_key("C", "minor").unwrap().to_string(), "C minor");
        assert!(
            parse_key("X", "major")
                .unwrap_err()
                .contains("not a key note")
        );
    }
}
