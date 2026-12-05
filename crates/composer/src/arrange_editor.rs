//! F1's editing state: which cell of which row is selected, and the dialog
//! open on it, if any: a section's new name, a tempo being typed, the key
//! picker, the meter picker, the list of sections to add an entry for, or
//! the new-section form. Keys, typed text and clicks come in; what they ask
//! of the song leaves as an [`ArrangeRequest`] for the session to write.
//! Nothing here touches the text.

use song_text::contents_text::parse_key;
use vocabulary::key::{Key, Mode};
use vocabulary::pitch::{Accidental, NoteLetter, NoteName};
use vocabulary::time_signature::TimeSignature;

use crate::arrangement::{ArrangeColumn, ArrangeRow, Origin};
use crate::composition_edits::{
    NewSection, beats_per_minute_text, meter_words, milli_beats_per_minute_of,
    tempo_words_from_typed,
};
use crate::key_signature::KeySignature;
use crate::session::MessageKind;
use crate::song_source::SectionSource;
use crate::text_field::TextField;
use crate::timeline::{EntryView, Timeline};

/// The keys F1 reads, as the window maps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrangeKey {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Escape,
    Plus,
    Minus,
    Delete,
    Backspace,
    Home,
    End,
    /// The next field of the new-section form (Tab).
    NextField,
    /// The selected row one place earlier or later (Alt+Up, Alt+Down).
    MoveRowUp,
    MoveRowDown,
    /// The new-section form (N).
    NewSection,
    /// An entry for a section the song already has (E).
    AddEntry,
    /// The selected entry written again after itself (D).
    Duplicate,
    /// The selected entry left out (repeat 0) or played once again (M).
    ToggleMute,
    /// The selected row's key dialog (K).
    KeyDialog,
    /// The selected row's tempo dialog (T).
    TempoDialog,
    /// The section settings form for the selected entry's section (S).
    SectionSettings,
    /// Delete the selected entry's section and every entry that plays it,
    /// asking first (Shift+Delete).
    DeleteSection,
}

/// What a click in F1 lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrangeTarget {
    Cell {
        row: usize,
        column: ArrangeColumn,
    },
    /// A key in the key picker, or in the new-section form.
    KeyChoice {
        fifths: i8,
        minor: bool,
    },
    /// The "the composition's key" choice: no key of its own.
    NoKey,
    /// A choice of an entry's key or tempo dialog.
    EntryChoice(EntryValueChoice),
    MeterPreset {
        pulses_per_bar: u8,
        pulses_per_whole_note: u8,
    },
    FormField(FormField),
    /// A section in the add-entry list.
    SectionChoice(usize),
    Confirm,
    Cancel,
    /// The dialog's own background: a click there does nothing, so it
    /// does not reach the rows under the dialog.
    Panel,
}

/// The fields of the new-section form, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormField {
    Name,
    Meter,
    Key,
    Tempo,
    CountIn,
}

const FORM_FIELDS: [FormField; 5] = [
    FormField::Name,
    FormField::Meter,
    FormField::Key,
    FormField::Tempo,
    FormField::CountIn,
];

/// Keys by their place on the circle of fifths, from 7 flats to 7 sharps:
/// each signature's major key and its relative minor.
const MAJOR_BY_FIFTHS: [(NoteLetter, Accidental); 15] = [
    (NoteLetter::C, Accidental::Flat),
    (NoteLetter::G, Accidental::Flat),
    (NoteLetter::D, Accidental::Flat),
    (NoteLetter::A, Accidental::Flat),
    (NoteLetter::E, Accidental::Flat),
    (NoteLetter::B, Accidental::Flat),
    (NoteLetter::F, Accidental::Natural),
    (NoteLetter::C, Accidental::Natural),
    (NoteLetter::G, Accidental::Natural),
    (NoteLetter::D, Accidental::Natural),
    (NoteLetter::A, Accidental::Natural),
    (NoteLetter::E, Accidental::Natural),
    (NoteLetter::B, Accidental::Natural),
    (NoteLetter::F, Accidental::Sharp),
    (NoteLetter::C, Accidental::Sharp),
];

const MINOR_BY_FIFTHS: [(NoteLetter, Accidental); 15] = [
    (NoteLetter::A, Accidental::Flat),
    (NoteLetter::E, Accidental::Flat),
    (NoteLetter::B, Accidental::Flat),
    (NoteLetter::F, Accidental::Natural),
    (NoteLetter::C, Accidental::Natural),
    (NoteLetter::G, Accidental::Natural),
    (NoteLetter::D, Accidental::Natural),
    (NoteLetter::A, Accidental::Natural),
    (NoteLetter::E, Accidental::Natural),
    (NoteLetter::B, Accidental::Natural),
    (NoteLetter::F, Accidental::Sharp),
    (NoteLetter::C, Accidental::Sharp),
    (NoteLetter::G, Accidental::Sharp),
    (NoteLetter::D, Accidental::Sharp),
    (NoteLetter::A, Accidental::Sharp),
];

/// Seven flats to seven sharps: every key signature the notation writes.
pub const MOST_FLATS: i8 = -7;
pub const MOST_SHARPS: i8 = 7;

/// The key with `fifths` sharps (flats when negative) in `mode`.
#[must_use]
pub fn key_of(fifths: i8, mode: Mode) -> Key {
    let clamped: i8 = fifths.clamp(MOST_FLATS, MOST_SHARPS);
    // −7..=7 shifted by 7 is 0..=14, an index into the tables.
    let index: usize = usize::try_from(clamped - MOST_FLATS).unwrap_or(0);
    let (letter, accidental): (NoteLetter, Accidental) = match mode {
        Mode::Major => MAJOR_BY_FIFTHS[index],
        Mode::Minor => MINOR_BY_FIFTHS[index],
    };
    Key::new(NoteName::new(letter, accidental), mode)
}

/// The key picker's choice: a place on the circle of fifths and a mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyChoice {
    pub fifths: i8,
    pub mode: Mode,
}

impl KeyChoice {
    #[must_use]
    pub fn of(key: Key) -> KeyChoice {
        KeyChoice {
            fifths: KeySignature::of(key)
                .fifths()
                .clamp(MOST_FLATS, MOST_SHARPS),
            mode: key.mode(),
        }
    }

    #[must_use]
    pub fn key(self) -> Key {
        key_of(self.fifths, self.mode)
    }

    fn step(&mut self, fifths: i8) {
        self.fifths = (self.fifths + fifths).clamp(MOST_FLATS, MOST_SHARPS);
    }

    fn toggle_mode(&mut self) {
        self.mode = match self.mode {
            Mode::Major => Mode::Minor,
            Mode::Minor => Mode::Major,
        };
    }
}

/// The meters the meter picker offers with one click.
pub const METER_PRESETS: [(u8, u8); 12] = [
    (2, 4),
    (3, 4),
    (4, 4),
    (5, 4),
    (6, 4),
    (2, 2),
    (3, 8),
    (5, 8),
    (6, 8),
    (7, 8),
    (9, 8),
    (12, 8),
];

/// The lower figures a meter may have (Song Notation, section 5).
const LOWER_FIGURES: [u8; 5] = [1, 2, 4, 8, 16];

/// Most pulses a bar may have in the picker; the song file's reader has
/// the last word on what it accepts.
const MOST_PULSES_PER_BAR: u8 = 32;

/// The meter picker's choice: the upper and lower figures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterChoice {
    pub pulses_per_bar: u8,
    pub pulses_per_whole_note: u8,
}

impl MeterChoice {
    #[must_use]
    pub fn of(meter: TimeSignature) -> MeterChoice {
        MeterChoice {
            pulses_per_bar: meter.pulses_per_bar(),
            pulses_per_whole_note: meter.pulses_per_whole_note(),
        }
    }

    /// # Errors
    ///
    /// When the figures make no meter the notation allows.
    pub fn meter(self) -> Result<TimeSignature, String> {
        TimeSignature::new(self.pulses_per_bar, self.pulses_per_whole_note).map_err(|_| {
            format!(
                "{}/{} is not a meter the song can write. Choose another",
                self.pulses_per_bar, self.pulses_per_whole_note
            )
        })
    }

    fn upper(&mut self, delta: i16) {
        let next: i16 = i16::from(self.pulses_per_bar) + delta;
        self.pulses_per_bar = u8::try_from(next.clamp(1, i16::from(MOST_PULSES_PER_BAR)))
            .unwrap_or(self.pulses_per_bar);
    }

    fn lower(&mut self, delta: isize) {
        let place: usize = LOWER_FIGURES
            .iter()
            .position(|figure: &u8| *figure == self.pulses_per_whole_note)
            .unwrap_or(2);
        if let Some(next) = place
            .checked_add_signed(delta)
            .and_then(|next: usize| LOWER_FIGURES.get(next))
        {
            self.pulses_per_whole_note = *next;
        }
    }
}

/// What a dialog writes when it is confirmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogPlace {
    /// A cell of a row.
    Cell { row: usize, column: ArrangeColumn },
}

/// What an entry's key or tempo dialog (K, T) sets: the entry's own value,
/// its section's, the current song value, or the song's value from this
/// entry on (a change line above it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryValueChoice {
    Entry,
    Section,
    CurrentSong,
    SongFromHere,
}

const ENTRY_VALUE_CHOICES: [EntryValueChoice; 4] = [
    EntryValueChoice::Entry,
    EntryValueChoice::Section,
    EntryValueChoice::CurrentSong,
    EntryValueChoice::SongFromHere,
];

/// The choices of an entry's key or tempo dialog, with the values the
/// section and the song give there, as written (`C major`, `90 beats/min`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryChoices {
    pub entry: usize,
    pub entry_name: String,
    pub chosen: EntryValueChoice,
    /// `None`: the section has no value of its own; that choice is closed.
    pub section_words: Option<String>,
    /// The song's value above the entry (its start or the last change line).
    pub song_words: Option<String>,
}

impl EntryChoices {
    /// The next choice up or down, past a closed Section choice.
    fn step(&mut self, delta: isize) {
        let mut place: usize = ENTRY_VALUE_CHOICES
            .iter()
            .position(|choice: &EntryValueChoice| *choice == self.chosen)
            .unwrap_or(0);
        loop {
            let Some(next) = place
                .checked_add_signed(delta)
                .filter(|next: &usize| *next < ENTRY_VALUE_CHOICES.len())
            else {
                return;
            };
            place = next;
            if ENTRY_VALUE_CHOICES[place] != EntryValueChoice::Section
                || self.section_words.is_some()
            {
                self.chosen = ENTRY_VALUE_CHOICES[place];
                return;
            }
        }
    }

    /// A value typed or picked: it is the entry's own unless it is the
    /// song's from here.
    fn value_given(&mut self) {
        if matches!(
            self.chosen,
            EntryValueChoice::Section | EntryValueChoice::CurrentSong
        ) {
            self.chosen = EntryValueChoice::Entry;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSectionForm {
    pub name: TextField,
    pub meter: MeterChoice,
    /// `None`: the section plays in the composition's key.
    pub key: Option<KeyChoice>,
    /// Empty: the section plays at the composition's tempo.
    pub tempo: TextField,
    pub count_in: bool,
    pub field: FormField,
    /// The row the new entry goes after.
    pub after_row: usize,
    /// The composition's key at that row, where a key choice starts.
    pub key_there: Option<Key>,
    /// The section whose settings the form edits; `None` for a new section.
    pub editing: Option<EditedSection>,
}

/// An existing section shown in the settings form: its name, and its tempo
/// as written, kept when the tempo field is left as it opened (a tempo in
/// beats/s is not rewritten in beats/min).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditedSection {
    pub name: String,
    pub tempo_words: Option<String>,
    pub tempo_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrangeDialog {
    Rename {
        section_name: String,
        field: TextField,
    },
    /// A key of the other mode chosen for an entry: a key override keeps
    /// major or minor, so the entry needs a section of its own, made as a
    /// close transposition (Editor Draft, "A key override in F1"). Asks its
    /// name.
    OtherModeSection {
        entry: usize,
        section_name: String,
        section_key: Key,
        key: Key,
        field: TextField,
    },
    Tempo {
        place: DialogPlace,
        field: TextField,
        /// An entry's dialog: what the tempo is for.
        entry: Option<EntryChoices>,
    },
    Key {
        place: DialogPlace,
        choice: KeyChoice,
        can_clear: bool,
        /// An entry's dialog: what the key is for.
        entry: Option<EntryChoices>,
    },
    Meter {
        place: DialogPlace,
        choice: MeterChoice,
    },
    AddEntry {
        after_row: usize,
        names: Vec<String>,
        chosen: usize,
    },
    NewSection(NewSectionForm),
    /// Delete a section and the entries that play it: Enter does it.
    ConfirmDeleteSection {
        section_name: String,
        entry_count: usize,
    },
}

/// A change F1 asks the session to write into the song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrangeEdit {
    StartKey(Key),
    StartMeter(TimeSignature),
    StartTempo(String),
    ChangeKey {
        line_index: usize,
        key: Option<Key>,
    },
    ChangeTempo {
        line_index: usize,
        tempo_words: Option<String>,
    },
    EntryKey {
        entry: usize,
        key: Option<Key>,
    },
    /// `use_section_key_default` on an entry: the Section Key, whatever key line
    /// is above it.
    EntryUseSectionKeyDefault {
        entry: usize,
    },
    /// `use_section_tempo_default` on an entry: its section's own tempo.
    EntryUseSectionTempoDefault {
        entry: usize,
    },
    /// A copy of the entry's section in `key`, the other mode, named
    /// `new_name`, which the entry then plays.
    SectionInOtherMode {
        entry: usize,
        new_name: String,
        key: Key,
    },
    EntryTempo {
        entry: usize,
        tempo_words: Option<String>,
    },
    EntryRepeat {
        entry: usize,
        repeat_count: u32,
    },
    SectionMeter {
        section_name: String,
        meter: TimeSignature,
    },
    Rename {
        old_name: String,
        new_name: String,
    },
    RemoveEntry(usize),
    RemoveChange(usize),
    MoveRow {
        row: usize,
        delta: isize,
    },
    Duplicate(usize),
    /// The song's key from this entry on: the start's key, the change line
    /// just above the entry, or a new change line there; the entry's own
    /// key goes, so it plays it too.
    SongKeyFromHere {
        entry: usize,
        row: usize,
        key: Key,
    },
    /// The song's tempo from this entry on, as for the key.
    SongTempoFromHere {
        entry: usize,
        row: usize,
        tempo_words: String,
    },
    AddEntry {
        after_row: usize,
        section_name: String,
    },
    NewSection {
        after_row: usize,
        section: NewSection,
    },
    /// An existing section's own settings, from the section settings form.
    SectionSettings {
        section_name: String,
        section: NewSection,
    },
    /// A section and every entry that plays it.
    DeleteSection {
        section_name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrangeRequest {
    /// Write the edit; when it is kept, select `then_row`.
    Edit {
        edit: ArrangeEdit,
        then_row: Option<usize>,
    },
    Say(MessageKind, String),
}

// Both are the answers of functions that may also answer nothing, so they
// give the `Option` those functions return.
#[allow(clippy::unnecessary_wraps)]
fn say_problem(text: &str) -> Option<ArrangeRequest> {
    Some(ArrangeRequest::Say(MessageKind::Problem, text.to_string()))
}

#[allow(clippy::unnecessary_wraps)]
fn edit(edit: ArrangeEdit, then_row: Option<usize>) -> Option<ArrangeRequest> {
    Some(ArrangeRequest::Edit { edit, then_row })
}

/// What the editor reads of the song: the rows, what each entry plays, and
/// the sections there are.
pub struct ArrangeContext<'a> {
    pub rows: &'a [ArrangeRow],
    pub timeline: &'a Timeline,
    pub section_names: Vec<String>,
    /// Each section's own settings as written, for the settings form.
    pub sections: &'a [SectionSource],
}

impl ArrangeContext<'_> {
    fn entry_view(&self, entry: usize) -> Option<&EntryView> {
        self.timeline.entries.get(entry)
    }

    /// The key in effect at a row: what an entry plays, a change line's
    /// key, or the start's, else the nearest one above.
    fn key_at(&self, row: usize) -> Option<Key> {
        (0..=row.min(self.rows.len().saturating_sub(1)))
            .rev()
            .find_map(|index: usize| match &self.rows[index] {
                ArrangeRow::Start(start) => start.key_words.as_deref().and_then(key_from_words),
                ArrangeRow::Change(change) => change.key_words.as_deref().and_then(key_from_words),
                ArrangeRow::Entry(entry) => {
                    self.entry_view(entry.entry_index).and_then(|view| view.key)
                }
            })
    }
}

impl ArrangeContext<'_> {
    /// The song's value above `row` (the key or the tempo, as `value`
    /// reads it from the start or a change line): what an entry there
    /// plays when it has no value of its own.
    fn song_words_above(
        &self,
        row: usize,
        value: impl Fn(&ArrangeRow) -> Option<String>,
    ) -> Option<String> {
        self.rows[..row.min(self.rows.len())]
            .iter()
            .rev()
            .find_map(value)
    }

    /// An entry's key dialog choices; `None` for the start or a change line.
    fn key_choices(&self, row: usize) -> Option<EntryChoices> {
        let ArrangeRow::Entry(entry) = self.rows.get(row)? else {
            return None;
        };
        let section_words: Option<String> = self
            .entry_view(entry.entry_index)
            .and_then(|view: &EntryView| view.section_key)
            .map(|key: Key| key.to_string());
        Some(EntryChoices {
            entry: entry.entry_index,
            entry_name: entry.section_name.clone(),
            chosen: chosen_of(entry.key_origin),
            section_words: section_words.clone(),
            // The last key line above; the start's key transposes nothing,
            // so with no key line above the entry plays its section's key
            // (Song Notation, section 5), and a count-in the start's.
            song_words: self
                .song_words_above(row, |above: &ArrangeRow| match above {
                    ArrangeRow::Change(change) => change.key_words.clone(),
                    ArrangeRow::Start(_) | ArrangeRow::Entry(_) => None,
                })
                .or_else(|| section_words.map(|words| format!("{words} (no key line above)")))
                .or_else(|| match self.rows.first() {
                    Some(ArrangeRow::Start(start)) => start.key_words.clone(),
                    _ => None,
                }),
        })
    }

    /// An entry's tempo dialog choices; `None` for the start or a change
    /// line.
    fn tempo_choices(&self, row: usize) -> Option<EntryChoices> {
        let ArrangeRow::Entry(entry) = self.rows.get(row)? else {
            return None;
        };
        Some(EntryChoices {
            entry: entry.entry_index,
            entry_name: entry.section_name.clone(),
            chosen: chosen_of(entry.tempo_origin),
            section_words: self
                .entry_view(entry.entry_index)
                .and_then(|view: &EntryView| view.section_tempo_words.clone()),
            song_words: self.song_words_above(row, |above: &ArrangeRow| match above {
                ArrangeRow::Start(start) => start.tempo_words.clone(),
                ArrangeRow::Change(change) => change.tempo_words.clone(),
                ArrangeRow::Entry(_) => None,
            }),
        })
    }
}

/// The choice an entry's dialog opens on: where its value comes from now.
fn chosen_of(origin: Origin) -> EntryValueChoice {
    match origin {
        Origin::Entry => EntryValueChoice::Entry,
        Origin::Section => EntryValueChoice::Section,
        Origin::Composition => EntryValueChoice::CurrentSong,
    }
}

/// `E minor` as a key.
#[must_use]
pub fn key_from_words(words: &str) -> Option<Key> {
    let (tonic, mode): (&str, &str) = words.split_once(' ')?;
    parse_key(tonic, mode).ok()
}

fn meter_from_words(words: &str) -> Option<TimeSignature> {
    let (upper, lower): (&str, &str) = words.split_once('/')?;
    TimeSignature::new(upper.parse().ok()?, lower.parse().ok()?).ok()
}

/// Which row and cell are selected, and the dialog open on them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangeEditor {
    pub row: usize,
    pub column: ArrangeColumn,
    pub dialog: Option<ArrangeDialog>,
}

impl Default for ArrangeEditor {
    fn default() -> Self {
        ArrangeEditor {
            row: 1,
            column: ArrangeColumn::Name,
            dialog: None,
        }
    }
}

impl ArrangeEditor {
    /// Keeps the selection on a row and a cell that exist.
    pub fn clamp(&mut self, rows: &[ArrangeRow]) {
        self.row = self.row.min(rows.len().saturating_sub(1));
        if let Some(row) = rows.get(self.row)
            && !row.columns().contains(&self.column)
        {
            self.column = nearest_column(row.columns(), self.column);
        }
    }

    /// The entry the selected row is, if it is one.
    #[must_use]
    pub fn selected_entry(&self, rows: &[ArrangeRow]) -> Option<usize> {
        match rows.get(self.row) {
            Some(ArrangeRow::Entry(entry)) => Some(entry.entry_index),
            _ => None,
        }
    }

    /// Whether a dialog is open: then typed text goes to it.
    #[must_use]
    pub fn has_dialog(&self) -> bool {
        self.dialog.is_some()
    }

    pub fn close_dialog(&mut self) {
        self.dialog = None;
    }

    /// A key press.
    pub fn key(&mut self, key: ArrangeKey, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        if self.dialog.is_some() {
            return self.dialog_key(key, context);
        }
        match key {
            ArrangeKey::Up => self.step_row(-1, context.rows),
            ArrangeKey::Down => self.step_row(1, context.rows),
            ArrangeKey::Left => self.step_column(-1, context.rows),
            ArrangeKey::Right => self.step_column(1, context.rows),
            ArrangeKey::Enter => return self.open_cell(context),
            ArrangeKey::Plus => return self.adjust(1, context),
            ArrangeKey::Minus => return self.adjust(-1, context),
            ArrangeKey::Delete => return self.clear_cell(context),
            ArrangeKey::MoveRowUp => {
                return edit(
                    ArrangeEdit::MoveRow {
                        row: self.row,
                        delta: -1,
                    },
                    self.row.checked_sub(1),
                );
            }
            ArrangeKey::MoveRowDown => {
                return edit(
                    ArrangeEdit::MoveRow {
                        row: self.row,
                        delta: 1,
                    },
                    Some(self.row + 1),
                );
            }
            ArrangeKey::NewSection => self.open_new_section(context),
            ArrangeKey::SectionSettings => return self.open_section_settings(context),
            ArrangeKey::KeyDialog | ArrangeKey::TempoDialog => {
                let wanted: ArrangeColumn = if key == ArrangeKey::KeyDialog {
                    ArrangeColumn::Key
                } else {
                    ArrangeColumn::Tempo
                };
                let row: &ArrangeRow = context.rows.get(self.row)?;
                if !row.columns().contains(&wanted) {
                    return say_problem("Select an entry or a change line first.");
                }
                self.column = wanted;
                return self.open_cell(context);
            }
            ArrangeKey::DeleteSection => return self.ask_delete_section(context),
            ArrangeKey::AddEntry => {
                if context.section_names.is_empty() {
                    return say_problem("The song has no sections yet. Press N to make one.");
                }
                self.dialog = Some(ArrangeDialog::AddEntry {
                    after_row: self.row,
                    names: context.section_names.clone(),
                    chosen: 0,
                });
            }
            ArrangeKey::Duplicate => {
                let Some(entry) = self.selected_entry(context.rows) else {
                    return say_problem("Select an entry to write it again.");
                };
                return edit(ArrangeEdit::Duplicate(entry), Some(self.row + 1));
            }
            ArrangeKey::ToggleMute => {
                let Some(view) = self
                    .selected_entry(context.rows)
                    .and_then(|entry: usize| context.entry_view(entry).map(|view| (entry, view)))
                else {
                    return say_problem("Select an entry to leave it out or put it back.");
                };
                let repeat_count: u32 = u32::from(view.1.muted);
                return edit(
                    ArrangeEdit::EntryRepeat {
                        entry: view.0,
                        repeat_count,
                    },
                    None,
                );
            }
            ArrangeKey::Escape
            | ArrangeKey::Backspace
            | ArrangeKey::Home
            | ArrangeKey::End
            | ArrangeKey::NextField => {}
        }
        None
    }

    /// Asks whether to delete the selected entry's section, saying how many
    /// entries go with it.
    fn ask_delete_section(&mut self, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        let Some(entry) = self.selected_entry(context.rows) else {
            return say_problem("Select an entry to delete its section.");
        };
        let section_name: String = context.entry_view(entry)?.section_name.clone();
        let entry_count: usize = context
            .rows
            .iter()
            .filter(|row: &&ArrangeRow| {
                matches!(row, ArrangeRow::Entry(entry) if entry.section_name == section_name)
            })
            .count();
        self.dialog = Some(ArrangeDialog::ConfirmDeleteSection {
            section_name,
            entry_count,
        });
        None
    }

    /// The settings form, filled with the selected entry's section as it is
    /// written: its name, meter, own key, own tempo and count-in.
    fn open_section_settings(&mut self, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        let Some(entry) = self.selected_entry(context.rows) else {
            return say_problem("Select an entry to change its section's settings.");
        };
        let name: String = context.entry_view(entry)?.section_name.clone();
        let Some(section) = context
            .sections
            .iter()
            .find(|section: &&SectionSource| section.name == name)
        else {
            return say_problem(&format!("The song has no section \"{name}\"."));
        };
        let Some(meter) = section.meter_words.as_deref().and_then(meter_from_words) else {
            return say_problem(&format!(
                "\"{name}\" takes its meters from a meter_control line. Change them in the \
                 Section Editor."
            ));
        };
        // The number alone when it is in beats/min, as it is typed.
        let tempo_text: String = section
            .tempo_words
            .as_deref()
            .map_or_else(String::new, |words| {
                words
                    .strip_suffix(" beats/min")
                    .unwrap_or(words)
                    .to_string()
            });
        self.dialog = Some(ArrangeDialog::NewSection(NewSectionForm {
            name: TextField::new(&name),
            meter: MeterChoice {
                pulses_per_bar: meter.pulses_per_bar(),
                pulses_per_whole_note: meter.pulses_per_whole_note(),
            },
            key: section
                .key_words
                .as_deref()
                .and_then(key_from_words)
                .map(KeyChoice::of),
            tempo: TextField::new(&tempo_text),
            count_in: section.count_in,
            field: FormField::Name,
            after_row: self.row,
            key_there: context.key_at(self.row),
            editing: Some(EditedSection {
                name,
                tempo_words: section.tempo_words.clone(),
                tempo_text,
            }),
        }));
        None
    }

    fn open_new_section(&mut self, context: &ArrangeContext<'_>) {
        self.dialog = Some(ArrangeDialog::NewSection(NewSectionForm {
            name: TextField::new(""),
            meter: MeterChoice {
                pulses_per_bar: 4,
                pulses_per_whole_note: 4,
            },
            key: None,
            tempo: TextField::new(""),
            count_in: false,
            field: FormField::Name,
            after_row: self.row,
            key_there: context.key_at(self.row),
            editing: None,
        }));
    }

    fn step_row(&mut self, delta: isize, rows: &[ArrangeRow]) {
        if let Some(row) = self
            .row
            .checked_add_signed(delta)
            .filter(|row: &usize| *row < rows.len())
        {
            self.row = row;
            self.clamp(rows);
        }
    }

    fn step_column(&mut self, delta: isize, rows: &[ArrangeRow]) {
        let Some(row) = rows.get(self.row) else {
            return;
        };
        let columns: &[ArrangeColumn] = row.columns();
        let place: usize = columns
            .iter()
            .position(|column: &ArrangeColumn| *column == self.column)
            .unwrap_or(0);
        if let Some(column) = place
            .checked_add_signed(delta)
            .and_then(|next: usize| columns.get(next))
        {
            self.column = *column;
        }
    }

    /// Enter on a cell, or a click that edits it at once.
    fn open_cell(&mut self, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        let row: &ArrangeRow = context.rows.get(self.row)?;
        let place: DialogPlace = DialogPlace::Cell {
            row: self.row,
            column: self.column,
        };
        match (row, self.column) {
            (ArrangeRow::Entry(entry), ArrangeColumn::Name) => {
                self.dialog = Some(ArrangeDialog::Rename {
                    section_name: entry.section_name.clone(),
                    field: TextField::new(&entry.section_name),
                });
                None
            }
            (ArrangeRow::Change(_), ArrangeColumn::Name) => {
                say_problem("A change line has no name. Delete removes it.")
            }
            (_, ArrangeColumn::Plays) => {
                say_problem("Press + or - to play the entry more or fewer times.")
            }
            (_, ArrangeColumn::Key) => {
                let key: Option<Key> = match row {
                    ArrangeRow::Change(change) => {
                        change.key_words.as_deref().and_then(key_from_words)
                    }
                    _ => None,
                }
                .or_else(|| context.key_at(self.row));
                let choice: KeyChoice = key.map_or(
                    KeyChoice {
                        fifths: 0,
                        mode: Mode::Major,
                    },
                    KeyChoice::of,
                );
                let entry: Option<EntryChoices> = context.key_choices(self.row);
                self.dialog = Some(ArrangeDialog::Key {
                    place,
                    choice,
                    can_clear: matches!(row, ArrangeRow::Change(_)),
                    entry,
                });
                None
            }
            (ArrangeRow::Start(start), ArrangeColumn::Meter) => {
                let meter: Option<TimeSignature> =
                    start.meter_words.as_deref().and_then(meter_from_words);
                self.open_meter(place, meter);
                None
            }
            (ArrangeRow::Entry(entry), ArrangeColumn::Meter) => {
                if !entry.meter_editable {
                    return say_problem(&format!(
                        "\"{}\" has music written for its meter. Change its bars in the Section Editor (F3).",
                        entry.section_name
                    ));
                }
                let meter: Option<TimeSignature> = context
                    .entry_view(entry.entry_index)
                    .and_then(|view| view.meter);
                self.open_meter(place, meter);
                None
            }
            (_, ArrangeColumn::Tempo) => {
                let milli: Option<u64> = self.tempo_here(context);
                let entry: Option<EntryChoices> = context.tempo_choices(self.row);
                self.dialog = Some(ArrangeDialog::Tempo {
                    place,
                    field: TextField::new(&milli.map_or_else(String::new, beats_per_minute_text)),
                    entry,
                });
                None
            }
            (ArrangeRow::Start(_), ArrangeColumn::Name)
            | (ArrangeRow::Change(_), ArrangeColumn::Meter) => None,
        }
    }

    fn open_meter(&mut self, place: DialogPlace, meter: Option<TimeSignature>) {
        self.dialog = Some(ArrangeDialog::Meter {
            place,
            choice: meter.map_or(
                MeterChoice {
                    pulses_per_bar: 4,
                    pulses_per_whole_note: 4,
                },
                MeterChoice::of,
            ),
        });
    }

    /// The tempo the selected row writes or plays, in milli-beats/min.
    fn tempo_here(&self, context: &ArrangeContext<'_>) -> Option<u64> {
        match context.rows.get(self.row)? {
            ArrangeRow::Start(start) => start
                .tempo_words
                .as_deref()
                .and_then(milli_beats_per_minute_of),
            ArrangeRow::Change(change) => change
                .tempo_words
                .as_deref()
                .and_then(milli_beats_per_minute_of),
            ArrangeRow::Entry(entry) => context
                .entry_view(entry.entry_index)
                .map(|view: &EntryView| view.milli_beats_per_minute),
        }
    }

    /// + or − on the selected cell: plays by one, tempo by 1 beat/min.
    fn adjust(&mut self, delta: i64, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        let row: &ArrangeRow = context.rows.get(self.row)?;
        match (row, self.column) {
            (ArrangeRow::Entry(entry), ArrangeColumn::Plays) => {
                let view: &EntryView = context.entry_view(entry.entry_index)?;
                let now: i64 = if view.muted {
                    0
                } else {
                    i64::from(view.repeat_count)
                };
                let repeat_count: u32 = u32::try_from((now + delta).max(0)).unwrap_or(0);
                edit(
                    ArrangeEdit::EntryRepeat {
                        entry: entry.entry_index,
                        repeat_count,
                    },
                    None,
                )
            }
            (_, ArrangeColumn::Tempo) => {
                let Some(milli) = self.tempo_here(context) else {
                    return say_problem(
                        "This line has no tempo in beats/min to change. Press Enter to type one.",
                    );
                };
                // 1 beat/min = 1000 milli-beats/min.
                let next: i64 = i64::try_from(milli).unwrap_or(i64::MAX) + delta * 1000;
                if next < 1000 {
                    return say_problem("The tempo cannot go below 1 beat/min.");
                }
                let words: String = format!(
                    "{} beats/min",
                    beats_per_minute_text(u64::try_from(next).unwrap_or(0))
                );
                Self::write_tempo(row, Some(words))
            }
            (_, ArrangeColumn::Key) => say_problem("Press K, or click the key, to choose one."),
            (_, ArrangeColumn::Meter) => {
                say_problem("Press Enter or click the meter to choose one.")
            }
            (_, ArrangeColumn::Name | ArrangeColumn::Plays) => None,
        }
    }

    fn write_tempo(row: &ArrangeRow, tempo_words: Option<String>) -> Option<ArrangeRequest> {
        match row {
            ArrangeRow::Start(_) => match tempo_words {
                Some(words) => edit(ArrangeEdit::StartTempo(words), None),
                None => say_problem("The song's start needs a tempo."),
            },
            ArrangeRow::Change(change) => edit(
                ArrangeEdit::ChangeTempo {
                    line_index: change.line_index,
                    tempo_words,
                },
                None,
            ),
            ArrangeRow::Entry(entry) => edit(
                ArrangeEdit::EntryTempo {
                    entry: entry.entry_index,
                    tempo_words,
                },
                None,
            ),
        }
    }

    /// `use_section_tempo_default` on an entry's row.
    fn write_use_section_tempo_default(row: &ArrangeRow) -> Option<ArrangeRequest> {
        match row {
            ArrangeRow::Entry(entry) => edit(
                ArrangeEdit::EntryUseSectionTempoDefault {
                    entry: entry.entry_index,
                },
                None,
            ),
            ArrangeRow::Start(_) | ArrangeRow::Change(_) => {
                say_problem("Use Section Tempo Default is for an entry only.")
            }
        }
    }

    /// `use_section_key_default` on an entry's row.
    fn write_use_section_key_default(row: &ArrangeRow) -> Option<ArrangeRequest> {
        match row {
            ArrangeRow::Entry(entry) => edit(
                ArrangeEdit::EntryUseSectionKeyDefault {
                    entry: entry.entry_index,
                },
                None,
            ),
            ArrangeRow::Start(_) | ArrangeRow::Change(_) => {
                say_problem("Use Section Key Default is for an entry only.")
            }
        }
    }

    fn write_key(row: &ArrangeRow, key: Option<Key>) -> Option<ArrangeRequest> {
        match row {
            ArrangeRow::Start(_) => match key {
                Some(key) => edit(ArrangeEdit::StartKey(key), None),
                None => say_problem("The song's start needs a key."),
            },
            ArrangeRow::Change(change) => edit(
                ArrangeEdit::ChangeKey {
                    line_index: change.line_index,
                    key,
                },
                None,
            ),
            ArrangeRow::Entry(entry) => edit(
                ArrangeEdit::EntryKey {
                    entry: entry.entry_index,
                    key,
                },
                None,
            ),
        }
    }

    /// Delete on the selected cell: an entry's or change line's own key or
    /// tempo goes (the entry then plays what it inherits); on the name, the
    /// row goes.
    fn clear_cell(&mut self, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        let row: &ArrangeRow = context.rows.get(self.row)?;
        match (row, self.column) {
            (ArrangeRow::Start(_), _) => {
                say_problem("The song's start keeps its key, meter and tempo. Change them instead.")
            }
            (ArrangeRow::Entry(entry), ArrangeColumn::Name) => {
                edit(ArrangeEdit::RemoveEntry(entry.entry_index), None)
            }
            (ArrangeRow::Change(change), ArrangeColumn::Name) => {
                edit(ArrangeEdit::RemoveChange(change.line_index), None)
            }
            (ArrangeRow::Entry(entry), ArrangeColumn::Key) => {
                if entry.key_origin != Origin::Entry {
                    return say_problem("This entry has no key of its own to clear.");
                }
                Self::write_key(row, None)
            }
            (ArrangeRow::Entry(entry), ArrangeColumn::Tempo) => {
                if entry.tempo_origin != Origin::Entry {
                    return say_problem("This entry has no tempo of its own to clear.");
                }
                Self::write_tempo(row, None)
            }
            (ArrangeRow::Change(change), ArrangeColumn::Key) => edit(
                ArrangeEdit::ChangeKey {
                    line_index: change.line_index,
                    key: None,
                },
                None,
            ),
            (ArrangeRow::Change(change), ArrangeColumn::Tempo) => edit(
                ArrangeEdit::ChangeTempo {
                    line_index: change.line_index,
                    tempo_words: None,
                },
                None,
            ),
            (_, ArrangeColumn::Plays) => {
                say_problem("Press - to play the entry fewer times; at 0 it is left out.")
            }
            (_, ArrangeColumn::Meter) => {
                say_problem("A section always has a meter. Press Enter to choose another.")
            }
        }
    }

    /// Text typed while a dialog is open.
    pub fn type_text(&mut self, typed: &str) {
        let Some(dialog) = self.dialog.as_mut() else {
            return;
        };
        match dialog {
            ArrangeDialog::Rename { field, .. } | ArrangeDialog::OtherModeSection { field, .. } => {
                field.insert(typed);
            }
            ArrangeDialog::Tempo { field, entry, .. } => {
                type_tempo(field, typed);
                if let Some(entry) = entry {
                    entry.value_given();
                }
            }
            ArrangeDialog::Meter { choice, .. } => match typed {
                "+" => choice.upper(1),
                "-" => choice.upper(-1),
                _ => {}
            },
            ArrangeDialog::Key { choice, entry, .. } => {
                if typed == " " || typed.eq_ignore_ascii_case("m") {
                    choice.toggle_mode();
                    if let Some(entry) = entry {
                        entry.value_given();
                    }
                }
            }
            ArrangeDialog::AddEntry { .. } | ArrangeDialog::ConfirmDeleteSection { .. } => {}
            ArrangeDialog::NewSection(form) => match form.field {
                FormField::Name => form.name.insert(typed),
                FormField::Tempo => type_tempo(&mut form.tempo, typed),
                FormField::Meter => match typed {
                    "+" => form.meter.upper(1),
                    "-" => form.meter.upper(-1),
                    _ => {}
                },
                FormField::Key => {
                    if typed == " " || typed.eq_ignore_ascii_case("m") {
                        let mut choice: KeyChoice =
                            form.key.unwrap_or_else(|| start_choice(form.key_there));
                        choice.toggle_mode();
                        form.key = Some(choice);
                    }
                }
                FormField::CountIn => {
                    if typed == " " {
                        form.count_in = !form.count_in;
                    }
                }
            },
        }
    }

    fn dialog_key(
        &mut self,
        key: ArrangeKey,
        context: &ArrangeContext<'_>,
    ) -> Option<ArrangeRequest> {
        if key == ArrangeKey::Escape {
            self.dialog = None;
            return None;
        }
        if key == ArrangeKey::Enter {
            return self.confirm(context);
        }
        let dialog: &mut ArrangeDialog = self.dialog.as_mut()?;
        match dialog {
            ArrangeDialog::Tempo {
                entry: Some(entry), ..
            } if matches!(key, ArrangeKey::Up | ArrangeKey::Down) => {
                entry.step(if key == ArrangeKey::Up { -1 } else { 1 });
            }
            ArrangeDialog::Tempo { field, entry, .. } => {
                edit_field(field, key);
                if matches!(key, ArrangeKey::Backspace | ArrangeKey::Delete)
                    && let Some(entry) = entry
                {
                    entry.value_given();
                }
            }
            ArrangeDialog::Rename { field, .. } | ArrangeDialog::OtherModeSection { field, .. } => {
                edit_field(field, key);
            }
            ArrangeDialog::Key {
                entry: Some(entry),
                choice,
                ..
            } => match key {
                ArrangeKey::Up => entry.step(-1),
                ArrangeKey::Down => entry.step(1),
                ArrangeKey::Left | ArrangeKey::Right => {
                    choice.step(if key == ArrangeKey::Left { -1 } else { 1 });
                    entry.value_given();
                }
                _ => {}
            },
            ArrangeDialog::Key {
                choice,
                can_clear,
                place,
                entry: None,
            } => match key {
                ArrangeKey::Left => choice.step(-1),
                ArrangeKey::Right => choice.step(1),
                ArrangeKey::Up | ArrangeKey::Down => choice.toggle_mode(),
                ArrangeKey::Delete if *can_clear => {
                    let place: DialogPlace = *place;
                    self.dialog = None;
                    return self.cell_edit(place, CellValue::Key(None), context);
                }
                _ => {}
            },
            ArrangeDialog::Meter { choice, .. } => match key {
                ArrangeKey::Up | ArrangeKey::Plus => choice.upper(1),
                ArrangeKey::Down | ArrangeKey::Minus => choice.upper(-1),
                ArrangeKey::Left => choice.lower(-1),
                ArrangeKey::Right => choice.lower(1),
                _ => {}
            },
            ArrangeDialog::AddEntry { names, chosen, .. } => match key {
                ArrangeKey::Up => *chosen = chosen.saturating_sub(1),
                ArrangeKey::Down => *chosen = (*chosen + 1).min(names.len().saturating_sub(1)),
                _ => {}
            },
            ArrangeDialog::NewSection(form) => form_key(form, key),
            ArrangeDialog::ConfirmDeleteSection { .. } => {}
        }
        None
    }

    /// Enter in the section form: a new section, or an existing one's
    /// settings.
    fn confirm_section_form(&mut self, form: NewSectionForm) -> Option<ArrangeRequest> {
        let meter: Result<TimeSignature, String> = form.meter.meter();
        let tempo: Result<Option<String>, String> = match &form.editing {
            // Left as it opened: the tempo as written.
            Some(edited) if form.tempo.text() == edited.tempo_text => {
                Ok(edited.tempo_words.clone())
            }
            _ if form.tempo.text().trim().is_empty() => Ok(None),
            _ => tempo_words_from_typed(form.tempo.text()).map(Some),
        };
        match (meter, tempo) {
            (Ok(meter), Ok(tempo_words)) if form.editing.is_some() => {
                let section_name: String = form
                    .editing
                    .as_ref()
                    .map_or_else(String::new, |edited| edited.name.clone());
                let section: NewSection = NewSection {
                    name: form.name.text().to_string(),
                    meter,
                    // `None`: the section writes no key of its own.
                    key: form.key.map(KeyChoice::key),
                    tempo_words,
                    count_in: form.count_in,
                };
                // Kept open until the song takes it, so a refused
                // value can be corrected.
                self.dialog = Some(ArrangeDialog::NewSection(form));
                edit(
                    ArrangeEdit::SectionSettings {
                        section_name,
                        section,
                    },
                    None,
                )
            }
            (Ok(meter), Ok(tempo_words)) => {
                let after_row: usize = form.after_row;
                let section: NewSection = NewSection {
                    name: form.name.text().to_string(),
                    meter,
                    // A section with a pitched line writes its own
                    // key (Song Notation, section 5): left as the
                    // composition's, it is written as the key in force
                    // there. A count-in needs none.
                    key: form.key.map(KeyChoice::key).or(if form.count_in {
                        None
                    } else {
                        form.key_there
                    }),
                    tempo_words,
                    count_in: form.count_in,
                };
                // Kept open until the song takes it, so a refused
                // name can be corrected.
                self.dialog = Some(ArrangeDialog::NewSection(form));
                edit(
                    ArrangeEdit::NewSection { after_row, section },
                    Some(after_row + 1),
                )
            }
            (Err(problem), _) | (_, Err(problem)) => {
                self.dialog = Some(ArrangeDialog::NewSection(form));
                say_problem(&format!("{problem}."))
            }
        }
    }

    /// Enter in a dialog, or its OK button.
    fn confirm(&mut self, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        let dialog: ArrangeDialog = self.dialog.take()?;
        match dialog {
            ArrangeDialog::ConfirmDeleteSection { section_name, .. } => {
                edit(ArrangeEdit::DeleteSection { section_name }, None)
            }
            ArrangeDialog::Rename {
                section_name,
                field,
            } => edit(
                ArrangeEdit::Rename {
                    old_name: section_name,
                    new_name: field.text().to_string(),
                },
                None,
            ),
            ArrangeDialog::OtherModeSection {
                entry, key, field, ..
            } => edit(
                ArrangeEdit::SectionInOtherMode {
                    entry,
                    new_name: field.text().to_string(),
                    key,
                },
                None,
            ),
            ArrangeDialog::Tempo {
                place,
                field,
                entry: Some(entry),
            } => self.confirm_entry_tempo(place, field, entry, context),
            ArrangeDialog::Tempo {
                place,
                field,
                entry: None,
            } => match tempo_words_from_typed(field.text()) {
                Ok(words) => self.cell_edit(place, CellValue::Tempo(Some(words)), context),
                Err(problem) => {
                    self.dialog = Some(ArrangeDialog::Tempo {
                        place,
                        field,
                        entry: None,
                    });
                    say_problem(&format!("{problem}."))
                }
            },
            ArrangeDialog::Key {
                place,
                choice,
                can_clear,
                entry: Some(entry),
            } => self.confirm_entry_key(place, choice, can_clear, entry, context),
            ArrangeDialog::Key { place, choice, .. } => {
                self.cell_edit(place, CellValue::Key(Some(choice.key())), context)
            }
            ArrangeDialog::Meter { place, choice } => match choice.meter() {
                Ok(meter) => self.cell_edit(place, CellValue::Meter(meter), context),
                Err(problem) => {
                    self.dialog = Some(ArrangeDialog::Meter { place, choice });
                    say_problem(&format!("{problem}."))
                }
            },
            ArrangeDialog::AddEntry {
                after_row,
                names,
                chosen,
            } => {
                let section_name: String = names.get(chosen)?.clone();
                edit(
                    ArrangeEdit::AddEntry {
                        after_row,
                        section_name,
                    },
                    Some(after_row + 1),
                )
            }
            ArrangeDialog::NewSection(form) => self.confirm_section_form(form),
        }
    }

    /// Enter in an entry's key dialog: the choice it shows, written.
    fn confirm_entry_key(
        &mut self,
        place: DialogPlace,
        choice: KeyChoice,
        can_clear: bool,
        entry: EntryChoices,
        context: &ArrangeContext<'_>,
    ) -> Option<ArrangeRequest> {
        let DialogPlace::Cell { row, column } = place;
        match entry.chosen {
            EntryValueChoice::Entry => {
                self.cell_edit(place, CellValue::Key(Some(choice.key())), context)
            }
            EntryValueChoice::Section if entry.section_words.is_none() => {
                let problem: String = format!(
                    "Section \"{}\" has no key of its own. Choose another, or set one with S.",
                    entry.entry_name
                );
                self.dialog = Some(ArrangeDialog::Key {
                    place,
                    choice,
                    can_clear,
                    entry: Some(entry),
                });
                say_problem(&problem)
            }
            EntryValueChoice::Section => {
                self.row = row;
                self.column = column;
                Self::write_use_section_key_default(context.rows.get(row)?)
            }
            EntryValueChoice::CurrentSong => self.cell_edit(place, CellValue::Key(None), context),
            EntryValueChoice::SongFromHere => {
                self.row = row;
                self.column = column;
                edit(
                    ArrangeEdit::SongKeyFromHere {
                        entry: entry.entry,
                        row,
                        key: choice.key(),
                    },
                    None,
                )
            }
        }
    }

    /// Enter in an entry's tempo dialog: the choice it shows, written.
    fn confirm_entry_tempo(
        &mut self,
        place: DialogPlace,
        field: TextField,
        entry: EntryChoices,
        context: &ArrangeContext<'_>,
    ) -> Option<ArrangeRequest> {
        let DialogPlace::Cell { row, column } = place;
        let typed: Result<String, String> = tempo_words_from_typed(field.text());
        let problem: Option<String> = match (entry.chosen, &typed) {
            (EntryValueChoice::Entry | EntryValueChoice::SongFromHere, Err(problem)) => {
                Some(format!("{problem}."))
            }
            (EntryValueChoice::Section, _) if entry.section_words.is_none() => Some(format!(
                "Section \"{}\" has no tempo of its own. Choose another, or set one with S.",
                entry.entry_name
            )),
            _ => None,
        };
        if let Some(problem) = problem {
            self.dialog = Some(ArrangeDialog::Tempo {
                place,
                field,
                entry: Some(entry),
            });
            return say_problem(&problem);
        }
        self.row = row;
        self.column = column;
        match (entry.chosen, typed) {
            (EntryValueChoice::Entry, Ok(words)) => {
                self.cell_edit(place, CellValue::Tempo(Some(words)), context)
            }
            (EntryValueChoice::Section, _) => {
                Self::write_use_section_tempo_default(context.rows.get(row)?)
            }
            (EntryValueChoice::CurrentSong, _) => {
                self.cell_edit(place, CellValue::Tempo(None), context)
            }
            (EntryValueChoice::SongFromHere, Ok(tempo_words)) => edit(
                ArrangeEdit::SongTempoFromHere {
                    entry: entry.entry,
                    row,
                    tempo_words,
                },
                None,
            ),
            // Refused above.
            (EntryValueChoice::Entry | EntryValueChoice::SongFromHere, Err(_)) => None,
        }
    }

    /// The edit a dialog's value makes in the cell it was opened on.
    fn cell_edit(
        &mut self,
        place: DialogPlace,
        value: CellValue,
        context: &ArrangeContext<'_>,
    ) -> Option<ArrangeRequest> {
        let DialogPlace::Cell { row, column } = place;
        self.row = row;
        self.column = column;
        let written: &ArrangeRow = context.rows.get(row)?;
        match value {
            // An entry given a key of the other mode needs a section of its
            // own: ask for its name.
            CellValue::Key(Some(key))
                if let ArrangeRow::Entry(entry) = written
                    && let Some(section_key) = context
                        .entry_view(entry.entry_index)
                        .and_then(|view: &EntryView| view.section_key)
                    && section_key.mode() != key.mode() =>
            {
                self.dialog = Some(ArrangeDialog::OtherModeSection {
                    entry: entry.entry_index,
                    section_name: entry.section_name.clone(),
                    section_key,
                    key,
                    field: TextField::new(&format!("{} ({key})", entry.section_name)),
                });
                None
            }
            CellValue::Key(key) => Self::write_key(written, key),
            CellValue::Tempo(words) => Self::write_tempo(written, words),
            CellValue::Meter(meter) => match written {
                ArrangeRow::Start(_) => edit(ArrangeEdit::StartMeter(meter), None),
                ArrangeRow::Entry(entry) => edit(
                    ArrangeEdit::SectionMeter {
                        section_name: entry.section_name.clone(),
                        meter,
                    },
                    None,
                ),
                ArrangeRow::Change(_) => say_problem(
                    "The meter belongs to each section; a change line cannot change it.",
                ),
            },
        }
    }

    /// A click on a choice of an entry's key or tempo dialog; a closed
    /// Section choice stays unchosen.
    fn choose_entry_value(&mut self, choice: EntryValueChoice) {
        if let Some(
            ArrangeDialog::Key {
                entry: Some(entry), ..
            }
            | ArrangeDialog::Tempo {
                entry: Some(entry), ..
            },
        ) = self.dialog.as_mut()
            && (choice != EntryValueChoice::Section || entry.section_words.is_some())
        {
            entry.chosen = choice;
        }
    }

    /// A click on a key in the key grid: the key picker's choice, written
    /// at once; in an entry's dialog the choice waits for OK, since the
    /// choice above the keys says what the key is for.
    fn click_key(
        &mut self,
        choice: KeyChoice,
        context: &ArrangeContext<'_>,
    ) -> Option<ArrangeRequest> {
        match self.dialog.as_mut()? {
            ArrangeDialog::Key {
                choice: chosen,
                entry,
                ..
            } => {
                *chosen = choice;
                if let Some(entry) = entry {
                    entry.value_given();
                    return None;
                }
                self.confirm(context)
            }
            ArrangeDialog::NewSection(form) => {
                form.key = Some(choice);
                form.field = FormField::Key;
                None
            }
            _ => None,
        }
    }

    /// A click.
    pub fn click(
        &mut self,
        target: ArrangeTarget,
        double: bool,
        context: &ArrangeContext<'_>,
    ) -> Option<ArrangeRequest> {
        match target {
            ArrangeTarget::Cell { row, column } => {
                self.dialog = None;
                let already: bool = self.row == row && self.column == column;
                self.row = row;
                self.column = column;
                self.clamp(context.rows);
                // Key, meter and tempo open at once; a name opens on a
                // second click or a double-click, so a click can select the
                // row; plays take + and −.
                let opens: bool = match column {
                    ArrangeColumn::Key | ArrangeColumn::Meter | ArrangeColumn::Tempo => true,
                    ArrangeColumn::Name => double || already,
                    ArrangeColumn::Plays => false,
                };
                if opens && self.column == column {
                    return self.open_cell(context);
                }
                None
            }
            ArrangeTarget::KeyChoice { fifths, minor } => {
                let mode: Mode = if minor { Mode::Minor } else { Mode::Major };
                self.click_key(KeyChoice { fifths, mode }, context)
            }
            ArrangeTarget::EntryChoice(choice) => {
                self.choose_entry_value(choice);
                None
            }
            ArrangeTarget::NoKey => match self.dialog.as_mut()? {
                ArrangeDialog::Key {
                    can_clear: true,
                    place,
                    ..
                } => {
                    let place: DialogPlace = *place;
                    self.dialog = None;
                    self.cell_edit(place, CellValue::Key(None), context)
                }
                ArrangeDialog::NewSection(form) => {
                    form.key = None;
                    form.field = FormField::Key;
                    None
                }
                _ => None,
            },
            ArrangeTarget::MeterPreset {
                pulses_per_bar,
                pulses_per_whole_note,
            } => {
                let choice: MeterChoice = MeterChoice {
                    pulses_per_bar,
                    pulses_per_whole_note,
                };
                match self.dialog.as_mut()? {
                    ArrangeDialog::Meter { choice: chosen, .. } => {
                        *chosen = choice;
                        self.confirm(context)
                    }
                    ArrangeDialog::NewSection(form) => {
                        form.meter = choice;
                        form.field = FormField::Meter;
                        None
                    }
                    _ => None,
                }
            }
            ArrangeTarget::FormField(field) => {
                if let Some(ArrangeDialog::NewSection(form)) = self.dialog.as_mut() {
                    if field == FormField::CountIn && form.field == FormField::CountIn {
                        form.count_in = !form.count_in;
                    }
                    form.field = field;
                }
                None
            }
            ArrangeTarget::SectionChoice(index) => {
                if let Some(ArrangeDialog::AddEntry { chosen, .. }) = self.dialog.as_mut() {
                    *chosen = index;
                    if double {
                        return self.confirm(context);
                    }
                }
                None
            }
            ArrangeTarget::Confirm => self.confirm(context),
            ArrangeTarget::Cancel => {
                self.dialog = None;
                None
            }
            ArrangeTarget::Panel => None,
        }
    }
}

/// A value a dialog gives for a cell.
enum CellValue {
    Key(Option<Key>),
    Tempo(Option<String>),
    Meter(TimeSignature),
}

fn start_choice(key_there: Option<Key>) -> KeyChoice {
    key_there.map_or(
        KeyChoice {
            fifths: 0,
            mode: Mode::Major,
        },
        KeyChoice::of,
    )
}

/// Typing in a tempo field: digits and a point go in; + and − move the
/// number by 1 beat/min.
fn type_tempo(field: &mut TextField, typed: &str) {
    match typed {
        "+" | "-" => {
            let delta: i64 = if typed == "+" { 1000 } else { -1000 };
            let now: Option<u64> = tempo_words_from_typed(field.text())
                .ok()
                .and_then(|words: String| milli_beats_per_minute_of(&words));
            if let Some(milli) = now {
                let next: i64 = (i64::try_from(milli).unwrap_or(i64::MAX) + delta).max(1000);
                *field =
                    TextField::new(&beats_per_minute_text(u64::try_from(next).unwrap_or(1000)));
            }
        }
        _ => {
            let kept: String = typed
                .chars()
                .filter(|character: &char| character.is_ascii_digit() || *character == '.')
                .collect();
            field.insert(&kept);
        }
    }
}

fn edit_field(field: &mut TextField, key: ArrangeKey) {
    match key {
        ArrangeKey::Backspace => field.backspace(),
        ArrangeKey::Delete => field.delete(),
        ArrangeKey::Left => field.left(),
        ArrangeKey::Right => field.right(),
        ArrangeKey::Home => field.home(),
        ArrangeKey::End => field.end(),
        _ => {}
    }
}

fn form_key(form: &mut NewSectionForm, key: ArrangeKey) {
    let place: usize = FORM_FIELDS
        .iter()
        .position(|field: &FormField| *field == form.field)
        .unwrap_or(0);
    let step_field = |delta: isize| -> FormField {
        place
            .checked_add_signed(delta)
            .and_then(|next: usize| FORM_FIELDS.get(next))
            .copied()
            .unwrap_or(FORM_FIELDS[place])
    };
    match key {
        ArrangeKey::Up => form.field = step_field(-1),
        ArrangeKey::Down => form.field = step_field(1),
        ArrangeKey::NextField => {
            form.field = FORM_FIELDS[(place + 1) % FORM_FIELDS.len()];
        }
        _ => match form.field {
            FormField::Name => edit_field(&mut form.name, key),
            FormField::Tempo => edit_field(&mut form.tempo, key),
            FormField::Meter => match key {
                ArrangeKey::Left => form.meter.lower(-1),
                ArrangeKey::Right => form.meter.lower(1),
                ArrangeKey::Plus => form.meter.upper(1),
                ArrangeKey::Minus => form.meter.upper(-1),
                _ => {}
            },
            FormField::Key => match key {
                ArrangeKey::Left | ArrangeKey::Right => {
                    let mut choice: KeyChoice =
                        form.key.unwrap_or_else(|| start_choice(form.key_there));
                    choice.step(if key == ArrangeKey::Left { -1 } else { 1 });
                    form.key = Some(choice);
                }
                ArrangeKey::Delete | ArrangeKey::Backspace => form.key = None,
                _ => {}
            },
            FormField::CountIn => {}
        },
    }
}

/// The meter as the screen writes it.
#[must_use]
pub fn meter_text(choice: MeterChoice) -> String {
    choice.meter().map_or_else(
        |_| format!("{}/{}", choice.pulses_per_bar, choice.pulses_per_whole_note),
        meter_words,
    )
}

/// The row's cell nearest `wanted`, left to right in screen order, for a
/// row that lacks `wanted` (a change line has no meter).
fn nearest_column(columns: &[ArrangeColumn], wanted: ArrangeColumn) -> ArrangeColumn {
    const ORDER: [ArrangeColumn; 5] = [
        ArrangeColumn::Name,
        ArrangeColumn::Plays,
        ArrangeColumn::Key,
        ArrangeColumn::Meter,
        ArrangeColumn::Tempo,
    ];
    let place = |column: ArrangeColumn| -> usize {
        ORDER
            .iter()
            .position(|ordered: &ArrangeColumn| *ordered == column)
            .unwrap_or(0)
    };
    columns
        .iter()
        .copied()
        .min_by_key(|column: &ArrangeColumn| place(*column).abs_diff(place(wanted)))
        .unwrap_or(wanted)
}
