//! The Section Editor's musical edits on the work copy of a line (rests to
//! notes, moves by intervals and chord tones), and writing a work copy back
//! into the song text. Writing changes only the elements that changed
//! (`line_edit`), then reads the song back and checks that the line holds
//! what was edited. Every voice track has its line in every section
//! (`voice_lines`), so there is always a line to edit.

use vocabulary::key::Key;
use vocabulary::numeral_standard::NumeralStandard;
use vocabulary::roman_chord::VoicedChord;
use vocabulary::song::{
    ElementContents, Line, Section, Song, Track, TrackKind, TrackNotes, VoiceKind,
};

use crate::apply::{ApplyTarget, played};
use crate::line_bars::BarHarmony;
use crate::line_edit::{
    LineInText, WorkElement, WorkLine, check_written, line_in_text, write_work_line,
};
use crate::line_text::{NoteSpelling, WrittenBar, WrittenElement, WrittenSound};
use crate::note_edits::{NoteRange, clear_broken_ties};
use crate::session_music::{
    FIRST_LAYER, SectionPlace, Step, Target, chord_place_of, lead_harmony, line_of, moved,
    spelling_for, stepped_through_chord_tones, target_for,
};
use crate::song_document::read_song;

/// The work copy of the target's line as read. Every voice track has its
/// line in every section the editor opens (`voice_lines`).
///
/// # Errors
///
/// When the section has no line for the track, which would be a bug.
pub fn work_line_of(target: &Target<'_>) -> Result<WorkLine, String> {
    line_of(target.section, target.track.name(), FIRST_LAYER)
        .map(|line: &Line| WorkLine::of_line(line, target.section.bar_meters()))
        .ok_or_else(|| {
            format!(
                "internal error: \"{}\" has no line in section \"{}\"",
                target.track.name(),
                target.section.name()
            )
        })
}

/// E on a note: the elements typed (one or more) in place of element
/// `index`. A shorter result leaves the bar's end to rests on the beat and a
/// longer one leaves the bar over full, held in the editor, as any note edit
/// does (`fit_bar`). Returns the typed elements, now in the line.
///
/// # Errors
///
/// When the typed text is not elements of this line, with the reader's
/// message.
pub fn put_typed_elements(
    target: &Target<'_>,
    work: &mut WorkLine,
    index: usize,
    typed: &str,
) -> Result<NoteRange, String> {
    let (bar_index, place) = work
        .locate(index)
        .ok_or_else(|| String::from("no note is selected"))?;
    let octave_shift_octaves: i8 = work.bars[bar_index][place].written.octave_shift_octaves;
    let typed_elements: Vec<WorkElement> = song_text::song_line::fragment_elements(
        target.track,
        FIRST_LAYER,
        typed,
        work.bar_meters[bar_index],
        (note_reading(target), target.song.cue_definitions()),
        octave_shift_octaves,
    )?
    .iter()
    .map(|line_element| WorkElement {
        written: crate::line_bars::written_element(line_element),
        origin: None,
    })
    .collect();
    let count: usize = typed_elements.len();
    work.bars[bar_index].splice(place..=place, typed_elements);
    let last_place: usize = place + count - 1;
    crate::note_edits::fit_bar(work, bar_index, Some(last_place))?;
    clear_broken_ties(work);
    Ok(NoteRange {
        first: work.index_of(bar_index, place),
        last: work.index_of(bar_index, last_place),
    })
}

/// How typed notes and chords are read on the target's line: by the key
/// the shown section plays in, moved from the key it is composed in, as the
/// song file reads its lines; a MIDI note track's, and a section with no
/// key's, as written.
fn note_reading(target: &Target<'_>) -> song_text::contents_text::NoteReading {
    use song_text::contents_text::NoteReading;
    match (target.track.kind(), target.section.key()) {
        (
            TrackKind::Voice {
                notes: TrackNotes::Pitched,
                clef,
                ..
            },
            Some(key),
        ) => {
            let own_key: Key = target.section.own_key().unwrap_or(key);
            NoteReading::Pitched {
                transposition: vocabulary::song::ChordPlace::new(*clef, own_key, key).transposition,
                numeral_standard: target.song.numeral_standard(),
            }
        }
        _ => NoteReading::MidiNotes,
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
    // A MIDI note track's notes are note numbers the receiver uses, not
    // music: the lead's chord means nothing there, so a rest always becomes
    // the note on the clef's middle line.
    let midi_notes: bool = matches!(
        target.track.kind(),
        TrackKind::Voice {
            notes: TrackNotes::MidiNote,
            ..
        }
    );
    let harmony: Vec<BarHarmony> = if midi_notes {
        Vec::new()
    } else {
        lead_harmony(target.song, target.section)
    };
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
            let lead_chord: Option<&ElementContents> = harmony
                .get(bar_index)
                .and_then(|bar: &BarHarmony| bar.at(offset_ticks));
            WrittenSound::Plays(match lead_chord {
                Some(contents) => played(
                    contents,
                    target_for(target)?,
                    target.song.numeral_standard(),
                    bar_index + 1,
                )
                .map_err(|error| error.to_string())?,
                None => no_chord_default(target, bar_index)?,
            })
        };
        let written: &mut WrittenElement = &mut work.bars[bar_index][place].written;
        written.sound = sound;
        if to_rest {
            // A rest carries no mark.
            written.marks = vocabulary::rhythm_pattern::ElementMarks::NONE;
        }
    }
    clear_broken_ties(work);
    Ok(to_rest)
}

/// What R gives where the lead has no chord (a new section, or the lead
/// itself before it has any): the section's tonic, the I chord on a chord
/// track and its root on a single-note track; on a MIDI note track, which
/// has no key, the note on the clef's middle line. The musician then moves
/// it with the interval keys.
fn no_chord_default(target: &Target<'_>, bar_index: usize) -> Result<ElementContents, String> {
    clef_default(target.song, target.section, target.track, bar_index)
}

/// The clef's default note on `track` in `section`: the section's tonic, the
/// I chord on a chord track and its root on a single-note track, placed by
/// the clef (Song Notation, section 4); on a MIDI note track, which has no
/// key, the note on the clef's middle line. A new bar on a sample source
/// line, which cannot hold rests, holds it (EFS-5.15), as R
/// gives it where the lead has no chord. `bar_index` (0 the first) names
/// the bar in a message.
///
/// # Errors
///
/// When the track is not a voice track, or a pitched single-note track's
/// section has no key to place the root by.
pub(crate) fn clef_default(
    song: &Song,
    section: &Section,
    track: &Track,
    bar_index: usize,
) -> Result<ElementContents, String> {
    let TrackKind::Voice {
        voice, notes, clef, ..
    } = track.kind()
    else {
        return Err(format!("track \"{}\" is not a voice track", track.name()));
    };
    if *notes == TrackNotes::MidiNote {
        return Ok(ElementContents::Notes(vec![clef.middle_of_staff()]));
    }
    let apply_target: ApplyTarget = match voice {
        VoiceKind::Poly => ApplyTarget::Chords,
        VoiceKind::Mono => ApplyTarget::Roots {
            place: chord_place_of(section, track).ok_or_else(|| {
                format!(
                    "\"{}\" has no pitched notes to place a root on",
                    track.name()
                )
            })?,
        },
    };
    let tonic_chord: ElementContents = ElementContents::Chord(VoicedChord::plain(
        song_text::contents_text::parse_chord("I")?,
    ));
    played(
        &tonic_chord,
        apply_target,
        song.numeral_standard(),
        bar_index + 1,
    )
    .map_err(|error| error.to_string())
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
    let standard: NumeralStandard = target.song.numeral_standard();
    let mut moved_count: usize = 0;
    for index in range.first..=range.last {
        let Some((bar_index, place)) = work.locate(index) else {
            continue;
        };
        let written: &mut WrittenElement = &mut work.bars[bar_index][place].written;
        if let WrittenSound::Plays(contents) = &written.sound {
            written.sound = WrittenSound::Plays(moved(contents, step, key, standard)?);
            moved_count += 1;
        }
    }
    if moved_count == 0 {
        return Err(String::from("nothing selected plays a note or chord"));
    }
    Ok(moved_count)
}

/// The selected notes and chords moved `steps` tones of the lead's chord in
/// effect where each starts; a chord moves every note it plays, so on the
/// lead's own chord one step is its next inversion. Returns how many moved.
///
/// # Errors
///
/// When the section has no key, the lead no chord at a note, or nothing
/// selected plays a note or chord.
pub fn move_to_chord_tones(
    target: &Target<'_>,
    work: &mut WorkLine,
    range: NoteRange,
    steps: i16,
) -> Result<usize, String> {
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
        let Some(new_contents) = stepped_through_chord_tones(
            target,
            contents,
            &harmony,
            bar_index,
            offset_ticks,
            steps,
        )?
        else {
            continue;
        };
        written.sound = WrittenSound::Plays(new_contents);
        moved_count += 1;
    }
    if moved_count == 0 {
        return Err(String::from(
            "nothing selected plays a note or chord to move through the lead's chord tones",
        ));
    }
    Ok(moved_count)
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
    let (new_text, expected): (String, Vec<WrittenBar>) = work_text(target, original, work)?;
    check_line_reads_as(target, &new_text, &expected)?;
    Ok(new_text)
}

/// The song text with the work copy of the target's line written back, and
/// the bars the line will then read as, not yet read back: for an edit that
/// changes another line too before the song reads (a sample source).
///
/// # Errors
///
/// When a bar does not fit, or a change cannot be written element by
/// element.
pub(crate) fn work_text(
    target: &Target<'_>,
    original: &WorkLine,
    work: &WorkLine,
) -> Result<(String, Vec<WrittenBar>), String> {
    let spelling: NoteSpelling = spelling_for(target.section, target.track);
    let in_text: LineInText = rhythm_line_in_text(target)?;
    write_work_line(target.text, &in_text, original, work, spelling)
}

/// Where the target's line (voice layer 1) is written in its text.
///
/// # Errors
///
/// When the line is not in the section or cannot be matched to its text.
pub(crate) fn rhythm_line_in_text(target: &Target<'_>) -> Result<LineInText, String> {
    let section: &Section = target.section;
    let track_name: &str = target.track.name();
    let line: &Line = line_of(section, track_name, FIRST_LAYER).ok_or_else(|| {
        format!(
            "internal error: \"{track_name}\" has no line in section \"{}\"",
            section.name()
        )
    })?;
    line_in_text(
        target.text,
        target.source,
        section.name(),
        track_name,
        line,
        section.bar_meters(),
    )?
    .ok_or_else(|| format!("could not find the line of \"{track_name}\" in the text"))
}

/// Reads `new_text` and checks the target's line there holds `expected`.
fn check_line_reads_as(
    target: &Target<'_>,
    new_text: &str,
    expected: &[WrittenBar],
) -> Result<(), String> {
    let place: SectionPlace = SectionPlace::of(target.song, target.section)
        .ok_or_else(|| String::from("internal error: the section is not in the song"))?;
    let song: Song = read_song("edit", new_text).map_err(|messages: Vec<String>| {
        eprintln!(
            "The edit was not kept; the song would read: {}",
            messages.join("; ")
        );
        format!("the song would not accept it: {}", messages.join(" "))
    })?;
    let section: &Section = place
        .in_song(&song)
        .ok_or_else(|| String::from("internal error: the section is gone after the edit"))?;
    let line: &Line = line_of(section, target.track.name(), FIRST_LAYER)
        .ok_or_else(|| String::from("internal error: the line is gone after the edit"))?;
    check_written(line, section.bar_meters(), expected).inspect_err(|why: &String| {
        eprintln!("The edit was not kept: {why}");
    })
}
