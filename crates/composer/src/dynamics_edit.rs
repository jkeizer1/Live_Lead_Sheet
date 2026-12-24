//! Writing one bar of a track's dynamics line (Song Notation, section 5,
//! "Dynamics, in rhythm notation"), as B Y in the Section Editor chooses
//! it: a level at the bar's start, then holding or a crescendo or
//! diminuendo through the bar to a level at its end. The bar's text is
//! replaced between its barlines; the repeat signs and comments around it
//! stay as composed. A track with no dynamics line in the section gets one,
//! a stretch with no change (`r`) in every other bar. Whether the song
//! takes the bar (a crescendo with no level after it, say) is the song file
//! reader's to say.

use std::ops::Range;

use song_text::line_places::{BarPlace, LinePlaces, bar_layout};
use vocabulary::dynamics::{DynamicLevel, DynamicMark};
use vocabulary::time_signature::TimeSignature;

use crate::line_edit::{
    PartInText, TextEdit, apply_edits, bars_texts, element_text, line_source, parts_of, rests,
};
use crate::line_text::NoteSpelling;
use crate::session_music::Target;
use crate::song_source::LineSource;
use crate::timeline::DynamicView;

/// The levels, softest first, as the dialog offers them.
pub const LEVELS: [DynamicLevel; 6] = [
    DynamicLevel::Pianissimo,
    DynamicLevel::Piano,
    DynamicLevel::MezzoPiano,
    DynamicLevel::MezzoForte,
    DynamicLevel::Forte,
    DynamicLevel::Fortissimo,
];

/// What happens through the bar after its first level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicsRamp {
    Hold,
    Crescendo,
    Diminuendo,
}

impl DynamicsRamp {
    pub const ALL: [DynamicsRamp; 3] = [
        DynamicsRamp::Hold,
        DynamicsRamp::Crescendo,
        DynamicsRamp::Diminuendo,
    ];

    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            DynamicsRamp::Hold => "hold",
            DynamicsRamp::Crescendo => "crescendo",
            DynamicsRamp::Diminuendo => "diminuendo",
        }
    }
}

/// One bar's dynamics as the dialog sets them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarDynamics {
    /// The level at the bar's start; `None` for none.
    pub start: Option<DynamicLevel>,
    pub ramp: DynamicsRamp,
    /// The level a crescendo or diminuendo reaches on the last beat of the
    /// last bar it covers; `None` when it reaches the next level written
    /// instead.
    pub end: Option<DynamicLevel>,
    /// The bars a crescendo or diminuendo covers, this one the first; 1
    /// for this bar alone, and always 1 for a level that holds.
    pub over_bars: usize,
}

impl BarDynamics {
    /// Nothing written: the bar is a stretch with no change.
    pub const NONE: BarDynamics = BarDynamics {
        start: None,
        ramp: DynamicsRamp::Hold,
        end: None,
        over_bars: 1,
    };

    /// The bars the choice writes, the selected one first: 1, or for a
    /// crescendo or diminuendo the bars it covers.
    #[must_use]
    pub fn bar_count(self) -> usize {
        if self.ramp == DynamicsRamp::Hold {
            1
        } else {
            self.over_bars.max(1)
        }
    }

    /// The words of each bar the choice writes, given each one's meter
    /// (`meters`, `bar_count` of them). Over several bars a crescendo is
    /// written in the first (`p <`), the bars after it are stretches with
    /// no change, and the level it reaches stands on the last bar's last
    /// beat (`r:h r:q f:q` in 4/4), so it plays as one crescendo to there.
    ///
    /// # Errors
    ///
    /// When `meters` does not give every bar, or a bar cannot be filled
    /// with rests on the beat.
    pub fn bars_words(self, meters: &[TimeSignature]) -> Result<Vec<String>, String> {
        let (first, rest): (&TimeSignature, &[TimeSignature]) = meters
            .split_first()
            .ok_or_else(|| String::from("no bar to write"))?;
        if self.bar_count() == 1 {
            return Ok(vec![self.words(*first)?]);
        }
        let Some((last, between)) = rest.split_last() else {
            return Err(String::from(
                "the bars the crescendo covers are not in the section",
            ));
        };
        let mut words: Vec<String> = vec![
            BarDynamics {
                end: None,
                over_bars: 1,
                ..self
            }
            .words(*first)?,
        ];
        for meter in between {
            words.push(rest_words(*meter)?.join(" "));
        }
        words.push(match self.end {
            Some(level) => level_on_last_beat(*last, level)?,
            None => rest_words(*last)?.join(" "),
        });
        Ok(words)
    }

    /// The bar's marks as the dialog can show them: a level at the bar's
    /// start, then nothing or a crescendo or diminuendo with or without a
    /// level after it. `None` for any other bar, such as a level in the
    /// middle of the bar.
    #[must_use]
    pub fn of_marks(marks: &[DynamicView]) -> Option<BarDynamics> {
        let ramp_of = |mark: DynamicMark| -> Option<DynamicsRamp> {
            match mark {
                DynamicMark::Crescendo => Some(DynamicsRamp::Crescendo),
                DynamicMark::Diminuendo => Some(DynamicsRamp::Diminuendo),
                DynamicMark::Level(_) => None,
            }
        };
        let level_of = |mark: DynamicMark| -> Option<DynamicLevel> {
            match mark {
                DynamicMark::Level(level) => Some(level),
                DynamicMark::Crescendo | DynamicMark::Diminuendo => None,
            }
        };
        let kinds: Vec<DynamicMark> = marks.iter().map(|view| view.mark).collect();
        if marks.first().is_some_and(|first| first.offset_ticks != 0) {
            return None;
        }
        let in_bar = |start: Option<DynamicLevel>,
                      ramp: DynamicsRamp,
                      end: Option<DynamicLevel>|
         -> BarDynamics {
            BarDynamics {
                start,
                ramp,
                end,
                over_bars: 1,
            }
        };
        match kinds.as_slice() {
            [] => Some(BarDynamics::NONE),
            [DynamicMark::Level(start)] => Some(in_bar(Some(*start), DynamicsRamp::Hold, None)),
            [ramp] => ramp_of(*ramp).map(|ramp: DynamicsRamp| in_bar(None, ramp, None)),
            [DynamicMark::Level(start), ramp] => {
                ramp_of(*ramp).map(|ramp: DynamicsRamp| in_bar(Some(*start), ramp, None))
            }
            [ramp, end] => match (ramp_of(*ramp), level_of(*end)) {
                (Some(ramp), Some(end)) => Some(in_bar(None, ramp, Some(end))),
                _ => None,
            },
            [DynamicMark::Level(start), ramp, end] => match (ramp_of(*ramp), level_of(*end)) {
                (Some(ramp), Some(end)) => Some(in_bar(Some(*start), ramp, Some(end))),
                _ => None,
            },
            _ => None,
        }
    }

    /// A crescendo or diminuendo with no level after it in its bar, seen
    /// with the bars after it (`after[n]` is the nth bar after it): when
    /// stretches with no change follow and then a bar whose only mark is a
    /// level on its last beat, the dialog wrote it over those bars, and it
    /// shows it so. Otherwise it is shown as it is.
    #[must_use]
    pub fn over_bars_of(self, after: &[&[DynamicView]], bar_lengths_ticks: &[u64]) -> BarDynamics {
        if self.ramp == DynamicsRamp::Hold || self.end.is_some() {
            return self;
        }
        for (index, marks) in after.iter().enumerate() {
            match marks {
                [] => {}
                [only] => {
                    let last_beat: bool =
                        bar_lengths_ticks.get(index).is_some_and(|length: &u64| {
                            only.offset_ticks > 0
                                && only.offset_ticks + only.length_ticks == *length
                        });
                    return match only.mark {
                        DynamicMark::Level(level) if last_beat => BarDynamics {
                            end: Some(level),
                            over_bars: index + 2,
                            ..self
                        },
                        _ => self,
                    };
                }
                _ => return self,
            }
        }
        self
    }

    /// The bar's words, between its barlines: `mf:w`, `p < f`, `< f`, or
    /// `r:w` for nothing. A level that holds takes the bar's first length
    /// of rests on the beat, and rests fill the rest.
    ///
    /// # Errors
    ///
    /// When the bar cannot be filled with rests on the beat.
    pub fn words(self, meter: TimeSignature) -> Result<String, String> {
        let sign = |ramp: DynamicsRamp| -> &'static str {
            match ramp {
                DynamicsRamp::Crescendo => "<",
                DynamicsRamp::Diminuendo => ">",
                DynamicsRamp::Hold => "",
            }
        };
        if self.ramp != DynamicsRamp::Hold {
            let words: Vec<&str> = [
                self.start.map(DynamicLevel::text),
                Some(sign(self.ramp)),
                self.end.map(DynamicLevel::text),
            ]
            .into_iter()
            .flatten()
            .collect();
            return Ok(words.join(" "));
        }
        let mut words: Vec<String> = rest_words(meter)?;
        if let (Some(level), Some(first)) = (self.start, words.first_mut()) {
            // `r:h.` becomes `mf:h.`: the level holds for that length.
            *first = format!("{}{}", level.text(), first.trim_start_matches('r'));
        }
        Ok(words.join(" "))
    }
}

/// A bar of rests in `meter`, as words on the beat: `r:w`, or `r:h. r:h`.
pub(crate) fn rest_words(meter: TimeSignature) -> Result<Vec<String>, String> {
    rests_words(meter, 0, meter.bar_length().ticks())
}

/// Rests from `from_ticks` to `to_ticks` of a bar of `meter`, as words.
fn rests_words(
    meter: TimeSignature,
    from_ticks: u64,
    to_ticks: u64,
) -> Result<Vec<String>, String> {
    rests(meter, from_ticks, to_ticks, 0)?
        .iter()
        .map(|rest| element_text(&rest.written, NoteSpelling::NoteNames))
        .collect()
}

/// A bar with `level` on its last beat and stretches before it:
/// `r:h r:q f:q` in 4/4 (rests on the beat), `r:q. f:q.` in 6/8.
fn level_on_last_beat(meter: TimeSignature, level: DynamicLevel) -> Result<String, String> {
    let bar_ticks: u64 = meter.bar_length().ticks();
    let last_beat_ticks: u64 = bar_ticks.saturating_sub(meter.beat_length().ticks());
    let mut words: Vec<String> = rests_words(meter, 0, last_beat_ticks)?;
    let mut on_beat: Vec<String> = rests_words(meter, last_beat_ticks, bar_ticks)?;
    if let Some(first) = on_beat.first_mut() {
        // `r:q` becomes `f:q`: the level starts on the beat.
        *first = format!("{}{}", level.text(), first.trim_start_matches('r'));
    }
    words.extend(on_beat);
    Ok(words.join(" "))
}

/// The section's dynamics line for the target's track, as written.
fn dynamics_source<'a>(target: &'a Target<'_>) -> Option<&'a LineSource> {
    target
        .source
        .section(target.section.name())?
        .lines
        .iter()
        .find(|line: &&LineSource| line.track_name == target.track.name() && line.dynamics)
}

/// The written bar of `layout` played as bar `bar_index` (from 0).
fn written_bar(layout: &LinePlaces, bar_index: usize) -> Result<&BarPlace, String> {
    layout
        .played_bars
        .get(bar_index)
        .and_then(|written: &usize| layout.bars.get(*written))
        .ok_or_else(|| format!("bar {} is not in the section", bar_index + 1))
}

/// The bar's dynamics as written between its barlines (`r:h p:h`), for a
/// bar the dialog cannot show as choices. `None` when the track has no
/// dynamics line.
#[must_use]
pub fn bar_dynamics_text(target: &Target<'_>, bar_index: usize) -> Option<String> {
    let written: &LineSource = dynamics_source(target)?;
    let parts: Vec<PartInText> = parts_of(target.text, written);
    let layout: LinePlaces = bar_layout(&bars_texts(&parts)).ok()?;
    let bar: &BarPlace = written_bar(&layout, bar_index).ok()?;
    let part: &PartInText = parts.get(bar.part_index)?;
    Some(part.bars.get(bar.content.clone())?.trim().to_string())
}

/// The written bars that bars `first_bar` onward (as played, from 0) are,
/// one for each of `count`.
///
/// # Errors
///
/// When a bar is not in the section, or two of them are one written bar,
/// as the same bar inside repeat signs played twice.
fn written_bars_of(
    layout: &LinePlaces,
    first_bar: usize,
    count: usize,
) -> Result<Vec<usize>, String> {
    let mut written: Vec<usize> = Vec::with_capacity(count);
    for bar_index in first_bar..first_bar + count {
        let bar: usize = *layout
            .played_bars
            .get(bar_index)
            .ok_or_else(|| format!("bar {} is not in the section", bar_index + 1))?;
        if written.contains(&bar) {
            return Err(format!(
                "bar {} is a repeated bar already covered; end the crescendo or diminuendo \
                 before the repeat plays again",
                bar_index + 1
            ));
        }
        written.push(bar);
    }
    Ok(written)
}

/// The song text with bars `first_bar` onward (as played, from 0) of the
/// target track's dynamics line set to `words`, one entry per bar. A track
/// with no dynamics line in the section gets one under its other lines. A
/// bar inside repeat signs is written once, so it is the same on every time
/// through.
///
/// # Errors
///
/// When the track has no line of its own in the section to copy its bars
/// from, a bar is not in the section, or the bars meet a repeated bar
/// twice.
pub fn write_bars_dynamics(
    target: &Target<'_>,
    first_bar: usize,
    words: &[String],
) -> Result<String, String> {
    match dynamics_source(target) {
        Some(written) => {
            let parts: Vec<PartInText> = parts_of(target.text, written);
            let layout: LinePlaces = bar_layout(&bars_texts(&parts))?;
            let written_bars: Vec<usize> = written_bars_of(&layout, first_bar, words.len())?;
            let mut edits: Vec<TextEdit> = Vec::with_capacity(words.len());
            for (written_bar, bar_words) in written_bars.into_iter().zip(words) {
                let bar: &BarPlace = &layout.bars[written_bar];
                let part: &PartInText = parts
                    .get(bar.part_index)
                    .ok_or_else(|| format!("written bar {} is not in the line", written_bar + 1))?;
                edits.push(TextEdit {
                    text_index: part.text_index,
                    range: part.offset + bar.content.start..part.offset + bar.content.end,
                    text: format!(" {bar_words} "),
                });
            }
            apply_edits(target.text, edits)
        }
        None => new_line_like_voice(
            target,
            first_bar,
            words,
            &format!("line \"{}\"  dynamics", target.track.name()),
            Some(target.track.name()),
        ),
    }
}

/// The text with a new line headed `head` (`line "Bass"  dynamics`,
/// `line "Keys"  cue_line 2`): the bars and repeat signs of the target track's first
/// line, a rest in every bar. It goes under the lines of track `under` in
/// the section, or under the section's last line.
///
/// # Errors
///
/// When the target track has no line of its own in the section to copy its
/// bars from.
pub fn rest_line_like_voice(
    target: &Target<'_>,
    head: &str,
    under: Option<&str>,
) -> Result<String, String> {
    new_line_like_voice(target, 0, &[], head, under)
}

/// The text with a new line headed `head`: the bars and repeat signs of the
/// target track's first line, each bar a rest (on a dynamics line, a
/// stretch with no change) but bars `first_bar` onward, which hold `words`.
/// It goes under the lines of track `under` in the section, or under the
/// section's last line.
fn new_line_like_voice(
    target: &Target<'_>,
    first_bar: usize,
    words: &[String],
    head: &str,
    under: Option<&str>,
) -> Result<String, String> {
    let track_name: &str = target.track.name();
    let section_name: &str = target.section.name();
    let voice: &LineSource = line_source(target.source, section_name, track_name)
        .ok_or_else(|| format!("\"{track_name}\" has no line in \"{section_name}\""))?;
    let parts: Vec<PartInText> = parts_of(target.text, voice);
    let layout: LinePlaces = bar_layout(&bars_texts(&parts))?;
    let chosen: Vec<usize> = written_bars_of(&layout, first_bar, words.len())?;
    // Each written bar's new words: its meter is the meter where it is
    // first played.
    let bar_words: Vec<String> = (0..layout.bars.len())
        .map(|written: usize| -> Result<String, String> {
            if let Some(place) = chosen.iter().position(|bar: &usize| *bar == written) {
                return Ok(words[place].clone());
            }
            let played: usize = layout
                .played_bars
                .iter()
                .position(|bar: &usize| *bar == written)
                .ok_or_else(|| format!("written bar {} is never played", written + 1))?;
            Ok(rest_words(target.section.bar_meters().meter_of_bar(played))?.join(" "))
        })
        .collect::<Result<_, String>>()?;
    // The voice line's bars text with each bar's elements replaced, from
    // the last bar back so each range still holds.
    let mut part_texts: Vec<String> = parts.iter().map(|part| part.bars.clone()).collect();
    for (written, bar) in layout.bars.iter().enumerate().rev() {
        let range: Range<usize> = bar.content.clone();
        if let Some(text) = part_texts.get_mut(bar.part_index) {
            text.replace_range(range, &format!(" {} ", bar_words[written]));
        }
    }
    // One text line: each later part's opening barline is the one before.
    let bars: String = part_texts
        .iter()
        .enumerate()
        .map(|(index, text)| {
            if index == 0 {
                text.clone()
            } else {
                text.trim_start_matches('|').to_string()
            }
        })
        .collect::<String>();
    let text_lines: Vec<&str> = target.text.split('\n').collect();
    let indent: String = text_lines
        .get(voice.first_index)
        .map(|line: &&str| {
            line.chars()
                .take_while(|character: &char| character.is_whitespace())
                .collect()
        })
        .unwrap_or_default();
    // Under the lines of track `under` in the section, or its last line.
    let after: usize = target
        .source
        .section(section_name)
        .and_then(|section| {
            section
                .lines
                .iter()
                .filter(|line: &&LineSource| under.is_none_or(|name| line.track_name == name))
                .map(|line: &LineSource| line.last_index)
                .max()
        })
        .unwrap_or(voice.last_index);
    let new_line: String = format!("{indent}{head}  {}", bars.trim_end());
    let mut lines: Vec<String> = text_lines
        .iter()
        .map(|line: &&str| (*line).to_string())
        .collect();
    lines.insert((after + 1).min(lines.len()), new_line);
    Ok(lines.join("\n"))
}

/// What is in force where bar `bar_index` starts, from the marks of the
/// bars before it (`bars[n]` holds bar n's marks), for the dialog's grey
/// line.
#[must_use]
pub fn dynamics_in_effect(bars: &[Vec<DynamicView>], bar_index: usize) -> String {
    for (index, marks) in bars.iter().enumerate().take(bar_index).rev() {
        if let Some(last) = marks.last() {
            let bar_number: usize = index + 1;
            return match last.mark {
                DynamicMark::Level(level) => format!("{} from bar {bar_number}", level.text()),
                DynamicMark::Crescendo => format!("a crescendo from bar {bar_number}"),
                DynamicMark::Diminuendo => format!("a diminuendo from bar {bar_number}"),
            };
        }
    }
    String::from("mf, the normal level: no level is written before")
}
