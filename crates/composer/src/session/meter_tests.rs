//! Tests of B M, the meter dialog, and its fitting of the bars (Meter
//! Change Heuristic), on `songs_canonical/meter_change/meter_change.song`.

use super::*;
use crate::library::Libraries;

const SONG: &str = include_str!("../../../../songs_canonical/meter_change/meter_change.song");

const GROW: usize = 0;
const SHRINK: usize = 1;
const REPEAT: usize = 2;
const MARKED: usize = 3;
const POINTS: usize = 4;
const S2: usize = 5;
const KEYS: usize = 0;

#[test]
fn dynamics_of_one_tick_points_are_written_again_for_the_new_meter() {
    // The case that failed in a demo song: "pp <" holds a level of one
    // tick, which rests on the beat cannot follow.
    let mut session: Session = dialog_on(POINTS, 1);
    session.handle(Command::Left);
    session.handle(Command::Commit);
    assert!(session.meter_dialog().is_none(), "{}", message(&session));
    assert_eq!(meters(&session, POINTS), ["4/4", "3/4", "3/4"]);
    expect_text(
        &session,
        "line \"Keys\"  | I:q r:q r:h | meter 3/4 V:h V7:q | vi7:h. |",
    );
    // "pp <" fits any meter; ff stays on the last beat.
    expect_text(
        &session,
        "line \"Bass\"  dynamics  | r:w | pp < | r:q r:q ff:q |",
    );
}

#[test]
fn a_pattern_on_the_demo_section_fits_its_bars_and_dynamics() {
    // "Points", from a demo song: 4/4 then 3/4 from bar 2. Bar 2 keeps
    // 4/4; bar 3 becomes 3/4, its dynamics fitted with the notes.
    let mut session: Session = dialog_on(POINTS, 1);
    press_button(&mut session, MeterRow::AddMeter);
    for _ in 0..3 {
        session.handle(Command::Up);
    }
    session.handle(Command::Left);
    session.handle(Command::Commit);
    assert!(session.meter_dialog().is_none(), "{}", message(&session));
    assert_eq!(meters(&session, POINTS), ["4/4", "4/4", "3/4"]);
    expect_text(
        &session,
        "line \"Keys\"  | I:q r:q r:h | meter 4/4 3/4 V:h V7:h | vi7:h. |",
    );
    expect_text(
        &session,
        "line \"Bass\"  | C2:q. C2:e r:h | G2:q B2:q B2:q B2:q | C3:q E3:q E3:q |",
    );
    // The song read back plays.
    assert!(read_song("meter_change.song", text(&session)).is_ok());
}

/// F3 with the meter dialog open on bar `bar` (from 0) of `entry`.
fn dialog_on(entry: usize, bar: usize) -> Session {
    let document: SongDocument = SongDocument::new("meter_change.song", SONG.to_string()).unwrap();
    // The tests use no library.
    let libraries: Libraries = Libraries::read("p.library", "", "r.library", "").unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    session.handle(Command::SelectBar { entry, bar });
    session.handle(Command::SelectTrack(KEYS));
    session.handle(Command::OpenMeter);
    assert!(session.meter_dialog().is_some(), "{:?}", session.message());
    session
}

fn text(session: &Session) -> &str {
    session.document().text()
}

fn message(session: &Session) -> String {
    session
        .message()
        .map_or_else(String::new, |message: &Message| message.text.clone())
}

fn expect_text(session: &Session, wanted: &str) {
    assert!(
        text(session).contains(wanted),
        "wanted {wanted:?} in:\n{}",
        text(session)
    );
}

/// The meter of each bar of `entry`, as played.
fn meters(session: &Session, entry: usize) -> Vec<String> {
    session.timeline().entries[entry]
        .bars
        .iter()
        .map(|bar| bar.meter.to_string())
        .collect()
}

#[test]
fn the_dialog_opens_on_the_meter_in_force() {
    let session: Session = dialog_on(MARKED, 1);
    let dialog: &MeterDialog = session.meter_dialog().unwrap();
    assert_eq!(dialog.title(), "Meter from bar 2");
    assert_eq!(dialog.in_force, "3/4");
    assert_eq!(dialog.meters, vec![(3, 4)]);
}

/// Down to the buttons, then right to `button`.
fn press_button(session: &mut Session, button: MeterRow) {
    for _ in 0..3 {
        session.handle(Command::Down);
    }
    let place: usize = MeterRow::BUTTONS
        .iter()
        .position(|candidate| *candidate == button)
        .unwrap();
    for _ in 0..place {
        session.handle(Command::Right);
    }
    session.handle(Command::Commit);
}

#[test]
fn a_pattern_from_a_bar_alternates_until_the_sections_end() {
    // "Grow" from bar 2: 4/4 then 3/4, again and again.
    let mut session: Session = dialog_on(GROW, 1);
    press_button(&mut session, MeterRow::AddMeter);
    // The copy is the one the figures change: up to Upper, one down.
    for _ in 0..3 {
        session.handle(Command::Up);
    }
    session.handle(Command::Left);
    assert_eq!(session.meter_dialog().unwrap().chosen_label(), "4/4 3/4");
    session.handle(Command::Commit);
    assert!(session.meter_dialog().is_none(), "{}", message(&session));
    assert_eq!(meters(&session, GROW), ["4/4", "4/4", "3/4"]);
    expect_text(
        &session,
        "line \"Keys\"  | I:h V:h | meter 4/4 3/4 IV:w | I:h. |",
    );
    // The time signatures stand once, where the pattern starts.
    let starts: Vec<Option<Vec<String>>> = session.timeline().entries[GROW]
        .bars
        .iter()
        .map(|bar| {
            bar.meter_pattern
                .as_ref()
                .map(|pattern| pattern.iter().map(ToString::to_string).collect())
        })
        .collect();
    assert_eq!(
        starts,
        vec![
            Some(vec![String::from("4/4")]),
            Some(vec![String::from("4/4"), String::from("3/4")]),
            None
        ]
    );
}

#[test]
fn a_pattern_on_bar_one_is_the_sections_meter() {
    let mut session: Session = dialog_on(SHRINK, 0);
    press_button(&mut session, MeterRow::AddMeter);
    for _ in 0..3 {
        session.handle(Command::Up);
    }
    session.handle(Command::Left);
    session.handle(Command::Commit);
    assert!(session.meter_dialog().is_none(), "{}", message(&session));
    assert_eq!(meters(&session, SHRINK), ["4/4", "3/4"]);
    expect_text(
        &session,
        "section \"Shrink\"  key C major\n  meter 4/4 3/4\n",
    );
}

#[test]
fn a_longer_bar_holds_the_lead_chord_and_rests_the_other_lines() {
    let mut session: Session = dialog_on(GROW, 1);
    session.handle(Command::Right);
    assert_eq!(session.meter_dialog().unwrap().chosen_label(), "5/4");
    session.handle(Command::Commit);
    assert!(session.meter_dialog().is_none(), "{}", message(&session));
    assert_eq!(meters(&session, GROW), ["4/4", "5/4", "5/4"]);
    // The chord is held, tied, into the new beat; the bass and the cue
    // line rest there; the crescendo fills its longer bar, and f holds for
    // a whole note, then no change.
    expect_text(
        &session,
        "line \"Keys\"  | I:h V:h | meter 5/4 IV:w~ /:q | I:w~ /:q |",
    );
    expect_text(
        &session,
        "line \"Bass\"  | C2:q C2:q G2:q G2:q | F2:w r:q | C2:w r:q |",
    );
    expect_text(
        &session,
        "line \"Keys\"  cue_line  | \"start\":w | r:w r:q | r:w r:q |",
    );
    expect_text(&session, "line \"Bass\"  dynamics  | p:w | < | f:w r:q |");
    assert!(
        message(&session).contains("Notes fitted in bar 2, 3"),
        "{}",
        message(&session)
    );
    // One edit: U takes it all back.
    session.handle(Command::Undo);
    assert_eq!(meters(&session, GROW), ["4/4", "4/4", "4/4"]);
}

#[test]
fn a_shorter_first_bar_changes_the_sections_meter() {
    let mut session: Session = dialog_on(SHRINK, 0);
    session.handle(Command::Left);
    session.handle(Command::Commit);
    assert!(session.meter_dialog().is_none(), "{}", message(&session));
    assert_eq!(meters(&session, SHRINK), ["3/4", "3/4"]);
    // What crosses the new end is shortened, what starts past it dropped.
    // On the dynamics line each mark keeps its beat: f stays on beat 3.
    expect_text(&session, "line \"Keys\"  | I:h V:q | IV:h. |");
    expect_text(&session, "line \"Bass\"  | C2:q C2:q G2:q | F2:h. |");
    expect_text(&session, "line \"Bass\"  dynamics  | p:q r:q f:q | mf:h. |");
}

#[test]
fn a_change_holds_to_the_next_mark_and_keeps_it() {
    // "Marked": 4/4, with 3/4 marked on bar 2. Bar 1 becomes 2/4; the mark
    // on bar 2 stays, and bars 2 and 3 keep 3/4.
    let mut session: Session = dialog_on(MARKED, 0);
    session.handle(Command::Left);
    session.handle(Command::Left);
    session.handle(Command::Commit);
    assert!(session.meter_dialog().is_none(), "{}", message(&session));
    assert_eq!(meters(&session, MARKED), ["2/4", "3/4", "3/4"]);
    expect_text(&session, "line \"Keys\"  | I:h | meter 3/4 V:h. | I:h. |");
}

/// F3 on bar `bar` (from 0) of `entry`, no dialog open.
fn bar_selected(entry: usize, bar: usize) -> Session {
    let mut session: Session = dialog_on(entry, bar);
    session.handle(Command::Cancel);
    session
}

#[test]
fn bars_with_a_meter_pattern_take_repeat_signs_and_new_bars() {
    // "S2" from DemoDec16: B % on bar 2 puts repeat signs round it.
    let mut session: Session = bar_selected(S2, 1);
    session.handle(Command::RepeatSigns);
    expect_text(
        &session,
        "line \"Keys\"  | i:q. |% i:q. %| meter 4/4 3/4 v:w | IV:h. |",
    );
    assert_eq!(
        meters(&session, S2),
        ["3/8", "3/8", "3/8", "4/4", "3/4", "4/4", "3/4"]
    );
    // B I after bar 1: a bar of rest in 3/8, the meter there.
    let mut session: Session = bar_selected(S2, 0);
    session.handle(Command::InsertBar(BarInsertPlace::Beside { after: true }));
    expect_text(&session, "line \"Keys\"  | i:q. | r:q. | i:q. |");
    assert_eq!(
        meters(&session, S2),
        ["3/8", "3/8", "3/8", "4/4", "3/4", "4/4", "3/4"]
    );
}

#[test]
fn a_change_inside_a_repeat_reaches_to_its_last_bar() {
    let mut session: Session = dialog_on(REPEAT, 1);
    session.handle(Command::Left);
    session.handle(Command::Commit);
    assert!(session.meter_dialog().is_none(), "{}", message(&session));
    // Played 1 2 1 2 3: bar 2 is 3/4 each time, bar 3 is 4/4 again.
    assert_eq!(
        meters(&session, REPEAT),
        ["4/4", "3/4", "4/4", "3/4", "4/4"]
    );
    expect_text(&session, "line \"Keys\"  |% I:w | meter 3/4 V:h. %| I:w |");
    expect_text(&session, "line \"Bass\"  |% C2:w | G2:h. %| C2:w |");
}

#[test]
fn remove_gives_the_bars_the_meter_before_the_mark() {
    let mut session: Session = dialog_on(MARKED, 1);
    press_button(&mut session, MeterRow::Remove);
    assert!(session.meter_dialog().is_none(), "{}", message(&session));
    assert_eq!(meters(&session, MARKED), ["4/4", "4/4", "4/4"]);
    expect_text(&session, "line \"Keys\"  | I:w | V:w | I:w |");
    expect_text(&session, "line \"Bass\"  | C2:w | G2:h. r:q | C2:h. r:q |");
}

#[test]
fn figures_that_make_no_meter_keep_the_dialog_open() {
    let mut session: Session = dialog_on(GROW, 1);
    // 15/8: a compound meter above 12/8, which the notation refuses.
    for _ in 0..11 {
        session.handle(Command::Right);
    }
    session.handle(Command::Down);
    session.handle(Command::Right);
    assert_eq!(session.meter_dialog().unwrap().chosen_label(), "15/8");
    session.handle(Command::Commit);
    let dialog: Option<&MeterDialog> = session.meter_dialog();
    assert!(
        dialog.is_some_and(|dialog| dialog.problem.is_some()),
        "{}",
        message(&session)
    );
}

#[test]
fn bar_one_has_no_mark_to_remove() {
    let mut session: Session = dialog_on(GROW, 0);
    press_button(&mut session, MeterRow::Remove);
    let dialog: &MeterDialog = session.meter_dialog().unwrap();
    assert!(
        dialog
            .problem
            .as_deref()
            .is_some_and(|problem| problem.contains("bar 1 has the section's meter")),
        "{:?}",
        dialog.problem
    );
}
