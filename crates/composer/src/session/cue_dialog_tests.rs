//! The cue dialog (Enter on a cue line's bar in F3): placing, changing and
//! removing a cue in the bar, and adding, changing and deleting the song's
//! cue definitions from its menu.

use super::*;
use crate::library::Libraries;

const SONG: &str = include_str!("../../../../songs_canonical/cue_dialog/cue_dialog.song");

/// The "Verse" entry, the first.
const VERSE: usize = 0;
/// The "Keys" track, whose notes are selected before ↑ reaches the cue
/// line.
const KEYS: usize = 0;

/// F3 with the cue line's bar `bar` (as played, from 0) selected.
fn session_on_bar(bar: usize) -> Session {
    let document: SongDocument = SongDocument::new("cue_dialog.song", SONG.to_string()).unwrap();
    // The tests use no library.
    let libraries: Libraries = Libraries::read("p.library", "", "r.library", "").unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    session.handle(Command::SelectElement {
        entry: VERSE,
        bar,
        track: KEYS,
        element: 0,
        pass_number: 1,
    });
    session.handle(Command::Up);
    assert_eq!(session.selection.line, SelectedLine::Cue(0));
    session
}

fn text(session: &Session) -> &str {
    session.document().text()
}

fn cue_line(session: &Session) -> String {
    text(session)
        .lines()
        .find(|line| line.trim_start().starts_with("line \"SQ-1 cues\""))
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn message(session: &Session) -> String {
    session
        .message()
        .map_or_else(String::new, |said: &Message| said.text.clone())
}

#[test]
fn enter_opens_the_dialog_on_the_bars_first_cue() {
    let mut session: Session = session_on_bar(0);
    session.handle(Command::Commit);
    let dialog = session
        .cue_dialog()
        .unwrap_or_else(|| panic!("{}", message(&session)));
    assert_eq!(dialog.title(), "Cue on \"SQ-1 cues\", bar 1");
    // Bar 1 starts with "Organ": it is loaded, At on beat 1.
    assert_eq!(dialog.chosen(), CueMenuItem::Defined(1));
    assert_eq!(dialog.beat_and_sixteenth(), (0, 0));
    assert!(!dialog.inside_repeat);
    // The cursor is on the fields, to change the cue; the window hands
    // typed text to the dialog.
    assert_eq!(dialog.focus, CueFocus::Field(CueField::At));
    assert!(session.has_text_field());
    // Esc closes it, writing nothing.
    let before: String = text(&session).to_string();
    session.handle(Command::Cancel);
    assert!(session.cue_dialog().is_none());
    assert_eq!(text(&session), before);
}

#[test]
fn a_defined_cue_with_its_value_is_placed_on_a_beat() {
    // Bar 2 rests.
    let mut session: Session = session_on_bar(1);
    session.handle(Command::Commit);
    // The menu: Start, Organ, LPF, + New cue, then the plain messages.
    session.handle(Command::Down);
    session.handle(Command::Down);
    assert_eq!(
        session.cue_dialog().unwrap().chosen(),
        CueMenuItem::Defined(2)
    );
    session.handle(Command::Right);
    // At: beat 2.
    for _ in 0..4 {
        session.handle(Command::Right);
    }
    // Length: a half note.
    session.handle(Command::Down);
    session.handle(Command::Left);
    // Value 64.
    session.handle(Command::Down);
    assert_eq!(
        session.cue_dialog().unwrap().focus,
        CueFocus::Field(CueField::Value)
    );
    session.type_text("64");
    assert_eq!(
        session.cue_dialog().unwrap().element_text().unwrap(),
        "\"LPF\" 64:h"
    );
    session.handle(Command::Commit);
    assert!(session.cue_dialog().is_none(), "{}", message(&session));
    assert!(
        cue_line(&session).contains("| r:q \"LPF\" 64:h r:q |"),
        "{}",
        cue_line(&session)
    );
}

#[test]
fn a_missing_value_is_refused_and_the_dialog_stays() {
    let mut session: Session = session_on_bar(1);
    session.handle(Command::Commit);
    session.handle(Command::Down);
    session.handle(Command::Down);
    session.handle(Command::Commit);
    // Enter on At accepts: LPF has no value in its definition.
    session.handle(Command::Commit);
    let dialog = session.cue_dialog().unwrap();
    assert!(
        dialog
            .problem
            .as_deref()
            .unwrap_or_default()
            .contains("no value, so the use gives it"),
        "{:?}",
        dialog.problem
    );
}

#[test]
fn a_plain_message_and_the_first_repeat_only_are_written_in_a_repeated_bar() {
    // Bar 3 is inside |% %|.
    let mut session: Session = session_on_bar(2);
    session.handle(Command::Commit);
    assert!(session.cue_dialog().unwrap().inside_repeat);
    // The plain "program", after the three definitions and "+ New cue".
    session.handle(Command::CueClick(CueTarget::Menu(3 + 1 + 3)));
    assert_eq!(
        session.cue_dialog().unwrap().chosen(),
        CueMenuItem::Plain(CueMessageKind::Program)
    );
    session.handle(Command::CueClick(CueTarget::Field(CueField::Number)));
    session.type_text("7");
    session.handle(Command::CueClick(CueTarget::Passes(true)));
    assert_eq!(
        session.cue_dialog().unwrap().element_text().unwrap(),
        "\"program 7\"(\"1st repeat only\"):q"
    );
    session.handle(Command::CueClick(CueTarget::Field(CueField::Accept)));
    assert!(session.cue_dialog().is_none(), "{}", message(&session));
    assert!(
        cue_line(&session).contains("|% \"program 7\"(\"1st repeat only\"):q r:q r:h %|"),
        "{}",
        cue_line(&session)
    );
}

#[test]
fn remove_makes_the_cue_at_at_a_rest() {
    let mut session: Session = session_on_bar(0);
    session.handle(Command::Commit);
    session.handle(Command::CueClick(CueTarget::Field(CueField::Remove)));
    assert!(session.cue_dialog().is_none(), "{}", message(&session));
    assert!(
        cue_line(&session).starts_with("line \"SQ-1 cues\"  | r:h \"Start\":h |"),
        "{}",
        cue_line(&session)
    );
}

#[test]
fn a_new_definition_is_made_in_the_menu() {
    let mut session: Session = session_on_bar(1);
    session.handle(Command::Commit);
    // Ins opens a new definition in its row.
    session.handle(Command::OpenLineMenu);
    assert_eq!(session.cue_dialog().unwrap().focus, CueFocus::Definition);
    session.type_text("Res");
    session.handle(Command::Commit); // to the check boxes
    for _ in 0..4 {
        session.handle(Command::Down);
    }
    session.handle(Command::Commit); // cc marked
    session.handle(Command::Down);
    session.type_text("71");
    session.handle(Command::Down);
    session.handle(Command::Commit); // Enter on Value writes it
    let dialog = session.cue_dialog().unwrap();
    assert!(dialog.editing.is_none(), "{:?}", dialog.problem);
    assert!(
        text(&session).contains("  cue \"Res\"  cc 71\n"),
        "{}",
        text(&session)
    );
    assert_eq!(dialog.chosen(), CueMenuItem::Defined(3));
}

#[test]
fn a_renamed_definition_is_renamed_where_it_is_placed() {
    let mut session: Session = session_on_bar(1);
    session.handle(Command::Commit);
    // Organ, then E opens it.
    session.handle(Command::Down);
    session.type_text("e");
    session.handle(Command::EntryKey(EntryKey::End));
    session.type_text(" 2");
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Value,
    )));
    session.handle(Command::Commit);
    assert!(
        session.cue_dialog().unwrap().editing.is_none(),
        "{:?}",
        session.cue_dialog().unwrap().problem
    );
    assert!(text(&session).contains("  cue \"Organ 2\"  program 3\n"));
    assert!(
        cue_line(&session).contains("\"Organ 2\":h"),
        "{}",
        cue_line(&session)
    );
}

#[test]
fn deleting_a_placed_definition_asks_and_then_removes_every_use() {
    let mut session: Session = session_on_bar(1);
    session.handle(Command::Commit);
    session.handle(Command::Down); // Organ
    session.handle(Command::EntryKey(EntryKey::Delete));
    let note: String = session
        .cue_dialog()
        .unwrap()
        .note
        .clone()
        .unwrap_or_default();
    assert!(
        note.contains("\"Organ\" is placed once: Verse bar 1. Delete again removes the cue"),
        "{note}"
    );
    session.handle(Command::EntryKey(EntryKey::Delete));
    assert!(
        !text(&session).contains("cue \"Organ\""),
        "{}",
        text(&session)
    );
    assert!(
        cue_line(&session).starts_with("line \"SQ-1 cues\"  | r:h \"Start\":h |"),
        "{}",
        cue_line(&session)
    );
}

#[test]
fn esc_after_the_first_delete_keeps_the_definition() {
    let mut session: Session = session_on_bar(1);
    session.handle(Command::Commit);
    session.handle(Command::Down);
    session.handle(Command::EntryKey(EntryKey::Delete));
    session.handle(Command::Cancel);
    assert!(session.cue_dialog().is_some());
    session.handle(Command::EntryKey(EntryKey::Delete));
    // A Delete after Esc asks again.
    assert!(text(&session).contains("cue \"Organ\""));
}
