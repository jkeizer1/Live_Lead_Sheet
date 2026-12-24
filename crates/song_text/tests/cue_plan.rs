//! Cues on the cue lines of voice tracks (`docs/Architecture/Cue_Spec.md`,
//! section 2) realised in a studio: each voice track's cue lines send on the
//! port and channel the studio gives the track, a value or delay at the use
//! replaces or completes the definition's, each cue is sent after its
//! track's `delay_trigger` and its own delay, cues at one instant go top
//! cue line first, and a cue written `("1st repeat only")` is sent on the
//! first pass of its repeat only.

// A test may unwrap: a failure here is the test failing.
#![allow(clippy::unwrap_used)]

use player::schedule::{EventSource, ScheduledEvent, schedule};
use player::song_plan::{PlanError, SongPlan, plan_song};
use song_text::song_file::parse_song;
use song_text::studio_file::parse_studio;
use vocabulary::control_track::ControlTrack;
use vocabulary::duration::NANOSECONDS_PER_MILLISECOND;
use vocabulary::phrase_cue::{ChannelMessage, ControlCueMessage, PhraseCue, TransportMessage};
use vocabulary::song::{CueLineNumber, ElementContents, Line, LineElement, LineRole, Song};

const SONG: &str = include_str!("../../../songs_canonical/cue_plan/cue_plan.song");
const STUDIO: &str = include_str!("../../../songs_canonical/cue_plan/cue_plan.studio");
const STUDIO_WITHOUT_CHANNEL: &str =
    include_str!("../../../songs_canonical/cue_plan/cue_plan_without_channel.studio");

/// Ticks in a quarter note.
const QUARTER: u64 = vocabulary::ticks::TICKS_PER_QUARTER_NOTE;

fn song() -> Song {
    parse_song("cue_plan.song", SONG).unwrap()
}

fn plan() -> SongPlan {
    let studio = parse_studio("cue_plan.studio", STUDIO).unwrap();
    plan_song(&song(), &studio).unwrap()
}

fn control_track<'a>(plan: &'a SongPlan, name: &str) -> &'a ControlTrack {
    plan.control_tracks
        .iter()
        .find(|track: &&ControlTrack| track.name() == name)
        .unwrap()
}

/// What a cue sends, in a form the test can compare: the quarter note it
/// starts on, and the message's words.
fn sent(cue: &PhraseCue) -> (u64, String) {
    let words: String = match cue.message() {
        ControlCueMessage::Transport(TransportMessage::Start) => String::from("start"),
        ControlCueMessage::Transport(TransportMessage::Stop) => String::from("stop"),
        ControlCueMessage::Transport(TransportMessage::Continue) => String::from("continue"),
        ControlCueMessage::Channel { channel, message } => match message {
            ChannelMessage::ProgramChange { program } => {
                format!("ch{} program {}", channel.number(), program.value())
            }
            ChannelMessage::ControlChange { controller, value } => format!(
                "ch{} cc {} value {}",
                channel.number(),
                controller.value(),
                value.value()
            ),
            ChannelMessage::Note { note, .. } => {
                format!("ch{} note {}", channel.number(), note.value())
            }
        },
    };
    (cue.position().ticks() / QUARTER, words)
}

#[test]
fn defined_cues_take_their_values_from_the_definition_or_the_use() {
    let plan: SongPlan = plan();
    let cues: Vec<(u64, String)> = control_track(&plan, "SQ-1")
        .cues()
        .iter()
        .map(sent)
        .collect();
    let expected: Vec<(u64, &str)> = vec![
        // Bar 1: program 3 from the definition; program 5 at the use, which
        // overrides it; the value 64 at the use; the definition's value 100.
        // Cue line 2's Bank on beat 1 comes after cue line 1's program.
        (0, "ch1 program 3"),
        (0, "ch1 cc 0 value 1"),
        (1, "ch1 program 5"),
        (2, "ch1 cc 74 value 64"),
        (3, "ch1 cc 74 value 100"),
        // Bar 2: the use's 30 replaces the definition's 100; program 7 and
        // the LPF's 20 at their uses.
        (4, "ch1 cc 74 value 30"),
        (6, "ch1 program 7"),
        (7, "ch1 cc 74 value 20"),
        // Bar 3, first pass: the cue sent on the first repeat only, and the
        // Mod.
        (8, "ch1 cc 74 value 90"),
        (10, "ch1 cc 1 value 2"),
        // Bar 3, second pass: only the Mod; the first-repeat cue is a rest
        // here.
        (14, "ch1 cc 1 value 2"),
    ];
    assert_eq!(
        cues,
        expected
            .iter()
            .map(|&(quarter, words)| (quarter, words.to_string()))
            .collect::<Vec<(u64, String)>>()
    );
}

#[test]
fn each_voice_tracks_cue_lines_send_on_the_port_the_studio_gives_it() {
    let plan: SongPlan = plan();
    let sq1: &ControlTrack = control_track(&plan, "SQ-1");
    assert!(sq1.cues().iter().all(|cue| cue.port().as_str() == "SQ1"));
    let transport: &ControlTrack = control_track(&plan, "Transport");
    assert!(
        transport
            .cues()
            .iter()
            .all(|cue| cue.port().as_str() == "Clock")
    );
    // Start on beat 1 of bar 1; the plain stop on bar 5, the fifth bar
    // played, since bar 3 plays twice.
    let sent_transport: Vec<(u64, String)> = transport.cues().iter().map(sent).collect();
    assert_eq!(
        sent_transport,
        vec![(0, String::from("start")), (16, String::from("stop"))]
    );
}

#[test]
fn a_placed_cue_is_called_by_its_definitions_name() {
    let song: Song = song();
    assert_eq!(song.cue_definitions().len(), 7);
    let plan: SongPlan = plan();
    let names: Vec<String> = control_track(&plan, "SQ-1")
        .cues()
        .iter()
        .map(|cue| cue.name().to_string())
        .collect();
    assert_eq!(names[0], "program");
    assert_eq!(names[1], "Bank");
    assert_eq!(names[4], "LPF open");
    assert_eq!(names[9], "Mod");
}

#[test]
fn each_cue_takes_its_delay_from_the_use_or_the_definition() {
    let song: Song = song();
    let line: &Line = song.composed_sections()[0]
        .lines()
        .iter()
        .find(|line: &&Line| {
            line.track_name() == "SQ-1" && line.role() == LineRole::CueLine(CueLineNumber::FIRST)
        })
        .unwrap();
    let delays_ms: Vec<(String, u64)> = line
        .elements()
        .iter()
        .filter_map(|line_element: &LineElement| match line_element.contents() {
            Some(ElementContents::Cue(placed)) => Some((
                placed.written().to_string(),
                placed.delay().ns() / NANOSECONDS_PER_MILLISECOND,
            )),
            _ => None,
        })
        .collect();
    let expected: Vec<(&str, u64)> = vec![
        ("\"program\"", 0),
        ("\"program\" 5", 0),
        ("\"LPF\" 64", 0),
        // The definition's 5 ms.
        ("\"LPF open\"", 5),
        // The use's own 0 ms replaces the definition's 5 ms.
        ("\"LPF open\"(delay_cue:0ms) 30", 0),
        ("\"program\" 7", 0),
        ("\"LPF\" 20", 0),
        ("\"LPF\"(\"1st repeat only\", delay_cue:20ms) 90", 20),
        ("\"Mod\" 2", 0),
        // Bar 3 played again: the first-repeat cue is a rest there.
        ("\"Mod\" 2", 0),
    ];
    assert_eq!(
        delays_ms,
        expected
            .iter()
            .map(|&(written, delay)| (written.to_string(), delay))
            .collect::<Vec<(String, u64)>>()
    );
}

#[test]
fn a_voice_track_with_cue_lines_needs_a_channel() {
    let studio = parse_studio("cue_plan_without_channel.studio", STUDIO_WITHOUT_CHANNEL).unwrap();
    let refused: PlanError = plan_song(&song(), &studio).unwrap_err();
    let message: String = refused.to_string();
    assert!(
        message.contains("the studio gives track \"SQ-1\" no channel"),
        "{message}"
    );
    assert!(!message.contains("Transport"), "{message}");
}

#[test]
fn each_cue_is_sent_after_its_tracks_delay_trigger_and_its_own_delay() {
    let plan: SongPlan = plan();
    let delays_ms = |track_name: &str| -> Vec<(String, u64)> {
        control_track(&plan, track_name)
            .cues()
            .iter()
            .map(|cue: &PhraseCue| {
                (
                    cue.name().to_string(),
                    cue.delay().ns() / NANOSECONDS_PER_MILLISECOND,
                )
            })
            .collect()
    };
    // SQ-1's delay_trigger is 10 ms; each cue adds its own delay to it.
    let expected: Vec<(&str, u64)> = vec![
        ("program", 10),
        ("Bank", 10),
        ("program", 10),
        ("LPF", 10),
        // The definition's 5 ms.
        ("LPF open", 15),
        // The use's own 0 ms.
        ("LPF open", 10),
        ("program", 10),
        ("LPF", 10),
        // The use's own 20 ms.
        ("LPF", 30),
        ("Mod", 10),
        ("Mod", 10),
    ];
    assert_eq!(
        delays_ms("SQ-1"),
        expected
            .iter()
            .map(|&(name, delay)| (name.to_string(), delay))
            .collect::<Vec<(String, u64)>>()
    );
    // Transport has no delay_trigger and its cues none of their own.
    assert!(delays_ms("Transport").iter().all(|(_, delay)| *delay == 0));
    // Nothing the studio asks for is left unapplied.
    assert_eq!(plan.not_yet_applied, Vec::<String>::new());
}

#[test]
fn cues_at_one_instant_are_sent_top_cue_line_first() {
    let plan: SongPlan = plan();
    let events: Vec<ScheduledEvent> = schedule(
        &plan.clock_port,
        &plan.note_tracks,
        &plan.control_tracks,
        plan.stretch_length,
    )
    .unwrap();
    // On beat 1 of bar 1, cue line 1's program change goes before cue line
    // 2's Bank, though line 2 is written above line 1 and a control change
    // is not otherwise sent first.
    let sq1_at_start: Vec<String> = events
        .iter()
        .filter(|event: &&ScheduledEvent| {
            event.position.ticks() == 0 && event.port.as_str() == "SQ1"
        })
        .filter_map(|event: &ScheduledEvent| match &event.source {
            EventSource::Cue { cue_name, .. } => Some(cue_name.clone()),
            EventSource::TimingClock | EventSource::Notes { .. } => None,
        })
        .collect();
    assert_eq!(
        sq1_at_start,
        vec![String::from("program"), String::from("Bank")]
    );
}
