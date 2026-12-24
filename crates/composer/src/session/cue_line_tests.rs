//! The note and bar keys on a cue line in the Section Editor (`Cue_Spec.md`,
//! section 6), on `songs_canonical/cue_line_keys/cue_line_keys.song`.

use super::*;
use crate::library::Libraries;
use crate::note_edits::LengthKey;
use crate::session::text_entry::EntryKey;
use note_spelling::note_value::BaseValue;

const SONG: &str = include_str!("../../../../songs_canonical/cue_line_keys/cue_line_keys.song");

const CUES: usize = 0;
const KEYS: usize = 0;

/// F3 on Keys's note `element` in bar `bar`, then ↓ to its cue line.
fn session_on_cue_line(bar: usize, element: usize) -> Session {
    let document: SongDocument = SongDocument::new("cue_line_keys.song", SONG.to_string()).unwrap();
    // The tests use no library.
    let libraries: Libraries = Libraries::read("p.library", "", "r.library", "").unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    session.handle(Command::SelectElement {
        entry: CUES,
        bar,
        track: KEYS,
        element,
        pass_number: 1,
    });
    session.handle(Command::Down);
    assert_eq!(session.selection.line, SelectedLine::Cue(0));
    session
}

fn cue_line(session: &Session) -> String {
    session
        .document()
        .text()
        .lines()
        .find(|line| line.trim_start().starts_with("line \"Keys\"  cue_line"))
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
fn down_from_a_note_selects_the_cue_lines_element_at_its_beat() {
    // Keys's third quarter note, on beat 3: LVL 90, the cue line's third
    // element (index 2).
    let session: Session = session_on_cue_line(0, 2);
    assert_eq!(session.selection.element, 2);
    // Right and Left step through the cue line's elements.
    let mut session: Session = session;
    session.handle(Command::Right);
    assert_eq!(session.selection.element, 3);
    session.handle(Command::Left);
    session.handle(Command::Left);
    assert_eq!(session.selection.element, 1);
    // Up returns to the note at that beat.
    session.handle(Command::Up);
    assert_eq!(session.selection.line, SelectedLine::Notes);
    assert_eq!(session.selection.element, 1);
}

#[test]
fn length_keys_change_a_cue_and_rests_fill_the_bar() {
    let mut session: Session = session_on_cue_line(0, 0);
    // 2: LPF 40 a half note; what follows moves later, into the rest at the
    // bar's end, as notes do.
    session.handle(Command::Length(LengthKey::Value(BaseValue::Half)));
    assert_eq!(
        cue_line(&session),
        "line \"Keys\"  cue_line 1  | \"LPF\" 40:h r:q \"LVL\" 90:q | r:w |",
        "{}",
        message(&session)
    );
    // U takes it back.
    session.handle(Command::Undo);
    assert_eq!(session.document().text(), SONG);
}

#[test]
fn a_cue_made_longer_than_the_bar_holds_the_bar_over_full() {
    // LVL 90 on beat 3 made a whole note: the bar runs over by a half note.
    let mut session: Session = session_on_cue_line(0, 2);
    session.handle(Command::Length(LengthKey::Value(BaseValue::Whole)));
    assert!(session.held().is_some(), "{}", message(&session));
    // The song keeps the bar as it was; the cue row shows the work copy.
    assert_eq!(session.document().text(), SONG);
    let elements: usize = session.timeline.entries[CUES].bars[0].tracks[KEYS].cue_lines[0]
        .elements
        .len();
    assert_eq!(elements, 3);
    // X cuts the cue at the bar's end.
    session.handle(Command::HeldCut);
    assert!(session.held().is_none());
    assert_eq!(
        cue_line(&session),
        "line \"Keys\"  cue_line 1  | \"LPF\" 40:q r:q \"LVL\" 90:h | r:w |",
        "{}",
        message(&session)
    );
}

#[test]
fn r_places_the_cue_before_it_and_makes_a_cue_a_rest() {
    let mut session: Session = session_on_cue_line(0, 1);
    // The rest on beat 2 takes LPF 40, the cue before it.
    session.handle(Command::ToggleRest);
    assert_eq!(
        cue_line(&session),
        "line \"Keys\"  cue_line 1  | \"LPF\" 40:q \"LPF\" 40:q \"LVL\" 90:q r:q | r:w |",
        "{}",
        message(&session)
    );
    // R again: a rest.
    session.handle(Command::ToggleRest);
    assert_eq!(session.document().text(), SONG);
    // Bar 2's rest takes LVL 90, the nearest cue before it.
    session.handle(Command::SelectCueElement {
        entry: CUES,
        bar: 1,
        track: KEYS,
        place: 0,
        element: 4,
    });
    session.handle(Command::ToggleRest);
    assert_eq!(
        cue_line(&session),
        "line \"Keys\"  cue_line 1  | \"LPF\" 40:q r:q \"LVL\" 90:q r:q | \"LVL\" 90:w |",
        "{}",
        message(&session)
    );
}

#[test]
fn d_deletes_a_cue_and_note_keys_for_pitches_are_refused() {
    let mut session: Session = session_on_cue_line(0, 2);
    session.handle(Command::DeleteNotes { backspace: false });
    assert_eq!(
        cue_line(&session),
        "line \"Keys\"  cue_line 1  | \"LPF\" 40:q r:q r:h | r:w |",
        "{}",
        message(&session)
    );
    let before: String = session.document().text().to_string();
    session.handle(Command::Mark(MarkKey::Accent));
    assert_eq!(session.document().text(), before);
    assert!(message(&session).contains("A cue line has no pitches or marks"));
}

#[test]
fn e_replaces_the_selected_element_with_typed_cues() {
    let mut session: Session = session_on_cue_line(0, 1);
    session.handle(Command::EditAsText);
    assert!(matches!(
        session.text_entry(),
        Some(TextEntry::ElementText { cue_line: true, .. })
    ));
    for _ in 0.."r:q".len() {
        session.handle(Command::EntryKey(EntryKey::Backspace));
    }
    session.type_text("\"LVL\":e \"LPF\" 64:e");
    session.handle(Command::Commit);
    assert_eq!(
        cue_line(&session),
        "line \"Keys\"  cue_line 1  | \"LPF\" 40:q \"LVL\":e \"LPF\" 64:e \"LVL\" 90:q r:q | r:w |",
        "{}",
        message(&session)
    );
}

/// F3 on Keys's cue line in bar `bar`, with the composer test libraries.
fn session_with_libraries_on_cue_line(bar: usize, element: usize) -> Session {
    const PROGRESSIONS: &str =
        include_str!("../../../../songs_canonical/composer/composer_progressions.library");
    const RHYTHMS: &str =
        include_str!("../../../../songs_canonical/composer/composer_rhythms.library");
    let document: SongDocument = SongDocument::new("cue_line_keys.song", SONG.to_string()).unwrap();
    let libraries: Libraries =
        Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    session.handle(Command::SelectElement {
        entry: CUES,
        bar,
        track: KEYS,
        element,
        pass_number: 1,
    });
    session.handle(Command::Down);
    assert_eq!(session.selection.line, SelectedLine::Cue(0));
    session
}

#[test]
fn a_library_rhythm_goes_to_the_selected_cue_line() {
    // Bar 2 rests; the nearest cue before it is LVL 90.
    let mut session: Session = session_with_libraries_on_cue_line(1, 4);
    session.handle(Command::SetTab(LibraryTab::Rhythms));
    session.handle(Command::SwitchPane);
    for _ in 0..8 {
        if session
            .preview()
            .is_some_and(|preview: &Preview| preview.label == "Rhythm \"Quarter-note pulses\"")
        {
            break;
        }
        session.handle(Command::Down);
    }
    // Enter applies the rhythm; it does not open the Cue Apply Dialog.
    session.handle(Command::Commit);
    assert!(session.cue_dialog().is_none());
    assert_eq!(
        cue_line(&session),
        "line \"Keys\"  cue_line 1  | \"LPF\" 40:q r:q \"LVL\" 90:q r:q | \"LVL\" 90:q \"LVL\" \
         90:q \"LVL\" 90:q \"LVL\" 90:q |",
        "{}",
        message(&session)
    );
    // Keys's notes are as they were.
    assert!(
        session
            .document()
            .text()
            .contains("line \"Keys\"  | I:q I:q I:q I:q | V:w |")
    );
}

#[test]
fn a_library_progression_is_refused_on_a_cue_line() {
    let mut session: Session = session_with_libraries_on_cue_line(1, 4);
    session.handle(Command::SetTab(LibraryTab::Progressions));
    session.handle(Command::SwitchPane);
    session.handle(Command::Down);
    session.handle(Command::Commit);
    assert!(
        message(&session).contains("a cue line takes rhythms"),
        "{}",
        message(&session)
    );
    assert_eq!(session.document().text(), SONG);
}

#[test]
fn notes_copied_onto_a_cue_line_give_it_their_rhythm() {
    // Keys's bar 1, four quarter notes, copied whole.
    let mut session: Session = session_on_cue_line(0, 0);
    session.handle(Command::Up);
    for _ in 0..3 {
        session.handle(Command::ExtendRight);
    }
    session.handle(Command::CopyNotes);
    // Pasted on the cue line's bar 2, which rests: each note a cue, the
    // nearest before it, LVL 90.
    session.handle(Command::SelectCueElement {
        entry: CUES,
        bar: 1,
        track: KEYS,
        place: 0,
        element: 4,
    });
    session.handle(Command::PasteNotes);
    assert_eq!(
        cue_line(&session),
        "line \"Keys\"  cue_line 1  | \"LPF\" 40:q r:q \"LVL\" 90:q r:q | \"LVL\" 90:q \"LVL\" \
         90:q \"LVL\" 90:q \"LVL\" 90:q |",
        "{}",
        message(&session)
    );
    // Keys's notes are as they were.
    assert!(
        session
            .document()
            .text()
            .contains("line \"Keys\"  | I:q I:q I:q I:q | V:w |")
    );
}

#[test]
fn a_click_on_a_cue_selects_it_on_its_line() {
    let mut session: Session = session_on_cue_line(0, 0);
    session.handle(Command::Up);
    session.handle(Command::SelectCueElement {
        entry: CUES,
        bar: 0,
        track: KEYS,
        place: 0,
        element: 3,
    });
    assert_eq!(session.selection.line, SelectedLine::Cue(0));
    assert_eq!(session.selection.element, 3);
    assert!(!session.selection.line_itself);
}
