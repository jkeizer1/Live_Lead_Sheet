//! A section whose lines' repeat signs differ: one line repeats bars that
//! another writes out, so the section cannot be rendered once, as composed,
//! and a bar on screen could stand for a bar played again. Until the
//! musician replaces the repeat signs with the bars written out (Esc in F3),
//! the song is not played and the section's notes and bars are not edited.
//! Replacing them changes nothing that plays: the song file's reader writes
//! the signs out the same way when it reads the song.

use song_text::repeat_signs::{without_first_repeat_only, write_out_repeat_signs};

use crate::composed_bars::BarsAsComposed;
use crate::line_edit::{PartInText, TextEdit, apply_edits, parts_of};
use crate::message_log::SaidMessage;
use crate::session::MessageKind;
use crate::song_source::{LineSource, SectionSource, SongSource};
use crate::timeline::{EntryView, Timeline};

/// The sections of `timeline` whose lines' repeat signs differ, each once,
/// in the order they first play.
#[must_use]
pub fn sections_whose_repeat_signs_differ(timeline: &Timeline) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for entry in &timeline.entries {
        if matches!(entry.bars_as_composed, BarsAsComposed::LinesDiffer { .. })
            && !names.contains(&entry.section_name)
        {
            names.push(entry.section_name.clone());
        }
    }
    names
}

/// `section "A"`, or `sections "A", "B"`.
fn sections_words(names: &[String]) -> String {
    let quoted: Vec<String> = names
        .iter()
        .map(|name: &String| format!("\"{name}\""))
        .collect();
    let noun: &str = if names.len() == 1 {
        "section"
    } else {
        "sections"
    };
    format!("{noun} {}", quoted.join(", "))
}

/// "there", or "in each" when there are several.
fn where_to_press(names: &[String]) -> &'static str {
    if names.len() == 1 { "there" } else { "in each" }
}

/// What the program says when it opens a song with such sections, with
/// how each line of each plays its bars as hints. `None` when there are
/// none.
#[must_use]
pub fn opening_message(timeline: &Timeline) -> Option<SaidMessage> {
    let names: Vec<String> = sections_whose_repeat_signs_differ(timeline);
    if names.is_empty() {
        return None;
    }
    let mut message: SaidMessage = SaidMessage::new(
        MessageKind::Problem,
        format!(
            "The lines' repeat signs differ in {}. In F3, press Esc {} to replace them with the \
             bars written out.",
            sections_words(&names),
            where_to_press(&names)
        ),
    );
    for name in &names {
        let note: Option<SaidMessage> = timeline
            .entries
            .iter()
            .find(|entry: &&EntryView| entry.section_name == *name)
            .and_then(|entry: &EntryView| entry.bars_as_composed.repeat_signs_note());
        for hint in note.map(|note: SaidMessage| note.hints).unwrap_or_default() {
            message.hints.push(format!("\"{name}\": {hint}"));
        }
    }
    Some(message)
}

/// Why Play does nothing, when the song has such sections.
#[must_use]
pub fn play_refusal(timeline: &Timeline) -> Option<String> {
    let names: Vec<String> = sections_whose_repeat_signs_differ(timeline);
    if names.is_empty() {
        return None;
    }
    Some(format!(
        "Not played: the lines' repeat signs differ in {}. In F3, press Esc {} to replace them \
         with the bars written out.",
        sections_words(&names),
        where_to_press(&names)
    ))
}

/// The song text with every repeat sign in section `section_name`
/// replaced with the bars written out, and the tracks whose lines changed.
///
/// # Errors
///
/// When there is no such section, no line of it has repeat signs, or a
/// line's signs cannot be read.
pub fn write_out_section_repeat_signs(
    text: &str,
    source: &SongSource,
    section_name: &str,
) -> Result<(String, Vec<String>), String> {
    let section: &SectionSource = source
        .section(section_name)
        .ok_or_else(|| format!("there is no section \"{section_name}\""))?;
    let mut edits: Vec<TextEdit> = Vec::new();
    let mut changed_tracks: Vec<String> = Vec::new();
    for line in &section.lines {
        let line_edits: Vec<TextEdit> = written_out_parts(text, line)?;
        if !line_edits.is_empty() && !changed_tracks.contains(&line.track_name) {
            changed_tracks.push(line.track_name.clone());
        }
        edits.extend(line_edits);
    }
    if edits.is_empty() {
        return Err(format!(
            "no line of \"{section_name}\" has repeat signs to replace"
        ));
    }
    Ok((apply_edits(text, edits)?, changed_tracks))
}

/// An edit for each text line of `line` that has repeat signs: its bars
/// with the signs written out. Repeat signs go round bars written on one
/// text line, as the reader takes them.
fn written_out_parts(text: &str, line: &LineSource) -> Result<Vec<TextEdit>, String> {
    let mut edits: Vec<TextEdit> = Vec::new();
    for part in parts_of(text, line) {
        let PartInText {
            text_index,
            offset,
            bars,
        } = part;
        // Written out, a bar plays once: a cue sent on the first repeat only
        // is sent on the first pass and rests on the later ones, and keeps
        // no `"1st repeat only"`, which belongs inside repeat signs.
        let written: String = write_out_repeat_signs(&bars)
            .map(|written: String| without_first_repeat_only(&written))
            .map_err(|message: String| {
                format!(
                    "the line of \"{}\", text line {}: {message}",
                    line.track_name,
                    text_index + 1
                )
            })?;
        if written != bars {
            edits.push(TextEdit {
                text_index,
                range: offset..offset + bars.len(),
                text: written,
            });
        }
    }
    Ok(edits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_document::read_song;
    use crate::timeline::BarView;
    use vocabulary::song::Song;

    const SONG: &str =
        include_str!("../../../songs_canonical/differing_repeat_signs/differing_repeat_signs.song");

    fn timeline_of(text: &str) -> Timeline {
        let song: Song = read_song("differing_repeat_signs.song", text).unwrap();
        Timeline::build(&song, &SongSource::read(text), text)
    }

    fn bars_of<'a>(timeline: &'a Timeline, section_name: &str) -> &'a [BarView] {
        &timeline
            .entries
            .iter()
            .find(|entry: &&EntryView| entry.section_name == section_name)
            .unwrap()
            .bars
    }

    #[test]
    fn sections_whose_repeat_signs_differ_are_named() {
        let timeline: Timeline = timeline_of(SONG);
        assert_eq!(
            sections_whose_repeat_signs_differ(&timeline),
            vec![String::from("Differ")]
        );
        let opening: SaidMessage = opening_message(&timeline).unwrap();
        assert_eq!(
            opening.text,
            "The lines' repeat signs differ in section \"Differ\". In F3, press Esc there to \
             replace them with the bars written out."
        );
        assert!(
            opening.hints.contains(&String::from(
                "\"Differ\": \"Keys\" plays its 4 bars as 1 2 3 2 3 4"
            )),
            "{:?}",
            opening.hints
        );
        assert!(play_refusal(&timeline).unwrap().starts_with("Not played:"));
    }

    #[test]
    fn repeat_signs_are_replaced_with_the_bars_written_out() {
        let (written, tracks): (String, Vec<String>) =
            write_out_section_repeat_signs(SONG, &SongSource::read(SONG), "Differ").unwrap();
        assert_eq!(tracks, vec![String::from("Keys"), String::from("Bass")]);
        assert!(
            written.contains("line \"Keys\"  | I:w   | IV:w | V:w  | IV:w | V:w  | I:w  |"),
            "{written}"
        );
        assert!(
            written.contains("line \"Bass\"  | C2:w  | F2:w | G2:w | F2:w | G2:w | C2:w |"),
            "{written}"
        );
        // The section that agrees keeps its signs.
        assert!(
            written.contains("line \"Keys\"  |% I:w | V:w %|"),
            "{written}"
        );
        let before: Timeline = timeline_of(SONG);
        let after: Timeline = timeline_of(&written);
        // Nothing that plays changes, and the lines now agree.
        assert_eq!(bars_of(&before, "Differ"), bars_of(&after, "Differ"));
        assert_eq!(
            sections_whose_repeat_signs_differ(&after),
            Vec::<String>::new()
        );
        assert_eq!(play_refusal(&after), None);
    }

    #[test]
    fn a_cue_sent_on_the_first_repeat_only_survives_the_bars_written_out() {
        const WITH_CUE: &str = include_str!(
            "../../../songs_canonical/differing_repeat_signs/differing_repeat_signs_with_cue.song"
        );
        let (written, _): (String, Vec<String>) =
            write_out_section_repeat_signs(WITH_CUE, &SongSource::read(WITH_CUE), "Differ")
                .unwrap();
        // Sent on the first pass, a rest on the second, and no "1st repeat
        // only" left outside repeat signs.
        assert!(
            written.contains(
                "line \"Keys\"  cue_line 1  | r:w | \"start\":w | r:w | r:w | r:w | r:w |"
            ),
            "{written}"
        );
        assert!(read_song("written", &written).is_ok(), "{written}");
        // Nothing that plays changes.
        let before: Timeline = timeline_of(WITH_CUE);
        let after: Timeline = timeline_of(&written);
        assert_eq!(bars_of(&before, "Differ"), bars_of(&after, "Differ"));
    }
}
