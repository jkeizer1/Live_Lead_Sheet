//! Tests of the Section Editor's bar editing (EFS-5.15), on `songs_canonical/composer/bar_editing.song`; the
//! selection's steps through a repeat group, on
//! `songs_canonical/composed_bars/composed_bars.song`.

use note_spelling::note_value::BaseValue;

use super::*;
use crate::library::Libraries;
use crate::message_log::SaidMessage;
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
fn a_shorter_note_keeps_its_place_and_a_rest_takes_the_time_it_gave_up() {
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 1);
    session.handle(Command::Length(LengthKey::Value(BaseValue::Eighth)));
    expect_done(&session);
    // The quarter note on beat 2 made an eighth note: an eighth rest after
    // it, and the notes after keep their places and lengths.
    expect_text(&session, "| C2:q G2:e r:e E2:q G2:q | C2:w |");
}

#[test]
fn a_longer_note_takes_its_time_from_the_rests_after_it() {
    let mut session: Session = session();
    select(&mut session, RESTS, 0, BASS, 0);
    session.handle(Command::Length(LengthKey::Double));
    expect_done(&session);
    expect_text(&session, "| C2:h r:h |");
    session.handle(Command::Length(LengthKey::Dots));
    expect_done(&session);
    expect_text(&session, "| C2:h. r:q |");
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
    expect_text(&session, "| C2:q C2:q G2:q E2:q | C2:w |");
    // One step for Ctrl+Z.
    session.handle(Command::Undo);
    assert_eq!(session.document().text(), before);
}

#[test]
fn leaving_a_held_bar_asks_and_x_cuts_the_notes_past_its_end() {
    let mut session: Session = session();
    // A copy before the bar's last note: G2 twice, a quarter over.
    select(&mut session, LENGTHS, 0, BASS, 3);
    session.handle(Command::InsertNote { before: true });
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
fn x_while_a_bar_is_held_cuts_the_notes_past_its_end_at_once() {
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 0);
    session.handle(Command::InsertNote { before: false });
    assert!(session.held().is_some());
    let said = session.take_said();
    let last = said.last().unwrap();
    assert_eq!(last.text, "Bar is over full; X deletes extra notes.");
    assert!(
        last.hints
            .iter()
            .any(|hint| hint.starts_with("Bar 1 is over by a quarter note")),
        "{:?}",
        last.hints
    );
    // No question first: X cuts, and the bar is written.
    session.handle(Command::HeldCut);
    assert!(session.held().is_none());
    assert!(!session.leave_question_open());
    expect_text(&session, "| C2:q C2:q G2:q E2:q | C2:w |");
}

/// E on element `element` of the LENGTHS bass, the field emptied and
/// `typed` typed, then Enter.
fn type_element(session: &mut Session, element: usize, typed: &str) {
    select(session, LENGTHS, 0, BASS, element);
    session.handle(Command::EditAsText);
    session.handle(Command::EntryKey(EntryKey::End));
    for _ in 0..16 {
        session.handle(Command::EntryKey(EntryKey::Backspace));
    }
    assert!(session.type_into_entry(typed));
    session.handle(Command::Commit);
}

#[test]
fn e_with_a_shorter_note_fills_the_bar_with_rests() {
    let mut session: Session = session();
    type_element(&mut session, 0, "C2:tx");
    expect_done(&session);
    assert!(session.text_entry().is_none());
    expect_text(&session, "| C2:tx G2:q E2:q G2:q r:tx r:sx r:e |");
}

#[test]
fn e_may_type_several_elements_in_place_of_one() {
    let mut session: Session = session();
    type_element(&mut session, 0, "C2:e D2:e");
    expect_done(&session);
    expect_text(&session, "| C2:e D2:e G2:q E2:q G2:q |");
}

#[test]
fn e_with_a_longer_note_holds_the_bar_over_full() {
    let mut session: Session = session();
    type_element(&mut session, 0, "C2:h");
    // Held: the file is unchanged until the bar fits.
    assert_eq!(session.document().text(), SONG);
    assert_eq!(
        session.held_description().as_deref(),
        Some("Bar 1 is over by a quarter note")
    );
    assert!(session.text_entry().is_none());
}

#[test]
fn e_with_text_that_does_not_read_keeps_the_field_and_says_why() {
    let mut session: Session = session();
    type_element(&mut session, 0, "C2:zz");
    assert_eq!(session.document().text(), SONG);
    assert!(session.text_entry().is_some());
    assert_eq!(session.message().unwrap().kind, MessageKind::Problem);
}

#[test]
fn leaving_a_held_bar_u_undoes_the_changes_to_it() {
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 0);
    session.handle(Command::InsertNote { before: false });
    assert!(session.held().is_some());
    session.handle(Command::StepSection(1));
    assert!(session.leave_question_open());
    session.handle(Command::HeldUndo);
    assert!(session.held().is_none());
    assert_eq!(session.document().text(), SONG);
    assert_eq!(session.selection.entry, RESTS);
}

#[test]
fn a_copy_at_a_bars_edge_goes_into_the_bar_before_or_after() {
    let mut session: Session = session();
    // Rests at the end of both bars first.
    select(&mut session, LENGTHS, 0, BASS, 3);
    session.handle(Command::DeleteNotes { backspace: false });
    select(&mut session, LENGTHS, 1, BASS, 4);
    session.handle(Command::Length(LengthKey::Halve));
    session.handle(Command::Length(LengthKey::Halve));
    expect_text(&session, "| C2:q G2:q E2:q r:q | C2:q r:q r:h |");
    // `"` Left on bar 2's first note: the copy ends bar 1, in its rest.
    session.handle(Command::InsertNote { before: true });
    expect_done(&session);
    expect_text(&session, "| C2:q G2:q E2:q C2:q | C2:q r:q r:h |");
    assert_eq!(session.selection.element, 3);
    // `"` Right on bar 1's last note: the copy starts bar 2, its time taken
    // from the rests at that bar's end.
    session.handle(Command::InsertNote { before: false });
    expect_done(&session);
    expect_text(&session, "| C2:q G2:q E2:q C2:q | C2:q C2:q r:h |");
    // There is no bar before a section's first bar.
    let before: String = session.document().text().to_string();
    select(&mut session, RESTS, 0, BASS, 0);
    session.handle(Command::InsertNote { before: true });
    assert_eq!(session.message().unwrap().kind, MessageKind::Problem);
    assert_eq!(session.document().text(), before);
}

#[test]
fn an_edit_keeps_the_comment_and_the_function_around_it() {
    let mut session: Session = session();
    // P5:h, after the triplet, a step up.
    select(&mut session, KEPT, 0, BASS, 3);
    session.handle(Command::Move(Step::Diatonic(1)));
    expect_done(&session);
    expect_text(&session, "| trp(C2:q E2:q G2:q) A2:h |");
    expect_text(
        &session,
        "# a comment between the text lines of the bass line, which stays",
    );
    // M3 inside the triplet: only its own text changes.
    select(&mut session, KEPT, 0, BASS, 1);
    session.handle(Command::Move(Step::Diatonic(1)));
    expect_done(&session);
    expect_text(&session, "| trp(C2:q F2:q G2:q) A2:h |");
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
    expect_text(&session, "|% D2:h G2:h | G2:w %|");
}

#[test]
fn marks_go_on_every_selected_note_and_off_when_all_have_them() {
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 0);
    session.handle(Command::ExtendRight);
    assert_eq!(session.note_range(), NoteRange { first: 0, last: 1 });
    session.handle(Command::Mark(MarkKey::Staccato));
    expect_done(&session);
    expect_text(&session, "| C2:q' G2:q' E2:q G2:q |");
    session.handle(Command::Mark(MarkKey::Staccato));
    expect_done(&session);
    expect_text(&session, "| C2:q G2:q E2:q G2:q |");
}

#[test]
fn bars_are_added_removed_duplicated_and_moved_in_every_line() {
    let mut session: Session = session();
    select(&mut session, BARS, 1, BASS, 1);
    session.handle(Command::InsertBar(BarInsertPlace::Beside { after: true }));
    expect_done(&session);
    expect_text(&session, "| I:w | IV:w | r:w | V:w |");
    expect_text(&session, "| C2:w | F2:h F2:h | r:w | G2:w |");
    session.handle(Command::DeleteBars);
    expect_done(&session);
    assert_eq!(session.document().text(), SONG);
    select(&mut session, BARS, 1, BASS, 1);
    session.handle(Command::DuplicateBars);
    expect_done(&session);
    expect_text(&session, "| C2:w | F2:h F2:h | F2:h F2:h | G2:w |");
    session.handle(Command::Undo);
    select(&mut session, BARS, 1, BASS, 1);
    session.handle(Command::MoveBars(1));
    expect_done(&session);
    expect_text(&session, "| I:w | V:w | IV:w |");
    expect_text(&session, "| C2:w | G2:w | F2:h F2:h |");
}

#[test]
fn repeat_signs_go_round_bars_and_come_off() {
    let mut session: Session = session();
    select(&mut session, BARS, 0, BASS, 0);
    session.handle(Command::ExtendBars(1));
    assert_eq!(session.selection.last_bar, 1);
    session.handle(Command::RepeatSigns);
    expect_done(&session);
    expect_text(&session, "|% C2:w | F2:h F2:h %| G2:w |");
    expect_text(&session, "|% I:w | IV:w %| V:w |");
    session.handle(Command::RepeatGroupPlays(1));
    expect_done(&session);
    expect_text(&session, "|%3 C2:w | F2:h F2:h %| G2:w |");
    // Back to twice: the plain sign, with no number.
    session.handle(Command::RepeatGroupPlays(-1));
    expect_done(&session);
    expect_text(&session, "|% C2:w | F2:h F2:h %| G2:w |");
    // Twice is the fewest: B − is refused and nothing changes.
    let twice: String = session.document().text().to_string();
    session.handle(Command::RepeatGroupPlays(-1));
    let message: &Message = session.message().unwrap();
    assert_eq!(message.kind, MessageKind::Problem);
    assert!(
        message
            .text
            .contains("a repeat plays at least twice. B % takes the signs off."),
        "{}",
        message.text
    );
    assert_eq!(session.document().text(), twice);
    session.handle(Command::RepeatSigns);
    expect_done(&session);
    assert_eq!(session.document().text(), SONG);
}

#[test]
fn pasted_notes_keep_their_distance_from_the_tonic_in_another_key() {
    let mut session: Session = session();
    // G2:h B2:h in G major, copied as the whole bar.
    select(&mut session, IN_G, 0, BASS, 0);
    session.handle(Command::ExtendRight);
    session.handle(Command::CopyNotes);
    expect_done(&session);
    assert_eq!(session.take_clipboard_text().as_deref(), Some("G2:h B2:h"));
    // Into C major's "Bars" bar 3. The bass clef places G major's tonic at
    // G2 and C major's at C2: G2, the tonic, becomes C2, and B2, a major
    // third above it, becomes E2.
    select(&mut session, BARS, 2, BASS, 4);
    session.handle(Command::PasteNotes);
    expect_done(&session);
    expect_text(&session, "| C2:w | F2:h F2:h | C2:h E2:h |");
}

#[test]
fn trp_makes_a_triplet_in_the_time_of_the_selected_notes_and_is_deleted_whole() {
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 0);
    session.handle(Command::ExtendRight);
    session.handle(Command::WrapFunction);
    assert!(session.text_entry().is_some());
    // trp is the chooser's first function.
    session.handle(Command::Commit);
    expect_done(&session);
    // Two quarter notes, C2 and G2, become three triplet quarters in the
    // same half note's time, G2 repeated for the third; the bar keeps its
    // length.
    expect_text(&session, "| trp(C2:q G2:q G2:q) E2:q G2:q | C2:w |");
    // Delete on a note inside the triplet removes the whole function; its
    // time joins the rests at the end, on the beat: a half rest on beats 3
    // and 4.
    select(&mut session, LENGTHS, 0, BASS, 1);
    session.handle(Command::DeleteNotes { backspace: false });
    expect_done(&session);
    expect_text(&session, "| E2:q G2:q r:h | C2:w |");
}

#[test]
fn trp_on_notes_three_triplet_notes_cannot_fill_is_refused() {
    let mut session: Session = session();
    // Three quarter notes: three equal notes in a dotted half note's time
    // are plain quarter notes, no triplet.
    select(&mut session, LENGTHS, 0, BASS, 0);
    session.handle(Command::ExtendRight);
    session.handle(Command::ExtendRight);
    session.handle(Command::WrapFunction);
    session.handle(Command::Commit);
    let message: &Message = session.message().unwrap();
    assert_eq!(message.kind, MessageKind::Problem, "{}", message.text);
    assert!(
        message.text.contains("three triplet notes cannot fill"),
        "{}",
        message.text
    );
    assert_eq!(session.document().text(), SONG);
}

#[test]
fn a_function_needing_more_time_than_the_rests_at_the_end_is_refused() {
    let mut session: Session = session();
    // "Kept": | trp(P1:q M3:q P5:q) P5:h |, no rests at the end. P5:h in
    // fitW would need a half note more.
    let before: String = session.document().text().to_string();
    select(&mut session, KEPT, 0, BASS, 3);
    session.handle(Command::WrapFunction);
    for _ in 0..4 {
        session.handle(Command::Right);
    }
    session.handle(Command::Commit);
    // fitW asks for its contents, starting from the selected note: Enter
    // keeps them.
    assert_eq!(
        session
            .text_entry()
            .and_then(TextEntry::field)
            .map(crate::text_field::TextField::text),
        Some("G2:h")
    );
    session.handle(Command::Commit);
    let message: &Message = session.message().unwrap();
    assert_eq!(message.kind, MessageKind::Problem, "{}", message.text);
    assert!(
        message.text.contains("more than the rests at the end"),
        "{}",
        message.text
    );
    assert_eq!(session.document().text(), before);
    // The field stays open to fix.
    assert!(session.text_entry().is_some());
}

#[test]
fn an_octave_move_on_a_chord_writes_its_shift() {
    // "Lengths": the Keys line is | I:w | V:w |. A chord moved an octave
    // writes its shift in its brackets (Song Notation, section 4), so the
    // staff shows it moved; moving it back takes the shift off, and the next
    // chord is left where its clef places it.
    let mut session: Session = session();
    let keys = |session: &Session| -> String {
        session
            .document()
            .text()
            .lines()
            .find(|line| line.trim_start().starts_with("line \"Keys\""))
            .unwrap()
            .trim()
            .to_string()
    };
    select(&mut session, LENGTHS, 0, 0, 0);
    for (step, wanted) in [
        (1, "line \"Keys\"  | I[+P8]:w | V:w |"),
        (-1, "line \"Keys\"  | I:w | V:w |"),
        (-1, "line \"Keys\"  | I[-P8]:w | V:w |"),
        (1, "line \"Keys\"  | I:w | V:w |"),
    ] {
        session.handle(Command::Move(Step::Octave(step)));
        expect_done(&session);
        assert_eq!(keys(&session), wanted);
    }
}

#[test]
fn a_new_section_is_composed_from_its_rests() {
    // No chord anywhere yet: R gives the section's tonic, the I chord on the
    // lead, and its root C on the bass and on the MIDI note beat, each placed
    // by its clef, as on a pitched track.
    let text: &str = include_str!("../../../../songs_canonical/composer/new_section.song");
    let document: SongDocument = SongDocument::new("new_section.song", text.to_string()).unwrap();
    let libraries: Libraries =
        Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    let line_of = |session: &Session, track: &str| -> String {
        let header: String = format!("line \"{track}\"");
        session
            .document()
            .text()
            .lines()
            .find(|line| line.trim_start().starts_with(&header))
            .unwrap()
            .to_string()
    };
    // The bass first, while the lead has no chord: a quarter, then R.
    for (track, name, wanted) in [
        (1, "Bass", "line \"Bass\"  | C2:q r:q r:h |"),
        (2, "Beat", "line \"Beat\"  | C4:q r:q r:h |"),
        (0, "Keys", "line \"Keys\"  | I:q r:q r:h |"),
    ] {
        select(&mut session, 0, 0, track, 0);
        session.handle(Command::Length(LengthKey::Value(BaseValue::Quarter)));
        expect_done(&session);
        session.handle(Command::ToggleRest);
        expect_done(&session);
        assert_eq!(line_of(&session, name).trim(), wanted);
    }
}

#[test]
fn a_bass_bar_is_composed_from_its_rests() {
    // "Empty": the Bass bar is a whole rest. A musician's keys, one at a time.
    let mut session: Session = session();
    let bass = |session: &Session| -> String {
        session
            .document()
            .text()
            .lines()
            .rev()
            .find(|line| line.trim_start().starts_with("line \"Bass\""))
            .unwrap()
            .to_string()
    };
    select(&mut session, EMPTY, 0, BASS, 0);
    // 4: a quarter rest, and the rest of the bar stays free.
    session.handle(Command::Length(LengthKey::Value(BaseValue::Quarter)));
    expect_done(&session);
    assert!(
        bass(&session).ends_with("| r:q r:q r:h |"),
        "{}",
        bass(&session)
    );
    // R: the rest becomes the lead's root, C2, placed by the bass clef.
    session.handle(Command::ToggleRest);
    expect_done(&session);
    assert!(
        bass(&session).ends_with("| C2:q r:q r:h |"),
        "{}",
        bass(&session)
    );
    // `"` Right: a copy after it; its time comes from the rests at the end.
    session.handle(Command::InsertNote { before: false });
    expect_done(&session);
    assert!(
        bass(&session).ends_with("| C2:q C2:q r:h |"),
        "{}",
        bass(&session)
    );
    // Ctrl+Up: the copy a scale step up, D (M2).
    session.handle(Command::Move(Step::Diatonic(1)));
    expect_done(&session);
    assert!(
        bass(&session).ends_with("| C2:q D2:q r:h |"),
        "{}",
        bass(&session)
    );
    // . on the D: a dotted quarter, the eighth from the end; an eighth
    // rest finishes beat 3, a quarter rest is beat 4.
    session.handle(Command::Length(LengthKey::Dots));
    expect_done(&session);
    assert!(
        bass(&session).ends_with("| C2:q D2:q. r:e r:q |"),
        "{}",
        bass(&session)
    );
    // 8 composes an eighth note with no dot, the time back to the end.
    session.handle(Command::Length(LengthKey::Value(BaseValue::Eighth)));
    expect_done(&session);
    // An eighth rest finishes beat 2, a half rest takes beats 3 and 4.
    assert!(
        bass(&session).ends_with("| C2:q D2:e r:e r:h |"),
        "{}",
        bass(&session)
    );
    // Delete the C: the D moves to beat 1, the time joins the end.
    select(&mut session, EMPTY, 0, BASS, 0);
    session.handle(Command::DeleteNotes { backspace: false });
    expect_done(&session);
    assert!(
        bass(&session).ends_with("| D2:e r:e r:q r:h |"),
        "{}",
        bass(&session)
    );
    // Delete on the quarter rest after the D: the time from beat 2 to the
    // bar's end is written again on the beat, so the bar reads the same.
    select(&mut session, EMPTY, 0, BASS, 2);
    session.handle(Command::DeleteNotes { backspace: false });
    expect_done(&session);
    assert!(
        bass(&session).ends_with("| D2:e r:e r:q r:h |"),
        "{}",
        bass(&session)
    );
}

#[test]
fn the_octave_annotation_goes_round() {
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 2);
    session.handle(Command::OctaveAnnotation);
    expect_done(&session);
    expect_text(&session, "| C2:q G2:q +8va E2:q G2:q |");
    session.handle(Command::OctaveAnnotation);
    expect_text(&session, "| C2:q G2:q -8va E2:q G2:q |");
    session.handle(Command::OctaveAnnotation);
    expect_text(&session, "| C2:q G2:q loco E2:q G2:q |");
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
    // The field holds "G2:qx": clear it and type the new element.
    for _ in 0..5 {
        session.handle(Command::EntryKey(EntryKey::Backspace));
    }
    session.type_text("A2:q");
    session.handle(Command::Commit);
    expect_done(&session);
    expect_text(&session, "| C2:q A2:q E2:q G2:q |");
}

#[test]
fn the_first_note_of_a_track_of_rests_is_placed_from_its_tonic() {
    let mut session: Session = session();
    select(&mut session, EMPTY, 0, BASS, 0);
    session.handle(Command::Length(LengthKey::Value(BaseValue::Quarter)));
    expect_done(&session);
    session.handle(Command::ToggleRest);
    expect_done(&session);
    // The root is placed by the bass clef: C at its floor, C2.
    expect_text(&session, "line \"Bass\"  | C2:q r:q r:h |");
}

const COMPOSED_BARS: &str =
    include_str!("../../../../songs_canonical/composed_bars/composed_bars.song");
/// `|% C2:w | G2:w %| F2:w |` on the bass: played C2 G2 C2 G2 F2, the
/// bass's elements 0 to 4; F3 draws bars 0, 1 and 4.
const ONE_GROUP: usize = 1;

fn composed_bars_session() -> Session {
    let document: SongDocument =
        SongDocument::new("composed_bars.song", COMPOSED_BARS.to_string()).unwrap();
    let libraries: Libraries =
        Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    session
}

/// `|% I:w %|` on the keys, `| C2:w | C2:w |` on the bass.
const LINES_DIFFER: usize = 4;

#[test]
fn the_written_out_note_goes_to_the_message_log_once_each_time_it_shows() {
    let mut session: Session = composed_bars_session();
    session.take_said();
    select(&mut session, LINES_DIFFER, 0, BASS, 0);
    let said: Vec<SaidMessage> = session.take_said();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].text.contains("have different repeat signs"),
        "{}",
        said[0].text
    );
    assert_eq!(said[0].hints.len(), 2, "{:?}", said[0].hints);
    // Still showing: not said again.
    session.handle(Command::Right);
    assert_eq!(session.take_said(), Vec::<SaidMessage>::new());
    // Gone, then back: said again.
    select(&mut session, ONE_GROUP, 0, BASS, 0);
    assert_eq!(session.take_said(), Vec::<SaidMessage>::new());
    select(&mut session, LINES_DIFFER, 0, BASS, 0);
    assert_eq!(session.take_said().len(), 1);
    let where_now: Vec<String> = session.where_now();
    assert_eq!(where_now[0], "Screen: F3 Section Editor");
    assert!(
        where_now[1].starts_with("Section: \"Lines differ\""),
        "{}",
        where_now[1]
    );
}

#[test]
fn differing_repeat_signs_refuse_edits_and_play_until_esc_writes_the_bars_out() {
    let mut session: Session = composed_bars_session();
    session.say_if_repeat_signs_differ();
    assert!(
        session
            .message()
            .unwrap()
            .text
            .contains("differ in section \"Lines differ\""),
        "{}",
        session.message().unwrap().text
    );
    assert!(session.play_refusal().is_some());
    select(&mut session, LINES_DIFFER, 0, BASS, 0);
    // An edit is refused, and the song is left as it was.
    let before: String = session.document().text().to_string();
    session.handle(Command::DeleteNotes { backspace: false });
    assert!(
        session
            .message()
            .unwrap()
            .text
            .starts_with("Press Esc first"),
        "{}",
        session.message().unwrap().text
    );
    assert_eq!(session.document().text(), before);
    // Esc replaces the keys' repeat signs with the bars written out.
    session.handle(Command::Cancel);
    expect_done(&session);
    expect_text(&session, "line \"Keys\"  | I:w | I:w |");
    assert_eq!(session.play_refusal(), None);
    // The bass's notes can now be edited.
    session.handle(Command::DeleteNotes { backspace: false });
    expect_done(&session);
}

fn selected(session: &Session) -> (usize, usize, usize) {
    (
        session.selection.first_bar,
        session.selection.last_bar,
        session.selection.element,
    )
}

#[test]
fn the_selection_steps_through_a_repeated_passage_once() {
    let mut session: Session = composed_bars_session();
    select(&mut session, ONE_GROUP, 0, BASS, 0);
    // Right: G2 in bar 1, then F2 in bar 4, the second time through the
    // group not being drawn; then round to C2.
    session.handle(Command::Right);
    assert_eq!(selected(&session), (1, 1, 1));
    session.handle(Command::Right);
    assert_eq!(selected(&session), (4, 4, 4));
    session.handle(Command::Right);
    assert_eq!(selected(&session), (0, 0, 0));
    session.handle(Command::Left);
    assert_eq!(selected(&session), (4, 4, 4));
    // Alt+Right, bar by bar, the same way.
    session.handle(Command::StepBar(-1));
    assert_eq!(selected(&session), (1, 1, 1));
    // Ctrl+End: the last note drawn.
    session.handle(Command::NoteEdge {
        end: true,
        section: true,
    });
    assert_eq!(selected(&session), (4, 4, 4));
    // A bar of the second time through is selected where it is drawn.
    session.select(ONE_GROUP, 3, None, None);
    assert_eq!(selected(&session), (1, 1, 1));
}

/// `| I:w |%3 IV:w %| V:w |` on the keys: the group is one bar.
const THREE_PLAYS: usize = 2;

fn insert_bar(session: &mut Session, place: BarInsertPlace) {
    session.handle(Command::InsertBar(place));
}

const BEFORE: BarInsertPlace = BarInsertPlace::Beside { after: false };
const AFTER: BarInsertPlace = BarInsertPlace::Beside { after: true };

#[test]
fn a_bar_added_at_a_repeats_edge_asks_inside_or_outside() {
    let mut session: Session = composed_bars_session();
    let before: String = session.document().text().to_string();
    // After the group's last bar it asks first, and nothing changes yet.
    select(&mut session, ONE_GROUP, 1, BASS, 1);
    insert_bar(&mut session, AFTER);
    assert_eq!(
        session.operator(),
        Some(Operator::RepeatEdge { after: true })
    );
    assert_eq!(session.document().text(), before);
    // % inside: the closing sign moves to the new bar.
    insert_bar(
        &mut session,
        BarInsertPlace::AtRepeatEdge {
            after: true,
            inside: true,
        },
    );
    expect_done(&session);
    expect_text(&session, "|% I:w | V:w | r:w %| IV:w |");
    expect_text(&session, "|% C2:w | G2:w | r:w %| F2:w |");
    // B I waits for the next arrow.
    assert_eq!(session.operator(), Some(Operator::InsertBar));
    session.handle(Command::Undo);
    // Enter outside: after the closing sign, selected after the repeat's
    // second time through.
    select(&mut session, ONE_GROUP, 1, BASS, 1);
    insert_bar(
        &mut session,
        BarInsertPlace::AtRepeatEdge {
            after: true,
            inside: false,
        },
    );
    expect_done(&session);
    expect_text(&session, "|% I:w | V:w %| r:w | IV:w |");
    expect_text(&session, "|% C2:w | G2:w %| r:w | F2:w |");
    assert_eq!(session.selection.first_bar, 4);
    session.handle(Command::Undo);
    // Before the group's first bar, outside: before the opening sign.
    select(&mut session, ONE_GROUP, 0, BASS, 0);
    insert_bar(
        &mut session,
        BarInsertPlace::AtRepeatEdge {
            after: false,
            inside: false,
        },
    );
    expect_done(&session);
    expect_text(&session, "| r:w |% I:w | V:w %| IV:w |");
    expect_text(&session, "| r:w |% C2:w | G2:w %| F2:w |");
    assert_eq!(selected(&session).0, 0);
    session.handle(Command::Undo);
    // Before it, inside: the opening sign moves to the new bar.
    select(&mut session, ONE_GROUP, 0, BASS, 0);
    insert_bar(
        &mut session,
        BarInsertPlace::AtRepeatEdge {
            after: false,
            inside: true,
        },
    );
    expect_done(&session);
    expect_text(&session, "|% r:w | I:w | V:w %| IV:w |");
    expect_text(&session, "|% r:w | C2:w | G2:w %| F2:w |");
    session.handle(Command::Undo);
    // On a repeat's only bar, inside: both signs end up round the two bars.
    select(&mut session, THREE_PLAYS, 1, BASS, 1);
    insert_bar(
        &mut session,
        BarInsertPlace::AtRepeatEdge {
            after: false,
            inside: true,
        },
    );
    expect_done(&session);
    expect_text(&session, "| C2:w |%3 r:w | F2:w %| G2:w |");
}

#[test]
fn a_bar_added_between_two_bars_of_a_repeat_is_inside_without_asking() {
    let mut session: Session = composed_bars_session();
    select(&mut session, ONE_GROUP, 0, BASS, 0);
    insert_bar(&mut session, AFTER);
    expect_done(&session);
    expect_text(&session, "|% I:w | r:w | V:w %| IV:w |");
    // The new bar is selected, where it is drawn.
    assert_eq!(selected(&session).0, 1);
    // The arrow again: another bar after the new one.
    insert_bar(&mut session, AFTER);
    expect_done(&session);
    expect_text(&session, "|% I:w | r:w | r:w | V:w %| IV:w |");
    // Before the plain bar after the repeat it does not ask either: the new
    // bar is plain, after the closing sign.
    select(&mut session, ONE_GROUP, 8, BASS, 4);
    insert_bar(&mut session, BEFORE);
    expect_done(&session);
    expect_text(&session, "|% I:w | r:w | r:w | V:w %| r:w | IV:w |");
}

#[test]
fn a_problem_said_goes_with_the_next_key() {
    let mut session: Session = session();
    session.handle(Command::StartOperator(Operator::InsertBar));
    session.handle(Command::EndOperator { escape: false });
    assert_eq!(session.message().unwrap().kind, MessageKind::Problem);
    // Esc, with nothing else to do, clears it.
    session.handle(Command::Cancel);
    assert!(session.message().is_none());
}

#[test]
fn the_other_arrow_takes_back_the_bars_b_i_added() {
    let mut session: Session = session();
    // B I → → → after IV: three bars of rests.
    select(&mut session, BARS, 1, BASS, 1);
    session.handle(Command::StartOperator(Operator::InsertBar));
    for _ in 0..3 {
        insert_bar(&mut session, AFTER);
    }
    expect_text(&session, "| C2:w | F2:h F2:h | r:w | r:w | r:w | G2:w |");
    // ← takes them back one by one, the selection stepping back with them.
    insert_bar(&mut session, BEFORE);
    expect_done(&session);
    expect_text(&session, "| C2:w | F2:h F2:h | r:w | r:w | G2:w |");
    assert_eq!(session.selection.first_bar, 3);
    insert_bar(&mut session, BEFORE);
    insert_bar(&mut session, BEFORE);
    assert_eq!(session.document().text(), SONG);
    assert_eq!(session.selection.first_bar, 1);
    // None is left: the next ← says so and changes nothing.
    insert_bar(&mut session, BEFORE);
    assert_eq!(session.message().unwrap().kind, MessageKind::Problem);
    assert_eq!(session.document().text(), SONG);
    // → adds again.
    insert_bar(&mut session, AFTER);
    expect_text(&session, "| C2:w | F2:h F2:h | r:w | G2:w |");
    // B I ← ← before IV, then → takes one back.
    session.handle(Command::Undo);
    select(&mut session, BARS, 1, BASS, 1);
    session.handle(Command::StartOperator(Operator::InsertBar));
    insert_bar(&mut session, BEFORE);
    insert_bar(&mut session, BEFORE);
    expect_text(&session, "| C2:w | r:w | r:w | F2:h F2:h | G2:w |");
    insert_bar(&mut session, AFTER);
    expect_text(&session, "| C2:w | r:w | F2:h F2:h | G2:w |");
    assert_eq!(session.selection.first_bar, 1);
}

#[test]
fn a_bar_added_at_the_sections_start_or_end_is_outside_any_repeat() {
    let mut session: Session = composed_bars_session();
    // The section starts with a repeat: the new bar goes before its sign.
    select(&mut session, ONE_GROUP, 1, BASS, 1);
    insert_bar(&mut session, BarInsertPlace::SectionEdge { end: false });
    expect_done(&session);
    expect_text(&session, "| r:w |% I:w | V:w %| IV:w |");
    assert_eq!(selected(&session).0, 0);
    session.handle(Command::Undo);
    select(&mut session, THREE_PLAYS, 0, BASS, 0);
    insert_bar(&mut session, BarInsertPlace::SectionEdge { end: true });
    expect_done(&session);
    expect_text(&session, "| C2:w |%3 F2:w %| G2:w | r:w |");
}

/// Keys and Bass sampled: `| vi | IV |` and `| A2 | F2 |` as sources.
const SAMPLED: usize = 5;

#[test]
fn a_new_sample_source_bar_holds_the_clefs_default_note() {
    let mut session: Session = composed_bars_session();
    select(&mut session, SAMPLED, 0, BASS, 0);
    session.handle(Command::InsertBar(BarInsertPlace::Beside { after: true }));
    expect_done(&session);
    // The section's tonic, as R gives it with no chord: the I chord on the
    // chord track, its root C placed by the bass clef, C2, on the bass. The
    // rhythm lines take a bar of rests.
    expect_text(&session, "sample_source  | vi | I | IV |");
    expect_text(&session, "sample_source  | A2 | C2 | F2 |");
    expect_text(&session, "| ?:w | r:w | ?:w |");
}

#[test]
fn a_repeated_bar_moves_inside_its_repeat_and_not_across_a_sign() {
    let mut session: Session = composed_bars_session();
    // V moves earlier, past I: the signs stay where they stand.
    select(&mut session, ONE_GROUP, 1, BASS, 1);
    session.handle(Command::MoveBars(-1));
    expect_done(&session);
    expect_text(&session, "|% V:w | I:w %| IV:w |");
    expect_text(&session, "|% G2:w | C2:w %| F2:w |");
    assert_eq!(selected(&session).0, 0);
    // I, now last in the repeat, cannot move later past the closing sign.
    let before: String = session.document().text().to_string();
    select(&mut session, ONE_GROUP, 1, BASS, 1);
    session.handle(Command::MoveBars(1));
    assert_eq!(session.message().unwrap().kind, MessageKind::Problem);
    assert_eq!(session.document().text(), before);
    // Nor can a repeat's only bar move out of it.
    select(&mut session, THREE_PLAYS, 1, BASS, 1);
    session.handle(Command::MoveBars(-1));
    assert_eq!(session.message().unwrap().kind, MessageKind::Problem);
    assert_eq!(session.document().text(), before);
}

#[test]
fn repeated_bars_duplicated_stay_inside_the_signs() {
    let mut session: Session = composed_bars_session();
    // The group's last bar: the copy is inside, and the closing sign moves
    // to it.
    select(&mut session, ONE_GROUP, 1, BASS, 1);
    session.handle(Command::DuplicateBars);
    expect_done(&session);
    expect_text(&session, "|% I:w | V:w | V:w %| IV:w |");
    expect_text(&session, "|% C2:w | G2:w | G2:w %| F2:w |");
    session.handle(Command::Undo);
    // The group's first bar: the copy follows it, with no opening sign.
    select(&mut session, ONE_GROUP, 0, BASS, 0);
    session.handle(Command::DuplicateBars);
    expect_done(&session);
    expect_text(&session, "|% I:w | I:w | V:w %| IV:w |");
    session.handle(Command::Undo);
    // The whole group: both bars again, before the closing sign.
    select(&mut session, ONE_GROUP, 0, BASS, 0);
    session.handle(Command::ExtendBars(1));
    session.handle(Command::DuplicateBars);
    expect_done(&session);
    expect_text(&session, "|% I:w | V:w | I:w | V:w %| IV:w |");
    expect_text(&session, "|% C2:w | G2:w | C2:w | G2:w %| F2:w |");
}

#[test]
fn a_repeated_bar_removed_hands_its_sign_on_or_takes_the_group() {
    let mut session: Session = composed_bars_session();
    // The group's first bar: the opening sign goes to the bar after it.
    select(&mut session, ONE_GROUP, 0, BASS, 0);
    session.handle(Command::DeleteBars);
    expect_done(&session);
    expect_text(&session, "|% V:w %| IV:w |");
    expect_text(&session, "|% G2:w %| F2:w |");
    session.handle(Command::Undo);
    // The group's last bar: the closing sign goes to the bar before it.
    select(&mut session, ONE_GROUP, 1, BASS, 1);
    session.handle(Command::DeleteBars);
    expect_done(&session);
    expect_text(&session, "|% I:w %| IV:w |");
    expect_text(&session, "|% C2:w %| F2:w |");
    // A group's only bar: the signs go with it.
    select(&mut session, THREE_PLAYS, 1, BASS, 1);
    session.handle(Command::DeleteBars);
    expect_done(&session);
    expect_text(&session, "line \"Keys\"  | I:w | V:w |");
    expect_text(&session, "line \"Bass\"  | C2:w | G2:w |");
}

#[test]
fn a_selection_stops_at_the_repeat_sign() {
    let mut session: Session = composed_bars_session();
    select(&mut session, ONE_GROUP, 0, BASS, 0);
    session.handle(Command::ExtendBars(1));
    assert_eq!(selected(&session), (0, 1, 0));
    // On to bar 4 would take in bars 2 and 3, the group's second time
    // through, which F3 does not draw.
    session.handle(Command::ExtendBars(1));
    assert_eq!(selected(&session), (0, 1, 0));
    assert_eq!(session.message().unwrap().kind, MessageKind::Problem);
    select(&mut session, ONE_GROUP, 1, BASS, 1);
    session.handle(Command::ExtendRight);
    assert_eq!(selected(&session), (1, 1, 1));
    assert_eq!(session.message().unwrap().kind, MessageKind::Problem);
}

#[test]
fn k_chooses_the_sections_key_in_the_grid_and_moves_its_notes() {
    use crate::arrange_editor::ArrangeKey;
    let mut session: Session = session();
    select(&mut session, LENGTHS, 0, BASS, 0);
    session.handle(Command::AskSectionKey);
    assert!(session.arrange_has_dialog(), "{:?}", session.message());
    // The grid opens on C major; Right is a fifth up, Enter writes it.
    session.handle(Command::Arrange(ArrangeKey::Right));
    session.handle(Command::Arrange(ArrangeKey::Enter));
    expect_done(&session);
    assert_eq!(session.mode, Mode::SectionEditor);
    expect_text(&session, "section \"Lengths\"  key G major");
    // The bass moved with the key.
    let text: &str = session.document().text();
    assert!(!text.contains("| C2:q G2:q E2:q G2:q | C2:w |"), "{text}");
}

#[test]
fn a_note_after_loco_at_a_barline_keeps_its_octave_annotation() {
    // The Melody line is | +8va C5:h E5:q r:q loco | +8va A3:q ... |: the
    // loco ends bar 1, so the +8va that starts bar 2 is what puts its first
    // note an octave up. Moving that note keeps the +8va.
    const MELODY: usize = 1;
    let text: &str = include_str!("../../../../songs_canonical/composer/octave_after_loco.song");
    let document: SongDocument =
        SongDocument::new("octave_after_loco.song", text.to_string()).unwrap();
    let libraries: Libraries =
        Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    // The A3 is the line's fourth element (index 3).
    select(&mut session, 0, 1, MELODY, 3);
    session.handle(Command::Move(Step::Diatonic(1)));
    expect_done(&session);
    expect_text(&session, "| +8va B3:q C4:q C3:q r:q loco |");
    session.handle(Command::Move(Step::Octave(1)));
    expect_done(&session);
    expect_text(&session, "| +8va B4:q C4:q C3:q r:q loco |");
}
