//! Meter marks on the lead line (Song Notation, "Meter marks on the lead
//! line"): a section's meter changes from a bar on, to any meter. Checked
//! from text as the loader and the planner take it.

// A test may unwrap: a failure here is the test failing.
#![allow(clippy::unwrap_used)]

use player::song_plan::{SongPlan, TempoChange, plan_song};
use song_text::parse_error::ParseError;
use song_text::song_file::parse_song;
use song_text::studio_file::parse_studio;
use vocabulary::song::Song;
use vocabulary::time_signature::TimeSignature;

const SONG: &str = include_str!("../../../songs_canonical/meter_marks/meter_marks.song");
const STUDIO: &str = include_str!("../../../songs_canonical/meter_marks/meter_marks.studio");

const QUARTER_TICKS: u64 = vocabulary::ticks::TICKS_PER_QUARTER_NOTE;
const EIGHTH_TICKS: u64 = vocabulary::ticks::TICKS_PER_EIGHTH_NOTE;
/// Where each section starts, in quarter notes: "Four and five" is 4 + 5 +
/// 4 + 5 = 18 q, "Waltz" 2 × 3 = 6 q, "Odd" 4 + 3.5 + 4 = 11.5 q, "Repeat"
/// 4 + 3 + 4 + 3 + 4 = 18 q.
const WALTZ_TICKS: u64 = 18 * QUARTER_TICKS;
const ODD_TICKS: u64 = WALTZ_TICKS + 6 * QUARTER_TICKS;
const REPEAT_TICKS: u64 = ODD_TICKS + 11 * QUARTER_TICKS + EIGHTH_TICKS;
const SIX_AND_NINE_TICKS: u64 = REPEAT_TICKS + 18 * QUARTER_TICKS;

const FOUR_AND_FIVE: usize = 0;
const ODD: usize = 2;
const REPEAT: usize = 3;
const SIX_AND_NINE: usize = 4;

fn meter(pulses_per_bar: u8, pulses_per_whole_note: u8) -> TimeSignature {
    TimeSignature::new(pulses_per_bar, pulses_per_whole_note).unwrap()
}

fn song() -> Song {
    parse_song("meter_marks.song", SONG).unwrap()
}

fn plan() -> SongPlan {
    let studio = parse_studio("meter_marks.studio", STUDIO).unwrap();
    plan_song(&song(), &studio).unwrap()
}

fn bass_start_ticks() -> Vec<u64> {
    plan()
        .note_tracks
        .iter()
        .find(|track| track.track_name() == "Bass")
        .unwrap()
        .notes()
        .iter()
        .map(|note| note.start_ticks)
        .collect()
}

/// The meter of each bar of section `index`, as played.
fn meters_of(song: &Song, index: usize) -> Vec<TimeSignature> {
    let section = &song.sections()[index];
    (0..section.bar_count() as usize)
        .map(|bar: usize| section.bar_meters().meter_of_bar(bar))
        .collect()
}

#[test]
fn a_mark_changes_the_meter_until_the_next() {
    let song: Song = song();
    assert_eq!(
        meters_of(&song, FOUR_AND_FIVE),
        vec![meter(4, 4), meter(5, 4), meter(4, 4), meter(5, 4)]
    );
    assert!(song.sections()[1].bar_meters().is_uniform());
}

#[test]
fn any_meter_may_follow_any_other() {
    let song: Song = song();
    assert_eq!(
        meters_of(&song, ODD),
        vec![meter(4, 4), meter(7, 8), meter(4, 4)]
    );
    assert_eq!(
        meters_of(&song, SIX_AND_NINE),
        vec![meter(6, 8), meter(9, 8)]
    );
}

#[test]
fn a_mark_inside_a_repeat_holds_to_its_last_bar() {
    // Played 1 2 1 2 3: bar 2 is 3/4 each time through, bar 1 keeps 4/4
    // the second time, and bar 3 after the repeat is 4/4 again.
    assert_eq!(
        meters_of(&song(), REPEAT),
        vec![
            meter(4, 4),
            meter(3, 4),
            meter(4, 4),
            meter(3, 4),
            meter(4, 4)
        ]
    );
}

#[test]
fn notes_start_where_each_bar_of_each_meter_starts() {
    let starts: Vec<u64> = bass_start_ticks();
    // "Four and five": 4 quarter notes, then 5, then 4, then 5.
    assert_eq!(starts[4], 4 * QUARTER_TICKS);
    assert_eq!(starts[9], 9 * QUARTER_TICKS);
    assert_eq!(starts[13], 13 * QUARTER_TICKS);
    assert_eq!(starts[18], WALTZ_TICKS);
    // "Odd": the bar after the 7/8 bar starts 3.5 quarter notes later.
    assert_eq!(starts[28], ODD_TICKS + 7 * QUARTER_TICKS + EIGHTH_TICKS);
    // "Repeat": 4/4, 3/4, 4/4, 3/4, 4/4.
    assert_eq!(starts[31], REPEAT_TICKS + 7 * QUARTER_TICKS);
    assert_eq!(starts[32], REPEAT_TICKS + 11 * QUARTER_TICKS);
    assert_eq!(starts[33], REPEAT_TICKS + 14 * QUARTER_TICKS);
    // "Six and nine": 6/8, then 9/8.
    assert_eq!(starts[34], SIX_AND_NINE_TICKS);
    assert_eq!(starts[36], SIX_AND_NINE_TICKS + 6 * EIGHTH_TICKS);
    assert_eq!(starts.len(), 39);
}

#[test]
fn the_song_is_as_long_as_its_bars() {
    assert_eq!(
        plan().stretch_length.ticks(),
        SIX_AND_NINE_TICKS + 15 * EIGHTH_TICKS
    );
}

#[test]
fn the_tempo_changes_only_where_the_sections_beat_changes() {
    let plan: SongPlan = plan();
    assert_eq!(plan.tempo.milli_quarters_per_minute(), 100_000);
    let changes: Vec<(u64, u64)> = plan
        .tempo_changes
        .iter()
        .map(|change: &TempoChange| {
            (
                change.position.ticks(),
                change.tempo.milli_quarters_per_minute(),
            )
        })
        .collect();
    // The 5/4, 3/4 and 7/8 bars keep counting quarter notes; only "Six and
    // nine" counts a dotted quarter beat: 100 beats/min is 150000 mq/min.
    assert_eq!(changes, vec![(SIX_AND_NINE_TICKS, 150_000)]);
}

fn refused(file_name: &str, text: &str, expected: &str) -> ParseError {
    let errors: Vec<ParseError> = parse_song(file_name, text).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].message().contains(expected),
        "expected {expected:?} in {:?}",
        errors[0].message()
    );
    errors.into_iter().next().unwrap()
}

#[test]
fn meter_control_track() {
    refused(
        "meter_control_track.song",
        include_str!("../../../songs_canonical/meter_marks/meter_control_track.song"),
        "meter_control no longer exists",
    );
}

#[test]
fn tempo_control_track() {
    refused(
        "tempo_control_track.song",
        include_str!("../../../songs_canonical/meter_marks/tempo_control_track.song"),
        "tempo_control no longer exists",
    );
}

#[test]
fn bar_not_the_bars_meter() {
    let error: ParseError = refused(
        "bar_not_the_bars_meter.song",
        include_str!("../../../songs_canonical/meter_marks/bar_not_the_bars_meter.song"),
        "bar 2 is 5/4 and short by a quarter note",
    );
    // The Bass line is on line 19 of the file, counting its two comment lines.
    assert_eq!(error.line_number(), 19);
}

#[test]
fn mark_in_first_bar() {
    refused(
        "mark_in_first_bar.song",
        include_str!("../../../songs_canonical/meter_marks/mark_in_first_bar.song"),
        "the section's first bar has the section's meter",
    );
}

#[test]
fn mark_not_on_lead() {
    refused(
        "mark_not_on_lead.song",
        include_str!("../../../songs_canonical/meter_marks/mark_not_on_lead.song"),
        "a meter mark goes on the first voice layer of the lead track",
    );
}

#[test]
fn two_marks_in_a_bar() {
    refused(
        "two_marks_in_a_bar.song",
        include_str!("../../../songs_canonical/meter_marks/two_marks_in_a_bar.song"),
        "a bar holds one meter mark",
    );
}

#[test]
fn mark_with_grouping() {
    refused(
        "mark_with_grouping.song",
        include_str!("../../../songs_canonical/meter_marks/mark_with_grouping.song"),
        "a meter mark takes no grouping yet",
    );
}

#[test]
fn section_without_meter() {
    refused(
        "section_without_meter.song",
        include_str!("../../../songs_canonical/meter_marks/section_without_meter.song"),
        "has no meter",
    );
}
