//! F1 Arrange Song Sections: the `song_composition` block as rows, one
//! per line of it in the order written. The song's start (key, meter and
//! tempo), its key and tempo changes, and its entries (section, plays, key,
//! meter, tempo). Every cell shown in the text colour is what the block
//! writes and can be edited; to the right, in the derived colour, are what
//! follows from it and is not typed here: each entry's bars and harmony.
//! Its dialogs (key, meter, tempo, name, new section) are drawn on top.

use composer::arrange_editor::{
    ArrangeDialog, ArrangeEditor, ArrangeTarget, ChangeLineForm, ChangeLineRow, DeleteButton,
    EntryKeyDialog, EntryKeyRow, EntryTempoDialog, EntryTempoRow, FormField, KeyChoice, KeyPlays,
    METER_PRESETS, MOST_FLATS, MOST_SHARPS, MeterChoice, NewSectionForm, TempoPlays, key_of,
    meter_text,
};
use composer::arrangement::{
    ArrangeColumn, ArrangeRow, ChangeRow, EntryRow, Origin, SectionRow, StartRow,
};
use composer::chord_symbol::note_name_text;
use composer::dynamics_edit::DynamicsRamp;
use composer::key_signature::KeySignature;
use composer::session::{
    DynamicsDialog, DynamicsRow, DynamicsTarget, MOST_BARS_OVER, MeterRow, SectionTempoRow,
    Session, TempoMarkDialog, TempoMarkRow, level_choices,
};
use composer::text_field::TextField;
use composer::timeline::{EntryView, Timeline, TimelinePlace};
use vocabulary::dynamics::DynamicLevel;
use vocabulary::key::{Key, Mode};
use vocabulary::time_signature::MeterSign;

use crate::canvas::{Align, Canvas, HitTarget, rect};
use crate::error::RenderError;
use crate::screen::{count_as_f32, key_label_of, meter_label, tempo_label, whole_count};
use crate::screen_theme as colors;
use crate::strip_layout::{ScreenRect, TEXT_CAP_HEIGHT_EMS};

/// Column starts, in units from the view's left edge.
const NUMBER_UNITS: f32 = 1.0;
const NAME_UNITS: f32 = 3.5;
const PLAYS_UNITS: f32 = 20.0;
const KEY_UNITS: f32 = 26.0;
// The key's faint source word (`current_song_key` the longest) needs room
// before the meter.
const METER_UNITS: f32 = 42.0;
const TEMPO_UNITS: f32 = 48.0;
/// Where the derived values start, past a dividing line.
const DERIVED_UNITS: f32 = 62.0;
const BARS_UNITS: f32 = 63.0;
const HARMONY_UNITS: f32 = 71.0;
const ROW_UNITS: f32 = 3.0;
const HEADING_UNITS: f32 = 2.6;
/// The Song Composition title, above the column headings.
const TITLE_UNITS: f32 = 2.6;

/// The cells' left edges and widths, in units.
fn cell_span(column: ArrangeColumn) -> (f32, f32) {
    match column {
        ArrangeColumn::Name => (NAME_UNITS - 0.5, PLAYS_UNITS - NAME_UNITS),
        ArrangeColumn::Plays => (PLAYS_UNITS - 0.5, KEY_UNITS - PLAYS_UNITS),
        ArrangeColumn::Key => (KEY_UNITS - 0.5, METER_UNITS - KEY_UNITS),
        ArrangeColumn::Meter => (METER_UNITS - 0.5, TEMPO_UNITS - METER_UNITS),
        ArrangeColumn::Tempo => (TEMPO_UNITS - 0.5, DERIVED_UNITS - TEMPO_UNITS),
    }
}

/// Draws the rows.
///
/// # Errors
///
/// When the atlas lacks a glyph.
pub fn draw(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    session: &Session,
    place: Option<TimelinePlace>,
) -> Result<(), RenderError> {
    let timeline: &Timeline = session.composition();
    let rows: Vec<ArrangeRow> = session.arrange_rows();
    let editor: &ArrangeEditor = session.arrange();
    let left: f32 = area.left_x_pixels;
    draw_column_headings(canvas, area, unit)?;
    let row_height: f32 = ROW_UNITS * unit;
    // The Song Composition title, then the column headings.
    let rows_top: f32 = area.top_y_pixels + (TITLE_UNITS + HEADING_UNITS) * unit;
    let divider_x: f32 = left + DERIVED_UNITS * unit - 0.5 * unit;
    canvas.line(
        (divider_x, area.top_y_pixels + 0.5 * unit),
        (divider_x, area.bottom_y_pixels - 0.5 * unit),
        1.0,
        colors::border(),
    );
    let visible_rows: usize = whole_count((area.bottom_y_pixels - rows_top) / row_height);
    let first_row: usize = editor.row.saturating_sub(visible_rows.saturating_sub(2));
    let mut entry_number: usize = rows[..first_row.min(rows.len())]
        .iter()
        .filter(|row: &&ArrangeRow| matches!(row, ArrangeRow::Entry(_)))
        .count();
    // The sections list starts under its own heading, which takes the
    // place of one row.
    let mut next_top: f32 = rows_top;
    let mut heading_drawn: bool = rows[..first_row.min(rows.len())]
        .iter()
        .any(|row: &ArrangeRow| !row.in_composition());
    for (index, row) in rows
        .iter()
        .enumerate()
        .skip(first_row)
        .take(visible_rows.saturating_sub(1))
    {
        if !row.in_composition() && !heading_drawn {
            heading_drawn = true;
            canvas.text(
                "Sections",
                left + NUMBER_UNITS * unit,
                next_top + 2.0 * unit,
                1.1 * unit,
                Align::Left,
                colors::text_soft(),
            )?;
            next_top += row_height;
        }
        let top: f32 = next_top;
        next_top += row_height;
        let row_area: ScreenRect = rect(
            left,
            top,
            area.right_x_pixels - left,
            row_height - 0.2 * unit,
        );
        if index == editor.row {
            canvas.fill(row_area, colors::selection_fill());
        }
        let drawn: RowPlace = RowPlace {
            area: row_area,
            unit,
        };
        match row {
            ArrangeRow::Start(start) => draw_start(canvas, &drawn, start)?,
            ArrangeRow::Change(change) => draw_change(canvas, &drawn, change)?,
            ArrangeRow::Entry(entry) => {
                entry_number += 1;
                if let Some(view) = timeline.entries.get(entry.entry_index) {
                    draw_entry(canvas, &drawn, entry_number, entry, view)?;
                    if place.is_some_and(|place| place.entry_index == entry.entry_index) {
                        canvas.frame(row_area, 2.0, colors::playhead());
                    }
                }
            }
            ArrangeRow::Section(section) => draw_section(canvas, &drawn, section)?,
        }
        for column in row.columns() {
            let (start_units, width_units) = cell_span(*column);
            let cell: ScreenRect = rect(
                left + start_units * unit,
                top,
                width_units * unit,
                row_height - 0.2 * unit,
            );
            if index == editor.row && *column == editor.column {
                canvas.frame(cell, 2.0, colors::focus_edge());
            }
            canvas.hit(
                cell,
                HitTarget::Arrange(ArrangeTarget::Cell {
                    row: index,
                    column: *column,
                }),
            );
        }
    }
    let below: usize = rows
        .len()
        .saturating_sub(first_row + visible_rows.saturating_sub(1));
    draw_rows_out_of_sight(canvas, area, unit, (first_row, below))
}

/// The rows out of sight, said where they are, so none is hidden unseen.
fn draw_rows_out_of_sight(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    (above, below): (usize, usize),
) -> Result<(), RenderError> {
    for (count, baseline, place) in [
        (above, area.top_y_pixels + 1.9 * unit, "above"),
        (below, area.bottom_y_pixels - 0.6 * unit, "below"),
    ] {
        if count > 0 {
            let rows_word: &str = if count == 1 { "row" } else { "rows" };
            canvas.text(
                &format!("{count} more {rows_word} {place}   Up/Down scrolls"),
                area.right_x_pixels - unit,
                baseline,
                1.0 * unit,
                Align::Right,
                colors::text_soft(),
            )?;
        }
    }
    Ok(())
}

/// The song's start: its key, meter and tempo.
fn draw_start(
    canvas: &mut Canvas<'_>,
    drawn: &RowPlace,
    start: &StartRow,
) -> Result<(), RenderError> {
    draw_label(canvas, drawn, "Song starts in", colors::text_soft())?;
    draw_key_cell(
        canvas,
        drawn,
        start
            .key_words
            .as_deref()
            .and_then(composer::arrange_editor::key_from_words),
        None,
    )?;
    draw_cell_text(
        canvas,
        drawn,
        ArrangeColumn::Meter,
        start.meter_words.as_deref().unwrap_or("?"),
        colors::text(),
    )?;
    draw_cell_text(
        canvas,
        drawn,
        ArrangeColumn::Tempo,
        &tempo_number(start.tempo_words.as_deref()),
        colors::text(),
    )?;
    Ok(())
}

/// A key or tempo change line: what it changes, or "same".
fn draw_change(
    canvas: &mut Canvas<'_>,
    drawn: &RowPlace,
    change: &ChangeRow,
) -> Result<(), RenderError> {
    draw_label(canvas, drawn, "From here on", colors::text_soft())?;
    match change
        .key_words
        .as_deref()
        .and_then(composer::arrange_editor::key_from_words)
    {
        Some(key) => draw_key_cell(canvas, drawn, Some(key), None)?,
        None => draw_cell_text(
            canvas,
            drawn,
            ArrangeColumn::Key,
            "same key",
            colors::text_faint(),
        )?,
    }
    match change.tempo_words.as_deref() {
        Some(words) => draw_cell_text(
            canvas,
            drawn,
            ArrangeColumn::Tempo,
            &tempo_number(Some(words)),
            colors::text(),
        )?,
        None => draw_cell_text(
            canvas,
            drawn,
            ArrangeColumn::Tempo,
            "same tempo",
            colors::text_faint(),
        )?,
    }
    Ok(())
}

/// The column headings over the rows.
fn draw_column_headings(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
) -> Result<(), RenderError> {
    canvas.text(
        "Song Composition",
        area.left_x_pixels + NUMBER_UNITS * unit,
        area.top_y_pixels + 1.9 * unit,
        1.2 * unit,
        Align::Left,
        colors::text_soft(),
    )?;
    let heading_baseline: f32 = area.top_y_pixels + (TITLE_UNITS + 1.8) * unit;
    for (column, title, color) in [
        (NUMBER_UNITS, "#", colors::text_faint()),
        (NAME_UNITS, "Entries", colors::text_faint()),
        (PLAYS_UNITS, "Plays", colors::text_faint()),
        (KEY_UNITS, "Key", colors::text_faint()),
        (METER_UNITS, "Meter", colors::text_faint()),
        (TEMPO_UNITS, "Beats/min", colors::text_faint()),
        (BARS_UNITS, "Bars", colors::derived_note()),
        (HARMONY_UNITS, "Harmony (derived)", colors::derived_note()),
    ] {
        canvas.text(
            title,
            area.left_x_pixels + column * unit,
            heading_baseline,
            1.05 * unit,
            Align::Left,
            color,
        )?;
    }
    Ok(())
}

/// A row of the sections list: the section's own name, key, meter and
/// tempo as written, then, in the derived colour, its bars, whether it is
/// the count-in, and how many entries play it.
fn draw_section(
    canvas: &mut Canvas<'_>,
    drawn: &RowPlace,
    section: &SectionRow,
) -> Result<(), RenderError> {
    draw_label(canvas, drawn, &section.section_name, colors::text())?;
    draw_key_cell(
        canvas,
        drawn,
        section
            .key_words
            .as_deref()
            .and_then(composer::arrange_editor::key_from_words),
        None,
    )?;
    match section.meter_words.as_deref() {
        Some(words) => draw_cell_text(canvas, drawn, ArrangeColumn::Meter, words, colors::text())?,
        None => draw_cell_text(
            canvas,
            drawn,
            ArrangeColumn::Meter,
            "meter line",
            colors::text_faint(),
        )?,
    }
    match section.tempo_words.as_deref() {
        Some(words) => draw_cell_text(
            canvas,
            drawn,
            ArrangeColumn::Tempo,
            &tempo_number(Some(words)),
            colors::text(),
        )?,
        None => draw_cell_text(
            canvas,
            drawn,
            ArrangeColumn::Tempo,
            "none",
            colors::text_faint(),
        )?,
    }
    if let Some(bars) = section.bar_count {
        canvas.text(
            &format!("{bars}"),
            drawn.x(BARS_UNITS),
            drawn.baseline(),
            1.2 * drawn.unit,
            Align::Left,
            colors::derived_note(),
        )?;
    }
    let played: String = match section.entry_count {
        0 => String::from("no entry plays it"),
        1 => String::from("1 entry plays it"),
        many => format!("{many} entries play it"),
    };
    let words: String = if section.count_in {
        format!("count-in   {played}")
    } else {
        played
    };
    canvas.text(
        &words,
        drawn.x(HARMONY_UNITS),
        drawn.baseline(),
        1.1 * drawn.unit,
        Align::Left,
        colors::derived_note(),
    )?;
    Ok(())
}

/// Where a row is drawn.
struct RowPlace {
    area: ScreenRect,
    unit: f32,
}

impl RowPlace {
    fn baseline(&self) -> f32 {
        self.area.top_y_pixels + 1.9 * self.unit
    }

    fn x(&self, column_units: f32) -> f32 {
        self.area.left_x_pixels + column_units * self.unit
    }
}

fn draw_label(
    canvas: &mut Canvas<'_>,
    row: &RowPlace,
    text: &str,
    color: [f32; 4],
) -> Result<(), RenderError> {
    canvas.text_fitted(
        text,
        row.x(NAME_UNITS),
        row.baseline(),
        1.2 * row.unit,
        (PLAYS_UNITS - NAME_UNITS - 0.5) * row.unit,
        color,
    )
}

fn column_units(column: ArrangeColumn) -> f32 {
    match column {
        ArrangeColumn::Name => NAME_UNITS,
        ArrangeColumn::Plays => PLAYS_UNITS,
        ArrangeColumn::Key => KEY_UNITS,
        ArrangeColumn::Meter => METER_UNITS,
        ArrangeColumn::Tempo => TEMPO_UNITS,
    }
}

fn draw_cell_text(
    canvas: &mut Canvas<'_>,
    row: &RowPlace,
    column: ArrangeColumn,
    text: &str,
    color: [f32; 4],
) -> Result<(), RenderError> {
    let (_, width_units) = cell_span(column);
    canvas.text_fitted(
        text,
        row.x(column_units(column)),
        row.baseline(),
        1.2 * row.unit,
        (width_units - 1.0) * row.unit,
        color,
    )
}

/// The cell's text, giving its width so a faint word can follow it.
fn draw_cell_width(
    canvas: &mut Canvas<'_>,
    row: &RowPlace,
    column: ArrangeColumn,
    text: &str,
    color: [f32; 4],
) -> Result<f32, RenderError> {
    canvas.text(
        text,
        row.x(column_units(column)),
        row.baseline(),
        1.2 * row.unit,
        Align::Left,
        color,
    )
}

/// The key in its colour chip, with where it comes from in faint words.
fn draw_key_cell(
    canvas: &mut Canvas<'_>,
    row: &RowPlace,
    key: Option<Key>,
    origin: Option<&str>,
) -> Result<(), RenderError> {
    let Some(key) = key else {
        return draw_cell_text(
            canvas,
            row,
            ArrangeColumn::Key,
            "no key",
            colors::text_faint(),
        );
    };
    let unit: f32 = row.unit;
    let label: String = key_label_of(key);
    let em: f32 = 1.15 * unit;
    let chip: ScreenRect = rect(
        row.x(KEY_UNITS) - 0.3 * unit,
        row.area.top_y_pixels + 0.4 * unit,
        canvas.text_width(&label, em) + 1.0 * unit,
        2.0 * unit,
    );
    canvas.fill(chip, key_chip_color(key));
    canvas.text(
        &label,
        chip.left_x_pixels + 0.5 * unit,
        row.baseline(),
        em,
        Align::Left,
        colors::text(),
    )?;
    if let Some(origin) = origin {
        canvas.text(
            origin,
            chip.right_x_pixels + 0.5 * unit,
            row.baseline(),
            0.95 * unit,
            Align::Left,
            colors::text_faint(),
        )?;
    }
    Ok(())
}

fn key_chip_color(key: Key) -> [f32; 4] {
    colors::key_hue(KeySignature::of(key).fifths(), key.mode() == Mode::Minor)
}

/// `100` from `100 beats/min`; other units as written.
fn tempo_number(words: Option<&str>) -> String {
    match words {
        Some(words) => words
            .strip_suffix(" beats/min")
            .unwrap_or(words)
            .to_string(),
        None => String::from("?"),
    }
}

/// Where an entry's key or tempo comes from, in faint words: `entry`,
/// `section`, or the song's (`current_song_key`, `current_song_tempo`),
/// so every value says where it comes from (Song Notation, Q41).
fn origin_words(origin: Origin, song_words: &'static str) -> &'static str {
    match origin {
        Origin::Entry => "entry",
        Origin::Section => "section",
        Origin::Composition => song_words,
    }
}

fn draw_entry(
    canvas: &mut Canvas<'_>,
    row: &RowPlace,
    number: usize,
    entry: &EntryRow,
    view: &EntryView,
) -> Result<(), RenderError> {
    let unit: f32 = row.unit;
    let color: [f32; 4] = if view.muted {
        colors::text_faint()
    } else {
        colors::text()
    };
    canvas.text(
        &format!("{number}"),
        row.x(NUMBER_UNITS),
        row.baseline(),
        1.2 * unit,
        Align::Left,
        colors::text_soft(),
    )?;
    let name: String = if view.count_in {
        format!("{} (count-in)", entry.section_name)
    } else {
        entry.section_name.clone()
    };
    draw_cell_text(canvas, row, ArrangeColumn::Name, &name, color)?;
    let plays: String = if view.muted {
        String::from("left out")
    } else {
        format!("x{}", view.repeat_count)
    };
    draw_cell_text(canvas, row, ArrangeColumn::Plays, &plays, color)?;
    if view.muted && view.bars.is_empty() {
        return Ok(());
    }
    draw_key_cell(
        canvas,
        row,
        view.key,
        Some(origin_words(entry.key_origin, "current_song_key")),
    )?;
    // A meter F1 may not change (the section has music) is drawn softer.
    let meter_color: [f32; 4] = if entry.meter_editable {
        color
    } else {
        colors::text_soft()
    };
    draw_cell_text(
        canvas,
        row,
        ArrangeColumn::Meter,
        &meter_label(view),
        meter_color,
    )?;
    let tempo_width: f32 =
        draw_cell_width(canvas, row, ArrangeColumn::Tempo, &tempo_label(view), color)?;
    canvas.text(
        origin_words(entry.tempo_origin, "current_song_tempo"),
        row.x(TEMPO_UNITS) + tempo_width + 0.8 * unit,
        row.baseline(),
        0.95 * unit,
        Align::Left,
        colors::text_faint(),
    )?;
    // Derived: what follows from the section, not typed here.
    let bars: String = if view.repeat_count > 1 {
        format!("{} x{}", view.bar_count(), view.repeat_count)
    } else {
        format!("{}", view.bar_count())
    };
    canvas.text(
        &bars,
        row.x(BARS_UNITS),
        row.baseline(),
        1.15 * unit,
        Align::Left,
        colors::derived_note(),
    )?;
    let harmony_width: f32 = row.area.right_x_pixels - row.x(HARMONY_UNITS) - unit;
    canvas.text_fitted(
        &harmony_summary(view),
        row.x(HARMONY_UNITS),
        row.baseline(),
        1.15 * unit,
        harmony_width,
        colors::derived_note(),
    )?;
    Ok(())
}

/// The entry's chords bar by bar, the numeral first and the chord in the
/// entry's key after it: `| I (G) | V7 (D7) |`.
#[must_use]
pub fn harmony_summary(entry: &EntryView) -> String {
    let bars: Vec<String> = entry
        .bars
        .iter()
        .map(|bar| {
            let chords: Vec<String> = bar
                .chords
                .iter()
                .map(|chord| format!("{} ({})", chord.numeral, chord.symbol))
                .collect();
            if chords.is_empty() {
                String::from("-")
            } else {
                chords.join(" ")
            }
        })
        .collect();
    if bars.is_empty() {
        String::new()
    } else {
        format!("| {} |", bars.join(" | "))
    }
}

// ---- Dialogs ---------------------------------------------------------------

/// Draws F1's open dialog, if any, over the main view.
///
/// # Errors
///
/// When the atlas lacks a glyph.
pub fn draw_dialog(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    session: &Session,
) -> Result<(), RenderError> {
    let Some(dialog) = session.arrange().dialog.as_ref() else {
        return Ok(());
    };
    let (title, hint, height_units): (String, &str, f32) = dialog_words(dialog);
    let width: f32 = (70.0 * unit).min(area.right_x_pixels - area.left_x_pixels - 2.0 * unit);
    let height: f32 = height_units * unit;
    let panel: ScreenRect = rect(
        f32::midpoint(area.left_x_pixels, area.right_x_pixels) - width / 2.0,
        area.top_y_pixels + 3.0 * unit,
        width,
        height,
    );
    canvas.fill(panel, colors::panel_raised());
    canvas.frame(panel, 2.0, colors::focus_edge());
    // The panel takes clicks, so a click inside it misses the rows below.
    canvas.hit(panel, HitTarget::Arrange(ArrangeTarget::Panel));
    let left: f32 = panel.left_x_pixels + 1.5 * unit;
    let inner_width: f32 = width - 3.0 * unit;
    canvas.text(
        &title,
        left,
        panel.top_y_pixels + 2.2 * unit,
        1.35 * unit,
        Align::Left,
        colors::text(),
    )?;
    let body_top: f32 = panel.top_y_pixels + 3.5 * unit;
    draw_dialog_body(canvas, dialog, left, body_top, inner_width, unit)?;
    // OK and Cancel along the bottom, with the keys above them.
    let buttons_top: f32 = panel.bottom_y_pixels - 3.2 * unit;
    canvas.text_fitted(
        hint,
        left,
        buttons_top - 0.8 * unit,
        1.0 * unit,
        inner_width,
        colors::text_soft(),
    )?;
    draw_dialog_buttons(canvas, dialog, (left, buttons_top), unit)
}

/// A dialog's buttons along its bottom: OK (or its own word) and Cancel.
fn draw_dialog_buttons(
    canvas: &mut Canvas<'_>,
    dialog: &ArrangeDialog,
    (left, buttons_top): (f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    // In the entry key and tempo dialogs and the change-line form the
    // arrows reach Accept and Cancel too: the one with the cursor is framed.
    let button_focus: Option<[bool; 2]> = match dialog {
        ArrangeDialog::EntryKey(entry_key) => Some([
            entry_key.focus == EntryKeyRow::Accept,
            entry_key.focus == EntryKeyRow::Cancel,
        ]),
        ArrangeDialog::EntryTempo(entry_tempo) => Some([
            entry_tempo.focus == EntryTempoRow::Accept,
            entry_tempo.focus == EntryTempoRow::Cancel,
        ]),
        ArrangeDialog::NewChange(form) => Some([
            form.focus == ChangeLineRow::Accept,
            form.focus == ChangeLineRow::Cancel,
        ]),
        ArrangeDialog::NewSection(form) => Some([
            form.field == FormField::Accept,
            form.field == FormField::Cancel,
        ]),
        ArrangeDialog::ConfirmDeleteSection { button, .. } => Some([
            *button == DeleteButton::Delete,
            *button == DeleteButton::Cancel,
        ]),
        _ => None,
    };
    if let Some(focused) = button_focus {
        let buttons: [(&str, ArrangeTarget, f32); 2] = [
            (
                // The delete question names what its first button does.
                if matches!(dialog, ArrangeDialog::ConfirmDeleteSection { .. }) {
                    "Delete"
                } else {
                    "Accept"
                },
                ArrangeTarget::Confirm,
                0.0,
            ),
            ("Cancel", ArrangeTarget::Cancel, 11.0),
        ];
        for ((label, target, offset_units), has_focus) in buttons.into_iter().zip(focused) {
            let area: ScreenRect = rect(
                left + offset_units * unit,
                buttons_top,
                10.0 * unit,
                2.4 * unit,
            );
            dialog_button(
                canvas,
                area,
                label,
                unit,
                target == ArrangeTarget::Confirm,
                HitTarget::Arrange(target),
            )?;
            if has_focus {
                canvas.frame(area, 2.0, colors::focus_edge());
            }
        }
        return Ok(());
    }
    let ok_label: &str = match dialog {
        ArrangeDialog::AddEntry { .. } => "Add",
        ArrangeDialog::CopySection { .. } => "Copy",
        _ => "OK",
    };
    dialog_button(
        canvas,
        rect(left, buttons_top, 10.0 * unit, 2.4 * unit),
        ok_label,
        unit,
        true,
        HitTarget::Arrange(ArrangeTarget::Confirm),
    )?;
    dialog_button(
        canvas,
        rect(left + 11.0 * unit, buttons_top, 10.0 * unit, 2.4 * unit),
        "Cancel",
        unit,
        false,
        HitTarget::Arrange(ArrangeTarget::Cancel),
    )?;
    Ok(())
}

/// What a dialog holds between its title and its buttons.
fn draw_dialog_body(
    canvas: &mut Canvas<'_>,
    dialog: &ArrangeDialog,
    left: f32,
    body_top: f32,
    inner_width: f32,
    unit: f32,
) -> Result<(), RenderError> {
    match dialog {
        ArrangeDialog::EntryTempo(entry_tempo) => {
            draw_entry_tempo_body(canvas, (left, body_top, inner_width), unit, entry_tempo)?;
        }
        ArrangeDialog::NewChange(form) => {
            draw_change_line_body(canvas, (left, body_top, inner_width), unit, form)?;
        }
        ArrangeDialog::Rename { field, .. }
        | ArrangeDialog::CopySection { field, .. }
        | ArrangeDialog::Tempo { field, .. } => {
            draw_field(
                canvas,
                rect(left, body_top, 30.0 * unit, 2.8 * unit),
                unit,
                field,
                true,
            )?;
        }
        ArrangeDialog::EntryKey(entry_key) => {
            draw_entry_key_body(canvas, (left, body_top, inner_width), unit, entry_key)?;
        }
        ArrangeDialog::Key {
            choice, can_clear, ..
        } => {
            draw_key_grid(canvas, left, body_top, inner_width, unit, Some(*choice))?;
            if *can_clear {
                dialog_button(
                    canvas,
                    rect(left, body_top + 5.6 * unit, 26.0 * unit, 2.4 * unit),
                    "No key on this line",
                    unit,
                    false,
                    HitTarget::Arrange(ArrangeTarget::NoKey),
                )?;
            }
        }
        ArrangeDialog::Meter { choice, .. } => {
            draw_meter_choice(canvas, left, body_top, inner_width, unit, *choice, true)?;
        }
        ArrangeDialog::AddEntry { names, chosen, .. } => {
            // The change first, then the sections: choice 0, 1, 2, …
            let choices: Vec<&str> = std::iter::once("Key or Tempo change")
                .chain(names.iter().map(String::as_str))
                .collect();
            for (index, name) in choices.into_iter().enumerate().take(13) {
                let line: ScreenRect = rect(
                    left,
                    body_top + count_as_f32(index) * 2.2 * unit,
                    inner_width,
                    2.0 * unit,
                );
                if index == *chosen {
                    canvas.fill(line, colors::selection_fill());
                    canvas.frame(line, 1.0, colors::selection_edge());
                }
                canvas.text(
                    name,
                    line.left_x_pixels + 0.6 * unit,
                    line.top_y_pixels + 1.45 * unit,
                    1.2 * unit,
                    Align::Left,
                    colors::text(),
                )?;
                canvas.hit(
                    line,
                    HitTarget::Arrange(ArrangeTarget::SectionChoice(index)),
                );
            }
        }
        ArrangeDialog::NewSection(form) => {
            draw_new_section(canvas, left, body_top, inner_width, unit, form)?;
        }
        ArrangeDialog::ConfirmDeleteSection {
            section_name,
            entry_count,
            ..
        } => draw_delete_question(
            canvas,
            (left, body_top, inner_width),
            unit,
            section_name,
            *entry_count,
        )?,
    }
    Ok(())
}

/// The change-line form (E, Key or Tempo change): the Key line, chosen in
/// the key grid below it, and the Tempo, typed in place.
fn draw_change_line_body(
    canvas: &mut Canvas<'_>,
    (left, body_top, inner_width): (f32, f32, f32),
    unit: f32,
    form: &ChangeLineForm,
) -> Result<(), RenderError> {
    let row_height: f32 = 2.4 * unit;
    let row_step: f32 = 2.8 * unit;
    let value_left: f32 = left + ENTRY_KEY_VALUE_UNITS * unit;
    let choosing: bool = form.grid.is_some();

    let key_row: ScreenRect = rect(left, body_top, inner_width, row_height);
    let (key_words, key_color): (String, [f32; 4]) = match form.key {
        Some(key) => (key.to_string(), colors::text()),
        None => (String::from("None"), colors::text_soft()),
    };
    draw_entry_key_line(
        canvas,
        (key_row, value_left, unit),
        ("Key:", &key_words, key_color),
        (form.focus == ChangeLineRow::Key, choosing),
        ArrangeTarget::ChangeLineField(ChangeLineRow::Key),
    )?;

    let tempo_row: ScreenRect = rect(left, body_top + row_step, inner_width, row_height);
    draw_entry_key_label(canvas, tempo_row, unit, "Tempo:", colors::text())?;
    draw_field(
        canvas,
        rect(value_left, tempo_row.top_y_pixels, 12.0 * unit, row_height),
        unit,
        &form.tempo,
        form.focus == ChangeLineRow::Tempo,
    )?;
    canvas.text(
        "beats/min",
        value_left + 13.0 * unit,
        tempo_row.top_y_pixels + 1.65 * unit,
        1.1 * unit,
        Align::Left,
        colors::text_soft(),
    )?;
    canvas.hit(
        tempo_row,
        HitTarget::Arrange(ArrangeTarget::ChangeLineField(ChangeLineRow::Tempo)),
    );

    // The key grid, always in view: grey and unmarked until a key is being
    // chosen, then in colour.
    let grid_place: (f32, f32, f32) = (left, body_top + 2.0 * row_step + 0.6 * unit, inner_width);
    match form.grid {
        Some(choice) => {
            draw_key_grid_as(canvas, grid_place, unit, Some(choice), KeyGridLook::Colored)
        }
        None => draw_key_grid_as(canvas, grid_place, unit, None, KeyGridLook::Grey),
    }
}

/// One radio button of a group.
struct RadioButton<'a> {
    words: &'a str,
    /// The dot: the one selected.
    selected: bool,
    /// The focus frame: where ← → have moved; Space selects it.
    cursor: bool,
    /// Faint and passed over when it cannot be chosen.
    open: bool,
    target: ArrangeTarget,
}

/// A radio button group on one line: each button a ring with its words,
/// the selected one with a dot in its ring.
fn draw_radio_group(
    canvas: &mut Canvas<'_>,
    (left, top, row_height): (f32, f32, f32),
    unit: f32,
    buttons: &[RadioButton<'_>],
) -> Result<(), RenderError> {
    let mut button_left: f32 = left;
    for button in buttons {
        let width: f32 = canvas.text_width(button.words, 1.2 * unit) + 3.6 * unit;
        let area: ScreenRect = rect(button_left, top, width, row_height);
        let color: [f32; 4] = if button.open {
            colors::text()
        } else {
            colors::text_faint()
        };
        if button.cursor {
            canvas.frame(area, 2.0, colors::focus_edge());
        }
        draw_radio_button(
            canvas,
            (
                area.left_x_pixels + 1.3 * unit,
                f32::midpoint(area.top_y_pixels, area.bottom_y_pixels),
            ),
            0.65 * unit,
            button.selected,
            color,
        );
        canvas.text(
            button.words,
            area.left_x_pixels + 2.5 * unit,
            area.top_y_pixels + 1.65 * unit,
            1.2 * unit,
            Align::Left,
            color,
        )?;
        canvas.hit(area, HitTarget::Arrange(button.target));
        button_left += width + 1.0 * unit;
    }
    Ok(())
}

/// An entry's tempo dialog: the Plays radio group, the Entry Tempo and
/// Section Tempo fields, and the current song tempo in lighter grey (shown,
/// never edited).
fn draw_entry_tempo_body(
    canvas: &mut Canvas<'_>,
    (left, body_top, inner_width): (f32, f32, f32),
    unit: f32,
    dialog: &EntryTempoDialog,
) -> Result<(), RenderError> {
    let row_height: f32 = 2.4 * unit;
    let row_step: f32 = 2.8 * unit;
    let value_left: f32 = left + ENTRY_KEY_VALUE_UNITS * unit;

    let plays_row: ScreenRect = rect(left, body_top, inner_width, row_height);
    draw_entry_key_label(canvas, plays_row, unit, "Plays:", colors::text())?;
    let section_open: bool = !dialog.section_tempo.text().trim().is_empty();
    let buttons: Vec<RadioButton<'_>> = [
        TempoPlays::Entry,
        TempoPlays::Section,
        TempoPlays::CurrentSongTempo,
    ]
    .into_iter()
    .map(|plays: TempoPlays| RadioButton {
        words: plays.word(),
        selected: plays == dialog.plays,
        cursor: dialog.focus == EntryTempoRow::Plays && plays == dialog.plays_cursor,
        open: plays != TempoPlays::Section || section_open,
        target: ArrangeTarget::TempoPlays(plays),
    })
    .collect();
    draw_radio_group(canvas, (value_left, body_top, row_height), unit, &buttons)?;

    // The two tempo fields, typed in place; empty is none.
    let fields: [(&str, &TextField, EntryTempoRow); 2] = [
        (
            "Entry Tempo:",
            &dialog.entry_tempo,
            EntryTempoRow::EntryTempo,
        ),
        (
            "Section Tempo:",
            &dialog.section_tempo,
            EntryTempoRow::SectionTempo,
        ),
    ];
    for (index, (label, field, row)) in fields.into_iter().enumerate() {
        let line: ScreenRect = rect(
            left,
            body_top + count_as_f32(index + 1) * row_step,
            inner_width,
            row_height,
        );
        draw_entry_key_label(canvas, line, unit, label, colors::text())?;
        draw_field(
            canvas,
            rect(value_left, line.top_y_pixels, 12.0 * unit, row_height),
            unit,
            field,
            dialog.focus == row,
        )?;
        canvas.text(
            "beats/min",
            value_left + 13.0 * unit,
            line.top_y_pixels + 1.65 * unit,
            1.1 * unit,
            Align::Left,
            colors::text_soft(),
        )?;
        canvas.hit(line, HitTarget::Arrange(ArrangeTarget::TempoField(row)));
    }

    // current_song_tempo: shown in lighter grey; the cursor never stops
    // here.
    let song_row: ScreenRect = rect(left, body_top + 3.0 * row_step, inner_width, row_height);
    draw_entry_key_label(
        canvas,
        song_row,
        unit,
        "current_song_tempo:",
        colors::text_faint(),
    )?;
    if let Some(words) = &dialog.current_song_tempo {
        canvas.text(
            words,
            value_left + 0.8 * unit,
            song_row.top_y_pixels + 1.65 * unit,
            1.2 * unit,
            Align::Left,
            colors::text_faint(),
        )?;
    }
    Ok(())
}

/// Where the value of an entry key dialog's row starts, in units from the
/// dialog's left edge, past its label.
const ENTRY_KEY_VALUE_UNITS: f32 = 14.0;

/// An entry's key dialog: the Plays radio group, the Entry Key and Section
/// Key lines, the current song key in lighter grey (shown, never edited),
/// and the key grid.
fn draw_entry_key_body(
    canvas: &mut Canvas<'_>,
    (left, body_top, inner_width): (f32, f32, f32),
    unit: f32,
    dialog: &EntryKeyDialog,
) -> Result<(), RenderError> {
    let row_height: f32 = 2.4 * unit;
    let row_step: f32 = 2.8 * unit;
    let value_left: f32 = left + ENTRY_KEY_VALUE_UNITS * unit;
    let choosing: bool = dialog.grid.is_some();

    // Plays: a radio button group.
    let plays_row: ScreenRect = rect(left, body_top, inner_width, row_height);
    draw_entry_key_label(canvas, plays_row, unit, "Plays:", colors::text())?;
    let buttons: Vec<RadioButton<'_>> =
        [KeyPlays::Entry, KeyPlays::Section, KeyPlays::CurrentSongKey]
            .into_iter()
            .map(|plays: KeyPlays| RadioButton {
                words: plays.word(),
                selected: plays == dialog.plays,
                cursor: dialog.focus == EntryKeyRow::Plays && plays == dialog.plays_cursor,
                open: plays != KeyPlays::Section || dialog.section_key.is_some(),
                target: ArrangeTarget::KeyPlays(plays),
            })
            .collect();
    draw_radio_group(canvas, (value_left, body_top, row_height), unit, &buttons)?;

    // Entry Key: the entry's own, or none selected.
    let entry_row: ScreenRect = rect(left, body_top + row_step, inner_width, row_height);
    let (entry_words, entry_color): (String, [f32; 4]) = match dialog.entry_key {
        Some(key) => (key.to_string(), colors::text()),
        None => (String::from("None selected"), colors::text_soft()),
    };
    draw_entry_key_line(
        canvas,
        (entry_row, value_left, unit),
        ("Entry Key:", &entry_words, entry_color),
        (dialog.focus == EntryKeyRow::EntryKey, choosing),
        ArrangeTarget::EntryKeyRow,
    )?;

    // Section Key: the section's own; the count-in has none.
    let section_row: ScreenRect = rect(left, body_top + 2.0 * row_step, inner_width, row_height);
    let (section_words, section_color): (String, [f32; 4]) = match dialog.section_key {
        Some(key) => (key.to_string(), colors::text()),
        None => (String::from("none (count-in)"), colors::text_faint()),
    };
    draw_entry_key_line(
        canvas,
        (section_row, value_left, unit),
        ("Section Key:", &section_words, section_color),
        (dialog.focus == EntryKeyRow::SectionKey, choosing),
        ArrangeTarget::SectionKeyRow,
    )?;

    // current_song_key: shown in lighter grey; the cursor never stops here.
    let song_row: ScreenRect = rect(left, body_top + 3.0 * row_step, inner_width, row_height);
    draw_entry_key_label(
        canvas,
        song_row,
        unit,
        "current_song_key:",
        colors::text_faint(),
    )?;
    if let Some(key) = dialog.current_song_key {
        canvas.text(
            &key.to_string(),
            value_left + 0.8 * unit,
            song_row.top_y_pixels + 1.65 * unit,
            1.2 * unit,
            Align::Left,
            colors::text_faint(),
        )?;
    }

    // Every key is always in view: grey and unmarked until a key is being
    // chosen (the lines above already say each key), then in colour.
    let grid_place: (f32, f32, f32) = (left, body_top + 4.0 * row_step + 0.6 * unit, inner_width);
    match dialog.grid {
        Some(choice) => {
            draw_key_grid_as(canvas, grid_place, unit, Some(choice), KeyGridLook::Colored)?;
        }
        None => draw_key_grid_as(canvas, grid_place, unit, None, KeyGridLook::Grey)?,
    }
    Ok(())
}

/// A radio button: a ring, with a dot in it when selected. The canvas
/// draws only straight lines, so the ring is a polygon of short segments
/// and the dot a few rings packed together.
fn draw_radio_button(
    canvas: &mut Canvas<'_>,
    (center_x, center_y): (f32, f32),
    radius_pixels: f32,
    selected: bool,
    color: [f32; 4],
) {
    let ring = |canvas: &mut Canvas<'_>, radius: f32, thickness: f32| {
        const SEGMENTS: u8 = 24;
        for segment in 0..SEGMENTS {
            // radians = (segment ÷ segments) × 2π
            let angle = |index: u8| -> f32 {
                f32::from(index) / f32::from(SEGMENTS) * std::f32::consts::TAU
            };
            let (start, end): (f32, f32) = (angle(segment), angle(segment + 1));
            canvas.line(
                (
                    center_x + radius * start.cos(),
                    center_y + radius * start.sin(),
                ),
                (center_x + radius * end.cos(), center_y + radius * end.sin()),
                thickness,
                color,
            );
        }
    };
    ring(canvas, radius_pixels, 1.5);
    if selected {
        // Small enough to leave a clear gap inside the ring; filled with
        // one horizontal stroke per pixel row, each as wide as the disc is
        // at that height: half width = √(r² − y²), in pixels.
        let dot_radius: f32 = radius_pixels * 0.45;
        let mut offset_y: f32 = -dot_radius;
        while offset_y <= dot_radius {
            let half_width: f32 = (dot_radius * dot_radius - offset_y * offset_y).sqrt();
            canvas.line(
                (center_x - half_width, center_y + offset_y),
                (center_x + half_width, center_y + offset_y),
                1.2,
                color,
            );
            offset_y += 1.0;
        }
    }
}

/// The frame of the line the cursor is on: strong while the line takes the
/// keys, faint while the key grid opened from it does.
fn draw_entry_key_focus(canvas: &mut Canvas<'_>, row: ScreenRect, focused: bool, choosing: bool) {
    if focused && choosing {
        canvas.frame(row, 1.0, colors::selection_edge());
    } else if focused {
        canvas.frame(row, 2.0, colors::focus_edge());
    }
}

/// A key line of an entry's key dialog: its label, its key, and its frame
/// when the cursor is on it.
fn draw_entry_key_line(
    canvas: &mut Canvas<'_>,
    (row, value_left, unit): (ScreenRect, f32, f32),
    (label, words, color): (&str, &str, [f32; 4]),
    (focused, choosing): (bool, bool),
    target: ArrangeTarget,
) -> Result<(), RenderError> {
    draw_entry_key_focus(canvas, row, focused, choosing);
    draw_entry_key_label(canvas, row, unit, label, colors::text())?;
    canvas.text(
        words,
        value_left + 0.8 * unit,
        row.top_y_pixels + 1.65 * unit,
        1.2 * unit,
        Align::Left,
        color,
    )?;
    canvas.hit(row, HitTarget::Arrange(target));
    Ok(())
}

fn draw_entry_key_label(
    canvas: &mut Canvas<'_>,
    row: ScreenRect,
    unit: f32,
    label: &str,
    color: [f32; 4],
) -> Result<(), RenderError> {
    canvas.text(
        label,
        row.left_x_pixels + 0.6 * unit,
        row.top_y_pixels + 1.65 * unit,
        1.2 * unit,
        Align::Left,
        color,
    )?;
    Ok(())
}

/// The question before a section is deleted: what goes with it.
fn draw_delete_question(
    canvas: &mut Canvas<'_>,
    (left, body_top, inner_width): (f32, f32, f32),
    unit: f32,
    section_name: &str,
    entry_count: usize,
) -> Result<(), RenderError> {
    let entries: String = match entry_count {
        0 => String::from("No entry plays it."),
        1 => String::from("The one entry that plays it goes too."),
        many => format!("The {many} entries that play it go too."),
    };
    // Two lines, a full line apart, so neither crowds the other.
    canvas.text_fitted(
        &format!("Delete section \"{section_name}\" and its music?"),
        left,
        body_top + 1.9 * unit,
        1.2 * unit,
        inner_width,
        colors::text(),
    )?;
    canvas.text_fitted(
        &entries,
        left,
        body_top + 4.6 * unit,
        1.2 * unit,
        inner_width,
        colors::text_soft(),
    )?;
    Ok(())
}

/// A dialog's title, the keys it takes, and its height in units.
fn dialog_words(dialog: &ArrangeDialog) -> (String, &'static str, f32) {
    match dialog {
        ArrangeDialog::CopySection { section_name, .. } => (
            format!("Copy section {section_name} as"),
            "Type the new name   Enter copies   Esc cancels",
            12.0,
        ),
        ArrangeDialog::Rename { section_name, .. } => (
            format!("Rename section \"{section_name}\" (every entry follows)"),
            "Enter renames   Esc cancels",
            12.0,
        ),
        ArrangeDialog::EntryTempo(entry_tempo) => (
            format!("Tempo for entry {}", entry_tempo.section_name),
            if matches!(
                entry_tempo.focus,
                EntryTempoRow::EntryTempo | EntryTempoRow::SectionTempo
            ) {
                "Type the tempo, e.g. 112.5   + - change it by 1   Empty is none   Up/Down move   Esc cancels"
            } else {
                "Up/Down move   Left/Right and Space choose Plays   Esc cancels"
            },
            // Four lines and a clear line above the keys hint.
            21.0,
        ),
        ArrangeDialog::Tempo { .. } => (
            String::from("Tempo in beats/min"),
            "Type a number such as 112.5   + and - change it by 1   Enter sets it   Esc cancels",
            12.0,
        ),
        ArrangeDialog::EntryKey(entry_key) => (
            format!("Key for entry {}", entry_key.section_name),
            if entry_key.grid.is_some() {
                "Arrows move   Enter puts the key on the line   Esc back to the line"
            } else {
                "Up/Down move   Left/Right and Space choose Plays   Enter opens the keys   Esc cancels"
            },
            // Room for four lines and the key grid, and a clear line
            // between the grid and the keys hint.
            27.3,
        ),
        ArrangeDialog::Key { can_clear, .. } => (
            String::from("Key"),
            if *can_clear {
                "Arrows move   Enter picks   Delete: no key on this line   Esc cancels"
            } else {
                "Arrows move   Enter picks   Esc cancels"
            },
            // The "No key of its own" button sits below the grid, so the
            // hint and buttons move down to clear it.
            if *can_clear { 17.5 } else { 15.0 },
        ),
        ArrangeDialog::Meter { .. } => (
            String::from("Meter"),
            "Up/Down or + and - the upper figure   Left/Right the lower figure   Enter picks   Esc cancels",
            14.0,
        ),
        ArrangeDialog::NewChange(form) => (
            String::from("Key or Tempo change"),
            if form.grid.is_some() {
                "Arrows move   Enter puts the key on the line   Esc back to the line"
            } else {
                "Up/Down move   Enter on Key opens the keys   Delete takes the key off   Esc cancels"
            },
            // Two lines, the key grid, and a clear line above the hint.
            21.5,
        ),
        ArrangeDialog::AddEntry { names, .. } => (
            String::from("Add an Entry to the Song"),
            "Up/Down choose   Enter adds   Esc cancels",
            9.5 + 2.2 * count_as_f32((names.len() + 1).min(13)),
        ),
        ArrangeDialog::ConfirmDeleteSection { .. } => (
            String::from("Delete section"),
            "Left/Right move   Enter on Delete deletes   Enter on Cancel or Esc keeps it   Ctrl+Z undoes",
            16.0,
        ),
        ArrangeDialog::NewSection(form) if form.editing.is_some() => (
            format!(
                "Section settings: {}",
                form.editing
                    .as_ref()
                    .map_or("", |edited| edited.name.as_str())
            ),
            if form.grid.is_some() {
                "Arrows move   Enter puts the key in the field   Esc back to the field"
            } else {
                "Up/Down or Tab move   Enter accepts (on Key: opens the keys)   Esc cancels   The meter changes only while the section holds rests"
            },
            // The fields with the key grid (28.0 units, `draw_new_section`),
            // and 9.4 units for the title, a clear line, the hint and the
            // buttons.
            37.4,
        ),
        ArrangeDialog::NewSection(form) => (
            String::from("New section"),
            if form.grid.is_some() {
                "Arrows move   Enter puts the key in the field   Esc back to the field"
            } else {
                "Up/Down or Tab move   Enter accepts (on Key: opens the keys)   Esc cancels   Its bars are composed in F3"
            },
            // The settings dialog's height and the Bars line (3.2 units).
            40.6,
        ),
    }
}

fn dialog_button(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    label: &str,
    unit: f32,
    chosen: bool,
    target: HitTarget,
) -> Result<(), RenderError> {
    draw_button_face(canvas, area, label, unit, chosen)?;
    canvas.hit(area, target);
    Ok(())
}

/// A dialog button as drawn, without taking clicks.
pub(crate) fn draw_button_face(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    label: &str,
    unit: f32,
    chosen: bool,
) -> Result<(), RenderError> {
    if chosen {
        canvas.fill(area, colors::selection_fill());
        canvas.frame(area, 1.0, colors::selection_edge());
    } else {
        canvas.fill(area, colors::panel());
        canvas.frame(area, 1.0, colors::border());
    }
    canvas.text_in(label, area, 1.15 * unit, colors::text())?;
    Ok(())
}

// ---- F3's tempo mark dialog --------------------------------------------------

/// The tempo mark dialog (B T in F3) over the staff, in the look of F1's
/// tempo dialog: the Tempo, Ramp to and Over fields, what the bar plays at
/// now in lighter grey, why the song refused the last Accept, and the
/// Accept, Remove mark and Cancel buttons. It is worked by keys only.
///
/// # Errors
///
/// When the atlas lacks a glyph.
pub fn draw_tempo_mark_dialog(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    session: &Session,
) -> Result<(), RenderError> {
    let Some(dialog) = session.tempo_mark_dialog() else {
        return Ok(());
    };
    let (panel, left, inner_width): (ScreenRect, f32, f32) = draw_f3_panel(
        canvas,
        area,
        unit,
        &dialog.title(),
        TEMPO_MARK_DIALOG_HEIGHT_UNITS,
    )?;
    let row_height: f32 = 2.4 * unit;
    let row_step: f32 = 2.8 * unit;
    let body_top: f32 = panel.top_y_pixels + 3.5 * unit;
    let value_left: f32 = left + ENTRY_KEY_VALUE_UNITS * unit;
    let fields: [(&str, &TextField, TempoMarkRow, &str); 3] = [
        ("Tempo:", &dialog.tempo, TempoMarkRow::Tempo, "beats/min"),
        (
            "Ramp to:",
            &dialog.ramp_to,
            TempoMarkRow::RampTo,
            "beats/min   (empty: no ramp)",
        ),
        ("Over:", &dialog.over_bars, TempoMarkRow::OverBars, "bars"),
    ];
    for (index, (label, field, row, unit_words)) in fields.into_iter().enumerate() {
        let line: ScreenRect = rect(
            left,
            body_top + count_as_f32(index) * row_step,
            inner_width,
            row_height,
        );
        draw_entry_key_label(canvas, line, unit, label, colors::text())?;
        draw_field(
            canvas,
            rect(value_left, line.top_y_pixels, 12.0 * unit, row_height),
            unit,
            field,
            dialog.focus == row,
        )?;
        canvas.text(
            unit_words,
            value_left + 13.0 * unit,
            line.top_y_pixels + 1.65 * unit,
            1.1 * unit,
            Align::Left,
            colors::text_soft(),
        )?;
    }
    // The tempo in effect at the selected bar: shown, never edited.
    let effect_row: ScreenRect = rect(left, body_top + 3.0 * row_step, inner_width, row_height);
    draw_entry_key_label(canvas, effect_row, unit, "In effect:", colors::text_faint())?;
    canvas.text_fitted(
        &dialog.in_effect,
        value_left + 0.8 * unit,
        effect_row.top_y_pixels + 1.65 * unit,
        1.2 * unit,
        inner_width - (value_left - left) - 0.8 * unit,
        colors::text_faint(),
    )?;
    if let Some(problem) = &dialog.problem {
        canvas.text_fitted(
            problem,
            left,
            body_top + 4.0 * row_step + 1.65 * unit,
            1.1 * unit,
            inner_width,
            colors::problem(),
        )?;
    }
    let buttons_top: f32 = panel.bottom_y_pixels - 3.2 * unit;
    draw_tempo_mark_buttons(canvas, dialog, (left, buttons_top, inner_width), unit)
}

/// The tempo mark dialog's keys hint and its three buttons, the one with
/// the cursor framed.
fn draw_tempo_mark_buttons(
    canvas: &mut Canvas<'_>,
    dialog: &TempoMarkDialog,
    place: (f32, f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let hint: &str = if matches!(
        dialog.focus,
        TempoMarkRow::Tempo | TempoMarkRow::RampTo | TempoMarkRow::OverBars
    ) {
        "Type a number   + - by 1   Up/Down move   Esc cancels"
    } else {
        "Left/Right choose   Enter does it   Esc cancels"
    };
    draw_hint_and_buttons(
        canvas,
        hint,
        &[
            ("Accept", dialog.focus == TempoMarkRow::Accept),
            ("Remove mark", dialog.focus == TempoMarkRow::RemoveMark),
            ("Cancel", dialog.focus == TempoMarkRow::Cancel),
        ],
        place,
        unit,
        &[],
    )
}

/// An F3 dialog's keys hint and, below it, its buttons in a row, the
/// first the main one, the one with the cursor framed. They are worked by
/// keys only, so they take no clicks.
pub(crate) fn draw_hint_and_buttons(
    canvas: &mut Canvas<'_>,
    hint: &str,
    buttons: &[(&str, bool)],
    (left, buttons_top, inner_width): (f32, f32, f32),
    unit: f32,
    targets: &[HitTarget],
) -> Result<(), RenderError> {
    canvas.text_fitted(
        hint,
        left,
        buttons_top - 0.8 * unit,
        1.0 * unit,
        inner_width,
        colors::text_soft(),
    )?;
    let mut button_left: f32 = left;
    for (index, (label, focused)) in buttons.iter().enumerate() {
        let width: f32 = (canvas.text_width(label, 1.15 * unit) + 3.0 * unit).max(10.0 * unit);
        let button: ScreenRect = rect(button_left, buttons_top, width, 2.4 * unit);
        draw_button_face(canvas, button, label, unit, index == 0)?;
        if *focused {
            canvas.frame(button, 2.0, colors::focus_edge());
        }
        // A button takes clicks where its dialog gives it a target.
        if let Some(target) = targets.get(index) {
            canvas.hit(button, *target);
        }
        button_left += width + unit;
    }
    Ok(())
}

/// An F3 dialog's raised panel over the staff, with its title. Returns the
/// panel, and the left edge and width of what goes inside it.
fn draw_f3_panel(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    title: &str,
    height_units: f32,
) -> Result<(ScreenRect, f32, f32), RenderError> {
    draw_f3_panel_of_width(canvas, area, unit, title, (64.0, height_units))
}

/// An F3 dialog's raised panel, `width_units` wide where the area has room.
pub(crate) fn draw_f3_panel_of_width(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    title: &str,
    (width_units, height_units): (f32, f32),
) -> Result<(ScreenRect, f32, f32), RenderError> {
    let width: f32 =
        (width_units * unit).min(area.right_x_pixels - area.left_x_pixels - 2.0 * unit);
    let panel: ScreenRect = rect(
        f32::midpoint(area.left_x_pixels, area.right_x_pixels) - width / 2.0,
        area.top_y_pixels + 3.0 * unit,
        width,
        height_units * unit,
    );
    canvas.fill(panel, colors::panel_raised());
    canvas.frame(panel, 2.0, colors::focus_edge());
    let left: f32 = panel.left_x_pixels + 1.5 * unit;
    canvas.text(
        title,
        left,
        panel.top_y_pixels + 2.2 * unit,
        1.35 * unit,
        Align::Left,
        colors::text(),
    )?;
    Ok((panel, left, width - 3.0 * unit))
}

/// F3's menu of lines (Ins) over the staff: the lines the section can take,
/// one per row, the one under the cursor raised, and the keys that act on
/// it.
///
/// # Errors
///
/// When the atlas lacks a glyph.
pub fn draw_line_menu(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    session: &Session,
) -> Result<(), RenderError> {
    let Some(menu) = session.line_menu() else {
        return Ok(());
    };
    let row_step: f32 = 2.2 * unit;
    let rows_units: f32 = count_as_f32(menu.lines.len()) * 2.2;
    let (panel, left, inner_width): (ScreenRect, f32, f32) =
        draw_f3_panel(canvas, area, unit, &menu.title(), 7.5 + rows_units)?;
    let body_top: f32 = panel.top_y_pixels + 3.5 * unit;
    for (index, line) in menu.lines.iter().enumerate() {
        let row_top: f32 = body_top + count_as_f32(index) * row_step;
        let focused: bool = index == menu.focus;
        if focused {
            canvas.fill(
                rect(
                    left - 0.5 * unit,
                    row_top,
                    inner_width + unit,
                    row_step - 0.2 * unit,
                ),
                colors::selection_fill(),
            );
            canvas.frame(
                rect(
                    left - 0.5 * unit,
                    row_top,
                    inner_width + unit,
                    row_step - 0.2 * unit,
                ),
                1.0,
                colors::selection_edge(),
            );
        }
        let words: String = capital_first(&line.label());
        canvas.text(
            &words,
            left,
            row_top + 1.45 * unit,
            1.05 * unit,
            Align::Left,
            if focused {
                colors::text()
            } else {
                colors::text_soft()
            },
        )?;
    }
    canvas.text(
        // The atlas has no arrow characters: the keys are named.
        "Up or Down to choose, Enter to insert, Esc to close",
        left,
        panel.bottom_y_pixels - 1.2 * unit,
        0.9 * unit,
        Align::Left,
        colors::text_faint(),
    )?;
    Ok(())
}

/// `dynamics line of "Keys"` → `Dynamics line of "Keys"`.
fn capital_first(words: &str) -> String {
    let mut characters = words.chars();
    characters.next().map_or_else(String::new, |first: char| {
        first.to_uppercase().chain(characters).collect()
    })
}

/// F3's section tempo dialog (T) over the staff: the section's own tempo,
/// typed in place, what the selected entry plays in lighter grey, why the
/// song refused the last Accept, and the Accept and Cancel buttons.
///
/// # Errors
///
/// When the atlas lacks a glyph.
pub fn draw_section_tempo_dialog(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    session: &Session,
) -> Result<(), RenderError> {
    let Some(dialog) = session.section_tempo_dialog() else {
        return Ok(());
    };
    let (panel, left, inner_width): (ScreenRect, f32, f32) = draw_f3_panel(
        canvas,
        area,
        unit,
        &dialog.title(),
        SECTION_TEMPO_DIALOG_HEIGHT_UNITS,
    )?;
    let row_height: f32 = 2.4 * unit;
    let body_top: f32 = panel.top_y_pixels + 3.5 * unit;
    let value_left: f32 = left + ENTRY_KEY_VALUE_UNITS * unit;
    let line: ScreenRect = rect(left, body_top, inner_width, row_height);
    draw_entry_key_label(canvas, line, unit, "Section Tempo:", colors::text())?;
    draw_field(
        canvas,
        rect(value_left, body_top, 12.0 * unit, row_height),
        unit,
        &dialog.tempo,
        dialog.focus == SectionTempoRow::Tempo,
    )?;
    canvas.text(
        "beats/min   (empty: none)",
        value_left + 13.0 * unit,
        body_top + 1.65 * unit,
        1.1 * unit,
        Align::Left,
        colors::text_soft(),
    )?;
    canvas.text_fitted(
        &dialog.entry_note,
        left + 0.6 * unit,
        body_top + 2.8 * unit + 1.65 * unit,
        1.1 * unit,
        inner_width - 0.6 * unit,
        colors::text_faint(),
    )?;
    if let Some(problem) = &dialog.problem {
        canvas.text_fitted(
            problem,
            left,
            body_top + 5.6 * unit + 1.65 * unit,
            1.1 * unit,
            inner_width,
            colors::problem(),
        )?;
    }
    let hint: &str = if dialog.focus == SectionTempoRow::Tempo {
        "Type a tempo   + - by 1   Empty: none   Down: buttons   Esc cancels"
    } else {
        "Left/Right choose   Enter does it   Esc cancels"
    };
    draw_hint_and_buttons(
        canvas,
        hint,
        &[
            ("Accept", dialog.focus == SectionTempoRow::Accept),
            ("Cancel", dialog.focus == SectionTempoRow::Cancel),
        ],
        (left, panel.bottom_y_pixels - 3.2 * unit, inner_width),
        unit,
        &[],
    )
}

/// Title, the tempo, the grey line, a problem line, the keys hint and the
/// buttons, with clear space between them.
const SECTION_TEMPO_DIALOG_HEIGHT_UNITS: f32 = 17.5;

/// F3's dynamics dialog (B Y) over the staff: the level at the bar's
/// start, holding or a crescendo or diminuendo through the bar, the level
/// at its end, each a row of choices to pick with ← → or a click; the bar
/// as written when the choices cannot show it; what is in force where the
/// bar starts, in lighter grey; why the song refused the last Accept; and
/// the Accept, Remove and Cancel buttons, which take clicks too.
///
/// # Errors
///
/// When the atlas lacks a glyph.
pub fn draw_dynamics_dialog(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    session: &Session,
) -> Result<(), RenderError> {
    let Some(dialog) = session.dynamics_dialog() else {
        return Ok(());
    };
    let (panel, left, inner_width): (ScreenRect, f32, f32) = draw_f3_panel(
        canvas,
        area,
        unit,
        &dialog.title(),
        DYNAMICS_DIALOG_HEIGHT_UNITS,
    )?;
    let row_step: f32 = 2.8 * unit;
    let body_top: f32 = panel.top_y_pixels + 3.5 * unit;
    let level_words =
        |level: Option<DynamicLevel>| -> &'static str { level.map_or("none", DynamicLevel::text) };
    let start: Vec<Choice> = level_choices()
        .into_iter()
        .map(|level| Choice {
            words: level_words(level),
            chosen: level == dialog.choice.start,
            target: DynamicsTarget::Start(level),
        })
        .collect();
    let through: Vec<Choice> = DynamicsRamp::ALL
        .into_iter()
        .map(|ramp| Choice {
            words: ramp.word(),
            chosen: ramp == dialog.choice.ramp,
            target: DynamicsTarget::Through(ramp),
        })
        .collect();
    let end: Vec<Choice> = level_choices()
        .into_iter()
        .map(|level| Choice {
            words: level_words(level),
            chosen: level == dialog.choice.end,
            target: DynamicsTarget::End(level),
        })
        .collect();
    let over: Vec<Choice> = (1..=dialog.most_bars_over())
        .zip(BAR_COUNT_WORDS)
        .map(|(bars, words)| Choice {
            words,
            chosen: bars == dialog.choice.over_bars,
            target: DynamicsTarget::Over(bars),
        })
        .collect();
    // Only a crescendo or diminuendo reaches a level at the end, over one
    // bar or more.
    let ramps: bool = dialog.choice.ramp != DynamicsRamp::Hold;
    let rows: [(&str, DynamicsRow, Vec<Choice>, bool); 4] = [
        ("At the start:", DynamicsRow::Start, start, true),
        ("Through the bar:", DynamicsRow::Through, through, true),
        ("At the end:", DynamicsRow::End, end, ramps),
        ("Over, in bars:", DynamicsRow::Over, over, ramps),
    ];
    for (index, (label, row, choices, open)) in rows.into_iter().enumerate() {
        draw_choice_row(
            canvas,
            (left, body_top + count_as_f32(index) * row_step, inner_width),
            unit,
            (label, &choices, open, dialog.focus == row),
        )?;
    }
    draw_dynamics_notes(
        canvas,
        dialog,
        (left, body_top + 4.0 * row_step + 1.65 * unit, inner_width),
        unit,
    )?;
    let hint: &str = if dialog.focus.is_button() {
        "Left/Right choose   Enter does it   Esc cancels"
    } else {
        "Up/Down row   Left/Right or click choose   Esc cancels"
    };
    draw_hint_and_buttons(
        canvas,
        hint,
        &[
            ("Accept", dialog.focus == DynamicsRow::Accept),
            ("Remove", dialog.focus == DynamicsRow::Remove),
            ("Cancel", dialog.focus == DynamicsRow::Cancel),
        ],
        (left, panel.bottom_y_pixels - 3.2 * unit, inner_width),
        unit,
        &[
            HitTarget::Dynamics(DynamicsTarget::Button(DynamicsRow::Accept)),
            HitTarget::Dynamics(DynamicsTarget::Button(DynamicsRow::Remove)),
            HitTarget::Dynamics(DynamicsTarget::Button(DynamicsRow::Cancel)),
        ],
    )
}

/// Title, four rows of choices, the written bar, the grey line, a problem
/// line, the keys hint and the buttons.
const DYNAMICS_DIALOG_HEIGHT_UNITS: f32 = 29.0;

/// F3's meter dialog (B M) over the staff: the upper and lower figures and
/// how the meter is written, each changed with Left and Right, the meter in
/// force in lighter grey, why the song refused the last Accept, and the
/// Accept, Remove and Cancel buttons.
///
/// # Errors
///
/// When the atlas lacks a glyph.
pub fn draw_meter_dialog(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    session: &Session,
) -> Result<(), RenderError> {
    let Some(dialog) = session.meter_dialog() else {
        return Ok(());
    };
    let (panel, left, inner_width): (ScreenRect, f32, f32) = draw_f3_panel(
        canvas,
        area,
        unit,
        &dialog.title(),
        METER_DIALOG_HEIGHT_UNITS,
    )?;
    let row_step: f32 = 2.8 * unit;
    let body_top: f32 = panel.top_y_pixels + 3.5 * unit;
    let sign_words: &str = match dialog.sign {
        MeterSign::Numbers => "numbers",
        MeterSign::Common => "C",
        // The text font has no ¢: cut time is named.
        MeterSign::Cut => "cut time",
    };
    // The pattern, the meter the figures change in brackets.
    let pattern_words: String = dialog
        .meters
        .iter()
        .enumerate()
        .map(|(index, (upper, lower))| {
            if index == dialog.editing && dialog.meters.len() > 1 {
                format!("[{upper}/{lower}]")
            } else {
                format!("{upper}/{lower}")
            }
        })
        .collect::<Vec<String>>()
        .join("  ");
    let (upper, lower): (u8, u8) = dialog.edited();
    let rows: [(&str, String, MeterRow); 4] = [
        ("Meters in turn:", pattern_words, MeterRow::Pattern),
        ("Upper figure:", upper.to_string(), MeterRow::Upper),
        ("Lower figure:", lower.to_string(), MeterRow::Lower),
        ("Written as:", sign_words.to_string(), MeterRow::Sign),
    ];
    for (index, (label, value, row)) in rows.into_iter().enumerate() {
        draw_value_row(
            canvas,
            (left, body_top + count_as_f32(index) * row_step, inner_width),
            unit,
            (label, &value, dialog.focus == row),
        )?;
    }
    let notes_y: f32 = body_top + 4.0 * row_step + 1.65 * unit;
    canvas.text_fitted(
        &format!(
            "In force now: {}   Chosen: {}",
            dialog.in_force,
            dialog.chosen_label()
        ),
        left + 0.6 * unit,
        notes_y,
        1.1 * unit,
        inner_width - 0.6 * unit,
        colors::text_faint(),
    )?;
    if let Some(problem) = &dialog.problem {
        canvas.text_fitted(
            problem,
            left,
            notes_y + row_step,
            1.1 * unit,
            inner_width,
            colors::problem(),
        )?;
    }
    let hint: &str = if dialog.focus.is_button() {
        "Left/Right choose   Enter does it   Esc cancels"
    } else {
        "Up/Down row   Left/Right change   Enter accepts   Esc cancels"
    };
    draw_hint_and_buttons(
        canvas,
        hint,
        &[
            ("Accept", dialog.focus == MeterRow::Accept),
            ("Add meter", dialog.focus == MeterRow::AddMeter),
            ("Drop meter", dialog.focus == MeterRow::DropMeter),
            ("Remove", dialog.focus == MeterRow::Remove),
            ("Cancel", dialog.focus == MeterRow::Cancel),
        ],
        (left, panel.bottom_y_pixels - 3.2 * unit, inner_width),
        unit,
        &[
            HitTarget::Meter(MeterRow::Accept),
            HitTarget::Meter(MeterRow::AddMeter),
            HitTarget::Meter(MeterRow::DropMeter),
            HitTarget::Meter(MeterRow::Remove),
            HitTarget::Meter(MeterRow::Cancel),
        ],
    )
}

/// A row of a dialog: its label, then its value in a chip, framed while the
/// row has the cursor.
fn draw_value_row(
    canvas: &mut Canvas<'_>,
    (left, top, inner_width): (f32, f32, f32),
    unit: f32,
    (label, value, focused): (&str, &str, bool),
) -> Result<(), RenderError> {
    let row_height: f32 = 2.4 * unit;
    draw_entry_key_label(
        canvas,
        rect(left, top, inner_width, row_height),
        unit,
        label,
        colors::text(),
    )?;
    let chip: ScreenRect = rect(
        left + ENTRY_KEY_VALUE_UNITS * unit,
        top,
        canvas.text_width(value, 1.15 * unit) + 3.0 * unit,
        row_height,
    );
    canvas.fill(chip, colors::selection_fill());
    canvas.frame(chip, 1.0, colors::selection_edge());
    if focused {
        canvas.frame(chip, 2.0, colors::focus_edge());
    }
    canvas.text_in(value, chip, 1.15 * unit, colors::text())
}

/// Title, four rows, the grey line, a problem line, the keys hint and the
/// buttons.
const METER_DIALOG_HEIGHT_UNITS: f32 = 27.0;

/// The Over row's choices, as many as the dialog's most bars offers.
const BAR_COUNT_WORDS: [&str; MOST_BARS_OVER] = ["1", "2", "3", "4", "5", "6", "7", "8"];

/// Under the dynamics dialog's choices, from the baseline `first_y`: the
/// bar as written when the choices cannot show it, then what is in force,
/// then why the song refused the last Accept.
fn draw_dynamics_notes(
    canvas: &mut Canvas<'_>,
    dialog: &DynamicsDialog,
    (left, first_y, inner_width): (f32, f32, f32),
    unit: f32,
) -> Result<(), RenderError> {
    let row_step: f32 = 2.8 * unit;
    let mut note_y: f32 = first_y;
    if let Some(written) = &dialog.written {
        canvas.text_fitted(
            &format!("Written now: {written}   (Accept replaces it)"),
            left + 0.6 * unit,
            note_y,
            1.1 * unit,
            inner_width - 0.6 * unit,
            colors::text_soft(),
        )?;
        note_y += row_step;
    }
    canvas.text_fitted(
        &format!("In effect: {}", dialog.in_effect),
        left + 0.6 * unit,
        note_y,
        1.1 * unit,
        inner_width - 0.6 * unit,
        colors::text_faint(),
    )?;
    if let Some(problem) = &dialog.problem {
        canvas.text_fitted(
            problem,
            left,
            note_y + row_step,
            1.1 * unit,
            inner_width,
            colors::problem(),
        )?;
    }
    Ok(())
}

/// One choice of a row of the dynamics dialog.
struct Choice {
    words: &'static str,
    chosen: bool,
    target: DynamicsTarget,
}

/// A row of choices: its label, then each choice as a chip that takes a
/// click, the chosen one filled and, while the row has the cursor, framed.
/// A row that does not apply (`open` false) is faint.
fn draw_choice_row(
    canvas: &mut Canvas<'_>,
    (left, top, inner_width): (f32, f32, f32),
    unit: f32,
    (label, choices, open, focused): (&str, &[Choice], bool, bool),
) -> Result<(), RenderError> {
    let row_height: f32 = 2.4 * unit;
    let color: [f32; 4] = if open {
        colors::text()
    } else {
        colors::text_faint()
    };
    draw_entry_key_label(
        canvas,
        rect(left, top, inner_width, row_height),
        unit,
        label,
        color,
    )?;
    let mut chip_left: f32 = left + ENTRY_KEY_VALUE_UNITS * unit;
    for choice in choices {
        let width: f32 = canvas.text_width(choice.words, 1.15 * unit) + 1.6 * unit;
        let chip: ScreenRect = rect(chip_left, top, width, row_height);
        if choice.chosen {
            canvas.fill(chip, colors::selection_fill());
            canvas.frame(chip, 1.0, colors::selection_edge());
            if focused {
                canvas.frame(chip, 2.0, colors::focus_edge());
            }
        }
        canvas.text_in(choice.words, chip, 1.15 * unit, color)?;
        canvas.hit(chip, HitTarget::Dynamics(choice.target));
        chip_left += width + 0.5 * unit;
    }
    Ok(())
}

/// Title, three fields, the line in grey, a problem line, the keys hint
/// and the buttons, with clear space between them.
const TEMPO_MARK_DIALOG_HEIGHT_UNITS: f32 = 23.0;

/// A text field, with its cursor when it has the keyboard.
pub(crate) fn draw_field(
    canvas: &mut Canvas<'_>,
    box_area: ScreenRect,
    unit: f32,
    field: &TextField,
    focused: bool,
) -> Result<(), RenderError> {
    draw_field_sized(canvas, box_area, unit, field, (focused, 1.3 * unit))
}

/// `draw_field` with its text `em` pixels high, for a box smaller than a
/// form's.
pub(crate) fn draw_field_sized(
    canvas: &mut Canvas<'_>,
    box_area: ScreenRect,
    unit: f32,
    field: &TextField,
    (focused, em): (bool, f32),
) -> Result<(), RenderError> {
    draw_field_on(
        canvas,
        box_area,
        unit,
        field,
        (focused, em, colors::panel()),
    )
}

/// `draw_field_sized`, filled while it has the cursor: the eye goes to the
/// one thing being edited.
pub(crate) fn draw_field_filled_when_focused(
    canvas: &mut Canvas<'_>,
    box_area: ScreenRect,
    unit: f32,
    field: &TextField,
    (focused, em): (bool, f32),
) -> Result<(), RenderError> {
    let background: [f32; 4] = if focused {
        colors::selection_fill()
    } else {
        colors::panel()
    };
    draw_field_on(canvas, box_area, unit, field, (focused, em, background))
}

/// A text field on `background`, with its cursor when it has the keyboard.
fn draw_field_on(
    canvas: &mut Canvas<'_>,
    box_area: ScreenRect,
    unit: f32,
    field: &TextField,
    (focused, em, background): (bool, f32, [f32; 4]),
) -> Result<(), RenderError> {
    canvas.fill(box_area, background);
    let edge: [f32; 4] = if focused {
        colors::focus_edge()
    } else {
        colors::border()
    };
    canvas.frame(box_area, 1.0, edge);
    let baseline: f32 = f32::midpoint(box_area.top_y_pixels, box_area.bottom_y_pixels)
        + TEXT_CAP_HEIGHT_EMS * em / 2.0;
    let text_left: f32 = box_area.left_x_pixels + unit;
    canvas.text(
        field.text(),
        text_left,
        baseline,
        em,
        Align::Left,
        colors::text(),
    )?;
    if focused {
        let cursor_x: f32 = text_left + canvas.text_width(field.text_before_cursor(), em);
        canvas.fill(
            rect(
                cursor_x,
                box_area.top_y_pixels + 0.5 * unit,
                0.15 * unit,
                box_area.bottom_y_pixels - box_area.top_y_pixels - unit,
            ),
            colors::text(),
        );
    }
    Ok(())
}

/// Every key signature, flats on the left and sharps on the right: the
/// major keys in the upper row, their relative minors below.
fn draw_key_grid(
    canvas: &mut Canvas<'_>,
    left: f32,
    top: f32,
    width: f32,
    unit: f32,
    chosen: Option<KeyChoice>,
) -> Result<(), RenderError> {
    draw_key_grid_as(
        canvas,
        (left, top, width),
        unit,
        chosen,
        KeyGridLook::Colored,
    )
}

/// How the key grid looks: in colour while a key is being chosen, grey
/// while it is only shown, so every key stays in view. The grey grid marks
/// no key.
#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyGridLook {
    Colored,
    Grey,
}

fn draw_key_grid_as(
    canvas: &mut Canvas<'_>,
    (left, top, width): (f32, f32, f32),
    unit: f32,
    chosen: Option<KeyChoice>,
    look: KeyGridLook,
) -> Result<(), RenderError> {
    let label_width: f32 = 6.0 * unit;
    let count: f32 = f32::from(MOST_SHARPS - MOST_FLATS + 1);
    let chip_width: f32 = (width - label_width) / count;
    for (row_index, mode) in [Mode::Major, Mode::Minor].into_iter().enumerate() {
        let row_top: f32 = top + count_as_f32(row_index) * 2.6 * unit;
        canvas.text(
            mode.text(),
            left,
            row_top + 1.6 * unit,
            1.1 * unit,
            Align::Left,
            colors::text_soft(),
        )?;
        for fifths in MOST_FLATS..=MOST_SHARPS {
            let key: Key = key_of(fifths, mode);
            let chip: ScreenRect = rect(
                left + label_width + f32::from(fifths - MOST_FLATS) * chip_width,
                row_top,
                chip_width - 0.2 * unit,
                2.3 * unit,
            );
            let colored: bool = look == KeyGridLook::Colored;
            if colored {
                canvas.fill(chip, key_chip_color(key));
                if chosen == Some(KeyChoice { fifths, mode }) {
                    canvas.frame(chip, 2.0, colors::focus_edge());
                }
            } else {
                canvas.fill(chip, colors::panel());
                canvas.frame(chip, 1.0, colors::border());
            }
            canvas.text_in(
                &note_name_text(key.tonic()),
                chip,
                1.1 * unit,
                if colored {
                    colors::text()
                } else {
                    colors::text_soft()
                },
            )?;
            canvas.hit(
                chip,
                HitTarget::Arrange(ArrangeTarget::KeyChoice {
                    fifths,
                    minor: mode == Mode::Minor,
                }),
            );
        }
    }
    Ok(())
}

/// The meter in large figures and the presets below it.
fn draw_meter_choice(
    canvas: &mut Canvas<'_>,
    left: f32,
    top: f32,
    width: f32,
    unit: f32,
    choice: MeterChoice,
    large: bool,
) -> Result<(), RenderError> {
    let em: f32 = if large { 2.2 * unit } else { 1.3 * unit };
    let figures_height: f32 = if large { 3.2 * unit } else { 2.0 * unit };
    canvas.text(
        &meter_text(choice),
        left,
        top + figures_height - 0.4 * unit,
        em,
        Align::Left,
        colors::text(),
    )?;
    let presets_top: f32 = top + figures_height + 0.4 * unit;
    let preset_width: f32 = (width / count_as_f32(METER_PRESETS.len())).min(6.0 * unit);
    for (index, (upper, lower, sign)) in METER_PRESETS.iter().enumerate() {
        let chip: ScreenRect = rect(
            left + count_as_f32(index) * preset_width,
            presets_top,
            preset_width - 0.3 * unit,
            2.2 * unit,
        );
        let chosen: bool = choice.pulses_per_bar == *upper
            && choice.pulses_per_whole_note == *lower
            && choice.sign == *sign;
        // C and CC as the song writes them; the others as two numbers.
        let label: String = sign
            .word()
            .map_or_else(|| format!("{upper}/{lower}"), str::to_string);
        dialog_button(
            canvas,
            chip,
            &label,
            unit,
            chosen,
            HitTarget::Arrange(ArrangeTarget::MeterPreset {
                pulses_per_bar: *upper,
                pulses_per_whole_note: *lower,
                sign: *sign,
            }),
        )?;
    }
    Ok(())
}

/// The new-section form, field by field.
// A layout reads top to bottom, as the screen does; split up it would
// scatter one picture over several functions.
#[allow(clippy::too_many_lines)]
fn draw_new_section(
    canvas: &mut Canvas<'_>,
    left: f32,
    top: f32,
    width: f32,
    unit: f32,
    form: &NewSectionForm,
) -> Result<(), RenderError> {
    let label_width: f32 = 9.0 * unit;
    let field_left: f32 = left + label_width;
    let field_width: f32 = width - label_width;
    let mut row_top: f32 = top;
    for field in [
        FormField::Name,
        FormField::Meter,
        FormField::ThenMeters,
        FormField::Bars,
        FormField::Key,
        FormField::Tempo,
        FormField::CountIn,
    ]
    .into_iter()
    // A section's settings do not change its bars (F3 does).
    .filter(|field: &FormField| *field != FormField::Bars || form.editing.is_none())
    {
        let focused: bool = form.field == field;
        let (label, height_units): (&str, f32) = match field {
            FormField::Name => ("Name", 3.2),
            FormField::Meter => ("Meter", 6.2),
            FormField::ThenMeters => ("Then, in turn", 3.2),
            FormField::Bars => ("Bars", 3.2),
            // The field, and the key grid under it.
            FormField::Key => ("Key", 9.0),
            FormField::Tempo => ("Beats/min", 3.2),
            FormField::CountIn => ("Count-in", 3.2),
            // Not in this list: the buttons are along the dialog's bottom.
            FormField::Accept | FormField::Cancel => ("", 0.0),
        };
        let label_area: ScreenRect = rect(left, row_top, label_width - unit, 2.8 * unit);
        canvas.text(
            label,
            left,
            row_top + 1.9 * unit,
            1.15 * unit,
            Align::Left,
            if focused {
                colors::focus_edge()
            } else {
                colors::text_soft()
            },
        )?;
        canvas.hit(
            label_area,
            HitTarget::Arrange(ArrangeTarget::FormField(field)),
        );
        match field {
            FormField::Name => {
                let area: ScreenRect = rect(field_left, row_top, 30.0 * unit, 2.8 * unit);
                canvas.hit(area, HitTarget::Arrange(ArrangeTarget::FormField(field)));
                draw_field(canvas, area, unit, &form.name, focused)?;
            }
            FormField::Bars => {
                let area: ScreenRect = rect(field_left, row_top, 8.0 * unit, 2.8 * unit);
                canvas.hit(area, HitTarget::Arrange(ArrangeTarget::FormField(field)));
                draw_field(canvas, area, unit, &form.bars, focused)?;
                canvas.text(
                    "empty bars to start with",
                    area.right_x_pixels + unit,
                    row_top + 1.9 * unit,
                    1.0 * unit,
                    Align::Left,
                    colors::text_faint(),
                )?;
            }
            FormField::ThenMeters => {
                let area: ScreenRect = rect(field_left, row_top, 14.0 * unit, 2.8 * unit);
                canvas.hit(area, HitTarget::Arrange(ArrangeTarget::FormField(field)));
                draw_field(canvas, area, unit, &form.then_meters, focused)?;
                canvas.text(
                    if form.then_meters.text().is_empty() {
                        "empty: one meter; e.g. 3/4 for 4/4 then 3/4"
                    } else {
                        "the bars take the meters in turn"
                    },
                    area.right_x_pixels + unit,
                    row_top + 1.9 * unit,
                    1.0 * unit,
                    Align::Left,
                    colors::text_faint(),
                )?;
            }
            FormField::Tempo => {
                let area: ScreenRect = rect(field_left, row_top, 14.0 * unit, 2.8 * unit);
                canvas.hit(area, HitTarget::Arrange(ArrangeTarget::FormField(field)));
                draw_field(canvas, area, unit, &form.tempo, focused)?;
                if form.tempo.text().is_empty() {
                    canvas.text(
                        "empty: the composition's tempo",
                        area.right_x_pixels + unit,
                        row_top + 1.9 * unit,
                        1.0 * unit,
                        Align::Left,
                        colors::text_faint(),
                    )?;
                }
            }
            FormField::Meter => {
                let area: ScreenRect = rect(field_left, row_top, field_width, 5.4 * unit);
                canvas.hit(area, HitTarget::Arrange(ArrangeTarget::FormField(field)));
                if focused {
                    canvas.frame(area, 1.0, colors::focus_edge());
                }
                draw_meter_choice(
                    canvas,
                    field_left + 0.5 * unit,
                    row_top,
                    field_width - unit,
                    unit,
                    form.meter,
                    false,
                )?;
            }
            FormField::Key => {
                let area: ScreenRect = rect(field_left, row_top, 20.0 * unit, 2.8 * unit);
                canvas.hit(area, HitTarget::Arrange(ArrangeTarget::FormField(field)));
                canvas.fill(area, colors::panel());
                canvas.frame(
                    area,
                    1.0,
                    if focused {
                        colors::focus_edge()
                    } else {
                        colors::border()
                    },
                );
                // An empty key is only for the count-in, which takes the
                // song's key; every other section writes its own.
                let none: &str = "none (count-in only)";
                let text: String = form.key.map_or_else(
                    || String::from(none),
                    |choice: KeyChoice| key_label_of(choice.key()),
                );
                canvas.text(
                    &text,
                    field_left + unit,
                    row_top + 1.9 * unit,
                    1.2 * unit,
                    Align::Left,
                    colors::text(),
                )?;
                canvas.text(
                    "Enter opens the keys   Delete: none (count-in only)",
                    area.right_x_pixels + unit,
                    row_top + 1.9 * unit,
                    1.0 * unit,
                    Align::Left,
                    colors::text_faint(),
                )?;
                // The key grid under the field, as in every key choice:
                // grey and unmarked until Enter opens it, then in colour.
                let grid_place: (f32, f32, f32) = (field_left, row_top + 3.2 * unit, field_width);
                match form.grid {
                    Some(choice) => draw_key_grid_as(
                        canvas,
                        grid_place,
                        unit,
                        Some(choice),
                        KeyGridLook::Colored,
                    )?,
                    None => draw_key_grid_as(canvas, grid_place, unit, None, KeyGridLook::Grey)?,
                }
            }
            FormField::CountIn => {
                let area: ScreenRect = rect(field_left, row_top, 14.0 * unit, 2.8 * unit);
                canvas.hit(area, HitTarget::Arrange(ArrangeTarget::FormField(field)));
                canvas.fill(area, colors::panel());
                canvas.frame(
                    area,
                    1.0,
                    if focused {
                        colors::focus_edge()
                    } else {
                        colors::border()
                    },
                );
                let text: &str = if form.count_in { "yes" } else { "no" };
                canvas.text(
                    text,
                    field_left + unit,
                    row_top + 1.9 * unit,
                    1.2 * unit,
                    Align::Left,
                    colors::text(),
                )?;
                canvas.text(
                    "Space or click to change. Only the first section played",
                    area.right_x_pixels + unit,
                    row_top + 1.9 * unit,
                    1.0 * unit,
                    Align::Left,
                    colors::text_faint(),
                )?;
            }
            // The buttons are drawn along the dialog's bottom.
            FormField::Accept | FormField::Cancel => {}
        }
        row_top += height_units * unit;
    }
    Ok(())
}
