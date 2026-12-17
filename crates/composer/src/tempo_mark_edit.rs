//! Writing a tempo mark at the start of a bar of the lead line (Song
//! Notation, section 5, "Tempo marks on the lead line"): `tempo 120
//! beats/min`, or a ramp, `tempo 110 ramp_to 130 beats/min 2_bars`. The
//! mark's text is put in, changed or taken out where the bar's elements
//! start; the elements, repeat signs and comments around it stay as
//! composed. Whether the song takes the mark (a ramp past the section's
//! end, a mark inside a ramp) is the song file reader's to say.

use std::ops::Range;

use song_text::line_places::{BarPlace, LinePlaces, bar_layout};
use vocabulary::song::Track;
use vocabulary::tempo::Tempo;
use vocabulary::tempo_mark::{TempoMark, TempoMarkKind};

use crate::composition_edits::{
    beats_per_minute_text, milli_beats_per_minute_of, tempo_words_from_typed,
};
use crate::line_edit::{TextEdit, apply_edits, bars_texts, line_source, parts_of};
use crate::session_music::{Target, lead_track};
use crate::timeline::milli_beats_of;

/// A tempo mark as the musician types it: the tempo from the bar's start,
/// and for a ramp the tempo it reaches and the bars it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypedTempoMark<'a> {
    pub tempo: &'a str,
    pub ramp_to: &'a str,
    pub over_bars: &'a str,
}

/// The mark's words as the song writes them, from what was typed.
///
/// # Errors
///
/// A message saying what to type, when a field is empty that the mark
/// needs, or holds what is not a tempo or a number of bars.
pub fn tempo_mark_words(typed: TypedTempoMark<'_>) -> Result<String, String> {
    let tempo: &str = typed.tempo.trim();
    let ramp_to: &str = typed.ramp_to.trim();
    let over_bars: &str = typed.over_bars.trim();
    if tempo.is_empty() {
        return Err(String::from("Type a tempo, or choose Remove mark"));
    }
    let start_words: String = tempo_words_from_typed(tempo)?;
    match (ramp_to.is_empty(), over_bars.is_empty()) {
        (true, true) => Ok(format!("tempo {start_words}")),
        (false, true) => Err(String::from("Type how many bars the ramp takes in Over")),
        (true, false) => Err(String::from(
            "Type the tempo the ramp reaches in Ramp to, or empty Over",
        )),
        (false, false) => {
            // `112.5 beats/min`: the number alone, the unit once after
            // the second number.
            let start_number: &str = start_words.trim_end_matches(" beats/min");
            let end_words: String = tempo_words_from_typed(ramp_to)?;
            let bar_count: u32 = over_bars
                .parse::<u32>()
                .ok()
                .filter(|count: &u32| *count > 0)
                .ok_or_else(|| {
                    format!("\"{over_bars}\" is not a number of bars. Type 1 or more")
                })?;
            Ok(format!(
                "tempo {start_number} ramp_to {end_words} {bar_count}_bars"
            ))
        }
    }
}

/// The song text with the mark at the start of bar `bar_index` (as
/// played, from 0) of the target section's lead line set to `mark_words`,
/// or taken out when `None`. A bar inside repeat signs is written once,
/// so its mark is on every time through.
///
/// # Errors
///
/// When the song has no lead track or the section has no lead line, or
/// the bar is not in the section.
pub fn write_tempo_mark(
    target: &Target<'_>,
    bar_index: usize,
    mark_words: Option<&str>,
) -> Result<String, String> {
    let lead: &Track = lead_track(target.song)
        .ok_or_else(|| String::from("the song has no lead track to carry tempo marks"))?;
    let written =
        line_source(target.source, target.section.name(), lead.name()).ok_or_else(|| {
            format!(
                "\"{}\" has no lead line. Insert one first (Ins)",
                target.section.name()
            )
        })?;
    let parts = parts_of(target.text, written);
    let layout: LinePlaces = bar_layout(&bars_texts(&parts))?;
    let bar: &BarPlace = layout
        .played_bars
        .get(bar_index)
        .and_then(|written_bar: &usize| layout.bars.get(*written_bar))
        .ok_or_else(|| format!("bar {} is not in the section", bar_index + 1))?;
    let part = &parts[bar.part_index];
    let range: Range<usize> = mark_range(&part.bars, bar);
    if range.is_empty() && mark_words.is_none() {
        return Err(format!("bar {} has no tempo mark", bar_index + 1));
    }
    // The bar's elements start with their own space (`| I:w |`), so the
    // mark goes in with a space before it and none after.
    let new_text: String = mark_words.map_or_else(String::new, |words: &str| format!(" {words}"));
    apply_edits(
        target.text,
        vec![TextEdit {
            text_index: part.text_index,
            range: part.offset + range.start..part.offset + range.end,
            text: new_text,
        }],
    )
}

/// Byte range in the bars text of the bar's mark and the space before it:
/// empty, where the elements start, when the bar has none. The reader puts
/// the mark between any repeat sign and the elements (`|%2 tempo 90
/// beats/min I:w |`).
fn mark_range(bars: &str, bar: &BarPlace) -> Range<usize> {
    let before_elements: &str = &bars[bar.between_barlines.start..bar.content.start];
    match before_elements.find("tempo") {
        Some(at) => {
            let start: usize = bar.between_barlines.start + before_elements[..at].trim_end().len();
            start..bar.content.start
        }
        None => bar.content.start..bar.content.start,
    }
}

/// The mark the musician sees for a bar: the numbers to put in the
/// dialog's fields, in beats per minute of the section's beat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoMarkFields {
    pub tempo: String,
    pub ramp_to: String,
    pub over_bars: String,
}

/// The fields for the mark the section's lead line has at bar `bar_index`
/// (as played), if it has one there.
#[must_use]
pub fn tempo_mark_fields(target: &Target<'_>, bar_index: usize) -> Option<TempoMarkFields> {
    let mark: &TempoMark = target
        .section
        .tempo_marks()
        .iter()
        .find(|mark: &&TempoMark| usize::try_from(mark.bar_index()).ok() == Some(bar_index))?;
    let text =
        |tempo: Tempo| -> String { beats_per_minute_text(milli_beats_of(target.section, tempo)) };
    Some(match mark.kind() {
        TempoMarkKind::Step { tempo } => TempoMarkFields {
            tempo: text(tempo),
            ramp_to: String::new(),
            over_bars: String::new(),
        },
        TempoMarkKind::Ramp {
            start,
            end,
            bar_count,
        } => TempoMarkFields {
            tempo: text(start),
            ramp_to: text(end),
            over_bars: bar_count.to_string(),
        },
    })
}

/// The last mark at or before bar `bar_index` (as played): the one whose
/// tempo the bar plays.
fn mark_in_force<'a>(target: &Target<'a>, bar_index: usize) -> Option<&'a TempoMark> {
    target
        .section
        .tempo_marks()
        .iter()
        .rev()
        .find(|mark: &&TempoMark| {
            usize::try_from(mark.bar_index()).is_ok_and(|mark_bar: usize| mark_bar <= bar_index)
        })
}

/// The bar (as played) of the mark that covers bar `bar_index`: its own
/// mark, or the ramp it is inside. A step covers only its own bar; a bar
/// after it may take a mark of its own.
#[must_use]
pub fn covering_mark_bar(target: &Target<'_>, bar_index: usize) -> Option<usize> {
    let mark: &TempoMark = mark_in_force(target, bar_index)?;
    let mark_bar: usize = usize::try_from(mark.bar_index()).ok()?;
    let end_bar: usize = usize::try_from(mark.end_bar_index()).ok()?;
    (bar_index < end_bar).then_some(mark_bar)
}

/// The tempo in effect at bar `bar_index` (as played), for the dialog's
/// lighter grey line: the ramp it is inside, the mark it follows, or where
/// none is, `first_bar_milli_beats_per_minute`, the tempo the view starts
/// the section at.
#[must_use]
pub fn tempo_in_effect(
    target: &Target<'_>,
    bar_index: usize,
    first_bar_milli_beats_per_minute: u64,
) -> String {
    let text =
        |tempo: Tempo| -> String { beats_per_minute_text(milli_beats_of(target.section, tempo)) };
    let Some(mark) = mark_in_force(target, bar_index) else {
        return format!(
            "{} beats/min from the section's start",
            beats_per_minute_text(first_bar_milli_beats_per_minute)
        );
    };
    let mark_bar_number: u32 = mark.bar_index() + 1;
    match mark.kind() {
        TempoMarkKind::Step { tempo } => {
            format!("{} beats/min from bar {mark_bar_number}", text(tempo))
        }
        TempoMarkKind::Ramp {
            start,
            end,
            bar_count,
        } => {
            let last_bar_number: u32 = mark.bar_index() + bar_count;
            if usize::try_from(mark.end_bar_index()).is_ok_and(|end_bar: usize| bar_index < end_bar)
            {
                format!(
                    "ramp from {} to {} beats/min over bars {mark_bar_number} to \
                     {last_bar_number}",
                    text(start),
                    text(end)
                )
            } else {
                format!(
                    "{} beats/min, reached by the ramp over bars {mark_bar_number} to \
                     {last_bar_number}",
                    text(end)
                )
            }
        }
    }
}

/// A tempo number in a field moved by `delta_milli_beats_per_minute`
/// (+ and − in the dialog), never below 1 beat/min; unchanged when the
/// field does not hold a tempo.
#[must_use]
pub fn step_tempo_text(text: &str, delta_milli_beats_per_minute: i64) -> String {
    /// The slowest tempo + and − reach: 1 beat/min, in milli-beats/min.
    const SLOWEST_MILLI_BEATS_PER_MINUTE: i64 = 1000;
    let Some(now) = tempo_words_from_typed(text)
        .ok()
        .and_then(|words: String| milli_beats_per_minute_of(&words))
        .and_then(|milli: u64| i64::try_from(milli).ok())
    else {
        return text.to_string();
    };
    let next: i64 = (now + delta_milli_beats_per_minute).max(SLOWEST_MILLI_BEATS_PER_MINUTE);
    u64::try_from(next).map_or_else(|_| text.to_string(), beats_per_minute_text)
}
