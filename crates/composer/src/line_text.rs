//! Writing a track's line back as song notation (Song Notation, section 4):
//! what each element plays, a colon and its length, then its marks and tie,
//! every element in full. A chord played again is written `/`, as slash
//! notation does: `| I:q /:q /:q /:q |`. The editor builds a line's
//! elements, writes them here, and reads the whole song back.

use std::fmt;

use note_spelling::note_value::{BaseValue, NoteValue};
use vocabulary::pitch::Pitch;
use vocabulary::rhythm_pattern::{AccentLevel, ElementMarks};
use vocabulary::song::ElementContents;
use vocabulary::transposition::Transposition;

/// Bars written on each text line, so a long line stays readable.
pub const BARS_PER_TEXT_LINE: usize = 4;

/// What one element of a written line plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WrittenSound {
    Rest,
    /// Contents written before the colon: `I`, `C2`, `[C3 E3]`, `"Cue"`.
    Plays(ElementContents),
    /// Nothing before the colon: takes what it plays from the track's
    /// sample source (`:q`).
    FromSource,
}

/// How a line writes its notes back (Song Notation, section 4): every
/// note by its name, a pitched line's in the key the section is composed
/// in. The song holds a pitched line's notes as the selected entry plays
/// them, so the entry's transposition is undone as they are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteSpelling {
    /// A `notes midi_note` track, or notes as they are: written as held.
    NoteNames,
    /// A pitched line: written in the section's own key.
    Transposed { transposition: Transposition },
}

/// One element of a line, as the editor builds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenElement {
    pub sound: WrittenSound,
    pub length_ticks: u64,
    pub marks: ElementMarks,
    pub tied_to_next: bool,
    /// `+8va` is 1, `-8va` −1, none 0 (Song Notation, section 4).
    pub octave_shift_octaves: i8,
}

/// One bar of a line.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WrittenBar {
    pub elements: Vec<WrittenElement>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineTextError {
    /// A length that is neither a plain or dotted value nor part of a
    /// triplet, such as one of five notes fitted into a quarter.
    LengthNotWritable {
        bar_number: usize,
        length_ticks: u64,
    },
    /// A tie inside a triplet, which the editor does not write yet.
    TieInsideTriplet { bar_number: usize },
    /// An octave annotation other than +8va, -8va or none.
    OctaveShiftNotWritable { bar_number: usize, octaves: i8 },
    /// A note that the section's own key cannot write without a double
    /// sharp or double flat.
    NoteNotWritable { pitch: Pitch },
}

impl fmt::Display for LineTextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LineTextError::LengthNotWritable {
                bar_number,
                length_ticks,
            } => write!(
                f,
                "bar {bar_number} has a length of {length_ticks} ticks that the editor cannot \
                 write yet (only plain and dotted values and triplets). Edit the text for this line"
            ),
            LineTextError::TieInsideTriplet { bar_number } => write!(
                f,
                "bar {bar_number} has a tie inside a triplet, which the editor cannot write yet. \
                 Edit the text for this line"
            ),
            LineTextError::OctaveShiftNotWritable {
                bar_number,
                octaves,
            } => write!(
                f,
                "bar {bar_number} is {octaves} octaves from the clef's; only +8va and -8va can be \
                 written"
            ),
            LineTextError::NoteNotWritable { pitch } => write!(
                f,
                "{pitch} needs a double sharp or double flat in the section's own key. Respell \
                 the note in the text for this line"
            ),
        }
    }
}

impl std::error::Error for LineTextError {}

/// `q`, `h.`, `sx`: a note value as the song notation writes it.
#[must_use]
pub fn value_text(value: NoteValue) -> String {
    let letter: &str = match value.base() {
        BaseValue::Whole => "w",
        BaseValue::Half => "h",
        BaseValue::Quarter => "q",
        BaseValue::Eighth => "e",
        BaseValue::Sixteenth => "sx",
        BaseValue::ThirtySecond => "tx",
    };
    format!("{letter}{}", ".".repeat(usize::from(value.dots())))
}

/// `>`, `>>`, `<`, `<<`, `'`, `_` and `~`, in the order the notation fixes.
#[must_use]
pub fn marks_text(marks: ElementMarks, tied_to_next: bool) -> String {
    let mut text: String = String::new();
    text.push_str(match marks.accent() {
        AccentLevel::Normal => "",
        AccentLevel::Accent => ">",
        AccentLevel::Marcato => ">>",
        AccentLevel::Softer => "<",
        AccentLevel::StillSofter => "<<",
    });
    if marks.staccato() {
        text.push('\'');
    }
    if marks.legato() {
        text.push('_');
    }
    if tied_to_next {
        text.push('~');
    }
    text
}

/// A note as the line writes it: its name, in the section's own key on a
/// pitched line.
fn note_text(pitch: Pitch, spelling: NoteSpelling) -> Result<String, LineTextError> {
    match spelling {
        NoteSpelling::NoteNames => Ok(pitch.to_string()),
        NoteSpelling::Transposed { transposition } => transposition
            .undo(pitch)
            .map(|written: Pitch| written.to_string())
            .map_err(|_| LineTextError::NoteNotWritable { pitch }),
    }
}

/// What an element's contents are as the song writes them before the colon.
///
/// # Errors
///
/// When a note cannot be written in the section's own key.
pub fn contents_text(
    contents: &ElementContents,
    spelling: NoteSpelling,
) -> Result<String, LineTextError> {
    let notes_text = |notes: &[Pitch]| -> Result<String, LineTextError> {
        let names: Vec<String> = notes
            .iter()
            .map(|pitch: &Pitch| note_text(*pitch, spelling))
            .collect::<Result<Vec<String>, LineTextError>>()?;
        Ok(format!("[{}]", names.join(" ")))
    };
    Ok(match contents {
        ElementContents::Chord(voiced) => voiced.to_string(),
        ElementContents::Notes(notes) => match notes.as_slice() {
            [single] => note_text(*single, spelling)?,
            many => notes_text(many)?,
        },
        ElementContents::ChordWithNotes { chord, notes } => {
            format!("{chord}{}", notes_text(notes)?)
        }
        ElementContents::Dynamic(mark) => mark.to_string(),
        ElementContents::Cue(placed) => placed.written().to_string(),
    })
}

/// What one element leaves for the next, as the line is written.
struct Carry {
    /// What the last sounding element played, so `/` can repeat a chord.
    last_sound: Option<WrittenSound>,
    octave_shift_octaves: i8,
}

/// One bar's text, without the barlines: `C2:h r:q G2`.
fn bar_text(
    bar_number: usize,
    bar: &WrittenBar,
    carry: &mut Carry,
    spelling: NoteSpelling,
) -> Result<String, LineTextError> {
    let mut words: Vec<String> = Vec::new();
    let mut index: usize = 0;
    while index < bar.elements.len() {
        let element: &WrittenElement = &bar.elements[index];
        if element.octave_shift_octaves != carry.octave_shift_octaves {
            words.push(
                match element.octave_shift_octaves {
                    1 => "+8va",
                    0 => "loco",
                    -1 => "-8va",
                    octaves => {
                        return Err(LineTextError::OctaveShiftNotWritable {
                            bar_number,
                            octaves,
                        });
                    }
                }
                .to_string(),
            );
            carry.octave_shift_octaves = element.octave_shift_octaves;
            // `/` repeats what the element before did, octave included, so
            // it is not used across a change of octave.
            carry.last_sound = None;
        }
        if NoteValue::from_ticks(element.length_ticks).is_some() {
            words.push(single_text(element, carry, spelling)?);
            index += 1;
        } else {
            let (word, used): (String, usize) =
                triplet_text(bar_number, &bar.elements[index..], spelling)?;
            words.push(word);
            index += used;
            // `/` after a group would mean the group, not a chord.
            carry.last_sound = None;
        }
    }
    Ok(words.join(" "))
}

/// One bar's text written on its own, for an edit that writes a whole bar
/// in place: `octave_in_force_octaves` is the octave in force at its start,
/// and `/` repeats only a chord of this bar, so the bar reads the same
/// whatever comes before it.
///
/// # Errors
///
/// When a length, tie or octave annotation cannot be written.
pub fn bar_text_in_place(
    bar_number: usize,
    bar: &WrittenBar,
    octave_in_force_octaves: i8,
    spelling: NoteSpelling,
) -> Result<String, LineTextError> {
    let mut carry: Carry = Carry {
        last_sound: None,
        octave_shift_octaves: octave_in_force_octaves,
    };
    bar_text(bar_number, bar, &mut carry, spelling)
}

/// Whether `contents` is a chord, which `/` may repeat (Song Notation,
/// section 4); a note is written again.
fn is_chord(contents: &ElementContents) -> bool {
    matches!(
        contents,
        ElementContents::Chord(_) | ElementContents::ChordWithNotes { .. }
    )
}

/// An element with a plain or dotted value, written in full: what it plays,
/// a colon and its length, then its marks and tie.
fn single_text(
    element: &WrittenElement,
    carry: &mut Carry,
    spelling: NoteSpelling,
) -> Result<String, LineTextError> {
    let length: String =
        NoteValue::from_ticks(element.length_ticks).map_or_else(String::new, value_text);
    let marks: String = marks_text(element.marks, element.tied_to_next);
    Ok(match &element.sound {
        WrittenSound::Rest => format!("r:{length}{marks}"),
        WrittenSound::FromSource => {
            carry.last_sound = None;
            format!("?:{length}{marks}")
        }
        WrittenSound::Plays(contents) => {
            let repeated_chord: bool =
                is_chord(contents) && carry.last_sound.as_ref() == Some(&element.sound);
            carry.last_sound = Some(element.sound.clone());
            if repeated_chord {
                format!("/:{length}{marks}")
            } else {
                format!("{}:{length}{marks}", contents_text(contents, spelling)?)
            }
        }
    })
}

/// A triplet: the elements from the start of `elements` whose lengths are
/// two thirds of a written value, closed as soon as they fill a plain
/// value together. Returns the text and how many elements it used.
///
/// # Errors
///
/// When a length is no triplet note, a triplet note is tied, or the notes
/// run out before they fill a plain value.
pub(crate) fn triplet_text(
    bar_number: usize,
    elements: &[WrittenElement],
    spelling: NoteSpelling,
) -> Result<(String, usize), LineTextError> {
    let mut played_ticks: u64 = 0;
    let mut parts: Vec<String> = Vec::new();
    let mut uncoupled: bool = false;
    for (index, element) in elements.iter().enumerate() {
        // A triplet note plays 2/3 of its written value: written = played × 3/2.
        let written: Option<NoteValue> = if (element.length_ticks * 3).is_multiple_of(2) {
            NoteValue::from_ticks(element.length_ticks * 3 / 2)
        } else {
            None
        };
        let Some(written) = written else {
            return Err(LineTextError::LengthNotWritable {
                bar_number,
                length_ticks: element.length_ticks,
            });
        };
        if element.tied_to_next {
            return Err(LineTextError::TieInsideTriplet { bar_number });
        }
        let length: String = value_text(written);
        let marks: String = marks_text(element.marks, false);
        parts.push(match &element.sound {
            WrittenSound::Rest => format!("r:{length}{marks}"),
            WrittenSound::FromSource => {
                uncoupled = true;
                format!("{length}{marks}")
            }
            WrittenSound::Plays(contents) => {
                format!("{}:{length}{marks}", contents_text(contents, spelling)?)
            }
        });
        played_ticks += element.length_ticks;
        if NoteValue::from_ticks(played_ticks).is_some() {
            let opening: &str = if uncoupled { "?:trp(" } else { "trp(" };
            return Ok((format!("{opening}{})", parts.join(" ")), index + 1));
        }
    }
    Err(LineTextError::LengthNotWritable {
        bar_number,
        length_ticks: played_ticks,
    })
}

/// The text lines of a line: `header` (`line "Keys"`, with its voice
/// layer or `sample_source`) and the bars, four to a text line, the later
/// text lines indented under the first bar.
///
/// # Errors
///
/// When a length, tie or octave annotation cannot be written.
pub fn line_text(
    indent: &str,
    header: &str,
    bars: &[WrittenBar],
    spelling: NoteSpelling,
) -> Result<Vec<String>, LineTextError> {
    let mut carry: Carry = Carry {
        last_sound: None,
        octave_shift_octaves: 0,
    };
    let mut bar_texts: Vec<BarText> = Vec::with_capacity(bars.len());
    for (index, bar) in bars.iter().enumerate() {
        bar_texts.push(BarText {
            text: bar_text(index + 1, bar, &mut carry, spelling)?,
            signs: BarRepeatSigns::NONE,
        });
    }
    Ok(join_bars(indent, header, &bar_texts))
}

/// How a repeat group's opening sign is written (Song Notation, "Repeat
/// signs inside a section").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatOpening {
    /// `|%`: no number, the bars play twice.
    Unnumbered,
    /// `|%3`: the total number of times the bars play.
    Plays(u32),
}

/// The repeat signs at the edges of a written bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarRepeatSigns {
    /// A group opens at the bar's start.
    pub opens: Option<RepeatOpening>,
    /// A group closes at the bar's end (`%|`).
    pub closes: bool,
}

impl BarRepeatSigns {
    pub const NONE: BarRepeatSigns = BarRepeatSigns {
        opens: None,
        closes: false,
    };
}

/// One written bar's text and the repeat signs at its edges.
struct BarText {
    text: String,
    signs: BarRepeatSigns,
}

/// The text lines of a sample source: what each chord or note is, with no
/// lengths, the chords of a bar sharing it evenly (`| I | IV IV V |`), and
/// each bar's repeat signs.
///
/// # Errors
///
/// When `signs` does not give one entry for each bar, which would be a bug.
pub fn source_text(
    indent: &str,
    header: &str,
    bars: &[Vec<String>],
    signs: &[BarRepeatSigns],
) -> Result<Vec<String>, String> {
    if signs.len() != bars.len() {
        return Err(format!(
            "internal error: {} bars of a sample source and repeat signs for {}",
            bars.len(),
            signs.len()
        ));
    }
    let bar_texts: Vec<BarText> = bars
        .iter()
        .zip(signs)
        .map(|(bar, signs): (&Vec<String>, &BarRepeatSigns)| BarText {
            text: bar.join(" "),
            signs: *signs,
        })
        .collect();
    Ok(join_bars(indent, header, &bar_texts))
}

/// The bars as text lines, `BARS_PER_TEXT_LINE` to a line. The reader takes
/// a repeat group within one text line, so a line only breaks outside one.
/// The signs touch their barline (`|%2 I:w | V:w %|`), as the reader needs.
fn join_bars(indent: &str, header: &str, bar_texts: &[BarText]) -> Vec<String> {
    let mut text_lines: Vec<String> = Vec::new();
    let continuation_indent: String = format!("{indent}{}", " ".repeat(header.chars().count() + 2));
    let mut bars: String = String::new();
    let mut bars_in_text_line: usize = 0;
    let mut inside_group: bool = false;
    let finish = |bars: &mut String, text_lines: &mut Vec<String>| {
        bars.push('|');
        if text_lines.is_empty() {
            text_lines.push(format!("{indent}{header}  {bars}"));
        } else {
            text_lines.push(format!("{continuation_indent}{bars}"));
        }
        bars.clear();
    };
    for bar in bar_texts {
        bars.push('|');
        if let Some(opening) = bar.signs.opens {
            bars.push('%');
            if let RepeatOpening::Plays(plays) = opening {
                bars.push_str(&plays.to_string());
            }
            inside_group = true;
        }
        bars.push(' ');
        bars.push_str(&bar.text);
        bars.push(' ');
        if bar.signs.closes {
            bars.push('%');
            inside_group = false;
        }
        bars_in_text_line += 1;
        if bars_in_text_line >= BARS_PER_TEXT_LINE && !inside_group {
            finish(&mut bars, &mut text_lines);
            bars_in_text_line = 0;
        }
    }
    if !bars.is_empty() {
        finish(&mut bars, &mut text_lines);
    }
    if text_lines.is_empty() {
        text_lines.push(format!("{indent}{header}"));
    }
    text_lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use song_text::contents_text::{parse_chord, parse_pitch};

    const QUARTER_TICKS: u64 = vocabulary::ticks::TICKS_PER_QUARTER_NOTE;

    fn plays(contents: &str, length_ticks: u64) -> WrittenElement {
        let contents: ElementContents = match parse_pitch(contents) {
            Ok(pitch) => ElementContents::Notes(vec![pitch]),
            Err(_) => ElementContents::Chord(vocabulary::roman_chord::VoicedChord::plain(
                parse_chord(contents).unwrap(),
            )),
        };
        WrittenElement {
            sound: WrittenSound::Plays(contents),
            length_ticks,
            marks: ElementMarks::NONE,
            tied_to_next: false,
            octave_shift_octaves: 0,
        }
    }

    #[test]
    fn every_element_is_written_in_full_and_only_a_chord_repeats_with_the_slash() {
        let mut accented: WrittenElement = plays("C4", QUARTER_TICKS);
        accented.marks = ElementMarks::new(AccentLevel::Accent, false, false);
        let notes: WrittenBar = WrittenBar {
            elements: vec![
                accented,
                plays("C4", QUARTER_TICKS),
                plays("C4", QUARTER_TICKS),
                plays("C4", QUARTER_TICKS),
            ],
        };
        let lines: Vec<String> =
            line_text("  ", "line \"Beat\"", &[notes], NoteSpelling::NoteNames).unwrap();
        assert_eq!(lines, vec!["  line \"Beat\"  | C4:q> C4:q C4:q C4:q |"]);
        let chords: WrittenBar = WrittenBar {
            elements: vec![
                plays("I", QUARTER_TICKS),
                plays("I", QUARTER_TICKS),
                plays("V", QUARTER_TICKS * 2),
            ],
        };
        let lines: Vec<String> =
            line_text("", "line \"Keys\"", &[chords], NoteSpelling::NoteNames).unwrap();
        assert_eq!(lines, vec!["line \"Keys\"  | I:q /:q V:h |"]);
    }

    #[test]
    fn triplets_are_grouped() {
        let third_ticks: u64 = QUARTER_TICKS * 2 / 3;
        let bar: WrittenBar = WrittenBar {
            elements: vec![
                plays("I", third_ticks),
                plays("I", third_ticks),
                plays("V", third_ticks),
                plays("V", QUARTER_TICKS * 2),
            ],
        };
        // Three triplet quarters fill a half note; a plain half follows.
        let lines: Vec<String> =
            line_text("", "line \"Keys\"", &[bar], NoteSpelling::NoteNames).unwrap();
        assert_eq!(lines, vec!["line \"Keys\"  | trp(I:q I:q V:q) V:h |"]);
    }
}
