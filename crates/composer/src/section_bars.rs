//! Bars of a section, changed in every line together (Editor Cheat Sheet,
//! "Bars" and "Repeats"): a section's bars are the same in every line, so
//! adding, removing, duplicating and moving bars, and repeat signs, act on
//! each of its lines. Each line's text changes only at those bars; an
//! element that took its length (or with `/` its notes) from the bar
//! before, and now follows another, is written out in full. The new text
//! is read back, and every line must hold what the change gives.

use std::ops::Range;

use song_text::line_places::{BarPlace, LinePlaces, RepeatGroup, bar_layout, line_places};
use song_text::rhythm_bar::ElementForm;
use vocabulary::song::{Line, LineRole, Section, Song, Track, TrackKind, VoiceLayerNumber};

use crate::line_bars::written_bars_of_line;
use crate::line_edit::{
    PartInText, TextEdit, apply_edits, bars_texts, check_written, element_text, parts_of, rests,
};
use crate::line_text::{NoteSpelling, WrittenBar, WrittenElement};
use crate::session_music::{spelling_for, written_tonic};
use crate::song_document::read_song;
use crate::song_source::{LineSource, SectionSource, SongSource};

/// A change to a section's bars, by the bars as played (0 the first).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarChange {
    /// A bar of rests before bar `before` (the bar count: after the last).
    Insert {
        before: usize,
    },
    Delete {
        first: usize,
        last: usize,
    },
    /// The bars written again after themselves.
    Duplicate {
        first: usize,
        last: usize,
    },
    /// The bars one bar earlier or later.
    Move {
        first: usize,
        last: usize,
        later: bool,
    },
    /// Repeat signs round the bars: they play twice.
    RepeatOn {
        first: usize,
        last: usize,
    },
    /// The repeat signs round the group holding bar `at` taken off.
    RepeatOff {
        at: usize,
    },
    /// One play more or fewer of the group holding bar `at`.
    RepeatPlays {
        at: usize,
        delta: i8,
    },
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
    /// A sample source: a new bar copies the chords of the bar beside it.
    sample_source: bool,
    bar_meters: &'a vocabulary::bar_meters::BarMeters,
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
    } else if matches!(track.kind(), TrackKind::CueControl { .. }) {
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
        if matches!(track.kind(), TrackKind::MeterControl) {
            return Err(String::from(
                "this section has a meter_control line; its bars are edited as text",
            ));
        }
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
            LineRole::VoiceLayer(_) => {
                let has_pitches: bool = line.is_some_and(|line: &Line| line.tonic().is_some());
                spelling_for(
                    track,
                    section.key(),
                    section.own_key(),
                    line.and_then(|line: &Line| line.tonic_octave().zip(line.tonic()))
                        .or_else(|| written_tonic(section, track.name(), role)),
                    has_pitches,
                )?
                .0
            }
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
        });
    }
    Ok(lines)
}

/// A bar of rests, as written between barlines.
fn rest_bar_text(length_ticks: u64) -> Result<String, String> {
    let words: Vec<String> = rests(length_ticks, 0)?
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
/// When the section's bars differ in meter, a bar is inside repeat signs
/// where that is not allowed, the lines' repeat signs differ, or the text
/// would not read back as changed.
pub fn change_section_bars(
    song: &Song,
    text: &str,
    source: &SongSource,
    section: &Section,
    change: BarChange,
) -> Result<String, String> {
    if !section.bar_meters().is_uniform() {
        return Err(String::from(
            "this section's bars change meter; its bars are edited as text",
        ));
    }
    let written: &SectionSource = source
        .section(section.name())
        .ok_or_else(|| format!("could not find section \"{}\" in the text", section.name()))?;
    let lines: Vec<SectionLine> = section_lines(song, text, section, written)?;
    let bar_count: usize = usize::try_from(section.bar_count()).unwrap_or(0);
    let bar_ticks: u64 = section.bar_meters().bar_length_ticks(0);
    let group: Option<GroupSpan> = match change {
        BarChange::RepeatOff { at } | BarChange::RepeatPlays { at, .. } => {
            Some(same_group_in_every_line(&lines, at)?)
        }
        _ => None,
    };
    let mut edits: Vec<TextEdit> = Vec::new();
    for line in &lines {
        line_edits(line, change, bar_count, bar_ticks, &mut edits)?;
    }
    let new_text: String = remove_empty_parts(&apply_edits(text, edits)?, &lines);
    check_section(song, section, &new_text, change, bar_ticks, group)?;
    Ok(new_text)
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
                    "\"{}\" has no repeat signs at bar {}; every line of the section needs the                      same ones. Edit them as text",
                    line.written.track_name,
                    at + 1
                ));
            }
            (Some(span), Some(earlier)) if span != earlier => {
                return Err(format!(
                    "\"{}\" repeats other bars at bar {}; every line of the section needs the                      same repeat signs. Edit them as text",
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
    bar_count: usize,
    bar_ticks: u64,
    edits: &mut Vec<TextEdit>,
) -> Result<(), String> {
    // Insert `text` right after the closing barline of written bar `after`,
    // or right after the barline before written bar `before`.
    let insert_after = |after: usize, bar_text: String, edits: &mut Vec<TextEdit>| {
        let end: usize = line.bar(after).between_barlines.end + 1;
        edits.push(TextEdit {
            text_index: line.text_index(after),
            range: line.in_line(after, end..end),
            text: format!("{bar_text}|"),
        });
    };
    let replace_content = |bar: usize, content: String, edits: &mut Vec<TextEdit>| {
        edits.push(TextEdit {
            text_index: line.text_index(bar),
            range: line.in_line(bar, line.bar(bar).between_barlines.clone()),
            text: content,
        });
    };
    let new_bar_text = |beside: usize| -> Result<String, String> {
        if line.sample_source {
            line.content(beside, false)
        } else {
            rest_bar_text(bar_ticks)
        }
    };
    match change {
        BarChange::Insert { before } => {
            if before < bar_count {
                let written: usize = line.plain_bar(before)?;
                let start: usize = line.bar(written).between_barlines.start;
                let content: String = new_bar_text(written)?;
                edits.push(TextEdit {
                    text_index: line.text_index(written),
                    range: line.in_line(written, start..start),
                    text: format!("{content}|"),
                });
                // The bar after the new one now follows rests.
                replace_content(written, line.content(written, true)?, edits);
            } else {
                let written: usize = line.plain_bar(bar_count - 1)?;
                insert_after(written, new_bar_text(written)?, edits);
            }
        }
        BarChange::Delete { first, last } => {
            if last - first + 1 >= bar_count {
                return Err(String::from("a section keeps at least one bar"));
            }
            for played in first..=last {
                let written: usize = line.plain_bar(played)?;
                let between: Range<usize> = line.bar(written).between_barlines.clone();
                edits.push(TextEdit {
                    text_index: line.text_index(written),
                    range: line.in_line(written, between.start..between.end + 1),
                    text: String::new(),
                });
            }
            if last + 1 < bar_count {
                let next: usize = line.plain_bar(last + 1)?;
                replace_content(next, line.content(next, true)?, edits);
            }
        }
        BarChange::Duplicate { first, last } => {
            let mut copies: Vec<String> = Vec::new();
            for played in first..=last {
                let written: usize = line.plain_bar(played)?;
                copies.push(line.content(written, played == first)?);
            }
            let after: usize = line.plain_bar(last)?;
            insert_after(after, copies.join("|"), edits);
        }
        BarChange::Move { first, last, later } => {
            let (start, end): (usize, usize) = if later {
                (first, last + 1)
            } else {
                (
                    first
                        .checked_sub(1)
                        .ok_or_else(|| String::from("the bars are already first"))?,
                    last,
                )
            };
            if end >= bar_count {
                return Err(String::from("the bars are already last"));
            }
            let written: Vec<usize> = (start..=end)
                .map(|played| line.plain_bar(played))
                .collect::<Result<_, String>>()?;
            // The bars in their new order: the neighbour goes round the block.
            let mut order: Vec<usize> = written.clone();
            if later {
                order.rotate_right(1);
            } else {
                order.rotate_left(1);
            }
            for (place, from) in written.iter().zip(&order) {
                replace_content(*place, line.content(*from, true)?, edits);
            }
            if end + 1 < bar_count {
                let next: usize = line.plain_bar(end + 1)?;
                replace_content(next, line.content(next, true)?, edits);
            }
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
                    if !(1..=99).contains(&plays) {
                        return Err(String::from("a repeat group plays from 1 to 99 times"));
                    }
                    format!("%{plays}")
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

/// The bars each line should read as after `change`, from those before.
fn changed_bars(
    bars: &[WrittenBar],
    change: BarChange,
    rest: &WrittenBar,
    group: Option<GroupSpan>,
) -> Vec<WrittenBar> {
    let mut new: Vec<WrittenBar> = bars.to_vec();
    match change {
        BarChange::Insert { before } => new.insert(before.min(new.len()), rest.clone()),
        BarChange::Delete { first, last } => {
            new.drain(first..=last);
        }
        BarChange::Duplicate { first, last } | BarChange::RepeatOn { first, last } => {
            let copies: Vec<WrittenBar> = bars[first..=last].to_vec();
            let after: usize = last + 1;
            new.splice(after..after, copies);
        }
        BarChange::Move { first, last, later } => {
            if later {
                new[first..=last + 1].rotate_right(1);
            } else {
                new[first - 1..=last].rotate_left(1);
            }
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
fn check_section(
    song: &Song,
    section: &Section,
    new_text: &str,
    change: BarChange,
    bar_ticks: u64,
    group: Option<GroupSpan>,
) -> Result<(), String> {
    let index: usize = song
        .sections()
        .iter()
        .position(|candidate: &Section| std::ptr::eq(candidate, section))
        .ok_or_else(|| String::from("internal error: the section is not in the song"))?;
    let new_song: Song = read_song("edit", new_text).map_err(|messages: Vec<String>| {
        eprintln!(
            "The bars were not changed; the song would read: {}",
            messages.join("; ")
        );
        format!("the song would not accept it: {}", messages.join(" "))
    })?;
    let new_section: &Section = new_song
        .sections()
        .get(index)
        .ok_or_else(|| String::from("internal error: the section is gone after the change"))?;
    let rest: WrittenBar = WrittenBar {
        elements: rests(bar_ticks, 0)?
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
        let expected: Vec<WrittenBar> = changed_bars(&bars, change, &rest, group);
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
