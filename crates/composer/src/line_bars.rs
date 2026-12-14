//! A section's line as bars the editor can change, and the harmony a line
//! holds: which chord (or note) is in effect from where in each bar. Both
//! come from the song as read, so they hold exactly what the text says.

use vocabulary::bar_meters::BarMeters;
use vocabulary::rhythm_pattern::{ElementKind, ElementMarks};
use vocabulary::roman_chord::VoicedChord;
use vocabulary::song::{ElementContents, Line, LineElement};
use vocabulary::time_signature::TimeSignature;

use crate::bar_fill::rests_in_bar;
use crate::line_text::{WrittenBar, WrittenElement, WrittenSound};

/// The line's elements, bar by bar. Elements never cross a barline (the
/// song file refuses it), so each element belongs to the bar it starts in.
#[must_use]
pub fn written_bars_of_line(line: &Line, bar_meters: &BarMeters) -> Vec<WrittenBar> {
    let bar_count: usize = usize::try_from(line.bar_count()).unwrap_or(0);
    let mut bars: Vec<WrittenBar> = vec![WrittenBar::default(); bar_count];
    for line_element in line.elements() {
        let (bar_index, _): (usize, u64) =
            bar_meters.bar_at(line_element.element().start().ticks());
        if let Some(bar) = bars.get_mut(bar_index) {
            bar.elements.push(written_element(line_element));
        }
    }
    bars
}

/// One element as the editor writes it: what it plays, its length, marks,
/// tie and octave annotation.
#[must_use]
pub fn written_element(line_element: &LineElement) -> WrittenElement {
    let sound: WrittenSound = match (line_element.element().kind(), line_element.contents()) {
        (ElementKind::Rest, _) => WrittenSound::Rest,
        (ElementKind::Sounding, None) => WrittenSound::FromSource,
        (ElementKind::Sounding, Some(contents)) => WrittenSound::Plays(contents.clone()),
    };
    WrittenElement {
        sound,
        length_ticks: line_element.element().length().ticks(),
        marks: line_element.element().marks(),
        tied_to_next: line_element.element().tied_to_next(),
        octave_shift_octaves: line_element.octave_shift_octaves(),
    }
}

/// An empty bar of `meter`: one rest when the bar is one value (a whole rest
/// in 4/4, a dotted half in 3/4), else the longest values in turn
/// (`bar_fill`; 5/4 is a whole rest and a quarter).
///
/// # Errors
///
/// When the bar cannot be written with rests on the beat, which no meter of
/// the notation gives.
pub fn rest_bar(meter: TimeSignature) -> Result<WrittenBar, String> {
    let elements: Vec<WrittenElement> = rests_in_bar(meter, 0, meter.bar_length().ticks())?
        .into_iter()
        .map(|length_ticks: u64| WrittenElement {
            sound: WrittenSound::Rest,
            length_ticks,
            marks: ElementMarks::NONE,
            tied_to_next: false,
            octave_shift_octaves: 0,
        })
        .collect();
    Ok(WrittenBar { elements })
}

/// What is in effect from a place in a bar: a chord, or notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedContents {
    /// Ticks from the start of the bar.
    pub offset_ticks: u64,
    pub contents: ElementContents,
}

/// The harmony of one bar: what is in effect at its start, then each
/// change, in order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BarHarmony {
    pub changes: Vec<PlacedContents>,
}

impl BarHarmony {
    /// What is in effect `offset_ticks` into the bar.
    #[must_use]
    pub fn at(&self, offset_ticks: u64) -> Option<&ElementContents> {
        self.changes
            .iter()
            .rev()
            .find(|change: &&PlacedContents| change.offset_ticks <= offset_ticks)
            .or_else(|| self.changes.first())
            .map(|change: &PlacedContents| &change.contents)
    }
}

/// The harmony of a line that writes its own contents (a coupled line, or a
/// sample source): each bar starts with what is in effect at its start,
/// carried from the bar before when the bar writes nothing new there.
#[must_use]
pub fn harmony_of_line(line: &Line, bar_meters: &BarMeters) -> Vec<BarHarmony> {
    let bar_count: usize = usize::try_from(line.bar_count()).unwrap_or(0);
    let mut bars: Vec<BarHarmony> = vec![BarHarmony::default(); bar_count];
    let mut in_effect: Option<ElementContents> = None;
    for line_element in line.elements() {
        let (bar_index, offset_ticks): (usize, u64) =
            bar_meters.bar_at(line_element.element().start().ticks());
        let Some(bar) = bars.get_mut(bar_index) else {
            continue;
        };
        if bar.changes.is_empty()
            && offset_ticks > 0
            && let Some(carried) = &in_effect
        {
            bar.changes.push(PlacedContents {
                offset_ticks: 0,
                contents: carried.clone(),
            });
        }
        let Some(contents) = line_element.contents() else {
            continue;
        };
        if line_element.element().kind() == ElementKind::Rest {
            continue;
        }
        if in_effect.as_ref() != Some(contents) || bar.changes.is_empty() {
            bar.changes.push(PlacedContents {
                offset_ticks,
                contents: contents.clone(),
            });
            in_effect = Some(contents.clone());
        }
    }
    // A bar of rests only: the harmony before it carries through.
    let mut carried: Option<ElementContents> = None;
    for bar in &mut bars {
        if bar.changes.is_empty() {
            if let Some(contents) = &carried {
                bar.changes.push(PlacedContents {
                    offset_ticks: 0,
                    contents: contents.clone(),
                });
            }
        } else if let Some(last) = bar.changes.last() {
            carried = Some(last.contents.clone());
        }
    }
    bars
}

/// The harmony of a progression's bars laid over `bar_count` bars: the
/// progression repeats from its first bar to fill them, and the chords of a
/// bar share it evenly (Song Notation, section 7).
#[must_use]
pub fn harmony_of_progression(
    progression_bars: &[Vec<vocabulary::roman_chord::RomanChord>],
    bar_meters: &BarMeters,
    first_bar_index: usize,
    bar_count: usize,
) -> Vec<BarHarmony> {
    let mut bars: Vec<BarHarmony> = Vec::with_capacity(bar_count);
    for offset in 0..bar_count {
        let Some(chords) = progression_bars.get(offset % progression_bars.len().max(1)) else {
            bars.push(BarHarmony::default());
            continue;
        };
        let bar_length_ticks: u64 = bar_meters.bar_length_ticks(first_bar_index + offset);
        let share_count: u64 = u64::try_from(chords.len()).unwrap_or(1).max(1);
        let changes: Vec<PlacedContents> = chords
            .iter()
            .enumerate()
            .map(|(index, chord)| PlacedContents {
                // bar ticks × index ÷ chords: each chord's share of the bar.
                offset_ticks: bar_length_ticks * u64::try_from(index).unwrap_or(0) / share_count,
                contents: ElementContents::Chord(VoicedChord::plain(*chord)),
            })
            .collect();
        bars.push(BarHarmony { changes });
    }
    bars
}

#[cfg(test)]
mod tests {
    use super::*;
    use vocabulary::ticks::TICKS_PER_QUARTER_NOTE;

    const QUARTER_TICKS: u64 = TICKS_PER_QUARTER_NOTE;

    #[test]
    fn rest_bars_fill_the_meter_on_its_beats() {
        let lengths = |upper: u8, lower: u8| -> Vec<u64> {
            rest_bar(TimeSignature::new(upper, lower).unwrap())
                .unwrap()
                .elements
                .iter()
                .map(|element| element.length_ticks)
                .collect()
        };
        // 5/4 is no single value: a whole rest and a quarter.
        assert_eq!(lengths(5, 4), vec![4 * QUARTER_TICKS, QUARTER_TICKS]);
        // 3/4 and 4/4 are one rest each.
        assert_eq!(lengths(3, 4), vec![3 * QUARTER_TICKS]);
        assert_eq!(lengths(4, 4), vec![4 * QUARTER_TICKS]);
    }
}
