//! Tests of Ins and Delete for cue lines in the Section Editor (EFS-5.14),
//! on `songs_canonical/line_menu/line_menu.song`.

use super::*;
use crate::library::Libraries;
use crate::section_lines::CueLine;

const SONG: &str = include_str!("../../../../songs_canonical/line_menu/line_menu.song");

const PLAIN: usize = 0;
const FULL: usize = 1;
const REPEATS: usize = 2;
const KEYS: usize = 0;
const BASS: usize = 1;

/// F3 on the first note of `track` in `entry`.
fn session_on(entry: usize, track: usize) -> Session {
    let document: SongDocument = SongDocument::new("line_menu.song", SONG.to_string()).unwrap();
    // The tests use no library.
    let libraries: Libraries = Libraries::read("p.library", "", "r.library", "").unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    session.handle(Command::SelectElement {
        entry,
        bar: 0,
        track,
        element: 0,
        pass_number: 1,
    });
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

fn cues() -> CueLine {
    CueLine {
        track_name: String::from("Cues"),
    }
}

fn strings(words: &[&str]) -> Vec<String> {
    words
        .iter()
        .map(|word: &&str| (*word).to_string())
        .collect()
}

#[test]
fn ins_offers_the_cue_lines_the_section_has_not() {
    let mut session: Session = session_on(PLAIN, KEYS);
    session.handle(Command::OpenLineMenu);
    let menu: &LineMenu = session.line_menu().unwrap();
    assert_eq!(menu.title(), "Insert a line in \"Plain\"");
    assert_eq!(menu.lines, vec![cues()]);
    // Esc adds nothing.
    let before: String = text(&session).to_string();
    session.handle(Command::Cancel);
    assert!(session.line_menu().is_none());
    assert_eq!(text(&session), before);

    // "Full" has its cue line.
    let mut full: Session = session_on(FULL, KEYS);
    full.handle(Command::OpenLineMenu);
    assert!(full.line_menu().is_none());
    assert!(
        message(&full).contains("Nothing to insert"),
        "{}",
        message(&full)
    );
}

#[test]
fn ins_adds_a_cue_line_of_rests_and_selects_it() {
    let mut session: Session = session_on(PLAIN, KEYS);
    session.handle(Command::OpenLineMenu);
    session.handle(Command::Commit);
    assert!(
        text(&session)
            .contains("  line \"Bass\"  | C2:h. | G2:h. |\n  line \"Cues\"  | r:h. | r:h. |\n"),
        "{}",
        text(&session)
    );
    assert_eq!(session.selected_cue_line(), Some(cues()));
    // Undone with U.
    session.handle(Command::Undo);
    assert!(!text(&session).contains("line \"Cues\"  | r:h."));
}

#[test]
fn delete_asks_and_another_key_between_keeps_the_line() {
    let mut session: Session = session_on(FULL, KEYS);
    // Keys's notes, up to the cue line.
    session.handle(Command::Up);
    assert_eq!(session.selected_cue_line(), Some(cues()));
    let full_cues: &str = "line \"Cues\"  | \"Start SQ-1\":w | r:w |";
    session.handle(Command::DeleteLine);
    assert!(
        message(&session).contains("Press Delete again"),
        "{}",
        message(&session)
    );
    session.handle(Command::Up);
    session.handle(Command::DeleteLine);
    assert!(text(&session).contains(full_cues));
    session.handle(Command::DeleteLine);
    assert!(!text(&session).contains(full_cues));
    assert_eq!(session.selection.line, SelectedLine::Notes);
}

#[test]
fn up_and_down_go_through_the_cue_line_and_the_voice_tracks() {
    let mut session: Session = session_on(FULL, KEYS);
    session.handle(Command::Up);
    assert_eq!(session.selection.line, SelectedLine::Cue(0));
    // The first line: no further.
    session.handle(Command::Up);
    assert_eq!(session.selection.line, SelectedLine::Cue(0));
    // Down through Keys's notes to Bass's notes.
    session.handle(Command::Down);
    session.handle(Command::Down);
    assert_eq!(session.selection.track, BASS);
    assert_eq!(session.selection.line, SelectedLine::Notes);
}

#[test]
fn a_cue_row_follows_the_repeat_signs() {
    // "Repeats" plays its bars 1 1 2.
    let session: Session = session_on(REPEATS, KEYS);
    assert_eq!(
        session.section_cue_bars(&cues()),
        Ok(strings(&["\"Start SQ-1\":w", "\"Start SQ-1\":w", "r:w"]))
    );
}

#[test]
fn delete_keeps_a_voice_tracks_only_line_and_note_keys_need_the_notes() {
    let mut session: Session = session_on(PLAIN, BASS);
    session.handle(Command::DeleteLine);
    assert_eq!(message(&session), "A voice track keeps one line.");

    let mut full: Session = session_on(FULL, KEYS);
    full.handle(Command::Up);
    let before: String = text(&full).to_string();
    full.handle(Command::Length(LengthKey::Double));
    assert_eq!(text(&full), before);
    assert!(
        message(&full).contains("Select a line of notes first"),
        "{}",
        message(&full)
    );
}

#[test]
fn ins_without_a_cue_track_says_to_add_one() {
    const NO_CONTROL: &str =
        include_str!("../../../../songs_canonical/line_menu/no_control_track.song");
    let document: SongDocument =
        SongDocument::new("no_control_track.song", NO_CONTROL.to_string()).unwrap();
    let libraries: Libraries = Libraries::read("p.library", "", "r.library", "").unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    session.handle(Command::OpenLineMenu);
    assert!(session.line_menu().is_none());
    assert_eq!(
        message(&session),
        "The song has no cue control track. Add one in Song Settings (F6) first."
    );
}

#[test]
fn r_and_e_edit_a_bar_of_the_cue_line() {
    // "Full", bar 2 of the cue line, which rests.
    let mut session: Session = session_on(FULL, KEYS);
    session.handle(Command::SelectElement {
        entry: FULL,
        bar: 1,
        track: KEYS,
        element: 1,
        pass_number: 1,
    });
    session.handle(Command::Up);
    assert_eq!(session.selection.line, SelectedLine::Cue(0));
    // R: the rest becomes the track's first cue, and back.
    session.handle(Command::ToggleRest);
    assert!(
        text(&session).contains("line \"Cues\"  | \"Start SQ-1\":w | \"Start SQ-1\":w |"),
        "{}\n{}",
        message(&session),
        text(&session)
    );
    session.handle(Command::ToggleRest);
    assert!(text(&session).contains("line \"Cues\"  | \"Start SQ-1\":w | r:w |"));
    // E: the bar typed, a controller cue named by its message, which is
    // declared on the track with the destination of its first cue.
    session.handle(Command::EditAsText);
    for _ in 0.."r:w".len() {
        session.handle(Command::EntryKey(EntryKey::Backspace));
    }
    session.type_text("\"cc 74 value 64\":h r:h");
    session.handle(Command::Commit);
    assert!(
        text(&session).contains("line \"Cues\"  | \"Start SQ-1\":w | \"cc 74 value 64\":h r:h |"),
        "{}\n{}",
        message(&session),
        text(&session)
    );
    assert!(
        text(&session).contains("  cue \"cc 74 value 64\"  destination \"SQ-1\"  cc 74 value 64\n")
    );
    assert!(session.text_entry().is_none());
    // A name that is neither declared nor a message is refused; the field
    // stays open.
    session.handle(Command::EditAsText);
    session.type_text(" \"Nothing\":q");
    session.handle(Command::Commit);
    assert!(session.text_entry().is_some(), "{}", message(&session));
}
