//! The Section Editor's musical edits on the work copy of a line (rests to
//! notes, moves by intervals and chord tones), and writing a work copy back
//! into the song text. Writing changes only the elements that changed
//! (`line_edit`), then reads the song back and checks that the line holds
//! what was edited; a line not yet written is written whole.

use vocabulary::key::Key;
use vocabulary::numeral_standard::NumeralStandard;
use vocabulary::pitch::{NoteName, Pitch};
use vocabulary::song::{ElementContents, Line, Section, Song};

use crate::apply::played;
use crate::line_bars::BarHarmony;
use crate::line_edit::{
    WorkElement, WorkLine, check_written, line_in_text, line_source, write_work_line,
};
use crate::line_text::{NoteSpelling, WrittenBar, WrittenElement, WrittenSound};
use crate::note_edits::{NoteRange, clear_broken_ties};
use crate::pitch_moves::chord_tone_step;
use crate::session_music::{
    FIRST_LAYER, LineBars, Step, Target, chord_tones_at, lead_harmony, line_of, moved,
    plays_pitches, spelling_for, target_for, write_line, written_tonic,
};
use crate::song_document::read_song;
use crate::song_source::SongSource;

/// The work copy of the target's line: the line as read, or for a track
/// with no line in the section, rests.
///
/// # Errors
///
/// When a bar of rests cannot be made.
pub fn work_line_of(target: &Target<'_>) -> Result<WorkLine, String> {
    match line_of(target.section, target.track.name(), FIRST_LAYER) {
        Some(line) => Ok(WorkLine::of_line(line, target.section.bar_meters())),
        None => WorkLine::of_rests(target.section),
    }
}

/// Ticks from the start of its bar to element `index`.
fn offset_in_bar(work: &WorkLine, index: usize) -> Option<(usize, u64)> {
    let (bar_index, place) = work.locate(index)?;
    let offset_ticks: u64 = work.bars[bar_index][..place]
        .iter()
        .map(|element: &WorkElement| element.written.length_ticks)
        .sum();
    Some((bar_index, offset_ticks))
}

/// Each selected rest becomes a note of its length (what the lead's
/// harmony gives there: its chord on a poly voice, the chord's root on a
/// mono voice; on a sampled line what the source holds), and each note a
/// rest. The first selected element decides which way all go. Returns
/// whether they are now rests.
///
/// # Errors
///
/// When the lead has no chord where a rest becomes a note.
pub fn toggle_rests(
    target: &Target<'_>,
    work: &mut WorkLine,
    range: NoteRange,
) -> Result<bool, String> {
    let to_rest: bool = work
        .element(range.first)
        .ok_or_else(|| String::from("no note is selected"))?
        .written
        .sound
        != WrittenSound::Rest;
    let sampled: bool = crate::session_music::is_sampled(target.section, target.track.name());
    let harmony: Vec<BarHarmony> = lead_harmony(target.song, target.section);
    for index in range.first..=range.last {
        let Some((bar_index, offset_ticks)) = offset_in_bar(work, index) else {
            continue;
        };
        let Some((_, place)) = work.locate(index) else {
            continue;
        };
        let is_rest: bool = work.bars[bar_index][place].written.sound == WrittenSound::Rest;
        let sound: WrittenSound = if to_rest {
            WrittenSound::Rest
        } else if !is_rest {
            continue;
        } else if sampled {
            WrittenSound::FromSource
        } else {
            let contents: &ElementContents = harmony
                .get(bar_index)
                .and_then(|bar: &BarHarmony| bar.at(offset_ticks))
                .ok_or_else(|| {
                    format!(
                        "the lead has no chord in bar {}, so there is no note to give",
                        bar_index + 1
                    )
                })?;
            WrittenSound::Plays(
                played(
                    contents,
                    target_for(target, FIRST_LAYER)?,
                    target.section.key(),
                    target.song.numeral_standard(),
                    bar_index + 1,
                )
                .map_err(|error| error.to_string())?,
            )
        };
        let written: &mut WrittenElement = &mut work.bars[bar_index][place].written;
        written.sound = sound;
        if to_rest {
            // A rest carries no level, staccato or legato mark.
            written.marks = vocabulary::rhythm_pattern::ElementMarks::new(
                vocabulary::rhythm_pattern::AccentLevel::Normal,
                false,
                false,
                written.marks.fermata(),
            );
        }
    }
    clear_broken_ties(work);
    Ok(to_rest)
}

/// The selected notes moved by `step`. Returns how many moved.
///
/// # Errors
///
/// When the section has no key, or nothing selected plays notes.
pub fn move_notes(
    target: &Target<'_>,
    work: &mut WorkLine,
    range: NoteRange,
    step: Step,
) -> Result<usize, String> {
    let key: Key = target.section.key().ok_or_else(|| {
        format!(
            "section \"{}\" has no key, so a scale step means nothing",
            target.section.name()
        )
    })?;
    let standard: Option<NumeralStandard> = target.song.numeral_standard();
    let mut moved_count: usize = 0;
    for index in range.first..=range.last {
        let Some((bar_index, place)) = work.locate(index) else {
            continue;
        };
        let written: &mut WrittenElement = &mut work.bars[bar_index][place].written;
        if let WrittenSound::Plays(contents) = &written.sound {
            let (new_contents, shift): (ElementContents, i8) = moved(contents, step, key, standard);
            written.sound = WrittenSound::Plays(new_contents);
            written.octave_shift_octaves = written.octave_shift_octaves.saturating_add(shift);
            moved_count += 1;
        }
    }
    if moved_count == 0 {
        return Err(String::from("nothing selected plays a note or chord"));
    }
    Ok(moved_count)
}

/// The selected notes moved `steps` tones of the lead's chord in effect
/// where each starts. Returns how many moved.
///
/// # Errors
///
/// When the section has no key, the lead no chord at a note, or nothing
/// selected is a written note.
pub fn move_to_chord_tones(
    target: &Target<'_>,
    work: &mut WorkLine,
    range: NoteRange,
    steps: i16,
) -> Result<usize, String> {
    let key: Key = target.section.key().ok_or_else(|| {
        format!(
            "section \"{}\" has no key, so its chords have no notes",
            target.section.name()
        )
    })?;
    let standard: Option<NumeralStandard> = target.song.numeral_standard();
    let harmony: Vec<BarHarmony> = lead_harmony(target.song, target.section);
    let mut moved_count: usize = 0;
    for index in range.first..=range.last {
        let Some((bar_index, offset_ticks)) = offset_in_bar(work, index) else {
            continue;
        };
        let Some((_, place)) = work.locate(index) else {
            continue;
        };
        let written: &mut WrittenElement = &mut work.bars[bar_index][place].written;
        let WrittenSound::Plays(contents) = &written.sound else {
            continue;
        };
        let notes: &Vec<Pitch> = match contents {
            ElementContents::Notes(notes) | ElementContents::ChordWithNotes { notes, .. } => notes,
            _ => continue,
        };
        let tones: Vec<NoteName> =
            chord_tones_at(&harmony, bar_index, offset_ticks, key, standard)?;
        let stepped: Vec<Pitch> = notes
            .iter()
            .map(|note: &Pitch| {
                chord_tone_step(*note, &tones, steps)
                    .ok_or_else(|| format!("no chord tone to move to in bar {}", bar_index + 1))
            })
            .collect::<Result<Vec<Pitch>, String>>()?;
        written.sound = WrittenSound::Plays(match contents {
            ElementContents::ChordWithNotes { chord, .. } => ElementContents::ChordWithNotes {
                chord: *chord,
                notes: stepped,
            },
            _ => ElementContents::Notes(stepped),
        });
        moved_count += 1;
    }
    if moved_count == 0 {
        return Err(String::from(
            "nothing selected is a written note. Chord tones move notes, not chords",
        ));
    }
    Ok(moved_count)
}

/// The index of `section` among the song's played sections.
fn played_index(song: &Song, section: &Section) -> Option<usize> {
    song.sections()
        .iter()
        .position(|candidate: &Section| std::ptr::eq(candidate, section))
}

/// `text` with `  tonic_octave n` written after the track's name on the
/// first text line of its line, which a pitched line needs once it plays
/// notes.
fn with_tonic_octave(
    text: &str,
    source: &SongSource,
    section_name: &str,
    track_name: &str,
    octave: i8,
) -> Result<String, String> {
    let written = line_source(source, section_name, track_name)
        .ok_or_else(|| format!("could not find the line of \"{track_name}\" in the text"))?;
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let header: &mut String = lines
        .get_mut(written.first_index)
        .ok_or_else(|| String::from("internal error: the line's text line is not there"))?;
    let name: String = format!("\"{track_name}\"");
    let at: usize = header
        .find(&name)
        .map(|start: usize| start + name.len())
        .ok_or_else(|| format!("could not find \"{track_name}\" on its line"))?;
    header.insert_str(at, &format!("  tonic_octave {octave}"));
    Ok(lines.join("\n"))
}

/// The song text with the work copy of the target's line written back.
///
/// # Errors
///
/// When a bar does not fit, a change cannot be written element by element,
/// or the text would not read back as edited.
pub fn write_work(
    target: &Target<'_>,
    original: &WorkLine,
    work: &WorkLine,
) -> Result<String, String> {
    let section: &Section = target.section;
    let track_name: &str = target.track.name();
    let has_pitches: bool = plays_pitches(work.bars.iter().flatten().filter_map(
        |element: &WorkElement| match &element.written.sound {
            WrittenSound::Plays(contents) => Some(contents),
            WrittenSound::Rest | WrittenSound::FromSource => None,
        },
    ));
    let written: Option<(i8, Pitch)> = written_tonic(section, track_name, FIRST_LAYER);
    let (spelling, tonic_octave): (NoteSpelling, Option<i8>) = spelling_for(
        target.track,
        section.key(),
        section.own_key(),
        written,
        has_pitches,
    )?;
    let Some(line) = line_of(section, track_name, FIRST_LAYER) else {
        // No line yet: written whole.
        return write_line(
            target,
            target.text,
            target.source,
            false,
            LineBars::Rhythm(work.written_bars()),
        );
    };
    // A line written with its own tonic keeps it; one that gets its first
    // notes now gets one.
    let line_has_tonic: bool = line.tonic_octave().is_some();
    let (text, source): (String, SongSource) = match tonic_octave {
        Some(octave) if !line_has_tonic => {
            let text: String = with_tonic_octave(
                target.text,
                target.source,
                section.name(),
                track_name,
                octave,
            )?;
            let source: SongSource = SongSource::read(&text);
            (text, source)
        }
        _ => (target.text.to_string(), target.source.clone()),
    };
    let in_text = line_in_text(
        &text,
        &source,
        section.name(),
        track_name,
        line,
        section.bar_meters(),
    )?
    .ok_or_else(|| format!("could not find the line of \"{track_name}\" in the text"))?;
    let (new_text, expected): (String, Vec<WrittenBar>) =
        write_work_line(&text, &in_text, original, work, spelling)?;
    check_line_reads_as(target, &new_text, &expected)?;
    Ok(new_text)
}

/// Reads `new_text` and checks the target's line there holds `expected`.
fn check_line_reads_as(
    target: &Target<'_>,
    new_text: &str,
    expected: &[WrittenBar],
) -> Result<(), String> {
    let index: usize = played_index(target.song, target.section)
        .ok_or_else(|| String::from("internal error: the section is not in the song"))?;
    let song: Song = read_song("edit", new_text).map_err(|messages: Vec<String>| {
        eprintln!(
            "The edit was not kept; the song would read: {}",
            messages.join("; ")
        );
        format!("the song would not accept it: {}", messages.join(" "))
    })?;
    let section: &Section = song
        .sections()
        .get(index)
        .ok_or_else(|| String::from("internal error: the section is gone after the edit"))?;
    let line: &Line = line_of(section, target.track.name(), FIRST_LAYER)
        .ok_or_else(|| String::from("internal error: the line is gone after the edit"))?;
    check_written(line, section.bar_meters(), expected).inspect_err(|why: &String| {
        eprintln!("The edit was not kept: {why}");
    })
}
