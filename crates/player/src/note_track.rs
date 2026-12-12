//! Notes for one track: the notes a voice plays on one port and channel,
//! with their places, gate lengths and velocities settled.
//!
//! Every voice is the same to the schedule: a note-on with a velocity at the
//! start of an element and a note-off at its end. What the receiver does
//! with them (a gate and a pitch CV on the FH-2, a velocity gate on the
//! Disting NT) is the receiver's business. A click or a trigger for a clock
//! divider is a mono voice that plays one fixed note (Song Notation,
//! section 5).

use std::collections::BTreeMap;
use std::fmt;

use vocabulary::duration::Duration;
use vocabulary::midi_values::{MidiChannel, NoteNumber, Velocity};
use vocabulary::phrase_cue::OutputPortName;
use vocabulary::rhythm_pattern::{ElementKind, RhythmPattern};
use vocabulary::score_length::ScoreLength;

use crate::studio_configuration::VelocityLevels;

/// A staccato note sounds for this fraction of its written length (Song
/// Notation, section 6): 1 of 2.
const STACCATO_DIVISOR: u64 = 2;

/// One note to send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedNote {
    pub start_ticks: u64,
    /// How long the note is held: the gate length at a CV and gate output.
    pub length_ticks: u64,
    pub note: NoteNumber,
    pub velocity: Velocity,
    /// True when another note of the track starts where this one ends and
    /// this note's note-off is sent after that note-on, so a mono receiver
    /// set to legato keeps its gate high (Song Notation, section 3, "How
    /// legato works in MIDI"). False: the note ends as written, and a note
    /// touching the next one is shortened (Q11).
    ///
    /// A planner sets it from the `_` mark; [`NoteTrack::new`] then clears
    /// it where no note starts at the note's end, and joins a note to a
    /// touching note of the same pitch.
    pub legato_to_next: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteTrack {
    track_name: String,
    port: OutputPortName,
    channel: MidiChannel,
    notes: Vec<TimedNote>,
    /// The studio's `retrigger_gap` for this track's output.
    retrigger_gap: Duration,
    /// The studio's `delay_trigger` for this track's output.
    delay_trigger: Duration,
}

impl NoteTrack {
    /// # Errors
    ///
    /// When the name is empty or a note has no length.
    pub fn new(
        track_name: &str,
        port: OutputPortName,
        channel: MidiChannel,
        notes: Vec<TimedNote>,
    ) -> Result<NoteTrack, NoteTrackError> {
        if track_name.trim().is_empty() {
            return Err(NoteTrackError::EmptyTrackName);
        }
        if let Some(note) = notes
            .iter()
            .find(|note: &&TimedNote| note.length_ticks == 0)
        {
            return Err(NoteTrackError::NoteWithoutLength {
                track_name: track_name.to_string(),
                start_ticks: note.start_ticks,
            });
        }
        Ok(NoteTrack {
            track_name: track_name.to_string(),
            port,
            channel,
            notes: join_legato_notes(notes),
            // Zero is harmless: the ALSA output's own lead floor still applies.
            retrigger_gap: Duration::ZERO,
            delay_trigger: Duration::ZERO,
        })
    }

    /// The track with the studio's `retrigger_gap` for its output: a stopgap
    /// that raises the lead of a touching note-off above the ALSA output's
    /// floor.
    #[must_use]
    pub fn with_retrigger_gap(self, retrigger_gap: Duration) -> NoteTrack {
        NoteTrack {
            retrigger_gap,
            ..self
        }
    }

    #[must_use]
    pub fn retrigger_gap(&self) -> Duration {
        self.retrigger_gap
    }

    /// The track with the studio's `delay_trigger` for its output: every
    /// event of the track is sent this long after its instant.
    #[must_use]
    pub fn with_delay_trigger(self, delay_trigger: Duration) -> NoteTrack {
        NoteTrack {
            delay_trigger,
            ..self
        }
    }

    #[must_use]
    pub fn delay_trigger(&self) -> Duration {
        self.delay_trigger
    }

    /// A mono voice playing one fixed `note` on the notes of `rhythm`,
    /// which repeats from its first bar to fill the stretch and is cut where
    /// the stretch ends (EFS-5.4).
    ///
    /// A note begins at a sounding element that no tie leads into and lasts
    /// the written length of that element and those tied after it, or half
    /// of that when the element is staccato. Its velocity is the level of
    /// the element's accent mark.
    ///
    /// # Errors
    ///
    /// When the name is empty, a note's accent level has no velocity in
    /// `levels`, or the stretch is longer than can be counted.
    pub fn from_rhythm(
        track_name: &str,
        port: OutputPortName,
        channel: MidiChannel,
        note: NoteNumber,
        levels: VelocityLevels,
        rhythm: &RhythmPattern,
        stretch_length: ScoreLength,
    ) -> Result<NoteTrack, NoteTrackError> {
        // bars × ticks/bar → ticks. At most 8 bars.
        let pattern_length_ticks: u64 =
            u64::from(rhythm.bar_count()) * rhythm.time_signature().bar_length().ticks();
        let elements = rhythm.elements();
        let mut notes: Vec<TimedNote> = Vec::new();
        let mut pattern_start_ticks: u64 = 0;
        while pattern_start_ticks < stretch_length.ticks() {
            for (index, element) in elements.iter().enumerate() {
                let continues_a_tie: bool = index > 0 && elements[index - 1].tied_to_next();
                if element.kind() != ElementKind::Sounding || continues_a_tie {
                    continue;
                }
                // Within the stretch plus one pattern, so no overflow.
                let start_ticks: u64 = pattern_start_ticks + element.start().ticks();
                if start_ticks >= stretch_length.ticks() {
                    break;
                }
                // The written length: this element and those tied after it.
                let mut written_ticks: u64 = element.length().ticks();
                let mut last: usize = index;
                while elements[last].tied_to_next() {
                    let Some(next) = elements.get(last + 1) else {
                        break;
                    };
                    written_ticks += next.length().ticks();
                    last += 1;
                }
                let sounding_ticks: u64 = if element.marks().staccato() {
                    (written_ticks / STACCATO_DIVISOR).max(1)
                } else {
                    written_ticks
                };
                let velocity: Velocity = levels.for_level(element.marks().accent());
                notes.push(TimedNote {
                    start_ticks,
                    length_ticks: sounding_ticks.min(stretch_length.ticks() - start_ticks),
                    note,
                    velocity,
                    legato_to_next: element.marks().legato(),
                });
            }
            pattern_start_ticks = pattern_start_ticks
                .checked_add(pattern_length_ticks)
                .ok_or(NoteTrackError::StretchTooLong)?;
        }
        NoteTrack::new(track_name, port, channel, notes)
    }

    #[must_use]
    pub fn track_name(&self) -> &str {
        &self.track_name
    }

    #[must_use]
    pub fn port(&self) -> &OutputPortName {
        &self.port
    }

    #[must_use]
    pub fn channel(&self) -> MidiChannel {
        self.channel
    }

    #[must_use]
    pub fn notes(&self) -> &[TimedNote] {
        &self.notes
    }
}

/// Settles the `_` marks of a track's notes, which the planner set on
/// every marked note, whatever follows it (Song Notation, section 3):
///
/// - A marked note with no note starting where it ends has nothing to join
///   (a rest follows, or staccato cut it short): it ends as written.
/// - A marked note followed by a note of the same pitch on the same channel
///   becomes one longer note: a note-off for that pitch right after the
///   second note-on would end the second note. The joined note keeps the
///   first note's velocity and takes the second note's mark.
///
/// The notes keep their order; a note joined into an earlier one is left out.
fn join_legato_notes(mut notes: Vec<TimedNote>) -> Vec<TimedNote> {
    // Start (ticks) → indexes of the notes starting there.
    let mut starting_at: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (index, note) in notes.iter().enumerate() {
        starting_at.entry(note.start_ticks).or_default().push(index);
    }
    let mut joined_away: Vec<bool> = vec![false; notes.len()];
    for index in 0..notes.len() {
        if joined_away[index] {
            continue;
        }
        while notes[index].legato_to_next {
            // Lengths were checked non-zero and starts are far below the
            // limit of u64, so the sum cannot overflow in practice; a note
            // that does overflow simply ends as written.
            let Some(end_ticks) = notes[index]
                .start_ticks
                .checked_add(notes[index].length_ticks)
            else {
                notes[index].legato_to_next = false;
                break;
            };
            let touching: Vec<usize> = starting_at
                .get(&end_ticks)
                .map(|indexes: &Vec<usize>| {
                    indexes
                        .iter()
                        .copied()
                        .filter(|&other: &usize| other != index && !joined_away[other])
                        .collect()
                })
                .unwrap_or_default();
            if touching.is_empty() {
                notes[index].legato_to_next = false;
                break;
            }
            let same_pitch: Option<usize> = touching
                .iter()
                .copied()
                .find(|&other: &usize| notes[other].note == notes[index].note);
            let Some(other) = same_pitch else {
                // Joined to a note of another pitch: sent as legato.
                break;
            };
            joined_away[other] = true;
            notes[index].length_ticks += notes[other].length_ticks;
            notes[index].legato_to_next = notes[other].legato_to_next;
        }
    }
    notes
        .into_iter()
        .zip(joined_away)
        .filter_map(|(note, gone): (TimedNote, bool)| if gone { None } else { Some(note) })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteTrackError {
    EmptyTrackName,
    NoteWithoutLength {
        track_name: String,
        start_ticks: u64,
    },
    StretchTooLong,
}

impl fmt::Display for NoteTrackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoteTrackError::EmptyTrackName => {
                write!(f, "a track has no name. Give it one, e.g. Beat")
            }
            NoteTrackError::NoteWithoutLength {
                track_name,
                start_ticks,
            } => write!(
                f,
                "track {track_name:?}: the note at {start_ticks} ticks has no length"
            ),
            NoteTrackError::StretchTooLong => {
                write!(
                    f,
                    "the stretch is longer than score positions can be counted"
                )
            }
        }
    }
}

impl std::error::Error for NoteTrackError {}

#[cfg(test)]
mod tests {
    use super::*;
    use vocabulary::rhythm_pattern::{AccentLevel, ElementMarks, RhythmElement};
    use vocabulary::time_signature::TimeSignature;
    use vocabulary::velocity_range::VelocityRange;

    use crate::studio_configuration::MarkVelocities;

    const WHOLE_TICKS: u64 = vocabulary::ticks::TICKS_PER_WHOLE_NOTE;
    const HALF_TICKS: u64 = vocabulary::ticks::TICKS_PER_HALF_NOTE;
    const QUARTER_TICKS: u64 = vocabulary::ticks::TICKS_PER_QUARTER_NOTE;
    const EIGHTH_TICKS: u64 = vocabulary::ticks::TICKS_PER_EIGHTH_NOTE;
    const DOTTED_QUARTER_TICKS: u64 = 3 * EIGHTH_TICKS;

    fn four_four() -> TimeSignature {
        TimeSignature::new(4, 4).unwrap()
    }

    fn levels() -> VelocityLevels {
        let range: VelocityRange =
            VelocityRange::new(Velocity::new(6).unwrap(), Velocity::new(127).unwrap()).unwrap();
        VelocityLevels::new(
            range,
            Velocity::new(64).unwrap(),
            MarkVelocities {
                accent: Some(Velocity::new(127).unwrap()),
                ..MarkVelocities::NONE
            },
        )
        .unwrap()
    }

    fn element(
        start: u64,
        length: u64,
        kind: ElementKind,
        marks: ElementMarks,
        tied: bool,
    ) -> RhythmElement {
        RhythmElement::new(
            ScoreLength::from_ticks(start),
            ScoreLength::from_ticks(length),
            kind,
            marks,
            tied,
        )
        .unwrap()
    }

    fn track_of(rhythm: &RhythmPattern, stretch_ticks: u64) -> Result<NoteTrack, NoteTrackError> {
        NoteTrack::from_rhythm(
            "Beat",
            OutputPortName::new("Beat").unwrap(),
            MidiChannel::new(15).unwrap(),
            NoteNumber::new(60).unwrap(),
            levels(),
            rhythm,
            ScoreLength::from_ticks(stretch_ticks),
        )
    }

    fn starts_lengths_velocities(track: &NoteTrack) -> Vec<(u64, u64, u8)> {
        track
            .notes()
            .iter()
            .map(|note: &TimedNote| (note.start_ticks, note.length_ticks, note.velocity.value()))
            .collect()
    }

    #[test]
    fn a_rhythm_repeats_to_fill_the_stretch_and_its_marks_set_the_velocity() {
        // Charleston with an accent on beat 1: dotted quarter, eighth, half rest.
        let accent: ElementMarks = ElementMarks::new(AccentLevel::Accent, false, false, false);
        let charleston: RhythmPattern = RhythmPattern::new(
            "Charleston",
            four_four(),
            1,
            vec![
                element(
                    0,
                    DOTTED_QUARTER_TICKS,
                    ElementKind::Sounding,
                    accent,
                    false,
                ),
                element(
                    DOTTED_QUARTER_TICKS,
                    EIGHTH_TICKS,
                    ElementKind::Sounding,
                    ElementMarks::NONE,
                    false,
                ),
                element(
                    HALF_TICKS,
                    HALF_TICKS,
                    ElementKind::Rest,
                    ElementMarks::NONE,
                    false,
                ),
            ],
        )
        .unwrap();
        let track: NoteTrack = track_of(&charleston, 2 * WHOLE_TICKS).unwrap();
        // The written lengths are the gate lengths.
        assert_eq!(
            starts_lengths_velocities(&track),
            vec![
                (0, DOTTED_QUARTER_TICKS, 127),
                (DOTTED_QUARTER_TICKS, EIGHTH_TICKS, 64),
                (WHOLE_TICKS, DOTTED_QUARTER_TICKS, 127),
                (WHOLE_TICKS + DOTTED_QUARTER_TICKS, EIGHTH_TICKS, 64)
            ]
        );
    }

    #[test]
    fn tied_elements_make_one_note_as_long_as_both() {
        // Anticipation: an eighth tied across the barline into a quarter.
        let anticipation: RhythmPattern = RhythmPattern::new(
            "Anticipation",
            four_four(),
            2,
            vec![
                element(
                    0,
                    WHOLE_TICKS - EIGHTH_TICKS,
                    ElementKind::Rest,
                    ElementMarks::NONE,
                    false,
                ),
                element(
                    WHOLE_TICKS - EIGHTH_TICKS,
                    EIGHTH_TICKS,
                    ElementKind::Sounding,
                    ElementMarks::NONE,
                    true,
                ),
                element(
                    WHOLE_TICKS,
                    QUARTER_TICKS,
                    ElementKind::Sounding,
                    ElementMarks::NONE,
                    false,
                ),
                element(
                    WHOLE_TICKS + QUARTER_TICKS,
                    3 * QUARTER_TICKS,
                    ElementKind::Rest,
                    ElementMarks::NONE,
                    false,
                ),
            ],
        )
        .unwrap();
        let track: NoteTrack = track_of(&anticipation, 2 * WHOLE_TICKS).unwrap();
        // An eighth and a quarter: one note, a dotted quarter long.
        assert_eq!(
            starts_lengths_velocities(&track),
            vec![(WHOLE_TICKS - EIGHTH_TICKS, DOTTED_QUARTER_TICKS, 64)]
        );
    }

    #[test]
    fn staccato_sounds_for_half_the_written_length_and_the_last_note_is_cut_at_the_end() {
        let staccato: ElementMarks = ElementMarks::new(AccentLevel::Normal, true, false, false);
        let notes: RhythmPattern = RhythmPattern::new(
            "Short",
            four_four(),
            1,
            vec![
                element(0, HALF_TICKS, ElementKind::Sounding, staccato, false),
                element(
                    HALF_TICKS,
                    HALF_TICKS,
                    ElementKind::Sounding,
                    ElementMarks::NONE,
                    false,
                ),
            ],
        )
        .unwrap();
        // A stretch that ends off the beat, 120 ticks before beat 4, cuts the
        // second note there.
        let stretch_ticks: u64 = 3 * QUARTER_TICKS - 120;
        let track: NoteTrack = track_of(&notes, stretch_ticks).unwrap();
        assert_eq!(
            starts_lengths_velocities(&track),
            vec![
                (0, QUARTER_TICKS, 64),
                (HALF_TICKS, stretch_ticks - HALF_TICKS, 64)
            ]
        );
    }

    #[test]
    fn a_mark_without_a_studio_velocity_is_relative_to_normal() {
        // levels(): range 6 to 127, normal 64, accent 127 (absolute), no
        // other mark velocity. Marcato is the maximum (127); the room below is
        // 58, so `<` is 64 − 29 = 35 and `<<` 64 − 43.5 = 20.5 → 21.
        let marked = |level: AccentLevel| ElementMarks::new(level, false, false, false);
        let rhythm: RhythmPattern = RhythmPattern::new(
            "Levels",
            four_four(),
            1,
            vec![
                element(
                    0,
                    QUARTER_TICKS,
                    ElementKind::Sounding,
                    marked(AccentLevel::Accent),
                    false,
                ),
                element(
                    QUARTER_TICKS,
                    QUARTER_TICKS,
                    ElementKind::Sounding,
                    marked(AccentLevel::Marcato),
                    false,
                ),
                element(
                    2 * QUARTER_TICKS,
                    QUARTER_TICKS,
                    ElementKind::Sounding,
                    marked(AccentLevel::Softer),
                    false,
                ),
                element(
                    3 * QUARTER_TICKS,
                    QUARTER_TICKS,
                    ElementKind::Sounding,
                    marked(AccentLevel::StillSofter),
                    false,
                ),
            ],
        )
        .unwrap();
        let track: NoteTrack = track_of(&rhythm, WHOLE_TICKS).unwrap();
        assert_eq!(
            starts_lengths_velocities(&track),
            vec![
                (0, QUARTER_TICKS, 127),
                (QUARTER_TICKS, QUARTER_TICKS, 127),
                (2 * QUARTER_TICKS, QUARTER_TICKS, 35),
                (3 * QUARTER_TICKS, QUARTER_TICKS, 21),
            ]
        );
    }
}
