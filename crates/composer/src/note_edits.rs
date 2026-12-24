//! The Section Editor's edits of notes (EFS-5.15), made on the work copy of a line: lengths, inserting and deleting,
//! and marks. What a bar does after an edit is the same for all of them
//! (EFS-5.15). A note that grows, or one
//! inserted, takes its time from the rests after the last note of the bar,
//! and the notes after it move later; rests between notes are never
//! touched, since taking them would change the music. When those rests run
//! out the bar is over full and held in the editor. Time freed by a delete
//! or a shorter note joins the rests at the end of the bar, written on the
//! beat (`bar_fill`).

/// The note values a length key names, for the keys that name them.
pub use note_spelling::note_value::BaseValue;
use note_spelling::note_value::NoteValue;
use vocabulary::rhythm_pattern::{AccentLevel, ElementMarks};
use vocabulary::time_signature::TimeSignature;

use crate::line_edit::{WorkElement, WorkLine, rests};
use crate::line_text::{NoteSpelling, WrittenElement, WrittenSound, contents_text};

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
    /// 1 2 4 8 6 3: whole, half, quarter, eighth, sixteenth or
    /// thirty-second note, with no dot (4 on a dotted half note composes a
    /// quarter note); `.` adds a dot.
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
    let value: NoteValue = NoteValue::from_ticks(element.length_ticks).ok_or_else(|| {
        String::from(
            "this note's length is set by a function (trp, fit). Edit the function as text (E)",
        )
    })?;
    let place: usize = BASES_LONGEST_FIRST
        .iter()
        .position(|base: &BaseValue| *base == value.base())
        .unwrap_or(0);
    let changed: NoteValue = match key {
        LengthKey::Value(base) => NoteValue::new(base, 0),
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

/// The selected elements take a new length. A note made shorter keeps its
/// place and the notes after it keep theirs: the time it gives up is a rest
/// right after it, on the beat (a half note made a quarter note becomes a
/// quarter note and a quarter rest). A note made longer takes its time from
/// the rests at the end of the bar, or holds the bar over full (`fit_bar`).
///
/// # Errors
///
/// When a length has no value to change, or a bar cannot be padded.
pub fn change_length(work: &mut WorkLine, range: NoteRange, key: LengthKey) -> Result<(), String> {
    // Each element changed: its bar, its place, and its length before.
    let mut touched: Vec<(usize, usize, u64)> = Vec::new();
    for index in range.indices() {
        let (bar_index, place) = work
            .locate(index)
            .ok_or_else(|| String::from("no note is selected"))?;
        let element: &mut WorkElement = &mut work.bars[bar_index][place];
        let old_ticks: u64 = element.written.length_ticks;
        element.written.length_ticks = new_length(&element.written, key)?;
        touched.push((bar_index, place, old_ticks));
    }
    // Last first, so the places before each insertion still hold.
    let mut fitted: Vec<(usize, usize)> = Vec::new();
    for (bar_index, place, old_ticks) in touched.into_iter().rev() {
        if !rest_after_shortened(work, (bar_index, place), old_ticks) {
            fitted.push((bar_index, place));
        }
    }
    fitted.reverse();
    fit_touched_bars(work, &fitted)
}

/// After the element at `place` of bar `bar_index` was made shorter than
/// `old_ticks`: the time it gave up as rests right after it, on the beat,
/// so nothing after it moves. False when it was not made shorter, or that
/// time cannot be written as rests on the beat (a triplet's), and the bar
/// is to be fitted as for any edit.
fn rest_after_shortened(
    work: &mut WorkLine,
    (bar_index, place): (usize, usize),
    old_ticks: u64,
) -> bool {
    let bar: &Vec<WorkElement> = &work.bars[bar_index];
    let new_ticks: u64 = bar[place].written.length_ticks;
    if new_ticks >= old_ticks {
        return false;
    }
    let start_ticks: u64 = bar[..place]
        .iter()
        .map(|element: &WorkElement| element.written.length_ticks)
        .sum();
    let octave: i8 = bar[place].written.octave_shift_octaves;
    let meter: TimeSignature = work.bar_meters[bar_index];
    // The rests already after it join the freed time, all written again on
    // the beat: a dotted half note and a quarter rest, made a quarter note,
    // give a quarter rest and a half rest.
    let rests_after: usize = bar[place + 1..]
        .iter()
        .take_while(|element: &&WorkElement| element.written.sound == WrittenSound::Rest)
        .count();
    let rests_after_ticks: u64 = bar[place + 1..place + 1 + rests_after]
        .iter()
        .map(|element: &WorkElement| element.written.length_ticks)
        .sum();
    let Ok(freed) = rests(
        meter,
        start_ticks + new_ticks,
        start_ticks + old_ticks + rests_after_ticks,
        octave,
    ) else {
        return false;
    };
    // A rest now follows it, so a tie to the next note is broken.
    work.bars[bar_index][place].written.tied_to_next = false;
    work.bars[bar_index].splice(place + 1..place + 1 + rests_after, freed);
    true
}

/// Fits every bar of `touched` (bar, place), keeping each element the edit
/// set as it was set.
fn fit_touched_bars(work: &mut WorkLine, touched: &[(usize, usize)]) -> Result<(), String> {
    let mut bars: Vec<usize> = touched.iter().map(|(bar_index, _)| *bar_index).collect();
    bars.dedup();
    for bar_index in bars {
        let last_place: Option<usize> = touched
            .iter()
            .filter(|(bar, _)| *bar == bar_index)
            .map(|(_, place)| *place)
            .max();
        fit_bar(work, bar_index, last_place)?;
    }
    Ok(())
}

/// Where the rests at the end of a bar start: after its last note, and
/// after `kept`, the element an edit has just set (a rest given a new length
/// stays as it was given).
fn end_rests_start(bar: &[WorkElement], kept: Option<usize>) -> usize {
    let after_last_note: usize = bar
        .iter()
        .rposition(|element: &WorkElement| element.written.sound != WrittenSound::Rest)
        .map_or(0, |place: usize| place + 1);
    kept.map_or(after_last_note, |place: usize| {
        after_last_note.max(place + 1)
    })
}

/// A bar after an edit (EFS-5.15). The rests
/// after its last note give what an edit added, or take back what an edit
/// freed, and are written again on the beat. When they cannot give enough,
/// they are used up and the bar is over full, held in the editor. A bar
/// that fits exactly is left as it is.
///
/// # Errors
///
/// When the time left cannot be filled with rests on the beat.
pub fn fit_bar(work: &mut WorkLine, bar_index: usize, kept: Option<usize>) -> Result<(), String> {
    let length_ticks: u64 = work.bar_lengths_ticks[bar_index];
    let filled_ticks: u64 = work.filled_ticks(bar_index);
    if filled_ticks == length_ticks {
        return Ok(());
    }
    let bar: &mut Vec<WorkElement> = &mut work.bars[bar_index];
    let start: usize = end_rests_start(bar, kept);
    let end_rests_ticks: u64 = bar[start..]
        .iter()
        .map(|element: &WorkElement| element.written.length_ticks)
        .sum();
    // The rests at the end after the edit: ticks = bar − (filled − end
    // rests), none when the notes alone fill more than the bar.
    let free_ticks: u64 = (length_ticks + end_rests_ticks).saturating_sub(filled_ticks);
    // A rest is written in the octave in force where it stands.
    let octave: i8 = bar
        .get(start)
        .or_else(|| start.checked_sub(1).and_then(|before| bar.get(before)))
        .map_or(0, |element: &WorkElement| {
            element.written.octave_shift_octaves
        });
    bar.truncate(start);
    if free_ticks > 0 {
        // The rests run from the end of what stays to the bar's end.
        let from_ticks: u64 = length_ticks - free_ticks;
        let meter: TimeSignature = work.bar_meters[bar_index];
        work.bars[bar_index].extend(rests(meter, from_ticks, length_ticks, octave)?);
    }
    Ok(())
}

/// A copy of element `index` (what it plays, its length, its marks and its
/// tie) after it, or before it; the notes after it move later, taking the
/// time from the rests at the end of the bar. The copy after a bar's last
/// element goes at the start of the next bar; the copy before a bar's
/// first element goes at the end of the bar before (Editor Keys Cheat
/// Sheet, `"` Left and `"` Right). Returns the copy's index.
///
/// # Errors
///
/// When nothing is selected, the bar the copy goes into does not exist, or
/// the bar cannot be fitted.
pub fn insert_copy(work: &mut WorkLine, index: usize, before: bool) -> Result<usize, String> {
    let (bar_index, place) = work
        .locate(index)
        .ok_or_else(|| String::from("no note is selected"))?;
    let copy: WrittenElement = work.bars[bar_index][place].written.clone();
    if before && place == 0 {
        let previous: usize = bar_index
            .checked_sub(1)
            .ok_or_else(|| String::from("there is no bar before this one for the copy"))?;
        return insert_at_bar_end(work, previous, copy);
    }
    if !before && place + 1 == work.bars[bar_index].len() {
        let next: usize = bar_index + 1;
        if next >= work.bars.len() {
            return Err(String::from("there is no bar after this one for the copy"));
        }
        work.bars[next].insert(
            0,
            WorkElement {
                written: copy,
                origin: None,
            },
        );
        fit_bar(work, next, Some(0))?;
        return Ok(work.index_of(next, 0));
    }
    let new_place: usize = if before { place } else { place + 1 };
    work.bars[bar_index].insert(
        new_place,
        WorkElement {
            written: copy,
            origin: None,
        },
    );
    fit_bar(work, bar_index, Some(new_place.max(place)))?;
    Ok(work.index_of(bar_index, new_place))
}

/// `copy` as the last element of bar `bar_index`, ending where the bar
/// ends. The rests after the bar's last note give it its time, and what is
/// left of them is written again on the beat before it; when they are too
/// short, the copy goes after them and the bar is over full, held in the
/// editor. Returns the copy's index.
fn insert_at_bar_end(
    work: &mut WorkLine,
    bar_index: usize,
    copy: WrittenElement,
) -> Result<usize, String> {
    let length_ticks: u64 = work.bar_lengths_ticks[bar_index];
    let copy_ticks: u64 = copy.length_ticks;
    let start: usize = end_rests_start(&work.bars[bar_index], None);
    let end_rests_ticks: u64 = work.bars[bar_index][start..]
        .iter()
        .map(|element: &WorkElement| element.written.length_ticks)
        .sum();
    if end_rests_ticks >= copy_ticks {
        // A rest is written in the octave in force where it stands.
        let octave: i8 = work.bars[bar_index]
            .get(start)
            .or_else(|| {
                start
                    .checked_sub(1)
                    .and_then(|before| work.bars[bar_index].get(before))
            })
            .map_or(0, |element: &WorkElement| {
                element.written.octave_shift_octaves
            });
        work.bars[bar_index].truncate(start);
        // The rests left run from the last note's end to where the copy
        // starts: ticks = bar − copy.
        let from_ticks: u64 = work.filled_ticks(bar_index);
        let to_ticks: u64 = length_ticks - copy_ticks;
        if to_ticks > from_ticks {
            let meter: TimeSignature = work.bar_meters[bar_index];
            work.bars[bar_index].extend(rests(meter, from_ticks, to_ticks, octave)?);
        }
    }
    work.bars[bar_index].push(WorkElement {
        written: copy,
        origin: None,
    });
    let last_place: usize = work.bars[bar_index].len() - 1;
    Ok(work.index_of(bar_index, last_place))
}

/// Whether element `index` is one of the rests after the last note of its
/// bar.
fn among_end_rests(work: &WorkLine, index: usize) -> bool {
    work.locate(index).is_some_and(|(bar_index, place)| {
        work.bars[bar_index][place..]
            .iter()
            .all(|element: &WorkElement| element.written.sound == WrittenSound::Rest)
    })
}

/// The selected elements removed: the notes after them move earlier, and
/// the freed time joins the rests at the end of the bar. When only rests
/// after the bar's last note are selected, the rests before them stay as
/// written and the time from the first removed one to the bar's end is
/// written again as rests on the beat. Returns the index of the element now
/// where the first removed one was (Delete), or of the one before it
/// (Backspace).
///
/// # Errors
///
/// When nothing is selected, or a bar cannot be padded.
pub fn delete(work: &mut WorkLine, range: NoteRange, backspace: bool) -> Result<usize, String> {
    let (first_bar, first_place) = work
        .locate(range.first)
        .ok_or_else(|| String::from("no note is selected"))?;
    let only_end_rests: bool = range
        .indices()
        .all(|index: usize| among_end_rests(work, index));
    // (bar, the place of the first element removed in it)
    let mut touched: Vec<(usize, usize)> = Vec::new();
    // From the last back, so the places of the earlier ones still hold.
    for index in range.indices().rev() {
        let (bar_index, place) = work
            .locate(index)
            .ok_or_else(|| String::from("no note is selected"))?;
        work.bars[bar_index].remove(place);
        match touched.last_mut() {
            Some((bar, first_removed)) if *bar == bar_index => *first_removed = place,
            _ => touched.push((bar_index, place)),
        }
    }
    for (bar_index, first_removed) in touched {
        // Rests before the removed ones keep their lengths; otherwise the
        // rests after the last note are written again.
        let kept: Option<usize> = if only_end_rests {
            first_removed.checked_sub(1)
        } else {
            None
        };
        fit_bar(work, bar_index, kept)?;
    }
    clear_broken_ties(work);
    let at: usize = work.index_of(first_bar, first_place);
    Ok(if backspace {
        at.saturating_sub(1)
    } else {
        at.min(work.element_count().saturating_sub(1))
    })
}

/// `(` then trp: the selected elements replaced by a triplet, three equal
/// notes in the time the selection took, so the bar keeps its length. The
/// three play what the selected elements play, in order; with fewer than
/// three selected the last is repeated, for the musician to change; with
/// more, the first three are kept. Two quarter notes become `trp(q q q)`,
/// one quarter note `trp(e e e)`. Returns the triplet's notes.
///
/// # Errors
///
/// When the selection spans more than one bar, or its time is not twice a
/// plain or dotted value, so three triplet notes cannot fill it.
pub fn make_triplet(work: &mut WorkLine, range: NoteRange) -> Result<NoteRange, String> {
    let (bar_index, first_place) = work
        .locate(range.first)
        .ok_or_else(|| String::from("no note is selected"))?;
    let (last_bar_index, last_place) = work
        .locate(range.last)
        .ok_or_else(|| String::from("no note is selected"))?;
    if last_bar_index != bar_index {
        return Err(String::from(
            "a triplet is made in one bar. Select notes in one bar",
        ));
    }
    let selected: Vec<WrittenElement> = work.bars[bar_index][first_place..=last_place]
        .iter()
        .map(|element: &WorkElement| element.written.clone())
        .collect();
    let selected_ticks: u64 = selected.iter().map(|element| element.length_ticks).sum();
    // Three triplet notes of written value v play in the time of two v:
    // v = selected time ÷ 2, each note plays selected time ÷ 3 (ticks). A
    // dotted v is refused: three dotted triplet notes play as plain notes
    // (three in a dotted half are quarter notes), which is no triplet.
    let written_value: Option<NoteValue> = selected_ticks
        .is_multiple_of(2)
        .then(|| NoteValue::from_ticks(selected_ticks / 2))
        .flatten()
        .filter(|value: &NoteValue| value.dots() == 0);
    if written_value.is_none() || !selected_ticks.is_multiple_of(3) {
        return Err(format!(
            "the selected notes last {}, which three triplet notes cannot fill. Select notes \
             lasting a half note, a quarter note or another plain value",
            song_text::length_words::describe_length(selected_ticks).description
        ));
    }
    let note_ticks: u64 = selected_ticks / 3;
    let triplet: Vec<WorkElement> = (0..3)
        .map(|position: usize| {
            let from: &WrittenElement = &selected[position.min(selected.len() - 1)];
            WorkElement {
                written: WrittenElement {
                    sound: from.sound.clone(),
                    length_ticks: note_ticks,
                    marks: from.marks,
                    // A tie cannot stand inside a triplet.
                    tied_to_next: false,
                    octave_shift_octaves: from.octave_shift_octaves,
                },
                origin: None,
            }
        })
        .collect();
    work.bars[bar_index].splice(first_place..=last_place, triplet);
    fit_bar(work, bar_index, Some(first_place + 2))?;
    clear_broken_ties(work);
    Ok(NoteRange {
        first: work.index_of(bar_index, first_place),
        last: work.index_of(bar_index, first_place + 2),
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

/// A tie between two notes that play different chords or notes. A tie
/// joins only the same note or chord (Song Notation, section 3); `_`
/// (legato) is the mark for a change with no new gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DifferingTie {
    /// The bar of the note the `~` is on, counted from 0.
    pub bar_index: usize,
    pub tied: WrittenSound,
    pub next: WrittenSound,
}

impl DifferingTie {
    /// `V7 and vi7 differ`, the notes as the line writes them.
    ///
    /// # Errors
    ///
    /// When a note cannot be written in the section's own key.
    pub fn differ_words(&self, spelling: NoteSpelling) -> Result<String, String> {
        Ok(format!(
            "{} and {} differ",
            sound_words(&self.tied, spelling)?,
            sound_words(&self.next, spelling)?
        ))
    }
}

/// What an element plays, for a message: as written before its colon.
fn sound_words(sound: &WrittenSound, spelling: NoteSpelling) -> Result<String, String> {
    match sound {
        WrittenSound::Rest => Ok(String::from("a rest")),
        WrittenSound::FromSource => Ok(String::from("a note with nothing before its colon")),
        WrittenSound::Plays(contents) => {
            contents_text(contents, spelling).map_err(|error| error.to_string())
        }
    }
}

/// The tie from element `index` when the next element sounds and plays
/// something else; `None` when there is no tie there, or it is sound.
fn differing_tie(work: &WorkLine, index: usize) -> Option<DifferingTie> {
    let (bar_index, _) = work.locate(index)?;
    let tied: &WrittenElement = &work.element(index)?.written;
    let next: &WrittenElement = &work.element(index + 1)?.written;
    let differs: bool = tied.sound != WrittenSound::Rest
        && next.sound != WrittenSound::Rest
        && tied.sound != next.sound;
    differs.then(|| DifferingTie {
        bar_index,
        tied: tied.sound.clone(),
        next: next.sound.clone(),
    })
}

/// Takes off every tie between two notes that play different chords or
/// notes, and returns them so the musician is told. An edit to either note
/// of a tie (a new pitch or chord, a paste) can leave one.
#[must_use]
pub fn untie_differing(work: &mut WorkLine) -> Vec<DifferingTie> {
    let mut untied: Vec<DifferingTie> = Vec::new();
    for index in 0..work.element_count() {
        let tied: bool = work
            .element(index)
            .is_some_and(|element: &WorkElement| element.written.tied_to_next);
        if !tied {
            continue;
        }
        if let Some(differing) = differing_tie(work, index)
            && let Some((bar_index, place)) = work.locate(index)
        {
            work.bars[bar_index][place].written.tied_to_next = false;
            untied.push(differing);
        }
    }
    untied
}

/// A mark set on every selected note, or taken off every one when each
/// has it. The level marks go round instead: none, the mark, its stronger
/// form, none (`>`: accent, marcato; `<`: softer, still softer), taking the
/// next step from the first selected note. A rest takes no mark.
///
/// A tie is refused where the next note plays another chord or note.
///
/// # Errors
///
/// When no selected element is a note, or a tie would join two notes that
/// differ.
pub fn toggle_mark(
    work: &mut WorkLine,
    range: NoteRange,
    mark: MarkKey,
    spelling: NoteSpelling,
) -> Result<(), String> {
    let chosen: Vec<usize> = range
        .indices()
        .filter(|index| {
            work.element(*index)
                .is_some_and(|element| element.written.sound != WrittenSound::Rest)
        })
        .collect();
    let Some(&first) = chosen.first() else {
        return Err(String::from("a rest takes no mark. Select a note"));
    };
    let has = |written: &WrittenElement| -> bool {
        let marks: ElementMarks = written.marks;
        match mark {
            MarkKey::Accent | MarkKey::Soft => false,
            MarkKey::Staccato => marks.staccato(),
            MarkKey::Legato => marks.legato(),
            MarkKey::Tie => written.tied_to_next,
        }
    };
    let all_have: bool = chosen.iter().all(|index| {
        work.element(*index)
            .is_some_and(|element| has(&element.written))
    });
    let on: bool = !all_have;
    if mark == MarkKey::Tie && on {
        for index in &chosen {
            if let Some(differing) = differing_tie(work, *index) {
                return Err(format!(
                    "no tie: {}. Use _ for legato",
                    differing.differ_words(spelling)?
                ));
            }
        }
    }
    let first_level: AccentLevel = work.element(first).map_or(AccentLevel::Normal, |element| {
        element.written.marks.accent()
    });
    let next_level: AccentLevel = match (mark, first_level) {
        (MarkKey::Accent, AccentLevel::Accent) => AccentLevel::Marcato,
        (MarkKey::Accent, AccentLevel::Marcato) | (MarkKey::Soft, AccentLevel::StillSofter) => {
            AccentLevel::Normal
        }
        (MarkKey::Accent, _) => AccentLevel::Accent,
        (MarkKey::Soft, AccentLevel::Softer) => AccentLevel::StillSofter,
        (MarkKey::Soft, _) => AccentLevel::Softer,
        (_, level) => level,
    };
    for index in chosen {
        let Some((bar_index, place)) = work.locate(index) else {
            continue;
        };
        let written: &mut WrittenElement = &mut work.bars[bar_index][place].written;
        let marks: ElementMarks = written.marks;
        written.marks = match mark {
            MarkKey::Accent | MarkKey::Soft => {
                ElementMarks::new(next_level, marks.staccato(), marks.legato())
            }
            MarkKey::Staccato => ElementMarks::new(marks.accent(), on, marks.legato()),
            MarkKey::Legato => ElementMarks::new(marks.accent(), marks.staccato(), on),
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

    fn four_four() -> TimeSignature {
        TimeSignature::new(4, 4).unwrap()
    }

    fn rest_line() -> WorkLine {
        WorkLine {
            bars: vec![rests(four_four(), 0, 4 * QUARTER_TICKS, 0).unwrap()],
            bar_lengths_ticks: vec![4 * QUARTER_TICKS],
            bar_meters: vec![four_four()],
        }
    }

    fn lengths(work: &WorkLine) -> Vec<u64> {
        work.bars[0]
            .iter()
            .map(|element| element.written.length_ticks / (QUARTER_TICKS / 2))
            .collect()
    }

    /// One 4/4 bar written as `C:q r:q D:h.`-like words: a letter plays
    /// that note in octave 4, `r` rests; the length is in eighths.
    fn bar_of(words: &[(&str, u64)]) -> WorkLine {
        use vocabulary::pitch::{Accidental, NoteLetter, NoteName, Pitch};
        use vocabulary::song::ElementContents;
        let elements: Vec<WorkElement> = words
            .iter()
            .map(|(word, eighths)| {
                let sound: WrittenSound = match *word {
                    "r" => WrittenSound::Rest,
                    letter => {
                        let note_letter: NoteLetter = match letter {
                            "C" => NoteLetter::C,
                            "D" => NoteLetter::D,
                            "E" => NoteLetter::E,
                            _ => NoteLetter::F,
                        };
                        WrittenSound::Plays(ElementContents::Notes(vec![Pitch::new(
                            NoteName::new(note_letter, Accidental::Natural),
                            4,
                        )]))
                    }
                };
                WorkElement {
                    written: WrittenElement {
                        sound,
                        length_ticks: eighths * QUARTER_TICKS / 2,
                        marks: ElementMarks::NONE,
                        tied_to_next: false,
                        octave_shift_octaves: 0,
                    },
                    origin: None,
                }
            })
            .collect();
        WorkLine {
            bars: vec![elements],
            bar_lengths_ticks: vec![4 * QUARTER_TICKS],
            bar_meters: vec![four_four()],
        }
    }

    /// The bar as (note letter or `r`, length in eighths).
    fn words(work: &WorkLine) -> Vec<(String, u64)> {
        work.bars[0]
            .iter()
            .map(|element| {
                let word: String = match &element.written.sound {
                    WrittenSound::Rest => String::from("r"),
                    WrittenSound::Plays(vocabulary::song::ElementContents::Notes(notes)) => {
                        notes[0].to_string()[..1].to_string()
                    }
                    _ => String::from("?"),
                };
                (word, element.written.length_ticks / (QUARTER_TICKS / 2))
            })
            .collect()
    }

    fn expected(words: &[(&str, u64)]) -> Vec<(String, u64)> {
        words
            .iter()
            .map(|(word, eighths)| ((*word).to_string(), *eighths))
            .collect()
    }

    #[test]
    fn a_longer_note_takes_only_the_rests_at_the_end_of_the_bar() {
        // C, a quarter rest, D, a quarter rest: C becomes a half note. The
        // rest between the notes stays; D moves to beat 4; the last rest goes.
        let mut work: WorkLine = bar_of(&[("C", 2), ("r", 2), ("D", 2), ("r", 2)]);
        change_length(&mut work, NoteRange::one(0), LengthKey::Double).unwrap();
        assert_eq!(words(&work), expected(&[("C", 4), ("r", 2), ("D", 2)]));
        assert_eq!(work.over_ticks(0), 0);
    }

    #[test]
    fn with_no_rests_at_the_end_a_longer_note_overfills_the_bar() {
        let mut work: WorkLine = bar_of(&[("C", 2), ("D", 2), ("E", 2), ("F", 2)]);
        change_length(&mut work, NoteRange::one(0), LengthKey::Double).unwrap();
        assert_eq!(work.over_ticks(0), QUARTER_TICKS);
        assert_eq!(work.bars[0].len(), 4);
    }

    #[test]
    fn a_note_duration_key_composes_the_note_with_no_dot() {
        // A dotted half note and a quarter rest: 4 composes a quarter note,
        // and the freed time joins the rest at the end, on the beat: a
        // quarter rest on beat 2, a half rest on beats 3 and 4.
        let mut work: WorkLine = bar_of(&[("C", 6), ("r", 2)]);
        change_length(
            &mut work,
            NoteRange::one(0),
            LengthKey::Value(BaseValue::Quarter),
        )
        .unwrap();
        assert_eq!(words(&work), expected(&[("C", 2), ("r", 2), ("r", 4)]));
    }

    #[test]
    fn a_half_note_made_a_quarter_note_is_followed_by_a_quarter_rest() {
        // Two half notes; the first made a quarter note. The second keeps
        // its place on beat 3.
        let mut work: WorkLine = bar_of(&[("C", 4), ("D", 4)]);
        change_length(
            &mut work,
            NoteRange::one(0),
            LengthKey::Value(BaseValue::Quarter),
        )
        .unwrap();
        assert_eq!(words(&work), expected(&[("C", 2), ("r", 2), ("D", 4)]));
        // A note made longer still takes its time from the rests at the
        // bar's end: the quarter rest there goes, and D moves later.
        let mut longer: WorkLine = bar_of(&[("C", 2), ("D", 4), ("r", 2)]);
        change_length(&mut longer, NoteRange::one(0), LengthKey::Double).unwrap();
        assert_eq!(words(&longer), expected(&[("C", 4), ("D", 4)]));
    }

    #[test]
    fn an_inserted_copy_carries_the_tie_and_the_marks() {
        let mut work: WorkLine = bar_of(&[("C", 2), ("C", 2), ("r", 4)]);
        work.bars[0][0].written.tied_to_next = true;
        work.bars[0][0].written.marks = ElementMarks::new(AccentLevel::Accent, false, false);
        let copy: usize = insert_copy(&mut work, 0, false).unwrap();
        assert_eq!(copy, 1);
        assert!(work.bars[0][1].written.tied_to_next);
        assert_eq!(work.bars[0][1].written.marks.accent(), AccentLevel::Accent);
        assert_eq!(
            words(&work),
            expected(&[("C", 2), ("C", 2), ("C", 2), ("r", 2)])
        );
    }

    #[test]
    fn a_delete_closes_the_gap_and_the_time_goes_to_the_end() {
        let mut work: WorkLine = bar_of(&[("C", 2), ("D", 2), ("E", 2), ("F", 2)]);
        let at: usize = delete(&mut work, NoteRange::one(1), false).unwrap();
        assert_eq!(at, 1);
        assert_eq!(
            words(&work),
            expected(&[("C", 2), ("E", 2), ("F", 2), ("r", 2)])
        );
        // The freed time joins the rests already at the end, written on the
        // beat: a quarter rest on beat 2, a half rest on beats 3 and 4.
        let mut with_rests: WorkLine = bar_of(&[("C", 2), ("D", 2), ("r", 4)]);
        delete(&mut with_rests, NoteRange::one(0), false).unwrap();
        assert_eq!(
            words(&with_rests),
            expected(&[("D", 2), ("r", 2), ("r", 4)])
        );
    }

    #[test]
    fn a_rest_between_notes_is_deleted_and_the_rests_at_the_end_are_kept() {
        let mut work: WorkLine = bar_of(&[("C", 2), ("r", 2), ("D", 2), ("r", 2)]);
        delete(&mut work, NoteRange::one(1), false).unwrap();
        assert_eq!(words(&work), expected(&[("C", 2), ("D", 2), ("r", 4)]));
    }

    #[test]
    fn a_rest_at_the_end_is_deleted_and_the_time_after_it_rests_on_the_beat() {
        // A bar of rests only, r:q r:q r:e r:e r:q (in eighths): deleting
        // the first eighth keeps the two quarters and writes beats 3 and 4
        // again as a half rest.
        let mut work: WorkLine = bar_of(&[("r", 2), ("r", 2), ("r", 1), ("r", 1), ("r", 2)]);
        let at: usize = delete(&mut work, NoteRange::one(2), false).unwrap();
        assert_eq!(at, 2);
        assert_eq!(words(&work), expected(&[("r", 2), ("r", 2), ("r", 4)]));
        // Deleting the first rest gives the bar back as one whole rest.
        delete(&mut work, NoteRange::one(0), false).unwrap();
        assert_eq!(words(&work), expected(&[("r", 8)]));
    }

    #[test]
    fn a_quarter_on_a_whole_rest_leaves_rests_on_the_beat() {
        let mut work: WorkLine = rest_line();
        change_length(
            &mut work,
            NoteRange::one(0),
            LengthKey::Value(BaseValue::Quarter),
        )
        .unwrap();
        // In eighths: the quarter, a quarter rest on beat 2, a half rest on
        // beats 3 and 4 (never a dotted half rest).
        assert_eq!(lengths(&work), vec![2, 2, 4]);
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
        // Two half notes: a copy of the first, after it.
        let mut work: WorkLine = bar_of(&[("C", 4), ("D", 4)]);
        let copy: usize = insert_copy(&mut work, 0, false).unwrap();
        assert_eq!(copy, 1);
        assert_eq!(work.over_ticks(0), 2 * QUARTER_TICKS);
    }

    #[test]
    fn a_copy_past_the_lines_first_or_last_bar_is_refused() {
        let mut work: WorkLine = rest_line();
        assert!(insert_copy(&mut work, 0, false).is_err());
        assert!(insert_copy(&mut work, 0, true).is_err());
    }
}
