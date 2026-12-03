//! Edits of a line's text around one element (Editor Cheat Sheet,
//! "Functions" and "Marks"): wrapping the selected notes in a function, the
//! octave annotation before a note, and an element's text as typed. Each
//! changes only that place in the line; the song file's reader then checks
//! the result.

use std::ops::Range;

use song_text::line_places::ElementPlace;
use song_text::rhythm_bar::ElementForm;
use vocabulary::song::{Line, Section};
use vocabulary::ticks::{TICKS_PER_QUARTER_NOTE, TICKS_PER_WHOLE_NOTE};

use crate::line_bars::written_bars_of_line;
use crate::line_edit::{
    LineInText, TextEdit, apply_edits, check_written, element_text, line_in_text, rests,
};
use crate::line_text::{NoteSpelling, WrittenBar, WrittenElement, WrittenSound};
use crate::session_music::{FIRST_LAYER, Target, line_of, spelling_for, written_tonic};
use crate::song_document::read_song;

/// A function a selection of notes can be wrapped in (Song Notation,
/// section 3, "Functions").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FunctionName {
    Trp,
    FitQ,
    FitE,
    FitH,
    FitW,
    FitBar,
    Euclid,
}

impl FunctionName {
    /// In the order the chooser shows them.
    pub const ALL: [FunctionName; 7] = [
        FunctionName::Trp,
        FunctionName::FitQ,
        FunctionName::FitE,
        FunctionName::FitH,
        FunctionName::FitW,
        FunctionName::FitBar,
        FunctionName::Euclid,
    ];

    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            FunctionName::Trp => "trp",
            FunctionName::FitQ => "fitQ",
            FunctionName::FitE => "fitE",
            FunctionName::FitH => "fitH",
            FunctionName::FitW => "fitW",
            FunctionName::FitBar => "fitBar",
            FunctionName::Euclid => "euclid",
        }
    }
}

/// The target's line as read and where it is written.
fn line_and_places<'a>(target: &Target<'a>) -> Result<(&'a Line, LineInText), String> {
    let section: &Section = target.section;
    let line: &Line = line_of(section, target.track.name(), FIRST_LAYER).ok_or_else(|| {
        format!(
            "\"{}\" has no line in \"{}\" yet. Write a note first",
            target.track.name(),
            section.name()
        )
    })?;
    let in_text: LineInText = line_in_text(
        target.text,
        target.source,
        section.name(),
        target.track.name(),
        line,
        section.bar_meters(),
    )?
    .ok_or_else(|| format!("could not find the line of \"{}\"", target.track.name()))?;
    Ok((line, in_text))
}

/// How the target's line writes its notes.
fn spelling_of(target: &Target<'_>) -> Result<NoteSpelling, String> {
    let written = written_tonic(target.section, target.track.name(), FIRST_LAYER);
    let has_pitches: bool = written.is_some();
    Ok(spelling_for(
        target.track,
        target.section.key(),
        target.section.own_key(),
        written,
        has_pitches,
    )?
    .0)
}

/// A byte range of a part, as a range in its text line.
fn in_line(in_text: &LineInText, part_index: usize, range: &Range<usize>) -> (usize, Range<usize>) {
    let part = &in_text.parts[part_index];
    (
        part.text_index,
        range.start + part.offset..range.end + part.offset,
    )
}

/// The text of element `element`'s token: the element as written, or the
/// whole function it is part of.
///
/// # Errors
///
/// When the line has no such element.
pub fn element_token_text(target: &Target<'_>, element: usize) -> Result<String, String> {
    let (_, in_text) = line_and_places(target)?;
    let place: &ElementPlace = in_text
        .places
        .elements
        .get(element)
        .ok_or_else(|| String::from("no note is selected"))?;
    Ok(in_text.parts[place.part_index].bars[place.span.token.clone()].to_string())
}

/// The song text with element `element`'s token replaced by `typed`.
///
/// # Errors
///
/// When the line has no such element.
pub fn replace_element_token(
    target: &Target<'_>,
    element: usize,
    typed: &str,
) -> Result<String, String> {
    let (_, in_text) = line_and_places(target)?;
    let place: &ElementPlace = in_text
        .places
        .elements
        .get(element)
        .ok_or_else(|| String::from("no note is selected"))?;
    let (text_index, range) = in_line(&in_text, place.part_index, &place.span.token);
    apply_edits(
        target.text,
        vec![TextEdit {
            text_index,
            range,
            text: typed.trim().to_string(),
        }],
    )
}

/// The song text with the octave annotation before element `element` gone
/// round to the next: none, `+8va`, `-8va`, `loco`, none.
///
/// # Errors
///
/// When the line has no such element.
pub fn cycle_octave_annotation(
    target: &Target<'_>,
    element: usize,
) -> Result<(String, String), String> {
    let (_, in_text) = line_and_places(target)?;
    let place: &ElementPlace = in_text
        .places
        .elements
        .get(element)
        .ok_or_else(|| String::from("no note is selected"))?;
    let bars: &str = &in_text.parts[place.part_index].bars;
    let before: &str = bars[..place.span.token.start].trim_end();
    let word_start: usize = before
        .rfind(|character: char| character.is_whitespace() || character == '|')
        .map_or(0, |at: usize| at + 1);
    let word: &str = &before[word_start..];
    let (range, new_word): (Range<usize>, &str) = match word {
        "+8va" => (word_start..word_start + word.len(), "-8va"),
        "-8va" => (word_start..word_start + word.len(), "loco"),
        // The word and the space after it go.
        "loco" => (word_start..place.span.token.start, ""),
        _ => (place.span.token.start..place.span.token.start, "+8va "),
    };
    let (text_index, range) = in_line(&in_text, place.part_index, &range);
    let shown: &str = if new_word.is_empty() {
        "none"
    } else {
        new_word.trim()
    };
    Ok((
        apply_edits(
            target.text,
            vec![TextEdit {
                text_index,
                range,
                text: new_word.to_string(),
            }],
        )?,
        shown.to_string(),
    ))
}

/// The song text with elements `first` to `last` wrapped in `function`.
/// The notes keep their pitches and the function fits their lengths; the
/// bar's time left over is filled with rests after the function. `euclid`
/// spreads the first note's pitch over the whole bar, `hits_and_steps`.
///
/// # Errors
///
/// When the notes are not single notes in one bar, hold a tie, would make
/// the bar too long, or the text would not read back.
pub fn wrap_in_function(
    target: &Target<'_>,
    first: usize,
    last: usize,
    function: FunctionName,
    hits_and_steps: Option<(usize, usize)>,
) -> Result<String, String> {
    let (line, in_text) = line_and_places(target)?;
    let spelling: NoteSpelling = spelling_of(target)?;
    let places: &[ElementPlace] = &in_text.places.elements;
    let bars: Vec<WrittenBar> = written_bars_of_line(line, target.section.bar_meters());
    let flat: Vec<&WrittenElement> = bars.iter().flat_map(|bar| bar.elements.iter()).collect();
    let selected: &[ElementPlace] = places
        .get(first..=last)
        .ok_or_else(|| String::from("no note is selected"))?;
    check_wrappable(selected, &flat[first..=last])?;
    // The played bar the selection is in, and its elements.
    let (bar_index, _) = target
        .section
        .bar_meters()
        .bar_at(line.elements()[first].element().start().ticks());
    let bar_length_ticks: u64 = target.section.bar_meters().bar_length_ticks(bar_index);
    let bar_elements: Vec<usize> = (0..flat.len())
        .filter(|index| {
            target
                .section
                .bar_meters()
                .bar_at(line.elements()[*index].element().start().ticks())
                .0
                == bar_index
        })
        .collect();
    let whole_bar: bool =
        bar_elements.first() == Some(&first) && bar_elements.last() == Some(&last);
    let selected_ticks: u64 = flat[first..=last]
        .iter()
        .map(|element| element.length_ticks)
        .sum();
    let (group_text, group_ticks): (String, u64) = group_of(
        &flat[first..=last],
        function,
        hits_and_steps,
        spelling,
        bar_length_ticks,
    )?;
    if matches!(function, FunctionName::FitBar | FunctionName::Euclid) && !whole_bar {
        return Err(format!(
            "{} fills the whole bar. Select every note of the bar (Alt+Shift+Right)",
            function.word()
        ));
    }
    let new_bar_ticks: u64 = bar_length_ticks - selected_ticks + group_ticks;
    if new_bar_ticks > bar_length_ticks {
        return Err(format!(
            "{} would make bar {} longer than its meter by {}. Shorten the notes first",
            function.word(),
            bar_index + 1,
            song_text::length_words::describe_length(new_bar_ticks - bar_length_ticks).description
        ));
    }
    let padding: Vec<String> = rests(bar_length_ticks - new_bar_ticks, 0)?
        .iter()
        .map(|rest| element_text(&rest.written, spelling))
        .collect::<Result<_, String>>()?;
    let mut replacement: String = group_text;
    for rest in &padding {
        replacement.push(' ');
        replacement.push_str(rest);
    }
    let start: usize = selected[0].span.token.start;
    let end: usize = selected[selected.len() - 1].span.token.end;
    let (text_index, range) = in_line(&in_text, selected[0].part_index, &(start..end));
    let mut edits: Vec<TextEdit> = vec![TextEdit {
        text_index,
        range,
        text: replacement,
    }];
    // The element after the selection took its length, or with `/` its
    // notes, from the last selected note: written out in full.
    if let Some(next) = places.get(last + 1)
        && next.span.form == ElementForm::Single
        && (!next.span.writes_length || next.span.plays_same)
    {
        let (text_index, range) = in_line(&in_text, next.part_index, &next.span.token);
        edits.push(TextEdit {
            text_index,
            range,
            text: element_text(flat[last + 1], spelling)?,
        });
    }
    let new_text: String = apply_edits(target.text, edits)?;
    check_other_bars(target, &new_text, &bars, bar_index)?;
    Ok(new_text)
}

/// Whether the selected notes can be wrapped: single notes of one bar,
/// none tied.
fn check_wrappable(selected: &[ElementPlace], notes: &[&WrittenElement]) -> Result<(), String> {
    let bar_of_first: usize = selected[0].written_bar;
    if selected
        .iter()
        .any(|place| place.written_bar != bar_of_first)
    {
        return Err(String::from(
            "a function holds notes of one bar. Select notes in one bar",
        ));
    }
    if selected
        .iter()
        .any(|place| place.span.form != ElementForm::Single)
    {
        return Err(String::from(
            "the selection holds a function already. Unwrap it first ())",
        ));
    }
    if notes.iter().any(|element| element.tied_to_next) {
        return Err(String::from(
            "a tie cannot stand inside a function. Take the tie off first (~)",
        ));
    }
    Ok(())
}

/// The function's text with the notes inside, and how long it plays.
fn group_of(
    notes: &[&WrittenElement],
    function: FunctionName,
    hits_and_steps: Option<(usize, usize)>,
    spelling: NoteSpelling,
    bar_length_ticks: u64,
) -> Result<(String, u64), String> {
    if function == FunctionName::Euclid {
        let (hits, steps) = hits_and_steps
            .ok_or_else(|| String::from("euclid needs its hits and steps, e.g. 3,8"))?;
        let contents: String = match &notes[0].sound {
            WrittenSound::Rest => {
                return Err(String::from(
                    "euclid spreads a note. Select a note, not a rest",
                ));
            }
            WrittenSound::FromSource => String::new(),
            WrittenSound::Plays(contents) => crate::line_text::contents_text(contents, spelling)
                .map_err(|error| error.to_string())?,
        };
        return Ok((
            format!("{contents}:euclid({hits},{steps})"),
            bar_length_ticks,
        ));
    }
    let words: Vec<String> = notes
        .iter()
        .map(|element| element_text(element, spelling))
        .collect::<Result<_, String>>()?;
    let selected_ticks: u64 = notes.iter().map(|element| element.length_ticks).sum();
    let group_ticks: u64 = match function {
        // Three in the time of two: ticks × 2 ÷ 3.
        FunctionName::Trp => selected_ticks * 2 / 3,
        FunctionName::FitQ => TICKS_PER_QUARTER_NOTE,
        FunctionName::FitE => TICKS_PER_QUARTER_NOTE / 2,
        FunctionName::FitH => TICKS_PER_WHOLE_NOTE / 2,
        FunctionName::FitW => TICKS_PER_WHOLE_NOTE,
        FunctionName::FitBar | FunctionName::Euclid => bar_length_ticks,
    };
    Ok((
        format!("{}({})", function.word(), words.join(" ")),
        group_ticks,
    ))
}

/// Reads `new_text` and checks every bar of the target's line but
/// `changed_bar` is as it was.
fn check_other_bars(
    target: &Target<'_>,
    new_text: &str,
    bars: &[WrittenBar],
    changed_bar: usize,
) -> Result<(), String> {
    let index: usize = target
        .song
        .sections()
        .iter()
        .position(|candidate: &Section| std::ptr::eq(candidate, target.section))
        .ok_or_else(|| String::from("internal error: the section is not in the song"))?;
    let song = read_song("edit", new_text).map_err(|messages: Vec<String>| {
        eprintln!("Not wrapped; the song would read: {}", messages.join("; "));
        format!("the song would not accept it: {}", messages.join(" "))
    })?;
    let section: &Section = song
        .sections()
        .get(index)
        .ok_or_else(|| String::from("internal error: the section is gone"))?;
    let line: &Line = line_of(section, target.track.name(), FIRST_LAYER)
        .ok_or_else(|| String::from("internal error: the line is gone"))?;
    let mut expected: Vec<WrittenBar> = bars.to_vec();
    let read: Vec<WrittenBar> = written_bars_of_line(line, section.bar_meters());
    if let (Some(slot), Some(new)) = (expected.get_mut(changed_bar), read.get(changed_bar)) {
        slot.clone_from(new);
    }
    check_written(line, section.bar_meters(), &expected)
}
