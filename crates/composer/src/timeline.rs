//! The song as the screen shows it: the composition's entries in order,
//! each with its bars, the lead's chords named in the entry's key, and
//! every voice track's elements with their written pitches. Built from the
//! song as read, so the screen shows exactly what plays (EFS-5.8).

use note_spelling::note_value::NoteValue;
use player::voicing::sounding_chord;
use song_text::line_places::bar_layout;
use vocabulary::bar_meters::BarMeters;
use vocabulary::cue::{CueDefinition, CueSend};
use vocabulary::dynamics::DynamicMark;
use vocabulary::interval::Interval;
use vocabulary::key::Key;
use vocabulary::numeral_standard::NumeralStandard;
use vocabulary::pitch::Pitch;
use vocabulary::rhythm_pattern::{ElementKind, ElementMarks};
use vocabulary::song::{
    ChordPlace, Clef, CueLineNumber, ElementContents, Line, LineElement, LineRole, Section, Song,
    Track, TrackKind, TrackNotes, VoiceKind, VoiceLayerNumber,
};
use vocabulary::tempo::Tempo;
use vocabulary::tempo_mark::TempoMarkKind;
use vocabulary::ticks::TICKS_PER_QUARTER_NOTE;
use vocabulary::time_signature::{MeterSign, TimeSignature};

use crate::chord_symbol::{chord_symbol, note_name_text, numeral_text, voiced_chord_symbol};
use crate::composed_bars::{BarsAsComposed, ComposedBars, bars_as_composed};
use crate::line_bars::{BarHarmony, harmony_of_line};
use crate::line_edit::{WorkElement, WorkLine, bars_texts, line_source, parts_of};
use crate::line_text::{WrittenElement, WrittenSound};
use crate::song_source::{EntryKeyChoice, EntrySource, SongSource};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackView {
    pub name: String,
    pub voice: VoiceKind,
    pub clef: Clef,
    pub lead: bool,
    /// A MIDI note track (`notes midi_note`): its notes never move with a
    /// key, so its staff carries no key signature.
    pub midi_notes: bool,
}

/// A chord symbol at its place in a bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordView {
    pub offset_ticks: u64,
    /// `Dm7`, spelled in the entry's key.
    pub symbol: String,
    /// `ii7`.
    pub numeral: String,
}

/// One element of a track's line in a bar.
// Each flag is a separate fact about the element as written.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementView {
    pub offset_ticks: u64,
    pub length_ticks: u64,
    pub rest: bool,
    /// An uncoupled element: it plays what the sample source holds.
    pub from_source: bool,
    /// The written pitches it sounds, lowest first, octave annotation
    /// applied.
    pub pitches: Vec<Pitch>,
    /// The octave annotation in force: +1 under `+8va`, −1 under `-8va`,
    /// 0 at `loco`. The staff engraves the notes an octave nearer the
    /// staff than they sound, under an 8va or 8vb line, as print does.
    pub octave_shift_octaves: i8,
    /// An octave sign (`+8va`, `-8va`, `loco`) is composed just before the
    /// element, so the staff draws it there, even where it changes nothing.
    pub octave_sign_written: bool,
    /// A chord's own octave shift, written in its brackets: 1 for `[+P8]`,
    /// -1 for `[-P8]`, at most one octave either way. 0 for notes, and for
    /// a chord where the clef places it.
    pub chord_shift_octaves: i8,
    /// What it plays in words: a chord symbol or the note names.
    pub label: String,
    /// The written value, when it has one; inside a triplet, the value
    /// before the triplet squeezes it.
    pub value: Option<NoteValue>,
    pub triplet: bool,
    pub marks: ElementMarks,
    pub tied_to_next: bool,
    /// The element's place in its line (for editing).
    pub line_element_index: usize,
    /// Past the bar's end: a bar held over full in the editor, not yet
    /// written (EFS-5.15).
    pub over: bool,
    /// For each of `pitches`, whether it is outside the scale of the key
    /// signature (EFS-1.9a; natural minor in a minor key). All false on a
    /// `notes midi_note` track, whose notes are not music.
    pub non_diatonic: Vec<bool>,
}

/// A chord or note of a sample source, with the share of the bar it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceView {
    pub offset_ticks: u64,
    pub length_ticks: u64,
    pub label: String,
}

/// One track in one bar.
// Each flag is a separate fact about the track's bar as written.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackBarView {
    /// Whether the section has a line for the track; without one it rests.
    pub has_line: bool,
    /// Whether the line is sampled: its rhythm line takes what it plays
    /// from a sample source (`source`), so its pitches are derived. A line
    /// that is not sampled is coupled.
    pub sampled: bool,
    pub elements: Vec<ElementView>,
    /// The sample source's chords, for an uncoupled line.
    pub source: Vec<SourceView>,
    /// Whether the bar is written `%`, the one-bar repeat sign: it plays the
    /// bar before again, and the staff draws the sign in place of its notes.
    pub bar_again: bool,
    /// Whether the section has a dynamics line for the track.
    pub has_dynamics: bool,
    /// The dynamics line's levels and hairpins that start in the bar
    /// (Song Notation, section 5, "Dynamics, in rhythm notation"); its
    /// stretches with no change (`r`) are left out.
    pub dynamics: Vec<DynamicView>,
    /// The track's cue lines in the bar, by number, line 1 first
    /// (`Cue_Spec.md`, section 5).
    pub cue_lines: Vec<CueLineBarView>,
}

/// One of a track's cue lines in one bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueLineBarView {
    /// The cue line's number, from 1.
    pub number: u8,
    pub elements: Vec<CueElementView>,
}

/// One element of a cue line in a bar: a rest, or a cue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueElementView {
    pub offset_ticks: u64,
    pub length_ticks: u64,
    /// The written value, when it has one; inside a triplet, the value
    /// before the triplet squeezes it.
    pub value: Option<NoteValue>,
    pub triplet: bool,
    /// `None` for a rest.
    pub cue: Option<CueView>,
    /// The element's place in its line (for editing).
    pub line_element_index: usize,
}

/// A cue as the screen draws it: its symbol, and the value it sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueView {
    /// The definition's name.
    pub name: String,
    /// The fontaudio glyph name of the definition's symbol (`fad-play`).
    pub glyph_name: String,
    /// The controller value or program number the cue sends, drawn above
    /// its symbol; `None` for Start, Stop and Continue, which send none.
    pub value: Option<u8>,
}

/// A level, crescendo or diminuendo of a dynamics line, where it stands in
/// its bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DynamicView {
    pub offset_ticks: u64,
    /// How long it lasts: a crescendo or diminuendo runs this far; a level
    /// is a point or holds.
    pub length_ticks: u64,
    pub mark: DynamicMark,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarView {
    pub meter: TimeSignature,
    pub length_ticks: u64,
    /// The lead's chords, where each starts.
    pub chords: Vec<ChordView>,
    /// One per track in `Timeline::tracks`.
    pub tracks: Vec<TrackBarView>,
    /// The tempo mark drawn above the bar, where one starts there: a mark
    /// of the lead line, or on the first bar the tempo the view plays at
    /// (Song Notation, section 5, "Tempo marks on the lead line").
    pub tempo_mark: Option<TempoMarkView>,
    /// The meter, or pattern of meters the bars take in turn, written to
    /// start at this bar: the section's `meter` at bar 1, a meter mark
    /// after; `None` where none starts. The time signatures are drawn here.
    pub meter_pattern: Option<Vec<TimeSignature>>,
}

/// A metronome mark above a bar: the beat's note = the tempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoMarkView {
    /// The tempo from the bar's start, a ramp's starting tempo, in
    /// thousandths of a beat per minute.
    pub milli_beats_per_minute: u64,
    /// The ramp that starts here, if the mark is one.
    pub ramp: Option<TempoRampView>,
}

/// A ramp drawn as `accel.` or `rit.` with a dashed line to the bar where
/// it arrives, and the metronome mark of the tempo it reaches there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoRampView {
    /// The tempo it reaches, in thousandths of a beat per minute.
    pub end_milli_beats_per_minute: u64,
    /// Bars it takes: it arrives at the start of the bar this many bars on.
    pub bar_count: usize,
}

/// One entry of the composition.
// Each flag is a separate fact about the entry as written.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryView {
    pub section_name: String,
    pub repeat_count: u32,
    /// `repeat 0`: listed, not played.
    pub muted: bool,
    pub count_in: bool,
    /// The key the entry plays in, and whether the entry writes it itself.
    pub key: Option<Key>,
    pub key_written_on_entry: bool,
    /// The key the section writes itself, which its notes are composed in;
    /// `None` for the count-in, or a muted entry never built.
    pub section_key: Option<Key>,
    /// The meter of the first bar; `None` for a muted entry whose section
    /// no other entry plays, so it was never built.
    pub meter: Option<TimeSignature>,
    /// Whether the meter is drawn as numbers, or as C or ¢.
    pub meter_sign: MeterSign,
    /// Tempo in thousandths of a beat per minute.
    pub milli_beats_per_minute: u64,
    pub tempo_written_on_entry: bool,
    /// The tempo the section writes itself, as written (`140 beats/min`);
    /// it plays where an entry asks for it. `None` when it writes none.
    pub section_tempo_words: Option<String>,
    /// The bars of one pass, repeat groups written out.
    pub bars: Vec<BarView>,
    /// The same bars as composed: which composed bar each of `bars` is,
    /// and the repeat groups, for the section editor (EFS-5.12).
    pub bars_as_composed: BarsAsComposed,
    /// Ticks from the start of the song to the entry's first pass; a muted
    /// entry has the place where it would start.
    pub start_ticks: u64,
    /// The length of one pass.
    pub pass_length_ticks: u64,
}

impl EntryView {
    /// All passes together.
    #[must_use]
    pub fn length_ticks(&self) -> u64 {
        if self.muted {
            0
        } else {
            self.pass_length_ticks * u64::from(self.repeat_count)
        }
    }

    /// Bars in one pass.
    #[must_use]
    pub fn bar_count(&self) -> usize {
        self.bars.len()
    }

    /// The bars the section editor draws, as indices into `bars`: each bar
    /// as composed once, the first time it plays (EFS-5.12). When the
    /// section's bars cannot be drawn once (its lines' repeat signs differ),
    /// every bar, written out.
    #[must_use]
    pub fn bars_drawn_once(&self) -> Vec<usize> {
        match &self.bars_as_composed {
            BarsAsComposed::Agreed(composed) => (0..composed.bar_count())
                .filter_map(|composed_bar: usize| composed.first_played_bar(composed_bar))
                .collect(),
            BarsAsComposed::LinesDiffer { .. } | BarsAsComposed::Unreadable { .. } => {
                (0..self.bars.len()).collect()
            }
        }
    }

    /// The bar the section editor draws for bar `played_bar` (an index into
    /// `bars`): the first time its composed bar plays.
    #[must_use]
    pub fn drawn_bar_of(&self, played_bar: usize) -> usize {
        match &self.bars_as_composed {
            BarsAsComposed::Agreed(composed) => composed
                .composed_bar_of_played
                .get(played_bar)
                .and_then(|composed_bar: &usize| composed.first_played_bar(*composed_bar))
                // A bar outside the section is no composed bar; it stays as
                // it is, and nothing is drawn for it.
                .unwrap_or(played_bar),
            BarsAsComposed::LinesDiffer { .. } | BarsAsComposed::Unreadable { .. } => played_bar,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timeline {
    pub song_name: String,
    /// The voice tracks, in the song's order.
    pub tracks: Vec<TrackView>,
    pub entries: Vec<EntryView>,
    pub total_ticks: u64,
}

/// A place in the song as the screen names it: which entry, which pass,
/// which bar of the section, and how far into the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelinePlace {
    pub entry_index: usize,
    /// Counted from 1.
    pub pass_number: u32,
    pub bar_index: usize,
    pub offset_ticks: u64,
}

impl Timeline {
    /// Builds the view of `song`, read from the song `text`, whose entries
    /// `source` lists.
    #[must_use]
    pub fn build(song: &Song, source: &SongSource, text: &str) -> Timeline {
        let tracks: Vec<(&Track, TrackView)> = voice_tracks(song);
        let numeral_standard: NumeralStandard = song.numeral_standard();
        let written_entries: Vec<EntrySource> = source
            .composition
            .as_ref()
            .map_or_else(Vec::new, |composition| composition.entries.clone());
        let mut playing = song.sections().iter();
        let mut entries: Vec<EntryView> = Vec::new();
        let mut start_ticks: u64 = 0;
        for written in &written_entries {
            let section: Option<&Section> = if written.repeat_count == 0 {
                // Muted: no section was built for it; show the bars of any
                // other entry that plays the same section.
                song.sections()
                    .iter()
                    .find(|section: &&Section| section.name() == written.section_name)
            } else {
                playing.next()
            };
            let Some(section) = section else {
                entries.push(EntryView {
                    section_name: written.section_name.clone(),
                    repeat_count: written.repeat_count,
                    muted: true,
                    count_in: false,
                    key: None,
                    section_key: None,
                    key_written_on_entry: matches!(
                        written.key_choice,
                        EntryKeyChoice::SectionKeyOverride(_)
                    ),
                    meter: None,
                    meter_sign: MeterSign::Numbers,
                    milli_beats_per_minute: 0,
                    tempo_written_on_entry: written.tempo_words.is_some(),
                    section_tempo_words: None,
                    bars: Vec::new(),
                    // Never built, so it has no bars to compose.
                    bars_as_composed: BarsAsComposed::Agreed(ComposedBars::default()),
                    start_ticks,
                    pass_length_ticks: 0,
                });
                continue;
            };
            let mut entry: EntryView = entry_view(
                Some(written),
                section,
                &tracks,
                numeral_standard,
                start_ticks,
                composed_bars_of(song, source, text, section),
            );
            add_cue_lines(&mut entry.bars, section, &tracks, song.cue_definitions());
            mark_bars_again(&mut entry, &tracks, source, text);
            if written.repeat_count == 0 {
                entry.muted = true;
                entry.repeat_count = 0;
            }
            entry.section_tempo_words = source
                .section(&written.section_name)
                .and_then(|written_section| written_section.tempo_words.clone());
            start_ticks += entry.length_ticks();
            entries.push(entry);
        }
        Timeline {
            song_name: song.name().to_string(),
            tracks: tracks.into_iter().map(|(_, view)| view).collect(),
            entries,
            total_ticks: start_ticks,
        }
    }

    /// The view of one section as composed, outside the composition: its
    /// own key, written once, with no entry's modifiers. The editor shows
    /// and edits it when a section of F1's sections list is selected; it
    /// never plays by itself. `None` when the song has no such section.
    #[must_use]
    pub fn build_composed(
        song: &Song,
        source: &SongSource,
        text: &str,
        section_name: &str,
    ) -> Option<Timeline> {
        let section: &Section = song.composed_section(section_name)?;
        let tracks: Vec<(&Track, TrackView)> = voice_tracks(song);
        let mut entry: EntryView = entry_view(
            None,
            section,
            &tracks,
            song.numeral_standard(),
            0,
            composed_bars_of(song, source, text, section),
        );
        add_cue_lines(&mut entry.bars, section, &tracks, song.cue_definitions());
        mark_bars_again(&mut entry, &tracks, source, text);
        entry.section_tempo_words = source
            .section(section_name)
            .and_then(|written_section| written_section.tempo_words.clone());
        let total_ticks: u64 = entry.length_ticks();
        Some(Timeline {
            song_name: song.name().to_string(),
            tracks: tracks.into_iter().map(|(_, view)| view).collect(),
            entries: vec![entry],
            total_ticks,
        })
    }

    /// Where `position_ticks` falls; `None` past the end.
    #[must_use]
    pub fn place_at(&self, position_ticks: u64) -> Option<TimelinePlace> {
        for (entry_index, entry) in self.entries.iter().enumerate() {
            if entry.muted || entry.pass_length_ticks == 0 {
                continue;
            }
            let end_ticks: u64 = entry.start_ticks + entry.length_ticks();
            if position_ticks < entry.start_ticks || position_ticks >= end_ticks {
                continue;
            }
            let into_entry_ticks: u64 = position_ticks - entry.start_ticks;
            // ticks ÷ ticks/pass → whole passes before this one.
            let pass_index: u64 = into_entry_ticks / entry.pass_length_ticks;
            let mut into_pass_ticks: u64 = into_entry_ticks % entry.pass_length_ticks;
            for (bar_index, bar) in entry.bars.iter().enumerate() {
                if into_pass_ticks < bar.length_ticks {
                    return Some(TimelinePlace {
                        entry_index,
                        pass_number: u32::try_from(pass_index + 1).unwrap_or(u32::MAX),
                        bar_index,
                        offset_ticks: into_pass_ticks,
                    });
                }
                into_pass_ticks -= bar.length_ticks;
            }
        }
        None
    }

    /// Ticks from the song's start to the start of a bar of an entry's
    /// first pass.
    #[must_use]
    pub fn bar_start_ticks(&self, entry_index: usize, bar_index: usize) -> Option<u64> {
        let entry: &EntryView = self.entries.get(entry_index)?;
        let into_ticks: u64 = entry
            .bars
            .iter()
            .take(bar_index)
            .map(|bar: &BarView| bar.length_ticks)
            .sum();
        Some(entry.start_ticks + into_ticks)
    }
}

/// milli-quarters/min × ticks/q ÷ ticks/beat → milli-beats/min.
fn milli_beats_per_minute(section: &Section) -> u64 {
    milli_beats_of(section, section.tempo())
}

/// A tempo in the beats of the section's meter: milli-quarters/min ×
/// ticks/q ÷ ticks/beat → milli-beats/min.
pub(crate) fn milli_beats_of(section: &Section, tempo: Tempo) -> u64 {
    tempo.milli_quarters_per_minute() * TICKS_PER_QUARTER_NOTE
        / section.time_signature().beat_length().ticks().max(1)
}

/// The tempo mark above each bar: the lead line's marks where they start
/// and, on the first bar where none starts, the tempo the view plays at.
/// Repeat groups are written out in the line, so a mark in a repeat is on
/// every pass.
fn tempo_marks_by_bar(section: &Section, bar_count: usize) -> Vec<Option<TempoMarkView>> {
    let mut marks: Vec<Option<TempoMarkView>> = vec![None; bar_count];
    for mark in section.tempo_marks() {
        let Some(slot) = usize::try_from(mark.bar_index())
            .ok()
            .and_then(|bar_index: usize| marks.get_mut(bar_index))
        else {
            continue;
        };
        *slot = Some(match mark.kind() {
            TempoMarkKind::Step { tempo } => TempoMarkView {
                milli_beats_per_minute: milli_beats_of(section, tempo),
                ramp: None,
            },
            TempoMarkKind::Ramp {
                start,
                end,
                bar_count,
            } => TempoMarkView {
                milli_beats_per_minute: milli_beats_of(section, start),
                ramp: Some(TempoRampView {
                    end_milli_beats_per_minute: milli_beats_of(section, end),
                    // A ramp's bars are a few within one section; a u32
                    // always fits a usize on the 64-bit machines the
                    // program runs on, so the fallback is never taken.
                    bar_count: usize::try_from(bar_count).unwrap_or(usize::MAX),
                }),
            },
        });
    }
    if let Some(first) = marks.first_mut()
        && first.is_none()
    {
        *first = Some(TempoMarkView {
            milli_beats_per_minute: milli_beats_per_minute(section),
            ramp: None,
        });
    }
    marks
}

/// The marks of the track's dynamics line, each in the bar it starts in.
/// Repeat groups are written out in the line, so a mark in a repeat is on
/// every pass.
fn add_dynamics(bars: &mut [BarView], track_index: usize, line: &Line, bar_meters: &BarMeters) {
    for bar in bars.iter_mut() {
        if let Some(track_bar) = bar.tracks.get_mut(track_index) {
            track_bar.has_dynamics = true;
        }
    }
    for line_element in line.elements() {
        let Some(ElementContents::Dynamic(mark)) = line_element.contents() else {
            continue;
        };
        let (bar_index, offset_ticks): (usize, u64) =
            bar_meters.bar_at(line_element.element().start().ticks());
        if let Some(track_bar) = bars
            .get_mut(bar_index)
            .and_then(|bar: &mut BarView| bar.tracks.get_mut(track_index))
        {
            track_bar.dynamics.push(DynamicView {
                offset_ticks,
                length_ticks: line_element.element().length().ticks(),
                mark: *mark,
            });
        }
    }
}

/// Each voice track's cue lines in `section`, bar by bar, line 1 first,
/// with each cue's symbol from its definition. Repeat groups are written
/// out in the lines, so a cue in a repeat is in every pass's bar.
fn add_cue_lines(
    bars: &mut [BarView],
    section: &Section,
    tracks: &[(&Track, TrackView)],
    definitions: &[CueDefinition],
) {
    let bar_meters: &BarMeters = section.bar_meters();
    for (track_index, (track, _)) in tracks.iter().enumerate() {
        let mut lines: Vec<(CueLineNumber, &Line)> = section
            .lines()
            .iter()
            .filter(|line: &&Line| line.track_name() == track.name())
            .filter_map(|line: &Line| match line.role() {
                LineRole::CueLine(number) => Some((number, line)),
                _ => None,
            })
            .collect();
        lines.sort_by_key(|(number, _)| *number);
        for (number, line) in lines {
            for bar in bars.iter_mut() {
                if let Some(track_bar) = bar.tracks.get_mut(track_index) {
                    track_bar.cue_lines.push(CueLineBarView {
                        number: number.value(),
                        elements: Vec::new(),
                    });
                }
            }
            for (line_element_index, line_element) in line.elements().iter().enumerate() {
                let (bar_index, offset_ticks): (usize, u64) =
                    bar_meters.bar_at(line_element.element().start().ticks());
                let Some(cue_line) = bars
                    .get_mut(bar_index)
                    .and_then(|bar: &mut BarView| bar.tracks.get_mut(track_index))
                    .and_then(|track_bar: &mut TrackBarView| track_bar.cue_lines.last_mut())
                else {
                    continue;
                };
                cue_line.elements.push(cue_element_view(
                    line_element,
                    (line_element_index, offset_ticks),
                    definitions,
                ));
            }
        }
    }
}

fn cue_element_view(
    line_element: &LineElement,
    (line_element_index, offset_ticks): (usize, u64),
    definitions: &[CueDefinition],
) -> CueElementView {
    cue_view_of(
        line_element.element().length().ticks(),
        line_element.contents(),
        (line_element_index, offset_ticks),
        definitions,
    )
}

/// The cue line's views of a work copy, bar by bar, while one of its bars
/// is held over full in the editor.
#[must_use]
pub fn cue_work_views(definitions: &[CueDefinition], work: &WorkLine) -> Vec<Vec<CueElementView>> {
    let mut line_element_index: usize = 0;
    work.bars
        .iter()
        .map(|bar| {
            let mut offset_ticks: u64 = 0;
            bar.iter()
                .map(|element| {
                    let contents: Option<&ElementContents> = match &element.written.sound {
                        WrittenSound::Plays(contents) => Some(contents),
                        WrittenSound::Rest | WrittenSound::FromSource => None,
                    };
                    let view: CueElementView = cue_view_of(
                        element.written.length_ticks,
                        contents,
                        (line_element_index, offset_ticks),
                        definitions,
                    );
                    line_element_index += 1;
                    offset_ticks += element.written.length_ticks;
                    view
                })
                .collect()
        })
        .collect()
}

fn cue_view_of(
    length_ticks: u64,
    contents: Option<&ElementContents>,
    (line_element_index, offset_ticks): (usize, u64),
    definitions: &[CueDefinition],
) -> CueElementView {
    let plain: Option<NoteValue> = NoteValue::from_ticks(length_ticks);
    // A triplet note plays 2/3 of its written value: written = played × 3/2.
    let triplet_value: Option<NoteValue> =
        if plain.is_none() && (length_ticks * 3).is_multiple_of(2) {
            NoteValue::from_ticks(length_ticks * 3 / 2)
        } else {
            None
        };
    let cue: Option<CueView> = match contents {
        Some(ElementContents::Cue(placed)) => {
            // The song refuses a cue whose definition is missing, so a
            // placed cue always finds its symbol.
            definitions
                .iter()
                .find(|definition: &&CueDefinition| definition.name() == placed.name())
                .map(|definition: &CueDefinition| CueView {
                    name: placed.name().to_string(),
                    glyph_name: definition.symbol().glyph_name().to_string(),
                    value: match placed.send() {
                        CueSend::ControlChange { value, .. } => Some(value.value()),
                        CueSend::ProgramChange { program } => Some(program.value()),
                        CueSend::Transport(_) => None,
                    },
                })
        }
        _ => None,
    };
    CueElementView {
        offset_ticks,
        length_ticks,
        value: plain.or(triplet_value),
        triplet: triplet_value.is_some(),
        cue,
        line_element_index,
    }
}

/// The song's voice tracks, each with its view.
fn voice_tracks(song: &Song) -> Vec<(&Track, TrackView)> {
    song.tracks()
        .iter()
        .filter_map(|track: &Track| match track.kind() {
            TrackKind::Voice {
                voice,
                clef,
                lead,
                notes,
                ..
            } => Some((
                track,
                TrackView {
                    name: track.name().to_string(),
                    voice: *voice,
                    clef: *clef,
                    lead: *lead,
                    midi_notes: *notes == vocabulary::song::TrackNotes::MidiNote,
                },
            )),
            TrackKind::ClockAndTransport => None,
        })
        .collect()
}

/// Marks the bars where each voice track's line is written `%`, read from
/// the song `text`. A lead bar written `%` shows no chord symbol, as print
/// does: the sign already says the same chords play again.
fn mark_bars_again(
    entry: &mut EntryView,
    tracks: &[(&Track, TrackView)],
    source: &SongSource,
    text: &str,
) {
    for (track_index, (track, view)) in tracks.iter().enumerate() {
        let Some(written) = line_source(source, &entry.section_name, track.name()) else {
            continue;
        };
        // A song that loads always has its bars readable; where they are
        // not, `bars_as_composed` already says why, and nothing is marked.
        let Ok(layout) = bar_layout(&bars_texts(&parts_of(text, written))) else {
            continue;
        };
        for (bar_index, bar) in entry.bars.iter_mut().enumerate() {
            if !layout.is_bar_again(bar_index) {
                continue;
            }
            if let Some(track_bar) = bar.tracks.get_mut(track_index) {
                track_bar.bar_again = true;
            }
            if view.lead {
                bar.chords.clear();
            }
        }
    }
}

/// The bars of `section` as composed in the song `text`.
fn composed_bars_of(
    song: &Song,
    source: &SongSource,
    text: &str,
    section: &Section,
) -> BarsAsComposed {
    let played_bar_count: usize = usize::try_from(section.bar_count()).unwrap_or(usize::MAX);
    match source.section(section.name()) {
        Some(written) => bars_as_composed(song, text, written, played_bar_count),
        None => BarsAsComposed::Unreadable {
            reason: format!(
                "section \"{}\" was not found in the song text",
                section.name()
            ),
        },
    }
}

/// The view of `section` as the entry `written` plays it, or as composed
/// when no entry is given.
// One entry's view, built field by field in one pass over its tracks; split
// up, the bars being filled would be handed between functions.
#[allow(clippy::too_many_lines)]
fn entry_view(
    written: Option<&EntrySource>,
    section: &Section,
    tracks: &[(&Track, TrackView)],
    numeral_standard: NumeralStandard,
    start_ticks: u64,
    bars_as_composed: BarsAsComposed,
) -> EntryView {
    let key: Option<Key> = section.key();
    let bar_meters: &BarMeters = section.bar_meters();
    let bar_count: usize = usize::try_from(section.bar_count()).unwrap_or(0);
    let lead_harmony: Vec<BarHarmony> = tracks
        .iter()
        .find(|(_, view)| view.lead)
        .and_then(|(track, _)| harmony_line(section, track.name()))
        .map_or_else(Vec::new, |line: &Line| harmony_of_line(line, bar_meters));
    let tempo_marks: Vec<Option<TempoMarkView>> = tempo_marks_by_bar(section, bar_count);
    let mut bars: Vec<BarView> = (0..bar_count)
        .map(|bar_index: usize| BarView {
            meter: bar_meters.meter_of_bar(bar_index),
            length_ticks: bar_meters.bar_length_ticks(bar_index),
            chords: lead_harmony
                .get(bar_index)
                .map_or_else(Vec::new, |bar| chord_views(bar, key, numeral_standard)),
            tracks: vec![TrackBarView::default(); tracks.len()],
            tempo_mark: tempo_marks.get(bar_index).copied().flatten(),
            meter_pattern: bar_meters
                .pattern_starts()
                .iter()
                .rev()
                .find(|(start, _)| *start == bar_index)
                .map(|(_, pattern)| pattern.clone()),
        })
        .collect();
    for (track_index, (track, _)) in tracks.iter().enumerate() {
        let source: Option<&Line> = section.lines().iter().find(|line: &&Line| {
            line.track_name() == track.name()
                && line.role() == LineRole::SampleSource(VoiceLayerNumber::FIRST)
        });
        let source_harmony: Vec<BarHarmony> =
            source.map_or_else(Vec::new, |line: &Line| harmony_of_line(line, bar_meters));
        if let Some(dynamics) = section.lines().iter().find(|line: &&Line| {
            line.track_name() == track.name() && line.role() == LineRole::Dynamics
        }) {
            add_dynamics(&mut bars, track_index, dynamics, bar_meters);
        }
        let Some(line) = section.lines().iter().find(|line: &&Line| {
            line.track_name() == track.name()
                && line.role() == LineRole::VoiceLayer(VoiceLayerNumber::FIRST)
        }) else {
            continue;
        };
        let pitched: bool = matches!(
            track.kind(),
            TrackKind::Voice {
                notes: TrackNotes::Pitched,
                ..
            }
        );
        // A chord numeral is placed where the line that wrote it places
        // it: the line's own, or its sample source's.
        let speller: Speller = Speller {
            key,
            numeral_standard,
            place: line.chord_place(),
        };
        let source_speller: Speller = Speller {
            key,
            numeral_standard,
            place: source.and_then(Line::chord_place),
        };
        for (line_element_index, line_element) in line.elements().iter().enumerate() {
            let (bar_index, offset_ticks): (usize, u64) =
                bar_meters.bar_at(line_element.element().start().ticks());
            let Some(bar) = bars.get_mut(bar_index) else {
                continue;
            };
            let from_source_contents: Option<&ElementContents> = source_harmony
                .get(bar_index)
                .and_then(|harmony: &BarHarmony| harmony.at(offset_ticks));
            let mut element: ElementView = element_view(
                line_element,
                line_element_index,
                offset_ticks,
                from_source_contents,
                &speller,
                &source_speller,
            );
            element.non_diatonic = non_diatonic_flags(&element.pitches, key, pitched);
            if let Some(track_bar) = bar.tracks.get_mut(track_index) {
                track_bar.has_line = true;
                track_bar.elements.push(element);
            }
        }
        if let Some(source_line) = source {
            for (bar_index, bar) in bars.iter_mut().enumerate() {
                if let Some(track_bar) = bar.tracks.get_mut(track_index) {
                    track_bar.sampled = true;
                    track_bar.source =
                        source_views(source_line, bar_meters, bar_index, &source_speller);
                }
            }
        }
    }
    EntryView {
        section_name: section.name().to_string(),
        repeat_count: section.repeat_count(),
        muted: false,
        count_in: section.count_in(),
        key,
        section_key: section.own_key(),
        key_written_on_entry: written.is_some_and(|written: &EntrySource| {
            matches!(written.key_choice, EntryKeyChoice::SectionKeyOverride(_))
        }),
        meter: Some(section.time_signature()),
        meter_sign: section.meter_sign(),
        milli_beats_per_minute: milli_beats_per_minute(section),
        tempo_written_on_entry: written
            .is_some_and(|written: &EntrySource| written.tempo_words.is_some()),
        section_tempo_words: None,
        bars,
        bars_as_composed,
        start_ticks,
        pass_length_ticks: section.length_ticks(),
    }
}

/// The line the track's chords come from: its sample source when its line
/// is uncoupled, else its first voice layer.
#[must_use]
pub fn harmony_line<'a>(section: &'a Section, track_name: &str) -> Option<&'a Line> {
    let of_role = |role: LineRole| {
        section
            .lines()
            .iter()
            .find(move |line: &&Line| line.track_name() == track_name && line.role() == role)
    };
    of_role(LineRole::SampleSource(VoiceLayerNumber::FIRST))
        .or_else(|| of_role(LineRole::VoiceLayer(VoiceLayerNumber::FIRST)))
}

fn chord_views(
    bar: &BarHarmony,
    key: Option<Key>,
    numeral_standard: NumeralStandard,
) -> Vec<ChordView> {
    bar.changes
        .iter()
        .filter_map(|change| {
            let (symbol, numeral): (String, String) = match (&change.contents, key) {
                (ElementContents::Chord(voiced), Some(key)) => (
                    voiced_chord_symbol(*voiced, key, numeral_standard),
                    numeral_text(voiced.chord()),
                ),
                (ElementContents::ChordWithNotes { chord, .. }, Some(key)) => (
                    chord_symbol(*chord, key, numeral_standard),
                    numeral_text(*chord),
                ),
                _ => return None,
            };
            Some(ChordView {
                offset_ticks: change.offset_ticks,
                symbol,
                numeral,
            })
        })
        .collect()
}

/// What turns an element's contents into written pitches and words.
struct Speller {
    key: Option<Key>,
    numeral_standard: NumeralStandard,
    /// Where the line places its chord numerals; a pitched line always has
    /// one (the song file refuses a chord on any other).
    place: Option<ChordPlace>,
}

impl Speller {
    fn pitches_and_label(&self, contents: &ElementContents) -> (Vec<Pitch>, String) {
        let names = |pitches: &[Pitch]| -> String {
            pitches
                .iter()
                .map(|pitch: &Pitch| format!("{}{}", note_name_text(pitch.name()), pitch.octave()))
                .collect::<Vec<String>>()
                .join(" ")
        };
        match (contents, self.key) {
            (ElementContents::Chord(voiced), Some(key)) => (
                self.place
                    .and_then(|place: ChordPlace| {
                        sounding_chord(*voiced, place, self.numeral_standard).ok()
                    })
                    .unwrap_or_default(),
                voiced_chord_symbol(*voiced, key, self.numeral_standard),
            ),
            (ElementContents::ChordWithNotes { chord, notes }, Some(key)) => (
                notes.clone(),
                chord_symbol(*chord, key, self.numeral_standard),
            ),
            (ElementContents::Notes(notes), _) => (notes.clone(), names(notes)),
            (ElementContents::Cue(placed), _) => (Vec::new(), placed.label()),
            // Chords without a key, levels: no notes, so the spelling is not used.
            (other, _) => (
                Vec::new(),
                crate::line_text::contents_text(other, crate::line_text::NoteSpelling::NoteNames)
                    .unwrap_or_else(|error| error.to_string()),
            ),
        }
    }
}

fn element_view(
    line_element: &LineElement,
    line_element_index: usize,
    offset_ticks: u64,
    from_source: Option<&ElementContents>,
    speller: &Speller,
    source_speller: &Speller,
) -> ElementView {
    let element = line_element.element();
    let rest: bool = element.kind() == ElementKind::Rest;
    // What it plays, and the speller of the line that wrote it.
    let contents: Option<(&ElementContents, &Speller)> = if rest {
        None
    } else {
        line_element
            .contents()
            .map(|contents: &ElementContents| (contents, speller))
            .or(from_source.map(|contents: &ElementContents| (contents, source_speller)))
    };
    let (pitches, label): (Vec<Pitch>, String) = contents.map_or_else(
        || (Vec::new(), String::new()),
        |(contents, by): (&ElementContents, &Speller)| by.pitches_and_label(contents),
    );
    let shift: i8 = line_element.octave_shift_octaves();
    let pitches: Vec<Pitch> = pitches
        .into_iter()
        .map(|pitch: Pitch| Pitch::new(pitch.name(), pitch.octave().saturating_add(shift)))
        .collect();
    let length_ticks: u64 = element.length().ticks();
    let plain: Option<NoteValue> = NoteValue::from_ticks(length_ticks);
    // A triplet note plays 2/3 of its written value: written = played × 3/2.
    let triplet_value: Option<NoteValue> =
        if plain.is_none() && (length_ticks * 3).is_multiple_of(2) {
            NoteValue::from_ticks(length_ticks * 3 / 2)
        } else {
            None
        };
    ElementView {
        offset_ticks,
        length_ticks,
        rest,
        from_source: !rest && line_element.contents().is_none(),
        pitches,
        octave_shift_octaves: shift,
        octave_sign_written: line_element.octave_sign_written(),
        chord_shift_octaves: chord_shift_octaves(
            contents.map(|(contents, _): (&ElementContents, &Speller)| contents),
        ),
        label,
        value: plain.or(triplet_value),
        triplet: triplet_value.is_some(),
        marks: element.marks(),
        tied_to_next: element.tied_to_next(),
        line_element_index,
        over: false,
        non_diatonic: Vec::new(),
    }
}

/// A chord's own octave shift (`[+P8]` 1, `[-P8]` -1); 0 for anything else.
fn chord_shift_octaves(contents: Option<&ElementContents>) -> i8 {
    match contents {
        Some(ElementContents::Chord(voiced)) => voiced.octave_shift_octaves(),
        _ => 0,
    }
}

/// Whether each pitch is outside the scale of `key`, on a pitched track.
fn non_diatonic_flags(pitches: &[Pitch], key: Option<Key>, pitched: bool) -> Vec<bool> {
    pitches
        .iter()
        .map(|pitch: &Pitch| {
            let Some(key) = key.filter(|_| pitched) else {
                return false;
            };
            // Any octave of the tonic will do: the scale repeats each octave.
            Interval::between(Pitch::new(key.tonic(), pitch.octave()), *pitch)
                .is_ok_and(|interval: Interval| !interval.is_diatonic(key.mode()))
        })
        .collect()
}

/// Views of a work copy of `track`'s line in `section` (a line held in the
/// editor while a bar is over full), bar by bar: what the staff shows in
/// place of the line as read. Elements past a bar's end are marked `over`.
#[must_use]
pub fn work_views(
    section: &Section,
    track: &Track,
    numeral_standard: NumeralStandard,
    work: &WorkLine,
) -> Vec<Vec<ElementView>> {
    let line: Option<&Line> = section.lines().iter().find(|line: &&Line| {
        line.track_name() == track.name()
            && line.role() == LineRole::VoiceLayer(VoiceLayerNumber::FIRST)
    });
    let speller: Speller = Speller {
        key: section.key(),
        numeral_standard,
        place: line.and_then(Line::chord_place),
    };
    let pitched: bool = matches!(
        track.kind(),
        TrackKind::Voice {
            notes: TrackNotes::Pitched,
            ..
        }
    );
    let mut index: usize = 0;
    work.bars
        .iter()
        .enumerate()
        .map(|(bar_index, bar)| {
            let length_ticks: u64 = work.bar_lengths_ticks.get(bar_index).copied().unwrap_or(0);
            let mut offset_ticks: u64 = 0;
            bar.iter()
                .map(|element: &WorkElement| {
                    let written: &WrittenElement = &element.written;
                    let rest: bool = written.sound == WrittenSound::Rest;
                    let (pitches, label): (Vec<Pitch>, String) = match &written.sound {
                        WrittenSound::Plays(contents) => speller.pitches_and_label(contents),
                        WrittenSound::Rest | WrittenSound::FromSource => {
                            (Vec::new(), String::new())
                        }
                    };
                    let pitches: Vec<Pitch> = pitches
                        .into_iter()
                        .map(|pitch: Pitch| {
                            Pitch::new(
                                pitch.name(),
                                pitch.octave().saturating_add(written.octave_shift_octaves),
                            )
                        })
                        .collect();
                    let view: ElementView = ElementView {
                        offset_ticks,
                        length_ticks: written.length_ticks,
                        rest,
                        from_source: written.sound == WrittenSound::FromSource,
                        non_diatonic: non_diatonic_flags(&pitches, section.key(), pitched),
                        pitches,
                        octave_shift_octaves: written.octave_shift_octaves,
                        // A work copy keeps only the octave in force; its
                        // signs are drawn where the octave changes.
                        octave_sign_written: false,
                        chord_shift_octaves: match &written.sound {
                            WrittenSound::Plays(contents) => chord_shift_octaves(Some(contents)),
                            WrittenSound::Rest | WrittenSound::FromSource => 0,
                        },
                        label,
                        value: NoteValue::from_ticks(written.length_ticks),
                        triplet: false,
                        marks: written.marks,
                        tied_to_next: written.tied_to_next,
                        line_element_index: index,
                        over: offset_ticks + written.length_ticks > length_ticks,
                    };
                    offset_ticks += written.length_ticks;
                    index += 1;
                    view
                })
                .collect()
        })
        .collect()
}

fn source_views(
    source: &Line,
    bar_meters: &BarMeters,
    bar_index: usize,
    speller: &Speller,
) -> Vec<SourceView> {
    let starts: Vec<(u64, &LineElement)> = source
        .elements()
        .iter()
        .filter_map(|line_element: &LineElement| {
            let (index, offset_ticks): (usize, u64) =
                bar_meters.bar_at(line_element.element().start().ticks());
            (index == bar_index).then_some((offset_ticks, line_element))
        })
        .collect();
    starts
        .iter()
        .map(|(offset_ticks, line_element)| SourceView {
            offset_ticks: *offset_ticks,
            length_ticks: line_element.element().length().ticks(),
            label: line_element
                .contents()
                .map_or_else(String::new, |contents| {
                    speller.pitches_and_label(contents).1
                }),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_document::read_song;

    const DEMO: &str = include_str!("../../../songs_canonical/composer/composer_demo.song");
    const TEMPO_MARKS: &str =
        include_str!("../../../songs_canonical/timeline/tempo_mark_views.song");

    #[test]
    fn a_chords_own_octave_shift_is_in_its_view() {
        const SHIFTS: &str =
            include_str!("../../../songs_canonical/timeline/chord_shift_views.song");
        let song: Song = read_song("chord_shift_views.song", SHIFTS).unwrap();
        let timeline: Timeline = Timeline::build(&song, &SongSource::read(SHIFTS), SHIFTS);
        let entry: &EntryView = &timeline.entries[0];
        let first = |bar: usize, track: usize| -> &ElementView {
            &entry.bars[bar].tracks[track].elements[0]
        };
        // Keys: I, V[+P8], IV[-P8].
        assert_eq!(
            (0..3)
                .map(|bar| first(bar, 0).chord_shift_octaves)
                .collect::<Vec<i8>>(),
            vec![0, 1, -1]
        );
        // Melody: +8va in bars 1 and 2, loco in bar 3; notes have no chord
        // shift.
        assert_eq!(
            (0..3)
                .map(|bar| (
                    first(bar, 1).octave_shift_octaves,
                    first(bar, 1).chord_shift_octaves
                ))
                .collect::<Vec<(i8, i8)>>(),
            vec![(1, 0), (1, 0), (0, 0)]
        );
    }

    #[test]
    fn each_tracks_cue_lines_are_in_its_bars_with_their_symbols() {
        const CUE_LINES: &str =
            include_str!("../../../songs_canonical/timeline/cue_line_views.song");
        let song: Song = read_song("cue_line_views.song", CUE_LINES).unwrap();
        let timeline: Timeline = Timeline::build(&song, &SongSource::read(CUE_LINES), CUE_LINES);
        let entry: &EntryView = &timeline.entries[0];
        // Bar 1, cue line 1 first though written second.
        let lines: &[CueLineBarView] = &entry.bars[0].tracks[0].cue_lines;
        assert_eq!(
            lines.iter().map(|line| line.number).collect::<Vec<u8>>(),
            vec![1, 2]
        );
        let cues = |line: &CueLineBarView| -> Vec<Option<(String, String, Option<u8>)>> {
            line.elements
                .iter()
                .map(|element: &CueElementView| {
                    element
                        .cue
                        .as_ref()
                        .map(|cue| (cue.name.clone(), cue.glyph_name.clone(), cue.value))
                })
                .collect()
        };
        let lpf = |value: u8| {
            Some((
                String::from("LPF"),
                String::from("fad-filter-lowpass"),
                Some(value),
            ))
        };
        assert_eq!(
            cues(&lines[0]),
            vec![
                lpf(64),
                Some((String::from("start"), String::from("fad-play"), None)),
                None
            ]
        );
        // The program change sends the definition's number.
        assert_eq!(
            cues(&lines[1]),
            vec![
                Some((
                    String::from("program"),
                    String::from("fad-preset-a"),
                    Some(3)
                )),
                None
            ]
        );
        assert_eq!(lines[0].elements[1].offset_ticks, TICKS_PER_QUARTER_NOTE);
        // Bar 2 is played twice; both passes carry the cue.
        for bar in &entry.bars[1..3] {
            assert_eq!(cues(&bar.tracks[0].cue_lines[0]), vec![lpf(30)]);
        }
    }

    #[test]
    fn bars_written_again_carry_the_sign() {
        const BAR_AGAIN: &str =
            include_str!("../../../songs_canonical/timeline/bar_again_views.song");
        let song: Song = read_song("bar_again_views.song", BAR_AGAIN).unwrap();
        let timeline: Timeline = Timeline::build(&song, &SongSource::read(BAR_AGAIN), BAR_AGAIN);
        let bars: &[BarView] = &timeline.entries[0].bars;
        let marked = |track: usize| -> Vec<bool> {
            bars.iter()
                .map(|bar: &BarView| bar.tracks[track].bar_again)
                .collect()
        };
        assert_eq!(marked(0), vec![false, true, false, true]);
        assert_eq!(marked(1), vec![false, false, true, true]);
        // The bars still play their notes: bar 2 of the keys plays I.
        assert_eq!(bars[1].tracks[0].elements.len(), 1);
        // No chord symbol over a lead bar written `%`.
        let chord_counts: Vec<usize> = bars.iter().map(|bar: &BarView| bar.chords.len()).collect();
        assert_eq!(chord_counts, vec![1, 0, 2, 0]);
    }

    #[test]
    fn bars_carry_their_tempo_marks() {
        let song: Song = read_song("tempo_mark_views.song", TEMPO_MARKS).unwrap();
        let timeline: Timeline =
            Timeline::build(&song, &SongSource::read(TEMPO_MARKS), TEMPO_MARKS);
        let marks = |entry: usize| -> Vec<Option<TempoMarkView>> {
            timeline.entries[entry]
                .bars
                .iter()
                .map(|bar: &BarView| bar.tempo_mark)
                .collect()
        };
        let step = |milli_beats_per_minute: u64| -> Option<TempoMarkView> {
            Some(TempoMarkView {
                milli_beats_per_minute,
                ramp: None,
            })
        };
        // The first bar shows the entry's own 90, not the section's 100;
        // bar 3 its change to 120.
        assert_eq!(marks(0), vec![step(90_000), None, step(120_000), None]);
        // In 6/8 the beats are dotted quarters: 60 and the ramp to 80 over
        // two bars, as written.
        assert_eq!(
            marks(1),
            vec![
                step(60_000),
                Some(TempoMarkView {
                    milli_beats_per_minute: 60_000,
                    ramp: Some(TempoRampView {
                        end_milli_beats_per_minute: 80_000,
                        bar_count: 2,
                    }),
                }),
                None,
                None,
            ]
        );
    }

    #[test]
    fn entries_carry_their_key_and_chords() {
        let song: Song = read_song("composer_demo.song", DEMO).unwrap();
        let timeline: Timeline = Timeline::build(&song, &SongSource::read(DEMO), DEMO);
        let names: Vec<&str> = timeline
            .entries
            .iter()
            .map(|entry| entry.section_name.as_str())
            .collect();
        assert_eq!(
            names,
            vec!["Count-in", "Verse", "Chorus", "Bridge", "Verse"]
        );
        let verse: &EntryView = &timeline.entries[1];
        assert_eq!(verse.bars.len(), 4);
        let symbols: Vec<&str> = verse
            .bars
            .iter()
            .map(|bar| bar.chords[0].symbol.as_str())
            .collect();
        assert_eq!(symbols, vec!["C", "Am", "Dm7", "G7"]);
        // The chorus plays in D major, so its IV is G.
        assert_eq!(timeline.entries[2].bars[0].chords[0].symbol, "G");
        // The bridge's chords come from its sample source.
        assert_eq!(timeline.entries[3].bars[1].chords[1].symbol, "G");
        let bridge_keys: &TrackBarView = &timeline.entries[3].bars[0].tracks[0];
        assert!(bridge_keys.elements[0].from_source);
        assert_eq!(bridge_keys.elements[0].label, "Am");
        // Count-in 1 bar, then the verse twice: 4 + 32 quarters.
        let quarter_ticks: u64 = TICKS_PER_QUARTER_NOTE;
        assert_eq!(timeline.entries[2].start_ticks, (4 + 32) * quarter_ticks);
        let place: TimelinePlace = timeline.place_at((4 + 16 + 5) * quarter_ticks).unwrap();
        assert_eq!(
            (place.entry_index, place.pass_number, place.bar_index),
            (1, 2, 1)
        );
    }
}
