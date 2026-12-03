//! Tests of the Section Editor's bar editing (Editor Cheat Sheet, "Bar
//! editing in F3"), on `songs_canonical/composer/bar_editing.song`.

use note_spelling::note_value::BaseValue;

use super::*;
use crate::library::Libraries;
use crate::note_edits::{LengthKey, MarkKey, NoteRange};
use crate::session_music::Step;

const SONG: &str = include_str!("../../../../songs_canonical/composer/bar_editing.song");
const PROGRESSIONS: &str =
    include_str!("../../../../songs_canonical/composer/composer_progressions.library");
const RHYTHMS: &str = include_str!("../../../../songs_canonical/composer/composer_rhythms.library");

const LENGTHS: usize = 0;
const RESTS: usize = 1;
const KEPT: usize = 2;
const REPEATED: usize = 3;
const BARS: usize = 4;
const IN_G: usize = 5;
const EMPTY: usize = 6;
const BASS: usize = 1;

fn session() -> Session {
    let document: SongDocument = SongDocument::new("bar_editing.song", SONG.to_string()).unwrap();
    let libraries: Libraries =
        Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    session
}

fn select(session: &mut Session, entry: usize, bar: usize, track: usize, element: usize) {
    session.handle(Command::SelectElement {
        entry,
        bar,
        track,
        element,
        pass_number: 1,
    });
}

fn expect_done(session: &Session) {
    let message: &Message = session.message().unwrap();
    assert_eq!(message.kind, MessageKind::Done, "{}", message.text);
}

fn expect_text(session: &Session, wanted: &str) {
    let text: &str = session.document().text();
    assert!(text.contains(wanted), "wanted {wanted:?} in:\n{text}");
}

#[test]
fn a_shorter_note_pads_the_bar_and_the_note_after_keeps_its_length() {
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 1);
    session.handle(Command::Length(LengthKey::Value(BaseValue::Eighth)));
    expect_done(&session);
    // M3 took its quarter from P5, so it is written in full now; the last
    // P5 still takes its quarter from M3. The bar is padded with an eighth
    // rest at its end.
    expect_text(&session, "| P1:q P5:e M3:q P5 r:e | P1:w |");
}

#[test]
fn a_longer_note_takes_its_time_from_the_rests_after_it() {
    let mut session: Session = session();
    select(&mut session, RESTS, 0, BASS, 0);
    session.handle(Command::Length(LengthKey::Double));
    expect_done(&session);
    expect_text(&session, "| P1:h r:h |");
    session.handle(Command::Length(LengthKey::Dots));
    expect_done(&session);
    expect_text(&session, "| P1:h. r:q |");
}

#[test]
fn an_insert_into_a_full_bar_is_held_until_it_fits() {
    let mut session: Session = session();
    let before: String = session.document().text().to_string();
    select(&mut session, LENGTHS, 0, BASS, 0);
    session.handle(Command::InsertNote { before: false });
    // Held: the file is unchanged, the staff shows five notes, the fifth
    // past the bar's end.
    assert_eq!(session.document().text(), before);
    assert_eq!(
        session.held_description().as_deref(),
        Some("Bar 1 is over by a quarter note")
    );
    let shown = &session.timeline().entries[LENGTHS].bars[0].tracks[BASS].elements;
    assert_eq!(shown.len(), 5);
    assert!(shown[4].over && !shown[3].over);
    assert_eq!(session.selection.element, 1);
    // Removing the last note makes it fit, and it is written.
    select(&mut session, LENGTHS, 0, BASS, 4);
    session.handle(Command::DeleteNotes { backspace: false });
    expect_done(&session);
    assert!(session.held().is_none());
    expect_text(&session, "| P1:q P1:q P5 M3 | P1:w |");
    // One step for Ctrl+Z.
    session.handle(Command::Undo);
    assert_eq!(session.document().text(), before);
}

#[test]
fn leaving_a_held_bar_asks_and_x_cuts_the_notes_past_its_end() {
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 3);
    session.handle(Command::InsertNote { before: false });
    assert!(session.held().is_some());
    session.handle(Command::StepSection(1));
    assert!(session.leave_question_open());
    assert_eq!(session.selection.entry, LENGTHS);
    // Esc keeps editing.
    session.handle(Command::Cancel);
    assert!(!session.leave_question_open());
    assert!(session.held().is_some());
    session.handle(Command::StepSection(1));
    session.handle(Command::HeldCut);
    assert!(session.held().is_none());
    // Nothing changed in the end, and the section was left.
    assert_eq!(session.document().text(), SONG);
    assert_eq!(session.selection.entry, RESTS);
}

#[test]
fn an_edit_keeps_the_comment_and_the_function_around_it() {
    let mut session: Session = session();
    // P5:h, after the triplet, a step up.
    select(&mut session, KEPT, 0, BASS, 3);
    session.handle(Command::Move(Step::Diatonic(1)));
    expect_done(&session);
    expect_text(&session, "| trp(P1:q M3 P5) M6:h |");
    expect_text(
        &session,
        "# a comment between the text lines of the bass line, which stays",
    );
    // M3 inside the triplet: only its own text changes.
    select(&mut session, KEPT, 0, BASS, 1);
    session.handle(Command::Move(Step::Diatonic(1)));
    expect_done(&session);
    expect_text(&session, "| trp(P1:q P4 P5) M6:h |");
    // A note inside a function keeps its length.
    session.handle(Command::Length(LengthKey::Value(BaseValue::Half)));
    assert_eq!(session.message().unwrap().kind, MessageKind::Problem);
}

#[test]
fn a_bar_inside_repeat_signs_changes_every_time_through() {
    let mut session: Session = session();
    // The second time through, bar 3: the first note.
    session.handle(Command::SelectElement {
        entry: REPEATED,
        bar: 2,
        track: BASS,
        element: 3,
        pass_number: 1,
    });
    session.handle(Command::Move(Step::Diatonic(1)));
    expect_done(&session);
    expect_text(&session, "|% M2:h P5 | P5:w %|");
}

#[test]
fn marks_go_on_every_selected_note_and_off_when_all_have_them() {
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 0);
    session.handle(Command::ExtendRight);
    assert_eq!(session.note_range(), NoteRange { first: 0, last: 1 });
    session.handle(Command::Mark(MarkKey::Staccato));
    expect_done(&session);
    expect_text(&session, "| P1:q' P5:q' M3 P5 |");
    session.handle(Command::Mark(MarkKey::Staccato));
    expect_done(&session);
    expect_text(&session, "| P1:q P5:q M3 P5 |");
}

#[test]
fn bars_are_added_removed_duplicated_and_moved_in_every_line() {
    let mut session: Session = session();
    select(&mut session, BARS, 1, BASS, 1);
    session.handle(Command::InsertBar { before: false });
    expect_done(&session);
    expect_text(&session, "| I:w | IV:w | r:w | V:w |");
    expect_text(&session, "| P1:w | P4:h / | r:w | P5:w |");
    session.handle(Command::DeleteBars);
    expect_done(&session);
    assert_eq!(session.document().text(), SONG);
    select(&mut session, BARS, 1, BASS, 1);
    session.handle(Command::DuplicateBars);
    expect_done(&session);
    // The copy's first note is written in full: it no longer follows bar 1.
    expect_text(&session, "| P1:w | P4:h / | P4:h / | P5:w |");
    session.handle(Command::Undo);
    select(&mut session, BARS, 1, BASS, 1);
    session.handle(Command::MoveBars(1));
    expect_done(&session);
    expect_text(&session, "| I:w | V:w | IV:w |");
    expect_text(&session, "| P1:w | P5:w | P4:h / |");
}

#[test]
fn repeat_signs_go_round_bars_and_come_off() {
    let mut session: Session = session();
    select(&mut session, BARS, 0, BASS, 0);
    session.handle(Command::ExtendBars(1));
    assert_eq!(session.selection.last_bar, 1);
    session.handle(Command::RepeatSigns);
    expect_done(&session);
    expect_text(&session, "|% P1:w | P4:h / %| P5:w |");
    expect_text(&session, "|% I:w | IV:w %| V:w |");
    session.handle(Command::RepeatGroupPlays(1));
    expect_done(&session);
    expect_text(&session, "|%3 P1:w | P4:h / %| P5:w |");
    session.handle(Command::RepeatSigns);
    expect_done(&session);
    assert_eq!(session.document().text(), SONG);
}

#[test]
fn pasted_notes_keep_their_scale_steps_in_another_key() {
    let mut session: Session = session();
    // P1:h M3 in G major (G2 B2), copied as the whole bar.
    select(&mut session, IN_G, 0, BASS, 0);
    session.handle(Command::ExtendRight);
    session.handle(Command::CopyNotes);
    expect_done(&session);
    assert_eq!(session.take_clipboard_text().as_deref(), Some("P1:h M3:h"));
    // Into C major's "Bars" bar 3: C2 E2, the same scale steps.
    select(&mut session, BARS, 2, BASS, 4);
    session.handle(Command::PasteNotes);
    expect_done(&session);
    expect_text(&session, "| P1:w | P4:h / | P1:h M3:h |");
}

#[test]
fn notes_are_wrapped_in_a_triplet_and_unwrapped() {
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 0);
    session.handle(Command::ExtendRight);
    session.handle(Command::ExtendRight);
    session.handle(Command::WrapFunction);
    assert!(session.text_entry().is_some());
    session.handle(Command::Commit);
    expect_done(&session);
    // Three quarters in the time of a half; the quarter after it is
    // written in full, and a quarter rest fills the bar.
    expect_text(&session, "| trp(P1:q P5:q M3:q) r:q P5:q | P1:w |");
    select(&mut session, LENGTHS, 0, BASS, 1);
    session.handle(Command::UnwrapFunction);
    expect_done(&session);
    // Written out, the three notes take a quarter more: the rest after
    // them gives it.
    expect_text(&session, "| P1:q P5:q M3:q P5:q | P1:w |");
    // With no rest after it, a triplet written out overfills its bar and
    // is held until it fits.
    select(&mut session, KEPT, 0, BASS, 0);
    session.handle(Command::UnwrapFunction);
    assert_eq!(
        session.held_description().as_deref(),
        Some("Bar 1 is over by a quarter note")
    );
}

#[test]
fn the_octave_annotation_goes_round() {
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 2);
    session.handle(Command::OctaveAnnotation);
    expect_done(&session);
    expect_text(&session, "| P1:q P5 +8va M3 P5 |");
    session.handle(Command::OctaveAnnotation);
    expect_text(&session, "| P1:q P5 -8va M3 P5 |");
    session.handle(Command::OctaveAnnotation);
    expect_text(&session, "| P1:q P5 loco M3 P5 |");
    session.handle(Command::OctaveAnnotation);
    assert_eq!(session.document().text(), SONG);
}

#[test]
fn an_element_is_edited_as_text() {
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 1);
    session.handle(Command::EditAsText);
    session.type_text("x");
    session.handle(Command::Commit);
    // Not accepted: the field stays open to fix.
    assert!(session.text_entry().is_some());
    for _ in 0..3 {
        session.handle(Command::EntryKey(EntryKey::Backspace));
    }
    session.type_text("M6");
    session.handle(Command::Commit);
    expect_done(&session);
    expect_text(&session, "| P1:q M6 M3 P5 |");
}

#[test]
fn the_first_edit_of_an_empty_track_writes_its_line() {
    let mut session: Session = session();
    select(&mut session, EMPTY, 0, BASS, 0);
    session.handle(Command::Length(LengthKey::Value(BaseValue::Quarter)));
    expect_done(&session);
    session.handle(Command::ToggleRest);
    expect_done(&session);
    // A new line's tonic is the one nearest the middle of the bass staff
    // (D3): C3.
    expect_text(&session, "line \"Bass\"  tonic_octave 3  | P1:q r:h. |");
}
