//! The message list (Ctrl+?): the last messages the program said, newest
//! first, over everything else. One row a message; under the rows, the
//! chosen message in full with where the program was and the hints of its
//! cause, as a click or Enter copies it.

use composer::message_log::{LoggedMessage, MESSAGES_KEPT, MessageList, MessageLog};
use composer::session::MessageKind;

use crate::canvas::{Align, Canvas, HitTarget, rect};
use crate::error::RenderError;
use crate::screen::ScreenLayout;
use crate::screen_shell::{WrappedText, dialog_area, dim_everything, draw_wrapped, rows_as_f32};
use crate::screen_theme as colors;
use crate::strip_layout::ScreenRect;

const WIDTH_UNITS: f32 = 130.0;
const HEIGHT_UNITS: f32 = 58.0;
const ROW_UNITS: f32 = 2.4;
/// Lines of the chosen message shown in full under the rows.
const DETAIL_LINES: usize = 12;

/// What the message list draws: the log, the row the keys are on, and
/// whether a message was just copied.
pub struct MessageListView<'a> {
    pub log: &'a MessageLog,
    pub list: &'a MessageList,
    pub copied: bool,
}

fn kind_color(kind: MessageKind) -> [f32; 4] {
    match kind {
        MessageKind::Done => colors::done(),
        MessageKind::Problem => colors::problem(),
    }
}

/// Draws the message list on top of everything drawn so far.
///
/// # Errors
///
/// When the atlas fails to place text.
pub fn draw(
    canvas: &mut Canvas<'_>,
    layout: &ScreenLayout,
    view: &MessageListView<'_>,
) -> Result<(), RenderError> {
    let unit: f32 = layout.unit_pixels;
    dim_everything(canvas, layout);
    let dialog: ScreenRect = dialog_area(layout, WIDTH_UNITS, HEIGHT_UNITS);
    canvas.fill(dialog, colors::panel_raised());
    canvas.frame(dialog, 1.0, colors::border());
    let left: f32 = dialog.left_x_pixels + 1.5 * unit;
    let inner_width: f32 = dialog.right_x_pixels - dialog.left_x_pixels - 3.0 * unit;
    canvas.text(
        &format!("Messages: the last {MESSAGES_KEPT}, newest first"),
        left,
        dialog.top_y_pixels + 2.8 * unit,
        1.6 * unit,
        Align::Left,
        colors::text(),
    )?;
    let rows_top: f32 = dialog.top_y_pixels + 4.4 * unit;
    if view.log.is_empty() {
        canvas.text(
            "No messages yet.",
            left,
            rows_top + 1.6 * unit,
            1.2 * unit,
            Align::Left,
            colors::text_soft(),
        )?;
    }
    for (index, message) in view.log.messages().enumerate() {
        let row: ScreenRect = rect(
            left,
            rows_top + rows_as_f32(index) * ROW_UNITS * unit,
            inner_width,
            ROW_UNITS * unit,
        );
        if index == view.list.selected() {
            canvas.fill(row, colors::selection_fill());
            canvas.frame(row, 1.0, colors::selection_edge());
        }
        canvas.text_fitted(
            &message.headline(),
            row.left_x_pixels + 0.6 * unit,
            row.top_y_pixels + 1.6 * unit,
            1.1 * unit,
            inner_width - 1.2 * unit,
            kind_color(message.kind),
        )?;
        canvas.hit(row, HitTarget::MessageRow(index));
    }
    let detail_top: f32 = rows_top + rows_as_f32(MESSAGES_KEPT) * ROW_UNITS * unit + 1.0 * unit;
    canvas.fill(rect(left, detail_top, inner_width, 1.0), colors::border());
    if let Some(message) = view.log.get(view.list.selected()) {
        draw_detail(
            canvas,
            message,
            left,
            detail_top + 2.0 * unit,
            inner_width,
            unit,
        )?;
    }
    let keys_baseline: f32 = dialog.bottom_y_pixels - 1.2 * unit;
    canvas.text(
        "Up/Down choose   Enter or click: copy it   A: copy all   Esc close",
        left,
        keys_baseline,
        1.05 * unit,
        Align::Left,
        colors::text_soft(),
    )?;
    if view.copied {
        canvas.text(
            "Copied to the clipboard",
            dialog.right_x_pixels - 1.5 * unit,
            keys_baseline,
            1.1 * unit,
            Align::Right,
            colors::done(),
        )?;
    }
    Ok(())
}

/// The chosen message in full: its text wrapped, then each line of where
/// the program was and of the hints, as they are copied.
fn draw_detail(
    canvas: &mut Canvas<'_>,
    message: &LoggedMessage,
    left: f32,
    first_baseline: f32,
    width: f32,
    unit: f32,
) -> Result<(), RenderError> {
    let line_step: f32 = 1.6 * unit;
    let headline_lines: usize = 3;
    draw_wrapped(
        canvas,
        &message.headline(),
        WrappedText {
            left_pixels: left,
            first_baseline_pixels: first_baseline,
            line_step_pixels: line_step,
            em_pixels: 1.15 * unit,
            max_width_pixels: width,
            max_lines: headline_lines,
        },
        kind_color(message.kind),
    )?;
    let context_top: f32 = first_baseline + rows_as_f32(headline_lines) * line_step;
    for (index, line) in message
        .context
        .iter()
        .chain(&message.hints)
        .take(DETAIL_LINES - headline_lines)
        .enumerate()
    {
        canvas.text_fitted(
            line,
            left + 2.0 * unit,
            context_top + rows_as_f32(index) * line_step,
            1.05 * unit,
            width - 2.0 * unit,
            colors::text_soft(),
        )?;
    }
    Ok(())
}
