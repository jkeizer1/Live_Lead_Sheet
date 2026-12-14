//! B T in the Section Editor: the tempo mark dialog for the selected bar
//! (Editor Keys Cheat Sheet, "Key B T: the tempo mark dialog"). It sets the
//! tempo from the bar's start, or a ramp to another tempo over a number of
//! bars, or takes the bar's mark off. On a bar inside a ramp it edits that
//! ramp, from any of its bars. The mark is written on the lead line
//! whichever line is selected. While the dialog is open it takes the keys;
//! nothing is written before Accept or Remove mark, and a mark the song
//! does not take leaves the dialog open with the reason, to correct.

use super::{Command, EntryKey, Session};
use crate::session::MessageKind;
use crate::tempo_mark_edit::{
    TempoMarkFields, TypedTempoMark, covering_mark_bar, step_tempo_text, tempo_in_effect,
    tempo_mark_fields, tempo_mark_words, write_tempo_mark,
};
use crate::text_field::TextField;
use crate::timeline::EntryView;

/// Where the dialog's cursor is: a field, or a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoMarkRow {
    Tempo,
    RampTo,
    OverBars,
    Accept,
    RemoveMark,
    Cancel,
}

impl TempoMarkRow {
    const BUTTONS: [TempoMarkRow; 3] = [
        TempoMarkRow::Accept,
        TempoMarkRow::RemoveMark,
        TempoMarkRow::Cancel,
    ];

    fn is_button(self) -> bool {
        TempoMarkRow::BUTTONS.contains(&self)
    }
}

/// The tempo mark dialog's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoMarkDialog {
    /// The bar the mark is written at, as played, counted from 0: the
    /// selected bar, or the first bar of the ramp it is inside.
    pub bar_index: usize,
    /// The bar selected when B T was pressed, as played, from 0.
    pub selected_bar_index: usize,
    /// The tempo from the bar's start, a ramp's starting tempo.
    pub tempo: TextField,
    /// The tempo a ramp reaches; empty for no ramp.
    pub ramp_to: TextField,
    /// The bars a ramp takes.
    pub over_bars: TextField,
    /// The tempo in effect at the selected bar (`ramp from 100 to 150
    /// beats/min over bars 1 to 2`): shown in lighter grey, never edited.
    pub in_effect: String,
    pub focus: TempoMarkRow,
    /// Why the song did not take the last Accept or Remove mark.
    pub problem: Option<String>,
}

impl TempoMarkDialog {
    /// The title: `Tempo mark at bar 3`, or from a later bar of a ramp,
    /// `Tempo mark at bar 1 (its ramp covers bar 2)`.
    #[must_use]
    pub fn title(&self) -> String {
        if self.selected_bar_index == self.bar_index {
            format!("Tempo mark at bar {}", self.bar_index + 1)
        } else {
            format!(
                "Tempo mark at bar {} (its ramp covers bar {})",
                self.bar_index + 1,
                self.selected_bar_index + 1
            )
        }
    }

    fn field_mut(&mut self) -> Option<&mut TextField> {
        match self.focus {
            TempoMarkRow::Tempo => Some(&mut self.tempo),
            TempoMarkRow::RampTo => Some(&mut self.ramp_to),
            TempoMarkRow::OverBars => Some(&mut self.over_bars),
            TempoMarkRow::Accept | TempoMarkRow::RemoveMark | TempoMarkRow::Cancel => None,
        }
    }

    /// ↑ ↓: through the three fields, then onto the buttons; ↑ from a
    /// button goes back to Over.
    fn step_rows(&mut self, down: bool) {
        self.focus = match (self.focus, down) {
            (TempoMarkRow::Tempo, true) | (TempoMarkRow::OverBars, false) => TempoMarkRow::RampTo,
            (TempoMarkRow::OverBars, true) => TempoMarkRow::Accept,
            (TempoMarkRow::RampTo, false) => TempoMarkRow::Tempo,
            (TempoMarkRow::RampTo, true)
            | (TempoMarkRow::Accept | TempoMarkRow::RemoveMark | TempoMarkRow::Cancel, false) => {
                TempoMarkRow::OverBars
            }
            (unchanged, _) => unchanged,
        };
    }

    /// ← → between the buttons.
    fn step_buttons(&mut self, right: bool) {
        if let Some(place) = TempoMarkRow::BUTTONS
            .iter()
            .position(|button: &TempoMarkRow| *button == self.focus)
        {
            let next: usize = if right {
                (place + 1).min(TempoMarkRow::BUTTONS.len() - 1)
            } else {
                place.saturating_sub(1)
            };
            self.focus = TempoMarkRow::BUTTONS[next];
        }
    }
}

/// What Enter in the dialog asks for.
enum TempoMarkOutcome {
    Stay,
    Close,
    Write(Option<String>),
}

impl Session {
    /// The tempo mark dialog, while it is open.
    #[must_use]
    pub fn tempo_mark_dialog(&self) -> Option<&TempoMarkDialog> {
        self.tempo_mark.as_ref()
    }

    /// B T: the dialog for the selected bar, holding the mark that covers
    /// it: the bar's own, or the ramp it is inside, so a ramp is changed
    /// or removed from any of its bars.
    pub(super) fn open_tempo_mark(&mut self) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        let selected_bar_index: usize = self.selection.first_bar;
        let entry_milli_beats_per_minute: Option<u64> = self
            .timeline
            .entries
            .get(self.selection.entry)
            .map(|entry: &EntryView| entry.milli_beats_per_minute);
        let opened: Result<(usize, Option<TempoMarkFields>, String), String> =
            self.with_target(|target| {
                let first_bar: u64 = entry_milli_beats_per_minute
                    .ok_or_else(|| String::from("no entry is selected"))?;
                let mark_bar: usize =
                    covering_mark_bar(target, selected_bar_index).unwrap_or(selected_bar_index);
                Ok((
                    mark_bar,
                    tempo_mark_fields(target, mark_bar),
                    tempo_in_effect(target, selected_bar_index, first_bar),
                ))
            });
        match opened {
            Ok((bar_index, fields, in_effect)) => {
                let field =
                    |text: Option<&str>| -> TextField { TextField::new(text.unwrap_or("")) };
                let dialog: TempoMarkDialog = TempoMarkDialog {
                    bar_index,
                    selected_bar_index,
                    tempo: field(fields.as_ref().map(|f: &TempoMarkFields| f.tempo.as_str())),
                    ramp_to: field(
                        fields
                            .as_ref()
                            .map(|f: &TempoMarkFields| f.ramp_to.as_str()),
                    ),
                    over_bars: field(
                        fields
                            .as_ref()
                            .map(|f: &TempoMarkFields| f.over_bars.as_str()),
                    ),
                    in_effect,
                    focus: TempoMarkRow::Tempo,
                    problem: None,
                };
                self.say(MessageKind::Done, dialog.title());
                self.tempo_mark = Some(dialog);
            }
            Err(why) => self.say(MessageKind::Problem, format!("Tempo mark: {why}.")),
        }
    }

    /// Typed text into the dialog's field: digits and a point in a tempo,
    /// digits in Over; + and − move a tempo by 1 beat/min and Over by 1
    /// bar. True when the dialog is open.
    pub(super) fn type_into_tempo_mark(&mut self, typed: &str) -> bool {
        let Some(dialog) = self.tempo_mark.as_mut() else {
            return false;
        };
        let over: bool = dialog.focus == TempoMarkRow::OverBars;
        let Some(field) = dialog.field_mut() else {
            return true;
        };
        match typed {
            "+" | "-" => {
                let up: bool = typed == "+";
                let next: String = if over {
                    let count: u32 = field.text().trim().parse::<u32>().unwrap_or(0);
                    let next_count: u32 = if up {
                        count.saturating_add(1)
                    } else {
                        count.saturating_sub(1)
                    };
                    next_count.max(1).to_string()
                } else {
                    /// 1 beat/min, in milli-beats/min.
                    const STEP_MILLI_BEATS_PER_MINUTE: i64 = 1000;
                    step_tempo_text(
                        field.text(),
                        if up {
                            STEP_MILLI_BEATS_PER_MINUTE
                        } else {
                            -STEP_MILLI_BEATS_PER_MINUTE
                        },
                    )
                };
                *field = TextField::new(&next);
            }
            _ => {
                let kept: String = typed
                    .chars()
                    .filter(|character: &char| {
                        character.is_ascii_digit() || (!over && *character == '.')
                    })
                    .collect();
                field.insert(&kept);
            }
        }
        true
    }

    /// The keys while the dialog is open. True when it is open: nothing
    /// else acts.
    pub(super) fn tempo_mark_takes(&mut self, command: Command) -> bool {
        let Some(mut dialog) = self.tempo_mark.take() else {
            return false;
        };
        let outcome: TempoMarkOutcome = match command {
            Command::Cancel => TempoMarkOutcome::Close,
            Command::Commit => match dialog.focus {
                TempoMarkRow::Cancel => TempoMarkOutcome::Close,
                TempoMarkRow::RemoveMark => TempoMarkOutcome::Write(None),
                TempoMarkRow::Accept => match tempo_mark_words(TypedTempoMark {
                    tempo: dialog.tempo.text(),
                    ramp_to: dialog.ramp_to.text(),
                    over_bars: dialog.over_bars.text(),
                }) {
                    Ok(words) => TempoMarkOutcome::Write(Some(words)),
                    Err(why) => {
                        self.say(MessageKind::Problem, format!("Tempo mark: {why}."));
                        dialog.problem = Some(format!("{why}."));
                        TempoMarkOutcome::Stay
                    }
                },
                // Enter on a field does nothing, as in F1's dialogs.
                TempoMarkRow::Tempo | TempoMarkRow::RampTo | TempoMarkRow::OverBars => {
                    TempoMarkOutcome::Stay
                }
            },
            Command::Up | Command::Down => {
                dialog.step_rows(command == Command::Down);
                TempoMarkOutcome::Stay
            }
            Command::Left | Command::Right => {
                let right: bool = command == Command::Right;
                if dialog.focus.is_button() {
                    dialog.step_buttons(right);
                } else if let Some(field) = dialog.field_mut() {
                    if right {
                        field.right();
                    } else {
                        field.left();
                    }
                }
                TempoMarkOutcome::Stay
            }
            Command::EntryKey(key) => {
                if let Some(field) = dialog.field_mut() {
                    match key {
                        EntryKey::Backspace => field.backspace(),
                        EntryKey::Delete => field.delete(),
                        EntryKey::Left => field.left(),
                        EntryKey::Right => field.right(),
                        EntryKey::Home => field.home(),
                        EntryKey::End => field.end(),
                    }
                }
                TempoMarkOutcome::Stay
            }
            _ => TempoMarkOutcome::Stay,
        };
        match outcome {
            TempoMarkOutcome::Stay => self.tempo_mark = Some(dialog),
            TempoMarkOutcome::Close => {
                self.say(MessageKind::Done, String::from("Dropped; nothing changed."));
            }
            TempoMarkOutcome::Write(words) => {
                if let Err(why) = self.write_tempo_mark_of(&dialog, words.as_deref()) {
                    dialog.problem = Some(why);
                    self.tempo_mark = Some(dialog);
                }
            }
        }
        true
    }

    /// Writes the dialog's mark, or takes the bar's mark off (`None`).
    fn write_tempo_mark_of(
        &mut self,
        dialog: &TempoMarkDialog,
        words: Option<&str>,
    ) -> Result<(), String> {
        let bar_number: usize = dialog.bar_index + 1;
        let what: String = match words {
            Some(words) => format!("Bar {bar_number}: {words}"),
            None => format!("Bar {bar_number}: tempo mark taken off"),
        };
        let text: String = self
            .with_target(|target| write_tempo_mark(target, dialog.bar_index, words))
            .map_err(|why: String| format!("{why}."))?;
        match self.document.replace(text, &what) {
            Ok(()) => {
                self.after_document_change();
                self.say(MessageKind::Done, format!("{what}."));
                Ok(())
            }
            Err(refused) => {
                let why: String = refused.messages.join(" ");
                self.say(MessageKind::Problem, format!("{what}: not done. {why}"));
                Err(why)
            }
        }
    }
}
