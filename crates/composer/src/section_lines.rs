//! Adding and removing a section's cue lines (EFS-5.14). Each edit takes
//! the song text and gives the new text, changing only the text lines it is
//! about; the document reads the result back before it accepts it.

use song_text::line_places::{BarPlace, LinePlaces, bar_layout};
use vocabulary::song::{Song, Track, TrackKind};

use crate::dynamics_edit::rest_line_like_voice;
use crate::edits::TextLines;
use crate::line_edit::{PartInText, bars_texts, parts_of};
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
        .filter(|track: &&Track| matches!(track.kind(), TrackKind::CueControl { .. }))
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
