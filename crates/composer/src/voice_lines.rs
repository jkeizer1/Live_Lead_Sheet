//! Every voice track has a line in every section (Editor Draft, "Every
//! voice track has a line in every section"), so the musician sees what
//! every track does, silence included, as in a band score, and every edit
//! works on a line that is in the song text. The editor completes each
//! song text it takes: a section that lacks a voice track's line gets one
//! of rests, so no edit has to add it later.
//!
//! The song file still allows a line to be left out (the track rests); this
//! only fills in what a hand edit or an older song left out.

use vocabulary::song::{Section, Song, Track, TrackKind};

use crate::edits::{LineChoice, line_indent, replace_line};
use crate::line_bars::rest_bar;
use crate::line_text::{NoteSpelling, WrittenBar, line_text};
use crate::session_music::{FIRST_LAYER, line_of};
use crate::song_source::SongSource;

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
    fn a_complete_song_is_left_as_it_is() {
        let song: Song = read_song("complete_voice_lines.song", COMPLETE).unwrap();
        assert_eq!(with_voice_lines(&song, COMPLETE).unwrap(), COMPLETE);
    }
}
