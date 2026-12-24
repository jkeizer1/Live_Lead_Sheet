//! Tests of Ins and Shift+Delete for cue lines in the Section Editor (EFS-5.14),
//! of H (EFS-1.5), and of moving a line with Alt+Home and Alt+Up or
//! Alt+Down, on `songs_canonical/line_menu/line_menu.song`.

use super::*;
use crate::library::Libraries;
use crate::section_lines::CueLine;
use crate::session_music::Step;

const SONG: &str = include_str!("../../../../songs_canonical/line_menu/line_menu.song");

const PLAIN: usize = 0;
const FULL: usize = 1;
const REPEATS: usize = 2;
const TWO_CUE_LINES: usize = 3;
const DYNAMICS: usize = 4;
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

/// Keys cue line `number`.
fn keys_cues(number: u8) -> CueLine {
    CueLine {
        track_name: String::from("Keys"),
        number,
    }
}

fn cues() -> CueLine {
    keys_cues(1)
}

fn strings(words: &[&str]) -> Vec<String> {
    words
        .iter()
        .map(|word: &&str| (*word).to_string())
        .collect()
}

#[test]
fn ins_offers_the_selected_tracks_next_cue_line() {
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

    // "Full" has Keys cue line 1: Ins offers cue line 2.
    let mut full: Session = session_on(FULL, KEYS);
    full.handle(Command::OpenLineMenu);
    assert_eq!(full.line_menu().unwrap().lines, vec![keys_cues(2)]);
    // On Bass, Bass cue line 1.
    let mut bass: Session = session_on(FULL, BASS);
    bass.handle(Command::OpenLineMenu);
    assert_eq!(
        bass.line_menu().unwrap().lines,
        vec![CueLine {
            track_name: String::from("Bass"),
            number: 1
        }]
    );
}

#[test]
fn ins_adds_a_cue_line_of_rests_under_its_track_and_selects_it() {
    let mut session: Session = session_on(PLAIN, KEYS);
    session.handle(Command::OpenLineMenu);
    session.handle(Command::Commit);
    assert!(
        text(&session).contains(
            "  line \"Keys\"  | I:h. | V:h. |\n  line \"Keys\"  cue_line 1  | r:h. | r:h. |\n  \
             line \"Bass\""
        ),
        "{}",
        text(&session)
    );
    assert_eq!(session.selected_cue_line(), Some(cues()));
    // Undone with U.
    session.handle(Command::Undo);
    assert!(!text(&session).contains("cue_line 1  | r:h."));

    // Under the track's last cue line, numbered after it.
    let mut full: Session = session_on(FULL, KEYS);
    full.handle(Command::OpenLineMenu);
    full.handle(Command::Commit);
    assert!(
        text(&full).contains(
            "  line \"Keys\"  cue_line  | \"start\":w | r:w |\n  line \"Keys\"  cue_line 2  \
             | r:w | r:w |\n"
        ),
        "{}",
        text(&full)
    );
    assert_eq!(full.selected_cue_line(), Some(keys_cues(2)));
}

#[test]
fn delete_asks_and_another_key_between_keeps_the_line() {
    let mut session: Session = session_on(FULL, KEYS);
    // Keys's notes, down to its cue line.
    session.handle(Command::Down);
    assert_eq!(session.selected_cue_line(), Some(cues()));
    let full_cues: &str = "line \"Keys\"  cue_line  | \"start\":w | r:w |";
    session.handle(Command::DeleteLine);
    assert!(
        message(&session).contains("Press Shift+Delete again"),
        "{}",
        message(&session)
    );
    // Other keys between: up to the notes and back down to the cue line.
    session.handle(Command::Up);
    session.handle(Command::Down);
    session.handle(Command::DeleteLine);
    assert!(text(&session).contains(full_cues));
    session.handle(Command::DeleteLine);
    assert!(!text(&session).contains(full_cues));
    assert_eq!(session.selection.line, SelectedLine::Notes);
}

#[test]
fn up_and_down_go_through_each_track_and_then_its_cue_lines() {
    let mut session: Session = session_on(FULL, KEYS);
    // Keys's notes are the first line: no further up.
    session.handle(Command::Up);
    assert_eq!(session.selection.track, KEYS);
    assert_eq!(session.selection.line, SelectedLine::Notes);
    // Down to Keys's cue line, drawn below its notes, then Bass's notes.
    session.handle(Command::Down);
    assert_eq!(session.selection.line, SelectedLine::Cue(0));
    assert_eq!(session.selection.track, KEYS);
    session.handle(Command::Down);
    assert_eq!(session.selection.track, BASS);
    assert_eq!(session.selection.line, SelectedLine::Notes);
    // And back up to Keys's cue line.
    session.handle(Command::Up);
    assert_eq!(session.selection.line, SelectedLine::Cue(0));
    assert_eq!(session.selection.track, KEYS);
}

#[test]
fn a_cue_row_follows_the_repeat_signs() {
    // "Repeats" plays its bars 1 1 2.
    let session: Session = session_on(REPEATS, KEYS);
    assert_eq!(
        session.section_cue_bars(&cues()),
        Ok(strings(&["\"start\":w", "\"start\":w", "r:w"]))
    );
}

#[test]
fn delete_keeps_a_voice_tracks_only_line_and_a_cue_line_has_no_pitches() {
    let mut session: Session = session_on(PLAIN, BASS);
    session.handle(Command::DeleteLine);
    assert_eq!(message(&session), "A voice track keeps one line.");

    let mut full: Session = session_on(FULL, KEYS);
    full.handle(Command::Down);
    let before: String = text(&full).to_string();
    full.handle(Command::Move(Step::Diatonic(1)));
    assert_eq!(text(&full), before);
    assert_eq!(
        message(&full),
        "A cue line has no pitches or marks. That key changes notes."
    );
}

#[test]
fn h_hides_the_selected_line_and_shows_it_again_writing_nothing() {
    let mut session: Session = session_on(FULL, KEYS);
    let before: String = text(&session).to_string();
    // Keys's notes.
    session.handle(Command::ToggleLineHidden);
    assert!(session.is_line_hidden("Keys", TrackLine::Notes));
    assert!(
        message(&session).contains("\"Keys\" hidden"),
        "{}",
        message(&session)
    );
    // ↓ still stops on the lines below; H on the cue line hides it too.
    session.handle(Command::Down);
    assert_eq!(session.selected_cue_line(), Some(cues()));
    session.handle(Command::ToggleLineHidden);
    assert!(session.is_line_hidden("Keys", TrackLine::Cue(1)));
    // ↑ stops on the hidden notes line; H shows it again.
    session.handle(Command::Up);
    assert_eq!(session.selection.line, SelectedLine::Notes);
    session.handle(Command::ToggleLineHidden);
    assert!(!session.is_line_hidden("Keys", TrackLine::Notes));
    assert!(session.is_line_hidden("Keys", TrackLine::Cue(1)));
    // Hiding is not composing: nothing to save or undo.
    assert_eq!(text(&session), before);
    assert!(!session.document().has_unsaved_edits());
}

#[test]
fn the_dynamics_line_is_selected_between_the_notes_and_the_cue_lines_and_h_hides_it() {
    let mut session: Session = session_on(DYNAMICS, KEYS);
    let before: String = text(&session).to_string();
    session.handle(Command::Down);
    assert_eq!(session.selection.line, SelectedLine::Dynamics);
    assert_eq!(session.selection.track, KEYS);
    session.handle(Command::ToggleLineHidden);
    assert!(session.is_line_hidden("Keys", TrackLine::Dynamics));
    assert!(!session.is_line_hidden("Keys", TrackLine::Notes));
    assert!(
        message(&session).contains("\"Keys\" dynamics hidden"),
        "{}",
        message(&session)
    );
    // Note keys are refused there; Shift+Delete does not remove it.
    session.handle(Command::Length(LengthKey::Double));
    assert!(
        message(&session).contains("Select a line of notes first"),
        "{}",
        message(&session)
    );
    session.handle(Command::DeleteLine);
    assert_eq!(
        message(&session),
        "A dynamics line is changed with B Y, not deleted."
    );
    // Alt+Home selects it; it moves only with its track.
    session.handle(Command::SelectLineItself);
    assert!(session.selection.line_itself);
    session.handle(Command::Move(Step::Octave(1)));
    assert!(
        message(&session).contains("moves with its track"),
        "{}",
        message(&session)
    );
    session.handle(Command::Left);
    // B Y opens the dynamics dialog from it.
    session.handle(Command::OpenDynamics);
    assert!(session.dynamics_dialog().is_some(), "{}", message(&session));
    session.handle(Command::Cancel);
    // ↓ goes on to the cue line, ↑ back to the dynamics line.
    session.handle(Command::Down);
    assert_eq!(session.selected_cue_line(), Some(cues()));
    session.handle(Command::Up);
    assert_eq!(session.selection.line, SelectedLine::Dynamics);
    assert_eq!(text(&session), before);
}

#[test]
fn alt_home_selects_the_track_and_alt_arrows_move_it_among_the_voice_tracks() {
    let mut session: Session = session_on(PLAIN, BASS);
    session.handle(Command::SelectLineItself);
    assert!(session.selection.line_itself);
    session.handle(Command::Move(Step::Octave(1)));
    let moved: &str = text(&session);
    let bass_at: usize = moved.find("track \"Bass\"").unwrap();
    let keys_at: usize = moved.find("track \"Keys\"").unwrap();
    assert!(bass_at < keys_at, "{moved}");
    // The track stays selected, now the first voice track.
    assert_eq!(session.selection.track, 0);
    assert!(session.selection.line_itself);
    // At the top: no further.
    session.handle(Command::Move(Step::Octave(1)));
    assert!(
        message(&session).contains("already the first voice track"),
        "{}",
        message(&session)
    );
    // ← returns to the notes; Alt+Up then moves them an octave again.
    session.handle(Command::Left);
    assert!(!session.selection.line_itself);
    // U takes the move back.
    session.handle(Command::Undo);
    assert_eq!(text(&session), SONG);
}

#[test]
fn a_cue_line_moves_among_its_tracks_cue_lines_by_swapping_numbers() {
    let mut session: Session = session_on(TWO_CUE_LINES, KEYS);
    session.handle(Command::Down);
    assert_eq!(session.selected_cue_line(), Some(keys_cues(1)));
    session.handle(Command::ToggleLineHidden);
    session.handle(Command::SelectLineItself);
    session.handle(Command::Move(Step::Octave(-1)));
    assert!(
        text(&session).contains(
            "  line \"Keys\"  cue_line 2  | \"start\":w |\n  line \"Keys\"  cue_line 1  | \"LPF\" \
             40:w |\n"
        ),
        "{}",
        text(&session)
    );
    // The moved line stays selected and hidden, under its new number.
    assert_eq!(session.selected_cue_line(), Some(keys_cues(2)));
    assert!(session.is_line_hidden("Keys", TrackLine::Cue(2)));
    assert!(!session.is_line_hidden("Keys", TrackLine::Cue(1)));
    // The last cue line: no further down.
    session.handle(Command::Move(Step::Octave(-1)));
    assert!(
        message(&session).contains("already the last of its track's cue lines"),
        "{}",
        message(&session)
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
    session.handle(Command::Down);
    assert_eq!(session.selection.line, SelectedLine::Cue(0));
    // R: the rest becomes the song's first defined cue, and back.
    session.handle(Command::ToggleRest);
    assert!(
        text(&session).contains("cue_line  | \"start\":w | \"start\":w |"),
        "{}\n{}",
        message(&session),
        text(&session)
    );
    session.handle(Command::ToggleRest);
    assert!(text(&session).contains("cue_line  | \"start\":w | r:w |"));
    // E: the bar typed, a defined cue with its value and its own delay.
    session.handle(Command::EditAsText);
    for _ in 0.."r:w".len() {
        session.handle(Command::EntryKey(EntryKey::Backspace));
    }
    session.type_text("\"LPF\"(delay_cue:20ms) 64:h r:h");
    session.handle(Command::Commit);
    assert!(
        text(&session).contains("cue_line  | \"start\":w | \"LPF\"(delay_cue:20ms) 64:h r:h |"),
        "{}\n{}",
        message(&session),
        text(&session)
    );
    assert!(session.text_entry().is_none());
    // R on that bar makes its cue a rest of the cue's length.
    session.handle(Command::ToggleRest);
    assert!(
        text(&session).contains("cue_line  | \"start\":w | r:h r:h |"),
        "{}\n{}",
        message(&session),
        text(&session)
    );
    // A name that is not defined is refused, a message too: a cue is used
    // only through its definition. The field stays open.
    for typed in [" \"Nothing\":q", " \"cc 74 value 64\":q"] {
        session.handle(Command::EditAsText);
        session.type_text(typed);
        session.handle(Command::Commit);
        assert!(session.text_entry().is_some(), "{}", message(&session));
        session.handle(Command::Cancel);
    }
}
