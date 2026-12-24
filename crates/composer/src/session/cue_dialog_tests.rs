//! The Cue Apply Dialog (`Cue_Spec.md`, section 7): * or Enter on a cue
//! line's element in F3, and * on a note; the definitions changed from its
//! left panel.

use super::*;
use crate::library::Libraries;

const SONG: &str = include_str!("../../../../songs_canonical/cue_dialog/cue_dialog.song");

/// The "Verse" entry, the first.
const VERSE: usize = 0;
const KEYS: usize = 0;
const SQ1: usize = 1;
/// The definitions' places: start, program, LPF, LVL.
const PROGRAM: usize = 1;
const LPF: usize = 2;
const LVL: usize = 3;

fn session_on(track: usize, bar: usize, element: usize) -> Session {
    let document: SongDocument = SongDocument::new("cue_dialog.song", SONG.to_string()).unwrap();
    // The tests use no library.
    let libraries: Libraries = Libraries::read("p.library", "", "r.library", "").unwrap();
    let mut session: Session = Session::new(document, libraries);
    session.handle(Command::SetMode(Mode::SectionEditor));
    session.handle(Command::SelectElement {
        entry: VERSE,
        bar,
        track,
        element,
        pass_number: 1,
    });
    session
}

/// F3 on SQ-1's note `element` in bar `bar`, then ↓ to its cue line, at the
/// element sounding there.
fn session_on_cue_line(bar: usize, element: usize) -> Session {
    let mut session: Session = session_on(SQ1, bar, element);
    session.handle(Command::Down);
    assert_eq!(session.selection.line, SelectedLine::Cue(0));
    session
}

fn text(session: &Session) -> &str {
    session.document().text()
}

fn cue_line(session: &Session, track: &str) -> String {
    let head: String = format!("line \"{track}\"  cue_line");
    text(session)
        .lines()
        .find(|line| line.trim_start().starts_with(&head))
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn message(session: &Session) -> String {
    session
        .message()
        .map_or_else(String::new, |said: &Message| said.text.clone())
}

fn dialog(session: &Session) -> &CueDialog {
    session
        .cue_dialog()
        .unwrap_or_else(|| panic!("no dialog: {}", message(session)))
}

/// The definition at `place` chosen on the left (marked >): a click puts
/// the cursor on it, a second click chooses it.
fn choose(session: &mut Session, place: usize) {
    session.handle(Command::CueClick(CueTarget::List(place)));
    if dialog(session).chosen != Some(place) {
        session.handle(Command::CueClick(CueTarget::List(place)));
    }
    assert_eq!(dialog(session).chosen, Some(place));
}

fn backspace(session: &mut Session, count: usize) {
    for _ in 0..count {
        session.handle(Command::EntryKey(EntryKey::Backspace));
    }
}

#[test]
fn enter_on_a_cue_opens_the_dialog_with_that_cue() {
    let mut session: Session = session_on_cue_line(0, 0);
    session.handle(Command::Commit);
    let dialog: &CueDialog = dialog(&session);
    assert_eq!(dialog.applied_heading(), "Cue applied on \"SQ-1\"");
    assert_eq!(dialog.placement.line_words(), "cue line 1, bar 1");
    assert_eq!(dialog.placement.beat_words(), "beat 1, a half note");
    assert_eq!(dialog.chosen, Some(LPF));
    assert_eq!(dialog.value.text(), "30");
    assert_eq!(dialog.delay.text(), "0");
    assert_eq!(dialog.element_text().unwrap(), "\"LPF\" 30:h");
    assert_eq!(dialog.focus, CueFocus::Field(CueField::Value));
    // Esc closes it, writing nothing.
    session.handle(Command::Cancel);
    assert!(session.cue_dialog().is_none());
    assert_eq!(text(&session), SONG);
}

#[test]
fn on_a_rest_it_starts_with_the_cue_r_would_place() {
    // Bar 2 rests; the nearest cue before it is start.
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::ApplyCue);
    let dialog: &CueDialog = dialog(&session);
    assert_eq!(dialog.chosen, Some(0));
    assert_eq!(dialog.element_text().unwrap(), "\"start\":w");
    // start takes no value: the cursor is on Apply.
    assert_eq!(dialog.focus, CueFocus::Field(CueField::Apply));
    session.handle(Command::Commit);
    assert!(session.cue_dialog().is_none(), "{}", message(&session));
    assert!(
        cue_line(&session, "SQ-1").contains("| \"start\":w |"),
        "{}",
        cue_line(&session, "SQ-1")
    );
}

#[test]
fn a_cue_chosen_on_the_left_takes_its_defaults_and_a_changed_value_is_written() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    // Tab: the left panel, ▸ on the chosen cue.
    session.handle(Command::SwitchPane);
    assert_eq!(dialog(&session).focus, CueFocus::List);
    assert_eq!(dialog(&session).list, 0);
    for _ in 0..3 {
        session.handle(Command::Down);
    }
    session.handle(Command::Commit);
    let dialog_now: &CueDialog = dialog(&session);
    assert_eq!(dialog_now.chosen, Some(LVL));
    assert_eq!(dialog_now.value.text(), "100");
    assert_eq!(dialog_now.delay.text(), "20");
    // The definition's own value and delay are not written.
    assert_eq!(dialog_now.element_text().unwrap(), "\"LVL\":w");
    assert_eq!(dialog_now.focus, CueFocus::Field(CueField::Value));
    backspace(&mut session, 3);
    session.type_text("64");
    assert_eq!(dialog(&session).element_text().unwrap(), "\"LVL\" 64:w");
    // Enter on a field applies.
    session.handle(Command::Commit);
    assert!(session.cue_dialog().is_none(), "{}", message(&session));
    assert!(
        cue_line(&session, "SQ-1").contains("| \"LVL\" 64:w |"),
        "{}",
        cue_line(&session, "SQ-1")
    );
}

#[test]
fn a_changed_delay_writes_delay_cue_on_the_use() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    session.handle(Command::CueClick(CueTarget::List(LVL)));
    session.handle(Command::CueClick(CueTarget::List(LVL)));
    assert_eq!(dialog(&session).chosen, Some(LVL));
    session.handle(Command::CueClick(CueTarget::Field(CueField::Delay)));
    backspace(&mut session, 2);
    session.type_text("35");
    assert_eq!(
        dialog(&session).element_text().unwrap(),
        "\"LVL\"(delay_cue:35ms):w"
    );
}

#[test]
fn a_missing_value_is_refused_and_the_dialog_stays() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    session.handle(Command::CueClick(CueTarget::List(LPF)));
    session.handle(Command::CueClick(CueTarget::List(LPF)));
    assert_eq!(dialog(&session).value.text(), "");
    session.handle(Command::CueClick(CueTarget::Field(CueField::Apply)));
    let problem: String = dialog(&session).problem.clone().unwrap_or_default();
    assert!(
        problem.contains("no value, so the use gives it"),
        "{problem}"
    );
    assert_eq!(text(&session), SONG);
}

#[test]
fn a_program_number_and_the_first_repeat_only_are_written_in_a_repeated_bar() {
    // Bar 3 is inside |% %|.
    let mut session: Session = session_on_cue_line(2, 4);
    session.handle(Command::Commit);
    assert!(dialog(&session).placement.inside_repeat);
    session.handle(Command::CueClick(CueTarget::List(PROGRAM)));
    session.handle(Command::CueClick(CueTarget::List(PROGRAM)));
    assert_eq!(dialog(&session).value_label(), Some("Program number"));
    session.type_text("7");
    session.handle(Command::CueClick(CueTarget::Passes(true)));
    assert_eq!(
        dialog(&session).element_text().unwrap(),
        "\"program\"(\"1st repeat only\") 7:w"
    );
    session.handle(Command::CueClick(CueTarget::Field(CueField::Apply)));
    assert!(session.cue_dialog().is_none(), "{}", message(&session));
    assert!(
        cue_line(&session, "SQ-1").contains("|% \"program\"(\"1st repeat only\") 7:w %|"),
        "{}",
        cue_line(&session, "SQ-1")
    );
}

#[test]
fn a_fixed_name_cannot_be_deleted() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    session.handle(Command::SwitchPane);
    // "start", under ▸.
    session.handle(Command::EntryKey(EntryKey::Delete));
    session.handle(Command::EntryKey(EntryKey::Delete));
    assert_eq!(
        dialog(&session).note.as_deref(),
        Some("\"start\" is a fixed name and cannot be deleted.")
    );
    assert_eq!(text(&session), SONG);
}

#[test]
fn deleting_a_placed_definition_asks_and_then_removes_every_use() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    choose(&mut session, LPF);
    session.handle(Command::CueClick(CueTarget::ListButton(ListButton::Delete)));
    let note: String = dialog(&session).note.clone().unwrap_or_default();
    assert!(
        note.contains("\"LPF\" is placed once: Verse bar 1. Delete again removes the cue"),
        "{note}"
    );
    session.handle(Command::Commit);
    assert!(
        !text(&session).contains("cue \"LPF\""),
        "{}",
        text(&session)
    );
    assert!(
        cue_line(&session, "SQ-1").contains("| r:h \"start\":h |"),
        "{}",
        cue_line(&session, "SQ-1")
    );
}

#[test]
fn esc_after_the_first_delete_keeps_the_definition() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    session.handle(Command::CueClick(CueTarget::List(LPF)));
    session.handle(Command::EntryKey(EntryKey::Delete));
    session.handle(Command::Cancel);
    assert!(session.cue_dialog().is_some());
    // A Delete after Esc asks again.
    session.handle(Command::EntryKey(EntryKey::Delete));
    assert!(text(&session).contains("cue \"LPF\""));
}

fn editing(session: &Session) -> &DefinitionEdit {
    dialog(session)
        .editing
        .as_ref()
        .unwrap_or_else(|| panic!("no definition open: {:?}", dialog(session).problem))
}

#[test]
fn new_shows_a_cc_cues_fields_and_update_writes_it() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    session.handle(Command::CueClick(CueTarget::ListButton(ListButton::New)));
    assert_eq!(dialog(&session).focus, CueFocus::Definition);
    let edit: &DefinitionEdit = editing(&session);
    assert_eq!(edit.title(), "New cue");
    assert_eq!(
        edit.rows(),
        vec![
            DefinitionRow::Name,
            DefinitionRow::Number,
            DefinitionRow::Value,
            DefinitionRow::Delay,
            DefinitionRow::Symbol,
            DefinitionRow::Hint,
            DefinitionRow::Notes,
            DefinitionRow::Update,
            DefinitionRow::Cancel
        ]
    );
    // The default delay starts at 0 ms.
    assert_eq!(edit.delay.text(), "0");
    session.type_text("Res");
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Number,
    )));
    session.type_text("71");
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Delay,
    )));
    backspace(&mut session, 1);
    session.type_text("20");
    // Symbol opens the grid; a click on a symbol picks it.
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Symbol,
    )));
    assert_eq!(editing(&session).grid, Some(0));
    let place: usize = DefinitionEdit::symbol_names()
        .iter()
        .position(|name| *name == "fad-filter-rez-lowpass")
        .unwrap();
    session.handle(Command::CueClick(CueTarget::Symbol(place)));
    assert_eq!(editing(&session).grid, None);
    assert_eq!(editing(&session).symbol.text(), "fad-filter-rez-lowpass");
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Update,
    )));
    let dialog_now: &CueDialog = dialog(&session);
    assert!(dialog_now.editing.is_none(), "{:?}", dialog_now.problem);
    assert!(
        text(&session)
            .contains("  cue \"Res\"  cc 71  delay_cue 20 ms  symbol \"fad-filter-rez-lowpass\"\n"),
        "{}",
        text(&session)
    );
    assert_eq!(dialog_now.list, 4);
}

#[test]
fn a_new_definition_needs_its_symbol() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    session.handle(Command::CueClick(CueTarget::ListButton(ListButton::New)));
    session.type_text("Res");
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Number,
    )));
    session.type_text("71");
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Update,
    )));
    let dialog_now: &CueDialog = dialog(&session);
    assert!(dialog_now.editing.is_some());
    let problem: String = dialog_now.problem.clone().unwrap_or_default();
    assert!(problem.contains("Choose the cue's symbol"), "{problem}");
    assert_eq!(text(&session), SONG);
}

#[test]
fn the_symbol_grid_takes_the_arrows_enter_and_esc() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    choose(&mut session, LPF);
    session.handle(Command::CueClick(CueTarget::ListButton(ListButton::Edit)));
    // ↓ to Symbol, Enter opens the grid on LPF's own symbol.
    for _ in 0..4 {
        session.handle(Command::Down);
    }
    assert_eq!(editing(&session).row, DefinitionRow::Symbol);
    session.handle(Command::Commit);
    let names: Vec<&str> = DefinitionEdit::symbol_names();
    let own: usize = names
        .iter()
        .position(|name| *name == "fad-filter-lowpass")
        .unwrap();
    assert_eq!(editing(&session).grid, Some(own));
    // → one symbol, ↓ one row of the grid.
    session.handle(Command::Right);
    session.handle(Command::Down);
    assert_eq!(editing(&session).grid, Some(own + 1 + SYMBOL_GRID_COLUMNS));
    // Esc closes the grid and keeps the symbol.
    session.handle(Command::Cancel);
    assert_eq!(editing(&session).grid, None);
    assert_eq!(editing(&session).symbol.text(), "fad-filter-lowpass");
    // Enter in the grid picks the symbol under the cursor.
    session.handle(Command::Commit);
    session.handle(Command::Left);
    session.handle(Command::Commit);
    assert_eq!(editing(&session).symbol.text(), names[own - 1]);
    // Esc on the dialog drops the change.
    session.handle(Command::Cancel);
    assert!(dialog(&session).editing.is_none());
    assert_eq!(text(&session), SONG);
}

#[test]
fn a_renamed_definition_is_renamed_where_it_is_placed() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    choose(&mut session, LPF);
    session.handle(Command::CueClick(CueTarget::ListButton(ListButton::Edit)));
    assert_eq!(editing(&session).title(), "Cue \"LPF\"");
    session.handle(Command::EntryKey(EntryKey::End));
    session.type_text(" 2");
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Update,
    )));
    assert!(
        dialog(&session).editing.is_none(),
        "{:?}",
        dialog(&session).problem
    );
    assert!(
        text(&session).contains("  cue \"LPF 2\"  cc 74  symbol \"fad-filter-lowpass\"\n"),
        "{}",
        text(&session)
    );
    assert!(
        cue_line(&session, "SQ-1").contains("\"LPF 2\" 30:h"),
        "{}",
        cue_line(&session, "SQ-1")
    );
}

#[test]
fn a_fixed_name_shows_only_its_own_fields_and_no_name() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    // Tab: ▸ on start, the chosen cue. Down past the last definition
    // reaches New; Up returns to the list, ▸ where it was.
    session.handle(Command::SwitchPane);
    for _ in 0..4 {
        session.handle(Command::Down);
    }
    assert_eq!(
        dialog(&session).focus,
        CueFocus::ListButton(ListButton::New)
    );
    session.handle(Command::Up);
    assert_eq!(dialog(&session).list, LVL);
    for _ in 0..3 {
        session.handle(Command::Up);
    }
    // Edit opens the definition under the cursor, start: its symbol and
    // default delay only, so a fixed name cannot be renamed.
    session.handle(Command::CueClick(CueTarget::ListButton(ListButton::Edit)));
    let edit: &DefinitionEdit = editing(&session);
    assert_eq!(edit.title(), "Cue \"start\"");
    assert_eq!(
        edit.rows(),
        vec![
            DefinitionRow::Symbol,
            DefinitionRow::Delay,
            DefinitionRow::Hint,
            DefinitionRow::Notes,
            DefinitionRow::Update,
            DefinitionRow::Cancel
        ]
    );
    assert_eq!(edit.row, DefinitionRow::Symbol);
    session.handle(Command::Cancel);
    // program: its symbol, default program number and default delay.
    choose(&mut session, PROGRAM);
    session.handle(Command::CueClick(CueTarget::ListButton(ListButton::Edit)));
    let edit: &DefinitionEdit = editing(&session);
    assert_eq!(
        edit.rows(),
        vec![
            DefinitionRow::Symbol,
            DefinitionRow::Number,
            DefinitionRow::Delay,
            DefinitionRow::Hint,
            DefinitionRow::Notes,
            DefinitionRow::Update,
            DefinitionRow::Cancel
        ]
    );
    assert_eq!(edit.label(DefinitionRow::Number), "Default program number");
}

#[test]
fn a_hint_is_cut_at_20_characters_and_notes_are_kept_in_their_block() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    choose(&mut session, LPF);
    session.handle(Command::CueClick(CueTarget::ListButton(ListButton::Edit)));
    // A long paste into Hint: cut at 20, with no mark.
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Hint,
    )));
    session.type_text("Low pass filter cutoff, 0 dark to 127 bright");
    assert_eq!(editing(&session).hint.text(), "Low pass filter cuto");
    // + opens the Notes window; a paste of several lines, then Done.
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Notes,
    )));
    assert!(editing(&session).notes_window.is_some());
    session.type_text("Cutoff of the low pass filter.\n\n0 – 63    darker\n64 – 127  brighter");
    session.handle(Command::CueClick(CueTarget::Notes(NotesFocus::Done)));
    assert!(editing(&session).notes_window.is_none());
    assert_eq!(editing(&session).notes_line_count(), 4);
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Update,
    )));
    assert!(
        dialog(&session).editing.is_none(),
        "{:?}",
        dialog(&session).problem
    );
    assert!(
        text(&session).contains(
            "  cue \"LPF\"  cc 74  symbol \"fad-filter-lowpass\"  hint \"Low pass filter cuto\"\n"
        ),
        "{}",
        text(&session)
    );
    assert!(
        text(&session).contains(
            "\ncue_notes \"LPF\"\n  Cutoff of the low pass filter.\n\n  0 – 63    darker\n  64 – \
             127  brighter\ncue_notes_close\n"
        ),
        "{}",
        text(&session)
    );
    // The song holds them, and the cue on its line shows its hint.
    let definition = session
        .document()
        .song()
        .cue_definitions()
        .iter()
        .find(|definition| definition.name() == "LPF")
        .unwrap();
    assert_eq!(
        definition.notes(),
        Some("Cutoff of the low pass filter.\n\n0 – 63    darker\n64 – 127  brighter")
    );
    session.handle(Command::Cancel);
    session.handle(Command::SelectCueElement {
        entry: VERSE,
        bar: 0,
        track: SQ1,
        place: 0,
        element: 0,
    });
    assert_eq!(message(&session), "\"LPF\" 30: Low pass filter cuto");
}

#[test]
fn esc_in_the_notes_window_drops_the_change() {
    let mut session: Session = session_on_cue_line(1, 1);
    session.handle(Command::Commit);
    choose(&mut session, LPF);
    session.handle(Command::CueClick(CueTarget::ListButton(ListButton::Edit)));
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Notes,
    )));
    session.type_text("first line");
    // Enter starts a new line in the text; Esc drops it all.
    session.handle(Command::Commit);
    session.type_text("second");
    assert_eq!(
        editing(&session)
            .notes_window
            .as_ref()
            .map(|window| window.text.text()),
        Some(String::from("first line\nsecond"))
    );
    session.handle(Command::Cancel);
    assert!(editing(&session).notes_window.is_none());
    assert_eq!(editing(&session).notes, "");
    // Tab goes round the text, Done and Cancel.
    session.handle(Command::CueClick(CueTarget::Definition(
        DefinitionRow::Notes,
    )));
    session.handle(Command::SwitchPane);
    assert_eq!(
        editing(&session).notes_window.as_ref().map(|w| w.focus),
        Some(NotesFocus::Done)
    );
}

#[test]
fn star_on_a_note_selects_the_cue_line_there_and_splits_its_rest() {
    // SQ-1's second quarter note in bar 2, on beat 2.
    let mut session: Session = session_on(SQ1, 1, 2);
    session.handle(Command::ApplyCue);
    assert_eq!(session.selection.line, SelectedLine::Cue(0));
    assert!(
        cue_line(&session, "SQ-1").contains("| r:q r:q r:h |"),
        "{}\n{}",
        message(&session),
        cue_line(&session, "SQ-1")
    );
    // The quarter rest on beat 2 is selected: * again opens the dialog on it.
    assert_eq!(session.selection.element, 3);
    session.handle(Command::ApplyCue);
    assert_eq!(
        dialog(&session).placement.beat_words(),
        "beat 2, a quarter note"
    );
}

#[test]
fn star_on_a_note_of_a_track_with_no_cue_line_makes_the_line_on_apply() {
    // Keys's second quarter note in the last bar, on beat 2: bar 5 as
    // played, and element 5, since bar 3 plays twice.
    let mut session: Session = session_on(KEYS, 4, 5);
    session.handle(Command::ApplyCue);
    let dialog_now: &CueDialog = dialog(&session);
    assert!(dialog_now.placement.new_line);
    assert_eq!(dialog_now.placement.line_words(), "cue line 1 (new), bar 5");
    assert_eq!(dialog_now.element_text().unwrap(), "\"start\":q");
    // Nothing is written before Apply.
    assert_eq!(text(&session), SONG);
    session.handle(Command::Commit);
    assert!(session.cue_dialog().is_none(), "{}", message(&session));
    let line: String = cue_line(&session, "Keys");
    assert!(line.contains("| r:q \"start\":q r:h |"), "{line}");
    // One edit: U takes the line away.
    session.handle(Command::Undo);
    assert_eq!(text(&session), SONG);
}
