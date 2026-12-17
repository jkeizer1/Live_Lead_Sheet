//! Where each element of a song line is written: for an editor that changes
//! one element, one bar or one repeat sign and leaves the rest of the line,
//! its functions, repeat signs and tempo marks, as the musician wrote them.
//!
//! The line is read as the loader reads it (`song_line::build_line`): the
//! bars of a repeat group are read once for each time they play, so the
//! elements here are the line's elements, in the same order, each pointing
//! at the text it was read from. A bar played twice points twice at the
//! same text.

use std::ops::Range;

use vocabulary::bar_meters::BarMeters;
use vocabulary::time_signature::TimeSignature;

use crate::bar_again::BAR_AGAIN;
use crate::meter_mark_text::meter_mark_length;
use crate::repeat_signs::PLAYS_WITHOUT_NUMBER;
use crate::rhythm_bar::{BarElement, BarNotation, ElementSpan, LineCarry, parse_bar_spans};
use crate::song_line::BarsText;

/// A bar as written: the text between its barlines, in one text line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarPlace {
    /// Which of the line's text lines (`parts`) it is written in.
    pub part_index: usize,
    /// Byte range in the part's text of everything between the barlines,
    /// without the `%` of a repeat sign.
    pub between_barlines: Range<usize>,
    /// Byte range of the meter and tempo marks at its start (`meter 5/4
    /// tempo 90 beats/min`); empty when it has none.
    pub marks: Range<usize>,
    /// Byte range of its elements: `between_barlines` without the repeat
    /// signs and the marks at its start.
    pub content: Range<usize>,
    /// The repeat group it is in, as an index into `LinePlaces::groups`.
    pub repeat_group: Option<usize>,
    /// For a bar written `%`, the one-bar repeat sign, the written bar whose
    /// notes it plays again: the last bar written out before it.
    pub bar_again_of: Option<usize>,
}

/// A repeat group as written: `|%3 … %|`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatGroup {
    pub part_index: usize,
    /// Byte range of the opening sign's `%` and its number (`%3`); the `|`
    /// before it is the barline.
    pub opening: Range<usize>,
    /// Byte range of the closing sign's `%`.
    pub closing: Range<usize>,
    /// Written bars, as indices into `LinePlaces::bars`.
    pub first_bar: usize,
    pub last_bar: usize,
    pub plays: u32,
}

/// An element of the line and where it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementPlace {
    /// The written bar it is read from, an index into `LinePlaces::bars`.
    pub written_bar: usize,
    pub part_index: usize,
    /// Byte ranges in the part's text.
    pub span: ElementSpan,
    pub element: BarElement,
}

/// Every bar and element of a line, and where each is written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinePlaces {
    /// The bars as written, in the order of the text.
    pub bars: Vec<BarPlace>,
    /// For each bar of the line as played (repeat groups written out), the
    /// written bar it is.
    pub played_bars: Vec<usize>,
    /// The line's elements in order, as the loader reads them.
    pub elements: Vec<ElementPlace>,
    pub groups: Vec<RepeatGroup>,
}

impl LinePlaces {
    /// The written bar whose text bar `played` (as played) plays: its own,
    /// or for a bar written `%` the bar it plays again.
    #[must_use]
    pub fn text_bar(&self, played: usize) -> Option<usize> {
        let written: usize = *self.played_bars.get(played)?;
        Some(self.bars.get(written)?.bar_again_of.unwrap_or(written))
    }

    /// Whether bar `played` (as played) is written `%`.
    #[must_use]
    pub fn is_bar_again(&self, played: usize) -> bool {
        self.played_bars
            .get(played)
            .and_then(|written: &usize| self.bars.get(*written))
            .is_some_and(|bar: &BarPlace| bar.bar_again_of.is_some())
    }
}

/// The repeat signs at the edges of a bar's text: `%3` at its start opens a
/// group, `%` at its end closes one.
struct BarEdges {
    opening: Option<(Range<usize>, u32)>,
    closing: Option<Range<usize>>,
    inside: Range<usize>,
}

fn bar_edges(text: &str, between: Range<usize>) -> Result<BarEdges, String> {
    let segment: &str = &text[between.clone()];
    let mut inside: Range<usize> = between.clone();
    let mut opening: Option<(Range<usize>, u32)> = None;
    if let Some(after_sign) = segment.strip_prefix('%') {
        let digits_length: usize = after_sign
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(after_sign.len());
        let digits: &str = &after_sign[..digits_length];
        let plays: u32 = if digits.is_empty() {
            PLAYS_WITHOUT_NUMBER
        } else {
            digits
                .parse::<u32>()
                .map_err(|_| format!("the repeat sign %{digits} is not a number of plays"))?
        };
        let sign_end: usize = between.start + 1 + digits_length;
        opening = Some((between.start..sign_end, plays));
        inside.start = sign_end;
    }
    let mut closing: Option<Range<usize>> = None;
    if text[inside.clone()].ends_with('%') {
        closing = Some(inside.end - 1..inside.end);
        inside.end -= 1;
    }
    Ok(BarEdges {
        opening,
        closing,
        inside,
    })
}

/// The bytes a tempo mark at the start of `text` takes (`tempo 130
/// beats/min`, `tempo 110 ramp_to 130 beats/min 2_bars`), leading space
/// included; 0 when the bar starts with none. The loader has checked the
/// mark, so only its words are counted here.
fn tempo_mark_length(text: &str) -> usize {
    let mut words: Vec<(usize, &str)> = Vec::new();
    let mut position: usize = 0;
    for word in text.split_whitespace().take(6) {
        let start: usize = position + text[position..].find(word).unwrap_or(0);
        position = start + word.len();
        words.push((position, word));
    }
    match words.as_slice() {
        [(_, "tempo"), _, (_, "ramp_to"), _, _, (end, _), ..] | [(_, "tempo"), _, (end, _), ..] => {
            *end
        }
        _ => 0,
    }
}

/// The places of every bar and element of a song line written over
/// `parts`, read with `bar_meters` (a voice layer or cue line: one whose
/// elements write their lengths).
///
/// # Errors
///
/// What the loader would report about the line; a line that loads always
/// has its places.
pub fn line_places(parts: &[BarsText], bar_meters: &BarMeters) -> Result<LinePlaces, String> {
    let mut places: LinePlaces = bar_layout(parts)?;
    let mut carry: LineCarry = LineCarry::start_of_line();
    for (bar_index, written) in places.played_bars.clone().into_iter().enumerate() {
        // A bar written `%` is read from the text of the bar it plays again.
        let written: usize = places.bars[written].bar_again_of.unwrap_or(written);
        let bar: &BarPlace = &places.bars[written];
        let text: &str = &parts[bar.part_index].text[bar.content.clone()];
        let meter: TimeSignature = bar_meters.meter_of_bar(bar_index);
        let spanned: Vec<(BarElement, ElementSpan)> = parse_bar_spans(
            text,
            bar_index + 1,
            meter,
            BarNotation::SongLine,
            &mut carry,
        )?;
        let shift = |range: Range<usize>| -> Range<usize> {
            range.start + bar.content.start..range.end + bar.content.start
        };
        for (element, span) in spanned {
            places.elements.push(ElementPlace {
                written_bar: written,
                part_index: bar.part_index,
                span: ElementSpan {
                    token: shift(span.token),
                    own: span.own.map(shift),
                    ..span
                },
                element,
            });
        }
    }
    Ok(places)
}

/// The bars and repeat groups of a line of any kind (a sample source or
/// dynamics line too), without reading its elements: `elements` is empty.
///
/// # Errors
///
/// When a repeat sign is not closed, or closes a group not opened.
pub fn bar_layout(parts: &[BarsText]) -> Result<LinePlaces, String> {
    let mut places: LinePlaces = LinePlaces::default();
    for (part_index, part) in parts.iter().enumerate() {
        read_part(part_index, part.text, &mut places)?;
    }
    // The bars as played: a group's bars once for each time it plays.
    let mut written_bar: usize = 0;
    while written_bar < places.bars.len() {
        match places.bars[written_bar].repeat_group {
            Some(group_index) if places.groups[group_index].first_bar == written_bar => {
                let group: &RepeatGroup = &places.groups[group_index];
                for _ in 0..group.plays {
                    places.played_bars.extend(group.first_bar..=group.last_bar);
                }
                written_bar = group.last_bar + 1;
            }
            _ => {
                places.played_bars.push(written_bar);
                written_bar += 1;
            }
        }
    }
    Ok(places)
}

/// The bars and repeat groups of one text line of the line.
fn read_part(part_index: usize, text: &str, places: &mut LinePlaces) -> Result<(), String> {
    let mut barlines: Vec<usize> = Vec::new();
    let mut inside_quotes: bool = false;
    for (position, character) in text.char_indices() {
        match character {
            '"' => inside_quotes = !inside_quotes,
            '|' if !inside_quotes => barlines.push(position),
            _ => {}
        }
    }
    let mut open_group: Option<usize> = None;
    for pair in barlines.windows(2) {
        let between: Range<usize> = pair[0] + 1..pair[1];
        let edges: BarEdges = bar_edges(text, between.clone())?;
        let bar_index: usize = places.bars.len();
        if let Some((opening, plays)) = edges.opening {
            places.groups.push(RepeatGroup {
                part_index,
                opening,
                closing: 0..0,
                first_bar: bar_index,
                last_bar: bar_index,
                plays,
            });
            open_group = Some(places.groups.len() - 1);
        }
        // A meter mark comes first, then a tempo mark.
        let meter_length: usize = meter_mark_length(&text[edges.inside.clone()]);
        let tempo_length: usize =
            tempo_mark_length(&text[edges.inside.start + meter_length..edges.inside.end]);
        let marks_end: usize = edges.inside.start + meter_length + tempo_length;
        let content: Range<usize> = marks_end..edges.inside.end;
        // `%` alone plays the last bar written out again; a `%` bar before
        // it points on to that bar. The loader refuses one with no bar
        // before it, so a line that loads has one.
        let bar_again_of: Option<usize> = if text[content.clone()].trim() == BAR_AGAIN {
            places
                .bars
                .last()
                .map(|before: &BarPlace| before.bar_again_of.unwrap_or(bar_index - 1))
        } else {
            None
        };
        places.bars.push(BarPlace {
            part_index,
            between_barlines: between,
            marks: edges.inside.start..marks_end,
            content,
            repeat_group: open_group,
            bar_again_of,
        });
        if let Some(closing) = edges.closing {
            let Some(group_index) = open_group.take() else {
                return Err(String::from(
                    "a repeat sign %| closes a group that was not opened",
                ));
            };
            let group: &mut RepeatGroup = &mut places.groups[group_index];
            group.closing = closing;
            group.last_bar = bar_index;
        }
    }
    if open_group.is_some() {
        return Err(String::from(
            "a repeat sign |% is opened and not closed on its text line",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rhythm_bar::ElementForm;

    fn four_four() -> BarMeters {
        BarMeters::uniform(TimeSignature::new(4, 4).unwrap())
    }

    const SONG: &str = include_str!("../../../songs_canonical/line_places/line_places.song");

    /// The bars of the Bass line in section `section`, from its first `|`,
    /// with the file line number they are on.
    fn case_bars(section: &str) -> (usize, &'static str) {
        let heading: String = format!("section \"{section}\"");
        let mut in_section: bool = false;
        for (index, file_line) in SONG.lines().enumerate() {
            if file_line.starts_with("section ") {
                in_section = file_line.starts_with(&heading);
            } else if in_section && file_line.trim_start().starts_with("line \"Bass\"") {
                let bars_start: usize = file_line.find('|').unwrap();
                return (index + 1, &file_line[bars_start..]);
            }
        }
        panic!("no Bass line in section \"{section}\"");
    }

    fn places_of(text: &str, line_number: usize) -> LinePlaces {
        let parts: [BarsText; 1] = [BarsText { line_number, text }];
        line_places(&parts, &four_four()).unwrap()
    }

    #[test]
    fn the_case_song_reads() {
        crate::song_file::parse_song("line_places.song", SONG).unwrap();
    }

    fn own_texts<'a>(text: &'a str, places: &LinePlaces) -> Vec<&'a str> {
        places
            .elements
            .iter()
            .map(|place: &ElementPlace| place.span.own.clone().map_or("-", |own| &text[own]))
            .collect()
    }

    #[test]
    fn single_elements_point_at_their_own_text() {
        let (line_number, text): (usize, &str) = case_bars("Single");
        let places: LinePlaces = places_of(text, line_number);
        assert_eq!(
            own_texts(text, &places),
            vec!["C2:q", "G2:q", "G2:q", "r:q", "D2:w"]
        );
        assert!(places.elements.iter().all(|place| place.span.writes_length));
        assert_eq!(places.elements[4].written_bar, 1);
    }

    #[test]
    fn a_repeat_group_is_read_once_for_each_play() {
        let (line_number, text): (usize, &str) = case_bars("Repeated");
        let places: LinePlaces = places_of(text, line_number);
        assert_eq!(places.played_bars, vec![0, 1, 0, 1, 2]);
        assert_eq!(places.elements.len(), 5);
        assert_eq!(places.elements[2].span.token, places.elements[0].span.token);
        assert_eq!(&text[places.groups[0].opening.clone()], "%");
        assert_eq!(&text[places.groups[0].closing.clone()], "%");
    }

    #[test]
    fn group_elements_point_inside_the_group() {
        let (line_number, text): (usize, &str) = case_bars("Group");
        let places: LinePlaces = places_of(text, line_number);
        assert_eq!(
            own_texts(text, &places),
            vec!["C2:q", "E2:q", "G2:q", "G2:h", "q", "q", "q", "q", "q", "q"]
        );
        assert_eq!(places.elements[0].span.form, ElementForm::InGroup);
        assert_eq!(places.elements[7].span.form, ElementForm::InGroup);
    }

    #[test]
    fn a_tempo_mark_is_not_an_element() {
        let (line_number, text): (usize, &str) = case_bars("Tempo");
        let places: LinePlaces = places_of(text, line_number);
        assert_eq!(own_texts(text, &places), vec!["C2:w", "G2:w"]);
    }

    #[test]
    fn a_bar_again_points_at_the_bar_it_plays() {
        let (line_number, text): (usize, &str) = case_bars("Again");
        let places: LinePlaces = places_of(text, line_number);
        // Bars 2 and 3 are written `%` and play bar 1's notes.
        assert_eq!(places.played_bars, vec![0, 1, 2, 3]);
        assert_eq!(
            (0..4)
                .map(|played: usize| places.is_bar_again(played))
                .collect::<Vec<bool>>(),
            vec![false, true, true, false]
        );
        assert_eq!(places.text_bar(2), Some(0));
        assert_eq!(
            own_texts(text, &places),
            vec!["C2:h", "G2:h", "C2:h", "G2:h", "C2:h", "G2:h", "D2:w"]
        );
        assert_eq!(places.elements[4].written_bar, 0);
    }
}
