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

/// A loop that plays, changed while it plays (entries added or removed):
/// the play goes on from where it is, and comes round at the new end to
/// the new start.
pub struct LoopChange {
    /// The start of the loop's first entry, in ticks from the start of the
    /// song.
    pub start_ticks: u64,
    /// The end of the loop's last entry, in ticks from the start of the
    /// song.
    pub end_ticks: u64,
    /// The end of each entry of the song, in ticks from the start of the
    /// song, in order. When the play is already past the new end (the
    /// entry playing was taken out of the loop), this time round ends at
    /// the first of these the play has not passed, so the entry playing is
    /// played to its end before the loop comes round.
    pub entry_ends_ticks: Vec<u64>,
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
    /// A loop that plays stops looping: the play goes on from where it is,
    /// past the loop's end, to the end of the song. Ignored while nothing
    /// plays, and by a play that does not loop.
    EndLoop,
    /// The loop that plays changed; ignored while nothing plays, and by a
    /// play that does not loop.
    ChangeLoop(LoopChange),
    Stop,
    Quit,
}
