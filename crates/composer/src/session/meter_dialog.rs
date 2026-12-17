//! B M in the Section Editor: the meter dialog for the selected bar (Meter
//! Change Heuristic, section 1). It sets the meter, or a pattern of meters
//! the bars take in turn, from that bar on, as a meter mark on the lead
//! line (the section's `meter` at its first bar), and the bars whose length
//! changes are fitted to their new meter. While the dialog is open it takes
//! the keys; nothing is written before Accept or Remove, and a change the
//! song does not take leaves the dialog open with the reason.

use vocabulary::time_signature::{MeterSign, TimeSignature};

use super::{Command, MessageKind, Session};
use crate::meter_change::{MeterChange, MeterChanged, MeterPattern, change_meter};
use crate::timeline::{BarView, EntryView};

/// Where the dialog's cursor is: a row, or a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterRow {
    /// Which meter of the pattern the figures change.
    Pattern,
    Upper,
    Lower,
    Sign,
    Accept,
    AddMeter,
    DropMeter,
    Remove,
    Cancel,
}

impl MeterRow {
    pub const BUTTONS: [MeterRow; 5] = [
        MeterRow::Accept,
        MeterRow::AddMeter,
        MeterRow::DropMeter,
        MeterRow::Remove,
        MeterRow::Cancel,
    ];

    #[must_use]
    pub fn is_button(self) -> bool {
        MeterRow::BUTTONS.contains(&self)
    }
}

/// The lower figures a meter may have.
const LOWER_FIGURES: [u8; 5] = [1, 2, 4, 8, 16];
/// The most pulses a bar may hold, as the dialog offers them.
const MOST_UPPER_FIGURE: u8 = 32;

/// The meter dialog's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeterDialog {
    /// The bar, as played, counted from 0.
    pub bar_index: usize,
    /// The meter or pattern in force in the bar now, as written.
    pub in_force: String,
    /// The meters chosen, as (upper figure, lower figure); never empty.
    pub meters: Vec<(u8, u8)>,
    /// Which of `meters` the figures change.
    pub editing: usize,
    /// Whether a single meter is written as numbers, C or ¢.
    pub sign: MeterSign,
    pub focus: MeterRow,
    /// Why the song did not take the last Accept or Remove.
    pub problem: Option<String>,
}

impl MeterDialog {
    /// The title: `Meter from bar 3`.
    #[must_use]
    pub fn title(&self) -> String {
        format!("Meter from bar {}", self.bar_index + 1)
    }

    /// The meters chosen, as the dialog shows them: `5/4`, `C`,
    /// `4/4 3/4`. The text font has no ¢: cut time is named.
    #[must_use]
    pub fn chosen_label(&self) -> String {
        match (self.meters.as_slice(), self.sign) {
            ([_], MeterSign::Common) => String::from("C"),
            ([_], MeterSign::Cut) => String::from("cut time"),
            (meters, _) => meters
                .iter()
                .map(|(upper, lower)| format!("{upper}/{lower}"))
                .collect::<Vec<String>>()
                .join(" "),
        }
    }

    /// The figures of the meter being changed.
    #[must_use]
    pub fn edited(&self) -> (u8, u8) {
        // `editing` is always a place in `meters`, which is never empty, so
        // the fallback is never taken.
        self.meters.get(self.editing).copied().unwrap_or((4, 4))
    }

    fn set_edited(&mut self, figures: (u8, u8)) {
        if let Some(meter) = self.meters.get_mut(self.editing) {
            *meter = figures;
        }
        self.sign = MeterSign::Numbers;
    }

    /// ↑ ↓: Pattern, Upper, Lower, Sign, then the buttons; ↑ from a
    /// button goes back to Sign.
    fn step_rows(&mut self, down: bool) {
        self.focus = match (self.focus, down) {
            (MeterRow::Pattern, true) | (MeterRow::Lower, false) => MeterRow::Upper,
            (MeterRow::Upper, true) | (MeterRow::Sign, false) => MeterRow::Lower,
            (MeterRow::Lower, true) => MeterRow::Sign,
            (button, false) if button.is_button() => MeterRow::Sign,
            (MeterRow::Sign, true) => MeterRow::Accept,
            (MeterRow::Upper, false) => MeterRow::Pattern,
            (unchanged, _) => unchanged,
        };
    }

    /// ← →: the meter to change, the figure one down or up, the next way of
    /// writing it, or the next button.
    fn step_choice(&mut self, right: bool) {
        let step = |place: usize, count: usize| -> usize {
            if right {
                (place + 1).min(count.saturating_sub(1))
            } else {
                place.saturating_sub(1)
            }
        };
        let (upper, lower): (u8, u8) = self.edited();
        match self.focus {
            MeterRow::Pattern => self.editing = step(self.editing, self.meters.len()),
            MeterRow::Upper => {
                let upper: u8 = if right {
                    (upper + 1).min(MOST_UPPER_FIGURE)
                } else {
                    upper.saturating_sub(1).max(1)
                };
                self.set_edited((upper, lower));
            }
            MeterRow::Lower => {
                let place: usize = LOWER_FIGURES
                    .iter()
                    .position(|figure: &u8| *figure == lower)
                    .unwrap_or(2);
                self.set_edited((upper, LOWER_FIGURES[step(place, LOWER_FIGURES.len())]));
            }
            MeterRow::Sign => {
                // Numbers, C (4/4), ¢ (2/2), round again; C and ¢ are one
                // meter, not a pattern.
                self.sign = match (self.sign, right) {
                    (MeterSign::Numbers, true) | (MeterSign::Cut, false) => MeterSign::Common,
                    (MeterSign::Common, true) | (MeterSign::Numbers, false) => MeterSign::Cut,
                    (MeterSign::Cut, true) | (MeterSign::Common, false) => MeterSign::Numbers,
                };
                match self.sign {
                    MeterSign::Common => {
                        self.meters = vec![(4, 4)];
                        self.editing = 0;
                    }
                    MeterSign::Cut => {
                        self.meters = vec![(2, 2)];
                        self.editing = 0;
                    }
                    MeterSign::Numbers => {}
                }
            }
            button => {
                let place: usize = MeterRow::BUTTONS
                    .iter()
                    .position(|candidate| *candidate == button)
                    .unwrap_or(0);
                self.focus = MeterRow::BUTTONS[step(place, MeterRow::BUTTONS.len())];
            }
        }
    }

    /// Add meter: a copy of the meter being changed, after the last, and
    /// it is the one the figures now change.
    fn add_meter(&mut self) {
        self.meters.push(self.edited());
        self.editing = self.meters.len() - 1;
        self.sign = MeterSign::Numbers;
    }

    /// Drop meter: the meter being changed taken out of the pattern, while
    /// more than one is left.
    fn drop_meter(&mut self) {
        if self.meters.len() > 1 {
            self.meters.remove(self.editing);
            self.editing = self.editing.min(self.meters.len() - 1);
        }
    }

    /// The pattern chosen, or why the figures make no meter.
    fn pattern(&self) -> Result<MeterPattern, String> {
        let meters: Vec<TimeSignature> = self
            .meters
            .iter()
            .map(|(upper, lower)| {
                TimeSignature::new(*upper, *lower)
                    .map_err(|error| format!("{upper}/{lower}: {error}."))
            })
            .collect::<Result<_, String>>()?;
        Ok(MeterPattern {
            meters,
            sign: self.sign,
        })
    }
}

/// What a key or click asks the dialog for.
enum MeterOutcome {
    Stay,
    Close,
    Write(MeterChange),
    /// The figures make no meter: the dialog stays, saying why.
    Refused(String),
}

impl Session {
    /// The meter dialog, while it is open.
    #[must_use]
    pub fn meter_dialog(&self) -> Option<&MeterDialog> {
        self.meter.as_ref()
    }

    /// B M: the dialog for the selected bar, set to the meter or pattern in
    /// force there.
    pub(super) fn open_meter(&mut self) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        let bar_index: usize = self.selection.first_bar;
        let Some((entry, bar)) = self
            .timeline
            .entries
            .get(self.selection.entry)
            .and_then(|entry: &EntryView| entry.bars.get(bar_index).map(|bar| (entry, bar)))
        else {
            self.say(
                MessageKind::Problem,
                String::from("Meter: no bar is selected."),
            );
            return;
        };
        let bar: &BarView = bar;
        let pattern: Vec<TimeSignature> = self.selected_section().map_or_else(
            || vec![bar.meter],
            |section| section.bar_meters().pattern_in_force(bar_index),
        );
        let sign: MeterSign = if pattern.len() == 1 && entry.meter == Some(bar.meter) {
            entry.meter_sign
        } else {
            MeterSign::Numbers
        };
        let meters: Vec<(u8, u8)> = pattern
            .iter()
            .map(|meter: &TimeSignature| (meter.pulses_per_bar(), meter.pulses_per_whole_note()))
            .collect();
        let mut dialog: MeterDialog = MeterDialog {
            bar_index,
            in_force: String::new(),
            meters,
            editing: 0,
            sign,
            focus: MeterRow::Upper,
            problem: None,
        };
        dialog.in_force = dialog.chosen_label();
        self.say(MessageKind::Done, dialog.title());
        self.meter = Some(dialog);
    }

    /// The keys and clicks while the dialog is open. True when it is open:
    /// nothing else acts.
    pub(super) fn meter_takes(&mut self, command: Command) -> bool {
        let Some(mut dialog) = self.meter.take() else {
            return false;
        };
        let outcome: MeterOutcome = match command {
            Command::Cancel => MeterOutcome::Close,
            // Enter on a row accepts, as it does on Accept.
            Command::Commit => {
                let focus: MeterRow = dialog.focus;
                button_outcome(&mut dialog, focus)
            }
            Command::MeterClick(row) => button_outcome(&mut dialog, row),
            Command::Up | Command::Down => {
                dialog.step_rows(command == Command::Down);
                MeterOutcome::Stay
            }
            Command::Left | Command::Right => {
                dialog.step_choice(command == Command::Right);
                MeterOutcome::Stay
            }
            _ => MeterOutcome::Stay,
        };
        match outcome {
            MeterOutcome::Stay => self.meter = Some(dialog),
            MeterOutcome::Refused(why) => self.keep_meter_dialog(dialog, why),
            MeterOutcome::Close => {
                self.say(MessageKind::Done, String::from("Dropped; nothing changed."));
            }
            MeterOutcome::Write(change) => {
                if let Err(why) = self.write_meter(&dialog, &change) {
                    self.keep_meter_dialog(dialog, why);
                }
            }
        }
        true
    }

    /// The dialog stays open with `why` under its rows; the message line
    /// and the message list (Ctrl+?) carry it too, so it can be copied.
    fn keep_meter_dialog(&mut self, mut dialog: MeterDialog, why: String) {
        self.say(
            MessageKind::Problem,
            format!("{}: not done. {why}", dialog.title()),
        );
        dialog.problem = Some(why);
        self.meter = Some(dialog);
    }

    /// Writes `change` at the dialog's bar and fits the bars.
    fn write_meter(&mut self, dialog: &MeterDialog, change: &MeterChange) -> Result<(), String> {
        let what: String = match change {
            MeterChange::Set(pattern) => format!(
                "Meter {} from bar {}",
                pattern.label(),
                dialog.bar_index + 1
            ),
            MeterChange::Remove => format!("Meter mark of bar {} removed", dialog.bar_index + 1),
        };
        let changed: MeterChanged = self
            .with_target(|target| change_meter(target, dialog.bar_index, change.clone()))
            .map_err(|why: String| format!("{why}."))?;
        match self.document.replace(changed.text, &what) {
            Ok(()) => {
                self.after_document_change();
                let fitted: String = if changed.fitted_bars.is_empty() {
                    String::from("No bar's notes changed.")
                } else {
                    format!(
                        "Notes fitted in bar {}: check them.",
                        changed
                            .fitted_bars
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<String>>()
                            .join(", ")
                    )
                };
                self.say(MessageKind::Done, format!("{what}. {fitted}"));
                Ok(())
            }
            // The caller keeps the dialog open and says why.
            Err(refused) => Err(refused.messages.join(" ")),
        }
    }
}

/// Enter on, or a click on, `row`: a button acts; Enter on a row accepts.
fn button_outcome(dialog: &mut MeterDialog, row: MeterRow) -> MeterOutcome {
    match row {
        MeterRow::Cancel => MeterOutcome::Close,
        MeterRow::Remove => MeterOutcome::Write(MeterChange::Remove),
        MeterRow::AddMeter => {
            dialog.add_meter();
            MeterOutcome::Stay
        }
        MeterRow::DropMeter => {
            dialog.drop_meter();
            MeterOutcome::Stay
        }
        MeterRow::Accept
        | MeterRow::Pattern
        | MeterRow::Upper
        | MeterRow::Lower
        | MeterRow::Sign => match dialog.pattern() {
            Ok(pattern) => MeterOutcome::Write(MeterChange::Set(pattern)),
            Err(why) => MeterOutcome::Refused(why),
        },
    }
}
