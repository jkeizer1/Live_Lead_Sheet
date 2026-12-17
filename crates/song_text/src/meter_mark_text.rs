//! The meter mark at the start of a bar of the lead line: `meter 5/4`, or
//! a pattern of meters the bars take in turn, `meter 4/4 3/4` (Song
//! Notation, section 5, "Meter marks on the lead line"). The meter or
//! pattern applies from that bar until the next mark or the end of the
//! section; inside repeat signs, to the repeat's last bar at most.

use vocabulary::bar_meters::BarMeters;
use vocabulary::time_signature::TimeSignature;

use crate::line_places::{LinePlaces, bar_layout};
use crate::rhythm_bar::split_at_barlines;
use crate::song_line::{BarsText, LineError};
use crate::text_line::{is_meter_figures, parse_meter};

const EXAMPLE: &str = "e.g. | meter 5/4 I:w I:q |, or a pattern, | meter 4/4 3/4 I:w |";

/// The bytes a meter mark at the start of `text` takes (`meter 5/4`,
/// `meter 4/4 3/4`), leading space included; 0 when the bar starts with
/// none.
#[must_use]
pub fn meter_mark_length(text: &str) -> usize {
    let (first, after_first): (&str, &str) = next_word(text);
    if first != "meter" {
        return 0;
    }
    let (meter, mut after): (&str, &str) = next_word(after_first);
    if meter.is_empty() {
        return text.len() - after_first.len();
    }
    // The meters after the first of a pattern are written as figures.
    loop {
        let (word, after_word): (&str, &str) = next_word(after);
        if !is_meter_figures(word) {
            break;
        }
        after = after_word;
    }
    text.len() - after.len()
}

/// Takes the meter mark off the front of each bar of `text`, a line of bars
/// with its repeat signs written out (`| meter 5/4 I:w I:q | V:w |`), and
/// returns the bars without the marks, for the tempo marks and the bar
/// parser to read. `first_bar_index` is the number of bars before this
/// text. The meters themselves are read before the lines
/// (`lead_bar_meters`); this checks where the marks stand.
///
/// `allowed` is true for the lead track's first voice layer, the only line
/// that takes meter marks.
///
/// # Errors
///
/// A message naming the bar by its number in the line: a mark on another
/// line, a second mark in a bar, a meter that cannot be read, or a
/// grouping on a mark.
pub fn take_meter_marks(
    text: &str,
    first_bar_index: usize,
    allowed: bool,
) -> Result<String, String> {
    let trimmed: &str = text.trim();
    // Anything that is not a line of bars is left to the bar parser to report.
    if trimmed.len() < 2 || !trimmed.starts_with('|') || !trimmed.ends_with('|') {
        return Ok(text.to_string());
    }
    let inside: &str = &trimmed[1..trimmed.len() - 1];
    let mut bars: Vec<String> = Vec::new();
    for (offset, bar_text) in split_at_barlines(inside).into_iter().enumerate() {
        let bar_number: usize = first_bar_index + offset + 1;
        if next_word(bar_text).0 != "meter" {
            bars.push(bar_text.to_string());
            continue;
        }
        if !allowed {
            return Err(format!(
                "bar {bar_number}: a meter mark goes on the first voice layer of the lead track. \
                 Move it there"
            ));
        }
        let (_, rest): (Vec<TimeSignature>, &str) = read_mark(bar_text, bar_number)?;
        bars.push(rest.to_string());
    }
    Ok(format!("|{}|", bars.join("|")))
}

/// A meter or pattern in force: the bars from written bar `start_bar` on
/// take its meters in turn.
#[derive(Debug, Clone, PartialEq, Eq)]
struct InForce {
    start_bar: usize,
    meters: Vec<TimeSignature>,
}

impl InForce {
    /// The meter of written bar `bar`, at or after `start_bar`.
    fn meter_of(&self, bar: usize) -> TimeSignature {
        // `meters` is never empty: a section's meter and a mark each give at
        // least one, so the index is always inside it.
        let place: usize = bar.saturating_sub(self.start_bar) % self.meters.len().max(1);
        self.meters[place]
    }
}

/// The meter of each bar, as played, of a section whose `meter` is
/// `section_meters` (one meter, or a pattern) and whose lead line is
/// written over `parts`, with where each meter or pattern starts. A bar
/// inside repeat signs has the same meter each time through: the meter or
/// pattern in force where the repeat starts comes back after its last bar.
///
/// # Errors
///
/// A message with the file line of the bar: a meter that cannot be read, a
/// second mark in a bar, a grouping on a mark, or a mark in the section's
/// first bar.
pub fn lead_bar_meters(
    parts: &[BarsText],
    section_meters: &[TimeSignature],
) -> Result<BarMeters, LineError> {
    let first_line_number: usize = parts.first().map_or(0, |part| part.line_number);
    let Some(first_meter) = section_meters.first().copied() else {
        return Err(LineError {
            line_number: first_line_number,
            message: String::from("the section has no meter"),
        });
    };
    // Repeat signs that do not pair are the line's own mistake: reading the
    // line reports it, with the bar it is in, and the section is refused,
    // so the meters taken here are never used.
    let Ok(layout) = bar_layout(parts) else {
        return Ok(BarMeters::uniform(first_meter));
    };
    let layout: LinePlaces = layout;
    let mut in_force: InForce = InForce {
        start_bar: 0,
        meters: section_meters.to_vec(),
    };
    let mut before_repeat: Option<InForce> = None;
    let mut written_meters: Vec<TimeSignature> = Vec::with_capacity(layout.bars.len());
    // Written bars where a meter or pattern is written to start, or comes
    // back after a repeat that changed it.
    let mut written_starts: Vec<(usize, Vec<TimeSignature>)> = vec![(0, section_meters.to_vec())];
    let mut restore_at: Option<(usize, Vec<TimeSignature>)> = None;
    for (written_bar, bar) in layout.bars.iter().enumerate() {
        if let Some(restored) = restore_at.take()
            && restored.0 == written_bar
        {
            written_starts.push(restored);
        }
        let group = bar
            .repeat_group
            .and_then(|group: usize| layout.groups.get(group));
        if group.is_some_and(|group| group.first_bar == written_bar) {
            before_repeat = Some(in_force.clone());
        }
        let part: &BarsText = parts.get(bar.part_index).ok_or_else(|| LineError {
            line_number: first_line_number,
            message: format!("bar {} is not in the line", written_bar + 1),
        })?;
        let marks: &str = part.text.get(bar.marks.clone()).ok_or_else(|| LineError {
            line_number: part.line_number,
            message: format!(
                "bar {}: its marks are not in its text line",
                written_bar + 1
            ),
        })?;
        if next_word(marks).0 == "meter" {
            let at = |message: String| LineError {
                line_number: part.line_number,
                message,
            };
            if written_bar == 0 {
                return Err(at(String::from(
                    "bar 1: the section's first bar has the section's meter. Change the \
                     section's meter instead of writing a mark here",
                )));
            }
            let meters: Vec<TimeSignature> = read_mark(marks, written_bar + 1).map_err(at)?.0;
            written_starts.push((written_bar, meters.clone()));
            in_force = InForce {
                start_bar: written_bar,
                meters,
            };
        }
        written_meters.push(in_force.meter_of(written_bar));
        if group.is_some_and(|group| group.last_bar == written_bar)
            && let Some(before) = before_repeat.take()
        {
            if before != in_force {
                restore_at = Some((written_bar + 1, before.meters.clone()));
            }
            in_force = before;
        }
    }
    // Each written bar's meter, and each start, at the bars as played; a
    // start inside a repeat is drawn where the repeat first plays it.
    let changes: Vec<(usize, TimeSignature)> = layout
        .played_bars
        .iter()
        .enumerate()
        .filter_map(|(played, written): (usize, &usize)| {
            written_meters.get(*written).map(|meter| (played, *meter))
        })
        .collect();
    let pattern_starts: Vec<(usize, Vec<TimeSignature>)> = written_starts
        .into_iter()
        .filter_map(|(written, meters)| {
            layout
                .played_bars
                .iter()
                .position(|played_written: &usize| *played_written == written)
                .map(|played: usize| (played, meters))
        })
        .collect();
    Ok(BarMeters::with_changes(first_meter, &changes).with_pattern_starts(pattern_starts))
}

/// `meter 5/4` or `meter 4/4 3/4` at the start of `bar_text`: the meters,
/// and what follows the mark.
fn read_mark(bar_text: &str, bar_number: usize) -> Result<(Vec<TimeSignature>, &str), String> {
    let (_, after_word): (&str, &str) = next_word(bar_text);
    let (meter_text, mut rest): (&str, &str) = next_word(after_word);
    if meter_text.is_empty() {
        return Err(format!(
            "bar {bar_number}: the meter mark needs its meter, {EXAMPLE}"
        ));
    }
    let wrong = |message: String| format!("bar {bar_number}: {message}");
    let mut meters: Vec<TimeSignature> = vec![parse_meter(meter_text).map_err(wrong)?];
    loop {
        let (word, after): (&str, &str) = next_word(rest);
        if !is_meter_figures(word) {
            break;
        }
        meters.push(parse_meter(word).map_err(wrong)?);
        rest = after;
    }
    match next_word(rest).0 {
        "meter" => Err(format!(
            "bar {bar_number}: a bar holds one meter mark. Put the second one at the start of a \
             later bar"
        )),
        "grouping" => Err(format!(
            "bar {bar_number}: a meter mark takes no grouping yet. Remove the grouping"
        )),
        _ => Ok((meters, rest)),
    }
}

/// The first word of `text` and what follows it.
fn next_word(text: &str) -> (&str, &str) {
    let trimmed: &str = text.trim_start();
    let end: usize = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
    trimmed.split_at(end)
}
