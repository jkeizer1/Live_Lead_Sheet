//! Every voice track has a line in every section (Editor Draft, "Every
//! voice track has a line in every section"), so the musician sees what
//! every track does, silence included, as in a band score, and every edit
//! works on a line that is in the song text. The editor completes each
//! song text it takes: a section that lacks a voice track's line gets one
//! of rests, so no edit has to add it later.
//!
//! The song file still allows a line to be left out (the track rests); this
//! only fills in what a hand edit or an older song left out.

use std::ops::Range;

use song_text::line_places::{ElementPlace, LinePlaces, bar_layout, line_places};
use vocabulary::rhythm_pattern::ElementKind;
use vocabulary::song::{Section, Song, Track, TrackKind};

use crate::composed_bars::same_bars;
use crate::dynamics_edit::rest_words;
use crate::edits::{LineChoice, line_indent, replace_line};
use crate::line_bars::rest_bar;
use crate::line_edit::{PartInText, bars_texts, parts_of};
use crate::line_text::{NoteSpelling, WrittenBar, line_text};
use crate::session_music::{FIRST_LAYER, line_of};
use crate::song_source::{LineSource, SectionSource, SongSource};

/// `text` with every voice track given a line in every section. The same
/// text when nothing is missing.
///
/// Only the sections the song holds are completed: those an entry plays.
/// A section no entry plays (or only with `repeat 0`) is not read into the
/// song, so its bars are not known here; the editor does not open it.
///
/// # Errors
///
/// When a line of rests cannot be composed, or its section is not found in
/// the text; both would be a bug, and the message says which section and
/// track.
pub fn with_voice_lines(song: &Song, text: &str) -> Result<String, String> {
    let mut completed: String = text.to_string();
    for section in sections_once(song) {
        for track in song.tracks() {
            if !matches!(track.kind(), TrackKind::Voice { .. }) {
                continue;
            }
            if line_of(section, track.name(), FIRST_LAYER).is_none() {
                completed = with_rest_line(&completed, section, track).map_err(|why: String| {
                    format!(
                        "adding a line of rests for \"{}\" in section \"{}\": {why}",
                        track.name(),
                        section.name()
                    )
                })?;
            }
        }
    }
    Ok(completed)
}

/// `text` with each line that holds only rests given the bars and repeat
/// signs of its section's other lines, when the lines that play something
/// agree on them. A line of rests whose signs differ (a track added after
/// the section was composed, or a hand edit) would otherwise make the
/// section's lines differ and stop it being edited or played; its rests
/// sound the same either way, so it is changed without a word. The same
/// text when nothing needs it.
///
/// # Errors
///
/// When a line of rests cannot be composed for a bar's meter, which would
/// be a bug; the message says which section and track.
pub fn with_rest_lines_repeating_as_section(song: &Song, text: &str) -> Result<String, String> {
    let mut completed: String = text.to_string();
    for section in sections_once(song) {
        // One line at a time, each from the text as it now is. A section has
        // fewer lines than this; the bound only guards against a line that
        // would not take the signs.
        let line_count: usize = SongSource::read(&completed)
            .section(section.name())
            .map_or(0, |written| written.lines.len());
        for _ in 0..line_count {
            let source: SongSource = SongSource::read(&completed);
            let Some(written) = source.section(section.name()) else {
                break;
            };
            let Some((rests, reference)) = rest_line_to_align(&completed, written, section) else {
                break;
            };
            completed = with_bars_of(&completed, (&rests, &reference), section).map_err(
                |why: String| {
                    format!(
                        "giving the rests of \"{}\" the repeat signs of section \"{}\": {why}",
                        rests.track_name,
                        section.name()
                    )
                },
            )?;
        }
    }
    Ok(completed)
}

/// In section `written`, a line of only rests whose bars or repeat signs
/// differ from those of the lines that play something, when those agree,
/// and one of those lines to copy them from.
fn rest_line_to_align(
    text: &str,
    written: &SectionSource,
    section: &Section,
) -> Option<(LineSource, LineSource)> {
    // Each line's bars and elements; a line that cannot be read is left to
    // the reader, which says why.
    let layouts: Vec<(&LineSource, LinePlaces)> = written
        .lines
        .iter()
        .filter_map(|line: &LineSource| {
            let parts: Vec<PartInText> = parts_of(text, line);
            line_places(&bars_texts(&parts), section.bar_meters())
                .ok()
                .map(|layout: LinePlaces| (line, layout))
        })
        .collect();
    let only_rests = |layout: &LinePlaces| -> bool {
        !layout.elements.is_empty()
            && layout
                .elements
                .iter()
                .all(|place: &ElementPlace| place.element.kind == ElementKind::Rest)
    };
    let mut playing = layouts.iter().filter(|(_, layout)| !only_rests(layout));
    let (reference, reference_layout) = playing.next()?;
    if !playing.all(|(_, layout)| same_bars(reference_layout, layout)) {
        return None;
    }
    let (rests, _) = layouts
        .iter()
        .find(|(_, layout)| only_rests(layout) && !same_bars(reference_layout, layout))?;
    Some(((*rests).clone(), (*reference).clone()))
}

/// `text` with the line `rests` written as the bars and repeat signs of
/// `reference`, each bar a bar of rests in its meter, under its own header.
fn with_bars_of(
    text: &str,
    (rests, reference): (&LineSource, &LineSource),
    section: &Section,
) -> Result<String, String> {
    let parts: Vec<PartInText> = parts_of(text, reference);
    let layout: LinePlaces = bar_layout(&bars_texts(&parts))?;
    // Each written bar's rests, in the meter where it is first played.
    let bar_words: Vec<String> = (0..layout.bars.len())
        .map(|written_bar: usize| -> Result<String, String> {
            let played: usize = layout
                .played_bars
                .iter()
                .position(|bar: &usize| *bar == written_bar)
                .ok_or_else(|| format!("written bar {} is never played", written_bar + 1))?;
            Ok(rest_words(section.bar_meters().meter_of_bar(played))?.join(" "))
        })
        .collect::<Result<_, String>>()?;
    // The reference's bars text with each bar's elements replaced, from the
    // last bar back so each range still holds.
    let mut part_texts: Vec<String> = parts.iter().map(|part| part.bars.clone()).collect();
    for (written_bar, bar) in layout.bars.iter().enumerate().rev() {
        let range: Range<usize> = bar.content.clone();
        if let Some(part_text) = part_texts.get_mut(bar.part_index) {
            part_text.replace_range(range, &format!(" {} ", bar_words[written_bar]));
        }
    }
    // One text line: each later part's opening barline is the one before.
    let bars: String = part_texts
        .iter()
        .enumerate()
        .map(|(index, part_text)| {
            if index == 0 {
                part_text.clone()
            } else {
                part_text.trim_start_matches('|').to_string()
            }
        })
        .collect::<String>();
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let header: String = lines
        .get(rests.first_index)
        .and_then(|line: &String| line.split_once('|').map(|(head, _)| head.to_string()))
        .ok_or_else(|| String::from("the line of rests has no barline"))?;
    let last: usize = rests.last_index.min(lines.len().saturating_sub(1));
    lines.splice(
        rests.first_index..=last,
        [format!("{}  {}", header.trim_end(), bars.trim())],
    );
    Ok(lines.join("\n"))
}

/// Each section of the song once, as its first entry plays it. A section
/// played by several entries has the same lines, bars and own key in each.
fn sections_once(song: &Song) -> Vec<&Section> {
    let mut once: Vec<&Section> = Vec::new();
    for section in song.sections() {
        if !once
            .iter()
            .any(|seen: &&Section| seen.name() == section.name())
        {
            once.push(section);
        }
    }
    once
}

/// `text` with a line of `track` in `section` that rests through every bar.
fn with_rest_line(text: &str, section: &Section, track: &Track) -> Result<String, String> {
    let bar_count: usize = usize::try_from(section.bar_count())
        .map_err(|error| format!("the section's bar count does not fit: {error}"))?;
    let bars: Vec<WrittenBar> = (0..bar_count)
        .map(|bar_index: usize| rest_bar(section.bar_meters().meter_of_bar(bar_index)))
        .collect::<Result<_, String>>()?;
    let choice: LineChoice = LineChoice {
        track_name: track.name(),
        layer: 1,
        sample_source: false,
    };
    let source: SongSource = SongSource::read(text);
    let indent: String = line_indent(text, &source, section.name());
    // Rests only: the spelling is never used.
    let lines: Vec<String> = line_text(&indent, &choice.header(), &bars, NoteSpelling::NoteNames)
        .map_err(|error| error.to_string())?;
    replace_line(text, &source, section.name(), choice, lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_document::read_song;

    const MISSING: &str =
        include_str!("../../../songs_canonical/voice_lines/missing_voice_lines.song");
    const COMPLETE: &str =
        include_str!("../../../songs_canonical/voice_lines/complete_voice_lines.song");

    /// The text after the two comment lines every canonical file starts
    /// with, which say what each file is.
    fn after_comments(text: &str) -> &str {
        text.splitn(3, '\n').nth(2).unwrap()
    }

    #[test]
    fn a_missing_voice_line_is_added_as_rests() {
        let song: Song = read_song("missing_voice_lines.song", MISSING).unwrap();
        let completed: String = with_voice_lines(&song, MISSING).unwrap();
        assert_eq!(after_comments(&completed), after_comments(COMPLETE));
        assert!(read_song("completed", &completed).is_ok());
    }

    #[test]
    fn a_line_of_rests_takes_the_sections_repeat_signs() {
        const RESTS: &str =
            include_str!("../../../songs_canonical/voice_lines/rest_lines_in_repeats.song");
        const COMPLETED: &str = include_str!(
            "../../../songs_canonical/voice_lines/rest_lines_in_repeats_completed.song"
        );
        let song: Song = read_song("rest_lines_in_repeats.song", RESTS).unwrap();
        let with_lines: String = with_voice_lines(&song, RESTS).unwrap();
        let completed: String = with_rest_lines_repeating_as_section(&song, &with_lines).unwrap();
        assert_eq!(after_comments(&completed), after_comments(COMPLETED));
        // The completed song plays the same: its lines agree now.
        assert!(read_song("completed", &completed).is_ok());
        let again: Song = read_song("completed", &completed).unwrap();
        assert_eq!(
            with_rest_lines_repeating_as_section(&again, &completed).unwrap(),
            completed
        );
    }

    #[test]
    fn a_complete_song_is_left_as_it_is() {
        let song: Song = read_song("complete_voice_lines.song", COMPLETE).unwrap();
        assert_eq!(with_voice_lines(&song, COMPLETE).unwrap(), COMPLETE);
    }
}
