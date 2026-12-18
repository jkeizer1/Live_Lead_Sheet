//! What the Section Editor asks at the bottom of the screen: the function
//! to wrap the selected notes in (`(`), euclid's hits and steps, and an
//! element's text to edit (E). While one is open it takes the keys: Enter
//! does it, Esc drops it.

use super::{Command, Session};
use crate::function_text::{
    FunctionName, element_stands_alone, element_token_text, replace_element_token, wrap_in_function,
};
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
    /// `(`: the function to wrap the selected notes in, by its place in
    /// `FunctionName::ALL`.
    FunctionChooser { choice: usize },
    /// euclid's hits and steps, typed as `3,8`.
    EuclidSteps { field: TextField },
    /// E: the selected element's text, or the whole function it is in.
    ElementText { field: TextField, element: usize },
    /// E on a cue line: the selected bar's cues and rests, as written.
    CueBarText {
        field: TextField,
        line: CueLine,
        played_bar: usize,
    },
}

impl TextEntry {
    #[must_use]
    pub fn function_chooser() -> TextEntry {
        TextEntry::FunctionChooser { choice: 0 }
    }

    /// The prompt shown before the field or choices.
    #[must_use]
    pub fn prompt(&self) -> &'static str {
        match self {
            TextEntry::FunctionChooser { .. } => {
                "Wrap in (Left/Right to choose, Enter to wrap, Esc to drop):"
            }
            TextEntry::EuclidSteps { .. } => "euclid hits,steps (Enter, Esc):",
            TextEntry::ElementText { .. } => "Element as text (Enter writes it, Esc drops it):",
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
            | TextEntry::ElementText { field, .. }
            | TextEntry::CueBarText { field, .. } => Some(field),
        }
    }

    fn field_mut(&mut self) -> Option<&mut TextField> {
        match self {
            TextEntry::FunctionChooser { .. } => None,
            TextEntry::EuclidSteps { field }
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
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        self.say(MessageKind::Done, entry.prompt().to_string());
        self.entry = Some(entry);
    }

    /// E: the selected element's text, to edit.
    pub(super) fn edit_as_text(&mut self) {
        let element: usize = self.selection.element;
        match self.with_target(|target| element_token_text(target, element)) {
            Ok(text) => self.open_entry(TextEntry::ElementText {
                field: TextField::new(&text),
                element,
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
            (Command::Left | Command::Right, TextEntry::FunctionChooser { choice }) => {
                let count: usize = FunctionName::ALL.len();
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
            TextEntry::FunctionChooser { choice } => {
                let function: FunctionName = FunctionName::ALL[choice % FunctionName::ALL.len()];
                if function == FunctionName::Euclid {
                    let next: TextEntry = TextEntry::EuclidSteps {
                        field: TextField::new("3,8"),
                    };
                    self.say(MessageKind::Done, next.prompt().to_string());
                    return Some(next);
                }
                let result: Result<String, String> = self.with_target(|target| {
                    wrap_in_function(target, range.first, range.last, function, None)
                });
                self.keep_text(
                    result,
                    &format!("Selected notes wrapped in {}", function.word()),
                );
                None
            }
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
                    )
                });
                self.keep_text(result, &format!("Bar spread as euclid({hits},{steps})"));
                None
            }
            TextEntry::ElementText { field, element } => {
                let typed: String = field.text().trim().to_string();
                let what: String = format!("Written as typed: {typed}");
                let before: String = self.document.text().to_string();
                let held_before: Option<super::note_editing::HeldLine> = self.held.clone();
                match self.with_target_to_read(|target| element_stands_alone(target, element)) {
                    // A note by itself: the bar is filled with rests or held
                    // over full, as for any note edit.
                    Ok(true) => self.edit_notes(&what, |target, work, _| {
                        put_typed_elements(target, work, element, &typed)
                    }),
                    // Inside a function or euclid: the whole function as
                    // text, which must still fit the bar.
                    Ok(false) => {
                        let result: Result<String, String> = self
                            .with_target(|target| replace_element_token(target, element, &typed));
                        self.keep_text(result, &what);
                    }
                    Err(why) => self.say(MessageKind::Problem, format!("{what}: not done. {why}.")),
                }
                if self.document.text() == before && self.held == held_before {
                    // Not accepted: keep the text to fix.
                    return Some(TextEntry::ElementText { field, element });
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
