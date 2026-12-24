//! Which key does what. The keys are read by their place on the keyboard
//! (winit's physical key codes), so Ctrl+Z is the same key whatever the
//! letter the layout puts there. Arrows move the selection; Shift, Ctrl and
//! Alt on the up and down arrows move music by a semitone, a scale step and
//! an octave, the same everywhere, so the composer's hands learn one set of
//! interval keys. Ctrl+Shift on them moves notes through the tones of the
//! lead's chord.

use composer::arrange_editor::ArrangeKey;
use composer::note_edits::{BaseValue, LengthKey, MarkKey};
use composer::session::{
    BarInsertPlace, Command, EntryKey, Mode, Operator, Pane, Session, TextEntry, Zoom,
};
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
    /// Ctrl+V in an F3 dialog: the system clipboard's text typed into the
    /// field with the cursor.
    PasteText,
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
    // The tempo mark dialog (B T), the section tempo dialog (T), the
    // dynamics dialog (B Y) and the cue dialog take the keys; a key with no
    // action types into the field, where there is one; Ctrl+V pastes.
    if session.section_editor_dialog_open() {
        return dialog_key(code, control);
    }
    // While a bar is held over full, X cuts the notes past its end at any
    // time. When the bar is being left, U undoes the changes to it too, and
    // Esc keeps editing.
    match code {
        KeyCode::KeyX if session.held().is_some() && !control && !alt => {
            return command(Command::HeldCut);
        }
        KeyCode::KeyU if session.leave_question_open() => return command(Command::HeldUndo),
        _ => {}
    }
    // A key (B, S, `"`, B I) waits for the key that says what to do; any
    // other key ends the wait and is not acted on.
    if let Some(operator) = session.operator() {
        return operator_key(operator, code, shift).map(Action::Session);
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
        // `"` copies, as it does in F1 and F3.
        KeyCode::Quote if shift => command(Command::DuplicateEntry),
        // Removing an entry is F1's (Delete on its name). Shift+Delete asks,
        // in F1, whether to delete the selected entry's section.
        KeyCode::Delete if shift => command(Command::AskDeleteSection),
        KeyCode::KeyK => command(Command::KeyBySemitones(if shift { -1 } else { 1 })),
        KeyCode::KeyF => command(Command::KeyByFifths(if shift { -1 } else { 1 })),
        KeyCode::KeyT => command(Command::Tempo(if shift { -5 } else { 5 })),
        KeyCode::KeyA => command(Command::CycleAccent),
        KeyCode::KeyR => command(Command::ToggleRest),
        KeyCode::KeyC => command(Command::ConvertLineForm),
        KeyCode::KeyN => command(Command::NewSectionFromProgression),
        KeyCode::KeyL => Some(Action::LoopEntry),
        _ => None,
    }
}

/// Keys the Section Editor does not use that would reach a key of another
/// mode: [ and ], with or without Shift, which change an entry's plays (not
/// changed from F3), Shift+D, and Alt+Left/Right the plain arrows. In F3
/// they do nothing; Alt+Up/Down still move an octave.
fn unused_in_section_editor(code: KeyCode, shift: bool, control: bool, alt: bool) -> bool {
    !control
        && (matches!(code, KeyCode::BracketLeft | KeyCode::BracketRight)
            || (shift && code == KeyCode::KeyD)
            || (alt && !matches!(code, KeyCode::ArrowUp | KeyCode::ArrowDown)))
}

/// The keys that may follow B, S, `"` or B I in the Section Editor (Editor
/// Keys Cheat Sheet, F3). A modifier pressed on its own leaves the key
/// waiting, so Shift may be held for `%` or `"`; any other key ends the
/// wait and is not acted on.
fn operator_key(operator: Operator, code: KeyCode, shift: bool) -> Option<Command> {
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
            KeyCode::KeyI => Some(Command::StartOperator(Operator::InsertBar)),
            KeyCode::KeyD => Some(Command::DeleteBars),
            // `"` and `%`, typed with Shift.
            KeyCode::Quote if shift => Some(Command::DuplicateBars),
            KeyCode::Digit5 if shift => Some(Command::RepeatSigns),
            KeyCode::KeyR => Some(Command::BassFromRoots),
            KeyCode::KeyT => Some(Command::OpenTempoMark),
            KeyCode::KeyY => Some(Command::OpenDynamics),
            KeyCode::KeyM => Some(Command::OpenMeter),
            // + with or without Shift, as F1's plays.
            KeyCode::Equal | KeyCode::NumpadAdd => Some(Command::RepeatGroupPlays(1)),
            KeyCode::Minus | KeyCode::NumpadSubtract => Some(Command::RepeatGroupPlays(-1)),
            // `/`, the slash of the one-bar repeat sign.
            KeyCode::Slash | KeyCode::NumpadDivide if !shift => Some(Command::BarAgain),
            _ => None,
        },
        Operator::InsertBar => match code {
            KeyCode::ArrowLeft => Some(Command::InsertBar(BarInsertPlace::Beside { after: false })),
            KeyCode::ArrowRight => Some(Command::InsertBar(BarInsertPlace::Beside { after: true })),
            KeyCode::Home => Some(Command::InsertBar(BarInsertPlace::SectionEdge {
                end: false,
            })),
            KeyCode::End => Some(Command::InsertBar(BarInsertPlace::SectionEdge {
                end: true,
            })),
            _ => None,
        },
        Operator::RepeatEdge { after } => match code {
            KeyCode::Digit5 if shift => Some(Command::InsertBar(BarInsertPlace::AtRepeatEdge {
                after,
                inside: true,
            })),
            KeyCode::Enter | KeyCode::NumpadEnter => {
                Some(Command::InsertBar(BarInsertPlace::AtRepeatEdge {
                    after,
                    inside: false,
                }))
            }
            _ => None,
        },
        Operator::CopyNote => match code {
            KeyCode::ArrowLeft => Some(Command::InsertNote { before: true }),
            KeyCode::ArrowRight => Some(Command::InsertNote { before: false }),
            _ => None,
        },
        Operator::Section => match code {
            KeyCode::ArrowLeft => Some(Command::StepSection(-1)),
            KeyCode::ArrowRight => Some(Command::StepSection(1)),
            KeyCode::KeyE => Some(Command::AskSectionSettings), // Dec 17 Chnage from S to E; updated text in Session.rs Operator::Section Jim
            // Enter or ↓: back to the lines, on the section chosen.
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::ArrowDown => {
                Some(Command::EndOperator { escape: true })
            }
            //            KeyCode::Enter | KeyCode::NumpadEnter => Some(Command::AskSectionSettings),
            _ => None,
        },
    };
    Some(found.unwrap_or(Command::EndOperator { escape: false }))
}

/// The Section Editor's own keys (Editor Keys Cheat Sheet, F3). Plain key:
/// the note; B and S name the bars and the section for the key after them,
/// and `"` a copy of the note. The mark keys are where a US keyboard has
/// them.
fn section_editor_key(code: KeyCode, shift: bool, control: bool, alt: bool) -> Option<Command> {
    // Alt+Home selects the line itself (EFS-5.14). Alt+Up/Down move an
    // octave in every mode, or the line itself once it is selected (the
    // session decides); the other Alt keys do nothing here
    // (`unused_in_section_editor`).
    if alt && !control {
        return match code {
            KeyCode::Home => Some(Command::SelectLineItself),
            _ => None,
        };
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
            KeyCode::Backquote => mark(MarkKey::Tie),
            KeyCode::Digit9 => Some(Command::WrapFunction),
            // `*`: a cue at the note, or on the cue line's element.
            KeyCode::Digit8 => Some(Command::ApplyCue),
            // `"`: the arrow after it says where the copy goes.
            KeyCode::Quote => Some(Command::StartOperator(Operator::CopyNote)),
            // T and Shift+T both open the section's tempo dialog, K and
            // Shift+K its key.
            KeyCode::KeyT => Some(Command::OpenSectionTempo),
            KeyCode::KeyK => Some(Command::AskSectionKey),
            // Shift+Delete deletes a whole object, as elsewhere: here the
            // selected line.
            KeyCode::Delete => Some(Command::DeleteLine),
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
        KeyCode::NumpadMultiply => Some(Command::ApplyCue),
        KeyCode::Minus => Some(Command::Length(LengthKey::Halve)),
        KeyCode::Equal => Some(Command::Length(LengthKey::Double)),
        KeyCode::Quote => mark(MarkKey::Staccato),
        // The next key acts on the selected bars, or the section.
        KeyCode::KeyB => Some(Command::StartOperator(Operator::Bars)),
        KeyCode::KeyS => Some(Command::StartOperator(Operator::Section)),
        KeyCode::KeyD | KeyCode::Delete => Some(Command::DeleteNotes { backspace: false }),
        KeyCode::Backspace => Some(Command::DeleteNotes { backspace: true }),
        // The top track (the lead line) or the last track.
        KeyCode::Home => Some(Command::TrackEdge { end: false }),
        KeyCode::End => Some(Command::TrackEdge { end: true }),
        KeyCode::KeyO => Some(Command::OctaveAnnotation),
        // Mute the selected line's track for playback; not composed.
        KeyCode::KeyM => Some(Command::ToggleLineMute),
        // Hide the selected line, or show it again; not composed.
        KeyCode::KeyH => Some(Command::ToggleLineHidden),
        KeyCode::KeyE => Some(Command::EditAsText),
        // The section's lines: a menu of the lines it can take (Shift+Delete
        // removes the selected line).
        KeyCode::Insert => Some(Command::OpenLineMenu),
        KeyCode::KeyT => Some(Command::OpenSectionTempo),
        KeyCode::KeyK => Some(Command::AskSectionKey),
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

/// The keys of F3's tempo mark and section tempo dialogs, as F1's tempo
/// dialog has them: ↑ ↓ through the fields and onto the buttons, ← → in a
/// field or between the buttons, Enter on a button, Esc to drop it. `None`
/// for a key that types text.
/// A key while an F3 dialog is open: Ctrl+V pastes the clipboard's text
/// into the field with the cursor; the others as `tempo_mark_key`.
fn dialog_key(code: KeyCode, control: bool) -> Option<Action> {
    if control && code == KeyCode::KeyV {
        return Some(Action::PasteText);
    }
    tempo_mark_key(code).map(Action::Session)
}

fn tempo_mark_key(code: KeyCode) -> Option<Command> {
    match code {
        KeyCode::Enter | KeyCode::NumpadEnter => Some(Command::Commit),
        KeyCode::Escape => Some(Command::Cancel),
        KeyCode::ArrowUp => Some(Command::Up),
        KeyCode::ArrowDown => Some(Command::Down),
        KeyCode::ArrowLeft => Some(Command::Left),
        KeyCode::ArrowRight => Some(Command::Right),
        KeyCode::Backspace => Some(Command::EntryKey(EntryKey::Backspace)),
        KeyCode::Delete => Some(Command::EntryKey(EntryKey::Delete)),
        KeyCode::Home => Some(Command::EntryKey(EntryKey::Home)),
        KeyCode::End => Some(Command::EntryKey(EntryKey::End)),
        // Tab in the Cue Apply Dialog: the other panel. The other dialogs do
        // nothing with it.
        KeyCode::Tab => Some(Command::SwitchPane),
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
        // `"` copies the entry after itself.
        KeyCode::Quote if shift => Some(ArrangeKey::Duplicate),
        KeyCode::KeyS => Some(ArrangeKey::SectionSettings),
        // Shift+Delete deletes the selected row's object: the entry, the
        // change line, or the section on a sections list row.
        KeyCode::Delete if shift => Some(ArrangeKey::DeleteObject),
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
            after_b(KeyCode::KeyI, NONE),
            Some(Command::StartOperator(Operator::InsertBar))
        );
        assert_eq!(after_b(KeyCode::KeyD, NONE), Some(Command::DeleteBars));
        // `"` and `%` are typed with Shift.
        assert_eq!(after_b(KeyCode::Quote, SHIFT), Some(Command::DuplicateBars));
        assert_eq!(after_b(KeyCode::Digit5, SHIFT), Some(Command::RepeatSigns));
        assert_eq!(after_b(KeyCode::KeyR, NONE), Some(Command::BassFromRoots));
        assert_eq!(after_b(KeyCode::Slash, NONE), Some(Command::BarAgain));
        // The old bar keys do nothing after B.
        assert_eq!(
            after_b(KeyCode::Insert, NONE),
            Some(Command::EndOperator { escape: false })
        );
        assert_eq!(
            after_b(KeyCode::Delete, NONE),
            Some(Command::EndOperator { escape: false })
        );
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
    fn b_i_then_a_key_places_the_new_bar() {
        let after_b_i = |code: KeyCode| -> Option<Command> {
            let mut session: Session = session_in(Mode::SectionEditor);
            press(&mut session, KeyCode::KeyB, NONE);
            press(&mut session, KeyCode::KeyI, NONE);
            assert_eq!(session.operator(), Some(Operator::InsertBar));
            command_for(&session, code, NONE)
        };
        assert_eq!(
            after_b_i(KeyCode::ArrowLeft),
            Some(Command::InsertBar(BarInsertPlace::Beside { after: false }))
        );
        assert_eq!(
            after_b_i(KeyCode::ArrowRight),
            Some(Command::InsertBar(BarInsertPlace::Beside { after: true }))
        );
        assert_eq!(
            after_b_i(KeyCode::Home),
            Some(Command::InsertBar(BarInsertPlace::SectionEdge {
                end: false
            }))
        );
        assert_eq!(
            after_b_i(KeyCode::End),
            Some(Command::InsertBar(BarInsertPlace::SectionEdge {
                end: true
            }))
        );
    }

    #[test]
    fn at_a_repeats_edge_percent_puts_the_bar_inside_and_enter_outside() {
        let mut session: Session = session_in(Mode::SectionEditor);
        press(&mut session, KeyCode::KeyB, NONE);
        press(&mut session, KeyCode::KeyI, NONE);
        session.handle(Command::StartOperator(Operator::RepeatEdge { after: true }));
        assert_eq!(
            command_for(&session, KeyCode::Digit5, SHIFT),
            Some(Command::InsertBar(BarInsertPlace::AtRepeatEdge {
                after: true,
                inside: true
            }))
        );
        assert_eq!(
            command_for(&session, KeyCode::Enter, NONE),
            Some(Command::InsertBar(BarInsertPlace::AtRepeatEdge {
                after: true,
                inside: false
            }))
        );
    }

    #[test]
    fn quote_then_an_arrow_copies_the_note() {
        let mut session: Session = session_in(Mode::SectionEditor);
        assert_eq!(
            press(&mut session, KeyCode::Quote, SHIFT),
            Some(Command::StartOperator(Operator::CopyNote))
        );
        assert_eq!(
            command_for(&session, KeyCode::ArrowLeft, NONE),
            Some(Command::InsertNote { before: true })
        );
        assert_eq!(
            command_for(&session, KeyCode::ArrowRight, NONE),
            Some(Command::InsertNote { before: false })
        );
        // ' alone is still staccato.
        let plain: Session = session_in(Mode::SectionEditor);
        assert_eq!(
            command_for(&plain, KeyCode::Quote, NONE),
            Some(Command::Mark(MarkKey::Staccato))
        );
    }

    #[test]
    fn d_deletes_notes_and_u_undoes_an_over_full_bar() {
        let f3: Session = session_in(Mode::SectionEditor);
        assert_eq!(
            command_for(&f3, KeyCode::KeyD, NONE),
            Some(Command::DeleteNotes { backspace: false })
        );
        // Delete acts as D; Ins and Shift+Delete insert and delete lines;
        // I no longer copies a note.
        assert_eq!(
            command_for(&f3, KeyCode::Delete, NONE),
            Some(Command::DeleteNotes { backspace: false })
        );
        assert_eq!(
            command_for(&f3, KeyCode::Delete, SHIFT),
            Some(Command::DeleteLine)
        );
        assert_eq!(
            command_for(&f3, KeyCode::Insert, NONE),
            Some(Command::OpenLineMenu)
        );
        assert_eq!(command_for(&f3, KeyCode::KeyI, NONE), None);
    }

    #[test]
    fn shift_delete_deletes_the_selected_object_in_f1_and_asks_about_the_section_elsewhere() {
        let f1: Session = session_in(Mode::ArrangeSongSections);
        assert_eq!(
            command_for(&f1, KeyCode::Delete, SHIFT),
            Some(Command::Arrange(ArrangeKey::DeleteObject))
        );
        assert_eq!(
            command_for(&f1, KeyCode::Delete, NONE),
            Some(Command::Arrange(ArrangeKey::Delete))
        );
        let f2: Session = session_in(Mode::ComposeSections);
        assert_eq!(
            command_for(&f2, KeyCode::Delete, SHIFT),
            Some(Command::AskDeleteSection)
        );
    }

    #[test]
    fn quote_copies_an_entry_outside_f3() {
        let f1: Session = session_in(Mode::ArrangeSongSections);
        assert_eq!(
            command_for(&f1, KeyCode::Quote, SHIFT),
            Some(Command::Arrange(ArrangeKey::Duplicate))
        );
        assert_eq!(command_for(&f1, KeyCode::KeyD, NONE), None);
        let f2: Session = session_in(Mode::ComposeSections);
        assert_eq!(
            command_for(&f2, KeyCode::Quote, SHIFT),
            Some(Command::DuplicateEntry)
        );
        assert_eq!(command_for(&f2, KeyCode::KeyD, NONE), None);
    }

    #[test]
    fn a_move_keeps_b_waiting_and_any_other_key_ends_it() {
        let mut session: Session = session_in(Mode::SectionEditor);
        press(&mut session, KeyCode::KeyB, NONE);
        // Shift pressed on its own, on the way to `%` or `"`, leaves B
        // waiting.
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
            command_for(&session, KeyCode::KeyE, NONE),
            Some(Command::AskSectionSettings)
        );
        press(&mut session, KeyCode::ArrowLeft, NONE);
        assert_eq!(session.operator(), Some(Operator::Section));
        // ↓, as Enter, returns to the lines.
        assert_eq!(
            press(&mut session, KeyCode::ArrowDown, NONE),
            Some(Command::EndOperator { escape: true })
        );
        assert_eq!(session.operator(), None);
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
            (KeyCode::KeyI, SHIFT),
            (KeyCode::Delete, ALT),
            (KeyCode::ArrowLeft, ALT),
            (KeyCode::BracketLeft, NONE),
            (KeyCode::BracketRight, NONE),
            (KeyCode::BracketLeft, SHIFT),
            (KeyCode::BracketRight, SHIFT),
            (KeyCode::Digit5, SHIFT),
            (KeyCode::KeyB, SHIFT),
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
    fn h_hides_a_line_and_alt_home_selects_the_line_itself_in_f3() {
        let f3: Session = session_in(Mode::SectionEditor);
        assert_eq!(
            command_for(&f3, KeyCode::KeyH, NONE),
            Some(Command::ToggleLineHidden)
        );
        assert_eq!(
            command_for(&f3, KeyCode::Home, ALT),
            Some(Command::SelectLineItself)
        );
        // Plain Home still goes to the top track.
        assert_eq!(
            command_for(&f3, KeyCode::Home, NONE),
            Some(Command::TrackEdge { end: false })
        );
    }

    #[test]
    fn bass_from_the_roots_is_b_r_in_f3_only() {
        let f4: Session = session_in(Mode::SongHarmony);
        assert_eq!(command_for(&f4, KeyCode::KeyB, SHIFT), None);
        assert_eq!(command_for(&f4, KeyCode::KeyB, NONE), None);
    }

    #[test]
    fn t_in_f3_opens_the_section_tempo_dialog_and_steps_elsewhere() {
        let f3: Session = session_in(Mode::SectionEditor);
        assert_eq!(
            command_for(&f3, KeyCode::KeyT, NONE),
            Some(Command::OpenSectionTempo)
        );
        assert_eq!(
            command_for(&f3, KeyCode::KeyT, SHIFT),
            Some(Command::OpenSectionTempo)
        );
        let f2: Session = session_in(Mode::ComposeSections);
        assert_eq!(
            command_for(&f2, KeyCode::KeyT, NONE),
            Some(Command::Tempo(5))
        );
    }

    #[test]
    fn k_in_f3_opens_the_section_key_grid_and_comes_back() {
        let mut session: Session = session_in(Mode::SectionEditor);
        assert_eq!(
            press(&mut session, KeyCode::KeyK, NONE),
            Some(Command::AskSectionKey)
        );
        // F1's form, its key grid open; Esc closes the grid, Esc again the
        // form, and F3 comes back.
        assert_eq!(session.mode, Mode::ArrangeSongSections);
        assert!(session.arrange_has_dialog(), "{:?}", session.message());
        press(&mut session, KeyCode::Escape, NONE);
        press(&mut session, KeyCode::Escape, NONE);
        assert_eq!(session.mode, Mode::SectionEditor);
    }

    #[test]
    fn b_y_opens_the_dynamics_dialog_which_takes_the_arrows() {
        let mut session: Session = session_in(Mode::SectionEditor);
        press(&mut session, KeyCode::KeyB, NONE);
        assert_eq!(
            press(&mut session, KeyCode::KeyY, NONE),
            Some(Command::OpenDynamics)
        );
        assert!(
            session.dynamics_dialog().is_some(),
            "{:?}",
            session.message()
        );
        assert_eq!(
            command_for(&session, KeyCode::ArrowRight, NONE),
            Some(Command::Right)
        );
        press(&mut session, KeyCode::Escape, NONE);
        assert!(session.dynamics_dialog().is_none());
    }

    #[test]
    fn b_m_opens_the_meter_dialog_which_takes_the_arrows() {
        let mut session: Session = session_in(Mode::SectionEditor);
        press(&mut session, KeyCode::KeyB, NONE);
        assert_eq!(
            press(&mut session, KeyCode::KeyM, NONE),
            Some(Command::OpenMeter)
        );
        assert!(session.meter_dialog().is_some(), "{:?}", session.message());
        assert_eq!(
            command_for(&session, KeyCode::ArrowUp, NONE),
            Some(Command::Up)
        );
        press(&mut session, KeyCode::Escape, NONE);
        assert!(session.meter_dialog().is_none());
    }

    #[test]
    fn b_t_opens_the_tempo_mark_dialog_which_takes_the_keys() {
        let mut session: Session = session_in(Mode::SectionEditor);
        press(&mut session, KeyCode::KeyB, NONE);
        assert_eq!(
            press(&mut session, KeyCode::KeyT, NONE),
            Some(Command::OpenTempoMark)
        );
        assert!(
            session.tempo_mark_dialog().is_some(),
            "{:?}",
            session.message()
        );
        // Digits type into the field; B no longer waits for a bar key.
        assert_eq!(command_for(&session, KeyCode::Digit1, NONE), None);
        assert_eq!(command_for(&session, KeyCode::KeyB, NONE), None);
        assert_eq!(
            command_for(&session, KeyCode::ArrowDown, NONE),
            Some(Command::Down)
        );
        press(&mut session, KeyCode::Escape, NONE);
        assert!(session.tempo_mark_dialog().is_none());
    }
}
