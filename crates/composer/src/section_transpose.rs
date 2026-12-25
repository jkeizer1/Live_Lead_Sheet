//! A section's own key moved by the editor (K and F, the key dialog): its
//! named notes move with the key, by the same interval, each spelled in the
//! new key; its chord numerals keep their meaning in the new key, and a
//! chord whose clef place jumps an octave away from where it sounded gets an
//! octave shift so it moves by the key's interval too (Song Notation,
//! section 4). A new key of the other mode moves each note to its scale
//! step and each numeral to the new scale's chord, spelled with the song's
//! `chord_numeral_standard` (Song Notation, section 5; Q42). Only the notes
//! and chords change in the text: comments, functions, repeat signs and
//! every other word stay as written. A MIDI note track's notes do not move.

use player::voicing::placed_chord;
use song_text::contents_text::{parse_chord, parse_pitch, parse_voice_contents};
use vocabulary::key::Key;
use vocabulary::mode_change::chord_in_mode;
use vocabulary::numeral_standard::NumeralStandard;
use vocabulary::pitch::Pitch;
use vocabulary::roman_chord::VoicedChord;
use vocabulary::song::{
    Clef, ElementContents, LineRole, Song, Track, TrackKind, TrackNotes, VoiceKind,
};
use vocabulary::transposition::Transposition;

use crate::arrange_editor::key_from_words;
use crate::edits::set_section_key;
use crate::key_signature::{key_text, semitones_between};
use crate::song_source::{SectionSource, SongSource};

const SEMITONES_PER_OCTAVE: i16 = 12;

/// Characters that end a word of a line (Song Notation, sections 3 and 4):
/// spaces, barlines, brackets, the colon and the marks.
const WORD_ENDS: &str = "|[](){}:,>'_^~<";

/// The key move for one section.
struct KeyMove {
    from: Key,
    to: Key,
    semitones: i16,
    transposition: Transposition,
    numeral_standard: NumeralStandard,
}

/// `text` with section `section_name`'s own key set to `new_key`, its
/// written notes moved with it, up or down as `register_keeping_semitones`
/// chooses. Every editor that changes a section's key changes it this way,
/// so the melody and the numerals never part.
///
/// # Errors
///
/// When the song has no such section, the section writes no key of its own
/// (the count-in), or a note or chord cannot be written in the new key.
pub fn set_section_key_moving_notes(
    text: &str,
    source: &SongSource,
    song: &Song,
    section_name: &str,
    new_key: Key,
) -> Result<String, String> {
    // The key the section writes, so a section no entry plays moves too.
    let key: Key = source
        .section(section_name)
        .ok_or_else(|| format!("the song has no section \"{section_name}\""))?
        .key_words
        .as_deref()
        .and_then(key_from_words)
        .ok_or_else(|| format!("section \"{section_name}\" has no key of its own"))?;
    let semitones: i16 = register_keeping_semitones(song, section_name, key, new_key);
    let retuned: String =
        transpose_section_notes(text, source, song, section_name, key, new_key, semitones)?;
    let retuned_source: SongSource = SongSource::read(&retuned);
    set_section_key(&retuned, &retuned_source, section_name, &key_text(new_key))
}

/// The interval a section's notes move by when its key moves from `key` to
/// `new_key`: of the two ways to the new tonic, up or down, the one that
/// leaves the section's notes and chords nearest the middle of their clefs'
/// staves, summed over every note. A key moved again and again, as round
/// the circle of fifths, so keeps the section on its staves, where always
/// the nearer way would move it a fourth down at every fifth up. When both
/// ways are as near, or the section has no notes, the nearer way.
fn register_keeping_semitones(song: &Song, section_name: &str, key: Key, new_key: Key) -> i16 {
    let nearest_semitones: i16 = semitones_between(key, new_key);
    let up_semitones: i16 = nearest_semitones.rem_euclid(SEMITONES_PER_OCTAVE);
    if up_semitones == 0 {
        return 0;
    }
    let down_semitones: i16 = up_semitones - SEMITONES_PER_OCTAVE;
    let Some(section) = song.composed_section(section_name) else {
        return nearest_semitones;
    };
    let standard: NumeralStandard = song.numeral_standard();
    // Each pitch the section writes, and the middle of its staff, both in
    // semitones above C-1.
    let mut placed: Vec<(i16, i16)> = Vec::new();
    for line in section.lines() {
        // A dynamics line holds levels and a cue line cues: no pitches.
        if !matches!(
            line.role(),
            LineRole::VoiceLayer(_) | LineRole::SampleSource(_)
        ) {
            continue;
        }
        let Some(track) = song
            .tracks()
            .iter()
            .find(|track: &&Track| track.name() == line.track_name())
        else {
            continue;
        };
        // A MIDI note track's notes do not move with the key.
        let TrackKind::Voice {
            notes: TrackNotes::Pitched,
            clef,
            ..
        } = track.kind()
        else {
            continue;
        };
        let middle_semitones: i16 = clef.middle_of_staff().semitones_above_c_minus_1();
        for element in line.elements() {
            let pitches: Vec<Pitch> = match element.contents() {
                Some(
                    ElementContents::Notes(notes) | ElementContents::ChordWithNotes { notes, .. },
                ) => notes.clone(),
                Some(ElementContents::Chord(voiced)) => placed_chord(*voiced, key, standard, *clef),
                _ => continue,
            };
            placed.extend(
                pitches
                    .iter()
                    .map(|pitch: &Pitch| (pitch.semitones_above_c_minus_1(), middle_semitones)),
            );
        }
    }
    // Semitones from the middle of the staff, summed over every pitch.
    let distance_semitones = |moved_semitones: i16| -> i64 {
        placed
            .iter()
            .map(|(pitch_semitones, middle_semitones): &(i16, i16)| {
                i64::from((pitch_semitones + moved_semitones - middle_semitones).abs())
            })
            .sum()
    };
    let up_distance_semitones: i64 = distance_semitones(up_semitones);
    let down_distance_semitones: i64 = distance_semitones(down_semitones);
    match up_distance_semitones.cmp(&down_distance_semitones) {
        std::cmp::Ordering::Less => up_semitones,
        std::cmp::Ordering::Greater => down_semitones,
        std::cmp::Ordering::Equal => nearest_semitones,
    }
}

/// `text` with the written notes of section `section_name` moved from
/// `key` to `new_key` by `semitones`, and its chords kept sounding moved by
/// the same interval.
///
/// # Errors
///
/// When the section is not in the text, `new_key` is not `semitones` from
/// `key`, or a note or chord cannot be written in the new key.
pub fn transpose_section_notes(
    text: &str,
    source: &SongSource,
    song: &Song,
    section_name: &str,
    key: Key,
    new_key: Key,
    semitones: i16,
) -> Result<String, String> {
    let section: &SectionSource = source
        .section(section_name)
        .ok_or_else(|| format!("could not find section \"{section_name}\" in the text"))?;
    let change: KeyMove = KeyMove {
        from: key,
        to: new_key,
        semitones,
        transposition: Transposition::by_semitones(key, new_key, semitones)
            .map_err(|error| error.to_string())?,
        numeral_standard: song.numeral_standard(),
    };
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    for line_source in &section.lines {
        let Some(track) = song
            .tracks()
            .iter()
            .find(|track: &&Track| track.name() == line_source.track_name)
        else {
            continue;
        };
        let TrackKind::Voice {
            notes: TrackNotes::Pitched,
            clef,
            voice,
            ..
        } = track.kind()
        else {
            continue;
        };
        // A dynamics line holds levels and a cue line cues: no pitches.
        if line_source.dynamics || line_source.cue_line.is_some() {
            continue;
        }
        for index in line_source.first_index..=line_source.last_index {
            let Some(line) = lines.get(index) else {
                continue;
            };
            // The `line` text line's words before its bars name the line.
            let bars_start: usize = if index == line_source.first_index {
                first_bar(line).unwrap_or(line.len())
            } else {
                0
            };
            let moved: String = change.bars(&line[bars_start..], *clef, *voice)?;
            lines[index] = format!("{}{moved}", &line[..bars_start]);
        }
    }
    Ok(lines.join("\n"))
}

/// The byte of the first `|` outside a quoted name.
fn first_bar(line: &str) -> Option<usize> {
    let mut inside_quotes: bool = false;
    for (position, character) in line.char_indices() {
        match character {
            '"' => inside_quotes = !inside_quotes,
            '|' if !inside_quotes => return Some(position),
            _ => {}
        }
    }
    None
}

impl KeyMove {
    /// A line's bars with every note and chord moved; every other word as
    /// written. A chord with brackets is one word, brackets included.
    fn bars(&self, bars: &str, clef: Clef, voice: VoiceKind) -> Result<String, String> {
        let mut out: String = String::with_capacity(bars.len());
        let characters: Vec<(usize, char)> = bars.char_indices().collect();
        let mut index: usize = 0;
        let mut in_quotes: bool = false;
        let mut word_start: usize = 0;
        while index < characters.len() {
            let (position, character) = characters[index];
            if character == '"' {
                in_quotes = !in_quotes;
            }
            let ends: bool =
                !in_quotes && (character.is_whitespace() || WORD_ENDS.contains(character));
            if !ends {
                index += 1;
                continue;
            }
            let word: &str = &bars[word_start..position];
            // A chord's brackets belong to it: `V7[1stInversion +P8]`.
            if character == '[' && !word.is_empty() && parse_chord(word).is_ok() {
                let close: usize = bars[position..]
                    .find(']')
                    .map_or(bars.len(), |offset: usize| position + offset + 1);
                out.push_str(&self.word(&bars[word_start..close], clef, voice)?);
                while index < characters.len() && characters[index].0 < close {
                    index += 1;
                }
                word_start = close;
                continue;
            }
            out.push_str(&self.word(word, clef, voice)?);
            out.push(character);
            index += 1;
            word_start = position + character.len_utf8();
        }
        out.push_str(&self.word(&bars[word_start..], clef, voice)?);
        Ok(out)
    }

    fn word(&self, word: &str, clef: Clef, voice: VoiceKind) -> Result<String, String> {
        if word.starts_with(|first: char| "ABCDEFG".contains(first))
            && let Ok(pitch) = parse_pitch(word)
        {
            return Ok(self.note(pitch, word)?.to_string());
        }
        let Some(first) = word.chars().next() else {
            return Ok(String::new());
        };
        if !"IiVvb#".contains(first) {
            return Ok(word.to_string());
        }
        let as_written = Transposition::none(self.from);
        let Ok(contents) = parse_voice_contents(
            word,
            voice,
            song_text::contents_text::NoteReading::Pitched {
                transposition: as_written,
                numeral_standard: self.numeral_standard,
            },
        ) else {
            return Ok(word.to_string());
        };
        match contents {
            ElementContents::Chord(voiced) => Ok(self.chord(voiced, clef)?.to_string()),
            ElementContents::ChordWithNotes { chord, notes } => {
                let numeral = chord_in_mode(
                    chord,
                    self.from.mode(),
                    self.to.mode(),
                    self.numeral_standard,
                )
                .map_err(|error| format!("{word} in {}: {error}", self.to))?;
                let moved: Vec<String> = notes
                    .iter()
                    .map(|pitch: &Pitch| self.note(*pitch, word).map(|moved| moved.to_string()))
                    .collect::<Result<Vec<String>, String>>()?;
                Ok(format!("{numeral}[{}]", moved.join(" ")))
            }
            _ => Ok(word.to_string()),
        }
    }

    fn note(&self, pitch: Pitch, word: &str) -> Result<Pitch, String> {
        self.transposition
            .apply(pitch)
            .map_err(|error| format!("{word} in {}: {error}", self.to))
    }

    /// The chord as written in the new key: the same numeral (in the other
    /// mode, the new scale's chord), with an octave shift where the clef's
    /// place in the new key is an octave from where the chord sounded, moved
    /// by the key's interval.
    fn chord(&self, voiced: VoicedChord, clef: Clef) -> Result<VoicedChord, String> {
        let moved: VoicedChord = self
            .transposition
            .chord(voiced, self.numeral_standard)
            .map_err(|error| format!("{voiced} in {}: {error}", self.to))?;
        let lowest = |key: Key| -> Result<i16, String> {
            placed_chord(moved, key, self.numeral_standard, clef)
                .first()
                .map(|pitch: &Pitch| pitch.semitones_above_c_minus_1())
                .ok_or_else(|| format!("{moved} has no notes"))
        };
        // Where it sounded: the new numeral at the old tonic in the new
        // mode (the old key itself when the mode stays). semitones: (where
        // it sounded + the key's move − where the clef puts it now) ÷ 12
        // semitones/octave → octaves to shift.
        let wanted: i16 = lowest(self.transposition.placing_key())? + self.semitones;
        let difference: i16 = wanted - lowest(self.to)?;
        if difference % SEMITONES_PER_OCTAVE != 0 {
            return Ok(moved);
        }
        let octaves: i8 = i8::try_from(difference / SEMITONES_PER_OCTAVE)
            .map_err(|_| format!("{moved} would move too far"))?;
        if octaves == 0 {
            return Ok(moved);
        }
        moved
            .shifted(octaves)
            .map_err(|error| format!("{moved} in {}: {error}", self.to))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_document::read_song;
    use vocabulary::key::Mode;
    use vocabulary::pitch::{Accidental, NoteLetter, NoteName};

    const SONG: &str = include_str!("../../../songs_canonical/composer/section_transpose.song");

    fn major(letter: NoteLetter, accidental: Accidental) -> Key {
        Key::new(NoteName::new(letter, accidental), Mode::Major)
    }

    #[test]
    fn notes_move_with_the_key_and_chords_keep_sounding_moved() {
        let song: Song = read_song("section_transpose.song", SONG).unwrap();
        let source: SongSource = SongSource::read(SONG);
        let text: String = transpose_section_notes(
            SONG,
            &source,
            &song,
            "Verse",
            major(NoteLetter::C, Accidental::Natural),
            major(NoteLetter::B, Accidental::Natural),
            -1,
        )
        .unwrap();
        // The bass moves down a semitone, spelled in B major.
        assert!(
            text.contains("line \"Bass\"  | B1:h F#2:h | C#2:w |"),
            "{text}"
        );
        // I moves from C4 to B3: the clef would put B at B4, so it takes -P8.
        // V (G4) to F#4 needs none; the MIDI note track does not move.
        assert!(
            text.contains("line \"Keys\"  | I[-P8]:h V:h | ii7[1stInversion]:w |"),
            "{text}"
        );
        assert!(
            text.contains("line \"Beat\"  | C4:q> C4:q C4:q C4:q | C4:w |"),
            "{text}"
        );
    }

    #[test]
    fn a_key_of_the_other_mode_moves_each_note_and_chord_to_its_step() {
        let song: Song = read_song("section_transpose.song", SONG).unwrap();
        let source: SongSource = SongSource::read(SONG);
        let a_minor: Key = Key::new(
            NoteName::new(NoteLetter::A, Accidental::Natural),
            Mode::Minor,
        );
        let text: String =
            set_section_key_moving_notes(SONG, &source, &song, "Verse", a_minor).unwrap();
        assert!(text.contains("section \"Verse\"  key A minor"), "{text}");
        // The bass and the chords sit below the middles of their staves, so
        // the notes go up a major sixth to A, not down a minor third: that
        // way leaves them nearer the middles. Each note is on its step of A
        // natural minor.
        assert!(
            text.contains("line \"Bass\"  | A2:h E3:h | B2:w |"),
            "{text}"
        );
        // Each chord is A minor's chord on its degree. i moves from C4 to
        // A4, where the clef puts it. v moves from G4 to E5: the clef would
        // put E at E4, so it takes +P8; so does iiø7.
        assert!(
            text.contains("line \"Keys\"  | i:h v[+P8]:h | iiø7[1stInversion +P8]:w |"),
            "{text}"
        );
        assert!(
            text.contains("line \"Beat\"  | C4:q> C4:q C4:q C4:q | C4:w |"),
            "{text}"
        );
        // The section reads back in its new key.
        read_song("section_transpose.song", &text).unwrap();
    }
}
