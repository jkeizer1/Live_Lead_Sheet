//! What the Section Editor asks at the bottom of the screen: the function
//! to wrap the selected notes in (`(`), euclid's hits and steps, and an
//! element's text to edit (E). While one is open it takes the keys: Enter
//! does it, Esc drops it.

use super::{Command, Session};
use crate::function_text::{
    FunctionChoice, FunctionName, function_contents_text, remove_functions, replace_element_token,
    selection_has_function, selection_is_one_function, selection_text, wrap_in_function,
};
use crate::note_edits::{NoteRange, make_triplet};
use crate::section_lines::{CueLine, set_cue_bar, toggle_cue_rest};
use crate::session::MessageKind;
use crate::text_field::TextField;
use crate::work_music::put_typed_elements;

/// An editing key for a typed field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKey {
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
}

/// What is asked at the bottom of the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextEntry {
    /// `(`: the function to put on the selected notes, or `remove` when the
    /// selection holds a function; `choice` is the place in `choices`.
    FunctionChooser {
        choices: Vec<FunctionChoice>,
        choice: usize,
    },
    /// euclid's hits and steps, typed as `3,8`.
    EuclidSteps { field: TextField },
    /// A fit function's contents, the notes inside its parentheses: they
    /// replace the selected elements, `range`, inside `function`.
    FunctionContents {
        field: TextField,
        function: FunctionName,
        range: NoteRange,
    },
    /// E: the selected elements' text, each function in them whole. What
    /// is typed replaces the selected elements, `range`.
    ElementText { field: TextField, range: NoteRange },
    /// E on a cue line: the selected bar's cues and rests, as written.
    CueBarText {
        field: TextField,
        line: CueLine,
        played_bar: usize,
    },
}

impl TextEntry {
    /// The `(` chooser, offering `remove` when `can_remove`.
    #[must_use]
    pub fn function_chooser(can_remove: bool) -> TextEntry {
        TextEntry::FunctionChooser {
            choices: FunctionChoice::all(can_remove),
            choice: 0,
        }
    }

    /// The prompt shown before the field or choices.
    #[must_use]
    pub fn prompt(&self) -> &'static str {
        match self {
            TextEntry::FunctionChooser { .. } => {
                "Function (Left/Right to choose, Enter puts it on the selected notes, Esc drops it):"
            }
            TextEntry::EuclidSteps { .. } => "euclid hits,steps (Enter, Esc):",
            TextEntry::FunctionContents { .. } => {
                "Notes inside the function's ( ) (Enter writes it, Esc drops it):"
            }
            TextEntry::ElementText { .. } => {
                "Selected notes as text; what you type replaces them (Enter writes it, Esc drops \
                 it):"
            }
            TextEntry::CueBarText { .. } => {
                "Cue bar, e.g. \"cc 74 value 64\":q r:h. (Enter writes it, Esc drops it):"
            }
        }
    }

    /// The typed field, when there is one.
    #[must_use]
    pub fn field(&self) -> Option<&TextField> {
        match self {
            TextEntry::FunctionChooser { .. } => None,
            TextEntry::EuclidSteps { field }
            | TextEntry::FunctionContents { field, .. }
            | TextEntry::ElementText { field, .. }
            | TextEntry::CueBarText { field, .. } => Some(field),
        }
    }

    fn field_mut(&mut self) -> Option<&mut TextField> {
        match self {
            TextEntry::FunctionChooser { .. } => None,
            TextEntry::EuclidSteps { field }
            | TextEntry::FunctionContents { field, .. }
            | TextEntry::ElementText { field, .. }
            | TextEntry::CueBarText { field, .. } => Some(field),
        }
    }
}

impl Session {
    /// What is asked at the bottom of the screen, if anything.
    #[must_use]
    pub fn text_entry(&self) -> Option<&TextEntry> {
        self.entry.as_ref()
    }

    /// Whether typed text goes to a field at the bottom of the screen.
    #[must_use]
    pub fn has_text_field(&self) -> bool {
        self.tempo_mark.is_some()
            || self.section_tempo.is_some()
            // The cue dialog takes a name, numbers, `.` and E.
            || self.cue_dialog.is_some()
            || self
                .entry
                .as_ref()
                .is_some_and(|entry: &TextEntry| entry.field().is_some())
    }

    pub(super) fn open_entry(&mut self, entry: TextEntry) {
        // trp may be chosen on a bar held over full; the chooser says so
        // for the other functions once one is chosen.
        let chooser: bool = matches!(entry, TextEntry::FunctionChooser { .. });
        if self.held.is_some() && !chooser {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        self.say(MessageKind::Done, entry.prompt().to_string());
        self.entry = Some(entry);
    }

    /// `(`: the function chooser, offering `remove` when the selection
    /// holds a function. On a bar held over full the selection is in the
    /// editor's copy, not in the text, and only trp is made there.
    pub(super) fn open_function_chooser(&mut self) {
        let range: NoteRange = self.note_range();
        // A line that cannot be read here offers no `remove`: harmless, as
        // choosing any function then says what is wrong with the line.
        let can_remove: bool = self.held.is_none()
            && self
                .with_target_to_read(|target| {
                    selection_has_function(target, range.first, range.last)
                })
                .unwrap_or(false);
        self.open_entry(TextEntry::function_chooser(can_remove));
    }

    /// `(` then remove: each function the selection reaches into becomes
    /// plain notes in the same time (`function_text::remove_functions`).
    fn remove_functions_here(&mut self) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        let range: NoteRange = self.note_range();
        let what: &str = "Function removed; plain notes in its place";
        match self.with_target(|target| remove_functions(target, range.first, range.last)) {
            Ok((text, _)) => self.take(text, what),
            Err(why) => self.say(MessageKind::Problem, format!("{what}: not done. {why}.")),
        }
    }

    /// E: the selected elements' text, to type over. A selection that
    /// reaches into a function takes the whole function, as Delete does.
    pub(super) fn edit_as_text(&mut self) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        let range: NoteRange = match self.whole_functions(self.note_range()) {
            Ok(range) => range,
            Err(why) => {
                self.say(MessageKind::Problem, format!("{why}."));
                return;
            }
        };
        self.select_notes(range);
        match self.with_target(|target| selection_text(target, range.first, range.last)) {
            Ok(text) => self.open_entry(TextEntry::ElementText {
                field: TextField::new(&text),
                range,
            }),
            Err(why) => self.say(MessageKind::Problem, format!("{why}.")),
        }
    }

    /// Typed text, into the open field. True when a field took it.
    pub(super) fn type_into_entry(&mut self, typed: &str) -> bool {
        match self.entry.as_mut().and_then(TextEntry::field_mut) {
            Some(field) => {
                field.insert(typed);
                true
            }
            None => false,
        }
    }

    /// The keys while an entry is open. Always true: nothing else acts.
    pub(super) fn entry_takes(&mut self, command: Command) -> bool {
        let Some(mut entry) = self.entry.take() else {
            return false;
        };
        match (command, &mut entry) {
            (Command::Cancel, _) => {
                self.say(MessageKind::Done, String::from("Dropped; nothing changed."));
                return true;
            }
            (Command::Commit, _) => {
                if let Some(still_open) = self.carry_out_entry(entry) {
                    self.entry = Some(still_open);
                }
                return true;
            }
            (Command::Left | Command::Right, TextEntry::FunctionChooser { choices, choice }) => {
                let count: usize = choices.len().max(1);
                *choice = if command == Command::Right {
                    (*choice + 1) % count
                } else {
                    (*choice + count - 1) % count
                };
            }
            (Command::EntryKey(key), entry) => {
                if let Some(field) = entry.field_mut() {
                    match key {
                        EntryKey::Backspace => field.backspace(),
                        EntryKey::Delete => field.delete(),
                        EntryKey::Left => field.left(),
                        EntryKey::Right => field.right(),
                        EntryKey::Home => field.home(),
                        EntryKey::End => field.end(),
                    }
                }
            }
            _ => self.say(MessageKind::Done, entry.prompt().to_string()),
        }
        self.entry = Some(entry);
        true
    }

    /// Enter on an open entry. Returns the entry when it stays open: the
    /// next question, or text the song would not accept.
    fn carry_out_entry(&mut self, entry: TextEntry) -> Option<TextEntry> {
        let range = self.note_range();
        match entry {
            TextEntry::FunctionChooser { choices, choice } => match choices.get(choice) {
                Some(FunctionChoice::Put(function)) => self.choose_function(*function),
                Some(FunctionChoice::Remove) => {
                    self.remove_functions_here();
                    None
                }
                None => None,
            },
            TextEntry::EuclidSteps { field } => {
                let numbers: Vec<Option<usize>> = field
                    .text()
                    .split(',')
                    .map(|part: &str| part.trim().parse::<usize>().ok())
                    .collect();
                let [Some(hits), Some(steps)] = numbers.as_slice() else {
                    self.say(
                        MessageKind::Problem,
                        String::from("Type the hits and steps as two numbers, e.g. 3,8."),
                    );
                    return Some(TextEntry::EuclidSteps { field });
                };
                let (hits, steps): (usize, usize) = (*hits, *steps);
                let result: Result<String, String> = self.with_target(|target| {
                    wrap_in_function(
                        target,
                        range.first,
                        range.last,
                        FunctionName::Euclid,
                        Some((hits, steps)),
                        None,
                    )
                });
                self.keep_text(result, &format!("Bar spread as euclid({hits},{steps})"));
                None
            }
            TextEntry::FunctionContents {
                field,
                function,
                range,
            } => self.write_function_contents(field, function, range),
            TextEntry::ElementText { field, range } => {
                let typed: String = field.text().trim().to_string();
                let what: String = format!("Written as typed: {typed}");
                let before: String = self.document.text().to_string();
                let held_before: Option<super::note_editing::HeldLine> = self.held.clone();
                match self.with_target_to_read(|target| {
                    selection_is_one_function(target, range.first, range.last)
                }) {
                    // Notes, or notes and functions: what is typed replaces
                    // them, and the bar is filled with rests or held over
                    // full, as for any note edit.
                    Ok(false) => self.edit_notes(&what, |target, work, _| {
                        put_typed_elements(target, work, range, &typed)
                    }),
                    // One function or euclid: the whole function as text,
                    // which must still fit the bar.
                    Ok(true) => {
                        let result: Result<String, String> = self.with_target(|target| {
                            replace_element_token(target, range.first, &typed)
                        });
                        self.keep_text(result, &what);
                    }
                    Err(why) => self.say(MessageKind::Problem, format!("{what}: not done. {why}.")),
                }
                if self.document.text() == before && self.held == held_before {
                    // Not accepted: keep the text to fix.
                    return Some(TextEntry::ElementText { field, range });
                }
                None
            }
            TextEntry::CueBarText {
                field,
                line,
                played_bar,
            } => {
                let typed: String = field.text().trim().to_string();
                let before: String = self.document.text().to_string();
                let result: Result<String, String> = self.cue_section_name().and_then(|name| {
                    set_cue_bar(
                        self.document.text(),
                        self.document.source(),
                        (&name, &line, played_bar),
                        &typed,
                    )
                });
                self.keep_text(
                    result,
                    &format!("Cue bar {} written: {typed}", played_bar + 1),
                );
                if self.document.text() == before {
                    // Not accepted: keep the text to fix.
                    return Some(TextEntry::CueBarText {
                        field,
                        line,
                        played_bar,
                    });
                }
                None
            }
        }
    }

    /// Enter on a fit function's contents: the function, with what was typed
    /// inside its parentheses, replaces the selected elements. Text the song
    /// would not accept stays open to fix (returned).
    fn write_function_contents(
        &mut self,
        field: TextField,
        function: FunctionName,
        range: NoteRange,
    ) -> Option<TextEntry> {
        let typed: String = field.text().trim().to_string();
        let before: String = self.document.text().to_string();
        let result: Result<String, String> = self.with_target(|target| {
            wrap_in_function(
                target,
                range.first,
                range.last,
                function,
                None,
                Some(&typed),
            )
        });
        self.keep_text(
            result,
            &format!("Selected notes now {}({typed})", function.word()),
        );
        if self.document.text() == before {
            return Some(TextEntry::FunctionContents {
                field,
                function,
                range,
            });
        }
        None
    }

    /// Enter on the function chooser: trp makes a triplet of the selection;
    /// euclid asks its hits and steps next, and a fit what goes inside its
    /// parentheses (returned, to stay open).
    fn choose_function(&mut self, function: FunctionName) -> Option<TextEntry> {
        if function == FunctionName::Trp {
            self.make_triplet_here();
            return None;
        }
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                format!(
                    "A bar is held over full. Make it fit first; only trp is made on a held \
                     bar, not {}.",
                    function.word()
                ),
            );
            return None;
        }
        // A function in the selection is replaced whole.
        match self.whole_functions(self.note_range()) {
            Ok(range) => self.select_notes(range),
            Err(why) => {
                self.say(MessageKind::Problem, format!("{why}."));
                return None;
            }
        }
        if function == FunctionName::Euclid {
            let next: TextEntry = TextEntry::EuclidSteps {
                field: TextField::new("3,8"),
            };
            self.say(MessageKind::Done, next.prompt().to_string());
            return Some(next);
        }
        // A fit asks what goes inside its parentheses, starting from the
        // selected notes as written.
        let range: NoteRange = self.note_range();
        match self.with_target(|target| function_contents_text(target, range.first, range.last)) {
            Ok(text) => {
                let next: TextEntry = TextEntry::FunctionContents {
                    field: TextField::new(&text),
                    function,
                    range,
                };
                self.say(MessageKind::Done, next.prompt().to_string());
                Some(next)
            }
            Err(why) => {
                self.say(
                    MessageKind::Problem,
                    format!("{}: not done. {why}.", function.word()),
                );
                None
            }
        }
    }

    /// `(` then trp: the selected notes become a triplet in their time
    /// (`note_edits::make_triplet`). A selection that reaches into a
    /// function takes the whole function, as Delete does.
    fn make_triplet_here(&mut self) {
        if self.held.is_none() {
            match self.whole_functions(self.note_range()) {
                Ok(range) => self.select_notes(range),
                Err(why) => {
                    self.say(MessageKind::Problem, format!("{why}."));
                    return;
                }
            }
        }
        self.edit_notes("Selected notes made a triplet", |_, work, range| {
            make_triplet(work, range)
        });
    }

    /// E on a cue line: the selected bar's text, to edit.
    pub(super) fn edit_cue_bar(&mut self, line: CueLine) {
        let played_bar: usize = self.selection.first_bar;
        let bars: Result<Vec<String>, String> = self.section_cue_bars(&line);
        match bars.and_then(|bars: Vec<String>| {
            bars.get(played_bar)
                .cloned()
                .ok_or_else(|| format!("bar {} is not in the section", played_bar + 1))
        }) {
            Ok(text) => self.open_entry(TextEntry::CueBarText {
                field: TextField::new(&text),
                line,
                played_bar,
            }),
            Err(why) => self.say(MessageKind::Problem, format!("{why}.")),
        }
    }

    /// R on a cue line: the selected bar's first rest made a cue, or its
    /// first cue a rest.
    pub(super) fn toggle_cue_rest_here(&mut self, line: &CueLine) {
        let played_bar: usize = self.selection.first_bar;
        let result: Result<String, String> = self.cue_section_name().and_then(|name| {
            toggle_cue_rest(
                self.document.text(),
                self.document.source(),
                self.document.song(),
                (&name, line, played_bar),
            )
        });
        self.keep_text(
            result,
            &format!("Cue bar {}: rest and cue changed over", played_bar + 1),
        );
    }

    fn cue_section_name(&self) -> Result<String, String> {
        self.selected_section()
            .map(|section| section.name().to_string())
            .ok_or_else(|| String::from("no section is selected"))
    }

    /// Takes a new text, or says why there is none.
    fn keep_text(&mut self, result: Result<String, String>, what: &str) {
        match result {
            Ok(text) => self.take(text, what),
            Err(why) => self.say(MessageKind::Problem, format!("{what}: not done. {why}.")),
        }
    }
}
