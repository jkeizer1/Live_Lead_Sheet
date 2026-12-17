//! Tests of the tempo mark dialog (B T in the Section Editor), on
//! `songs_canonical/tempo_mark_edit/tempo_mark_edit.song`.

use super::*;
use crate::library::Libraries;

const SONG: &str = include_str!("../../../../songs_canonical/tempo_mark_edit/tempo_mark_edit.song");
const PROGRESSIONS: &str =
    include_str!("../../../../songs_canonical/composer/composer_progressions.library");
const RHYTHMS: &str = include_str!("../../../../songs_canonical/composer/composer_rhythms.library");

const PLAIN: usize = 0;
const MARKED: usize = 1;
const RAMP: usize = 2;
const REPEATED: usize = 3;
const BASS: usize = 1;

/// The Section Editor with the dialog open on bar `bar` (from 0) of
/// `entry`, the bass line selected: one whole note per bar, so the bar's
/// note is element `bar`.
fn dialog_on(entry: usize, bar: usize) -> Session {
    let document: SongDocument =
        SongDocument::new("tempo_mark_edit.song", SONG.to_string()).unwrap();
    let libraries: Libraries =
        Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    session.handle(Command::SelectElement {
        entry,
        bar,
        track: BASS,
        element: bar,
        pass_number: 1,
    });
    session.handle(Command::OpenTempoMark);
    assert!(
        session.tempo_mark_dialog().is_some(),
        "{:?}",
        session.message()
    );
    session
}

fn dialog(session: &Session) -> &TempoMarkDialog {
    session.tempo_mark_dialog().unwrap()
}

/// Presses ↓ `count` times.
fn down(session: &mut Session, count: usize) {
    for _ in 0..count {
        session.handle(Command::Down);
    }
}

/// Empties the field under the cursor and types `typed` into it.
fn retype(session: &mut Session, typed: &str) {
    session.handle(Command::EntryKey(EntryKey::End));
    for _ in 0..8 {
        session.handle(Command::EntryKey(EntryKey::Backspace));
    }
    session.type_text(typed);
}

fn expect_text(session: &Session, wanted: &str) {
    let text: &str = session.document().text();
    assert!(text.contains(wanted), "wanted {wanted:?} in:\n{text}");
}

#[test]
fn a_mark_goes_on_the_lead_line_whichever_line_is_selected() {
    let mut session: Session = dialog_on(PLAIN, 1);
    assert_eq!(dialog(&session).title(), "Tempo mark at bar 2");
    assert_eq!(dialog(&session).tempo.text(), "");
    assert_eq!(
        dialog(&session).in_effect,
        "100 beats/min from the section's start"
    );
    session.type_text("120");
    down(&mut session, 3);
    assert_eq!(dialog(&session).focus, TempoMarkRow::Accept);
    session.handle(Command::Commit);
    assert!(session.tempo_mark_dialog().is_none());
    expect_text(
        &session,
        "line \"Keys\"  | I:w | tempo 120 beats/min IV:w | V:w | I:w |",
    );
    expect_text(&session, "line \"Bass\"  | C2:w | F2:w | G2:w | C2:w |");
    // One step for Ctrl+Z.
    session.handle(Command::Undo);
    assert_eq!(session.document().text(), SONG);
}

#[test]
fn the_dialog_holds_the_bars_mark_and_a_ramp_replaces_it() {
    let mut session: Session = dialog_on(MARKED, 1);
    assert_eq!(dialog(&session).tempo.text(), "120");
    assert_eq!(dialog(&session).ramp_to.text(), "");
    assert_eq!(dialog(&session).in_effect, "120 beats/min from bar 2");
    down(&mut session, 1);
    session.type_text("140");
    down(&mut session, 1);
    session.type_text("2");
    down(&mut session, 1);
    session.handle(Command::Commit);
    assert!(session.tempo_mark_dialog().is_none());
    expect_text(
        &session,
        "| I:w | tempo 120 ramp_to 140 beats/min 2_bars IV:w | V:w | I:w |",
    );
}

#[test]
fn remove_mark_takes_the_mark_off() {
    let mut session: Session = dialog_on(MARKED, 1);
    down(&mut session, 3);
    session.handle(Command::Right);
    assert_eq!(dialog(&session).focus, TempoMarkRow::RemoveMark);
    session.handle(Command::Commit);
    assert!(session.tempo_mark_dialog().is_none());
    expect_text(&session, "line \"Keys\"  | I:w | IV:w | V:w | I:w |");
}

#[test]
fn remove_mark_on_a_bar_with_none_says_so() {
    let mut session: Session = dialog_on(PLAIN, 2);
    down(&mut session, 3);
    session.handle(Command::Right);
    session.handle(Command::Commit);
    assert_eq!(session.document().text(), SONG);
    assert_eq!(
        dialog(&session).problem.as_deref(),
        Some("bar 3 has no tempo mark.")
    );
}

#[test]
fn a_ramp_past_the_sections_end_is_refused_and_the_dialog_stays_open() {
    let mut session: Session = dialog_on(PLAIN, 3);
    session.type_text("100");
    down(&mut session, 1);
    session.type_text("120");
    down(&mut session, 1);
    session.type_text("2");
    down(&mut session, 1);
    session.handle(Command::Commit);
    assert_eq!(session.document().text(), SONG);
    let problem: &str = dialog(&session).problem.as_deref().unwrap();
    assert!(problem.contains("bar 4"), "{problem}");
    assert_eq!(dialog(&session).ramp_to.text(), "120");
}

#[test]
fn a_bar_inside_a_ramp_opens_the_ramp_to_change_it() {
    let mut session: Session = dialog_on(RAMP, 1);
    assert_eq!(
        dialog(&session).title(),
        "Tempo mark at bar 1 (its ramp covers bar 2)"
    );
    assert_eq!(
        dialog(&session).in_effect,
        "ramp from 100 to 120 beats/min over bars 1 to 2"
    );
    assert_eq!(dialog(&session).tempo.text(), "100");
    assert_eq!(dialog(&session).ramp_to.text(), "120");
    assert_eq!(dialog(&session).over_bars.text(), "2");
    down(&mut session, 1);
    retype(&mut session, "150");
    down(&mut session, 2);
    session.handle(Command::Commit);
    assert!(session.tempo_mark_dialog().is_none());
    expect_text(
        &session,
        "line \"Keys\"  | tempo 100 ramp_to 150 beats/min 2_bars I:w | IV:w |",
    );
}

#[test]
fn remove_mark_on_a_bar_inside_a_ramp_takes_the_ramp_off() {
    let mut session: Session = dialog_on(RAMP, 1);
    down(&mut session, 3);
    session.handle(Command::Right);
    session.handle(Command::Commit);
    assert!(session.tempo_mark_dialog().is_none());
    expect_text(&session, "line \"Keys\"  | I:w | IV:w | V:w | I:w |");
}

#[test]
fn a_ramp_over_a_bar_with_a_mark_is_refused() {
    // "Marked" has a mark at bar 2; a ramp from bar 1 over 2 bars covers it.
    let mut session: Session = dialog_on(MARKED, 0);
    session.type_text("100");
    down(&mut session, 1);
    session.type_text("110");
    down(&mut session, 1);
    session.type_text("2");
    down(&mut session, 1);
    session.handle(Command::Commit);
    assert_eq!(session.document().text(), SONG);
    let problem: &str = dialog(&session).problem.as_deref().unwrap();
    assert!(problem.contains("the ramp from bar 1"), "{problem}");
}

#[test]
fn after_a_ramp_the_bar_plays_the_tempo_it_reached() {
    let session: Session = dialog_on(RAMP, 2);
    assert_eq!(dialog(&session).title(), "Tempo mark at bar 3");
    assert_eq!(dialog(&session).tempo.text(), "");
    assert_eq!(
        dialog(&session).in_effect,
        "120 beats/min, reached by the ramp over bars 1 to 2"
    );
}

#[test]
fn a_bar_inside_repeat_signs_has_its_mark_on_every_pass() {
    // Bar 3 as played is the repeat's first bar, the second time through.
    let mut session: Session = dialog_on(REPEATED, 2);
    session.type_text("90");
    down(&mut session, 3);
    session.handle(Command::Commit);
    expect_text(
        &session,
        "line \"Keys\"  |% tempo 90 beats/min I:w | V:w %| I:w |",
    );
}

#[test]
fn a_ramp_needs_both_its_tempo_and_its_bars() {
    let mut session: Session = dialog_on(PLAIN, 0);
    session.type_text("100");
    down(&mut session, 1);
    session.type_text("120");
    down(&mut session, 2);
    session.handle(Command::Commit);
    assert_eq!(session.document().text(), SONG);
    assert_eq!(
        dialog(&session).problem.as_deref(),
        Some("Type how many bars the ramp takes in Over.")
    );
}

#[test]
fn plus_and_minus_step_a_tempo_by_1_and_the_bars_by_1() {
    let mut session: Session = dialog_on(MARKED, 1);
    session.type_text("+");
    assert_eq!(dialog(&session).tempo.text(), "121");
    retype(&mut session, "112.5");
    session.type_text("-");
    assert_eq!(dialog(&session).tempo.text(), "111.5");
    down(&mut session, 2);
    session.type_text("+");
    session.type_text("+");
    assert_eq!(dialog(&session).over_bars.text(), "2");
    // A letter is not typed into a number.
    session.type_text("x");
    assert_eq!(dialog(&session).over_bars.text(), "2");
}

#[test]
fn esc_drops_the_dialog_and_changes_nothing() {
    let mut session: Session = dialog_on(MARKED, 1);
    retype(&mut session, "90");
    session.handle(Command::Cancel);
    assert!(session.tempo_mark_dialog().is_none());
    assert_eq!(session.document().text(), SONG);
}
