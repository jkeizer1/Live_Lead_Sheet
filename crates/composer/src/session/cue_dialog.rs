//! The Cue Apply Dialog (`docs/Architecture/Cue_Spec.md`, section 7): * or
//! Enter on a cue line's element in the Section Editor, or * on a note of a
//! voice track that has no cue line. Two panels, Tab moving between them.
//! On the left, the song's cue definitions, with New, Edit and Delete; on
//! the right, the cue applied to the element: its placement, which the line
//! sets, the chosen cue's value, delay and passes, the element as the song
//! will hold it, and Apply and Cancel. The element's place and length are
//! the line's; the dialog only says what the element sends.
//!
//! New and Edit open the Cue Definition Dialog (section 8) over it: only
//! the fields of the one definition being made or changed, a grid of
//! symbols for its Symbol, and Update and Cancel.

use song_text::cue_text::{WrittenCue, parse_placed_cue, written_cue};
use song_text::fontaudio_glyphs::{fontaudio_glyph_names, is_fontaudio_glyph};
use song_text::length_words::describe_length;
use vocabulary::cue::{
    CueDefinition, CueHint, CueMessage, CueSymbol, FIXED_CUE_NAMES, MOST_HINT_CHARACTERS,
    reads_as_message,
};
use vocabulary::duration::{Duration, NANOSECONDS_PER_MILLISECOND};
use vocabulary::midi_values::{ControllerNumber, ControllerValue, ProgramNumber};
use vocabulary::song::ElementContents;
use vocabulary::time_signature::TimeSignature;

use super::{Command, EntryKey, MessageKind, SelectedLine, Session};
use crate::cue_edit::{
    add_cue_definition, bar_with_cue, change_cue_definition, cue_bar_elements, cue_uses,
    delete_cue_definition, toggle_cue_rests, uses_words,
};
use crate::line_edit::{WorkElement, WorkLine, rests};
use crate::line_text::WrittenSound;
use crate::note_edits::{NoteRange, clear_broken_ties};
use crate::section_lines::{
    CueLine, add_cue_line, cue_bar_in_repeat, cue_bars_as_played, set_cue_bar,
};
use crate::song_source::SongSource;
use crate::text_area::TextArea;
use crate::text_field::TextField;
use crate::timeline::{BarView, EntryView};
use crate::work_music::work_line_of;

/// The five messages a cue sends, as a definition's check boxes name them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueMessageKind {
    Start,
    Stop,
    Continue,
    Program,
    Cc,
}

impl CueMessageKind {
    pub const ALL: [CueMessageKind; 5] = [
        CueMessageKind::Start,
        CueMessageKind::Stop,
        CueMessageKind::Continue,
        CueMessageKind::Program,
        CueMessageKind::Cc,
    ];

    /// As the song writes it: `start`, `program`, `cc`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            CueMessageKind::Start => "start",
            CueMessageKind::Stop => "stop",
            CueMessageKind::Continue => "continue",
            CueMessageKind::Program => "program",
            CueMessageKind::Cc => "cc",
        }
    }

    const fn of(message: CueMessage) -> CueMessageKind {
        match message {
            CueMessage::Start => CueMessageKind::Start,
            CueMessage::Stop => CueMessageKind::Stop,
            CueMessage::Continue => CueMessageKind::Continue,
            CueMessage::ProgramChange { .. } => CueMessageKind::Program,
            CueMessage::ControlChange { .. } => CueMessageKind::Cc,
        }
    }

    /// A program change carries its program number, a control change its
    /// controller number.
    #[must_use]
    pub const fn takes_number(self) -> bool {
        matches!(self, CueMessageKind::Program | CueMessageKind::Cc)
    }

    /// Only a control change carries a value.
    #[must_use]
    pub const fn takes_value(self) -> bool {
        matches!(self, CueMessageKind::Cc)
    }
}

/// A button under the left panel's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListButton {
    New,
    Edit,
    Delete,
}

impl ListButton {
    pub const ALL: [ListButton; 3] = [ListButton::New, ListButton::Edit, ListButton::Delete];

    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            ListButton::New => "New",
            ListButton::Edit => "Edit",
            ListButton::Delete => "Delete",
        }
    }
}

/// A field or button of the right panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueField {
    /// The controller value, or the program number.
    Value,
    /// The cue delay in ms.
    Delay,
    /// Every pass, or the first repeat only.
    Passes,
    Apply,
    Cancel,
}

impl CueField {
    pub const BUTTONS: [CueField; 2] = [CueField::Apply, CueField::Cancel];

    #[must_use]
    pub fn is_button(self) -> bool {
        CueField::BUTTONS.contains(&self)
    }
}

/// A field or button of the Cue Definition Dialog (`Cue_Spec.md`, section
/// 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionRow {
    Name,
    /// The CC number, or the default program number.
    Number,
    /// A cc cue's default value.
    Value,
    /// The default delay, in ms.
    Delay,
    /// The cue's symbol: Enter opens the grid of symbols.
    Symbol,
    /// The cue's hint, at most 20 characters.
    Hint,
    /// The + beside Hint: Enter opens the Notes window.
    Notes,
    Update,
    Cancel,
}

/// Where the Notes window's keys go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotesFocus {
    Text,
    Done,
    Cancel,
}

/// The Notes window (`Cue_Spec.md`, section 8): the cue's notes being
/// typed or pasted, kept only by Done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotesWindow {
    pub text: TextArea,
    pub focus: NotesFocus,
}

impl DefinitionRow {
    pub const BUTTONS: [DefinitionRow; 2] = [DefinitionRow::Update, DefinitionRow::Cancel];

    #[must_use]
    pub fn is_button(self) -> bool {
        DefinitionRow::BUTTONS.contains(&self)
    }
}

/// The symbol grid's columns: fontaudio's 155 symbols in 10 rows.
pub const SYMBOL_GRID_COLUMNS: usize = 16;

/// Where the dialog's keys go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueFocus {
    /// The left panel's list of definitions, at ▸.
    List,
    ListButton(ListButton),
    /// A field or button of the right panel.
    Field(CueField),
    /// The definition opened with New or Edit, at its row.
    Definition,
}

impl CueFocus {
    /// Whether the cursor is in the left panel.
    #[must_use]
    pub fn on_left(self) -> bool {
        matches!(
            self,
            CueFocus::List | CueFocus::ListButton(_) | CueFocus::Definition
        )
    }
}

/// What a click in the dialog lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueTarget {
    /// A definition of the left panel's list, by its place.
    List(usize),
    ListButton(ListButton),
    Field(CueField),
    /// True for the first repeat only.
    Passes(bool),
    Definition(DefinitionRow),
    /// A symbol of the grid, by its place in fontaudio's list.
    Symbol(usize),
    /// The Notes window's Done or Cancel button.
    Notes(NotesFocus),
}

/// The Cue Definition Dialog's state (`Cue_Spec.md`, section 8): the one
/// definition being made with New or changed with Edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefinitionEdit {
    /// The name it had, or `None` for a new cue.
    pub original: Option<String>,
    pub name: TextField,
    /// What it sends; a new cue sends cc.
    pub kind: CueMessageKind,
    /// The program number or the controller number.
    pub number: TextField,
    /// The controller's value; empty for none.
    pub value: TextField,
    /// The default delay in ms.
    pub delay: TextField,
    /// The fontaudio glyph name of the cue's symbol.
    pub symbol: TextField,
    /// The hint, at most `MOST_HINT_CHARACTERS`.
    pub hint: TextField,
    /// The notes, their lines joined by `\n`; empty for none.
    pub notes: String,
    pub row: DefinitionRow,
    /// While the grid of symbols is open, the place of the symbol under
    /// the cursor in fontaudio's list.
    pub grid: Option<usize>,
    /// The Notes window, while it is open.
    pub notes_window: Option<NotesWindow>,
}

impl DefinitionEdit {
    /// A new cue: a named cue sends cc (`Cue_Spec.md`, section 1). Its
    /// default delay starts at 0 ms.
    fn new_cue() -> DefinitionEdit {
        DefinitionEdit {
            original: None,
            name: TextField::new(""),
            kind: CueMessageKind::Cc,
            number: TextField::new(""),
            value: TextField::new(""),
            delay: TextField::new("0"),
            symbol: TextField::new(""),
            hint: TextField::new(""),
            notes: String::new(),
            row: DefinitionRow::Name,
            grid: None,
            notes_window: None,
        }
    }

    /// How many lines the notes hold, for the dialog to say beside the +.
    #[must_use]
    pub fn notes_line_count(&self) -> usize {
        if self.notes.trim().is_empty() {
            0
        } else {
            self.notes.lines().count()
        }
    }

    /// The + on Notes: the Notes window opened on the cue's notes.
    fn open_notes(&mut self) {
        self.notes_window = Some(NotesWindow {
            text: TextArea::new(&self.notes),
            focus: NotesFocus::Text,
        });
    }

    /// Typed or pasted text into the Hint field, cut at its length.
    fn type_hint(&mut self, typed: &str) {
        // A hint is one line, between double quotes.
        let cleaned: String = typed.replace(['\n', '\r', '\t'], " ").replace('"', "");
        let room: usize = MOST_HINT_CHARACTERS.saturating_sub(self.hint.text().chars().count());
        let kept: String = cleaned.chars().take(room).collect();
        self.hint.insert(&kept);
    }

    /// The dialog's title: `New cue`, `Cue "LPF"`.
    #[must_use]
    pub fn title(&self) -> String {
        match &self.original {
            None => String::from("New cue"),
            Some(name) => format!("Cue \"{name}\""),
        }
    }

    /// The fields and buttons this definition shows, top to bottom: a
    /// named cc cue its name, CC number, default value, default delay and
    /// symbol; start, stop and continue their symbol and default delay;
    /// program its symbol, default program number and default delay; each
    /// then its hint and the + for its notes.
    #[must_use]
    pub fn rows(&self) -> Vec<DefinitionRow> {
        let mut rows: Vec<DefinitionRow> = match self.kind {
            CueMessageKind::Cc => vec![
                DefinitionRow::Name,
                DefinitionRow::Number,
                DefinitionRow::Value,
                DefinitionRow::Delay,
                DefinitionRow::Symbol,
            ],
            CueMessageKind::Start | CueMessageKind::Stop | CueMessageKind::Continue => {
                vec![DefinitionRow::Symbol, DefinitionRow::Delay]
            }
            CueMessageKind::Program => vec![
                DefinitionRow::Symbol,
                DefinitionRow::Number,
                DefinitionRow::Delay,
            ],
        };
        rows.extend([DefinitionRow::Hint, DefinitionRow::Notes]);
        rows.extend(DefinitionRow::BUTTONS);
        rows
    }

    /// A field's label: `CC number`, `Default program number`.
    #[must_use]
    pub fn label(&self, row: DefinitionRow) -> &'static str {
        match row {
            DefinitionRow::Name => "Name",
            DefinitionRow::Number if self.kind == CueMessageKind::Program => {
                "Default program number"
            }
            DefinitionRow::Number => "CC number",
            DefinitionRow::Value => "Default value",
            DefinitionRow::Delay => "Default delay",
            DefinitionRow::Symbol => "Symbol",
            DefinitionRow::Hint => "Hint",
            DefinitionRow::Notes => "+",
            DefinitionRow::Update => "Update",
            DefinitionRow::Cancel => "Cancel",
        }
    }

    /// The typed field of `row`, if it has one.
    #[must_use]
    pub fn field(&self, row: DefinitionRow) -> Option<&TextField> {
        match row {
            DefinitionRow::Name => Some(&self.name),
            DefinitionRow::Number => Some(&self.number),
            DefinitionRow::Value => Some(&self.value),
            DefinitionRow::Delay => Some(&self.delay),
            DefinitionRow::Symbol => Some(&self.symbol),
            DefinitionRow::Hint => Some(&self.hint),
            DefinitionRow::Notes | DefinitionRow::Update | DefinitionRow::Cancel => None,
        }
    }

    /// The symbols the grid offers: fontaudio's glyph names, in its order.
    #[must_use]
    pub fn symbol_names() -> Vec<&'static str> {
        fontaudio_glyph_names()
    }

    /// Whether the Symbol field names one of fontaudio's glyphs.
    #[must_use]
    pub fn symbol_is_known(&self) -> bool {
        is_fontaudio_glyph(self.symbol.text().trim())
    }

    /// The symbol grid opened, on the symbol the field names, or the first.
    fn open_grid(&mut self) {
        let names: Vec<&str> = fontaudio_glyph_names();
        let place: usize = names
            .iter()
            .position(|name: &&str| *name == self.symbol.text().trim())
            .unwrap_or(0);
        self.grid = Some(place);
    }

    /// The symbol under the grid's cursor chosen, and the grid closed.
    fn pick_symbol(&mut self, place: usize) {
        if let Some(name) = fontaudio_glyph_names().get(place) {
            self.symbol = TextField::new(name);
        }
        self.grid = None;
    }

    /// An arrow in the grid: ← → one symbol, ↑ ↓ one row, stopping at the
    /// grid's edges.
    fn step_grid(&mut self, command: Command) {
        let Some(place) = self.grid else {
            return;
        };
        let last: usize = fontaudio_glyph_names().len().saturating_sub(1);
        let next: usize = match command {
            Command::Left => place.saturating_sub(1),
            Command::Right => (place + 1).min(last),
            Command::Up => place.checked_sub(SYMBOL_GRID_COLUMNS).unwrap_or(place),
            Command::Down if place + SYMBOL_GRID_COLUMNS <= last => place + SYMBOL_GRID_COLUMNS,
            _ => place,
        };
        self.grid = Some(next);
    }

    fn of(definition: &CueDefinition) -> DefinitionEdit {
        let (number, value): (String, String) = match definition.message() {
            CueMessage::Start | CueMessage::Stop | CueMessage::Continue => {
                (String::new(), String::new())
            }
            CueMessage::ProgramChange { program } => (
                program.map_or_else(String::new, |p| p.value().to_string()),
                String::new(),
            ),
            CueMessage::ControlChange { controller, value } => (
                controller.value().to_string(),
                value.map_or_else(String::new, |v| v.value().to_string()),
            ),
        };
        let delay: String = milliseconds(definition.delay()).to_string();
        let mut edit: DefinitionEdit = DefinitionEdit {
            original: Some(definition.name().to_string()),
            name: TextField::new(definition.name()),
            kind: CueMessageKind::of(definition.message()),
            number: TextField::new(&number),
            value: TextField::new(&value),
            delay: TextField::new(&delay),
            symbol: TextField::new(definition.symbol().glyph_name()),
            hint: TextField::new(definition.hint().map_or("", |hint: &CueHint| hint.text())),
            notes: definition.notes().unwrap_or_default().to_string(),
            row: DefinitionRow::Name,
            grid: None,
            notes_window: None,
        };
        edit.row = edit.rows()[0];
        edit
    }

    /// The field typing goes into.
    fn field_mut(&mut self) -> Option<&mut TextField> {
        match self.row {
            DefinitionRow::Name => Some(&mut self.name),
            DefinitionRow::Number => Some(&mut self.number),
            DefinitionRow::Value => Some(&mut self.value),
            DefinitionRow::Delay => Some(&mut self.delay),
            DefinitionRow::Symbol => Some(&mut self.symbol),
            DefinitionRow::Hint => Some(&mut self.hint),
            DefinitionRow::Notes | DefinitionRow::Update | DefinitionRow::Cancel => None,
        }
    }

    /// The definition the fields make, with `name`, or why they make none:
    /// the song's own rules for a definition are checked here.
    fn definition(&self, name: &str) -> Result<CueDefinition, String> {
        let delay: Duration = delay_of(self.delay.text())?;
        let glyph_name: &str = self.symbol.text().trim();
        if glyph_name.is_empty() {
            return Err(String::from(
                "Choose the cue's symbol: Enter on Symbol opens the symbols.",
            ));
        }
        if !is_fontaudio_glyph(glyph_name) {
            return Err(format!(
                "\"{glyph_name}\" is not a fontaudio glyph name. Enter on Symbol opens the \
                 symbols."
            ));
        }
        let symbol: CueSymbol = CueSymbol::new(glyph_name).map_err(|e| format!("{e}."))?;
        let hint_text: &str = self.hint.text().trim();
        let hint: Option<CueHint> = if hint_text.is_empty() {
            None
        } else {
            Some(CueHint::new(hint_text).map_err(|e| format!("{e}."))?)
        };
        CueDefinition::new(name, self.message()?, delay, symbol)
            .map(|definition: CueDefinition| {
                definition
                    .with_hint(hint)
                    .with_notes(Some(self.notes.clone()))
            })
            .map_err(|e| format!("{e}."))
    }

    /// ↑ ↓ through the fields and buttons.
    fn step_rows(&mut self, down: bool) {
        let rows: Vec<DefinitionRow> = self.rows();
        let place: usize = rows
            .iter()
            .position(|row: &DefinitionRow| *row == self.row)
            .unwrap_or(0);
        let next: usize = if down {
            (place + 1).min(rows.len() - 1)
        } else {
            place.saturating_sub(1)
        };
        self.row = rows[next];
    }

    /// The message the fields make, or why they make none.
    fn message(&self) -> Result<CueMessage, String> {
        match self.kind {
            CueMessageKind::Start => Ok(CueMessage::Start),
            CueMessageKind::Stop => Ok(CueMessage::Stop),
            CueMessageKind::Continue => Ok(CueMessage::Continue),
            CueMessageKind::Program => Ok(CueMessage::ProgramChange {
                program: optional_number(&self.number, "program number")?
                    .map(|number| ProgramNumber::new(number).map_err(|e| format!("{e}.")))
                    .transpose()?,
            }),
            CueMessageKind::Cc => {
                let number: u8 =
                    optional_number(&self.number, "controller number")?.ok_or_else(|| {
                        String::from("A cc cue needs its controller number, 0 to 127.")
                    })?;
                Ok(CueMessage::ControlChange {
                    controller: ControllerNumber::new(number).map_err(|e| format!("{e}."))?,
                    value: optional_number(&self.value, "value")?
                        .map(|value| ControllerValue::new(value).map_err(|e| format!("{e}.")))
                        .transpose()?,
                })
            }
        }
    }
}

/// A number typed in `field`: `None` while empty.
fn optional_number(field: &TextField, what: &str) -> Result<Option<u8>, String> {
    let text: &str = field.text().trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<u8>()
        .map(Some)
        .map_err(|_| format!("The {what} is a whole number, 0 to 127."))
}

/// A delay typed in ms: 0 ms while empty.
fn delay_of(text: &str) -> Result<Duration, String> {
    let text: &str = text.trim();
    if text.is_empty() {
        return Ok(Duration::ZERO);
    }
    text.parse::<u64>()
        .map(Duration::from_ms)
        .map_err(|_| String::from("The delay is a whole number of ms."))
}

/// A duration in whole ms: ns ÷ (ns/ms) = ms.
fn milliseconds(duration: Duration) -> u64 {
    duration.ns() / NANOSECONDS_PER_MILLISECOND
}

/// The element the dialog applies a cue to, as the line sets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuePlacement {
    /// The cue line, or the track's first cue line, made on Apply when
    /// `new_line` is true (* on a note of a track with no cue line).
    pub line: CueLine,
    pub new_line: bool,
    pub section_name: String,
    /// The bar, as played, counted from 0.
    pub bar_index: usize,
    pub meter: TimeSignature,
    /// Where the element starts, in ticks from the bar's start.
    pub start_ticks: u64,
    pub length_ticks: u64,
    /// The element's index in the cue line; `None` on a new line.
    pub element: Option<usize>,
    /// The bar is inside repeat signs, so a cue may be sent on the first
    /// repeat only.
    pub inside_repeat: bool,
}

impl CuePlacement {
    /// `cue line 2, bar 1`.
    #[must_use]
    pub fn line_words(&self) -> String {
        let new: &str = if self.new_line { " (new)" } else { "" };
        format!(
            "cue line {}{new}, bar {}",
            self.line.number,
            self.bar_index + 1
        )
    }

    /// `beat 1, a quarter note`; a place off the beat says how far after
    /// it: `beat 2 and an eighth note, a quarter note`.
    #[must_use]
    pub fn beat_words(&self) -> String {
        let beat_ticks: u64 = self.meter.beat_length().ticks().max(1);
        let beat: u64 = self.start_ticks / beat_ticks + 1;
        let after_ticks: u64 = self.start_ticks % beat_ticks;
        let length: String = describe_length(self.length_ticks).description;
        if after_ticks == 0 {
            format!("beat {beat}, {length}")
        } else {
            format!(
                "beat {beat} and {}, {length}",
                describe_length(after_ticks).description
            )
        }
    }
}

/// The Cue Apply Dialog's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueDialog {
    pub placement: CuePlacement,
    /// The cue the element holds as written, when it holds one.
    pub existing: Option<WrittenCue>,
    /// The song's cue definitions, in the order written.
    pub definitions: Vec<CueDefinition>,
    /// ▸ in the left panel's list.
    pub list: usize,
    /// The definition chosen for the right panel, by its place.
    pub chosen: Option<usize>,
    /// The controller value or program number.
    pub value: TextField,
    /// The cue delay in ms.
    pub delay: TextField,
    pub first_repeat_only: bool,
    pub focus: CueFocus,
    /// The definition opened with New or Edit, while it is.
    pub editing: Option<DefinitionEdit>,
    /// The definition Delete asked about: the next Delete deletes it.
    pub delete_asked: Option<String>,
    /// What the dialog asks or reports.
    pub note: Option<String>,
    /// Why the song did not take the last edit.
    pub problem: Option<String>,
}

impl CueDialog {
    /// The right panel's heading: `Cue applied on "VolcaFM"`.
    #[must_use]
    pub fn applied_heading(&self) -> String {
        format!("Cue applied on \"{}\"", self.placement.line.track_name)
    }

    /// The definition chosen for the right panel.
    #[must_use]
    pub fn chosen_definition(&self) -> Option<&CueDefinition> {
        self.definitions.get(self.chosen?)
    }

    /// What the chosen cue's value field holds: `Value` for a cc cue,
    /// `Program number` for program; `None` for start, stop and continue.
    #[must_use]
    pub fn value_label(&self) -> Option<&'static str> {
        match self.chosen_definition()?.message() {
            CueMessage::ControlChange { .. } => Some("Value"),
            CueMessage::ProgramChange { .. } => Some("Program number"),
            CueMessage::Start | CueMessage::Stop | CueMessage::Continue => None,
        }
    }

    /// The right panel's fields and buttons for the chosen cue, top to
    /// bottom.
    #[must_use]
    pub fn fields(&self) -> Vec<CueField> {
        let mut fields: Vec<CueField> = Vec::new();
        if self.chosen.is_some() {
            if self.value_label().is_some() {
                fields.push(CueField::Value);
            }
            fields.push(CueField::Delay);
            if self.placement.inside_repeat {
                fields.push(CueField::Passes);
            }
        }
        fields.extend(CueField::BUTTONS);
        fields
    }

    /// The definition's own value, as the value field shows it: the
    /// controller's default value or the default program number.
    fn default_value(definition: &CueDefinition) -> String {
        match definition.message() {
            CueMessage::ControlChange { value, .. } => {
                value.map_or_else(String::new, |v| v.value().to_string())
            }
            CueMessage::ProgramChange { program } => {
                program.map_or_else(String::new, |p| p.value().to_string())
            }
            CueMessage::Start | CueMessage::Stop | CueMessage::Continue => String::new(),
        }
    }

    /// The use's own value, when it writes one.
    fn own_value(&self) -> Option<String> {
        self.existing
            .as_ref()?
            .values
            .first()
            .map(ToString::to_string)
    }

    /// The use's own delay in ms, when it writes one.
    fn own_delay(&self) -> Option<String> {
        self.existing
            .as_ref()?
            .delay
            .map(|delay: Duration| milliseconds(delay).to_string())
    }

    /// The right panel takes the definition at `place`: its default value
    /// and delay, or what the use already writes.
    fn choose(&mut self, place: usize) {
        let Some(definition) = self.definitions.get(place) else {
            return;
        };
        self.chosen = Some(place);
        let takes_value: bool = !matches!(
            definition.message(),
            CueMessage::Start | CueMessage::Stop | CueMessage::Continue
        );
        let value: String = match self.own_value() {
            Some(own) if takes_value => own,
            _ => Self::default_value(definition),
        };
        let delay: String = self
            .own_delay()
            .unwrap_or_else(|| milliseconds(definition.delay()).to_string());
        self.value = TextField::new(&value);
        self.delay = TextField::new(&delay);
        // The cursor to the first field; start, stop and continue take no
        // value, so to Apply.
        self.focus = CueFocus::Field(if takes_value {
            CueField::Value
        } else {
            CueField::Apply
        });
    }

    /// The chosen cue as written before its colon: `"LPF" 64`,
    /// `"LVL"(delay_cue:35ms)`, `"program"("1st repeat only") 7`. A value
    /// or delay is written when it differs from the definition's, or the
    /// use already wrote its own.
    ///
    /// # Errors
    ///
    /// When no cue is chosen, or a number is missing or not a number.
    pub fn written(&self) -> Result<String, String> {
        let definition: &CueDefinition = self
            .chosen_definition()
            .ok_or_else(|| String::from("Choose a cue in the left panel."))?;
        let value_text: &str = self.value.text().trim();
        let values: Vec<u8> = match self.value_label() {
            None => Vec::new(),
            Some(label) => {
                let own: bool = self.own_value().as_deref() == Some(value_text);
                let differs: bool = value_text != Self::default_value(definition);
                if value_text.is_empty() || !(own || differs) {
                    Vec::new()
                } else {
                    vec![value_text.parse::<u8>().map_err(|_| {
                        format!("The {} is a whole number, 0 to 127.", label.to_lowercase())
                    })?]
                }
            }
        };
        let delay_text: &str = self.delay.text().trim();
        let own_delay: bool = self.own_delay().as_deref() == Some(delay_text);
        let delay_differs: bool = delay_of(delay_text)? != definition.delay();
        let delay: Option<Duration> = if own_delay || delay_differs {
            Some(delay_of(delay_text)?)
        } else {
            None
        };
        Ok(WrittenCue {
            name: definition.name().to_string(),
            first_repeat_only: self.placement.inside_repeat && self.first_repeat_only,
            delay,
            values,
        }
        .text())
    }

    /// The element exactly as the song will hold it: `"LPF" 64:q`.
    ///
    /// # Errors
    ///
    /// As `written`, or when the element's length is no single note value.
    pub fn element_text(&self) -> Result<String, String> {
        let length = describe_length(self.placement.length_ticks)
            .letters
            .ok_or_else(|| String::from("The element's length is no single note value."))?;
        Ok(format!("{}:{length}", self.written()?))
    }

    /// ↑ ↓ in the list.
    fn step_list(&mut self, down: bool) {
        let last: usize = self.definitions.len().saturating_sub(1);
        self.list = if down {
            (self.list + 1).min(last)
        } else {
            self.list.saturating_sub(1)
        };
    }

    /// ↑ ↓ through the right panel's fields and buttons.
    fn step_fields(&mut self, current: CueField, down: bool) {
        let fields: Vec<CueField> = self.fields();
        let place: usize = fields
            .iter()
            .position(|field: &CueField| *field == current)
            .unwrap_or(0);
        let next: usize = if down {
            (place + 1).min(fields.len() - 1)
        } else {
            place.saturating_sub(1)
        };
        self.focus = CueFocus::Field(fields[next]);
    }

    /// Tab: to the other panel. Moving to the left puts ▸ on the cue chosen
    /// on the right.
    fn switch_panel(&mut self) {
        if self.focus.on_left() {
            if self.editing.is_none() {
                self.focus = CueFocus::Field(self.fields()[0]);
            }
        } else {
            if let Some(chosen) = self.chosen {
                self.list = chosen;
            }
            self.focus = CueFocus::List;
        }
    }

    fn text_field_mut(&mut self, field: CueField) -> Option<&mut TextField> {
        match field {
            CueField::Value => Some(&mut self.value),
            CueField::Delay => Some(&mut self.delay),
            CueField::Passes | CueField::Apply | CueField::Cancel => None,
        }
    }
}

/// What a key or click asks the dialog for.
enum CueOutcome {
    Stay,
    Close,
    /// Write the chosen cue into the element.
    Apply,
    /// Write the opened definition.
    WriteDefinition,
    /// Delete the definition asked about, and its uses.
    DeleteDefinition(String),
}

impl Session {
    /// The Cue Apply Dialog, while it is open.
    #[must_use]
    pub fn cue_dialog(&self) -> Option<&CueDialog> {
        self.cue_dialog.as_ref()
    }

    /// `*` or Enter on a cue line's element: the dialog for that element.
    pub(super) fn open_cue_dialog(&mut self) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        match self.cue_line_placement() {
            Ok((placement, existing)) => self.show_cue_dialog(placement, existing),
            Err(why) => self.say(MessageKind::Problem, format!("Cue: {why}.")),
        }
    }

    /// `*` (`Cue_Spec.md`, section 6). On a cue line: the dialog. On a voice
    /// track's note, when the track has cue lines: its first cue line at
    /// that note, the rest there split to the note's place and length and
    /// selected. When it has none: the dialog for the note, the cue line
    /// made only on Apply.
    pub(super) fn apply_cue_key(&mut self) {
        if self.mode != super::Mode::SectionEditor {
            return;
        }
        if self.selected_cue_line().is_some() {
            self.open_cue_dialog();
            return;
        }
        if self.selection.line != SelectedLine::Notes {
            self.say(
                MessageKind::Problem,
                String::from("* places a cue at a note or on a cue line. Select one first."),
            );
            return;
        }
        let Some(track_name) = self
            .timeline
            .tracks
            .get(self.selection.track)
            .map(|view| view.name.clone())
        else {
            return;
        };
        let first_line: Option<usize> = self
            .section_cue_lines()
            .iter()
            .position(|line: &CueLine| line.track_name == track_name);
        let note: Option<(usize, u64, u64)> = self.selected_note_span();
        let Some((bar_index, start_ticks, length_ticks)) = note else {
            self.say(MessageKind::Problem, String::from("No note is selected."));
            return;
        };
        match first_line {
            Some(place) => self.select_cue_rest_at(place, (bar_index, start_ticks, length_ticks)),
            None => {
                match self.new_line_placement(&track_name, (bar_index, start_ticks, length_ticks)) {
                    Ok(placement) => self.show_cue_dialog(placement, None),
                    Err(why) => self.say(MessageKind::Problem, format!("Cue: {why}.")),
                }
            }
        }
    }

    /// The selected note's bar, its start in ticks from the bar's start,
    /// and its length.
    fn selected_note_span(&self) -> Option<(usize, u64, u64)> {
        let entry: &EntryView = self.timeline.entries.get(self.selection.entry)?;
        let bar: &BarView = entry.bars.get(self.selection.first_bar)?;
        let element = bar
            .tracks
            .get(self.selection.track)?
            .elements
            .iter()
            .find(|element| element.line_element_index == self.selection.element)?;
        Some((
            self.selection.first_bar,
            element.offset_ticks,
            element.length_ticks,
        ))
    }

    /// `*` on a note of a track with cue lines: the cue line at `place` (among
    /// the section's) selected at the note. A rest across the note is split
    /// so a rest starts on the note's place with its length, and that rest
    /// is selected.
    fn select_cue_rest_at(
        &mut self,
        place: usize,
        (bar_index, start_ticks, length_ticks): (usize, u64, u64),
    ) {
        self.selection.line = SelectedLine::Cue(place);
        self.selection.line_itself = false;
        self.select_element_at((bar_index, start_ticks));
        let element: usize = self.selection.element;
        // The element selected there: (start, length, is a rest).
        let found: Option<(u64, u64, bool)> = self.selected_cue_line().and_then(|line| {
            self.timeline
                .entries
                .get(self.selection.entry)?
                .bars
                .get(bar_index)?
                .tracks
                .get(self.selection.track)?
                .cue_lines
                .iter()
                .find(|cue_line| cue_line.number == line.number)?
                .elements
                .iter()
                .find(|view| view.line_element_index == element)
                .map(|view| (view.offset_ticks, view.length_ticks, view.cue.is_none()))
        });
        let needs_split: bool = found.is_some_and(|(start, length, rest)| {
            rest && (start, length) != (start_ticks, length_ticks)
                && start <= start_ticks
                && start + length >= start_ticks + length_ticks
        });
        if needs_split {
            self.edit_notes("The cue line's rest split at the note", |_, work, _| {
                split_rest_at(work, element, (start_ticks, length_ticks))
            });
        } else {
            self.say(
                MessageKind::Done,
                String::from("Cue line selected at the note. * or Enter applies a cue."),
            );
        }
    }

    /// The selected cue line's element, as the dialog places a cue on it,
    /// and the cue it holds.
    fn cue_line_placement(&self) -> Result<(CuePlacement, Option<WrittenCue>), String> {
        let line: CueLine = self
            .selected_cue_line()
            .ok_or_else(|| String::from("no cue line is selected"))?;
        let section_name: String = self
            .shown_section_name()
            .ok_or_else(|| String::from("no section is selected"))?;
        let element: usize = self.selection.element.min(self.selection.last_element);
        let (bar_index, start_ticks, length_ticks, existing) =
            self.with_line_target_to_read(|target| {
                let work: WorkLine = work_line_of(target)?;
                let (bar_index, place) = work
                    .locate(element)
                    .ok_or_else(|| String::from("no cue or rest is selected"))?;
                let start_ticks: u64 = work.bars[bar_index][..place]
                    .iter()
                    .map(|element: &WorkElement| element.written.length_ticks)
                    .sum();
                let written = &work.bars[bar_index][place].written;
                let existing: Option<WrittenCue> = match &written.sound {
                    WrittenSound::Plays(ElementContents::Cue(placed)) => {
                        Some(written_cue(placed.written())?)
                    }
                    _ => None,
                };
                Ok((bar_index, start_ticks, written.length_ticks, existing))
            })?;
        let meter: TimeSignature = self.bar_meter(bar_index)?;
        let inside_repeat: bool = cue_bar_in_repeat(
            self.document.text(),
            self.document.source(),
            (&section_name, &line, bar_index),
        )?;
        Ok((
            CuePlacement {
                line,
                new_line: false,
                section_name,
                bar_index,
                meter,
                start_ticks,
                length_ticks,
                element: Some(element),
                inside_repeat,
            },
            existing,
        ))
    }

    /// `*` on a note of a track with no cue line: its cue line 1, made on
    /// Apply, at the note.
    fn new_line_placement(
        &self,
        track_name: &str,
        (bar_index, start_ticks, length_ticks): (usize, u64, u64),
    ) -> Result<CuePlacement, String> {
        let section_name: String = self
            .shown_section_name()
            .ok_or_else(|| String::from("no section is selected"))?;
        let inside_repeat: bool = self.bar_in_repeat(bar_index)?;
        Ok(CuePlacement {
            line: CueLine {
                track_name: track_name.to_string(),
                number: 1,
            },
            new_line: true,
            section_name,
            bar_index,
            meter: self.bar_meter(bar_index)?,
            start_ticks,
            length_ticks,
            element: None,
            inside_repeat,
        })
    }

    /// Whether bar `bar_index` (as played) is inside repeat signs. Every
    /// line of a section has the same bars, so the notes line says.
    fn bar_in_repeat(&self, bar_index: usize) -> Result<bool, String> {
        let layout = self.selected_layout()?;
        Ok(layout
            .played_bars
            .get(bar_index)
            .is_some_and(|written: &usize| {
                layout
                    .bars
                    .get(*written)
                    .is_some_and(|bar| bar.repeat_group.is_some())
            }))
    }

    fn bar_meter(&self, bar_index: usize) -> Result<TimeSignature, String> {
        self.timeline
            .entries
            .get(self.selection.entry)
            .and_then(|entry: &EntryView| entry.bars.get(bar_index))
            .map(|bar: &BarView| bar.meter)
            .ok_or_else(|| String::from("no bar is selected"))
    }

    /// The dialog opened on `placement`: on a cue, that cue chosen with its
    /// values; on a rest, the cue R would place there.
    fn show_cue_dialog(&mut self, placement: CuePlacement, existing: Option<WrittenCue>) {
        let definitions: Vec<CueDefinition> = self.document.song().cue_definitions().to_vec();
        let first_repeat_only: bool = existing.as_ref().is_some_and(|cue| cue.first_repeat_only);
        let start_name: Option<String> = match &existing {
            Some(cue) => Some(cue.name.clone()),
            None => self.cue_r_would_place(&placement),
        };
        let mut dialog: CueDialog = CueDialog {
            placement,
            existing,
            definitions,
            list: 0,
            chosen: None,
            value: TextField::new(""),
            delay: TextField::new(""),
            first_repeat_only,
            focus: CueFocus::List,
            editing: None,
            delete_asked: None,
            note: None,
            problem: None,
        };
        if let Some(place) =
            start_name.and_then(|name| dialog.definitions.iter().position(|d| d.name() == name))
        {
            dialog.list = place;
            dialog.choose(place);
        }
        self.say(MessageKind::Done, dialog.applied_heading());
        self.cue_dialog = Some(dialog);
    }

    /// The name of the cue R would place at the dialog's rest: the nearest
    /// cue before it on the line, else the song's first definition.
    fn cue_r_would_place(&self, placement: &CuePlacement) -> Option<String> {
        let definitions: &[CueDefinition] = self.document.song().cue_definitions();
        let Some(element) = placement.element else {
            return definitions.first().map(|d| d.name().to_string());
        };
        self.with_line_target_to_read(|target| {
            let mut work: WorkLine = work_line_of(target)?;
            toggle_cue_rests(definitions, &mut work, NoteRange::one(element))?;
            match work.element(element).map(|element| &element.written.sound) {
                Some(WrittenSound::Plays(ElementContents::Cue(placed))) => {
                    Ok(placed.name().to_string())
                }
                _ => Err(String::from("no cue")),
            }
        })
        .ok()
        .or_else(|| definitions.first().map(|d| d.name().to_string()))
    }

    /// Typed text: digits into the value and delay, a name into a
    /// definition's name or symbol. True when the dialog is open.
    pub(super) fn type_into_cue_dialog(&mut self, typed: &str) -> bool {
        let Some(dialog) = self.cue_dialog.as_mut() else {
            return false;
        };
        let digits: String = typed.chars().filter(char::is_ascii_digit).collect();
        match dialog.focus {
            CueFocus::Field(field) => {
                if let Some(text_field) = dialog.text_field_mut(field) {
                    text_field.insert(&digits);
                }
            }
            CueFocus::Definition => {
                if let Some(edit) = dialog.editing.as_mut() {
                    let row: DefinitionRow = edit.row;
                    if let Some(window) = edit.notes_window.as_mut() {
                        // The notes take any text, a paste of many lines too.
                        if window.focus == NotesFocus::Text {
                            window.text.insert(typed);
                        }
                    } else if row == DefinitionRow::Hint {
                        edit.type_hint(typed);
                    } else if let Some(text_field) = edit.field_mut() {
                        if matches!(row, DefinitionRow::Name | DefinitionRow::Symbol) {
                            // A name and a glyph name sit between double
                            // quotes.
                            text_field.insert(&typed.replace('"', ""));
                        } else {
                            text_field.insert(&digits);
                        }
                    }
                }
            }
            CueFocus::List | CueFocus::ListButton(_) => {}
        }
        true
    }

    /// The keys and clicks while the dialog is open. True when it is open:
    /// nothing else acts.
    pub(super) fn cue_dialog_takes(&mut self, command: Command) -> bool {
        let Some(mut dialog) = self.cue_dialog.take() else {
            return false;
        };
        dialog.problem = None;
        let outcome: CueOutcome = match command {
            Command::CueClick(target) => cue_click(&mut dialog, target),
            // Tab in the Notes window goes round its text and buttons.
            Command::SwitchPane if dialog.focus != CueFocus::Definition => {
                dialog.delete_asked = None;
                dialog.switch_panel();
                CueOutcome::Stay
            }
            _ => match dialog.focus {
                CueFocus::List => list_key(&mut dialog, command),
                CueFocus::ListButton(button) => list_button_key(&mut dialog, button, command),
                CueFocus::Field(field) => field_key(&mut dialog, field, command),
                CueFocus::Definition => definition_key(&mut dialog, command),
            },
        };
        self.carry_out_cue(dialog, outcome);
        true
    }

    fn carry_out_cue(&mut self, mut dialog: CueDialog, outcome: CueOutcome) {
        let result: Result<bool, String> = match outcome {
            CueOutcome::Stay => Ok(false),
            CueOutcome::Close => {
                self.say(MessageKind::Done, String::from("Cue dialog closed."));
                return;
            }
            CueOutcome::Apply => self.apply_cue(&dialog).map(|()| true),
            CueOutcome::WriteDefinition => self.write_definition(&mut dialog).map(|()| false),
            CueOutcome::DeleteDefinition(name) => {
                self.delete_definition(&mut dialog, &name).map(|()| false)
            }
        };
        if let Some(name) = &dialog.delete_asked {
            dialog.note = Some(self.delete_question(name));
        }
        match result {
            // The cue is written: the dialog closes.
            Ok(true) => {}
            Ok(false) => self.cue_dialog = Some(dialog),
            Err(why) => {
                self.say(
                    MessageKind::Problem,
                    format!("{}: not done. {why}", dialog.applied_heading()),
                );
                dialog.problem = Some(why);
                self.cue_dialog = Some(dialog);
            }
        }
    }

    /// Apply: the chosen cue written into the element, keeping its place
    /// and length; on a new line, the line made with the cue at the note.
    fn apply_cue(&mut self, dialog: &CueDialog) -> Result<(), String> {
        let written: String = dialog.written()?;
        // The song's own reading of the cue, so a missing or extra value is
        // refused here, with the reader's reason, before anything changes.
        let placed =
            parse_placed_cue(&written, &dialog.definitions).map_err(|why| format!("{why}."))?;
        let placement: &CuePlacement = &dialog.placement;
        let what: String = format!(
            "{} bar {}: {}",
            placement.line.label(),
            placement.bar_index + 1,
            dialog.element_text()?
        );
        let Some(element) = placement.element else {
            return self.apply_on_new_line(dialog, &written, &what);
        };
        let before: String = self.document.text().to_string();
        self.edit_notes(&what, |_, work, _| {
            let (bar_index, place) = work
                .locate(element)
                .ok_or_else(|| String::from("the element is gone"))?;
            work.bars[bar_index][place].written.sound =
                WrittenSound::Plays(ElementContents::Cue(placed));
            clear_broken_ties(work);
            Ok(NoteRange::one(element))
        });
        if self.document.text() == before {
            return Err(self.message().map_or_else(
                || String::from("The song did not take it."),
                |m| m.text.clone(),
            ));
        }
        Ok(())
    }

    /// Apply on a note of a track with no cue line: its cue line 1 added,
    /// holding the cue at the note and rests elsewhere, as one edit.
    fn apply_on_new_line(
        &mut self,
        dialog: &CueDialog,
        written: &str,
        what: &str,
    ) -> Result<(), String> {
        let placement: &CuePlacement = &dialog.placement;
        let with_line: String = self.with_target(|target| add_cue_line(target, &placement.line))?;
        let source: SongSource = SongSource::read(&with_line);
        let bar_text: String = cue_bars_as_played(
            &with_line,
            &source,
            &placement.section_name,
            &placement.line,
        )?
        .get(placement.bar_index)
        .cloned()
        .ok_or_else(|| format!("bar {} is not in the section", placement.bar_index + 1))?;
        let bar: String = bar_with_cue(
            &cue_bar_elements(&bar_text, placement.meter)?,
            placement.meter,
            (placement.start_ticks, placement.length_ticks),
            written,
        )
        .map_err(|why| format!("{why}."))?;
        let text: String = set_cue_bar(
            &with_line,
            &source,
            (
                &placement.section_name,
                &placement.line,
                placement.bar_index,
            ),
            &bar,
        )
        .map_err(|why| format!("{why}."))?;
        self.replace_for_cue(text, what)?;
        self.say(MessageKind::Done, format!("{what}."));
        Ok(())
    }

    fn replace_for_cue(&mut self, text: String, what: &str) -> Result<(), String> {
        match self.document.replace(text, what) {
            Ok(()) => {
                self.after_document_change();
                Ok(())
            }
            Err(refused) => Err(refused.messages.join(" ")),
        }
    }

    /// Enter on the opened definition's last row: the definition written,
    /// new or changed; a renamed cue is renamed where it is placed.
    fn write_definition(&mut self, dialog: &mut CueDialog) -> Result<(), String> {
        let Some(edit) = dialog.editing.clone() else {
            return Ok(());
        };
        let name: String = edit.name.text().trim().to_string();
        if name.is_empty() {
            return Err(String::from("Give the cue a name."));
        }
        if name.contains('"') {
            return Err(String::from("A cue's name has no double quote."));
        }
        // The four fixed names cannot be renamed (`Cue_Spec.md`, section 1).
        if let Some(old_name) = edit.original.as_deref()
            && FIXED_CUE_NAMES.contains(&old_name)
            && old_name != name
        {
            return Err(format!(
                "\"{old_name}\" is a fixed name and cannot be renamed."
            ));
        }
        if reads_as_message(&name) && !FIXED_CUE_NAMES.contains(&name.as_str()) {
            return Err(format!(
                "\"{name}\" is a message, not a name. Give the cue a name of its own."
            ));
        }
        if edit.original.as_deref() != Some(name.as_str())
            && dialog.definitions.iter().any(|d| d.name() == name)
        {
            return Err(format!("The song already defines a cue \"{name}\"."));
        }
        let definition: CueDefinition = edit.definition(&name)?;
        let message: CueMessage = definition.message();
        let text: String = match &edit.original {
            None => add_cue_definition(self.document.text(), self.document.source(), &definition),
            Some(old_name) => change_cue_definition(
                self.document.text(),
                self.document.source(),
                old_name,
                &definition,
            ),
        }
        .map_err(|why| format!("{why}."))?;
        let what: String = match &edit.original {
            None => format!("Cue \"{name}\" defined: {message}"),
            Some(old_name) if *old_name != name => {
                format!("Cue \"{old_name}\" is now \"{name}\": {message}")
            }
            Some(_) => format!("Cue \"{name}\" changed: {message}"),
        };
        self.replace_for_cue(text, &what)?;
        self.say(MessageKind::Done, format!("{what}."));
        let chosen_name: Option<String> = dialog.chosen_definition().map(|d| d.name().to_string());
        dialog.definitions = self.document.song().cue_definitions().to_vec();
        dialog.editing = None;
        dialog.focus = CueFocus::List;
        if let Some(place) = dialog.definitions.iter().position(|d| d.name() == name) {
            dialog.list = place;
        }
        // The right panel keeps its cue, under its new name if renamed.
        let kept: Option<String> = match (&edit.original, chosen_name) {
            (Some(old), Some(chosen)) if *old == chosen => Some(name.clone()),
            (_, chosen) => chosen,
        };
        dialog.chosen =
            kept.and_then(|kept| dialog.definitions.iter().position(|d| d.name() == kept));
        Ok(())
    }

    /// The second Delete on a definition: it is deleted, and each of its
    /// uses made a rest.
    fn delete_definition(&mut self, dialog: &mut CueDialog, name: &str) -> Result<(), String> {
        let uses: usize = cue_uses(self.document.song(), name).len();
        let text: String =
            delete_cue_definition(self.document.text(), self.document.source(), name)
                .map_err(|why| format!("{why}."))?;
        let what: String = if uses == 0 {
            format!("Cue \"{name}\" deleted")
        } else {
            format!("Cue \"{name}\" deleted, and its uses made rests")
        };
        self.replace_for_cue(text, &what)?;
        self.say(MessageKind::Done, format!("{what}."));
        let chosen_name: Option<String> = dialog.chosen_definition().map(|d| d.name().to_string());
        dialog.definitions = self.document.song().cue_definitions().to_vec();
        dialog.list = dialog.list.min(dialog.definitions.len().saturating_sub(1));
        dialog.chosen = chosen_name
            .filter(|chosen| chosen != name)
            .and_then(|chosen| dialog.definitions.iter().position(|d| d.name() == chosen));
        if dialog.existing.as_ref().is_some_and(|cue| cue.name == name) {
            // The element is a rest now.
            dialog.existing = None;
        }
        Ok(())
    }

    /// The question the first Delete on a definition asks.
    fn delete_question(&self, name: &str) -> String {
        let uses: Vec<(String, usize)> = cue_uses(self.document.song(), name);
        if uses.is_empty() {
            format!("Delete \"{name}\"? Delete again deletes it; Esc keeps it.")
        } else {
            let count: String = if uses.len() == 1 {
                String::from("once")
            } else {
                format!("{} times", uses.len())
            };
            format!(
                "\"{name}\" is placed {count}: {}. Delete again removes the cue and every use \
                 (each becomes a rest); Esc keeps it.",
                uses_words(&uses)
            )
        }
    }
}

/// `*` on a note: the cue line's element at `element` (the one sounding at
/// the note's start) split, when it is a rest across the note, so a rest
/// starts at `start_ticks` for `length_ticks`. Returns that rest, or the
/// element as it was.
fn split_rest_at(
    work: &mut WorkLine,
    element: usize,
    (start_ticks, length_ticks): (u64, u64),
) -> Result<NoteRange, String> {
    let (bar_index, place) = work
        .locate(element)
        .ok_or_else(|| String::from("the cue line has no element there"))?;
    let element_start: u64 = work.bars[bar_index][..place]
        .iter()
        .map(|element: &WorkElement| element.written.length_ticks)
        .sum();
    let written = work.bars[bar_index][place].written.clone();
    let element_end: u64 = element_start + written.length_ticks;
    let end_ticks: u64 = start_ticks + length_ticks;
    let is_rest: bool = written.sound == WrittenSound::Rest;
    let already: bool = element_start == start_ticks && element_end == end_ticks;
    if !is_rest || already || element_start > start_ticks || element_end < end_ticks {
        return Ok(NoteRange::one(element));
    }
    let meter: TimeSignature = work.bar_meters[bar_index];
    let octave: i8 = written.octave_shift_octaves;
    let before: Vec<WorkElement> = rests(meter, element_start, start_ticks, octave)?;
    let mut middle: Vec<WorkElement> = rests(meter, start_ticks, end_ticks, octave)?;
    if middle.len() > 1
        && let Some(value) = note_spelling::note_value::NoteValue::from_ticks(length_ticks)
    {
        // One rest of the note's length, when one note value writes it.
        middle.truncate(1);
        middle[0].written.length_ticks = value.ticks();
    }
    let after: Vec<WorkElement> = rests(meter, end_ticks, element_end, octave)?;
    let selected: usize = place + before.len();
    let replacement: Vec<WorkElement> = before.into_iter().chain(middle).chain(after).collect();
    work.bars[bar_index].splice(place..=place, replacement);
    Ok(NoteRange::one(work.index_of(bar_index, selected)))
}

/// The keys while the list has the cursor.
fn list_key(dialog: &mut CueDialog, command: Command) -> CueOutcome {
    let asked: Option<String> = dialog.delete_asked.take();
    match command {
        Command::Cancel if asked.is_some() => {
            dialog.note = Some(String::from("Kept."));
            CueOutcome::Stay
        }
        Command::Cancel => CueOutcome::Close,
        Command::Up => {
            dialog.note = None;
            dialog.step_list(false);
            CueOutcome::Stay
        }
        Command::Down if dialog.list + 1 >= dialog.definitions.len() => {
            dialog.focus = CueFocus::ListButton(ListButton::New);
            CueOutcome::Stay
        }
        Command::Down => {
            dialog.note = None;
            dialog.step_list(true);
            CueOutcome::Stay
        }
        Command::Commit => {
            dialog.note = None;
            dialog.choose(dialog.list);
            CueOutcome::Stay
        }
        // The Delete key in the list deletes the row under the cursor.
        Command::EntryKey(EntryKey::Delete) => {
            let place: usize = dialog.list;
            ask_or_delete(dialog, asked.as_deref(), place)
        }
        _ => CueOutcome::Stay,
    }
}

/// Delete on the definition at `place`: the first press asks, the second
/// deletes. The four fixed names cannot be deleted.
fn ask_or_delete(dialog: &mut CueDialog, asked: Option<&str>, place: usize) -> CueOutcome {
    let Some(definition) = dialog.definitions.get(place) else {
        return CueOutcome::Stay;
    };
    if definition.is_fixed() {
        dialog.note = Some(format!(
            "\"{}\" is a fixed name and cannot be deleted.",
            definition.name()
        ));
        return CueOutcome::Stay;
    }
    let name: String = definition.name().to_string();
    if asked == Some(name.as_str()) {
        dialog.note = None;
        CueOutcome::DeleteDefinition(name)
    } else {
        // The question is filled in by the caller's song.
        dialog.delete_asked = Some(name);
        CueOutcome::Stay
    }
}

/// The keys while New, Edit or Delete has the cursor.
fn list_button_key(dialog: &mut CueDialog, button: ListButton, command: Command) -> CueOutcome {
    let asked: Option<String> = dialog.delete_asked.take();
    match command {
        Command::Cancel if asked.is_some() => {
            dialog.note = Some(String::from("Kept."));
            CueOutcome::Stay
        }
        Command::Cancel => CueOutcome::Close,
        Command::Up => {
            dialog.focus = CueFocus::List;
            CueOutcome::Stay
        }
        Command::Left | Command::Right => {
            let place: usize = ListButton::ALL
                .iter()
                .position(|b| *b == button)
                .unwrap_or(0);
            let next: usize = if command == Command::Right {
                (place + 1).min(ListButton::ALL.len() - 1)
            } else {
                place.saturating_sub(1)
            };
            dialog.focus = CueFocus::ListButton(ListButton::ALL[next]);
            CueOutcome::Stay
        }
        Command::Commit => press_list_button(dialog, button, asked.as_deref()),
        _ => CueOutcome::Stay,
    }
}

fn press_list_button(
    dialog: &mut CueDialog,
    button: ListButton,
    asked: Option<&str>,
) -> CueOutcome {
    dialog.note = None;
    // Edit and Delete act on the cue chosen (marked >), not on the row the
    // cursor passed on its way down to the buttons.
    let chosen: usize = dialog.chosen.unwrap_or(dialog.list);
    match button {
        ListButton::New => {
            dialog.editing = Some(DefinitionEdit::new_cue());
            dialog.focus = CueFocus::Definition;
        }
        ListButton::Edit => {
            if let Some(definition) = dialog.definitions.get(chosen) {
                dialog.editing = Some(DefinitionEdit::of(definition));
                dialog.focus = CueFocus::Definition;
            }
        }
        ListButton::Delete => return ask_or_delete(dialog, asked, chosen),
    }
    CueOutcome::Stay
}

/// The keys while a field or button of the right panel has the cursor.
fn field_key(dialog: &mut CueDialog, field: CueField, command: Command) -> CueOutcome {
    match command {
        Command::Cancel => CueOutcome::Close,
        Command::Up | Command::Down => {
            dialog.step_fields(field, command == Command::Down);
            CueOutcome::Stay
        }
        Command::Left | Command::Right => {
            let right: bool = command == Command::Right;
            match field {
                CueField::Passes => dialog.first_repeat_only = right,
                CueField::Apply | CueField::Cancel => {
                    dialog.focus = CueFocus::Field(if right {
                        CueField::Cancel
                    } else {
                        CueField::Apply
                    });
                }
                CueField::Value | CueField::Delay => {
                    if let Some(text_field) = dialog.text_field_mut(field) {
                        if right {
                            text_field.right();
                        } else {
                            text_field.left();
                        }
                    }
                }
            }
            CueOutcome::Stay
        }
        Command::EntryKey(key) => {
            if let Some(text_field) = dialog.text_field_mut(field) {
                edit_text(text_field, key);
            }
            CueOutcome::Stay
        }
        // Enter on Cancel closes; on a field or Apply it applies.
        Command::Commit if field == CueField::Cancel => CueOutcome::Close,
        Command::Commit => CueOutcome::Apply,
        _ => CueOutcome::Stay,
    }
}

/// The Cue Definition Dialog closed without writing.
fn drop_definition(dialog: &mut CueDialog) -> CueOutcome {
    dialog.editing = None;
    dialog.focus = CueFocus::List;
    dialog.note = Some(String::from("Definition not changed."));
    CueOutcome::Stay
}

/// The keys while the Cue Definition Dialog is open; while its grid of
/// symbols is open, the grid takes them.
fn definition_key(dialog: &mut CueDialog, command: Command) -> CueOutcome {
    let Some(edit) = dialog.editing.as_mut() else {
        dialog.focus = CueFocus::List;
        return CueOutcome::Stay;
    };
    if let Some(place) = edit.grid {
        match command {
            Command::Cancel => edit.grid = None,
            Command::Commit => edit.pick_symbol(place),
            Command::Left | Command::Right | Command::Up | Command::Down => {
                edit.step_grid(command);
            }
            _ => {}
        }
        return CueOutcome::Stay;
    }
    if edit.notes_window.is_some() {
        notes_key(edit, command);
        return CueOutcome::Stay;
    }
    match command {
        Command::Cancel => drop_definition(dialog),
        Command::Up | Command::Down => {
            edit.step_rows(command == Command::Down);
            CueOutcome::Stay
        }
        Command::Left | Command::Right => {
            let right: bool = command == Command::Right;
            if edit.row.is_button() {
                edit.row = if right {
                    DefinitionRow::Cancel
                } else {
                    DefinitionRow::Update
                };
            } else if let Some(text_field) = edit.field_mut() {
                if right {
                    text_field.right();
                } else {
                    text_field.left();
                }
            }
            CueOutcome::Stay
        }
        Command::EntryKey(key) => {
            if let Some(text_field) = edit.field_mut() {
                edit_text(text_field, key);
            }
            CueOutcome::Stay
        }
        Command::Commit => match edit.row {
            DefinitionRow::Symbol => {
                edit.open_grid();
                CueOutcome::Stay
            }
            DefinitionRow::Notes => {
                edit.open_notes();
                CueOutcome::Stay
            }
            DefinitionRow::Update => CueOutcome::WriteDefinition,
            DefinitionRow::Cancel => drop_definition(dialog),
            DefinitionRow::Name
            | DefinitionRow::Number
            | DefinitionRow::Value
            | DefinitionRow::Delay
            | DefinitionRow::Hint => {
                edit.step_rows(true);
                CueOutcome::Stay
            }
        },
        _ => CueOutcome::Stay,
    }
}

/// The keys while the Notes window is open: on the text, Enter starts a
/// new line and the arrows move the cursor; Tab goes round the text, Done
/// and Cancel; Done keeps the text, Cancel and Esc drop the change.
fn notes_key(edit: &mut DefinitionEdit, command: Command) {
    let Some(window) = edit.notes_window.as_mut() else {
        return;
    };
    match (command, window.focus) {
        (Command::Cancel, _) | (Command::Commit, NotesFocus::Cancel) => edit.notes_window = None,
        (Command::Commit, NotesFocus::Done) => {
            edit.notes = window.text.text();
            edit.notes_window = None;
        }
        (Command::SwitchPane, focus) => {
            window.focus = match focus {
                NotesFocus::Text => NotesFocus::Done,
                NotesFocus::Done => NotesFocus::Cancel,
                NotesFocus::Cancel => NotesFocus::Text,
            };
        }
        (Command::Left | Command::Right, NotesFocus::Done | NotesFocus::Cancel) => {
            window.focus = if command == Command::Right {
                NotesFocus::Cancel
            } else {
                NotesFocus::Done
            };
        }
        (Command::Commit, NotesFocus::Text) => window.text.new_line(),
        (Command::Left, NotesFocus::Text) => window.text.left(),
        (Command::Right, NotesFocus::Text) => window.text.right(),
        (Command::Up, NotesFocus::Text) => window.text.up(),
        (Command::Down, NotesFocus::Text) => window.text.down(),
        (Command::EntryKey(key), NotesFocus::Text) => match key {
            EntryKey::Backspace => window.text.backspace(),
            EntryKey::Delete => window.text.delete(),
            EntryKey::Left => window.text.left(),
            EntryKey::Right => window.text.right(),
            EntryKey::Home => window.text.home(),
            EntryKey::End => window.text.end(),
        },
        _ => {}
    }
}

/// A click anywhere in the dialog.
fn cue_click(dialog: &mut CueDialog, target: CueTarget) -> CueOutcome {
    let asked: Option<String> = dialog.delete_asked.take();
    match target {
        CueTarget::List(place) => {
            if dialog.editing.is_none() && place < dialog.definitions.len() {
                dialog.note = None;
                // A click on the definition under ▸ chooses it.
                if place == dialog.list && dialog.focus == CueFocus::List {
                    dialog.choose(place);
                } else {
                    dialog.list = place;
                    dialog.focus = CueFocus::List;
                }
            }
            CueOutcome::Stay
        }
        CueTarget::ListButton(button) => {
            if dialog.editing.is_some() {
                return CueOutcome::Stay;
            }
            dialog.focus = CueFocus::ListButton(button);
            press_list_button(dialog, button, asked.as_deref())
        }
        CueTarget::Field(field) => {
            dialog.focus = CueFocus::Field(field);
            match field {
                CueField::Apply => CueOutcome::Apply,
                CueField::Cancel => CueOutcome::Close,
                CueField::Value | CueField::Delay | CueField::Passes => CueOutcome::Stay,
            }
        }
        CueTarget::Passes(first_only) => {
            dialog.first_repeat_only = first_only;
            dialog.focus = CueFocus::Field(CueField::Passes);
            CueOutcome::Stay
        }
        CueTarget::Definition(row) => {
            let Some(edit) = dialog.editing.as_mut() else {
                return CueOutcome::Stay;
            };
            edit.grid = None;
            edit.row = row;
            dialog.focus = CueFocus::Definition;
            match row {
                DefinitionRow::Symbol => {
                    edit.open_grid();
                    CueOutcome::Stay
                }
                DefinitionRow::Notes => {
                    edit.open_notes();
                    CueOutcome::Stay
                }
                DefinitionRow::Update => CueOutcome::WriteDefinition,
                DefinitionRow::Cancel => drop_definition(dialog),
                DefinitionRow::Name
                | DefinitionRow::Number
                | DefinitionRow::Value
                | DefinitionRow::Delay
                | DefinitionRow::Hint => CueOutcome::Stay,
            }
        }
        CueTarget::Symbol(place) => {
            if let Some(edit) = dialog.editing.as_mut() {
                edit.pick_symbol(place);
            }
            CueOutcome::Stay
        }
        CueTarget::Notes(focus) => {
            if let Some(edit) = dialog.editing.as_mut()
                && let Some(window) = edit.notes_window.as_mut()
            {
                window.focus = focus;
                notes_key(edit, Command::Commit);
            }
            CueOutcome::Stay
        }
    }
}

fn edit_text(text_field: &mut TextField, key: EntryKey) {
    match key {
        EntryKey::Backspace => text_field.backspace(),
        EntryKey::Delete => text_field.delete(),
        EntryKey::Left => text_field.left(),
        EntryKey::Right => text_field.right(),
        EntryKey::Home => text_field.home(),
        EntryKey::End => text_field.end(),
    }
}
