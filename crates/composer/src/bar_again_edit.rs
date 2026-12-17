//! The one-bar repeat sign in the Section Editor (Editor Keys Cheat Sheet,
//! "Repeats"): B / writes the selected bars of the selected line as `%`, so
//! each plays the bar before it again; R on a `%` bar writes its notes out
//! again. Only those bars' text changes; their tempo marks and repeat signs
//! stay. The song reader refuses a `%` with no bar before it, and the
//! session reads the text back before keeping it.

use std::collections::BTreeSet;

use song_text::bar_again::BAR_AGAIN;
use song_text::line_places::{BarPlace, ElementPlace};
use song_text::rhythm_bar::ElementForm;
use vocabulary::song::Line;

use crate::line_bars::written_bars_of_line;
use crate::line_edit::{LineInText, TextEdit, apply_edits, element_text};
use crate::line_text::{WrittenBar, WrittenElement};
use crate::session_music::{FIRST_LAYER, Target, line_of, spelling_for};
use crate::work_music::rhythm_line_in_text;

/// The written bars that bars `first` to `last` (as played) are.
fn written_bars(
    in_text: &LineInText,
    first: usize,
    last: usize,
) -> Result<BTreeSet<usize>, String> {
    (first..=last)
        .map(|played: usize| {
            in_text
                .places
                .played_bars
                .get(played)
                .copied()
                .ok_or_else(|| format!("bar {} is not in the section", played + 1))
        })
        .collect()
}

/// A bar's content (its elements, without a tempo mark or repeat signs)
/// replaced by `text`.
fn content_edit(in_text: &LineInText, bar: &BarPlace, text: String) -> TextEdit {
    let offset: usize = in_text.parts[bar.part_index].offset;
    TextEdit {
        text_index: in_text.parts[bar.part_index].text_index,
        range: bar.content.start + offset..bar.content.end + offset,
        text,
    }
}

/// The song text with bars `first` to `last` (as played) of the target's
/// line written `%`. An element right after them that repeats with `/`
/// what came before is written out in full, so it keeps sounding as it did.
///
/// # Errors
///
/// When the bars are not in the line or the text cannot be matched to it.
pub fn bars_again_text(target: &Target<'_>, first: usize, last: usize) -> Result<String, String> {
    let in_text: LineInText = rhythm_line_in_text(target)?;
    let chosen: BTreeSet<usize> = written_bars(&in_text, first, last)?;
    let mut edits: Vec<TextEdit> = Vec::new();
    for written_bar in &chosen {
        let bar: &BarPlace = &in_text.places.bars[*written_bar];
        if bar.bar_again_of.is_none() {
            edits.push(content_edit(&in_text, bar, format!(" {BAR_AGAIN} ")));
        }
        let next: usize = written_bar + 1;
        if !chosen.contains(&next)
            && let Some(edit) = pinned_first_element(target, &in_text, next)?
        {
            edits.push(edit);
        }
    }
    if edits.is_empty() {
        return Err(String::from(
            "the selected bars already play the bar before them",
        ));
    }
    apply_edits(target.text, edits)
}

/// The first element of written bar `written_bar` written out in full when
/// it takes what it plays (`/`) or its length from the element before;
/// `None` when it needs nothing, or the bar is written `%` itself.
fn pinned_first_element(
    target: &Target<'_>,
    in_text: &LineInText,
    written_bar: usize,
) -> Result<Option<TextEdit>, String> {
    let Some(index) = in_text
        .places
        .elements
        .iter()
        .position(|place: &ElementPlace| place.written_bar == written_bar)
    else {
        return Ok(None);
    };
    let place: &ElementPlace = &in_text.places.elements[index];
    if place.span.form != ElementForm::Single
        || (place.span.writes_length && !place.span.plays_same)
    {
        return Ok(None);
    }
    let line: &Line =
        line_of(target.section, target.track.name(), FIRST_LAYER).ok_or_else(|| {
            format!(
                "internal error: \"{}\" has no line in section \"{}\"",
                target.track.name(),
                target.section.name()
            )
        })?;
    let element: WrittenElement = written_bars_of_line(line, target.section.bar_meters())
        .into_iter()
        .flat_map(|bar: WrittenBar| bar.elements)
        .nth(index)
        .ok_or_else(|| String::from("internal error: an element is missing"))?;
    let offset: usize = in_text.parts[place.part_index].offset;
    Ok(Some(TextEdit {
        text_index: in_text.parts[place.part_index].text_index,
        range: place.span.token.start + offset..place.span.token.end + offset,
        text: element_text(&element, spelling_for(target.section, target.track))?,
    }))
}

/// The song text with each bar written `%` among bars `first` to `last` (as
/// played) of the target's line written out: the text of the bar it plays
/// in its place, which the song reader reads just as it read the `%`.
///
/// # Errors
///
/// When none of the bars is written `%`, or the text cannot be matched to
/// the line.
pub fn bars_written_out_text(
    target: &Target<'_>,
    first: usize,
    last: usize,
) -> Result<String, String> {
    let in_text: LineInText = rhythm_line_in_text(target)?;
    let mut edits: Vec<TextEdit> = Vec::new();
    for written_bar in written_bars(&in_text, first, last)? {
        let bar: &BarPlace = &in_text.places.bars[written_bar];
        let Some(played) = bar.bar_again_of else {
            continue;
        };
        let source: &BarPlace = &in_text.places.bars[played];
        let notes: String =
            in_text.parts[source.part_index].bars[source.content.clone()].to_string();
        edits.push(content_edit(&in_text, bar, notes));
    }
    if edits.is_empty() {
        return Err(String::from("no selected bar is written %"));
    }
    apply_edits(target.text, edits)
}
