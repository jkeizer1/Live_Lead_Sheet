//! The Section Editor's note and bar editing (EFS-5.15): selecting notes, the edits of the selected line's work
//! copy, and the bar held in the editor while it is over full.
//!
//! An edit is made on the work copy of the selected line. When every bar
//! fits, the work copy is written into the song text at once, changing
//! only what changed, and is one step for Ctrl+Z. When a bar is over full
//! it is held: the staff shows the work copy, with the notes past the
//! bar's end in red, and the song text keeps the bar as it was until the
//! bar fits again. Each held step is one step for Ctrl+Z too.

use super::{Command, Mode, SelectedLine, Session, step_round};
use crate::bar_again_edit::bars_written_out_text;
use crate::cue_edit::toggle_cue_rests;
use crate::line_edit::WorkLine;
use crate::line_text::NoteSpelling;
use crate::note_edits::{
    DifferingTie, MarkKey, NoteRange, change_length, delete, fit_bar, insert_copy, length_words,
    mark_words, toggle_mark, untie_differing,
};
use crate::session::MessageKind;
use crate::session_music::{Target, spelling_for};
use crate::timeline::{EntryView, cue_work_views, work_views};
use crate::work_music::{move_notes, move_to_chord_tones, toggle_rests, work_line_of, write_work};
use vocabulary::song::{LineRole, Section, Song, Track};

pub(super) use super::bar_editing::Clip;
pub(super) use super::text_entry::TextEntry;

/// The selected line, held in the editor while a bar is over full: the
/// work copy shown on the staff, and the line as read that it is written
/// against once every bar fits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldLine {
    /// The entry and the voice track (index in the timeline's tracks).
    pub entry: usize,
    pub track: usize,
    /// Which of the track's lines: its notes or one of its cue lines.
    pub role: LineRole,
    pub section_name: String,
    original: WorkLine,
    pub work: WorkLine,
    /// Earlier work copies, for Ctrl+Z; the first is the line as read.
    history: Vec<WorkLine>,
}

/// The message while a bar is held over full, said often while editing:
/// short, with the bar and how much it is over in the message list's hints.
const HELD_WORDS: &str = "Bar is over full; X deletes extra notes.";

/// What leaving a held bar waits for while it is asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leave {
    Command(Command),
    Save,
}

impl Session {
    /// The line held in the editor while a bar is over full.
    #[must_use]
    pub fn held(&self) -> Option<&HeldLine> {
        self.held.as_ref()
    }

    /// "Bar 3 is over by a quarter note", while a bar is held.
    #[must_use]
    pub fn held_description(&self) -> Option<String> {
        let held: &HeldLine = self.held.as_ref()?;
        let bar_index: usize = held.work.first_overfull_bar()?;
        Some(format!(
            "Bar {} is over by {}",
            bar_index + 1,
            song_text::length_words::describe_length(held.work.over_ticks(bar_index)).description
        ))
    }

    /// Whether the question about leaving a held bar is open: then X cuts,
    /// U undoes the changes to the bar and Esc keeps editing.
    #[must_use]
    pub fn leave_question_open(&self) -> bool {
        self.leave.is_some()
    }

    /// Asks before saving while a bar is held. True when the song may be
    /// saved now; otherwise the question is asked and the save waits for
    /// its answer (`take_save_request`).
    pub fn request_save(&mut self) -> bool {
        if self.held.is_none() {
            return true;
        }
        self.ask_leave(Leave::Save);
        false
    }

    /// A save that waited for a held bar to be settled, once.
    pub fn take_save_request(&mut self) -> bool {
        std::mem::take(&mut self.save_requested)
    }

    /// Song text copied with Ctrl+C or Ctrl+X, for the system clipboard,
    /// once.
    pub fn take_clipboard_text(&mut self) -> Option<String> {
        self.clipboard_text.take()
    }

    /// The selected notes, as a range of the line's elements.
    pub(super) fn note_range(&self) -> NoteRange {
        NoteRange {
            first: self.selection.element.min(self.selection.last_element),
            last: self.selection.element.max(self.selection.last_element),
        }
    }

    /// Selects `range`, with the bars it covers.
    pub(super) fn select_notes(&mut self, range: NoteRange) {
        let elements: Vec<(usize, usize)> = self.track_elements();
        let bar_of = |element: usize| -> Option<usize> {
            elements
                .iter()
                .find(|(_, index)| *index == element)
                .map(|(bar, _)| *bar)
        };
        // The highest element index in the line, not the number of places:
        // a bar written `%` is one place here, but the notes it plays keep
        // their own indices in the line, so after a `%` bar the indices run
        // past the count. With no elements nothing can be selected, and 0
        // keeps the selection at the line's start.
        let last_index: usize = elements
            .iter()
            .map(|(_, element)| *element)
            .max()
            .unwrap_or(0);
        let first: usize = range.first.min(last_index);
        let last: usize = range.last.clamp(first, last_index);
        self.selection.element = first;
        self.selection.last_element = last;
        if let Some(bar) = bar_of(first) {
            self.selection.first_bar = bar;
        }
        if let Some(bar) = bar_of(last) {
            self.selection.last_bar = bar.max(self.selection.first_bar);
        }
    }

    // ---- Selecting -------------------------------------------------------

    /// Shift+Right adds the next note to the selection; Shift+Left takes
    /// the last one off.
    pub(super) fn extend_notes(&mut self, delta: isize) {
        let elements: Vec<(usize, usize)> = self.steppable_elements();
        let range: NoteRange = self.note_range();
        let Some(position) = elements
            .iter()
            .position(|(_, element)| *element == range.last)
        else {
            return;
        };
        let new_position: usize = if delta > 0 {
            (position + 1).min(elements.len() - 1)
        } else {
            position.saturating_sub(1)
        };
        let (last_bar, last): (usize, usize) = elements[new_position];
        let last: usize = last.max(range.first);
        if self.covers_undrawn_bars(self.selection.first_bar, last_bar) {
            self.say_selection_stops_at_repeat();
            return;
        }
        self.select_notes(NoteRange {
            first: range.first,
            last,
        });
    }

    /// A selection may not reach past a repeat group into the bars after
    /// it: it would take in the group's later times through, not drawn.
    fn say_selection_stops_at_repeat(&mut self) {
        self.say(
            MessageKind::Problem,
            String::from(
                "The selection stops at the repeat sign. Select the bars after it on their own.",
            ),
        );
    }

    /// Alt+Shift+Right adds the next bar to the selection; Alt+Shift+Left
    /// takes the last bar off.
    pub(super) fn extend_note_bars(&mut self, delta: isize) {
        let elements: Vec<(usize, usize)> = self.track_elements();
        let bars: Vec<usize> = self.steppable_bars();
        let Some(last_bar) = bars
            .iter()
            .position(|bar: &usize| *bar == self.selection.last_bar)
            .and_then(|position: usize| position.checked_add_signed(delta))
            .and_then(|position: usize| bars.get(position).copied())
            .filter(|bar: &usize| *bar >= self.selection.first_bar)
        else {
            return;
        };
        if self.covers_undrawn_bars(self.selection.first_bar, last_bar) {
            self.say_selection_stops_at_repeat();
            return;
        }
        let Some(first_of_first_bar) = elements
            .iter()
            .find(|(bar, _)| *bar == self.selection.first_bar)
            .map(|(_, element)| *element)
        else {
            return;
        };
        let last: usize = elements
            .iter()
            .filter(|(bar, _)| *bar == last_bar)
            .map(|(_, element)| *element)
            .max()
            .unwrap_or(first_of_first_bar);
        self.select_notes(NoteRange {
            first: first_of_first_bar,
            last,
        });
        self.selection.last_bar = last_bar;
        self.refresh_preview_if_browsing();
    }

    /// Alt+Left and Alt+Right: the first note of the previous or next bar,
    /// round the section.
    pub(super) fn step_note_bar(&mut self, delta: isize) {
        let elements: Vec<(usize, usize)> = self.track_elements();
        let bars: Vec<usize> = self.steppable_bars();
        let Some(new_bar) = step_round(&bars, self.selection.first_bar, delta) else {
            return;
        };
        if let Some((_, element)) = elements.iter().find(|(bar, _)| *bar == new_bar) {
            self.select_notes(NoteRange::one(*element));
        } else {
            self.selection.first_bar = new_bar;
            self.selection.last_bar = new_bar;
        }
    }

    /// Home, End: the first or last note of the bar; with Ctrl, of the
    /// section.
    pub(super) fn note_edge(&mut self, end: bool, section: bool) {
        let elements: Vec<(usize, usize)> = self.steppable_elements();
        let in_scope: Vec<usize> = elements
            .iter()
            .filter(|(bar, _)| section || *bar == self.selection.first_bar)
            .map(|(_, element)| *element)
            .collect();
        let chosen: Option<&usize> = if end {
            in_scope.last()
        } else {
            in_scope.first()
        };
        if let Some(element) = chosen {
            self.select_notes(NoteRange::one(*element));
        }
    }

    // ---- Editing ---------------------------------------------------------

    /// On a cue line the note and bar keys work as on any line
    /// (`Cue_Spec.md`, section 6). R makes a rest a cue and a cue a rest;
    /// keys that change pitches or marks are refused. Those two are carried
    /// out here, and true; the rest are left to the caller.
    fn cue_line_takes(&mut self, command: Command) -> bool {
        if self.mode != Mode::SectionEditor || self.selected_cue_line().is_none() {
            return false;
        }
        match command {
            Command::ToggleRest => {
                self.edit_notes("Rests and cues changed over", |target, work, range| {
                    toggle_cue_rests(target.song.cue_definitions(), work, range).map(|_| range)
                });
            }
            Command::Mark(_)
            | Command::Move(_)
            | Command::ChordTone(_)
            | Command::OctaveAnnotation
            | Command::BarAgain => {
                self.say(
                    MessageKind::Problem,
                    String::from("A cue line has no pitches or marks. That key changes notes."),
                );
            }
            _ => return false,
        }
        true
    }

    /// An edit of notes or bars outside the Section Editor, or there while
    /// a line other than notes is selected: refused, saying why (true).
    fn note_command_refused(&mut self, command: Command) -> bool {
        if self.mode != Mode::SectionEditor
            && !matches!(command, Command::HeldCut | Command::HeldUndo)
        {
            self.say(
                MessageKind::Problem,
                String::from("Notes and bars are edited in F3 Section Editor."),
            );
            return true;
        }
        // B Y changes the dynamics line, so it works with that line selected.
        if command == Command::OpenDynamics && self.selection.line == SelectedLine::Dynamics {
            return false;
        }
        self.refused_off_the_notes()
    }

    /// The Section Editor's edits of notes and bars.
    pub(super) fn note_command(&mut self, command: Command) {
        self.drop_preview();
        if self.cue_line_takes(command) || self.note_command_refused(command) {
            return;
        }
        if self.selected_cue_line().is_none()
            && let Some(bar_index) = self.selected_bar_again()
        {
            match command {
                // R writes the bar out, so its notes can be edited.
                Command::ToggleRest => {
                    let first: usize = self.selection.first_bar;
                    let last: usize = self.selection.last_bar;
                    self.bars_text_edit("Bar written out", |target| {
                        bars_written_out_text(target, first, last)
                    });
                    return;
                }
                Command::Length(_)
                | Command::InsertNote { .. }
                | Command::DeleteNotes { .. }
                | Command::Mark(_)
                | Command::Move(_)
                | Command::ChordTone(_)
                | Command::OctaveAnnotation
                | Command::CutNotes
                | Command::PasteNotes
                | Command::WrapFunction
                | Command::EditAsText => {
                    self.say(
                        MessageKind::Problem,
                        format!(
                            "Bar {} plays the bar before. Press R to write it out.",
                            bar_index + 1
                        ),
                    );
                    return;
                }
                _ => {}
            }
        }
        match command {
            Command::Length(key) => self.edit_notes(
                &format!("Selected notes {}", length_words(key)),
                |_, work, range| change_length(work, range, key).map(|()| range),
            ),
            Command::InsertNote { before } => self.edit_notes(
                "Note inserted, a copy of the one selected",
                |_, work, range| {
                    let at: usize = if before { range.first } else { range.last };
                    insert_copy(work, at, before).map(NoteRange::one)
                },
            ),
            Command::DeleteNotes { backspace } => {
                // A function goes whole; a note inside it takes the
                // function with it.
                if self.held.is_none() {
                    match self.whole_functions(self.note_range()) {
                        Ok(range) => self.select_notes(range),
                        Err(why) => {
                            self.say(MessageKind::Problem, format!("{why}."));
                            return;
                        }
                    }
                }
                self.edit_notes("Selected notes removed", |_, work, range| {
                    delete(work, range, backspace).map(NoteRange::one)
                });
            }
            Command::Mark(mark) => self.edit_notes(
                &format!("{} on the selected notes", mark_words(mark)),
                |target, work, range| mark_selected(target, work, range, mark),
            ),
            Command::ToggleRest => {
                self.edit_notes("Rests and notes changed over", |target, work, range| {
                    toggle_rests(target, work, range).map(|_| range)
                });
            }
            Command::Move(step) => self.edit_notes(
                &format!("Selected notes moved {}", step.describe()),
                |target, work, range| move_notes(target, work, range, step).map(|_| range),
            ),
            Command::ChordTone(steps) => {
                let direction: &str = if steps >= 0 { "up" } else { "down" };
                self.edit_notes(
                    &format!(
                        "Selected notes moved {direction} {} chord tones",
                        steps.unsigned_abs()
                    ),
                    |target, work, range| {
                        move_to_chord_tones(target, work, range, steps).map(|_| range)
                    },
                );
            }
            Command::HeldCut => self.settle_held(true),
            Command::HeldUndo => self.settle_held(false),
            other => self.bar_command(other),
        }
    }

    /// Makes `edit` on the work copy of the selected line, then writes it,
    /// or holds it while a bar is over full. `edit` returns the notes to
    /// select after it.
    pub(super) fn edit_notes(
        &mut self,
        what: &str,
        edit: impl FnOnce(&Target<'_>, &mut WorkLine, NoteRange) -> Result<NoteRange, String>,
    ) {
        let range: NoteRange = self.note_range();
        let held: Option<HeldLine> = self.held.clone().filter(|_| self.held_here());
        // A track with no line yet shows no notes to select: its rests are
        // those of the selected bar.
        let no_line_bar: Option<usize> = self
            .track_elements()
            .is_empty()
            .then_some(self.selection.first_bar);
        let result: Result<(WorkLine, WorkLine, NoteRange), String> =
            self.with_line_target(|target| {
                let (original, mut work): (WorkLine, WorkLine) = if let Some(held) = held {
                    (held.original, held.work)
                } else {
                    let work: WorkLine = work_line_of(target)?;
                    (work.clone(), work)
                };
                let count: usize = work.element_count();
                if count == 0 {
                    return Err(String::from("the line has no notes or rests here"));
                }
                let range: NoteRange = match no_line_bar {
                    Some(bar_index) => NoteRange::one(work.index_of(bar_index, 0).min(count - 1)),
                    None => NoteRange {
                        first: range.first.min(count - 1),
                        last: range.last.min(count - 1),
                    },
                };
                let selected: NoteRange = edit(target, &mut work, range)?;
                Ok((original, work, selected))
            });
        match result {
            Ok((original, work, selected)) => self.keep_work(original, work, selected, what),
            Err(why) => self.say(MessageKind::Problem, format!("{why}.")),
        }
    }

    /// Whether the line held over full is the selected line: the selected
    /// entry, track and line of the track.
    pub(super) fn held_here(&self) -> bool {
        self.held.as_ref().is_some_and(|held: &HeldLine| {
            held.entry == self.selection.entry
                && held.track == self.selection.track
                && self.selected_role().is_ok_and(|role| role == held.role)
        })
    }

    /// Writes the work copy, or holds it while a bar is over full.
    fn keep_work(&mut self, original: WorkLine, work: WorkLine, selected: NoteRange, what: &str) {
        if work.first_overfull_bar().is_some() {
            let role: LineRole = match self.selected_role() {
                Ok(role) => role,
                Err(why) => {
                    self.say(MessageKind::Problem, format!("{what}: not done. {why}."));
                    return;
                }
            };
            let mut history: Vec<WorkLine> = self
                .held
                .as_ref()
                .map_or_else(|| vec![original.clone()], |held| held.history.clone());
            if let Some(held) = &self.held {
                history.push(held.work.clone());
            }
            let section_name: String = self
                .timeline
                .entries
                .get(self.selection.entry)
                .map_or_else(String::new, |entry: &EntryView| entry.section_name.clone());
            self.held = Some(HeldLine {
                entry: self.selection.entry,
                track: self.selection.track,
                role,
                section_name,
                original,
                work,
                history,
            });
            self.rebuild_timeline();
            self.select_notes(selected);
            let held: String = self.held_description().unwrap_or_default();
            self.say_with_hints(
                MessageKind::Problem,
                String::from(HELD_WORDS),
                vec![
                    format!("{what}."),
                    format!(
                        "{held}. It is not in the song file until it fits: shorten or remove \
                         notes, or press X."
                    ),
                ],
            );
            return;
        }
        let mut work: WorkLine = work;
        match self.write_untied(&original, &mut work) {
            Ok((text, untied)) => {
                self.held = None;
                self.take_and_tell(text, what, &untied);
                self.select_notes(selected);
            }
            Err(why) => self.say(MessageKind::Problem, format!("{what}: not done. {why}.")),
        }
    }

    /// The song text with the work copy written back, after every tie
    /// between two notes that differ is taken off (an edit to either note
    /// can leave one), and a sentence for each tie taken off.
    fn write_untied(
        &self,
        original: &WorkLine,
        work: &mut WorkLine,
    ) -> Result<(String, Vec<String>), String> {
        let untied: Vec<DifferingTie> = untie_differing(work);
        let work: &WorkLine = work;
        self.with_line_target(|target| {
            let text: String = write_work(target, original, work)?;
            let spelling = spelling_for(target.section, target.track);
            let told: Vec<String> = untied
                .iter()
                .map(|tie: &DifferingTie| {
                    Ok(format!(
                        "Tie in bar {} taken off: {}",
                        tie.bar_index + 1,
                        tie.differ_words(spelling)?
                    ))
                })
                .collect::<Result<Vec<String>, String>>()?;
            Ok((text, told))
        })
    }

    /// Ctrl+Z while a bar is held: the work copy before the last step.
    pub(super) fn undo_held(&mut self) {
        let Some(held) = self.held.as_mut() else {
            return;
        };
        let Some(previous) = held.history.pop() else {
            return;
        };
        let back_to_file: bool = previous == held.original;
        held.work = previous;
        if back_to_file {
            self.held = None;
        }
        self.rebuild_timeline();
        self.clamp_selection();
        self.select_notes(self.note_range());
        self.say(
            MessageKind::Done,
            String::from("Undone: the last change to the held bar."),
        );
    }

    /// Puts the held line's work copy on the timeline, in place of the line
    /// as read.
    pub(super) fn show_held(&mut self) {
        let Some(held) = &self.held else {
            return;
        };
        let Some(section) = self.section_of_entry(held.entry) else {
            return;
        };
        let Some(track) = self.voice_track(held.track) else {
            return;
        };
        let track_index: usize = held.track;
        // A cue line held over full: its row shows the work copy.
        if let LineRole::CueLine(number) = held.role {
            let views = cue_work_views(self.document.song().cue_definitions(), &held.work);
            if let Some(entry) = self.timeline.entries.get_mut(held.entry) {
                for (bar, elements) in entry.bars.iter_mut().zip(views) {
                    if let Some(line) = bar.tracks.get_mut(track_index).and_then(|track_bar| {
                        track_bar
                            .cue_lines
                            .iter_mut()
                            .find(|line| line.number == number.value())
                    }) {
                        line.elements = elements;
                    }
                }
            }
            return;
        }
        let views = work_views(
            section,
            track,
            self.document.song().numeral_standard(),
            &held.work,
        );
        if let Some(entry) = self.timeline.entries.get_mut(held.entry) {
            for (bar, elements) in entry.bars.iter_mut().zip(views) {
                if let Some(track_bar) = bar.tracks.get_mut(track_index) {
                    track_bar.has_line = true;
                    track_bar.elements = elements;
                }
            }
        }
    }

    /// The section as entry `entry` of the shown timeline plays it; the
    /// section as composed, while one is shown.
    pub(super) fn section_of_entry(&self, entry: usize) -> Option<&Section> {
        self.section_of_entry_in(self.document.song(), entry)
    }

    /// The same section in `song`, a song read from an edited text whose
    /// composition is still the shown timeline's (F2 moves several lines
    /// one after another, reading the text again between them).
    pub(super) fn section_of_entry_in<'song>(
        &self,
        song: &'song Song,
        entry: usize,
    ) -> Option<&'song Section> {
        if let Some(name) = self.composed_section() {
            return song.composed_section(name);
        }
        let view: &EntryView = self.timeline.entries.get(entry)?;
        let playing_before: usize = self.timeline.entries[..entry]
            .iter()
            .filter(|entry: &&EntryView| !entry.muted)
            .count();
        let sections: &'song [Section] = song.sections();
        if view.muted {
            sections
                .iter()
                .find(|section: &&Section| section.name() == view.section_name)
        } else {
            sections.get(playing_before)
        }
    }

    /// The voice track at `index` among the song's voice tracks.
    pub(super) fn voice_track(&self, index: usize) -> Option<&Track> {
        self.document
            .song()
            .tracks()
            .iter()
            .filter(|track: &&Track| {
                matches!(track.kind(), vocabulary::song::TrackKind::Voice { .. })
            })
            .nth(index)
    }

    // ---- Leaving a held bar ------------------------------------------------

    /// Whether `command` leaves the held line (another section, track or
    /// mode).
    fn leaves_held(&self, command: Command) -> bool {
        let Some(held) = &self.held else {
            return false;
        };
        match command {
            Command::SetMode(mode) => mode != Mode::SectionEditor,
            Command::SelectTrack(track) => track != held.track,
            Command::Up | Command::Down => self.pane == super::Pane::Main,
            Command::SelectElement { entry, track, .. } => {
                entry != held.entry || track != held.track
            }
            Command::SelectBar { entry, .. } => entry != held.entry,
            Command::StepSection(_)
            | Command::SelectEntry(_)
            | Command::Arrange(_)
            | Command::ArrangeClick { .. }
            | Command::AskDeleteSection
            | Command::KeyBySemitones(_)
            | Command::KeyByFifths(_)
            | Command::ConvertLineForm
            | Command::BassFromRoots
            | Command::Commit
            | Command::Redo
            | Command::NewSectionFromProgression => true,
            _ => false,
        }
    }

    fn ask_leave(&mut self, leave: Leave) {
        self.leave = Some(leave);
        let held: String = self.held_description().unwrap_or_default();
        self.say_with_hints(
            MessageKind::Problem,
            format!("{HELD_WORDS} U undoes the changes to the bar, Esc keeps editing."),
            vec![format!("{held}.")],
        );
    }

    /// Takes `command` first when a held bar is asked about, or would be
    /// left, or a chooser or text entry is open. True when it was taken.
    pub(super) fn held_or_entry_takes(&mut self, command: Command) -> bool {
        if self.tempo_mark.is_some() {
            return self.tempo_mark_takes(command);
        }
        if self.section_tempo.is_some() {
            return self.section_tempo_takes(command);
        }
        if self.dynamics.is_some() {
            return self.dynamics_takes(command);
        }
        if self.meter.is_some() {
            return self.meter_takes(command);
        }
        if self.line_menu.is_some() {
            return self.line_menu_takes(command);
        }
        if self.cue_dialog.is_some() {
            return self.cue_dialog_takes(command);
        }
        if self.entry.is_some() {
            return self.entry_takes(command);
        }
        if self.leave.is_some() {
            match command {
                Command::HeldCut | Command::HeldUndo => return false,
                Command::Cancel => {
                    self.leave = None;
                    self.say(
                        MessageKind::Done,
                        String::from("Still editing the held bar."),
                    );
                }
                _ => self.ask_leave(self.leave.unwrap_or(Leave::Save)),
            }
            return true;
        }
        if self.leaves_held(command) {
            self.ask_leave(Leave::Command(command));
            return true;
        }
        false
    }

    /// X or U, asked when leaving a held bar: the notes past the end of
    /// each over full bar cut off, or each over full bar back as read. Then
    /// what was waiting is done.
    fn settle_held(&mut self, cut: bool) {
        let Some(held) = self.held.clone() else {
            self.leave = None;
            return;
        };
        let mut work: WorkLine = held.work.clone();
        for bar_index in 0..work.bars.len() {
            if work.over_ticks(bar_index) == 0 {
                continue;
            }
            if cut {
                let length_ticks: u64 = work.bar_lengths_ticks[bar_index];
                let mut start_ticks: u64 = 0;
                let mut kept = Vec::new();
                for mut element in work.bars[bar_index].drain(..) {
                    let end_ticks: u64 = start_ticks + element.written.length_ticks;
                    if end_ticks <= length_ticks {
                        kept.push(element);
                    } else if start_ticks < length_ticks
                        && note_spelling::note_value::NoteValue::from_ticks(
                            length_ticks - start_ticks,
                        )
                        .is_some()
                    {
                        // A note across the end keeps what fits, when that
                        // is a value of its own.
                        element.written.length_ticks = length_ticks - start_ticks;
                        element.written.tied_to_next = false;
                        kept.push(element);
                    }
                    start_ticks = end_ticks;
                }
                work.bars[bar_index] = kept;
                if let Err(why) = fit_bar(&mut work, bar_index, None) {
                    self.say(MessageKind::Problem, format!("{why}."));
                    return;
                }
            } else {
                work.bars[bar_index].clone_from(&held.original.bars[bar_index]);
            }
        }
        crate::note_edits::clear_broken_ties(&mut work);
        let leave: Option<Leave> = self.leave.take();
        let what: &str = if cut {
            "Notes past the bar's end cut"
        } else {
            "Changes to the over full bar undone"
        };
        if work == held.original {
            self.held = None;
            self.rebuild_timeline();
            self.clamp_selection();
            self.say(MessageKind::Done, format!("{what}."));
        } else {
            match self.write_untied(&held.original, &mut work) {
                Ok((text, untied)) => {
                    self.held = None;
                    self.take_and_tell(text, what, &untied);
                }
                Err(why) => {
                    self.say(MessageKind::Problem, format!("{what}: not done. {why}."));
                    return;
                }
            }
        }
        self.clamp_selection();
        self.select_notes(self.note_range());
        match leave {
            Some(Leave::Command(command)) => self.handle(command),
            Some(Leave::Save) => self.save_requested = true,
            None => {}
        }
    }
}

/// A mark key on the selected notes of the target's line; the notes stay
/// selected. The target's spelling words a refused tie as the line writes
/// its notes.
fn mark_selected(
    target: &Target<'_>,
    work: &mut WorkLine,
    range: NoteRange,
    mark: MarkKey,
) -> Result<NoteRange, String> {
    let spelling: NoteSpelling = spelling_for(target.section, target.track);
    toggle_mark(work, range, mark, spelling).map(|()| range)
}
