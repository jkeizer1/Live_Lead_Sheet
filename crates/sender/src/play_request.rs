//! What to play, and the commands the sending thread takes.

use std::collections::BTreeSet;

use player::schedule::ScheduledEvent;
use player::song_plan::TempoChange;
use vocabulary::midi_values::MidiChannel;
use vocabulary::phrase_cue::OutputPortName;
use vocabulary::tempo::Tempo;

/// What to play.
pub struct PlayRequest {
    pub events: Vec<ScheduledEvent>,
    pub tempo: Tempo,
    pub tempo_changes: Vec<TempoChange>,
    /// Where to start, in ticks from the start of the song.
    pub start_ticks: u64,
    /// Where to stop (or loop back from); `None` plays to the end.
    pub end_ticks: Option<u64>,
    pub looping: bool,
    /// The clock and transport port, for Start and Stop.
    pub clock_port: OutputPortName,
    /// Each note track's port and channel, silenced when playing stops.
    pub note_outputs: Vec<(OutputPortName, MidiChannel)>,
    /// The tracks muted when the play starts, by name: their note-ons and
    /// cues are held back (their note-offs still go, which is harmless).
    pub muted_tracks: BTreeSet<String>,
}

/// The events of the song after an edit made while it plays, when the edit
/// changed neither its length nor its tempo: positions in ticks still name
/// the same bars and beats, so the play goes on from where it is.
pub struct ChangedEvents {
    pub events: Vec<ScheduledEvent>,
    pub note_outputs: Vec<(OutputPortName, MidiChannel)>,
}

/// A command to the sending thread.
pub(crate) enum Request {
    Play(Box<PlayRequest>),
    /// The events played from now on; ignored while nothing plays.
    ReplaceEvents(Box<ChangedEvents>),
    /// The tracks muted from now on, by name, replacing the set the play
    /// started with. A track newly muted has its sounding notes ended at
    /// once. Ignored while nothing plays: the next Play brings its own set.
    SetMuted(BTreeSet<String>),
    Stop,
    Quit,
}
