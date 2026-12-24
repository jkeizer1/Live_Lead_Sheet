//! The cue dialog's edits (`docs/Architecture/Cue_Spec.md`, section 11): one
//! cue placed in a bar of a cue line, or taken out of it, and the song's
//! cue definitions added, changed or deleted. Each edit takes the song text
//! and gives the new text; the document reads the result back before it
//! accepts it, which refuses anything the song file refuses.

use note_spelling::note_value::NoteValue;
use song_text::cue_text::{WrittenCue, options_end, parse_placed_cue, written_cue};
use song_text::rhythm_bar::{BarElement, LineCarry, parse_song_fragment};
use song_text::song_file::CUE_NOTES_CLOSE;
use song_text::text_line::{keyword_rest, quoted_prefix, without_comment};
use vocabulary::cue::{CueDefinition, PlacedCue};
use vocabulary::rhythm_pattern::{ElementKind, ElementMarks};
use vocabulary::song::{ElementContents, Section, Song};
use vocabulary::time_signature::TimeSignature;

use crate::apply::{RhythmBars, RhythmSlot};
use crate::bar_fill::rests_in_bar;
use crate::edits::TextLines;
use crate::line_edit::{WorkElement, WorkLine};
use crate::line_text::{WrittenElement, WrittenSound, value_text};
use crate::note_edits::{NoteRange, clear_broken_ties};
use crate::session_music::Target;
use crate::song_source::{LineSource, SongSource};
use crate::work_music::{work_line_of, write_work};

/// One element of a cue line's bar: where it starts, how long it is, and,
/// for a cue, how it is written before its colon (`"LPF" 30`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueBarElement {
    /// Ticks from the start of the bar.
    pub start_ticks: u64,
    pub length_ticks: u64,
    /// `None` for a rest.
    pub cue: Option<String>,
}

/// The elements of a cue line's bar, as written between its barlines.
///
/// # Errors
///
/// When the bar cannot be read, with the reader's message.
pub fn cue_bar_elements(
    bar_text: &str,
    meter: TimeSignature,
) -> Result<Vec<CueBarElement>, String> {
    let mut carry: LineCarry = LineCarry::start_of_line();
    parse_song_fragment(bar_text, meter, &mut carry)?
        .into_iter()
        .map(|element: BarElement| {
            let cue: Option<String> = match element.kind {
                ElementKind::Rest => None,
                ElementKind::Sounding => Some(element.contents_text.ok_or_else(|| {
                    String::from("a cue line's bar holds an element that names no cue")
                })?),
            };
            Ok(CueBarElement {
                start_ticks: element.start_ticks,
                length_ticks: element.length_ticks,
                cue,
            })
        })
        .collect()
}

/// The bar with the cue `written` (before its colon) starting at
/// `start_ticks` for `length_ticks`. The bar's other cues stay where they
/// do not overlap the new one; rests on the beat fill the rest of the bar.
///
/// # Errors
///
/// When the cue runs past the bar's end, or a length cannot be written as
/// one note value or filled with rests on the beat.
pub fn bar_with_cue(
    elements: &[CueBarElement],
    meter: TimeSignature,
    (start_ticks, length_ticks): (u64, u64),
    written: &str,
) -> Result<String, String> {
    let end_ticks: u64 = start_ticks + length_ticks;
    if end_ticks > meter.bar_length().ticks() {
        return Err(String::from(
            "the cue runs past the end of the bar. Choose a shorter length or an earlier beat",
        ));
    }
    let mut cues: Vec<(u64, u64, String)> = kept_cues(elements, |element| {
        element.start_ticks + element.length_ticks <= start_ticks
            || element.start_ticks >= end_ticks
    });
    cues.push((start_ticks, length_ticks, written.to_string()));
    cues.sort_by_key(|(start, _, _)| *start);
    bar_text_of(meter, &cues)
}

/// The bar with the cue that starts at `start_ticks` made a rest.
///
/// # Errors
///
/// When no cue starts there, or the bar cannot be written again.
pub fn bar_without_cue(
    elements: &[CueBarElement],
    meter: TimeSignature,
    start_ticks: u64,
) -> Result<String, String> {
    if !elements
        .iter()
        .any(|element| element.cue.is_some() && element.start_ticks == start_ticks)
    {
        return Err(String::from(
            "no cue starts there, so there is nothing to remove",
        ));
    }
    let cues: Vec<(u64, u64, String)> =
        kept_cues(elements, |element| element.start_ticks != start_ticks);
    bar_text_of(meter, &cues)
}

/// The cues of `elements` that `keep` keeps, as (start, length, written).
fn kept_cues(
    elements: &[CueBarElement],
    keep: impl Fn(&CueBarElement) -> bool,
) -> Vec<(u64, u64, String)> {
    elements
        .iter()
        .filter(|element| keep(element))
        .filter_map(|element: &CueBarElement| {
            element
                .cue
                .clone()
                .map(|cue: String| (element.start_ticks, element.length_ticks, cue))
        })
        .collect()
}

/// A bar's text from its cues in order, with rests on the beat between
/// them and after the last.
fn bar_text_of(meter: TimeSignature, cues: &[(u64, u64, String)]) -> Result<String, String> {
    let mut words: Vec<String> = Vec::new();
    let mut at_ticks: u64 = 0;
    let rest_words = |from_ticks: u64, to_ticks: u64, words: &mut Vec<String>| {
        for rest_ticks in rests_in_bar(meter, from_ticks, to_ticks)? {
            words.push(format!("r:{}", length_text(rest_ticks)?));
        }
        Ok::<(), String>(())
    };
    for (start_ticks, length_ticks, written) in cues {
        rest_words(at_ticks, *start_ticks, &mut words)?;
        words.push(format!("{written}:{}", length_text(*length_ticks)?));
        at_ticks = start_ticks + length_ticks;
    }
    rest_words(at_ticks, meter.bar_length().ticks(), &mut words)?;
    Ok(words.join(" "))
}

/// `q`, `h.`: a length as one written note value.
fn length_text(length_ticks: u64) -> Result<String, String> {
    NoteValue::from_ticks(length_ticks)
        .map(value_text)
        .ok_or_else(|| {
            format!(
                "a length of {} is no plain or dotted note value",
                song_text::length_words::describe_length(length_ticks).description
            )
        })
}

/// A line of `cue_definitions`:
/// `  cue "LPF"  cc 74  delay_cue 20 ms  symbol "fad-filter-lowpass"`.
#[must_use]
pub fn definition_line(definition: &CueDefinition) -> String {
    format!("  cue {definition}")
}

/// Where the `cue_definitions` block is: the index of its own text line,
/// and of its last `cue` line (the block line itself when it has none).
fn definitions_block(lines: &TextLines) -> Option<(usize, usize)> {
    let start: usize = lines
        .lines
        .iter()
        .position(|line: &String| without_comment(line).trim() == "cue_definitions")?;
    let mut last: usize = start;
    for (index, line) in lines.lines.iter().enumerate().skip(start + 1) {
        let content: &str = without_comment(line).trim();
        if content.is_empty() {
            continue;
        }
        if keyword_rest(content, "cue").is_none() {
            break;
        }
        last = index;
    }
    Some((start, last))
}

/// The index of the `cue "name"` line of the `cue_definitions` block.
fn definition_index(lines: &TextLines, name: &str) -> Option<usize> {
    let (start, last) = definitions_block(lines)?;
    (start + 1..=last).find(|index: &usize| {
        lines.lines.get(*index).is_some_and(|line: &String| {
            keyword_rest(without_comment(line).trim(), "cue")
                .and_then(quoted_prefix)
                .is_some_and(|(written_name, _)| written_name == name)
        })
    })
}

/// The text with a new cue definition, at the end of the `cue_definitions`
/// block; a song with no block gets one before its first track.
///
/// # Errors
///
/// When the song has neither a block nor a track to put one before.
pub fn add_cue_definition(
    text: &str,
    source: &SongSource,
    definition: &CueDefinition,
) -> Result<String, String> {
    let mut lines: TextLines = TextLines::of(text);
    let new_line: String = definition_line(definition);
    if let Some((_, last)) = definitions_block(&lines) {
        lines.lines.insert(last + 1, new_line);
    } else {
        let first_track: usize = source
            .tracks
            .first()
            .map(|track| track.header_index)
            .ok_or_else(|| String::from("the song has no track to put cue_definitions before"))?;
        lines.lines.splice(
            first_track..first_track,
            [String::from("cue_definitions"), new_line, String::new()],
        );
    }
    Ok(with_notes_of(
        &lines.joined(),
        definition.name(),
        Some(definition),
    ))
}

/// The text with the definition named `old_name` replaced by `definition`;
/// a new name is written on every cue line that places it.
///
/// # Errors
///
/// When the song has no such definition.
pub fn change_cue_definition(
    text: &str,
    source: &SongSource,
    old_name: &str,
    definition: &CueDefinition,
) -> Result<String, String> {
    let mut lines: TextLines = TextLines::of(text);
    let index: usize = definition_index(&lines, old_name)
        .ok_or_else(|| format!("the song defines no cue \"{old_name}\""))?;
    lines.lines[index] = definition_line(definition);
    let new_name: &str = definition.name();
    if new_name != old_name {
        let old_quoted: String = format!("\"{old_name}\"");
        let new_quoted: String = format!("\"{new_name}\"");
        for line_index in cue_line_indices(source) {
            if let Some(line) = lines.lines.get_mut(line_index) {
                *line = in_bars(line, |bars: &str| bars.replace(&old_quoted, &new_quoted));
            }
        }
    }
    // The notes go with the definition, under its new name if renamed.
    Ok(with_notes_of(&lines.joined(), old_name, Some(definition)))
}

/// The text with the definition named `name` deleted, and every use of it
/// made a rest of its length.
///
/// # Errors
///
/// When the song has no such definition.
pub fn delete_cue_definition(
    text: &str,
    source: &SongSource,
    name: &str,
) -> Result<String, String> {
    let mut lines: TextLines = TextLines::of(text);
    let index: usize = definition_index(&lines, name)
        .ok_or_else(|| format!("the song defines no cue \"{name}\""))?;
    let quoted: String = format!("\"{name}\"");
    for line_index in cue_line_indices(source) {
        if let Some(line) = lines.lines.get_mut(line_index) {
            *line = in_bars(line, |bars: &str| uses_resting(bars, &quoted));
        }
    }
    lines.lines.remove(index);
    // Its notes go with it.
    Ok(with_notes_of(&lines.joined(), name, None))
}

/// The `cue_notes` block of `definition`, as the song writes it: the
/// block's lines indented by two spaces, blank lines left blank. Empty when
/// the definition has no notes.
fn notes_block(definition: &CueDefinition) -> Vec<String> {
    let Some(notes) = definition.notes() else {
        return Vec::new();
    };
    let mut block: Vec<String> = vec![format!("cue_notes \"{}\"", definition.name())];
    block.extend(notes.lines().map(|line: &str| {
        if line.trim().is_empty() {
            String::new()
        } else {
            format!("  {line}")
        }
    }));
    block.push(String::from(CUE_NOTES_CLOSE));
    block
}

/// `text` with the `cue_notes` block of the cue once named `old_name` (or
/// named as `definition` is) written as `definition`'s notes: replaced
/// where it stands, removed when it has none, or added after the
/// `cue_definitions` block. `definition` `None` removes the block of
/// `old_name`.
fn with_notes_of(text: &str, old_name: &str, definition: Option<&CueDefinition>) -> String {
    let source: SongSource = SongSource::read(text);
    let mut lines: TextLines = TextLines::of(text);
    let new_block: Vec<String> = definition.map_or_else(Vec::new, notes_block);
    let existing = source
        .cue_notes
        .iter()
        .find(|block| block.name == old_name || definition.is_some_and(|d| d.name() == block.name));
    match existing {
        Some(block) => {
            let close: usize = block.close_index.unwrap_or(block.open_index);
            let last: usize = close.min(lines.lines.len().saturating_sub(1));
            lines.lines.splice(block.open_index..=last, new_block);
        }
        None if !new_block.is_empty() => {
            if let Some((_, last)) = definitions_block(&lines) {
                let after: usize = last + 1;
                let mut inserted: Vec<String> = vec![String::new()];
                inserted.extend(new_block);
                lines.lines.splice(after..after, inserted);
            }
        }
        None => {}
    }
    lines.joined()
}

/// The text lines that carry the bars of every cue line.
fn cue_line_indices(source: &SongSource) -> Vec<usize> {
    source
        .sections
        .iter()
        .flat_map(|section| section.lines.iter())
        .filter(|line: &&LineSource| line.cue_line.is_some())
        .flat_map(|line: &LineSource| line.first_index..=line.last_index)
        .collect()
}

/// `line` with `change` made to its bars only, from its first `|`: the
/// track's name before them is never touched.
fn in_bars(line: &str, change: impl Fn(&str) -> String) -> String {
    match line.find('|') {
        Some(bars_at) => format!("{}{}", &line[..bars_at], change(&line[bars_at..])),
        None => line.to_string(),
    }
}

/// `bars` with each cue written `quoted` (and what follows it before its
/// colon) made a rest: `"LPF" 30:q` and `"LPF"(delay_cue:20ms) 30:q` become
/// `r:q`.
fn uses_resting(bars: &str, quoted: &str) -> String {
    let mut written: String = String::new();
    let mut rest: &str = bars;
    while let Some(at) = rest.find(quoted) {
        let after: &str = &rest[at + quoted.len()..];
        // The colon of the length comes after the options, which may hold
        // one of their own (`delay_cue:20ms`).
        let Some(colon_at) = options_end(after)
            .and_then(|end: usize| after[end..].find(':').map(|colon: usize| end + colon))
        else {
            break;
        };
        written.push_str(&rest[..at]);
        written.push('r');
        rest = &after[colon_at..];
    }
    written.push_str(rest);
    written
}

/// Where the cue named `name` is placed: each section and bar, as played,
/// counted from 1.
#[must_use]
pub fn cue_uses(song: &Song, name: &str) -> Vec<(String, usize)> {
    let mut uses: Vec<(String, usize)> = Vec::new();
    for section in song.composed_sections() {
        let section: &Section = section;
        for line in section.lines() {
            for line_element in line.elements() {
                let Some(ElementContents::Cue(placed)) = line_element.contents() else {
                    continue;
                };
                if placed.name() != name {
                    continue;
                }
                let bar_number: usize = section
                    .bar_meters()
                    .bar_at(line_element.element().start().ticks())
                    .0
                    + 1;
                let place: (String, usize) = (section.name().to_string(), bar_number);
                if !uses.contains(&place) {
                    uses.push(place);
                }
            }
        }
    }
    uses
}

/// The uses as the question names them: `Verse bars 2 and 4, Chorus bar 1`.
#[must_use]
pub fn uses_words(uses: &[(String, usize)]) -> String {
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (section_name, bar_number) in uses {
        match groups.iter_mut().find(|(name, _)| name == section_name) {
            Some((_, bars)) => bars.push(*bar_number),
            None => groups.push((section_name.clone(), vec![*bar_number])),
        }
    }
    groups
        .iter()
        .map(|(name, bars)| {
            let numbers: Vec<String> = bars.iter().map(ToString::to_string).collect();
            match numbers.as_slice() {
                [one] => format!("{name} bar {one}"),
                [before @ .., last] => format!("{name} bars {} and {last}", before.join(", ")),
                [] => name.clone(),
            }
        })
        .collect::<Vec<String>>()
        .join(", ")
}

/// The definitions of `song` by name, for the dialog's menu.
#[must_use]
pub fn definition_named<'a>(
    definitions: &'a [CueDefinition],
    name: &str,
) -> Option<&'a CueDefinition> {
    definitions
        .iter()
        .find(|definition: &&CueDefinition| definition.name() == name)
}

/// R on a cue line (`Cue_Spec.md`, section 6): each selected rest becomes
/// a cue of its length, and each cue a rest. The first selected element
/// decides which way all go. The cue placed is the nearest one before it on
/// the line, its name and values, or the song's first definition when none
/// comes before. Returns whether they are now rests.
///
/// # Errors
///
/// When the song defines no cue, or the first definition needs a value.
pub fn toggle_cue_rests(
    definitions: &[CueDefinition],
    work: &mut WorkLine,
    range: NoteRange,
) -> Result<bool, String> {
    let to_rest: bool = work
        .element(range.first)
        .ok_or_else(|| String::from("nothing is selected"))?
        .written
        .sound
        != WrittenSound::Rest;
    for index in range.first..=range.last {
        let Some((bar_index, place)) = work.locate(index) else {
            continue;
        };
        let is_rest: bool = work.bars[bar_index][place].written.sound == WrittenSound::Rest;
        let sound: WrittenSound = if to_rest {
            WrittenSound::Rest
        } else if is_rest {
            WrittenSound::Plays(ElementContents::Cue(cue_to_place(
                definitions,
                work,
                index,
            )?))
        } else {
            continue;
        };
        let written: &mut WrittenElement = &mut work.bars[bar_index][place].written;
        written.sound = sound;
        if to_rest {
            // A rest carries no mark.
            written.marks = ElementMarks::NONE;
        }
    }
    clear_broken_ties(work);
    Ok(to_rest)
}

/// A library rhythm over the selected bars of the target's cue line
/// (`target.role` a cue line): each sounding element of the rhythm is a
/// cue, each rest a rest. The cue is the first in the selected bars, or the
/// one R would place at their start (the nearest before them, else the
/// song's first definition), with its value. The rhythm's bars repeat when
/// fewer than the bars selected.
///
/// # Errors
///
/// When the rhythm's meter is not a selected bar's, the song defines no
/// cue, or the line cannot be written.
pub fn rhythm_on_cue_line(target: &Target<'_>, rhythm: &RhythmBars) -> Result<String, String> {
    let original: WorkLine = work_line_of(target)?;
    let mut work: WorkLine = original.clone();
    let first_bar: usize = target.first_bar;
    let last_bar: usize = (first_bar + target.bar_count).min(work.bars.len());
    if rhythm.bars.is_empty() || first_bar >= last_bar {
        return Err(String::from("no bar is selected"));
    }
    let cue: PlacedCue = cue_for_rhythm(target.song.cue_definitions(), &work, first_bar..last_bar)?;
    for (offset, bar_index) in (first_bar..last_bar).enumerate() {
        let slots: &[RhythmSlot] = &rhythm.bars[offset % rhythm.bars.len()];
        let meter: TimeSignature = rhythm.meters[offset % rhythm.meters.len()];
        if meter != work.bar_meters[bar_index] {
            return Err(format!(
                "the rhythm is in {meter}, and bar {} is in {}",
                bar_index + 1,
                work.bar_meters[bar_index]
            ));
        }
        work.bars[bar_index] = slots
            .iter()
            .map(|slot: &RhythmSlot| WorkElement {
                written: WrittenElement {
                    sound: if slot.sounding {
                        WrittenSound::Plays(ElementContents::Cue(cue.clone()))
                    } else {
                        WrittenSound::Rest
                    },
                    length_ticks: slot.length_ticks,
                    // A cue carries no marks and is not tied.
                    marks: ElementMarks::NONE,
                    tied_to_next: false,
                    octave_shift_octaves: 0,
                },
                origin: None,
            })
            .collect();
    }
    write_work(target, &original, &work)
}

/// The cue a rhythm laid on the cue line's `bars` places on each of its
/// notes: the first cue in those bars, with its value, or the one R would
/// place at their start (the nearest before them, else the song's first
/// definition).
///
/// # Errors
///
/// When the song defines no cue, or the first definition needs a value.
pub fn cue_for_rhythm(
    definitions: &[CueDefinition],
    work: &WorkLine,
    bars: std::ops::Range<usize>,
) -> Result<PlacedCue, String> {
    let first_bar: usize = bars.start;
    let in_bars: Option<PlacedCue> = bars
        .flat_map(|bar_index: usize| work.bars.get(bar_index).into_iter().flatten())
        .find_map(|element| match &element.written.sound {
            WrittenSound::Plays(ElementContents::Cue(placed)) => Some(placed.clone()),
            _ => None,
        });
    match in_bars {
        Some(placed) => Ok(placed),
        None => cue_to_place(definitions, work, work.index_of(first_bar, 0)),
    }
}

/// The cue R places at element `index`: the nearest cue before it on the
/// line, by its name and values, without its options; else the song's
/// first definition.
fn cue_to_place(
    definitions: &[CueDefinition],
    work: &WorkLine,
    index: usize,
) -> Result<PlacedCue, String> {
    let before: Option<&PlacedCue> = (0..index)
        .rev()
        .filter_map(|earlier: usize| work.element(earlier))
        .find_map(|element| match &element.written.sound {
            WrittenSound::Plays(ElementContents::Cue(placed)) => Some(placed),
            _ => None,
        });
    let written: String = if let Some(placed) = before {
        let WrittenCue { name, values, .. } = written_cue(placed.written())?;
        WrittenCue {
            name,
            first_repeat_only: false,
            delay: None,
            values,
        }
        .text()
    } else {
        let first: &CueDefinition = definitions.first().ok_or_else(|| {
            String::from("the song defines no cue. Define one under cue_definitions first")
        })?;
        format!("\"{}\"", first.name())
    };
    parse_placed_cue(&written, definitions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vocabulary::ticks::TICKS_PER_QUARTER_NOTE;

    const QUARTER: u64 = TICKS_PER_QUARTER_NOTE;

    fn four_four() -> TimeSignature {
        TimeSignature::new(4, 4).unwrap()
    }

    // The bars below are fragments of one bar, as the bar parser's own
    // tests write them (CLAUDE.md, "Exception").

    #[test]
    fn a_cue_is_placed_on_its_beat_and_rests_fill_the_bar() {
        let elements: Vec<CueBarElement> = cue_bar_elements("r:w", four_four()).unwrap();
        let bar: String =
            bar_with_cue(&elements, four_four(), (QUARTER, QUARTER), "\"LPF\" 64").unwrap();
        assert_eq!(bar, "r:q \"LPF\" 64:q r:h");
    }

    #[test]
    fn other_cues_stay_unless_the_new_one_overlaps_them() {
        let elements: Vec<CueBarElement> =
            cue_bar_elements("\"Go\":q r:q \"Organ\":h", four_four()).unwrap();
        let bar: String =
            bar_with_cue(&elements, four_four(), (QUARTER, QUARTER), "\"start\"").unwrap();
        assert_eq!(bar, "\"Go\":q \"start\":q \"Organ\":h");
        // A half note from beat 2 overlaps the Organ on beat 3.
        let bar: String =
            bar_with_cue(&elements, four_four(), (QUARTER, 2 * QUARTER), "\"start\"").unwrap();
        assert_eq!(bar, "\"Go\":q \"start\":h r:q");
    }

    #[test]
    fn a_cue_past_the_bar_end_is_refused_and_removing_makes_a_rest() {
        let elements: Vec<CueBarElement> =
            cue_bar_elements("\"Go\":q r:q \"Organ\":h", four_four()).unwrap();
        assert!(
            bar_with_cue(&elements, four_four(), (3 * QUARTER, 2 * QUARTER), "\"Go\"").is_err()
        );
        assert_eq!(
            bar_without_cue(&elements, four_four(), 2 * QUARTER).unwrap(),
            "\"Go\":q r:q r:h"
        );
        assert!(bar_without_cue(&elements, four_four(), QUARTER).is_err());
    }

    #[test]
    fn uses_are_named_by_section_and_bar() {
        let uses: Vec<(String, usize)> = vec![
            (String::from("Verse"), 2),
            (String::from("Verse"), 4),
            (String::from("Chorus"), 1),
        ];
        assert_eq!(uses_words(&uses), "Verse bars 2 and 4, Chorus bar 1");
    }

    #[test]
    fn a_use_with_options_becomes_a_rest_of_its_length() {
        assert_eq!(
            uses_resting(
                "| \"LPF\"(delay_cue:20ms) 30:q \"Go\":q \"LPF\":h |",
                "\"LPF\""
            ),
            "| r:q \"Go\":q r:h |"
        );
    }
}
