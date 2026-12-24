//! Ins and Shift+Delete in the Section Editor (EFS-5.14): adding the next
//! cue line of the selected voice track from a short menu, and removing the
//! selected cue line after asking. ↑ and ↓ select the lines: each voice
//! track's notes, then its cue lines.

use super::{Command, HiddenLine, MessageKind, Mode, SelectedLine, Session, TrackLine};
use crate::section_lines::{
    CueLine, add_cue_line, cue_bars_as_played, cue_lines, neighbour_cue_line, next_cue_line,
    remove_cue_line, swap_cue_line_numbers,
};
use crate::session_music::Step;
use crate::song_settings::move_voice_track;
use crate::song_source::LineSource;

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
            SelectedLine::Notes | SelectedLine::Dynamics => None,
            SelectedLine::Cue(place) => self.section_cue_lines().get(place).cloned(),
        }
    }

    /// Whether voice track `track_name` has a dynamics line in the shown
    /// section.
    fn section_has_dynamics(&self, track_name: &str) -> bool {
        self.shown_section_name()
            .and_then(|name: String| self.document.source().section(&name).cloned())
            .is_some_and(|section| {
                section
                    .lines
                    .iter()
                    .any(|line: &LineSource| line.track_name == track_name && line.dynamics)
            })
    }

    /// The Section Editor's lines in order, as (voice track, line), as the
    /// screen draws them: each voice track's notes, its dynamics line, then
    /// its cue lines, line 1 first (`Cue_Spec.md`, section 5).
    fn line_rows(&self) -> Vec<(usize, SelectedLine)> {
        let cue_lines: Vec<CueLine> = self.section_cue_lines();
        let mut rows: Vec<(usize, SelectedLine)> = Vec::new();
        for (track, view) in self.timeline.tracks.iter().enumerate() {
            rows.push((track, SelectedLine::Notes));
            if self.section_has_dynamics(&view.name) {
                rows.push((track, SelectedLine::Dynamics));
            }
            rows.extend(
                cue_lines
                    .iter()
                    .enumerate()
                    .filter(|(_, line): &(usize, &CueLine)| line.track_name == view.name)
                    .map(|(place, _): (usize, &CueLine)| (track, SelectedLine::Cue(place))),
            );
        }
        rows
    }

    /// ↑ or ↓ in the Section Editor: the line before or after the selected
    /// one, stopping at the first and last.
    pub(super) fn step_line(&mut self, delta: isize) {
        let rows: Vec<(usize, SelectedLine)> = self.line_rows();
        let here: usize = rows
            .iter()
            .position(|(track, line): &(usize, SelectedLine)| match line {
                SelectedLine::Cue(_) => *line == self.selection.line,
                SelectedLine::Notes | SelectedLine::Dynamics => {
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
        // The element at the same place on the new line is selected.
        let start: (usize, u64) = self.selected_start();
        if track != self.selection.track {
            self.handle(Command::SelectTrack(track));
        }
        self.selection.line = line;
        self.select_element_at(start);
    }

    /// A key that edits notes or bars, while the dynamics line is selected:
    /// refused, saying how to reach the notes. A cue line takes them.
    pub(super) fn refused_off_the_notes(&mut self) -> bool {
        if self.mode != Mode::SectionEditor || self.selection.line != SelectedLine::Dynamics {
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
            Command::ToggleLineHidden if self.mode == Mode::SectionEditor => {
                self.line_delete_asked = None;
                self.toggle_line_hidden();
            }
            Command::SelectLineItself if self.mode == Mode::SectionEditor => {
                self.line_delete_asked = None;
                self.select_line_itself();
            }
            Command::SelectCueElement {
                entry,
                bar,
                track,
                place,
                element,
            } if self.mode == Mode::SectionEditor => {
                self.line_delete_asked = None;
                // As a click on a note: the bar held over full is asked
                // about before it is left.
                self.handle(Command::SelectBar { entry, bar });
                if track != self.selection.track || self.selection.line != SelectedLine::Notes {
                    self.handle(Command::SelectTrack(track));
                }
                if place < self.section_cue_lines().len() {
                    self.selection.line = SelectedLine::Cue(place);
                    self.selection.line_itself = false;
                    self.select_notes(crate::note_edits::NoteRange::one(element));
                }
            }
            Command::SelectLine { track, line } if self.mode == Mode::SectionEditor => {
                self.line_delete_asked = None;
                // Through SelectTrack, so a bar held over full is asked
                // about before it is left.
                let start: (usize, u64) = self.selected_start();
                if track != self.selection.track || self.selection.line != SelectedLine::Notes {
                    self.handle(Command::SelectTrack(track));
                }
                if self.line_rows().contains(&(track, line)) {
                    self.selection.line = line;
                    self.select_element_at(start);
                }
                self.select_line_itself();
            }
            // With the line itself selected, Alt+↑ or Alt+↓ move it, and ←
            // or → return to the notes (EFS-5.14).
            Command::Move(Step::Octave(octaves))
                if self.mode == Mode::SectionEditor && self.selection.line_itself =>
            {
                self.line_delete_asked = None;
                self.move_selected_line(octaves > 0);
            }
            Command::Left | Command::Right
                if self.mode == Mode::SectionEditor && self.selection.line_itself =>
            {
                self.line_delete_asked = None;
                self.selection.line_itself = false;
                self.say(MessageKind::Done, String::from("Notes selected."));
            }
            // Enter on a cue line's element: the Cue Apply Dialog. In the
            // library pane Enter applies the library row instead.
            Command::Commit
                if self.mode == Mode::SectionEditor
                    && self.pane == super::Pane::Main
                    && self.selected_cue_line().is_some() =>
            {
                self.line_delete_asked = None;
                self.open_cue_dialog();
            }
            Command::ApplyCue if self.mode == Mode::SectionEditor => {
                self.line_delete_asked = None;
                self.apply_cue_key();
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
        // A cue line belongs to a voice track: the selected cue line's track,
        // or the selected voice track (`Cue_Spec.md`, section 6).
        let track_name: Option<String> = match self.selected_cue_line() {
            Some(line) => Some(line.track_name),
            None => self
                .timeline
                .tracks
                .get(self.selection.track)
                .map(|view| view.name.clone()),
        };
        let Some(track_name) = track_name else {
            self.say(
                MessageKind::Problem,
                String::from("No voice track is selected. Select one: Up or Down."),
            );
            return;
        };
        let line: CueLine = match next_cue_line(self.document.source(), &section_name, &track_name)
        {
            Ok(line) => line,
            Err(why) => {
                self.say(MessageKind::Problem, format!("Nothing to insert: {why}."));
                return;
            }
        };
        let menu: LineMenu = LineMenu {
            section_name,
            lines: vec![line],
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
        let what: String = format!("Inserted {}", line.label());
        let text: Result<String, String> = self.with_target(|target| add_cue_line(target, line));
        let text: String = match text {
            Ok(text) => text,
            Err(why) => {
                self.say(MessageKind::Problem, format!("{what}: not done. {why}."));
                return;
            }
        };
        let start: (usize, u64) = self.selected_start();
        match self.document.replace(text, &what) {
            Ok(()) => {
                self.after_document_change();
                if let Some(place) = self
                    .section_cue_lines()
                    .iter()
                    .position(|cue: &CueLine| cue == line)
                {
                    self.selection.line = SelectedLine::Cue(place);
                    self.select_element_at(start);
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
        if self.selection.line == SelectedLine::Dynamics {
            // A dynamics line is made and changed with B Y (EFS-5.14).
            self.say(
                MessageKind::Problem,
                String::from("A dynamics line is changed with B Y, not deleted."),
            );
            return;
        }
        let Some(line) = self.selected_cue_line() else {
            self.refuse_deleting_notes(&section_name);
            return;
        };
        if self.line_delete_asked.as_ref() != Some(&line) {
            self.say(
                MessageKind::Done,
                format!(
                    "Delete {}? Press Shift+Delete again to delete it; any other key keeps \
                     it.",
                    line.label()
                ),
            );
            self.line_delete_asked = Some(line);
            return;
        }
        self.line_delete_asked = None;
        let what: String = format!("Deleted {}", line.label());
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
        let start: (usize, u64) = self.selected_start();
        match self.document.replace(text, &what) {
            Ok(()) => {
                self.after_document_change();
                self.selection.line = SelectedLine::Notes;
                self.select_element_at(start);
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
                        Some(&line.track_name) == track_name.as_ref() && line.is_notes()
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

    /// The selected line, by its track and which of its lines it is.
    fn selected_line_key(&self) -> Option<HiddenLine> {
        if let Some(line) = self.selected_cue_line() {
            return Some(HiddenLine {
                track_name: line.track_name,
                line: TrackLine::Cue(line.number),
            });
        }
        let line: TrackLine = match self.selection.line {
            SelectedLine::Dynamics => TrackLine::Dynamics,
            SelectedLine::Notes | SelectedLine::Cue(_) => TrackLine::Notes,
        };
        self.timeline
            .tracks
            .get(self.selection.track)
            .map(|view| HiddenLine {
                track_name: view.name.clone(),
                line,
            })
    }

    /// How a line is named in messages: `"Keys"`, `"Keys" dynamics`,
    /// `"Keys" cue line 2`.
    fn line_words(line: &HiddenLine) -> String {
        match line.line {
            TrackLine::Notes => format!("\"{}\"", line.track_name),
            TrackLine::Dynamics => format!("\"{}\" dynamics", line.track_name),
            TrackLine::Cue(number) => format!("\"{}\" cue line {number}", line.track_name),
        }
    }

    /// Whether line `line` of `track_name` is hidden with H (EFS-1.5).
    #[must_use]
    pub fn is_line_hidden(&self, track_name: &str, line: TrackLine) -> bool {
        self.hidden_lines.contains(&HiddenLine {
            track_name: track_name.to_string(),
            line,
        })
    }

    /// H: the selected line hidden, or shown again (EFS-1.5). Hiding changes
    /// the screen only: the line still plays, and nothing is written to the
    /// song.
    fn toggle_line_hidden(&mut self) {
        let Some(line) = self.selected_line_key() else {
            self.say(MessageKind::Problem, String::from("No line is selected."));
            return;
        };
        let words: String = Self::line_words(&line);
        let text: String = if self.hidden_lines.remove(&line) {
            format!("{words} shown.")
        } else {
            self.hidden_lines.insert(line);
            format!("{words} hidden; it still plays. Press H to show it.")
        };
        self.say(MessageKind::Done, text);
    }

    /// Alt+Home: the selected line itself selected, not a note; on a notes
    /// line, the track (EFS-5.14).
    fn select_line_itself(&mut self) {
        let Some(line) = self.selected_line_key() else {
            self.say(MessageKind::Problem, String::from("No line is selected."));
            return;
        };
        self.selection.line_itself = true;
        let words: String = Self::line_words(&line);
        let text: String = match line.line {
            TrackLine::Notes => format!(
                "{words} selected. Alt+Up or Alt+Down moves the track; Left or Right returns to \
                 the notes."
            ),
            TrackLine::Cue(_) => format!(
                "{words} selected. Alt+Up or Alt+Down moves the cue line; Left or Right returns \
                 to the notes."
            ),
            // A dynamics line moves with its track only.
            TrackLine::Dynamics => {
                format!("{words} selected. Left or Right returns to the notes.")
            }
        };
        self.say(MessageKind::Done, text);
    }

    /// Alt+↑ or Alt+↓ with the line itself selected: a track moves among
    /// the voice tracks, with its dynamics and cue lines; a cue line moves
    /// among its track's cue lines in the section, which swaps their
    /// numbers (EFS-5.14). Both are edits, undone with U.
    fn move_selected_line(&mut self, up: bool) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        let direction: &str = if up { "up" } else { "down" };
        if self.selection.line == SelectedLine::Dynamics {
            self.say(
                MessageKind::Problem,
                String::from(
                    "A dynamics line moves with its track. Select the track's notes, then \
                     Alt+Home.",
                ),
            );
            return;
        }
        if let Some(line) = self.selected_cue_line() {
            self.move_cue_line(&line, up, direction);
            return;
        }
        let Some(track_name) = self
            .timeline
            .tracks
            .get(self.selection.track)
            .map(|view| view.name.clone())
        else {
            self.say(MessageKind::Problem, String::from("No track is selected."));
            return;
        };
        let moved: bool = self.edit_text(
            &format!("\"{track_name}\" moved {direction}"),
            &format!("\"{track_name}\" not moved"),
            |text, _, song| move_voice_track(text, song, &track_name, up),
        );
        if moved
            && let Some(place) = self
                .timeline
                .tracks
                .iter()
                .position(|view| view.name == track_name)
        {
            self.selection.track = place;
            self.selection.line = SelectedLine::Notes;
            self.selection.line_itself = true;
        }
    }

    /// A cue line swapped with the one above or below it among its track's
    /// cue lines in the shown section; it stays selected, and a hidden one
    /// stays hidden.
    fn move_cue_line(&mut self, line: &CueLine, up: bool, direction: &str) {
        let Some(section_name) = self.shown_section_name() else {
            self.say(
                MessageKind::Problem,
                String::from("No section is selected."),
            );
            return;
        };
        let what: String = format!("{} moved {direction}", line.label());
        let other: CueLine =
            match neighbour_cue_line(self.document.source(), &section_name, line, up) {
                Ok(other) => other,
                Err(why) => {
                    self.say(MessageKind::Problem, format!("{what}: not done. {why}."));
                    return;
                }
            };
        let moved: bool = self.edit_text(&what, &format!("{} not moved", line.label()), {
            let (line, other) = (line.clone(), other.clone());
            move |text, source, _| {
                swap_cue_line_numbers(text, source, &section_name, (&line, &other))
            }
        });
        if !moved {
            return;
        }
        // The hidden lines follow their numbers.
        let key = |number: u8| HiddenLine {
            track_name: line.track_name.clone(),
            line: TrackLine::Cue(number),
        };
        let line_hidden: bool = self.hidden_lines.remove(&key(line.number));
        let other_hidden: bool = self.hidden_lines.remove(&key(other.number));
        if line_hidden {
            self.hidden_lines.insert(key(other.number));
        }
        if other_hidden {
            self.hidden_lines.insert(key(line.number));
        }
        let moved_line: CueLine = CueLine {
            track_name: line.track_name.clone(),
            number: other.number,
        };
        if let Some(place) = self
            .section_cue_lines()
            .iter()
            .position(|cue: &CueLine| *cue == moved_line)
        {
            self.selection.line = SelectedLine::Cue(place);
            self.selection.line_itself = true;
        }
    }
}
