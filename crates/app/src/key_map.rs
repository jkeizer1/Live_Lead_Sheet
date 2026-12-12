//! Which key does what. The keys are read by their place on the keyboard
//! (winit's physical key codes), so Ctrl+Z is the same key whatever the
//! letter the layout puts there. Arrows move the selection; Shift, Ctrl and
//! Alt on the up and down arrows move music by a semitone, a scale step and
//! an octave, the same everywhere, so the composer's hands learn one set of
//! interval keys. Ctrl+Shift on them moves notes through the tones of the
//! lead's chord.

use composer::arrange_editor::ArrangeKey;
use composer::note_edits::{BaseValue, LengthKey, MarkKey};
use composer::session::{Command, EntryKey, Mode, Operator, Pane, Session, TextEntry, Zoom};
use composer::session_music::Step;
use winit::keyboard::{KeyCode, ModifiersState};

/// What the window does with a key: a command for the session, or
/// something the window itself does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Session(Command),
    /// Play from the selected entry, or stop.
    PlayOrStop,
    PlayFromStart,
    /// Loop the selected entry, or stop.
    LoopEntry,
    Save,
    Quit,
    /// Choose a song to open (Ctrl+O).
    OpenSong,
    /// Open the first menu (F10).
    OpenMenu,
    /// Open the song settings dialog (F6).
    OpenSongSettings,
    /// Start a new song (Ctrl+N).
    NewSong,
    /// Save the open song under a new name (Ctrl+Shift+S).
    SaveAs,
}

/// The keys that work while no song is open.
#[must_use]
pub fn action_without_song(code: KeyCode, modifiers: ModifiersState) -> Option<Action> {
    match code {
        KeyCode::KeyO if modifiers.control_key() => Some(Action::OpenSong),
        KeyCode::KeyN if modifiers.control_key() => Some(Action::NewSong),
        KeyCode::KeyQ if modifiers.control_key() => Some(Action::Quit),
        KeyCode::F10 => Some(Action::OpenMenu),
        _ => None,
    }
}

/// The action for a key pressed with the given modifiers, if it has one.
#[must_use]
pub fn action_for(code: KeyCode, modifiers: ModifiersState, session: &Session) -> Option<Action> {
    let shift: bool = modifiers.shift_key();
    let control: bool = modifiers.control_key();
    let alt: bool = modifiers.alt_key();
    let command = |command: Command| Some(Action::Session(command));
    // A chooser or field at the bottom of the screen takes the keys; a key
    // with no action types text into a field.
    if let Some(entry) = session.text_entry() {
        return entry_key(code, entry).map(Action::Session);
    }
    // A held bar is being left: X cuts, D drops, Esc keeps editing.
    if session.leave_question_open() {
        match code {
            KeyCode::KeyX => return command(Command::HeldCut),
            KeyCode::KeyD => return command(Command::HeldDrop),
            _ => {}
        }
    }
    // A letter (B, S) waits for the key that says what to do; any other key
    // ends the wait and is not acted on.
    if let Some(operator) = session.operator() {
        return operator_key(operator, code, shift, alt).map(Action::Session);
    }
    let in_section_editor: bool = session.mode == Mode::SectionEditor && session.pane == Pane::Main;
    if in_section_editor && let Some(found) = section_editor_key(code, shift, control, alt) {
        return command(found);
    }
    if in_section_editor && unused_in_section_editor(code, shift, control, alt) {
        return None;
    }
    if control {
        return match code {
            KeyCode::KeyZ if shift => command(Command::Redo),
            KeyCode::KeyZ => command(Command::Undo),
            KeyCode::KeyY => command(Command::Redo),
            KeyCode::KeyS if shift => Some(Action::SaveAs),
            KeyCode::KeyS => Some(Action::Save),
            KeyCode::KeyQ => Some(Action::Quit),
            KeyCode::KeyO => Some(Action::OpenSong),
            KeyCode::KeyN => Some(Action::NewSong),
            // Like zooming a page: Ctrl+= nearer (wider bars, fewer across),
            // Ctrl+- further (more bars across).
            KeyCode::Equal | KeyCode::NumpadAdd => command(Command::StaffBarWidth(1)),
            KeyCode::Minus | KeyCode::NumpadSubtract => command(Command::StaffBarWidth(-1)),
            KeyCode::ArrowUp if shift => command(Command::ChordTone(1)),
            KeyCode::ArrowDown if shift => command(Command::ChordTone(-1)),
            KeyCode::ArrowUp => command(Command::Move(Step::Diatonic(1))),
            KeyCode::ArrowDown => command(Command::Move(Step::Diatonic(-1))),
            // The previous or next section, in every mode.
            KeyCode::ArrowLeft => command(Command::StepSection(-1)),
            KeyCode::ArrowRight => command(Command::StepSection(1)),
            _ => None,
        };
    }
    let in_library: bool = session.pane == Pane::Library;
    if session.mode == Mode::ArrangeSongSections && !in_library {
        if let Some(key) = arrange_key(code, shift, alt, session.arrange_has_dialog()) {
            return command(Command::Arrange(key));
        }
        // With a dialog open, every other key but the function keys types
        // text (the window hands it to the dialog).
        if session.arrange_has_dialog() && !is_function_key(code) {
            return None;
        }
    }
    match code {
        KeyCode::F1 => command(Command::SetMode(Mode::ArrangeSongSections)),
        KeyCode::F2 => command(Command::SetMode(Mode::ComposeSections)),
        KeyCode::F3 => command(Command::SetMode(Mode::SectionEditor)),
        KeyCode::F4 => command(Command::SetMode(Mode::SongHarmony)),
        KeyCode::F5 => command(Command::SetMode(Mode::TrackHarmony)),
        KeyCode::F10 => Some(Action::OpenMenu),
        KeyCode::F6 => Some(Action::OpenSongSettings),
        KeyCode::Tab => command(Command::SwitchPane),
        KeyCode::Enter | KeyCode::NumpadEnter => command(Command::Commit),
        KeyCode::Escape => command(Command::Cancel),
        KeyCode::Space if shift => Some(Action::PlayFromStart),
        KeyCode::Space => Some(Action::PlayOrStop),
        KeyCode::ArrowUp if in_library => command(Command::Up),
        KeyCode::ArrowDown if in_library => command(Command::Down),
        KeyCode::ArrowUp if shift => command(Command::Move(Step::Chromatic(1))),
        KeyCode::ArrowDown if shift => command(Command::Move(Step::Chromatic(-1))),
        KeyCode::ArrowUp if alt => command(Command::Move(Step::Octave(1))),
        KeyCode::ArrowDown if alt => command(Command::Move(Step::Octave(-1))),
        KeyCode::ArrowUp => command(Command::Up),
        KeyCode::ArrowDown => command(Command::Down),
        KeyCode::ArrowLeft if alt && session.zoom == Zoom::Form => command(Command::MoveEntry(-1)),
        KeyCode::ArrowRight if alt && session.zoom == Zoom::Form => command(Command::MoveEntry(1)),
        KeyCode::ArrowLeft if shift && !in_library => command(Command::ExtendLeft),
        KeyCode::ArrowRight if shift && !in_library => command(Command::ExtendRight),
        KeyCode::ArrowLeft => command(Command::Left),
        KeyCode::ArrowRight => command(Command::Right),
        KeyCode::BracketLeft => command(Command::Repeat(-1)),
        KeyCode::BracketRight => command(Command::Repeat(1)),
        KeyCode::KeyM => command(Command::ToggleMute),
        KeyCode::KeyD => command(Command::DuplicateEntry),
        // Removing an entry is F1's (Delete on its name). Shift+Delete asks,
        // in F1, whether to delete the selected entry's section.
        KeyCode::Delete if shift => command(Command::AskDeleteSection),
        KeyCode::KeyK => command(Command::KeyBySemitones(if shift { -1 } else { 1 })),
        KeyCode::KeyF => command(Command::KeyByFifths(if shift { -1 } else { 1 })),
        KeyCode::KeyT => command(Command::Tempo(if shift { -5 } else { 5 })),
        KeyCode::KeyA => command(Command::CycleAccent),
        KeyCode::KeyR => command(Command::ToggleRest),
        KeyCode::KeyC => command(Command::ConvertLineForm),
        // Shift+B: plain B, in the Section Editor, names the bars.
        KeyCode::KeyB if shift => command(Command::BassFromRoots),
        KeyCode::KeyN => command(Command::NewSectionFromProgression),
        KeyCode::KeyL => Some(Action::LoopEntry),
        _ => None,
    }
}

/// Keys the Section Editor no longer uses that would reach a key of another
/// mode: Shift+D and Alt+D the D that duplicates the selected entry, Shift+[
/// and Shift+] the [ and ] that change an entry's plays, Alt+Left/Right the
/// plain arrows. In F3 they do nothing; Alt+Up/Down still move an octave.
fn unused_in_section_editor(code: KeyCode, shift: bool, control: bool, alt: bool) -> bool {
    !control
        && ((shift
            && matches!(
                code,
                KeyCode::KeyD | KeyCode::BracketLeft | KeyCode::BracketRight
            ))
            || (alt && !matches!(code, KeyCode::ArrowUp | KeyCode::ArrowDown)))
}

/// The keys that may follow B or S in the Section Editor (Editor Cheat
/// Sheet, "Bars"). A modifier pressed on its own leaves the letter waiting;
/// any other key ends the wait and is not acted on.
fn operator_key(operator: Operator, code: KeyCode, shift: bool, alt: bool) -> Option<Command> {
    if matches!(
        code,
        KeyCode::ShiftLeft
            | KeyCode::ShiftRight
            | KeyCode::ControlLeft
            | KeyCode::ControlRight
            | KeyCode::AltLeft
            | KeyCode::AltRight
            | KeyCode::SuperLeft
            | KeyCode::SuperRight
    ) {
        return None;
    }
    if code == KeyCode::Escape {
        return Some(Command::EndOperator { escape: true });
    }
    let found: Option<Command> = match operator {
        Operator::Bars => match code {
            KeyCode::ArrowLeft => Some(Command::MoveBars(-1)),
            KeyCode::ArrowRight => Some(Command::MoveBars(1)),
            KeyCode::Insert if alt => Some(Command::InsertBarIntoRepeat),
            KeyCode::Insert => Some(Command::InsertBar { before: shift }),
            KeyCode::Delete => Some(Command::DeleteBars),
            KeyCode::KeyD => Some(Command::DuplicateBars),
            KeyCode::KeyR => Some(Command::RepeatSigns),
            // + with or without Shift, as F1's plays.
            KeyCode::Equal | KeyCode::NumpadAdd => Some(Command::RepeatGroupPlays(1)),
            KeyCode::Minus | KeyCode::NumpadSubtract => Some(Command::RepeatGroupPlays(-1)),
            _ => None,
        },
        Operator::Section => match code {
            KeyCode::ArrowLeft => Some(Command::StepSection(-1)),
            KeyCode::ArrowRight => Some(Command::StepSection(1)),
            KeyCode::Enter | KeyCode::NumpadEnter => Some(Command::AskSectionSettings),
            _ => None,
        },
    };
    Some(found.unwrap_or(Command::EndOperator { escape: false }))
}

/// The Section Editor's own keys (Editor Cheat Sheet, "Bar editing in
/// F3"). Plain key: the note; Ctrl: the bar; B and S name the bars and the
/// section for the key after them. The mark keys are where a US keyboard
/// has them.
fn section_editor_key(code: KeyCode, shift: bool, control: bool, alt: bool) -> Option<Command> {
    // No F3 key of its own takes Alt: Alt+Up/Down move an octave in every
    // mode, and the others do nothing here (`unused_in_section_editor`).
    if alt && !control {
        return None;
    }
    if control && !alt {
        return match code {
            KeyCode::ArrowLeft if shift => Some(Command::ExtendBars(-1)),
            KeyCode::ArrowRight if shift => Some(Command::ExtendBars(1)),
            KeyCode::ArrowLeft => Some(Command::StepBar(-1)),
            KeyCode::ArrowRight => Some(Command::StepBar(1)),
            KeyCode::KeyC => Some(Command::CopyNotes),
            KeyCode::KeyX => Some(Command::CutNotes),
            KeyCode::KeyV => Some(Command::PasteNotes),
            KeyCode::Home => Some(Command::NoteEdge {
                end: false,
                section: true,
            }),
            KeyCode::End => Some(Command::NoteEdge {
                end: true,
                section: true,
            }),
            _ => None,
        };
    }
    let length = |base: BaseValue| Some(Command::Length(LengthKey::Value(base)));
    let mark = |mark: MarkKey| Some(Command::Mark(mark));
    if shift {
        return match code {
            KeyCode::Period => mark(MarkKey::Accent),
            KeyCode::Comma => mark(MarkKey::Soft),
            KeyCode::Minus => mark(MarkKey::Legato),
            KeyCode::Digit6 => mark(MarkKey::Fermata),
            KeyCode::Backquote => mark(MarkKey::Tie),
            KeyCode::Digit9 => Some(Command::WrapFunction),
            KeyCode::KeyI => Some(Command::InsertNote { before: true }),
            _ => None,
        };
    }
    match code {
        KeyCode::Digit1 => length(BaseValue::Whole),
        KeyCode::Digit2 => length(BaseValue::Half),
        KeyCode::Digit4 => length(BaseValue::Quarter),
        KeyCode::Digit8 => length(BaseValue::Eighth),
        KeyCode::Digit6 => length(BaseValue::Sixteenth),
        KeyCode::Digit3 => length(BaseValue::ThirtySecond),
        KeyCode::Period => Some(Command::Length(LengthKey::Dots)),
        KeyCode::Minus => Some(Command::Length(LengthKey::Halve)),
        KeyCode::Equal => Some(Command::Length(LengthKey::Double)),
        KeyCode::Quote => mark(MarkKey::Staccato),
        KeyCode::KeyI | KeyCode::Insert => Some(Command::InsertNote { before: false }),
        // The next key acts on the selected bars, or the section.
        KeyCode::KeyB => Some(Command::StartOperator(Operator::Bars)),
        KeyCode::KeyS => Some(Command::StartOperator(Operator::Section)),
        KeyCode::Delete => Some(Command::DeleteNotes { backspace: false }),
        KeyCode::Backspace => Some(Command::DeleteNotes { backspace: true }),
        KeyCode::Home => Some(Command::NoteEdge {
            end: false,
            section: false,
        }),
        KeyCode::End => Some(Command::NoteEdge {
            end: true,
            section: false,
        }),
        KeyCode::KeyO => Some(Command::OctaveAnnotation),
        KeyCode::KeyE => Some(Command::EditAsText),
        _ => None,
    }
}

/// The keys of the chooser or field at the bottom of the screen; `None`
/// for a key that types text (or, in the chooser, does nothing).
fn entry_key(code: KeyCode, entry: &TextEntry) -> Option<Command> {
    let field: bool = entry.field().is_some();
    match code {
        KeyCode::Enter | KeyCode::NumpadEnter => Some(Command::Commit),
        KeyCode::Escape => Some(Command::Cancel),
        KeyCode::ArrowLeft if !field => Some(Command::Left),
        KeyCode::ArrowRight if !field => Some(Command::Right),
        KeyCode::ArrowLeft => Some(Command::EntryKey(EntryKey::Left)),
        KeyCode::ArrowRight => Some(Command::EntryKey(EntryKey::Right)),
        KeyCode::Backspace => Some(Command::EntryKey(EntryKey::Backspace)),
        KeyCode::Delete => Some(Command::EntryKey(EntryKey::Delete)),
        KeyCode::Home => Some(Command::EntryKey(EntryKey::Home)),
        KeyCode::End => Some(Command::EntryKey(EntryKey::End)),
        _ => None,
    }
}

fn is_function_key(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::F1
            | KeyCode::F2
            | KeyCode::F3
            | KeyCode::F4
            | KeyCode::F5
            | KeyCode::F6
            | KeyCode::F10
    )
}

/// F1's keys. With a dialog open only the editing keys are F1's; the rest
/// type text. Without one, the arrows move through the cells, + and -
/// change plays and tempo, K and T open the key and tempo dialogs, S the
/// section settings form, and other letters add rows.
fn arrange_key(code: KeyCode, shift: bool, alt: bool, dialog: bool) -> Option<ArrangeKey> {
    let editing: Option<ArrangeKey> = match code {
        KeyCode::ArrowUp => Some(ArrangeKey::Up),
        KeyCode::ArrowDown => Some(ArrangeKey::Down),
        KeyCode::ArrowLeft => Some(ArrangeKey::Left),
        KeyCode::ArrowRight => Some(ArrangeKey::Right),
        KeyCode::Enter | KeyCode::NumpadEnter => Some(ArrangeKey::Enter),
        KeyCode::Escape => Some(ArrangeKey::Escape),
        KeyCode::Delete => Some(ArrangeKey::Delete),
        KeyCode::Backspace => Some(ArrangeKey::Backspace),
        KeyCode::Home => Some(ArrangeKey::Home),
        KeyCode::End => Some(ArrangeKey::End),
        KeyCode::Tab => Some(ArrangeKey::NextField),
        _ => None,
    };
    if dialog {
        return editing;
    }
    match code {
        KeyCode::ArrowUp if alt => Some(ArrangeKey::MoveRowUp),
        KeyCode::ArrowDown if alt => Some(ArrangeKey::MoveRowDown),
        // Shift+= types +, as does the keypad's +.
        KeyCode::Equal | KeyCode::NumpadAdd => Some(ArrangeKey::Plus),
        KeyCode::Minus | KeyCode::NumpadSubtract => Some(ArrangeKey::Minus),
        // K is the key and T the tempo, with or without Shift.
        KeyCode::KeyK => Some(ArrangeKey::KeyDialog),
        KeyCode::KeyT => Some(ArrangeKey::TempoDialog),
        // N, or Ins (from the sections list too), makes a new section.
        KeyCode::KeyN | KeyCode::Insert => Some(ArrangeKey::NewSection),
        KeyCode::KeyE => Some(ArrangeKey::AddEntry),
        KeyCode::KeyD => Some(ArrangeKey::Duplicate),
        KeyCode::KeyM => Some(ArrangeKey::ToggleMute),
        KeyCode::KeyS => Some(ArrangeKey::SectionSettings),
        KeyCode::Delete if shift => Some(ArrangeKey::DeleteSection),
        // Tab still switches to the library; Esc still drops a preview.
        KeyCode::Tab | KeyCode::Escape => None,
        _ if shift => None,
        _ => editing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use composer::library::Libraries;
    use composer::song_document::SongDocument;

    const SONG: &str = include_str!("../../../songs_canonical/composed_bars/composed_bars.song");
    const PROGRESSIONS: &str =
        include_str!("../../../songs_canonical/composer/composer_progressions.library");
    const RHYTHMS: &str =
        include_str!("../../../songs_canonical/composer/composer_rhythms.library");

    const NONE: ModifiersState = ModifiersState::empty();
    const SHIFT: ModifiersState = ModifiersState::SHIFT;
    const CONTROL: ModifiersState = ModifiersState::CONTROL;
    const ALT: ModifiersState = ModifiersState::ALT;

    fn session_in(mode: Mode) -> Session {
        let document: SongDocument =
            SongDocument::new("composed_bars.song", SONG.to_string()).unwrap();
        let libraries: Libraries =
            Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(mode));
        session
    }

    fn command_for(session: &Session, code: KeyCode, modifiers: ModifiersState) -> Option<Command> {
        match action_for(code, modifiers, session) {
            Some(Action::Session(command)) => Some(command),
            Some(other) => panic!("{code:?} gave {other:?}, not a command"),
            None => None,
        }
    }

    /// Presses the key and carries out what it asks.
    fn press(session: &mut Session, code: KeyCode, modifiers: ModifiersState) -> Option<Command> {
        let found: Option<Command> = command_for(session, code, modifiers);
        if let Some(command) = found {
            session.handle(command);
        }
        found
    }

    #[test]
    fn b_then_a_key_acts_on_the_bars() {
        let session: Session = session_in(Mode::SectionEditor);
        let after_b = |code: KeyCode, modifiers: ModifiersState| -> Option<Command> {
            let mut session: Session = session_in(Mode::SectionEditor);
            press(&mut session, KeyCode::KeyB, NONE);
            command_for(&session, code, modifiers)
        };
        assert_eq!(
            command_for(&session, KeyCode::KeyB, NONE),
            Some(Command::StartOperator(Operator::Bars))
        );
        assert_eq!(
            after_b(KeyCode::ArrowLeft, NONE),
            Some(Command::MoveBars(-1))
        );
        assert_eq!(
            after_b(KeyCode::ArrowRight, NONE),
            Some(Command::MoveBars(1))
        );
        assert_eq!(
            after_b(KeyCode::Insert, NONE),
            Some(Command::InsertBar { before: false })
        );
        assert_eq!(
            after_b(KeyCode::Insert, SHIFT),
            Some(Command::InsertBar { before: true })
        );
        assert_eq!(
            after_b(KeyCode::Insert, ALT),
            Some(Command::InsertBarIntoRepeat)
        );
        assert_eq!(after_b(KeyCode::Delete, NONE), Some(Command::DeleteBars));
        assert_eq!(after_b(KeyCode::KeyD, NONE), Some(Command::DuplicateBars));
        assert_eq!(after_b(KeyCode::KeyR, NONE), Some(Command::RepeatSigns));
        assert_eq!(
            after_b(KeyCode::Equal, SHIFT),
            Some(Command::RepeatGroupPlays(1))
        );
        assert_eq!(
            after_b(KeyCode::Minus, NONE),
            Some(Command::RepeatGroupPlays(-1))
        );
        assert_eq!(
            after_b(KeyCode::Escape, NONE),
            Some(Command::EndOperator { escape: true })
        );
        // A key B does not take ends the wait and is not acted on.
        assert_eq!(
            after_b(KeyCode::Digit4, NONE),
            Some(Command::EndOperator { escape: false })
        );
    }

    #[test]
    fn a_move_keeps_b_waiting_and_any_other_key_ends_it() {
        let mut session: Session = session_in(Mode::SectionEditor);
        press(&mut session, KeyCode::KeyB, NONE);
        // Shift pressed on its own, on the way to Shift+Ins, leaves B waiting.
        assert_eq!(press(&mut session, KeyCode::ShiftLeft, SHIFT), None);
        assert_eq!(session.operator(), Some(Operator::Bars));
        press(&mut session, KeyCode::ArrowRight, NONE);
        assert_eq!(session.operator(), Some(Operator::Bars));
        assert_eq!(
            command_for(&session, KeyCode::ArrowRight, NONE),
            Some(Command::MoveBars(1))
        );
        press(&mut session, KeyCode::KeyD, NONE);
        assert_eq!(session.operator(), None);
        press(&mut session, KeyCode::KeyB, NONE);
        press(&mut session, KeyCode::Digit4, NONE);
        assert_eq!(session.operator(), None);
    }

    #[test]
    fn s_then_a_key_acts_on_the_section() {
        let mut session: Session = session_in(Mode::SectionEditor);
        assert_eq!(
            press(&mut session, KeyCode::KeyS, NONE),
            Some(Command::StartOperator(Operator::Section))
        );
        assert_eq!(
            command_for(&session, KeyCode::ArrowRight, NONE),
            Some(Command::StepSection(1))
        );
        assert_eq!(
            command_for(&session, KeyCode::Enter, NONE),
            Some(Command::AskSectionSettings)
        );
        press(&mut session, KeyCode::ArrowLeft, NONE);
        assert_eq!(session.operator(), Some(Operator::Section));
    }

    #[test]
    fn ctrl_steps_bars_in_f3_and_sections_elsewhere() {
        let f3: Session = session_in(Mode::SectionEditor);
        assert_eq!(
            command_for(&f3, KeyCode::ArrowLeft, CONTROL),
            Some(Command::StepBar(-1))
        );
        assert_eq!(
            command_for(&f3, KeyCode::ArrowRight, CONTROL | SHIFT),
            Some(Command::ExtendBars(1))
        );
        let f4: Session = session_in(Mode::SongHarmony);
        assert_eq!(
            command_for(&f4, KeyCode::ArrowRight, CONTROL),
            Some(Command::StepSection(1))
        );
    }

    #[test]
    fn keys_f3_no_longer_uses_do_nothing_there() {
        let f3: Session = session_in(Mode::SectionEditor);
        for (code, modifiers) in [
            (KeyCode::KeyD, SHIFT),
            (KeyCode::KeyD, ALT),
            (KeyCode::KeyI, ALT),
            (KeyCode::Delete, ALT),
            (KeyCode::ArrowLeft, ALT),
            (KeyCode::BracketLeft, SHIFT),
            (KeyCode::BracketRight, SHIFT),
            (KeyCode::Digit5, SHIFT),
        ] {
            assert_eq!(command_for(&f3, code, modifiers), None, "{code:?}");
        }
        // Alt+Up still moves an octave.
        assert_eq!(
            command_for(&f3, KeyCode::ArrowUp, ALT),
            Some(Command::Move(Step::Octave(1)))
        );
    }

    #[test]
    fn shift_b_takes_the_bass_from_the_roots() {
        let f4: Session = session_in(Mode::SongHarmony);
        assert_eq!(
            command_for(&f4, KeyCode::KeyB, SHIFT),
            Some(Command::BassFromRoots)
        );
        assert_eq!(command_for(&f4, KeyCode::KeyB, NONE), None);
        let f3: Session = session_in(Mode::SectionEditor);
        assert_eq!(
            command_for(&f3, KeyCode::KeyB, SHIFT),
            Some(Command::BassFromRoots)
        );
    }
}
