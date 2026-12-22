//! Edits of a line's text around one element (EFS-5.15): wrapping the selected notes in a function, the
//! octave annotation before a note, and an element's text as typed. Each
//! changes only that place in the line; the song file's reader then checks
//! the result.

use std::ops::Range;

use song_text::line_places::ElementPlace;
use song_text::rhythm_bar::ElementForm;
use vocabulary::song::{Line, Section};
use vocabulary::ticks::{TICKS_PER_QUARTER_NOTE, TICKS_PER_WHOLE_NOTE};
use vocabulary::time_signature::TimeSignature;

use note_spelling::note_value::NoteValue;

use crate::line_bars::written_bars_of_line;
use crate::line_edit::{
    LineInText, TextEdit, apply_edits, check_written, element_text, line_in_text, rests,
    split_own_text,
};
use crate::line_text::{NoteSpelling, WrittenBar, WrittenElement, WrittenSound};
use crate::session_music::{FIRST_LAYER, SectionPlace, Target, line_of, spelling_for};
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

/// One choice of the `(` chooser: a function to put on the selected notes,
/// or, when the selection holds a function, `remove`, which takes the
/// function out and leaves plain notes in its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FunctionChoice {
    Put(FunctionName),
    Remove,
}

impl FunctionChoice {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            FunctionChoice::Put(function) => function.word(),
            FunctionChoice::Remove => "remove",
        }
    }

    /// The chooser's choices, in the order it shows them: every function,
    /// then `remove` when the selection holds a function.
    #[must_use]
    pub fn all(can_remove: bool) -> Vec<FunctionChoice> {
        FunctionName::ALL
            .iter()
            .map(|function: &FunctionName| FunctionChoice::Put(*function))
            .chain(can_remove.then_some(FunctionChoice::Remove))
            .collect()
    }
}

/// How a copied element or function is written, so a paste writes it the
/// same way: a fit's notes play lengths no note value writes, so they are
/// pasted inside their function, as copied. What each element plays comes
/// from the copied notes, moved for the line they are pasted into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopiedToken {
    /// One element written by itself.
    Element,
    /// A function holding its elements: `name` (`fitQ`, `trp`), each
    /// element's written length and marks (`e`, `q>`, empty when the
    /// function shares its time equally), and the marks after the `)`.
    Group {
        name: String,
        lengths: Vec<String>,
        after: String,
    },
    /// A euclid: its call (`euclid(3,8)`) and marks after the `)`, over
    /// `count` elements, all playing the first one's notes.
    Euclid {
        call: String,
        count: usize,
        after: String,
    },
}

impl CopiedToken {
    /// How many copied elements the token holds.
    #[must_use]
    pub fn element_count(&self) -> usize {
        match self {
            CopiedToken::Element => 1,
            CopiedToken::Group { lengths, .. } => lengths.len(),
            CopiedToken::Euclid { count, .. } => *count,
        }
    }
}

/// How the elements `first` to `last` (whole tokens) are written, token by
/// token, for a copy.
///
/// # Errors
///
/// When the line has no such elements, or a function is one the editor
/// does not know.
pub fn copied_tokens(
    target: &Target<'_>,
    first: usize,
    last: usize,
) -> Result<Vec<CopiedToken>, String> {
    let (_, in_text) = line_and_places(target)?;
    let places: &[ElementPlace] = &in_text.places.elements;
    if last >= places.len() || first > last {
        return Err(String::from("no note is selected"));
    }
    let mut tokens: Vec<CopiedToken> = Vec::new();
    let mut index: usize = first;
    while index <= last {
        let place: &ElementPlace = &places[index];
        let bars: &str = &in_text.parts[place.part_index].bars;
        let token_text: &str = bars[place.span.token.clone()].trim();
        let end: usize = token_end(places, index).min(last);
        let after: String = token_text
            .rfind(')')
            .map_or_else(String::new, |close: usize| {
                token_text[close + 1..].to_string()
            });
        match place.span.form {
            ElementForm::Single => tokens.push(CopiedToken::Element),
            ElementForm::Euclid => {
                let open: usize = token_text
                    .rfind(':')
                    .map_or(0, |colon: usize| colon + 1)
                    .min(token_text.find('(').unwrap_or(0));
                let close: usize = token_text.rfind(')').map_or(token_text.len(), |at| at + 1);
                tokens.push(CopiedToken::Euclid {
                    call: token_text[open..close].to_string(),
                    count: end + 1 - index,
                    after,
                });
            }
            ElementForm::InGroup => {
                let (_, prefix) = function_of(token_text)
                    .ok_or_else(|| format!("{token_text} is no function the editor knows"))?;
                let name_start: usize = prefix.len();
                let name_end: usize = token_text.find('(').unwrap_or(token_text.len());
                let lengths: Vec<String> = places[index..=end]
                    .iter()
                    .map(|inner: &ElementPlace| {
                        inner.span.own.as_ref().map_or_else(String::new, |own| {
                            let (_, length, marks) = split_own_text(&bars[own.clone()]);
                            format!("{}{marks}", length.trim_start_matches(':'))
                        })
                    })
                    .collect();
                tokens.push(CopiedToken::Group {
                    name: token_text[name_start..name_end].to_string(),
                    lengths,
                    after,
                });
            }
        }
        index = end + 1;
    }
    Ok(tokens)
}

/// The words a paste writes: `tokens` as copied, with what each element
/// plays taken from `elements` (the copied notes, moved for the line they
/// go into), in order.
///
/// # Errors
///
/// When the tokens and the elements do not match, or an element cannot be
/// written.
pub fn copied_words(
    tokens: &[CopiedToken],
    elements: &[WrittenElement],
    spelling: NoteSpelling,
) -> Result<Vec<String>, String> {
    let sound = |element: &WrittenElement| -> Result<String, String> {
        Ok(match &element.sound {
            WrittenSound::Rest => String::from("r"),
            WrittenSound::FromSource => String::from("?"),
            WrittenSound::Plays(contents) => crate::line_text::contents_text(contents, spelling)
                .map_err(|error| error.to_string())?,
        })
    };
    let mut words: Vec<String> = Vec::new();
    let mut at: usize = 0;
    for token in tokens {
        let count: usize = token.element_count();
        let held: &[WrittenElement] = elements.get(at..at + count).ok_or_else(|| {
            String::from("internal error: the copy's notes and their text do not match")
        })?;
        at += count;
        match token {
            CopiedToken::Element => words.push(element_text(&held[0], spelling)?),
            CopiedToken::Group {
                name,
                lengths,
                after,
            } => {
                let inner: Vec<String> = held
                    .iter()
                    .zip(lengths)
                    .map(|(element, length)| -> Result<String, String> {
                        let contents: String = sound(element)?;
                        Ok(if length.is_empty() {
                            contents
                        } else {
                            format!("{contents}:{length}")
                        })
                    })
                    .collect::<Result<_, String>>()?;
                words.push(format!("{name}({}){after}", inner.join(" ")));
            }
            CopiedToken::Euclid { call, after, .. } => {
                words.push(format!("{}:{call}{after}", sound(&held[0])?));
            }
        }
    }
    Ok(words)
}

/// The kind of function a token is, which says what plain notes take its
/// place when it is removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FunctionKind {
    Triplet,
    Fit,
    Euclid,
}

/// A function token's kind and what is written before its name
/// (`B4:` in `B4:trp(q q q)`, nothing in `trp(B4:q B4:q B4:q)`).
fn function_of(token_text: &str) -> Option<(FunctionKind, &str)> {
    let before: &str = &token_text[..token_text.find('(')?];
    let name_start: usize = before.rfind(':').map_or(0, |colon: usize| colon + 1);
    let kind: FunctionKind = match &before[name_start..] {
        "trp" => FunctionKind::Triplet,
        "euclid" => FunctionKind::Euclid,
        name if name.starts_with("fit") => FunctionKind::Fit,
        _ => return None,
    };
    Some((kind, &before[..name_start]))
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

/// A byte range of a part, as a range in its text line.
fn in_line(in_text: &LineInText, part_index: usize, range: &Range<usize>) -> (usize, Range<usize>) {
    let part = &in_text.parts[part_index];
    (
        part.text_index,
        range.start + part.offset..range.end + part.offset,
    )
}

/// The text of the selected elements, `first` to `last`, as written: each
/// element, or the whole function it is part of, once, in order.
///
/// # Errors
///
/// When the line has no such elements.
pub fn selection_text(target: &Target<'_>, first: usize, last: usize) -> Result<String, String> {
    let (_, in_text) = line_and_places(target)?;
    let places: &[ElementPlace] = in_text
        .places
        .elements
        .get(first..=last)
        .ok_or_else(|| String::from("no note is selected"))?;
    let mut words: Vec<&str> = Vec::new();
    let mut last_token: Option<(usize, Range<usize>)> = None;
    for place in places {
        let token: (usize, Range<usize>) = (place.part_index, place.span.token.clone());
        if last_token.as_ref() == Some(&token) {
            continue;
        }
        words.push(&in_text.parts[place.part_index].bars[place.span.token.clone()]);
        last_token = Some(token);
    }
    Ok(words.join(" "))
}

/// Whether the selected elements, `first` to `last`, are the notes of one
/// function or `euclid`: E then edits the function as text, which must
/// still fit the bar. Otherwise E replaces the selected elements, and the
/// bar is filled with rests or held over full as for any note edit.
///
/// # Errors
///
/// When the line has no such elements.
pub fn selection_is_one_function(
    target: &Target<'_>,
    first: usize,
    last: usize,
) -> Result<bool, String> {
    let (_, in_text) = line_and_places(target)?;
    let places: &[ElementPlace] = in_text
        .places
        .elements
        .get(first..=last)
        .ok_or_else(|| String::from("no note is selected"))?;
    Ok(places.iter().all(|place: &ElementPlace| {
        place.span.form != ElementForm::Single
            && place.part_index == places[0].part_index
            && place.span.token == places[0].span.token
    }))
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

/// Of the elements `after_selection` (line indices, in order), the single
/// rests at the end of the bar.
fn end_rests_of(
    after_selection: &[usize],
    flat: &[&WrittenElement],
    places: &[ElementPlace],
) -> Vec<usize> {
    let mut end_rests: Vec<usize> = after_selection
        .iter()
        .copied()
        .rev()
        .take_while(|index: &usize| {
            flat[*index].sound == WrittenSound::Rest
                && places[*index].span.form == ElementForm::Single
        })
        .collect();
    end_rests.reverse();
    end_rests
}

/// The words of the rests at the end of a bar of `meter`, `rest_ticks` long
/// and running to the bar's end, written on the beat.
fn end_rests_text(
    meter: TimeSignature,
    bar_length_ticks: u64,
    rest_ticks: u64,
    spelling: NoteSpelling,
) -> Result<Vec<String>, String> {
    rests(meter, bar_length_ticks - rest_ticks, bar_length_ticks, 0)?
        .iter()
        .map(|rest| element_text(&rest.written, spelling))
        .collect()
}

/// The song text with elements `first` to `last` replaced by `function`.
/// Inside it go `contents`, as the musician typed them, or, with none, the
/// selected notes as written: they keep their pitches and the function fits
/// their lengths. Like a note, the function takes the time it adds from the
/// rests at the end of the bar, and time it frees joins them. `euclid`
/// spreads the first note's pitch over the whole bar, `hits_and_steps`.
///
/// # Errors
///
/// When the notes are not in one bar, hold a tie, need more time than the
/// rests at the end of the bar give, or the text would not read back.
pub fn wrap_in_function(
    target: &Target<'_>,
    first: usize,
    last: usize,
    function: FunctionName,
    hits_and_steps: Option<(usize, usize)>,
    contents: Option<&str>,
) -> Result<String, String> {
    let (line, in_text) = line_and_places(target)?;
    let spelling: NoteSpelling = spelling_for(target.section, target.track);
    let places: &[ElementPlace] = &in_text.places.elements;
    let bars: Vec<WrittenBar> = written_bars_of_line(line, target.section.bar_meters());
    let flat: Vec<&WrittenElement> = bars.iter().flat_map(|bar| bar.elements.iter()).collect();
    let selected: &[ElementPlace] = places
        .get(first..=last)
        .ok_or_else(|| String::from("no note is selected"))?;
    check_wrappable(selected, &flat[first..=last])?;
    let meters: &vocabulary::bar_meters::BarMeters = target.section.bar_meters();
    let bar_of = |index: usize| -> usize {
        meters
            .bar_at(line.elements()[index].element().start().ticks())
            .0
    };
    let bar_index: usize = bar_of(first);
    let bar_length_ticks: u64 = meters.bar_length_ticks(bar_index);
    let whole_bar: bool = (first == 0 || bar_of(first - 1) != bar_index)
        && (last + 1 >= flat.len() || bar_of(last + 1) != bar_index);
    let words: Vec<String> = match contents {
        Some(typed) => typed_contents(typed, function)?,
        // A function already in the selection is replaced: its notes, as
        // written inside it, go inside the new one.
        None => selection_words(
            &in_text,
            first..=last,
            &flat,
            spelling,
            target.section.bar_meters().meter_of_bar(bar_index),
        )?,
    };
    let (group_text, group_ticks): (String, u64) = group_of(
        &flat[first..=last],
        &words,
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
    replace_in_bar(
        target,
        &Replacement {
            first,
            last,
            text: group_text,
            ticks: group_ticks,
            what: function.word(),
        },
    )
}

/// What replaces elements `first` to `last` of one bar (whole tokens):
/// `text`, which plays `ticks`. `what` names it in a message.
pub(crate) struct Replacement<'w> {
    pub(crate) first: usize,
    pub(crate) last: usize,
    pub(crate) text: String,
    pub(crate) ticks: u64,
    pub(crate) what: &'w str,
}

/// The song text with `replacement` written in place of its elements. Like
/// a note, the replacement takes the time it adds from the rests at the end
/// of the bar, and time it frees joins them, written on the beat.
///
/// # Errors
///
/// When it needs more time than the rests at the end of the bar give, or
/// the text would not read back.
pub(crate) fn replace_in_bar(
    target: &Target<'_>,
    replacement: &Replacement<'_>,
) -> Result<String, String> {
    let Replacement {
        first, last, ticks, ..
    } = *replacement;
    let (line, in_text) = line_and_places(target)?;
    let spelling: NoteSpelling = spelling_for(target.section, target.track);
    let places: &[ElementPlace] = &in_text.places.elements;
    let bars: Vec<WrittenBar> = written_bars_of_line(line, target.section.bar_meters());
    let flat: Vec<&WrittenElement> = bars.iter().flat_map(|bar| bar.elements.iter()).collect();
    let selected: &[ElementPlace] = places
        .get(first..=last)
        .ok_or_else(|| String::from("no note is selected"))?;
    let meters: &vocabulary::bar_meters::BarMeters = target.section.bar_meters();
    let (bar_index, _) = meters.bar_at(line.elements()[first].element().start().ticks());
    let bar_length_ticks: u64 = meters.bar_length_ticks(bar_index);
    let bar_elements: Vec<usize> = (0..flat.len())
        .filter(|index| {
            meters
                .bar_at(line.elements()[*index].element().start().ticks())
                .0
                == bar_index
        })
        .collect();
    let selected_ticks: u64 = flat[first..=last]
        .iter()
        .map(|element| element.length_ticks)
        .sum();
    let group_ticks: u64 = ticks;
    // The rests at the end of the bar, after the selection (Editor Cheat
    // Sheet, "What the bar does").
    let after_selection: Vec<usize> = bar_elements
        .iter()
        .copied()
        .filter(|index: &usize| *index > last)
        .collect();
    let end_rests: Vec<usize> = end_rests_of(&after_selection, &flat, places);
    let end_rests_ticks: u64 = end_rests
        .iter()
        .map(|index| flat[*index].length_ticks)
        .sum();
    // The rests at the end after the wrap: ticks = end rests + selected −
    // function; the function may use all of those rests and no more.
    let Some(new_end_rests_ticks) = (end_rests_ticks + selected_ticks).checked_sub(group_ticks)
    else {
        return Err(format!(
            "{} would make bar {} longer than its meter by {}, more than the rests at the end of \
             the bar give. Shorten or delete a note after it first",
            replacement.what,
            bar_index + 1,
            song_text::length_words::describe_length(
                group_ticks - selected_ticks - end_rests_ticks
            )
            .description
        ));
    };
    let start: usize = selected[0].span.token.start;
    let end: usize = selected[selected.len() - 1].span.token.end;
    let (text_index, range) = in_line(&in_text, selected[0].part_index, &(start..end));
    let mut edits: Vec<TextEdit> = vec![TextEdit {
        text_index,
        range,
        text: replacement.text.clone(),
    }];
    let end_rests_words: Vec<String> = end_rests_text(
        target.section.bar_meters().meter_of_bar(bar_index),
        bar_length_ticks,
        new_end_rests_ticks,
        spelling,
    )?;
    edits.push(end_rests_edit(
        &in_text,
        places,
        &end_rests,
        after_selection.last().copied().unwrap_or(last),
        &end_rests_words,
    ));
    let new_text: String = apply_edits(target.text, edits)?;
    check_other_bars(target, &new_text, &bars, bar_index)?;
    Ok(new_text)
}

/// The edit that writes the rests at the end of a bar again as `rests`: in
/// place of the rests `end_rests`, or, with none, after the bar's last
/// element, `last_of_bar`. With no rests left the old ones go, with the
/// space before them.
fn end_rests_edit(
    in_text: &LineInText,
    places: &[ElementPlace],
    end_rests: &[usize],
    last_of_bar: usize,
    rests: &[String],
) -> TextEdit {
    let (part_index, range): (usize, Range<usize>) =
        if let (Some(first), Some(last)) = (end_rests.first(), end_rests.last()) {
            (
                places[*first].part_index,
                places[*first].span.token.start..places[*last].span.token.end,
            )
        } else {
            let end: usize = places[last_of_bar].span.token.end;
            (places[last_of_bar].part_index, end..end)
        };
    let bars: &str = &in_text.parts[part_index].bars;
    let (range, text): (Range<usize>, String) = if rests.is_empty() {
        // The space before the old rests goes with them.
        (
            bars[..range.start].trim_end().len()..range.end,
            String::new(),
        )
    } else if range.is_empty() {
        (range, format!(" {}", rests.join(" ")))
    } else {
        (range, rests.join(" "))
    };
    let (text_index, range) = in_line(in_text, part_index, &range);
    TextEdit {
        text_index,
        range,
        text,
    }
}

/// Whether the selected notes can be wrapped: notes of one bar, none tied.
/// A function among them is replaced by the new one.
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
    if notes.iter().any(|element| element.tied_to_next) {
        return Err(String::from(
            "a tie cannot stand inside a function. Take the tie off first (~)",
        ));
    }
    Ok(())
}

/// The function's text with `words`, the selected notes as written, inside,
/// and how long it plays.
fn group_of(
    notes: &[&WrittenElement],
    words: &[String],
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
            WrittenSound::FromSource => String::from("?"),
            WrittenSound::Plays(contents) => crate::line_text::contents_text(contents, spelling)
                .map_err(|error| error.to_string())?,
        };
        return Ok((
            format!("{contents}:euclid({hits},{steps})"),
            bar_length_ticks,
        ));
    }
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

/// The elements `range` of the line as written, for a new function to hold:
/// a note written by itself as it stands, the notes of a function as
/// written inside it (with what is written before the function's name, as
/// `B4:` in `B4:trp(q q q)`, given to each that writes only a length), and
/// a euclid's notes as the plain notes that take its place when removed.
fn selection_words(
    in_text: &LineInText,
    range: std::ops::RangeInclusive<usize>,
    flat: &[&WrittenElement],
    spelling: NoteSpelling,
    meter: TimeSignature,
) -> Result<Vec<String>, String> {
    let places: &[ElementPlace] = &in_text.places.elements;
    let mut words: Vec<String> = Vec::new();
    let mut index: usize = *range.start();
    while index <= *range.end() {
        let place: &ElementPlace = &places[index];
        let token_text: &str = &in_text.parts[place.part_index].bars[place.span.token.clone()];
        match place.span.form {
            ElementForm::Single => {
                words.push(element_text(flat[index], spelling)?);
                index += 1;
            }
            ElementForm::InGroup => {
                let prefix: &str = function_of(token_text).map_or("", |(_, prefix)| prefix);
                let own_text: String = match &place.span.own {
                    Some(own) => {
                        let own: &str = &in_text.parts[place.part_index].bars[own.clone()];
                        if own.contains(':') || prefix.is_empty() {
                            own.to_string()
                        } else {
                            format!("{prefix}{own}")
                        }
                    }
                    None => element_text(flat[index], spelling)?,
                };
                words.push(own_text);
                index += 1;
            }
            ElementForm::Euclid => {
                let end: usize = token_end(places, index);
                // A euclid fills its bar, so it starts on the bar's first beat.
                words.extend(plain_notes_for(
                    FunctionKind::Euclid,
                    &flat[index..=end],
                    0,
                    meter,
                    spelling,
                )?);
                index = end + 1;
            }
        }
    }
    Ok(words)
}

/// The notes typed for inside a function's parentheses, as one word.
///
/// # Errors
///
/// When nothing was typed.
fn typed_contents(typed: &str, function: FunctionName) -> Result<Vec<String>, String> {
    let trimmed: &str = typed.trim();
    if trimmed.is_empty() {
        return Err(format!(
            "{} needs notes inside its parentheses",
            function.word()
        ));
    }
    Ok(vec![trimmed.to_string()])
}

/// What a fit function would hold for the selected elements, `first` to
/// `last`, as written (`B4:e B4:e B4:e`): the text the `(` field for a fit
/// opens with, for the musician to change.
///
/// # Errors
///
/// When the line has no such elements, or an element cannot be written.
pub fn function_contents_text(
    target: &Target<'_>,
    first: usize,
    last: usize,
) -> Result<String, String> {
    let (line, in_text) = line_and_places(target)?;
    let spelling: NoteSpelling = spelling_for(target.section, target.track);
    let bars: Vec<WrittenBar> = written_bars_of_line(line, target.section.bar_meters());
    let flat: Vec<&WrittenElement> = bars.iter().flat_map(|bar| bar.elements.iter()).collect();
    if last >= flat.len() || first > last {
        return Err(String::from("no note is selected"));
    }
    let (bar_index, _) = target
        .section
        .bar_meters()
        .bar_at(line.elements()[first].element().start().ticks());
    Ok(selection_words(
        &in_text,
        first..=last,
        &flat,
        spelling,
        target.section.bar_meters().meter_of_bar(bar_index),
    )?
    .join(" "))
}

/// The index of the last element of the token element `index` is in.
fn token_end(places: &[ElementPlace], index: usize) -> usize {
    let same = |other: &ElementPlace| -> bool {
        other.part_index == places[index].part_index && other.span.token == places[index].span.token
    };
    places[index..]
        .iter()
        .take_while(|other: &&ElementPlace| same(other))
        .count()
        + index
        - 1
}

/// The plain notes that take a removed function's place: the same time, so
/// the bar keeps its length, with the function's pitches as far as plain
/// notes allow (EFS-5.15). A triplet becomes the two plain notes it stands
/// for, with its first two pitches (`trp(C4:q D4:q E4:q)` → `C4:q D4:q`); a
/// euclid its hits, each lasting until the next (`C4:q. C4:q. C4:q`); a fit,
/// or a triplet or euclid whose notes have no plain value, one note of its
/// first pitch for its whole time, tied on the beat where one value cannot
/// hold it. A function that starts with a rest becomes rests.
/// `offset_ticks` is where the function starts in its bar of `meter`.
fn plain_notes_for(
    kind: FunctionKind,
    elements: &[&WrittenElement],
    offset_ticks: u64,
    meter: TimeSignature,
    spelling: NoteSpelling,
) -> Result<Vec<String>, String> {
    let first: &WrittenElement = elements
        .first()
        .ok_or_else(|| String::from("internal error: a function with no notes"))?;
    let total_ticks: u64 = elements.iter().map(|element| element.length_ticks).sum();
    let note = |from: &WrittenElement, length_ticks: u64, tied_to_next: bool| -> WrittenElement {
        WrittenElement {
            sound: from.sound.clone(),
            length_ticks,
            marks: from.marks,
            tied_to_next,
            octave_shift_octaves: from.octave_shift_octaves,
        }
    };
    let words_of = |notes: &[WrittenElement]| -> Result<Vec<String>, String> {
        notes
            .iter()
            .map(|written: &WrittenElement| element_text(written, spelling))
            .collect()
    };
    if first.sound == WrittenSound::Rest && kind != FunctionKind::Euclid {
        return words_of(
            &rests(meter, offset_ticks, offset_ticks + total_ticks, 0)?
                .into_iter()
                .map(|rest| rest.written)
                .collect::<Vec<WrittenElement>>(),
        );
    }
    let written_out: Option<Vec<WrittenElement>> = match kind {
        // Three triplet notes of value v play in the time of two v.
        FunctionKind::Triplet => total_ticks
            .is_multiple_of(2)
            .then(|| NoteValue::from_ticks(total_ticks / 2))
            .flatten()
            .map(|_| {
                let second: &WrittenElement = elements.get(1).copied().unwrap_or(first);
                vec![
                    note(first, total_ticks / 2, false),
                    note(second, total_ticks / 2, false),
                ]
            }),
        FunctionKind::Euclid => {
            // Each hit lasts until the next; a rest before the first hit
            // stays a rest.
            let mut hits: Vec<WrittenElement> = Vec::new();
            for element in elements {
                match hits.last_mut() {
                    Some(hit) if element.sound == WrittenSound::Rest => {
                        hit.length_ticks += element.length_ticks;
                    }
                    _ => hits.push(note(element, element.length_ticks, false)),
                }
            }
            hits.iter()
                .all(|hit| NoteValue::from_ticks(hit.length_ticks).is_some())
                .then_some(hits)
        }
        FunctionKind::Fit => None,
    };
    if let Some(notes) = written_out {
        return words_of(&notes);
    }
    // One note for the whole time, tied on the beat where one value cannot
    // hold it.
    let pieces: Vec<u64> = if NoteValue::from_ticks(total_ticks).is_some() {
        vec![total_ticks]
    } else {
        crate::bar_fill::rests_in_bar(meter, offset_ticks, offset_ticks + total_ticks)?
    };
    let count: usize = pieces.len();
    words_of(
        &pieces
            .iter()
            .enumerate()
            .map(|(position, length_ticks)| note(first, *length_ticks, position + 1 < count))
            .collect::<Vec<WrittenElement>>(),
    )
}

/// Whether the selected elements, `first` to `last`, include a note of a
/// function or euclid: then the `(` chooser offers `remove`.
///
/// # Errors
///
/// When the line has no such elements.
pub fn selection_has_function(
    target: &Target<'_>,
    first: usize,
    last: usize,
) -> Result<bool, String> {
    let (_, in_text) = line_and_places(target)?;
    Ok(in_text
        .places
        .elements
        .get(first..=last)
        .ok_or_else(|| String::from("no note is selected"))?
        .iter()
        .any(|place: &ElementPlace| place.span.form != ElementForm::Single))
}

/// `(` then remove: each function the selected elements, `first` to `last`,
/// reach into is taken out, and plain notes take its place
/// (`plain_notes_for`). The bar keeps its length. Returns the new text and
/// how many functions were removed.
///
/// # Errors
///
/// When no selected element is in a function, or the text would not read
/// back.
pub fn remove_functions(
    target: &Target<'_>,
    first: usize,
    last: usize,
) -> Result<(String, usize), String> {
    let (line, in_text) = line_and_places(target)?;
    let spelling: NoteSpelling = spelling_for(target.section, target.track);
    let bars: Vec<WrittenBar> = written_bars_of_line(line, target.section.bar_meters());
    let flat: Vec<&WrittenElement> = bars.iter().flat_map(|bar| bar.elements.iter()).collect();
    let places: &[ElementPlace] = &in_text.places.elements;
    if last >= places.len() || first > last {
        return Err(String::from("no note is selected"));
    }
    let mut edits: Vec<TextEdit> = Vec::new();
    let mut index: usize = first;
    while index <= last {
        let place: &ElementPlace = &places[index];
        if place.span.form == ElementForm::Single {
            index += 1;
            continue;
        }
        // The whole function, from its first element.
        let mut start: usize = index;
        while start > 0
            && places[start - 1].part_index == place.part_index
            && places[start - 1].span.token == place.span.token
        {
            start -= 1;
        }
        let end: usize = token_end(places, index);
        let token_text: &str = &in_text.parts[place.part_index].bars[place.span.token.clone()];
        let kind: FunctionKind = if place.span.form == ElementForm::Euclid {
            FunctionKind::Euclid
        } else {
            function_of(token_text)
                .map(|(kind, _)| kind)
                .ok_or_else(|| format!("{token_text} is no function the editor knows"))?
        };
        let (bar_index, offset_ticks) = target
            .section
            .bar_meters()
            .bar_at(line.elements()[start].element().start().ticks());
        let words: Vec<String> = plain_notes_for(
            kind,
            &flat[start..=end],
            offset_ticks,
            target.section.bar_meters().meter_of_bar(bar_index),
            spelling,
        )?;
        let (text_index, range) = in_line(&in_text, place.part_index, &place.span.token);
        // A token's range may take in the spaces round it (a euclid's, the
        // one before the barline); they stay.
        let trimmed_start: &str = token_text.trim_start();
        let leading: &str = &token_text[..token_text.len() - trimmed_start.len()];
        let trailing: &str = &trimmed_start[trimmed_start.trim_end().len()..];
        edits.push(TextEdit {
            text_index,
            range,
            text: format!("{leading}{}{trailing}", words.join(" ")),
        });
        index = end + 1;
    }
    if edits.is_empty() {
        return Err(String::from("no function is selected"));
    }
    let count: usize = edits.len();
    Ok((apply_edits(target.text, edits)?, count))
}

/// Reads `new_text` and checks every bar of the target's line but
/// `changed_bar` is as it was.
fn check_other_bars(
    target: &Target<'_>,
    new_text: &str,
    bars: &[WrittenBar],
    changed_bar: usize,
) -> Result<(), String> {
    let place: SectionPlace = SectionPlace::of(target.song, target.section)
        .ok_or_else(|| String::from("internal error: the section is not in the song"))?;
    let song = read_song("edit", new_text).map_err(|messages: Vec<String>| {
        eprintln!("Not wrapped; the song would read: {}", messages.join("; "));
        format!("the song would not accept it: {}", messages.join(" "))
    })?;
    let section: &Section = place
        .in_song(&song)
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
