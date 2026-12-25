//! The sending loop: waits for commands, and plays a schedule to an
//! output, handing events over up to 50 ms ahead (D-8), their instants
//! computed from anchors (Musical Time and Clock, section 8). It was the
//! text player's loop (`song_text/examples/support/event_player.rs`),
//! given Stop, a start place and looping.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration as StdDuration;

use alsa_output::sequencer_output::{FlushOutcome, TOUCHING_NOTE_OFF_LEAD};
use player::anchor::Anchor;
use player::schedule::{EventSource, OutputAction, ScheduledEvent};
use player::song_plan::TempoChange;
use vocabulary::duration::Duration;
use vocabulary::instant::Instant;
use vocabulary::midi_values::{MidiChannel, NoteNumber};
use vocabulary::phrase_cue::TransportMessage;
use vocabulary::score_position::ScorePosition;
use vocabulary::tempo::Tempo;

use crate::event_output::EventOutput;
use crate::play_report::PlayReport;
use crate::play_request::{ChangedEvents, LoopChange, PlayRequest, Request};
use crate::sounding_notes::{SoundingNote, SoundingNotes};

/// The player's lead window (D-8).
const LEAD: Duration = Duration::from_ms(50);
/// Time between the request and the first event, so the first events are
/// not already late when sent.
const START_DELAY: Duration = Duration::from_ms(200);
/// How long the thread waits for a request when idle.
pub(crate) const IDLE_WAIT: StdDuration = StdDuration::from_millis(50);
/// No position: the counter holds this while stopped.
pub(crate) const NO_POSITION: u64 = u64::MAX;

/// What the window reads.
pub(crate) struct Shared {
    pub(crate) position_ticks: AtomicU64,
    pub(crate) playing: AtomicBool,
    pub(crate) looping: AtomicBool,
}

/// Waits for requests and carries them out until Quit.
pub(crate) fn serve<O: EventOutput>(
    output: &O,
    requests: &Receiver<Request>,
    problems: &Sender<String>,
    reports: &Sender<PlayReport>,
    shared: &Shared,
) {
    let mut next: Option<Request> = None;
    loop {
        let request: Request = match next.take() {
            Some(request) => request,
            None => match requests.recv_timeout(IDLE_WAIT) {
                Ok(request) => request,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            },
        };
        match request {
            Request::Quit => return,
            // Nothing plays: the next Play brings its own muted tracks and
            // events.
            Request::Stop
            | Request::SetMuted(_)
            | Request::ReplaceEvents(_)
            | Request::EndLoop
            | Request::ChangeLoop(_) => {}
            Request::Play(mut play) => {
                shared.playing.store(true, Ordering::Relaxed);
                shared.looping.store(play.looping, Ordering::Relaxed);
                let mut report: PlayReport = PlayReport::default();
                let mut sounding: SoundingNotes = SoundingNotes::default();
                let outcome: Result<Option<Request>, String> = play_until_interrupted(
                    output,
                    &mut play,
                    requests,
                    shared,
                    &mut report,
                    &mut sounding,
                );
                let _ = reports.send(report);
                shared.playing.store(false, Ordering::Relaxed);
                shared.looping.store(false, Ordering::Relaxed);
                shared.position_ticks.store(NO_POSITION, Ordering::Relaxed);
                if let Err(problem) = silence(output, &play, &mut sounding) {
                    let _ = problems.send(problem);
                }
                match outcome {
                    Ok(interrupted_by) => next = interrupted_by,
                    Err(problem) => {
                        let _ = problems.send(problem);
                    }
                }
                if matches!(next, Some(Request::Quit)) {
                    return;
                }
            }
        }
    }
}

/// Stop, in the order of Musical Time and Clock, section 8: removes what is
/// queued, sends a Note Off at once for each note still sounding, then Stop,
/// then All Notes Off as the final safety net.
fn silence<O: EventOutput>(
    output: &O,
    play: &PlayRequest,
    sounding: &mut SoundingNotes,
) -> Result<(), String> {
    // The clock is read before the removal: a Note Off due between the two
    // is then counted as removed and sent again, which is harmless.
    let now: Instant = output.now()?;
    let still_sounding: Vec<SoundingNote> = sounding.take_sounding_at(now);
    output
        .remove_queued_events()
        .map_err(|error| format!("Stopping: {error}"))?;
    for note in &still_sounding {
        output
            .send_note_off_now(
                note.port.as_str(),
                note.channel.wire_value(),
                note.note.value(),
            )
            .map_err(|error| format!("Ending note {}: {error}", note.note.value()))?;
    }
    if output.has_port(play.clock_port.as_str()) {
        output
            .send_stop_now(play.clock_port.as_str())
            .map_err(|error| format!("Sending Stop: {error}"))?;
    }
    for (port_name, channel) in &play.note_outputs {
        output
            .send_all_notes_off_now(port_name.as_str(), channel.wire_value())
            .map_err(|error| format!("Silencing {}: {error}", port_name.as_str()))?;
    }
    match output
        .flush()
        .map_err(|error| format!("Stopping: {error}"))?
    {
        FlushOutcome::AllHandedOver => Ok(()),
        FlushOutcome::PoolFull => Err(String::from(
            "Stopping: the MIDI output was too busy to send All Notes Off; press Space twice to try again",
        )),
    }
}

/// The tempo in force at `position`: the last written change at or before
/// it, else the song's starting tempo.
fn tempo_at(play: &PlayRequest, position: ScorePosition) -> Tempo {
    play.tempo_changes
        .iter()
        .take_while(|change: &&TempoChange| change.position <= position)
        .last()
        .map_or(play.tempo, |change: &TempoChange| change.tempo)
}

/// Whether an event at the end of a stretch still belongs to it: a note
/// that ends there must be let go.
fn ends_a_note(action: OutputAction) -> bool {
    matches!(
        action,
        OutputAction::NoteOff { .. }
            | OutputAction::TouchingNoteOff { .. }
            | OutputAction::LegatoNoteOff { .. }
    )
}

/// Whether `event` lies past the end of the stretch played, if it has one:
/// a note-off at the end still belongs to it.
fn past_end(event: &ScheduledEvent, end: Option<ScorePosition>) -> bool {
    end.is_some_and(|end| {
        event.position > end || (event.position == end && !ends_a_note(event.action))
    })
}

/// Plays until the end (or forever, looping), or until a request comes;
/// returns that request, so a Play while playing starts the new song.
fn play_until_interrupted<O: EventOutput>(
    output: &O,
    play: &mut PlayRequest,
    requests: &Receiver<Request>,
    shared: &Shared,
    report: &mut PlayReport,
    sounding: &mut SoundingNotes,
) -> Result<Option<Request>, String> {
    let start: ScorePosition = ScorePosition::from_ticks(play.start_ticks);
    let first_event: usize = play
        .events
        .partition_point(|event: &ScheduledEvent| event.position < start);
    let mut place: Place = Place {
        first_event,
        next: first_event,
        last_handed: None,
        pass_end: None,
    };
    let first_instant: Instant = output
        .now()?
        .checked_add(START_DELAY)
        .map_err(|error| error.to_string())?;
    let mut timing: Timing = Timing {
        anchors: vec![Anchor::new(start, first_instant, tempo_at(play, start))],
        next_change: play
            .tempo_changes
            .partition_point(|change: &TempoChange| change.position <= start),
        last_due: first_instant,
        jump: None,
    };
    let mut pool_full: bool = false;
    let mut previous_look: Option<Instant> = None;
    // Followers start with the song: Start before the first clock pulse
    // when playing from anywhere but the start (the schedule has its own
    // Start at the start).
    if play.start_ticks > 0 {
        output.start(play.clock_port.as_str(), first_instant)?;
    }
    let mut muted: BTreeSet<String> = play.muted_tracks.clone();
    loop {
        if let WhilePlaying::End(interrupted_by) = take_request(
            output,
            requests,
            (play, &mut place, &mut timing),
            sounding,
            &mut muted,
        )? {
            return Ok(interrupted_by);
        }
        // Read on each look: End Loop and Change Loop move the start and
        // the end while playing.
        shared.looping.store(play.looping, Ordering::Relaxed);
        let start: ScorePosition = ScorePosition::from_ticks(play.start_ticks);
        let end: Option<ScorePosition> = place.end(play);
        let now: Instant = output.now()?;
        if let Some(previous) = previous_look
            && let Ok(pause) = now.checked_sub(previous)
        {
            report.note_pause(pause);
        }
        previous_look = Some(now);
        sounding.forget_ended(now);
        publish_position(shared, &timing.anchors, now);
        let horizon: Instant = now.checked_add(LEAD).map_err(|error| error.to_string())?;
        while let Some(event) = play.events.get(place.next) {
            if pool_full || past_end(event, end) {
                break;
            }
            timing.anchor_tempo_changes(&play.tempo_changes, event.position)?;
            let at: Instant = instant_in(&timing.anchors, event.position)?
                .checked_add(event.delay)
                .map_err(|error| error.to_string())?;
            if at > horizon {
                break;
            }
            // Decided as each event is handed over, so a mute or unmute
            // counts from the next event due.
            if !held_back(event, &muted) {
                report.note_event(lateness(now, event, at, &timing.anchors)?);
                report.note_first(first_note_text(event, at, first_instant));
                hand_over(output, event, at, &mut timing, sounding)?;
            }
            place.passed(event.position);
        }
        match output.flush()? {
            FlushOutcome::AllHandedOver => pool_full = false,
            FlushOutcome::PoolFull => pool_full = true,
        }
        let finished: bool = play
            .events
            .get(place.next)
            .is_none_or(|event| past_end(event, end));
        if finished && !pool_full {
            let end_position: ScorePosition =
                end.unwrap_or_else(|| play.events.last().map_or(start, |event| event.position));
            let end_instant: Instant = instant_in(&timing.anchors, end_position)?;
            if play.looping {
                come_round(play, &mut place, &mut timing, sounding, end_instant);
            } else if now >= end_instant && now >= timing.last_due {
                return Ok(None);
            }
        }
        output.wait_a_little();
    }
}

/// What a request that came while playing asks of the play.
enum WhilePlaying {
    GoOn,
    /// The play ends; the request that ended it, if it asks for more than
    /// stopping (another Play, or Quit).
    End(Option<Request>),
}

/// Where the play is in its events.
#[derive(Clone)]
struct Place {
    /// The first event of the stretch played: where a loop comes round to.
    first_event: usize,
    /// The next event to hand over (or hold back, muted).
    next: usize,
    /// The position of the last event passed in this time round, if any.
    last_handed: Option<ScorePosition>,
    /// Where this time round ends, when a loop changed while playing ends
    /// before the play: the end of the entry playing. `None`: the loop's
    /// own end.
    pass_end: Option<ScorePosition>,
}

impl Place {
    /// The event at `position` was handed over or held back.
    fn passed(&mut self, position: ScorePosition) {
        self.last_handed = Some(position);
        self.next += 1;
    }

    /// Where this time round ends, if it ends before the song does.
    fn end(&self, play: &PlayRequest) -> Option<ScorePosition> {
        self.pass_end
            .or_else(|| play.end_ticks.map(ScorePosition::from_ticks))
    }

    /// A loop comes round to the start of the stretch.
    fn round_again(&mut self) {
        self.next = self.first_event;
        self.last_handed = None;
        self.pass_end = None;
    }
}

/// Where the play is in time.
struct Timing {
    /// The anchors of this time round, the latest last.
    anchors: Vec<Anchor>,
    /// The next tempo change to make an anchor for.
    next_change: usize,
    /// The latest instant anything handed over is due, delays included: the
    /// play is not over before it, or the last delayed events would be
    /// taken back unsent.
    last_due: Instant,
    /// The loop's latest jump back to its start, kept until the next one, so
    /// a release or change of the loop before the jump sounds can take it
    /// back.
    jump: Option<QueuedJump>,
}

impl Timing {
    /// An anchor for each tempo change at or before `position` not yet
    /// anchored, at the instant the anchor before it reaches the change.
    fn anchor_tempo_changes(
        &mut self,
        tempo_changes: &[TempoChange],
        position: ScorePosition,
    ) -> Result<(), String> {
        while let Some(change) = tempo_changes.get(self.next_change) {
            if change.position > position {
                break;
            }
            let before: Anchor = self.anchors[self.anchors.len() - 1];
            let instant: Instant = before
                .instant_at(change.position)
                .map_err(|error| error.to_string())?;
            self.anchors
                .push(Anchor::new(change.position, instant, change.tempo));
            self.next_change += 1;
        }
        Ok(())
    }
}

/// A loop's jump back to its start, and the play as it stood just before
/// the jump.
struct QueuedJump {
    /// When the start sounds again: the instant the end would have.
    instant: Instant,
    /// The anchors of the time round that ended at the jump.
    anchors: Vec<Anchor>,
    /// The next tempo change of that time round.
    next_change: usize,
    /// Where that time round was in its events: its next event is the
    /// first one past its end.
    place: Place,
    /// The notes sounding as that time round stood.
    sounding: SoundingNotes,
}

/// Hands `event` over for `at`, and notes what it starts or ends.
fn hand_over<O: EventOutput>(
    output: &O,
    event: &ScheduledEvent,
    at: Instant,
    timing: &mut Timing,
    sounding: &mut SoundingNotes,
) -> Result<(), String> {
    send(output, event, at, &timing.anchors)?;
    track_sounding(sounding, event, at, &timing.anchors);
    if at > timing.last_due {
        timing.last_due = at;
    }
    Ok(())
}

/// A loop comes round: its start sounds at `end_instant`, the instant the
/// end would have, with the start's tempo. The play as it stood is kept in
/// `timing.jump`.
fn come_round(
    play: &PlayRequest,
    place: &mut Place,
    timing: &mut Timing,
    sounding: &SoundingNotes,
    end_instant: Instant,
) {
    let start: ScorePosition = ScorePosition::from_ticks(play.start_ticks);
    let anchors_before: Vec<Anchor> = std::mem::replace(
        &mut timing.anchors,
        vec![Anchor::new(start, end_instant, tempo_at(play, start))],
    );
    let next_change_before: usize = std::mem::replace(
        &mut timing.next_change,
        play.tempo_changes
            .partition_point(|change: &TempoChange| change.position <= start),
    );
    timing.jump = Some(QueuedJump {
        instant: end_instant,
        anchors: anchors_before,
        next_change: next_change_before,
        place: place.clone(),
        sounding: sounding.clone(),
    });
    place.round_again();
}

/// A loop released or changed in the last moments before its jump back
/// (Musical Time and Clock, section 8, loop release): a jump that has not
/// sounded yet is taken back. The events queued from the jump's instant on
/// are removed; the time round before the jump stands again, so the play
/// goes on from its end as if the jump had never been queued. A jump that
/// has sounded stays.
fn take_back_jump<O: EventOutput>(
    output: &O,
    (play, place, timing): (&PlayRequest, &mut Place, &mut Timing),
    sounding: &mut SoundingNotes,
    muted: &BTreeSet<String>,
) -> Result<(), String> {
    let Some(jump) = timing.jump.take() else {
        return Ok(());
    };
    if output.now()? >= jump.instant {
        return Ok(());
    }
    output.remove_queued_events_from(jump.instant)?;
    timing.anchors = jump.anchors;
    timing.next_change = jump.next_change;
    *place = jump.place;
    *sounding = jump.sounding;
    // The removal also took the time round's own events due from the
    // jump's instant on: its Note Offs at the end, and a delayed track's
    // last events. They are handed over again. None of them is due later
    // after its position than the largest delay of any event; with no
    // events there is nothing to scan, so zero is harmless.
    let largest_delay: Duration = play
        .events
        .iter()
        .map(|event: &ScheduledEvent| event.delay)
        .max()
        .unwrap_or(Duration::ZERO);
    let pass_start: ScorePosition = timing.anchors[0].position();
    let mut again: Vec<(usize, Instant)> = Vec::new();
    for index in (0..place.next).rev() {
        let event: &ScheduledEvent = &play.events[index];
        if event.position < pass_start {
            break;
        }
        let sounds_at: Instant = instant_in(&timing.anchors, event.position)?;
        let latest: Instant = sounds_at
            .checked_add(largest_delay)
            .map_err(|error| error.to_string())?;
        if latest < jump.instant {
            break;
        }
        let at: Instant = sounds_at
            .checked_add(event.delay)
            .map_err(|error| error.to_string())?;
        let lead: Duration = send_lead(event, &timing.anchors);
        // A touching note-off goes out earlier than `at` by its lead.
        let due: Instant = at.ns().checked_sub(lead.ns()).map_or(at, Instant::from_ns);
        if due >= jump.instant && !held_back(event, muted) {
            again.push((index, at));
        }
    }
    for (index, at) in again.into_iter().rev() {
        hand_over(output, &play.events[index], at, timing, sounding)?;
    }
    Ok(())
}

/// Takes a request waiting while playing, if any. A change of the muted
/// tracks, or of the events after an edit, is carried out here and kept for
/// the rest of the play, loops included; End Loop lets the play run on past
/// the loop's end; any other request ends the play.
fn take_request<O: EventOutput>(
    output: &O,
    requests: &Receiver<Request>,
    (play, place, timing): (&mut PlayRequest, &mut Place, &mut Timing),
    sounding: &mut SoundingNotes,
    muted: &mut BTreeSet<String>,
) -> Result<WhilePlaying, String> {
    match requests.try_recv() {
        Ok(Request::Stop) => Ok(WhilePlaying::End(None)),
        Ok(Request::SetMuted(now_muted)) => {
            end_newly_muted(output, sounding, muted, &now_muted)?;
            *muted = now_muted;
            Ok(WhilePlaying::GoOn)
        }
        Ok(Request::ReplaceEvents(changed)) => {
            // The jump kept counts in the old events; it stays as queued.
            timing.jump = None;
            replace_events(output, play, place, sounding, *changed)?;
            Ok(WhilePlaying::GoOn)
        }
        Ok(Request::EndLoop) => {
            // The events past the loop's end are already in the play, and
            // their instants follow from the anchors as they stand, so the
            // play goes on past the end without a break.
            if play.looping {
                take_back_jump(output, (play, place, timing), sounding, muted)?;
                play.looping = false;
                play.end_ticks = None;
                place.pass_end = None;
            }
            Ok(WhilePlaying::GoOn)
        }
        Ok(Request::ChangeLoop(change)) => {
            // A jump not yet sounded is taken back, so the changed loop
            // decides afresh where this time round ends and where it goes.
            if play.looping {
                take_back_jump(output, (play, place, timing), sounding, muted)?;
                change_loop(play, place, &change);
            }
            Ok(WhilePlaying::GoOn)
        }
        Ok(request) => Ok(WhilePlaying::End(Some(request))),
        Err(TryRecvError::Empty) => Ok(WhilePlaying::GoOn),
        Err(TryRecvError::Disconnected) => Ok(WhilePlaying::End(Some(Request::Quit))),
    }
}

/// The loop goes on as `change` makes it, from where the play is: the
/// events and their instants are untouched, so nothing breaks off. At the
/// end of this time round the loop comes round to the new start. When the
/// play has already passed the new end, this time round ends instead at
/// the end of the entry playing, the first end the play has not passed.
fn change_loop(play: &mut PlayRequest, place: &mut Place, change: &LoopChange) {
    play.start_ticks = change.start_ticks;
    play.end_ticks = Some(change.end_ticks);
    let start: ScorePosition = ScorePosition::from_ticks(change.start_ticks);
    place.first_event = play
        .events
        .partition_point(|event: &ScheduledEvent| event.position < start);
    let new_end: ScorePosition = ScorePosition::from_ticks(change.end_ticks);
    let handed: &[ScheduledEvent] = &play.events[..place.next];
    let pass_end: Option<ScorePosition> = std::iter::once(new_end)
        .chain(
            change
                .entry_ends_ticks
                .iter()
                .map(|end_ticks: &u64| ScorePosition::from_ticks(*end_ticks))
                .filter(|end: &ScorePosition| *end > new_end),
        )
        .chain(
            play.events
                .last()
                .map(|event: &ScheduledEvent| event.position),
        )
        .find(|end: &ScorePosition| can_end_at(*end, place.last_handed, handed));
    // The loop's own end, when the play has not passed it.
    place.pass_end = pass_end.filter(|end: &ScorePosition| *end != new_end);
}

/// Whether this time round can still end at `end`: nothing past it has
/// been handed over. A Note Off at `end` belongs to the time round that
/// ends there; any other event at `end` begins the next.
fn can_end_at(
    end: ScorePosition,
    last_handed: Option<ScorePosition>,
    handed: &[ScheduledEvent],
) -> bool {
    match last_handed {
        None => true,
        Some(last) if last < end => true,
        Some(last) if last == end => handed
            .iter()
            .rev()
            .take_while(|event: &&ScheduledEvent| event.position == end)
            .all(|event: &ScheduledEvent| ends_a_note(event.action)),
        Some(_) => false,
    }
}

/// The play goes on with `changed` in place of its events, from the same
/// place: past every event at or before the last position passed, so
/// nothing is handed over twice. A note still sounding whose Note Off the
/// new events no longer hold (its pitch was changed) is ended at once, so
/// it is not left sounding; the changed note sounds from its next start.
fn replace_events<O: EventOutput>(
    output: &O,
    play: &mut PlayRequest,
    place: &mut Place,
    sounding: &mut SoundingNotes,
    changed: ChangedEvents,
) -> Result<(), String> {
    play.events = changed.events;
    play.note_outputs = changed.note_outputs;
    let start: ScorePosition = ScorePosition::from_ticks(play.start_ticks);
    place.first_event = play
        .events
        .partition_point(|event: &ScheduledEvent| event.position < start);
    place.next = match place.last_handed {
        Some(last) => play
            .events
            .partition_point(|event: &ScheduledEvent| event.position <= last),
        None => place.first_event,
    };
    let now: Instant = output.now()?;
    let ahead: &[ScheduledEvent] = &play.events[place.next..];
    for note in sounding.awaiting_note_off() {
        let still_ended: bool = ahead.iter().any(|event: &ScheduledEvent| {
            event.port == note.port && ends_note(event.action, note.channel, note.note)
        });
        if still_ended {
            continue;
        }
        output
            .send_note_off_now(
                note.port.as_str(),
                note.channel.wire_value(),
                note.note.value(),
            )
            .map_err(|error| format!("Ending changed note {}: {error}", note.note.value()))?;
        sounding.ending(&note.port, note.channel, note.note, now);
    }
    Ok(())
}

/// Whether `action` is a Note Off of `note` on `channel`.
fn ends_note(action: OutputAction, channel: MidiChannel, note: NoteNumber) -> bool {
    match action {
        OutputAction::NoteOff {
            channel: off_channel,
            note: off_note,
        }
        | OutputAction::LegatoNoteOff {
            channel: off_channel,
            note: off_note,
        }
        | OutputAction::TouchingNoteOff {
            channel: off_channel,
            note: off_note,
            ..
        } => off_channel == channel && off_note == note,
        _ => false,
    }
}

/// Where the song is at `now`, for the window.
fn publish_position(shared: &Shared, anchors: &[Anchor], now: Instant) {
    let Some(anchor) = anchors
        .iter()
        .rev()
        .find(|anchor: &&Anchor| anchor.instant() <= now)
    else {
        // Before the first event: the start.
        if let Some(first) = anchors.first() {
            shared
                .position_ticks
                .store(first.position().ticks(), Ordering::Relaxed);
        }
        return;
    };
    if let Ok(position) = anchor.position_at(now) {
        shared
            .position_ticks
            .store(position.ticks(), Ordering::Relaxed);
    }
}

/// A note-on described for the report: the port, the note number, and how
/// long after the play's first instant it is due.
fn first_note_text(event: &ScheduledEvent, at: Instant, first_instant: Instant) -> Option<String> {
    let OutputAction::NoteOn { note, .. } = event.action else {
        return None;
    };
    let after_ms: u64 = at
        .checked_sub(first_instant)
        .map_or(0, |after| after.ns() / 1_000_000);
    Some(format!(
        "{} note {} at +{after_ms} ms",
        event.port.as_str(),
        note.value()
    ))
}

/// How far ahead of its instant the output must be given an event: a
/// note-off placed before the next note-on is sent earlier than that
/// note-on by the larger of the output's lead and the studio's gap.
fn send_lead(event: &ScheduledEvent, anchors: &[Anchor]) -> Duration {
    match event.action {
        OutputAction::TouchingNoteOff {
            note_on_position,
            retrigger_gap,
            ..
        } if anchors
            .first()
            .is_none_or(|start: &Anchor| note_on_position >= start.position()) =>
        {
            if retrigger_gap > TOUCHING_NOTE_OFF_LEAD {
                retrigger_gap
            } else {
                TOUCHING_NOTE_OFF_LEAD
            }
        }
        _ => Duration::ZERO,
    }
}

/// The track that made `event`: its notes or its cues. `None` for the
/// Timing Clock, which is never muted.
fn track_of(event: &ScheduledEvent) -> Option<&str> {
    match &event.source {
        EventSource::Notes { track_name } | EventSource::Cue { track_name, .. } => {
            Some(track_name.as_str())
        }
        EventSource::TimingClock => None,
    }
}

/// Whether `event` is held back because its track is muted: a note-on, a
/// control change or a program change. Note-offs still go, so a note
/// started before the mute is let go; Start, Stop and the clock always go.
fn held_back(event: &ScheduledEvent, muted: &BTreeSet<String>) -> bool {
    let silenced_kind: bool = matches!(
        event.action,
        OutputAction::NoteOn { .. }
            | OutputAction::ControlChange { .. }
            | OutputAction::ProgramChange { .. }
    );
    silenced_kind && track_of(event).is_some_and(|track_name| muted.contains(track_name))
}

/// The tracks muted from now on are `now_muted`; those not in `was_muted`
/// have their sounding notes ended at once, as Stop ends every note.
fn end_newly_muted<O: EventOutput>(
    output: &O,
    sounding: &mut SoundingNotes,
    was_muted: &BTreeSet<String>,
    now_muted: &BTreeSet<String>,
) -> Result<(), String> {
    let now: Instant = output.now()?;
    for track_name in now_muted.difference(was_muted) {
        for note in sounding.sounding_on_track(track_name, now) {
            output
                .send_note_off_now(
                    note.port.as_str(),
                    note.channel.wire_value(),
                    note.note.value(),
                )
                .map_err(|error| {
                    format!(
                        "Muting \"{track_name}\": ending note {}: {error}",
                        note.note.value()
                    )
                })?;
        }
    }
    Ok(())
}

/// Notes which notes `event`, just handed over for `at`, starts or ends.
fn track_sounding(
    sounding: &mut SoundingNotes,
    event: &ScheduledEvent,
    at: Instant,
    anchors: &[Anchor],
) {
    match event.action {
        OutputAction::NoteOn { channel, note, .. } => {
            // A note-on always comes from a track's notes. Were one to come
            // without a track, no mute could end it early, which is
            // harmless: Stop still ends it.
            sounding.started(&event.port, channel, note, track_of(event).unwrap_or(""));
        }
        OutputAction::NoteOff { channel, note } | OutputAction::LegatoNoteOff { channel, note } => {
            sounding.ending(&event.port, channel, note, at);
        }
        OutputAction::TouchingNoteOff { channel, note, .. } => {
            // The output sends it earlier than `at` by the send lead. If
            // that would come before instant 0, `at` is kept: a later
            // instant only risks one extra, harmless Note Off at Stop.
            let lead: Duration = send_lead(event, anchors);
            let due: Instant = at.ns().checked_sub(lead.ns()).map_or(at, Instant::from_ns);
            sounding.ending(&event.port, channel, note, due);
        }
        OutputAction::ClockPulse
        | OutputAction::ControlChange { .. }
        | OutputAction::ProgramChange { .. }
        | OutputAction::Transport(_) => {}
    }
}

/// How late handing `event` over at `now` is, when it is: after the instant
/// the output must send it.
fn lateness(
    now: Instant,
    event: &ScheduledEvent,
    at: Instant,
    anchors: &[Anchor],
) -> Result<Option<Duration>, String> {
    let needed_by: Instant = now
        .checked_add(send_lead(event, anchors))
        .map_err(|error| error.to_string())?;
    Ok(needed_by
        .checked_sub(at)
        .ok()
        .filter(|late| *late > Duration::ZERO))
}

fn send<O: EventOutput>(
    output: &O,
    event: &ScheduledEvent,
    at: Instant,
    anchors: &[Anchor],
) -> Result<(), String> {
    let port: &str = event.port.as_str();
    match event.action {
        OutputAction::ClockPulse => output.clock_pulse(port, at),
        OutputAction::NoteOn {
            channel,
            note,
            velocity,
        } => output.note_on(
            port,
            at,
            channel.wire_value(),
            note.value(),
            velocity.value(),
        ),
        OutputAction::NoteOff { channel, note } | OutputAction::LegatoNoteOff { channel, note } => {
            output.note_off(port, at, channel.wire_value(), note.value())
        }
        OutputAction::TouchingNoteOff {
            channel,
            note,
            note_on_position,
            ..
        } if anchors
            .first()
            .is_some_and(|start: &Anchor| note_on_position < start.position()) =>
        {
            // The note started before the place playing started from, so
            // its note-on was never sent and there is nothing to shorten.
            output.note_off(port, at, channel.wire_value(), note.value())
        }
        OutputAction::TouchingNoteOff {
            channel,
            note,
            note_on_position,
            retrigger_gap,
        } => {
            let note_on_at: Instant = instant_in(anchors, note_on_position)?
                .checked_add(event.delay)
                .map_err(|error| error.to_string())?;
            output.note_off_before_note_on(
                port,
                note_on_at,
                at,
                retrigger_gap,
                channel.wire_value(),
                note.value(),
            )
        }
        OutputAction::ControlChange {
            channel,
            controller,
            value,
        } => output.control_change(
            port,
            at,
            channel.wire_value(),
            controller.value(),
            value.value(),
        ),
        OutputAction::ProgramChange { channel, program } => {
            output.program_change(port, at, channel.wire_value(), program.value())
        }
        OutputAction::Transport(TransportMessage::Start) => output.start(port, at),
        OutputAction::Transport(TransportMessage::Stop) => output.stop(port, at),
        OutputAction::Transport(TransportMessage::Continue) => output.continue_(port, at),
    }
}

/// The instant of `position`, from the last anchor at or before it.
fn instant_in(anchors: &[Anchor], position: ScorePosition) -> Result<Instant, String> {
    let anchor: &Anchor = anchors
        .iter()
        .rev()
        .find(|anchor: &&Anchor| anchor.position() <= position)
        .or_else(|| anchors.first())
        .ok_or_else(|| String::from("no anchor to count a position from"))?;
    anchor
        .instant_at(position)
        .map_err(|error| error.to_string())
}
