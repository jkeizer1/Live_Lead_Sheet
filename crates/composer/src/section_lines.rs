//! Adding and removing a section's cue lines (EFS-5.14). Each edit takes
//! the song text and gives the new text, changing only the text lines it is
//! about; the document reads the result back before it accepts it.

use song_text::line_places::{BarPlace, LinePlaces, bar_layout};
use vocabulary::song::{CueDefinition, CueDestination, Song, Track, TrackKind};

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

/// The words that start a cue message (Song Notation, "Cues, in rhythm
/// notation"): a cue named by its message is declared when it is typed.
const MESSAGE_WORDS: [&str; 6] = ["cc", "program", "note", "start", "stop", "continue"];

/// The text with bar `played_bar` (as played, from 0) of the section's cue
/// line `line` written as `bar_text` (`"Start SQ-1":q r:h.`). A quoted
/// cue name the track does not declare, but that is a cue message
/// (`"cc 74 value 64":q`), is declared on the track, with the destination
/// of the track's first cue. The document reads the result back before it
/// accepts it.
///
/// # Errors
///
/// When the line or bar is not in the text, or a new cue needs a
/// destination the track has none of.
pub fn set_cue_bar(
    text: &str,
    source: &SongSource,
    song: &Song,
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
    let new_text: String = apply_edits(text, vec![edit])?;
    declare_typed_cues(&new_text, song, &line.track_name, bar_text)
}

/// Each quoted name in `bar_text` that `track_name` does not declare but
/// that is a cue message, declared at the end of the track's block.
fn declare_typed_cues(
    text: &str,
    song: &Song,
    track_name: &str,
    bar_text: &str,
) -> Result<String, String> {
    let cues: &[CueDefinition] = song
        .tracks()
        .iter()
        .find_map(|track: &Track| match track.kind() {
            TrackKind::CueControl { cues } if track.name() == track_name => Some(cues.as_slice()),
            _ => None,
        })
        .ok_or_else(|| format!("the song has no cue track \"{track_name}\""))?;
    let mut new_names: Vec<String> = Vec::new();
    for name in quoted_names(bar_text) {
        let declared: bool = cues.iter().any(|cue: &CueDefinition| cue.name() == name);
        let is_message: bool = name
            .split_whitespace()
            .next()
            .is_some_and(|word: &str| MESSAGE_WORDS.contains(&word));
        if !declared && is_message && !new_names.contains(&name) {
            new_names.push(name);
        }
    }
    if new_names.is_empty() {
        return Ok(text.to_string());
    }
    let destination: String = match cues.first().map(CueDefinition::destination) {
        Some(CueDestination::Named(device)) => format!("\"{device}\""),
        Some(CueDestination::VoiceTrack(voice)) => format!("track \"{voice}\""),
        None => {
            return Err(format!(
                "\"{track_name}\" declares no cue to take a destination from. Declare one first, \
                 e.g. cue \"Start SQ-1\"  destination \"SQ-1\"  start"
            ));
        }
    };
    let source: SongSource = SongSource::read(text);
    let block = source
        .track(track_name)
        .ok_or_else(|| format!("could not find track \"{track_name}\" in the text"))?;
    let mut lines: TextLines = TextLines::of(text);
    let at: usize = (block.last_index + 1).min(lines.lines.len());
    for (offset, name) in new_names.iter().enumerate() {
        lines.lines.insert(
            at + offset,
            format!("  cue \"{name}\"  destination {destination}  {name}"),
        );
    }
    Ok(lines.joined())
}

/// The names in double quotes in `bar_text`, in order.
fn quoted_names(bar_text: &str) -> Vec<String> {
    bar_text
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// R on a cue line: the first element of bar `played_bar` changed over. A
/// rest becomes the track's first cue, of the same length; a cue becomes a
/// rest.
///
/// # Errors
///
/// When the bar cannot be read, or the track declares no cue.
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
    let first_cue: Option<String> =
        song.tracks()
            .iter()
            .find_map(|track: &Track| match track.kind() {
                TrackKind::CueControl { cues } if track.name() == line.track_name => cues
                    .first()
                    .map(|cue: &CueDefinition| cue.name().to_string()),
                _ => None,
            });
    let trimmed: &str = bar_text.trim();
    let changed: String = if let Some(after_rest) = trimmed.strip_prefix("r:") {
        let name: String = first_cue.ok_or_else(|| {
            format!(
                "\"{}\" declares no cue. Press E and type one, e.g. \"cc 74 value 64\":q",
                line.track_name
            )
        })?;
        format!("\"{name}\":{after_rest}")
    } else if let Some(after_quote) = trimmed.strip_prefix('"') {
        let (_, after_name): (&str, &str) = after_quote
            .split_once('"')
            .ok_or_else(|| format!("bar {}: a cue name has no closing quote", played_bar + 1))?;
        let length: &str = after_name
            .strip_prefix(':')
            .ok_or_else(|| format!("bar {}: the cue has no length", played_bar + 1))?;
        format!("r:{length}")
    } else {
        return Err(format!(
            "bar {} does not start with a rest or a cue. Press E to change it",
            played_bar + 1
        ));
    };
    set_cue_bar(
        text,
        source,
        song,
        (section_name, line, played_bar),
        &changed,
    )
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
