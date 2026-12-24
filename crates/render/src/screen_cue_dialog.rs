//! F3's Cue Apply Dialog over the staff (`docs/Architecture/Cue_Spec.md`,
//! section 7): two panels side by side. On the left, "Cue Definitions":
//! each definition's name, symbol and message, ▸ on the one under the
//! cursor, and New, Edit and Delete under them; a definition opened with New
//! or Edit takes the list's place. On the right, the cue applied: its
//! placement, the chosen cue's fields, the element as the song will hold
//! it, and Apply and Cancel. Every row, choice and button takes clicks as
//! well as keys.

use composer::session::{
    CueDialog, CueField, CueFocus, CueTarget, DefinitionEdit, DefinitionRow, ListButton,
    NotesFocus, NotesWindow, SYMBOL_GRID_COLUMNS, Session,
};
use composer::text_field::TextField;
use vocabulary::cue::{CueDefinition, CueMessage};

use crate::canvas::{Align, Canvas, HitTarget, rect};
use crate::error::RenderError;
use crate::screen::count_as_f32;
use crate::screen_form::{draw_button_face, draw_field_filled_when_focused};
use crate::screen_theme as colors;
use crate::strip_layout::ScreenRect;

/// The panel, in units: the two panels side by side, tall enough for an
/// opened definition's ten rows.
const PANEL_WIDTH_UNITS: f32 = 100.0;
const PANEL_HEIGHT_UNITS: f32 = 34.0;
/// The left panel's width, from the inner left edge; the right panel starts
/// a little after it.
const LEFT_WIDTH_UNITS: f32 = 42.0;
const RIGHT_LEFT_UNITS: f32 = 45.0;
/// Where a right-panel field's value starts, after its label.
const VALUE_LEFT_UNITS: f32 = 12.0;
const LIST_ROW_UNITS: f32 = 2.2;
const FIELD_ROW_UNITS: f32 = 2.8;
const ROW_HEIGHT_UNITS: f32 = 2.3;
const TEXT_EMS: f32 = 1.05;
/// The Cue Definition Dialog's width, and where its fields start after
/// their labels (the longest, "Default program number").
const DEFINITION_WIDTH_UNITS: f32 = 52.0;
const DEFINITION_VALUE_LEFT_UNITS: f32 = 16.0;
/// One square of the symbol grid.
const SYMBOL_CELL_UNITS: f32 = 3.2;
/// The Notes window, and the step from one line of notes to the next.
const NOTES_WIDTH_UNITS: f32 = 90.0;
const NOTES_HEIGHT_UNITS: f32 = 30.0;
const NOTES_LINE_UNITS: f32 = 1.6;
/// A definition's symbol in the list, in units high.
const LIST_SYMBOL_UNITS: f32 = 1.4;

/// Draws the Cue Apply Dialog, when it is open.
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
    let width: f32 =
        (PANEL_WIDTH_UNITS * unit).min(area.right_x_pixels - area.left_x_pixels - 2.0 * unit);
    let panel: ScreenRect = rect(
        f32::midpoint(area.left_x_pixels, area.right_x_pixels) - width / 2.0,
        area.top_y_pixels + 3.0 * unit,
        width,
        PANEL_HEIGHT_UNITS * unit,
    );
    canvas.fill(panel, colors::panel_raised());
    canvas.frame(panel, 2.0, colors::focus_edge());
    let left: f32 = panel.left_x_pixels + 1.5 * unit;
    let inner_width: f32 = width - 3.0 * unit;
    let right_left: f32 = left + RIGHT_LEFT_UNITS * unit;
    let right_width: f32 = inner_width - RIGHT_LEFT_UNITS * unit;
    let heading_y: f32 = panel.top_y_pixels + 2.2 * unit;
    canvas.text(
        "Cue Definitions",
        left,
        heading_y,
        1.35 * unit,
        Align::Left,
        colors::text(),
    )?;
    canvas.text_fitted(
        &dialog.applied_heading(),
        right_left,
        heading_y,
        1.35 * unit,
        right_width,
        colors::text(),
    )?;
    let body_top: f32 = panel.top_y_pixels + 3.6 * unit;
    let buttons_top: f32 = panel.bottom_y_pixels - 3.2 * unit;
    let divider_x: f32 = left + (LEFT_WIDTH_UNITS + 1.4) * unit;
    canvas.line(
        (divider_x, panel.top_y_pixels + 0.6 * unit),
        (divider_x, panel.bottom_y_pixels - 0.6 * unit),
        1.0,
        colors::border(),
    );
    let list_bottom: f32 = buttons_top - 2.0 * unit;
    draw_list(canvas, dialog, (left, body_top, list_bottom), unit)?;
    draw_applied(canvas, dialog, (right_left, body_top, right_width), unit)?;
    draw_buttons(
        canvas,
        dialog,
        (left, right_left, buttons_top),
        inner_width,
        unit,
    )?;
    // New or Edit: the Cue Definition Dialog over this one, on the layer
    // above so none of this dialog's text shows through it; while the grid
    // of symbols is open, the grid in its place. This dialog is drawn on
    // the overlay layer, which later drawing expects back.
    if let Some(edit) = &dialog.editing {
        canvas.begin_top();
        match (edit.grid, &edit.notes_window) {
            (Some(place), _) => draw_symbol_grid(canvas, (panel, unit), place)?,
            (None, Some(window)) => draw_notes_window(canvas, (panel, unit), edit, window)?,
            (None, None) => {
                draw_definition_dialog(canvas, (panel, unit), edit, dialog.problem.as_deref())?;
            }
        }
        canvas.begin_overlay();
    }
    Ok(())
}

/// The keys hint along the bottom, New, Edit and Delete under the left
/// panel, and Apply and Cancel under the right.
fn draw_buttons(
    canvas: &mut Canvas<'_>,
    dialog: &CueDialog,
    (left, right_left, buttons_top): (f32, f32, f32),
    inner_width: f32,
    unit: f32,
) -> Result<(), RenderError> {
    let hint: &str = match dialog.focus {
        CueFocus::List => {
            "Up/Down choose   Enter: its fields   Tab: the right panel   Delete deletes   Esc closes"
        }
        CueFocus::ListButton(_) => "Left/Right choose   Enter does it   Up: the list   Esc closes",
        CueFocus::Definition => {
            "Up/Down field   Type the name and numbers   Enter on Symbol: the symbols   Enter on Update writes   Esc drops"
        }
        CueFocus::Field(field) if field.is_button() => {
            "Left/Right choose   Enter does it   Tab: the left panel   Esc closes"
        }
        CueFocus::Field(_) => {
            "Up/Down row   Type numbers   Enter applies   Tab: the left panel   Esc closes"
        }
    };
    canvas.text_fitted(
        hint,
        left,
        buttons_top - 0.8 * unit,
        1.0 * unit,
        inner_width,
        colors::text_soft(),
    )?;
    let list_buttons: Vec<(&str, bool, HitTarget)> = ListButton::ALL
        .iter()
        .map(|button: &ListButton| {
            (
                button.word(),
                dialog.focus == CueFocus::ListButton(*button),
                HitTarget::Cue(CueTarget::ListButton(*button)),
            )
        })
        .collect();
    draw_button_row(canvas, &list_buttons, (left, buttons_top), unit)?;
    let applied_buttons: Vec<(&str, bool, HitTarget)> =
        [("Apply", CueField::Apply), ("Cancel", CueField::Cancel)]
            .iter()
            .map(|(label, field): &(&str, CueField)| {
                (
                    *label,
                    dialog.focus == CueFocus::Field(*field),
                    HitTarget::Cue(CueTarget::Field(*field)),
                )
            })
            .collect();
    draw_button_row(canvas, &applied_buttons, (right_left, buttons_top), unit)
}

/// A row of buttons, each filled only while the cursor is on it, so the eye
/// goes to the one thing the next key acts on.
fn draw_button_row(
    canvas: &mut Canvas<'_>,
    buttons: &[(&str, bool, HitTarget)],
    (left, top): (f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let mut button_left: f32 = left;
    for (label, focused, target) in buttons {
        let width: f32 = (canvas.text_width(label, 1.15 * unit) + 3.0 * unit).max(10.0 * unit);
        let button: ScreenRect = rect(button_left, top, width, 2.4 * unit);
        draw_button_face(canvas, button, label, unit, *focused)?;
        if *focused {
            canvas.frame(button, 2.0, colors::focus_edge());
        }
        canvas.hit(button, *target);
        button_left += width + unit;
    }
    Ok(())
}

/// What a definition sends, as the list shows it: `cc 41 32`, `cc 43`,
/// `14` for a program with its number, nothing for the others.
fn message_words(definition: &CueDefinition) -> String {
    match definition.message() {
        CueMessage::ControlChange { controller, value } => match value {
            Some(value) => format!("cc {} {}", controller.value(), value.value()),
            None => format!("cc {}", controller.value()),
        },
        CueMessage::ProgramChange { program } => {
            program.map_or_else(String::new, |p| p.value().to_string())
        }
        CueMessage::Start | CueMessage::Stop | CueMessage::Continue => String::new(),
    }
}

/// The left panel's list, scrolled so ▸ shows.
fn draw_list(
    canvas: &mut Canvas<'_>,
    dialog: &CueDialog,
    (left, top, bottom): (f32, f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let step: f32 = LIST_ROW_UNITS * unit;
    let width: f32 = LEFT_WIDTH_UNITS * unit;
    // A note takes the list's last row, above the keys hint, so the two
    // never overlap.
    let rows_bottom: f32 = if dialog.note.is_some() {
        bottom - step
    } else {
        bottom
    };
    // Rows that fit, at least one; the first row shown keeps the cursor in
    // view.
    let mut fitting: usize = 1;
    while top + count_as_f32(fitting + 1) * step <= rows_bottom {
        fitting += 1;
    }
    let first: usize = (dialog.list + 1).saturating_sub(fitting);
    for (place, definition) in dialog
        .definitions
        .iter()
        .enumerate()
        .skip(first)
        .take(fitting)
    {
        let row_top: f32 = top + count_as_f32(place - first) * step;
        let row: ScreenRect = rect(left, row_top, width, ROW_HEIGHT_UNITS * unit);
        // The filled box is only where the cursor is; > marks the cue chosen
        // for the right panel.
        let cursor_here: bool = place == dialog.list && dialog.focus == CueFocus::List;
        let chosen: bool = dialog.chosen == Some(place);
        if cursor_here {
            canvas.fill(row, colors::selection_fill());
            canvas.frame(row, 2.0, colors::focus_edge());
        }
        let color: [f32; 4] = if cursor_here || chosen {
            colors::text()
        } else {
            colors::text_soft()
        };
        let baseline: f32 = row_top + 1.6 * unit;
        if chosen {
            // The spec's ▸; the text font has no such glyph, so `>`.
            canvas.text(
                ">",
                left + 0.3 * unit,
                baseline,
                TEXT_EMS * unit,
                Align::Left,
                color,
            )?;
        }
        canvas.text_fitted(
            definition.name(),
            left + 1.8 * unit,
            baseline,
            TEXT_EMS * unit,
            9.5 * unit,
            color,
        )?;
        canvas.cue_symbol(
            definition.symbol().glyph_name(),
            (left + 12.5 * unit, row_top + 1.15 * unit),
            LIST_SYMBOL_UNITS * unit,
            color,
        )?;
        // The hint after the symbol: what the cue does, in a few words.
        if let Some(hint) = definition.hint() {
            canvas.text_fitted(
                hint.text(),
                left + 14.5 * unit,
                baseline,
                TEXT_EMS * unit,
                16.5 * unit,
                color,
            )?;
        }
        canvas.text_fitted(
            &message_words(definition),
            left + 31.5 * unit,
            baseline,
            TEXT_EMS * unit,
            width - 32.0 * unit,
            colors::text_soft(),
        )?;
        canvas.hit(row, HitTarget::Cue(CueTarget::List(place)));
    }
    if let Some(note) = &dialog.note {
        canvas.text_fitted(
            note,
            left,
            bottom - 0.5 * unit,
            TEXT_EMS * unit,
            width,
            colors::text_soft(),
        )?;
    }
    Ok(())
}

/// The Cue Definition Dialog (`Cue_Spec.md`, section 8) over the Cue Apply
/// Dialog: its title, only the fields of its kind of cue, the symbol shown
/// beside its glyph name, why the song refused the last Update, and the
/// Update and Cancel buttons.
fn draw_definition_dialog(
    canvas: &mut Canvas<'_>,
    (over, unit): (ScreenRect, f32),
    edit: &DefinitionEdit,
    problem: Option<&str>,
) -> Result<(), RenderError> {
    let step: f32 = FIELD_ROW_UNITS * unit;
    let fields: Vec<DefinitionRow> = edit
        .rows()
        .into_iter()
        // The + for the notes stands beside Hint, on its row.
        .filter(|row: &DefinitionRow| !row.is_button() && *row != DefinitionRow::Notes)
        .collect();
    let width: f32 = DEFINITION_WIDTH_UNITS * unit;
    let height: f32 = 4.0 * unit + count_as_f32(fields.len()) * step + 7.0 * unit;
    let panel: ScreenRect = rect(
        f32::midpoint(over.left_x_pixels, over.right_x_pixels) - width / 2.0,
        over.top_y_pixels + 2.5 * unit,
        width,
        height,
    );
    canvas.fill(panel, colors::panel_raised());
    canvas.frame(panel, 2.0, colors::focus_edge());
    let left: f32 = panel.left_x_pixels + 1.5 * unit;
    canvas.text(
        &edit.title(),
        left,
        panel.top_y_pixels + 2.2 * unit,
        1.35 * unit,
        Align::Left,
        colors::text(),
    )?;
    let value_x: f32 = left + DEFINITION_VALUE_LEFT_UNITS * unit;
    let grid_open: bool = edit.grid.is_some();
    for (index, row) in fields.iter().enumerate() {
        let row_top: f32 = panel.top_y_pixels + 4.0 * unit + count_as_f32(index) * step;
        draw_definition_row(
            canvas,
            edit,
            *row,
            (left, value_x, row_top, width - 3.0 * unit),
            unit,
        )?;
    }
    let buttons_top: f32 = panel.bottom_y_pixels - 3.2 * unit;
    if let Some(problem) = problem {
        canvas.text_fitted(
            problem,
            left,
            buttons_top - 1.2 * unit,
            TEXT_EMS * unit,
            width - 3.0 * unit,
            colors::problem(),
        )?;
    }
    let buttons: Vec<(&str, bool, HitTarget)> = DefinitionRow::BUTTONS
        .iter()
        .map(|row: &DefinitionRow| {
            (
                edit.label(*row),
                edit.row == *row && !grid_open,
                HitTarget::Cue(CueTarget::Definition(*row)),
            )
        })
        .collect();
    draw_button_row(canvas, &buttons, (left, buttons_top), unit)
}

/// One field of the Cue Definition Dialog: its label, its box (filled
/// while it has the cursor), and after it `ms`, `none` for an empty
/// default, or the symbol the glyph name names.
fn draw_definition_row(
    canvas: &mut Canvas<'_>,
    edit: &DefinitionEdit,
    row: DefinitionRow,
    (left, value_x, row_top, width): (f32, f32, f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let focused: bool = edit.row == row && edit.grid.is_none();
    canvas.text(
        edit.label(row),
        left,
        row_top + 1.6 * unit,
        TEXT_EMS * unit,
        Align::Left,
        if focused {
            colors::text()
        } else {
            colors::text_soft()
        },
    )?;
    let box_width: f32 = match row {
        DefinitionRow::Symbol | DefinitionRow::Name => 18.0 * unit,
        // Room for 20 characters.
        DefinitionRow::Hint => 14.0 * unit,
        _ => 6.0 * unit,
    };
    let field_box: ScreenRect = rect(value_x, row_top, box_width, ROW_HEIGHT_UNITS * unit);
    if let Some(field) = edit.field(row) {
        draw_field_filled_when_focused(canvas, field_box, unit, field, (focused, TEXT_EMS * unit))?;
    }
    let after_x: f32 = value_x + box_width + 1.0 * unit;
    let after_words: Option<&str> = match row {
        DefinitionRow::Delay => Some("ms"),
        DefinitionRow::Value | DefinitionRow::Number
            if edit.field(row).is_some_and(|field| field.text().is_empty()) =>
        {
            Some("none")
        }
        _ => None,
    };
    if let Some(words) = after_words {
        canvas.text(
            words,
            after_x,
            row_top + 1.6 * unit,
            TEXT_EMS * unit,
            Align::Left,
            colors::text_faint(),
        )?;
    }
    if row == DefinitionRow::Symbol && edit.symbol_is_known() {
        canvas.cue_symbol(
            edit.symbol.text().trim(),
            (after_x + 1.0 * unit, row_top + 1.15 * unit),
            1.8 * unit,
            colors::text(),
        )?;
    }
    canvas.hit(
        rect(left, row_top, after_x - left, ROW_HEIGHT_UNITS * unit),
        HitTarget::Cue(CueTarget::Definition(row)),
    );
    if row == DefinitionRow::Hint {
        draw_notes_button(canvas, edit, (after_x, row_top, left + width), unit)?;
    }
    Ok(())
}

/// The + beside Hint, filled while the cursor is on it, and how many lines
/// of notes the cue has.
fn draw_notes_button(
    canvas: &mut Canvas<'_>,
    edit: &DefinitionEdit,
    (left, top, right): (f32, f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let focused: bool = edit.row == DefinitionRow::Notes && edit.grid.is_none();
    let button: ScreenRect = rect(left, top, 2.6 * unit, ROW_HEIGHT_UNITS * unit);
    draw_button_face(canvas, button, "+", unit, focused)?;
    if focused {
        canvas.frame(button, 2.0, colors::focus_edge());
    }
    canvas.hit(
        button,
        HitTarget::Cue(CueTarget::Definition(DefinitionRow::Notes)),
    );
    let lines: usize = edit.notes_line_count();
    let words: String = match lines {
        0 => String::from("notes"),
        1 => String::from("notes: 1 line"),
        many => format!("notes: {many} lines"),
    };
    let words_left: f32 = left + 3.2 * unit;
    canvas.text_fitted(
        &words,
        words_left,
        top + 1.6 * unit,
        TEXT_EMS * unit,
        (right - words_left).max(0.0),
        colors::text_faint(),
    )
}

/// The Notes window, over the Cue Definition Dialog: the cue's notes with
/// the cursor, scrolled to keep it in view, and Done and Cancel.
fn draw_notes_window(
    canvas: &mut Canvas<'_>,
    (over, unit): (ScreenRect, f32),
    edit: &DefinitionEdit,
    window: &NotesWindow,
) -> Result<(), RenderError> {
    let width: f32 = (NOTES_WIDTH_UNITS * unit).min(over.right_x_pixels - over.left_x_pixels);
    let height: f32 = NOTES_HEIGHT_UNITS * unit;
    let panel: ScreenRect = rect(
        f32::midpoint(over.left_x_pixels, over.right_x_pixels) - width / 2.0,
        over.top_y_pixels + 1.0 * unit,
        width,
        height,
    );
    canvas.fill(panel, colors::panel_raised());
    canvas.frame(panel, 2.0, colors::focus_edge());
    let left: f32 = panel.left_x_pixels + 1.5 * unit;
    let name: &str = edit.name.text();
    let title: String = if name.is_empty() {
        String::from("Notes")
    } else {
        format!("Notes of \"{name}\"")
    };
    canvas.text(
        &title,
        left,
        panel.top_y_pixels + 2.2 * unit,
        1.35 * unit,
        Align::Left,
        colors::text(),
    )?;
    let text_box: ScreenRect = rect(
        left,
        panel.top_y_pixels + 3.4 * unit,
        width - 3.0 * unit,
        height - 9.0 * unit,
    );
    let text_focused: bool = window.focus == NotesFocus::Text;
    canvas.fill(text_box, colors::panel());
    canvas.frame(
        text_box,
        if text_focused { 2.0 } else { 1.0 },
        if text_focused {
            colors::focus_edge()
        } else {
            colors::border()
        },
    );
    let line_step: f32 = NOTES_LINE_UNITS * unit;
    let em: f32 = TEXT_EMS * unit;
    // Lines that fit, at least one; the first shown keeps the cursor in view.
    let mut fitting: usize = 1;
    while count_as_f32(fitting + 1) * line_step
        <= text_box.bottom_y_pixels - text_box.top_y_pixels - 0.6 * unit
    {
        fitting += 1;
    }
    let (cursor_line, _): (usize, usize) = window.text.cursor();
    let first: usize = (cursor_line + 1).saturating_sub(fitting);
    let text_left: f32 = text_box.left_x_pixels + 0.8 * unit;
    let text_width: f32 = text_box.right_x_pixels - text_left - 0.8 * unit;
    for (index, line) in window
        .text
        .lines()
        .iter()
        .enumerate()
        .skip(first)
        .take(fitting)
    {
        let baseline: f32 =
            text_box.top_y_pixels + 0.3 * unit + count_as_f32(index - first + 1) * line_step
                - 0.4 * unit;
        canvas.text_fitted(line, text_left, baseline, em, text_width, colors::text())?;
        if text_focused && index == cursor_line {
            let cursor_x: f32 = text_left + canvas.text_width(window.text.text_before_cursor(), em);
            canvas.fill(
                rect(cursor_x, baseline - 1.0 * em, 0.12 * unit, 1.25 * em),
                colors::focus_edge(),
            );
        }
    }
    let buttons_top: f32 = panel.bottom_y_pixels - 3.2 * unit;
    canvas.text_fitted(
        "Type or paste (Ctrl+V)   Enter: a new line   Tab: Done, Cancel   Esc drops the change",
        left,
        buttons_top - 0.8 * unit,
        1.0 * unit,
        width - 3.0 * unit,
        colors::text_soft(),
    )?;
    let buttons: Vec<(&str, bool, HitTarget)> =
        [("Done", NotesFocus::Done), ("Cancel", NotesFocus::Cancel)]
            .iter()
            .map(|(label, focus): &(&str, NotesFocus)| {
                (
                    *label,
                    window.focus == *focus,
                    HitTarget::Cue(CueTarget::Notes(*focus)),
                )
            })
            .collect();
    draw_button_row(canvas, &buttons, (left, buttons_top), unit)
}

/// The grid of fontaudio's symbols, over the Cue Definition Dialog: the
/// symbol under the cursor filled, its glyph name under the grid.
fn draw_symbol_grid(
    canvas: &mut Canvas<'_>,
    (over, unit): (ScreenRect, f32),
    place: usize,
) -> Result<(), RenderError> {
    let names: Vec<&str> = DefinitionEdit::symbol_names();
    let cell: f32 = SYMBOL_CELL_UNITS * unit;
    let mut rows: usize = names.len() / SYMBOL_GRID_COLUMNS;
    if !names.len().is_multiple_of(SYMBOL_GRID_COLUMNS) {
        rows += 1;
    }
    let width: f32 = count_as_f32(SYMBOL_GRID_COLUMNS) * cell + 3.0 * unit;
    let height: f32 = count_as_f32(rows) * cell + 7.5 * unit;
    let panel: ScreenRect = rect(
        f32::midpoint(over.left_x_pixels, over.right_x_pixels) - width / 2.0,
        over.top_y_pixels + 2.0 * unit,
        width,
        height,
    );
    canvas.fill(panel, colors::panel_raised());
    canvas.frame(panel, 2.0, colors::focus_edge());
    let left: f32 = panel.left_x_pixels + 1.5 * unit;
    canvas.text(
        "Symbol",
        left,
        panel.top_y_pixels + 2.2 * unit,
        1.35 * unit,
        Align::Left,
        colors::text(),
    )?;
    let grid_top: f32 = panel.top_y_pixels + 3.4 * unit;
    for (index, name) in names.iter().enumerate() {
        let x: f32 = left + count_as_f32(index % SYMBOL_GRID_COLUMNS) * cell;
        let y: f32 = grid_top + count_as_f32(index / SYMBOL_GRID_COLUMNS) * cell;
        let square: ScreenRect = rect(x, y, cell - 0.3 * unit, cell - 0.3 * unit);
        let under: bool = index == place;
        if under {
            canvas.fill(square, colors::selection_fill());
            canvas.frame(square, 2.0, colors::focus_edge());
        }
        // 0.6 of the square high, or less for a wide symbol, so its width
        // stays within 0.8 of the square.
        let aspect: f32 = canvas.cue_symbol_aspect(name)?.max(0.01);
        let symbol_height: f32 = (0.6 * cell).min(0.8 * cell / aspect);
        canvas.cue_symbol(
            name,
            (x + (cell - 0.3 * unit) / 2.0, y + (cell - 0.3 * unit) / 2.0),
            symbol_height,
            if under {
                colors::text()
            } else {
                colors::text_soft()
            },
        )?;
        canvas.hit(square, HitTarget::Cue(CueTarget::Symbol(index)));
    }
    let words: String = names.get(place).map_or_else(String::new, |name| {
        format!("{name}   Arrows choose   Enter picks it   Esc closes")
    });
    canvas.text_fitted(
        &words,
        left,
        panel.bottom_y_pixels - 1.4 * unit,
        TEXT_EMS * unit,
        width - 3.0 * unit,
        colors::text_soft(),
    )
}

/// The right panel: the placement, the chosen cue's name and fields, the
/// element Apply writes, and why the song refused the last edit.
fn draw_applied(
    canvas: &mut Canvas<'_>,
    dialog: &CueDialog,
    (left, top, width): (f32, f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let step: f32 = FIELD_ROW_UNITS * unit;
    let words_left: f32 = left + 2.0 * unit;
    let mut row_top: f32 = top;
    let line = |canvas: &mut Canvas<'_>, words: &str, x: f32, color: [f32; 4], row_top: f32| {
        canvas.text_fitted(
            words,
            x,
            row_top + 1.6 * unit,
            TEXT_EMS * unit,
            left + width - x,
            color,
        )
    };
    line(canvas, "Placement", left, colors::text_soft(), row_top)?;
    row_top += 0.8 * step;
    line(
        canvas,
        &dialog.placement.line_words(),
        words_left,
        colors::text(),
        row_top,
    )?;
    row_top += 0.8 * step;
    line(
        canvas,
        &dialog.placement.beat_words(),
        words_left,
        colors::text(),
        row_top,
    )?;
    row_top += step;
    let name: String = dialog.chosen_definition().map_or_else(
        || String::from("Choose a cue on the left"),
        // The cue's hint after its name, when it has one.
        |d| match d.hint() {
            Some(hint) => format!("{}   {}", d.name(), hint.text()),
            None => d.name().to_string(),
        },
    );
    line(canvas, &name, left, colors::text(), row_top)?;
    row_top += step;
    for field in dialog.fields() {
        if field.is_button() {
            continue;
        }
        draw_field_row(
            canvas,
            dialog,
            field,
            (words_left, row_top, width - 2.0 * unit),
            unit,
        )?;
        row_top += step;
    }
    row_top += 0.4 * step;
    let writes: String = dialog
        .element_text()
        .unwrap_or_else(|why| format!("(not yet: {why})"));
    line(canvas, "Writes", left, colors::text_soft(), row_top)?;
    line(
        canvas,
        &writes,
        left + VALUE_LEFT_UNITS * unit,
        colors::text(),
        row_top,
    )?;
    row_top += step;
    if let Some(problem) = &dialog.problem {
        line(canvas, problem, left, colors::problem(), row_top)?;
    }
    Ok(())
}

/// One field of the right panel: its label and its number or choices.
fn draw_field_row(
    canvas: &mut Canvas<'_>,
    dialog: &CueDialog,
    field: CueField,
    (left, top, width): (f32, f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let focused: bool = dialog.focus == CueFocus::Field(field);
    let label: &str = match field {
        CueField::Value => dialog.value_label().unwrap_or("Value"),
        CueField::Delay => "Cue delay",
        CueField::Passes => "Passes",
        CueField::Apply | CueField::Cancel => "",
    };
    let label_color: [f32; 4] = if focused {
        colors::text()
    } else {
        colors::text_soft()
    };
    canvas.text_fitted(
        label,
        left,
        top + 1.6 * unit,
        TEXT_EMS * unit,
        VALUE_LEFT_UNITS * unit - 0.5 * unit,
        label_color,
    )?;
    canvas.hit(
        rect(left, top, VALUE_LEFT_UNITS * unit, ROW_HEIGHT_UNITS * unit),
        HitTarget::Cue(CueTarget::Field(field)),
    );
    let value_left: f32 = left + VALUE_LEFT_UNITS * unit;
    match field {
        CueField::Value | CueField::Delay => {
            let text_field: &TextField = if field == CueField::Value {
                &dialog.value
            } else {
                &dialog.delay
            };
            let field_box: ScreenRect = rect(value_left, top, 6.0 * unit, ROW_HEIGHT_UNITS * unit);
            draw_field_filled_when_focused(
                canvas,
                field_box,
                unit,
                text_field,
                (focused, 1.3 * unit),
            )?;
            canvas.hit(field_box, HitTarget::Cue(CueTarget::Field(field)));
            let after: &str = if field == CueField::Delay {
                "ms"
            } else {
                "0 to 127"
            };
            canvas.text_fitted(
                after,
                value_left + 7.0 * unit,
                top + 1.6 * unit,
                TEXT_EMS * unit,
                width - VALUE_LEFT_UNITS * unit - 7.0 * unit,
                colors::text_faint(),
            )
        }
        CueField::Passes => {
            let mut x: f32 = value_left;
            for (words, first_only) in [("every pass", false), ("1st repeat only", true)] {
                let chip_width: f32 = canvas.text_width(words, TEXT_EMS * unit) + 1.4 * unit;
                let chip: ScreenRect = rect(x, top, chip_width, ROW_HEIGHT_UNITS * unit);
                let chosen: bool = dialog.first_repeat_only == first_only;
                // The chosen choice is outlined; it is filled only while the
                // cursor is on the row.
                if chosen && focused {
                    canvas.fill(chip, colors::selection_fill());
                    canvas.frame(chip, 2.0, colors::focus_edge());
                } else if chosen {
                    canvas.frame(chip, 1.0, colors::border());
                }
                canvas.text_in(
                    words,
                    chip,
                    TEXT_EMS * unit,
                    if chosen {
                        colors::text()
                    } else {
                        colors::text_soft()
                    },
                )?;
                canvas.hit(chip, HitTarget::Cue(CueTarget::Passes(first_only)));
                x += chip_width + 0.4 * unit;
            }
            Ok(())
        }
        CueField::Apply | CueField::Cancel => Ok(()),
    }
}
