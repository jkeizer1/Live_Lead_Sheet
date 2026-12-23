//! Enter on a cue line's bar in the Section Editor: the cue dialog
//! (`docs/Architecture/Cue_Spec.md`, section 11). On the left, a menu of the
//! song's cue definitions, a "+ New cue" row and the plain messages; a
//! definition is added, changed or deleted in that menu, without leaving
//! the dialog. On the right, the fields that set up the chosen cue in the
//! bar: where it starts, its length, its number or value, and on a bar
//! inside repeat signs whether it is sent on the first repeat only. While
//! the dialog is open it takes the keys and clicks; a cue is placed only by
//! Accept, and a definition is written only when Enter closes its row.

use note_spelling::note_value::{BaseValue, NoteValue};
use song_text::cue_text::{WrittenCue, parse_placed_cue, reads_as_plain_message, written_cue};
use vocabulary::cue::{CueDefinition, CueMessage};
use vocabulary::midi_values::{ControllerNumber, ControllerValue, ProgramNumber};
use vocabulary::ticks::TICKS_PER_WHOLE_NOTE;
use vocabulary::time_signature::TimeSignature;

use super::{Command, EntryKey, MessageKind, Session};
use crate::cue_edit::{
    CueBarElement, add_cue_definition, bar_with_cue, bar_without_cue, change_cue_definition,
    cue_bar_elements, cue_uses, delete_cue_definition, uses_words,
};
use crate::section_lines::{CueLine, cue_bar_in_repeat, set_cue_bar};
use crate::text_field::TextField;
use crate::timeline::{BarView, EntryView};

/// Ticks in a sixteenth note, the step of the dialog's At: 20160 ticks/w ÷
/// 16 sixteenths/w.
const SIXTEENTH_TICKS: u64 = TICKS_PER_WHOLE_NOTE / 16;

/// The most dots a length may have, as in the song notation.
const MOST_DOTS: u8 = 3;

/// The lengths the dialog offers, longest first.
pub const LENGTH_BASES: [BaseValue; 6] = [
    BaseValue::Whole,
    BaseValue::Half,
    BaseValue::Quarter,
    BaseValue::Eighth,
    BaseValue::Sixteenth,
    BaseValue::ThirtySecond,
];

/// The five messages a cue sends, as a definition's check boxes and the
/// menu's plain messages name them.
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

    fn of_word(word: &str) -> Option<CueMessageKind> {
        CueMessageKind::ALL
            .into_iter()
            .find(|kind: &CueMessageKind| kind.word() == word)
    }
}

/// A row of the dialog's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueMenuItem {
    /// One of the song's cue definitions, by its place.
    Defined(usize),
    NewCue,
    Plain(CueMessageKind),
}

/// A field or button on the dialog's right side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueField {
    At,
    Length,
    /// The program number or the controller number.
    Number,
    Value,
    /// Every pass, or the first repeat only.
    Passes,
    Accept,
    Remove,
    Cancel,
}

impl CueField {
    pub const BUTTONS: [CueField; 3] = [CueField::Accept, CueField::Remove, CueField::Cancel];

    #[must_use]
    pub fn is_button(self) -> bool {
        CueField::BUTTONS.contains(&self)
    }
}

/// A row of a definition opened in the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionRow {
    Name,
    /// One of the five message check boxes.
    Message(CueMessageKind),
    Number,
    Value,
}

/// The rows of an opened definition, top to bottom.
pub const DEFINITION_ROWS: [DefinitionRow; 8] = [
    DefinitionRow::Name,
    DefinitionRow::Message(CueMessageKind::Start),
    DefinitionRow::Message(CueMessageKind::Stop),
    DefinitionRow::Message(CueMessageKind::Continue),
    DefinitionRow::Message(CueMessageKind::Program),
    DefinitionRow::Message(CueMessageKind::Cc),
    DefinitionRow::Number,
    DefinitionRow::Value,
];

/// Where the dialog's keys go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueFocus {
    Menu,
    Field(CueField),
    /// The definition opened in the menu, at its row.
    Definition,
}

/// What a click in the dialog lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueTarget {
    /// A row of the menu, by its place.
    Menu(usize),
    Field(CueField),
    /// A beat of the bar, counted from 0.
    Beat(usize),
    /// Sixteenths after the beat.
    Sixteenth(u64),
    Base(BaseValue),
    Dots(u8),
    /// True for the first repeat only.
    Passes(bool),
    Definition(DefinitionRow),
}

/// A definition opened in the menu, new or changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefinitionEdit {
    /// The name it had, or `None` for a new cue.
    pub original: Option<String>,
    pub name: TextField,
    pub kind: CueMessageKind,
    /// The program number or the controller number.
    pub number: TextField,
    /// The controller's value; empty for none.
    pub value: TextField,
    pub row: DefinitionRow,
}

impl DefinitionEdit {
    fn new_cue() -> DefinitionEdit {
        DefinitionEdit {
            original: None,
            name: TextField::new(""),
            kind: CueMessageKind::Start,
            number: TextField::new(""),
            value: TextField::new(""),
            row: DefinitionRow::Name,
        }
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
        DefinitionEdit {
            original: Some(definition.name().to_string()),
            name: TextField::new(definition.name()),
            kind: CueMessageKind::of(definition.message()),
            number: TextField::new(&number),
            value: TextField::new(&value),
            row: DefinitionRow::Name,
        }
    }

    /// The field typing goes into: none on a check box, or on a number the
    /// marked message does not take.
    fn field_mut(&mut self) -> Option<&mut TextField> {
        match self.row {
            DefinitionRow::Name => Some(&mut self.name),
            DefinitionRow::Number if self.kind.takes_number() => Some(&mut self.number),
            DefinitionRow::Value if self.kind.takes_value() => Some(&mut self.value),
            DefinitionRow::Message(_) | DefinitionRow::Number | DefinitionRow::Value => None,
        }
    }

    fn step_rows(&mut self, down: bool) {
        let place: usize = DEFINITION_ROWS
            .iter()
            .position(|row: &DefinitionRow| *row == self.row)
            .unwrap_or(0);
        let next: usize = if down {
            (place + 1).min(DEFINITION_ROWS.len() - 1)
        } else {
            place.saturating_sub(1)
        };
        self.row = DEFINITION_ROWS[next];
    }

    /// The message the fields make, or why they make none.
    fn message(&self) -> Result<CueMessage, String> {
        let optional = |field: &TextField, what: &str| -> Result<Option<u8>, String> {
            let text: &str = field.text().trim();
            if text.is_empty() {
                return Ok(None);
            }
            text.parse::<u8>()
                .map(Some)
                .map_err(|_| format!("The {what} is a whole number, 0 to 127."))
        };
        match self.kind {
            CueMessageKind::Start => Ok(CueMessage::Start),
            CueMessageKind::Stop => Ok(CueMessage::Stop),
            CueMessageKind::Continue => Ok(CueMessage::Continue),
            CueMessageKind::Program => Ok(CueMessage::ProgramChange {
                program: optional(&self.number, "program number")?
                    .map(|number| ProgramNumber::new(number).map_err(|e| format!("{e}.")))
                    .transpose()?,
            }),
            CueMessageKind::Cc => {
                let number: u8 = optional(&self.number, "controller number")?.ok_or_else(|| {
                    String::from("A cc cue needs its controller number, 0 to 127.")
                })?;
                Ok(CueMessage::ControlChange {
                    controller: ControllerNumber::new(number).map_err(|e| format!("{e}."))?,
                    value: optional(&self.value, "value")?
                        .map(|value| ControllerValue::new(value).map_err(|e| format!("{e}.")))
                        .transpose()?,
                })
            }
        }
    }
}

/// The cue dialog's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueDialog {
    pub track_name: String,
    pub section_name: String,
    /// The bar, as played, counted from 0.
    pub bar_index: usize,
    pub meter: TimeSignature,
    /// The bar is inside repeat signs, so a cue may be sent on the first
    /// repeat only.
    pub inside_repeat: bool,
    /// The bar's elements as written now.
    pub elements: Vec<CueBarElement>,
    /// The song's cue definitions, in the order written.
    pub definitions: Vec<CueDefinition>,
    /// The menu row chosen.
    pub menu: usize,
    /// Where the cue starts, in sixteenths from the bar's start.
    pub start_sixteenths: u64,
    pub length: NoteValue,
    /// The program number, or the controller number of a plain `cc`.
    pub number: TextField,
    /// The controller's value; empty for the definition's own.
    pub value: TextField,
    pub first_repeat_only: bool,
    pub focus: CueFocus,
    /// The definition opened in the menu, while it is.
    pub editing: Option<DefinitionEdit>,
    /// The definition Delete asked about: the next Delete deletes it.
    pub delete_asked: Option<String>,
    /// What the dialog asks or reports, under its fields.
    pub note: Option<String>,
    /// Why the song did not take the last edit.
    pub problem: Option<String>,
}

impl CueDialog {
    /// The title: `Cue on "SQ-1 cues", bar 2`.
    #[must_use]
    pub fn title(&self) -> String {
        format!("Cue on \"{}\", bar {}", self.track_name, self.bar_index + 1)
    }

    /// The menu's rows: the definitions, "+ New cue", the plain messages.
    #[must_use]
    pub fn menu_items(&self) -> Vec<CueMenuItem> {
        let mut items: Vec<CueMenuItem> = (0..self.definitions.len())
            .map(CueMenuItem::Defined)
            .collect();
        items.push(CueMenuItem::NewCue);
        items.extend(CueMessageKind::ALL.into_iter().map(CueMenuItem::Plain));
        items
    }

    /// The menu row chosen.
    #[must_use]
    pub fn chosen(&self) -> CueMenuItem {
        self.menu_items()
            .get(self.menu)
            .copied()
            .unwrap_or(CueMenuItem::NewCue)
    }

    /// The definition chosen in the menu, if a definition is.
    #[must_use]
    pub fn chosen_definition(&self) -> Option<&CueDefinition> {
        match self.chosen() {
            CueMenuItem::Defined(place) => self.definitions.get(place),
            CueMenuItem::NewCue | CueMenuItem::Plain(_) => None,
        }
    }

    /// What the Number field holds for the chosen cue: `Program` or
    /// `Controller`, or `None` when the cue takes no number at its use.
    #[must_use]
    pub fn number_label(&self) -> Option<&'static str> {
        match self.chosen() {
            CueMenuItem::Plain(CueMessageKind::Program) => Some("Program"),
            CueMenuItem::Plain(CueMessageKind::Cc) => Some("Controller"),
            CueMenuItem::Defined(_) => match self.chosen_definition()?.message() {
                CueMessage::ProgramChange { program: None } => Some("Program"),
                _ => None,
            },
            CueMenuItem::Plain(_) | CueMenuItem::NewCue => None,
        }
    }

    /// Whether the chosen cue takes a controller value at its use.
    #[must_use]
    pub fn takes_value(&self) -> bool {
        match self.chosen() {
            CueMenuItem::Plain(kind) => kind.takes_value(),
            CueMenuItem::Defined(_) => self.chosen_definition().is_some_and(|definition| {
                matches!(definition.message(), CueMessage::ControlChange { .. })
            }),
            CueMenuItem::NewCue => false,
        }
    }

    /// The right side's fields and buttons for the chosen cue, top to
    /// bottom.
    #[must_use]
    pub fn fields(&self) -> Vec<CueField> {
        let mut fields: Vec<CueField> = vec![CueField::At, CueField::Length];
        if self.number_label().is_some() {
            fields.push(CueField::Number);
        }
        if self.takes_value() {
            fields.push(CueField::Value);
        }
        if self.inside_repeat {
            fields.push(CueField::Passes);
        }
        fields.extend(CueField::BUTTONS);
        fields
    }

    /// Sixteenths in one beat of the bar's meter.
    #[must_use]
    pub fn beat_sixteenths(&self) -> u64 {
        (self.meter.beat_length().ticks() / SIXTEENTH_TICKS).max(1)
    }

    /// Beats in the bar.
    #[must_use]
    pub fn beat_count(&self) -> usize {
        usize::try_from(self.bar_sixteenths() / self.beat_sixteenths()).unwrap_or(1)
    }

    fn bar_sixteenths(&self) -> u64 {
        self.meter.bar_length().ticks() / SIXTEENTH_TICKS
    }

    /// The beat the cue starts on, from 0, and the sixteenths after it.
    #[must_use]
    pub fn beat_and_sixteenth(&self) -> (usize, u64) {
        let beat: u64 = self.start_sixteenths / self.beat_sixteenths();
        (
            usize::try_from(beat).unwrap_or(0),
            self.start_sixteenths % self.beat_sixteenths(),
        )
    }

    fn start_ticks(&self) -> u64 {
        // sixteenths × ticks/sixteenth = ticks
        self.start_sixteenths * SIXTEENTH_TICKS
    }

    /// The chosen cue as written before its colon: `"LPF" 64`,
    /// `"cc 74 value 64"`.
    ///
    /// # Errors
    ///
    /// When a number the cue needs is missing or not a number, or "+ New
    /// cue" is chosen.
    pub fn written(&self) -> Result<String, String> {
        let number = |what: &str| -> Result<u8, String> {
            let text: &str = self.number.text().trim();
            if text.is_empty() {
                return Err(format!("Write the {what}, 0 to 127."));
            }
            text.parse::<u8>()
                .map_err(|_| format!("The {what} is a whole number, 0 to 127."))
        };
        let value = || -> Result<Option<u8>, String> {
            let text: &str = self.value.text().trim();
            if text.is_empty() {
                return Ok(None);
            }
            text.parse::<u8>()
                .map(Some)
                .map_err(|_| String::from("The value is a whole number, 0 to 127."))
        };
        let first_repeat_only: bool = self.inside_repeat && self.first_repeat_only;
        let cue: WrittenCue = match self.chosen() {
            CueMenuItem::NewCue => {
                return Err(String::from(
                    "Choose a cue on the left, or make the new one first (Enter on + New cue).",
                ));
            }
            CueMenuItem::Defined(_) => {
                let definition: &CueDefinition = self
                    .chosen_definition()
                    .ok_or_else(|| String::from("That cue is no longer defined."))?;
                let values: Vec<u8> = match definition.message() {
                    CueMessage::Start
                    | CueMessage::Stop
                    | CueMessage::Continue
                    | CueMessage::ProgramChange { program: Some(_) } => Vec::new(),
                    CueMessage::ProgramChange { program: None } => {
                        vec![number("program number")?]
                    }
                    CueMessage::ControlChange { .. } => value()?.into_iter().collect(),
                };
                WrittenCue {
                    name: definition.name().to_string(),
                    first_repeat_only,
                    values,
                }
            }
            CueMenuItem::Plain(kind) => {
                let name: String = match kind {
                    CueMessageKind::Start | CueMessageKind::Stop | CueMessageKind::Continue => {
                        kind.word().to_string()
                    }
                    CueMessageKind::Program => format!("program {}", number("program number")?),
                    CueMessageKind::Cc => {
                        let controller: u8 = number("controller number")?;
                        let value: u8 = value()?
                            .ok_or_else(|| String::from("A plain cc needs its value, 0 to 127."))?;
                        format!("cc {controller} value {value}")
                    }
                };
                WrittenCue {
                    name,
                    first_repeat_only,
                    values: Vec::new(),
                }
            }
        };
        Ok(cue.text())
    }

    /// The element Accept writes in the bar: `"LPF" 64:q`.
    ///
    /// # Errors
    ///
    /// As `written`.
    pub fn element_text(&self) -> Result<String, String> {
        Ok(format!(
            "{}:{}",
            self.written()?,
            crate::line_text::value_text(self.length)
        ))
    }

    /// The chosen definition in words, for the right side's heading:
    /// `cc 74, no value in the definition`.
    #[must_use]
    pub fn chosen_words(&self) -> String {
        match self.chosen() {
            CueMenuItem::NewCue => String::from("Enter makes a new cue definition"),
            CueMenuItem::Plain(kind) => format!("plain message: {}", kind.word()),
            CueMenuItem::Defined(_) => {
                self.chosen_definition()
                    .map_or_else(String::new, |d| match d.message() {
                        CueMessage::ProgramChange { program: None } => {
                            String::from("program, no number in the definition")
                        }
                        CueMessage::ControlChange {
                            controller,
                            value: None,
                        } => format!("cc {}, no value in the definition", controller.value()),
                        CueMessage::ControlChange {
                            controller,
                            value: Some(value),
                        } => format!(
                            "cc {}, value {} in the definition",
                            controller.value(),
                            value.value()
                        ),
                        message => message.to_string(),
                    })
            }
        }
    }

    /// A cue written `written` for `length_ticks` loaded into the menu and
    /// fields, so Accept writes it again and Remove takes it out.
    fn load(&mut self, written: &str, length_ticks: u64) {
        let Ok(parts) = written_cue(written) else {
            return;
        };
        if let Some(value) = NoteValue::from_ticks(length_ticks) {
            self.length = value;
        }
        self.first_repeat_only = parts.first_repeat_only;
        let to_text = |number: Option<&u8>| number.map_or_else(String::new, ToString::to_string);
        if let Some(place) = self
            .definitions
            .iter()
            .position(|definition: &CueDefinition| definition.name() == parts.name)
        {
            self.menu = place;
            let (number, value): (String, String) = match self.definitions[place].message() {
                CueMessage::ProgramChange { program: None } => {
                    (to_text(parts.values.first()), String::new())
                }
                CueMessage::ControlChange { .. } => (String::new(), to_text(parts.values.first())),
                _ => (String::new(), String::new()),
            };
            self.number = TextField::new(&number);
            self.value = TextField::new(&value);
            return;
        }
        // A plain message: its words in the quotes and its values after
        // them read as one message (`"cc" 74 64` is `cc 74 value 64`).
        let mut words: Vec<String> = parts
            .name
            .split_whitespace()
            .filter(|word: &&str| *word != "value")
            .map(str::to_string)
            .collect();
        words.extend(parts.values.iter().map(ToString::to_string));
        let Some(kind) = words.first().and_then(|word| CueMessageKind::of_word(word)) else {
            return;
        };
        self.menu = self.definitions.len()
            + 1
            + CueMessageKind::ALL
                .iter()
                .position(|candidate| *candidate == kind)
                .unwrap_or(0);
        self.number = TextField::new(words.get(1).map_or("", String::as_str));
        self.value = TextField::new(words.get(2).map_or("", String::as_str));
    }

    /// The cue that starts where At is, loaded, when one does.
    fn load_cue_at_start(&mut self) {
        let start_ticks: u64 = self.start_ticks();
        if let Some(element) = self
            .elements
            .iter()
            .find(|element| element.start_ticks == start_ticks && element.cue.is_some())
            .cloned()
            && let Some(written) = &element.cue
        {
            self.load(written, element.length_ticks);
        }
    }

    /// The first cue of the bar that starts on a sixteenth, loaded with At
    /// at its start and the cursor on the fields, to change it; At at the
    /// bar's start and the cursor on the menu, to choose one, when there
    /// is none.
    fn load_first_cue(&mut self) {
        let first: Option<CueBarElement> = self
            .elements
            .iter()
            .find(|element| element.cue.is_some() && element.start_ticks % SIXTEENTH_TICKS == 0)
            .cloned();
        if let Some(element) = first {
            self.start_sixteenths = element.start_ticks / SIXTEENTH_TICKS;
            self.load_cue_at_start();
            self.focus = CueFocus::Field(CueField::At);
        }
    }

    /// ↑ ↓ in the menu; the fields are cleared for the new choice.
    fn step_menu(&mut self, down: bool) {
        let last: usize = self.menu_items().len().saturating_sub(1);
        self.menu = if down {
            (self.menu + 1).min(last)
        } else {
            self.menu.saturating_sub(1)
        };
        self.number = TextField::new("");
        self.value = TextField::new("");
    }

    /// ↑ ↓ through the fields and buttons; ↑ from At goes back to the
    /// menu.
    fn step_fields(&mut self, current: CueField, down: bool) {
        let fields: Vec<CueField> = self.fields();
        let place: usize = fields
            .iter()
            .position(|field: &CueField| *field == current)
            .unwrap_or(0);
        self.focus = if down {
            CueFocus::Field(fields[(place + 1).min(fields.len() - 1)])
        } else if place == 0 {
            CueFocus::Menu
        } else {
            CueFocus::Field(fields[place - 1])
        };
    }

    /// ← → on a field: At by a sixteenth, the next length, every pass or
    /// the first repeat only, the cursor of a number, the next button.
    fn step_choice(&mut self, field: CueField, right: bool) {
        match field {
            CueField::At => {
                let last: u64 = self.bar_sixteenths().saturating_sub(1);
                self.start_sixteenths = if right {
                    (self.start_sixteenths + 1).min(last)
                } else {
                    self.start_sixteenths.saturating_sub(1)
                };
                self.load_cue_at_start();
            }
            CueField::Length => {
                let place: usize = LENGTH_BASES
                    .iter()
                    .position(|base| *base == self.length.base())
                    .unwrap_or(2);
                let next: usize = if right {
                    (place + 1).min(LENGTH_BASES.len() - 1)
                } else {
                    place.saturating_sub(1)
                };
                self.length = NoteValue::new(LENGTH_BASES[next], self.length.dots());
            }
            CueField::Passes => self.first_repeat_only = !self.first_repeat_only,
            CueField::Number | CueField::Value => {
                if let Some(text_field) = self.text_field_mut(field) {
                    if right {
                        text_field.right();
                    } else {
                        text_field.left();
                    }
                }
            }
            CueField::Accept | CueField::Remove | CueField::Cancel => {
                let place: usize = CueField::BUTTONS
                    .iter()
                    .position(|button| *button == field)
                    .unwrap_or(0);
                let next: usize = if right {
                    (place + 1).min(CueField::BUTTONS.len() - 1)
                } else {
                    place.saturating_sub(1)
                };
                self.focus = CueFocus::Field(CueField::BUTTONS[next]);
            }
        }
    }

    fn text_field_mut(&mut self, field: CueField) -> Option<&mut TextField> {
        match field {
            CueField::Number => Some(&mut self.number),
            CueField::Value => Some(&mut self.value),
            _ => None,
        }
    }

    /// A click on a choice of a row.
    fn click_choice(&mut self, target: CueTarget) {
        let (beat, sixteenth): (usize, u64) = self.beat_and_sixteenth();
        match target {
            CueTarget::Beat(clicked) => {
                self.start_sixteenths =
                    u64::try_from(clicked).unwrap_or(0) * self.beat_sixteenths() + sixteenth;
                self.focus = CueFocus::Field(CueField::At);
                self.load_cue_at_start();
            }
            CueTarget::Sixteenth(clicked) => {
                self.start_sixteenths =
                    u64::try_from(beat).unwrap_or(0) * self.beat_sixteenths() + clicked;
                self.focus = CueFocus::Field(CueField::At);
                self.load_cue_at_start();
            }
            CueTarget::Base(base) => {
                self.length = NoteValue::new(base, self.length.dots());
                self.focus = CueFocus::Field(CueField::Length);
            }
            CueTarget::Dots(dots) => {
                self.length = NoteValue::new(self.length.base(), dots.min(MOST_DOTS));
                self.focus = CueFocus::Field(CueField::Length);
            }
            CueTarget::Passes(first_only) => {
                self.first_repeat_only = first_only;
                self.focus = CueFocus::Field(CueField::Passes);
            }
            CueTarget::Menu(_) | CueTarget::Field(_) | CueTarget::Definition(_) => {}
        }
    }
}

/// What a key or click asks the dialog for.
enum CueOutcome {
    Stay,
    Close,
    /// Place the chosen cue in the bar.
    Accept,
    /// Make the cue that starts at At a rest.
    Remove,
    /// Write the opened definition.
    WriteDefinition,
    /// Delete the definition asked about, and its uses.
    DeleteDefinition(String),
}

impl Session {
    /// The cue dialog, while it is open.
    #[must_use]
    pub fn cue_dialog(&self) -> Option<&CueDialog> {
        self.cue_dialog.as_ref()
    }

    /// Enter on a cue line's bar: the dialog for the selected bar, holding
    /// the bar's first cue when it has one.
    pub(super) fn open_cue_dialog(&mut self) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        match self.new_cue_dialog() {
            Ok(dialog) => {
                self.say(MessageKind::Done, dialog.title());
                self.cue_dialog = Some(dialog);
            }
            Err(why) => self.say(MessageKind::Problem, format!("Cue: {why}.")),
        }
    }

    fn new_cue_dialog(&self) -> Result<CueDialog, String> {
        let line: CueLine = self
            .selected_cue_line()
            .ok_or_else(|| String::from("no cue line is selected"))?;
        let section_name: String = self
            .shown_section_name()
            .ok_or_else(|| String::from("no section is selected"))?;
        let bar_index: usize = self.selection.first_bar;
        let meter: TimeSignature = self
            .timeline
            .entries
            .get(self.selection.entry)
            .and_then(|entry: &EntryView| entry.bars.get(bar_index))
            .map(|bar: &BarView| bar.meter)
            .ok_or_else(|| String::from("no bar is selected"))?;
        let bar_text: String = self
            .section_cue_bars(&line)?
            .get(bar_index)
            .cloned()
            .ok_or_else(|| format!("bar {} is not in the section", bar_index + 1))?;
        let inside_repeat: bool = cue_bar_in_repeat(
            self.document.text(),
            self.document.source(),
            (&section_name, &line, bar_index),
        )?;
        let mut dialog: CueDialog = CueDialog {
            track_name: line.track_name.clone(),
            section_name,
            bar_index,
            meter,
            inside_repeat,
            elements: cue_bar_elements(&bar_text, meter)?,
            definitions: self.document.song().cue_definitions().to_vec(),
            menu: 0,
            start_sixteenths: 0,
            // A quarter note until a cue in the bar says otherwise: the
            // dialog's first choice, changed before anything is written.
            length: NoteValue::new(BaseValue::Quarter, 0),
            number: TextField::new(""),
            value: TextField::new(""),
            first_repeat_only: false,
            focus: CueFocus::Menu,
            editing: None,
            delete_asked: None,
            note: None,
            problem: None,
        };
        dialog.load_first_cue();
        Ok(dialog)
    }

    /// Typed text: digits into a number, a name into a definition's name,
    /// `.` adds a dot to the length (after three, none), and E on a
    /// definition in the menu opens it. True when the dialog is open.
    pub(super) fn type_into_cue_dialog(&mut self, typed: &str) -> bool {
        let Some(dialog) = self.cue_dialog.as_mut() else {
            return false;
        };
        let digits: String = typed.chars().filter(char::is_ascii_digit).collect();
        match dialog.focus {
            CueFocus::Menu => {
                if typed.eq_ignore_ascii_case("e")
                    && let Some(definition) = dialog.chosen_definition()
                {
                    dialog.editing = Some(DefinitionEdit::of(definition));
                    dialog.focus = CueFocus::Definition;
                    dialog.delete_asked = None;
                    dialog.note = None;
                }
            }
            CueFocus::Field(CueField::Length) if typed == "." => {
                let dots: u8 = (dialog.length.dots() + 1) % (MOST_DOTS + 1);
                dialog.length = NoteValue::new(dialog.length.base(), dots);
            }
            CueFocus::Field(field) => {
                if let Some(text_field) = dialog.text_field_mut(field) {
                    text_field.insert(&digits);
                }
            }
            CueFocus::Definition => {
                if let Some(edit) = dialog.editing.as_mut() {
                    let row: DefinitionRow = edit.row;
                    if let Some(text_field) = edit.field_mut() {
                        if row == DefinitionRow::Name {
                            // A name sits between double quotes.
                            text_field.insert(&typed.replace('"', ""));
                        } else {
                            text_field.insert(&digits);
                        }
                    }
                }
            }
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
            _ => match dialog.focus {
                CueFocus::Menu => menu_key(&mut dialog, command),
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
            CueOutcome::Accept => self.place_cue(&dialog).map(|()| true),
            CueOutcome::Remove => self.remove_cue(&dialog).map(|()| true),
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
                    format!("{}: not done. {why}", dialog.title()),
                );
                dialog.problem = Some(why);
                self.cue_dialog = Some(dialog);
            }
        }
    }

    /// Accept: the chosen cue written in the bar at At, for its length.
    fn place_cue(&mut self, dialog: &CueDialog) -> Result<(), String> {
        let written: String = dialog.written()?;
        // The song's own reading of the cue, so a missing or extra value is
        // refused here, with the reader's reason, before the bar changes.
        parse_placed_cue(&written, &dialog.definitions).map_err(|why| format!("{why}."))?;
        let bar: String = bar_with_cue(
            &dialog.elements,
            dialog.meter,
            (dialog.start_ticks(), dialog.length.ticks()),
            &written,
        )
        .map_err(|why| format!("{why}."))?;
        let what: String = format!(
            "\"{}\" bar {}: {}",
            dialog.track_name,
            dialog.bar_index + 1,
            dialog.element_text()?
        );
        self.write_cue_bar(dialog, &bar, &what)
    }

    /// Remove: the cue that starts at At made a rest.
    fn remove_cue(&mut self, dialog: &CueDialog) -> Result<(), String> {
        let bar: String = bar_without_cue(&dialog.elements, dialog.meter, dialog.start_ticks())
            .map_err(|why| format!("{why}."))?;
        let what: String = format!(
            "\"{}\" bar {}: cue removed",
            dialog.track_name,
            dialog.bar_index + 1
        );
        self.write_cue_bar(dialog, &bar, &what)
    }

    fn write_cue_bar(&mut self, dialog: &CueDialog, bar: &str, what: &str) -> Result<(), String> {
        let line: CueLine = CueLine {
            track_name: dialog.track_name.clone(),
        };
        let text: String = set_cue_bar(
            self.document.text(),
            self.document.source(),
            (&dialog.section_name, &line, dialog.bar_index),
            bar,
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
        if reads_as_plain_message(&name) {
            return Err(format!(
                "\"{name}\" is a message, not a name. Give the cue a name of its own."
            ));
        }
        if edit.original.as_deref() != Some(name.as_str())
            && dialog.definitions.iter().any(|d| d.name() == name)
        {
            return Err(format!("The song already defines a cue \"{name}\"."));
        }
        let message: CueMessage = edit.message()?;
        let text: String = match &edit.original {
            None => {
                add_cue_definition(self.document.text(), self.document.source(), &name, message)
            }
            Some(old_name) => change_cue_definition(
                self.document.text(),
                (self.document.source(), self.document.song()),
                old_name,
                (&name, message),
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
        self.refresh_cue_dialog(dialog)?;
        dialog.editing = None;
        dialog.focus = CueFocus::Menu;
        if let Some(place) = dialog.definitions.iter().position(|d| d.name() == name) {
            dialog.menu = place;
        }
        Ok(())
    }

    /// The second Delete on a definition: it is deleted, and each of its
    /// uses made a rest.
    fn delete_definition(&mut self, dialog: &mut CueDialog, name: &str) -> Result<(), String> {
        let uses: usize = cue_uses(self.document.song(), name).len();
        let text: String = delete_cue_definition(
            self.document.text(),
            (self.document.source(), self.document.song()),
            name,
        )
        .map_err(|why| format!("{why}."))?;
        let what: String = if uses == 0 {
            format!("Cue \"{name}\" deleted")
        } else {
            format!("Cue \"{name}\" deleted, and its uses made rests")
        };
        self.replace_for_cue(text, &what)?;
        self.say(MessageKind::Done, format!("{what}."));
        self.refresh_cue_dialog(dialog)?;
        dialog.menu = dialog.menu.min(dialog.menu_items().len().saturating_sub(1));
        Ok(())
    }

    /// The dialog's definitions and bar read again after the song changed.
    fn refresh_cue_dialog(&self, dialog: &mut CueDialog) -> Result<(), String> {
        dialog.definitions = self.document.song().cue_definitions().to_vec();
        let line: CueLine = CueLine {
            track_name: dialog.track_name.clone(),
        };
        let bar_text: String = self
            .section_cue_bars(&line)?
            .get(dialog.bar_index)
            .cloned()
            .ok_or_else(|| format!("bar {} is not in the section", dialog.bar_index + 1))?;
        dialog.elements = cue_bar_elements(&bar_text, dialog.meter)?;
        Ok(())
    }

    /// The question the first Delete on a definition asks.
    fn delete_question(&self, name: &str) -> String {
        let uses: Vec<(String, usize)> = cue_uses(self.document.song(), name);
        if uses.is_empty() {
            format!("Delete \"{name}\"? Delete again deletes it; Esc keeps it.")
        } else {
            let times: &str = if uses.len() == 1 { "once" } else { "" };
            let count: String = if times.is_empty() {
                format!("{} times", uses.len())
            } else {
                times.to_string()
            };
            format!(
                "\"{name}\" is placed {count}: {}. Delete again removes the cue and every use \
                 (each becomes a rest); Esc keeps it.",
                uses_words(&uses)
            )
        }
    }
}

/// The keys while the menu has the cursor.
fn menu_key(dialog: &mut CueDialog, command: Command) -> CueOutcome {
    let asked: Option<String> = dialog.delete_asked.take();
    match command {
        Command::Cancel if asked.is_some() => {
            dialog.note = Some(String::from("Kept."));
            CueOutcome::Stay
        }
        Command::Cancel => CueOutcome::Close,
        Command::Up | Command::Down => {
            dialog.note = None;
            dialog.step_menu(command == Command::Down);
            CueOutcome::Stay
        }
        Command::OpenLineMenu => open_new_definition(dialog),
        Command::Right | Command::Commit => {
            dialog.note = None;
            if dialog.chosen() == CueMenuItem::NewCue {
                open_new_definition(dialog)
            } else {
                dialog.focus = CueFocus::Field(CueField::At);
                CueOutcome::Stay
            }
        }
        Command::EntryKey(EntryKey::Delete) => match dialog.chosen_definition() {
            Some(definition) => {
                let name: String = definition.name().to_string();
                if asked.as_deref() == Some(name.as_str()) {
                    dialog.note = None;
                    CueOutcome::DeleteDefinition(name)
                } else {
                    // The question is filled in by the caller's song.
                    dialog.delete_asked = Some(name);
                    CueOutcome::Stay
                }
            }
            None => CueOutcome::Stay,
        },
        _ => CueOutcome::Stay,
    }
}

fn open_new_definition(dialog: &mut CueDialog) -> CueOutcome {
    dialog.editing = Some(DefinitionEdit::new_cue());
    dialog.focus = CueFocus::Definition;
    dialog.note = None;
    CueOutcome::Stay
}

/// The keys while a field or button has the cursor.
fn field_key(dialog: &mut CueDialog, field: CueField, command: Command) -> CueOutcome {
    match command {
        Command::Cancel => CueOutcome::Close,
        Command::Up | Command::Down => {
            dialog.step_fields(field, command == Command::Down);
            CueOutcome::Stay
        }
        Command::Left | Command::Right => {
            dialog.step_choice(field, command == Command::Right);
            CueOutcome::Stay
        }
        Command::EntryKey(key) => {
            if let Some(text_field) = dialog.text_field_mut(field) {
                edit_text(text_field, key);
            }
            CueOutcome::Stay
        }
        // Enter on a button does it; on a field it accepts.
        Command::Commit => match field {
            CueField::Remove => CueOutcome::Remove,
            CueField::Cancel => CueOutcome::Close,
            _ => CueOutcome::Accept,
        },
        _ => CueOutcome::Stay,
    }
}

/// The keys while a definition is opened in the menu.
fn definition_key(dialog: &mut CueDialog, command: Command) -> CueOutcome {
    let Some(edit) = dialog.editing.as_mut() else {
        dialog.focus = CueFocus::Menu;
        return CueOutcome::Stay;
    };
    match command {
        Command::Cancel => {
            dialog.editing = None;
            dialog.focus = CueFocus::Menu;
            dialog.note = Some(String::from("Definition not changed."));
            CueOutcome::Stay
        }
        Command::Up | Command::Down => {
            edit.step_rows(command == Command::Down);
            CueOutcome::Stay
        }
        Command::Left | Command::Right => {
            if let Some(text_field) = edit.field_mut() {
                if command == Command::Right {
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
            DefinitionRow::Message(kind) => {
                edit.kind = kind;
                CueOutcome::Stay
            }
            DefinitionRow::Value => CueOutcome::WriteDefinition,
            DefinitionRow::Name | DefinitionRow::Number => {
                edit.step_rows(true);
                CueOutcome::Stay
            }
        },
        _ => CueOutcome::Stay,
    }
}

/// A click anywhere in the dialog.
fn cue_click(dialog: &mut CueDialog, target: CueTarget) -> CueOutcome {
    dialog.delete_asked = None;
    match target {
        CueTarget::Menu(place) => {
            if dialog.editing.is_none() {
                if place != dialog.menu {
                    dialog.menu = place;
                    dialog.number = TextField::new("");
                    dialog.value = TextField::new("");
                }
                dialog.focus = CueFocus::Menu;
                dialog.note = None;
                if dialog.chosen() == CueMenuItem::NewCue {
                    return open_new_definition(dialog);
                }
            }
            CueOutcome::Stay
        }
        CueTarget::Field(field) => {
            dialog.focus = CueFocus::Field(field);
            match field {
                CueField::Accept => CueOutcome::Accept,
                CueField::Remove => CueOutcome::Remove,
                CueField::Cancel => CueOutcome::Close,
                _ => CueOutcome::Stay,
            }
        }
        CueTarget::Definition(row) => {
            if let Some(edit) = dialog.editing.as_mut() {
                edit.row = row;
                if let DefinitionRow::Message(kind) = row {
                    edit.kind = kind;
                }
                dialog.focus = CueFocus::Definition;
            }
            CueOutcome::Stay
        }
        choice => {
            dialog.click_choice(choice);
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
