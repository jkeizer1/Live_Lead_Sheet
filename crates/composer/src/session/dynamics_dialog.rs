//! B Y in the Section Editor: the dynamics dialog for the selected bar of
//! the selected track (Editor Keys Cheat Sheet, "Key B Y: the dynamics
//! dialog"). It sets a level at the bar's start, then holding or a
//! crescendo or diminuendo through the bar to a level at its end, and
//! writes it on the track's dynamics line, making that line when the track
//! has none. While the dialog is open it takes the keys and clicks;
//! nothing is written before Accept or Remove, and a bar the song does not
//! take leaves the dialog open with the reason.

use vocabulary::dynamics::DynamicLevel;
use vocabulary::time_signature::TimeSignature;

use super::{Command, Session};
use crate::dynamics_edit::{
    BarDynamics, DynamicsRamp, LEVELS, bar_dynamics_text, dynamics_in_effect, write_bars_dynamics,
};
use crate::session::MessageKind;
use crate::timeline::{BarView, DynamicView};

/// Where the dialog's cursor is: a row of choices, or a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicsRow {
    Start,
    Through,
    End,
    Over,
    Accept,
    Remove,
    Cancel,
}

impl DynamicsRow {
    const BUTTONS: [DynamicsRow; 3] = [
        DynamicsRow::Accept,
        DynamicsRow::Remove,
        DynamicsRow::Cancel,
    ];

    #[must_use]
    pub fn is_button(self) -> bool {
        DynamicsRow::BUTTONS.contains(&self)
    }
}

/// What a click in the dialog lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicsTarget {
    Start(Option<DynamicLevel>),
    Through(DynamicsRamp),
    End(Option<DynamicLevel>),
    /// The bars a crescendo or diminuendo covers.
    Over(usize),
    Button(DynamicsRow),
}

/// The most bars the dialog offers a crescendo or diminuendo to cover.
pub const MOST_BARS_OVER: usize = 8;

/// The level choices of a row, in order: the levels, softest first, then
/// none.
#[must_use]
pub fn level_choices() -> [Option<DynamicLevel>; 7] {
    [
        Some(LEVELS[0]),
        Some(LEVELS[1]),
        Some(LEVELS[2]),
        Some(LEVELS[3]),
        Some(LEVELS[4]),
        Some(LEVELS[5]),
        None,
    ]
}

/// The dynamics dialog's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicsDialog {
    pub track_name: String,
    /// The bar, as played, counted from 0.
    pub bar_index: usize,
    /// The meters of this bar and the bars after it in the section, up to
    /// `MOST_BARS_OVER`: as many bars as a crescendo may cover from here.
    pub meters: Vec<TimeSignature>,
    pub choice: BarDynamics,
    /// The bar as written, when the choices cannot show it (a level in the
    /// middle of the bar): Accept replaces it.
    pub written: Option<String>,
    /// What is in force where the bar starts: shown in lighter grey.
    pub in_effect: String,
    pub focus: DynamicsRow,
    /// Why the song did not take the last Accept or Remove.
    pub problem: Option<String>,
}

impl DynamicsDialog {
    /// The title: `Dynamics for "Keys", bar 3`.
    #[must_use]
    pub fn title(&self) -> String {
        format!(
            "Dynamics for \"{}\", bar {}",
            self.track_name,
            self.bar_index + 1
        )
    }

    /// ↑ ↓: Start, Through, End, Over, then the buttons; ↑ from a button
    /// goes back to Over.
    fn step_rows(&mut self, down: bool) {
        self.focus = match (self.focus, down) {
            (DynamicsRow::Start, true) | (DynamicsRow::End, false) => DynamicsRow::Through,
            (DynamicsRow::Through, true) | (DynamicsRow::Over, false) => DynamicsRow::End,
            (DynamicsRow::End, true)
            | (DynamicsRow::Accept | DynamicsRow::Remove | DynamicsRow::Cancel, false) => {
                DynamicsRow::Over
            }
            (DynamicsRow::Over, true) => DynamicsRow::Accept,
            (DynamicsRow::Through, false) => DynamicsRow::Start,
            (unchanged, _) => unchanged,
        };
    }

    /// The most bars a crescendo or diminuendo may cover from this bar.
    #[must_use]
    pub fn most_bars_over(&self) -> usize {
        self.meters.len().max(1)
    }

    /// ← →: the next choice of the row, or the next button.
    fn step_choice(&mut self, right: bool) {
        let step = |place: usize, count: usize| -> usize {
            if right {
                (place + 1).min(count - 1)
            } else {
                place.saturating_sub(1)
            }
        };
        let level_step = |level: Option<DynamicLevel>| -> Option<DynamicLevel> {
            let choices: [Option<DynamicLevel>; 7] = level_choices();
            let place: usize = choices
                .iter()
                .position(|choice| *choice == level)
                .unwrap_or(choices.len() - 1);
            choices[step(place, choices.len())]
        };
        match self.focus {
            DynamicsRow::Start => self.choice.start = level_step(self.choice.start),
            DynamicsRow::End => self.choice.end = level_step(self.choice.end),
            DynamicsRow::Through => {
                let place: usize = DynamicsRamp::ALL
                    .iter()
                    .position(|ramp| *ramp == self.choice.ramp)
                    .unwrap_or(0);
                self.choice.ramp = DynamicsRamp::ALL[step(place, DynamicsRamp::ALL.len())];
            }
            DynamicsRow::Over => {
                let most: usize = self.most_bars_over();
                self.choice.over_bars = step(self.choice.over_bars.clamp(1, most) - 1, most) + 1;
            }
            DynamicsRow::Accept | DynamicsRow::Remove | DynamicsRow::Cancel => {
                let place: usize = DynamicsRow::BUTTONS
                    .iter()
                    .position(|button| *button == self.focus)
                    .unwrap_or(0);
                self.focus = DynamicsRow::BUTTONS[step(place, DynamicsRow::BUTTONS.len())];
            }
        }
    }
}

/// What a key or click asks the dialog for.
enum DynamicsOutcome {
    Stay,
    Close,
    Write(BarDynamics),
}

impl Session {
    /// The dynamics dialog, while it is open.
    #[must_use]
    pub fn dynamics_dialog(&self) -> Option<&DynamicsDialog> {
        self.dynamics.as_ref()
    }

    /// Whether one of the Section Editor's dialogs is open (B T, T, B Y,
    /// Ins, the cue dialog): it takes the keys.
    #[must_use]
    pub fn section_editor_dialog_open(&self) -> bool {
        self.tempo_mark.is_some()
            || self.section_tempo.is_some()
            || self.dynamics.is_some()
            || self.meter.is_some()
            || self.line_menu.is_some()
            || self.cue_dialog.is_some()
    }

    /// B Y: the dialog for the selected bar of the selected track, holding
    /// what its dynamics line has there.
    pub(super) fn open_dynamics(&mut self) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        let bar_index: usize = self.selection.first_bar;
        let track: usize = self.selection.track;
        let Some(entry) = self.timeline.entries.get(self.selection.entry) else {
            self.say(
                MessageKind::Problem,
                String::from("Dynamics: no section is selected."),
            );
            return;
        };
        let marks: Vec<Vec<DynamicView>> = entry
            .bars
            .iter()
            .map(|bar: &BarView| {
                bar.tracks
                    .get(track)
                    .map_or_else(Vec::new, |track_bar| track_bar.dynamics.clone())
            })
            .collect();
        // This bar and the bars after it a crescendo may cover.
        let later: &[BarView] = entry.bars.get(bar_index..).unwrap_or(&[]);
        let meters: Vec<TimeSignature> = later
            .iter()
            .take(MOST_BARS_OVER)
            .map(|bar: &BarView| bar.meter)
            .collect();
        if meters.is_empty() {
            self.say(
                MessageKind::Problem,
                String::from("Dynamics: no bar is selected."),
            );
            return;
        }
        let in_effect: String = dynamics_in_effect(&marks, bar_index);
        // A crescendo the dialog wrote over several bars is shown so.
        let after: Vec<&[DynamicView]> = marks
            .iter()
            .skip(bar_index + 1)
            .take(MOST_BARS_OVER - 1)
            .map(Vec::as_slice)
            .collect();
        let lengths: Vec<u64> = later
            .iter()
            .skip(1)
            .take(MOST_BARS_OVER - 1)
            .map(|bar: &BarView| bar.length_ticks)
            .collect();
        let shown: Option<BarDynamics> =
            BarDynamics::of_marks(marks.get(bar_index).map_or(&[][..], Vec::as_slice))
                .map(|choice: BarDynamics| choice.over_bars_of(&after, &lengths));
        let opened: Result<(String, Option<String>), String> = self.with_target(|target| {
            let written: Option<String> = if shown.is_some() {
                None
            } else {
                bar_dynamics_text(target, bar_index)
            };
            Ok((target.track.name().to_string(), written))
        });
        match opened {
            Ok((track_name, written)) => {
                let dialog: DynamicsDialog = DynamicsDialog {
                    track_name,
                    bar_index,
                    meters,
                    choice: shown.unwrap_or(BarDynamics::NONE),
                    written,
                    in_effect,
                    focus: DynamicsRow::Start,
                    problem: None,
                };
                self.say(MessageKind::Done, dialog.title());
                self.dynamics = Some(dialog);
            }
            Err(why) => self.say(MessageKind::Problem, format!("Dynamics: {why}.")),
        }
    }

    /// The keys and clicks while the dialog is open. True when it is open:
    /// nothing else acts.
    pub(super) fn dynamics_takes(&mut self, command: Command) -> bool {
        let Some(mut dialog) = self.dynamics.take() else {
            return false;
        };
        let outcome: DynamicsOutcome = match command {
            Command::Cancel => DynamicsOutcome::Close,
            Command::Commit => button_outcome(&dialog, dialog.focus),
            Command::Up | Command::Down => {
                dialog.step_rows(command == Command::Down);
                DynamicsOutcome::Stay
            }
            Command::Left | Command::Right => {
                dialog.step_choice(command == Command::Right);
                DynamicsOutcome::Stay
            }
            Command::DynamicsClick(target) => match target {
                DynamicsTarget::Start(level) => {
                    dialog.choice.start = level;
                    dialog.focus = DynamicsRow::Start;
                    DynamicsOutcome::Stay
                }
                DynamicsTarget::Through(ramp) => {
                    dialog.choice.ramp = ramp;
                    dialog.focus = DynamicsRow::Through;
                    DynamicsOutcome::Stay
                }
                DynamicsTarget::End(level) => {
                    dialog.choice.end = level;
                    dialog.focus = DynamicsRow::End;
                    DynamicsOutcome::Stay
                }
                DynamicsTarget::Over(bars) => {
                    dialog.choice.over_bars = bars.clamp(1, dialog.most_bars_over());
                    dialog.focus = DynamicsRow::Over;
                    DynamicsOutcome::Stay
                }
                DynamicsTarget::Button(button) => button_outcome(&dialog, button),
            },
            _ => DynamicsOutcome::Stay,
        };
        match outcome {
            DynamicsOutcome::Stay => self.dynamics = Some(dialog),
            DynamicsOutcome::Close => {
                self.say(MessageKind::Done, String::from("Dropped; nothing changed."));
            }
            DynamicsOutcome::Write(choice) => {
                if let Err(why) = self.write_dynamics_of(&dialog, choice) {
                    dialog.problem = Some(why);
                    self.dynamics = Some(dialog);
                }
            }
        }
        true
    }

    /// Writes `choice` into the dialog's bar, and the bars after it that a
    /// crescendo or diminuendo covers.
    fn write_dynamics_of(
        &mut self,
        dialog: &DynamicsDialog,
        choice: BarDynamics,
    ) -> Result<(), String> {
        let meters: &[TimeSignature] = dialog
            .meters
            .get(..choice.bar_count())
            .ok_or_else(|| String::from("The crescendo runs past the section's end."))?;
        let words: Vec<String> = choice.bars_words(meters).map_err(|why| format!("{why}."))?;
        let what: String = format!(
            "\"{}\" bar {}: dynamics | {} |",
            dialog.track_name,
            dialog.bar_index + 1,
            words.join(" | ")
        );
        let text: String = self
            .with_target(|target| write_bars_dynamics(target, dialog.bar_index, &words))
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

/// Enter on, or a click on, `row`: a button acts; a row of choices does
/// nothing, as in F1's dialogs.
fn button_outcome(dialog: &DynamicsDialog, row: DynamicsRow) -> DynamicsOutcome {
    match row {
        DynamicsRow::Accept => DynamicsOutcome::Write(dialog.choice),
        DynamicsRow::Remove => DynamicsOutcome::Write(BarDynamics::NONE),
        DynamicsRow::Cancel => DynamicsOutcome::Close,
        DynamicsRow::Start | DynamicsRow::Through | DynamicsRow::End | DynamicsRow::Over => {
            DynamicsOutcome::Stay
        }
    }
}
