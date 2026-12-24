//! Tests of ties in the Section Editor (EFS-5.15): `~` is refused where the
//! next note plays another chord or note, and an edit that leaves a tie
//! between two notes that differ takes the tie off and says so, on
//! `songs_canonical/tie_edit/tie_edit.song`.

use super::*;
use crate::library::Libraries;
use crate::note_edits::MarkKey;
use crate::session_music::Step;

const SONG: &str = include_str!("../../../../songs_canonical/tie_edit/tie_edit.song");
const PROGRESSIONS: &str =
    include_str!("../../../../songs_canonical/composer/composer_progressions.library");
const RHYTHMS: &str = include_str!("../../../../songs_canonical/composer/composer_rhythms.library");

const TIES: usize = 0;
const KEYS: usize = 0;

fn session() -> Session {
    let document: SongDocument = SongDocument::new("tie_edit.song", SONG.to_string()).unwrap();
    let libraries: Libraries =
        Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    session
}

/// `element` counts from the start of the line: V, V7, vi7, I, I, C4, C4.
fn select(session: &mut Session, bar: usize, element: usize) {
    session.handle(Command::SelectElement {
        entry: TIES,
        bar,
        track: KEYS,
        element,
        pass_number: 1,
    });
}

#[test]
fn a_tie_into_another_chord_is_refused() {
    let mut session: Session = session();
    let before: String = session.document().text().to_string();
    // V7, the last note of bar 1, before vi7.
    select(&mut session, 0, 1);
    session.handle(Command::Mark(MarkKey::Tie));
    let message: &Message = session.message().unwrap();
    assert_eq!(message.kind, MessageKind::Problem, "{}", message.text);
    assert_eq!(message.text, "no tie: V7 and vi7 differ. Use _ for legato.");
    assert_eq!(session.document().text(), before);
}

#[test]
fn a_tie_into_the_same_chord_is_made() {
    let mut session: Session = session();
    // The first I of bar 3, before the second.
    select(&mut session, 2, 3);
    session.handle(Command::Mark(MarkKey::Tie));
    let message: &Message = session.message().unwrap();
    assert_eq!(message.kind, MessageKind::Done, "{}", message.text);
    assert!(session.document().text().contains("| I:h~ I:h |"));
}

#[test]
fn a_tied_note_moved_to_another_pitch_loses_its_tie_and_says_so() {
    let mut session: Session = session();
    // The second C4 of bar 4, a step up to D4.
    select(&mut session, 3, 6);
    session.handle(Command::Move(Step::Diatonic(1)));
    let message: &Message = session.message().unwrap();
    assert_eq!(message.kind, MessageKind::Done, "{}", message.text);
    assert!(
        message
            .text
            .ends_with(" Tie in bar 4 taken off: C4 and D4 differ."),
        "{}",
        message.text
    );
    let text: &str = session.document().text();
    assert!(text.contains("| C4:h D4:h |"), "{text}");
}
