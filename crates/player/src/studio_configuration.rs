//! The studio configuration: which ports exist and what each track of a
//! song is sent to (Song Notation, section 6; D-11). It belongs to the
//! player and not to the vocabulary because it describes devices (A-1); the
//! song says nothing about them.
//!
//! A configuration is written once and serves any song whose tracks it
//! covers. `check_covers` says which of a song's needs it does not meet.

use std::fmt;

use vocabulary::duration::Duration;
use vocabulary::midi_values::{MidiChannel, Velocity};
use vocabulary::rhythm_pattern::AccentLevel;
use vocabulary::song::{CueDestination, CueMessage, Song, Track, TrackKind};
use vocabulary::velocity_range::VelocityRange;

use crate::dynamics_timeline::VelocityInForce;

/// The absolute velocities a studio may give a track's four marks. Each is
/// absent when the studio gives none; that mark is then relative.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkVelocities {
    /// `still_softer`, for `<<`.
    pub still_softer: Option<Velocity>,
    /// `softer`, for `<`.
    pub softer: Option<Velocity>,
    /// `accent`, for `>`.
    pub accent: Option<Velocity>,
    /// `marcato`, for `>>`.
    pub marcato: Option<Velocity>,
}

impl MarkVelocities {
    /// No mark has a velocity of its own: every mark is relative.
    pub const NONE: MarkVelocities = MarkVelocities {
        still_softer: None,
        softer: None,
        accent: None,
        marcato: None,
    };
}

/// One word of a studio `velocity` line that names a velocity inside the
/// range (the range's own ends are `VelocityRange`'s).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityWord {
    StillSofter,
    Softer,
    MezzoForte,
    Accent,
    Marcato,
}

impl VelocityWord {
    /// The word as the studio file writes it.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            VelocityWord::StillSofter => "still_softer",
            VelocityWord::Softer => "softer",
            VelocityWord::MezzoForte => "mezzo_forte",
            VelocityWord::Accent => "accent",
            VelocityWord::Marcato => "marcato",
        }
    }
}

/// A track's velocities (Song Notation, section 6): its range, its normal
/// velocity (`mf`) and any absolute mark velocities. Every velocity lies
/// inside the range, and they rise from softest to loudest: `still_softer`,
/// `softer`, `mezzo_forte`, `accent`, `marcato`, two of them possibly equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityLevels {
    range: VelocityRange,
    normal: Velocity,
    marks: MarkVelocities,
}

impl VelocityLevels {
    /// A track whose studio gives no velocities: range 6 to 121, normal 64,
    /// every mark relative.
    pub const DEFAULT: VelocityLevels = VelocityLevels {
        range: VelocityRange::DEFAULT,
        normal: Velocity::MEZZO_FORTE,
        marks: MarkVelocities::NONE,
    };

    /// # Errors
    ///
    /// When a velocity lies outside `range`, or the velocities given do not
    /// rise from softest to loudest.
    pub fn new(
        range: VelocityRange,
        normal: Velocity,
        marks: MarkVelocities,
    ) -> Result<VelocityLevels, VelocityLevelsError> {
        let softest_to_loudest: [(VelocityWord, Option<Velocity>); 5] = [
            (VelocityWord::StillSofter, marks.still_softer),
            (VelocityWord::Softer, marks.softer),
            (VelocityWord::MezzoForte, Some(normal)),
            (VelocityWord::Accent, marks.accent),
            (VelocityWord::Marcato, marks.marcato),
        ];
        let given: Vec<(VelocityWord, Velocity)> = softest_to_loudest
            .iter()
            .filter_map(|&(word, velocity): &(VelocityWord, Option<Velocity>)| {
                velocity.map(|velocity: Velocity| (word, velocity))
            })
            .collect();
        for &(word, velocity) in &given {
            if !range.contains(velocity) {
                return Err(VelocityLevelsError::OutsideRange {
                    word,
                    velocity,
                    range,
                });
            }
        }
        for pair in given.windows(2) {
            let (softer_word, softer_velocity): (VelocityWord, Velocity) = pair[0];
            let (louder_word, louder_velocity): (VelocityWord, Velocity) = pair[1];
            if softer_velocity > louder_velocity {
                return Err(VelocityLevelsError::OutOfOrder {
                    softer_word,
                    softer_velocity,
                    louder_word,
                    louder_velocity,
                });
            }
        }
        Ok(VelocityLevels {
            range,
            normal,
            marks,
        })
    }

    #[must_use]
    pub const fn range(self) -> VelocityRange {
        self.range
    }

    #[must_use]
    pub const fn normal(self) -> Velocity {
        self.normal
    }

    /// The absolute velocities the studio gives the marks.
    #[must_use]
    pub const fn marks(self) -> MarkVelocities {
        self.marks
    }

    /// The velocity a note with this mark sends where no dynamics line is in
    /// force.
    #[must_use]
    pub fn for_level(self, level: AccentLevel) -> Velocity {
        self.for_level_from(VelocityInForce::Normal, level)
    }

    /// The velocity a note with this mark sends at the velocity in force
    /// `in_force` (Song Notation, section 6). At the normal velocity a mark
    /// velocity the studio gives is used as it stands; otherwise, and under
    /// any other dynamics level, the mark moves the velocity in force a share
    /// of the way toward the end of the track's range. No loudness curve is
    /// applied.
    #[must_use]
    pub fn for_level_from(self, in_force: VelocityInForce, level: AccentLevel) -> Velocity {
        match in_force {
            VelocityInForce::Normal => {
                let absolute: Option<Velocity> = match level {
                    AccentLevel::Normal => None,
                    AccentLevel::Accent => self.marks.accent,
                    AccentLevel::Marcato => self.marks.marcato,
                    AccentLevel::Softer => self.marks.softer,
                    AccentLevel::StillSofter => self.marks.still_softer,
                };
                absolute.unwrap_or_else(|| self.range.relative_mark_velocity(self.normal, level))
            }
            VelocityInForce::Dynamic(velocity) => {
                self.range.relative_mark_velocity(velocity, level)
            }
        }
    }
}

/// Why a track's velocities do not hold together. The message says what to
/// change, in the studio file's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityLevelsError {
    OutsideRange {
        word: VelocityWord,
        velocity: Velocity,
        range: VelocityRange,
    },
    OutOfOrder {
        softer_word: VelocityWord,
        softer_velocity: Velocity,
        louder_word: VelocityWord,
        louder_velocity: Velocity,
    },
}

impl fmt::Display for VelocityLevelsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            VelocityLevelsError::OutsideRange {
                word,
                velocity,
                range,
            } => {
                let word: &str = word.text();
                if velocity > range.maximum() {
                    write!(
                        f,
                        "{word} {} is above maximum {}. Lower {word} or raise maximum",
                        velocity.value(),
                        range.maximum().value()
                    )
                } else {
                    write!(
                        f,
                        "{word} {} is below minimum {}. Raise {word} or lower minimum",
                        velocity.value(),
                        range.minimum().value()
                    )
                }
            }
            VelocityLevelsError::OutOfOrder {
                softer_word,
                softer_velocity,
                louder_word,
                louder_velocity,
            } => write!(
                f,
                "{} {} is louder than {} {}. Lower {} or raise {}",
                softer_word.text(),
                softer_velocity.value(),
                louder_word.text(),
                louder_velocity.value(),
                softer_word.text(),
                louder_word.text()
            ),
        }
    }
}

impl std::error::Error for VelocityLevelsError {}

/// What one track of the song is sent to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackOutput {
    pub track_name: String,
    pub port_name: String,
    /// Absent for the clock and transport track: Timing Clock, Start,
    /// Continue and Stop carry no channel.
    pub channel: Option<MidiChannel>,
    /// The track's velocities. A track that sends no notes (the clock and
    /// transport track) carries them unused.
    pub velocity: VelocityLevels,
    /// Shifts every note sent, in octaves; 0 octaves when omitted, which
    /// sends the note as written.
    pub octave_offset_octaves: i8,
    /// A note off this long before the next note on, so a gate drops;
    /// 0 ms when omitted, which changes nothing.
    pub retrigger_gap: Duration,
    /// Every event of the track is sent this long after its instant, so a
    /// device on a faster path can be matched to one on a slower path; 0 ms
    /// when omitted, which changes nothing.
    pub delay_trigger: Duration,
}

/// Where a named cue destination goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestinationOutput {
    pub destination_name: String,
    pub port_name: String,
    /// Absent for a destination that only receives Start, Stop and Continue.
    pub channel: Option<MidiChannel>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioConfiguration {
    name: String,
    port_names: Vec<String>,
    tracks: Vec<TrackOutput>,
    destinations: Vec<DestinationOutput>,
}

impl StudioConfiguration {
    /// # Errors
    ///
    /// When a port name repeats; a track or destination names a port the
    /// configuration does not declare; or a track or destination is
    /// written twice.
    pub fn new(
        name: &str,
        port_names: Vec<String>,
        tracks: Vec<TrackOutput>,
        destinations: Vec<DestinationOutput>,
    ) -> Result<StudioConfiguration, StudioError> {
        for (index, port_name) in port_names.iter().enumerate() {
            if port_names[..index].contains(port_name) {
                return Err(StudioError::DuplicatePort {
                    port_name: port_name.clone(),
                });
            }
        }
        for (index, track) in tracks.iter().enumerate() {
            if !port_names.contains(&track.port_name) {
                return Err(StudioError::UndeclaredPort {
                    user: format!("track \"{}\"", track.track_name),
                    port_name: track.port_name.clone(),
                });
            }
            if tracks[..index]
                .iter()
                .any(|earlier| earlier.track_name == track.track_name)
            {
                return Err(StudioError::DuplicateName {
                    what: "track",
                    name: track.track_name.clone(),
                });
            }
        }
        for (index, destination) in destinations.iter().enumerate() {
            if !port_names.contains(&destination.port_name) {
                return Err(StudioError::UndeclaredPort {
                    user: format!("destination \"{}\"", destination.destination_name),
                    port_name: destination.port_name.clone(),
                });
            }
            if destinations[..index]
                .iter()
                .any(|earlier| earlier.destination_name == destination.destination_name)
            {
                return Err(StudioError::DuplicateName {
                    what: "destination",
                    name: destination.destination_name.clone(),
                });
            }
        }
        Ok(StudioConfiguration {
            name: name.to_string(),
            port_names,
            tracks,
            destinations,
        })
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn port_names(&self) -> &[String] {
        &self.port_names
    }

    #[must_use]
    pub fn tracks(&self) -> &[TrackOutput] {
        &self.tracks
    }

    #[must_use]
    pub fn destinations(&self) -> &[DestinationOutput] {
        &self.destinations
    }

    #[must_use]
    pub fn output_of(&self, track_name: &str) -> Option<&TrackOutput> {
        self.tracks
            .iter()
            .find(|output| output.track_name == track_name)
    }

    #[must_use]
    pub fn destination(&self, destination_name: &str) -> Option<&DestinationOutput> {
        self.destinations
            .iter()
            .find(|destination| destination.destination_name == destination_name)
    }

    /// Everything the song needs that this configuration does not give, so
    /// the musician can fix it in one pass. Empty when the song can play.
    ///
    /// A track block for a track the song lacks is ignored, so one
    /// configuration serves many songs.
    #[must_use]
    pub fn unmet_needs(&self, song: &Song) -> Vec<UnmetNeed> {
        let mut unmet: Vec<UnmetNeed> = Vec::new();
        for track in song.tracks() {
            self.check_track(song, track, &mut unmet);
        }
        unmet
    }

    fn check_track(&self, song: &Song, track: &Track, unmet: &mut Vec<UnmetNeed>) {
        let track_name: &str = track.name();
        if let TrackKind::CueControl { cues } = track.kind() {
            // A cue track has no output of its own: its cues go to
            // destinations, which are checked here.
            for cue in cues {
                self.check_cue(song, track_name, cue.destination(), cue.message(), unmet);
            }
            return;
        }
        if matches!(track.kind(), TrackKind::MeterControl) {
            // A meter control track sends no MIDI, so it needs no block.
            return;
        }
        let Some(output) = self.output_of(track_name) else {
            unmet.push(UnmetNeed::NoTrackBlock {
                track_name: track_name.to_string(),
            });
            return;
        };
        let needs_channel: bool = !matches!(track.kind(), TrackKind::ClockAndTransport);
        if needs_channel && output.channel.is_none() {
            unmet.push(UnmetNeed::NoChannel {
                track_name: track_name.to_string(),
            });
        }
    }

    fn check_cue(
        &self,
        song: &Song,
        cue_track_name: &str,
        destination: &CueDestination,
        message: CueMessage,
        unmet: &mut Vec<UnmetNeed>,
    ) {
        let needs_channel: bool = !matches!(
            message,
            CueMessage::Start | CueMessage::Stop | CueMessage::Continue
        );
        match destination {
            CueDestination::Named(name) => match self.destination(name) {
                None => unmet.push(UnmetNeed::NoDestination {
                    destination_name: name.clone(),
                    cue_track_name: cue_track_name.to_string(),
                }),
                Some(found) if needs_channel && found.channel.is_none() => {
                    unmet.push(UnmetNeed::NoDestinationChannel {
                        destination_name: name.clone(),
                    });
                }
                Some(_) => {}
            },
            CueDestination::VoiceTrack(name) => {
                let is_voice: bool = song.tracks().iter().any(|track| {
                    track.name() == name && matches!(track.kind(), TrackKind::Voice { .. })
                });
                if !is_voice {
                    unmet.push(UnmetNeed::CueToUnknownVoice {
                        track_name: name.clone(),
                        cue_track_name: cue_track_name.to_string(),
                    });
                }
            }
        }
    }
}

/// What a song needs that a studio configuration does not give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnmetNeed {
    NoTrackBlock {
        track_name: String,
    },
    NoChannel {
        track_name: String,
    },
    NoDestination {
        destination_name: String,
        cue_track_name: String,
    },
    NoDestinationChannel {
        destination_name: String,
    },
    CueToUnknownVoice {
        track_name: String,
        cue_track_name: String,
    },
}

impl fmt::Display for UnmetNeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UnmetNeed::NoTrackBlock { track_name } => write!(
                f,
                "the studio has no entry for the song's track \"{track_name}\". Add a block: \
                 track \"{track_name}\" with a port and a channel"
            ),
            UnmetNeed::NoChannel { track_name } => write!(
                f,
                "the studio gives track \"{track_name}\" no channel. Add channel 1 (or 1 to 16) \
                 after its port"
            ),
            UnmetNeed::NoDestination {
                destination_name,
                cue_track_name,
            } => write!(
                f,
                "cue track \"{cue_track_name}\" sends to \"{destination_name}\", which the studio \
                 does not list. Add destination \"{destination_name}\" with a port"
            ),
            UnmetNeed::NoDestinationChannel { destination_name } => write!(
                f,
                "destination \"{destination_name}\" receives notes, controllers or programs, so it \
                 needs a channel. Add channel 1 (or 1 to 16)"
            ),
            UnmetNeed::CueToUnknownVoice {
                track_name,
                cue_track_name,
            } => write!(
                f,
                "cue track \"{cue_track_name}\" sends to the voice track \"{track_name}\", which \
                 the song does not have. Fix the name"
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StudioError {
    DuplicatePort { port_name: String },
    UndeclaredPort { user: String, port_name: String },
    DuplicateName { what: &'static str, name: String },
}

impl fmt::Display for StudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StudioError::DuplicatePort { port_name } => {
                write!(f, "the port \"{port_name}\" is listed twice. Keep one")
            }
            StudioError::UndeclaredPort { user, port_name } => write!(
                f,
                "{user} uses the port \"{port_name}\", which the studio does not declare. Add \
                 port \"{port_name}\" at the top, or fix the name"
            ),
            StudioError::DuplicateName { what, name } => {
                write!(f, "the {what} \"{name}\" is written twice. Keep one")
            }
        }
    }
}

impl std::error::Error for StudioError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn velocity(value: u8) -> Velocity {
        Velocity::new(value).unwrap()
    }

    fn accent(value: u8) -> MarkVelocities {
        MarkVelocities {
            accent: Some(velocity(value)),
            ..MarkVelocities::NONE
        }
    }

    fn normal_90_accent_105() -> VelocityLevels {
        VelocityLevels::new(VelocityRange::DEFAULT, velocity(90), accent(105)).unwrap()
    }

    fn levels_error(normal: u8, marks: MarkVelocities) -> String {
        VelocityLevels::new(VelocityRange::DEFAULT, velocity(normal), marks)
            .unwrap_err()
            .to_string()
    }

    fn output(track_name: &str, port_name: &str, channel: Option<u8>) -> TrackOutput {
        TrackOutput {
            track_name: track_name.to_string(),
            port_name: port_name.to_string(),
            channel: channel.map(|number| MidiChannel::new(number).unwrap()),
            velocity: normal_90_accent_105(),
            octave_offset_octaves: 0,
            retrigger_gap: Duration::ZERO,
            delay_trigger: Duration::ZERO,
        }
    }

    #[test]
    fn a_track_naming_an_undeclared_port_is_refused() {
        let result = StudioConfiguration::new(
            "S",
            vec!["Harmony".to_string()],
            vec![output("Keys", "Nowhere", Some(1))],
            vec![],
        );
        assert!(matches!(result, Err(StudioError::UndeclaredPort { .. })));
    }

    #[test]
    fn a_repeated_port_or_track_is_refused() {
        assert!(matches!(
            StudioConfiguration::new("S", vec!["A".into(), "A".into()], vec![], vec![]),
            Err(StudioError::DuplicatePort { .. })
        ));
        assert!(matches!(
            StudioConfiguration::new(
                "S",
                vec!["A".into()],
                vec![output("Keys", "A", Some(1)), output("Keys", "A", Some(2))],
                vec![]
            ),
            Err(StudioError::DuplicateName { .. })
        ));
    }

    #[test]
    fn velocity_levels_answer_by_accent_level() {
        // Normal 90 in the range 6 to 121, with an absolute accent of 105 and
        // nothing else. The other marks are shares of the room (Song
        // Notation, section 6): marcato is the maximum, 121; the room below
        // is 84, so `<` is 90 − 42 = 48 and `<<` 90 − 63 = 27.
        let levels: VelocityLevels = normal_90_accent_105();
        assert_eq!(levels.for_level(AccentLevel::Normal), velocity(90));
        assert_eq!(levels.for_level(AccentLevel::Accent), velocity(105));
        assert_eq!(levels.for_level(AccentLevel::Marcato), velocity(121));
        assert_eq!(levels.for_level(AccentLevel::Softer), velocity(48));
        assert_eq!(levels.for_level(AccentLevel::StillSofter), velocity(27));
    }

    #[test]
    fn without_absolute_velocities_marks_are_shares_of_the_range() {
        // Normal 64 in the range 6 to 121: accent 64 + 1/2 × 57 = 92.5 → 93,
        // marcato the maximum.
        let levels: VelocityLevels = VelocityLevels::DEFAULT;
        assert_eq!(levels.for_level(AccentLevel::Accent), velocity(93));
        assert_eq!(levels.for_level(AccentLevel::Marcato), velocity(121));
    }

    #[test]
    fn studio_mark_velocities_apply_only_at_the_normal_velocity() {
        let marks: MarkVelocities = MarkVelocities {
            softer: Some(velocity(70)),
            accent: Some(velocity(105)),
            marcato: Some(velocity(115)),
            ..MarkVelocities::NONE
        };
        let levels: VelocityLevels =
            VelocityLevels::new(VelocityRange::DEFAULT, velocity(90), marks).unwrap();
        // At mf, or with no dynamics line: the studio's own values.
        assert_eq!(
            levels.for_level_from(VelocityInForce::Normal, AccentLevel::Softer),
            velocity(70)
        );
        assert_eq!(
            levels.for_level_from(VelocityInForce::Normal, AccentLevel::Marcato),
            velocity(115)
        );
        // Under p (48 at normal 90): relative to 48. `>` is
        // 48 + 1/2 × 73 = 84.5 → 85, `>>` the maximum, `<` 48 − 21 = 27.
        let under_p: VelocityInForce = VelocityInForce::Dynamic(velocity(48));
        assert_eq!(
            levels.for_level_from(under_p, AccentLevel::Accent),
            velocity(85)
        );
        assert_eq!(
            levels.for_level_from(under_p, AccentLevel::Marcato),
            velocity(121)
        );
        assert_eq!(
            levels.for_level_from(under_p, AccentLevel::Softer),
            velocity(27)
        );
    }

    #[test]
    fn a_velocity_outside_the_range_is_refused_with_what_to_change() {
        // The default range is 6 to 121.
        assert_eq!(
            levels_error(64, accent(127)),
            "accent 127 is above maximum 121. Lower accent or raise maximum"
        );
        let soft: MarkVelocities = MarkVelocities {
            still_softer: Some(velocity(3)),
            ..MarkVelocities::NONE
        };
        assert_eq!(
            levels_error(64, soft),
            "still_softer 3 is below minimum 6. Raise still_softer or lower minimum"
        );
        assert_eq!(
            levels_error(122, MarkVelocities::NONE),
            "mezzo_forte 122 is above maximum 121. Lower mezzo_forte or raise maximum"
        );
    }

    #[test]
    fn velocities_that_do_not_rise_softest_to_loudest_are_refused() {
        let marks: MarkVelocities = MarkVelocities {
            accent: Some(velocity(115)),
            marcato: Some(velocity(110)),
            ..MarkVelocities::NONE
        };
        assert_eq!(
            levels_error(90, marks),
            "accent 115 is louder than marcato 110. Lower accent or raise marcato"
        );
        // The order skips a word the studio does not give.
        let softer_above_normal: MarkVelocities = MarkVelocities {
            softer: Some(velocity(95)),
            ..MarkVelocities::NONE
        };
        assert_eq!(
            levels_error(90, softer_above_normal),
            "softer 95 is louder than mezzo_forte 90. Lower softer or raise mezzo_forte"
        );
    }

    #[test]
    fn two_velocities_may_be_equal() {
        let marks: MarkVelocities = MarkVelocities {
            still_softer: Some(velocity(40)),
            softer: Some(velocity(40)),
            accent: Some(velocity(121)),
            marcato: Some(velocity(121)),
        };
        assert!(VelocityLevels::new(VelocityRange::DEFAULT, velocity(90), marks).is_ok());
    }
}
