//! F1's editing state: which cell of which row is selected, and the dialog
//! open on it, if any: a section's new name, a tempo being typed, the key
//! picker, the meter picker, the list of sections to add an entry for, or
//! the new-section form. Keys, typed text and clicks come in; what they ask
//! of the song leaves as an [`ArrangeRequest`] for the session to write.
//! Nothing here touches the text.

use song_text::contents_text::parse_key;
use song_text::text_line::{is_meter_figures, parse_meter};
use vocabulary::key::{Key, Mode};
use vocabulary::pitch::{Accidental, NoteLetter, NoteName};
use vocabulary::time_signature::{MeterSign, TimeSignature};

use crate::arrangement::{ArrangeColumn, ArrangeRow, EntryRow, Origin, SectionRow};
use crate::composition_edits::{
    NewSection, WrittenMeter, beats_per_minute_text, milli_beats_per_minute_of,
    tempo_words_from_typed,
};
use crate::key_signature::{KeySignature, key_text};
use crate::session::MessageKind;
use crate::song_source::{EntryKeyChoice, SectionSource};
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
    /// The selected entry composed again after itself (`"`).
    Duplicate,
    /// The selected row's key dialog (K).
    KeyDialog,
    /// The selected row's tempo dialog (T).
    TempoDialog,
    /// The section settings form for the selected entry's section (S).
    SectionSettings,
    /// The same form with its key grid open, to choose the section's key
    /// (K in the Section Editor).
    SectionKey,
    /// Delete the selected entry's section and every entry that plays it,
    /// asking first (Shift+Delete in the other modes, which goes to F1).
    DeleteSection,
    /// Delete the selected row's object (Shift+Delete in F1): an entry, a
    /// change line, or a section from the sections list, asking first.
    DeleteObject,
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
    /// A radio button of the Plays row of an entry's tempo dialog.
    TempoPlays(TempoPlays),
    /// The Entry Tempo or Section Tempo field of an entry's tempo dialog.
    TempoField(EntryTempoRow),
    /// The Key or Tempo line of the change-line form.
    ChangeLineField(ChangeLineRow),
    /// A radio button of the Plays row of an entry's key dialog.
    KeyPlays(KeyPlays),
    /// The Entry Key row of an entry's key dialog.
    EntryKeyRow,
    /// The Section Key row of an entry's key dialog.
    SectionKeyRow,
    MeterPreset {
        pulses_per_bar: u8,
        pulses_per_whole_note: u8,
        sign: MeterSign,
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

/// The places of the new-section and section settings form, top to
/// bottom: its fields, then its Accept and Cancel buttons, so the form
/// needs no mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormField {
    Name,
    Meter,
    /// The meters after the first of a pattern the bars take in turn, as
    /// typed (`3/4`, `3/4 5/4`); empty for one meter.
    ThenMeters,
    /// How many empty bars a new section starts with.
    Bars,
    Key,
    Tempo,
    CountIn,
    Accept,
    Cancel,
}

const FORM_FIELDS: [FormField; 9] = [
    FormField::Name,
    FormField::Meter,
    FormField::ThenMeters,
    FormField::Bars,
    FormField::Key,
    FormField::Tempo,
    FormField::CountIn,
    FormField::Accept,
    FormField::Cancel,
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

    /// The next key ← or → along its row of the grid, a fifth away, in the
    /// same mode.
    fn step_in_mode(&mut self, fifths: i8) {
        self.fifths = (self.fifths + fifths).clamp(MOST_FLATS, MOST_SHARPS);
    }

    /// ↑ to the major row, ↓ to the minor row, in the same column: the
    /// relative key. Already on that row, it stays.
    fn move_to_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }
}

/// The meters the meter picker offers with one click: the figures, and
/// whether the meter is drawn as numbers or as C or ¢.
pub const METER_PRESETS: [(u8, u8, MeterSign); 14] = [
    (2, 4, MeterSign::Numbers),
    (3, 4, MeterSign::Numbers),
    (4, 4, MeterSign::Numbers),
    (4, 4, MeterSign::Common),
    (5, 4, MeterSign::Numbers),
    (6, 4, MeterSign::Numbers),
    (2, 2, MeterSign::Numbers),
    (2, 2, MeterSign::Cut),
    (3, 8, MeterSign::Numbers),
    (5, 8, MeterSign::Numbers),
    (6, 8, MeterSign::Numbers),
    (7, 8, MeterSign::Numbers),
    (9, 8, MeterSign::Numbers),
    (12, 8, MeterSign::Numbers),
];

/// The lower figures a meter may have (Song Notation, section 5).
const LOWER_FIGURES: [u8; 5] = [1, 2, 4, 8, 16];

/// Most pulses a bar may have in the picker; the song file's reader has
/// the last word on what it accepts.
const MOST_PULSES_PER_BAR: u8 = 32;

/// The meter picker's choice: the upper and lower figures, and whether the
/// meter is drawn as numbers or as C (4/4) or ¢ (2/2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterChoice {
    pub pulses_per_bar: u8,
    pub pulses_per_whole_note: u8,
    pub sign: MeterSign,
}

impl MeterChoice {
    /// 4/4, written as numbers: the picker's choice when nothing is written.
    pub const FOUR_FOUR: MeterChoice = MeterChoice {
        pulses_per_bar: 4,
        pulses_per_whole_note: 4,
        sign: MeterSign::Numbers,
    };

    #[must_use]
    pub fn of(meter: TimeSignature, sign: MeterSign) -> MeterChoice {
        MeterChoice {
            pulses_per_bar: meter.pulses_per_bar(),
            pulses_per_whole_note: meter.pulses_per_whole_note(),
            sign,
        }
    }

    /// # Errors
    ///
    /// When the figures make no meter the notation allows.
    pub fn meter(self) -> Result<WrittenMeter, String> {
        TimeSignature::new(self.pulses_per_bar, self.pulses_per_whole_note)
            .map(|meter: TimeSignature| WrittenMeter {
                meter,
                sign: self.sign,
            })
            .map_err(|_| {
                format!(
                    "{}/{} is not a meter the song can write. Choose another",
                    self.pulses_per_bar, self.pulses_per_whole_note
                )
            })
    }

    /// The upper figure changed: the meter is written as numbers from now.
    fn upper(&mut self, delta: i16) {
        self.sign = MeterSign::Numbers;
        let next: i16 = i16::from(self.pulses_per_bar) + delta;
        self.pulses_per_bar = u8::try_from(next.clamp(1, i16::from(MOST_PULSES_PER_BAR)))
            .unwrap_or(self.pulses_per_bar);
    }

    /// The lower figure changed: the meter is written as numbers from now.
    fn lower(&mut self, delta: isize) {
        self.sign = MeterSign::Numbers;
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

/// What an entry plays for its tempo, as the entry writes it: a tempo of
/// its own (`tempo 96 beats/min`), its section's
/// (`use_section_tempo_default`), or nothing, so the current song tempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoPlays {
    Entry,
    Section,
    CurrentSongTempo,
}

const TEMPO_PLAYS: [TempoPlays; 3] = [
    TempoPlays::Entry,
    TempoPlays::Section,
    TempoPlays::CurrentSongTempo,
];

impl TempoPlays {
    fn of(origin: Origin) -> TempoPlays {
        match origin {
            Origin::Entry => TempoPlays::Entry,
            Origin::Section => TempoPlays::Section,
            Origin::Composition => TempoPlays::CurrentSongTempo,
        }
    }

    /// The word the dialog shows, as the song's terms name it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            TempoPlays::Entry => "entry",
            TempoPlays::Section => "section",
            TempoPlays::CurrentSongTempo => "current_song_tempo",
        }
    }
}

/// The places of an entry's tempo dialog ↑ and ↓ move between, top to
/// bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryTempoRow {
    Plays,
    EntryTempo,
    SectionTempo,
    Accept,
    Cancel,
}

const ENTRY_TEMPO_ROWS: [EntryTempoRow; 5] = [
    EntryTempoRow::Plays,
    EntryTempoRow::EntryTempo,
    EntryTempoRow::SectionTempo,
    EntryTempoRow::Accept,
    EntryTempoRow::Cancel,
];

/// What the entry and its section write about tempo, as the dialog found
/// them; Accept writes only what differs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenTempos {
    pub plays: TempoPlays,
    /// The fields' text as they opened.
    pub entry_text: String,
    pub section_text: String,
    /// The section's tempo as written, kept when its field is left as it
    /// opened (a tempo in beats/s is not rewritten in beats/min).
    pub section_words: Option<String>,
}

/// An entry's tempo dialog (T). It sets what the entry plays (a radio
/// group), the entry's own tempo and its section's tempo, each typed in
/// its field. The current song tempo is shown, not edited. Choices wait in
/// the dialog: Accept writes them, as one step to undo; Cancel or Esc
/// drops them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryTempoDialog {
    /// The F1 row of the entry, and its place in the composition.
    pub row: usize,
    pub entry: usize,
    pub section_name: String,
    /// What the entry plays, as chosen: the radio button with the dot.
    pub plays: TempoPlays,
    /// The radio button ← and → have moved to; Space selects it.
    pub plays_cursor: TempoPlays,
    /// The entry's own tempo, as typed; empty: none.
    pub entry_tempo: TextField,
    /// The section's own tempo, as typed; empty: the section has none.
    pub section_tempo: TextField,
    /// What the entry plays with nothing written on it, as written.
    pub current_song_tempo: Option<String>,
    pub written: WrittenTempos,
    pub focus: EntryTempoRow,
}

impl EntryTempoDialog {
    fn section_has_tempo(&self) -> bool {
        !self.section_tempo.text().trim().is_empty()
    }

    /// The next place up or down.
    fn step_focus(&mut self, delta: isize) {
        let place: usize = ENTRY_TEMPO_ROWS
            .iter()
            .position(|row: &EntryTempoRow| *row == self.focus)
            .unwrap_or(0);
        if let Some(next) = place
            .checked_add_signed(delta)
            .and_then(|next: usize| ENTRY_TEMPO_ROWS.get(next))
        {
            self.focus = *next;
        }
    }

    /// The radio button the cursor moves to; `section` is passed over while
    /// the section has no tempo. Moving selects nothing.
    fn step_plays(&mut self, delta: isize) {
        let mut place: usize = TEMPO_PLAYS
            .iter()
            .position(|plays: &TempoPlays| *plays == self.plays_cursor)
            .unwrap_or(0);
        while let Some(next) = place
            .checked_add_signed(delta)
            .filter(|next: &usize| *next < TEMPO_PLAYS.len())
        {
            place = next;
            if TEMPO_PLAYS[place] != TempoPlays::Section || self.section_has_tempo() {
                self.plays_cursor = TEMPO_PLAYS[place];
                return;
            }
        }
    }

    /// Space on the Plays line: the radio button under the cursor is
    /// selected.
    fn select_plays(&mut self) {
        if self.focus == EntryTempoRow::Plays
            && (self.plays_cursor != TempoPlays::Section || self.section_has_tempo())
        {
            self.plays = self.plays_cursor;
        }
    }

    /// The field the cursor is on, if it is on one.
    fn field_mut(&mut self) -> Option<&mut TextField> {
        match self.focus {
            EntryTempoRow::EntryTempo => Some(&mut self.entry_tempo),
            EntryTempoRow::SectionTempo => Some(&mut self.section_tempo),
            EntryTempoRow::Plays | EntryTempoRow::Accept | EntryTempoRow::Cancel => None,
        }
    }

    /// What Accept writes: the section's tempo, and what the entry now
    /// writes about its tempo; `None` for what did not change.
    ///
    /// # Errors
    ///
    /// When a needed tempo is missing or a typed one is not a tempo, with
    /// what to type.
    fn changes(&self) -> Result<(Option<SectionTempoWrite>, Option<TempoChoice>), String> {
        let entry_text: &str = self.entry_tempo.text().trim();
        if self.plays == TempoPlays::Entry && entry_text.is_empty() {
            return Err(String::from("Type Entry Tempo."));
        }
        let section: Option<SectionTempoWrite> =
            if self.section_tempo.text() == self.written.section_text {
                None
            } else if self.section_has_tempo() {
                Some(SectionTempoWrite::Set(
                    tempo_words_from_typed(self.section_tempo.text())
                        .map_err(|problem: String| format!("Section Tempo: {problem}."))?,
                ))
            } else {
                Some(SectionTempoWrite::Remove)
            };
        let entry_changed: bool = self.plays != self.written.plays
            || (self.plays == TempoPlays::Entry
                && self.entry_tempo.text() != self.written.entry_text);
        let entry: Option<TempoChoice> = if entry_changed {
            Some(match self.plays {
                TempoPlays::Entry => TempoChoice::Own(
                    tempo_words_from_typed(entry_text)
                        .map_err(|problem: String| format!("Entry Tempo: {problem}."))?,
                ),
                TempoPlays::Section => TempoChoice::Section,
                TempoPlays::CurrentSongTempo => TempoChoice::CurrentSongTempo,
            })
        } else {
            None
        };
        Ok((section, entry))
    }
}

/// The places of the change-line form ↑ and ↓ move between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeLineRow {
    Key,
    Tempo,
    Accept,
    Cancel,
}

const CHANGE_LINE_ROWS: [ChangeLineRow; 4] = [
    ChangeLineRow::Key,
    ChangeLineRow::Tempo,
    ChangeLineRow::Accept,
    ChangeLineRow::Cancel,
];

/// A key or tempo change line to add (E, Key or Tempo change): its key,
/// chosen in the key grid, and its tempo, typed; either may be empty, not
/// both. Nothing is written before Accept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeLineForm {
    /// The row the line goes after.
    pub after_row: usize,
    /// `None`: no key on the line.
    pub key: Option<Key>,
    /// Empty: no tempo on the line.
    pub tempo: TextField,
    /// The key in force there, where the grid opens when no key is chosen.
    pub key_there: Option<Key>,
    pub focus: ChangeLineRow,
    /// The key grid's cursor while a key is chosen; `None` while the grid
    /// is only shown.
    pub grid: Option<KeyChoice>,
}

impl ChangeLineForm {
    fn new(after_row: usize, key_there: Option<Key>) -> ChangeLineForm {
        ChangeLineForm {
            after_row,
            key: None,
            tempo: TextField::new(""),
            key_there,
            focus: ChangeLineRow::Key,
            grid: None,
        }
    }

    fn step_focus(&mut self, delta: isize) {
        let place: usize = CHANGE_LINE_ROWS
            .iter()
            .position(|row: &ChangeLineRow| *row == self.focus)
            .unwrap_or(0);
        if let Some(next) = place
            .checked_add_signed(delta)
            .and_then(|next: usize| CHANGE_LINE_ROWS.get(next))
        {
            self.focus = *next;
        }
    }
}

/// What Accept in an entry's tempo dialog writes on the section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionTempoWrite {
    Set(String),
    Remove,
}

/// What Accept in an entry's tempo dialog writes on the entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TempoChoice {
    Own(String),
    Section,
    CurrentSongTempo,
}

/// What an entry plays for its key, as the entry writes it: a key of its
/// own (`key D major`), its section's (`use_section_key_default`), or
/// nothing, so the current song key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPlays {
    Entry,
    Section,
    CurrentSongKey,
}

const KEY_PLAYS: [KeyPlays; 3] = [KeyPlays::Entry, KeyPlays::Section, KeyPlays::CurrentSongKey];

impl KeyPlays {
    /// What the entry plays, from what it writes: `use_song_key` plays the
    /// current song key; with nothing written it plays the key line above
    /// it (`origin` the composition), else its section's key.
    fn of(written: &EntryKeyChoice, origin: Origin) -> KeyPlays {
        match (written, origin) {
            (EntryKeyChoice::SectionKeyOverride(_), _) => KeyPlays::Entry,
            (EntryKeyChoice::UseSectionKeyDefault, _)
            | (EntryKeyChoice::Inherited, Origin::Section | Origin::Entry) => KeyPlays::Section,
            (EntryKeyChoice::UseSongKey, _) | (EntryKeyChoice::Inherited, Origin::Composition) => {
                KeyPlays::CurrentSongKey
            }
        }
    }

    /// The word the dialog shows, as the song's terms name it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            KeyPlays::Entry => "entry",
            KeyPlays::Section => "section",
            KeyPlays::CurrentSongKey => "current_song_key",
        }
    }
}

/// The places of an entry's key dialog ↑ and ↓ move between, top to
/// bottom, so the dialog needs no mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKeyRow {
    Plays,
    EntryKey,
    SectionKey,
    Accept,
    Cancel,
}

const ENTRY_KEY_ROWS: [EntryKeyRow; 5] = [
    EntryKeyRow::Plays,
    EntryKeyRow::EntryKey,
    EntryKeyRow::SectionKey,
    EntryKeyRow::Accept,
    EntryKeyRow::Cancel,
];

/// What the entry and its section write about keys, as the dialog found
/// them; Accept writes only what differs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenKeys {
    pub plays: KeyPlays,
    pub entry_key: Option<Key>,
    pub section_key: Option<Key>,
    /// What the entry writes about its key, as written.
    pub choice: EntryKeyChoice,
}

/// An entry's key dialog (K). It sets what the entry plays (a radio
/// group), the entry's own key, and its section's key. The current song
/// key is shown, not edited. Choices wait in the dialog: Accept writes
/// them, as one step to undo; Cancel or Esc drops them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryKeyDialog {
    /// The F1 row of the entry, and its place in the composition.
    pub row: usize,
    pub entry: usize,
    pub section_name: String,
    /// What the entry plays, as chosen: the radio button with the dot.
    pub plays: KeyPlays,
    /// The radio button ← and → have moved to; Space selects it.
    pub plays_cursor: KeyPlays,
    /// The entry's own key, as chosen; `None`: none selected. Written only
    /// when the entry plays `entry`.
    pub entry_key: Option<Key>,
    /// The section's own key, as chosen; `None` for the count-in, which
    /// has none.
    pub section_key: Option<Key>,
    /// What the entry plays with nothing written on it.
    pub current_song_key: Option<Key>,
    pub written: WrittenKeys,
    pub focus: EntryKeyRow,
    /// The key grid's cursor while a key is chosen for the focused row;
    /// `None` while the grid is only shown.
    pub grid: Option<KeyChoice>,
}

impl EntryKeyDialog {
    /// The next place up or down; the Section Key row is passed over when
    /// the section has no key of its own.
    fn step_focus(&mut self, delta: isize) {
        let mut place: usize = ENTRY_KEY_ROWS
            .iter()
            .position(|row: &EntryKeyRow| *row == self.focus)
            .unwrap_or(0);
        while let Some(next) = place
            .checked_add_signed(delta)
            .filter(|next: &usize| *next < ENTRY_KEY_ROWS.len())
        {
            place = next;
            if ENTRY_KEY_ROWS[place] != EntryKeyRow::SectionKey || self.section_key.is_some() {
                self.focus = ENTRY_KEY_ROWS[place];
                return;
            }
        }
    }

    /// The key the entry plays with the choices as they stand.
    #[must_use]
    pub fn played_key(&self) -> Option<Key> {
        match self.plays {
            KeyPlays::Entry => self.entry_key,
            KeyPlays::Section => self.section_key,
            KeyPlays::CurrentSongKey => self.current_song_key,
        }
    }

    /// The radio button the cursor moves to; `section` is passed over when
    /// the section has no key of its own. Moving selects nothing.
    fn step_plays(&mut self, delta: isize) {
        let mut place: usize = KEY_PLAYS
            .iter()
            .position(|plays: &KeyPlays| *plays == self.plays_cursor)
            .unwrap_or(0);
        while let Some(next) = place
            .checked_add_signed(delta)
            .filter(|next: &usize| *next < KEY_PLAYS.len())
        {
            place = next;
            if KEY_PLAYS[place] != KeyPlays::Section || self.section_key.is_some() {
                self.plays_cursor = KEY_PLAYS[place];
                return;
            }
        }
    }

    /// Space on the Plays line: the radio button under the cursor is
    /// selected.
    fn select_plays(&mut self) {
        if self.focus == EntryKeyRow::Plays && self.grid.is_none() {
            self.plays = self.plays_cursor;
        }
    }

    /// What Accept writes: the section's new key, and what the entry now
    /// writes about its key; `None` for what did not change.
    fn changes(&self) -> (Option<Key>, Option<EntryKeyChoice>) {
        let section: Option<Key> = self
            .section_key
            .filter(|key: &Key| Some(*key) != self.written.section_key);
        let entry_changed: bool = self.plays != self.written.plays
            || (self.plays == KeyPlays::Entry && self.entry_key != self.written.entry_key);
        let entry: Option<EntryKeyChoice> = if entry_changed {
            match (self.plays, self.entry_key) {
                (KeyPlays::Entry, Some(key)) => {
                    Some(EntryKeyChoice::SectionKeyOverride(key_text(key)))
                }
                // Refused before this: Accept asks for an entry key.
                (KeyPlays::Entry, None) => None,
                (KeyPlays::Section, _) => Some(EntryKeyChoice::UseSectionKeyDefault),
                (KeyPlays::CurrentSongKey, _) => Some(EntryKeyChoice::UseSongKey),
            }
        } else {
            None
        };
        (section, entry)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSectionForm {
    pub name: TextField,
    pub meter: MeterChoice,
    /// The meters after the first of a pattern, as typed (`3/4 5/4`).
    pub then_meters: TextField,
    /// A new section's empty bars, as typed; a section's settings do not
    /// change its bars (F3 does).
    pub bars: TextField,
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
    /// The key grid's cursor while a key is chosen; `None` while the grid
    /// is only shown.
    pub grid: Option<KeyChoice>,
    /// Opened by K in the Section Editor to choose the key alone: Enter in
    /// the grid writes the key at once, as a key dialog does.
    pub key_only: bool,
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
    /// D on a row of the sections list: the name of a copy of the section.
    CopySection {
        section_name: String,
        field: TextField,
    },
    /// The tempo field of the start or a change line.
    Tempo {
        place: DialogPlace,
        field: TextField,
    },
    /// An entry's tempo dialog.
    EntryTempo(EntryTempoDialog),
    /// The key picker of the start or a change line.
    Key {
        place: DialogPlace,
        choice: KeyChoice,
        can_clear: bool,
    },
    /// An entry's key dialog.
    EntryKey(EntryKeyDialog),
    Meter {
        place: DialogPlace,
        choice: MeterChoice,
    },
    /// E: "Add an Entry to the Song". `chosen` 0 is the Key or Tempo
    /// change; 1 and up are the sections in `names`, in order.
    AddEntry {
        after_row: usize,
        names: Vec<String>,
        chosen: usize,
    },
    /// A key or tempo change line to add after `after_row`.
    NewChange(ChangeLineForm),
    NewSection(NewSectionForm),
    /// Delete a section and the entries that play it: Enter on Delete does
    /// it; the arrows move between Delete and Cancel.
    ConfirmDeleteSection {
        section_name: String,
        entry_count: usize,
        /// The button the cursor is on.
        button: DeleteButton,
    },
}

/// The buttons of the question before a section is deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteButton {
    Delete,
    Cancel,
}

/// A change F1 asks the session to write into the song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrangeEdit {
    StartKey(Key),
    StartMeter(WrittenMeter),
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
    /// What an entry's tempo dialog accepted, as one step: the section's
    /// tempo, and what the entry now writes about its tempo; `None` for what
    /// did not change.
    EntryTempos {
        entry: usize,
        section_name: String,
        section_tempo: Option<SectionTempoWrite>,
        entry_tempo: Option<TempoChoice>,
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
        meter: WrittenMeter,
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
    /// A copy of a section under a new name, after it; no entry plays it.
    CopySection {
        section_name: String,
        new_name: String,
    },
    /// A section moved one place earlier or later among the sections.
    MoveSection {
        section_name: String,
        delta: isize,
    },
    /// What an entry's key dialog accepted, as one step: the section's new
    /// key, its written notes moved with it, and what the entry now writes
    /// about its key; `None` for what did not change.
    EntryKeys {
        entry: usize,
        section_name: String,
        section_key: Option<Key>,
        entry_choice: Option<EntryKeyChoice>,
    },
    AddEntry {
        after_row: usize,
        section_name: String,
    },
    /// A key or tempo change line after `after_row`: a key, a tempo or
    /// both.
    AddChange {
        after_row: usize,
        key: Option<Key>,
        tempo_words: Option<String>,
    },
    NewSection {
        after_row: usize,
        section: NewSection,
        /// How many empty bars it starts with: 1 or more.
        bar_count: u32,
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
                ArrangeRow::Section(section) => {
                    section.key_words.as_deref().and_then(key_from_words)
                }
            })
    }

    /// The section a row names: an entry's, or a row of the sections list.
    fn section_at(&self, row: usize) -> Option<&str> {
        match self.rows.get(row)? {
            ArrangeRow::Entry(entry) => Some(entry.section_name.as_str()),
            ArrangeRow::Section(section) => Some(section.section_name.as_str()),
            ArrangeRow::Start(_) | ArrangeRow::Change(_) => None,
        }
    }

    /// The composition row a new row goes after: the selected row, or,
    /// from the sections list, the composition's last row, so it goes at
    /// the end of the song.
    fn composition_row(&self, row: usize) -> usize {
        match self.rows.get(row) {
            Some(selected) if selected.in_composition() => row,
            _ => self
                .rows
                .iter()
                .rposition(ArrangeRow::in_composition)
                // No composition rows: row 0, which the writer refuses with
                // its own message.
                .unwrap_or(0),
        }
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

    /// An entry's key dialog as the song stands; `None` for the start or a
    /// change line.
    fn entry_key_dialog(&self, row: usize) -> Option<EntryKeyDialog> {
        let ArrangeRow::Entry(entry) = self.rows.get(row)? else {
            return None;
        };
        let view: &EntryView = self.entry_view(entry.entry_index)?;
        let plays: KeyPlays = KeyPlays::of(&entry.key_choice, entry.key_origin);
        // As the section writes it: the timeline has no key for a muted
        // entry whose section was never built.
        let section_key: Option<Key> = self
            .sections
            .iter()
            .find(|section: &&SectionSource| section.name == entry.section_name)
            .and_then(|section: &SectionSource| section.key_words.as_deref())
            .and_then(key_from_words);
        // The current song key, what `use_song_key` plays: the last key line
        // above, else the song's starting key.
        let current_song_key: Option<Key> = self
            .song_words_above(row, |above: &ArrangeRow| match above {
                ArrangeRow::Change(change) => change.key_words.clone(),
                ArrangeRow::Start(_) | ArrangeRow::Entry(_) | ArrangeRow::Section(_) => None,
            })
            .as_deref()
            .and_then(key_from_words)
            .or_else(|| match self.rows.first() {
                Some(ArrangeRow::Start(start)) => {
                    start.key_words.as_deref().and_then(key_from_words)
                }
                _ => None,
            });
        let entry_key: Option<Key> = if plays == KeyPlays::Entry {
            view.key
        } else {
            None
        };
        Some(EntryKeyDialog {
            row,
            entry: entry.entry_index,
            section_name: entry.section_name.clone(),
            plays,
            plays_cursor: plays,
            entry_key,
            section_key,
            current_song_key,
            written: WrittenKeys {
                plays,
                entry_key,
                section_key,
                choice: entry.key_choice.clone(),
            },
            focus: EntryKeyRow::Plays,
            grid: None,
        })
    }

    /// An entry's tempo dialog as the song stands; `None` for the start or
    /// a change line.
    fn entry_tempo_dialog(&self, row: usize) -> Option<EntryTempoDialog> {
        let ArrangeRow::Entry(entry) = self.rows.get(row)? else {
            return None;
        };
        let plays: TempoPlays = TempoPlays::of(entry.tempo_origin);
        let section_words: Option<String> = self
            .sections
            .iter()
            .find(|section: &&SectionSource| section.name == entry.section_name)
            .and_then(|section: &SectionSource| section.tempo_words.clone());
        let entry_text: String = tempo_field_text(entry.entry_tempo_words.as_deref());
        let section_text: String = tempo_field_text(section_words.as_deref());
        Some(EntryTempoDialog {
            row,
            entry: entry.entry_index,
            section_name: entry.section_name.clone(),
            plays,
            plays_cursor: plays,
            entry_tempo: TextField::new(&entry_text),
            section_tempo: TextField::new(&section_text),
            current_song_tempo: self.song_words_above(row, |above: &ArrangeRow| match above {
                ArrangeRow::Start(start) => start.tempo_words.clone(),
                ArrangeRow::Change(change) => change.tempo_words.clone(),
                ArrangeRow::Entry(_) | ArrangeRow::Section(_) => None,
            }),
            written: WrittenTempos {
                plays,
                entry_text,
                section_text,
                section_words,
            },
            focus: EntryTempoRow::Plays,
        })
    }
}

/// A tempo as its field shows it: the number alone in beats/min, as it is
/// typed; another unit as written; empty for none.
fn tempo_field_text(words: Option<&str>) -> String {
    words.map_or_else(String::new, |words: &str| {
        words
            .strip_suffix(" beats/min")
            .unwrap_or(words)
            .to_string()
    })
}

/// `E minor` as a key.
#[must_use]
pub fn key_from_words(words: &str) -> Option<Key> {
    let (tonic, mode): (&str, &str) = words.split_once(' ')?;
    parse_key(tonic, mode).ok()
}

/// The meter as the song writes it (`3/4`, `C`, `CC`), as the picker's
/// choice.
fn meter_from_words(words: &str) -> Option<MeterChoice> {
    song_text::text_line::parse_meter_with_sign(words)
        .ok()
        .map(|(meter, sign): (TimeSignature, MeterSign)| MeterChoice::of(meter, sign))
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
            ArrangeKey::MoveRowUp => return self.move_row(-1, context),
            ArrangeKey::MoveRowDown => return self.move_row(1, context),
            ArrangeKey::NewSection => self.open_new_section(context),
            ArrangeKey::SectionSettings => return self.open_section_settings(context),
            ArrangeKey::SectionKey => return self.open_section_key(context),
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
            ArrangeKey::DeleteObject => return self.delete_object(context),
            ArrangeKey::AddEntry => {
                self.dialog = Some(ArrangeDialog::AddEntry {
                    after_row: context.composition_row(self.row),
                    names: context.section_names.clone(),
                    chosen: 0,
                });
            }
            ArrangeKey::Duplicate => return self.duplicate(context),
            ArrangeKey::Escape
            | ArrangeKey::Backspace
            | ArrangeKey::Home
            | ArrangeKey::End
            | ArrangeKey::NextField => {}
        }
        None
    }

    /// Alt+↑ / Alt+↓: the selected row one place earlier or later. On a row
    /// of the sections list, the section moves among the sections, and the
    /// cursor with it.
    fn move_row(&self, delta: isize, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        let then_row: Option<usize> = self.row.checked_add_signed(delta);
        if let Some(ArrangeRow::Section(section)) = context.rows.get(self.row) {
            return edit(
                ArrangeEdit::MoveSection {
                    section_name: section.section_name.clone(),
                    delta,
                },
                then_row.filter(|row: &usize| {
                    context
                        .rows
                        .get(*row)
                        .is_some_and(|row: &ArrangeRow| !row.in_composition())
                }),
            );
        }
        edit(
            ArrangeEdit::MoveRow {
                row: self.row,
                delta,
            },
            then_row,
        )
    }

    /// `"`: the selected entry composed again after itself; on a row of the
    /// sections list, a copy of the section under a name asked for.
    fn duplicate(&mut self, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        if let Some(ArrangeRow::Section(section)) = context.rows.get(self.row) {
            self.dialog = Some(ArrangeDialog::CopySection {
                section_name: section.section_name.clone(),
                field: TextField::new(&format!("{} copy", section.section_name)),
            });
            return None;
        }
        let Some(entry) = self.selected_entry(context.rows) else {
            return say_problem("Select an entry or a section to write it again.");
        };
        edit(ArrangeEdit::Duplicate(entry), Some(self.row + 1))
    }

    /// Asks whether to delete the selected entry's section, saying how many
    /// entries go with it.
    fn ask_delete_section(&mut self, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        let Some(section_name) = context.section_at(self.row).map(str::to_string) else {
            return say_problem("Select an entry or a section to delete a section.");
        };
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
            // It opens on Delete, so Enter alone deletes, as it always has.
            button: DeleteButton::Delete,
        });
        None
    }

    /// The settings form, filled with the selected entry's section as it is
    /// written: its name, meter, own key, own tempo and count-in.
    fn open_section_settings(&mut self, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        self.open_section_settings_at(context, FormField::Name)
    }

    /// The settings form on Key with the key grid open, on the section's
    /// own key (or the key in force there, for a section with none). A new
    /// key moves the section's notes and chord numerals with it, as the
    /// form always does.
    fn open_section_key(&mut self, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        let request: Option<ArrangeRequest> =
            self.open_section_settings_at(context, FormField::Key);
        if let Some(ArrangeDialog::NewSection(form)) = self.dialog.as_mut() {
            form.grid = form.key.or(form.key_there.map(KeyChoice::of));
            form.key_only = true;
        }
        request
    }

    /// The section settings form on `field`, for the selected entry's
    /// section or the selected row of the sections list.
    fn open_section_settings_at(
        &mut self,
        context: &ArrangeContext<'_>,
        field: FormField,
    ) -> Option<ArrangeRequest> {
        let Some(name) = context.section_at(self.row).map(str::to_string) else {
            return say_problem("Select an entry or a section to change a section's settings.");
        };
        let Some(section) = context
            .sections
            .iter()
            .find(|section: &&SectionSource| section.name == name)
        else {
            return say_problem(&format!("The song has no section \"{name}\"."));
        };
        // The first meter, and the meters of a pattern after it.
        let meter_words: Vec<&str> = section
            .meter_words
            .as_deref()
            .map_or_else(Vec::new, |words: &str| words.split_whitespace().collect());
        let Some(meter_choice) = meter_words.first().copied().and_then(meter_from_words) else {
            return say_problem(&format!(
                "\"{name}\" writes no meter. Add one, e.g. meter 4/4."
            ));
        };
        let then_meters: String = meter_words.get(1..).unwrap_or_default().join(" ");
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
            meter: meter_choice,
            then_meters: TextField::new(&then_meters),
            key: section
                .key_words
                .as_deref()
                .and_then(key_from_words)
                .map(KeyChoice::of),
            bars: TextField::new(""),
            tempo: TextField::new(&tempo_text),
            count_in: section.count_in,
            field,
            after_row: self.row,
            key_there: context.key_at(self.row),
            editing: Some(EditedSection {
                name,
                tempo_words: section.tempo_words.clone(),
                tempo_text,
            }),
            grid: None,
            key_only: false,
        }));
        None
    }

    fn open_new_section(&mut self, context: &ArrangeContext<'_>) {
        self.dialog = Some(ArrangeDialog::NewSection(NewSectionForm {
            name: TextField::new(""),
            meter: MeterChoice::FOUR_FOUR,
            then_meters: TextField::new(""),
            // Every section but the count-in writes a key of its own: the
            // form shows the one it will write, the key in force there.
            key: context.key_at(self.row).map(KeyChoice::of),
            bars: TextField::new("1"),
            tempo: TextField::new(""),
            count_in: false,
            field: FormField::Name,
            // From the sections list, the new entry goes at the end.
            after_row: context.composition_row(self.row),
            key_there: context.key_at(self.row),
            editing: None,
            grid: None,
            key_only: false,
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
            // A row of the sections list: the section settings form, on the
            // cell's field.
            (ArrangeRow::Section(_), column) => {
                let field: FormField = match column {
                    ArrangeColumn::Key => FormField::Key,
                    ArrangeColumn::Meter => FormField::Meter,
                    ArrangeColumn::Tempo => FormField::Tempo,
                    ArrangeColumn::Name | ArrangeColumn::Plays => FormField::Name,
                };
                self.open_section_settings_at(context, field)
            }
            (ArrangeRow::Entry(entry), ArrangeColumn::Name) => {
                self.dialog = Some(ArrangeDialog::Rename {
                    section_name: entry.section_name.clone(),
                    field: TextField::new(&entry.section_name),
                });
                None
            }
            (ArrangeRow::Change(_), ArrangeColumn::Name) => {
                say_problem("A change line has no name. Shift+Delete removes it.")
            }
            (_, ArrangeColumn::Plays) => {
                say_problem("Press + or - to play the entry more or fewer times.")
            }
            (ArrangeRow::Entry(_), ArrangeColumn::Key) => {
                self.dialog = context
                    .entry_key_dialog(self.row)
                    .map(ArrangeDialog::EntryKey);
                None
            }
            (ArrangeRow::Start(_) | ArrangeRow::Change(_), ArrangeColumn::Key) => {
                let key: Option<Key> = match row {
                    ArrangeRow::Change(change) => {
                        change.key_words.as_deref().and_then(key_from_words)
                    }
                    _ => None,
                }
                .or_else(|| context.key_at(self.row));
                self.dialog = Some(ArrangeDialog::Key {
                    place,
                    choice: start_choice(key),
                    can_clear: matches!(row, ArrangeRow::Change(_)),
                });
                None
            }
            (ArrangeRow::Start(start), ArrangeColumn::Meter) => {
                let meter: Option<MeterChoice> =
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
                let meter: Option<MeterChoice> =
                    context.entry_view(entry.entry_index).and_then(|view| {
                        view.meter
                            .map(|meter| MeterChoice::of(meter, view.meter_sign))
                    });
                self.open_meter(place, meter);
                None
            }
            (ArrangeRow::Entry(_), ArrangeColumn::Tempo) => {
                self.dialog = context
                    .entry_tempo_dialog(self.row)
                    .map(ArrangeDialog::EntryTempo);
                None
            }
            (ArrangeRow::Start(_) | ArrangeRow::Change(_), ArrangeColumn::Tempo) => {
                let milli: Option<u64> = self.tempo_here(context);
                self.dialog = Some(ArrangeDialog::Tempo {
                    place,
                    field: TextField::new(&milli.map_or_else(String::new, beats_per_minute_text)),
                });
                None
            }
            (ArrangeRow::Start(_), ArrangeColumn::Name)
            | (ArrangeRow::Change(_), ArrangeColumn::Meter) => None,
        }
    }

    fn open_meter(&mut self, place: DialogPlace, meter: Option<MeterChoice>) {
        self.dialog = Some(ArrangeDialog::Meter {
            place,
            choice: meter.unwrap_or(MeterChoice::FOUR_FOUR),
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
            ArrangeRow::Section(section) => section
                .tempo_words
                .as_deref()
                .and_then(milli_beats_per_minute_of),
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
            ArrangeRow::Section(_) => {
                say_problem("Press Enter to change the section's tempo in its settings.")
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
            ArrangeRow::Section(_) => {
                say_problem("Press Enter to change the section's key in its settings.")
            }
        }
    }

    /// Shift+Delete: the selected row's object goes. An entry or a change
    /// line is removed (Ctrl+Z brings it back); a section, with every entry
    /// that plays it, after asking.
    fn delete_object(&mut self, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        match context.rows.get(self.row)? {
            ArrangeRow::Start(_) => {
                say_problem("The song's start keeps its key, meter and tempo. Change them instead.")
            }
            ArrangeRow::Section(_) => self.ask_delete_section(context),
            ArrangeRow::Entry(entry) => edit(ArrangeEdit::RemoveEntry(entry.entry_index), None),
            ArrangeRow::Change(change) => edit(ArrangeEdit::RemoveChange(change.line_index), None),
        }
    }

    /// Delete on the selected cell: an entry's or change line's own key or
    /// tempo goes (the entry then plays what it inherits). Rows and sections
    /// are deleted with Shift+Delete, as every object is.
    fn clear_cell(&mut self, context: &ArrangeContext<'_>) -> Option<ArrangeRequest> {
        let row: &ArrangeRow = context.rows.get(self.row)?;
        match (row, self.column) {
            (ArrangeRow::Start(_), _) => {
                say_problem("The song's start keeps its key, meter and tempo. Change them instead.")
            }
            (ArrangeRow::Section(_), _) => say_problem("Shift+Delete deletes a section."),
            (ArrangeRow::Entry(_), ArrangeColumn::Name) => {
                say_problem("Shift+Delete removes the entry.")
            }
            (ArrangeRow::Change(_), ArrangeColumn::Name) => {
                say_problem("Shift+Delete removes the change line.")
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
            ArrangeDialog::Rename { field, .. } | ArrangeDialog::CopySection { field, .. } => {
                field.insert(typed);
            }
            ArrangeDialog::Tempo { field, .. } => type_tempo(field, typed),
            // On the change line's Tempo, digits, a point, + and − go in.
            ArrangeDialog::NewChange(form) => {
                if form.focus == ChangeLineRow::Tempo && form.grid.is_none() {
                    type_tempo(&mut form.tempo, typed);
                }
            }
            // Space on Plays selects the radio button under the cursor; on
            // a tempo field, digits, a point, + and − go into it.
            ArrangeDialog::EntryTempo(dialog) => {
                if dialog.focus == EntryTempoRow::Plays {
                    if typed == " " {
                        dialog.select_plays();
                    }
                } else if let Some(field) = dialog.field_mut() {
                    type_tempo(field, typed);
                }
            }
            ArrangeDialog::Meter { choice, .. } => match typed {
                "+" => choice.upper(1),
                "-" => choice.upper(-1),
                _ => {}
            },
            // Space selects the radio button under the cursor.
            ArrangeDialog::EntryKey(dialog) => {
                if typed == " " {
                    dialog.select_plays();
                }
            }
            // The key grids take arrows only.
            ArrangeDialog::Key { .. }
            | ArrangeDialog::AddEntry { .. }
            | ArrangeDialog::ConfirmDeleteSection { .. } => {}
            ArrangeDialog::NewSection(form) => match form.field {
                FormField::Name => form.name.insert(typed),
                // Digits only: a whole number of bars.
                FormField::Bars => {
                    if typed.chars().all(|digit: char| digit.is_ascii_digit()) {
                        form.bars.insert(typed);
                    }
                }
                FormField::Tempo => type_tempo(&mut form.tempo, typed),
                // Figures, slashes and spaces: `3/4 5/4`.
                FormField::ThenMeters => {
                    if typed.chars().all(|character: char| {
                        character.is_ascii_digit() || matches!(character, '/' | ' ')
                    }) {
                        form.then_meters.insert(typed);
                    }
                }
                FormField::Meter => match typed {
                    "+" => form.meter.upper(1),
                    "-" => form.meter.upper(-1),
                    _ => {}
                },
                FormField::Key | FormField::Accept | FormField::Cancel => {}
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
        if let Some(ArrangeDialog::EntryKey(dialog)) = self.dialog.as_mut() {
            return match Self::entry_key_dialog_key(dialog, key) {
                EntryKeyOutcome::Stay => None,
                EntryKeyOutcome::Close => {
                    self.dialog = None;
                    None
                }
                EntryKeyOutcome::Accept => self.accept_entry_key(),
            };
        }
        if let Some(ArrangeDialog::NewSection(form)) = self.dialog.as_mut() {
            match form_enter_or_grid(form, key) {
                Some(FormOutcome::Stay) => return None,
                Some(FormOutcome::Close) => {
                    self.dialog = None;
                    return None;
                }
                Some(FormOutcome::Accept) => return self.confirm(context),
                // The other keys move between the fields and edit them.
                None => {}
            }
        }
        if let Some(ArrangeDialog::NewChange(form)) = self.dialog.as_mut() {
            return match Self::change_line_key(form, key) {
                EntryKeyOutcome::Stay => None,
                EntryKeyOutcome::Close => {
                    self.dialog = None;
                    None
                }
                EntryKeyOutcome::Accept => self.accept_change_line(),
            };
        }
        if let Some(ArrangeDialog::EntryTempo(dialog)) = self.dialog.as_mut() {
            return match Self::entry_tempo_dialog_key(dialog, key) {
                EntryKeyOutcome::Stay => None,
                EntryKeyOutcome::Close => {
                    self.dialog = None;
                    None
                }
                EntryKeyOutcome::Accept => self.accept_entry_tempo(),
            };
        }
        if key == ArrangeKey::Escape {
            self.dialog = None;
            return None;
        }
        if key == ArrangeKey::Enter {
            return self.confirm(context);
        }
        let dialog: &mut ArrangeDialog = self.dialog.as_mut()?;
        match dialog {
            ArrangeDialog::Tempo { field, .. }
            | ArrangeDialog::Rename { field, .. }
            | ArrangeDialog::CopySection { field, .. } => {
                edit_field(field, key);
            }
            ArrangeDialog::Key {
                choice,
                can_clear,
                place,
            } => match key {
                ArrangeKey::Left => choice.step_in_mode(-1),
                ArrangeKey::Right => choice.step_in_mode(1),
                ArrangeKey::Up => choice.move_to_mode(Mode::Major),
                ArrangeKey::Down => choice.move_to_mode(Mode::Minor),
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
            // The change is choice 0, so the last section is choice
            // `names.len()`.
            ArrangeDialog::AddEntry { names, chosen, .. } => match key {
                ArrangeKey::Up => *chosen = chosen.saturating_sub(1),
                ArrangeKey::Down => *chosen = (*chosen + 1).min(names.len()),
                _ => {}
            },
            ArrangeDialog::NewSection(form) => form_key(form, key),
            // The arrows move between Delete and Cancel, side by side.
            ArrangeDialog::ConfirmDeleteSection { button, .. } => match key {
                ArrangeKey::Left | ArrangeKey::Up => *button = DeleteButton::Delete,
                ArrangeKey::Right | ArrangeKey::Down => *button = DeleteButton::Cancel,
                _ => {}
            },
            // Handled above.
            ArrangeDialog::EntryKey(_)
            | ArrangeDialog::EntryTempo(_)
            | ArrangeDialog::NewChange(_) => {}
        }
        None
    }

    /// A key in an entry's key dialog. ↑ ↓ move through Plays, Entry Key,
    /// Section Key, Accept and Cancel. On Plays, ← → move between the
    /// radio buttons and Space (typed text) selects one. Enter on Entry Key
    /// or Section Key opens the key grid; in it ← → move along the row, ↑
    /// to major and ↓ to minor in the same column, Enter puts the key on
    /// the line, Esc goes back to the line without it. Nothing is written
    /// before Accept.
    fn entry_key_dialog_key(dialog: &mut EntryKeyDialog, key: ArrangeKey) -> EntryKeyOutcome {
        if let Some(choice) = dialog.grid.as_mut() {
            match key {
                ArrangeKey::Left => choice.step_in_mode(-1),
                ArrangeKey::Right => choice.step_in_mode(1),
                ArrangeKey::Up => choice.move_to_mode(Mode::Major),
                ArrangeKey::Down => choice.move_to_mode(Mode::Minor),
                ArrangeKey::Escape => dialog.grid = None,
                ArrangeKey::Enter => {
                    let picked: Key = choice.key();
                    dialog.grid = None;
                    return Self::entry_key_picked(dialog, picked);
                }
                _ => {}
            }
            return EntryKeyOutcome::Stay;
        }
        match (key, dialog.focus) {
            (ArrangeKey::Escape, _) | (ArrangeKey::Enter, EntryKeyRow::Cancel) => {
                return EntryKeyOutcome::Close;
            }
            (ArrangeKey::Enter, EntryKeyRow::Accept) => return EntryKeyOutcome::Accept,
            (ArrangeKey::Up, _) => dialog.step_focus(-1),
            (ArrangeKey::Down, _) => dialog.step_focus(1),
            (ArrangeKey::Left, EntryKeyRow::Plays) => dialog.step_plays(-1),
            (ArrangeKey::Right, EntryKeyRow::Plays) => dialog.step_plays(1),
            // Accept and Cancel sit side by side.
            (ArrangeKey::Right, EntryKeyRow::Accept) => dialog.focus = EntryKeyRow::Cancel,
            (ArrangeKey::Left, EntryKeyRow::Cancel) => dialog.focus = EntryKeyRow::Accept,
            // The grid opens on the entry's own key, else on the key the
            // entry plays now.
            (ArrangeKey::Enter, EntryKeyRow::EntryKey) => {
                dialog.grid = Some(start_choice(dialog.entry_key.or(dialog.played_key())));
            }
            (ArrangeKey::Enter, EntryKeyRow::SectionKey) => {
                dialog.grid = dialog.section_key.map(KeyChoice::of);
            }
            _ => {}
        }
        EntryKeyOutcome::Stay
    }

    /// A key in an entry's tempo dialog. ↑ ↓ move through Plays, Entry
    /// Tempo, Section Tempo, Accept and Cancel; ← → move between Accept and
    /// Cancel. On Plays, ← → move between the radio buttons (Space, typed
    /// text, selects one). On a tempo field the editing keys edit it.
    /// Nothing is written before Accept.
    fn entry_tempo_dialog_key(dialog: &mut EntryTempoDialog, key: ArrangeKey) -> EntryKeyOutcome {
        match (key, dialog.focus) {
            (ArrangeKey::Escape, _) | (ArrangeKey::Enter, EntryTempoRow::Cancel) => {
                return EntryKeyOutcome::Close;
            }
            (ArrangeKey::Enter, EntryTempoRow::Accept) => return EntryKeyOutcome::Accept,
            (ArrangeKey::Up, _) => dialog.step_focus(-1),
            (ArrangeKey::Down, _) => dialog.step_focus(1),
            (ArrangeKey::Left, EntryTempoRow::Plays) => dialog.step_plays(-1),
            (ArrangeKey::Right, EntryTempoRow::Plays) => dialog.step_plays(1),
            (ArrangeKey::Right, EntryTempoRow::Accept) => dialog.focus = EntryTempoRow::Cancel,
            (ArrangeKey::Left, EntryTempoRow::Cancel) => dialog.focus = EntryTempoRow::Accept,
            (_, EntryTempoRow::EntryTempo | EntryTempoRow::SectionTempo) => {
                if let Some(field) = dialog.field_mut() {
                    edit_field(field, key);
                }
                // With no Section Tempo, the entry cannot play the
                // section's.
                if !dialog.section_has_tempo() && dialog.plays_cursor == TempoPlays::Section {
                    dialog.plays_cursor = dialog.plays;
                }
            }
            _ => {}
        }
        EntryKeyOutcome::Stay
    }

    /// A key in the change-line form. ↑ ↓ move through Key, Tempo, Accept
    /// and Cancel; ← → move between Accept and Cancel. Enter on Key opens
    /// the key grid (arrows move, Enter puts the key on the line, Esc goes
    /// back); Delete on Key takes the key off. On Tempo the editing keys
    /// edit it.
    fn change_line_key(form: &mut ChangeLineForm, key: ArrangeKey) -> EntryKeyOutcome {
        if let Some(choice) = form.grid.as_mut() {
            match key {
                ArrangeKey::Left => choice.step_in_mode(-1),
                ArrangeKey::Right => choice.step_in_mode(1),
                ArrangeKey::Up => choice.move_to_mode(Mode::Major),
                ArrangeKey::Down => choice.move_to_mode(Mode::Minor),
                ArrangeKey::Escape => form.grid = None,
                ArrangeKey::Enter => {
                    form.key = Some(choice.key());
                    form.grid = None;
                }
                _ => {}
            }
            return EntryKeyOutcome::Stay;
        }
        match (key, form.focus) {
            (ArrangeKey::Escape, _) | (ArrangeKey::Enter, ChangeLineRow::Cancel) => {
                return EntryKeyOutcome::Close;
            }
            (ArrangeKey::Enter, ChangeLineRow::Accept) => return EntryKeyOutcome::Accept,
            (ArrangeKey::Up, _) => form.step_focus(-1),
            (ArrangeKey::Down, _) => form.step_focus(1),
            (ArrangeKey::Right, ChangeLineRow::Accept) => form.focus = ChangeLineRow::Cancel,
            (ArrangeKey::Left, ChangeLineRow::Cancel) => form.focus = ChangeLineRow::Accept,
            (ArrangeKey::Enter, ChangeLineRow::Key) => {
                form.grid = Some(start_choice(form.key.or(form.key_there)));
            }
            (ArrangeKey::Delete | ArrangeKey::Backspace, ChangeLineRow::Key) => form.key = None,
            (_, ChangeLineRow::Tempo) => edit_field(&mut form.tempo, key),
            _ => {}
        }
        EntryKeyOutcome::Stay
    }

    /// Accept in the change-line form: the line written after its row. The
    /// form stays open until the song takes it, so a refused value can be
    /// corrected.
    fn accept_change_line(&mut self) -> Option<ArrangeRequest> {
        let Some(ArrangeDialog::NewChange(form)) = self.dialog.as_ref() else {
            return None;
        };
        let typed: &str = form.tempo.text().trim();
        let tempo_words: Option<String> = if typed.is_empty() {
            None
        } else {
            match tempo_words_from_typed(typed) {
                Ok(words) => Some(words),
                Err(problem) => return say_problem(&format!("Tempo: {problem}.")),
            }
        };
        if form.key.is_none() && tempo_words.is_none() {
            return say_problem("Choose a key or type a tempo.");
        }
        edit(
            ArrangeEdit::AddChange {
                after_row: form.after_row,
                key: form.key,
                tempo_words,
            },
            Some(form.after_row + 1),
        )
    }

    /// Accept in an entry's tempo dialog: what changed, written as one
    /// step. The dialog stays open until the song takes it, so a refused
    /// value can be corrected.
    fn accept_entry_tempo(&mut self) -> Option<ArrangeRequest> {
        let Some(ArrangeDialog::EntryTempo(dialog)) = self.dialog.as_ref() else {
            return None;
        };
        if dialog.plays == TempoPlays::Section && !dialog.section_has_tempo() {
            return say_problem("Type Section Tempo.");
        }
        let (section_tempo, entry_tempo): (Option<SectionTempoWrite>, Option<TempoChoice>) =
            match dialog.changes() {
                Ok(changes) => changes,
                Err(problem) => return say_problem(&problem),
            };
        self.row = dialog.row;
        self.column = ArrangeColumn::Tempo;
        if section_tempo.is_none() && entry_tempo.is_none() {
            self.dialog = None;
            return None;
        }
        edit(
            ArrangeEdit::EntryTempos {
                entry: dialog.entry,
                section_name: dialog.section_name.clone(),
                section_tempo,
                entry_tempo,
            },
            None,
        )
    }

    /// Enter on a key in the grid: it goes on the line the grid was opened
    /// from.
    fn entry_key_picked(dialog: &mut EntryKeyDialog, picked: Key) -> EntryKeyOutcome {
        match (dialog.focus, dialog.section_key) {
            // A key of either mode: Accept moves the section to it.
            (EntryKeyRow::SectionKey, Some(_)) => {
                dialog.section_key = Some(picked);
                EntryKeyOutcome::Stay
            }
            (EntryKeyRow::SectionKey, None) => EntryKeyOutcome::Stay,
            (EntryKeyRow::EntryKey, _) => {
                dialog.entry_key = Some(picked);
                EntryKeyOutcome::Stay
            }
            // The grid opens only from the two key lines.
            (EntryKeyRow::Plays | EntryKeyRow::Accept | EntryKeyRow::Cancel, _) => {
                EntryKeyOutcome::Stay
            }
        }
    }

    /// Accept in an entry's key dialog: what changed, written as one step.
    /// Any key may be chosen, major or minor: a Section Key of the other mode
    /// moves the section's notes and numerals to the new scale, and an Entry
    /// Key of the other mode plays the one section in it (Song Notation,
    /// section 5). The dialog stays open until the song takes it, so a
    /// refused value can be corrected.
    fn accept_entry_key(&mut self) -> Option<ArrangeRequest> {
        let Some(ArrangeDialog::EntryKey(dialog)) = self.dialog.as_ref() else {
            return None;
        };
        if dialog.plays == KeyPlays::Entry && dialog.entry_key.is_none() {
            return say_problem("Select Entry Key.");
        }
        let (section_key, entry_choice): (Option<Key>, Option<EntryKeyChoice>) = dialog.changes();
        self.row = dialog.row;
        self.column = ArrangeColumn::Key;
        if section_key.is_none() && entry_choice.is_none() {
            self.dialog = None;
            return None;
        }
        edit(
            ArrangeEdit::EntryKeys {
                entry: dialog.entry,
                section_name: dialog.section_name.clone(),
                section_key,
                entry_choice,
            },
            None,
        )
    }

    /// Called by the session when `edit` was kept: the dialog has done its
    /// work and closes.
    pub fn edit_kept(&mut self, _kept: &ArrangeEdit) {
        self.dialog = None;
    }

    /// Enter in the section form: a new section, or an existing one's
    /// settings.
    fn confirm_section_form(&mut self, form: NewSectionForm) -> Option<ArrangeRequest> {
        let meter: Result<(WrittenMeter, Vec<TimeSignature>), String> =
            form.meter.meter().and_then(|first: WrittenMeter| {
                then_meters_of(form.then_meters.text(), first.sign).map(|more| (first, more))
            });
        let tempo: Result<Option<String>, String> = match &form.editing {
            // Left as it opened: the tempo as written.
            Some(edited) if form.tempo.text() == edited.tempo_text => {
                Ok(edited.tempo_words.clone())
            }
            _ if form.tempo.text().trim().is_empty() => Ok(None),
            _ => tempo_words_from_typed(form.tempo.text()).map(Some),
        };
        match (meter, tempo) {
            (Ok((meter, meter_more)), Ok(tempo_words)) if form.editing.is_some() => {
                let section_name: String = form
                    .editing
                    .as_ref()
                    .map_or_else(String::new, |edited| edited.name.clone());
                let section: NewSection = NewSection {
                    name: form.name.text().to_string(),
                    meter,
                    meter_more,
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
            (Ok((meter, meter_more)), Ok(tempo_words)) => {
                let after_row: usize = form.after_row;
                let Some(bar_count) = form
                    .bars
                    .text()
                    .trim()
                    .parse::<u32>()
                    .ok()
                    .filter(|bars: &u32| *bars >= 1)
                else {
                    self.dialog = Some(ArrangeDialog::NewSection(form));
                    return say_problem("Bars: type a whole number, 1 or more.");
                };
                let section: NewSection = NewSection {
                    name: form.name.text().to_string(),
                    meter,
                    meter_more,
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
                    ArrangeEdit::NewSection {
                        after_row,
                        section,
                        bar_count,
                    },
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
            ArrangeDialog::ConfirmDeleteSection {
                section_name,
                button: DeleteButton::Delete,
                ..
            } => edit(ArrangeEdit::DeleteSection { section_name }, None),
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
            // The copy goes in the sections list, just after the original;
            // the cursor follows it there.
            ArrangeDialog::CopySection {
                section_name,
                field,
            } => edit(
                ArrangeEdit::CopySection {
                    section_name,
                    new_name: field.text().to_string(),
                },
                Some(self.row + 1),
            ),
            // Enter on Cancel closes the delete question with nothing deleted.
            ArrangeDialog::ConfirmDeleteSection {
                button: DeleteButton::Cancel,
                ..
            } => None,
            ArrangeDialog::Tempo { place, field } => match tempo_words_from_typed(field.text()) {
                Ok(words) => self.cell_edit(place, CellValue::Tempo(Some(words)), context),
                Err(problem) => {
                    self.dialog = Some(ArrangeDialog::Tempo { place, field });
                    say_problem(&format!("{problem}."))
                }
            },
            // The Accept button.
            ArrangeDialog::EntryKey(dialog) => {
                self.dialog = Some(ArrangeDialog::EntryKey(dialog));
                self.accept_entry_key()
            }
            ArrangeDialog::EntryTempo(dialog) => {
                self.dialog = Some(ArrangeDialog::EntryTempo(dialog));
                self.accept_entry_tempo()
            }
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
            } => match chosen.checked_sub(1) {
                // Choice 0: the change line's own form.
                None => {
                    self.dialog = Some(ArrangeDialog::NewChange(ChangeLineForm::new(
                        after_row,
                        context.key_at(after_row),
                    )));
                    None
                }
                Some(section) => {
                    let section_name: String = names.get(section)?.clone();
                    edit(
                        ArrangeEdit::AddEntry {
                            after_row,
                            section_name,
                        },
                        Some(after_row + 1),
                    )
                }
            },
            // Its own keys handle Enter.
            ArrangeDialog::NewChange(form) => {
                self.dialog = Some(ArrangeDialog::NewChange(form));
                self.accept_change_line()
            }
            ArrangeDialog::NewSection(form) => self.confirm_section_form(form),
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
            CellValue::Key(key) => Self::write_key(written, key),
            CellValue::Tempo(words) => Self::write_tempo(written, words),
            CellValue::Meter(meter) => match written {
                ArrangeRow::Start(_) => edit(ArrangeEdit::StartMeter(meter), None),
                ArrangeRow::Entry(EntryRow { section_name, .. })
                | ArrangeRow::Section(SectionRow { section_name, .. }) => edit(
                    ArrangeEdit::SectionMeter {
                        section_name: section_name.clone(),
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

    /// A click on the change line's Key opens the key grid; on its Tempo,
    /// the cursor goes there.
    fn click_change_line(
        &mut self,
        row: ChangeLineRow,
        context: &ArrangeContext<'_>,
    ) -> Option<ArrangeRequest> {
        if let Some(ArrangeDialog::NewChange(form)) = self.dialog.as_mut() {
            form.focus = row;
            form.grid = None;
            if row == ChangeLineRow::Key {
                return self.dialog_key(ArrangeKey::Enter, context);
            }
        }
        None
    }

    /// A click in an entry's tempo dialog: a radio button is selected at
    /// once (`section` only while the section has a tempo); a field takes
    /// the cursor.
    fn click_entry_tempo(&mut self, target: ArrangeTarget) {
        let Some(ArrangeDialog::EntryTempo(dialog)) = self.dialog.as_mut() else {
            return;
        };
        match target {
            ArrangeTarget::TempoPlays(plays)
                if plays != TempoPlays::Section || dialog.section_has_tempo() =>
            {
                dialog.focus = EntryTempoRow::Plays;
                dialog.plays = plays;
                dialog.plays_cursor = plays;
            }
            ArrangeTarget::TempoField(row) => dialog.focus = row,
            _ => {}
        }
    }

    /// A click in an entry's key dialog: the cursor goes where it landed,
    /// and it acts as Enter there.
    fn click_entry_key(
        &mut self,
        place: impl FnOnce(&mut EntryKeyDialog),
        context: &ArrangeContext<'_>,
    ) -> Option<ArrangeRequest> {
        if let Some(ArrangeDialog::EntryKey(dialog)) = self.dialog.as_mut() {
            place(dialog);
        }
        self.dialog_key(ArrangeKey::Enter, context)
    }

    /// A click on a key in the key grid: the key picker's choice, written
    /// at once.
    fn click_key(
        &mut self,
        choice: KeyChoice,
        context: &ArrangeContext<'_>,
    ) -> Option<ArrangeRequest> {
        match self.dialog.as_mut()? {
            ArrangeDialog::Key { choice: chosen, .. } => {
                *chosen = choice;
                self.confirm(context)
            }
            // The key goes to the line being chosen for; with the grid only
            // shown, to the Section Key on its line, else to the Entry Key.
            ArrangeDialog::EntryKey(_) => self.click_entry_key(
                |dialog: &mut EntryKeyDialog| {
                    if dialog.grid.is_none() && dialog.focus != EntryKeyRow::SectionKey {
                        dialog.focus = EntryKeyRow::EntryKey;
                    }
                    dialog.grid = Some(choice);
                },
                context,
            ),
            // A click on a key puts it on the change line's Key line.
            ArrangeDialog::NewChange(form) => {
                form.key = Some(choice.key());
                form.focus = ChangeLineRow::Key;
                form.grid = None;
                None
            }
            ArrangeDialog::NewSection(form) => {
                form.key = Some(choice);
                form.field = FormField::Key;
                // Opened to choose the key alone: the click writes it.
                if form.key_only {
                    form.grid = None;
                    return self.confirm(context);
                }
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
            ArrangeTarget::TempoPlays(_) | ArrangeTarget::TempoField(_) => {
                self.click_entry_tempo(target);
                None
            }
            ArrangeTarget::ChangeLineField(row) => self.click_change_line(row, context),
            ArrangeTarget::KeyPlays(plays) => self.click_entry_key(
                |dialog: &mut EntryKeyDialog| choose_plays(dialog, plays),
                context,
            ),
            ArrangeTarget::EntryKeyRow => self.click_entry_key(focus_entry_key, context),
            ArrangeTarget::SectionKeyRow => self.click_entry_key(focus_section_key, context),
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
                sign,
            } => {
                let choice: MeterChoice = MeterChoice {
                    pulses_per_bar,
                    pulses_per_whole_note,
                    sign,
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

/// A click on a radio button of the Plays row: chosen at once (Enter on
/// Plays, which follows the click, does nothing).
fn choose_plays(dialog: &mut EntryKeyDialog, plays: KeyPlays) {
    if plays != KeyPlays::Section || dialog.section_key.is_some() {
        dialog.focus = EntryKeyRow::Plays;
        dialog.plays = plays;
        dialog.plays_cursor = plays;
        dialog.grid = None;
    }
}

/// A click on the Entry Key row: the cursor goes there.
fn focus_entry_key(dialog: &mut EntryKeyDialog) {
    dialog.focus = EntryKeyRow::EntryKey;
    dialog.grid = None;
}

/// A click on the Section Key row: the cursor goes there, unless the
/// section has no key of its own.
fn focus_section_key(dialog: &mut EntryKeyDialog) {
    if dialog.section_key.is_some() {
        dialog.focus = EntryKeyRow::SectionKey;
        dialog.grid = None;
    }
}

/// What a key in an entry's key dialog leads to.
enum EntryKeyOutcome {
    /// The dialog stays open; nothing is written.
    Stay,
    /// Closed, nothing written (Cancel, Esc).
    Close,
    Accept,
}

/// A value a dialog gives for a cell.
enum CellValue {
    Key(Option<Key>),
    Tempo(Option<String>),
    Meter(WrittenMeter),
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

/// The meters typed after the first (`3/4 5/4`), which the bars take in
/// turn after it; none when nothing is typed.
///
/// # Errors
///
/// When a word is not a meter in figures, or the first meter is written as
/// C or ¢: a pattern is written in numbers.
fn then_meters_of(typed: &str, first_sign: MeterSign) -> Result<Vec<TimeSignature>, String> {
    let meters: Vec<TimeSignature> = typed
        .split_whitespace()
        .map(|word: &str| {
            if is_meter_figures(word) {
                parse_meter(word).map_err(|why| format!("Then, in turn: {word}: {why}"))
            } else {
                Err(format!(
                    "Then, in turn: \"{word}\" is not a meter. Type meters such as 3/4 5/4"
                ))
            }
        })
        .collect::<Result<_, String>>()?;
    if !meters.is_empty() && first_sign != MeterSign::Numbers {
        return Err(String::from(
            "A meter pattern is written in numbers: choose 4/4 or 2/2, not C or cut time",
        ));
    }
    Ok(meters)
}

fn form_key(form: &mut NewSectionForm, key: ArrangeKey) {
    // A section's settings do not change its bars, so there the Bars field
    // is passed over.
    let shown: Vec<FormField> = FORM_FIELDS
        .iter()
        .copied()
        .filter(|field: &FormField| *field != FormField::Bars || form.editing.is_none())
        .collect();
    let place: usize = shown
        .iter()
        .position(|field: &FormField| *field == form.field)
        .unwrap_or(0);
    let step_field = |delta: isize| -> FormField {
        place
            .checked_add_signed(delta)
            .and_then(|next: usize| shown.get(next))
            .copied()
            .unwrap_or(shown[place])
    };
    match key {
        ArrangeKey::Up => form.field = step_field(-1),
        ArrangeKey::Down => form.field = step_field(1),
        ArrangeKey::NextField => {
            form.field = shown[(place + 1) % shown.len()];
        }
        _ => match form.field {
            FormField::Name => edit_field(&mut form.name, key),
            FormField::Bars => edit_field(&mut form.bars, key),
            FormField::Tempo => edit_field(&mut form.tempo, key),
            FormField::ThenMeters => edit_field(&mut form.then_meters, key),
            FormField::Meter => match key {
                ArrangeKey::Left => form.meter.lower(-1),
                ArrangeKey::Right => form.meter.lower(1),
                ArrangeKey::Plus => form.meter.upper(1),
                ArrangeKey::Minus => form.meter.upper(-1),
                _ => {}
            },
            // The key is chosen in the key grid (Enter opens it).
            FormField::Key => {
                if matches!(key, ArrangeKey::Delete | ArrangeKey::Backspace) {
                    form.key = None;
                }
            }
            // Accept and Cancel sit side by side.
            FormField::Accept if key == ArrangeKey::Right => form.field = FormField::Cancel,
            FormField::Cancel if key == ArrangeKey::Left => form.field = FormField::Accept,
            FormField::CountIn | FormField::Accept | FormField::Cancel => {}
        },
    }
}

/// What Enter or Esc does in the section form: the key grid takes them
/// while it is open; Enter on Key opens it; Enter on Cancel, or Esc,
/// closes the form; Enter elsewhere accepts it.
enum FormOutcome {
    Stay,
    Close,
    Accept,
}

/// Enter or Esc in the section form, and every key while its key grid is
/// open: ← → along the row, ↑ to major and ↓ to minor, Enter puts the key
/// in the field, Esc goes back to the field without it.
fn form_enter_or_grid(form: &mut NewSectionForm, key: ArrangeKey) -> Option<FormOutcome> {
    if let Some(choice) = form.grid.as_mut() {
        match key {
            ArrangeKey::Left => choice.step_in_mode(-1),
            ArrangeKey::Right => choice.step_in_mode(1),
            ArrangeKey::Up => choice.move_to_mode(Mode::Major),
            ArrangeKey::Down => choice.move_to_mode(Mode::Minor),
            // Opened to choose the key alone, Esc closes the form and
            // Enter writes the key.
            ArrangeKey::Escape if form.key_only => return Some(FormOutcome::Close),
            ArrangeKey::Escape => form.grid = None,
            ArrangeKey::Enter => {
                form.key = Some(*choice);
                form.grid = None;
                if form.key_only {
                    return Some(FormOutcome::Accept);
                }
            }
            _ => {}
        }
        return Some(FormOutcome::Stay);
    }
    match (key, form.field) {
        (ArrangeKey::Escape, _) | (ArrangeKey::Enter, FormField::Cancel) => {
            Some(FormOutcome::Close)
        }
        (ArrangeKey::Enter, FormField::Key) => {
            form.grid = Some(form.key.unwrap_or_else(|| start_choice(form.key_there)));
            Some(FormOutcome::Stay)
        }
        (ArrangeKey::Enter, _) => Some(FormOutcome::Accept),
        _ => None,
    }
}

/// The meter as the screen writes it.
#[must_use]
pub fn meter_text(choice: MeterChoice) -> String {
    choice.meter().map_or_else(
        |_| format!("{}/{}", choice.pulses_per_bar, choice.pulses_per_whole_note),
        WrittenMeter::words,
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The key the grid's arrows reach from `start`: `fifths` along the
    /// row, then to `mode`'s row when one is given.
    fn moved(start: &str, fifths: i8, mode: Option<Mode>) -> String {
        let mut choice: KeyChoice = KeyChoice::of(key_from_words(start).unwrap());
        choice.step_in_mode(fifths);
        if let Some(mode) = mode {
            choice.move_to_mode(mode);
        }
        choice.key().to_string()
    }

    #[test]
    fn key_grid_arrows_test() {
        // ← → along the row, a fifth at a time, in the same mode.
        assert_eq!(moved("C major", 1, None), "G major");
        assert_eq!(moved("C major", -1, None), "F major");
        assert_eq!(moved("A minor", 1, None), "E minor");
        // ↓ to the minor row, ↑ to the major row: the relative key in the
        // same column; already on that row, it stays.
        assert_eq!(moved("C major", 0, Some(Mode::Minor)), "A minor");
        assert_eq!(moved("A minor", 0, Some(Mode::Major)), "C major");
        assert_eq!(moved("C major", 0, Some(Mode::Major)), "C major");
        // The row stops at seven flats and seven sharps.
        assert_eq!(moved("Cb major", -1, None), "Cb major");
        assert_eq!(moved("A# minor", 1, None), "A# minor");
    }
}
