//! Adding and removing a section's cue lines, each a line of a voice track
//! (`Cue_Spec.md`, sections 2 and 6). Each edit takes
//! the song text and gives the new text, changing only the text lines it is
//! about; the document reads the result back before it accepts it.

use song_text::line_places::{BarPlace, LinePlaces, bar_layout};
use vocabulary::song::{Song, Track};

use crate::dynamics_edit::rest_line_like_voice;
use crate::edits::TextLines;
use crate::line_edit::{PartInText, TextEdit, apply_edits, bars_texts, parts_of};
use crate::session_music::Target;
use crate::song_source::{LineSource, SectionSource, SongSource};

/// One of a voice track's cue lines in a section (`Cue_Spec.md`, section
/// 2), named by its track and its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueLine {
    pub track_name: String,
    /// Counted from 1, as `cue_line n` writes it.
    pub number: u8,
}

impl CueLine {
    /// How the menu and the messages name it: `"VolcaFM" cue line 2`.
    #[must_use]
    pub fn label(&self) -> String {
        format!("\"{}\" cue line {}", self.track_name, self.number)
    }

    /// The words that open its line in the song: `line "VolcaFM"  cue_line 2`.
    #[must_use]
    pub fn head(&self) -> String {
        format!("line \"{}\"  cue_line {}", self.track_name, self.number)
    }

    fn is_written_as(&self, written: &LineSource) -> bool {
        written.track_name == self.track_name && written.cue_line == Some(self.number)
    }
}

/// The cue lines the section has: by the order of the song's tracks, and
/// within a track by number.
#[must_use]
pub fn cue_lines(song: &Song, source: &SongSource, section_name: &str) -> Vec<CueLine> {
    let Some(section) = source.section(section_name) else {
        return Vec::new();
    };
    song.tracks()
        .iter()
        .flat_map(|track: &Track| track_cue_lines(section, track.name()))
        .collect()
}

/// The cue lines of `track_name` in `section`, by number.
fn track_cue_lines(section: &SectionSource, track_name: &str) -> Vec<CueLine> {
    let mut lines: Vec<CueLine> = section
        .lines
        .iter()
        .filter(|written: &&LineSource| written.track_name == track_name)
        .filter_map(|written: &LineSource| {
            written.cue_line.map(|number: u8| CueLine {
                track_name: track_name.to_string(),
                number,
            })
        })
        .collect();
    lines.sort_by_key(|line: &CueLine| line.number);
    lines
}

/// The cue line Ins adds for `track_name` in the section (`Cue_Spec.md`,
/// section 6): the number after its last cue line, or 1.
///
/// # Errors
///
/// When the section is not in the text, or the track already has cue line
/// 255.
pub fn next_cue_line(
    source: &SongSource,
    section_name: &str,
    track_name: &str,
) -> Result<CueLine, String> {
    let section: &SectionSource = source
        .section(section_name)
        .ok_or_else(|| format!("the song has no section \"{section_name}\""))?;
    let number: u8 = match track_cue_lines(section, track_name).last() {
        Some(last) => last
            .number
            .checked_add(1)
            .ok_or_else(|| format!("\"{track_name}\" has as many cue lines as it can take"))?,
        None => 1,
    };
    Ok(CueLine {
        track_name: track_name.to_string(),
        number,
    })
}

/// The text with `line` added to the target's section (`Cue_Spec.md`,
/// section 6): the bars and repeat signs of the target track's line, a rest
/// in every bar, under the track's other lines.
///
/// # Errors
///
/// When the section or a line to copy the bars from is not in the text.
pub fn add_cue_line(target: &Target<'_>, line: &CueLine) -> Result<String, String> {
    rest_line_like_voice(target, &line.head(), Some(&line.track_name))
}

/// The cue line above (`up`) or below `line` among its track's cue lines in
/// the section: the one Alt+↑ or Alt+↓ swaps it with (EFS-5.14).
///
/// # Errors
///
/// When the section is not in the text, or `line` is already the first or
/// last of its track's cue lines there.
pub fn neighbour_cue_line(
    source: &SongSource,
    section_name: &str,
    line: &CueLine,
    up: bool,
) -> Result<CueLine, String> {
    let section: &SectionSource = source
        .section(section_name)
        .ok_or_else(|| format!("the song has no section \"{section_name}\""))?;
    let lines: Vec<CueLine> = track_cue_lines(section, &line.track_name);
    let at: usize = lines
        .iter()
        .position(|other: &CueLine| other == line)
        .ok_or_else(|| format!("\"{section_name}\" has no {}", line.label()))?;
    let other: Option<&CueLine> = if up {
        at.checked_sub(1)
            .and_then(|before: usize| lines.get(before))
    } else {
        lines.get(at + 1)
    };
    other.cloned().ok_or_else(|| {
        format!(
            "{} is already the {} of its track's cue lines",
            line.label(),
            if up { "first" } else { "last" }
        )
    })
}

/// The text with the numbers of cue lines `first` and `second` of one
/// track in section `section_name` swapped: each line's `cue_line n` takes
/// the other's number, so the order of the cues sent at one instant
/// changes (EFS-5.14). The bars stay where they are written.
///
/// # Errors
///
/// When either line is not in the text, or its first text line holds no
/// `cue_line` after the track's name.
pub fn swap_cue_line_numbers(
    text: &str,
    source: &SongSource,
    section_name: &str,
    (first, second): (&CueLine, &CueLine),
) -> Result<String, String> {
    let first_written: &LineSource = written_line(source, section_name, first)?;
    let second_written: &LineSource = written_line(source, section_name, second)?;
    let mut lines: TextLines = TextLines::of(text);
    for (written, number) in [
        (first_written, second.number),
        (second_written, first.number),
    ] {
        let line: &mut String = lines
            .lines
            .get_mut(written.first_index)
            .ok_or_else(|| String::from("a cue line is past the end of the song"))?;
        *line = with_cue_line_number(line, number)?;
    }
    Ok(lines.joined())
}

/// A `line "Keys"  cue_line …` text line with its cue line written
/// `cue_line number`; the words before and the bars after stay as written.
fn with_cue_line_number(line: &str, number: u8) -> Result<String, String> {
    let not_a_cue_line = || format!("\"{}\" is not a cue line", line.trim());
    // The track's name is in quotes; `cue_line` follows it, before the bars.
    let name_end: usize = line
        .match_indices('"')
        .nth(1)
        .map(|(at, _)| at + 1)
        .ok_or_else(not_a_cue_line)?;
    let bars_at: usize = line[name_end..]
        .find('|')
        .map_or(line.len(), |at: usize| name_end + at);
    let keyword_at: usize = line[name_end..bars_at]
        .find("cue_line")
        .map(|at: usize| name_end + at)
        .ok_or_else(not_a_cue_line)?;
    let after_keyword: usize = keyword_at + "cue_line".len();
    // A number written after the keyword is replaced; a bare `cue_line`
    // takes one.
    let rest: &str = &line[after_keyword..bars_at];
    let number_end: usize = match rest.split_whitespace().next() {
        Some(word) if word.parse::<u8>().is_ok() => {
            after_keyword + (rest.len() - rest.trim_start().len()) + word.len()
        }
        _ => after_keyword,
    };
    Ok(format!(
        "{}cue_line {number}{}",
        &line[..keyword_at],
        &line[number_end..]
    ))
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
        .find(|written: &&LineSource| line.is_written_as(written))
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
/// line `line` written as `bar_text` (`"start":q r:h.`, `"LPF" 64:q r:h.`).
/// The document reads the result back before it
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
