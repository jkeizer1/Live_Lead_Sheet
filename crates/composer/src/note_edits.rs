//! The Section Editor's edits of notes (Editor Cheat Sheet, "Bar editing in
//! F3"), made on the work copy of a line: lengths, inserting and deleting,
//! and marks. What a bar does after an edit is the same for all of them: a
//! note that grows takes its time from the rests after it in the bar; past
//! those the bar is over full and held in the editor; a bar left short is
//! padded at its end with the fewest rests that fill it.

/// The note values a length key names, for the keys that name them.
pub use note_spelling::note_value::BaseValue;
use note_spelling::note_value::NoteValue;
use vocabulary::rhythm_pattern::{AccentLevel, ElementMarks};

use crate::line_edit::{WorkElement, WorkLine, rests};
use crate::line_text::{WrittenElement, WrittenSound};

/// The selected elements of a line: from `first` to `last`, both included,
/// as indices in the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteRange {
    pub first: usize,
    pub last: usize,
}

impl NoteRange {
    #[must_use]
    pub fn one(index: usize) -> NoteRange {
        NoteRange {
            first: index,
            last: index,
        }
    }

    fn indices(self) -> std::ops::RangeInclusive<usize> {
        self.first..=self.last
    }
}

/// A length key of the Section Editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LengthKey {
    /// 1 2 4 8 6 3: the value, with no dots.
    Value(BaseValue),
    /// `.`: none, one, two, three dots, round again.
    Dots,
    /// `-`: half as long.
    Halve,
    /// `=`: twice as long.
    Double,
}

/// A mark key of the Section Editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkKey {
    /// `>` and A: accent, marcato, none.
    Accent,
    /// `<`: softer, still softer, none.
    Soft,
    /// `'`
    Staccato,
    /// `_`
    Legato,
    /// `^`
    Fermata,
    /// `~`
    Tie,
}

const BASES_LONGEST_FIRST: [BaseValue; 6] = [
    BaseValue::Whole,
    BaseValue::Half,
    BaseValue::Quarter,
    BaseValue::Eighth,
    BaseValue::Sixteenth,
    BaseValue::ThirtySecond,
];

/// The words for a base value, for messages.
fn base_words(base: BaseValue) -> &'static str {
    match base {
        BaseValue::Whole => "whole note",
        BaseValue::Half => "half note",
        BaseValue::Quarter => "quarter note",
        BaseValue::Eighth => "eighth note",
        BaseValue::Sixteenth => "sixteenth note",
        BaseValue::ThirtySecond => "thirty-second note",
    }
}

/// The new length of an element for `key`.
fn new_length(element: &WrittenElement, key: LengthKey) -> Result<u64, String> {
    if let LengthKey::Value(base) = key {
        return Ok(NoteValue::new(base, 0).ticks());
    }
    let value: NoteValue = NoteValue::from_ticks(element.length_ticks).ok_or_else(|| {
        String::from(
            "this note's length is set by a function (trp, fit); unwrap it first ()), or press \
             a length key (1 2 4 8 6 3)",
        )
    })?;
    let place: usize = BASES_LONGEST_FIRST
        .iter()
        .position(|base: &BaseValue| *base == value.base())
        .unwrap_or(0);
    let changed: NoteValue = match key {
        LengthKey::Value(_) => value,
        LengthKey::Dots => {
            // Round from three dots back to none; a value whose next dot is
            // not whole ticks goes back to none too.
            let dots: u8 = (value.dots() + 1) % 4;
            let dotted: NoteValue = NoteValue::new(value.base(), dots);
            if NoteValue::from_ticks(dotted.ticks()) == Some(dotted) {
                dotted
            } else {
                NoteValue::new(value.base(), 0)
            }
        }
        LengthKey::Halve => {
            let base: BaseValue = *BASES_LONGEST_FIRST
                .get(place + 1)
                .ok_or_else(|| String::from("a thirty-second note is the shortest value"))?;
            NoteValue::new(base, value.dots())
        }
        LengthKey::Double => {
            let base: BaseValue = *place
                .checked_sub(1)
                .and_then(|longer: usize| BASES_LONGEST_FIRST.get(longer))
                .ok_or_else(|| String::from("a whole note is the longest value"))?;
            NoteValue::new(base, value.dots())
        }
    };
    if NoteValue::from_ticks(changed.ticks()) != Some(changed) {
        return Err(format!(
            "a {} with {} dots is no whole number of ticks",
            base_words(changed.base()),
            changed.dots()
        ));
    }
    Ok(changed.ticks())
}

/// The selected elements take a new length; each bar touched is fitted
/// again (`fit_bar`).
///
/// # Errors
///
/// When a length has no value to change, or a bar cannot be padded.
pub fn change_length(work: &mut WorkLine, range: NoteRange, key: LengthKey) -> Result<(), String> {
    let mut touched: Vec<(usize, usize)> = Vec::new();
    for index in range.indices() {
        let (bar_index, place) = work
            .locate(index)
            .ok_or_else(|| String::from("no note is selected"))?;
        let element: &mut WorkElement = &mut work.bars[bar_index][place];
        element.written.length_ticks = new_length(&element.written, key)?;
        touched.push((bar_index, place));
    }
    fit_touched_bars(work, &touched)
}

/// Fits every bar of `touched` (bar, place), growing after the last place
/// touched in it.
fn fit_touched_bars(work: &mut WorkLine, touched: &[(usize, usize)]) -> Result<(), String> {
    let mut bars: Vec<usize> = touched.iter().map(|(bar_index, _)| *bar_index).collect();
    bars.dedup();
    for bar_index in bars {
        let last_place: usize = touched
            .iter()
            .filter(|(bar, _)| *bar == bar_index)
            .map(|(_, place)| *place)
            .max()
            .unwrap_or(0);
        fit_bar(work, bar_index, last_place)?;
    }
    Ok(())
}

/// A bar after an edit: when over full, the time is taken from the rests
/// after `place`, nearest first; a rest longer than needed is shortened.
/// What the rests cannot give stays over full, held in the editor. A short
/// bar is padded at its end with the fewest rests that fill it.
///
/// # Errors
///
/// When the time left cannot be filled with plain or dotted rests.
pub fn fit_bar(work: &mut WorkLine, bar_index: usize, place: usize) -> Result<(), String> {
    let length_ticks: u64 = work.bar_lengths_ticks[bar_index];
    let filled_ticks: u64 = work.filled_ticks(bar_index);
    let bar: &mut Vec<WorkElement> = &mut work.bars[bar_index];
    if filled_ticks > length_ticks {
        let mut over_ticks: u64 = filled_ticks - length_ticks;
        let mut position: usize = place + 1;
        while over_ticks > 0 && position < bar.len() {
            if bar[position].written.sound != WrittenSound::Rest {
                position += 1;
                continue;
            }
            let rest_ticks: u64 = bar[position].written.length_ticks;
            if rest_ticks <= over_ticks {
                over_ticks -= rest_ticks;
                bar.remove(position);
            } else {
                let octave: i8 = bar[position].written.octave_shift_octaves;
                let left: Vec<WorkElement> = rests(rest_ticks - over_ticks, octave)?;
                let count: usize = left.len();
                bar.splice(position..=position, left);
                position += count;
                over_ticks = 0;
            }
        }
    } else if filled_ticks < length_ticks {
        let octave: i8 = bar.last().map_or(0, |element: &WorkElement| {
            element.written.octave_shift_octaves
        });
        bar.extend(rests(length_ticks - filled_ticks, octave)?);
    }
    Ok(())
}

/// A copy of element `index` (what it plays, its length and marks; not its
/// tie) after it, or before it. Returns the copy's index.
///
/// # Errors
///
/// When nothing is selected, or the bar cannot be fitted.
pub fn insert_copy(work: &mut WorkLine, index: usize, before: bool) -> Result<usize, String> {
    let (bar_index, place) = work
        .locate(index)
        .ok_or_else(|| String::from("no note is selected"))?;
    let mut copy: WrittenElement = work.bars[bar_index][place].written.clone();
    copy.tied_to_next = false;
    let new_place: usize = if before { place } else { place + 1 };
    work.bars[bar_index].insert(
        new_place,
        WorkElement {
            written: copy,
            origin: None,
        },
    );
    fit_bar(work, bar_index, new_place)?;
    Ok(work.index_of(bar_index, new_place))
}

/// The selected elements removed; each bar left short is padded. Returns
/// the index of the element now where the first removed one was (Delete),
/// or of the one before it (Backspace).
///
/// # Errors
///
/// When nothing is selected, or a bar cannot be padded.
pub fn delete(work: &mut WorkLine, range: NoteRange, backspace: bool) -> Result<usize, String> {
    let (first_bar, first_place) = work
        .locate(range.first)
        .ok_or_else(|| String::from("no note is selected"))?;
    let mut touched: Vec<usize> = Vec::new();
    // From the last back, so the places of the earlier ones still hold.
    for index in range.indices().rev() {
        let (bar_index, place) = work
            .locate(index)
            .ok_or_else(|| String::from("no note is selected"))?;
        work.bars[bar_index].remove(place);
        touched.push(bar_index);
    }
    touched.dedup();
    for bar_index in touched {
        fit_bar(work, bar_index, 0)?;
    }
    clear_broken_ties(work);
    let at: usize = work.index_of(first_bar, first_place);
    Ok(if backspace {
        at.saturating_sub(1)
    } else {
        at.min(work.element_count().saturating_sub(1))
    })
}

/// A tie needs a sounding note after it: one left before a rest, or at the
/// end of the line, is taken off.
pub fn clear_broken_ties(work: &mut WorkLine) {
    let count: usize = work.element_count();
    for index in 0..count {
        let next_sounds: bool = work
            .element(index + 1)
            .is_some_and(|next: &WorkElement| next.written.sound != WrittenSound::Rest);
        if let Some((bar_index, place)) = work.locate(index) {
            let element: &mut WorkElement = &mut work.bars[bar_index][place];
            if element.written.tied_to_next
                && (!next_sounds || element.written.sound == WrittenSound::Rest)
            {
                element.written.tied_to_next = false;
            }
        }
    }
}

/// A mark set on every selected note, or taken off every one when each
/// has it. The level marks go round instead: none, the mark, its stronger
/// form, none, taking the next step from the first selected note. A rest
/// takes only a fermata.
///
/// # Errors
///
/// When no selected element can take the mark.
pub fn toggle_mark(work: &mut WorkLine, range: NoteRange, mark: MarkKey) -> Result<(), String> {
    let takes = |written: &WrittenElement| -> bool {
        mark == MarkKey::Fermata || written.sound != WrittenSound::Rest
    };
    let chosen: Vec<usize> = range
        .indices()
        .filter(|index| {
            work.element(*index)
                .is_some_and(|element| takes(&element.written))
        })
        .collect();
    let Some(&first) = chosen.first() else {
        return Err(String::from(
            "a rest takes no mark but a fermata (^). Select a note",
        ));
    };
    let has = |written: &WrittenElement| -> bool {
        let marks: ElementMarks = written.marks;
        match mark {
            MarkKey::Accent | MarkKey::Soft => false,
            MarkKey::Staccato => marks.staccato(),
            MarkKey::Legato => marks.legato(),
            MarkKey::Fermata => marks.fermata(),
            MarkKey::Tie => written.tied_to_next,
        }
    };
    let all_have: bool = chosen.iter().all(|index| {
        work.element(*index)
            .is_some_and(|element| has(&element.written))
    });
    let first_level: AccentLevel = work.element(first).map_or(AccentLevel::Normal, |element| {
        element.written.marks.accent()
    });
    let next_level: AccentLevel = match (mark, first_level) {
        (MarkKey::Accent, AccentLevel::Accent) => AccentLevel::Marcato,
        (MarkKey::Accent, AccentLevel::Marcato) | (MarkKey::Soft, AccentLevel::Softer) => {
            AccentLevel::Normal
        }
        (MarkKey::Accent, _) => AccentLevel::Accent,
        (MarkKey::Soft, AccentLevel::Soft) => AccentLevel::Softer,
        (MarkKey::Soft, _) => AccentLevel::Soft,
        (_, level) => level,
    };
    for index in chosen {
        let Some((bar_index, place)) = work.locate(index) else {
            continue;
        };
        let written: &mut WrittenElement = &mut work.bars[bar_index][place].written;
        let marks: ElementMarks = written.marks;
        let on: bool = !all_have;
        written.marks = match mark {
            MarkKey::Accent | MarkKey::Soft => ElementMarks::new(
                next_level,
                marks.staccato(),
                marks.legato(),
                marks.fermata(),
            ),
            MarkKey::Staccato => {
                ElementMarks::new(marks.accent(), on, marks.legato(), marks.fermata())
            }
            MarkKey::Legato => {
                ElementMarks::new(marks.accent(), marks.staccato(), on, marks.fermata())
            }
            MarkKey::Fermata => {
                ElementMarks::new(marks.accent(), marks.staccato(), marks.legato(), on)
            }
            MarkKey::Tie => marks,
        };
        if mark == MarkKey::Tie {
            written.tied_to_next = on;
        }
    }
    Ok(())
}

/// The mark in words, for the message line.
#[must_use]
pub fn mark_words(mark: MarkKey) -> &'static str {
    match mark {
        MarkKey::Accent => "Accent",
        MarkKey::Soft => "Softer note",
        MarkKey::Staccato => "Staccato",
        MarkKey::Legato => "Legato",
        MarkKey::Fermata => "Fermata",
        MarkKey::Tie => "Tie",
    }
}

/// The length key in words, for the message line.
#[must_use]
pub fn length_words(key: LengthKey) -> String {
    match key {
        LengthKey::Value(base) => format!("now {}s", base_words(base)),
        LengthKey::Dots => String::from("dotted"),
        LengthKey::Halve => String::from("half as long"),
        LengthKey::Double => String::from("twice as long"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vocabulary::ticks::TICKS_PER_QUARTER_NOTE;

    const QUARTER_TICKS: u64 = TICKS_PER_QUARTER_NOTE;

    fn rest_line() -> WorkLine {
        WorkLine {
            bars: vec![rests(4 * QUARTER_TICKS, 0).unwrap()],
            bar_lengths_ticks: vec![4 * QUARTER_TICKS],
        }
    }

    fn lengths(work: &WorkLine) -> Vec<u64> {
        work.bars[0]
            .iter()
            .map(|element| element.written.length_ticks / (QUARTER_TICKS / 2))
            .collect()
    }

    #[test]
    fn a_quarter_on_a_whole_rest_leaves_a_dotted_half_rest() {
        let mut work: WorkLine = rest_line();
        change_length(
            &mut work,
            NoteRange::one(0),
            LengthKey::Value(BaseValue::Quarter),
        )
        .unwrap();
        // In eighths: a quarter, then a dotted half.
        assert_eq!(lengths(&work), vec![2, 6]);
    }

    #[test]
    fn a_longer_note_takes_its_time_from_the_rests_after_it() {
        let mut work: WorkLine = rest_line();
        change_length(
            &mut work,
            NoteRange::one(0),
            LengthKey::Value(BaseValue::Quarter),
        )
        .unwrap();
        change_length(&mut work, NoteRange::one(0), LengthKey::Double).unwrap();
        assert_eq!(lengths(&work), vec![4, 4]);
        assert_eq!(work.over_ticks(0), 0);
    }

    #[test]
    fn an_insert_with_no_rest_after_it_overfills_the_bar() {
        let mut work: WorkLine = rest_line();
        let copy: usize = insert_copy(&mut work, 0, false).unwrap();
        assert_eq!(copy, 1);
        assert_eq!(work.over_ticks(0), 4 * QUARTER_TICKS);
    }

    #[test]
    fn a_delete_pads_the_bar() {
        let mut work: WorkLine = rest_line();
        change_length(
            &mut work,
            NoteRange::one(0),
            LengthKey::Value(BaseValue::Quarter),
        )
        .unwrap();
        let at: usize = delete(&mut work, NoteRange::one(0), false).unwrap();
        assert_eq!(at, 0);
        assert_eq!(lengths(&work), vec![6, 2]);
    }
}
