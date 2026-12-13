//! The staff view, zoomed all the way in: the play strip of EFS-1.5 drawn
//! from the song. Bars run in the order they play, repeats written out
//! (EFS-1.6), except in the Section Editor, which draws a repeat group's
//! bars once, as composed, between repeat signs (EFS-5.12); each voice track has its rhythm line (slash noteheads) and
//! its pitch staff with clef, key signature and the written notes, and the
//! lead's chord symbols stand above. While playing, the strip moves on by
//! half its length when the playhead passes the middle, so at least half
//! of it is always ahead (EFS-1.7, the "half shift"). While editing, the
//! selected entry starts at the left edge, and a longer one turns whole
//! pages from there: the composer works on one section, left to right.
//!
//! Drawn plainly for this first draft: flags rather than beams, and no
//! collision handling for seconds in a chord. Marks at the note are drawn by
//! `staff_marks`, ties and slurs by `staff_curves`.

use composer::composed_bars::{BarsAsComposed, ComposedRepeat};
use composer::key_signature::KeySignature;
use composer::session::{Mode, Session};
use composer::timeline::{
    BarView, ElementView, EntryView, Timeline, TimelinePlace, TrackBarView, TrackView,
};
use note_spelling::note_value::{BaseValue, NoteValue};
use vocabulary::key::Key;
use vocabulary::pitch::{Accidental, NoteLetter, Pitch};
use vocabulary::song::Clef;
use vocabulary::time_signature::TimeSignature;

use crate::bar_spacing::BarSpacing;
use crate::canvas::{Align, Canvas, HitTarget, rect};
use crate::error::RenderError;
use crate::screen::{PlayView, count_as_f32, key_label, key_label_of};
use crate::screen_theme as colors;
use crate::staff_curves::{PlacedElement, StaffNotes, draw_ties_and_slurs};
use crate::staff_marks::{MarkAnchor, draw_rhythm_marks, draw_staff_marks};
use crate::strip_layout::ScreenRect;

const G_CLEF: char = '\u{E050}';
const F_CLEF: char = '\u{E062}';
const PERCUSSION_CLEF: char = '\u{E069}';
const NOTEHEAD_WHOLE: char = '\u{E0A2}';
const NOTEHEAD_HALF: char = '\u{E0A3}';
const NOTEHEAD_BLACK: char = '\u{E0A4}';
const SLASH_BLACK: char = '\u{E100}';
const SLASH_WHOLE: char = '\u{E102}';
const SLASH_HALF: char = '\u{E103}';
const REST_WHOLE: char = '\u{E4E3}';
const REST_HALF: char = '\u{E4E4}';
const REST_QUARTER: char = '\u{E4E5}';
const REST_EIGHTH: char = '\u{E4E6}';
const REST_SIXTEENTH: char = '\u{E4E7}';
const FLAG_EIGHTH_UP: char = '\u{E240}';
const FLAG_EIGHTH_DOWN: char = '\u{E241}';
const FLAG_SIXTEENTH_UP: char = '\u{E242}';
const FLAG_SIXTEENTH_DOWN: char = '\u{E243}';
const FLAT: char = '\u{E260}';
const NATURAL: char = '\u{E261}';
const SHARP: char = '\u{E262}';
const DOT: char = '\u{E1E7}';
const REPEAT_DOTS: char = '\u{E043}';
const REPEAT_DOT: char = '\u{E044}';

/// Repeat barlines, from Bravura's engraving defaults, in staff spaces;
/// the thin line as thick as the plain barline.
const THICK_BARLINE_SPACES: f32 = 0.5;
const THIN_THICK_SEPARATION_SPACES: f32 = 0.4;
const REPEAT_DOT_SEPARATION_SPACES: f32 = 0.16;
/// The width of Bravura's repeatDots and repeatDot glyphs.
const REPEAT_DOT_WIDTH_SPACES: f32 = 0.4;
const THIN_BARLINE_PIXELS: f32 = 1.5;

/// A pitch staff's space, in screen units.
const STAFF_SPACE_UNITS: f32 = 0.95;
/// Notehead widths in staff spaces (Bravura: noteheadBlack 1.18).
const NOTEHEAD_SPACES: f32 = 1.18;
/// The width of Bravura's whole rest (restWhole), in staff spaces.
const REST_WHOLE_SPACES: f32 = 1.128;
const STEM_SPACES: f32 = 3.5;
/// Steps from a staff's bottom line: the middle line is 4, the top 8.
const MIDDLE_LINE_STEP: i32 = 4;
const TOP_LINE_STEP: i32 = 8;

/// Least width of a bar, in units: fewer bars fit across a narrow window.
const BAR_MIN_UNITS: f32 = 17.0;
/// Each step of the session's staff bar width makes bars this much wider.
const BAR_WIDTH_STEP_FACTOR: f32 = 1.25;

/// Before the first bar, in staff spaces: the clef (4), up to seven sharps
/// or flats (0.9 each, 6.3), the time signature (2.6) and a gap.
const HEADER_SPACES: f32 = 13.8;
const KEY_SIGNATURE_X_SPACES: f32 = 4.0;
const ACCIDENTAL_STEP_SPACES: f32 = 0.9;

/// Down a track's area, in staff spaces. A sampled track: its sample
/// source row, its rhythm line, the room above the staff for ledger lines
/// and stems, the staff of derived notes. A coupled track: the room for
/// its name and form above the staff, and the staff. Then the room below;
/// a grand staff's second staff below the first.
const SOURCE_ROW_SPACES: f32 = 4.2;
/// From the source row down to the rhythm line: room for the stems, flags
/// and accents above the slashes.
const RHYTHM_LINE_SPACES: f32 = 5.0;
const STAFF_TOP_BELOW_RHYTHM_SPACES: f32 = 6.0;
const COUPLED_STAFF_TOP_SPACES: f32 = 7.0;
const STAFF_HEIGHT_SPACES: f32 = 4.0;
const BELOW_STAFF_SPACES: f32 = 4.5;
const SECOND_STAFF_SPACES: f32 = 11.0;

const TIME_SIGNATURE_DIGIT_ZERO: u32 = 0xE080;

/// One bar of the strip: which entry, which pass, which bar of the section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StripBar {
    entry: usize,
    pass_number: u32,
    bar: usize,
}

/// Every bar in the order it plays. In the Section Editor a repeat group's
/// bars once, as composed, between repeat signs (EFS-5.12); elsewhere
/// repeats are written out (EFS-1.6).
fn play_order(timeline: &Timeline, as_composed: bool) -> Vec<StripBar> {
    let mut bars: Vec<StripBar> = Vec::new();
    for (entry_index, entry) in timeline.entries.iter().enumerate() {
        if entry.muted {
            continue;
        }
        let entry_bars: Vec<usize> = if as_composed {
            entry.bars_drawn_once()
        } else {
            (0..entry.bar_count()).collect()
        };
        for pass_number in 1..=entry.repeat_count {
            for bar in &entry_bars {
                bars.push(StripBar {
                    entry: entry_index,
                    pass_number,
                    bar: *bar,
                });
            }
        }
    }
    bars
}

/// The repeat signs at a bar's edges, in the Section Editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct BarRepeats {
    /// A repeat group starts at the bar: the opening sign at its left.
    opens: bool,
    /// A repeat group ends at the bar: the closing sign at its right, and
    /// how many times the group plays.
    closes_after_plays: Option<u32>,
    /// The repeat group the bar is in (an index into the entry's repeats)
    /// and how many times it plays: the bracket over the group spans it.
    in_group: Option<(usize, u32)>,
    /// The signs are one line's own, and the section's lines differ: they
    /// are drawn in red, on that line's staff only.
    differs: bool,
    /// Where the lines differ: the bar is this line's repeat playing again,
    /// not a bar written in its text; it is tinted red.
    replay: bool,
}

/// The repeat signs of the line of `track_name` at a bar, where the
/// section's lines differ: each sign where the line's text has it, at the
/// first time through, and the later times through marked as replays.
fn line_bar_repeats(timeline: &Timeline, strip_bar: &StripBar, track_name: &str) -> BarRepeats {
    let Some(line) = timeline
        .entries
        .get(strip_bar.entry)
        .and_then(|entry: &EntryView| entry.bars_as_composed.differing_line(track_name))
    else {
        return BarRepeats::default();
    };
    let Some(composed_bar) = line.composed_bar_of_played.get(strip_bar.bar) else {
        return BarRepeats::default();
    };
    let first_time: bool = line.first_played_bar(*composed_bar) == Some(strip_bar.bar);
    BarRepeats {
        opens: first_time
            && line
                .repeats
                .iter()
                .any(|repeat: &ComposedRepeat| repeat.first_bar == *composed_bar),
        closes_after_plays: line
            .repeats
            .iter()
            .find(|repeat: &&ComposedRepeat| repeat.last_bar == *composed_bar)
            .filter(|_| first_time)
            .map(|repeat: &ComposedRepeat| repeat.plays),
        in_group: None,
        differs: true,
        replay: !first_time,
    }
}

fn bar_repeats(timeline: &Timeline, strip_bar: &StripBar) -> BarRepeats {
    let Some(BarsAsComposed::Agreed(composed)) = timeline
        .entries
        .get(strip_bar.entry)
        .map(|entry: &EntryView| &entry.bars_as_composed)
    else {
        return BarRepeats::default();
    };
    let Some(composed_bar) = composed.composed_bar_of_played.get(strip_bar.bar) else {
        return BarRepeats::default();
    };
    BarRepeats {
        opens: composed
            .repeats
            .iter()
            .any(|repeat: &ComposedRepeat| repeat.first_bar == *composed_bar),
        closes_after_plays: composed
            .repeats
            .iter()
            .find(|repeat: &&ComposedRepeat| repeat.last_bar == *composed_bar)
            .map(|repeat: &ComposedRepeat| repeat.plays),
        in_group: composed
            .repeats
            .iter()
            .enumerate()
            .find(|(_, repeat): &(usize, &ComposedRepeat)| {
                (repeat.first_bar..=repeat.last_bar).contains(composed_bar)
            })
            .map(|(index, repeat): (usize, &ComposedRepeat)| (index, repeat.plays)),
        differs: false,
        replay: false,
    }
}

/// The bracket over each repeat group in view, under the top row: a line
/// from the opening sign to the closing sign, a hook down at each, and the
/// number of plays (`×2`) in the line at its right end, so where a group
/// starts and stops, and how often it plays, read at a glance. A group cut
/// off by the strip's edge has no hook there.
fn draw_repeat_brackets(
    canvas: &mut Canvas<'_>,
    shown: &[StripBar],
    repeats: &[BarRepeats],
    music_left: f32,
    bar_width: f32,
    line_y: f32,
    unit: f32,
) -> Result<(), RenderError> {
    let hook_length: f32 = 0.9 * unit;
    let thickness_pixels: f32 = 2.5;
    let mut column: usize = 0;
    while column < shown.len() {
        let Some(group) = repeats[column].in_group else {
            column += 1;
            continue;
        };
        // The run of columns in view that are this group, this time the
        // entry plays.
        let same = |other: usize| -> bool {
            repeats[other].in_group == Some(group)
                && shown[other].entry == shown[column].entry
                && shown[other].pass_number == shown[column].pass_number
        };
        let mut last: usize = column;
        while last + 1 < shown.len() && same(last + 1) {
            last += 1;
        }
        // Set in from the barlines a little, so the brackets of two groups
        // back to back stay apart.
        let inset: f32 = 0.25 * unit;
        let left_x: f32 = music_left + count_as_f32(column) * bar_width + inset;
        let right_x: f32 = music_left + count_as_f32(last + 1) * bar_width - inset;
        let label: String = format!("×{}", group.1);
        let label_em: f32 = 1.1 * unit;
        let label_width: f32 = canvas.text_width(&label, label_em);
        // The label stands in a gap in the line, near its right end.
        let label_right_x: f32 = right_x - 0.8 * unit;
        let label_left_x: f32 = label_right_x - label_width;
        canvas.line(
            (left_x, line_y),
            ((label_left_x - 0.3 * unit).max(left_x), line_y),
            thickness_pixels,
            colors::repeat_mark(),
        );
        canvas.line(
            (label_right_x + 0.3 * unit, line_y),
            (right_x, line_y),
            thickness_pixels,
            colors::repeat_mark(),
        );
        canvas.text(
            &label,
            label_right_x,
            line_y + 0.4 * label_em,
            label_em,
            Align::Right,
            colors::repeat_mark(),
        )?;
        if repeats[column].opens {
            canvas.line(
                (left_x, line_y),
                (left_x, line_y + hook_length),
                thickness_pixels,
                colors::repeat_mark(),
            );
        }
        if repeats[last].closes_after_plays.is_some() {
            canvas.line(
                (right_x, line_y),
                (right_x, line_y + hook_length),
                thickness_pixels,
                colors::repeat_mark(),
            );
        }
        column = last + 1;
    }
    Ok(())
}

/// While the Section Editor plays a repeat group: where the group starts
/// on the strip, and which time through it is (`2 of 4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GroupPass {
    opening: StripBar,
    time_through: u32,
    plays: u32,
}

fn group_pass(timeline: &Timeline, place: TimelinePlace) -> Option<GroupPass> {
    let entry: &EntryView = timeline.entries.get(place.entry_index)?;
    let BarsAsComposed::Agreed(composed) = &entry.bars_as_composed else {
        return None;
    };
    let (repeat, time_through): (ComposedRepeat, u32) = composed.repeat_at(place.bar_index)?;
    Some(GroupPass {
        opening: StripBar {
            entry: place.entry_index,
            pass_number: place.pass_number,
            bar: composed.first_played_bar(repeat.first_bar)?,
        },
        time_through,
        plays: repeat.plays,
    })
}

/// Draws the view.
///
/// # Errors
///
/// When the atlas lacks a glyph.
// A layout reads top to bottom, as the screen does; split up it would
// scatter one picture over several functions.
#[allow(clippy::too_many_lines)]
pub fn draw(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    session: &Session,
    play: &PlayView,
    place: Option<TimelinePlace>,
) -> Result<(), RenderError> {
    let timeline: &Timeline = session.timeline();
    let as_composed: bool = session.mode == Mode::SectionEditor;
    let order: Vec<StripBar> = play_order(timeline, as_composed);
    // The Section Editor draws a repeated bar once: the playhead stands in
    // it each time through, and the time through is named over the sign.
    let playing_group: Option<GroupPass> = match (as_composed && play.playing, place) {
        (true, Some(place)) => group_pass(timeline, place),
        _ => None,
    };
    let place: Option<TimelinePlace> =
        place.map(
            |place: TimelinePlace| match timeline.entries.get(place.entry_index) {
                Some(entry) if as_composed => TimelinePlace {
                    bar_index: entry.drawn_bar_of(place.bar_index),
                    ..place
                },
                _ => place,
            },
        );
    if order.is_empty() {
        canvas.text(
            "Nothing plays: every entry is muted.",
            area.left_x_pixels + unit,
            area.top_y_pixels + 3.0 * unit,
            1.4 * unit,
            Align::Left,
            colors::text_soft(),
        )?;
        return Ok(());
    }
    let space: f32 = (STAFF_SPACE_UNITS * unit).round().max(4.0);
    let header_width: f32 = HEADER_SPACES * space;
    let music_left: f32 = area.left_x_pixels + header_width;
    let music_width: f32 = area.right_x_pixels - music_left - unit;
    // An even number of bars, so the half shift moves whole bars.
    let bar_least_width: f32 =
        BAR_MIN_UNITS * unit * BAR_WIDTH_STEP_FACTOR.powi(i32::from(session.staff_bar_width_steps));
    let fit: usize = crate::screen::whole_count(music_width / bar_least_width).max(2);
    let bars_across: usize = (fit / 2 * 2).clamp(2, 16);
    let half: usize = bars_across / 2;
    let current: usize = match (play.playing, place) {
        (true, Some(place)) => order
            .iter()
            .position(|bar| {
                bar.entry == place.entry_index
                    && bar.pass_number == place.pass_number
                    && bar.bar == place.bar_index
            })
            .unwrap_or(0),
        _ => order
            .iter()
            .position(|bar| {
                bar.entry == session.selection.entry
                    && bar.pass_number == session.selection.pass_number
                    && bar.bar == session.selection.first_bar
            })
            .unwrap_or(0),
    };
    // Playing: the half shift. Editing: the selected entry starts at the
    // left edge, so as much of the section as fits is in view and editing
    // runs left to right through it; a section longer than the strip turns
    // whole pages from its start when the selection leaves the view.
    let first: usize = if play.playing {
        current / half * half
    } else {
        let section_start: usize = order
            .iter()
            .position(|bar: &StripBar| bar.entry == session.selection.entry)
            .unwrap_or(current)
            .min(current);
        section_start + (current - section_start) / bars_across * bars_across
    };
    let shown: Vec<StripBar> = order
        .iter()
        .skip(first)
        .take(bars_across)
        .copied()
        .collect();
    let bar_width: f32 = music_width / count_as_f32(bars_across);
    let repeats: Vec<BarRepeats> = shown
        .iter()
        .map(|strip_bar: &StripBar| {
            if as_composed {
                bar_repeats(timeline, strip_bar)
            } else {
                BarRepeats::default()
            }
        })
        .collect();
    // Each bar's engraving spacing, shared by its chords and every track.
    let spacings: Vec<BarSpacing> = shown
        .iter()
        .map(|strip_bar: &StripBar| {
            timeline
                .entries
                .get(strip_bar.entry)
                .and_then(|entry: &EntryView| entry.bars.get(strip_bar.bar))
                .map_or_else(|| BarSpacing::of(&[], 1), spacing_of)
        })
        .collect();

    // Each track is rendered in the form it is composed in, bar by bar; a
    // track with a sampled bar in view needs the source and rhythm rows.
    let forms: Vec<FormsInView> = (0..timeline.tracks.len())
        .map(|track_index: usize| forms_in_view(timeline, &shown, track_index))
        .collect();
    // Tracks that fit, the selected and the lead first; the rest are named
    // as hidden, never dropped silently (EFS-1.12).
    let track_height = |track_index: usize| -> f32 {
        let second: f32 = if timeline.tracks[track_index].clef == Clef::Grand {
            SECOND_STAFF_SPACES
        } else {
            0.0
        };
        let above_staff: f32 = if forms[track_index].sampled {
            SOURCE_ROW_SPACES + RHYTHM_LINE_SPACES + STAFF_TOP_BELOW_RHYTHM_SPACES
        } else {
            COUPLED_STAFF_TOP_SPACES
        };
        (above_staff + STAFF_HEIGHT_SPACES + BELOW_STAFF_SPACES + second) * space
    };
    // Under the section names, the brackets over the repeat groups in view,
    // when there are any.
    let bracket_row: f32 = if repeats
        .iter()
        .any(|repeat: &BarRepeats| repeat.in_group.is_some())
    {
        1.6 * unit
    } else {
        0.0
    };
    // The lead's chord symbol, and its numeral below, as Song Harmony shows
    // them, under the section names and the brackets.
    let chord_row: f32 = 4.6 * unit + bracket_row;
    // In the Section Editor, the section's key and the keys its entries
    // transpose it to, above the staves.
    let keys: Option<SectionKeys> = if session.mode == Mode::SectionEditor {
        section_keys(session)
    } else {
        None
    };
    let keys_height: f32 = keys
        .as_ref()
        .map_or(0.0, |keys: &SectionKeys| keys.height(unit));
    let mut budget: f32 =
        area.bottom_y_pixels - area.top_y_pixels - chord_row - 2.0 * unit - keys_height;
    let selected_track: usize = session.selection.track;
    let mut priority: Vec<usize> = (0..timeline.tracks.len()).collect();
    priority.sort_by_key(|index| {
        (
            *index != selected_track,
            !timeline.tracks[*index].lead,
            *index,
        )
    });
    let mut shown_tracks: Vec<usize> = Vec::new();
    let mut hidden: Vec<&str> = Vec::new();
    for index in priority {
        let height: f32 = track_height(index);
        if height <= budget {
            budget -= height;
            shown_tracks.push(index);
        } else {
            hidden.push(&timeline.tracks[index].name);
        }
    }
    shown_tracks.sort_unstable();
    if !hidden.is_empty() {
        let note: String = format!("Hidden for room: {}", hidden.join(", "));
        canvas.text(
            &note,
            area.right_x_pixels - unit,
            area.bottom_y_pixels - 0.6 * unit,
            1.0 * unit,
            Align::Right,
            colors::problem(),
        )?;
    }
    if as_composed
        && let Some(note) = timeline
            .entries
            .get(session.selection.entry)
            .and_then(|entry: &EntryView| entry.bars_as_composed.repeat_signs_note())
    {
        canvas.text(
            &note.text,
            area.left_x_pixels + unit,
            area.bottom_y_pixels - 0.6 * unit,
            1.0 * unit,
            Align::Left,
            colors::problem(),
        )?;
    }

    if let Some(keys) = &keys {
        draw_section_keys(canvas, area, unit, keys)?;
    }
    let top: f32 = area.top_y_pixels + 0.5 * unit + keys_height;
    // Every bar in view that plays the selected section is tinted, the
    // other times through and other entries of it too: an edit changes
    // them all, so the tint shows what belongs together.
    let selected_section: Option<&str> = timeline
        .entries
        .get(session.selection.entry)
        .map(|entry: &EntryView| entry.section_name.as_str());
    let section_bar_lefts: Vec<f32> = shown
        .iter()
        .enumerate()
        .filter(|(_, strip_bar): &(usize, &StripBar)| {
            timeline
                .entries
                .get(strip_bar.entry)
                .map(|entry: &EntryView| entry.section_name.as_str())
                == selected_section
        })
        .map(|(column, _): (usize, &StripBar)| music_left + count_as_f32(column) * bar_width)
        .collect();
    let tint_section_bars =
        |canvas: &mut Canvas<'_>, tint_top: f32, tint_height: f32, color: [f32; 4]| {
            for bar_left in &section_bar_lefts {
                canvas.fill(rect(*bar_left, tint_top, bar_width, tint_height), color);
            }
        };
    tint_section_bars(
        canvas,
        top,
        area.bottom_y_pixels - top,
        colors::section_fill(),
    );
    // Bar numbers, section names at their starts, and the lead's chords.
    for (column, strip_bar) in shown.iter().enumerate() {
        let Some(entry) = timeline.entries.get(strip_bar.entry) else {
            continue;
        };
        let Some(bar) = entry.bars.get(strip_bar.bar) else {
            continue;
        };
        let bar_left: f32 = music_left + count_as_f32(column) * bar_width;
        // Where text on the top row may start in this bar: after the
        // section's name, at a section's start.
        let mut row_x: f32 = bar_left + 0.3 * unit;
        if strip_bar.bar == 0 {
            let pass: String = if entry.repeat_count > 1 {
                format!("  {} of {}", strip_bar.pass_number, entry.repeat_count)
            } else {
                String::new()
            };
            let label: String = format!("{}{pass}  {}", entry.section_name, key_label(entry));
            // The name has the room of its own bars in view, so it never
            // runs into the next section's name or past the strip.
            let section_bars_in_view: usize = shown[column..]
                .iter()
                .take_while(|other: &&StripBar| {
                    other.entry == strip_bar.entry && other.pass_number == strip_bar.pass_number
                })
                .count();
            let room: f32 = count_as_f32(section_bars_in_view) * bar_width - 0.6 * unit;
            canvas.text_fitted(
                &label,
                row_x,
                top + 0.9 * unit,
                1.0 * unit,
                room,
                colors::text_soft(),
            )?;
            row_x += canvas.text_width(&label, 1.0 * unit).min(room) + 1.0 * unit;
        }
        // Over the opening sign, while the group plays: which time through.
        if let Some(group) = playing_group
            && group.opening == *strip_bar
        {
            canvas.text(
                &format!("{} of {}", group.time_through, group.plays),
                row_x,
                top + 0.9 * unit,
                1.0 * unit,
                Align::Left,
                colors::playhead(),
            )?;
        }
        for chord in &bar.chords {
            let x: f32 = element_x(
                bar_left,
                bar_width,
                space,
                &spacings[column],
                chord.offset_ticks,
            );
            canvas.text(
                &chord.symbol,
                x,
                top + bracket_row + 3.0 * unit,
                1.5 * unit,
                Align::Left,
                colors::text(),
            )?;
            canvas.text(
                &chord.numeral,
                x,
                top + bracket_row + 4.4 * unit,
                1.0 * unit,
                Align::Left,
                colors::text_soft(),
            )?;
        }
        canvas.hit(
            rect(bar_left, top, bar_width, chord_row),
            HitTarget::Bar {
                entry: strip_bar.entry,
                bar: strip_bar.bar,
            },
        );
    }
    draw_repeat_brackets(
        canvas,
        &shown,
        &repeats,
        music_left,
        bar_width,
        top + 1.75 * unit,
        unit,
    )?;
    let mut track_top: f32 = top + chord_row + 0.5 * unit;
    for track_index in shown_tracks {
        let track: &TrackView = &timeline.tracks[track_index];
        let form: FormsInView = forms[track_index];
        let height: f32 = track_height(track_index);
        let selected: bool = (session.mode == Mode::SongHarmony && track.lead)
            || (session.mode != Mode::SongHarmony && track_index == selected_track);
        if selected {
            canvas.fill(
                rect(
                    area.left_x_pixels,
                    track_top,
                    area.right_x_pixels - area.left_x_pixels,
                    height - space,
                ),
                colors::panel_raised(),
            );
            // The selected track's background hides the tint below it.
            tint_section_bars(
                canvas,
                track_top,
                height - space,
                colors::section_fill_raised(),
            );
        }
        canvas.text(
            &track.name,
            area.left_x_pixels + 0.5 * unit,
            track_top + 1.3 * unit,
            1.1 * unit,
            Align::Left,
            if selected {
                colors::text()
            } else {
                colors::text_soft()
            },
        )?;
        canvas.hit(
            rect(area.left_x_pixels, track_top, header_width, height),
            HitTarget::Track(track_index),
        );
        // The composed form, and a control to change it.
        let form_label: &str = match (form.coupled, form.sampled) {
            (true, true) => "coupled + sampled",
            (false, true) => "sampled",
            (true, false) => "coupled",
            (false, false) => "rests",
        };
        let form_area: ScreenRect = rect(
            area.left_x_pixels + 0.3 * unit,
            track_top + 1.7 * unit,
            header_width - 1.0 * unit,
            1.3 * unit,
        );
        canvas.frame(form_area, 1.0, colors::border());
        canvas.text_fitted(
            form_label,
            form_area.left_x_pixels + 0.3 * unit,
            form_area.bottom_y_pixels - 0.35 * unit,
            0.85 * unit,
            form_area.right_x_pixels - form_area.left_x_pixels - 0.6 * unit,
            colors::text_soft(),
        )?;
        canvas.hit(form_area, HitTarget::LineForm(track_index));
        let (source_y, rhythm_y, staff_top_y): (Option<f32>, Option<f32>, f32) = if form.sampled {
            let source_y: f32 = track_top + SOURCE_ROW_SPACES * space;
            let rhythm_y: f32 = source_y + RHYTHM_LINE_SPACES * space;
            (
                Some(source_y),
                Some(rhythm_y),
                rhythm_y + STAFF_TOP_BELOW_RHYTHM_SPACES * space,
            )
        } else {
            (None, None, track_top + COUPLED_STAFF_TOP_SPACES * space)
        };
        let first_bottom_y: f32 = staff_top_y + STAFF_HEIGHT_SPACES * space;
        let layout: TrackLayout = TrackLayout {
            top_y: rhythm_y.map_or(staff_top_y - 2.0 * space, |y: f32| y - 2.5 * space),
            source_y,
            rhythm_y,
            staves: staves_of(track.clef, first_bottom_y, space),
            space,
            music_left,
            bar_width,
            header_left: area.left_x_pixels,
        };
        // Where a section's lines' repeat signs differ, each line shows its
        // own; elsewhere every line shows the section's.
        let track_repeats: Vec<BarRepeats> = shown
            .iter()
            .zip(&repeats)
            .map(|(strip_bar, shared): (&StripBar, &BarRepeats)| {
                let differing: bool = as_composed
                    && timeline
                        .entries
                        .get(strip_bar.entry)
                        .is_some_and(|entry: &EntryView| {
                            matches!(entry.bars_as_composed, BarsAsComposed::LinesDiffer { .. })
                        });
                if differing {
                    line_bar_repeats(timeline, strip_bar, &track.name)
                } else {
                    *shared
                }
            })
            .collect();
        draw_track(
            canvas,
            &layout,
            timeline,
            &shown,
            &spacings,
            &track_repeats,
            track_index,
            session,
            play,
            place,
        )?;
        track_top += height;
    }
    Ok(())
}

/// Which composed forms a track has in the bars in view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FormsInView {
    coupled: bool,
    sampled: bool,
}

fn forms_in_view(timeline: &Timeline, shown: &[StripBar], track_index: usize) -> FormsInView {
    let mut forms: FormsInView = FormsInView {
        coupled: false,
        sampled: false,
    };
    for strip_bar in shown {
        if let Some(track_bar) = timeline
            .entries
            .get(strip_bar.entry)
            .and_then(|entry: &EntryView| entry.bars.get(strip_bar.bar))
            .and_then(|bar: &BarView| bar.tracks.get(track_index))
            .filter(|track_bar: &&TrackBarView| track_bar.has_line)
        {
            if track_bar.sampled {
                forms.sampled = true;
            } else {
                forms.coupled = true;
            }
        }
    }
    forms
}

/// Where a track's lines go.
struct TrackLayout {
    /// The top of the track's music: where a selected note's column starts.
    top_y: f32,
    /// The sample source row's baseline, when a sampled bar is in view.
    source_y: Option<f32>,
    /// The rhythm line, when a sampled bar is in view.
    rhythm_y: Option<f32>,
    staves: Vec<Staff>,
    space: f32,
    music_left: f32,
    bar_width: f32,
    header_left: f32,
}

/// One five-line staff of a track.
#[derive(Debug, Clone, Copy)]
struct Staff {
    clef: Clef,
    /// The bottom line's height.
    bottom_y: f32,
    space: f32,
}

impl Staff {
    fn step_y(&self, step: i32) -> f32 {
        // Steps are half spaces; small counts, exact in f32.
        #[allow(clippy::cast_precision_loss)]
        let steps: f32 = step as f32;
        self.bottom_y - steps * self.space / 2.0
    }

    /// Steps of a pitch above the bottom line: diatonic places from C0,
    /// less the bottom line's.
    fn step_of(&self, pitch: Pitch) -> i32 {
        let place: i32 = i32::from(pitch.octave()) * 7 + letter_index(pitch.name().letter());
        let bottom_line: i32 = match self.clef {
            // E4, G2, F3 (alto: C4 on the middle line), D3 (tenor).
            Clef::Treble | Clef::Percussion | Clef::Grand => 4 * 7 + 2,
            Clef::Bass => 2 * 7 + 4,
            Clef::Alto => 3 * 7 + 3,
            Clef::Tenor => 3 * 7 + 1,
        };
        place - bottom_line
    }
}

/// The selected section's own key and the keys song composition entries
/// play it in, each with the first entry that plays it so, for the Section
/// Editor's header (Editor Draft, "The section's key in F3").
struct SectionKeys {
    own: Key,
    /// The first entry that plays the section in its own key, if any does.
    own_entry: Option<usize>,
    /// Each other key an entry plays it in, once, with the first such
    /// entry of the composition.
    transpositions: Vec<(Key, usize)>,
    /// The key drawn: the section's own, or the selected entry's.
    drawn: Option<Key>,
    /// The section is shown as composed, not as an entry plays it.
    as_composed: bool,
    /// The tempo the section writes itself, as written.
    tempo_words: Option<String>,
}

/// Height of one line of the key header.
const KEY_LINE_UNITS: f32 = 2.0;

impl SectionKeys {
    fn height(&self, unit: f32) -> f32 {
        // One line for the section key, one per transposition, and a gap.
        (count_as_f32(1 + self.transpositions.len()) * KEY_LINE_UNITS + 0.6) * unit
    }
}

fn section_keys(session: &Session) -> Option<SectionKeys> {
    let selected: &EntryView = session.timeline().entries.get(session.selection.entry)?;
    let own: Key = selected.section_key?;
    let mut own_entry: Option<usize> = None;
    let mut transpositions: Vec<(Key, usize)> = Vec::new();
    // The keys the composition's entries play the section in, whichever
    // view the editors show.
    for (index, entry) in session.composition().entries.iter().enumerate() {
        if entry.muted || entry.section_name != selected.section_name {
            continue;
        }
        let Some(key) = entry.key else {
            continue;
        };
        if key == own {
            own_entry = own_entry.or(Some(index));
        } else if !transpositions
            .iter()
            .any(|(listed, _): &(Key, usize)| *listed == key)
        {
            transpositions.push((key, index));
        }
    }
    Some(SectionKeys {
        own,
        own_entry,
        transpositions,
        drawn: selected.key,
        as_composed: session.composed_section().is_some(),
        tempo_words: selected.section_tempo_words.clone(),
    })
}

/// `Section Key: C major`, prominent, and below it each transposition; the
/// one drawn is marked. A click on the Section Key shows the section as
/// composed; a click on a transposition selects the first entry that plays
/// it so.
fn draw_section_keys(
    canvas: &mut Canvas<'_>,
    area: ScreenRect,
    unit: f32,
    keys: &SectionKeys,
) -> Result<(), RenderError> {
    let left: f32 = area.left_x_pixels + 0.5 * unit;
    let mut line_top: f32 = area.top_y_pixels + 0.3 * unit;
    // The section's own tempo beside its key; it plays where an entry asks
    // for it (Song Notation, section 5).
    let tempo: String = keys.tempo_words.as_deref().map_or_else(
        || String::from("Section Tempo: none"),
        |words: &str| format!("Section Tempo: {words}"),
    );
    let own_note: &str = match (keys.as_composed, keys.own_entry) {
        (true, _) => "   (as composed)",
        (false, Some(_)) => "",
        (false, None) => "   (every entry transposes it)",
    };
    let mut lines: Vec<(String, f32, HitTarget, bool)> = vec![(
        format!(
            "Section Key: {}{own_note}     {tempo}",
            key_label_of(keys.own)
        ),
        1.35,
        HitTarget::SectionAsComposed,
        keys.as_composed || keys.drawn == Some(keys.own),
    )];
    for (key, entry) in &keys.transpositions {
        lines.push((
            format!("Transposition: {}", key_label_of(*key)),
            1.15,
            HitTarget::CompositionEntry(*entry),
            !keys.as_composed && keys.drawn == Some(*key),
        ));
    }
    for (text, em_units, target, drawn) in lines {
        let em: f32 = em_units * unit;
        let width: f32 = canvas.text_width(&text, em) + 1.6 * unit;
        let line: ScreenRect = rect(left, line_top, width, (KEY_LINE_UNITS - 0.2) * unit);
        if drawn {
            canvas.fill(line, colors::selection_fill());
            canvas.frame(line, 1.0, colors::selection_edge());
        }
        canvas.text(
            &text,
            left + 0.8 * unit,
            line_top + 1.35 * unit,
            em,
            Align::Left,
            if drawn {
                colors::text()
            } else {
                colors::text_soft()
            },
        )?;
        canvas.hit(line, target);
        line_top += KEY_LINE_UNITS * unit;
    }
    Ok(())
}

fn letter_index(letter: NoteLetter) -> i32 {
    match letter {
        NoteLetter::C => 0,
        NoteLetter::D => 1,
        NoteLetter::E => 2,
        NoteLetter::F => 3,
        NoteLetter::G => 4,
        NoteLetter::A => 5,
        NoteLetter::B => 6,
    }
}

/// A grand staff is a treble staff over a bass staff; any other clef is
/// one staff.
fn staves_of(clef: Clef, first_bottom_y: f32, space: f32) -> Vec<Staff> {
    match clef {
        Clef::Grand => vec![
            Staff {
                clef: Clef::Treble,
                bottom_y: first_bottom_y,
                space,
            },
            Staff {
                clef: Clef::Bass,
                bottom_y: first_bottom_y + SECOND_STAFF_SPACES * space,
                space,
            },
        ],
        other => vec![Staff {
            clef: other,
            bottom_y: first_bottom_y,
            space,
        }],
    }
}

/// Where a time in the bar stands across the screen, by the bar's
/// engraving spacing.
fn element_x(
    bar_left: f32,
    bar_width: f32,
    space: f32,
    spacing: &BarSpacing,
    offset_ticks: u64,
) -> f32 {
    // Room after the barline for a key signature or accidental.
    bar_left + 2.2 * space + spacing.fraction_at(offset_ticks) * (bar_width - 3.4 * space)
}

/// The bar's spacing, from the starts of every track's elements in it, so
/// notes that sound together line up on every staff. A bar held over full
/// on one track spreads them all over its longer time.
fn spacing_of(bar: &BarView) -> BarSpacing {
    let starts_ticks: Vec<u64> = bar
        .tracks
        .iter()
        .filter(|track_bar: &&TrackBarView| track_bar.has_line)
        .flat_map(|track_bar: &TrackBarView| track_bar.elements.iter())
        .map(|element: &ElementView| element.offset_ticks)
        .collect();
    let span_ticks: u64 = bar
        .tracks
        .iter()
        .map(|track_bar: &TrackBarView| held_ticks(track_bar, bar))
        .max()
        .unwrap_or(bar.length_ticks);
    BarSpacing::of(&starts_ticks, span_ticks)
}

// Each argument is a separate, named quantity of the layout. A layout
// reads top to bottom, as the screen does; split up it would scatter one
// picture over several functions.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn draw_track(
    canvas: &mut Canvas<'_>,
    layout: &TrackLayout,
    timeline: &Timeline,
    shown: &[StripBar],
    spacings: &[BarSpacing],
    repeats: &[BarRepeats],
    track_index: usize,
    session: &Session,
    play: &PlayView,
    place: Option<TimelinePlace>,
) -> Result<(), RenderError> {
    let space: f32 = layout.space;
    let right: f32 = layout.music_left + layout.bar_width * count_as_f32(shown.len());
    let first_entry: Option<&EntryView> = shown
        .first()
        .and_then(|bar| timeline.entries.get(bar.entry));
    let first_key: Option<Key> = first_entry.and_then(|entry| entry.key);
    let first_meter: Option<TimeSignature> = first_entry.and_then(|entry| entry.meter);
    // The sample source row and the rhythm line, for sampled bars: named
    // in the header (the source's origin and play mode), the rhythm line
    // with its percussion clef. Their lines are drawn bar by bar, only
    // where the track is sampled.
    if let Some(source_y) = layout.source_y {
        canvas.text(
            "source: own, static",
            layout.header_left + 0.5 * space,
            source_y,
            0.8 * space,
            Align::Left,
            colors::text_faint(),
        )?;
    }
    if let Some(rhythm_y) = layout.rhythm_y {
        canvas.music(
            PERCUSSION_CLEF,
            layout.header_left + 1.0 * space,
            rhythm_y,
            3.0 * space,
            colors::note(),
        )?;
        if let Some(staff) = layout.staves.last() {
            // The staff shows the notes the rhythm takes from the source,
            // not notes composed on it.
            canvas.text_fitted(
                "notes from source + rhythm",
                layout.header_left + 0.5 * space,
                staff.step_y(-5),
                0.8 * space,
                (HEADER_SPACES - 1.0) * space,
                colors::text_faint(),
            )?;
        }
    }
    for staff in &layout.staves {
        for line in 0..5 {
            let y: f32 = staff.step_y(line * 2);
            canvas.line(
                (layout.header_left + space, y),
                (right, y),
                1.0,
                colors::staff_line(),
            );
        }
        let (clef_glyph, clef_step): (char, i32) = match staff.clef {
            Clef::Bass => (F_CLEF, 6),
            Clef::Percussion => (PERCUSSION_CLEF, 4),
            _ => (G_CLEF, 2),
        };
        canvas.music(
            clef_glyph,
            layout.header_left + 1.0 * space,
            staff.step_y(clef_step),
            4.0 * space,
            colors::note(),
        )?;
        let mut time_x: f32 = layout.header_left + KEY_SIGNATURE_X_SPACES * space;
        if let Some(key) = first_key {
            draw_key_signature(canvas, *staff, key, time_x)?;
            let count: usize = usize::from(KeySignature::of(key).fifths().unsigned_abs());
            time_x += count_as_f32(count) * ACCIDENTAL_STEP_SPACES * space;
        }
        if let Some(meter) = first_meter {
            draw_time_signature(canvas, *staff, meter, time_x + 0.6 * space)?;
        }
    }
    let mut previous_key: Option<Key> = first_key;
    // A repeated entry shows its bars once per pass, but the selection is
    // a bar of the section, so it is marked in one pass only: the pass
    // playing, else the one it was selected in.
    let selected_pass: u32 = match (play.playing, place) {
        (true, Some(place)) if place.entry_index == session.selection.entry => place.pass_number,
        _ => session.selection.pass_number,
    };
    // Every element as drawn, in strip order, for the ties and slurs.
    let mut placed: Vec<PlacedElement> = Vec::new();
    for (column, strip_bar) in shown.iter().enumerate() {
        let Some(entry) = timeline.entries.get(strip_bar.entry) else {
            continue;
        };
        let Some(bar) = entry.bars.get(strip_bar.bar) else {
            continue;
        };
        let bar_left: f32 = layout.music_left + count_as_f32(column) * layout.bar_width;
        let section_start: bool = strip_bar.bar == 0;
        let key_changes: bool = entry.key.is_some() && entry.key != previous_key && column > 0;
        // A repeat sign takes the place of the barline where it stands.
        let closes_before: bool = column
            .checked_sub(1)
            .and_then(|previous: usize| repeats.get(previous))
            .is_some_and(|before: &BarRepeats| before.closes_after_plays.is_some());
        let opens: bool = repeats
            .get(column)
            .is_some_and(|here: &BarRepeats| here.opens);
        // Red when either sign at this barline is a differing line's own.
        let differs: bool = repeats
            .get(column)
            .is_some_and(|here: &BarRepeats| here.differs)
            || column
                .checked_sub(1)
                .and_then(|previous: usize| repeats.get(previous))
                .is_some_and(|before: &BarRepeats| before.differs);
        if closes_before || opens {
            draw_repeat_barline(canvas, layout, bar_left, closes_before, opens, differs)?;
        } else {
            draw_barlines(canvas, layout, bar_left, section_start);
        }
        // This line's repeat playing again, where the lines differ: not a
        // bar of its text, so it is told apart from the bars that are.
        if repeats
            .get(column)
            .is_some_and(|here: &BarRepeats| here.replay)
        {
            let bottom: f32 = layout
                .staves
                .last()
                .map_or(layout.top_y, |staff| staff.step_y(-4));
            canvas.fill(
                rect(
                    bar_left,
                    layout.top_y,
                    layout.bar_width,
                    bottom - layout.top_y,
                ),
                colors::with_alpha(colors::problem(), 0.12),
            );
        }
        if key_changes && let Some(key) = entry.key {
            for staff in &layout.staves {
                draw_key_signature(canvas, *staff, key, bar_left + 0.4 * space)?;
            }
        }
        previous_key = entry.key.or(previous_key);
        let Some(track_bar) = bar.tracks.get(track_index) else {
            continue;
        };
        let spacing: &BarSpacing = &spacings[column];
        let selected_bar: bool = strip_bar.pass_number == selected_pass
            && session
                .selection
                .contains_bar(strip_bar.entry, strip_bar.bar);
        // A range of bars (Shift+Left/Right) is shaded on the selected
        // track, lighter than the selected note, so both can be seen. In
        // Track Harmony, edited bar by bar, a single bar is shaded too.
        if selected_bar
            && (session.selection.bar_count() > 1 || session.mode == Mode::TrackHarmony)
            && track_index == session.selection.track
        {
            let top: f32 = layout.top_y;
            let bottom: f32 = layout
                .staves
                .last()
                .map_or(layout.top_y, |staff| staff.step_y(-5));
            canvas.fill(
                rect(bar_left, top, layout.bar_width, bottom - top),
                colors::with_alpha(colors::selection_fill(), 0.5),
            );
        }
        placed.extend(draw_bar_music(
            canvas,
            layout,
            entry,
            bar,
            track_bar,
            bar_left,
            spacing,
            strip_bar,
            track_index,
            session,
            selected_bar,
        )?);
        if play.playing
            && let Some(place) = place
            && place.entry_index == strip_bar.entry
            && place.pass_number == strip_bar.pass_number
            && place.bar_index == strip_bar.bar
        {
            let x: f32 = element_x(
                bar_left,
                layout.bar_width,
                space,
                spacing,
                place.offset_ticks,
            );
            let bottom: f32 = layout
                .staves
                .last()
                .map_or(layout.top_y, |staff| staff.step_y(-4));
            canvas.line((x, layout.top_y), (x, bottom), 3.0, colors::playhead());
        }
    }
    draw_ties_and_slurs(canvas, &placed, right - 0.5 * space, colors::note());
    draw_octave_lines(canvas, layout, timeline, shown, spacings, track_index)?;
    let end_x: f32 = right;
    if let Some(last) = repeats
        .last()
        .filter(|last: &&BarRepeats| last.closes_after_plays.is_some())
    {
        draw_repeat_barline(canvas, layout, end_x, true, false, last.differs)?;
    } else {
        draw_barlines(canvas, layout, end_x, false);
    }
    Ok(())
}

/// A repeat barline at `x`, as standard notation engraves it (Bravura's
/// engraving defaults, in staff spaces): a thick line at `x`; for a group
/// closing before `x`, a thin line and the repeat dots to its left; for one
/// opening after it, the same to its right. Both, back to back, share the
/// thick line. Red where the section's lines' repeat signs differ.
fn draw_repeat_barline(
    canvas: &mut Canvas<'_>,
    layout: &TrackLayout,
    x: f32,
    closes_before: bool,
    opens: bool,
    differs: bool,
) -> Result<(), RenderError> {
    let (line_color, dot_color): ([f32; 4], [f32; 4]) = if differs {
        (colors::problem(), colors::problem())
    } else {
        (colors::staff_line(), colors::note())
    };
    let space: f32 = layout.space;
    let thick: f32 = THICK_BARLINE_SPACES * space;
    // From the thick line's middle to the thin line's middle.
    let thin_offset: f32 =
        thick / 2.0 + THIN_THICK_SEPARATION_SPACES * space + THIN_BARLINE_PIXELS / 2.0;
    // From the thin line's middle to the near edge of the dots.
    let dot_offset: f32 = THIN_BARLINE_PIXELS / 2.0 + REPEAT_DOT_SEPARATION_SPACES * space;
    let dot_width: f32 = REPEAT_DOT_WIDTH_SPACES * space;
    let mut sides: Vec<f32> = Vec::new();
    if closes_before {
        sides.push(-1.0);
    }
    if opens {
        sides.push(1.0);
    }
    let mut vertical = |top: f32, bottom: f32| {
        canvas.line((x, top), (x, bottom), thick, line_color);
        for side in &sides {
            let thin_x: f32 = x + side * thin_offset;
            canvas.line(
                (thin_x, top),
                (thin_x, bottom),
                THIN_BARLINE_PIXELS,
                line_color,
            );
        }
    };
    if let Some(rhythm_y) = layout.rhythm_y {
        vertical(rhythm_y - 1.2 * space, rhythm_y + 1.2 * space);
    }
    for staff in &layout.staves {
        vertical(staff.step_y(8), staff.step_y(0));
    }
    for side in &sides {
        let thin_x: f32 = x + side * thin_offset;
        // The dots' left edge: past the thin line on the side they stand.
        let dots_x: f32 = if *side > 0.0 {
            thin_x + dot_offset
        } else {
            thin_x - dot_offset - dot_width
        };
        // A one-line rhythm line takes a dot in the space above and below.
        if let Some(rhythm_y) = layout.rhythm_y {
            for dot_y in [rhythm_y - 0.5 * space, rhythm_y + 0.5 * space] {
                canvas.music(REPEAT_DOT, dots_x, dot_y, 4.0 * space, dot_color)?;
            }
        }
        // The two dots stand in the second and third spaces, drawn from the
        // bottom line.
        for staff in &layout.staves {
            canvas.music(REPEAT_DOTS, dots_x, staff.step_y(0), 4.0 * space, dot_color)?;
        }
    }
    Ok(())
}

/// A run of elements under one octave annotation, while it is drawn.
struct OctaveRun {
    shift_octaves: i8,
    start_x: f32,
    /// Where the run's last element ends across the screen.
    end_x: f32,
}

/// The octave annotations as print engraves them: `8va` and a dashed line
/// above the staff over the notes `+8va` moves up, `8vb` and a dashed line
/// below for `-8va` (`15ma`, `15mb` for two octaves), each closed by a hook;
/// `loco` where the line comes back to its written octave within a section.
fn draw_octave_lines(
    canvas: &mut Canvas<'_>,
    layout: &TrackLayout,
    timeline: &Timeline,
    shown: &[StripBar],
    spacings: &[BarSpacing],
    track_index: usize,
) -> Result<(), RenderError> {
    let space: f32 = layout.space;
    let mut run: Option<OctaveRun> = None;
    let mut previous_entry: Option<usize> = None;
    for (column, strip_bar) in shown.iter().enumerate() {
        let Some(bar) = timeline
            .entries
            .get(strip_bar.entry)
            .and_then(|entry: &EntryView| entry.bars.get(strip_bar.bar))
        else {
            continue;
        };
        let Some(track_bar) = bar.tracks.get(track_index).filter(|bar| bar.has_line) else {
            continue;
        };
        // Annotations belong to a section's line: a new section starts plain.
        if previous_entry != Some(strip_bar.entry) {
            if let Some(ended) = run.take() {
                draw_octave_run(canvas, layout, &ended)?;
            }
            previous_entry = Some(strip_bar.entry);
        }
        let bar_left: f32 = layout.music_left + count_as_f32(column) * layout.bar_width;
        for element in &track_bar.elements {
            let x: f32 = element_x(
                bar_left,
                layout.bar_width,
                space,
                &spacings[column],
                element.offset_ticks,
            );
            let shift: i8 = element.octave_shift_octaves;
            match &mut run {
                Some(current) if current.shift_octaves == shift => {
                    current.end_x = x + NOTEHEAD_SPACES * space;
                    continue;
                }
                _ => {}
            }
            if let Some(ended) = run.take() {
                draw_octave_run(canvas, layout, &ended)?;
                if shift == 0 {
                    draw_octave_word(canvas, layout, "loco", x, ended.shift_octaves > 0)?;
                }
            }
            if shift != 0 {
                run = Some(OctaveRun {
                    shift_octaves: shift,
                    start_x: x,
                    end_x: x + NOTEHEAD_SPACES * space,
                });
            }
        }
    }
    if let Some(ended) = run {
        draw_octave_run(canvas, layout, &ended)?;
    }
    Ok(())
}

/// Where an octave line stands: above the top staff, or below the bottom one.
fn octave_line_y(layout: &TrackLayout, above: bool) -> f32 {
    if above {
        layout.staves.first().map_or(layout.top_y, |staff: &Staff| {
            staff.step_y(TOP_LINE_STEP + 5)
        })
    } else {
        layout
            .staves
            .last()
            .map_or(layout.top_y, |staff: &Staff| staff.step_y(-5))
    }
}

/// Draws `word` where an octave line stands; returns its width.
fn draw_octave_word(
    canvas: &mut Canvas<'_>,
    layout: &TrackLayout,
    word: &str,
    x: f32,
    above: bool,
) -> Result<f32, RenderError> {
    canvas.text(
        word,
        x,
        octave_line_y(layout, above),
        1.2 * layout.space,
        Align::Left,
        colors::text_soft(),
    )
}

/// The label, the dashed line to the run's end, and the hook that closes it
/// (down from a line above the staff, up from one below).
fn draw_octave_run(
    canvas: &mut Canvas<'_>,
    layout: &TrackLayout,
    run: &OctaveRun,
) -> Result<(), RenderError> {
    let space: f32 = layout.space;
    let above: bool = run.shift_octaves > 0;
    let label: &str = match run.shift_octaves {
        1 => "8va",
        -1 => "8vb",
        shift if shift > 0 => "15ma",
        _ => "15mb",
    };
    let label_width: f32 = draw_octave_word(canvas, layout, label, run.start_x, above)?;
    // The dashed line runs at the middle of the label's height.
    let line_y: f32 = octave_line_y(layout, above) - 0.4 * space;
    let mut dash_x: f32 = run.start_x + label_width + 0.4 * space;
    let end_x: f32 = run.end_x.max(dash_x + space);
    while dash_x < end_x {
        let dash_end_x: f32 = (dash_x + 0.6 * space).min(end_x);
        canvas.line(
            (dash_x, line_y),
            (dash_end_x, line_y),
            1.0,
            colors::text_soft(),
        );
        dash_x += space;
    }
    let hook_y: f32 = if above {
        line_y + space
    } else {
        line_y - space
    };
    canvas.line((end_x, line_y), (end_x, hook_y), 1.0, colors::text_soft());
    Ok(())
}

fn draw_barlines(canvas: &mut Canvas<'_>, layout: &TrackLayout, x: f32, double: bool) {
    let space: f32 = layout.space;
    if let Some(rhythm_y) = layout.rhythm_y {
        canvas.line(
            (x, rhythm_y - 1.2 * space),
            (x, rhythm_y + 1.2 * space),
            1.5,
            colors::staff_line(),
        );
    }
    for staff in &layout.staves {
        canvas.line(
            (x, staff.step_y(8)),
            (x, staff.step_y(0)),
            1.5,
            colors::staff_line(),
        );
        if double {
            canvas.line(
                (x + 0.4 * space, staff.step_y(8)),
                (x + 0.4 * space, staff.step_y(0)),
                1.5,
                colors::staff_line(),
            );
        }
    }
}

/// The meter's two numbers, centred on the second and fourth lines.
fn draw_time_signature(
    canvas: &mut Canvas<'_>,
    staff: Staff,
    meter: TimeSignature,
    x: f32,
) -> Result<(), RenderError> {
    let em: f32 = 4.0 * staff.space;
    for (number, step) in [
        (meter.pulses_per_bar(), 6),
        (meter.pulses_per_whole_note(), 2),
    ] {
        let mut digit_x: f32 = x;
        for digit in number.to_string().chars() {
            let glyph: char = digit
                .to_digit(10)
                .and_then(|value: u32| char::from_u32(TIME_SIGNATURE_DIGIT_ZERO + value))
                .unwrap_or('\u{E080}');
            canvas.music(glyph, digit_x, staff.step_y(step), em, colors::note())?;
            digit_x += canvas.music_advance(glyph, em);
        }
    }
    Ok(())
}

/// Treble-clef places of each sharp and flat in signature order, in steps
/// from the bottom line (F♯ on the top line, B♭ on the middle line); the
/// bass clef's are two steps lower.
const SHARP_STEPS: [i32; 7] = [8, 5, 9, 6, 3, 7, 4];
const FLAT_STEPS: [i32; 7] = [4, 7, 3, 6, 2, 5, 1];

/// The sharps or flats of a key, in their standard places on the staff.
fn draw_key_signature(
    canvas: &mut Canvas<'_>,
    staff: Staff,
    key: Key,
    x: f32,
) -> Result<(), RenderError> {
    let (accidental, letters) = KeySignature::of(key).drawn_accidentals();
    let clef_shift: i32 = if staff.clef == Clef::Bass { -2 } else { 0 };
    let (glyph, steps): (char, &[i32; 7]) = match accidental {
        Accidental::Flat => (FLAT, &FLAT_STEPS),
        Accidental::Sharp | Accidental::Natural => (SHARP, &SHARP_STEPS),
    };
    for (index, _) in letters.iter().enumerate() {
        let step: i32 = steps[index] + clef_shift;
        canvas.music(
            glyph,
            x + count_as_f32(index) * ACCIDENTAL_STEP_SPACES * staff.space,
            staff.step_y(step),
            4.0 * staff.space,
            colors::note(),
        )?;
    }
    Ok(())
}

// Each argument is a separate, named quantity of the layout, and the bar
// reads top to bottom as the screen does.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn draw_bar_music(
    canvas: &mut Canvas<'_>,
    layout: &TrackLayout,
    entry: &EntryView,
    bar: &BarView,
    track_bar: &TrackBarView,
    bar_left: f32,
    spacing: &BarSpacing,
    strip_bar: &StripBar,
    track_index: usize,
    session: &Session,
    selected_bar: bool,
) -> Result<Vec<PlacedElement>, RenderError> {
    let space: f32 = layout.space;
    if !track_bar.has_line {
        // A track with no line in a section rests: a whole-bar rest.
        let x: f32 = bar_left + layout.bar_width / 2.0 - space;
        for staff in &layout.staves {
            canvas.music(
                REST_WHOLE,
                x,
                staff.step_y(6),
                4.0 * space,
                colors::text_faint(),
            )?;
        }
        return Ok(Vec::new());
    }
    let mut placed: Vec<PlacedElement> = Vec::new();
    let signature: Option<KeySignature> = entry.key.map(KeySignature::of);
    let sampled_rows: Option<(f32, f32)> = layout
        .source_y
        .zip(layout.rhythm_y)
        .filter(|_| track_bar.sampled);
    if let Some((source_y, rhythm_y)) = sampled_rows {
        canvas.line(
            (bar_left, rhythm_y),
            (bar_left + layout.bar_width, rhythm_y),
            1.0,
            colors::staff_line(),
        );
        // The source as composed: each chord or note where its even share
        // of the bar starts.
        for part in &track_bar.source {
            let x: f32 = element_x(
                bar_left,
                layout.bar_width,
                space,
                spacing,
                part.offset_ticks,
            );
            canvas.text(
                &part.label,
                x,
                source_y,
                1.1 * space,
                Align::Left,
                colors::text_soft(),
            )?;
        }
    }
    // A bar held over full spreads all its notes over the bar's width.
    if held_ticks(track_bar, bar) > bar.length_ticks {
        draw_held_end(canvas, layout, bar_left, spacing, bar.length_ticks);
    }
    for written_element in &track_bar.elements {
        let bar_rest: Option<ElementView> = whole_bar_rest(track_bar, bar, written_element);
        let element: &ElementView = bar_rest.as_ref().unwrap_or(written_element);
        let x: f32 = match bar_rest {
            Some(_) => bar_left + 0.5 * (layout.bar_width - REST_WHOLE_SPACES * space),
            None => element_x(
                bar_left,
                layout.bar_width,
                space,
                spacing,
                element.offset_ticks,
            ),
        };
        let is_selected: bool =
            element_selected(session, strip_bar, track_index, element, selected_bar);
        let top: f32 = layout.top_y;
        let bottom: f32 = layout
            .staves
            .last()
            .map_or(layout.top_y, |staff| staff.step_y(-5));
        let column: ScreenRect = rect(x - 0.6 * space, top, 2.6 * space, bottom - top);
        if is_selected {
            canvas.fill(column, colors::selection_fill());
            canvas.frame(column, 1.0, colors::selection_edge());
        }
        canvas.hit(
            column,
            HitTarget::Element {
                entry: strip_bar.entry,
                bar: strip_bar.bar,
                track: track_index,
                element: element.line_element_index,
                pass_number: strip_bar.pass_number,
            },
        );
        if let Some((_, rhythm_y)) = sampled_rows {
            draw_slash(canvas, element, x, rhythm_y, space)?;
        }
        let mut staves_holding: Vec<StaffNotes> = Vec::new();
        for (staff_index, staff) in layout.staves.iter().enumerate() {
            if let Some(notes) = draw_notes(
                canvas,
                *staff,
                staff_index,
                element,
                x,
                signature,
                layout.staves.len() > 1,
            )? {
                staves_holding.push(notes);
            }
        }
        // The marks go on the pitch staff too, at the notes (EFS-1.5c).
        if let (Some(top), Some(bottom)) = (staves_holding.first(), staves_holding.last()) {
            let marks_top_y: f32 = draw_staff_marks(
                canvas,
                element.marks,
                top.anchor,
                bottom.anchor,
                element_color(element),
            )?;
            // Coupled: the triplet's 3 stands above the staff, clear of the
            // marks.
            if sampled_rows.is_none()
                && let Some(staff) = layout.staves.first()
            {
                let triplet_y: f32 = staff.step_y(15).min(marks_top_y - 0.5 * space);
                draw_triplet(canvas, element, x, triplet_y, space)?;
            }
        }
        placed.push(PlacedElement {
            staves: staves_holding,
            rest: element.rest,
            tied_to_next: element.tied_to_next,
            legato: element.marks.legato(),
        });
    }
    Ok(placed)
}

/// A rest that fills the bar alone, as engraving draws it: in any meter a
/// whole rest with no dots (a bar of 3/4 written `r:h.` included), centred in
/// the bar by the caller (its x is the bar's centre less half the rest's
/// width). `None` for any other element.
fn whole_bar_rest(
    track_bar: &TrackBarView,
    bar: &BarView,
    element: &ElementView,
) -> Option<ElementView> {
    let fills_the_bar: bool =
        element.rest && track_bar.elements.len() == 1 && element.length_ticks == bar.length_ticks;
    fills_the_bar.then(|| ElementView {
        value: Some(NoteValue::new(BaseValue::Whole, 0)),
        ..element.clone()
    })
}

/// Whether the Section Editor has `element` selected: one of the selected
/// notes, in the time through the selection was made in when one note is
/// selected, in every time through when several are.
fn element_selected(
    session: &Session,
    strip_bar: &StripBar,
    track_index: usize,
    element: &ElementView,
    selected_bar: bool,
) -> bool {
    let first: usize = session
        .selection
        .element
        .min(session.selection.last_element);
    let last: usize = session
        .selection
        .element
        .max(session.selection.last_element);
    session.mode == Mode::SectionEditor
        && strip_bar.entry == session.selection.entry
        && track_index == session.selection.track
        && (first..=last).contains(&element.line_element_index)
        && (selected_bar || first != last)
}

/// The ticks a track's bar spreads its notes over: the bar's length, or
/// more while the bar is held over full in the editor.
fn held_ticks(track_bar: &TrackBarView, bar: &BarView) -> u64 {
    track_bar
        .elements
        .iter()
        .map(|element: &ElementView| element.offset_ticks + element.length_ticks)
        .max()
        .unwrap_or(0)
        .max(bar.length_ticks)
}

/// A red line where a bar held over full would normally end.
fn draw_held_end(
    canvas: &mut Canvas<'_>,
    layout: &TrackLayout,
    bar_left: f32,
    spacing: &BarSpacing,
    bar_length_ticks: u64,
) {
    let space: f32 = layout.space;
    let end_x: f32 =
        element_x(bar_left, layout.bar_width, space, spacing, bar_length_ticks) - 0.4 * space;
    for staff in &layout.staves {
        canvas.line(
            (end_x, staff.step_y(10)),
            (end_x, staff.step_y(-2)),
            2.0,
            colors::problem(),
        );
    }
}

/// The element on the rhythm line: a slash notehead with its stem and
/// flag, or a rest.
fn draw_slash(
    canvas: &mut Canvas<'_>,
    element: &ElementView,
    x: f32,
    line_y: f32,
    space: f32,
) -> Result<(), RenderError> {
    let rhythm_space: f32 = 0.75 * space;
    let em: f32 = 4.0 * rhythm_space;
    // The rhythm line is composed, so it has the composed notes' colour.
    let color: [f32; 4] = colors::note();
    let base: Option<BaseValue> = element.value.map(NoteValue::base);
    // Above the rhythm line's stem and flag: where its marks start.
    let marks_clear_y: f32 = line_y - 3.6 * rhythm_space;
    if element.rest {
        draw_rest(canvas, base, x, line_y, em, colors::text_soft())?;
        // A dotted rest carries its dots, as a dotted note does.
        draw_dots(
            canvas,
            element.value,
            x + 2.0 * rhythm_space,
            line_y - 0.5 * rhythm_space,
            em,
            rhythm_space,
            colors::text_soft(),
        )?;
        // A rest carries no mark; drawing them draws nothing, and gives the
        // top the triplet bracket clears.
        let centre_x: f32 = x + canvas.music_advance(REST_QUARTER, em) / 2.0;
        let marks_top_y: f32 = draw_rhythm_marks(
            canvas,
            element.marks,
            centre_x,
            marks_clear_y,
            rhythm_space,
            color,
        )?;
        return draw_triplet(canvas, element, x, marks_top_y, space);
    }
    let glyph: char = match base {
        Some(BaseValue::Whole) => SLASH_WHOLE,
        Some(BaseValue::Half) => SLASH_HALF,
        _ => SLASH_BLACK,
    };
    canvas.music(glyph, x, line_y + rhythm_space, em, color)?;
    let centre_x: f32 = x + canvas.music_advance(glyph, em) / 2.0;
    if base != Some(BaseValue::Whole) {
        let stem_x: f32 = x + if base == Some(BaseValue::Half) {
            3.12
        } else {
            1.46
        } * rhythm_space;
        let stem_top: f32 = line_y - 3.0 * rhythm_space;
        canvas.line(
            (stem_x, line_y - 0.4 * rhythm_space),
            (stem_x, stem_top),
            1.5,
            color,
        );
        draw_flag(canvas, base, stem_x, stem_top, em, true, color)?;
    }
    draw_dots(
        canvas,
        element.value,
        x + 2.0 * rhythm_space,
        line_y - 0.5 * rhythm_space,
        em,
        rhythm_space,
        color,
    )?;
    let marks_top_y: f32 = draw_rhythm_marks(
        canvas,
        element.marks,
        centre_x,
        marks_clear_y,
        rhythm_space,
        color,
    )?;
    draw_triplet(canvas, element, x, marks_top_y, space)
}

fn draw_rest(
    canvas: &mut Canvas<'_>,
    base: Option<BaseValue>,
    x: f32,
    y: f32,
    em: f32,
    color: [f32; 4],
) -> Result<(), RenderError> {
    let glyph: char = match base {
        Some(BaseValue::Whole) => REST_WHOLE,
        Some(BaseValue::Half) => REST_HALF,
        Some(BaseValue::Eighth) => REST_EIGHTH,
        Some(BaseValue::Sixteenth | BaseValue::ThirtySecond) => REST_SIXTEENTH,
        Some(BaseValue::Quarter) | None => REST_QUARTER,
    };
    canvas.music(glyph, x, y, em, color)
}

fn draw_flag(
    canvas: &mut Canvas<'_>,
    base: Option<BaseValue>,
    stem_x: f32,
    stem_end_y: f32,
    em: f32,
    up: bool,
    color: [f32; 4],
) -> Result<(), RenderError> {
    let glyph: Option<char> = match (base, up) {
        (Some(BaseValue::Eighth), true) => Some(FLAG_EIGHTH_UP),
        (Some(BaseValue::Eighth), false) => Some(FLAG_EIGHTH_DOWN),
        (Some(BaseValue::Sixteenth | BaseValue::ThirtySecond), true) => Some(FLAG_SIXTEENTH_UP),
        (Some(BaseValue::Sixteenth | BaseValue::ThirtySecond), false) => Some(FLAG_SIXTEENTH_DOWN),
        _ => None,
    };
    if let Some(glyph) = glyph {
        canvas.music(glyph, stem_x - 0.5, stem_end_y, em, color)?;
    }
    Ok(())
}

fn draw_dots(
    canvas: &mut Canvas<'_>,
    value: Option<NoteValue>,
    x: f32,
    y: f32,
    em: f32,
    space: f32,
    color: [f32; 4],
) -> Result<(), RenderError> {
    let dots: u8 = value.map_or(0, NoteValue::dots);
    for dot in 0..dots {
        canvas.music(DOT, x + f32::from(dot) * 0.6 * space, y, em, color)?;
    }
    Ok(())
}

/// The triplet's 3, above the element, its baseline at `y`.
fn draw_triplet(
    canvas: &mut Canvas<'_>,
    element: &ElementView,
    x: f32,
    y: f32,
    space: f32,
) -> Result<(), RenderError> {
    if element.triplet {
        canvas.text("3", x, y, 1.3 * space, Align::Left, colors::text_soft())?;
    }
    Ok(())
}

/// The colour of an element's notes, and of its marks: red past a held
/// bar's end, the derived colour for notes from a sample source.
fn element_color(element: &ElementView) -> [f32; 4] {
    if element.over {
        colors::problem()
    } else if element.from_source {
        colors::derived_note()
    } else {
        colors::note()
    }
}

/// The element's notes on one staff: noteheads with ledger lines and the
/// accidentals the key signature does not give, one stem, a flag, dots.
/// On a grand staff the notes from middle C up go on the treble staff.
/// Returns where this staff holds the element, for its marks, ties and
/// slurs; `None` when the staff holds none of its notes.
// A layout reads top to bottom, as the screen does; split up it would
// scatter one picture over several functions.
#[allow(clippy::too_many_lines)]
fn draw_notes(
    canvas: &mut Canvas<'_>,
    staff: Staff,
    staff_index: usize,
    element: &ElementView,
    x: f32,
    signature: Option<KeySignature>,
    grand: bool,
) -> Result<Option<StaffNotes>, RenderError> {
    let space: f32 = staff.space;
    let em: f32 = 4.0 * space;
    let base: Option<BaseValue> = element.value.map(NoteValue::base);
    let centre_x: f32 = x + NOTEHEAD_SPACES * space / 2.0;
    if element.rest {
        let rest_step: i32 = if base == Some(BaseValue::Whole) {
            6
        } else {
            MIDDLE_LINE_STEP
        };
        draw_rest(
            canvas,
            base,
            x,
            staff.step_y(rest_step),
            em,
            colors::text_soft(),
        )?;
        // A dotted rest carries its dots in the space above the middle line,
        // as a dotted note does.
        draw_dots(
            canvas,
            element.value,
            x + (NOTEHEAD_SPACES + 0.35) * space,
            staff.step_y(MIDDLE_LINE_STEP + 1),
            em,
            space,
            colors::text_soft(),
        )?;
        // A rest carries no mark; it stands about a space and a half either
        // side of its middle, which is what a bracket above clears.
        return Ok(Some(StaffNotes {
            staff_index,
            anchor: MarkAnchor {
                bottom_y: staff.bottom_y,
                space,
                centre_x,
                highest_step: rest_step,
                lowest_step: rest_step,
                notehead_side_above: true,
                top_y: staff.step_y(rest_step + 3),
            },
            steps: Vec::new(),
            low_y: staff.step_y(rest_step - 3),
            stem_up: None,
        }));
    }
    let middle_c: Pitch = Pitch::new(
        vocabulary::pitch::NoteName::new(NoteLetter::C, Accidental::Natural),
        4,
    );
    let on_this_staff = |pitch: &&Pitch| -> bool {
        if !grand {
            return true;
        }
        let at_or_above_middle_c: bool = Staff {
            clef: Clef::Treble,
            bottom_y: 0.0,
            space,
        }
        .step_of(**pitch)
            >= Staff {
                clef: Clef::Treble,
                bottom_y: 0.0,
                space,
            }
            .step_of(middle_c);
        (staff.clef == Clef::Treble) == at_or_above_middle_c
    };
    // Under an 8va or 8vb line a note is engraved where it is written: an
    // octave nearer the staff than it sounds.
    let written: Vec<Pitch> = element
        .pitches
        .iter()
        .map(|pitch: &Pitch| {
            Pitch::new(
                pitch.name(),
                pitch.octave().saturating_sub(element.octave_shift_octaves),
            )
        })
        .collect();
    let pitches: Vec<&Pitch> = written.iter().filter(on_this_staff).collect();
    if pitches.is_empty() {
        return Ok(None);
    }
    let color: [f32; 4] = element_color(element);
    // A note outside the key signature's scale has its own colour (EFS-1.9a);
    // past a held bar's end, red says more.
    let non_diatonic: Vec<bool> = written
        .iter()
        .zip(element.non_diatonic.iter().chain(std::iter::repeat(&false)))
        .filter(|(pitch, _)| on_this_staff(pitch))
        .map(|(_, flag)| *flag && !element.over)
        .collect();
    let head: char = match base {
        Some(BaseValue::Whole) => NOTEHEAD_WHOLE,
        Some(BaseValue::Half) => NOTEHEAD_HALF,
        _ => NOTEHEAD_BLACK,
    };
    let steps: Vec<i32> = pitches.iter().map(|pitch| staff.step_of(**pitch)).collect();
    for ((pitch, step), outside_scale) in pitches.iter().zip(&steps).zip(&non_diatonic) {
        let head_color: [f32; 4] = if *outside_scale {
            colors::non_diatonic_note()
        } else {
            color
        };
        let y: f32 = staff.step_y(*step);
        // Ledger lines below and above the staff.
        let mut ledger: i32 = -2;
        while ledger >= *step {
            let ledger_y: f32 = staff.step_y(ledger);
            canvas.line(
                (x - 0.4 * space, ledger_y),
                (x + (NOTEHEAD_SPACES + 0.4) * space, ledger_y),
                1.5,
                colors::staff_line(),
            );
            ledger -= 2;
        }
        let mut ledger: i32 = TOP_LINE_STEP + 2;
        while ledger <= *step {
            let ledger_y: f32 = staff.step_y(ledger);
            canvas.line(
                (x - 0.4 * space, ledger_y),
                (x + (NOTEHEAD_SPACES + 0.4) * space, ledger_y),
                1.5,
                colors::staff_line(),
            );
            ledger += 2;
        }
        canvas.music(head, x, y, em, head_color)?;
        let in_key: Accidental = signature.map_or(Accidental::Natural, |signature| {
            signature.accidental_for(pitch.name().letter())
        });
        if pitch.name().accidental() != in_key {
            let glyph: char = match pitch.name().accidental() {
                Accidental::Flat => FLAT,
                Accidental::Natural => NATURAL,
                Accidental::Sharp => SHARP,
            };
            canvas.music(glyph, x - 1.15 * space, y, em * 0.85, head_color)?;
        }
        // A dot sits in a space: a note on a line puts it in the space above.
        let dot_y: f32 = if step.rem_euclid(2) == 0 {
            staff.step_y(step + 1)
        } else {
            y
        };
        draw_dots(
            canvas,
            element.value,
            x + (NOTEHEAD_SPACES + 0.35) * space,
            dot_y,
            em,
            space,
            color,
        )?;
    }
    // `pitches` is not empty, so neither falls back.
    let lowest: i32 = steps.iter().copied().min().unwrap_or(MIDDLE_LINE_STEP);
    let highest: i32 = steps.iter().copied().max().unwrap_or(MIDDLE_LINE_STEP);
    // Stems go up from notes below the middle line, down from those above.
    // A whole note has no stem, but its marks take the side one would leave.
    let up: bool = lowest + highest < 2 * MIDDLE_LINE_STEP;
    // The top notehead's top edge and the bottom one's bottom edge, half a
    // space from their middles.
    let mut top_y: f32 = staff.step_y(highest) - 0.5 * space;
    let mut low_y: f32 = staff.step_y(lowest) + 0.5 * space;
    let mut stem_up: Option<bool> = None;
    if base != Some(BaseValue::Whole) {
        let (stem_x, from_y, to_y): (f32, f32, f32) = if up {
            let x_right: f32 = x + NOTEHEAD_SPACES * space - 0.6;
            (
                x_right,
                staff.step_y(lowest),
                staff.step_y(highest) - STEM_SPACES * space,
            )
        } else {
            (
                x + 0.6,
                staff.step_y(highest),
                staff.step_y(lowest) + STEM_SPACES * space,
            )
        };
        canvas.line((stem_x, from_y), (stem_x, to_y), 1.5, color);
        draw_flag(canvas, base, stem_x, to_y, em, up, color)?;
        top_y = top_y.min(to_y);
        low_y = low_y.max(to_y);
        stem_up = Some(up);
    }
    // Ties and slurs are drawn for the whole track at once (`staff_curves`),
    // since they reach across barlines.
    Ok(Some(StaffNotes {
        staff_index,
        anchor: MarkAnchor {
            bottom_y: staff.bottom_y,
            space,
            centre_x,
            highest_step: highest,
            lowest_step: lowest,
            notehead_side_above: !up,
            top_y,
        },
        steps,
        low_y,
        stem_up,
    }))
}
