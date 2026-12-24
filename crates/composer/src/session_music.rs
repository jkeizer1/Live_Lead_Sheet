//! The musical operations of the editor, each giving the song's new text:
//! apply a progression or a rhythm to bars of a track, move chords and
//! notes by intervals, transpose a section with its written notes, give a
//! bass line the roots of the lead's chords, and start a new section from a
//! progression. The session reads the text back before it keeps it.

use player::voicing::{placed_chord, sounding_chord};
use vocabulary::bar_meters::BarMeters;
use vocabulary::key::{Key, Mode};
use vocabulary::modifier::ModifierError;
use vocabulary::numeral_standard::NumeralStandard;
use vocabulary::pitch::{NoteName, Pitch};
use vocabulary::progression::Progression;
use vocabulary::rhythm_pattern::{ElementKind, ElementMarks};
use vocabulary::roman_chord::{RomanChord, VoicedChord};
use vocabulary::song::{
    ChordPlace, Clef, ElementContents, Line, LineRole, Section, Song, Track, TrackKind, TrackNotes,
    VoiceKind, VoiceLayerNumber,
};
use vocabulary::time_signature::TimeSignature;
use vocabulary::transposition::Transposition;

use crate::apply::{Applied, ApplyTarget, RhythmBars, RhythmSlot, apply, played};
use crate::chord_moves::{chromatic_chord_step, diatonic_chord_step};
use crate::edits::{
    LineChoice, add_section, line_indent, remove_line, replace_line, with_numeral_standard,
};
use crate::line_bars::{
    BarHarmony, PlacedContents, harmony_of_line, harmony_of_progression, written_bars_of_line,
};
use crate::line_edit::{LineInText, WorkElement, WorkLine, repeat_signs_of, written_once};
use crate::line_text::{
    NoteSpelling, WrittenBar, WrittenElement, WrittenSound, contents_text, line_text, source_text,
};
use crate::pitch_moves::{chord_tone_step, chromatic_step, diatonic_step, octave_step};
use crate::song_source::SongSource;
use crate::timeline::harmony_line;
use crate::work_music::{rhythm_line_in_text, work_line_of, work_text, write_work};

/// A move by an interval, as the composer thinks of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Steps of the key's scale: a note to the next scale note, a chord to
    /// the next degree's chord.
    Diatonic(i16),
    /// Semitones.
    Chromatic(i16),
    /// Octaves: notes move; a chord is written an octave up or down.
    Octave(i8),
}

impl Step {
    /// The move in words, for the message line.
    #[must_use]
    pub fn describe(self) -> String {
        let (count, unit_one, unit_many): (i16, &str, &str) = match self {
            Step::Diatonic(steps) => (steps, "scale step", "scale steps"),
            Step::Chromatic(semitones) => (semitones, "semitone", "semitones"),
            Step::Octave(octaves) => (i16::from(octaves), "octave", "octaves"),
        };
        let direction: &str = if count >= 0 { "up" } else { "down" };
        let unit: &str = if count.unsigned_abs() == 1 {
            unit_one
        } else {
            unit_many
        };
        format!("{direction} {} {unit}", count.unsigned_abs())
    }
}

/// Where in the song an operation works: a section (by its definition's
/// name), bars of it, and a track.
#[derive(Debug, Clone, Copy)]
pub struct Target<'a> {
    pub song: &'a Song,
    pub text: &'a str,
    pub source: &'a SongSource,
    /// The section as the selected entry plays it (its key is the entry's).
    pub section: &'a Section,
    pub first_bar: usize,
    /// Bars from `first_bar`, at least 1.
    pub bar_count: usize,
    pub track: &'a Track,
    /// Which of the track's lines the note and bar edits change: its first
    /// voice layer, or one of its cue lines (`Cue_Spec.md`, section 6).
    pub role: LineRole,
}

impl Target<'_> {
    /// Whether the edits change one of the track's cue lines.
    #[must_use]
    pub fn on_cue_line(&self) -> bool {
        matches!(self.role, LineRole::CueLine(_))
    }

    /// An edit is written into the section as composed, so where the shown
    /// section is an entry's, the edit is taken back through the entry's
    /// modifiers. It is refused where a modifier cannot take it back exactly
    /// (a key of the other mode: two notes can come from one composed note,
    /// Song Notation, Q42); the section as composed is edited instead.
    ///
    /// # Errors
    ///
    /// When a modifier of the shown entry cannot take an edit back, with a
    /// message saying where to edit the section.
    pub(crate) fn writable(&self) -> Result<(), String> {
        self.section
            .modifiers()
            .check_edit_written_back()
            .map_err(|why: ModifierError| {
                format!(
                    "{why}. Edit \"{}\" as composed: click Section Key above the staff, or select \
                     it in F1's sections list",
                    self.section.name()
                )
            })
    }
}

/// Where a section stands in a song: among the sections that play, by its
/// place in play order, or among the sections as composed. An edit is
/// checked by reading the song again and finding the same section there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SectionPlace {
    Played(usize),
    Composed(usize),
}

impl SectionPlace {
    /// Where `section`, one of `song`'s own, stands in it.
    pub(crate) fn of(song: &Song, section: &Section) -> Option<SectionPlace> {
        let same = |candidate: &Section| std::ptr::eq(candidate, section);
        song.sections()
            .iter()
            .position(same)
            .map(SectionPlace::Played)
            .or_else(|| {
                song.composed_sections()
                    .iter()
                    .position(same)
                    .map(SectionPlace::Composed)
            })
    }

    /// The section at this place in `song`.
    pub(crate) fn in_song(self, song: &Song) -> Option<&Section> {
        match self {
            SectionPlace::Played(index) => song.sections().get(index),
            SectionPlace::Composed(index) => song.composed_sections().get(index),
        }
    }
}

pub(crate) fn line_of<'a>(
    section: &'a Section,
    track_name: &str,
    role: LineRole,
) -> Option<&'a Line> {
    section
        .lines()
        .iter()
        .find(|line: &&Line| line.track_name() == track_name && line.role() == role)
}

pub(crate) const FIRST_LAYER: LineRole = LineRole::VoiceLayer(VoiceLayerNumber::FIRST);
pub(crate) const FIRST_SOURCE: LineRole = LineRole::SampleSource(VoiceLayerNumber::FIRST);

pub(crate) fn voice_of(track: &Track) -> Option<(VoiceKind, Clef)> {
    match track.kind() {
        TrackKind::Voice { voice, clef, .. } => Some((*voice, *clef)),
        TrackKind::ClockAndTransport => None,
    }
}

/// Where `track`'s lines in `section` place chord numerals, and how the
/// selected entry transposes their notes (Song Notation, section 4): its
/// clef, the key the section is composed in, and the move to the key the
/// entry plays it in. `None` for a track whose notes are not pitched.
pub(crate) fn chord_place_of(section: &Section, track: &Track) -> Option<ChordPlace> {
    let TrackKind::Voice {
        notes: TrackNotes::Pitched,
        clef,
        ..
    } = track.kind()
    else {
        return None;
    };
    let played: Key = section.key()?;
    // The count-in has no key of its own and plays the song's.
    let own: Key = section.own_key().unwrap_or(played);
    Some(ChordPlace {
        clef: *clef,
        own_key: own,
        transposition: Transposition::between(own, played),
    })
}

/// Where a chord written on `track` in `section` is placed: on a pitched
/// track as `chord_place_of` gives it; on a MIDI note track by its clef in
/// the key the section plays in, with no transposition, since a MIDI note
/// track is placed as a pitched one and only never moves with a key.
/// `None` for a track that is not a voice track, or a section with no key.
pub(crate) fn placing_of(section: &Section, track: &Track) -> Option<ChordPlace> {
    chord_place_of(section, track).or_else(|| {
        let TrackKind::Voice {
            notes: TrackNotes::MidiNote,
            clef,
            ..
        } = track.kind()
        else {
            return None;
        };
        let played: Key = section.key()?;
        Some(ChordPlace {
            clef: *clef,
            own_key: played,
            transposition: Transposition::none(played),
        })
    })
}

/// Where `target`'s track places a chord or a root in the section.
///
/// # Errors
///
/// When the track is not a voice track, or the section has no key.
pub(crate) fn line_place(target: &Target<'_>) -> Result<ChordPlace, String> {
    placing_of(target.section, target.track).ok_or_else(|| {
        format!(
            "section \"{}\" has no key to place a chord or a root on \"{}\" by",
            target.section.name(),
            target.track.name()
        )
    })
}

pub(crate) fn lead_track(song: &Song) -> Option<&Track> {
    song.tracks()
        .iter()
        .find(|track: &&Track| matches!(track.kind(), TrackKind::Voice { lead: true, .. }))
}

/// The track's line of voice layer 1 as written bars. Every voice track has
/// that line in every section the editor opens (`voice_lines`).
///
/// # Errors
///
/// When the section has no such line, which would be a bug.
fn rhythm_bars(section: &Section, track_name: &str) -> Result<Vec<WrittenBar>, String> {
    line_of(section, track_name, FIRST_LAYER)
        .map(|line: &Line| written_bars_of_line(line, section.bar_meters()))
        .ok_or_else(|| {
            format!(
                "internal error: \"{track_name}\" has no line in section \"{}\"",
                section.name()
            )
        })
}

/// The track's line of voice layer 1 when it holds a note, a chord or a
/// rhythm element; `None` when it holds only rests. A line of only rests is
/// a track not yet composed in the section: it takes the lead's harmony
/// where a composed line keeps its own.
pub(crate) fn composed_line<'a>(section: &'a Section, track_name: &str) -> Option<&'a Line> {
    line_of(section, track_name, FIRST_LAYER).filter(|line: &&Line| {
        line.elements()
            .iter()
            .any(|element| element.element().kind() == ElementKind::Sounding)
    })
}

/// The source's chords bar by bar, when the track has a sample source.
fn source_bars(section: &Section, track_name: &str) -> Option<Vec<Vec<ElementContents>>> {
    let line: &Line = line_of(section, track_name, FIRST_SOURCE)?;
    let bars: Vec<WrittenBar> = written_bars_of_line(line, section.bar_meters());
    Some(
        bars.into_iter()
            .map(|bar: WrittenBar| {
                bar.elements
                    .into_iter()
                    .filter_map(|element: WrittenElement| match element.sound {
                        WrittenSound::Plays(contents) => Some(contents),
                        WrittenSound::Rest | WrittenSound::FromSource => None,
                    })
                    .collect()
            })
            .collect(),
    )
}

/// How `track`'s lines in `section` write their notes back: a pitched
/// line's in the key the section is composed in, undoing the selected
/// entry's transposition; a MIDI note track's as they are.
pub(crate) fn spelling_for(section: &Section, track: &Track) -> NoteSpelling {
    chord_place_of(section, track).map_or(NoteSpelling::NoteNames, |place: ChordPlace| {
        NoteSpelling::Transposed {
            transposition: place.transposition,
        }
    })
}

/// A sample source's chords and notes as words, bar by bar.
fn source_words(
    bars: &[Vec<ElementContents>],
    spelling: NoteSpelling,
) -> Result<Vec<Vec<String>>, String> {
    bars.iter()
        .map(|bar: &Vec<ElementContents>| {
            bar.iter()
                .map(|contents: &ElementContents| {
                    contents_text(contents, spelling).map_err(|error| error.to_string())
                })
                .collect()
        })
        .collect()
}

/// Writes `bars`, the target's sample source as played, into `text`, with
/// the repeat signs of the target's line in `target.text`: a section's
/// lines place their repeat signs alike. Each written bar is taken from a
/// time through that changed.
///
/// # Errors
///
/// When two times through a repeated bar would differ, or the line's text
/// cannot be read.
fn write_source_line(
    target: &Target<'_>,
    text: &str,
    source: &SongSource,
    bars: &[Vec<ElementContents>],
) -> Result<String, String> {
    let spelling: NoteSpelling = spelling_for(target.section, target.track);
    let choice: LineChoice = LineChoice {
        track_name: target.track.name(),
        layer: 1,
        sample_source: true,
    };
    let layout: LineInText = rhythm_line_in_text(target)?;
    // A new source has no bars before; each bar is then taken from its first
    // time through, and every time through is checked to agree.
    let before: Vec<Vec<ElementContents>> = source_bars(target.section, target.track.name())
        .unwrap_or_else(|| vec![Vec::new(); bars.len()]);
    let written: Vec<Vec<ElementContents>> = written_once(
        &before,
        bars,
        &layout.places.played_bars,
        layout.places.bars.len(),
    )?;
    let indent: String = line_indent(text, source, target.section.name());
    let lines: Vec<String> = source_text(
        &indent,
        &choice.header(),
        &source_words(&written, spelling)?,
        &repeat_signs_of(&layout),
    )?;
    replace_line(text, source, target.section.name(), choice, lines)
}

/// The work copy of the target's line as read, and the copy playing
/// `bars` (the line as played). Where a bar keeps its rhythm each element
/// stays itself, with its octave annotation, so writing it back changes
/// only what changed and leaves repeat signs, tempo marks and the other
/// bars as written.
///
/// # Errors
///
/// When the line is not there, or `bars` is not one for each bar.
fn line_playing(
    target: &Target<'_>,
    bars: Vec<WrittenBar>,
) -> Result<(WorkLine, WorkLine), String> {
    let original: WorkLine = work_line_of(target)?;
    if bars.len() != original.bars.len() {
        return Err(format!(
            "internal error: {} bars for the {} bars of \"{}\"",
            bars.len(),
            original.bars.len(),
            target.track.name()
        ));
    }
    let mut work: WorkLine = original.clone();
    for (old_bar, new_bar) in work.bars.iter_mut().zip(bars) {
        *old_bar = bar_in_place(old_bar, new_bar);
    }
    Ok((original, work))
}

/// Writes `bars`, the target's line as played, back into the target's text,
/// and reads it back.
///
/// # Errors
///
/// When a change cannot be written in place, or the song would not read
/// it as given.
fn write_rhythm_line(target: &Target<'_>, bars: Vec<WrittenBar>) -> Result<String, String> {
    let (original, work): (WorkLine, WorkLine) = line_playing(target, bars)?;
    write_work(target, &original, &work)
}

/// As `write_rhythm_line`, not read back: the song reads only once the
/// sample source is written or removed too.
fn rhythm_line_text(target: &Target<'_>, bars: Vec<WrittenBar>) -> Result<String, String> {
    let (original, work): (WorkLine, WorkLine) = line_playing(target, bars)?;
    work_text(target, &original, &work).map(|(text, _): (String, Vec<WrittenBar>)| text)
}

/// A bar of the work copy playing `new_bar`. Where the bar keeps its rhythm
/// each element stays itself, with its octave annotation, and only what it
/// plays, its marks and tie take the new bar's; a new rhythm is written
/// anew, in the octave in force at the bar's start.
fn bar_in_place(old_bar: &[WorkElement], new_bar: WrittenBar) -> Vec<WorkElement> {
    let same_rhythm: bool = old_bar.len() == new_bar.elements.len()
        && old_bar.iter().zip(&new_bar.elements).all(
            |(old, new): (&WorkElement, &WrittenElement)| {
                old.written.length_ticks == new.length_ticks
            },
        );
    if same_rhythm {
        return old_bar
            .iter()
            .zip(new_bar.elements)
            .map(|(old, new): (&WorkElement, WrittenElement)| WorkElement {
                written: WrittenElement {
                    octave_shift_octaves: old.written.octave_shift_octaves,
                    ..new
                },
                origin: old.origin,
            })
            .collect();
    }
    // A bar of the work copy always has an element: a bar is never empty.
    let octave_shift_octaves: i8 = old_bar
        .first()
        .map_or(0, |first: &WorkElement| first.written.octave_shift_octaves);
    new_bar
        .elements
        .into_iter()
        .map(|written: WrittenElement| WorkElement {
            written: WrittenElement {
                octave_shift_octaves,
                ..written
            },
            origin: None,
        })
        .collect()
}

/// The harmony a section's lead holds, bar by bar.
pub(crate) fn lead_harmony(song: &Song, section: &Section) -> Vec<BarHarmony> {
    lead_track(song)
        .and_then(|lead: &Track| harmony_line(section, lead.name()))
        .map_or_else(Vec::new, |line: &Line| {
            harmony_of_line(line, section.bar_meters())
        })
}

fn meters_of(section: &Section, first_bar: usize, bar_count: usize) -> Vec<TimeSignature> {
    (first_bar..first_bar + bar_count)
        .map(|bar_index: usize| section.bar_meters().meter_of_bar(bar_index))
        .collect()
}

fn range_of<T: Clone>(all: &[T], first: usize, count: usize) -> Vec<T> {
    all.iter().skip(first).take(count).cloned().collect()
}

/// `bars[first..first+count]` replaced by `with`.
fn splice_bars<T>(mut bars: Vec<T>, first: usize, with: Vec<T>) -> Vec<T> {
    let end: usize = (first + with.len()).min(bars.len());
    bars.splice(first.min(bars.len())..end, with);
    bars
}

/// The words for a numeral standard, as the song file writes them.
fn standard_word(standard: NumeralStandard) -> &'static str {
    standard.text()
}

/// A text that also declares the library's numeral standard when the song
/// needs one for a minor progression and has none.
fn declare_standard(
    text: String,
    progression: &Progression,
    library_standard: Option<NumeralStandard>,
) -> String {
    match (progression.mode(), library_standard) {
        (Mode::Minor, Some(standard)) => {
            let source: SongSource = SongSource::read(&text);
            with_numeral_standard(&text, &source, standard_word(standard))
        }
        _ => text,
    }
}

/// Every sounding element of the bars made uncoupled: it now takes what it
/// plays from the sample source.
fn uncoupled(bars: Vec<WrittenBar>) -> Vec<WrittenBar> {
    bars.into_iter()
        .map(|bar: WrittenBar| WrittenBar {
            elements: bar
                .elements
                .into_iter()
                .map(|element: WrittenElement| WrittenElement {
                    sound: if element.sound == WrittenSound::Rest {
                        WrittenSound::Rest
                    } else {
                        WrittenSound::FromSource
                    },
                    ..element
                })
                .collect(),
        })
        .collect()
}

/// Most even shares a converted bar's source may have: a bar of
/// sixteenths in 4/4. A finer grid would make the source unreadable.
const MOST_SOURCE_SHARES: u64 = 16;

fn greatest_common_divisor(first: u64, second: u64) -> u64 {
    if second == 0 {
        first
    } else {
        greatest_common_divisor(second, first % second)
    }
}

/// Whether the track's line in the section is sampled: it has a sample
/// source, and its rhythm line takes from it.
#[must_use]
pub fn is_sampled(section: &Section, track_name: &str) -> bool {
    source_bars(section, track_name).is_some()
}

/// The track's coupled line in the section becomes sampled: a sample source
/// holding what the line plays, and a rhythm line of its own timing. Every
/// note sounds as before: each bar's source is shared into as many even
/// parts as it takes for every note to start on a part of its own (a bar
/// of half notes, 2; with an eighth note in it, 8).
///
/// # Errors
///
/// When the line is already sampled or not there, when a bar would need
/// more than 16 parts or plays nothing yet, or the result cannot be
/// written.
pub fn make_sampled(target: &Target<'_>) -> Result<String, String> {
    let section: &Section = target.section;
    let name: &str = target.track.name();
    if is_sampled(section, name) {
        return Err(format!(
            "\"{name}\" is already sampled in section \"{}\"",
            section.name()
        ));
    }
    let Some(line) = line_of(section, name, FIRST_LAYER) else {
        return Err(format!(
            "\"{name}\" has no line in section \"{}\" to convert",
            section.name()
        ));
    };
    let meters: &BarMeters = section.bar_meters();
    let composed: Vec<WrittenBar> = written_bars_of_line(line, meters);
    let harmony: Vec<BarHarmony> = harmony_of_line(line, meters);
    let mut source: Vec<Vec<ElementContents>> = Vec::with_capacity(composed.len());
    for (bar_index, bar) in composed.iter().enumerate() {
        let bar_ticks: u64 = meters.meter_of_bar(bar_index).bar_length().ticks();
        // The share is the largest length that every note's start is a
        // whole number of: gcd over the starts, ticks.
        let mut share_ticks: u64 = bar_ticks;
        let mut offset_ticks: u64 = 0;
        for element in &bar.elements {
            if element.sound != WrittenSound::Rest {
                share_ticks = greatest_common_divisor(share_ticks, offset_ticks);
            }
            offset_ticks += element.length_ticks;
        }
        let shares: u64 = bar_ticks / share_ticks.max(1);
        if shares > MOST_SOURCE_SHARES {
            return Err(format!(
                "bar {} would need {shares} even parts in its source to keep every note; at most {MOST_SOURCE_SHARES} are made",
                bar_index + 1
            ));
        }
        let parts: Option<Vec<ElementContents>> = (0..shares)
            .map(|share: u64| {
                harmony
                    .get(bar_index)
                    .and_then(|bar_harmony: &BarHarmony| bar_harmony.at(share * share_ticks))
                    .cloned()
            })
            .collect();
        source.push(parts.ok_or_else(|| {
            format!(
                "bar {} plays nothing yet, so its source would be empty",
                bar_index + 1
            )
        })?);
    }
    let rhythm_text: String = rhythm_line_text(target, uncoupled(composed))?;
    let rhythm_source: SongSource = SongSource::read(&rhythm_text);
    write_source_line(target, &rhythm_text, &rhythm_source, &source)
}

/// The track's sampled line in the section becomes coupled: each rhythm
/// element takes the source's chord or note at its start, and the sample
/// source line goes.
///
/// # Errors
///
/// When the line is not sampled, when the source changes while a note
/// sounds (track and hold, which a coupled line cannot hold), or the result
/// cannot be written.
pub fn make_coupled(target: &Target<'_>) -> Result<String, String> {
    let section: &Section = target.section;
    let name: &str = target.track.name();
    let Some(source_line) = section.lines().iter().find(|line: &&Line| {
        line.track_name() == name && line.role() == LineRole::SampleSource(VoiceLayerNumber::FIRST)
    }) else {
        return Err(format!(
            "\"{name}\" is already coupled in section \"{}\"",
            section.name()
        ));
    };
    let Some(line) = line_of(section, name, FIRST_LAYER) else {
        return Err(format!(
            "\"{name}\" has a sample source but no rhythm line in section \"{}\"",
            section.name()
        ));
    };
    let meters: &BarMeters = section.bar_meters();
    let harmony: Vec<BarHarmony> = harmony_of_line(source_line, meters);
    let mut bars: Vec<WrittenBar> = written_bars_of_line(line, meters);
    for (bar_index, bar) in bars.iter_mut().enumerate() {
        let bar_harmony: Option<&BarHarmony> = harmony.get(bar_index);
        let mut offset_ticks: u64 = 0;
        for element in &mut bar.elements {
            let start_ticks: u64 = offset_ticks;
            let end_ticks: u64 = start_ticks + element.length_ticks;
            offset_ticks = end_ticks;
            if element.sound != WrittenSound::FromSource {
                continue;
            }
            let changes_while_sounding: bool = bar_harmony.is_some_and(|bar: &BarHarmony| {
                bar.changes.iter().any(|change: &PlacedContents| {
                    change.offset_ticks > start_ticks && change.offset_ticks < end_ticks
                })
            });
            if changes_while_sounding {
                return Err(format!(
                    "in bar {} the source changes while a note sounds (track and hold). A coupled line cannot hold that, so the line stays sampled",
                    bar_index + 1
                ));
            }
            let contents: &ElementContents = bar_harmony
                .and_then(|bar: &BarHarmony| bar.at(start_ticks))
                .ok_or_else(|| format!("bar {} has no source to take from", bar_index + 1))?;
            element.sound = WrittenSound::Plays(contents.clone());
        }
    }
    let coupled_text: String = rhythm_line_text(target, bars)?;
    let coupled_source: SongSource = SongSource::read(&coupled_text);
    remove_line(
        &coupled_text,
        &coupled_source,
        section.name(),
        LineChoice {
            track_name: name,
            layer: 1,
            sample_source: true,
        },
    )
}

/// Rhythm bars of one sounding element per change, for a track that has no
/// rhythm yet: each chord lasts until the next.
fn rhythm_of_changes(harmony: &[BarHarmony], meters: &[TimeSignature]) -> RhythmBars {
    let bars: Vec<Vec<RhythmSlot>> = harmony
        .iter()
        .zip(meters)
        .map(|(bar, meter): (&BarHarmony, &TimeSignature)| {
            let bar_ticks: u64 = meter.bar_length().ticks();
            let mut starts: Vec<u64> = bar
                .changes
                .iter()
                .map(|change: &PlacedContents| change.offset_ticks)
                .collect();
            if starts.first() != Some(&0) {
                starts.insert(0, 0);
            }
            starts
                .iter()
                .enumerate()
                .map(|(index, start)| RhythmSlot {
                    offset_ticks: *start,
                    length_ticks: starts.get(index + 1).copied().unwrap_or(bar_ticks) - start,
                    sounding: true,
                    marks: ElementMarks::NONE,
                    tied_to_next: false,
                })
                .collect()
        })
        .collect();
    RhythmBars {
        bars,
        meters: meters.to_vec(),
    }
}

/// Whether the track's notes are MIDI note numbers the receiver uses
/// (`notes midi_note`), not pitches in a key.
pub(crate) fn plays_midi_notes(track: &Track) -> bool {
    matches!(
        track.kind(),
        TrackKind::Voice {
            notes: TrackNotes::MidiNote,
            ..
        }
    )
}

/// What the line plays for its kind of voice: the chords on a poly voice,
/// the roots on a mono voice, placed by its clef. A MIDI note track writes
/// no chord numerals, so a poly voice there writes each chord's notes.
pub(crate) fn target_for(target: &Target<'_>) -> Result<ApplyTarget, String> {
    if plays_midi_notes(target.track)
        && matches!(voice_of(target.track), Some((VoiceKind::Poly, _)))
    {
        return Ok(ApplyTarget::ChordNotes {
            place: line_place(target)?,
        });
    }
    match voice_of(target.track) {
        Some((VoiceKind::Poly, _)) => Ok(ApplyTarget::Chords),
        Some((VoiceKind::Mono, _)) => Ok(ApplyTarget::Roots {
            place: line_place(target)?,
        }),
        None => Err(format!(
            "track \"{}\" is not a voice track",
            target.track.name()
        )),
    }
}

/// Lays `harmony` over the selected bars as the line is composed: into the
/// sample source of a sampled line, else onto the track's own rhythm.
fn write_harmony(target: &Target<'_>, harmony: &[BarHarmony]) -> Result<String, String> {
    let section: &Section = target.section;
    let standard: NumeralStandard = target.song.numeral_standard();
    let existing_source: Option<Vec<Vec<ElementContents>>> =
        source_bars(section, target.track.name());
    let apply_target: ApplyTarget = target_for(target)?;
    if let Some(source_now) = existing_source {
        let new_bars: Vec<Vec<ElementContents>> =
            crate::apply::source_bars(harmony, apply_target, standard);
        let bars: Vec<Vec<ElementContents>> = splice_bars(source_now, target.first_bar, new_bars);
        if bars.iter().any(Vec::is_empty) {
            return Err(String::from(
                "a bar of the sample source would be empty. Apply a progression to the whole section first",
            ));
        }
        return write_source_line(target, target.text, target.source, &bars);
    }
    let all: Vec<WrittenBar> = rhythm_bars(section, target.track.name())?;
    let meters: Vec<TimeSignature> = meters_of(section, target.first_bar, target.bar_count);
    let composed: bool = composed_line(section, target.track.name()).is_some();
    let rhythm: RhythmBars = if composed {
        RhythmBars::of_written(&range_of(&all, target.first_bar, target.bar_count), meters)
    } else {
        rhythm_of_changes(harmony, &meters)
    };
    let applied: Applied = apply(
        &rhythm,
        harmony,
        section.bar_meters(),
        target.first_bar,
        apply_target,
        standard,
    )
    .map_err(|error| error.to_string())?;
    write_rhythm_line(target, splice_bars(all, target.first_bar, applied.bars))
}

/// A library progression over the selected bars of the track, keeping the
/// track's rhythm.
///
/// # Errors
///
/// When the result cannot be written (a message says why).
pub fn apply_progression(
    target: &Target<'_>,
    progression: &Progression,
    library_standard: Option<NumeralStandard>,
) -> Result<String, String> {
    let harmony: Vec<BarHarmony> = harmony_of_progression(
        progression.bars(),
        target.section.bar_meters(),
        target.first_bar,
        target.bar_count,
    );
    let text: String = write_harmony(target, &harmony)?;
    Ok(declare_standard(text, progression, library_standard))
}

/// A library rhythm over the selected bars of the track, keeping what the
/// bars play: a coupled line keeps its own chords or notes, a sampled line
/// keeps its source and the rhythm goes to its rhythm line. A track whose
/// line holds only rests takes the lead's chords (their roots, on a mono
/// voice).
///
/// # Errors
///
/// When the rhythm's meter is not the bars', or the result cannot be
/// written.
pub fn apply_rhythm(target: &Target<'_>, rhythm: &RhythmBars) -> Result<String, String> {
    let section: &Section = target.section;
    let meters: &BarMeters = section.bar_meters();
    if source_bars(section, target.track.name()).is_some() {
        let empty: Vec<BarHarmony> = vec![BarHarmony::default(); target.bar_count];
        let applied: Applied = apply(
            rhythm,
            &empty,
            meters,
            target.first_bar,
            ApplyTarget::FromSource,
            target.song.numeral_standard(),
        )
        .map_err(|error| error.to_string())?;
        let all: Vec<WrittenBar> = uncoupled(rhythm_bars(section, target.track.name())?);
        return write_rhythm_line(target, splice_bars(all, target.first_bar, applied.bars));
    }
    let apply_target: ApplyTarget = target_for(target)?;
    // The line's own chords or notes play the new rhythm (Song Notation,
    // section 7: the harmony from the line), so nothing composed is lost.
    // Only a track whose line holds only rests takes the lead's harmony:
    // chords on a poly voice, their roots on a mono voice.
    let harmony_source: Vec<BarHarmony> = composed_line(section, target.track.name()).map_or_else(
        || lead_harmony(target.song, section),
        |line: &Line| harmony_of_line(line, meters),
    );
    let harmony: Vec<BarHarmony> = range_of(&harmony_source, target.first_bar, target.bar_count);
    if harmony.len() < target.bar_count
        || harmony
            .iter()
            .any(|bar: &BarHarmony| bar.changes.is_empty())
    {
        return Err(String::from(
            "these bars have no chords to play yet. Apply a progression first (Progressions tab)",
        ));
    }
    let applied: Applied = apply(
        rhythm,
        &harmony,
        meters,
        target.first_bar,
        apply_target,
        target.song.numeral_standard(),
    )
    .map_err(|error| error.to_string())?;
    let bars: Vec<WrittenBar> = splice_bars(
        rhythm_bars(section, target.track.name())?,
        target.first_bar,
        applied.bars,
    );
    write_rhythm_line(target, bars)
}

/// The selected bars of a mono track play the roots of the lead's chords,
/// on the track's own rhythm.
///
/// # Errors
///
/// When the track is not a mono voice, or the bars have no chords.
pub fn bass_from_roots(target: &Target<'_>) -> Result<String, String> {
    let Some((VoiceKind::Mono, _)) = voice_of(target.track) else {
        return Err(format!(
            "\"{}\" is not a mono voice: roots go to a bass line",
            target.track.name()
        ));
    };
    let section: &Section = target.section;
    let harmony: Vec<BarHarmony> = range_of(
        &lead_harmony(target.song, section),
        target.first_bar,
        target.bar_count,
    );
    if harmony
        .iter()
        .any(|bar: &BarHarmony| bar.changes.is_empty())
    {
        return Err(String::from("these bars have no chords in the lead track"));
    }
    let all: Vec<WrittenBar> = rhythm_bars(section, target.track.name())?;
    let meters: Vec<TimeSignature> = meters_of(section, target.first_bar, target.bar_count);
    let rhythm: RhythmBars = if composed_line(section, target.track.name()).is_some() {
        RhythmBars::of_written(&range_of(&all, target.first_bar, target.bar_count), meters)
    } else {
        rhythm_of_changes(&harmony, &meters)
    };
    let applied: Applied = apply(
        &rhythm,
        &harmony,
        section.bar_meters(),
        target.first_bar,
        ApplyTarget::Roots {
            place: line_place(target)?,
        },
        target.song.numeral_standard(),
    )
    .map_err(|error| error.to_string())?;
    write_rhythm_line(target, splice_bars(all, target.first_bar, applied.bars))
}

/// Contents moved by an interval in `key`. A chord moved an octave keeps
/// its numeral and writes its shift in its brackets (`vi[+P8]`), so the
/// staff shows it moved (Song Notation, section 4).
///
/// # Errors
///
/// When a chord would move more than one octave from the clef's place.
pub(crate) fn moved(
    contents: &ElementContents,
    step: Step,
    key: Key,
    standard: NumeralStandard,
) -> Result<ElementContents, String> {
    let pitch_moved = |pitch: &Pitch| -> Pitch {
        match step {
            Step::Diatonic(steps) => diatonic_step(*pitch, key, steps),
            Step::Chromatic(semitones) => chromatic_step(*pitch, key, semitones),
            Step::Octave(octaves) => octave_step(*pitch, octaves),
        }
    };
    let chord_moved = |chord: RomanChord| match step {
        Step::Diatonic(steps) => diatonic_chord_step(chord, key, Some(standard), steps),
        Step::Chromatic(semitones) => chromatic_chord_step(chord, key, Some(standard), semitones),
        Step::Octave(_) => chord,
    };
    Ok(match contents {
        ElementContents::Notes(notes) => {
            ElementContents::Notes(notes.iter().map(pitch_moved).collect())
        }
        ElementContents::Chord(voiced) => ElementContents::Chord(match step {
            Step::Octave(octaves) => voiced
                .shifted(octaves)
                .map_err(|error| format!("{voiced}: {error}"))?,
            // A scale step keeps the chord's size, so its inversion and
            // voicing still suit it; if not, it is written plainly.
            Step::Diatonic(_) | Step::Chromatic(_) => {
                let new_chord: RomanChord = chord_moved(voiced.chord());
                voiced
                    .with_chord(new_chord)
                    .unwrap_or_else(|| VoicedChord::plain(new_chord))
            }
        }),
        ElementContents::ChordWithNotes { chord, notes } => ElementContents::ChordWithNotes {
            chord: chord_moved(*chord),
            notes: notes.iter().map(pitch_moved).collect(),
        },
        other @ (ElementContents::Dynamic(_) | ElementContents::Cue(_)) => other.clone(),
    })
}

/// Moves the written notes of the selected bars of the track (or of one
/// element, when `element` names it) `steps` tones of the lead's chord in
/// effect where each note starts, up or down through that chord's notes,
/// so a bass line is shaped from the harmony without counting intervals.
///
/// # Errors
///
/// When the section has no key, the track no line, the lead no chord at a
/// chosen note, nothing chosen is a written note, or the result cannot be
/// written.
pub fn move_to_chord_tones(
    target: &Target<'_>,
    steps: i16,
    element: Option<usize>,
) -> Result<String, String> {
    let section: &Section = target.section;
    let Some(line) = line_of(section, target.track.name(), FIRST_LAYER) else {
        return Err(format!(
            "\"{}\" has no line in section \"{}\"",
            target.track.name(),
            section.name()
        ));
    };
    let harmony: Vec<BarHarmony> = lead_harmony(target.song, section);
    let bars_range = target.first_bar..target.first_bar + target.bar_count;
    let mut bars: Vec<WrittenBar> = written_bars_of_line(line, section.bar_meters());
    let mut line_index: usize = 0;
    let mut moved_count: usize = 0;
    for (bar_index, bar) in bars.iter_mut().enumerate() {
        let mut offset_ticks: u64 = 0;
        for written in &mut bar.elements {
            let start_ticks: u64 = offset_ticks;
            offset_ticks += written.length_ticks;
            let chosen: bool = match element {
                Some(wanted) => wanted == line_index,
                None => bars_range.contains(&bar_index),
            };
            line_index += 1;
            if !chosen {
                continue;
            }
            let WrittenSound::Plays(contents) = &written.sound else {
                continue;
            };
            let Some(new_contents) = stepped_through_chord_tones(
                target,
                contents,
                &harmony,
                bar_index,
                start_ticks,
                steps,
            )?
            else {
                continue;
            };
            written.sound = WrittenSound::Plays(new_contents);
            moved_count += 1;
        }
    }
    if moved_count == 0 {
        return Err(String::from(
            "nothing selected plays notes or a chord to move through the lead's chord tones",
        ));
    }
    write_rhythm_line(target, bars)
}

/// `contents` moved `steps` tones of the lead's chord in effect at
/// `offset_ticks` into bar `bar_index`: each note to the next tone up or
/// down. A chord moves every note it plays, so on the lead's own chord one
/// step is its next inversion. `None` for contents with no notes (a cue or
/// a dynamics mark).
///
/// # Errors
///
/// When the section has no key, the lead no chord there, or a note has no
/// chord tone to move to.
pub(crate) fn stepped_through_chord_tones(
    target: &Target<'_>,
    contents: &ElementContents,
    harmony: &[BarHarmony],
    bar_index: usize,
    offset_ticks: u64,
    steps: i16,
) -> Result<Option<ElementContents>, String> {
    let key: Key = target.section.key().ok_or_else(|| {
        format!(
            "section \"{}\" has no key, so its chords have no notes",
            target.section.name()
        )
    })?;
    let standard: NumeralStandard = target.song.numeral_standard();
    // A chord's notes are those it plays, placed by the line's clef.
    let notes: Vec<Pitch> = match contents {
        ElementContents::Notes(notes) | ElementContents::ChordWithNotes { notes, .. } => {
            notes.clone()
        }
        ElementContents::Chord(voiced) => sounding_chord(*voiced, line_place(target)?, standard)
            .map_err(|error| error.to_string())?,
        ElementContents::Dynamic(_) | ElementContents::Cue(_) => return Ok(None),
    };
    let tones: Vec<NoteName> = chord_tones_at(harmony, bar_index, offset_ticks, key, standard)?;
    let stepped: Vec<Pitch> = notes
        .iter()
        .map(|note: &Pitch| {
            chord_tone_step(*note, &tones, steps)
                .ok_or_else(|| format!("no chord tone to move to in bar {}", bar_index + 1))
        })
        .collect::<Result<Vec<Pitch>, String>>()?;
    Ok(Some(match contents {
        ElementContents::ChordWithNotes { chord, .. } => {
            chord_as_written(*chord, stepped, line_place(target)?, standard)
        }
        ElementContents::Chord(voiced) => {
            chord_as_written(voiced.chord(), stepped, line_place(target)?, standard)
        }
        _ => ElementContents::Notes(stepped),
    }))
}

/// `chord` playing `notes`, composed the plainest way: the chord itself
/// when they are its plain voicing, an inversion when they are one (`I`,
/// `I[1stInversion]`), either an octave from the clef's place (`I[+P8]`),
/// else the chord with its own voicing (`I[E4 G4 C5]`).
fn chord_as_written(
    chord: RomanChord,
    notes: Vec<Pitch>,
    place: ChordPlace,
    standard: NumeralStandard,
) -> ElementContents {
    let plain: VoicedChord = VoicedChord::plain(chord);
    let note_count: u8 = u8::try_from(notes.len()).unwrap_or(u8::MAX);
    let mut candidates: Vec<VoicedChord> = vec![plain];
    candidates.extend((1..note_count).filter_map(|number: u8| {
        vocabulary::roman_chord::Inversion::new(number, chord.kind())
            .ok()
            .map(|inversion| plain.with_inversion(Some(inversion)))
    }));
    for voiced in candidates {
        for octaves in [0_i8, 1, -1] {
            let Ok(shifted) = voiced.shifted(octaves) else {
                continue;
            };
            if sounding_chord(shifted, place, standard).is_ok_and(|pitches| pitches == notes) {
                return ElementContents::Chord(shifted);
            }
        }
    }
    ElementContents::ChordWithNotes { chord, notes }
}

/// Only a chord's note names are wanted, so any clef will do.
const ANY_CLEF_FOR_NAMES: Clef = Clef::Treble;

/// The note names of the lead's chord in effect `offset_ticks` into the bar.
pub(crate) fn chord_tones_at(
    harmony: &[BarHarmony],
    bar_index: usize,
    offset_ticks: u64,
    key: Key,
    standard: NumeralStandard,
) -> Result<Vec<NoteName>, String> {
    let chord: RomanChord = match harmony.get(bar_index).and_then(|bar| bar.at(offset_ticks)) {
        Some(ElementContents::Chord(voiced)) => voiced.chord(),
        Some(ElementContents::ChordWithNotes { chord, .. }) => *chord,
        _ => {
            return Err(format!(
                "the lead has no chord in bar {}, so there are no chord tones to move to",
                bar_index + 1
            ));
        }
    };
    let pitches: Vec<Pitch> =
        placed_chord(VoicedChord::plain(chord), key, standard, ANY_CLEF_FOR_NAMES);
    Ok(pitches.iter().map(|pitch: &Pitch| pitch.name()).collect())
}

/// Moves what the selected bars of the track play (or one element, when
/// `element` names it) by `step`. On an uncoupled line the chords of the
/// sample source move.
///
/// # Errors
///
/// When the section has no key, or the result cannot be written.
pub fn move_contents(
    target: &Target<'_>,
    step: Step,
    element: Option<usize>,
) -> Result<String, String> {
    let section: &Section = target.section;
    let key: Key = section.key().ok_or_else(|| {
        format!(
            "section \"{}\" has no key, so a scale step means nothing",
            section.name()
        )
    })?;
    let standard: NumeralStandard = target.song.numeral_standard();
    let bars_range = target.first_bar..target.first_bar + target.bar_count;
    if element.is_none()
        && let Some(source) = source_bars(section, target.track.name())
    {
        let moved_bars: Vec<Vec<ElementContents>> = source
            .into_iter()
            .enumerate()
            .map(|(bar_index, bar)| {
                if bars_range.contains(&bar_index) {
                    bar.iter()
                        .map(|contents| moved(contents, step, key, standard))
                        .collect::<Result<Vec<ElementContents>, String>>()
                } else {
                    Ok(bar)
                }
            })
            .collect::<Result<Vec<Vec<ElementContents>>, String>>()?;
        return write_source_line(target, target.text, target.source, &moved_bars);
    }
    let Some(line) = line_of(section, target.track.name(), FIRST_LAYER) else {
        return Err(format!(
            "\"{}\" has no line in section \"{}\"",
            target.track.name(),
            section.name()
        ));
    };
    let meters: &BarMeters = section.bar_meters();
    let mut bars: Vec<WrittenBar> = written_bars_of_line(line, meters);
    let mut line_index: usize = 0;
    for (bar_index, bar) in bars.iter_mut().enumerate() {
        for written in &mut bar.elements {
            let chosen: bool = match element {
                Some(wanted) => wanted == line_index,
                None => bars_range.contains(&bar_index),
            };
            line_index += 1;
            if !chosen {
                continue;
            }
            if let WrittenSound::Plays(contents) = &written.sound {
                written.sound = WrittenSound::Plays(moved(contents, step, key, standard)?);
            }
        }
    }
    write_rhythm_line(target, bars)
}

/// The selected element turns from a rest into a sound of the same length,
/// or from a sound into a rest. A new sound is what the lead's harmony
/// gives at that beat: its chord on a poly voice, the chord's root in the
/// clef's home octave on a mono voice, so the note can then be moved by
/// intervals; on an uncoupled line it takes the sample source's chord.
/// Returns the new text, and whether the element is now a rest.
///
/// # Errors
///
/// When the element is not there, or the lead has no chord at that beat.
pub fn toggle_rest(target: &Target<'_>, element: usize) -> Result<(String, bool), String> {
    let section: &Section = target.section;
    let Some(line) = line_of(section, target.track.name(), FIRST_LAYER) else {
        return Err(format!("\"{}\" has no line here", target.track.name()));
    };
    let mut bars: Vec<WrittenBar> = written_bars_of_line(line, section.bar_meters());
    let (bar_index, offset_ticks): (usize, u64) = bars
        .iter()
        .enumerate()
        .flat_map(|(bar_index, bar): (usize, &WrittenBar)| {
            bar.elements
                .iter()
                .scan(0_u64, |offset_ticks: &mut u64, written: &WrittenElement| {
                    let start_ticks: u64 = *offset_ticks;
                    *offset_ticks += written.length_ticks;
                    Some(start_ticks)
                })
                .map(move |start_ticks: u64| (bar_index, start_ticks))
        })
        .nth(element)
        .ok_or_else(|| String::from("no element is selected"))?;
    let new_sound: WrittenSound = {
        let written: &WrittenElement = bars
            .iter()
            .flat_map(|bar: &WrittenBar| bar.elements.iter())
            .nth(element)
            .ok_or_else(|| String::from("no element is selected"))?;
        if written.sound != WrittenSound::Rest {
            WrittenSound::Rest
        } else if source_bars(section, target.track.name()).is_some() {
            WrittenSound::FromSource
        } else {
            let harmony: Vec<BarHarmony> = lead_harmony(target.song, section);
            let contents: &ElementContents = harmony
                .get(bar_index)
                .and_then(|bar: &BarHarmony| bar.at(offset_ticks))
                .ok_or_else(|| {
                    format!(
                        "the lead has no chord in bar {}, so there is no note to give",
                        bar_index + 1
                    )
                })?;
            let sound: ElementContents = played(
                contents,
                target_for(target)?,
                target.song.numeral_standard(),
                bar_index + 1,
            )
            .map_err(|error| error.to_string())?;
            WrittenSound::Plays(sound)
        }
    };
    let now_rest: bool = new_sound == WrittenSound::Rest;
    if let Some(written) = bars
        .iter_mut()
        .flat_map(|bar: &mut WrittenBar| bar.elements.iter_mut())
        .nth(element)
    {
        written.sound = new_sound;
        written.octave_shift_octaves = 0;
    }
    // A rest holds nothing to tie: no tie into it or out of it.
    let mut elements: Vec<&mut WrittenElement> = bars
        .iter_mut()
        .flat_map(|bar: &mut WrittenBar| bar.elements.iter_mut())
        .collect();
    for index in 0..elements.len() {
        let next_is_rest: bool = elements
            .get(index + 1)
            .is_some_and(|next: &&mut WrittenElement| next.sound == WrittenSound::Rest);
        if elements[index].sound == WrittenSound::Rest || next_is_rest {
            elements[index].tied_to_next = false;
        }
    }
    write_rhythm_line(target, bars).map(|text: String| (text, now_rest))
}

/// The selected element's accent goes to the next level: none, accent,
/// marcato, then none again.
///
/// # Errors
///
/// When the element is not there or is a rest.
pub fn cycle_accent(target: &Target<'_>, element: usize) -> Result<String, String> {
    use vocabulary::rhythm_pattern::AccentLevel;
    let section: &Section = target.section;
    let Some(line) = line_of(section, target.track.name(), FIRST_LAYER) else {
        return Err(format!("\"{}\" has no line here", target.track.name()));
    };
    let mut bars: Vec<WrittenBar> = written_bars_of_line(line, section.bar_meters());
    let written: &mut WrittenElement = bars
        .iter_mut()
        .flat_map(|bar: &mut WrittenBar| bar.elements.iter_mut())
        .nth(element)
        .ok_or_else(|| String::from("no element is selected"))?;
    if written.sound == WrittenSound::Rest {
        return Err(String::from("a rest takes no accent"));
    }
    let marks: ElementMarks = written.marks;
    let next: AccentLevel = match marks.accent() {
        AccentLevel::Normal | AccentLevel::Softer | AccentLevel::StillSofter => AccentLevel::Accent,
        AccentLevel::Accent => AccentLevel::Marcato,
        AccentLevel::Marcato => AccentLevel::Normal,
    };
    written.marks = ElementMarks::new(next, marks.staccato(), marks.legato());
    write_rhythm_line(target, bars)
}

/// A new section after the entry `after_entry_index`, from a progression:
/// the lead plays each chord for its share of the bar, a bass line plays
/// the roots, and the other tracks rest. The section is named after the
/// progression, numbered if the name is taken.
///
/// # Errors
///
/// When the section cannot be written.
#[allow(clippy::too_many_arguments)] // one value per thing the new section takes from the song
pub fn new_section_from_progression(
    song: &Song,
    text: &str,
    source: &SongSource,
    after_entry_index: usize,
    progression: &Progression,
    library_standard: Option<NumeralStandard>,
    meter: TimeSignature,
    key: Option<Key>,
) -> Result<(String, String), String> {
    let mut name: String = progression.name().to_string();
    let mut number: u32 = 2;
    while source.section(&name).is_some() {
        name = format!("{} {number}", progression.name());
        number += 1;
    }
    let bar_count: usize = progression.bars().len();
    let meters: BarMeters = BarMeters::uniform(meter);
    let harmony: Vec<BarHarmony> =
        harmony_of_progression(progression.bars(), &meters, 0, bar_count);
    let rhythm: RhythmBars = rhythm_of_changes(&harmony, &vec![meter; bar_count]);
    let mut block: Vec<String> = vec![
        format!("section \"{name}\""),
        format!(
            "  meter {}/{}",
            meter.pulses_per_bar(),
            meter.pulses_per_whole_note()
        ),
    ];
    // The key is written, so the roots written below and the numerals mean
    // the same wherever the section is played.
    if let Some(key) = key {
        block.push(format!("  key {key}"));
    }
    for track in song.tracks() {
        let Some((voice, clef)) = voice_of(track) else {
            continue;
        };
        let is_lead: bool = matches!(track.kind(), TrackKind::Voice { lead: true, .. });
        let target: ApplyTarget = match (is_lead, voice) {
            (true, _) => ApplyTarget::Chords,
            (false, VoiceKind::Mono)
                if matches!(
                    track.kind(),
                    TrackKind::Voice {
                        clef: vocabulary::song::Clef::Bass,
                        ..
                    }
                ) =>
            {
                // The new section plays in its own key, so the roots are
                // placed by the clef with no transposition.
                let key: Key = key.ok_or_else(|| {
                    format!(
                        "\"{}\" plays roots, and the new section has no key to place them \
                         from. Give the song composition a key first",
                        track.name()
                    )
                })?;
                ApplyTarget::Roots {
                    place: ChordPlace {
                        clef,
                        own_key: key,
                        transposition: Transposition::none(key),
                    },
                }
            }
            _ => continue,
        };
        // The bass roots are spelled in the key the new section first plays
        // in (the entry before it), which it writes as its own.
        let applied: Applied = apply(
            &rhythm,
            &harmony,
            &meters,
            0,
            target,
            song.numeral_standard(),
        )
        .map_err(|error| error.to_string())?;
        // The new section writes its notes as it plays them.
        let spelling: NoteSpelling = NoteSpelling::NoteNames;
        let header: String = LineChoice {
            track_name: track.name(),
            layer: 1,
            sample_source: false,
        }
        .header();
        block.extend(
            line_text("  ", &header, &applied.bars, spelling).map_err(|error| error.to_string())?,
        );
    }
    let new_text: String = add_section(text, source, after_entry_index, &name, block)?;
    Ok((
        declare_standard(new_text, progression, library_standard),
        name,
    ))
}

/// The kind of an element at an index of a line: whether it sounds.
#[must_use]
pub fn sounds(line: &Line, element: usize) -> bool {
    line.elements()
        .get(element)
        .is_some_and(|line_element| line_element.element().kind() == ElementKind::Sounding)
}
