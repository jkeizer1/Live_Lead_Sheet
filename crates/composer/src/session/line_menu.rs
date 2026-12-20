//! Ins and Shift+Delete in the Section Editor (EFS-5.14): adding a cue line to
//! the section from a short menu, and removing the selected one after
//! asking. ↑ and ↓ select the lines: the section's cue lines, then each
//! voice track's notes.

use super::{Command, MessageKind, Mode, SelectedLine, Session};
use crate::section_lines::{
    CueLine, add_cue_line, cue_bars_as_played, cue_lines, cue_lines_to_add, remove_cue_line,
};
use crate::song_source::LineSource;
use vocabulary::song::TrackKind;

/// The menu Ins opens: the cue lines the section can take, and the one
/// under the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineMenu {
    pub section_name: String,
    pub lines: Vec<CueLine>,
    pub focus: usize,
}

impl LineMenu {
    /// The title: `Insert a line in "Verse"`.
    #[must_use]
    pub fn title(&self) -> String {
        format!("Insert a line in \"{}\"", self.section_name)
    }
}

impl Session {
    /// The menu of lines Ins can add, while it is open.
    #[must_use]
    pub fn line_menu(&self) -> Option<&LineMenu> {
        self.line_menu.as_ref()
    }

    /// The name of the section the Section Editor shows.
    pub(super) fn shown_section_name(&self) -> Option<String> {
        self.selected_section()
            .map(|section| section.name().to_string())
    }

    /// The cue lines of the section the Section Editor shows, in the order
    /// of the song's tracks.
    #[must_use]
    pub fn section_cue_lines(&self) -> Vec<CueLine> {
        self.shown_section_name()
            .map_or_else(Vec::new, |name: String| {
                cue_lines(self.document.song(), self.document.source(), &name)
            })
    }

    /// What a cue line's row shows for each bar of the shown section as
    /// played (`section_lines::cue_bars_as_played`).
    ///
    /// # Errors
    ///
    /// When no section is shown, or the line's bars cannot be read.
    pub fn section_cue_bars(&self, line: &CueLine) -> Result<Vec<String>, String> {
        let section_name: String = self
            .shown_section_name()
            .ok_or_else(|| String::from("no section is selected"))?;
        cue_bars_as_played(
            self.document.text(),
            self.document.source(),
            &section_name,
            line,
        )
    }

    /// The selected line when it is a cue line.
    #[must_use]
    pub fn selected_cue_line(&self) -> Option<CueLine> {
        match self.selection.line {
            SelectedLine::Notes => None,
            SelectedLine::Cue(place) => self.section_cue_lines().get(place).cloned(),
        }
    }

    /// The Section Editor's lines in order, as (voice track, line): the cue
    /// lines first (their track is the selected one), then each voice
    /// track's notes.
    fn line_rows(&self) -> Vec<(usize, SelectedLine)> {
        (0..self.section_cue_lines().len())
            .map(|place: usize| (self.selection.track, SelectedLine::Cue(place)))
            .chain((0..self.timeline.tracks.len()).map(|track: usize| (track, SelectedLine::Notes)))
            .collect()
    }

    /// ↑ or ↓ in the Section Editor: the line before or after the selected
    /// one, stopping at the first and last.
    pub(super) fn step_line(&mut self, delta: isize) {
        let rows: Vec<(usize, SelectedLine)> = self.line_rows();
        let here: usize = rows
            .iter()
            .position(|(track, line): &(usize, SelectedLine)| match line {
                SelectedLine::Cue(_) => *line == self.selection.line,
                SelectedLine::Notes => {
                    *track == self.selection.track && *line == self.selection.line
                }
            })
            .or_else(|| {
                rows.iter().position(|(track, line)| {
                    *track == self.selection.track && *line == SelectedLine::Notes
                })
            })
            .unwrap_or(0);
        let Some(&(track, line)) = here
            .checked_add_signed(delta)
            .and_then(|next: usize| rows.get(next))
        else {
            return;
        };
        if track != self.selection.track {
            self.handle(Command::SelectTrack(track));
        }
        self.selection.line = line;
    }

    /// A key that edits notes or bars, while a cue line is selected:
    /// refused, saying how to reach the notes.
    pub(super) fn refused_off_the_notes(&mut self) -> bool {
        if self.mode != Mode::SectionEditor || self.selected_cue_line().is_none() {
            return false;
        }
        self.say(
            MessageKind::Problem,
            String::from("That key edits notes. Select a line of notes first: Up or Down."),
        );
        true
    }

    /// Ins and Shift+Delete: carried out, and true. Any other command
    /// forgets the line Shift+Delete asked about, and is left to the caller
    /// (false).
    pub(super) fn line_command(&mut self, command: Command) -> bool {
        match command {
            Command::OpenLineMenu => self.open_line_menu(),
            Command::DeleteLine => self.delete_line(),
            // Enter on a cue line's bar: the cue dialog.
            Command::Commit
                if self.mode == Mode::SectionEditor && self.selected_cue_line().is_some() =>
            {
                self.line_delete_asked = None;
                self.open_cue_dialog();
            }
            _ => {
                self.line_delete_asked = None;
                return false;
            }
        }
        true
    }

    /// Ins: the menu of cue lines the section can take.
    fn open_line_menu(&mut self) {
        if self.mode != Mode::SectionEditor {
            return;
        }
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        let Some(section_name) = self.shown_section_name() else {
            self.say(
                MessageKind::Problem,
                String::from("No section is selected."),
            );
            return;
        };
        let lines: Vec<CueLine> =
            cue_lines_to_add(self.document.song(), self.document.source(), &section_name);
        if lines.is_empty() {
            // A section's cue line belongs to a cue control track, which the
            // song must have first.
            let has_cue_track: bool = self
                .document
                .song()
                .tracks()
                .iter()
                .any(|track| matches!(track.kind(), TrackKind::CueControl));
            let why: String = if has_cue_track {
                format!("\"{section_name}\" has every line it can take. Nothing to insert.")
            } else {
                String::from(
                    "The song has no cue control track. Add one in Song Settings (F6) first.",
                )
            };
            self.say(MessageKind::Problem, why);
            return;
        }
        let menu: LineMenu = LineMenu {
            section_name,
            lines,
            focus: 0,
        };
        self.say(MessageKind::Done, menu.title());
        self.line_menu = Some(menu);
    }

    /// The keys while the menu is open: ↑ ↓ pick a line, Enter adds it, Esc
    /// closes the menu. True when it is open: nothing else acts.
    pub(super) fn line_menu_takes(&mut self, command: Command) -> bool {
        let Some(mut menu) = self.line_menu.take() else {
            return false;
        };
        match command {
            Command::Cancel => {
                self.say(MessageKind::Done, String::from("No line inserted."));
            }
            Command::Up => {
                menu.focus = menu.focus.saturating_sub(1);
                self.line_menu = Some(menu);
            }
            Command::Down => {
                menu.focus = (menu.focus + 1).min(menu.lines.len().saturating_sub(1));
                self.line_menu = Some(menu);
            }
            Command::Commit => {
                if let Some(line) = menu.lines.get(menu.focus).cloned() {
                    self.insert_line(&line);
                }
            }
            _ => self.line_menu = Some(menu),
        }
        true
    }

    /// Adds `line` to the shown section and selects it.
    fn insert_line(&mut self, line: &CueLine) {
        let what: String = format!("Inserted the {}", line.label());
        let text: Result<String, String> = self.with_target(|target| add_cue_line(target, line));
        let text: String = match text {
            Ok(text) => text,
            Err(why) => {
                self.say(MessageKind::Problem, format!("{what}: not done. {why}."));
                return;
            }
        };
        match self.document.replace(text, &what) {
            Ok(()) => {
                self.after_document_change();
                if let Some(place) = self
                    .section_cue_lines()
                    .iter()
                    .position(|cue: &CueLine| cue == line)
                {
                    self.selection.line = SelectedLine::Cue(place);
                }
                self.say(MessageKind::Done, format!("{what}."));
            }
            Err(refused) => {
                let why: String = refused.messages.join(" ");
                self.say(MessageKind::Problem, format!("{what}: not done. {why}"));
            }
        }
    }

    /// Shift+Delete: the selected cue line removed, the first press asking. A
    /// voice track's notes are not removed.
    fn delete_line(&mut self) {
        if self.mode != Mode::SectionEditor {
            return;
        }
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        let Some(section_name) = self.shown_section_name() else {
            self.say(
                MessageKind::Problem,
                String::from("No section is selected."),
            );
            return;
        };
        let Some(line) = self.selected_cue_line() else {
            self.refuse_deleting_notes(&section_name);
            return;
        };
        if self.line_delete_asked.as_ref() != Some(&line) {
            self.say(
                MessageKind::Done,
                format!(
                    "Delete the {}? Press Shift+Delete again to delete it; any other key keeps \
                     it.",
                    line.label()
                ),
            );
            self.line_delete_asked = Some(line);
            return;
        }
        self.line_delete_asked = None;
        let what: String = format!("Deleted the {}", line.label());
        let text: Result<String, String> = remove_cue_line(
            self.document.text(),
            self.document.source(),
            &section_name,
            &line,
        );
        let text: String = match text {
            Ok(text) => text,
            Err(why) => {
                self.say(MessageKind::Problem, format!("{what}: not done. {why}."));
                return;
            }
        };
        match self.document.replace(text, &what) {
            Ok(()) => {
                self.after_document_change();
                self.selection.line = SelectedLine::Notes;
                self.say(MessageKind::Done, format!("{what}."));
            }
            Err(refused) => {
                let why: String = refused.messages.join(" ");
                self.say(MessageKind::Problem, format!("{what}: not done. {why}"));
            }
        }
    }

    /// Shift+Delete on a voice track's notes: its only line is kept; its further
    /// voice layers are not edited yet.
    fn refuse_deleting_notes(&mut self, section_name: &str) {
        let track_name: Option<String> = self
            .timeline
            .tracks
            .get(self.selection.track)
            .map(|view| view.name.clone());
        let note_lines: usize = self
            .document
            .source()
            .section(section_name)
            .map_or(0, |section| {
                section
                    .lines
                    .iter()
                    .filter(|line: &&LineSource| {
                        Some(&line.track_name) == track_name.as_ref()
                            && !line.dynamics
                            && !line.sample_source
                    })
                    .count()
            });
        let message: &str = if note_lines > 1 {
            "Voice layers cannot be deleted yet."
        } else {
            "A voice track keeps one line."
        };
        self.say(MessageKind::Problem, String::from(message));
    }
}
