//! Adding and removing a section's cue lines (EFS-5.14). Each edit takes
//! the song text and gives the new text, changing only the text lines it is
//! about; the document reads the result back before it accepts it.

use song_text::line_places::{BarPlace, LinePlaces, bar_layout};
use vocabulary::cue::CueDefinition;
use vocabulary::song::{Song, Track, TrackKind};

use crate::dynamics_edit::rest_line_like_voice;
use crate::edits::TextLines;
use crate::line_edit::{PartInText, TextEdit, apply_edits, bars_texts, parts_of};
use crate::session_music::Target;
use crate::song_source::{LineSource, SectionSource, SongSource};

/// A section's line on a cue control track, named by its track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueLine {
    pub track_name: String,
}

impl CueLine {
    /// How the menu and the messages name it: `cue line on "Cues"`.
    #[must_use]
    pub fn label(&self) -> String {
        format!("cue line on \"{}\"", self.track_name)
    }
}

/// The song's cue control tracks, in order: each one's line, and whether
/// the section has it.
fn cue_tracks(song: &Song, section: &SectionSource) -> Vec<(CueLine, bool)> {
    song.tracks()
        .iter()
        .filter(|track: &&Track| matches!(track.kind(), TrackKind::CueControl))
        .map(|track: &Track| {
            let has_line: bool = section
                .lines
                .iter()
                .any(|line: &LineSource| line.track_name == track.name());
            (
                CueLine {
                    track_name: track.name().to_string(),
                },
                has_line,
            )
        })
        .collect()
}

/// The cue lines the section has, in the order of the song's tracks.
#[must_use]
pub fn cue_lines(song: &Song, source: &SongSource, section_name: &str) -> Vec<CueLine> {
    source
        .section(section_name)
        .map_or_else(Vec::new, |section: &SectionSource| {
            cue_tracks(song, section)
                .into_iter()
                .filter_map(|(line, has_line): (CueLine, bool)| has_line.then_some(line))
                .collect()
        })
}

/// The cue lines Ins offers in the section: one for each cue control
/// track that has no line there.
#[must_use]
pub fn cue_lines_to_add(song: &Song, source: &SongSource, section_name: &str) -> Vec<CueLine> {
    source
        .section(section_name)
        .map_or_else(Vec::new, |section: &SectionSource| {
            cue_tracks(song, section)
                .into_iter()
                .filter_map(|(line, has_line): (CueLine, bool)| (!has_line).then_some(line))
                .collect()
        })
}

/// The text with `line` added to the target's section (EFS-5.14): the bars
/// and repeat signs of the target track's line, a rest in every bar, under
/// the section's last line.
///
/// # Errors
///
/// When the section or a line to copy the bars from is not in the text.
pub fn add_cue_line(target: &Target<'_>, line: &CueLine) -> Result<String, String> {
    let head: String = format!("line \"{}\"", line.track_name);
    rest_line_like_voice(target, &head, None)
}

/// The section's line `line`, as written.
fn written_line<'a>(
    source: &'a SongSource,
    section_name: &str,
    line: &CueLine,
) -> Result<&'a LineSource, String> {
    source
        .section(section_name)
        .ok_or_else(|| format!("the song has no section \"{section_name}\""))?
        .lines
        .iter()
        .find(|written: &&LineSource| written.track_name == line.track_name)
        .ok_or_else(|| format!("\"{section_name}\" has no {}", line.label()))
}

/// The text with `line` removed from section `section_name` (EFS-5.14).
///
/// # Errors
///
/// When the section or the line is not in the text.
pub fn remove_cue_line(
    text: &str,
    source: &SongSource,
    section_name: &str,
    line: &CueLine,
) -> Result<String, String> {
    let written: &LineSource = written_line(source, section_name, line)?;
    let mut lines: TextLines = TextLines::of(text);
    let last_index: usize = written.last_index.min(lines.lines.len().saturating_sub(1));
    lines.lines.drain(written.first_index..=last_index);
    Ok(lines.joined())
}

/// The text with bar `played_bar` (as played, from 0) of the section's cue
/// line `line` written as `bar_text` (`"Start":q r:h.`, or a plain message,
/// `"cc 74 value 64":q`). The document reads the result back before it
/// accepts it, which refuses a cue the song does not define.
///
/// # Errors
///
/// When the line or bar is not in the text.
pub fn set_cue_bar(
    text: &str,
    source: &SongSource,
    (section_name, line, played_bar): (&str, &CueLine, usize),
    bar_text: &str,
) -> Result<String, String> {
    let written: &LineSource = written_line(source, section_name, line)?;
    let parts: Vec<PartInText> = parts_of(text, written);
    let layout: LinePlaces = bar_layout(&bars_texts(&parts))?;
    let written_bar: usize = *layout
        .played_bars
        .get(played_bar)
        .ok_or_else(|| format!("bar {} is not in the section", played_bar + 1))?;
    let bar: &BarPlace = &layout.bars[written_bar];
    let part: &PartInText = &parts[bar.part_index];
    let edit: TextEdit = TextEdit {
        text_index: part.text_index,
        range: part.offset + bar.content.start..part.offset + bar.content.end,
        text: format!(" {} ", bar_text.trim()),
    };
    apply_edits(text, vec![edit])
}

/// The text with the bars of the section's cue line `line` from
/// `first_played` (as played, from 0) on written as `bars`, one for each
/// (Ctrl+V on a cue line: pasted bars replace as many bars). The document
/// reads the result back before it accepts it.
///
/// # Errors
///
/// When the bars run past the section's end, or two of them would be
/// written into one bar played again by repeat signs and differ.
pub fn set_cue_bars(
    text: &str,
    source: &SongSource,
    (section_name, line, first_played): (&str, &CueLine, usize),
    bars: &[String],
) -> Result<String, String> {
    let written: &LineSource = written_line(source, section_name, line)?;
    set_bars_text(text, written, first_played, bars)
}

/// The text with the bars of the line `written` from `first_played` (as
/// played, from 0) on written as `bars`, one for each; each written bar
/// once, so a bar played again by repeat signs takes one text only.
///
/// # Errors
///
/// When the bars run past the section's end, or two of them would be
/// written into one bar played again by repeat signs and differ.
pub(crate) fn set_bars_text(
    text: &str,
    written: &LineSource,
    first_played: usize,
    bars: &[String],
) -> Result<String, String> {
    let parts: Vec<PartInText> = parts_of(text, written);
    let layout: LinePlaces = bar_layout(&bars_texts(&parts))?;
    if first_played + bars.len() > layout.played_bars.len() {
        return Err(format!(
            "{} bars do not fit from bar {} to the section's end",
            bars.len(),
            first_played + 1
        ));
    }
    // Each written bar once: a bar played again takes one text only.
    let mut chosen: Vec<(usize, &str)> = Vec::new();
    for (offset, bar_text) in bars.iter().enumerate() {
        let played: usize = first_played + offset;
        let written_bar: usize = layout.played_bars[played];
        match chosen.iter().find(|(bar, _)| *bar == written_bar) {
            Some((_, earlier)) if earlier.trim() != bar_text.trim() => {
                return Err(format!(
                    "bar {} is played again by repeat signs, and the times through would \
                     differ. Take the repeat signs off first (B %)",
                    played + 1
                ));
            }
            Some(_) => {}
            None => chosen.push((written_bar, bar_text)),
        }
    }
    let edits: Vec<TextEdit> = chosen
        .iter()
        .map(|(written_bar, bar_text)| {
            let bar: &BarPlace = &layout.bars[*written_bar];
            let part: &PartInText = &parts[bar.part_index];
            TextEdit {
                text_index: part.text_index,
                range: part.offset + bar.content.start..part.offset + bar.content.end,
                text: format!(" {} ", bar_text.trim()),
            }
        })
        .collect();
    apply_edits(text, edits)
}

/// R on a cue line: the first element of bar `played_bar` changed over. A
/// rest becomes the song's first defined cue, of the same length; a cue
/// becomes a rest.
///
/// # Errors
///
/// When the bar cannot be read, or the song defines no cue.
pub fn toggle_cue_rest(
    text: &str,
    source: &SongSource,
    song: &Song,
    (section_name, line, played_bar): (&str, &CueLine, usize),
) -> Result<String, String> {
    let bar_text: String = cue_bars_as_played(text, source, section_name, line)?
        .get(played_bar)
        .cloned()
        .ok_or_else(|| format!("bar {} is not in the section", played_bar + 1))?;
    let first_cue: Option<String> = song
        .cue_definitions()
        .first()
        .map(|cue: &CueDefinition| cue.name().to_string());
    let trimmed: &str = bar_text.trim();
    let changed: String = if let Some(after_rest) = trimmed.strip_prefix("r:") {
        let name: String = first_cue.ok_or_else(|| {
            String::from(
                "the song defines no cue. Press E and type a message, e.g. \"cc 74 value 64\":q",
            )
        })?;
        format!("\"{name}\":{after_rest}")
    } else if let Some(after_quote) = trimmed.strip_prefix('"') {
        let (_, after_name): (&str, &str) = after_quote
            .split_once('"')
            .ok_or_else(|| format!("bar {}: a cue name has no closing quote", played_bar + 1))?;
        // The length follows the colon, after any `("1st repeat only")` and
        // values.
        let (_, length): (&str, &str) = after_name
            .split_once(':')
            .ok_or_else(|| format!("bar {}: the cue has no length", played_bar + 1))?;
        format!("r:{length}")
    } else {
        return Err(format!(
            "bar {} does not start with a rest or a cue. Press E to change it",
            played_bar + 1
        ));
    };
    set_cue_bar(text, source, (section_name, line, played_bar), &changed)
}

/// Whether bar `played_bar` (as played, from 0) of the section's cue line
/// is inside repeat signs: its written bar is played more than once.
///
/// # Errors
///
/// When the line is not in the text, or its bars cannot be read.
pub fn cue_bar_in_repeat(
    text: &str,
    source: &SongSource,
    (section_name, line, played_bar): (&str, &CueLine, usize),
) -> Result<bool, String> {
    let written: &LineSource = written_line(source, section_name, line)?;
    let parts: Vec<PartInText> = parts_of(text, written);
    let layout: LinePlaces = bar_layout(&bars_texts(&parts))?;
    let written_bar: usize = *layout
        .played_bars
        .get(played_bar)
        .ok_or_else(|| format!("bar {} is not in the section", played_bar + 1))?;
    Ok(layout
        .played_bars
        .iter()
        .filter(|bar: &&usize| **bar == written_bar)
        .count()
        > 1)
}

/// What F3 shows in a cue line's row for each bar of the section as
/// played: the bar written for it, repeat signs followed, as the voice
/// lines follow them.
///
/// # Errors
///
/// When the line is not in the text, or its bars cannot be read.
pub fn cue_bars_as_played(
    text: &str,
    source: &SongSource,
    section_name: &str,
    line: &CueLine,
) -> Result<Vec<String>, String> {
    let written: &LineSource = written_line(source, section_name, line)?;
    let parts: Vec<PartInText> = parts_of(text, written);
    let layout: LinePlaces = bar_layout(&bars_texts(&parts))?;
    layout
        .played_bars
        .iter()
        .map(|written_bar: &usize| -> Result<String, String> {
            let bar: &BarPlace = layout
                .bars
                .get(*written_bar)
                .ok_or_else(|| format!("written bar {} is not in the line", written_bar + 1))?;
            let part: &PartInText = parts
                .get(bar.part_index)
                .ok_or_else(|| format!("written bar {} is not in the line", written_bar + 1))?;
            part.bars
                .get(bar.content.clone())
                .map(|content: &str| content.trim().to_string())
                .ok_or_else(|| format!("written bar {} is not in its text line", written_bar + 1))
        })
        .collect()
}
