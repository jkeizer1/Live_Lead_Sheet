//! Tests of the dynamics dialog (B Y in the Section Editor) and of the
//! dynamics the timeline carries, on
//! `songs_canonical/dynamics_edit/dynamics_edit.song`.

use vocabulary::dynamics::{DynamicLevel, DynamicMark};

use super::*;
use crate::dynamics_edit::{BarDynamics, DynamicsRamp};
use crate::library::Libraries;
use crate::timeline::DynamicView;

const SONG: &str = include_str!("../../../../songs_canonical/dynamics_edit/dynamics_edit.song");
const PROGRESSIONS: &str =
    include_str!("../../../../songs_canonical/composer/composer_progressions.library");
const RHYTHMS: &str = include_str!("../../../../songs_canonical/composer/composer_rhythms.library");

const PLAIN: usize = 0;
const MARKED: usize = 1;
const REPEATED: usize = 2;
const ODD: usize = 3;
const THREE: usize = 4;
const KEYS: usize = 0;

fn session_on(entry: usize, bar: usize) -> Session {
    let document: SongDocument = SongDocument::new("dynamics_edit.song", SONG.to_string()).unwrap();
    let libraries: Libraries =
        Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    session.handle(Command::SelectElement {
        entry,
        bar,
        track: KEYS,
        element: bar,
        pass_number: 1,
    });
    session
}

/// F3 with the dialog open on bar `bar` (from 0) of `entry`, on Keys.
fn dialog_on(entry: usize, bar: usize) -> Session {
    let mut session: Session = session_on(entry, bar);
    session.handle(Command::OpenDynamics);
    assert!(
        session.dynamics_dialog().is_some(),
        "{:?}",
        session.message()
    );
    session
}

fn dialog(session: &Session) -> &DynamicsDialog {
    session.dynamics_dialog().unwrap()
}

fn click(session: &mut Session, target: DynamicsTarget) {
    session.handle(Command::DynamicsClick(target));
}

fn expect_text(session: &Session, wanted: &str) {
    let text: &str = session.document().text();
    assert!(text.contains(wanted), "wanted {wanted:?} in:\n{text}");
}

#[test]
fn the_timeline_carries_each_bars_levels_and_hairpins() {
    let session: Session = session_on(MARKED, 0);
    let marks = |bar: usize| -> Vec<DynamicMark> {
        session.timeline().entries[MARKED].bars[bar].tracks[KEYS]
            .dynamics
            .iter()
            .map(|view: &DynamicView| view.mark)
            .collect()
    };
    assert_eq!(marks(0), vec![DynamicMark::Level(DynamicLevel::Piano)]);
    assert_eq!(
        marks(1),
        vec![
            DynamicMark::Crescendo,
            DynamicMark::Level(DynamicLevel::Forte)
        ]
    );
    assert_eq!(marks(2), vec![DynamicMark::Level(DynamicLevel::MezzoForte)]);
    let bar = &session.timeline().entries[MARKED].bars[1].tracks[KEYS];
    assert!(bar.has_dynamics);
    // The crescendo starts the bar; f, a point at the bar's end, takes its
    // last beat (a quarter, 5040 ticks, of 20160).
    assert_eq!(bar.dynamics[0].offset_ticks, 0);
    assert_eq!(bar.dynamics[1].offset_ticks, 15_120);
    assert!(!session.timeline().entries[PLAIN].bars[0].tracks[KEYS].has_dynamics);
}

#[test]
fn b_y_on_a_track_with_no_dynamics_line_makes_one() {
    let mut session: Session = dialog_on(PLAIN, 1);
    assert_eq!(dialog(&session).title(), "Dynamics for \"Keys\", bar 2");
    assert_eq!(dialog(&session).choice, BarDynamics::NONE);
    assert_eq!(
        dialog(&session).in_effect,
        "mf, the normal level: no level is written before"
    );
    click(
        &mut session,
        DynamicsTarget::Start(Some(DynamicLevel::MezzoForte)),
    );
    click(&mut session, DynamicsTarget::Button(DynamicsRow::Accept));
    assert!(
        session.dynamics_dialog().is_none(),
        "{:?}",
        session.message()
    );
    expect_text(
        &session,
        "  line \"Keys\"  | I:w | IV:w | V:w |\n  line \"Keys\"  dynamics  | r:w | mf:w | r:w |\n  line \"Bass\"",
    );
    // One step for Ctrl+Z.
    session.handle(Command::Undo);
    assert_eq!(session.document().text(), SONG);
}

#[test]
fn the_dialog_holds_the_bars_crescendo_and_changes_it() {
    let mut session: Session = dialog_on(MARKED, 1);
    assert_eq!(
        dialog(&session).choice,
        BarDynamics {
            start: None,
            ramp: DynamicsRamp::Crescendo,
            end: Some(DynamicLevel::Forte),
            over_bars: 1,
        }
    );
    assert_eq!(dialog(&session).in_effect, "p from bar 1");
    // With the keys: down to End, one step right to ff, down past Over to
    // Accept.
    session.handle(Command::Down);
    session.handle(Command::Down);
    session.handle(Command::Right);
    session.handle(Command::Down);
    session.handle(Command::Down);
    assert_eq!(dialog(&session).focus, DynamicsRow::Accept);
    session.handle(Command::Commit);
    expect_text(&session, "dynamics  | p:w | < ff | mf:w |");
}

#[test]
fn a_crescendo_over_two_bars_reaches_its_level_on_the_last_beat() {
    let mut session: Session = dialog_on(PLAIN, 0);
    click(
        &mut session,
        DynamicsTarget::Start(Some(DynamicLevel::Piano)),
    );
    click(
        &mut session,
        DynamicsTarget::Through(DynamicsRamp::Crescendo),
    );
    click(&mut session, DynamicsTarget::End(Some(DynamicLevel::Forte)));
    click(&mut session, DynamicsTarget::Over(2));
    click(&mut session, DynamicsTarget::Button(DynamicsRow::Accept));
    assert!(
        session.dynamics_dialog().is_none(),
        "{:?}",
        session.message()
    );
    // The stretch before f is rests on the beat: a half, then a quarter.
    expect_text(
        &session,
        "line \"Keys\"  dynamics  | p < | r:h r:q f:q | r:w |",
    );
    // Opened again on its first bar, it shows the crescendo over two bars.
    session.handle(Command::OpenDynamics);
    assert_eq!(
        dialog(&session).choice,
        BarDynamics {
            start: Some(DynamicLevel::Piano),
            ramp: DynamicsRamp::Crescendo,
            end: Some(DynamicLevel::Forte),
            over_bars: 2,
        }
    );
}

#[test]
fn a_crescendo_may_not_cover_a_repeated_bar_twice() {
    // Played bars 1 to 3 are written bars 1, 2 and 1 again.
    let mut session: Session = dialog_on(REPEATED, 0);
    click(
        &mut session,
        DynamicsTarget::Through(DynamicsRamp::Crescendo),
    );
    click(&mut session, DynamicsTarget::End(Some(DynamicLevel::Forte)));
    click(&mut session, DynamicsTarget::Over(3));
    click(&mut session, DynamicsTarget::Button(DynamicsRow::Accept));
    assert_eq!(session.document().text(), SONG);
    let problem: &str = dialog(&session).problem.as_deref().unwrap();
    assert!(problem.contains("bar 3"), "{problem}");
}

#[test]
fn remove_makes_the_bar_a_stretch_with_no_change() {
    let mut session: Session = dialog_on(MARKED, 2);
    click(&mut session, DynamicsTarget::Button(DynamicsRow::Remove));
    expect_text(&session, "dynamics  | p:w | < f | r:w |");
}

#[test]
fn a_new_line_keeps_the_repeat_signs_so_a_repeated_bar_is_written_once() {
    // Bar 3 as played is the repeat's first bar, the second time through.
    let mut session: Session = dialog_on(REPEATED, 2);
    click(
        &mut session,
        DynamicsTarget::Start(Some(DynamicLevel::Piano)),
    );
    click(&mut session, DynamicsTarget::Button(DynamicsRow::Accept));
    expect_text(&session, "line \"Keys\"  dynamics  |% p:w | r:w %| r:w |");
}

#[test]
fn a_bar_the_choices_cannot_show_is_shown_as_written() {
    let mut session: Session = dialog_on(ODD, 0);
    assert_eq!(dialog(&session).written.as_deref(), Some("r:h p:h"));
    assert_eq!(dialog(&session).choice, BarDynamics::NONE);
    click(
        &mut session,
        DynamicsTarget::Start(Some(DynamicLevel::Forte)),
    );
    click(&mut session, DynamicsTarget::Button(DynamicsRow::Accept));
    expect_text(&session, "dynamics  | f:w | mf:w |");
}

#[test]
fn a_level_that_holds_fills_a_bar_of_three_four() {
    let mut session: Session = dialog_on(THREE, 0);
    click(
        &mut session,
        DynamicsTarget::Start(Some(DynamicLevel::MezzoPiano)),
    );
    click(&mut session, DynamicsTarget::Button(DynamicsRow::Accept));
    expect_text(&session, "dynamics  | mp:h. | r:h. |");
}

#[test]
fn a_crescendo_with_no_level_after_it_is_refused_and_the_dialog_stays() {
    let mut session: Session = dialog_on(PLAIN, 2);
    click(
        &mut session,
        DynamicsTarget::Start(Some(DynamicLevel::Piano)),
    );
    click(
        &mut session,
        DynamicsTarget::Through(DynamicsRamp::Crescendo),
    );
    click(&mut session, DynamicsTarget::Button(DynamicsRow::Accept));
    assert_eq!(session.document().text(), SONG);
    assert!(dialog(&session).problem.is_some());
}

#[test]
fn esc_drops_the_dialog_and_changes_nothing() {
    let mut session: Session = dialog_on(MARKED, 0);
    click(
        &mut session,
        DynamicsTarget::Start(Some(DynamicLevel::Fortissimo)),
    );
    session.handle(Command::Cancel);
    assert!(session.dynamics_dialog().is_none());
    assert_eq!(session.document().text(), SONG);
}
