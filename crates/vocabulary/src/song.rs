//! The song as a composition (docs/Architecture/Song Notation.md, section
//! 5, and D-11): tracks with a type and a clef, sections, and for each
//! track in a section a line of elements carrying what they play. A song
//! names no port, channel or device; those belong to a studio
//! configuration.
//!
//! Every constructor refuses what the notation refuses, so a `Song` that
//! exists is a well-formed one.

use std::fmt;

use crate::bar_meters::BarMeters;
use crate::beat_grouping::{BeatGrouping, BeatGroupingError};
use crate::cue::{CueDefinition, PlacedCue};
use crate::dynamics::DynamicMark;
use crate::key::Key;
use crate::modifier::Modifiers;
use crate::numeral_standard::NumeralStandard;
use crate::pitch::{Accidental, NoteLetter, NoteName, Pitch};
use crate::rhythm_pattern::{
    ElementKind, RhythmElement, RhythmPatternError, check_elements_fill_bars,
};
use crate::roman_chord::{RomanChord, VoicedChord};
use crate::tempo::Tempo;
use crate::tempo_mark::{TempoMark, TempoMarkKind};
use crate::time_signature::{MeterSign, TimeSignature};
use crate::transposition::Transposition;

/// A count-in section is one or two bars (EFS-2.7).
pub const MAX_COUNT_IN_BARS: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceKind {
    /// Several notes at once: chords and notes.
    Poly,
    /// One note at a time.
    Mono,
}

/// What a voice track's notes are (Song Notation, section 5, `notes`).
/// Every voice track says which; nothing can tell them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackNotes {
    /// Music: named notes and chord numerals, transposed by every key
    /// override.
    Pitched,
    /// MIDI notes the receiver uses (a gate, a sample): written as note
    /// names and never transposed.
    MidiNote,
}

impl TrackNotes {
    /// As written in the files: `pitched`, `midi_note`.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            TrackNotes::Pitched => "pitched",
            TrackNotes::MidiNote => "midi_note",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clef {
    Treble,
    Bass,
    Alto,
    Tenor,
    Percussion,
    /// Treble and bass braced.
    Grand,
}

impl Clef {
    /// The pitch of the staff's middle line: B4 in treble, D3 in bass, C4
    /// in alto, A3 in tenor. A grand staff's middle is middle C, between its
    /// two staves. A percussion staff takes the treble clef's positions, as
    /// drum notation does.
    #[must_use]
    pub fn middle_of_staff(self) -> Pitch {
        let (letter, octave): (NoteLetter, i8) = match self {
            Clef::Treble | Clef::Percussion => (NoteLetter::B, 4),
            Clef::Bass => (NoteLetter::D, 3),
            Clef::Alto | Clef::Grand => (NoteLetter::C, 4),
            Clef::Tenor => (NoteLetter::A, 3),
        };
        Pitch::new(NoteName::new(letter, Accidental::Natural), octave)
    }

    /// The octave of the clef's floor: a chord's lowest note takes the
    /// lowest place its letter has in this octave (Song Notation, section
    /// 4, "Where a chord is placed"): treble C4, alto C3, tenor C3, bass
    /// C2, grand C4. A percussion staff takes the treble positions.
    #[must_use]
    pub const fn floor_octave(self) -> i8 {
        match self {
            Clef::Treble | Clef::Percussion | Clef::Grand => 4,
            Clef::Alto | Clef::Tenor => 3,
            Clef::Bass => 2,
        }
    }

    /// `name` where the clef places a chord's lowest note: in the floor's
    /// octave, which runs from the floor's C to the B above it by letter.
    #[must_use]
    pub const fn placed(self, name: NoteName) -> Pitch {
        Pitch::new(name, self.floor_octave())
    }
}

/// Where a line's chord numerals sound (Song Notation, section 4): placed
/// by the track's clef in the key the section is composed in, then moved
/// with the line's notes as the entry transposes the section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordPlace {
    pub clef: Clef,
    /// The key the section is composed in.
    pub own_key: Key,
    /// From the section's key to the key the entry plays it in.
    pub transposition: Transposition,
}

impl ChordPlace {
    /// Where the chords of a line placed by `clef` sound when an entry
    /// plays a section composed in `own_key` in `entry_key`, of either mode.
    #[must_use]
    pub fn new(clef: Clef, own_key: Key, entry_key: Key) -> ChordPlace {
        ChordPlace {
            clef,
            own_key,
            transposition: Transposition::between(own_key, entry_key),
        }
    }
}

/// Which voice layer of its track a line is: 1, 2, 3 and so on (Song
/// Notation, section 5). A voice track's layers are independent rhythmic
/// lines on one instrument: they share the track's port and channel and
/// are drawn on its staff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VoiceLayerNumber(u8);

impl VoiceLayerNumber {
    /// The layer a line is when it names none.
    pub const FIRST: VoiceLayerNumber = VoiceLayerNumber(1);

    /// # Errors
    ///
    /// When the number is 0: layers are counted from 1.
    pub fn new(number: u8) -> Result<VoiceLayerNumber, SongError> {
        if number == 0 {
            return Err(SongError::VoiceLayerZero);
        }
        Ok(VoiceLayerNumber(number))
    }

    #[must_use]
    pub fn value(self) -> u8 {
        self.0
    }
}

/// A name given to one voice layer of a track, e.g. layer 2 "Inner". A
/// layer without a name is called by its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLayerName {
    number: VoiceLayerNumber,
    name: String,
}

impl VoiceLayerName {
    /// # Errors
    ///
    /// When the name is empty.
    pub fn new(number: VoiceLayerNumber, name: &str) -> Result<VoiceLayerName, SongError> {
        if name.trim().is_empty() {
            return Err(SongError::EmptyName {
                what: "voice layer",
            });
        }
        Ok(VoiceLayerName {
            number,
            name: name.to_string(),
        })
    }

    #[must_use]
    pub fn number(&self) -> VoiceLayerNumber {
        self.number
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Which cue line of its voice track a line is: 1, 2, 3 and so on
/// (`Cue_Spec.md`, section 2). Cues of one track sent at one instant go in
/// the order of these numbers, line 1 first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CueLineNumber(u8);

impl CueLineNumber {
    /// The cue line a line is when `cue_line` names no number.
    pub const FIRST: CueLineNumber = CueLineNumber(1);

    /// # Errors
    ///
    /// When the number is 0: cue lines are counted from 1.
    pub fn new(number: u8) -> Result<CueLineNumber, SongError> {
        if number == 0 {
            return Err(SongError::CueLineZero);
        }
        Ok(CueLineNumber(number))
    }

    #[must_use]
    pub fn value(self) -> u8 {
        self.0
    }
}

/// What a line does for its track. A section holds at most one line per
/// track and role. More roles (the decorating streams of
/// `docs/Concept/concept_idea.md`) are to come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineRole {
    /// One of a voice track's layers.
    VoiceLayer(VoiceLayerNumber),
    /// One of a voice track's cue lines, placing cues from the song's
    /// `cue_definitions` (`Cue_Spec.md`, section 2).
    CueLine(CueLineNumber),
    /// The chords or notes a voice layer's rhythm line takes what it plays
    /// from (Song Notation, section 5, "Sample sources and uncoupled
    /// lines"). Its elements carry contents and no lengths of their own: the
    /// elements of a bar share the bar evenly. It plays nothing itself.
    SampleSource(VoiceLayerNumber),
    /// The loudness of a voice track's elements, in rhythm notation (Song
    /// Notation, section 5, "Dynamics, in rhythm notation"). One per track
    /// in a section; it covers all the track's voice layers.
    Dynamics,
}

impl fmt::Display for LineRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LineRole::VoiceLayer(number) => write!(f, "voice layer {}", number.value()),
            LineRole::CueLine(number) => write!(f, "cue line {}", number.value()),
            LineRole::Dynamics => write!(f, "dynamics"),
            LineRole::SampleSource(number) => {
                write!(f, "sample source of voice layer {}", number.value())
            }
        }
    }
}

/// Names given to voice layers: each number and each name at most once, and
/// a mono voice has only layer 1.
fn check_voice_layer_names(
    track_name: &str,
    voice: VoiceKind,
    names: &[VoiceLayerName],
) -> Result<(), SongError> {
    for (index, named) in names.iter().enumerate() {
        if voice == VoiceKind::Mono && named.number() != VoiceLayerNumber::FIRST {
            return Err(SongError::VoiceLayerOnMonoVoice {
                track_name: track_name.to_string(),
                number: named.number().value(),
            });
        }
        if names[..index].iter().any(|earlier: &VoiceLayerName| {
            earlier.number() == named.number() || earlier.name() == named.name()
        }) {
            return Err(SongError::VoiceLayerNamedTwice {
                track_name: track_name.to_string(),
                number: named.number().value(),
                name: named.name().to_string(),
            });
        }
    }
    Ok(())
}

/// What a track is and can do (Song Notation, section 5). The later types
/// (musician voice, automation control) are not here yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackKind {
    Voice {
        voice: VoiceKind,
        notes: TrackNotes,
        clef: Clef,
        /// The song's harmony track: the chord symbols show its chords.
        lead: bool,
        /// Names given to some of its voice layers; a layer without one is
        /// called by its number.
        voice_layer_names: Vec<VoiceLayerName>,
    },
    /// Timing Clock and Stop; has a port and no channel.
    ClockAndTransport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    name: String,
    kind: TrackKind,
}

impl Track {
    /// # Errors
    ///
    /// When the name is empty, or the voice layer names repeat a number or
    /// a name, or name a layer above 1 on a mono voice.
    pub fn new(name: &str, kind: TrackKind) -> Result<Track, SongError> {
        if name.trim().is_empty() {
            return Err(SongError::EmptyName { what: "track" });
        }
        if let TrackKind::Voice {
            voice,
            voice_layer_names,
            ..
        } = &kind
        {
            check_voice_layer_names(name, *voice, voice_layer_names)?;
        }
        Ok(Track {
            name: name.to_string(),
            kind,
        })
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn kind(&self) -> &TrackKind {
        &self.kind
    }

    /// What a voice layer of this track is called: its given name, or
    /// else its number ("2"). Not a voice track: the number.
    #[must_use]
    pub fn voice_layer_display_name(&self, number: VoiceLayerNumber) -> String {
        let given: Option<&VoiceLayerName> = match &self.kind {
            TrackKind::Voice {
                voice_layer_names, ..
            } => voice_layer_names
                .iter()
                .find(|named: &&VoiceLayerName| named.number() == number),
            TrackKind::ClockAndTransport => None,
        };
        given.map_or_else(
            || number.value().to_string(),
            |named| named.name().to_string(),
        )
    }
}

/// What a sounding element carries (Song Notation, section 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElementContents {
    /// A chord by its numeral, placed by the clef, with what its brackets
    /// say: an inversion, an open voicing, an octave shift (`ii7`,
    /// `V7[1stInversion drop2 +P8]`).
    Chord(VoicedChord),
    /// Notes, written out, as the entry plays them.
    Notes(Vec<Pitch>),
    /// A chord with its own voicing, its notes as the entry plays them.
    ChordWithNotes {
        chord: RomanChord,
        notes: Vec<Pitch>,
    },
    /// A level, crescendo or diminuendo on a dynamics line.
    Dynamic(DynamicMark),
    /// A cue on a voice track's cue line.
    Cue(PlacedCue),
}

/// A rhythm element with what it carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineElement {
    element: RhythmElement,
    contents: Option<ElementContents>,
    /// The octave annotation in force at the element (`+8va` is 1, `-8va` is
    /// -1, `loco` and none are 0): every pitch it plays moves this many
    /// octaves (Song Notation, section 4).
    octave_shift_octaves: i8,
    /// An octave sign (`+8va`, `-8va`, `loco`) is written just before the
    /// element; the staff draws it there, even where it changes nothing.
    octave_sign_written: bool,
}

impl LineElement {
    /// # Errors
    ///
    /// When a rest carries contents.
    pub fn new(
        element: RhythmElement,
        contents: Option<ElementContents>,
    ) -> Result<LineElement, SongError> {
        if element.kind() == ElementKind::Rest && contents.is_some() {
            return Err(SongError::ContentsOnRest {
                start_ticks: element.start().ticks(),
            });
        }
        Ok(LineElement {
            element,
            contents,
            octave_shift_octaves: 0,
            octave_sign_written: false,
        })
    }

    /// The element with an octave sign written just before it.
    #[must_use]
    pub fn with_octave_sign_written(mut self, octave_sign_written: bool) -> LineElement {
        self.octave_sign_written = octave_sign_written;
        self
    }

    /// Whether an octave sign is written just before the element.
    #[must_use]
    pub const fn octave_sign_written(&self) -> bool {
        self.octave_sign_written
    }

    /// The element under an octave annotation.
    #[must_use]
    pub fn with_octave_shift_octaves(mut self, octave_shift_octaves: i8) -> LineElement {
        self.octave_shift_octaves = octave_shift_octaves;
        self
    }

    /// Octaves every pitch of the element moves, from `+8va`, `-8va` or `loco`.
    #[must_use]
    pub const fn octave_shift_octaves(&self) -> i8 {
        self.octave_shift_octaves
    }

    #[must_use]
    pub fn element(&self) -> &RhythmElement {
        &self.element
    }

    #[must_use]
    pub fn contents(&self) -> Option<&ElementContents> {
        self.contents.as_ref()
    }
}

/// One line of a track across the bars of a section: its rhythm and what
/// each element plays, in the line's role for the track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    track_name: String,
    role: LineRole,
    bar_count: u32,
    elements: Vec<LineElement>,
    /// Tempo marks, in bar order; only the lead track's first voice layer
    /// has any.
    tempo_marks: Vec<TempoMark>,
    /// Where its chord numerals sound, and how the entry transposes its
    /// notes; `None` on a line whose notes are not pitched.
    chord_place: Option<ChordPlace>,
}

impl Line {
    /// Makes the line of `track` in `role` for `bar_count` bars, refusing
    /// elements that do not fill whole bars and contents the track cannot
    /// play.
    ///
    /// # Errors
    ///
    /// When the elements do not tile the bars; when a track that takes no
    /// line is given one; when the role does not suit the track (layer 2 on
    /// a mono voice); or when a sounding element's contents do not fit the
    /// line (a chord on a mono voice, a note on a cue line, a cue on a
    /// voice layer, nothing on a voice).
    pub fn new(
        track: &Track,
        role: LineRole,
        bar_meters: impl Into<BarMeters>,
        bar_count: u32,
        elements: Vec<LineElement>,
    ) -> Result<Line, SongError> {
        let bar_meters: BarMeters = bar_meters.into();
        let rhythm: Vec<RhythmElement> = elements
            .iter()
            .map(|line_element: &LineElement| *line_element.element())
            .collect();
        check_elements_fill_bars(
            &format!("line of track {:?}", track.name()),
            &bar_meters,
            bar_count,
            &rhythm,
        )
        .map_err(SongError::Rhythm)?;
        check_role(track, role)?;
        for line_element in &elements {
            match (role, line_element.element().kind()) {
                (LineRole::SampleSource(_), ElementKind::Rest) => {
                    return Err(SongError::RestInSampleSource {
                        track_name: track.name().to_string(),
                        start_ticks: line_element.element().start().ticks(),
                    });
                }
                // A rhythm element with no contents takes them from the
                // sample source; the section checks that one exists.
                (LineRole::VoiceLayer(_), ElementKind::Sounding)
                    if line_element.contents().is_none()
                        && matches!(track.kind(), TrackKind::Voice { .. }) => {}
                (LineRole::Dynamics, ElementKind::Sounding) => {
                    if !matches!(line_element.contents(), Some(ElementContents::Dynamic(_))) {
                        return Err(SongError::DynamicsNeedsAMark {
                            track_name: track.name().to_string(),
                            start_ticks: line_element.element().start().ticks(),
                        });
                    }
                }
                (LineRole::CueLine(_), ElementKind::Sounding) => {
                    if !matches!(line_element.contents(), Some(ElementContents::Cue(_))) {
                        return Err(SongError::CueLineNeedsACue {
                            track_name: track.name().to_string(),
                            start_ticks: line_element.element().start().ticks(),
                        });
                    }
                }
                (_, ElementKind::Sounding) => check_contents(track, line_element)?,
                (_, ElementKind::Rest) => {}
            }
        }
        if role == LineRole::Dynamics {
            check_ramps_have_targets(track, &elements)?;
        }
        Ok(Line {
            track_name: track.name().to_string(),
            role,
            bar_count,
            elements,
            tempo_marks: Vec::new(),
            chord_place: None,
        })
    }

    /// The line with where its chord numerals sound and how the entry
    /// transposes it.
    #[must_use]
    pub fn with_chord_place(self, chord_place: Option<ChordPlace>) -> Line {
        Line {
            chord_place,
            ..self
        }
    }

    /// Where the line's chord numerals sound, and how the entry transposes
    /// its notes; `None` on a line whose notes are not pitched.
    #[must_use]
    pub fn chord_place(&self) -> Option<ChordPlace> {
        self.chord_place
    }

    /// The line with tempo marks, in bar order.
    ///
    /// # Errors
    ///
    /// When a mark is in a bar the line does not have, a ramp does not
    /// finish inside the line, or a mark is in a bar a ramp covers.
    pub fn with_tempo_marks(self, tempo_marks: Vec<TempoMark>) -> Result<Line, SongError> {
        for (index, mark) in tempo_marks.iter().enumerate() {
            if let TempoMarkKind::Ramp { bar_count, .. } = mark.kind()
                && mark.end_bar_index() > self.bar_count
            {
                return Err(SongError::TempoRampPastSectionEnd {
                    bar_number: mark.bar_index() + 1,
                    ramp_bar_count: bar_count,
                    bars_left: self.bar_count.saturating_sub(mark.bar_index()),
                });
            }
            if let Some(ramp) = tempo_marks[..index].iter().find(|earlier: &&TempoMark| {
                matches!(earlier.kind(), TempoMarkKind::Ramp { .. })
                    && mark.bar_index() < earlier.end_bar_index()
            }) {
                return Err(SongError::TempoMarkInsideRamp {
                    bar_number: mark.bar_index() + 1,
                    ramp_bar_number: ramp.bar_index() + 1,
                });
            }
        }
        Ok(Line {
            tempo_marks,
            ..self
        })
    }

    #[must_use]
    pub fn tempo_marks(&self) -> &[TempoMark] {
        &self.tempo_marks
    }

    #[must_use]
    pub fn track_name(&self) -> &str {
        &self.track_name
    }

    #[must_use]
    pub fn role(&self) -> LineRole {
        self.role
    }

    #[must_use]
    pub fn bar_count(&self) -> u32 {
        self.bar_count
    }

    #[must_use]
    pub fn elements(&self) -> &[LineElement] {
        &self.elements
    }
}

/// The role against the kind of track: voice layers (only layer 1 on a mono
/// voice), sample sources, dynamics and cue lines on a voice track, and no
/// line at all on the clock and transport track.
fn check_role(track: &Track, role: LineRole) -> Result<(), SongError> {
    match (track.kind(), role) {
        (TrackKind::ClockAndTransport, _) => Err(SongError::LineOnClockTrack {
            track_name: track.name().to_string(),
        }),
        (
            TrackKind::Voice {
                voice: VoiceKind::Mono,
                ..
            },
            LineRole::VoiceLayer(number) | LineRole::SampleSource(number),
        ) if number != VoiceLayerNumber::FIRST => Err(SongError::VoiceLayerOnMonoVoice {
            track_name: track.name().to_string(),
            number: number.value(),
        }),
        (TrackKind::Voice { .. }, _) => Ok(()),
    }
}

/// A crescendo or diminuendo ends where the next level begins, which may be
/// bars later (`r` stretches in between do not change that). One with no
/// level written after it, or followed directly by another crescendo or
/// diminuendo, is refused (Song Notation, section 8, "Decided for the marks
/// and the dynamics line").
fn check_ramps_have_targets(track: &Track, elements: &[LineElement]) -> Result<(), SongError> {
    let mut open_ramp_ticks: Option<u64> = None;
    for line_element in elements {
        let Some(ElementContents::Dynamic(mark)) = line_element.contents() else {
            continue;
        };
        if let Some(start_ticks) = open_ramp_ticks
            && mark.is_ramp()
        {
            return Err(SongError::DynamicRampWithoutTarget {
                track_name: track.name().to_string(),
                start_ticks,
            });
        }
        open_ramp_ticks = if mark.is_ramp() {
            Some(line_element.element().start().ticks())
        } else {
            None
        };
    }
    match open_ramp_ticks {
        Some(start_ticks) => Err(SongError::DynamicRampWithoutTarget {
            track_name: track.name().to_string(),
            start_ticks,
        }),
        None => Ok(()),
    }
}

/// One sounding element's contents against the kind of track.
fn check_contents(track: &Track, line_element: &LineElement) -> Result<(), SongError> {
    let start_ticks: u64 = line_element.element().start().ticks();
    let wrong = |why: &'static str| SongError::ContentsNotAllowed {
        track_name: track.name().to_string(),
        start_ticks,
        why,
    };
    match (track.kind(), line_element.contents()) {
        (TrackKind::Voice { .. }, None) => Err(SongError::ElementWithoutContents {
            track_name: track.name().to_string(),
            start_ticks,
        }),
        // The clock and transport track is refused for the whole line.
        (TrackKind::ClockAndTransport, _) => Ok(()),
        (TrackKind::Voice { voice, notes, .. }, Some(contents)) => match (voice, contents) {
            (_, ElementContents::Cue(_)) => Err(wrong(
                "a cue belongs on a cue line, e.g. line \"Keys\" cue_line | \"start\":w |",
            )),
            (_, ElementContents::Dynamic(_)) => Err(wrong(
                "a level or crescendo belongs on a dynamics line, e.g. line \"Keys\" dynamics | p:w | f |",
            )),
            (VoiceKind::Mono, ElementContents::Notes(notes)) if notes.len() == 1 => Ok(()),
            (VoiceKind::Mono, _) => Err(wrong(
                "a mono voice plays one note at a time; write a single note such as C2",
            )),
            (_, ElementContents::Chord(_) | ElementContents::ChordWithNotes { .. })
                if *notes == TrackNotes::MidiNote =>
            {
                Err(wrong(
                    "its notes are midi_note, so a chord numeral means nothing to it; write the \
                 notes, e.g. C4",
                ))
            }
            (
                VoiceKind::Poly,
                ElementContents::Notes(notes) | ElementContents::ChordWithNotes { notes, .. },
            ) if notes.is_empty() => Err(wrong("write at least one note in the brackets")),
            (VoiceKind::Poly, _) => Ok(()),
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    name: String,
    count_in: bool,
    repeat_count: u32,
    /// The key in effect, written or carried on; `None` until a key is
    /// given (a count-in section needs none).
    key: Option<Key>,
    /// The key the section writes itself, which its notes are composed in;
    /// `None` for the count-in, which takes the song's.
    own_key: Option<Key>,
    /// The meter of every bar: the section's `meter`, changed from a bar on
    /// by the meter marks of its lead line.
    bar_meters: BarMeters,
    /// How the pulses of an irregular bar are grouped (`grouping 2+2+3`);
    /// `None` when the song writes none. It changes nothing played.
    beat_grouping: Option<BeatGrouping>,
    /// Whether its meter is drawn as numbers or as C or ¢ (`meter C`,
    /// `meter CC`). It changes nothing played.
    meter_sign: MeterSign,
    tempo: Tempo,
    lines: Vec<Line>,
    /// What the entry that plays it changes from the section as composed;
    /// none for the section as composed.
    modifiers: Modifiers,
}

impl Section {
    /// # Errors
    ///
    /// When the name is empty; the repeat count is 0; there are no lines;
    /// the lines differ in length (Song Notation, polymeter is deferred);
    /// two lines are for one track in one role; a count-in section is longer than two
    /// bars; or a line carries a chord and no key is in effect.
    #[allow(clippy::too_many_arguments)] // one value per thing a section states
    pub fn new(
        name: &str,
        count_in: bool,
        repeat_count: u32,
        key: Option<Key>,
        bar_meters: impl Into<BarMeters>,
        tempo: Tempo,
        lines: Vec<Line>,
    ) -> Result<Section, SongError> {
        let bar_meters: BarMeters = bar_meters.into();
        if name.trim().is_empty() {
            return Err(SongError::EmptyName { what: "section" });
        }
        if repeat_count == 0 {
            return Err(SongError::RepeatCountZero {
                section_name: name.to_string(),
            });
        }
        let Some(first) = lines.first() else {
            return Err(SongError::SectionWithoutLines {
                section_name: name.to_string(),
            });
        };
        let bar_count: u32 = first.bar_count();
        for (index, line) in lines.iter().enumerate() {
            if line.bar_count() != bar_count {
                return Err(SongError::LinesOfDifferentLength {
                    section_name: name.to_string(),
                    track_name: line.track_name().to_string(),
                    bar_count: line.bar_count(),
                    expected_bar_count: bar_count,
                });
            }
            if lines[..index].iter().any(|earlier: &Line| {
                earlier.track_name() == line.track_name() && earlier.role() == line.role()
            }) {
                return Err(SongError::TwoLinesForOneRole {
                    section_name: name.to_string(),
                    track_name: line.track_name().to_string(),
                    role: line.role(),
                });
            }
        }
        check_sample_sources(name, &lines)?;
        if count_in && bar_count > MAX_COUNT_IN_BARS {
            return Err(SongError::CountInTooLong {
                section_name: name.to_string(),
                bar_count,
            });
        }
        if key.is_none() && lines.iter().any(line_has_chord) {
            return Err(SongError::ChordsWithoutKey {
                section_name: name.to_string(),
            });
        }
        Ok(Section {
            name: name.to_string(),
            count_in,
            repeat_count,
            key,
            own_key: None,
            bar_meters,
            beat_grouping: None,
            meter_sign: MeterSign::Numbers,
            tempo,
            lines,
            // Built as composed; an entry's modifiers are added by
            // `with_modifiers`.
            modifiers: Modifiers::none(),
        })
    }

    /// The section as an entry plays it, with the entry's modifiers.
    #[must_use]
    pub fn with_modifiers(self, modifiers: Modifiers) -> Section {
        Section { modifiers, ..self }
    }

    /// What the entry that plays it changes from the section as composed.
    #[must_use]
    pub fn modifiers(&self) -> &Modifiers {
        &self.modifiers
    }

    /// The section with a beat grouping for its meter.
    ///
    /// # Errors
    ///
    /// When the groups do not add up to the pulses in the section's bar.
    pub fn with_beat_grouping(self, group_pulses: Vec<u8>) -> Result<Section, SongError> {
        let beat_grouping: BeatGrouping = BeatGrouping::new(group_pulses, self.bar_meters.first())
            .map_err(|error: BeatGroupingError| SongError::BeatGrouping {
                section_name: self.name.clone(),
                error,
            })?;
        Ok(Section {
            beat_grouping: Some(beat_grouping),
            ..self
        })
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn count_in(&self) -> bool {
        self.count_in
    }

    #[must_use]
    pub fn repeat_count(&self) -> u32 {
        self.repeat_count
    }

    /// The same section played `repeat_count` times: a section written again
    /// by name in a song (Song Notation, section 5, "Sections").
    ///
    /// # Errors
    ///
    /// When the repeat count is 0; a section that plays is played at least once.
    pub fn played_again(&self, repeat_count: u32) -> Result<Section, SongError> {
        if repeat_count == 0 {
            return Err(SongError::RepeatCountZero {
                section_name: self.name.clone(),
            });
        }
        Ok(Section {
            repeat_count,
            ..self.clone()
        })
    }

    #[must_use]
    pub fn key(&self) -> Option<Key> {
        self.key
    }

    /// The section with the key it writes itself.
    #[must_use]
    pub fn with_own_key(self, own_key: Option<Key>) -> Section {
        Section { own_key, ..self }
    }

    /// The key the section writes itself; `key` is the one it plays in.
    #[must_use]
    pub fn own_key(&self) -> Option<Key> {
        self.own_key
    }

    /// The meter of the first bar. Every meter of a section has the same
    /// beat, so this is the meter whose beat the section's tempo counts.
    #[must_use]
    pub fn time_signature(&self) -> TimeSignature {
        self.bar_meters.first()
    }

    /// The meter of each bar of the section.
    #[must_use]
    pub fn bar_meters(&self) -> &BarMeters {
        &self.bar_meters
    }

    /// The length of one play of the section, in ticks.
    #[must_use]
    pub fn length_ticks(&self) -> u64 {
        self.bar_meters.length_ticks(self.bar_count())
    }

    #[must_use]
    pub fn beat_grouping(&self) -> Option<&BeatGrouping> {
        self.beat_grouping.as_ref()
    }

    /// The section with its meter drawn as `sign`.
    #[must_use]
    pub fn with_meter_sign(self, meter_sign: MeterSign) -> Section {
        Section { meter_sign, ..self }
    }

    /// Whether its meter is drawn as numbers, or as C or ¢.
    #[must_use]
    pub fn meter_sign(&self) -> MeterSign {
        self.meter_sign
    }

    #[must_use]
    pub fn tempo(&self) -> Tempo {
        self.tempo
    }

    #[must_use]
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The tempo marks of the section, in bar order: those of the lead
    /// track's first voice layer, which is the only line that has any.
    #[must_use]
    pub fn tempo_marks(&self) -> &[TempoMark] {
        self.lines
            .iter()
            .map(Line::tempo_marks)
            .find(|marks: &&[TempoMark]| !marks.is_empty())
            .unwrap_or(&[])
    }

    /// The tempo in force at the end of the section's last bar: what a
    /// following section that writes no tempo carries on.
    #[must_use]
    pub fn end_tempo(&self) -> Tempo {
        self.tempo_marks()
            .last()
            .map_or(self.tempo, TempoMark::end_tempo)
    }

    /// The section's length in bars, once (not counting repeats).
    #[must_use]
    pub fn bar_count(&self) -> u32 {
        self.lines.first().map_or(0, Line::bar_count)
    }
}

/// Each sample source needs the rhythm line of its voice layer, and each
/// rhythm element that writes no contents needs a sample source: a source
/// plays nothing alone, and a rhythm with nothing to take is a mistake the
/// song says so (Song Notation, section 5).
fn check_sample_sources(section_name: &str, lines: &[Line]) -> Result<(), SongError> {
    for line in lines {
        match line.role() {
            LineRole::SampleSource(number) => {
                let has_rhythm: bool = lines.iter().any(|other: &Line| {
                    other.track_name() == line.track_name()
                        && other.role() == LineRole::VoiceLayer(number)
                });
                if !has_rhythm {
                    return Err(SongError::SampleSourceWithoutRhythm {
                        section_name: section_name.to_string(),
                        track_name: line.track_name().to_string(),
                        number: number.value(),
                    });
                }
            }
            LineRole::VoiceLayer(number) => {
                let takes_from_source: bool = line.elements().iter().any(|line_element| {
                    line_element.element().kind() == ElementKind::Sounding
                        && line_element.contents().is_none()
                });
                let has_source: bool = lines.iter().any(|other: &Line| {
                    other.track_name() == line.track_name()
                        && other.role() == LineRole::SampleSource(number)
                });
                if takes_from_source && !has_source {
                    return Err(SongError::RhythmWithoutSampleSource {
                        section_name: section_name.to_string(),
                        track_name: line.track_name().to_string(),
                        number: number.value(),
                    });
                }
            }
            LineRole::CueLine(_) | LineRole::Dynamics => {}
        }
    }
    Ok(())
}

fn line_has_chord(line: &Line) -> bool {
    line.elements().iter().any(|line_element: &LineElement| {
        matches!(
            line_element.contents(),
            Some(ElementContents::Chord(_) | ElementContents::ChordWithNotes { .. })
        )
    })
}

/// Every defined cue a line places is in `cue_definitions`.
fn check_placed_cues_are_defined(
    cue_definitions: &[CueDefinition],
    composed_sections: &[Section],
) -> Result<(), SongError> {
    for line in composed_sections.iter().flat_map(Section::lines) {
        for line_element in line.elements() {
            let Some(ElementContents::Cue(placed)) = line_element.contents() else {
                continue;
            };
            let name: &str = placed.name();
            if !cue_definitions
                .iter()
                .any(|definition: &CueDefinition| definition.name() == name)
            {
                return Err(SongError::UnknownCue {
                    track_name: line.track_name().to_string(),
                    cue_name: name.to_string(),
                });
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    name: String,
    tracks: Vec<Track>,
    /// The sections that play, in play order, each as its entry plays it.
    sections: Vec<Section>,
    /// Every section as composed, in the order the song writes them, played
    /// by an entry or not: what the editor shows and writes into.
    composed_sections: Vec<Section>,
    /// How the song counts its chord numerals in a minor key: every song
    /// declares it with `chord_numeral_standard` (Song Notation, section 5).
    numeral_standard: NumeralStandard,
    /// The song's `cue_definitions`, in the order written; any cue line
    /// may place any of them.
    cue_definitions: Vec<CueDefinition>,
}

impl Song {
    /// `sections` are those that play, as their entries play them;
    /// `composed_sections` are every section as composed.
    ///
    /// # Errors
    ///
    /// When the name is empty; track names repeat; there is not exactly one
    /// clock and transport track; there are voice tracks and not exactly
    /// one is lead; there are no sections; a count-in section is not the
    /// first; a line is for a track the song lacks; a section has no line
    /// for a track that is not allowed to rest; a cue name is defined twice;
    /// or a line places a cue that is not defined.
    pub fn new(
        name: &str,
        numeral_standard: NumeralStandard,
        tracks: Vec<Track>,
        cue_definitions: Vec<CueDefinition>,
        (sections, composed_sections): (Vec<Section>, Vec<Section>),
    ) -> Result<Song, SongError> {
        if name.trim().is_empty() {
            return Err(SongError::EmptyName { what: "song" });
        }
        for (index, definition) in cue_definitions.iter().enumerate() {
            if cue_definitions[..index]
                .iter()
                .any(|earlier: &CueDefinition| earlier.name() == definition.name())
            {
                return Err(SongError::CueDefinedTwice {
                    cue_name: definition.name().to_string(),
                });
            }
        }
        check_placed_cues_are_defined(&cue_definitions, &composed_sections)?;
        for (index, track) in tracks.iter().enumerate() {
            if tracks[..index]
                .iter()
                .any(|earlier: &Track| earlier.name() == track.name())
            {
                return Err(SongError::DuplicateTrackName {
                    track_name: track.name().to_string(),
                });
            }
        }
        let clock_tracks: usize = tracks
            .iter()
            .filter(|track: &&Track| matches!(track.kind(), TrackKind::ClockAndTransport))
            .count();
        if clock_tracks != 1 {
            return Err(SongError::ClockAndTransportTracks {
                found: clock_tracks,
            });
        }
        let voice_tracks: usize = tracks
            .iter()
            .filter(|track: &&Track| matches!(track.kind(), TrackKind::Voice { .. }))
            .count();
        let lead_tracks: usize = tracks
            .iter()
            .filter(|track: &&Track| matches!(track.kind(), TrackKind::Voice { lead: true, .. }))
            .count();
        if voice_tracks > 0 && lead_tracks != 1 {
            return Err(SongError::LeadTracks { found: lead_tracks });
        }
        if sections.is_empty() {
            return Err(SongError::NoSections);
        }
        for (index, section) in sections.iter().enumerate() {
            if section.count_in() && index > 0 {
                return Err(SongError::CountInNotFirst {
                    section_name: section.name().to_string(),
                });
            }
            for line in section.lines() {
                if !tracks
                    .iter()
                    .any(|track: &Track| track.name() == line.track_name())
                {
                    return Err(SongError::LineForUnknownTrack {
                        section_name: section.name().to_string(),
                        track_name: line.track_name().to_string(),
                    });
                }
            }
        }
        Ok(Song {
            name: name.to_string(),
            tracks,
            sections,
            composed_sections,
            numeral_standard,
            cue_definitions,
        })
    }

    /// The song's `cue_definitions`, in the order written.
    #[must_use]
    pub fn cue_definitions(&self) -> &[CueDefinition] {
        &self.cue_definitions
    }

    /// The cue definition named `name`.
    #[must_use]
    pub fn cue_definition(&self, name: &str) -> Option<&CueDefinition> {
        self.cue_definitions
            .iter()
            .find(|definition: &&CueDefinition| definition.name() == name)
    }

    /// Every section as composed, in the order the song writes them.
    #[must_use]
    pub fn composed_sections(&self) -> &[Section] {
        &self.composed_sections
    }

    /// The section named `name` as composed.
    #[must_use]
    pub fn composed_section(&self, name: &str) -> Option<&Section> {
        self.composed_sections
            .iter()
            .find(|section: &&Section| section.name() == name)
    }

    /// What the song declared with `chord_numeral_standard`.
    #[must_use]
    pub fn numeral_standard(&self) -> NumeralStandard {
        self.numeral_standard
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    #[must_use]
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SongError {
    EmptyName {
        what: &'static str,
    },
    DuplicateTrackName {
        track_name: String,
    },
    ClockAndTransportTracks {
        found: usize,
    },
    TempoRampPastSectionEnd {
        bar_number: u32,
        ramp_bar_count: u32,
        bars_left: u32,
    },
    TempoMarkInsideRamp {
        bar_number: u32,
        ramp_bar_number: u32,
    },
    LeadTracks {
        found: usize,
    },
    NoSections,
    CountInNotFirst {
        section_name: String,
    },
    CountInTooLong {
        section_name: String,
        bar_count: u32,
    },
    RepeatCountZero {
        section_name: String,
    },
    SectionWithoutLines {
        section_name: String,
    },
    LinesOfDifferentLength {
        section_name: String,
        track_name: String,
        bar_count: u32,
        expected_bar_count: u32,
    },
    TwoLinesForOneRole {
        section_name: String,
        track_name: String,
        role: LineRole,
    },
    VoiceLayerZero,
    VoiceLayerOnMonoVoice {
        track_name: String,
        number: u8,
    },
    VoiceLayerNamedTwice {
        track_name: String,
        number: u8,
        name: String,
    },
    CueLineZero,
    LineForUnknownTrack {
        section_name: String,
        track_name: String,
    },
    LineOnClockTrack {
        track_name: String,
    },
    BeatGrouping {
        section_name: String,
        error: BeatGroupingError,
    },
    ChordsWithoutKey {
        section_name: String,
    },
    ContentsOnRest {
        start_ticks: u64,
    },
    ElementWithoutContents {
        track_name: String,
        start_ticks: u64,
    },
    ContentsNotAllowed {
        track_name: String,
        start_ticks: u64,
        why: &'static str,
    },
    UnknownCue {
        track_name: String,
        cue_name: String,
    },
    CueDefinedTwice {
        cue_name: String,
    },
    RestInSampleSource {
        track_name: String,
        start_ticks: u64,
    },
    DynamicsNeedsAMark {
        track_name: String,
        start_ticks: u64,
    },
    CueLineNeedsACue {
        track_name: String,
        start_ticks: u64,
    },
    DynamicRampWithoutTarget {
        track_name: String,
        start_ticks: u64,
    },
    SampleSourceWithoutRhythm {
        section_name: String,
        track_name: String,
        number: u8,
    },
    RhythmWithoutSampleSource {
        section_name: String,
        track_name: String,
        number: u8,
    },
    Rhythm(RhythmPatternError),
}

// One message per error variant; splitting them would only scatter the wording.
#[allow(clippy::too_many_lines)]
impl fmt::Display for SongError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SongError::EmptyName { what } => write!(f, "a {what} has no name. Give it one"),
            SongError::DuplicateTrackName { track_name } => write!(
                f,
                "two tracks are named {track_name:?}. Give each track its own name"
            ),
            SongError::ClockAndTransportTracks { found } => write!(
                f,
                "the song has {found} clock and transport tracks. It needs exactly 1: \
                 add a track with type clock_and_transport"
            ),
            SongError::TempoRampPastSectionEnd {
                bar_number,
                ramp_bar_count,
                bars_left,
            } => write!(
                f,
                "bar {bar_number}: the tempo ramp runs {ramp_bar_count} bars but the section has \
                 {bars_left} left from here. Shorten the ramp or move it earlier"
            ),
            SongError::TempoMarkInsideRamp {
                bar_number,
                ramp_bar_number,
            } => write!(
                f,
                "bar {bar_number}: a tempo mark in a bar the ramp from bar {ramp_bar_number} \
                 covers. Remove the mark, or shorten the ramp to end before this bar"
            ),
            SongError::LeadTracks { found } => write!(
                f,
                "{found} voice tracks are marked lead. Exactly 1 must be: write lead \
                 under the voice track that is the song's harmony track"
            ),
            SongError::NoSections => write!(f, "the song has no sections. Add a section"),
            SongError::CountInNotFirst { section_name } => write!(
                f,
                "section {section_name:?} is a count-in but is not the first section. \
                 Only the first section can be the count-in"
            ),
            SongError::CountInTooLong {
                section_name,
                bar_count,
            } => write!(
                f,
                "the count-in section {section_name:?} is {bar_count} bars. A count-in is \
                 1 or {MAX_COUNT_IN_BARS} bars"
            ),
            SongError::RepeatCountZero { section_name } => write!(
                f,
                "section {section_name:?} repeats 0 times. Use repeat 1 or more"
            ),
            SongError::SectionWithoutLines { section_name } => write!(
                f,
                "section {section_name:?} has no lines. Add a line for at least one track"
            ),
            SongError::LinesOfDifferentLength {
                section_name,
                track_name,
                bar_count,
                expected_bar_count,
            } => write!(
                f,
                "section {section_name:?}: the line for {track_name:?} has {bar_count} bars \
                 but the lines before it have {expected_bar_count}. All lines of a section \
                 must have the same number of bars"
            ),
            SongError::TwoLinesForOneRole {
                section_name,
                track_name,
                role,
            } => match role {
                LineRole::VoiceLayer(number) => write!(
                    f,
                    "section {section_name:?} has two lines for {track_name:?} voice layer {}. \
                     Keep one, or give the other its own number: voice_layer {}",
                    number.value(),
                    number.value().saturating_add(1)
                ),
                LineRole::CueLine(number) => write!(
                    f,
                    "section {section_name:?} has two lines for {track_name:?} cue line {}. \
                     Keep one, or give the other its own number: cue_line {}",
                    number.value(),
                    number.value().saturating_add(1)
                ),
                LineRole::SampleSource(number) => write!(
                    f,
                    "section {section_name:?} has two sample_source lines for {track_name:?} \
                     voice layer {}. Keep one",
                    number.value()
                ),
                LineRole::Dynamics => write!(
                    f,
                    "section {section_name:?} has two dynamics lines for {track_name:?}. Keep \
                     one: it covers all the track's voice layers"
                ),
            },
            SongError::VoiceLayerZero => write!(
                f,
                "voice layers are counted from 1. Write voice_layer 1, 2, 3 ..."
            ),
            SongError::VoiceLayerOnMonoVoice { track_name, number } => write!(
                f,
                "{track_name:?} is a mono voice, so it has only voice layer 1, not {number}. \
                 Make it type poly_voice, or give the line its own track"
            ),
            SongError::VoiceLayerNamedTwice {
                track_name,
                number,
                name,
            } => write!(
                f,
                "track {track_name:?}: voice layer {number} \"{name}\" repeats a number or a \
                 name given above it. Give each layer its own number and name"
            ),
            SongError::CueLineZero => write!(
                f,
                "cue lines are counted from 1. Write cue_line 1, 2, 3 ..."
            ),
            SongError::LineForUnknownTrack {
                section_name,
                track_name,
            } => write!(
                f,
                "section {section_name:?} has a line for {track_name:?}, which is not a \
                 track of the song. Declare the track first, or fix the name"
            ),
            SongError::LineOnClockTrack { track_name } => write!(
                f,
                "{track_name:?} is the clock and transport track, which takes no line. \
                 Place start and stop on a cue line of a voice track, e.g. line \"Keys\" \
                 cue_line | \"start\":w |"
            ),
            SongError::BeatGrouping {
                section_name,
                error,
            } => write!(f, "section {section_name:?}: {error}"),
            SongError::ChordsWithoutKey { section_name } => write!(
                f,
                "section {section_name:?} has chords but no key. Add key to the section, \
                 e.g. key C major"
            ),
            SongError::ContentsOnRest { start_ticks } => write!(
                f,
                "the rest at {start_ticks} ticks from the line's start carries something. \
                 Only a note can; take the part after the colon off"
            ),
            SongError::ElementWithoutContents {
                track_name,
                start_ticks,
            } => write!(
                f,
                "track {track_name:?}: the note at {start_ticks} ticks from the line's \
                 start carries nothing. Write a colon and what it plays, e.g. q:C2"
            ),
            SongError::ContentsNotAllowed {
                track_name,
                start_ticks,
                why,
            } => write!(
                f,
                "track {track_name:?}: the note at {start_ticks} ticks from the line's \
                 start cannot carry that: {why}"
            ),
            SongError::UnknownCue {
                track_name,
                cue_name,
            } => write!(
                f,
                "line {track_name:?}: there is no cue named {cue_name:?}. Define it under \
                 cue_definitions, e.g. cue \"{cue_name}\" start"
            ),
            SongError::CueDefinedTwice { cue_name } => write!(
                f,
                "the cue \"{cue_name}\" is defined twice. Give each cue its own name"
            ),
            SongError::RestInSampleSource { track_name, .. } => write!(
                f,
                "track {track_name:?}: a sample_source line holds chords or notes, not rests. \
                 Put the rests on the rhythm line below it, e.g. r:q"
            ),
            SongError::DynamicsNeedsAMark { track_name, .. } => write!(
                f,
                "track {track_name:?}: a dynamics line holds levels (pp, p, mp, mf, f, ff), \
                 < and >, and r for no change"
            ),
            SongError::CueLineNeedsACue { track_name, .. } => write!(
                f,
                "track {track_name:?}: a cue line holds cues by their names in quotes, and r \
                 for a rest, e.g. | \"start\":q r:h. |"
            ),
            SongError::DynamicRampWithoutTarget { track_name, .. } => write!(
                f,
                "track {track_name:?}: a crescendo or diminuendo needs the level it ends on, \
                 written after it. Write the target level, e.g. | < | f |"
            ),
            SongError::SampleSourceWithoutRhythm {
                section_name,
                track_name,
                number,
            } => write!(
                f,
                "section {section_name:?} has a sample_source line for {track_name:?} voice \
                 layer {number} and no rhythm line for it. Add line {track_name:?} with the \
                 lengths, e.g. | ?:q ?:q ?:q ?:q |"
            ),
            SongError::RhythmWithoutSampleSource {
                section_name,
                track_name,
                number,
            } => write!(
                f,
                "section {section_name:?}: {track_name:?} voice layer {number} has an element \
                 that takes what it plays from a sample_source line (e.g. ?:q), and the \
                 section has none for it. Add line {track_name:?} \
                 sample_source | ... |, or write what the element plays, e.g. C4:q"
            ),
            SongError::Rhythm(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for SongError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cue::{CueMessage, CueSend, CueSymbol, CueTiming};
    use crate::duration::Duration;
    use crate::phrase_cue::TransportMessage;

    #[test]
    fn the_clef_places_a_chords_lowest_note_from_its_floor() {
        let placed = |clef: Clef, letter: NoteLetter, accidental: Accidental| -> String {
            clef.placed(NoteName::new(letter, accidental)).to_string()
        };
        // Treble from middle C: C4 on the first ledger line, A4 in the
        // second space, B4 on the middle line.
        assert_eq!(
            placed(Clef::Treble, NoteLetter::C, Accidental::Natural),
            "C4"
        );
        assert_eq!(
            placed(Clef::Treble, NoteLetter::A, Accidental::Natural),
            "A4"
        );
        // C flat stands on C's place, though it sounds as B3.
        assert_eq!(placed(Clef::Treble, NoteLetter::C, Accidental::Flat), "Cb4");
        assert_eq!(placed(Clef::Alto, NoteLetter::G, Accidental::Natural), "G3");
        assert_eq!(placed(Clef::Bass, NoteLetter::A, Accidental::Natural), "A2");
        assert_eq!(placed(Clef::Grand, NoteLetter::F, Accidental::Sharp), "F#4");
    }
    use crate::rhythm_pattern::ElementMarks;
    use crate::roman_chord::{ChordKind, ScaleDegree};
    use crate::score_length::ScoreLength;

    fn four_four() -> TimeSignature {
        TimeSignature::new(4, 4).unwrap()
    }

    fn tempo() -> Tempo {
        Tempo::from_quarter_notes_per_minute(120).unwrap()
    }

    fn c_major() -> Key {
        Key::new(
            NoteName::new(NoteLetter::C, Accidental::Natural),
            crate::key::Mode::Major,
        )
    }

    fn quarter(index: u64, kind: ElementKind, contents: Option<ElementContents>) -> LineElement {
        LineElement::new(
            RhythmElement::new(
                ScoreLength::from_ticks(index * crate::ticks::TICKS_PER_QUARTER_NOTE),
                ScoreLength::from_ticks(crate::ticks::TICKS_PER_QUARTER_NOTE),
                kind,
                ElementMarks::NONE,
                false,
            )
            .unwrap(),
            contents,
        )
        .unwrap()
    }

    fn layer_one() -> LineRole {
        LineRole::VoiceLayer(VoiceLayerNumber::FIRST)
    }

    fn track(name: &str, kind: TrackKind) -> Track {
        Track::new(name, kind).unwrap()
    }

    fn keys() -> Track {
        track(
            "Keys",
            TrackKind::Voice {
                voice: VoiceKind::Poly,
                notes: TrackNotes::Pitched,
                clef: Clef::Grand,
                lead: true,
                voice_layer_names: Vec::new(),
            },
        )
    }

    fn bass() -> Track {
        track(
            "Bass",
            TrackKind::Voice {
                voice: VoiceKind::Mono,
                notes: TrackNotes::Pitched,
                clef: Clef::Bass,
                lead: false,
                voice_layer_names: Vec::new(),
            },
        )
    }

    fn one_chord() -> ElementContents {
        ElementContents::Chord(VoicedChord::plain(RomanChord::new(
            Accidental::Natural,
            ScaleDegree::First,
            ChordKind::Major,
        )))
    }

    fn c2() -> ElementContents {
        ElementContents::Notes(vec![Pitch::new(
            NoteName::new(NoteLetter::C, Accidental::Natural),
            2,
        )])
    }

    fn four_quarters(contents: &ElementContents) -> Vec<LineElement> {
        (0..4)
            .map(|index| quarter(index, ElementKind::Sounding, Some(contents.clone())))
            .collect()
    }

    #[test]
    fn a_chord_on_a_poly_voice_and_a_note_on_a_mono_voice_are_accepted() {
        assert!(
            Line::new(
                &keys(),
                layer_one(),
                four_four(),
                1,
                four_quarters(&one_chord())
            )
            .is_ok()
        );
        assert!(Line::new(&bass(), layer_one(), four_four(), 1, four_quarters(&c2())).is_ok());
    }

    #[test]
    fn a_chord_on_a_mono_voice_is_refused() {
        let error: SongError = Line::new(
            &bass(),
            layer_one(),
            four_four(),
            1,
            four_quarters(&one_chord()),
        )
        .unwrap_err();
        assert!(matches!(error, SongError::ContentsNotAllowed { .. }));
    }

    fn quarters_of(contents: Option<&ElementContents>, kind: ElementKind) -> Vec<LineElement> {
        (0..4)
            .map(|index| quarter(index, kind, contents.cloned()))
            .collect()
    }

    /// A voice element with no contents takes them from a sample source, so
    /// the line accepts it and the section asks for the source.
    #[test]
    fn a_voice_element_with_no_contents_needs_a_sample_source_in_its_section() {
        let rhythm: Line = Line::new(
            &keys(),
            layer_one(),
            four_four(),
            1,
            quarters_of(None, ElementKind::Sounding),
        )
        .unwrap();
        assert!(matches!(
            section_of(vec![rhythm.clone()]).unwrap_err(),
            SongError::RhythmWithoutSampleSource { .. }
        ));
        let source: Line = Line::new(
            &keys(),
            LineRole::SampleSource(VoiceLayerNumber::FIRST),
            four_four(),
            1,
            quarters_of(Some(&one_chord()), ElementKind::Sounding),
        )
        .unwrap();
        assert!(section_of(vec![rhythm, source]).is_ok());
    }

    #[test]
    fn a_sample_source_needs_its_rhythm_line_and_holds_no_rests() {
        let source: Line = Line::new(
            &keys(),
            LineRole::SampleSource(VoiceLayerNumber::FIRST),
            four_four(),
            1,
            quarters_of(Some(&one_chord()), ElementKind::Sounding),
        )
        .unwrap();
        assert!(matches!(
            section_of(vec![source]).unwrap_err(),
            SongError::SampleSourceWithoutRhythm { .. }
        ));
        assert!(matches!(
            Line::new(
                &keys(),
                LineRole::SampleSource(VoiceLayerNumber::FIRST),
                four_four(),
                1,
                quarters_of(None, ElementKind::Rest),
            )
            .unwrap_err(),
            SongError::RestInSampleSource { .. }
        ));
    }

    #[test]
    fn a_rest_may_not_carry_contents() {
        let rest = LineElement::new(
            RhythmElement::new(
                ScoreLength::ZERO,
                ScoreLength::from_ticks(crate::ticks::TICKS_PER_QUARTER_NOTE),
                ElementKind::Rest,
                ElementMarks::NONE,
                false,
            )
            .unwrap(),
            Some(one_chord()),
        );
        assert!(matches!(
            rest.unwrap_err(),
            SongError::ContentsOnRest { .. }
        ));
    }

    #[test]
    fn a_short_line_is_refused() {
        let elements: Vec<LineElement> = (0..3)
            .map(|index| quarter(index, ElementKind::Sounding, Some(one_chord())))
            .collect();
        assert!(matches!(
            Line::new(&keys(), layer_one(), four_four(), 1, elements).unwrap_err(),
            SongError::Rhythm(_)
        ));
    }

    #[test]
    fn lines_of_one_section_must_have_the_same_length() {
        let one_bar: Line = Line::new(
            &keys(),
            layer_one(),
            four_four(),
            1,
            four_quarters(&one_chord()),
        )
        .unwrap();
        let two_bars: Line = Line::new(
            &bass(),
            layer_one(),
            four_four(),
            2,
            (0..8)
                .map(|index| {
                    let bar: u64 = index / 4;
                    let _ = bar;
                    quarter(index, ElementKind::Sounding, Some(c2()))
                })
                .collect(),
        )
        .unwrap();
        let error = Section::new(
            "Verse",
            false,
            1,
            Some(c_major()),
            four_four(),
            tempo(),
            vec![one_bar, two_bars],
        )
        .unwrap_err();
        assert!(matches!(error, SongError::LinesOfDifferentLength { .. }));
    }

    #[test]
    fn chords_need_a_key() {
        let line: Line = Line::new(
            &keys(),
            layer_one(),
            four_four(),
            1,
            four_quarters(&one_chord()),
        )
        .unwrap();
        assert!(matches!(
            Section::new("Verse", false, 1, None, four_four(), tempo(), vec![line]).unwrap_err(),
            SongError::ChordsWithoutKey { .. }
        ));
    }

    #[test]
    fn a_song_needs_one_clock_track_and_one_lead() {
        let clock: Track = track("Clock", TrackKind::ClockAndTransport);
        let line: Line = Line::new(
            &keys(),
            layer_one(),
            four_four(),
            1,
            four_quarters(&one_chord()),
        )
        .unwrap();
        let section = || {
            Section::new(
                "Verse",
                false,
                1,
                Some(c_major()),
                four_four(),
                tempo(),
                vec![line.clone()],
            )
            .unwrap()
        };
        let standard: NumeralStandard = NumeralStandard::KeyDependent;
        // The one section plays as composed.
        let sections = || (vec![section()], vec![section()]);
        assert!(
            Song::new(
                "Demo",
                standard,
                vec![clock.clone(), keys()],
                Vec::new(),
                sections()
            )
            .is_ok()
        );
        assert!(matches!(
            Song::new("Demo", standard, vec![keys()], Vec::new(), sections()).unwrap_err(),
            SongError::ClockAndTransportTracks { found: 0 }
        ));
        assert!(matches!(
            Song::new(
                "Demo",
                standard,
                vec![clock.clone(), clock.clone(), keys()],
                Vec::new(),
                sections()
            )
            .unwrap_err(),
            SongError::DuplicateTrackName { .. }
        ));
        let not_lead: Track = track(
            "Keys",
            TrackKind::Voice {
                voice: VoiceKind::Poly,
                notes: TrackNotes::Pitched,
                clef: Clef::Treble,
                lead: false,
                voice_layer_names: Vec::new(),
            },
        );
        assert!(matches!(
            Song::new(
                "Demo",
                standard,
                vec![clock, not_lead],
                Vec::new(),
                sections()
            )
            .unwrap_err(),
            SongError::LeadTracks { found: 0 }
        ));
    }

    #[test]
    fn a_placed_cue_must_be_defined() {
        let placed = |name: &str| -> Section {
            let line: Line = Line::new(
                &keys(),
                LineRole::CueLine(CueLineNumber::FIRST),
                four_four(),
                1,
                start_then_rests(name),
            )
            .unwrap();
            Section::new(
                "Verse",
                false,
                1,
                Some(c_major()),
                four_four(),
                tempo(),
                vec![line],
            )
            .unwrap()
        };
        let definitions: Vec<CueDefinition> = vec![
            CueDefinition::new(
                "start",
                CueMessage::Start,
                Duration::ZERO,
                CueSymbol::new("fad-play").unwrap(),
            )
            .unwrap(),
        ];
        assert!(check_placed_cues_are_defined(&definitions, &[placed("start")]).is_ok());
        assert!(matches!(
            check_placed_cues_are_defined(&definitions, &[placed("Go")]).unwrap_err(),
            SongError::UnknownCue { .. }
        ));
    }

    /// A bar of 4/4: the cue `name` (sending Start) on beat 1, then three
    /// quarter rests.
    fn start_then_rests(name: &str) -> Vec<LineElement> {
        let start: PlacedCue = PlacedCue::new(
            name,
            CueSend::Transport(TransportMessage::Start),
            CueTiming {
                first_repeat_only: false,
                delay: Duration::ZERO,
            },
            format!("\"{name}\""),
        );
        vec![
            quarter(0, ElementKind::Sounding, Some(ElementContents::Cue(start))),
            quarter(1, ElementKind::Rest, None),
            quarter(2, ElementKind::Rest, None),
            quarter(3, ElementKind::Rest, None),
        ]
    }

    #[test]
    fn a_voice_track_may_have_several_cue_lines_in_a_section() {
        let notes: Line = Line::new(
            &keys(),
            layer(1),
            four_four(),
            1,
            four_quarters(&one_chord()),
        )
        .unwrap();
        let first: Line = Line::new(
            &keys(),
            LineRole::CueLine(CueLineNumber::FIRST),
            four_four(),
            1,
            start_then_rests("start"),
        )
        .unwrap();
        let second: Line = Line::new(
            &keys(),
            LineRole::CueLine(CueLineNumber::new(2).unwrap()),
            four_four(),
            1,
            start_then_rests("start"),
        )
        .unwrap();
        let section: Section = section_of(vec![notes, first, second]).unwrap();
        assert_eq!(section.lines().len(), 3);
    }

    #[test]
    fn two_lines_for_one_cue_line_are_refused() {
        let line = || -> Line {
            Line::new(
                &keys(),
                LineRole::CueLine(CueLineNumber::new(2).unwrap()),
                four_four(),
                1,
                start_then_rests("start"),
            )
            .unwrap()
        };
        let error: SongError = section_of(vec![line(), line()]).unwrap_err();
        assert!(error.to_string().contains("cue line 2"), "{error}");
    }

    #[test]
    fn a_cue_line_holds_cues_and_a_voice_layer_holds_none() {
        let notes_on_cue_line: SongError = Line::new(
            &keys(),
            LineRole::CueLine(CueLineNumber::FIRST),
            four_four(),
            1,
            four_quarters(&one_chord()),
        )
        .unwrap_err();
        assert!(matches!(
            notes_on_cue_line,
            SongError::CueLineNeedsACue { .. }
        ));
        let cue_on_voice_layer: SongError =
            Line::new(&keys(), layer(1), four_four(), 1, start_then_rests("start")).unwrap_err();
        assert!(
            cue_on_voice_layer
                .to_string()
                .contains("a cue belongs on a cue line"),
            "{cue_on_voice_layer}"
        );
    }

    #[test]
    fn cue_lines_count_from_one() {
        assert!(matches!(
            CueLineNumber::new(0).unwrap_err(),
            SongError::CueLineZero
        ));
    }

    fn layer(number: u8) -> LineRole {
        LineRole::VoiceLayer(VoiceLayerNumber::new(number).unwrap())
    }

    fn section_of(lines: Vec<Line>) -> Result<Section, SongError> {
        Section::new(
            "Verse",
            false,
            1,
            Some(c_major()),
            four_four(),
            tempo(),
            lines,
        )
    }

    #[test]
    fn a_poly_voice_may_have_several_voice_layers_in_a_section() {
        let first: Line = Line::new(
            &keys(),
            layer(1),
            four_four(),
            1,
            four_quarters(&one_chord()),
        )
        .unwrap();
        let second: Line =
            Line::new(&keys(), layer(2), four_four(), 1, four_quarters(&c2())).unwrap();
        let section: Section = section_of(vec![first, second]).unwrap();
        assert_eq!(section.lines().len(), 2);
        assert_eq!(section.lines()[1].role(), layer(2));
    }

    #[test]
    fn two_lines_for_one_voice_layer_are_refused() {
        let first: Line = Line::new(
            &keys(),
            layer(2),
            four_four(),
            1,
            four_quarters(&one_chord()),
        )
        .unwrap();
        let again: Line = Line::new(
            &keys(),
            layer(2),
            four_four(),
            1,
            four_quarters(&one_chord()),
        )
        .unwrap();
        let error: SongError = section_of(vec![first, again]).unwrap_err();
        assert!(matches!(error, SongError::TwoLinesForOneRole { .. }));
        assert!(error.to_string().contains("voice layer 2"));
    }

    #[test]
    fn a_mono_voice_has_only_voice_layer_one() {
        let error: SongError =
            Line::new(&bass(), layer(2), four_four(), 1, four_quarters(&c2())).unwrap_err();
        assert!(matches!(
            error,
            SongError::VoiceLayerOnMonoVoice { number: 2, .. }
        ));
    }

    #[test]
    fn voice_layers_count_from_one() {
        assert!(matches!(
            VoiceLayerNumber::new(0).unwrap_err(),
            SongError::VoiceLayerZero
        ));
    }

    fn manual(names: Vec<VoiceLayerName>, voice: VoiceKind) -> Result<Track, SongError> {
        Track::new(
            "Manual",
            TrackKind::Voice {
                voice,
                notes: TrackNotes::Pitched,
                clef: Clef::Grand,
                lead: true,
                voice_layer_names: names,
            },
        )
    }

    fn named(number: u8, name: &str) -> VoiceLayerName {
        VoiceLayerName::new(VoiceLayerNumber::new(number).unwrap(), name).unwrap()
    }

    #[test]
    fn a_voice_layer_is_called_by_its_name_or_else_its_number() {
        let track: Track = manual(vec![named(2, "Inner")], VoiceKind::Poly).unwrap();
        let two: VoiceLayerNumber = VoiceLayerNumber::new(2).unwrap();
        let three: VoiceLayerNumber = VoiceLayerNumber::new(3).unwrap();
        assert_eq!(track.voice_layer_display_name(two), "Inner");
        assert_eq!(track.voice_layer_display_name(three), "3");
    }

    #[test]
    fn voice_layer_names_must_not_repeat() {
        assert!(matches!(
            manual(vec![named(2, "Inner"), named(2, "Alto")], VoiceKind::Poly).unwrap_err(),
            SongError::VoiceLayerNamedTwice { .. }
        ));
        assert!(matches!(
            manual(vec![named(2, "Inner"), named(3, "Inner")], VoiceKind::Poly).unwrap_err(),
            SongError::VoiceLayerNamedTwice { .. }
        ));
        assert!(matches!(
            manual(vec![named(2, "Inner")], VoiceKind::Mono).unwrap_err(),
            SongError::VoiceLayerOnMonoVoice { .. }
        ));
    }
}
