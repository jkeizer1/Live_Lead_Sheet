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

use composer::composed_bars::{BarsAsComposed, ComposedRepeat, PLAYS_WITHOUT_NUMBER};
use composer::composition_edits::beats_per_minute_text;
use composer::key_signature::KeySignature;
use composer::session::{Mode, Session};
use composer::timeline::{
    BarView, DynamicView, ElementView, EntryView, TempoMarkView, Timeline, TimelinePlace,
    TrackBarView, TrackView,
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
use crate::staff_curves::{PlacedElement, StaffNotes, draw_ties_and_slurs};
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
/// lines (`BELOW_STAFF_SPACES`), and where its letters stand in it.
const DYNAMICS_ROW_SPACES: f32 = 3.0;
const DYNAMICS_BASELINE_BELOW_STAFF_SPACES: f32 = 5.5;
/// The dynamics letters' size: a SMuFL em is 4 staff spaces, the size the
/// font is drawn at on the staff.
const DYNAMICS_EM_SPACES: f32 = 4.0;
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
    // An even number of bars, so the half shift moves whole bars.
    let bar_least_width: f32 =
        BAR_MIN_UNITS * unit * BAR_WIDTH_STEP_FACTOR.powi(i32::from(session.staff_bar_width_steps));
    let fit: usize = crate::screen::whole_count(music_width / bar_least_width).max(2);
    let bars_across: usize = (fit / 2 * 2).clamp(2, 16);
    let half: usize = bars_across / 2;
    // The Section Editor draws each entry once, as its first pass.
    let selected_pass: u32 = if as_composed {
        1
    } else {
        session.selection.pass_number
    };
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
                    && bar.pass_number == selected_pass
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
    let track_height = |track_index: usize| -> f32 {
        let second: f32 = if timeline.tracks[track_index].clef == Clef::Grand {
            SECOND_STAFF_SPACES
        } else if dynamics_in_view(track_index) {
            DYNAMICS_ROW_SPACES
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
    let first_meter: Option<(TimeSignature, MeterSign)> =
        first_entry.and_then(|entry| entry.meter.map(|meter| (meter, entry.meter_sign)));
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
            draw_key_signature(canvas, *staff, key, time_x)?;
            let count: usize = usize::from(KeySignature::of(key).fifths().unsigned_abs());
            time_x += count_as_f32(count) * ACCIDENTAL_STEP_SPACES * space;
        }
        if let Some((meter, sign)) = first_meter {
            draw_time_signature(canvas, *staff, meter, sign, time_x + 0.6 * space)?;
        }
    }
    let mut previous_key: Option<Key> = first_key;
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
    draw_dynamics(canvas, layout, timeline, shown, spacings, track_index)?;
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
/// hairpins: below a single staff, under the room for its ledger lines;
/// halfway between the two staves of a grand staff (EFS-5.12).
fn dynamics_row_y(layout: &TrackLayout) -> (f32, f32) {
    let space: f32 = layout.space;
    let middle_y: f32 = match layout.staves.as_slice() {
        [upper, lower] => {
            // The upper staff's bottom line and the lower staff's top line.
            f32::midpoint(upper.bottom_y, lower.bottom_y - STAFF_HEIGHT_SPACES * space)
        }
        staves => staves.last().map_or(layout.top_y, |staff: &Staff| {
            staff.bottom_y + DYNAMICS_BASELINE_BELOW_STAFF_SPACES * space - 0.6 * space
        }),
    };
    (middle_y + 0.6 * space, middle_y)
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
    let em: f32 = 4.0 * staff.space;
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
