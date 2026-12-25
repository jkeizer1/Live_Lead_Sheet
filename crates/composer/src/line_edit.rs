//! Editing one line note by note (EFS-5.15). The editor changes a work copy of the line, element by element,
//! and writes back only the elements that changed: the functions, repeat
//! signs, tempo marks and comments around them stay as composed. The song
//! file's reader (`song_text::line_places`) says where each element is
//! written; what is written is then read back and compared with the work
//! copy, so a change that would also move another note is refused, never
//! kept.

use std::ops::Range;

use note_spelling::note_value::NoteValue;
use song_text::line_places::{BarPlace, ElementPlace, LinePlaces, line_places};
use song_text::rhythm_bar::ElementForm;
use song_text::song_line::BarsText;
use song_text::text_line::without_comment;
use vocabulary::bar_meters::BarMeters;
use vocabulary::song::{Line, LineRole};
use vocabulary::time_signature::TimeSignature;

use crate::bar_fill::rests_in_bar;
use crate::line_bars::written_bars_of_line;
use crate::line_text::{
    BarRepeatSigns, NoteSpelling, RepeatOpening, WrittenBar, WrittenElement, WrittenSound,
    contents_text, marks_text, value_text,
};
use crate::song_source::{LineSource, SongSource};

/// One element of the work copy, and the element of the line as read that
/// it comes from (`None` for an element the edit made).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkElement {
    pub written: WrittenElement,
    pub origin: Option<usize>,
}

/// The work copy of a line, bar by bar. A bar may be short or over full
/// while an edit is under way; only a line whose every bar fits is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkLine {
    pub bars: Vec<Vec<WorkElement>>,
    pub bar_lengths_ticks: Vec<u64>,
    /// Each bar's meter, which says where its beats are for the rests.
    pub bar_meters: Vec<TimeSignature>,
}

impl WorkLine {
    /// The line as read, each element its own origin.
    #[must_use]
    pub fn of_line(line: &Line, bar_meters: &BarMeters) -> WorkLine {
        let written: Vec<WrittenBar> = written_bars_of_line(line, bar_meters);
        let mut origin: usize = 0;
        let bars: Vec<Vec<WorkElement>> = written
            .into_iter()
            .map(|bar: WrittenBar| {
                bar.elements
                    .into_iter()
                    .map(|written: WrittenElement| {
                        let element: WorkElement = WorkElement {
                            written,
                            origin: Some(origin),
                        };
                        origin += 1;
                        element
                    })
                    .collect()
            })
            .collect();
        WorkLine {
            bar_lengths_ticks: (0..bars.len())
                .map(|bar_index: usize| bar_meters.bar_length_ticks(bar_index))
                .collect(),
            bar_meters: (0..bars.len())
                .map(|bar_index: usize| bar_meters.meter_of_bar(bar_index))
                .collect(),
            bars,
        }
    }

    /// Elements in the whole line.
    #[must_use]
    pub fn element_count(&self) -> usize {
        self.bars.iter().map(Vec::len).sum()
    }

    /// The bar of element `index` and its place in the bar.
    #[must_use]
    pub fn locate(&self, index: usize) -> Option<(usize, usize)> {
        let mut before: usize = 0;
        for (bar_index, bar) in self.bars.iter().enumerate() {
            if index < before + bar.len() {
                return Some((bar_index, index - before));
            }
            before += bar.len();
        }
        None
    }

    /// The index in the line of the element at `place` in `bar_index`.
    #[must_use]
    pub fn index_of(&self, bar_index: usize, place: usize) -> usize {
        self.bars[..bar_index.min(self.bars.len())]
            .iter()
            .map(Vec::len)
            .sum::<usize>()
            + place
    }

    #[must_use]
    pub fn element(&self, index: usize) -> Option<&WorkElement> {
        let (bar_index, place) = self.locate(index)?;
        self.bars.get(bar_index)?.get(place)
    }

    /// Ticks the bar's elements take.
    #[must_use]
    pub fn filled_ticks(&self, bar_index: usize) -> u64 {
        self.bars
            .get(bar_index)
            .map_or(0, |bar: &Vec<WorkElement>| {
                bar.iter().map(|element| element.written.length_ticks).sum()
            })
    }

    /// How far the bar runs past its end; 0 when it fits.
    #[must_use]
    pub fn over_ticks(&self, bar_index: usize) -> u64 {
        let length_ticks: u64 = self.bar_lengths_ticks.get(bar_index).copied().unwrap_or(0);
        self.filled_ticks(bar_index).saturating_sub(length_ticks)
    }

    #[must_use]
    pub fn first_overfull_bar(&self) -> Option<usize> {
        (0..self.bars.len()).find(|bar_index: &usize| self.over_ticks(*bar_index) > 0)
    }

    #[must_use]
    pub fn written_bars(&self) -> Vec<WrittenBar> {
        self.bars
            .iter()
            .map(|bar: &Vec<WorkElement>| WrittenBar {
                elements: bar
                    .iter()
                    .map(|element: &WorkElement| element.written.clone())
                    .collect(),
            })
            .collect()
    }
}

/// Rests filling a bar of `meter` from `from_ticks` to `to_ticks` (from the
/// bar's start), on the beat (`bar_fill`), as new elements, in the octave
/// in force.
///
/// # Errors
///
/// When the time cannot be filled with rests on the beat.
pub fn rests(
    meter: TimeSignature,
    from_ticks: u64,
    to_ticks: u64,
    octave_shift_octaves: i8,
) -> Result<Vec<WorkElement>, String> {
    Ok(rests_in_bar(meter, from_ticks, to_ticks)?
        .into_iter()
        .map(|rest_ticks: u64| WorkElement {
            written: WrittenElement {
                sound: WrittenSound::Rest,
                length_ticks: rest_ticks,
                marks: vocabulary::rhythm_pattern::ElementMarks::NONE,
                tied_to_next: false,
                octave_shift_octaves,
            },
            origin: None,
        })
        .collect())
}

/// One text line that carries bars of the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartInText {
    /// Index of the text line in the song text (0 the first).
    pub text_index: usize,
    /// Byte offset in that text line of the bars (its first `|`).
    pub offset: usize,
    /// The bars, from the first `|` to the last.
    pub bars: String,
}

/// A line's text lines and where each of its bars and elements is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineInText {
    pub parts: Vec<PartInText>,
    pub places: LinePlaces,
}

/// The first `|` of a text line that is not inside a quoted name.
fn first_barline(text: &str) -> Option<usize> {
    let mut inside_quotes: bool = false;
    for (position, character) in text.char_indices() {
        match character {
            '"' => inside_quotes = !inside_quotes,
            '|' if !inside_quotes => return Some(position),
            _ => {}
        }
    }
    None
}

/// The text lines that carry a line's bars.
#[must_use]
pub fn parts_of(text: &str, written: &LineSource) -> Vec<PartInText> {
    let text_lines: Vec<&str> = text.split('\n').collect();
    let mut parts: Vec<PartInText> = Vec::new();
    for text_index in written.first_index..=written.last_index {
        let Some(raw) = text_lines.get(text_index) else {
            continue;
        };
        let content: &str = without_comment(raw);
        let Some(offset) = first_barline(content) else {
            continue;
        };
        parts.push(PartInText {
            text_index,
            offset,
            bars: content[offset..].trim_end().to_string(),
        });
    }
    parts
}

/// The bars texts of `parts`, as the song file's reader takes them.
#[must_use]
pub fn bars_texts(parts: &[PartInText]) -> Vec<BarsText<'_>> {
    parts
        .iter()
        .map(|part: &PartInText| BarsText {
            line_number: part.text_index + 1,
            text: &part.bars,
        })
        .collect()
}

/// The section's line for `track_name`, voice layer 1, as written.
#[must_use]
pub fn line_source<'a>(
    source: &'a SongSource,
    section_name: &str,
    track_name: &str,
) -> Option<&'a LineSource> {
    source
        .section(section_name)?
        .lines
        .iter()
        .find(|line: &&LineSource| {
            line.track_name == track_name && line.layer() == 1 && line.is_notes()
        })
}

/// The section's line for `track_name` in role `role`, as written.
#[must_use]
pub fn line_source_of_role<'a>(
    source: &'a SongSource,
    section_name: &str,
    track_name: &str,
    role: LineRole,
) -> Option<&'a LineSource> {
    source
        .section(section_name)?
        .lines
        .iter()
        .find(|line: &&LineSource| line.track_name == track_name && line.role() == Ok(role))
}

/// Where `line` (the line of `track_name` in section `section_name`, in its
/// role) is written, checked against `line` as the song reads it. `None`
/// when the section has no such line.
///
/// # Errors
///
/// When the text and the line as read do not agree, which would make an
/// edit land on the wrong element.
pub fn line_in_text(
    text: &str,
    source: &SongSource,
    section_name: &str,
    track_name: &str,
    line: &Line,
    bar_meters: &BarMeters,
) -> Result<Option<LineInText>, String> {
    let Some(written) = line_source_of_role(source, section_name, track_name, line.role()) else {
        return Ok(None);
    };
    let parts: Vec<PartInText> = parts_of(text, written);
    let bars_texts: Vec<BarsText> = parts
        .iter()
        .map(|part: &PartInText| BarsText {
            line_number: part.text_index + 1,
            text: &part.bars,
        })
        .collect();
    let places: LinePlaces = line_places(&bars_texts, bar_meters)?;
    let agrees: bool = places.elements.len() == line.elements().len()
        && places
            .elements
            .iter()
            .zip(line.elements())
            .all(|(place, line_element)| {
                place.element.length_ticks == line_element.element().length().ticks()
                    && place.element.kind == line_element.element().kind()
            });
    if !agrees {
        return Err(format!(
            "the text of \"{track_name}\" in \"{section_name}\" could not be matched to its \
             notes, so it is not edited note by note. Edit it as text"
        ));
    }
    Ok(Some(LineInText { parts, places }))
}

/// An element written out in full: what it plays, its length, its marks
/// and tie (`P5:q>~`, `r:h.`, `?:e`).
///
/// # Errors
///
/// When its length is no plain or dotted value, or a note no interval the
/// notation writes.
pub fn element_text(element: &WrittenElement, spelling: NoteSpelling) -> Result<String, String> {
    let value: NoteValue = NoteValue::from_ticks(element.length_ticks).ok_or_else(|| {
        format!(
            "a length of {} is no plain or dotted note value, so it cannot be written alone",
            song_text::length_words::describe_length(element.length_ticks).description
        )
    })?;
    Ok(format!(
        "{}:{}{}",
        sound_text(&element.sound, spelling)?,
        value_text(value),
        marks_text(element.marks, element.tied_to_next)
    ))
}

/// What an element plays, as written before its colon.
fn sound_text(sound: &WrittenSound, spelling: NoteSpelling) -> Result<String, String> {
    match sound {
        WrittenSound::Rest => Ok(String::from("r")),
        WrittenSound::FromSource => Ok(String::from("?")),
        WrittenSound::Plays(contents) => {
            contents_text(contents, spelling).map_err(|error| error.to_string())
        }
    }
}

/// `+8va`, `-8va` or `loco` for an octave shift.
fn octave_word(octaves: i8) -> Result<&'static str, String> {
    match octaves {
        1 => Ok("+8va"),
        0 => Ok("loco"),
        -1 => Ok("-8va"),
        other => Err(format!(
            "{other} octaves from the clef cannot be written; only +8va and -8va"
        )),
    }
}

/// Whether `word` is an octave annotation.
fn is_octave_word(word: &str) -> bool {
    matches!(word, "+8va" | "-8va" | "loco")
}

/// Where the octave annotations written right before `token` in `bars`
/// start: the token's own start when there are none. They are taken into
/// an edit of the element, so a new octave replaces them and does not pile
/// up beside them.
fn annotations_before(bars: &str, token: &Range<usize>) -> usize {
    let mut start: usize = token.start;
    loop {
        let before: &str = bars[..start].trim_end();
        let word_start: usize = before
            .rfind(|character: char| character.is_whitespace() || character == '|')
            .map_or(0, |at: usize| at + 1);
        if word_start >= before.len() || !is_octave_word(&before[word_start..]) {
            return start;
        }
        start = word_start;
    }
}

/// Where the octave annotations written right after `token` in `bars` end,
/// before the next element or the barline: the token's own end when there
/// are none.
fn annotations_after(bars: &str, token: &Range<usize>) -> usize {
    let mut end: usize = token.end;
    loop {
        let rest: &str = &bars[end..];
        let skipped: usize = rest.len() - rest.trim_start().len();
        let word_length: usize = rest[skipped..]
            .find(|character: char| character.is_whitespace() || character == '|')
            .unwrap_or(rest.len() - skipped);
        let word: &str = &rest[skipped..skipped + word_length];
        if word.is_empty() || !is_octave_word(word) {
            return end;
        }
        end += skipped + word_length;
    }
}

/// The octave in force at byte `position` of part `part_index`, where
/// element `index` is written: the element before's octave, changed by any
/// octave annotation written between that element and `position`. A `loco`
/// that ends the bar before is such an annotation: it sits after the
/// element before, on the other side of the barline from `position`. With
/// no element before, the clef's octave.
fn octave_in_force_before(
    original: &Original<'_>,
    index: usize,
    part_index: usize,
    position: usize,
) -> i8 {
    let Some(previous) = index.checked_sub(1) else {
        return 0;
    };
    let mut octaves: i8 = original.elements[previous].octave_shift_octaves;
    let previous_place: &ElementPlace = original.place(previous);
    let parts: &[PartInText] = &original.in_text.parts;
    let from: usize = previous_place.span.token.end;
    // The text between the element before and `position`, which may run
    // over the end of one text line of the line and into the next.
    let between: Vec<&str> = if previous_place.part_index == part_index {
        vec![parts[part_index].bars.get(from..position).unwrap_or("")]
    } else {
        let mut texts: Vec<&str> = vec![
            parts[previous_place.part_index]
                .bars
                .get(from..)
                .unwrap_or(""),
        ];
        for part in parts
            .get(previous_place.part_index + 1..part_index)
            .unwrap_or(&[])
        {
            texts.push(&part.bars);
        }
        texts.push(parts[part_index].bars.get(..position).unwrap_or(""));
        texts
    };
    for word in between.iter().flat_map(|text: &&str| {
        text.split(|character: char| character.is_whitespace() || character == '|')
    }) {
        octaves = match word {
            "+8va" => 1,
            "-8va" => -1,
            "loco" => 0,
            _ => octaves,
        };
    }
    octaves
}

/// Whether an octave annotation is written right after `token` in `bars`.
fn annotation_after(bars: &str, token: &Range<usize>) -> bool {
    annotations_after(bars, token) > token.end
}

/// An element written in the place of `token` and the octave annotations
/// right before it: an annotation for its own octave when that differs from
/// `before_octaves` (the octave in force before those annotations), and one
/// after it giving back `next_octaves` (the next element's) when it differs
/// and no annotation follows already.
fn element_text_with_octave(
    element: &WrittenElement,
    before_octaves: i8,
    next_octaves: Option<i8>,
    annotation_follows: bool,
    spelling: NoteSpelling,
) -> Result<String, String> {
    let mut words: Vec<String> = Vec::new();
    let own: i8 = element.octave_shift_octaves;
    // A rest sounds no octave: it takes the one in force.
    let is_rest: bool = element.sound == WrittenSound::Rest;
    if !is_rest && own != before_octaves {
        words.push(octave_word(own)?.to_string());
    }
    words.push(element_text(element, spelling)?);
    let in_force_after: i8 = if is_rest { before_octaves } else { own };
    if let Some(next) = next_octaves
        && !annotation_follows
        && next != in_force_after
    {
        words.push(octave_word(next)?.to_string());
    }
    Ok(words.join(" "))
}

/// An element written out in full in a place where `carried_octaves` is in
/// force: wrapped in octave annotations when its own octave differs, so
/// only it moves.
fn element_text_in_place(
    element: &WrittenElement,
    carried_octaves: i8,
    spelling: NoteSpelling,
) -> Result<String, String> {
    let text: String = element_text(element, spelling)?;
    // A rest sounds no octave: it takes the one in force.
    if element.octave_shift_octaves == carried_octaves || element.sound == WrittenSound::Rest {
        return Ok(text);
    }
    Ok(format!(
        "{} {text} {}",
        octave_word(element.octave_shift_octaves)?,
        octave_word(carried_octaves)?
    ))
}

/// The three parts of an element's own text: what it plays, its length
/// (with the colon before it), its marks and tie. `P5:q>` → `P5`, `:q`,
/// `>`; `q` (a bare length inside a function) → ``, `q`, ``.
pub(crate) fn split_own_text(own: &str) -> (&str, &str, &str) {
    let marks_start: usize = own.trim_end_matches(['>', '<', '\'', '_', '^', '~']).len();
    let before_marks: &str = &own[..marks_start];
    let without_dots: &str = before_marks.trim_end_matches('.');
    let mut length_start: usize = before_marks.len();
    for value in ["sx", "tx", "w", "h", "q", "e"] {
        if without_dots.ends_with(value) {
            length_start = without_dots.len() - value.len();
            break;
        }
    }
    if before_marks[..length_start].ends_with(':') {
        length_start -= 1;
    }
    (
        &own[..length_start],
        &own[length_start..marks_start],
        &own[marks_start..],
    )
}

/// The own text of an element inside a group, changed in what it plays or
/// its marks; its length stays as written, since the group fits it.
fn changed_own_text(
    own: &str,
    old: &WrittenElement,
    new: &WrittenElement,
    spelling: NoteSpelling,
) -> Result<String, String> {
    let (contents, length, marks): (&str, &str, &str) = split_own_text(own);
    let new_contents: String = if new.sound == old.sound {
        contents.to_string()
    } else {
        sound_text(&new.sound, spelling)?
    };
    let new_marks: String = if new.marks == old.marks && new.tied_to_next == old.tied_to_next {
        marks.to_string()
    } else {
        marks_text(new.marks, new.tied_to_next)
    };
    let colon: &str = if !new_contents.is_empty() && !length.is_empty() && !length.starts_with(':')
    {
        ":"
    } else {
        ""
    };
    Ok(format!("{new_contents}{colon}{length}{new_marks}"))
}

/// One change to a text line: the bytes `range` become `text`. An empty
/// range inserts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextEdit {
    pub(crate) text_index: usize,
    pub(crate) range: Range<usize>,
    pub(crate) text: String,
}

/// The tokens of a bar as read: each the range of a whole element or group,
/// with the line's elements it gives.
struct Token {
    part_index: usize,
    range: Range<usize>,
    form: ElementForm,
    elements: Vec<usize>,
}

fn tokens_of(places: &[ElementPlace], elements: Range<usize>) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();
    for index in elements {
        let place: &ElementPlace = &places[index];
        match tokens.last_mut() {
            Some(last) if last.part_index == place.part_index && last.range == place.span.token => {
                last.elements.push(index);
            }
            _ => tokens.push(Token {
                part_index: place.part_index,
                range: place.span.token.clone(),
                form: place.span.form,
                elements: vec![index],
            }),
        }
    }
    tokens
}

/// What the writer needs to know of the line as read.
struct Original<'a> {
    in_text: &'a LineInText,
    /// The original elements, flat.
    elements: Vec<&'a WrittenElement>,
    /// The first element of each bar, and one past the last.
    bar_starts: Vec<usize>,
    /// For each bar as played, the written bar whose text it plays: its
    /// own, or for a bar written `%` the bar it plays again, so a change to
    /// either is written once, where the notes are written.
    text_bars: Vec<usize>,
}

impl Original<'_> {
    /// The written bar whose text played bar `bar_index` plays.
    fn text_bar(&self, bar_index: usize) -> usize {
        self.text_bars[bar_index]
    }

    fn place(&self, index: usize) -> &ElementPlace {
        &self.in_text.places.elements[index]
    }

    fn text_index(&self, part_index: usize) -> usize {
        self.in_text.parts[part_index].text_index
    }

    /// A byte range in a part, as a range in its text line.
    fn in_line(&self, part_index: usize, range: &Range<usize>) -> Range<usize> {
        let offset: usize = self.in_text.parts[part_index].offset;
        range.start + offset..range.end + offset
    }
}

/// Whether a bar of the work copy is the bar as read, element for element.
fn bar_unchanged(original: &Original<'_>, work: &WorkLine, bar_index: usize) -> bool {
    let first: usize = original.bar_starts[bar_index];
    let end: usize = original.bar_starts[bar_index + 1];
    let bar: &Vec<WorkElement> = &work.bars[bar_index];
    bar.len() == end - first
        && bar.iter().enumerate().all(|(offset, element)| {
            element.origin == Some(first + offset)
                && &element.written == original.elements[first + offset]
        })
}

/// The song text with the work copy of the line written back, changing
/// only the elements that changed, and the bars the text will then read as
/// (a bar inside repeat signs is played as often as the signs say, so its
/// change is heard every time through).
///
/// # Errors
///
/// When a bar does not fit, when a change reaches into a function or
/// euclid, or when the times through a repeated bar would differ.
pub fn write_work_line(
    text: &str,
    in_text: &LineInText,
    original_work: &WorkLine,
    work: &WorkLine,
    spelling: NoteSpelling,
) -> Result<(String, Vec<WrittenBar>), String> {
    if work.bars.len() != original_work.bars.len() {
        return Err(String::from(
            "internal error: the work copy has a different number of bars",
        ));
    }
    if let Some(bar_index) = (0..work.bars.len()).find(|bar_index: &usize| {
        work.filled_ticks(*bar_index) != work.bar_lengths_ticks[*bar_index]
    }) {
        return Err(format!(
            "bar {} does not fit yet, so it is not written",
            bar_index + 1
        ));
    }
    let mut bar_starts: Vec<usize> = vec![0];
    for bar in &original_work.bars {
        bar_starts.push(bar_starts.last().copied().unwrap_or(0) + bar.len());
    }
    let text_bars: Vec<usize> = (0..in_text.places.played_bars.len())
        .map(|played: usize| in_text.places.text_bar(played))
        .collect::<Option<Vec<usize>>>()
        .ok_or_else(|| String::from("internal error: a bar as played is not written"))?;
    let original: Original = Original {
        in_text,
        elements: original_work
            .bars
            .iter()
            .flatten()
            .map(|element: &WorkElement| &element.written)
            .collect(),
        bar_starts,
        text_bars,
    };
    let played_bars: &[usize] = &original.text_bars;
    // Each written bar is written from one of the times it is played: the
    // one that changed. Two that changed differently cannot both be written.
    let mut chosen: Vec<Option<usize>> = vec![None; in_text.places.bars.len()];
    for (bar_index, written_bar) in played_bars.iter().copied().enumerate() {
        if bar_index >= work.bars.len() || bar_unchanged(&original, work, bar_index) {
            continue;
        }
        match chosen[written_bar] {
            // A bar written `%` is written where the bar it plays is: changed
            // by itself, it would change that bar too.
            None if in_text.places.is_bar_again(bar_index) => {
                return Err(format!(
                    "bar {} plays the bar before with %. Press R on it to write it out first",
                    bar_index + 1
                ));
            }
            None => chosen[written_bar] = Some(bar_index),
            Some(other) => {
                let same = |first: usize, second: usize| -> bool {
                    work.bars[first]
                        .iter()
                        .map(|element| &element.written)
                        .eq(work.bars[second].iter().map(|element| &element.written))
                };
                if !same(other, bar_index) {
                    return Err(if in_text.places.is_bar_again(bar_index) {
                        format!(
                            "bar {} plays the bar before with %. Press R on it to write it out \
                             first",
                            bar_index + 1
                        )
                    } else {
                        format!(
                            "bar {} is played again by repeat signs, and the times through \
                             would differ. Take the repeat signs off first (B %)",
                            bar_index + 1
                        )
                    });
                }
            }
        }
    }
    let mut edits: Vec<TextEdit> = Vec::new();
    for bar_index in chosen.iter().flatten() {
        bar_edits(&original, work, *bar_index, spelling, &mut edits)?;
    }
    pin_carried(&original, work, &chosen, spelling, &mut edits)?;
    // What the text will read as: every time through a written bar plays
    // the bar it was written from.
    let mut expected: Vec<WrittenBar> = work.written_bars();
    for (bar_index, written_bar) in played_bars.iter().enumerate() {
        if let Some(Some(from)) = chosen.get(*written_bar)
            && *from != bar_index
        {
            let later_time: bool = played_bars[..bar_index].contains(written_bar);
            expected[bar_index] = if later_time {
                resting_first_repeat_only(&expected[*from])
            } else {
                expected[*from].clone()
            };
        }
    }
    Ok((apply_edits(text, edits)?, expected))
}

/// A bar as a later time through it plays: each cue sent on the first
/// repeat only is a rest of its length there (`Cue_Spec.md`, section 3).
fn resting_first_repeat_only(bar: &WrittenBar) -> WrittenBar {
    WrittenBar {
        elements: bar
            .elements
            .iter()
            .map(|element: &WrittenElement| match &element.sound {
                WrittenSound::Plays(vocabulary::song::ElementContents::Cue(placed))
                    if placed.first_repeat_only() =>
                {
                    WrittenElement {
                        sound: WrittenSound::Rest,
                        marks: vocabulary::rhythm_pattern::ElementMarks::NONE,
                        ..element.clone()
                    }
                }
                _ => element.clone(),
            })
            .collect(),
    }
}

/// The repeat signs of each written bar of a line, as the text writes them.
#[must_use]
pub fn repeat_signs_of(in_text: &LineInText) -> Vec<BarRepeatSigns> {
    let mut signs: Vec<BarRepeatSigns> = vec![BarRepeatSigns::NONE; in_text.places.bars.len()];
    for group in &in_text.places.groups {
        // The opening sign's range holds `%` and any number after it.
        let opening: RepeatOpening = if group.opening.len() > 1 {
            RepeatOpening::Plays(group.plays)
        } else {
            RepeatOpening::Unnumbered
        };
        if let Some(first) = signs.get_mut(group.first_bar) {
            first.opens = Some(opening);
        }
        if let Some(last) = signs.get_mut(group.last_bar) {
            last.closes = true;
        }
    }
    signs
}

/// The written bars of a line whose bars as played were `before` and are to
/// be `after`, where `played_bars` gives the written bar of each played
/// one. Each written bar is taken from a time through that changed, or as
/// it was when none did.
///
/// # Errors
///
/// When the counts disagree (a bug), or two times through one written bar
/// changed differently: the repeat signs could not hold that.
pub fn written_once<T: Clone + PartialEq>(
    before: &[T],
    after: &[T],
    played_bars: &[usize],
    written_count: usize,
) -> Result<Vec<T>, String> {
    if before.len() != played_bars.len() || after.len() != played_bars.len() {
        return Err(format!(
            "internal error: {} bars before, {} after and {} as played",
            before.len(),
            after.len(),
            played_bars.len()
        ));
    }
    let mut chosen: Vec<Option<usize>> = vec![None; written_count];
    let mut first_played: Vec<Option<usize>> = vec![None; written_count];
    for (bar_index, written_bar) in played_bars.iter().copied().enumerate() {
        let (Some(first), Some(changed)) = (
            first_played.get_mut(written_bar),
            chosen.get_mut(written_bar),
        ) else {
            return Err(format!(
                "internal error: played bar {} is written bar {}, past the {written_count} \
                 written",
                bar_index + 1,
                written_bar + 1
            ));
        };
        first.get_or_insert(bar_index);
        if before[bar_index] == after[bar_index] {
            continue;
        }
        match *changed {
            None => *changed = Some(bar_index),
            Some(other) if after[other] == after[bar_index] => {}
            Some(_) => {
                return Err(format!(
                    "bar {} is played again by repeat signs, and the times through would \
                     differ. Take the repeat signs off first (B %)",
                    bar_index + 1
                ));
            }
        }
    }
    chosen
        .iter()
        .zip(&first_played)
        .enumerate()
        .map(|(written_bar, (changed, first))| {
            changed
                .or(*first)
                .map(|bar_index: usize| after[bar_index].clone())
                .ok_or_else(|| {
                    format!(
                        "internal error: written bar {} is never played",
                        written_bar + 1
                    )
                })
        })
        .collect()
}

/// The elements kept in a bar keep their order and come from that bar.
fn check_order(
    new_bar: &[WorkElement],
    from: Range<usize>,
    bar_number: usize,
) -> Result<(), String> {
    let mut last_origin: Option<usize> = None;
    for element in new_bar {
        if let Some(origin) = element.origin {
            if !from.contains(&origin) || last_origin.is_some_and(|last| origin <= last) {
                return Err(format!(
                    "bar {bar_number}: notes moved between places cannot be written; use cut \
                     and paste"
                ));
            }
            last_origin = Some(origin);
        }
    }
    Ok(())
}

/// The edit that writes one changed element written by itself, `kept`, in
/// the place of its token and the octave annotations right before it, and
/// those right after it when `take_after`.
fn single_element_edit(
    original: &Original<'_>,
    token: &Token,
    kept: &WorkElement,
    take_after: bool,
    spelling: NoteSpelling,
) -> Result<TextEdit, String> {
    let index: usize = token.elements[0];
    let bars: &str = &original.in_text.parts[token.part_index].bars;
    let range_end: usize = if take_after {
        annotations_after(bars, &token.range)
    } else {
        token.range.end
    };
    let range: Range<usize> = annotations_before(bars, &token.range)..range_end;
    // The octave in force before the annotations taken in.
    let before_octaves: i8 = octave_in_force_before(original, index, token.part_index, range.start);
    let next_octaves: Option<i8> = original
        .elements
        .get(index + 1)
        .map(|next| next.octave_shift_octaves);
    Ok(TextEdit {
        text_index: original.text_index(token.part_index),
        range: original.in_line(token.part_index, &range),
        text: element_text_with_octave(
            &kept.written,
            before_octaves,
            next_octaves,
            !take_after && annotation_after(bars, &token.range),
            spelling,
        )?,
    })
}

/// The edits that write one changed bar.
fn bar_edits(
    original: &Original<'_>,
    work: &WorkLine,
    bar_index: usize,
    spelling: NoteSpelling,
    edits: &mut Vec<TextEdit>,
) -> Result<(), String> {
    let first: usize = original.bar_starts[bar_index];
    let end: usize = original.bar_starts[bar_index + 1];
    let bar_number: usize = bar_index + 1;
    let new_bar: &Vec<WorkElement> = &work.bars[bar_index];
    if new_bar
        .iter()
        .all(|element: &WorkElement| element.origin.is_none())
    {
        return whole_bar_edit(original, work, bar_index, spelling, edits);
    }
    check_order(new_bar, first..end, bar_number)?;
    let survivor = |index: usize| -> Option<&WorkElement> {
        new_bar.iter().find(|element| element.origin == Some(index))
    };
    let tokens: Vec<Token> = tokens_of(&original.in_text.places.elements, first..end);
    // Runs of removed tokens: their part, the bytes from the first's start
    // to the last's end, and the last one's place among the tokens.
    let mut removed_runs: Vec<(usize, Range<usize>, usize)> = Vec::new();
    for (token_position, token) in tokens.iter().enumerate() {
        let text_index: usize = original.text_index(token.part_index);
        let survivors: Vec<Option<&WorkElement>> = token
            .elements
            .iter()
            .map(|index| survivor(*index))
            .collect();
        if survivors.iter().all(Option::is_none) {
            // Removed: neighbouring removed elements go as one run, so the
            // spaces round the run are counted once.
            match removed_runs.last_mut() {
                Some((part_index, run, previous))
                    if *part_index == token.part_index && *previous + 1 == token_position =>
                {
                    run.end = token.range.end;
                    *previous = token_position;
                }
                _ => removed_runs.push((token.part_index, token.range.clone(), token_position)),
            }
            continue;
        }
        let changed: Vec<usize> = token
            .elements
            .iter()
            .zip(&survivors)
            .filter(|(index, survivor)| {
                survivor.is_none_or(|kept| &kept.written != original.elements[**index])
            })
            .map(|(index, _)| *index)
            .collect();
        if changed.is_empty() {
            continue;
        }
        match token.form {
            ElementForm::Single => {
                let index: usize = token.elements[0];
                let Some(kept) = survivors[0] else {
                    continue;
                };
                // The annotations after it are taken in too, unless the next
                // element of the bar changes in this edit and takes them in
                // itself; then they stay and set the next element's octave.
                let take_after: bool = index + 1 >= end
                    || survivor(index + 1)
                        .is_some_and(|next| &next.written == original.elements[index + 1]);
                edits.push(single_element_edit(
                    original, token, kept, take_after, spelling,
                )?);
            }
            ElementForm::InGroup => {
                for index in changed {
                    let place: &ElementPlace = original.place(index);
                    let old: &WrittenElement = original.elements[index];
                    let (Some(kept), Some(own)) = (survivor(index), place.span.own.clone()) else {
                        return Err(group_refusal(bar_number));
                    };
                    if kept.written.length_ticks != old.length_ticks
                        || kept.written.octave_shift_octaves != old.octave_shift_octaves
                    {
                        return Err(group_refusal(bar_number));
                    }
                    let own_text: &str =
                        &original.in_text.parts[token.part_index].bars[own.clone()];
                    edits.push(TextEdit {
                        text_index,
                        range: original.in_line(token.part_index, &own),
                        text: changed_own_text(own_text, old, &kept.written, spelling)?,
                    });
                }
            }
            ElementForm::Euclid => {
                return Err(format!(
                    "bar {bar_number}: these notes are given by euclid, so they are not written \
                     one by one. Edit the bar as text (E)"
                ));
            }
        }
    }
    for (part_index, run, _) in removed_runs {
        edits.push(TextEdit {
            text_index: original.text_index(part_index),
            range: deletion_range(original, part_index, &run),
            text: String::new(),
        });
    }
    insertion_edits(original, work, bar_index, spelling, edits)
}

/// The edit that writes a bar none of whose elements are kept (a new
/// rhythm laid over it): its content as the line writer writes a bar, with
/// `/` for a chord played again and triplets grouped. Its tempo mark and
/// repeat signs stay. An octave annotation gives back the next bar's octave
/// when the bar ends in another and the next bar writes none first.
fn whole_bar_edit(
    original: &Original<'_>,
    work: &WorkLine,
    bar_index: usize,
    spelling: NoteSpelling,
    edits: &mut Vec<TextEdit>,
) -> Result<(), String> {
    let first: usize = original.bar_starts[bar_index];
    let end: usize = original.bar_starts[bar_index + 1];
    let places: &LinePlaces = &original.in_text.places;
    let bar_place: &BarPlace = &places.bars[original.text_bar(bar_index)];
    // The octave in force where the bar's content starts.
    let before_octaves: i8 = octave_in_force_before(
        original,
        first,
        bar_place.part_index,
        bar_place.content.start,
    );
    let new_bar: WrittenBar = WrittenBar {
        elements: work.bars[bar_index]
            .iter()
            .map(|element: &WorkElement| element.written.clone())
            .collect(),
    };
    let mut text: String =
        crate::line_text::bar_text_in_place(bar_index + 1, &new_bar, before_octaves, spelling)
            .map_err(|error| error.to_string())?;
    // A rest sounds no octave, so the octave in force after the bar is the
    // last sounding element's.
    let after_octaves: i8 = new_bar
        .elements
        .iter()
        .rev()
        .find(|element: &&WrittenElement| element.sound != WrittenSound::Rest)
        .map_or(before_octaves, |element: &WrittenElement| {
            element.octave_shift_octaves
        });
    if let Some(next) = original.elements.get(end)
        && next.octave_shift_octaves != after_octaves
    {
        let next_place: &ElementPlace = original.place(end);
        let next_bars: &str = &original.in_text.parts[next_place.part_index].bars;
        if annotations_before(next_bars, &next_place.span.token) == next_place.span.token.start {
            text.push(' ');
            text.push_str(octave_word(next.octave_shift_octaves)?);
        }
    }
    edits.push(TextEdit {
        text_index: original.text_index(bar_place.part_index),
        range: original.in_line(bar_place.part_index, &bar_place.content),
        text: format!(" {text} "),
    });
    Ok(())
}

/// The edits that write a bar's new elements: each after the element
/// before it in the bar, or at the bar's start.
fn insertion_edits(
    original: &Original<'_>,
    work: &WorkLine,
    bar_index: usize,
    spelling: NoteSpelling,
    edits: &mut Vec<TextEdit>,
) -> Result<(), String> {
    let new_bar: &Vec<WorkElement> = &work.bars[bar_index];
    let content: &Range<usize> =
        &original.in_text.places.bars[original.text_bar(bar_index)].content;
    let bar_part: usize = original.in_text.places.bars[original.text_bar(bar_index)].part_index;
    let mut anchor: Option<(usize, Range<usize>, i8)> = None;
    let mut pending: Vec<&WorkElement> = Vec::new();
    let flush = |anchor: &Option<(usize, Range<usize>, i8)>,
                 pending: &mut Vec<&WorkElement>,
                 edits: &mut Vec<TextEdit>|
     -> Result<(), String> {
        if pending.is_empty() {
            return Ok(());
        }
        let (part_index, at, carried): (usize, usize, i8) = match anchor {
            Some((part_index, range, carried)) => (*part_index, range.end, *carried),
            None => (
                bar_part,
                content.start,
                // The new elements go before any annotation that starts the
                // bar, so the octave in force is the one where the bar's
                // content starts.
                octave_in_force_before(
                    original,
                    original.bar_starts[bar_index],
                    bar_part,
                    content.start,
                ),
            ),
        };
        let words: Vec<String> = new_elements_text(pending, carried, bar_index + 1, spelling)?;
        edits.push(TextEdit {
            text_index: original.text_index(part_index),
            range: original.in_line(part_index, &(at..at)),
            text: format!(" {}", words.join(" ")),
        });
        pending.clear();
        Ok(())
    };
    for element in new_bar {
        match element.origin {
            None => pending.push(element),
            Some(origin) => {
                flush(&anchor, &mut pending, edits)?;
                let place: &ElementPlace = original.place(origin);
                anchor = Some((
                    place.part_index,
                    place.span.token.clone(),
                    original.elements[origin].octave_shift_octaves,
                ));
            }
        }
    }
    flush(&anchor, &mut pending, edits)?;
    Ok(())
}

/// New elements written in a place where `carried_octaves` is in force:
/// each element in full, and each run of triplet notes as one `trp(...)`,
/// since a triplet note cannot be written alone. A triplet whose octave
/// differs from the one in force is wrapped in octave annotations, as a
/// single element is.
fn new_elements_text(
    elements: &[&WorkElement],
    carried_octaves: i8,
    bar_number: usize,
    spelling: NoteSpelling,
) -> Result<Vec<String>, String> {
    let mut words: Vec<String> = Vec::new();
    let mut index: usize = 0;
    while index < elements.len() {
        let written: &WrittenElement = &elements[index].written;
        if NoteValue::from_ticks(written.length_ticks).is_some() {
            words.push(element_text_in_place(written, carried_octaves, spelling)?);
            index += 1;
            continue;
        }
        let run: Vec<WrittenElement> = elements[index..]
            .iter()
            .map(|element: &&WorkElement| element.written.clone())
            .collect();
        let (text, used): (String, usize) =
            crate::line_text::triplet_text(bar_number, &run, spelling)
                .map_err(|error| error.to_string())?;
        let sounds: bool = run[..used]
            .iter()
            .any(|element: &WrittenElement| element.sound != WrittenSound::Rest);
        if sounds && written.octave_shift_octaves != carried_octaves {
            words.push(format!(
                "{} {text} {}",
                octave_word(written.octave_shift_octaves)?,
                octave_word(carried_octaves)?
            ));
        } else {
            words.push(text);
        }
        index += used;
    }
    Ok(words)
}

fn group_refusal(bar_number: usize) -> String {
    format!(
        "bar {bar_number}: inside a function a note keeps its length and place. Edit the \
         function as text (E)"
    )
}

/// The bytes a run of removed tokens takes with it: the space before it,
/// or at a bar's start, the space after it.
fn deletion_range(
    original: &Original<'_>,
    part_index: usize,
    removed: &Range<usize>,
) -> Range<usize> {
    let bars: &str = &original.in_text.parts[part_index].bars;
    let before: &str = &bars[..removed.start];
    let after: &str = &bars[removed.end..];
    let spaces_before: usize = before.len() - before.trim_end().len();
    let spaces_after: usize = after.len() - after.trim_start().len();
    let at_bar_start: bool = before.trim_end().ends_with(['|', '%']);
    let at_bar_end: bool = after.trim_start().starts_with(['|', '%']);
    // The space before goes with it, except at a bar's start before more
    // elements, where the space after goes; the space before the next
    // barline always stays.
    let range: Range<usize> = if spaces_before > 0 && (!at_bar_start || at_bar_end) {
        removed.start - spaces_before..removed.end
    } else if at_bar_end {
        removed.clone()
    } else {
        removed.start..removed.end + spaces_after
    };
    original.in_line(part_index, &range)
}

/// Elements kept as written that take their length, or with `/` their
/// notes, from the element before: written out in full where that element
/// changed, so they keep sounding as before.
fn pin_carried(
    original: &Original<'_>,
    work: &WorkLine,
    chosen: &[Option<usize>],
    spelling: NoteSpelling,
    edits: &mut Vec<TextEdit>,
) -> Result<(), String> {
    let new_elements: Vec<&WorkElement> = work.bars.iter().flatten().collect();
    let unchanged = |element: &WorkElement, index: usize| -> bool {
        element.origin == Some(index) && &element.written == original.elements[index]
    };
    let played_bars: &[usize] = &original.text_bars;
    for (position, element) in new_elements.iter().enumerate() {
        let Some(origin) = element.origin else {
            continue;
        };
        if !unchanged(element, origin) {
            continue;
        }
        let place: &ElementPlace = original.place(origin);
        if place.span.form != ElementForm::Single {
            continue;
        }
        // Only the time through a bar that is written counts.
        let (bar_index, _) = work.locate(position).unwrap_or((0, 0));
        let written_bar: usize = played_bars[bar_index];
        if chosen[written_bar].is_some_and(|from| from != bar_index) {
            continue;
        }
        // What an element hands on: its length, when it is a single
        // element (a group hands on the length written inside it), and
        // what it plays, for `/`.
        let single = |index: usize| original.place(index).span.form == ElementForm::Single;
        let new_single = |element: &WorkElement| element.origin.is_none_or(single);
        let previous_same: bool = match (position.checked_sub(1), origin.checked_sub(1)) {
            (None, None) => true,
            (Some(new_previous), Some(old_previous)) => {
                let new_element: &WorkElement = new_elements[new_previous];
                unchanged(new_element, old_previous)
                    || (new_single(new_element)
                        && single(old_previous)
                        && new_element.written.length_ticks
                            == original.elements[old_previous].length_ticks)
            }
            _ => false,
        };
        let sounding = |written: &WrittenElement| written.sound != WrittenSound::Rest;
        let previous_sounding_same: bool = {
            let new_previous: Option<usize> = (0..position)
                .rev()
                .find(|index| sounding(&new_elements[*index].written));
            let old_previous: Option<usize> = (0..origin)
                .rev()
                .find(|index| sounding(original.elements[*index]));
            match (new_previous, old_previous) {
                (None, None) => true,
                (Some(new_previous), Some(old_previous)) => {
                    let new_element: &WorkElement = new_elements[new_previous];
                    let old_element: &WrittenElement = original.elements[old_previous];
                    unchanged(new_element, old_previous)
                        || (new_single(new_element)
                            && single(old_previous)
                            && new_element.written.sound == old_element.sound
                            && new_element.written.octave_shift_octaves
                                == old_element.octave_shift_octaves)
                }
                _ => false,
            }
        };
        if (!place.span.writes_length && !previous_same)
            || (place.span.plays_same && !previous_sounding_same)
        {
            let edit: TextEdit = TextEdit {
                text_index: original.text_index(place.part_index),
                range: original.in_line(place.part_index, &place.span.token),
                text: element_text(&element.written, spelling)?,
            };
            if !edits.iter().any(|other: &TextEdit| {
                other.text_index == edit.text_index && other.range == edit.range
            }) {
                edits.push(edit);
            }
        }
    }
    Ok(())
}

/// The text with the edits made, from the end of each text line back, so
/// each edit's bytes are still where it was measured.
pub(crate) fn apply_edits(text: &str, mut edits: Vec<TextEdit>) -> Result<String, String> {
    edits.sort_by(|first, second| {
        (first.text_index, first.range.start, first.range.end).cmp(&(
            second.text_index,
            second.range.start,
            second.range.end,
        ))
    });
    edits.dedup();
    // Neighbouring removals may each take the space between them: one
    // removal of both.
    let mut merged: Vec<TextEdit> = Vec::with_capacity(edits.len());
    for edit in edits {
        if let Some(last) = merged.last_mut()
            && last.text_index == edit.text_index
            && last.text.is_empty()
            && edit.text.is_empty()
            && !last.range.is_empty()
            && !edit.range.is_empty()
            && edit.range.start <= last.range.end
        {
            last.range.end = last.range.end.max(edit.range.end);
            continue;
        }
        merged.push(edit);
    }
    let mut edits: Vec<TextEdit> = merged;
    // Later first; at one place a removal before an insertion.
    edits.sort_by(|first, second| {
        (second.text_index, second.range.start, second.range.end).cmp(&(
            first.text_index,
            first.range.start,
            first.range.end,
        ))
    });
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let mut previous: Option<&TextEdit> = None;
    for edit in &edits {
        if let Some(previous) = previous
            && previous.text_index == edit.text_index
            && edit.range.end > previous.range.start
            && !(edit.range.is_empty() || previous.range.is_empty())
        {
            return Err(String::from(
                "internal error: two edits of the line overlap",
            ));
        }
        let line: &mut String = lines.get_mut(edit.text_index).ok_or_else(|| {
            format!(
                "internal error: text line {} is not there",
                edit.text_index + 1
            )
        })?;
        if edit.range.end > line.len() {
            return Err(format!(
                "internal error: an edit runs past the end of text line {}",
                edit.text_index + 1
            ));
        }
        line.replace_range(edit.range.clone(), &edit.text);
        previous = Some(edit);
    }
    Ok(lines.join("\n"))
}

/// Whether the line `new_line`, read from the new text, holds `expected`.
///
/// # Errors
///
/// When it does not, naming the first bar that differs.
pub fn check_written(
    new_line: &Line,
    bar_meters: &BarMeters,
    expected: &[WrittenBar],
) -> Result<(), String> {
    // A rest sounds no octave, so the octave in force where it is written
    // does not count.
    let comparable = |bars: &[WrittenBar]| -> Vec<WrittenBar> {
        bars.iter()
            .map(|bar: &WrittenBar| WrittenBar {
                elements: bar
                    .elements
                    .iter()
                    .map(|element: &WrittenElement| WrittenElement {
                        octave_shift_octaves: if element.sound == WrittenSound::Rest {
                            0
                        } else {
                            element.octave_shift_octaves
                        },
                        ..element.clone()
                    })
                    .collect(),
            })
            .collect()
    };
    let read: Vec<WrittenBar> = comparable(&written_bars_of_line(new_line, bar_meters));
    let expected: Vec<WrittenBar> = comparable(expected);
    if let Some(bar_index) = (0..read.len().max(expected.len()))
        .find(|bar_index| read.get(*bar_index) != expected.get(*bar_index))
    {
        return Err(format!(
            "bar {} would not sound as edited; the change also reaches notes written around it. \
             Edit the bar as text (E)",
            bar_index + 1
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_text_splits_into_contents_length_and_marks() {
        assert_eq!(split_own_text("P5:q>"), ("P5", ":q", ">"));
        assert_eq!(split_own_text("q"), ("", "q", ""));
        assert_eq!(split_own_text("M3"), ("M3", "", ""));
        assert_eq!(split_own_text("r:h."), ("r", ":h.", ""));
        assert_eq!(split_own_text("C4sx~"), ("C4", "sx", "~"));
        assert_eq!(split_own_text("ii7:e'~"), ("ii7", ":e", "'~"));
    }
}
