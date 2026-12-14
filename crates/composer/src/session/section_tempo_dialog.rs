//! T in the Section Editor: the section's own tempo, in a dialog (Editor
//! Keys Cheat Sheet, "Key T in F3: the section tempo dialog"). It edits the
//! section's `tempo` setting however the section was reached, from an entry
//! or as composed, and says what the selected entry plays, since an entry
//! with a tempo of its own, or one that follows the song's tempo, does not
//! play the section's. Nothing is written before Accept; a tempo the song
//! does not take leaves the dialog open with the reason.

use super::{Command, EntryKey, Session};
use crate::composition_edits::{set_section_tempo_words, tempo_words_from_typed};
use crate::session::MessageKind;
use crate::song_source::EntrySource;
use crate::text_field::TextField;
use crate::timeline::EntryView;

/// Where the dialog's cursor is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionTempoRow {
    Tempo,
    Accept,
    Cancel,
}

/// The section tempo dialog's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionTempoDialog {
    pub section_name: String,
    /// The section's own tempo in beats per minute; empty for none.
    pub tempo: TextField,
    /// What the selected entry plays, and whether this tempo changes it:
    /// shown in lighter grey, never edited.
    pub entry_note: String,
    pub focus: SectionTempoRow,
    /// Why the song did not take the last Accept.
    pub problem: Option<String>,
}

impl SectionTempoDialog {
    /// The title: `Tempo of section "Verse"`.
    #[must_use]
    pub fn title(&self) -> String {
        format!("Tempo of section \"{}\"", self.section_name)
    }
}

impl Session {
    /// The section tempo dialog, while it is open.
    #[must_use]
    pub fn section_tempo_dialog(&self) -> Option<&SectionTempoDialog> {
        self.section_tempo.as_ref()
    }

    /// T in F3: the dialog for the selected section's own tempo.
    pub(super) fn open_section_tempo(&mut self) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        let Some(entry) = self.timeline.entries.get(self.selection.entry) else {
            self.say(
                MessageKind::Problem,
                String::from("Section tempo: no section is selected."),
            );
            return;
        };
        let section_name: String = entry.section_name.clone();
        // A section written in beats/s shows nothing to edit in beats/min;
        // Accept writes beats/min.
        let tempo: String = entry
            .section_tempo_words
            .as_deref()
            .and_then(|words: &str| words.strip_suffix(" beats/min"))
            .unwrap_or("")
            .to_string();
        let entry_note: String = self.entry_tempo_note(entry);
        let dialog: SectionTempoDialog = SectionTempoDialog {
            section_name,
            tempo: TextField::new(&tempo),
            entry_note,
            focus: SectionTempoRow::Tempo,
            problem: None,
        };
        self.say(MessageKind::Done, dialog.title());
        self.section_tempo = Some(dialog);
    }

    /// What the selected entry plays, for the dialog's grey line.
    fn entry_tempo_note(&self, entry: &EntryView) -> String {
        if self.composed_section.is_some() {
            return String::from(
                "Shown as composed: entries that ask for the section's tempo play it",
            );
        }
        let playing: String = format!(
            "{} beats/min",
            crate::composition_edits::beats_per_minute_text(entry.milli_beats_per_minute)
        );
        let number: usize = self.selection.entry + 1;
        let written: Option<&EntrySource> = self
            .document
            .source()
            .composition
            .as_ref()
            .and_then(|composition| composition.entries.get(self.selection.entry));
        match written {
            Some(written) if written.tempo_words.is_some() => {
                format!("Entry {number} plays its own tempo, {playing}; this does not change it")
            }
            Some(written) if written.uses_section_tempo_default => {
                format!("Entry {number} plays the section's tempo, now {playing}")
            }
            _ => {
                format!("Entry {number} plays the song's tempo, {playing}; this does not change it")
            }
        }
    }

    /// Typed text into the tempo field: digits and a point; + and − move
    /// it by 1 beat/min. True when the dialog is open.
    pub(super) fn type_into_section_tempo(&mut self, typed: &str) -> bool {
        let Some(dialog) = self.section_tempo.as_mut() else {
            return false;
        };
        if dialog.focus != SectionTempoRow::Tempo {
            return true;
        }
        match typed {
            "+" | "-" => {
                /// 1 beat/min, in milli-beats/min.
                const STEP_MILLI_BEATS_PER_MINUTE: i64 = 1000;
                let delta: i64 = if typed == "+" {
                    STEP_MILLI_BEATS_PER_MINUTE
                } else {
                    -STEP_MILLI_BEATS_PER_MINUTE
                };
                let next: String =
                    crate::tempo_mark_edit::step_tempo_text(dialog.tempo.text(), delta);
                dialog.tempo = TextField::new(&next);
            }
            _ => {
                let kept: String = typed
                    .chars()
                    .filter(|character: &char| character.is_ascii_digit() || *character == '.')
                    .collect();
                dialog.tempo.insert(&kept);
            }
        }
        true
    }

    /// The keys while the dialog is open. True when it is open: nothing
    /// else acts.
    pub(super) fn section_tempo_takes(&mut self, command: Command) -> bool {
        let Some(mut dialog) = self.section_tempo.take() else {
            return false;
        };
        let on_field: bool = dialog.focus == SectionTempoRow::Tempo;
        match command {
            Command::Cancel => {
                self.say(MessageKind::Done, String::from("Dropped; nothing changed."));
                return true;
            }
            Command::Commit => match dialog.focus {
                SectionTempoRow::Cancel => {
                    self.say(MessageKind::Done, String::from("Dropped; nothing changed."));
                    return true;
                }
                SectionTempoRow::Accept => match self.write_section_tempo(&dialog) {
                    Ok(()) => return true,
                    Err(why) => dialog.problem = Some(why),
                },
                // Enter on the field does nothing, as in F1's dialogs.
                SectionTempoRow::Tempo => {}
            },
            Command::Down if on_field => dialog.focus = SectionTempoRow::Accept,
            Command::Up => dialog.focus = SectionTempoRow::Tempo,
            Command::Left if dialog.focus == SectionTempoRow::Cancel => {
                dialog.focus = SectionTempoRow::Accept;
            }
            Command::Right if dialog.focus == SectionTempoRow::Accept => {
                dialog.focus = SectionTempoRow::Cancel;
            }
            Command::Left if on_field => dialog.tempo.left(),
            Command::Right if on_field => dialog.tempo.right(),
            Command::EntryKey(key) if on_field => match key {
                EntryKey::Backspace => dialog.tempo.backspace(),
                EntryKey::Delete => dialog.tempo.delete(),
                EntryKey::Left => dialog.tempo.left(),
                EntryKey::Right => dialog.tempo.right(),
                EntryKey::Home => dialog.tempo.home(),
                EntryKey::End => dialog.tempo.end(),
            },
            _ => {}
        }
        self.section_tempo = Some(dialog);
        true
    }

    /// Writes the section's tempo, or takes it off when the field is empty.
    fn write_section_tempo(&mut self, dialog: &SectionTempoDialog) -> Result<(), String> {
        let typed: &str = dialog.tempo.text().trim();
        let words: Option<String> = if typed.is_empty() {
            None
        } else {
            Some(tempo_words_from_typed(typed).map_err(|why: String| format!("{why}."))?)
        };
        let what: String = match &words {
            Some(words) => format!("Section \"{}\" at {words}", dialog.section_name),
            None => format!(
                "Section \"{}\": its own tempo taken off",
                dialog.section_name
            ),
        };
        let text: String = set_section_tempo_words(
            self.document.text(),
            self.document.source(),
            &dialog.section_name,
            words.as_deref(),
        )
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
