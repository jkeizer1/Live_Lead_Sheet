//! Tests of E over several selected notes, triplets written, copied and
//! pasted, a cue line's bars copied, cut and pasted, and the library on a
//! MIDI note track (EFS-5.15, EFS-5.4), on
//! `songs_canonical/composer/triplet_edits.song`.

use super::*;
use crate::library::Libraries;
use crate::note_edits::NoteRange;
use crate::text_field::TextField;

const SONG: &str = include_str!("../../../../songs_canonical/composer/triplet_edits.song");
const PROGRESSIONS: &str =
    include_str!("../../../../songs_canonical/composer/composer_progressions.library");
const RHYTHMS: &str = include_str!("../../../../songs_canonical/composer/composer_rhythms.library");

const NOTES: usize = 0;
const RESTS: usize = 1;
const SPREAD: usize = 2;
const KEYS: usize = 0;
const SAMPLER: usize = 1;
const PADS: usize = 2;

fn session() -> Session {
    let document: SongDocument = SongDocument::new("triplet_edits.song", SONG.to_string()).unwrap();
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

fn expect_problem(session: &Session, wanted: &str) {
    let message: &Message = session.message().unwrap();
    assert_eq!(message.kind, MessageKind::Problem, "{}", message.text);
    assert!(message.text.contains(wanted), "{}", message.text);
}

fn expect_text(session: &Session, wanted: &str) {
    let text: &str = session.document().text();
    assert!(text.contains(wanted), "wanted {wanted:?} in:\n{text}");
}

/// E on the selection, the field emptied and `typed` typed, then Enter.
fn type_over_selection(session: &mut Session, typed: &str) {
    session.handle(Command::EditAsText);
    assert!(session.text_entry().is_some());
    session.handle(Command::EntryKey(EntryKey::End));
    for _ in 0..40 {
        session.handle(Command::EntryKey(EntryKey::Backspace));
    }
    assert!(session.type_into_entry(typed));
    session.handle(Command::Commit);
}

#[test]
fn e_replaces_every_selected_note_with_what_is_typed() {
    let mut session: Session = session();
    // Beats 1 and 2: two quarter notes become three triplet quarters.
    select(&mut session, NOTES, 0, SAMPLER, 0);
    session.handle(Command::ExtendRight);
    type_over_selection(&mut session, "B4:trp(q q q)");
    expect_done(&session);
    assert!(session.held().is_none());
    expect_text(&session, "| trp(B4:q B4:q B4:q) B4:q B4:q |");
    assert_eq!(session.note_range(), NoteRange { first: 0, last: 2 });
    // Beats 3 and 4 the same: the bar is full, never over full.
    select(&mut session, NOTES, 0, SAMPLER, 3);
    session.handle(Command::ExtendRight);
    type_over_selection(&mut session, "B4:trp(q q q)");
    expect_done(&session);
    assert!(session.held().is_none());
    expect_text(
        &session,
        "line \"Sampler\"  | trp(B4:q B4:q B4:q) trp(B4:q B4:q B4:q) | trp(B4:q B4:q B4:q) \
         trp(B4:q B4:q B4:q) |",
    );
}

/// `(` then trp, the chooser's first function, on the selection.
fn make_triplet(session: &mut Session) {
    session.handle(Command::WrapFunction);
    assert!(session.text_entry().is_some());
    session.handle(Command::Commit);
}

#[test]
fn trp_on_two_quarter_notes_twice_fills_the_bar_with_two_triplets() {
    let mut session: Session = session();
    select(&mut session, NOTES, 0, SAMPLER, 0);
    session.handle(Command::ExtendRight);
    make_triplet(&mut session);
    expect_done(&session);
    expect_text(&session, "| trp(B4:q B4:q B4:q) B4:q B4:q |");
    select(&mut session, NOTES, 0, SAMPLER, 3);
    session.handle(Command::ExtendRight);
    make_triplet(&mut session);
    expect_done(&session);
    assert!(session.held().is_none());
    assert_eq!(
        section_line(&session, "Notes", "Sampler"),
        "line \"Sampler\"  | trp(B4:q B4:q B4:q) trp(B4:q B4:q B4:q) | trp(B4:q B4:q B4:q) \
         trp(B4:q B4:q B4:q) |"
    );
    // One quarter note: three triplet eighths.
    select(&mut session, RESTS, 0, SAMPLER, 0);
    session.handle(Command::Length(crate::note_edits::LengthKey::Value(
        crate::note_edits::BaseValue::Quarter,
    )));
    session.handle(Command::ToggleRest);
    make_triplet(&mut session);
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Rests", "Sampler"),
        "line \"Sampler\"  | trp(G4:e G4:e G4:e) r:q r:h |"
    );
}

#[test]
fn trp_on_a_bar_held_over_full_can_make_it_fit() {
    let mut session: Session = session();
    // A copy before the last quarter note: the bar is a quarter note over.
    select(&mut session, NOTES, 0, SAMPLER, 3);
    session.handle(Command::InsertNote { before: true });
    assert!(session.held().is_some());
    // The last two quarter notes, a half note's time, become a triplet; the
    // bar is still a quarter note over until a note goes.
    select(&mut session, NOTES, 0, SAMPLER, 3);
    session.handle(Command::ExtendRight);
    make_triplet(&mut session);
    assert!(session.held().is_some());
    assert_eq!(
        session.held().map(|held| held.work.bars[0].len()),
        Some(6),
        "{:?}",
        session.message()
    );
    select(&mut session, NOTES, 0, SAMPLER, 0);
    session.handle(Command::DeleteNotes { backspace: false });
    expect_done(&session);
    assert!(session.held().is_none());
    assert_eq!(
        section_line(&session, "Notes", "Sampler"),
        "line \"Sampler\"  | B4:q B4:q trp(B4:q B4:q B4:q) | trp(B4:q B4:q B4:q) \
         trp(B4:q B4:q B4:q) |"
    );
}

/// `(`, the chooser moved to the choice named `word`, then Enter.
fn choose(session: &mut Session, word: &str) {
    session.handle(Command::WrapFunction);
    loop {
        let Some(TextEntry::FunctionChooser { choices, choice }) = session.text_entry() else {
            panic!("the chooser is not open");
        };
        if choices[*choice].word() == word {
            break;
        }
        assert!(
            choices.iter().any(|offered| offered.word() == word),
            "{word} is not offered"
        );
        session.handle(Command::Right);
    }
    session.handle(Command::Commit);
}

fn chooser_offers_remove(session: &mut Session) -> bool {
    session.handle(Command::WrapFunction);
    let Some(TextEntry::FunctionChooser { choices, .. }) = session.text_entry() else {
        panic!("the chooser is not open");
    };
    let offered: bool = choices.contains(&crate::function_text::FunctionChoice::Remove);
    session.handle(Command::Cancel);
    offered
}

#[test]
fn remove_is_offered_only_where_a_function_is() {
    let mut session: Session = session();
    select(&mut session, NOTES, 0, SAMPLER, 0);
    assert!(!chooser_offers_remove(&mut session));
    select(&mut session, NOTES, 1, SAMPLER, 5);
    assert!(chooser_offers_remove(&mut session));
}

#[test]
fn a_removed_triplet_becomes_the_two_notes_it_stands_for() {
    let mut session: Session = session();
    select(&mut session, NOTES, 1, SAMPLER, 5);
    choose(&mut session, "remove");
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Notes", "Sampler"),
        "line \"Sampler\"  | B4:q B4:q B4:q B4:q | B4:q B4:q trp(B4:q B4:q B4:q) |"
    );
}

#[test]
fn a_function_replaces_the_one_selected_and_a_removed_fit_leaves_one_note() {
    let mut session: Session = session();
    // fitQ on the first triplet: its notes go inside, in a quarter note's
    // time; the quarter note freed rests at the bar's end.
    select(&mut session, NOTES, 1, SAMPLER, 4);
    choose(&mut session, "fitQ");
    // fitQ asks what goes inside its parentheses, starting from the
    // triplet's notes as written; Enter keeps them.
    let field: &TextField = session.text_entry().and_then(TextEntry::field).unwrap();
    assert_eq!(field.text(), "B4:q B4:q B4:q");
    session.handle(Command::Commit);
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Notes", "Sampler"),
        "line \"Sampler\"  | B4:q B4:q B4:q B4:q | fitQ(B4:q B4:q B4:q) trp(B4:q B4:q B4:q) \
         r:q |"
    );
    // Removed: one note of its first pitch for its quarter note's time.
    select(&mut session, NOTES, 1, SAMPLER, 4);
    choose(&mut session, "remove");
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Notes", "Sampler"),
        "line \"Sampler\"  | B4:q B4:q B4:q B4:q | B4:q trp(B4:q B4:q B4:q) r:q |"
    );
}

#[test]
fn a_fit_takes_the_notes_typed_inside_its_parentheses() {
    let mut session: Session = session();
    // Three quarter notes, fitH, with three eighth notes typed inside: a
    // half note's time; the quarter note freed rests at the bar's end.
    select(&mut session, NOTES, 0, SAMPLER, 0);
    session.handle(Command::ExtendRight);
    session.handle(Command::ExtendRight);
    choose(&mut session, "fitH");
    session.handle(Command::EntryKey(EntryKey::End));
    for _ in 0..40 {
        session.handle(Command::EntryKey(EntryKey::Backspace));
    }
    assert!(session.type_into_entry("B4:e D5:e G5:e"));
    session.handle(Command::Commit);
    expect_done(&session);
    assert!(session.text_entry().is_none());
    expect_text(
        &session,
        "line \"Sampler\"  | fitH(B4:e D5:e G5:e) B4:q r:q |",
    );
}

#[test]
fn a_bar_with_a_fit_is_copied_and_pasted() {
    let mut session: Session = session();
    // Bar 2's first triplet made fitQ with five eighth notes inside.
    select(&mut session, NOTES, 1, SAMPLER, 4);
    choose(&mut session, "fitQ");
    session.handle(Command::EntryKey(EntryKey::End));
    for _ in 0..40 {
        session.handle(Command::EntryKey(EntryKey::Backspace));
    }
    assert!(session.type_into_entry("B4:e B4:e B4:e B4:e B4:e"));
    session.handle(Command::Commit);
    expect_done(&session);
    let bar_two: &str = "fitQ(B4:e B4:e B4:e B4:e B4:e) trp(B4:q B4:q B4:q) r:q";
    expect_text(&session, bar_two);
    // The whole bar, copied as written.
    select(&mut session, NOTES, 1, SAMPLER, 4);
    for _ in 0..8 {
        session.handle(Command::ExtendRight);
    }
    session.handle(Command::CopyNotes);
    expect_done(&session);
    assert_eq!(session.take_clipboard_text().as_deref(), Some(bar_two));
    // Pasted over bar 1.
    select(&mut session, NOTES, 0, SAMPLER, 0);
    session.handle(Command::PasteNotes);
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Notes", "Sampler"),
        format!("line \"Sampler\"  | {bar_two} | {bar_two} |")
    );
    // One note of the fit copies the whole fit; pasted after a note, it
    // takes its quarter note's time from the rests at the end of the bar.
    select(&mut session, NOTES, 0, SAMPLER, 2);
    session.handle(Command::CopyNotes);
    expect_done(&session);
    assert_eq!(
        session.take_clipboard_text().as_deref(),
        Some("fitQ(B4:e B4:e B4:e B4:e B4:e)")
    );
    select(&mut session, RESTS, 0, SAMPLER, 0);
    session.handle(Command::Length(crate::note_edits::LengthKey::Value(
        crate::note_edits::BaseValue::Quarter,
    )));
    session.handle(Command::PasteNotes);
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Rests", "Sampler"),
        "line \"Sampler\"  | r:q fitQ(B4:e B4:e B4:e B4:e B4:e) r:h |"
    );
}

#[test]
fn a_key_change_leaves_a_midi_note_line_as_it_is() {
    let mut session: Session = session();
    select(&mut session, NOTES, 0, SAMPLER, 0);
    let before: String = section_line(&session, "Notes", "Sampler");
    let pitches = |session: &Session| -> Vec<String> {
        session.timeline().entries[NOTES].bars[0].tracks[SAMPLER]
            .elements
            .iter()
            .flat_map(|element| element.pitches.iter().map(ToString::to_string))
            .collect()
    };
    let shown_before: Vec<String> = pitches(&session);
    session.handle(Command::KeyBySemitones(2));
    expect_done(&session);
    assert_eq!(section_line(&session, "Notes", "Sampler"), before);
    assert_eq!(pitches(&session), shown_before);
}

#[test]
fn a_removed_euclid_writes_out_its_hits() {
    let mut session: Session = session();
    select(&mut session, SPREAD, 0, SAMPLER, 0);
    choose(&mut session, "remove");
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Spread", "Sampler"),
        "line \"Sampler\"  | B4:q. B4:q. B4:q |"
    );
}

#[test]
fn e_opens_with_the_text_of_every_selected_note() {
    let mut session: Session = session();
    select(&mut session, NOTES, 0, SAMPLER, 1);
    session.handle(Command::ExtendRight);
    session.handle(Command::EditAsText);
    let field: &TextField = session.text_entry().and_then(TextEntry::field).unwrap();
    assert_eq!(field.text(), "B4:q B4:q");
}

#[test]
fn e_longer_than_the_selection_holds_the_bar_and_x_writes_the_triplet() {
    let mut session: Session = session();
    // One quarter note replaced by a triplet a half note long: a quarter
    // note over.
    select(&mut session, NOTES, 0, SAMPLER, 0);
    type_over_selection(&mut session, "B4:trp(q q q)");
    assert_eq!(session.document().text(), SONG);
    assert_eq!(
        session.held_description().as_deref(),
        Some("Bar 1 is over by a quarter note")
    );
    // X cuts the last quarter note; the triplet is written as one function
    // beside the notes kept.
    session.handle(Command::HeldCut);
    expect_done(&session);
    assert!(session.held().is_none());
    expect_text(
        &session,
        "line \"Sampler\"  | trp(B4:q B4:q B4:q) B4:q B4:q |",
    );
}

#[test]
fn a_bar_of_triplets_is_copied_and_pasted() {
    let mut session: Session = session();
    select(&mut session, NOTES, 1, SAMPLER, 4);
    for _ in 0..5 {
        session.handle(Command::ExtendRight);
    }
    session.handle(Command::CopyNotes);
    expect_done(&session);
    assert_eq!(
        session.take_clipboard_text().as_deref(),
        Some("trp(B4:q B4:q B4:q) trp(B4:q B4:q B4:q)")
    );
    // Pasted over bar 1, which it replaces.
    select(&mut session, NOTES, 0, SAMPLER, 0);
    session.handle(Command::PasteNotes);
    expect_done(&session);
    expect_text(
        &session,
        "line \"Sampler\"  | trp(B4:q B4:q B4:q) trp(B4:q B4:q B4:q) | trp(B4:q B4:q B4:q) \
         trp(B4:q B4:q B4:q) |",
    );
}

#[test]
fn a_note_of_a_triplet_copies_the_whole_triplet() {
    let mut session: Session = session();
    select(&mut session, NOTES, 1, SAMPLER, 5);
    session.handle(Command::CopyNotes);
    expect_done(&session);
    assert_eq!(session.note_range(), NoteRange { first: 4, last: 6 });
    assert_eq!(
        session.take_clipboard_text().as_deref(),
        Some("trp(B4:q B4:q B4:q)")
    );
}

#[test]
fn a_cue_lines_bars_are_copied_pasted_and_cut() {
    let mut session: Session = session();
    select(&mut session, NOTES, 0, KEYS, 0);
    // Down from the lead's notes: its cue line, the bar's first cue.
    session.handle(Command::Down);
    assert!(session.selected_cue_line().is_some());
    // One cue copied, as a note is.
    session.handle(Command::CopyNotes);
    expect_done(&session);
    assert_eq!(
        session.take_clipboard_text().as_deref(),
        Some("\"LVL\" 40:q")
    );
    // The whole bar: its three elements.
    session.handle(Command::ExtendRight);
    session.handle(Command::ExtendRight);
    session.handle(Command::CopyNotes);
    expect_done(&session);
    assert_eq!(
        session.take_clipboard_text().as_deref(),
        Some("\"LVL\" 40:q r:q r:h")
    );
    // Pasted on bar 2: copied bars replace it.
    session.handle(Command::StepBar(1));
    assert_eq!(session.selection.first_bar, 1);
    session.handle(Command::PasteNotes);
    expect_done(&session);
    expect_text(
        &session,
        "line \"Keys\"  cue_line  | \"LVL\" 40:q r:q r:h | \"LVL\" 40:q r:q r:h |",
    );
    // Cut the whole bar: copied, and the bar is rests.
    session.handle(Command::ExtendRight);
    session.handle(Command::ExtendRight);
    session.handle(Command::CutNotes);
    expect_done(&session);
    expect_text(
        &session,
        "line \"Keys\"  cue_line  | \"LVL\" 40:q r:q r:h | r:w |",
    );
    assert_eq!(
        session.take_clipboard_text().as_deref(),
        Some("\"LVL\" 40:q r:q r:h")
    );
}

#[test]
fn cues_are_refused_on_a_line_of_notes() {
    let mut session: Session = session();
    select(&mut session, NOTES, 0, KEYS, 0);
    session.handle(Command::Down);
    session.handle(Command::CopyNotes);
    // Cue bars onto a line of notes.
    select(&mut session, NOTES, 0, SAMPLER, 0);
    session.handle(Command::PasteNotes);
    expect_problem(&session, "Paste them on a cue line");
    assert_eq!(session.document().text(), SONG);
}

/// The text line of `track`'s line in section `section`.
fn section_line(session: &Session, section: &str, track: &str) -> String {
    let header: String = format!("line \"{track}\"");
    session
        .document()
        .text()
        .split(&format!("section \"{section}\""))
        .nth(1)
        .and_then(|after: &str| {
            after
                .lines()
                .find(|line: &&str| line.trim_start().starts_with(&header))
        })
        .unwrap()
        .trim()
        .to_string()
}

/// The library pane's first row of the open tab applied to the selection.
fn apply_first_library_row(session: &mut Session) {
    if session.pane == Pane::Library {
        session.handle(Command::SwitchPane);
    }
    session.handle(Command::SwitchPane);
    session.handle(Command::Commit);
}

#[test]
fn a_rhythm_on_a_midi_note_track_works_as_on_a_pitched_track() {
    let mut session: Session = session();
    // A line of notes keeps its note: the whole-note pulse, the first
    // rhythm in 4/4.
    select(&mut session, NOTES, 0, SAMPLER, 0);
    apply_first_library_row(&mut session);
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Notes", "Sampler"),
        "line \"Sampler\"  | B4:w> | trp(B4:q B4:q B4:q) trp(B4:q B4:q B4:q) |"
    );
    // A line of rests takes the lead's chord: the root of G major's I,
    // placed by the treble clef.
    select(&mut session, RESTS, 0, SAMPLER, 0);
    apply_first_library_row(&mut session);
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Rests", "Sampler"),
        "line \"Sampler\"  | G4:w> |"
    );
    // A chord line takes the chord's notes: a MIDI note track writes no
    // chord numerals.
    select(&mut session, RESTS, 0, PADS, 0);
    apply_first_library_row(&mut session);
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Rests", "Pads"),
        "line \"Pads\"     | [G4 B4 D5]:w> |"
    );
}

#[test]
fn r_on_a_midi_note_track_takes_the_leads_chord() {
    let mut session: Session = session();
    select(&mut session, RESTS, 0, SAMPLER, 0);
    session.handle(Command::ToggleRest);
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Rests", "Sampler"),
        "line \"Sampler\"  | G4:w |"
    );
    select(&mut session, RESTS, 0, PADS, 0);
    session.handle(Command::ToggleRest);
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Rests", "Pads"),
        "line \"Pads\"     | [G4 B4 D5]:w |"
    );
}

#[test]
fn a_progression_on_a_midi_note_track_works_as_on_a_pitched_track() {
    let mut session: Session = session();
    session.handle(Command::SetTab(crate::library::LibraryTab::Progressions));
    // ii-V-I's first bar on one bar of G major: ii7, A C E G. The root on a
    // single-note line, the chord's notes on a chord line, never a chord
    // numeral.
    select(&mut session, RESTS, 0, SAMPLER, 0);
    apply_first_library_row(&mut session);
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Rests", "Sampler"),
        "line \"Sampler\"  | A4:w |"
    );
    select(&mut session, RESTS, 0, PADS, 0);
    apply_first_library_row(&mut session);
    expect_done(&session);
    assert_eq!(
        section_line(&session, "Rests", "Pads"),
        "line \"Pads\"     | [A4 C5 E5 G5]:w |"
    );
}

#[test]
fn a_midi_note_track_is_sampled_and_coupled_again() {
    let mut session: Session = session();
    select(&mut session, NOTES, 0, SAMPLER, 0);
    let before: String = session.document().text().to_string();
    session.handle(Command::ConvertLineForm);
    session.handle(Command::ConvertLineForm);
    expect_done(&session);
    expect_text(&session, "line \"Sampler\"  sample_source");
    session.handle(Command::ConvertLineForm);
    session.handle(Command::ConvertLineForm);
    expect_done(&session);
    assert_eq!(session.document().text(), before);
}

#[test]
fn a_progression_on_a_sampled_midi_note_track_goes_to_its_source() {
    let mut session: Session = session();
    select(&mut session, NOTES, 0, SAMPLER, 0);
    session.handle(Command::ConvertLineForm);
    session.handle(Command::ConvertLineForm);
    expect_done(&session);
    session.handle(Command::SetTab(crate::library::LibraryTab::Progressions));
    select(&mut session, NOTES, 0, SAMPLER, 0);
    apply_first_library_row(&mut session);
    expect_done(&session);
    // ii7's root, as a note, in the source's first bar.
    let text: &str = session.document().text();
    let source: &str = text
        .lines()
        .find(|line: &&str| line.contains("sample_source"))
        .unwrap_or_else(|| panic!("no sample source in:\n{text}"));
    assert!(source.contains("| A4 |"), "{source}");
}
