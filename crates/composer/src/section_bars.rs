//! Bars of a section, changed in every line together (EFS-5.15): a section's bars are the same in every line, so
//! adding, removing, duplicating and moving bars, and repeat signs, act on
//! each of its lines. Each line's text changes only at those bars; an
//! element that took its length (or with `/` its notes) from the bar
//! before, and now follows another, is written out in full. The new text
//! is read back, and every line must hold what the change gives.

use std::collections::BTreeMap;
use std::ops::Range;

use song_text::line_places::{BarPlace, LinePlaces, RepeatGroup, bar_layout, line_places};
use song_text::repeat_signs::{FEWEST_PLAYS, PLAYS_WITHOUT_NUMBER};
use song_text::rhythm_bar::ElementForm;
use vocabulary::song::{
    ElementContents, Line, LineRole, Section, Song, Track, TrackKind, VoiceLayerNumber,
};
use vocabulary::time_signature::TimeSignature;

use crate::composed_bars::same_bars;
use crate::line_bars::written_bars_of_line;
use crate::line_edit::{
    PartInText, TextEdit, apply_edits, bars_texts, check_written, element_text, parts_of, rests,
};
use crate::line_text::{NoteSpelling, WrittenBar, WrittenElement, contents_text};
use crate::session_music::{SectionPlace, spelling_for};
use crate::song_document::read_song;
use crate::song_source::{LineSource, SectionSource, SongSource};
use crate::work_music::clef_default;

/// A change to a section's bars, by the bars as played (0 the first).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarChange {
    /// A bar of rests before bar `at`, or after it. Next to a bar inside
    /// repeat signs, the new bar is inside them too, and plays each time
    /// through (EFS-5.15). Before a group's first bar, or
    /// after its last, it is inside only when `inside_at_edge`, and the
    /// opening or closing sign moves to it; otherwise it stands outside,
    /// before the opening sign or after the closing one.
    Insert {
        at: usize,
        after: bool,
        inside_at_edge: bool,
    },
    /// Inside repeat signs too: the bar goes from every time through, and
    /// the signs move to the bars left, or go with the group's last bar.
    Delete { first: usize, last: usize },
    /// The bars written again after themselves.
    Duplicate { first: usize, last: usize },
    /// The bars one bar earlier or later.
    Move {
        first: usize,
        last: usize,
        later: bool,
    },
    /// Repeat signs round the bars: they play twice.
    RepeatOn { first: usize, last: usize },
    /// The repeat signs round the group holding bar `at` taken off.
    RepeatOff { at: usize },
    /// One play more or fewer of the group holding bar `at`.
    RepeatPlays { at: usize, delta: i8 },
}

/// One line of the section, as written and as read.
struct SectionLine<'a> {
    written: &'a LineSource,
    parts: Vec<PartInText>,
    layout: LinePlaces,
    /// The line as read, and its elements' places: voice layers and cue
    /// lines, whose elements write their lengths.
    read: Option<(&'a Line, LinePlaces)>,
    /// How its notes are written, for an element written out in full.
    spelling: NoteSpelling,
    /// A sample source, which cannot hold rests: a new bar holds the clef's
    /// default note.
    sample_source: bool,
    bar_meters: &'a vocabulary::bar_meters::BarMeters,
    song: &'a Song,
    section: &'a Section,
    track: &'a Track,
}

impl SectionLine<'_> {
    fn bar(&self, written_bar: usize) -> &BarPlace {
        &self.layout.bars[written_bar]
    }

    fn text_index(&self, written_bar: usize) -> usize {
        self.parts[self.bar(written_bar).part_index].text_index
    }

    /// A byte range of a bar's part, as a range in its text line.
    fn in_line(&self, written_bar: usize, range: Range<usize>) -> Range<usize> {
        let offset: usize = self.parts[self.bar(written_bar).part_index].offset;
        range.start + offset..range.end + offset
    }

    /// Bar `written_bar`'s text between its barlines replaced by `text`.
    fn replace(&self, written_bar: usize, text: String, edits: &mut Vec<TextEdit>) {
        edits.push(TextEdit {
            text_index: self.text_index(written_bar),
            range: self.in_line(written_bar, self.bar(written_bar).between_barlines.clone()),
            text,
        });
    }

    /// A new bar of this sample source line, as written between barlines:
    /// the clef's default note (EFS-5.15). `bar_index` names
    /// the bar in a message.
    fn new_source_bar(&self, bar_index: usize) -> Result<String, String> {
        let contents: ElementContents =
            clef_default(self.song, self.section, self.track, bar_index)?;
        let text: String = contents_text(&contents, spelling_for(self.section, self.track))
            .map_err(|error| error.to_string())?;
        Ok(format!(" {text} "))
    }

    /// Bar `written_bar`'s text between its barlines, as `content` gives it,
    /// without the repeat signs it holds as a group's first or last bar: a
    /// copy of it does not open or close the group again.
    fn without_signs(&self, written_bar: usize, pin: bool) -> Result<String, String> {
        let mut text: String = self.content(written_bar, pin)?;
        let Some(group) = self
            .bar(written_bar)
            .repeat_group
            .map(|index: usize| &self.layout.groups[index])
        else {
            return Ok(text);
        };
        let missing = || String::from("internal error: a group's end bar lacks its sign");
        if group.first_bar == written_bar {
            let opening: String = self.sign_text(group, &group.opening);
            text = text
                .strip_prefix(opening.as_str())
                .ok_or_else(missing)?
                .to_string();
        }
        if group.last_bar == written_bar {
            text = text.strip_suffix('%').ok_or_else(missing)?.to_string();
        }
        Ok(text)
    }

    /// The repeat signs bar `written_bar` holds, as written: the opening
    /// sign (`%3`) when it is a group's first bar, the closing `%` when it is
    /// the last; empty where it holds none.
    fn signs_of(&self, written_bar: usize) -> (String, String) {
        let Some(group) = self
            .bar(written_bar)
            .repeat_group
            .map(|index: usize| &self.layout.groups[index])
        else {
            return (String::new(), String::new());
        };
        let opening: String = if group.first_bar == written_bar {
            self.sign_text(group, &group.opening)
        } else {
            String::new()
        };
        let closing: String = if group.last_bar == written_bar {
            String::from("%")
        } else {
            String::new()
        };
        (opening, closing)
    }

    /// A repeat sign of `group` as written (`%3`, `%`); `sign` is its
    /// opening or closing range.
    fn sign_text(&self, group: &RepeatGroup, sign: &Range<usize>) -> String {
        self.parts[group.part_index].bars[sign.clone()].to_string()
    }

    /// A repeat sign of `group` replaced by `text`.
    fn sign_edit(&self, group: &RepeatGroup, sign: &Range<usize>, text: String) -> TextEdit {
        let part: &PartInText = &self.parts[group.part_index];
        TextEdit {
            text_index: part.text_index,
            range: sign.start + part.offset..sign.end + part.offset,
            text,
        }
    }

    /// Bar `written_bar`'s text between its barlines, its first element
    /// written out in full when `pin` and it takes its length or notes from
    /// the bar before.
    fn content(&self, written_bar: usize, pin: bool) -> Result<String, String> {
        let bar: &BarPlace = self.bar(written_bar);
        let bars: &str = &self.parts[bar.part_index].bars;
        let text: String = bars[bar.between_barlines.clone()].to_string();
        if !pin {
            return Ok(text);
        }
        let Some((line, places)) = &self.read else {
            return Ok(text);
        };
        let Some(first) = places
            .elements
            .iter()
            .position(|place| place.written_bar == written_bar)
        else {
            return Ok(text);
        };
        let place = &places.elements[first];
        if place.span.form != ElementForm::Single
            || (place.span.writes_length && !place.span.plays_same)
        {
            return Ok(text);
        }
        let written: Vec<WrittenElement> = written_bars_of_line(line, self.bar_meters)
            .into_iter()
            .flat_map(|bar: WrittenBar| bar.elements)
            .collect();
        let element: &WrittenElement = written
            .get(first)
            .ok_or_else(|| String::from("internal error: an element is missing"))?;
        let full: String = element_text(element, self.spelling)?;
        let start: usize = place.span.token.start - bar.between_barlines.start;
        let end: usize = place.span.token.end - bar.between_barlines.start;
        Ok(format!("{}{full}{}", &text[..start], &text[end..]))
    }

    /// The written bar each played bar is, refusing bars in repeat groups.
    fn plain_bar(&self, played: usize) -> Result<usize, String> {
        let written: usize = *self.layout.played_bars.get(played).ok_or_else(|| {
            format!(
                "bar {} is not in the line of \"{}\"",
                played + 1,
                self.written.track_name
            )
        })?;
        if self.bar(written).repeat_group.is_some() {
            return Err(format!(
                "bar {} of \"{}\" is inside repeat signs. Take them off first (%)",
                played + 1,
                self.written.track_name
            ));
        }
        Ok(written)
    }

    /// The repeat group holding played bar `played`, and where it starts
    /// among the played bars.
    fn group_at(&self, played: usize) -> Option<(&RepeatGroup, usize)> {
        let written: usize = *self.layout.played_bars.get(played)?;
        let group_index: usize = self.bar(written).repeat_group?;
        let group: &RepeatGroup = &self.layout.groups[group_index];
        let start: usize = self
            .layout
            .played_bars
            .iter()
            .position(|bar| *bar == group.first_bar)?;
        Some((group, start))
    }
}

/// The role a written line has.
fn role_of(written: &LineSource, track: &Track) -> Result<LineRole, String> {
    let layer: VoiceLayerNumber =
        VoiceLayerNumber::new(written.layer()).map_err(|error| error.to_string())?;
    Ok(if written.sample_source {
        LineRole::SampleSource(layer)
    } else if written.dynamics {
        LineRole::Dynamics
    } else if matches!(track.kind(), TrackKind::CueControl) {
        LineRole::CuePlacement
    } else {
        LineRole::VoiceLayer(layer)
    })
}

fn section_lines<'a>(
    song: &'a Song,
    text: &str,
    section: &'a Section,
    written: &'a SectionSource,
) -> Result<Vec<SectionLine<'a>>, String> {
    let mut lines: Vec<SectionLine> = Vec::new();
    for line_source in &written.lines {
        let track: &Track = song
            .tracks()
            .iter()
            .find(|track: &&Track| track.name() == line_source.track_name)
            .ok_or_else(|| format!("no track \"{}\"", line_source.track_name))?;
        let role: LineRole = role_of(line_source, track)?;
        let parts: Vec<PartInText> = parts_of(text, line_source);
        let layout: LinePlaces = bar_layout(&bars_texts(&parts))?;
        let line: Option<&Line> = section
            .lines()
            .iter()
            .find(|line: &&Line| line.track_name() == track.name() && line.role() == role);
        let read: Option<(&Line, LinePlaces)> = match (role, line) {
            (LineRole::VoiceLayer(_) | LineRole::CuePlacement, Some(line)) => Some((
                line,
                line_places(&bars_texts(&parts), section.bar_meters())?,
            )),
            _ => None,
        };
        let spelling: NoteSpelling = match role {
            LineRole::VoiceLayer(_) => spelling_for(section, track),
            _ => NoteSpelling::NoteNames,
        };
        lines.push(SectionLine {
            written: line_source,
            parts,
            layout,
            read,
            spelling,
            sample_source: line_source.sample_source,
            bar_meters: section.bar_meters(),
            song,
            section,
            track,
        });
    }
    Ok(lines)
}

/// A bar of rests, as written between barlines.
///
/// # Errors
///
/// When the meter's bar cannot be filled with rests on the beat.
pub(crate) fn rest_bar_text(meter: TimeSignature) -> Result<String, String> {
    let words: Vec<String> = rests(meter, 0, meter.bar_length().ticks(), 0)?
        .iter()
        .map(|rest| element_text(&rest.written, NoteSpelling::NoteNames))
        .collect::<Result<_, String>>()?;
    Ok(format!(" {} ", words.join(" ")))
}

/// The song text with `change` made to the bars of `section` (as the
/// selected entry plays it).
///
/// # Errors
///
/// When a bar would not fill its meter, a bar is inside repeat signs
/// where that is not allowed, the lines' repeat signs differ, or the text
/// would not read back as changed.
pub fn change_section_bars(
    song: &Song,
    text: &str,
    source: &SongSource,
    section: &Section,
    change: BarChange,
) -> Result<String, String> {
    let written: &SectionSource = source
        .section(section.name())
        .ok_or_else(|| format!("could not find section \"{}\" in the text", section.name()))?;
    let lines: Vec<SectionLine> = section_lines(song, text, section, written)?;
    // The meter of a new bar of rests: the meter in force where it goes. A
    // meter mark stays with the bar it starts, so a bar put before bar `at`
    // takes the meter of the bar before that. Only an insert writes a new
    // bar; a change that leaves a bar not filling its meter is refused when
    // the song is read back (`check_section`).
    let meter: TimeSignature = match change {
        BarChange::Insert { at, after, .. } => {
            section
                .bar_meters()
                .meter_of_bar(if after { at } else { at.saturating_sub(1) })
        }
        _ => section.bar_meters().first(),
    };
    let group: Option<GroupSpan> = match change {
        BarChange::RepeatOff { at } | BarChange::RepeatPlays { at, .. } => {
            Some(same_group_in_every_line(&lines, at)?)
        }
        _ => None,
    };
    let plan: Option<WrittenPlan> = written_plan(&lines, change)?;
    let mut edits: Vec<TextEdit> = Vec::new();
    for line in &lines {
        match &plan {
            Some(plan) => planned_edits(line, &plan.change, meter, &mut edits)?,
            None => line_edits(line, change, &mut edits)?,
        }
    }
    let new_text: String = remove_empty_parts(&apply_edits(text, edits)?, &lines);
    check_section(
        song,
        section,
        &new_text,
        change,
        meter,
        group,
        plan.as_ref(),
    )?;
    Ok(new_text)
}

/// An insert or delete as it changes the bars as written. Every line of
/// the section has the same bars and repeat signs, so one shape stands for
/// them all, and the change is the same in each.
struct WrittenPlan {
    /// The bars as written and their repeat groups, before the change.
    shape: LinePlaces,
    change: WrittenChange,
}

/// A change to the bars as written (indices into `LinePlaces::bars`).
#[derive(Debug, Clone, PartialEq, Eq)]
enum WrittenChange {
    /// A bar of rests before or after bar `anchor`, in its repeat group
    /// (an index into `LinePlaces::groups`) when it has one.
    Insert {
        anchor: usize,
        after: bool,
        group: Option<usize>,
    },
    /// These bars, in order, removed.
    Delete { bars: Vec<usize> },
    /// These bars, in order, written again after the last of them, in its
    /// repeat group when it has one.
    Duplicate {
        bars: Vec<usize>,
        group: Option<usize>,
    },
    /// Bars `start` to `end`, all in one repeat group or none, turned round
    /// by one: the bar at one end goes to the other, and the moved bars
    /// shift one place to take its room. The repeat signs stay where they
    /// stand.
    Move {
        start: usize,
        end: usize,
        later: bool,
    },
}

/// The plan for an insert, delete, duplicate or move; `None` for the
/// repeat sign changes.
fn written_plan(
    lines: &[SectionLine<'_>],
    change: BarChange,
) -> Result<Option<WrittenPlan>, String> {
    if !matches!(
        change,
        BarChange::Insert { .. }
            | BarChange::Delete { .. }
            | BarChange::Duplicate { .. }
            | BarChange::Move { .. }
    ) {
        return Ok(None);
    }
    let Some((first_line, others)) = lines.split_first() else {
        return Err(String::from("the section has no lines"));
    };
    for other in others {
        if !same_bars(&first_line.layout, &other.layout) {
            return Err(format!(
                "\"{}\" and \"{}\" have different repeat signs; every line of the section \
                 needs the same ones. Edit them as text",
                first_line.written.track_name, other.written.track_name
            ));
        }
    }
    let shape: LinePlaces = first_line.layout.clone();
    let written_of = |played: usize| -> Result<usize, String> {
        shape
            .played_bars
            .get(played)
            .copied()
            .ok_or_else(|| format!("bar {} is not in the section", played + 1))
    };
    let written_range = |first: usize, last: usize| -> Result<Vec<usize>, String> {
        let mut bars: Vec<usize> = (first..=last)
            .map(written_of)
            .collect::<Result<_, String>>()?;
        bars.sort_unstable();
        bars.dedup();
        Ok(bars)
    };
    let written_change: WrittenChange = match change {
        BarChange::Insert {
            at,
            after,
            inside_at_edge,
        } => {
            let anchor: usize = written_of(at)?;
            WrittenChange::Insert {
                anchor,
                after,
                group: insert_group(&shape, anchor, after, inside_at_edge),
            }
        }
        BarChange::Delete { first, last } => {
            let bars: Vec<usize> = written_range(first, last)?;
            if bars.len() >= shape.bars.len() {
                return Err(String::from("a section keeps at least one bar"));
            }
            WrittenChange::Delete { bars }
        }
        BarChange::Duplicate { first, last } => {
            let bars: Vec<usize> = written_range(first, last)?;
            // The copies follow the last bar, inside its repeat signs as a
            // bar inserted after it is.
            let group: Option<usize> = bars
                .last()
                .and_then(|last: &usize| shape.bars[*last].repeat_group);
            WrittenChange::Duplicate { bars, group }
        }
        BarChange::Move { first, last, later } => {
            let bars: Vec<usize> = written_range(first, last)?;
            let (Some(first_written), Some(last_written)) = (bars.first(), bars.last()) else {
                return Err(String::from("no bars are selected"));
            };
            // The moved bars and the neighbour they change places with.
            let (start, end): (usize, usize) = if later {
                if last_written + 1 >= shape.bars.len() {
                    return Err(String::from("the bars are already last"));
                }
                (*first_written, last_written + 1)
            } else {
                let Some(before) = first_written.checked_sub(1) else {
                    return Err(String::from("the bars are already first"));
                };
                (before, *last_written)
            };
            let group: Option<usize> = shape.bars[start].repeat_group;
            if (start..=end).any(|bar: usize| shape.bars[bar].repeat_group != group) {
                return Err(String::from(
                    "a bar moves inside its repeat, not across a repeat sign. Take the signs \
                     off first (%)",
                ));
            }
            WrittenChange::Move { start, end, later }
        }
        _ => return Ok(None),
    };
    Ok(Some(WrittenPlan {
        shape,
        change: written_change,
    }))
}

/// The repeat group a bar inserted next to written bar `anchor` joins. Next
/// to a bar inside repeat signs the new bar is inside them; at the group's
/// edge (before its first bar, or `after` its last) it is inside only when
/// `inside_at_edge`, so a bar can also be put before or after a repeated
/// passage, or between two repeats.
fn insert_group(
    shape: &LinePlaces,
    anchor: usize,
    after: bool,
    inside_at_edge: bool,
) -> Option<usize> {
    shape.bars[anchor].repeat_group.filter(|index: &usize| {
        let group: &RepeatGroup = &shape.groups[*index];
        let at_edge: bool = if after {
            group.last_bar == anchor
        } else {
            group.first_bar == anchor
        };
        inside_at_edge || !at_edge
    })
}

/// The edits of one line for an insert or delete. A repeat sign stands in
/// the text of the group's first and last bars, so a bar added after a
/// group's last bar takes the closing sign over, and a group's end bar
/// removed hands its sign to the bar now at that end.
fn planned_edits(
    line: &SectionLine<'_>,
    change: &WrittenChange,
    meter: TimeSignature,
    edits: &mut Vec<TextEdit>,
) -> Result<(), String> {
    let bar_count: usize = line.layout.bars.len();
    match change {
        WrittenChange::Insert {
            anchor,
            after,
            group,
        } => {
            let anchor: usize = *anchor;
            let content: String = if line.sample_source {
                line.new_source_bar(anchor + usize::from(*after))?
            } else {
                rest_bar_text(meter)?
            };
            if *after {
                insert_after(line, anchor, *group, &content, edits)?;
            } else {
                insert_before(line, anchor, *group, &content, edits)?;
            }
        }
        WrittenChange::Delete { bars } => {
            for written in bars {
                let between: Range<usize> = line.bar(*written).between_barlines.clone();
                edits.push(TextEdit {
                    text_index: line.text_index(*written),
                    range: line.in_line(*written, between.start..between.end + 1),
                    text: String::new(),
                });
            }
            // Each bar left that changes: a sign it takes over, or its first
            // element written out in full after the bars removed.
            let mut prefixes: BTreeMap<usize, String> = BTreeMap::new();
            let mut suffixes: BTreeMap<usize, String> = BTreeMap::new();
            for group in &line.layout.groups {
                let left: Vec<usize> = (group.first_bar..=group.last_bar)
                    .filter(|bar: &usize| !bars.contains(bar))
                    .collect();
                let (Some(first_left), Some(last_left)) = (left.first(), left.last()) else {
                    // The whole group goes, its signs with its bars.
                    continue;
                };
                if bars.contains(&group.first_bar) {
                    prefixes.insert(*first_left, line.sign_text(group, &group.opening));
                }
                if bars.contains(&group.last_bar) {
                    suffixes.insert(*last_left, String::from("%"));
                }
            }
            let next: Option<usize> = bars
                .last()
                .map(|last: &usize| last + 1)
                .filter(|next: &usize| *next < bar_count);
            let mut changed: Vec<usize> = prefixes.keys().chain(suffixes.keys()).copied().collect();
            changed.extend(next);
            changed.sort_unstable();
            changed.dedup();
            for written in changed {
                let text: String = format!(
                    "{}{}{}",
                    prefixes.get(&written).map_or("", String::as_str),
                    line.content(written, next == Some(written))?,
                    suffixes.get(&written).map_or("", String::as_str),
                );
                line.replace(written, text, edits);
            }
        }
        WrittenChange::Duplicate { bars, group } => {
            let last: usize = *bars
                .last()
                .ok_or_else(|| String::from("no bars are selected"))?;
            // The first copy follows the last bar, so its first element is
            // written out in full if it took its length or notes from the
            // bar before.
            let copies: Vec<String> = bars
                .iter()
                .enumerate()
                .map(|(index, written): (usize, &usize)| line.without_signs(*written, index == 0))
                .collect::<Result<_, String>>()?;
            insert_after(line, last, *group, &copies.join("|"), edits)?;
        }
        WrittenChange::Move { start, end, later } => {
            let places: Vec<usize> = (*start..=*end).collect();
            // The bars in their new order: the neighbour goes round the block.
            let mut order: Vec<usize> = places.clone();
            if *later {
                order.rotate_right(1);
            } else {
                order.rotate_left(1);
            }
            for (place, from) in places.iter().zip(&order) {
                // Each place keeps its own repeat signs; only the music moves.
                let (opening, closing): (String, String) = line.signs_of(*place);
                let music: String = line.without_signs(*from, true)?;
                line.replace(*place, format!("{opening}{music}{closing}"), edits);
            }
            if end + 1 < bar_count {
                line.replace(end + 1, line.content(end + 1, true)?, edits);
            }
        }
    }
    Ok(())
}

/// A new bar (`content`, written between barlines) right before bar
/// `anchor`, in repeat group `group` when given. Before a group's first bar
/// it stands outside the group, before the opening sign, unless it is to be
/// in that group: then the opening sign moves to it.
fn insert_before(
    line: &SectionLine<'_>,
    anchor: usize,
    group: Option<usize>,
    content: &str,
    edits: &mut Vec<TextEdit>,
) -> Result<(), String> {
    let start: usize = line.bar(anchor).between_barlines.start;
    let (opening, anchor_text): (String, String) = match group
        .map(|index: usize| &line.layout.groups[index])
        .filter(|group: &&RepeatGroup| group.first_bar == anchor)
    {
        Some(group) => (
            line.sign_text(group, &group.opening),
            line.without_signs(anchor, true)? + if group.last_bar == anchor { "%" } else { "" },
        ),
        None => (String::new(), line.content(anchor, true)?),
    };
    edits.push(TextEdit {
        text_index: line.text_index(anchor),
        range: line.in_line(anchor, start..start),
        text: format!("{opening}{content}|"),
    });
    // The anchor now follows rests.
    line.replace(anchor, anchor_text, edits);
    Ok(())
}

/// New bars (`content`, written between barlines) right after bar
/// `anchor`, in repeat group `group` when given. After the group's last bar
/// the closing sign moves from it to the new bars' end.
fn insert_after(
    line: &SectionLine<'_>,
    anchor: usize,
    group: Option<usize>,
    content: &str,
    edits: &mut Vec<TextEdit>,
) -> Result<(), String> {
    let group: Option<&RepeatGroup> = group.map(|index: usize| &line.layout.groups[index]);
    let closes: bool = group.is_some_and(|group: &RepeatGroup| group.last_bar == anchor);
    if let Some(group) = group.filter(|_| closes) {
        edits.push(line.sign_edit(group, &group.closing, String::new()));
    }
    let end: usize = line.bar(anchor).between_barlines.end + 1;
    edits.push(TextEdit {
        text_index: line.text_index(anchor),
        range: line.in_line(anchor, end..end),
        text: format!("{content}{}|", if closes { "%" } else { "" }),
    });
    // The bar after the new ones now follows them.
    if anchor + 1 < line.layout.bars.len() {
        line.replace(anchor + 1, line.content(anchor + 1, true)?, edits);
    }
    Ok(())
}

/// Where a bar as written after a change comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// Bar `n` as written before the change, kept.
    Kept(usize),
    /// A new bar of rests.
    Rests,
    /// A new copy of bar `n` as written before the change.
    CopyOf(usize),
}

/// Each bar as played after `change`: the bar as played before whose music
/// it holds (an index into the bars as played before), or `None` for a new
/// bar of rests.
fn played_after(shape: &LinePlaces, change: &WrittenChange) -> Result<Vec<Option<usize>>, String> {
    // Each bar as written: where it comes from, and its repeat group.
    let before: Vec<(Origin, Option<usize>)> = shape
        .bars
        .iter()
        .enumerate()
        .map(|(written, bar): (usize, &BarPlace)| (Origin::Kept(written), bar.repeat_group))
        .collect();
    let mut after: Vec<(Origin, Option<usize>)> = before.clone();
    match change {
        WrittenChange::Insert {
            anchor,
            after: is_after,
            group,
        } => after.insert(anchor + usize::from(*is_after), (Origin::Rests, *group)),
        WrittenChange::Delete { bars } => {
            after.retain(
                |(origin, _)| !matches!(origin, Origin::Kept(written) if bars.contains(written)),
            );
        }
        WrittenChange::Duplicate { bars, group } => {
            let last: usize = *bars
                .last()
                .ok_or_else(|| String::from("no bars are selected"))?;
            let copies: Vec<(Origin, Option<usize>)> = bars
                .iter()
                .map(|written: &usize| (Origin::CopyOf(*written), *group))
                .collect();
            // An empty range: the copies go in after the last bar.
            let at: usize = last + 1;
            after.splice(at..at, copies);
        }
        WrittenChange::Move { start, end, later } => {
            // All in one group or none, so the groups stay as they are.
            if *later {
                after[*start..=*end].rotate_right(1);
            } else {
                after[*start..=*end].rotate_left(1);
            }
        }
    }
    let played_before: Vec<(Origin, u32)> = played_with_times(&before, shape);
    let played_index = |written: usize, time: u32| -> Option<usize> {
        played_before
            .iter()
            .position(|old: &(Origin, u32)| *old == (Origin::Kept(written), time))
    };
    played_with_times(&after, shape)
        .into_iter()
        .map(|(origin, time)| match origin {
            Origin::Rests => Ok(None),
            Origin::Kept(written) => played_index(written, time)
                .map(Some)
                .ok_or_else(|| String::from("internal error: a bar kept is not found as played")),
            // A copy plays as its bar did that time through; a copy of a
            // bar from outside the group, as that bar played its one time.
            Origin::CopyOf(written) => played_index(written, time)
                .or_else(|| played_index(written, 0))
                .map(Some)
                .ok_or_else(|| String::from("internal error: a bar copied is not found as played")),
        })
        .collect()
}

/// Bars as written, each with its repeat group, as played: a group's bars
/// once for each time it plays, with the time through (0 the first).
fn played_with_times(bars: &[(Origin, Option<usize>)], shape: &LinePlaces) -> Vec<(Origin, u32)> {
    let mut played: Vec<(Origin, u32)> = Vec::new();
    let mut index: usize = 0;
    while index < bars.len() {
        if let Some(group) = bars[index].1 {
            let end: usize = bars[index..]
                .iter()
                .position(|(_, other)| *other != Some(group))
                .map_or(bars.len(), |length: usize| index + length);
            for time in 0..shape.groups[group].plays {
                played.extend(bars[index..end].iter().map(|(written, _)| (*written, time)));
            }
            index = end;
        } else {
            played.push((bars[index].0, 0));
            index += 1;
        }
    }
    played
}

/// A repeat group as played: where it starts among the played bars, its
/// length in bars, and how often it plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GroupSpan {
    start: usize,
    length: usize,
    plays: u32,
}

/// The repeat group holding played bar `at`, which every line must have
/// alike: a line that writes those bars out, or repeats them differently,
/// would come out of step with the others.
fn same_group_in_every_line(lines: &[SectionLine<'_>], at: usize) -> Result<GroupSpan, String> {
    let mut found: Option<GroupSpan> = None;
    for line in lines {
        let span: Option<GroupSpan> = line.group_at(at).map(|(group, start)| GroupSpan {
            start,
            length: group.last_bar - group.first_bar + 1,
            plays: group.plays,
        });
        match (span, found) {
            (None, _) => {
                return Err(format!(
                    "\"{}\" has no repeat signs at bar {}; every line of the section needs the \
                     same ones. Edit them as text",
                    line.written.track_name,
                    at + 1
                ));
            }
            (Some(span), Some(earlier)) if span != earlier => {
                return Err(format!(
                    "\"{}\" repeats other bars at bar {}; every line of the section needs the \
                     same repeat signs. Edit them as text",
                    line.written.track_name,
                    at + 1
                ));
            }
            (Some(span), _) => found = Some(span),
        }
    }
    found.ok_or_else(|| String::from("the section has no lines"))
}

/// The edits of one line for `change`.
#[allow(clippy::too_many_lines)] // one arm per kind of change, read side by side
fn line_edits(
    line: &SectionLine<'_>,
    change: BarChange,
    edits: &mut Vec<TextEdit>,
) -> Result<(), String> {
    let replace_content = |bar: usize, content: String, edits: &mut Vec<TextEdit>| {
        edits.push(TextEdit {
            text_index: line.text_index(bar),
            range: line.in_line(bar, line.bar(bar).between_barlines.clone()),
            text: content,
        });
    };
    match change {
        BarChange::Insert { .. }
        | BarChange::Delete { .. }
        | BarChange::Duplicate { .. }
        | BarChange::Move { .. } => {
            return Err(String::from(
                "internal error: adding, removing, duplicating and moving bars is planned on \
                 the bars as written",
            ));
        }
        BarChange::RepeatOn { first, last } => {
            let first_written: usize = line.plain_bar(first)?;
            let last_written: usize = line.plain_bar(last)?;
            if line.bar(first_written).part_index != line.bar(last_written).part_index {
                return Err(String::from(
                    "repeat signs go round bars written on one text line",
                ));
            }
            let start: usize = line.bar(first_written).between_barlines.start;
            edits.push(TextEdit {
                text_index: line.text_index(first_written),
                range: line.in_line(first_written, start..start),
                text: String::from("%"),
            });
            let end: usize = line.bar(last_written).between_barlines.end;
            edits.push(TextEdit {
                text_index: line.text_index(last_written),
                range: line.in_line(last_written, end..end),
                text: String::from("%"),
            });
            // The second time through starts after the group's last bar.
            let pinned: String = line.content(first_written, true)?;
            let plain: String = line.content(first_written, false)?;
            if pinned != plain {
                replace_content(first_written, pinned, edits);
            }
        }
        BarChange::RepeatOff { at } | BarChange::RepeatPlays { at, .. } => {
            let (group, _) = line.group_at(at).ok_or_else(|| {
                format!(
                    "bar {} of \"{}\" is not inside repeat signs",
                    at + 1,
                    line.written.track_name
                )
            })?;
            let new_opening: String = match change {
                BarChange::RepeatPlays { delta, .. } => {
                    let plays: i64 = i64::from(group.plays) + i64::from(delta);
                    if plays < i64::from(FEWEST_PLAYS) {
                        return Err(String::from(
                            "a repeat plays at least twice. B % takes the signs off",
                        ));
                    }
                    if plays > 99 {
                        return Err(String::from("a repeat plays at most 99 times"));
                    }
                    // A plain repeat sign plays twice, so twice is written
                    // without a number, as print does.
                    if plays == i64::from(PLAYS_WITHOUT_NUMBER) {
                        String::from("%")
                    } else {
                        format!("%{plays}")
                    }
                }
                _ => String::new(),
            };
            let part: &PartInText = &line.parts[group.part_index];
            edits.push(TextEdit {
                text_index: part.text_index,
                range: group.opening.start + part.offset..group.opening.end + part.offset,
                text: new_opening,
            });
            if matches!(change, BarChange::RepeatOff { .. }) {
                edits.push(TextEdit {
                    text_index: part.text_index,
                    range: group.closing.start + part.offset..group.closing.end + part.offset,
                    text: String::new(),
                });
            }
        }
    }
    Ok(())
}

/// The text with a continuation line left with no bars removed, and a
/// `line` text line left with none keeping only its name.
fn remove_empty_parts(text: &str, lines: &[SectionLine<'_>]) -> String {
    let mut text_lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let mut removed: Vec<usize> = Vec::new();
    for line in lines {
        for part in &line.parts {
            let Some(text_line) = text_lines.get_mut(part.text_index) else {
                continue;
            };
            let content: &str = song_text::text_line::without_comment(text_line);
            if content.len() > part.offset && content[part.offset..].trim() == "|" {
                if part.text_index == line.written.first_index {
                    let kept: String = text_line[..part.offset].trim_end().to_string();
                    *text_line = kept;
                } else {
                    removed.push(part.text_index);
                }
            }
        }
    }
    removed.sort_unstable();
    for index in removed.into_iter().rev() {
        text_lines.remove(index);
    }
    text_lines.join("\n")
}

/// The bars each line should read as after `change`, from those before;
/// for an insert or delete, see `played_after`.
fn changed_bars(
    bars: &[WrittenBar],
    change: BarChange,
    group: Option<GroupSpan>,
) -> Vec<WrittenBar> {
    let mut new: Vec<WrittenBar> = bars.to_vec();
    match change {
        // Planned on the bars as written: `played_after`.
        BarChange::Insert { .. }
        | BarChange::Delete { .. }
        | BarChange::Duplicate { .. }
        | BarChange::Move { .. } => {}
        BarChange::RepeatOn { first, last } => {
            let copies: Vec<WrittenBar> = bars[first..=last].to_vec();
            let after: usize = last + 1;
            new.splice(after..after, copies);
        }
        BarChange::RepeatOff { .. } | BarChange::RepeatPlays { .. } => {
            if let Some(GroupSpan {
                start,
                length,
                plays,
            }) = group
            {
                let new_plays: u32 = match change {
                    BarChange::RepeatPlays { delta, .. } => {
                        u32::try_from(i64::from(plays) + i64::from(delta)).unwrap_or(plays)
                    }
                    _ => 1,
                };
                let one: Vec<WrittenBar> = bars[start..start + length].to_vec();
                let all: Vec<WrittenBar> = std::iter::repeat_n(one, new_plays as usize)
                    .flatten()
                    .collect();
                new.splice(start..start + length * plays as usize, all);
            }
        }
    }
    new
}

/// Reads `new_text` and checks every line that writes its lengths holds
/// what `change` gives.
/// Which bars of `line`, as played in section `section_name` of `text`,
/// are written `%`.
///
/// # Errors
///
/// When the line is not in the text, or its bars cannot be read.
fn bars_again_in(text: &str, section_name: &str, line: &Line) -> Result<Vec<bool>, String> {
    let source: SongSource = SongSource::read(text);
    let written: &LineSource = source
        .section(section_name)
        .and_then(|section: &SectionSource| {
            section.lines.iter().find(|written: &&LineSource| {
                written.track_name == line.track_name()
                    && !written.sample_source
                    && !written.dynamics
                    && match line.role() {
                        LineRole::VoiceLayer(layer) => written.layer() == layer.value(),
                        _ => true,
                    }
            })
        })
        .ok_or_else(|| {
            format!(
                "internal error: the line of \"{}\" is not in the text after the change",
                line.track_name()
            )
        })?;
    let layout: LinePlaces = bar_layout(&bars_texts(&parts_of(text, written)))?;
    Ok((0..layout.played_bars.len())
        .map(|played: usize| layout.is_bar_again(played))
        .collect())
}

fn check_section(
    song: &Song,
    section: &Section,
    new_text: &str,
    change: BarChange,
    meter: TimeSignature,
    group: Option<GroupSpan>,
    plan: Option<&WrittenPlan>,
) -> Result<(), String> {
    let played: Option<Vec<Option<usize>>> = plan
        .map(|plan: &WrittenPlan| played_after(&plan.shape, &plan.change))
        .transpose()?;
    let place: SectionPlace = SectionPlace::of(song, section)
        .ok_or_else(|| String::from("internal error: the section is not in the song"))?;
    let new_song: Song = read_song("edit", new_text).map_err(|messages: Vec<String>| {
        eprintln!(
            "The bars were not changed; the song would read: {}",
            messages.join("; ")
        );
        format!("the song would not accept it: {}", messages.join(" "))
    })?;
    let new_section: &Section = place
        .in_song(&new_song)
        .ok_or_else(|| String::from("internal error: the section is gone after the change"))?;
    let rest: WrittenBar = WrittenBar {
        elements: rests(meter, 0, meter.bar_length().ticks(), 0)?
            .into_iter()
            .map(|rest| rest.written)
            .collect(),
    };
    for line in section.lines() {
        if !matches!(
            line.role(),
            LineRole::VoiceLayer(_) | LineRole::CuePlacement
        ) {
            continue;
        }
        let Some(new_line) = new_section.lines().iter().find(|new_line: &&Line| {
            new_line.track_name() == line.track_name() && new_line.role() == line.role()
        }) else {
            return Err(format!(
                "internal error: the line of \"{}\" is gone after the change",
                line.track_name()
            ));
        };
        let bars: Vec<WrittenBar> = written_bars_of_line(line, section.bar_meters());
        let mut expected: Vec<WrittenBar> = match &played {
            // A new bar is rests, as played each time through its group.
            Some(played) => played
                .iter()
                .map(|before: &Option<usize>| match before {
                    Some(index) => bars.get(*index).cloned().ok_or_else(|| {
                        String::from("internal error: a bar kept is not in the line")
                    }),
                    None => Ok(rest.clone()),
                })
                .collect::<Result<_, String>>()?,
            None => changed_bars(&bars, change, group),
        };
        // A bar written `%` plays the bar before it, whichever that now is.
        let again: Vec<bool> = bars_again_in(new_text, new_section.name(), line)?;
        for bar_index in 1..expected.len() {
            if again.get(bar_index) == Some(&true) {
                expected[bar_index] = expected[bar_index - 1].clone();
            }
        }
        check_written(new_line, new_section.bar_meters(), &expected).map_err(|why: String| {
            eprintln!(
                "The bars were not changed: \"{}\": {why}",
                line.track_name()
            );
            format!("\"{}\": {why}", line.track_name())
        })?;
    }
    Ok(())
}
