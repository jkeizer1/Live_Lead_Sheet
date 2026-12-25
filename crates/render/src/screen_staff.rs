//! The staff view, zoomed all the way in: the play strip of EFS-1.5 drawn
//! from the song. Bars run in the order they play, repeats written out
//! (EFS-1.6), except in the Section Editor, which draws a repeat group's
//! bars once, as composed, between repeat signs (EFS-5.12); each voice track has its rhythm line (slash noteheads) and
//! its pitch staff with clef, key signature and the written notes, and the
//! lead's chord symbols stand above. While playing, the strip turns a
//! whole page when the playhead passes the last bar in view, and the next
//! page starts with the next bar. While editing, and
//! while playing in the Section Editor, the entry starts at the left edge,
//! and a longer one turns whole pages from there when the selection or the
//! playhead passes the last bar in view: the composer works on one
//! section, left to right.
//!
//! Drawn plainly for this first draft: flags rather than beams, and no
//! collision handling for seconds in a chord. Marks at the note are drawn by
//! `staff_marks`, ties and slurs by `staff_curves`.

use composer::composed_bars::{BarsAsComposed, ComposedRepeat, PLAYS_WITHOUT_NUMBER};
use composer::composition_edits::beats_per_minute_text;
use composer::key_signature::KeySignature;
use composer::section_lines::CueLine;
use composer::session::{Mode, SelectedLine, Session, TrackLine};
use composer::timeline::{
    BarView, CueElementView, CueLineBarView, DynamicView, ElementView, EntryView, TempoMarkView,
    Timeline, TimelinePlace, TrackBarView, TrackView,
};
use note_spelling::note_value::{BaseValue, NoteValue};
use vocabulary::dynamics::{DynamicLevel, DynamicMark};
use vocabulary::key::Key;
use vocabulary::pitch::{Accidental, NoteLetter, Pitch};
use vocabulary::song::Clef;
use vocabulary::ticks::TICKS_PER_QUARTER_NOTE;
use vocabulary::time_signature::{MeterSign, TimeSignature};

use crate::bar_spacing::BarSpacing;
use crate::canvas::{Align, Canvas, HitTarget, rect};
use crate::error::RenderError;
use crate::screen::{PlayView, count_as_f32, key_label, key_label_of};
use crate::screen_theme as colors;
use crate::staff_curves::{PlacedElement, StaffNotes, draw_ties_and_slurs, draw_tuplet};
use crate::staff_marks::{MarkAnchor, draw_rhythm_marks, draw_staff_marks};
use crate::strip_layout::{ScreenRect, TEXT_CAP_HEIGHT_EMS};

const G_CLEF: char = '\u{E050}';
/// The C clef: its centre marks middle C (the alto and tenor clefs).
const C_CLEF: char = '\u{E05C}';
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
const REST_THIRTY_SECOND: char = '\u{E4E8}';
const FLAG_EIGHTH_UP: char = '\u{E240}';
const FLAG_EIGHTH_DOWN: char = '\u{E241}';
const FLAG_SIXTEENTH_UP: char = '\u{E242}';
const FLAG_SIXTEENTH_DOWN: char = '\u{E243}';
const FLAG_THIRTY_SECOND_UP: char = '\u{E244}';
const FLAG_THIRTY_SECOND_DOWN: char = '\u{E245}';
const FLAT: char = '\u{E260}';
const NATURAL: char = '\u{E261}';
const SHARP: char = '\u{E262}';
const DOT: char = '\u{E1E7}';
const REPEAT_DOTS: char = '\u{E043}';
const REPEAT_DOT: char = '\u{E044}';
/// The one-bar repeat sign (SMuFL repeat1Bar).
const BAR_AGAIN: char = '\u{E500}';
/// Its width in Bravura, in staff spaces.
const BAR_AGAIN_WIDTH_SPACES: f32 = 2.128;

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
/// A thirty-second note's stem is a space longer, so its three flags
/// (Bravura's flag32ndUp reaches 3.248 spaces down the stem) stay clear of
/// the notehead, as engraving lengthens a stem for each flag past two.
const THIRTY_SECOND_EXTRA_STEM_SPACES: f32 = 1.0;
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
/// The dynamics row under a single staff, below the room for its ledger
/// lines (`BELOW_STAFF_SPACES`), and where its letters stand in it when no
/// note in view reaches down into it.
const DYNAMICS_ROW_SPACES: f32 = 3.0;
/// A dynamics line's own row, below its track's hidden notes line.
const DYNAMICS_ALONE_ROW_SPACES: f32 = 5.0;
/// A line hidden with H: one short row for its name and a dashed line.
const HIDDEN_ROW_UNITS: f32 = 2.2;
/// A cue line's row below its track: room above the line for each cue's
/// symbol and value, the line, and room below it for the stems going down.
const CUE_ROW_SPACES: f32 = 9.0;
/// From the top of a cue line's row to its line.
const CUE_LINE_BELOW_ROW_TOP_SPACES: f32 = 4.4;
/// The height of a cue symbol's ink: small, above its note.
const CUE_SYMBOL_SPACES: f32 = 1.2;
/// From the line up to the middle of a cue's symbol: clear of the notehead.
const CUE_SYMBOL_ABOVE_LINE_SPACES: f32 = 1.9;
/// The size of the value above a cue symbol.
const CUE_VALUE_EM_SPACES: f32 = 1.0;
const DYNAMICS_BASELINE_BELOW_STAFF_SPACES: f32 = 5.5;
/// The dynamics letters' highest point above their baseline: Bravura's `f`
/// (dynamicForte) reaches 1.776 staff spaces at a SMuFL em of 4 staff
/// spaces, scaled to the size drawn.
const DYNAMICS_LETTER_TOP_SPACES: f32 = 1.776 * DYNAMICS_EM_SPACES / 4.0;
/// The gap kept between the lowest note and the top of the dynamics row.
const DYNAMICS_CLEARANCE_SPACES: f32 = 1.0;
/// Octave signs (SMuFL, "Octaves"). The labels are drawn at 60% of the
/// music font's size on the staff (a SMuFL em of 4 staff spaces), as print
/// sets them, small beside the notes.
const OTTAVA_ALTA: char = '\u{E511}';
const OTTAVA_BASSA_VB: char = '\u{E51C}';
const QUINDICESIMA_ALTA: char = '\u{E515}';
const QUINDICESIMA_BASSA_MB: char = '\u{E51D}';
const OCTAVE_LABEL_EM_SPACES: f32 = 2.4;
/// Time signatures drawn at 80% of the music font's size on the staff (a
/// SMuFL em of 4 staff spaces), lighter beside the notes; each figure stays
/// centred on its line.
const TIME_SIGNATURE_EM_SPACES: f32 = 3.2;
/// The gap between the time signatures of a pattern, side by side.
const TIME_SIGNATURE_GAP_SPACES: f32 = 0.5;
/// How far an opening repeat sign reaches right of its barline: its thick
/// line, the gap, the thin line, the gap and the dots, and a gap after.
const REPEAT_OPENING_SPACES: f32 = THICK_BARLINE_SPACES
    + THIN_THICK_SEPARATION_SPACES
    + REPEAT_DOT_SEPARATION_SPACES
    + REPEAT_DOT_WIDTH_SPACES
    + 0.5;
/// The labels' height above their baseline: Bravura's `ottavaAlta` reaches
/// 1.852 staff spaces at an em of 4 staff spaces (its other octave labels
/// as much or less), scaled to the size drawn.
const OCTAVE_LABEL_TOP_SPACES: f32 = 1.852 * OCTAVE_LABEL_EM_SPACES / 4.0;
/// Where an octave label's baseline stands when no note reaches it, in
/// staff spaces below the staff's bottom line: 2.5 spaces over the top line
/// (the top line is 4 spaces above the bottom line), and under the staff
/// with the label's top 1.6 spaces below the bottom line.
const OCTAVE_ABOVE_BASELINE_SPACES: f32 = -6.5;
const OCTAVE_BELOW_BASELINE_SPACES: f32 = 3.5;
/// The gap kept between the notes under an octave sign and the sign.
const OCTAVE_CLEARANCE_SPACES: f32 = 0.75;
/// The gap left between an octave line's hook and the next note.
const OCTAVE_LINE_END_GAP_SPACES: f32 = 0.5;
/// The dynamics letters' size: 70% of the music font's size on the staff
/// (a SMuFL em of 4 staff spaces), as print sets them beside the notes.
const DYNAMICS_EM_SPACES: f32 = 2.8;
/// A hairpin's opening, from its lines' meeting point to its wide end.
const HAIRPIN_OPENING_SPACES: f32 = 1.2;
const DYNAMIC_PIANISSIMO: char = '\u{E52B}';
const DYNAMIC_PIANO: char = '\u{E520}';
const DYNAMIC_MEZZO_PIANO: char = '\u{E52C}';
const DYNAMIC_MEZZO_FORTE: char = '\u{E52D}';
const DYNAMIC_FORTE: char = '\u{E522}';
const DYNAMIC_FORTISSIMO: char = '\u{E52F}';

const TIME_SIGNATURE_DIGIT_ZERO: u32 = 0xE080;
/// Common time (C) and cut time (¢).
const TIME_SIGNATURE_COMMON: char = '\u{E08A}';
const TIME_SIGNATURE_CUT: char = '\u{E08B}';
/// The notes of a metronome mark, made to stand in a line of text (SMuFL
/// metronome marks), and the dot of a dotted beat.
const METRONOME_WHOLE: char = '\u{ECA2}';
const METRONOME_HALF: char = '\u{ECA3}';
const METRONOME_QUARTER: char = '\u{ECA5}';
const METRONOME_EIGHTH: char = '\u{ECA7}';
const METRONOME_SIXTEENTH: char = '\u{ECA9}';
const METRONOME_DOT: char = '\u{ECB7}';

/// The row of tempo marks under the section names and repeat brackets, and
/// the marks' baseline in it, from the top of the names row.
const TEMPO_ROW_UNITS: f32 = 2.0;
/// The metronome notes are sized for text: at this em, in units, they
/// stand about as tall as the text's capitals, not above them.
const METRONOME_NOTE_EMS: f32 = 1.3;
const TEMPO_BASELINE_UNITS: f32 = 2.9;

/// One bar of the strip: which entry, which pass, which bar of the section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StripBar {
    entry: usize,
    pass_number: u32,
    bar: usize,
}

/// Every bar in the order it plays. In the Section Editor each entry once,
/// however many times it plays, and a repeat group's bars once, as
/// composed, between repeat signs (EFS-5.12); elsewhere repeats are
/// written out (EFS-1.6).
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
        let passes_drawn: u32 = if as_composed { 1 } else { entry.repeat_count };
        for pass_number in 1..=passes_drawn {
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

/// The number of plays a repeat bracket shows: none on a plain repeat,
/// which plays twice as print reads it, and `×3` and up otherwise.
fn repeat_bracket_label(plays: u32) -> Option<String> {
    (plays != PLAYS_WITHOUT_NUMBER).then(|| format!("×{plays}"))
}

/// The bracket over each repeat group in view, under the top row: a line
/// from the opening sign to the closing sign, a hook down at each, and the
/// number of plays (`×3`) in the line at its right end when the group plays
/// more than twice, so where a group starts and stops, and how often it
/// plays, read at a glance. A group cut off by the strip's edge has no hook
/// there.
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
        if let Some(label) = repeat_bracket_label(group.1) {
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
        } else {
            canvas.line(
                (left_x, line_y),
                (right_x, line_y),
                thickness_pixels,
                colors::repeat_mark(),
            );
        }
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
            // Only the Section Editor asks, and it draws each entry once.
            pass_number: 1,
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
    // The Section Editor draws each entry once: the playhead goes through
    // the same bars each time the entry plays, and the time through is
    // named beside the section's name.
    let playing_pass: Option<TimelinePlace> = place.filter(|_| as_composed && play.playing);
    let place: Option<TimelinePlace> =
        place.map(
            |place: TimelinePlace| match timeline.entries.get(place.entry_index) {
                Some(entry) if as_composed => TimelinePlace {
                    bar_index: entry.drawn_bar_of(place.bar_index),
                    pass_number: 1,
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
    // As many whole bars as fit, odd or even, from 2 to 16.
    let bar_least_width: f32 =
        BAR_MIN_UNITS * unit * BAR_WIDTH_STEP_FACTOR.powi(i32::from(session.staff_bar_width_steps));
    let fit: usize = crate::screen::whole_count(music_width / bar_least_width).max(2);
    let bars_across: usize = fit.min(16);
    // The Section Editor draws each entry once, as its first pass.
    let selected_pass: u32 = if as_composed {
        1
    } else {
        session.selection.pass_number
    };
    // With Follow on, the view moves with the playhead while playing; off,
    // it stays on the selection, the musician's edit focus.
    let current: usize = match (play.playing && session.follow(), place) {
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
                    && bar.pass_number == selected_pass
                    && bar.bar == session.selection.first_bar
            })
            .unwrap_or(0),
    };
    // Playing outside the Section Editor: whole pages from the bar where
    // the play started, so that bar stands at the left edge, the playhead
    // runs through every bar in view, across section starts, and the next
    // page starts with the next bar. Otherwise the current bar's entry
    // starts at the left edge, so as much of the section as fits is in
    // view; a section longer than the strip turns a whole page from its
    // start when the selection, or in the Section Editor the playhead,
    // passes the last bar in view.
    let first: usize = if play.playing && session.follow() && !as_composed {
        let start: usize = play
            .start_ticks
            .and_then(|start_ticks: u64| timeline.place_at(start_ticks))
            .and_then(|start: TimelinePlace| {
                order.iter().position(|bar: &StripBar| {
                    bar.entry == start.entry_index
                        && bar.pass_number == start.pass_number
                        && bar.bar == start.bar_index
                })
            })
            .unwrap_or(0);
        if current >= start {
            start + (current - start) / bars_across * bars_across
        } else {
            // Before the starting bar (not reached by a play, which only
            // moves on from it): the pages before it, the first cut short.
            start.saturating_sub((start - current).div_ceil(bars_across) * bars_across)
        }
    } else {
        let entry: usize = order
            .get(current)
            .map_or(session.selection.entry, |bar| bar.entry);
        let section_start: usize = order
            .iter()
            .position(|bar: &StripBar| bar.entry == entry)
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
    // Where a bar changes key or meter, its new signatures stand after the
    // barline, key first, then time, as print sets them; the bar's first
    // note moves right to make room.
    let signatures: Vec<BarSignatures> = bar_signatures(timeline, &shown, &repeats);
    let spacings: Vec<BarSpacing> = spacings
        .into_iter()
        .zip(&signatures)
        .map(|(spacing, signatures): (BarSpacing, &BarSignatures)| {
            spacing.with_signatures_spaces(signatures.room_spaces(canvas, space))
        })
        .collect();

    // Each track is rendered in the form it is composed in, bar by bar; a
    // track with a sampled bar in view needs the source and rhythm rows.
    let forms: Vec<FormsInView> = (0..timeline.tracks.len())
        .map(|track_index: usize| forms_in_view(timeline, &shown, track_index))
        .collect();
    // Tracks that fit, the selected and the lead first; the rest are named
    // as hidden, never dropped silently (EFS-1.12).
    // A track with a dynamics line in view gets a row for it below its
    // staff; a grand staff sets it between its staves, in room it has.
    let dynamics_in_view = |track_index: usize| -> bool {
        shown.iter().any(|strip_bar: &StripBar| {
            timeline
                .entries
                .get(strip_bar.entry)
                .and_then(|entry: &EntryView| entry.bars.get(strip_bar.bar))
                .and_then(|bar: &BarView| bar.tracks.get(track_index))
                .is_some_and(|track_bar| track_bar.has_dynamics)
        })
    };
    // A line hidden with H is one short dashed row (EFS-1.5); the room goes
    // to the other lines.
    let hidden = |track_index: usize, line: TrackLine| -> bool {
        session.is_line_hidden(&timeline.tracks[track_index].name, line)
    };
    // The dynamics row is drawn with its track unless it is hidden; then a
    // dashed row stands below the track.
    let dynamics_drawn = |track_index: usize| -> bool {
        dynamics_in_view(track_index) && !hidden(track_index, TrackLine::Dynamics)
    };
    let dynamics_dashed = |track_index: usize| -> bool {
        dynamics_in_view(track_index) && hidden(track_index, TrackLine::Dynamics)
    };
    // Each track's octave signs in view, placed clear of its notes.
    let x_of = |column: usize, offset_ticks: u64| -> f32 {
        element_x(
            music_left + count_as_f32(column) * bar_width,
            bar_width,
            space,
            &spacings[column],
            offset_ticks,
        )
    };
    let octave_signs_by_track: Vec<Vec<OctaveSign>> = (0..timeline.tracks.len())
        .map(|track_index: usize| {
            octave_signs(
                timeline,
                &shown,
                track_index,
                timeline.tracks[track_index].clef,
                (x_of, space),
            )
        })
        .collect();
    // Under a single staff, the dynamics row stands below the lowest note
    // and octave sign in view; the track grows by as much as the row moves
    // down.
    let dynamics_depths: Vec<f32> = (0..timeline.tracks.len())
        .map(|track_index: usize| {
            let clef: Clef = timeline.tracks[track_index].clef;
            if clef == Clef::Grand || !dynamics_drawn(track_index) {
                DYNAMICS_BASELINE_BELOW_STAFF_SPACES
            } else {
                let notes: Option<f32> =
                    lowest_below_staff_spaces(timeline, &shown, track_index, clef);
                let signs: Option<f32> =
                    octave_signs_below_spaces(&octave_signs_by_track[track_index], 0);
                dynamics_baseline_below_staff_spaces(match (notes, signs) {
                    (Some(notes), Some(signs)) => Some(notes.max(signs)),
                    (notes, signs) => notes.or(signs),
                })
            }
        })
        .collect();
    let track_height = |track_index: usize| -> f32 {
        let second: f32 = if timeline.tracks[track_index].clef == Clef::Grand {
            SECOND_STAFF_SPACES
        } else if dynamics_drawn(track_index) {
            DYNAMICS_ROW_SPACES + dynamics_depths[track_index]
                - DYNAMICS_BASELINE_BELOW_STAFF_SPACES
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
    // Under them, the tempo marks in view, when there are any, each from
    // the left edge of its bar.
    let tempo_row: f32 = if shown.iter().any(|strip_bar: &StripBar| {
        timeline
            .entries
            .get(strip_bar.entry)
            .and_then(|entry: &EntryView| entry.bars.get(strip_bar.bar))
            .is_some_and(|bar: &BarView| bar.tempo_mark.is_some())
    }) {
        TEMPO_ROW_UNITS * unit
    } else {
        0.0
    };
    // The lead's chord symbol, and its numeral below, as Song Harmony shows
    // them, under the section names, the brackets and the tempo marks.
    let chord_row: f32 = 4.6 * unit + bracket_row + tempo_row;
    // In the Section Editor, the section's key, its tempo and the keys its
    // entries transpose it to, in the header column beside the rows above
    // the staves; only lines past those rows push the staves down.
    let keys: Option<SectionKeys> = if session.mode == Mode::SectionEditor {
        section_keys(session)
    } else {
        None
    };
    let keys_height: f32 = keys.as_ref().map_or(0.0, |keys: &SectionKeys| {
        (keys.height(unit) - (chord_row + 0.5 * unit)).max(0.0)
    });
    // Each track's cue lines in view, by number, a row each below the track
    // (`Cue_Spec.md`, section 5).
    let cue_numbers_by_track: Vec<Vec<u8>> = (0..timeline.tracks.len())
        .map(|track_index: usize| cue_numbers_in_view(timeline, &shown, track_index))
        .collect();
    // A hidden notes line is a dashed row in place of the track. The
    // dynamics line has a row of its own below the track when it is hidden
    // (a dashed row), or when the notes are hidden and it is not.
    let dynamics_row_height = |track_index: usize| -> f32 {
        if dynamics_dashed(track_index) {
            HIDDEN_ROW_UNITS * unit
        } else if dynamics_drawn(track_index) && hidden(track_index, TrackLine::Notes) {
            DYNAMICS_ALONE_ROW_SPACES * space
        } else {
            0.0
        }
    };
    let notes_height = |track_index: usize| -> f32 {
        let notes: f32 = if hidden(track_index, TrackLine::Notes) {
            HIDDEN_ROW_UNITS * unit
        } else {
            track_height(track_index)
        };
        notes + dynamics_row_height(track_index)
    };
    let cue_row_height = |track_index: usize, number: u8| -> f32 {
        if hidden(track_index, TrackLine::Cue(number)) {
            HIDDEN_ROW_UNITS * unit
        } else {
            CUE_ROW_SPACES * space
        }
    };
    let cue_rows_height = |track_index: usize| -> f32 {
        cue_numbers_by_track[track_index]
            .iter()
            .map(|number: &u8| cue_row_height(track_index, *number))
            .sum()
    };
    let budget: f32 =
        area.bottom_y_pixels - area.top_y_pixels - chord_row - 2.0 * unit - keys_height;
    let selected_track: usize = session.selection.track;
    // The tracks scroll one at a time as the selection leaves the view, the
    // lead with the others (EFS-1.12: tracks that do not fit are hidden,
    // never dropped silently; the scroll marks, drawn last, say so).
    let heights_pixels: Vec<f32> = (0..timeline.tracks.len())
        .map(|track_index: usize| notes_height(track_index) + cue_rows_height(track_index))
        .collect();
    let in_view: TracksInView = tracks_in_view(
        &heights_pixels,
        selected_track,
        session.staff_first_scrolled_track,
        budget,
    );
    canvas.staff_first_scrolled_track = Some(in_view.first_scrolled_track);
    let some_tracks_hidden: bool = in_view.some_hidden;
    let shown_tracks: Vec<usize> = in_view.shown;
    if as_composed
        && let Some(note) = timeline
            .entries
            .get(session.selection.entry)
            .and_then(|entry: &EntryView| entry.bars_as_composed.repeat_signs_note())
    {
        // Right of the scroll mark in the lower left corner.
        canvas.text(
            &note.text,
            area.left_x_pixels + (2.0 * SCROLL_MARK_INSET_UNITS + 0.5) * unit,
            area.bottom_y_pixels - 0.6 * unit,
            1.0 * unit,
            Align::Left,
            colors::problem(),
        )?;
    }

    if let Some(keys) = &keys {
        // Centred up and down, as seen, in the empty cell left of the rows
        // above the staves: from the view's top edge to the capitals of the
        // first track's name (drawn at its track's top + 1.3 units, 1.1
        // units high).
        let first_track_top: f32 =
            area.top_y_pixels + 0.5 * unit + keys_height + chord_row + 0.5 * unit;
        let cell_bottom: f32 = first_track_top + 1.3 * unit - TEXT_CAP_HEIGHT_EMS * 1.1 * unit;
        let lines_top: f32 = keys.lines_top(area.top_y_pixels, cell_bottom, unit);
        draw_section_keys(
            canvas,
            (
                area.left_x_pixels + 0.3 * unit,
                lines_top,
                header_width - 0.6 * unit,
            ),
            unit,
            keys,
        )?;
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
        // Where text on the top row may start in this bar: over its first
        // note, in line with the tempo marks and chord symbols below; after
        // the section's name, at a section's start.
        let first_note_x: f32 = element_x(bar_left, bar_width, space, &spacings[column], 0);
        let mut row_x: f32 = first_note_x;
        // This pass's bars in view from this bar on.
        let pass_columns: usize = shown[column..]
            .iter()
            .take_while(|other: &&StripBar| {
                other.entry == strip_bar.entry && other.pass_number == strip_bar.pass_number
            })
            .count();
        if strip_bar.bar == 0 {
            // The times the entry plays: in the Section Editor, which drawn
            // once, `×3`, or while it plays, the time through, `2 of 3`;
            // elsewhere each pass is drawn and named.
            let (count, count_color): (String, [f32; 4]) = match playing_pass {
                _ if entry.repeat_count <= 1 => (String::new(), colors::text_soft()),
                Some(playing) if playing.entry_index == strip_bar.entry => (
                    format!("{} of {}", playing.pass_number, entry.repeat_count),
                    colors::playhead(),
                ),
                _ if as_composed => (format!("×{}", entry.repeat_count), colors::text_soft()),
                _ => (
                    format!("{} of {}", strip_bar.pass_number, entry.repeat_count),
                    colors::text_soft(),
                ),
            };
            // In the Section Editor the key is in the left column (Entry
            // Key), so the name stands alone; elsewhere the key follows it.
            let label: String = if as_composed {
                entry.section_name.clone()
            } else {
                format!("{}  {}", entry.section_name, key_label(entry))
            };
            // The name has the room of its own bars in view, so it never
            // runs into the next section's name or past the strip.
            let room: f32 =
                count_as_f32(pass_columns) * bar_width - (first_note_x - bar_left) - 0.6 * unit;
            let count_width: f32 = if count.is_empty() {
                0.0
            } else {
                canvas.text_width(&count, 1.0 * unit) + 1.0 * unit
            };
            let label_room: f32 = (room - count_width).max(0.0);
            canvas.text_fitted(
                &label,
                row_x,
                top + 0.9 * unit,
                1.0 * unit,
                label_room,
                colors::text_soft(),
            )?;
            row_x += canvas.text_width(&label, 1.0 * unit).min(label_room) + 1.0 * unit;
            if !count.is_empty() {
                canvas.text(
                    &count,
                    row_x,
                    top + 0.9 * unit,
                    1.0 * unit,
                    Align::Left,
                    count_color,
                )?;
                row_x += count_width;
            }
        }
        // Over the opening sign, while the group plays: which time through.
        if let Some(group) = playing_group
            && group.opening == *strip_bar
        {
            let through: String = format!("{} of {}", group.time_through, group.plays);
            canvas.text(
                &through,
                row_x,
                top + 0.9 * unit,
                1.0 * unit,
                Align::Left,
                colors::playhead(),
            )?;
        }
        // On a row of its own, over the first note of the bar where it
        // takes effect.
        if let Some(mark) = bar.tempo_mark {
            // Where a ramp arrives, in columns from this bar, when that bar
            // is in view.
            let arrival_offset: Option<usize> = mark.ramp.and_then(|ramp| {
                let arrival: StripBar = StripBar {
                    bar: strip_bar.bar + ramp.bar_count,
                    ..*strip_bar
                };
                shown[column..]
                    .iter()
                    .position(|other: &StripBar| *other == arrival)
            });
            // The dashed line runs to that bar's left edge, else to the right
            // edge of this pass's last bar in view.
            // Where it arrives in view, the mark of the tempo reached stands
            // over that bar's first note, as this one does (it is drawn
            // 0.3 units after the line's end).
            let ramp_end_x: Option<f32> = mark.ramp.map(|_| match arrival_offset {
                Some(offset) => {
                    let arrival_column: usize = column + offset;
                    element_x(
                        music_left + count_as_f32(arrival_column) * bar_width,
                        bar_width,
                        space,
                        &spacings[arrival_column],
                        0,
                    ) - 0.3 * unit
                }
                None => bar_left + count_as_f32(pass_columns) * bar_width,
            });
            // A ramp may finish with the section's last bar: it reaches its
            // tempo at the final barline, which is in view when the pass's
            // last bar is.
            let arrives_at_section_end: bool = mark.ramp.is_some_and(|ramp| {
                strip_bar.bar + ramp.bar_count == entry.bars.len()
                    && strip_bar.bar + pass_columns == entry.bars.len()
            });
            let arrival: RampArrival = match (arrival_offset, arrives_at_section_end) {
                (Some(_), _) => RampArrival::AtBarStart,
                (None, true) => RampArrival::AtSectionEnd,
                (None, false) => RampArrival::OutOfView,
            };
            draw_tempo_mark(
                canvas,
                TempoMarkPlace {
                    // Over the bar's first note, where the chord symbols
                    // start too, not at the barline.
                    x: element_x(bar_left, bar_width, space, &spacings[column], 0),
                    baseline_y: top + bracket_row + TEMPO_BASELINE_UNITS * unit,
                    unit,
                    meter: bar.meter,
                    ramp_end_x,
                    arrival,
                },
                mark,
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
                top + bracket_row + tempo_row + 3.0 * unit,
                1.5 * unit,
                Align::Left,
                colors::text(),
            )?;
            canvas.text(
                &chord.numeral,
                x,
                top + bracket_row + tempo_row + 4.4 * unit,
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
    // A selected cue line leaves no voice track selected; only the Section
    // Editor selects lines.
    let selected_cue_line: Option<CueLine> = if session.mode == Mode::SectionEditor {
        session.selected_cue_line()
    } else {
        None
    };
    // A selected cue line or dynamics line leaves the track's notes
    // unselected.
    let off_notes: bool =
        session.mode == Mode::SectionEditor && session.selection.line != SelectedLine::Notes;
    let dynamics_selected = |track_index: usize| -> bool {
        session.mode == Mode::SectionEditor
            && session.selection.line == SelectedLine::Dynamics
            && track_index == selected_track
    };
    // The selected line itself is selected, not a note (Alt+Home): its name
    // is framed.
    let line_itself: bool = session.mode == Mode::SectionEditor && session.selection.line_itself;
    let section_cue_lines: Vec<CueLine> = if session.mode == Mode::SectionEditor {
        session.section_cue_lines()
    } else {
        Vec::new()
    };
    let row_place = |top_y: f32| -> CueRowPlace {
        CueRowPlace {
            top_y,
            left_x: area.left_x_pixels,
            right_x: area.right_x_pixels,
            music_left,
            bar_width,
            unit,
            space,
        }
    };
    // A track's cue lines, a row each below it, line 1 first; returns where
    // the next track starts.
    let draw_cue_rows = |canvas: &mut Canvas, track_index: usize, mut row_top: f32| {
        let track_name: &str = &timeline.tracks[track_index].name;
        for number in &cue_numbers_by_track[track_index] {
            let selected: bool = selected_cue_line.as_ref().is_some_and(|line: &CueLine| {
                line.track_name == track_name && line.number == *number
            });
            let row_height: f32 = cue_row_height(track_index, *number);
            if selected {
                // Raised as a selected voice track is, the section's bars
                // tinted the same.
                canvas.fill(
                    rect(
                        area.left_x_pixels,
                        row_top,
                        area.right_x_pixels - area.left_x_pixels,
                        row_height - 0.3 * space,
                    ),
                    colors::panel_raised(),
                );
                tint_section_bars(
                    canvas,
                    row_top,
                    row_height - 0.3 * space,
                    colors::section_fill_raised(),
                );
            }
            let cue_place: Option<usize> = section_cue_lines
                .iter()
                .position(|line: &CueLine| line.track_name == track_name && line.number == *number);
            if hidden(track_index, TrackLine::Cue(*number)) {
                draw_hidden_row(
                    canvas,
                    row_place(row_top),
                    &format!("{track_name} cue line {number}"),
                    (selected, selected && line_itself),
                    // `muted` is said once, with the track's notes line.
                    false,
                    &line_in_bars(timeline, &shown, track_index, TrackLine::Cue(*number)),
                )?;
            } else {
                let selection: Option<CueSelection> =
                    (selected && !line_itself).then_some(CueSelection {
                        entry: session.selection.entry,
                        first: session
                            .selection
                            .element
                            .min(session.selection.last_element),
                        last: session
                            .selection
                            .element
                            .max(session.selection.last_element),
                        bar: session.selection.first_bar,
                    });
                draw_cue_row(
                    canvas,
                    row_place(row_top),
                    (timeline, &shown, &spacings),
                    (track_index, *number, cue_place),
                    (selection, selected, selected && line_itself),
                )?;
            }
            if let Some(place) = cue_place {
                canvas.hit(
                    rect(area.left_x_pixels, row_top, header_width, row_height),
                    HitTarget::CueLineName {
                        track: track_index,
                        place,
                    },
                );
            }
            row_top += row_height;
        }
        Ok::<f32, RenderError>(row_top)
    };
    // A raised band across the view, for a selected line's row.
    let raise_row = |canvas: &mut Canvas, row_top: f32, row_height: f32| {
        canvas.fill(
            rect(
                area.left_x_pixels,
                row_top,
                area.right_x_pixels - area.left_x_pixels,
                row_height,
            ),
            colors::panel_raised(),
        );
        tint_section_bars(canvas, row_top, row_height, colors::section_fill_raised());
    };
    // A track's dynamics line in a row of its own below the track: a dashed
    // row when hidden, or the line alone when the notes are hidden. Returns
    // where the next row starts.
    let draw_dynamics_row = |canvas: &mut Canvas, track_index: usize, row_top: f32| {
        let row_height: f32 = dynamics_row_height(track_index);
        if row_height <= 0.0 {
            return Ok::<f32, RenderError>(row_top);
        }
        let selected: bool = dynamics_selected(track_index);
        if selected {
            raise_row(canvas, row_top, row_height - 0.3 * space);
        }
        if dynamics_dashed(track_index) {
            draw_hidden_row(
                canvas,
                row_place(row_top),
                &format!("{} dynamics", timeline.tracks[track_index].name),
                (selected, selected && line_itself),
                // `muted` is said once, with the track's notes line.
                false,
                &line_in_bars(timeline, &shown, track_index, TrackLine::Dynamics),
            )?;
        } else {
            draw_dynamics_alone(
                canvas,
                row_place(row_top),
                row_height,
                (timeline, &shown, &spacings),
                track_index,
                (selected, selected && line_itself),
            )?;
        }
        canvas.hit(
            rect(area.left_x_pixels, row_top, header_width, row_height),
            HitTarget::DynamicsName(track_index),
        );
        Ok(row_top + row_height)
    };
    for track_index in shown_tracks {
        let track: &TrackView = &timeline.tracks[track_index];
        let form: FormsInView = forms[track_index];
        let height: f32 = track_height(track_index);
        let selected: bool = (session.mode == Mode::SongHarmony && track.lead)
            || (session.mode != Mode::SongHarmony && track_index == selected_track && !off_notes);
        if hidden(track_index, TrackLine::Notes) {
            if selected {
                canvas.fill(
                    rect(
                        area.left_x_pixels,
                        track_top,
                        area.right_x_pixels - area.left_x_pixels,
                        HIDDEN_ROW_UNITS * unit - 0.3 * space,
                    ),
                    colors::panel_raised(),
                );
            }
            draw_hidden_row(
                canvas,
                row_place(track_top),
                &track.name,
                (selected, selected && line_itself),
                session.is_track_muted(&track.name),
                &line_in_bars(timeline, &shown, track_index, TrackLine::Notes),
            )?;
            canvas.hit(
                rect(
                    area.left_x_pixels,
                    track_top,
                    header_width,
                    HIDDEN_ROW_UNITS * unit,
                ),
                HitTarget::Track(track_index),
            );
            track_top += HIDDEN_ROW_UNITS * unit;
            track_top = draw_dynamics_row(canvas, track_index, track_top)?;
            track_top = draw_cue_rows(canvas, track_index, track_top)?;
            continue;
        }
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
        if selected && line_itself {
            frame_name(
                canvas,
                (area.left_x_pixels + 0.5 * unit, track_top + 1.3 * unit),
                &track.name,
                1.1 * unit,
            );
        }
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
        // Muted for playback (M in F3): said under the name; nothing when
        // the line plays.
        if session.is_track_muted(&track.name) {
            canvas.text(
                "muted",
                area.left_x_pixels + 0.5 * unit,
                form_area.bottom_y_pixels + 1.2 * unit,
                1.0 * unit,
                Align::Left,
                colors::muted_line(),
            )?;
        }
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
            dynamics_baseline_below_staff_spaces: dynamics_depths[track_index],
            octave_signs: octave_signs_by_track[track_index].clone(),
            signatures: signatures.clone(),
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
        // The dynamics line drawn with the track: "dynamics" in the header
        // at its row, raised when it is the selected line.
        let dynamics_with_track: bool = dynamics_drawn(track_index);
        let (dynamics_baseline_y, dynamics_middle_y): (f32, f32) = dynamics_row_y(&layout);
        if dynamics_with_track && dynamics_selected(track_index) {
            raise_row(canvas, dynamics_middle_y - 1.8 * space, 3.4 * space);
        }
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
        if dynamics_with_track {
            let selected: bool = dynamics_selected(track_index);
            draw_dynamics_name(
                canvas,
                (area.left_x_pixels + 0.5 * unit, dynamics_baseline_y),
                0.9 * unit,
                (selected, selected && line_itself),
            )?;
            canvas.hit(
                rect(
                    area.left_x_pixels,
                    dynamics_middle_y - 1.5 * space,
                    header_width,
                    3.0 * space,
                ),
                HitTarget::DynamicsName(track_index),
            );
        }
        track_top += height;
        track_top = draw_dynamics_row(canvas, track_index, track_top)?;
        track_top = draw_cue_rows(canvas, track_index, track_top)?;
    }
    // Last, so no bar's tint or track covers them.
    if some_tracks_hidden {
        for x_pixels in [
            area.left_x_pixels + SCROLL_MARK_INSET_UNITS * unit,
            area.right_x_pixels - SCROLL_MARK_INSET_UNITS * unit,
        ] {
            draw_scroll_mark(canvas, x_pixels, area.bottom_y_pixels, unit);
        }
    }
    Ok(())
}

/// From the side edge of the view to the middle of a scroll mark.
const SCROLL_MARK_INSET_UNITS: f32 = 1.0;

/// The tracks the staff view draws, and where its scroll now stands.
#[derive(Debug, Clone, PartialEq)]
struct TracksInView {
    /// Indexes in the timeline's tracks, in the song's order.
    shown: Vec<usize>,
    /// The first track in view (see `Session::staff_first_scrolled_track`).
    first_scrolled_track: usize,
    /// Whether any track is out of view.
    some_hidden: bool,
}

/// Which tracks fit in `budget_pixels`, track `i` being `heights_pixels[i]`
/// high: one run, in the song's order, starting at `first_scrolled_track`.
/// The lead is the first track like any other and scrolls away with them.
/// The run moves only when the selected track would leave it, so Down on
/// the last track in view brings in the next and drops the top one, and Up
/// on the top one does the opposite. Any room left below the run is filled
/// with the tracks above it.
fn tracks_in_view(
    heights_pixels: &[f32],
    selected_track: usize,
    first_scrolled_track: usize,
    budget_pixels: f32,
) -> TracksInView {
    let track_count: usize = heights_pixels.len();
    if track_count == 0 {
        return TracksInView {
            shown: Vec::new(),
            first_scrolled_track: 0,
            some_hidden: false,
        };
    }
    // The run is first..end, end not included.
    let mut first: usize = first_scrolled_track.min(track_count - 1);
    if selected_track < first {
        first = selected_track;
    }
    let run_end = |first: usize| -> usize {
        let mut used_pixels: f32 = 0.0;
        let mut end: usize = first;
        while end < track_count && used_pixels + heights_pixels[end] <= budget_pixels {
            used_pixels += heights_pixels[end];
            end += 1;
        }
        end
    };
    let mut end: usize = run_end(first);
    if selected_track >= end && selected_track < track_count {
        // The selected track is the run's last: as many above it as fit.
        let mut used_pixels: f32 = heights_pixels[selected_track];
        first = selected_track;
        while first > 0 && used_pixels + heights_pixels[first - 1] <= budget_pixels {
            first -= 1;
            used_pixels += heights_pixels[first];
        }
        end = run_end(first);
    }
    // Room left (the run reached the last track, or the next track is too
    // tall for what is left) goes to the tracks above the run, so a line
    // hidden and shown again never leaves the view emptier than it need be.
    let mut used_pixels: f32 = heights_pixels[first..end].iter().sum();
    while first > 0 && used_pixels + heights_pixels[first - 1] <= budget_pixels {
        first -= 1;
        used_pixels += heights_pixels[first];
    }
    TracksInView {
        shown: (first..end).collect(),
        first_scrolled_track: first,
        some_hidden: first > 0 || end < track_count,
    }
}

/// The mark that says tracks are out of view: an arrow pointing up and
/// down, its two heads one above the other, centred on `x_pixels` in the
/// view's bottom corner.
fn draw_scroll_mark(canvas: &mut Canvas<'_>, x_pixels: f32, bottom_y_pixels: f32, unit: f32) {
    let color: [f32; 4] = colors::text();
    let thickness_pixels: f32 = 0.12 * unit;
    let top_y: f32 = bottom_y_pixels - 1.6 * unit;
    let bottom_y: f32 = bottom_y_pixels - 0.3 * unit;
    let head_width: f32 = 0.35 * unit;
    let head_height: f32 = 0.35 * unit;
    canvas.line(
        (x_pixels, top_y),
        (x_pixels, bottom_y),
        thickness_pixels,
        color,
    );
    for (tip_y, back_y) in [
        (top_y, top_y + head_height),
        (bottom_y, bottom_y - head_height),
    ] {
        canvas.line(
            (x_pixels, tip_y),
            (x_pixels - head_width, back_y),
            thickness_pixels,
            color,
        );
        canvas.line(
            (x_pixels, tip_y),
            (x_pixels + head_width, back_y),
            thickness_pixels,
            color,
        );
    }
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
    /// Under a single staff, the dynamics row's baseline below the bottom
    /// line, in staff spaces; a grand staff sets its row between its staves.
    dynamics_baseline_below_staff_spaces: f32,
    /// The octave signs in view, each on its staff.
    octave_signs: Vec<OctaveSign>,
    /// Per bar in view, the key and time signatures drawn after its barline.
    signatures: Vec<BarSignatures>,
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
    /// The section is shown as composed, not as an entry plays it.
    as_composed: bool,
    /// The tempo the section writes itself, as written.
    tempo_words: Option<String>,
    /// The tempo the selected entry plays, in milli-beats/min; `None`
    /// while the section is shown as composed.
    entry_tempo: Option<u64>,
    /// The key the selected entry plays the section in; `None` while the
    /// section is shown as composed.
    entry_key: Option<Key>,
}

/// Height of one line of the key header.
const KEY_LINE_UNITS: f32 = 1.6;
/// The key header's text size, and its baseline from a line's top.
const KEY_TEXT_EMS: f32 = 0.95;
const KEY_BASELINE_UNITS: f32 = 1.1;

/// One line of the key header in F3's left column.
struct KeyHeaderLine {
    /// `Section Key:` and the like; `None` for a note.
    label: Option<&'static str>,
    value: String,
    /// What a click on the line does.
    target: Option<HitTarget>,
    /// A note, in the faintest colour.
    quiet: bool,
}

impl SectionKeys {
    /// Whether the key line has a note: shown as composed, or played by no
    /// entry in its own key.
    fn own_note(&self) -> Option<&'static str> {
        match (self.as_composed, self.own_entry) {
            (true, _) => Some("as composed"),
            (false, Some(_)) => None,
            (false, None) => Some("every entry transposes it"),
        }
    }

    /// The key, the section's tempo, the entry's tempo when an entry is
    /// shown, the note if there is one, and each transposition, one line
    /// each.
    fn line_count(&self) -> usize {
        2 + usize::from(self.entry_tempo.is_some())
            + usize::from(self.entry_key.is_some())
            + usize::from(self.own_note().is_some())
            + self.transpositions.len()
    }

    /// The room the lines take, with clear space above and below.
    fn height(&self, unit: f32) -> f32 {
        (count_as_f32(self.line_count()) * KEY_LINE_UNITS + KEY_HEADER_GAP_UNITS) * unit
    }

    /// The first line's top, so the text as seen, from the first line's
    /// capitals to the last line's baseline, stands halfway between
    /// `cell_top` and `cell_bottom`.
    fn lines_top(&self, cell_top: f32, cell_bottom: f32, unit: f32) -> f32 {
        let cap_height: f32 = TEXT_CAP_HEIGHT_EMS * KEY_TEXT_EMS * unit;
        let seen_height: f32 =
            count_as_f32(self.line_count() - 1) * KEY_LINE_UNITS * unit + cap_height;
        let seen_top: f32 = cell_top + (cell_bottom - cell_top - seen_height) / 2.0;
        (seen_top - (KEY_BASELINE_UNITS * unit - cap_height)).max(cell_top + 0.3 * unit)
    }
}

/// Clear space above and below the key header's lines together, so they
/// keep off the view's frame and the first track.
const KEY_HEADER_GAP_UNITS: f32 = 1.2;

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
    let as_composed: bool = session.composed_section().is_some();
    Some(SectionKeys {
        own,
        own_entry,
        transpositions,
        as_composed,
        tempo_words: selected.section_tempo_words.clone(),
        entry_tempo: (!as_composed).then_some(selected.milli_beats_per_minute),
        entry_key: selected.key.filter(|_| !as_composed),
    })
}

/// In the header column, beside the section names and tempo marks:
/// `Section Key: C major`, below it the section's own tempo and the entry's,
/// then a note when there is one, then each transposition, all plain and
/// soft: the key signature is where the musician reads the key. A click on
/// the Section Key shows the section as composed; a click on a
/// transposition selects the first entry that plays it so.
fn draw_section_keys(
    canvas: &mut Canvas<'_>,
    (left, top, width): (f32, f32, f32),
    unit: f32,
    keys: &SectionKeys,
) -> Result<(), RenderError> {
    let em: f32 = KEY_TEXT_EMS * unit;
    // The section's own tempo; it plays where an entry asks for it (Song
    // Notation, section 5). The number alone: beside "Tempo" its unit,
    // beats/min, goes without saying.
    let section_tempo: String = match keys.tempo_words.as_deref() {
        None => String::from("none"),
        Some(words) => words
            .strip_suffix(" beats/min")
            .unwrap_or(words)
            .to_string(),
    };
    let mut lines: Vec<KeyHeaderLine> = vec![
        KeyHeaderLine {
            label: Some("Section Key:"),
            value: key_label_of(keys.own),
            target: Some(HitTarget::SectionAsComposed),
            quiet: false,
        },
        KeyHeaderLine {
            label: Some("Section Tempo:"),
            value: section_tempo,
            target: None,
            quiet: false,
        },
    ];
    // What the selected entry plays, which may be its own tempo or the
    // song's, not the section's.
    if let Some(milli) = keys.entry_tempo {
        lines.push(KeyHeaderLine {
            label: Some("Entry Tempo:"),
            value: beats_per_minute_text(milli),
            target: None,
            quiet: false,
        });
    }
    // The key the selected entry plays the section in.
    if let Some(key) = keys.entry_key {
        lines.push(KeyHeaderLine {
            label: Some("Entry Key:"),
            value: key_label_of(key),
            target: None,
            quiet: false,
        });
    }
    if let Some(note) = keys.own_note() {
        lines.push(KeyHeaderLine {
            label: None,
            value: format!("({note})"),
            target: None,
            quiet: true,
        });
    }
    for (key, entry) in &keys.transpositions {
        lines.push(KeyHeaderLine {
            label: Some("Transposition:"),
            value: key_label_of(*key),
            target: Some(HitTarget::CompositionEntry(*entry)),
            quiet: false,
        });
    }
    let text_left: f32 = left + 0.4 * unit;
    let mut line_top: f32 = top;
    for line in lines {
        let area: ScreenRect = rect(left, line_top, width, (KEY_LINE_UNITS - 0.2) * unit);
        let color: [f32; 4] = if line.quiet {
            colors::text_faint()
        } else {
            colors::text_soft()
        };
        // Left justified and never cut short: the words are few enough to
        // fit the column.
        let text: String = match line.label {
            Some(label) => format!("{label} {}", line.value),
            None => line.value,
        };
        canvas.text(
            &text,
            text_left,
            line_top + KEY_BASELINE_UNITS * unit,
            em,
            Align::Left,
            color,
        )?;
        if let Some(target) = line.target {
            canvas.hit(area, target);
        }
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
    // Room after the barline for an accidental, and for a key or time
    // signature where the bar changes key or meter; 1.2 spaces before the
    // next barline.
    let lead_in_spaces: f32 = spacing.lead_in_spaces();
    bar_left
        + lead_in_spaces * space
        + spacing.fraction_at(offset_ticks) * (bar_width - (lead_in_spaces + 1.2) * space)
}

/// The bar's spacing, from the starts of every track's elements in it, so
/// notes that sound together line up on every staff. A bar held over full
/// on one track spreads them all over its longer time.
fn spacing_of(bar: &BarView) -> BarSpacing {
    let mut starts_ticks: Vec<u64> = bar
        .tracks
        .iter()
        .filter(|track_bar: &&TrackBarView| track_bar.has_line)
        .flat_map(|track_bar: &TrackBarView| track_bar.elements.iter())
        .map(|element: &ElementView| element.offset_ticks)
        .collect();
    // The cue lines' elements line up with the notes too.
    starts_ticks.extend(
        bar.tracks
            .iter()
            .flat_map(|track_bar: &TrackBarView| track_bar.cue_lines.iter())
            .flat_map(|line: &CueLineBarView| line.elements.iter())
            .map(|element: &CueElementView| element.offset_ticks),
    );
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
    // A MIDI note track's notes never move with a key, so its staff carries
    // no key signature and writes each note's accidental.
    let midi_notes: bool = timeline
        .tracks
        .get(track_index)
        .is_some_and(|track| track.midi_notes);
    let first_key: Option<Key> = first_entry.and_then(|entry| entry.key);
    // The meter of the first bar in view, which a view starting part way
    // through a section of changing meters may not share with its first bar.
    let first_meter: Option<MeterShown> = shown.first().and_then(|strip_bar| {
        let entry: &EntryView = timeline.entries.get(strip_bar.entry)?;
        meter_in_force(entry, strip_bar.bar)
    });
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
        // Each clef stands on the line it names: G on the second line, F on
        // the fourth, C (middle C) on the middle line for alto and the
        // fourth for tenor.
        let (clef_glyph, clef_step): (char, i32) = match staff.clef {
            Clef::Treble | Clef::Grand => (G_CLEF, 2),
            Clef::Bass => (F_CLEF, 6),
            Clef::Alto => (C_CLEF, 4),
            Clef::Tenor => (C_CLEF, 6),
            Clef::Percussion => (PERCUSSION_CLEF, 4),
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
            // The room is kept on a MIDI note track too, so every track's
            // time signature stands at the same place.
            if !midi_notes {
                draw_key_signature(canvas, *staff, key, time_x)?;
            }
            let count: usize = usize::from(KeySignature::of(key).fifths().unsigned_abs());
            time_x += count_as_f32(count) * ACCIDENTAL_STEP_SPACES * space;
        }
        if let Some(shown) = &first_meter {
            draw_time_signatures(canvas, *staff, shown, time_x + 0.6 * space)?;
        }
    }
    // A repeated entry shows its bars once per pass, but the selection is
    // a bar of the section, so it is marked in one pass only: the pass
    // playing, else the one it was selected in.
    let selected_pass: u32 = match (play.playing, place) {
        (true, Some(place)) if place.entry_index == session.selection.entry => place.pass_number,
        // The Section Editor draws each entry once.
        _ if session.mode == Mode::SectionEditor => 1,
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
        if let Some(signatures) = layout.signatures.get(column) {
            draw_bar_signatures(canvas, layout, signatures, bar_left, !midi_notes)?;
        }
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
    draw_octave_signs(canvas, layout, &layout.octave_signs)?;
    // A hidden dynamics line is a dashed row below the track instead.
    if !session.is_line_hidden(&timeline.tracks[track_index].name, TrackLine::Dynamics) {
        draw_dynamics(canvas, layout, timeline, shown, spacings, track_index)?;
    }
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

/// An octave sign as placed on one staff of a track, in the bars in view.
#[derive(Debug, Clone, Copy, PartialEq)]
struct OctaveSign {
    /// 1 for 8va, 2 for 15ma, −1 for 8vb, −2 for 15mb, each with its
    /// dashed line and hook; 0 for `loco`, the word alone.
    shift_octaves: i8,
    above: bool,
    /// Which staff of the track (0 is the top one).
    staff_index: usize,
    start_x: f32,
    /// Where the dashed line ends: where the time of the last element under
    /// the sign ends.
    end_x: f32,
    /// The label's baseline, in staff spaces below the staff's bottom line
    /// (negative above it).
    baseline_spaces: f32,
}

/// A run of elements under one octave sign, while it is placed: where it
/// starts and ends across the screen, and how high and low its notes reach
/// on each staff, in staff spaces below that staff's bottom line.
struct OctaveRun {
    shift_octaves: i8,
    start_x: f32,
    end_x: f32,
    /// Per staff: the highest and lowest points of the run's notes there.
    reach_spaces: Vec<Option<(f32, f32)>>,
}

impl OctaveRun {
    /// The sign that closes the run: an 8va over the top staff holding its
    /// notes, clear above them; an 8vb under the bottom staff holding them,
    /// clear below them. A run of rests only takes the outer staff.
    fn sign(&self) -> OctaveSign {
        let above: bool = self.shift_octaves > 0;
        let held = |index: usize| -> Option<(usize, (f32, f32))> {
            self.reach_spaces
                .get(index)
                .copied()
                .flatten()
                .map(|reach| (index, reach))
        };
        let staff_count: usize = self.reach_spaces.len().max(1);
        let holding: Option<(usize, (f32, f32))> = if above {
            (0..staff_count).find_map(held)
        } else {
            (0..staff_count).rev().find_map(held)
        };
        let staff_index: usize =
            holding.map_or(if above { 0 } else { staff_count - 1 }, |held| held.0);
        let baseline_spaces: f32 = match (above, holding) {
            (true, Some((_, (top_spaces, _)))) => {
                OCTAVE_ABOVE_BASELINE_SPACES.min(top_spaces - OCTAVE_CLEARANCE_SPACES)
            }
            (false, Some((_, (_, low_spaces)))) => OCTAVE_BELOW_BASELINE_SPACES
                .max(low_spaces + OCTAVE_CLEARANCE_SPACES + OCTAVE_LABEL_TOP_SPACES),
            (true, None) => OCTAVE_ABOVE_BASELINE_SPACES,
            (false, None) => OCTAVE_BELOW_BASELINE_SPACES,
        };
        OctaveSign {
            shift_octaves: self.shift_octaves,
            above,
            staff_index,
            start_x: self.start_x,
            end_x: self.end_x,
            baseline_spaces,
        }
    }
}

/// One mark of a dynamics line as placed on the strip.
#[derive(Debug, Clone, Copy)]
enum PlacedDynamic {
    Level {
        x: f32,
        glyph: char,
        column: usize,
        entry: usize,
    },
    /// A crescendo or diminuendo: it runs on to the next level written,
    /// across the bars between.
    Hairpin {
        start_x: f32,
        crescendo: bool,
        column: usize,
        entry: usize,
        /// It began in a bar before the view: it comes in from the left,
        /// already open part of the way.
        continued: bool,
    },
}

/// The glyph of a level (SMuFL, "Dynamics").
fn level_glyph(level: DynamicLevel) -> char {
    match level {
        DynamicLevel::Pianissimo => DYNAMIC_PIANISSIMO,
        DynamicLevel::Piano => DYNAMIC_PIANO,
        DynamicLevel::MezzoPiano => DYNAMIC_MEZZO_PIANO,
        DynamicLevel::MezzoForte => DYNAMIC_MEZZO_FORTE,
        DynamicLevel::Forte => DYNAMIC_FORTE,
        DynamicLevel::Fortissimo => DYNAMIC_FORTISSIMO,
    }
}

/// The dynamics row's baseline for the letters, and the middle line of its
/// hairpins: below a single staff, at the track's measured depth; halfway
/// between the two staves of a grand staff (EFS-5.12).
fn dynamics_row_y(layout: &TrackLayout) -> (f32, f32) {
    let space: f32 = layout.space;
    let middle_y: f32 = match layout.staves.as_slice() {
        [upper, lower] => {
            // The upper staff's bottom line and the lower staff's top line.
            f32::midpoint(upper.bottom_y, lower.bottom_y - STAFF_HEIGHT_SPACES * space)
        }
        staves => staves.last().map_or(layout.top_y, |staff: &Staff| {
            staff.bottom_y + layout.dynamics_baseline_below_staff_spaces * space - 0.6 * space
        }),
    };
    (middle_y + 0.6 * space, middle_y)
}

/// How far below a single staff's bottom line the dynamics row's baseline
/// stands, in staff spaces: at its usual depth, or lower, so the tallest
/// letter stays a clearance below the lowest note in view. One depth for
/// the whole track in view, so the marks stand on one line, as print keeps
/// them.
fn dynamics_baseline_below_staff_spaces(lowest_below_staff_spaces: Option<f32>) -> f32 {
    lowest_below_staff_spaces.map_or(
        DYNAMICS_BASELINE_BELOW_STAFF_SPACES,
        |lowest_spaces: f32| {
            DYNAMICS_BASELINE_BELOW_STAFF_SPACES
                .max(lowest_spaces + DYNAMICS_CLEARANCE_SPACES + DYNAMICS_LETTER_TOP_SPACES)
        },
    )
}

/// How far below its single staff's bottom line the track's notes in view
/// reach, in staff spaces, as `draw_notes` draws them: noteheads with their
/// ledger lines, and stems drawn down. `None` when no note is in view.
/// Rests, and a bar written `%`, stay inside the staff.
fn lowest_below_staff_spaces(
    timeline: &Timeline,
    shown: &[StripBar],
    track_index: usize,
    clef: Clef,
) -> Option<f32> {
    // A staff whose bottom line is at 0 with a space of 1 measures downward
    // in staff spaces.
    let staff: Staff = Staff {
        clef,
        bottom_y: 0.0,
        space: 1.0,
    };
    shown
        .iter()
        .filter_map(|strip_bar: &StripBar| {
            timeline
                .entries
                .get(strip_bar.entry)
                .and_then(|entry: &EntryView| entry.bars.get(strip_bar.bar))
                .and_then(|bar: &BarView| bar.tracks.get(track_index))
        })
        .filter(|track_bar: &&TrackBarView| track_bar.has_line && !track_bar.bar_again)
        .flat_map(|track_bar: &TrackBarView| track_bar.elements.iter())
        .filter(|element: &&ElementView| !element.rest)
        .filter_map(|element: &ElementView| {
            let steps: Vec<i32> = written_pitches(element)
                .iter()
                .map(|pitch: &Pitch| staff.step_of(*pitch))
                .collect();
            let lowest: i32 = steps.iter().copied().min()?;
            let highest: i32 = steps.iter().copied().max()?;
            let up: bool = stem_goes_up(lowest, highest);
            Some(notes_low_y(
                staff,
                lowest,
                up,
                element.value.map(NoteValue::base),
            ))
        })
        .reduce(f32::max)
}

/// The track's dynamics line as print engraves it, in the soft colour of
/// the tempo marks: each level's letters where it stands, and each
/// crescendo and diminuendo as one hairpin from where it is written to the
/// next level, across the bars between, as it plays.
fn draw_dynamics(
    canvas: &mut Canvas<'_>,
    layout: &TrackLayout,
    timeline: &Timeline,
    shown: &[StripBar],
    spacings: &[BarSpacing],
    track_index: usize,
) -> Result<(), RenderError> {
    let space: f32 = layout.space;
    let mut placed: Vec<PlacedDynamic> = Vec::new();
    let mut previous_entry: Option<usize> = None;
    for (column, strip_bar) in shown.iter().enumerate() {
        let Some(entry) = timeline.entries.get(strip_bar.entry) else {
            continue;
        };
        let Some(bar) = entry.bars.get(strip_bar.bar) else {
            continue;
        };
        let Some(track_bar) = bar.tracks.get(track_index).filter(|bar| bar.has_dynamics) else {
            continue;
        };
        let bar_left: f32 = layout.music_left + count_as_f32(column) * layout.bar_width;
        let x_of = |ticks: u64| -> f32 {
            element_x(bar_left, layout.bar_width, space, &spacings[column], ticks)
        };
        // The first bar of a section in view: a crescendo written in a bar
        // before it is still going.
        if previous_entry != Some(strip_bar.entry) {
            previous_entry = Some(strip_bar.entry);
            if let Some(mark) = mark_before(entry, strip_bar.bar, track_index)
                && matches!(mark, DynamicMark::Crescendo | DynamicMark::Diminuendo)
            {
                placed.push(PlacedDynamic::Hairpin {
                    start_x: x_of(0),
                    crescendo: mark == DynamicMark::Crescendo,
                    column,
                    entry: strip_bar.entry,
                    continued: true,
                });
            }
        }
        for view in &track_bar.dynamics {
            placed.push(match view.mark {
                DynamicMark::Level(level) => PlacedDynamic::Level {
                    x: x_of(view.offset_ticks),
                    glyph: level_glyph(level),
                    column,
                    entry: strip_bar.entry,
                },
                DynamicMark::Crescendo | DynamicMark::Diminuendo => PlacedDynamic::Hairpin {
                    start_x: x_of(view.offset_ticks),
                    crescendo: view.mark == DynamicMark::Crescendo,
                    column,
                    entry: strip_bar.entry,
                    continued: false,
                },
            });
        }
    }
    // Where each section's last bar in view ends: a hairpin whose level is
    // past the view runs to there.
    let section_end_x = |entry: usize| -> f32 {
        let last_column: usize = shown
            .iter()
            .rposition(|strip_bar: &StripBar| strip_bar.entry == entry)
            .unwrap_or(0);
        layout.music_left + count_as_f32(last_column + 1) * layout.bar_width - 0.6 * space
    };
    draw_placed_dynamics(canvas, layout, &placed, section_end_x)
}

/// The last mark of the track's dynamics line before bar `bar_index` of
/// `entry`, if any.
fn mark_before(entry: &EntryView, bar_index: usize, track_index: usize) -> Option<DynamicMark> {
    entry
        .bars
        .get(..bar_index)?
        .iter()
        .rev()
        .find_map(|bar: &BarView| {
            bar.tracks
                .get(track_index)
                .and_then(|track_bar| track_bar.dynamics.last())
                .map(|view: &DynamicView| view.mark)
        })
}

/// The placed marks drawn: the letters, and each hairpin from just after
/// the letters before it in its bar to just before the next level of its
/// section, or to `section_end_x` of its section when that level is past
/// the view.
fn draw_placed_dynamics(
    canvas: &mut Canvas<'_>,
    layout: &TrackLayout,
    placed: &[PlacedDynamic],
    section_end_x: impl Fn(usize) -> f32,
) -> Result<(), RenderError> {
    let space: f32 = layout.space;
    let em: f32 = DYNAMICS_EM_SPACES * space;
    let (baseline_y, middle_y): (f32, f32) = dynamics_row_y(layout);
    for (index, item) in placed.iter().enumerate() {
        match *item {
            PlacedDynamic::Level { x, glyph, .. } => {
                canvas.music(glyph, x, baseline_y, em, colors::text_soft())?;
            }
            PlacedDynamic::Hairpin {
                start_x,
                crescendo,
                column,
                entry,
                continued,
            } => {
                let after_letters: Option<f32> = index
                    .checked_sub(1)
                    .and_then(|before: usize| placed.get(before))
                    .and_then(|before: &PlacedDynamic| match *before {
                        PlacedDynamic::Level {
                            x,
                            glyph,
                            column: level_column,
                            ..
                        } if level_column == column => {
                            Some(x + canvas.music_advance(glyph, em) + 0.3 * space)
                        }
                        _ => None,
                    });
                let end_x: f32 = placed
                    .get(index + 1)
                    .and_then(|next: &PlacedDynamic| match *next {
                        PlacedDynamic::Level {
                            x,
                            entry: level_entry,
                            ..
                        } if level_entry == entry => Some(x - 0.3 * space),
                        _ => None,
                    })
                    .unwrap_or_else(|| section_end_x(entry));
                let start_x: f32 = after_letters.map_or(start_x, |after| start_x.max(after));
                draw_hairpin(
                    canvas,
                    (start_x, end_x, crescendo, continued),
                    middle_y,
                    space,
                );
            }
        }
    }
    Ok(())
}

/// A hairpin from `start_x` to `end_x`: a crescendo opens to the right, a
/// diminuendo closes. One `continued` from before the view is part way
/// along at its left end: a crescendo already a third open, a diminuendo
/// already a third closed.
fn draw_hairpin(
    canvas: &mut Canvas<'_>,
    (start_x, end_x, crescendo, continued): (f32, f32, bool, bool),
    middle_y: f32,
    space: f32,
) {
    let half_opening: f32 = HAIRPIN_OPENING_SPACES * space / 2.0;
    // Half the gap between the lines at the left end and at the right end.
    let (left_half, right_half): (f32, f32) = match (crescendo, continued) {
        (true, false) => (0.0, half_opening),
        (true, true) => (half_opening / 3.0, half_opening),
        (false, false) => (half_opening, 0.0),
        (false, true) => (half_opening * 2.0 / 3.0, 0.0),
    };
    for side in [-1.0_f32, 1.0] {
        canvas.line(
            (start_x, middle_y + side * left_half),
            (end_x, middle_y + side * right_half),
            1.0,
            colors::text_soft(),
        );
    }
}

/// The octave signs of a track's bars in view, as print engraves them
/// (EFS-5.12): each `+8va` or `-8va` composed starts a fresh 8va or 8vb
/// (15ma or 15mb for two octaves) with a dashed line to the end of the last
/// note under it, closed by a hook; `loco` stands where it is composed.
/// The x of an element in a column comes from `x_of`; `space` is a staff
/// space across the screen.
fn octave_signs(
    timeline: &Timeline,
    shown: &[StripBar],
    track_index: usize,
    clef: Clef,
    (x_of, space): (impl Fn(usize, u64) -> f32, f32),
) -> Vec<OctaveSign> {
    // Each staff measured in staff spaces, downward from its bottom line.
    let staves: Vec<Staff> = staves_of(clef, 0.0, 1.0)
        .into_iter()
        .map(|staff: Staff| Staff {
            bottom_y: 0.0,
            ..staff
        })
        .collect();
    let grand: bool = staves.len() > 1;
    let mut signs: Vec<OctaveSign> = Vec::new();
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
        // Signs belong to a section's line: a new section starts plain.
        if previous_entry != Some(strip_bar.entry) {
            signs.extend(run.take().map(|ended: OctaveRun| ended.sign()));
            previous_entry = Some(strip_bar.entry);
        }
        for element in &track_bar.elements {
            let x: f32 = x_of(column, element.offset_ticks);
            let shift: i8 = element.octave_shift_octaves;
            let continues: bool = run
                .as_ref()
                .is_some_and(|current: &OctaveRun| current.shift_octaves == shift)
                && !element.octave_sign_written;
            if !continues {
                let ended: Option<OctaveSign> = run.take().map(|ended: OctaveRun| ended.sign());
                signs.extend(ended);
                if shift == 0 && element.octave_sign_written {
                    // `loco` beside the line it ends; with no line before
                    // it, above the staff.
                    signs.push(OctaveSign {
                        shift_octaves: 0,
                        start_x: x,
                        end_x: x,
                        ..ended.unwrap_or(OctaveSign {
                            shift_octaves: 0,
                            above: true,
                            staff_index: 0,
                            start_x: x,
                            end_x: x,
                            baseline_spaces: OCTAVE_ABOVE_BASELINE_SPACES,
                        })
                    });
                }
                if shift != 0 {
                    run = Some(OctaveRun {
                        shift_octaves: shift,
                        start_x: x,
                        end_x: x,
                        reach_spaces: vec![None; staves.len()],
                    });
                }
            }
            let Some(current) = run.as_mut() else {
                continue;
            };
            // To where the element's time ends, and at least past its head.
            let end_x: f32 = (x_of(column, element.offset_ticks + element.length_ticks)
                - OCTAVE_LINE_END_GAP_SPACES * space)
                .max(x + NOTEHEAD_SPACES * space);
            current.end_x = current.end_x.max(end_x);
            // A bar written `%` draws no notes of its own.
            if element.rest || track_bar.bar_again {
                continue;
            }
            let written: Vec<Pitch> = written_pitches(element);
            let base: Option<BaseValue> = element.value.map(NoteValue::base);
            for (staff_index, staff) in staves.iter().enumerate() {
                let steps: Vec<i32> = written
                    .iter()
                    .filter(|pitch: &&Pitch| staff_holds(*staff, **pitch, grand))
                    .map(|pitch: &Pitch| staff.step_of(*pitch))
                    .collect();
                let (Some(lowest), Some(highest)) =
                    (steps.iter().copied().min(), steps.iter().copied().max())
                else {
                    continue;
                };
                let up: bool = stem_goes_up(lowest, highest);
                let top_spaces: f32 = notes_top_y(*staff, highest, up, base);
                let low_spaces: f32 = notes_low_y(*staff, lowest, up, base);
                let reach: &mut Option<(f32, f32)> = &mut current.reach_spaces[staff_index];
                *reach = Some(reach.map_or((top_spaces, low_spaces), |(top, low)| {
                    (top.min(top_spaces), low.max(low_spaces))
                }));
            }
        }
    }
    signs.extend(run.map(|ended: OctaveRun| ended.sign()));
    signs
}

/// How far below a staff's bottom line the octave signs below it reach, in
/// staff spaces: their labels' baselines. `None` when there is none.
fn octave_signs_below_spaces(signs: &[OctaveSign], staff_index: usize) -> Option<f32> {
    signs
        .iter()
        .filter(|sign: &&OctaveSign| !sign.above && sign.staff_index == staff_index)
        .map(|sign: &OctaveSign| sign.baseline_spaces)
        .reduce(f32::max)
}

/// The octave signs drawn: each label in the music font, its dashed line
/// at the middle of the label's height to the run's end, and the hook that
/// closes it, toward the staff; `loco` as its word.
fn draw_octave_signs(
    canvas: &mut Canvas<'_>,
    layout: &TrackLayout,
    signs: &[OctaveSign],
) -> Result<(), RenderError> {
    let space: f32 = layout.space;
    for sign in signs {
        let Some(staff) = layout.staves.get(sign.staff_index) else {
            continue;
        };
        let baseline_y: f32 = staff.bottom_y + sign.baseline_spaces * space;
        let label: char = match sign.shift_octaves {
            0 => {
                canvas.text(
                    "loco",
                    sign.start_x,
                    baseline_y,
                    1.2 * space,
                    Align::Left,
                    colors::text_soft(),
                )?;
                continue;
            }
            1 => OTTAVA_ALTA,
            -1 => OTTAVA_BASSA_VB,
            shift if shift > 0 => QUINDICESIMA_ALTA,
            _ => QUINDICESIMA_BASSA_MB,
        };
        let em: f32 = OCTAVE_LABEL_EM_SPACES * space;
        canvas.music(label, sign.start_x, baseline_y, em, colors::text_soft())?;
        let line_y: f32 = baseline_y - OCTAVE_LABEL_TOP_SPACES / 2.0 * space;
        let mut dash_x: f32 = sign.start_x + canvas.music_advance(label, em) + 0.4 * space;
        let end_x: f32 = sign.end_x.max(dash_x + space);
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
        let hook_y: f32 = if sign.above {
            line_y + space
        } else {
            line_y - space
        };
        canvas.line((end_x, line_y), (end_x, hook_y), 1.0, colors::text_soft());
    }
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

/// The numbers of `track_index`'s cue lines in the bars in view, line 1
/// first: a section without one of them leaves that row empty in its bars.
fn cue_numbers_in_view(timeline: &Timeline, shown: &[StripBar], track_index: usize) -> Vec<u8> {
    let mut numbers: Vec<u8> = shown
        .iter()
        .filter_map(|strip_bar: &StripBar| {
            timeline
                .entries
                .get(strip_bar.entry)
                .and_then(|entry: &EntryView| entry.bars.get(strip_bar.bar))
                .and_then(|bar: &BarView| bar.tracks.get(track_index))
        })
        .flat_map(|track_bar: &TrackBarView| track_bar.cue_lines.iter())
        .map(|line: &CueLineBarView| line.number)
        .collect();
    numbers.sort_unstable();
    numbers.dedup();
    numbers
}

/// Where a cue line's row, or a hidden line's dashed row, goes: below its
/// track.
#[derive(Debug, Clone, Copy)]
struct CueRowPlace {
    top_y: f32,
    left_x: f32,
    right_x: f32,
    music_left: f32,
    bar_width: f32,
    unit: f32,
    space: f32,
}

/// A frame round a line's name, its text drawn from `(x, baseline)`: the
/// line itself is selected (EFS-5.14).
fn frame_name(canvas: &mut Canvas<'_>, (x, baseline): (f32, f32), name: &str, em: f32) {
    let width: f32 = canvas.text_width(name, em);
    canvas.frame(
        rect(
            x - 0.4 * em,
            baseline - 1.1 * em,
            width + 0.8 * em,
            1.5 * em,
        ),
        2.0,
        colors::focus_edge(),
    );
}

/// For each bar in view, whether its section has line `line` of track
/// `track_index`: a hidden line's dashes are drawn only in those bars.
fn line_in_bars(
    timeline: &Timeline,
    shown: &[StripBar],
    track_index: usize,
    line: TrackLine,
) -> Vec<bool> {
    shown
        .iter()
        .map(|strip_bar: &StripBar| {
            timeline
                .entries
                .get(strip_bar.entry)
                .and_then(|entry: &EntryView| entry.bars.get(strip_bar.bar))
                .and_then(|bar: &BarView| bar.tracks.get(track_index))
                .is_some_and(|track_bar: &TrackBarView| match line {
                    TrackLine::Notes => track_bar.has_line,
                    TrackLine::Dynamics => track_bar.has_dynamics,
                    TrackLine::Cue(number) => track_bar
                        .cue_lines
                        .iter()
                        .any(|cue_line: &CueLineBarView| cue_line.number == number),
                })
        })
        .collect()
}

/// A line hidden with H (EFS-1.5): one short row, its name at the start
/// and a dashed line across the bars whose section has the line
/// (`in_bars`, one flag per bar in view). The caller raises the selected
/// row; `itself` frames the name. A muted line (EFS-5.16) still says
/// `muted`, beside the name at the header's end: the short row has no room
/// under it.
fn draw_hidden_row(
    canvas: &mut Canvas<'_>,
    place: CueRowPlace,
    name: &str,
    (selected, itself): (bool, bool),
    muted: bool,
    in_bars: &[bool],
) -> Result<(), RenderError> {
    let unit: f32 = place.unit;
    let baseline: f32 = place.top_y + 1.35 * unit;
    let name_x: f32 = place.left_x + 0.5 * unit;
    let muted_em: f32 = 0.95 * unit;
    let muted_right_x: f32 = place.music_left - 0.5 * unit;
    // The name gives up the room `muted` takes, with a gap of 0.5 unit.
    let muted_room: f32 = if muted {
        canvas.text_width("muted", muted_em) + 0.5 * unit
    } else {
        0.0
    };
    if muted {
        canvas.text(
            "muted",
            muted_right_x,
            baseline,
            muted_em,
            Align::Right,
            colors::muted_line(),
        )?;
    }
    canvas.text_fitted(
        name,
        name_x,
        baseline,
        0.95 * unit,
        muted_right_x - name_x - muted_room,
        if selected {
            colors::text()
        } else {
            colors::text_soft()
        },
    )?;
    if itself {
        frame_name(canvas, (name_x, baseline), name, 0.95 * unit);
    }
    let line_y: f32 = baseline - 0.35 * unit;
    let last_x: f32 = place.right_x - unit;
    // Neighbouring bars that have the line are one run, so the dashes keep
    // their spacing across the barlines between them.
    let mut first_column: usize = 0;
    for run in in_bars.chunk_by(|left: &bool, right: &bool| left == right) {
        if run.first() == Some(&true) {
            let run_end_x: f32 = (place.music_left
                + count_as_f32(first_column + run.len()) * place.bar_width)
                .min(last_x);
            let mut x: f32 = place.music_left + count_as_f32(first_column) * place.bar_width;
            while x < run_end_x {
                let dash_end_x: f32 = (x + 0.6 * unit).min(run_end_x);
                canvas.line((x, line_y), (dash_end_x, line_y), 1.0, colors::text_faint());
                x += 1.2 * unit;
            }
        }
        first_column += run.len();
    }
    Ok(())
}

/// "dynamics" in a track's header, at its dynamics row's baseline: brighter
/// when the line is selected, framed when the line itself is.
fn draw_dynamics_name(
    canvas: &mut Canvas<'_>,
    at: (f32, f32),
    em: f32,
    (selected, itself): (bool, bool),
) -> Result<(), RenderError> {
    canvas.text(
        "dynamics",
        at.0,
        at.1,
        em,
        Align::Left,
        if selected {
            colors::text()
        } else {
            colors::text_soft()
        },
    )?;
    if itself {
        frame_name(canvas, at, "dynamics", em);
    }
    Ok(())
}

/// A track's dynamics line in a row of its own, below its hidden notes
/// line: "dynamics" in the header and the marks, as print engraves them,
/// across the row's middle.
fn draw_dynamics_alone(
    canvas: &mut Canvas<'_>,
    place: CueRowPlace,
    row_height: f32,
    (timeline, shown, spacings): (&Timeline, &[StripBar], &[BarSpacing]),
    track_index: usize,
    selection: (bool, bool),
) -> Result<(), RenderError> {
    let space: f32 = place.space;
    // A staff placed above the row, so the dynamics row of a single staff
    // (`dynamics_row_y`) falls on the row's middle.
    let middle_y: f32 = place.top_y + row_height / 2.0;
    let bottom_y: f32 = middle_y - (DYNAMICS_BASELINE_BELOW_STAFF_SPACES - 0.6) * space;
    let layout: TrackLayout = TrackLayout {
        top_y: place.top_y,
        source_y: None,
        rhythm_y: None,
        staves: vec![Staff {
            clef: Clef::Treble,
            bottom_y,
            space,
        }],
        dynamics_baseline_below_staff_spaces: DYNAMICS_BASELINE_BELOW_STAFF_SPACES,
        octave_signs: Vec::new(),
        signatures: Vec::new(),
        space,
        music_left: place.music_left,
        bar_width: place.bar_width,
        header_left: place.left_x,
    };
    let (baseline_y, _): (f32, f32) = dynamics_row_y(&layout);
    draw_dynamics_name(
        canvas,
        (place.left_x + 0.5 * place.unit, baseline_y),
        0.9 * place.unit,
        selection,
    )?;
    draw_dynamics(canvas, &layout, timeline, shown, spacings, track_index)
}

/// The selected elements of a selected cue line: entry, the first and last
/// element index in the line, and the first selected bar as played.
#[derive(Debug, Clone, Copy)]
struct CueSelection {
    entry: usize,
    first: usize,
    last: usize,
    bar: usize,
}

impl CueSelection {
    /// Whether element `index`, drawn in `strip_bar`, is selected. One
    /// element is marked only in its selected bar, as a selected note is.
    fn marks(self, strip_bar: &StripBar, index: usize) -> bool {
        strip_bar.entry == self.entry
            && (self.first..=self.last).contains(&index)
            && (strip_bar.bar == self.bar || self.first != self.last)
    }
}

/// A cue line's row (`Cue_Spec.md`, section 5): "cue line n" in the
/// header, and in each bar in view that has the line, a one-line staff with
/// its rests and its cues. A cue is a note in standard notation (notehead,
/// stem, flags and dots of its note value), with the cue's small symbol
/// above it and the value it sends above that. Stems go down, so the room
/// above the note stays clear for the symbol. The caller raises the
/// selected row; `selection` marks its selected elements. Each element
/// takes a click (`cue_place`: the line's place among the section's cue
/// lines).
fn draw_cue_row(
    canvas: &mut Canvas<'_>,
    place: CueRowPlace,
    (timeline, shown, spacings): (&Timeline, &[StripBar], &[BarSpacing]),
    (track_index, number, cue_place): (usize, u8, Option<usize>),
    (selection, row_selected, itself): (Option<CueSelection>, bool, bool),
) -> Result<(), RenderError> {
    let space: f32 = place.space;
    let line_y: f32 = place.top_y + CUE_LINE_BELOW_ROW_TOP_SPACES * space;
    let name: String = format!("cue line {number}");
    let name_at: (f32, f32) = (place.left_x + 0.5 * place.unit, line_y + 0.35 * place.unit);
    canvas.text(
        &name,
        name_at.0,
        name_at.1,
        0.9 * place.unit,
        Align::Left,
        if row_selected {
            colors::text()
        } else {
            colors::text_soft()
        },
    )?;
    if itself {
        frame_name(canvas, name_at, &name, 0.9 * place.unit);
    }
    for (column, strip_bar) in shown.iter().enumerate() {
        let Some(cue_line) = timeline
            .entries
            .get(strip_bar.entry)
            .and_then(|entry: &EntryView| entry.bars.get(strip_bar.bar))
            .and_then(|bar: &BarView| bar.tracks.get(track_index))
            .and_then(|track_bar: &TrackBarView| {
                track_bar
                    .cue_lines
                    .iter()
                    .find(|line: &&CueLineBarView| line.number == number)
            })
        else {
            continue;
        };
        let bar_left: f32 = place.music_left + count_as_f32(column) * place.bar_width;
        // Each element's column: the selected ones marked as a selected
        // note is, and each taking a click.
        for element in &cue_line.elements {
            let x: f32 = element_x(
                bar_left,
                place.bar_width,
                space,
                &spacings[column],
                element.offset_ticks,
            );
            let column_rect: ScreenRect = rect(
                x - 0.6 * space,
                place.top_y,
                2.6 * space,
                CUE_ROW_SPACES * space - 0.3 * space,
            );
            if selection.is_some_and(|selection: CueSelection| {
                selection.marks(strip_bar, element.line_element_index)
            }) {
                canvas.fill(column_rect, colors::selection_fill());
                canvas.frame(column_rect, 1.0, colors::selection_edge());
            }
            if let Some(cue_place) = cue_place {
                canvas.hit(
                    column_rect,
                    HitTarget::CueElement {
                        entry: strip_bar.entry,
                        bar: strip_bar.bar,
                        track: track_index,
                        place: cue_place,
                        element: element.line_element_index,
                    },
                );
            }
        }
        // The line across the bar, with a short barline at each end.
        canvas.line(
            (bar_left, line_y),
            (bar_left + place.bar_width, line_y),
            1.0,
            colors::staff_line(),
        );
        for x in [bar_left, bar_left + place.bar_width] {
            canvas.line(
                (x, line_y - 1.2 * space),
                (x, line_y + 1.2 * space),
                THIN_BARLINE_PIXELS,
                colors::staff_line(),
            );
        }
        for element in &cue_line.elements {
            let x: f32 = element_x(
                bar_left,
                place.bar_width,
                space,
                &spacings[column],
                element.offset_ticks,
            );
            draw_cue_element(canvas, element, (x, line_y), space)?;
        }
    }
    Ok(())
}

/// One element of a cue line at `x` on the line at `line_y`: a rest, or a
/// cue's symbol with its stem, flags, dots and value.
fn draw_cue_element(
    canvas: &mut Canvas<'_>,
    element: &CueElementView,
    (x, line_y): (f32, f32),
    space: f32,
) -> Result<(), RenderError> {
    let base: Option<BaseValue> = element.value.map(NoteValue::base);
    // Bravura's em is 4 staff spaces.
    let em: f32 = 4.0 * space;
    let Some(cue) = &element.cue else {
        draw_rest(canvas, base, x, line_y, em, colors::text_soft())?;
        return draw_dots(
            canvas,
            element.value,
            x + 1.6 * space,
            line_y - 0.5 * space,
            em,
            space,
            colors::text_soft(),
        );
    };
    let color: [f32; 4] = colors::note();
    // The note as on any line: its notehead on the line, a stem down with
    // the value's flags, and its dots in the space above the line.
    let head: char = match base {
        Some(BaseValue::Whole) => NOTEHEAD_WHOLE,
        Some(BaseValue::Half) => NOTEHEAD_HALF,
        _ => NOTEHEAD_BLACK,
    };
    canvas.music(head, x, line_y, em, color)?;
    if base != Some(BaseValue::Whole) {
        // As a stem down leaves a notehead on a staff: from its left side,
        // half a space shorter than a staff's, as the rhythm line's are.
        let stem_x: f32 = x + 0.6;
        let stem_end_y: f32 = line_y + (stem_length_spaces(base) - 0.5) * space;
        canvas.line((stem_x, line_y), (stem_x, stem_end_y), 1.5, color);
        draw_flag(canvas, base, stem_x, stem_end_y, em, false, color)?;
    }
    draw_dots(
        canvas,
        element.value,
        x + (NOTEHEAD_SPACES + 0.35) * space,
        line_y - 0.5 * space,
        em,
        space,
        color,
    )?;
    // Above the note, clear of it: the cue's small symbol, and above that
    // the value it sends.
    let center_x: f32 = x + 0.5 * NOTEHEAD_SPACES * space;
    let symbol_height: f32 = CUE_SYMBOL_SPACES * space;
    let symbol_center_y: f32 = line_y - CUE_SYMBOL_ABOVE_LINE_SPACES * space;
    canvas.cue_symbol(
        &cue.glyph_name,
        (center_x, symbol_center_y),
        symbol_height,
        color,
    )?;
    if let Some(value) = cue.value {
        canvas.text(
            &value.to_string(),
            center_x,
            symbol_center_y - 0.5 * symbol_height - 0.35 * space,
            CUE_VALUE_EM_SPACES * space,
            Align::Center,
            colors::text_soft(),
        )?;
    }
    Ok(())
}

/// The signatures drawn after a bar's barline where the bar changes key or
/// meter from the bar before it in view. The first bar in view has none:
/// the header carries its key and meter.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct BarSignatures {
    key: Option<Key>,
    meter: Option<MeterShown>,
    /// The bar opens repeat signs: the signatures stand after their dots.
    after_repeat_sign: bool,
}

/// A meter, or a pattern of meters the bars take in turn, as its time
/// signatures are drawn: side by side, once, where it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MeterShown {
    meters: Vec<TimeSignature>,
    /// C or ¢ for a single meter the section writes so.
    sign: MeterSign,
}

impl MeterShown {
    /// Its time signatures' width, in staff spaces, with the gaps between.
    fn width_spaces(&self, canvas: &Canvas<'_>, space: f32) -> f32 {
        let widths: f32 = self
            .meters
            .iter()
            .map(|meter: &TimeSignature| {
                time_signature_width_spaces(canvas, *meter, self.sign, space)
            })
            .sum();
        widths + count_as_f32(self.meters.len().saturating_sub(1)) * TIME_SIGNATURE_GAP_SPACES
    }
}

impl BarSignatures {
    /// The room the signatures take before the bar's first note, in staff
    /// spaces: each signature's width and a gap of 0.6 spaces after it, and
    /// the opening repeat sign's dots before them.
    fn room_spaces(&self, canvas: &Canvas<'_>, space: f32) -> f32 {
        if self.key.is_none() && self.meter.is_none() {
            return 0.0;
        }
        let key_spaces: f32 = self.key.map_or(0.0, key_signature_room_spaces);
        let meter_spaces: f32 = self.meter.as_ref().map_or(0.0, |shown: &MeterShown| {
            shown.width_spaces(canvas, space) + 0.6
        });
        let repeat_spaces: f32 = if self.after_repeat_sign {
            REPEAT_OPENING_SPACES
        } else {
            0.0
        };
        key_spaces + meter_spaces + repeat_spaces
    }
}

/// A key signature's room, in staff spaces: its accidentals, and a gap of
/// 0.6 spaces after them.
fn key_signature_room_spaces(key: Key) -> f32 {
    let count: usize = usize::from(KeySignature::of(key).fifths().unsigned_abs());
    count_as_f32(count) * ACCIDENTAL_STEP_SPACES + 0.6
}

/// The meter or pattern in force at bar `bar_index` of `entry`, as drawn:
/// the last one written to start at or before it. C or ¢ where the section
/// writes its own single meter so.
fn meter_in_force(entry: &EntryView, bar_index: usize) -> Option<MeterShown> {
    let (start, meters): (usize, Vec<TimeSignature>) = entry
        .bars
        .get(..=bar_index)?
        .iter()
        .enumerate()
        .rev()
        .find_map(|(start, bar): (usize, &BarView)| {
            bar.meter_pattern.clone().map(|meters| (start, meters))
        })
        .or_else(|| entry.bars.get(bar_index).map(|bar| (0, vec![bar.meter])))?;
    let sign: MeterSign =
        if start == 0 && meters.len() == 1 && entry.meter == meters.first().copied() {
            entry.meter_sign
        } else {
            MeterSign::Numbers
        };
    Some(MeterShown { meters, sign })
}

/// Per bar in view, the key and time signatures drawn after its barline:
/// a key where the entry's key differs from the key before it; a meter, or
/// a pattern's meters side by side, once, where it is written to start and
/// differs from the one in force before it in view. A pattern's later bars
/// draw nothing.
fn bar_signatures(
    timeline: &Timeline,
    shown: &[StripBar],
    repeats: &[BarRepeats],
) -> Vec<BarSignatures> {
    let mut previous_key: Option<Key> = None;
    let mut previous_meter: Option<MeterShown> = None;
    shown
        .iter()
        .enumerate()
        .map(|(column, strip_bar): (usize, &StripBar)| {
            let Some((entry, bar)) = timeline.entries.get(strip_bar.entry).and_then(|entry| {
                entry
                    .bars
                    .get(strip_bar.bar)
                    .map(|bar: &BarView| (entry, bar))
            }) else {
                return BarSignatures::default();
            };
            let in_force: Option<MeterShown> = meter_in_force(entry, strip_bar.bar);
            let signatures: BarSignatures = if column == 0 {
                BarSignatures::default()
            } else {
                let starts_here: bool = bar.meter_pattern.is_some();
                BarSignatures {
                    key: entry.key.filter(|key: &Key| Some(*key) != previous_key),
                    // C to 4/4 is the same meter: only the meters count.
                    meter: in_force.clone().filter(|shown: &MeterShown| {
                        starts_here
                            && previous_meter.as_ref().map(|previous| &previous.meters)
                                != Some(&shown.meters)
                    }),
                    after_repeat_sign: repeats
                        .get(column)
                        .is_some_and(|here: &BarRepeats| here.opens),
                }
            };
            previous_key = entry.key.or(previous_key);
            previous_meter = in_force;
            signatures
        })
        .collect()
}

/// A bar's new key signature on each staff, then its new time signatures,
/// after the barline, or after an opening repeat sign's dots. A MIDI note
/// track draws no key signature (`draw_key` false), but its bars keep the
/// room for one, so every track's notes stand at the same places.
fn draw_bar_signatures(
    canvas: &mut Canvas<'_>,
    layout: &TrackLayout,
    signatures: &BarSignatures,
    bar_left: f32,
    draw_key: bool,
) -> Result<(), RenderError> {
    let space: f32 = layout.space;
    let after_barline: f32 = if signatures.after_repeat_sign {
        REPEAT_OPENING_SPACES
    } else {
        0.4
    };
    let key_x: f32 = bar_left + after_barline * space;
    let time_x: f32 = key_x + signatures.key.map_or(0.0, key_signature_room_spaces) * space;
    for staff in &layout.staves {
        if let Some(key) = signatures.key.filter(|_| draw_key) {
            draw_key_signature(canvas, *staff, key, key_x)?;
        }
        if let Some(shown) = &signatures.meter {
            draw_time_signatures(canvas, *staff, shown, time_x)?;
        }
    }
    Ok(())
}

/// A meter's time signature, or a pattern's side by side, from `x`.
fn draw_time_signatures(
    canvas: &mut Canvas<'_>,
    staff: Staff,
    shown: &MeterShown,
    x: f32,
) -> Result<(), RenderError> {
    let mut meter_x: f32 = x;
    for meter in &shown.meters {
        draw_time_signature(canvas, staff, *meter, shown.sign, meter_x)?;
        meter_x += (time_signature_width_spaces(canvas, *meter, shown.sign, staff.space)
            + TIME_SIGNATURE_GAP_SPACES)
            * staff.space;
    }
    Ok(())
}

/// A time signature's width, in staff spaces: the wider of its two
/// numbers, or the C or ¢ sign.
fn time_signature_width_spaces(
    canvas: &Canvas<'_>,
    meter: TimeSignature,
    sign: MeterSign,
    space: f32,
) -> f32 {
    let em: f32 = TIME_SIGNATURE_EM_SPACES * space;
    let width_pixels: f32 = match sign {
        MeterSign::Common => canvas.music_advance(TIME_SIGNATURE_COMMON, em),
        MeterSign::Cut => canvas.music_advance(TIME_SIGNATURE_CUT, em),
        MeterSign::Numbers => [meter.pulses_per_bar(), meter.pulses_per_whole_note()]
            .iter()
            .map(|number| {
                number
                    .to_string()
                    .chars()
                    .filter_map(|digit: char| digit.to_digit(10))
                    .filter_map(|value: u32| char::from_u32(TIME_SIGNATURE_DIGIT_ZERO + value))
                    .map(|glyph: char| canvas.music_advance(glyph, em))
                    .sum::<f32>()
            })
            .fold(0.0, f32::max),
    };
    width_pixels / space
}

/// The meter's two numbers, centred on the second and fourth lines; or,
/// where the song writes `meter C` or `meter CC`, the sign C or ¢ on the
/// middle line.
fn draw_time_signature(
    canvas: &mut Canvas<'_>,
    staff: Staff,
    meter: TimeSignature,
    sign: MeterSign,
    x: f32,
) -> Result<(), RenderError> {
    let em: f32 = TIME_SIGNATURE_EM_SPACES * staff.space;
    let sign_glyph: Option<char> = match sign {
        MeterSign::Numbers => None,
        MeterSign::Common => Some(TIME_SIGNATURE_COMMON),
        MeterSign::Cut => Some(TIME_SIGNATURE_CUT),
    };
    if let Some(glyph) = sign_glyph {
        return canvas.music(glyph, x, staff.step_y(MIDDLE_LINE_STEP), em, colors::note());
    }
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

/// The note a metronome mark shows for the beat of `meter`, and whether it
/// is dotted: the lower figure's note in simple time (a quarter in 4/4, a
/// half in 2/2), three of them as a dotted note in compound time (a dotted
/// quarter in 6/8). `None` for a beat no metronome note names.
fn metronome_note(meter: TimeSignature) -> Option<(char, bool)> {
    let beat_ticks: u64 = meter.beat_length().ticks();
    let dotted: bool = meter.is_compound();
    // A dotted note is half again its plain note: ticks × 2 ÷ 3.
    let plain_ticks: u64 = if dotted {
        beat_ticks * 2 / 3
    } else {
        beat_ticks
    };
    let glyph: char = match plain_ticks {
        ticks if ticks == 4 * TICKS_PER_QUARTER_NOTE => METRONOME_WHOLE,
        ticks if ticks == 2 * TICKS_PER_QUARTER_NOTE => METRONOME_HALF,
        ticks if ticks == TICKS_PER_QUARTER_NOTE => METRONOME_QUARTER,
        ticks if ticks == TICKS_PER_QUARTER_NOTE / 2 => METRONOME_EIGHTH,
        ticks if ticks == TICKS_PER_QUARTER_NOTE / 4 => METRONOME_SIXTEENTH,
        _ => return None,
    };
    Some((glyph, dotted))
}

/// Where a tempo mark is drawn, and what it needs to know about its bar.
#[derive(Debug, Clone, Copy)]
struct TempoMarkPlace {
    /// Where the mark starts, across.
    x: f32,
    /// The text row's baseline.
    baseline_y: f32,
    unit: f32,
    /// The bar's meter, whose beat the metronome note shows.
    meter: TimeSignature,
    /// For a ramp: where its dashed line ends.
    ramp_end_x: Option<f32>,
    /// For a ramp: where the tempo it reaches is drawn, if it is in view.
    arrival: RampArrival,
}

/// Where a ramp's end is, seen from the bar it starts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RampArrival {
    /// At the start of a bar in view: the mark of the tempo it reaches
    /// stands over that bar, after `ramp_end_x`.
    AtBarStart,
    /// At the section's final barline, in view: the mark ends at
    /// `ramp_end_x`, over the end of the last bar, since the next bar is
    /// another section's.
    AtSectionEnd,
    /// Past the bars in view: the line runs to the edge, with no mark.
    OutOfView,
}

/// A tempo mark above a bar (Song Notation, section 5): the metronome mark,
/// the beat's note = the tempo; for a ramp, then `accel.` or `rit.` and a
/// dashed line to the bar where it arrives, with the tempo it reaches.
fn draw_tempo_mark(
    canvas: &mut Canvas<'_>,
    place: TempoMarkPlace,
    mark: TempoMarkView,
) -> Result<(), RenderError> {
    let unit: f32 = place.unit;
    let mut x: f32 =
        draw_metronome_mark(canvas, &place, place.x, mark.milli_beats_per_minute)? + 0.6 * unit;
    let (Some(ramp), Some(end_x)) = (mark.ramp, place.ramp_end_x) else {
        return Ok(());
    };
    let word: &str = if ramp.end_milli_beats_per_minute >= mark.milli_beats_per_minute {
        "accel."
    } else {
        "rit."
    };
    canvas.text(
        word,
        x,
        place.baseline_y,
        1.0 * unit,
        Align::Left,
        colors::text_soft(),
    )?;
    x += canvas.text_width(word, 1.0 * unit) + 0.4 * unit;
    // At the section's end the mark of the tempo reached stands before the
    // final barline, and the dashes stop short of it.
    let end_mark_x: Option<f32> = match place.arrival {
        RampArrival::AtBarStart => Some(end_x + 0.3 * unit),
        RampArrival::AtSectionEnd => Some(
            end_x
                - 0.3 * unit
                - metronome_mark_width(canvas, &place, ramp.end_milli_beats_per_minute),
        ),
        RampArrival::OutOfView => None,
    };
    let dashes_end_x: f32 = match (place.arrival, end_mark_x) {
        (RampArrival::AtSectionEnd, Some(mark_x)) => mark_x - 0.4 * unit,
        _ => end_x - 0.4 * unit,
    };
    // The dashed line runs at about the middle of the text's height.
    let line_y: f32 = place.baseline_y - 0.35 * unit;
    while x < dashes_end_x {
        let dash_end_x: f32 = (x + 0.5 * unit).min(dashes_end_x);
        canvas.line((x, line_y), (dash_end_x, line_y), 1.0, colors::text_soft());
        x += 0.9 * unit;
    }
    if let Some(mark_x) = end_mark_x {
        draw_metronome_mark(canvas, &place, mark_x, ramp.end_milli_beats_per_minute)?;
    }
    Ok(())
}

/// How wide `draw_metronome_mark` draws the beat's note = the tempo.
fn metronome_mark_width(
    canvas: &Canvas<'_>,
    place: &TempoMarkPlace,
    milli_beats_per_minute: u64,
) -> f32 {
    let unit: f32 = place.unit;
    let note_em: f32 = METRONOME_NOTE_EMS * unit;
    let note_width: f32 = match metronome_note(place.meter) {
        Some((note, true)) => {
            canvas.music_advance(note, note_em)
                + 0.1 * unit
                + canvas.music_advance(METRONOME_DOT, note_em)
        }
        Some((note, false)) => canvas.music_advance(note, note_em),
        None => 0.0,
    };
    let tempo: String = format!(" = {}", beats_per_minute_text(milli_beats_per_minute));
    note_width + canvas.text_width(&tempo, 1.0 * unit)
}

/// The beat's note = the tempo, from `x`. Returns where it ends, across.
fn draw_metronome_mark(
    canvas: &mut Canvas<'_>,
    place: &TempoMarkPlace,
    x: f32,
    milli_beats_per_minute: u64,
) -> Result<f32, RenderError> {
    let unit: f32 = place.unit;
    let note_em: f32 = METRONOME_NOTE_EMS * unit;
    // In the soft colour, as `accel.` and `rit.` are: the marks stay quiet
    // beside the chord symbols.
    let mut x: f32 = x;
    if let Some((note, dotted)) = metronome_note(place.meter) {
        canvas.music(note, x, place.baseline_y, note_em, colors::text_soft())?;
        x += canvas.music_advance(note, note_em);
        if dotted {
            x += 0.1 * unit;
            canvas.music(
                METRONOME_DOT,
                x,
                place.baseline_y,
                note_em,
                colors::text_soft(),
            )?;
            x += canvas.music_advance(METRONOME_DOT, note_em);
        }
    }
    let tempo: String = format!(" = {}", beats_per_minute_text(milli_beats_per_minute));
    canvas.text(
        &tempo,
        x,
        place.baseline_y,
        1.0 * unit,
        Align::Left,
        colors::text_soft(),
    )?;
    Ok(x + canvas.text_width(&tempo, 1.0 * unit))
}

/// Treble-clef places of each sharp and flat in signature order, in steps
/// from the bottom line (F♯ on the top line, B♭ on the middle line).
const SHARP_STEPS: [i32; 7] = [8, 5, 9, 6, 3, 7, 4];
const FLAT_STEPS: [i32; 7] = [4, 7, 3, 6, 2, 5, 1];
/// The tenor clef's sharps, which rise instead of zig-zagging so that none
/// stands above the staff: F♯ on the second line, then C♯ G♯ D♯ A♯ E♯ B♯.
const TENOR_SHARP_STEPS: [i32; 7] = [2, 6, 3, 7, 4, 8, 5];

/// The places of a key signature's sharps or flats on a staff of `clef`,
/// in signature order, in steps from the bottom line. The bass clef's are
/// the treble's two steps lower and the alto's one step lower; the tenor's
/// flats are one step higher, and its sharps take their own rising order.
fn key_signature_steps(clef: Clef, accidental: Accidental) -> [i32; 7] {
    let flats: bool = accidental == Accidental::Flat;
    if clef == Clef::Tenor && !flats {
        return TENOR_SHARP_STEPS;
    }
    let treble: [i32; 7] = if flats { FLAT_STEPS } else { SHARP_STEPS };
    let shift_steps: i32 = match clef {
        Clef::Treble | Clef::Grand | Clef::Percussion => 0,
        Clef::Bass => -2,
        Clef::Alto => -1,
        Clef::Tenor => 1,
    };
    treble.map(|step: i32| step + shift_steps)
}

/// The sharps or flats of a key, in their standard places on the staff.
fn draw_key_signature(
    canvas: &mut Canvas<'_>,
    staff: Staff,
    key: Key,
    x: f32,
) -> Result<(), RenderError> {
    let (accidental, letters) = KeySignature::of(key).drawn_accidentals();
    let glyph: char = match accidental {
        Accidental::Flat => FLAT,
        Accidental::Sharp | Accidental::Natural => SHARP,
    };
    let steps: [i32; 7] = key_signature_steps(staff.clef, accidental);
    for (index, _) in letters.iter().enumerate() {
        let step: i32 = steps[index];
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
    if track_bar.bar_again {
        draw_bar_again(
            canvas,
            layout,
            track_bar,
            bar_left,
            strip_bar,
            track_index,
            session,
            selected_bar,
        )?;
        return Ok(Vec::new());
    }
    let mut placed: Vec<PlacedElement> = Vec::new();
    // A MIDI note track has no key signature: every accidental is written
    // on its note.
    let midi_notes: bool = session
        .timeline()
        .tracks
        .get(track_index)
        .is_some_and(|track| track.midi_notes);
    let signature: Option<KeySignature> = entry.key.filter(|_| !midi_notes).map(KeySignature::of);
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
    // The notes of the triplet being drawn, for its curve and 3.
    let mut triplet: Vec<TripletNote> = Vec::new();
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
        // Where a triplet's curve over this element must stand clear of.
        let mut triplet_clear_y: Option<f32> = None;
        if let Some((_, rhythm_y)) = sampled_rows {
            triplet_clear_y = Some(draw_slash(canvas, element, x, rhythm_y, space)?);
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
        // Coupled: a triplet's curve stands above the staff, clear of the
        // marks; over a rest, which has no marks, just above the staff.
        let above_staff_y: Option<f32> = layout
            .staves
            .first()
            .filter(|_| sampled_rows.is_none())
            .map(|staff| staff.step_y(15));
        if triplet_clear_y.is_none() {
            triplet_clear_y = above_staff_y;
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
            if let Some(above_staff_y) = above_staff_y {
                triplet_clear_y = Some(above_staff_y.min(marks_top_y - 0.5 * space));
            }
        }
        add_to_triplet(canvas, &mut triplet, element, x, triplet_clear_y, space)?;
        placed.push(PlacedElement {
            staves: staves_holding,
            rest: element.rest,
            tied_to_next: element.tied_to_next,
            legato: element.marks.legato(),
        });
    }
    // A triplet left open at the bar's end is drawn over the notes it has.
    draw_triplet(canvas, &triplet, space)?;
    Ok(placed)
}

/// A note of a triplet as drawn: where its notehead starts, the height its
/// triplet's curve must stand clear of, and how long it plays.
struct TripletNote {
    x: f32,
    clear_y: f32,
    length_ticks: u64,
}

/// Adds `element` to the triplet being drawn, and draws the triplet when
/// the element closes it: a triplet closes as soon as its notes together
/// play a plain or dotted value (three triplet quarters play a half note),
/// as the song file groups them. An element outside any triplet first
/// draws the triplet before it.
fn add_to_triplet(
    canvas: &mut Canvas<'_>,
    triplet: &mut Vec<TripletNote>,
    element: &ElementView,
    x: f32,
    clear_y: Option<f32>,
    space: f32,
) -> Result<(), RenderError> {
    let Some(clear_y) = clear_y.filter(|_| element.triplet) else {
        draw_triplet(canvas, triplet, space)?;
        triplet.clear();
        return Ok(());
    };
    triplet.push(TripletNote {
        x,
        clear_y,
        length_ticks: element.length_ticks,
    });
    let played_ticks: u64 = triplet.iter().map(|note| note.length_ticks).sum();
    if NoteValue::from_ticks(played_ticks).is_some() {
        draw_triplet(canvas, triplet, space)?;
        triplet.clear();
    }
    Ok(())
}

/// A triplet as standard notation marks it: one curve over its notes with
/// the 3 at its middle, above the highest of them.
fn draw_triplet(
    canvas: &mut Canvas<'_>,
    triplet: &[TripletNote],
    space: f32,
) -> Result<(), RenderError> {
    let (Some(first), Some(last)) = (triplet.first(), triplet.last()) else {
        return Ok(());
    };
    // Screen y grows downward: the highest point is the least y.
    let ends_y: f32 = triplet
        .iter()
        .map(|note| note.clear_y)
        .fold(f32::INFINITY, f32::min);
    draw_tuplet(
        canvas,
        (first.x, last.x),
        ends_y,
        "3",
        space,
        colors::text_soft(),
    )
}

/// A bar written `%`: the one-bar repeat sign centred in the bar on each
/// staff's middle line, in place of its notes. It is one place to select,
/// its first element.
// Each argument is a separate, named quantity of the layout.
#[allow(clippy::too_many_arguments)]
fn draw_bar_again(
    canvas: &mut Canvas<'_>,
    layout: &TrackLayout,
    track_bar: &TrackBarView,
    bar_left: f32,
    strip_bar: &StripBar,
    track_index: usize,
    session: &Session,
    selected_bar: bool,
) -> Result<(), RenderError> {
    let space: f32 = layout.space;
    // Bravura's repeat1Bar spans 0 to 2.128 spaces from its origin, and
    // -1.0 to 1.116 spaces about its baseline, so its origin on the middle
    // line centres it there.
    let x: f32 = bar_left + 0.5 * (layout.bar_width - BAR_AGAIN_WIDTH_SPACES * space);
    if let Some(first) = track_bar.elements.first() {
        let top: f32 = layout.top_y;
        let bottom: f32 = layout
            .staves
            .last()
            .map_or(layout.top_y, |staff| staff.step_y(-5));
        let column: ScreenRect = rect(
            x - 0.4 * space,
            top,
            (BAR_AGAIN_WIDTH_SPACES + 0.8) * space,
            bottom - top,
        );
        if element_selected(session, strip_bar, track_index, first, selected_bar) {
            canvas.fill(column, colors::selection_fill());
            canvas.frame(column, 1.0, colors::selection_edge());
        }
        canvas.hit(
            column,
            HitTarget::Element {
                entry: strip_bar.entry,
                bar: strip_bar.bar,
                track: track_index,
                element: first.line_element_index,
                pass_number: strip_bar.pass_number,
            },
        );
    }
    for staff in &layout.staves {
        canvas.music(
            BAR_AGAIN,
            x,
            staff.step_y(MIDDLE_LINE_STEP),
            4.0 * space,
            colors::note(),
        )?;
    }
    Ok(())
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
    // While a cue line, or the line itself, is selected the selection is on
    // it, not on the notes.
    session.mode == Mode::SectionEditor
        && session.selection.line == SelectedLine::Notes
        && !session.selection.line_itself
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
/// flag, or a rest. Returns the top of its marks, which a triplet's curve
/// stands clear of.
fn draw_slash(
    canvas: &mut Canvas<'_>,
    element: &ElementView,
    x: f32,
    line_y: f32,
    space: f32,
) -> Result<f32, RenderError> {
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
        // top the triplet's curve clears.
        let centre_x: f32 = x + canvas.music_advance(REST_QUARTER, em) / 2.0;
        return draw_rhythm_marks(
            canvas,
            element.marks,
            centre_x,
            marks_clear_y,
            rhythm_space,
            color,
        );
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
        // The rhythm line's stems are half a space shorter than a staff's.
        let stem_top: f32 = line_y - (stem_length_spaces(base) - 0.5) * rhythm_space;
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
    draw_rhythm_marks(
        canvas,
        element.marks,
        centre_x,
        marks_clear_y,
        rhythm_space,
        color,
    )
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
        Some(BaseValue::Sixteenth) => REST_SIXTEENTH,
        Some(BaseValue::ThirtySecond) => REST_THIRTY_SECOND,
        Some(BaseValue::Quarter) | None => REST_QUARTER,
    };
    canvas.music(glyph, x, y, em, color)
}

/// A stem's length in staff spaces, from the notehead's middle: a space
/// longer for a thirty-second note, whose three flags need the room.
fn stem_length_spaces(base: Option<BaseValue>) -> f32 {
    if base == Some(BaseValue::ThirtySecond) {
        STEM_SPACES + THIRTY_SECOND_EXTRA_STEM_SPACES
    } else {
        STEM_SPACES
    }
}

/// The element's pitches as engraved: under an 8va or 8vb line a note is
/// engraved where it is written, an octave nearer the staff than it sounds.
fn written_pitches(element: &ElementView) -> Vec<Pitch> {
    element
        .pitches
        .iter()
        .map(|pitch: &Pitch| {
            Pitch::new(
                pitch.name(),
                pitch.octave().saturating_sub(element.octave_shift_octaves),
            )
        })
        .collect()
}

/// Stems go up from notes below the middle line, down from those above. A
/// whole note has no stem, but its marks take the side one would leave.
fn stem_goes_up(lowest_step: i32, highest_step: i32) -> bool {
    lowest_step + highest_step < 2 * MIDDLE_LINE_STEP
}

/// Whether `staff` holds `pitch`: every pitch on a single staff; on a grand
/// staff, middle C and up on the treble staff, the rest on the bass staff.
fn staff_holds(staff: Staff, pitch: Pitch, grand: bool) -> bool {
    if !grand {
        return true;
    }
    let treble: Staff = Staff {
        clef: Clef::Treble,
        bottom_y: 0.0,
        space: staff.space,
    };
    let middle_c: Pitch = Pitch::new(
        vocabulary::pitch::NoteName::new(NoteLetter::C, Accidental::Natural),
        4,
    );
    let at_or_above_middle_c: bool = treble.step_of(pitch) >= treble.step_of(middle_c);
    (staff.clef == Clef::Treble) == at_or_above_middle_c
}

/// The highest point of a note or chord as drawn: the top notehead's upper
/// edge, half a space above its middle, or the end of a stem drawn up from
/// it, whichever is higher.
fn notes_top_y(staff: Staff, highest_step: i32, up: bool, base: Option<BaseValue>) -> f32 {
    let head_top_y: f32 = staff.step_y(highest_step) - 0.5 * staff.space;
    if !up || base == Some(BaseValue::Whole) {
        head_top_y
    } else {
        head_top_y.min(staff.step_y(highest_step) - stem_length_spaces(base) * staff.space)
    }
}

/// The lowest point of a note or chord as drawn: the bottom notehead's lower
/// edge, half a space below its middle, or the end of a stem drawn down
/// from it, whichever is lower.
fn notes_low_y(staff: Staff, lowest_step: i32, up: bool, base: Option<BaseValue>) -> f32 {
    let head_low_y: f32 = staff.step_y(lowest_step) + 0.5 * staff.space;
    if up || base == Some(BaseValue::Whole) {
        head_low_y
    } else {
        head_low_y.max(staff.step_y(lowest_step) + stem_length_spaces(base) * staff.space)
    }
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
        (Some(BaseValue::Sixteenth), true) => Some(FLAG_SIXTEENTH_UP),
        (Some(BaseValue::Sixteenth), false) => Some(FLAG_SIXTEENTH_DOWN),
        (Some(BaseValue::ThirtySecond), true) => Some(FLAG_THIRTY_SECOND_UP),
        (Some(BaseValue::ThirtySecond), false) => Some(FLAG_THIRTY_SECOND_DOWN),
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
    let on_this_staff = |pitch: &&Pitch| -> bool { staff_holds(staff, **pitch, grand) };
    let written: Vec<Pitch> = written_pitches(element);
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
    let up: bool = stem_goes_up(lowest, highest);
    let top_y: f32 = notes_top_y(staff, highest, up, base);
    let low_y: f32 = notes_low_y(staff, lowest, up, base);
    let mut stem_up: Option<bool> = None;
    if base != Some(BaseValue::Whole) {
        let stem_spaces: f32 = stem_length_spaces(base);
        let (stem_x, from_y, to_y): (f32, f32, f32) = if up {
            let x_right: f32 = x + NOTEHEAD_SPACES * space - 0.6;
            (
                x_right,
                staff.step_y(lowest),
                staff.step_y(highest) - stem_spaces * space,
            )
        } else {
            (
                x + 0.6,
                staff.step_y(highest),
                staff.step_y(lowest) + stem_spaces * space,
            )
        };
        canvas.line((stem_x, from_y), (stem_x, to_y), 1.5, color);
        draw_flag(canvas, base, stem_x, to_y, em, up, color)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Six tracks, 10 pixels each (the first the lead); room for four.
    fn in_view(selected_track: usize, first_scrolled_track: usize) -> TracksInView {
        tracks_in_view(&[10.0; 6], selected_track, first_scrolled_track, 40.0)
    }

    #[test]
    fn tracks_scroll_one_at_a_time_the_lead_with_them() {
        // At the top: tracks 0 to 3.
        let top: TracksInView = in_view(3, 0);
        assert_eq!(top.shown, vec![0, 1, 2, 3]);
        assert!(top.some_hidden);
        // Down from track 3, the last in view: track 4 comes in, the lead
        // (track 0) goes.
        let down: TracksInView = in_view(4, top.first_scrolled_track);
        assert_eq!(down.shown, vec![1, 2, 3, 4]);
        // Up to track 2 changes nothing; up to track 0 brings it back.
        assert_eq!(
            in_view(2, down.first_scrolled_track).shown,
            vec![1, 2, 3, 4]
        );
        let up: TracksInView = in_view(0, down.first_scrolled_track);
        assert_eq!(up.shown, vec![0, 1, 2, 3]);
    }

    #[test]
    fn the_last_track_selected_is_the_lowest_in_view() {
        let end: TracksInView = in_view(5, 0);
        assert_eq!(end.shown, vec![2, 3, 4, 5]);
        assert_eq!(end.first_scrolled_track, 2);
        // Scrolled past the end, the room is filled from above.
        assert_eq!(in_view(5, 5).shown, vec![2, 3, 4, 5]);
    }

    #[test]
    fn room_left_after_a_line_is_shown_again_goes_to_the_track_above() {
        // Bass (track 1) at the top of the run, then hidden: the tall track
        // under it fits too.
        let hidden: TracksInView = tracks_in_view(&[30.0, 5.0, 60.0], 1, 1, 65.0);
        assert_eq!(hidden.shown, vec![1, 2]);
        // Bass shown again: the tall track no longer fits under it, and the
        // room left takes Keys above it.
        let shown: TracksInView =
            tracks_in_view(&[30.0, 30.0, 60.0], 1, hidden.first_scrolled_track, 65.0);
        assert_eq!(shown.shown, vec![0, 1]);
    }

    #[test]
    fn every_track_fitting_is_not_hidden() {
        let all: TracksInView = tracks_in_view(&[10.0; 3], 2, 1, 40.0);
        assert_eq!(all.shown, vec![0, 1, 2]);
        assert!(!all.some_hidden);
    }

    /// The letter (0 C … 6 B) on `step` of a staff whose bottom line is
    /// letter `bottom_letter`.
    fn letter_on(bottom_letter: i32, step: i32) -> i32 {
        (bottom_letter + step).rem_euclid(7)
    }

    /// Bottom lines: treble E, bass G, alto F, tenor D.
    const CLEFS: [(Clef, i32); 4] = [
        (Clef::Treble, 2),
        (Clef::Bass, 4),
        (Clef::Alto, 3),
        (Clef::Tenor, 1),
    ];
    /// F C G D A E B, and B E A D G C F.
    const SHARP_LETTERS: [i32; 7] = [3, 0, 4, 1, 5, 2, 6];
    const FLAT_LETTERS: [i32; 7] = [6, 2, 5, 1, 4, 0, 3];

    #[test]
    fn each_sharp_and_flat_stands_on_its_own_letter_in_every_clef() {
        for (clef, bottom_letter) in CLEFS {
            for (accidental, letters) in [
                (Accidental::Sharp, SHARP_LETTERS),
                (Accidental::Flat, FLAT_LETTERS),
            ] {
                let steps: [i32; 7] = key_signature_steps(clef, accidental);
                for (step, letter) in steps.iter().zip(letters) {
                    assert_eq!(
                        letter_on(bottom_letter, *step),
                        letter,
                        "{clef:?} {accidental:?} at step {step}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_plain_repeat_bracket_has_no_number() {
        assert_eq!(repeat_bracket_label(2), None);
        assert_eq!(repeat_bracket_label(3).as_deref(), Some("×3"));
        assert_eq!(repeat_bracket_label(12).as_deref(), Some("×12"));
    }

    #[test]
    fn the_metronome_note_is_the_beat_dotted_in_compound_time() {
        let meter = |upper: u8, lower: u8| TimeSignature::new(upper, lower).unwrap();
        assert_eq!(
            metronome_note(meter(4, 4)),
            Some((METRONOME_QUARTER, false))
        );
        assert_eq!(metronome_note(meter(2, 2)), Some((METRONOME_HALF, false)));
        assert_eq!(metronome_note(meter(3, 8)), Some((METRONOME_EIGHTH, false)));
        assert_eq!(metronome_note(meter(6, 8)), Some((METRONOME_QUARTER, true)));
        assert_eq!(
            metronome_note(meter(12, 8)),
            Some((METRONOME_QUARTER, true))
        );
        assert_eq!(metronome_note(meter(9, 4)), Some((METRONOME_HALF, true)));
        assert_eq!(
            metronome_note(meter(12, 16)),
            Some((METRONOME_EIGHTH, true))
        );
    }

    #[test]
    fn a_thirty_second_notes_stem_is_a_space_longer() {
        assert!((stem_length_spaces(Some(BaseValue::Sixteenth)) - 3.5).abs() < 1e-6);
        assert!((stem_length_spaces(Some(BaseValue::ThirtySecond)) - 4.5).abs() < 1e-6);
    }

    #[test]
    fn alto_and_tenor_signatures_stay_on_the_staff() {
        // Steps 0 (bottom line) to 8 (top line).
        for clef in [Clef::Alto, Clef::Tenor] {
            for accidental in [Accidental::Sharp, Accidental::Flat] {
                let steps: [i32; 7] = key_signature_steps(clef, accidental);
                assert!(
                    steps.iter().all(|step: &i32| (0..=8).contains(step)),
                    "{clef:?} {accidental:?}: {steps:?}"
                );
            }
        }
        // Alto: F♯ in the top space, B♭ in the second space.
        assert_eq!(key_signature_steps(Clef::Alto, Accidental::Sharp)[0], 7);
        assert_eq!(key_signature_steps(Clef::Alto, Accidental::Flat)[0], 3);
        // Tenor: F♯ on the second line, rising; B♭ in the third space.
        assert_eq!(
            key_signature_steps(Clef::Tenor, Accidental::Sharp),
            [2, 6, 3, 7, 4, 8, 5]
        );
        assert_eq!(key_signature_steps(Clef::Tenor, Accidental::Flat)[0], 5);
    }

    #[test]
    fn a_stem_drawn_down_is_the_lowest_point_when_it_reaches_below_the_head() {
        // A staff measured in staff spaces, downward from its bottom line.
        let staff: Staff = Staff {
            clef: Clef::Treble,
            bottom_y: 0.0,
            space: 1.0,
        };
        // A half note on the fourth line (step 6), stem down: the stem ends
        // 3.5 spaces below the head's middle, 0.5 spaces below the staff.
        let half: Option<BaseValue> = Some(BaseValue::Half);
        assert!(!stem_goes_up(6, 6));
        assert!((notes_low_y(staff, 6, false, half) - 0.5).abs() < 1e-6);
        // A half note two ledger lines below (step -4), stem up: the head's
        // lower edge, 2.5 spaces below the staff.
        assert!(stem_goes_up(-4, -4));
        assert!((notes_low_y(staff, -4, true, half) - 2.5).abs() < 1e-6);
        // No note in view: the row stays at its usual depth.
        assert!(
            (dynamics_baseline_below_staff_spaces(None) - DYNAMICS_BASELINE_BELOW_STAFF_SPACES)
                .abs()
                < 1e-6
        );
    }

    /// The session of a canonical song; the tests use no library.
    fn session_of(name: &str, song: &str) -> composer::session::Session {
        let document: composer::song_document::SongDocument =
            composer::song_document::SongDocument::new(name, song.to_string()).unwrap();
        let libraries: composer::library::Libraries =
            composer::library::Libraries::read("p.library", "", "r.library", "").unwrap();
        composer::session::Session::new(document, libraries)
    }

    /// The first `count` bars of `entry`, as the strip shows them.
    fn first_bars(entry: usize, count: usize) -> Vec<StripBar> {
        (0..count)
            .map(|bar: usize| StripBar {
                entry,
                pass_number: 1,
                bar,
            })
            .collect()
    }

    const OCTAVE_SIGNS_SONG: &str =
        include_str!("../../../songs_canonical/octave_signs/octave_signs.song");
    const MELODY: usize = 0;
    const PIANO: usize = 1;

    /// The octave signs of `track` in the first `count` bars of `entry`,
    /// placed at 100 units per bar plus 1 unit per 1000 ticks, with a staff
    /// space of 1 unit.
    fn signs_of(timeline: &Timeline, entry: usize, count: usize, track: usize) -> Vec<OctaveSign> {
        // Small whole numbers, exact in f32.
        #[allow(clippy::cast_precision_loss)]
        let x_of = |column: usize, offset_ticks: u64| -> f32 {
            column as f32 * 100.0 + offset_ticks as f32 / 1000.0
        };
        octave_signs(
            timeline,
            &first_bars(entry, count),
            track,
            timeline.tracks[track].clef,
            (x_of, 1.0),
        )
    }

    #[test]
    fn octave_signs_stand_where_composed_clear_of_the_notes() {
        let session = session_of("octave_signs.song", OCTAVE_SIGNS_SONG);
        let timeline: &Timeline = session.timeline();
        assert_eq!(timeline.tracks[MELODY].name, "Melody");
        assert_eq!(timeline.tracks[PIANO].name, "Piano");

        // "Above": an 8va over C6, D6 and E6, its line running to the end of
        // the half note on beat 3 (20160 ticks, less the gap before the next
        // bar), clear above E6's head (7.5 spaces over the bottom line);
        // then loco at the next bar, beside the line.
        let above: Vec<OctaveSign> = signs_of(timeline, 0, 2, MELODY);
        assert_eq!(above.len(), 2, "{above:?}");
        assert_eq!(above[0].shift_octaves, 1);
        assert!(above[0].above);
        assert_eq!(above[0].staff_index, 0);
        assert!(above[0].start_x.abs() < 1e-6);
        assert!(
            (above[0].end_x - (20.16 - OCTAVE_LINE_END_GAP_SPACES)).abs() < 1e-4,
            "{}",
            above[0].end_x
        );
        assert!((above[0].baseline_spaces - (-7.5 - OCTAVE_CLEARANCE_SPACES)).abs() < 1e-6);
        assert_eq!(above[1].shift_octaves, 0);
        assert!((above[1].start_x - 100.0).abs() < 1e-6);
        assert!(above[1].above);

        // "Again": +8va composed twice is two signs, each with its label.
        let again: Vec<OctaveSign> = signs_of(timeline, 1, 1, MELODY);
        assert_eq!(again.len(), 2, "{again:?}");
        assert!(
            again
                .iter()
                .all(|sign: &OctaveSign| sign.shift_octaves == 1)
        );
        assert!((again[1].start_x - 10.08).abs() < 1e-4);

        // "Loco": loco where no sign is in force is still drawn, above the
        // staff.
        let loco: Vec<OctaveSign> = signs_of(timeline, 2, 1, MELODY);
        assert_eq!(loco.len(), 1, "{loco:?}");
        assert_eq!(loco[0].shift_octaves, 0);
        assert!(loco[0].above);
        assert!((loco[0].baseline_spaces - OCTAVE_ABOVE_BASELINE_SPACES).abs() < 1e-6);

        // "Below": an 8vb under A3 and G3. G3's head reaches 3 spaces below
        // the bottom line; the label's top stays a clearance below it.
        let below: Vec<OctaveSign> = signs_of(timeline, 3, 1, MELODY);
        assert_eq!(below.len(), 1, "{below:?}");
        assert_eq!(below[0].shift_octaves, -1);
        assert!(!below[0].above);
        let label_top_spaces: f32 = below[0].baseline_spaces - OCTAVE_LABEL_TOP_SPACES;
        assert!(
            label_top_spaces >= 3.0 + OCTAVE_CLEARANCE_SPACES - 1e-6,
            "{label_top_spaces}"
        );

        // "Grand": C5 is on the treble staff, so its 8vb is under that
        // staff, not under the bass staff.
        let grand: Vec<OctaveSign> = signs_of(timeline, 4, 1, PIANO);
        assert_eq!(grand.len(), 1, "{grand:?}");
        assert_eq!(grand[0].shift_octaves, -1);
        assert_eq!(grand[0].staff_index, 0);
    }

    #[test]
    fn the_dynamics_row_stands_below_an_8vb_sign() {
        // "Below": the f stands under the 8vb's label, a clearance below it.
        let session = session_of("octave_signs.song", OCTAVE_SIGNS_SONG);
        let timeline: &Timeline = session.timeline();
        let below: Vec<OctaveSign> = signs_of(timeline, 3, 1, MELODY);
        let sign_spaces: f32 = octave_signs_below_spaces(&below, 0).unwrap();
        let notes_spaces: f32 =
            lowest_below_staff_spaces(timeline, &first_bars(3, 1), MELODY, Clef::Treble).unwrap();
        assert!(sign_spaces > notes_spaces);
        let baseline_spaces: f32 = dynamics_baseline_below_staff_spaces(Some(sign_spaces));
        assert!(
            baseline_spaces - DYNAMICS_LETTER_TOP_SPACES
                >= sign_spaces + DYNAMICS_CLEARANCE_SPACES - 1e-6
        );
    }

    #[test]
    fn a_time_signature_stands_where_the_meter_changes() {
        const SONG: &str =
            include_str!("../../../songs_canonical/time_signatures/time_signatures.song");
        let session = session_of("time_signatures.song", SONG);
        let timeline: &Timeline = session.timeline();
        // Every bar of the four sections, in order.
        let shown: Vec<StripBar> = [(0, 2), (1, 2), (2, 2), (3, 1)]
            .iter()
            .flat_map(|(entry, count): &(usize, usize)| first_bars(*entry, *count))
            .collect();
        let no_repeats: Vec<BarRepeats> = vec![BarRepeats::default(); shown.len()];
        let signatures: Vec<BarSignatures> = bar_signatures(timeline, &shown, &no_repeats);
        let meter = |upper: u8, lower: u8| TimeSignature::new(upper, lower).unwrap();
        let numbers = |meters: Vec<TimeSignature>| -> Option<MeterShown> {
            Some(MeterShown {
                meters,
                sign: MeterSign::Numbers,
            })
        };
        let none: BarSignatures = BarSignatures::default();
        // The first bar's signatures are in the header; C to 4/4 is no
        // change of meter.
        assert_eq!(signatures[0], none);
        assert_eq!(signatures[1], none);
        assert_eq!(signatures[2], none);
        // The 5/4 bar, in numbers.
        assert_eq!(
            signatures[3],
            BarSignatures {
                key: None,
                meter: numbers(vec![meter(5, 4)]),
                after_repeat_sign: false,
            }
        );
        // "Waltz": G major and 3/4, key first.
        assert_eq!(signatures[4].meter, numbers(vec![meter(3, 4)]));
        assert_eq!(
            signatures[4].key.map(|key: Key| key.to_string()),
            Some("G major".to_string())
        );
        // Its second bar, and "Waltz again", change nothing.
        assert_eq!(signatures[5], none);
        assert_eq!(signatures[6], none);
        // A key of one sharp takes one accidental's room and the gap.
        let g_major: Key = signatures[4].key.unwrap();
        assert!((key_signature_room_spaces(g_major) - (ACCIDENTAL_STEP_SPACES + 0.6)).abs() < 1e-6);

        // "Alternating": 4/4 then 3/4 from bar 2, drawn once there, side by
        // side; the bars after draw nothing though their meters alternate.
        let alternating: Vec<StripBar> = first_bars(4, 4);
        let no_repeats: Vec<BarRepeats> = vec![BarRepeats::default(); alternating.len()];
        let signatures: Vec<BarSignatures> = bar_signatures(timeline, &alternating, &no_repeats);
        assert_eq!(signatures[1].meter, numbers(vec![meter(4, 4), meter(3, 4)]));
        assert_eq!(signatures[2], none);
        assert_eq!(signatures[3], none);
        assert_eq!(
            timeline.entries[4]
                .bars
                .iter()
                .map(|bar: &BarView| bar.meter.to_string())
                .collect::<Vec<String>>(),
            ["4/4", "4/4", "3/4", "4/4"]
        );
    }

    #[test]
    fn a_time_signature_after_an_opening_repeat_sign_stands_after_its_dots() {
        const SONG: &str =
            include_str!("../../../songs_canonical/time_signatures/time_signatures.song");
        let session = session_of("time_signatures.song", SONG);
        let timeline: &Timeline = session.timeline();
        // "Repeat" bar 2 opens repeat signs and changes to 3/4.
        let shown: Vec<StripBar> = first_bars(5, 2);
        let repeats: Vec<BarRepeats> = shown
            .iter()
            .map(|strip_bar: &StripBar| bar_repeats(timeline, strip_bar))
            .collect();
        let signatures: Vec<BarSignatures> = bar_signatures(timeline, &shown, &repeats);
        assert!(signatures[1].after_repeat_sign);
        assert!(signatures[1].meter.is_some());
    }

    #[test]
    fn the_dynamics_row_stands_below_the_lowest_note_in_view() {
        const SONG: &str =
            include_str!("../../../songs_canonical/dynamics_placement/dynamics_placement.song");
        const LOW: usize = 0;
        const INSIDE: usize = 1;
        const BASS: usize = 1;
        let session = session_of("dynamics_placement.song", SONG);
        let timeline: &Timeline = session.timeline();
        assert_eq!(timeline.tracks[BASS].name, "Bass");
        let bars_of = |entry: usize| -> Vec<StripBar> { first_bars(entry, 2) };

        // "Low": E1, below the bass staff's bottom line (G2) by 9 steps, its
        // fourth ledger line 4 spaces down; the whole note's lower edge is
        // half a space below that line's E1.
        let lowest_spaces: f32 =
            lowest_below_staff_spaces(timeline, &bars_of(LOW), BASS, Clef::Bass).unwrap();
        assert!((lowest_spaces - 5.0).abs() < 1e-6, "{lowest_spaces}");
        let baseline_spaces: f32 = dynamics_baseline_below_staff_spaces(Some(lowest_spaces));
        // The tallest letter (f) and the hairpins' open end stay a clearance
        // below the note.
        let letter_top_spaces: f32 = baseline_spaces - DYNAMICS_LETTER_TOP_SPACES;
        let hairpin_top_spaces: f32 = baseline_spaces - 0.6 - HAIRPIN_OPENING_SPACES / 2.0;
        assert!(
            letter_top_spaces >= lowest_spaces + DYNAMICS_CLEARANCE_SPACES - 1e-6,
            "{letter_top_spaces}"
        );
        assert!(
            hairpin_top_spaces >= lowest_spaces + DYNAMICS_CLEARANCE_SPACES - 1e-6,
            "{hairpin_top_spaces}"
        );

        // "Inside": every note on the staff; the row keeps its usual depth.
        let inside_spaces: f32 =
            lowest_below_staff_spaces(timeline, &bars_of(INSIDE), BASS, Clef::Bass).unwrap();
        assert!((inside_spaces - 0.5).abs() < 1e-6, "{inside_spaces}");
        assert!(
            (dynamics_baseline_below_staff_spaces(Some(inside_spaces))
                - DYNAMICS_BASELINE_BELOW_STAFF_SPACES)
                .abs()
                < 1e-6
        );
    }
}
