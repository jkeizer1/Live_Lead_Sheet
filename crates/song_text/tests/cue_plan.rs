//! Cues of the second design (`docs/Architecture/Cue_Spec.md`, section 11)
//! realised in a
//! studio: each cue control track sends on the port and channel the studio
//! gives it, a value at the use replaces or completes the definition's,
//! plain messages need no definition, and a cue written
//! `("1st repeat only")` is sent on the first pass of its repeat only.

// A test may unwrap: a failure here is the test failing.
#![allow(clippy::unwrap_used)]

use player::song_plan::{PlanError, SongPlan, plan_song};
use song_text::song_file::parse_song;
use song_text::studio_file::parse_studio;
use vocabulary::control_track::ControlTrack;
use vocabulary::phrase_cue::{ChannelMessage, ControlCueMessage, PhraseCue, TransportMessage};
use vocabulary::song::Song;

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
    let cues: Vec<(u64, String)> = control_track(&plan, "SQ-1 cues")
        .cues()
        .iter()
        .map(sent)
        .collect();
    let expected: Vec<(u64, &str)> = vec![
        // Bar 1: program 3 from the definition; program 5 at the use, which
        // the definition leaves to it; the value 64 at the use; the
        // definition's value 100.
        (0, "ch1 program 3"),
        (1, "ch1 program 5"),
        (2, "ch1 cc 74 value 64"),
        (3, "ch1 cc 74 value 100"),
        // Bar 2: the use's 30 replaces the definition's 100; two plain
        // messages, one written whole and one completed by its value.
        (4, "ch1 cc 74 value 30"),
        (6, "ch1 program 7"),
        (7, "ch1 cc 74 value 20"),
        // Bar 3, first pass: the cue sent on the first repeat only, and a
        // plain message written as "cc" with both its numbers after it.
        (8, "ch1 cc 74 value 90"),
        (10, "ch1 cc 1 value 2"),
        // Bar 3, second pass: only the plain message; the first-repeat cue
        // is a rest here.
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
fn each_cue_track_sends_on_the_port_the_studio_gives_it() {
    let plan: SongPlan = plan();
    let sq1: &ControlTrack = control_track(&plan, "SQ-1 cues");
    assert!(sq1.cues().iter().all(|cue| cue.port().as_str() == "SQ1"));
    let transport: &ControlTrack = control_track(&plan, "Transport cues");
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
fn a_placed_cue_keeps_its_name_and_how_it_was_written() {
    let song: Song = song();
    assert_eq!(song.cue_definitions().len(), 5);
    let plan: SongPlan = plan();
    let names: Vec<String> = control_track(&plan, "SQ-1 cues")
        .cues()
        .iter()
        .map(|cue| cue.name().to_string())
        .collect();
    // A defined cue is called by its name; a plain message by the message.
    assert_eq!(names[0], "Organ");
    assert_eq!(names[5], "program 7");
    assert_eq!(names[6], "cc 74 value 20");
}

#[test]
fn a_cue_track_placing_program_or_cc_needs_a_channel() {
    let studio = parse_studio("cue_plan_without_channel.studio", STUDIO_WITHOUT_CHANNEL).unwrap();
    let refused: PlanError = plan_song(&song(), &studio).unwrap_err();
    let message: String = refused.to_string();
    assert!(
        message.contains("cue track \"SQ-1 cues\" places \"Organ\", which goes on a channel"),
        "{message}"
    );
    // The transport cues need none.
    assert!(!message.contains("Transport cues"), "{message}");
}
