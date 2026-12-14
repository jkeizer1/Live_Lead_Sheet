//! Tests of the section tempo dialog (T in the Section Editor) and of T in
//! Compose Sections, on `songs_canonical/section_tempo/section_tempo.song`.

use super::*;
use crate::library::Libraries;

const SONG: &str = include_str!("../../../../songs_canonical/section_tempo/section_tempo.song");
const PROGRESSIONS: &str =
    include_str!("../../../../songs_canonical/composer/composer_progressions.library");
const RHYTHMS: &str = include_str!("../../../../songs_canonical/composer/composer_rhythms.library");

const OWN_TEMPO: usize = 0;
const SECTIONS_TEMPO: usize = 1;
const SONGS_TEMPO: usize = 2;
const BARE: usize = 3;

fn session_in(mode: Mode, entry: usize) -> Session {
    let document: SongDocument = SongDocument::new("section_tempo.song", SONG.to_string()).unwrap();
    let libraries: Libraries =
        Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(mode));
    session.handle(Command::SelectEntry(entry));
    session
}

/// F3 with the dialog open on `entry`.
fn dialog_on(entry: usize) -> Session {
    let mut session: Session = session_in(Mode::SectionEditor, entry);
    session.handle(Command::OpenSectionTempo);
    assert!(
        session.section_tempo_dialog().is_some(),
        "{:?}",
        session.message()
    );
    session
}

fn dialog(session: &Session) -> &SectionTempoDialog {
    session.section_tempo_dialog().unwrap()
}

/// Empties the field and types `typed`, then Accept.
fn accept(session: &mut Session, typed: &str) {
    session.handle(Command::EntryKey(EntryKey::End));
    for _ in 0..8 {
        session.handle(Command::EntryKey(EntryKey::Backspace));
    }
    session.type_text(typed);
    session.handle(Command::Down);
    assert_eq!(dialog(session).focus, SectionTempoRow::Accept);
    session.handle(Command::Commit);
}

fn expect_text(session: &Session, wanted: &str) {
    let text: &str = session.document().text();
    assert!(text.contains(wanted), "wanted {wanted:?} in:\n{text}");
}

#[test]
fn from_an_entry_with_its_own_tempo_t_edits_the_sections() {
    let mut session: Session = dialog_on(OWN_TEMPO);
    assert_eq!(dialog(&session).title(), "Tempo of section \"Verse\"");
    assert_eq!(dialog(&session).tempo.text(), "90");
    assert_eq!(
        dialog(&session).entry_note,
        "Entry 1 plays its own tempo, 140 beats/min; this does not change it"
    );
    accept(&mut session, "95");
    assert!(session.section_tempo_dialog().is_none());
    expect_text(&session, "key C major  meter 4/4  tempo 95 beats/min");
    expect_text(&session, "\"Verse\"  tempo 140 beats/min");
}

#[test]
fn the_dialog_says_which_tempo_each_entry_plays() {
    assert_eq!(
        dialog(&dialog_on(SECTIONS_TEMPO)).entry_note,
        "Entry 2 plays the section's tempo, now 90 beats/min"
    );
    assert_eq!(
        dialog(&dialog_on(SONGS_TEMPO)).entry_note,
        "Entry 3 plays the song's tempo, 100 beats/min; this does not change it"
    );
}

#[test]
fn a_section_with_no_tempo_takes_one() {
    let mut session: Session = dialog_on(BARE);
    assert_eq!(dialog(&session).tempo.text(), "");
    accept(&mut session, "80");
    expect_text(&session, "key C major  meter 4/4  tempo 80 beats/min");
}

#[test]
fn a_wrong_tempo_keeps_the_dialog_open() {
    let mut session: Session = dialog_on(OWN_TEMPO);
    accept(&mut session, "0");
    assert_eq!(session.document().text(), SONG);
    assert!(dialog(&session).problem.is_some());
}

#[test]
fn esc_drops_the_dialog_and_changes_nothing() {
    let mut session: Session = dialog_on(OWN_TEMPO);
    session.type_text("5");
    session.handle(Command::Cancel);
    assert!(session.section_tempo_dialog().is_none());
    assert_eq!(session.document().text(), SONG);
}

#[test]
fn t_in_f2_steps_the_sections_own_tempo_each_press() {
    // The entry plays its own 140; the section's 90 moves 5 a press.
    let mut session: Session = session_in(Mode::ComposeSections, OWN_TEMPO);
    session.handle(Command::Tempo(5));
    session.handle(Command::Tempo(5));
    expect_text(&session, "key C major  meter 4/4  tempo 100 beats/min");
}
