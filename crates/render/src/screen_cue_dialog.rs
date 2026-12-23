//! F3's cue dialog (Enter on a cue line's bar) over the staff
//! (`docs/Architecture/Cue_Spec.md`, section 11). On the left, the menu: the
//! song's cue definitions, "+ New cue" and the plain messages; a definition
//! opened for editing takes its row's place, with its name, five message
//! check boxes, number and value. On the right, the fields of the chosen
//! cue, the element Accept writes, what the dialog asks or why the song
//! refused, and the Accept, Remove and Cancel buttons. Every row, choice,
//! check box and button takes clicks as well as keys.

use composer::session::{
    CueDialog, CueField, CueFocus, CueMenuItem, CueMessageKind, CueTarget, DefinitionEdit,
    DefinitionRow, Session,
};
use composer::session::{DEFINITION_ROWS, LENGTH_BASES};
use composer::text_field::TextField;
use note_spelling::note_value::BaseValue;

use crate::canvas::{Align, Canvas, HitTarget, rect};
use crate::error::RenderError;
use crate::screen::count_as_f32;
use crate::screen_form::{draw_f3_panel_of_width, draw_field, draw_hint_and_buttons};
use crate::screen_theme as colors;
use crate::strip_layout::ScreenRect;

/// The panel, in units: wide enough for the menu and the fields side by
/// side, tall enough for an opened definition's eight rows.
const PANEL_WIDTH_UNITS: f32 = 96.0;
const PANEL_HEIGHT_UNITS: f32 = 38.0;
/// The menu's width, and where the fields start, from the inner left edge.
const MENU_WIDTH_UNITS: f32 = 28.0;
const FIELDS_LEFT_UNITS: f32 = 30.0;
/// Where a field's value starts, after its label.
const VALUE_LEFT_UNITS: f32 = 10.0;
const MENU_ROW_UNITS: f32 = 2.1;
const FIELD_ROW_UNITS: f32 = 2.8;
const ROW_HEIGHT_UNITS: f32 = 2.3;
const TEXT_EMS: f32 = 1.05;

/// Draws the cue dialog, when it is open.
///
/// # Errors
///
/// When the atlas lacks a glyph.
pub fn draw_cue_dialog(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    session: &Session,
) -> Result<(), RenderError> {
    let Some(dialog) = session.cue_dialog() else {
        return Ok(());
    };
    let (panel, left, inner_width): (ScreenRect, f32, f32) = draw_f3_panel_of_width(
        canvas,
        area,
        unit,
        &dialog.title(),
        (PANEL_WIDTH_UNITS, PANEL_HEIGHT_UNITS),
    )?;
    let body_top: f32 = panel.top_y_pixels + 3.6 * unit;
    let buttons_top: f32 = panel.bottom_y_pixels - 3.2 * unit;
    let divider_x: f32 = left + (MENU_WIDTH_UNITS + 0.8) * unit;
    canvas.line(
        (divider_x, body_top - 0.5 * unit),
        (divider_x, buttons_top - 2.0 * unit),
        1.0,
        colors::border(),
    );
    draw_menu(
        canvas,
        dialog,
        (left, body_top, buttons_top - 2.0 * unit),
        unit,
    )?;
    let fields_left: f32 = left + FIELDS_LEFT_UNITS * unit;
    let fields_width: f32 = inner_width - FIELDS_LEFT_UNITS * unit;
    draw_fields(canvas, dialog, (fields_left, body_top, fields_width), unit)?;
    let hint: &str = match dialog.focus {
        CueFocus::Menu => {
            "Up/Down choose   Right or Enter: the fields   Ins new   E change   Delete deletes   Esc closes"
        }
        CueFocus::Definition => {
            "Up/Down row   Type the name and numbers   Enter marks a box   Enter on Value writes   Esc drops"
        }
        CueFocus::Field(field) if field.is_button() => {
            "Left/Right choose   Enter does it   Up: the fields   Esc closes"
        }
        CueFocus::Field(_) => {
            "Up/Down row   Left/Right choose   Type numbers   . adds a dot   Enter accepts   Esc closes"
        }
    };
    let focused = |field: CueField| dialog.focus == CueFocus::Field(field);
    draw_hint_and_buttons(
        canvas,
        hint,
        &[
            ("Accept", focused(CueField::Accept)),
            ("Remove", focused(CueField::Remove)),
            ("Cancel", focused(CueField::Cancel)),
        ],
        (left, buttons_top, inner_width),
        unit,
        &[
            HitTarget::Cue(CueTarget::Field(CueField::Accept)),
            HitTarget::Cue(CueTarget::Field(CueField::Remove)),
            HitTarget::Cue(CueTarget::Field(CueField::Cancel)),
        ],
    )
}

/// One row of the left side, as drawn top to bottom.
enum MenuLine {
    Heading(&'static str),
    Item(usize, CueMenuItem),
    /// An opened definition, in place of its row (or of "+ New cue").
    Editing,
}

/// The menu's lines: the headings, the rows, and an opened definition in
/// the place of the row it changes.
fn menu_lines(dialog: &CueDialog) -> Vec<MenuLine> {
    let editing_place: Option<usize> = dialog.editing.as_ref().map(|edit: &DefinitionEdit| {
        edit.original
            .as_ref()
            .and_then(|name| dialog.definitions.iter().position(|d| d.name() == name))
            .unwrap_or(dialog.definitions.len())
    });
    let mut lines: Vec<MenuLine> = vec![MenuLine::Heading("Defined cues")];
    for (place, item) in dialog.menu_items().into_iter().enumerate() {
        if item == CueMenuItem::Plain(CueMessageKind::Start) {
            lines.push(MenuLine::Heading("Plain message"));
        }
        if editing_place == Some(place) {
            lines.push(MenuLine::Editing);
        } else {
            lines.push(MenuLine::Item(place, item));
        }
    }
    lines
}

/// The left side: the menu, scrolled so the chosen row shows.
fn draw_menu(
    canvas: &mut Canvas<'_>,
    dialog: &CueDialog,
    (left, top, bottom): (f32, f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let step: f32 = MENU_ROW_UNITS * unit;
    let width: f32 = MENU_WIDTH_UNITS * unit;
    let lines: Vec<MenuLine> = menu_lines(dialog);
    let height_of = |line: &MenuLine| -> f32 {
        match line {
            MenuLine::Editing => count_as_f32(DEFINITION_ROWS.len()) * step,
            MenuLine::Heading(_) | MenuLine::Item(..) => step,
        }
    };
    // Scrolled so the chosen row, or the opened definition, ends inside.
    let chosen_line: usize = lines
        .iter()
        .position(|line| match line {
            MenuLine::Editing => true,
            MenuLine::Item(place, _) => *place == dialog.menu && dialog.editing.is_none(),
            MenuLine::Heading(_) => false,
        })
        .unwrap_or(0);
    let room: f32 = bottom - top;
    let mut first_line: usize = 0;
    while first_line < chosen_line
        && lines[first_line..=chosen_line]
            .iter()
            .map(height_of)
            .sum::<f32>()
            > room
    {
        first_line += 1;
    }
    let mut row_top: f32 = top;
    for line in &lines[first_line..] {
        let height: f32 = height_of(line);
        if row_top + height > bottom + 0.1 * unit {
            break;
        }
        match line {
            MenuLine::Heading(words) => {
                canvas.text(
                    words,
                    left,
                    row_top + 1.5 * unit,
                    0.95 * unit,
                    Align::Left,
                    colors::text_faint(),
                )?;
            }
            MenuLine::Item(place, item) => {
                draw_menu_item(
                    canvas,
                    dialog,
                    (*place, *item),
                    (left, row_top, width),
                    unit,
                )?;
            }
            MenuLine::Editing => {
                if let Some(edit) = &dialog.editing {
                    let focused: bool = dialog.focus == CueFocus::Definition;
                    draw_definition(canvas, edit, focused, (left, row_top, width), unit)?;
                }
            }
        }
        row_top += height;
    }
    Ok(())
}

fn draw_menu_item(
    canvas: &mut Canvas<'_>,
    dialog: &CueDialog,
    (place, item): (usize, CueMenuItem),
    (left, top, width): (f32, f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let row: ScreenRect = rect(left, top, width, ROW_HEIGHT_UNITS * unit);
    let chosen: bool = place == dialog.menu;
    if chosen {
        canvas.fill(row, colors::selection_fill());
        canvas.frame(row, 1.0, colors::selection_edge());
        if dialog.focus == CueFocus::Menu {
            canvas.frame(row, 2.0, colors::focus_edge());
        }
    }
    let (name, message): (String, String) = match item {
        CueMenuItem::Defined(index) => dialog.definitions.get(index).map_or_else(
            || (String::new(), String::new()),
            |definition| {
                (
                    definition.name().to_string(),
                    definition.message().to_string(),
                )
            },
        ),
        CueMenuItem::NewCue => (String::from("+ New cue"), String::new()),
        CueMenuItem::Plain(kind) => (kind.word().to_string(), String::new()),
    };
    let color: [f32; 4] = if chosen {
        colors::text()
    } else {
        colors::text_soft()
    };
    let baseline: f32 = top + 1.6 * unit;
    canvas.text_fitted(
        &name,
        left + 0.8 * unit,
        baseline,
        TEXT_EMS * unit,
        13.0 * unit,
        color,
    )?;
    canvas.text_fitted(
        &message,
        left + 14.5 * unit,
        baseline,
        TEXT_EMS * unit,
        width - 15.0 * unit,
        colors::text_faint(),
    )?;
    canvas.hit(row, HitTarget::Cue(CueTarget::Menu(place)));
    Ok(())
}

/// An opened definition: its name, the five message check boxes, its number
/// and value, each `[not applicable]` where the marked message takes none.
fn draw_definition(
    canvas: &mut Canvas<'_>,
    edit: &DefinitionEdit,
    focused: bool,
    (left, top, width): (f32, f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let step: f32 = MENU_ROW_UNITS * unit;
    let height: f32 = ROW_HEIGHT_UNITS * unit;
    canvas.frame(
        rect(
            left - 0.3 * unit,
            top - 0.2 * unit,
            width + 0.6 * unit,
            count_as_f32(DEFINITION_ROWS.len()) * step,
        ),
        1.0,
        colors::focus_edge(),
    );
    let label_x: f32 = left + 0.6 * unit;
    let value_x: f32 = left + 9.0 * unit;
    let value_width: f32 = width - 9.5 * unit;
    for (index, row) in DEFINITION_ROWS.iter().enumerate() {
        let row_top: f32 = top + count_as_f32(index) * step;
        let row_focused: bool = focused && edit.row == *row;
        let label_color: [f32; 4] = if row_focused {
            colors::text()
        } else {
            colors::text_soft()
        };
        let baseline: f32 = row_top + 1.6 * unit;
        let label: &str = match row {
            DefinitionRow::Name => "Name",
            DefinitionRow::Message(CueMessageKind::Start) => "Message",
            DefinitionRow::Message(_) => "",
            DefinitionRow::Number => "Number",
            DefinitionRow::Value => "Value",
        };
        canvas.text(
            label,
            label_x,
            baseline,
            TEXT_EMS * unit,
            Align::Left,
            label_color,
        )?;
        let value_box: ScreenRect = rect(value_x, row_top, value_width, height);
        match row {
            DefinitionRow::Name => {
                draw_field(canvas, value_box, unit, &edit.name, row_focused)?;
            }
            DefinitionRow::Message(kind) => {
                let mark: &str = if edit.kind == *kind { "[X]" } else { "[  ]" };
                canvas.text(
                    &format!("{mark} {}", kind.word()),
                    value_x + 0.4 * unit,
                    baseline,
                    TEXT_EMS * unit,
                    Align::Left,
                    label_color,
                )?;
                if row_focused {
                    canvas.frame(value_box, 2.0, colors::focus_edge());
                }
            }
            DefinitionRow::Number => {
                let applies: bool = edit.kind.takes_number();
                draw_number_box(
                    canvas,
                    (value_box, unit),
                    &edit.number,
                    applies,
                    row_focused,
                )?;
            }
            DefinitionRow::Value => {
                let applies: bool = edit.kind.takes_value();
                draw_number_box(canvas, (value_box, unit), &edit.value, applies, row_focused)?;
            }
        }
        canvas.hit(
            rect(left, row_top, width, height),
            HitTarget::Cue(CueTarget::Definition(*row)),
        );
    }
    Ok(())
}

/// A number of an opened definition: the field, `[ none ]` while empty and
/// not being typed, or `[not applicable]`.
fn draw_number_box(
    canvas: &mut Canvas<'_>,
    (value_box, unit): (ScreenRect, f32),
    field: &TextField,
    applies: bool,
    focused: bool,
) -> Result<(), RenderError> {
    let words: Option<&str> = if !applies {
        Some("[not applicable]")
    } else if field.text().is_empty() && !focused {
        Some("[ none ]")
    } else {
        None
    };
    match words {
        Some(words) => {
            canvas.text(
                words,
                value_box.left_x_pixels + 0.4 * unit,
                value_box.top_y_pixels + 1.6 * unit,
                TEXT_EMS * unit,
                Align::Left,
                colors::text_faint(),
            )?;
            if focused {
                canvas.frame(value_box, 2.0, colors::focus_edge());
            }
            Ok(())
        }
        None => draw_field(canvas, value_box, unit, field, focused),
    }
}

/// The right side: the chosen cue in words, its fields, the element
/// Accept writes, and the note or problem.
fn draw_fields(
    canvas: &mut Canvas<'_>,
    dialog: &CueDialog,
    (left, top, width): (f32, f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let heading: String = match dialog.chosen() {
        CueMenuItem::Defined(_) => dialog.chosen_definition().map_or_else(String::new, |d| {
            format!("\"{}\"   {}", d.name(), dialog.chosen_words())
        }),
        CueMenuItem::NewCue | CueMenuItem::Plain(_) => dialog.chosen_words(),
    };
    canvas.text_fitted(
        &heading,
        left,
        top + 1.6 * unit,
        1.15 * unit,
        width,
        colors::text(),
    )?;
    let step: f32 = FIELD_ROW_UNITS * unit;
    let mut row_top: f32 = top + step;
    for field in dialog.fields() {
        if field.is_button() {
            continue;
        }
        draw_field_row(canvas, dialog, field, (left, row_top, width), unit)?;
        row_top += step;
    }
    let writes: String = dialog
        .element_text()
        .unwrap_or_else(|why| format!("(not yet: {why})"));
    canvas.text(
        "Writes",
        left,
        row_top + 1.6 * unit,
        TEXT_EMS * unit,
        Align::Left,
        colors::text_soft(),
    )?;
    canvas.text_fitted(
        &writes,
        left + VALUE_LEFT_UNITS * unit,
        row_top + 1.6 * unit,
        1.15 * unit,
        width - VALUE_LEFT_UNITS * unit,
        colors::text(),
    )?;
    row_top += step;
    if let Some(note) = &dialog.note {
        canvas.text_fitted(
            note,
            left,
            row_top + 1.6 * unit,
            TEXT_EMS * unit,
            width,
            colors::text_soft(),
        )?;
        row_top += step;
    }
    if let Some(problem) = &dialog.problem {
        canvas.text_fitted(
            problem,
            left,
            row_top + 1.6 * unit,
            TEXT_EMS * unit,
            width,
            colors::problem(),
        )?;
    }
    Ok(())
}

/// One field of the right side: its label and its choices or number.
fn draw_field_row(
    canvas: &mut Canvas<'_>,
    dialog: &CueDialog,
    field: CueField,
    (left, top, width): (f32, f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let focused: bool = dialog.focus == CueFocus::Field(field);
    let label: &str = match field {
        CueField::At => "At",
        CueField::Length => "Length",
        CueField::Number => dialog.number_label().unwrap_or("Number"),
        CueField::Value => "Value",
        CueField::Passes => "Passes",
        CueField::Accept | CueField::Remove | CueField::Cancel => "",
    };
    canvas.text(
        label,
        left,
        top + 1.6 * unit,
        TEXT_EMS * unit,
        Align::Left,
        if focused {
            colors::text()
        } else {
            colors::text_soft()
        },
    )?;
    let value_left: f32 = left + VALUE_LEFT_UNITS * unit;
    canvas.hit(
        rect(left, top, VALUE_LEFT_UNITS * unit, ROW_HEIGHT_UNITS * unit),
        HitTarget::Cue(CueTarget::Field(field)),
    );
    let chips = Chips { top, unit, focused };
    match field {
        CueField::At => draw_at(canvas, dialog, &chips, value_left),
        CueField::Length => draw_length(canvas, dialog, &chips, value_left),
        CueField::Passes => {
            let mut x: f32 = value_left;
            for (words, first_only) in [("every pass", false), ("1st repeat only", true)] {
                x += chips.draw(
                    canvas,
                    (x, words),
                    dialog.first_repeat_only == first_only,
                    CueTarget::Passes(first_only),
                )?;
            }
            Ok(())
        }
        CueField::Number | CueField::Value => {
            let text_field: &TextField = if field == CueField::Number {
                &dialog.number
            } else {
                &dialog.value
            };
            let field_box: ScreenRect = rect(value_left, top, 8.0 * unit, ROW_HEIGHT_UNITS * unit);
            draw_field(canvas, field_box, unit, text_field, focused)?;
            canvas.hit(field_box, HitTarget::Cue(CueTarget::Field(field)));
            let words: &str = match (field, dialog.chosen()) {
                (CueField::Value, CueMenuItem::Defined(_)) => "empty: the definition's value",
                _ => "0 to 127",
            };
            canvas.text_fitted(
                words,
                value_left + 9.0 * unit,
                top + 1.6 * unit,
                TEXT_EMS * unit,
                width - VALUE_LEFT_UNITS * unit - 9.0 * unit,
                colors::text_faint(),
            )
        }
        CueField::Accept | CueField::Remove | CueField::Cancel => Ok(()),
    }
}

/// At: the beats of the bar, then where in the beat (`–` on it, `e` a
/// sixteenth after, `+` an eighth after, `a` three sixteenths after).
fn draw_at(
    canvas: &mut Canvas<'_>,
    dialog: &CueDialog,
    chips: &Chips,
    value_left: f32,
) -> Result<(), RenderError> {
    let (beat, sixteenth): (usize, u64) = dialog.beat_and_sixteenth();
    let mut x: f32 = value_left;
    canvas.text(
        "beat",
        x,
        chips.top + 1.6 * chips.unit,
        TEXT_EMS * chips.unit,
        Align::Left,
        colors::text_faint(),
    )?;
    x += 3.0 * chips.unit;
    for index in 0..dialog.beat_count() {
        let words: String = (index + 1).to_string();
        x += chips.draw(canvas, (x, &words), index == beat, CueTarget::Beat(index))?;
    }
    x += chips.unit;
    let in_beat: u64 = dialog.beat_sixteenths();
    for place in 0..in_beat {
        let words: String = if in_beat == 4 {
            ["-", "e", "+", "a"][usize::try_from(place).unwrap_or(0)].to_string()
        } else if place == 0 {
            String::from("-")
        } else {
            format!("+{place}/16")
        };
        x += chips.draw(
            canvas,
            (x, &words),
            place == sixteenth,
            CueTarget::Sixteenth(place),
        )?;
    }
    Ok(())
}

/// Length: the note values, then the dots.
fn draw_length(
    canvas: &mut Canvas<'_>,
    dialog: &CueDialog,
    chips: &Chips,
    value_left: f32,
) -> Result<(), RenderError> {
    let mut x: f32 = value_left;
    for base in LENGTH_BASES {
        let words: &str = match base {
            BaseValue::Whole => "w",
            BaseValue::Half => "h",
            BaseValue::Quarter => "q",
            BaseValue::Eighth => "e",
            BaseValue::Sixteenth => "sx",
            BaseValue::ThirtySecond => "tx",
        };
        x += chips.draw(
            canvas,
            (x, words),
            dialog.length.base() == base,
            CueTarget::Base(base),
        )?;
    }
    x += chips.unit;
    canvas.text(
        "dots",
        x,
        chips.top + 1.6 * chips.unit,
        TEXT_EMS * chips.unit,
        Align::Left,
        colors::text_faint(),
    )?;
    x += 3.0 * chips.unit;
    for dots in 0..=3_u8 {
        let words: String = dots.to_string();
        x += chips.draw(
            canvas,
            (x, &words),
            dialog.length.dots() == dots,
            CueTarget::Dots(dots),
        )?;
    }
    Ok(())
}

/// A row's chips: each a choice that takes a click, the chosen one filled
/// and, while the row has the cursor, framed.
struct Chips {
    top: f32,
    unit: f32,
    focused: bool,
}

impl Chips {
    /// Draws one chip at `x`; returns the room it takes.
    fn draw(
        &self,
        canvas: &mut Canvas<'_>,
        (x, words): (f32, &str),
        chosen: bool,
        target: CueTarget,
    ) -> Result<f32, RenderError> {
        let width: f32 = canvas.text_width(words, TEXT_EMS * self.unit) + 1.4 * self.unit;
        let chip: ScreenRect = rect(x, self.top, width, ROW_HEIGHT_UNITS * self.unit);
        if chosen {
            canvas.fill(chip, colors::selection_fill());
            canvas.frame(chip, 1.0, colors::selection_edge());
            if self.focused {
                canvas.frame(chip, 2.0, colors::focus_edge());
            }
        }
        canvas.text_in(
            words,
            chip,
            TEXT_EMS * self.unit,
            if chosen {
                colors::text()
            } else {
                colors::text_soft()
            },
        )?;
        canvas.hit(chip, HitTarget::Cue(target));
        Ok(width + 0.4 * self.unit)
    }
}
