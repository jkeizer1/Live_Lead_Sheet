//! Changing the meter from a bar with B M (Meter Change Heuristic): the
//! meter mark is written on the lead line, or the section's `meter` when
//! the bar is the section's first, and every line's bars whose length
//! changes are fitted to their new meter as a best guess the musician then
//! edits. Each bar is fitted on its own; notes never move across a barline.

use std::ops::Range;

use note_spelling::note_value::NoteValue;
use song_text::line_places::{BarPlace, LinePlaces, bar_layout};
use song_text::meter_mark_text::{lead_bar_meters, meter_mark_length};
use song_text::song_line::BarsText;
use vocabulary::bar_meters::BarMeters;
use vocabulary::song::{
    ElementContents, Line, LineRole, Section, Song, Track, TrackKind, VoiceLayerNumber,
};
use vocabulary::time_signature::{MeterSign, TimeSignature};

use vocabulary::dynamics::DynamicMark;

use crate::bar_fill::rests_in_bar;
use crate::composition_edits::{WrittenMeter, meter_words};
use crate::dynamics_edit::BarDynamics;
use crate::edits::set_section_setting;
use crate::line_edit::{PartInText, TextEdit, WorkLine, apply_edits, bars_texts, parts_of};
use crate::line_text::{
    NoteSpelling, WrittenBar, WrittenElement, WrittenSound, bar_text_in_place, value_text,
};
use crate::session_music::{Target, spelling_for};
use crate::song_source::{LineSource, SectionSource, SongSource};
use crate::timeline::DynamicView;

/// One meter, or a pattern of meters the bars take in turn, as B M writes
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeterPattern {
    /// Never empty.
    pub meters: Vec<TimeSignature>,
    /// C or ¢ for a single 4/4 or 2/2; a pattern is written in numbers.
    pub sign: MeterSign,
}

impl MeterPattern {
    /// As written after `meter`: `3/4`, `C`, `4/4 3/4`.
    #[must_use]
    pub fn words(&self) -> String {
        match (self.meters.as_slice(), self.sign) {
            ([meter], sign) => WrittenMeter {
                meter: *meter,
                sign,
            }
            .words(),
            (meters, _) => meters
                .iter()
                .map(|meter: &TimeSignature| meter_words(*meter))
                .collect::<Vec<String>>()
                .join(" "),
        }
    }

    /// As the dialog and messages show it: `5/4`, `C`, `4/4 3/4`.
    #[must_use]
    pub fn label(&self) -> String {
        match (self.meters.as_slice(), self.sign) {
            ([meter], sign) => meter_label(WrittenMeter {
                meter: *meter,
                sign,
            }),
            _ => self.words(),
        }
    }
}

/// What B M does at a bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeterChange {
    /// The meter, or pattern, from the bar on.
    Set(MeterPattern),
    /// The bar's meter mark taken off.
    Remove,
}

/// The song text after a meter change, and the bars (as played, counted
/// from 1) whose notes were fitted to their new meter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeterChanged {
    pub text: String,
    pub fitted_bars: Vec<usize>,
}

/// How a line's bars are fitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineFit {
    /// The lead's line: its last chord is held into new beats.
    Lead,
    /// A dynamics or cue line: a mark past the new end moves to the last
    /// beat.
    Marks,
    /// Any other line: rests fill new beats.
    Plain,
}

/// The text with `change` made at bar `played_bar` (as played, from 0) of
/// the target's section, and every line fitted (Meter Change Heuristic).
///
/// # Errors
///
/// When the section has no lead line, the bar is not in it, a meter mark
/// to remove is not there, or a fitted bar cannot be written.
pub fn change_meter(
    target: &Target<'_>,
    played_bar: usize,
    change: MeterChange,
) -> Result<MeterChanged, String> {
    let section: &Section = target.section;
    let section_name: &str = section.name();
    let lead_name: String = lead_track(target.song)?.name().to_string();
    let lead: &LineSource = voice_line(target.source, section_name, &lead_name).ok_or_else(|| {
        format!("\"{section_name}\" has no line for the lead, \"{lead_name}\", to write the meter on")
    })?;
    let parts: Vec<PartInText> = parts_of(target.text, lead);
    let layout: LinePlaces = bar_layout(&bars_texts(&parts))?;
    let written_bar: usize = *layout
        .played_bars
        .get(played_bar)
        .ok_or_else(|| format!("bar {} is not in the section", played_bar + 1))?;
    let old_meters: &BarMeters = section.bar_meters();
    // The section's meter as written (`4/4`, `C`, `4/4 3/4`).
    let old_section_words: String = target
        .source
        .section(section_name)
        .and_then(|written: &SectionSource| written.meter_words.clone())
        .ok_or_else(|| format!("\"{section_name}\" writes no meter"))?;
    // The last bar of the section, or of the repeat the bar is in: after a
    // repeat that starts at bar 1, the meter before the change comes back.
    let reach_end: usize = layout
        .bars
        .get(written_bar)
        .and_then(|bar: &BarPlace| bar.repeat_group)
        .and_then(|group: usize| layout.groups.get(group))
        .map_or(layout.bars.len() - 1, |group| group.last_bar);
    let mut edits: Vec<TextEdit> = Vec::new();
    let mut new_section_meter: Option<MeterPattern> = None;
    match change {
        MeterChange::Remove => {
            if written_bar == 0 {
                return Err(String::from(
                    "bar 1 has the section's meter, not a mark. Choose a meter instead",
                ));
            }
            let mark: Range<usize> = mark_range(&parts, &layout, written_bar)
                .ok_or_else(|| format!("bar {} has no meter mark to remove", played_bar + 1))?;
            edits.push(text_edit(&parts, &layout, written_bar, mark, String::new()));
        }
        MeterChange::Set(meter) => {
            let words: String = format!(" meter {}", meter.words());
            if written_bar == 0 {
                new_section_meter = Some(meter.clone());
                // Bars after a repeat that starts at bar 1 go back to the
                // meter in force before the change.
                if reach_end + 1 < layout.bars.len()
                    && layout.bars[0].repeat_group.is_some()
                    && mark_range(&parts, &layout, reach_end + 1).is_none()
                {
                    let at: usize = layout.bars[reach_end + 1].marks.start;
                    edits.push(text_edit(
                        &parts,
                        &layout,
                        reach_end + 1,
                        at..at,
                        format!(" meter {old_section_words}"),
                    ));
                }
            } else {
                let range: Range<usize> =
                    mark_range(&parts, &layout, written_bar).unwrap_or_else(|| {
                        let at: usize = layout.bars[written_bar].marks.start;
                        at..at
                    });
                edits.push(text_edit(&parts, &layout, written_bar, range, words));
            }
            // Later marks stay: the new meter holds only to the next mark
            // (Song Notation, "Meter marks on the lead line").
        }
    }
    let mut text: String = apply_edits(target.text, edits)?;
    if let Some(meter) = &new_section_meter {
        // The old meter's words (`3/4`, or `4/4 3/4`) give way to the new.
        text = set_section_setting(
            &text,
            &SongSource::read(&text),
            section_name,
            "meter",
            old_section_words.split_whitespace().count(),
            &meter.words(),
        )?;
    }
    let source: SongSource = SongSource::read(&text);
    let lead: &LineSource = voice_line(&source, section_name, &lead_name)
        .ok_or_else(|| format!("the lead line of \"{section_name}\" was lost"))?;
    let lead_parts: Vec<PartInText> = parts_of(&text, lead);
    let section_meters: Vec<TimeSignature> =
        new_section_meter.map_or_else(|| old_meters.pattern_in_force(0), |pattern| pattern.meters);
    let new_meters: BarMeters = lead_bar_meters(&bars_texts(&lead_parts), &section_meters)
        .map_err(|error| error.message)?;
    fit_lines(
        target,
        &text,
        &source,
        (old_meters, &new_meters),
        &lead_name,
    )
}

/// The song's lead track.
fn lead_track(song: &Song) -> Result<&Track, String> {
    song.tracks()
        .iter()
        .find(|track: &&Track| matches!(track.kind(), TrackKind::Voice { lead: true, .. }))
        .ok_or_else(|| String::from("the song has no lead track to write the meter on"))
}

/// The section's line of `track_name`, voice layer 1.
fn voice_line<'a>(
    source: &'a SongSource,
    section_name: &str,
    track_name: &str,
) -> Option<&'a LineSource> {
    source.section(section_name)?.lines.iter().find(|line| {
        line.track_name == track_name && line.layer() == 1 && !line.sample_source && !line.dynamics
    })
}

/// The bytes of written bar `bar`'s meter mark in its part's bars text,
/// when it has one.
fn mark_range(parts: &[PartInText], layout: &LinePlaces, bar: usize) -> Option<Range<usize>> {
    let place: &BarPlace = layout.bars.get(bar)?;
    let marks: &str = parts.get(place.part_index)?.bars.get(place.marks.clone())?;
    let length: usize = meter_mark_length(marks);
    (length > 0).then(|| place.marks.start..place.marks.start + length)
}

/// An edit of written bar `bar`: the bytes `range` of its part's bars text
/// become `text`.
fn text_edit(
    parts: &[PartInText],
    layout: &LinePlaces,
    bar: usize,
    range: Range<usize>,
    text: String,
) -> TextEdit {
    let part: &PartInText = &parts[layout.bars[bar].part_index];
    TextEdit {
        text_index: part.text_index,
        range: part.offset + range.start..part.offset + range.end,
        text,
    }
}

/// Every line's bars whose length changes, fitted to their new meter.
fn fit_lines(
    target: &Target<'_>,
    text: &str,
    source: &SongSource,
    (old_meters, new_meters): (&BarMeters, &BarMeters),
    lead_name: &str,
) -> Result<MeterChanged, String> {
    let section: &Section = target.section;
    let written: &SectionSource = source
        .section(section.name())
        .ok_or_else(|| format!("the song has no section \"{}\"", section.name()))?;
    let mut edits: Vec<TextEdit> = Vec::new();
    let mut fitted_bars: Vec<usize> = Vec::new();
    for line_source in &written.lines {
        // A sample source shares each bar among its chords: it has no
        // lengths to fit.
        if line_source.sample_source {
            continue;
        }
        let Some(track) = target
            .song
            .tracks()
            .iter()
            .find(|track: &&Track| track.name() == line_source.track_name)
        else {
            continue;
        };
        let role: LineRole = role_of(line_source, track)?;
        let Some(line) = section
            .lines()
            .iter()
            .find(|line: &&Line| line.track_name() == track.name() && line.role() == role)
        else {
            continue;
        };
        let fit: LineFit = match role {
            LineRole::Dynamics | LineRole::CuePlacement => LineFit::Marks,
            LineRole::VoiceLayer(layer)
                if track.name() == lead_name && layer == VoiceLayerNumber::FIRST =>
            {
                LineFit::Lead
            }
            _ => LineFit::Plain,
        };
        let spelling: NoteSpelling = match role {
            LineRole::VoiceLayer(_) => spelling_for(section, track),
            _ => NoteSpelling::NoteNames,
        };
        let work: WorkLine = WorkLine::of_line(line, old_meters);
        let parts: Vec<PartInText> = parts_of(text, line_source);
        let parts_texts: Vec<BarsText> = bars_texts(&parts);
        let layout: LinePlaces = bar_layout(&parts_texts)?;
        for (written_bar, place) in layout.bars.iter().enumerate() {
            // A bar written `%` plays the bar before it, which is fitted.
            if place.bar_again_of.is_some() {
                continue;
            }
            let Some(played) = layout.played_bars.iter().position(|w| *w == written_bar) else {
                continue;
            };
            let old_meter: TimeSignature = old_meters.meter_of_bar(played);
            let new_meter: TimeSignature = new_meters.meter_of_bar(played);
            if old_meter.bar_length() == new_meter.bar_length() {
                continue;
            }
            let Some(elements) = work.bars.get(played) else {
                continue;
            };
            let elements: Vec<WrittenElement> = elements
                .iter()
                .map(|element| element.written.clone())
                .collect();
            let octave_in_force: i8 = played
                .checked_sub(1)
                .and_then(|before: usize| work.bars.get(before))
                .and_then(|bar| bar.last())
                .map_or(0, |element| element.written.octave_shift_octaves);
            let bar_words: String = bar_words(
                &elements,
                new_meter,
                (role, fit, spelling),
                (played, octave_in_force),
            )
            .map_err(|why| {
                format!(
                    "bar {}, line \"{}\": {why}",
                    played + 1,
                    line_source.track_name
                )
            })?;
            let part: &PartInText = &parts[place.part_index];
            edits.push(TextEdit {
                text_index: part.text_index,
                range: part.offset + place.content.start..part.offset + place.content.end,
                text: format!(" {bar_words} "),
            });
            if !fitted_bars.contains(&(played + 1)) {
                fitted_bars.push(played + 1);
            }
        }
    }
    fitted_bars.sort_unstable();
    Ok(MeterChanged {
        text: apply_edits(text, edits)?,
        fitted_bars,
    })
}

/// The words of one bar of a line fitted to `meter`: a dynamics bar from
/// its marks, any other bar element by element. `played` is the bar as
/// played, from 0; `octave_in_force` the octave annotation in force at its
/// start.
fn bar_words(
    elements: &[WrittenElement],
    meter: TimeSignature,
    (role, fit, spelling): (LineRole, LineFit, NoteSpelling),
    (played, octave_in_force): (usize, i8),
) -> Result<String, String> {
    if role == LineRole::Dynamics {
        // A dynamics bar's levels may be points of one tick, so it is
        // written again from its marks, not element by element.
        return dynamics_bar_words(elements, meter);
    }
    let fitted: Vec<WrittenElement> = fit_bar(elements, meter, fit)?;
    bar_text_in_place(
        played + 1,
        &WrittenBar { elements: fitted },
        octave_in_force,
        spelling,
    )
    .map_err(|error| error.to_string())
}

/// A dynamics bar written again for `meter` from its marks (`elements`, as
/// read). A bar the dynamics dialog can show (a level, then perhaps a
/// crescendo or diminuendo and the level it reaches) is written as the
/// dialog writes it, which fits any meter. Any other bar keeps each mark
/// on the beat it starts in, a mark past the new end on the last beat.
fn dynamics_bar_words(elements: &[WrittenElement], meter: TimeSignature) -> Result<String, String> {
    let mut views: Vec<DynamicView> = Vec::new();
    let mut offset_ticks: u64 = 0;
    for element in elements {
        if let WrittenSound::Plays(ElementContents::Dynamic(mark)) = &element.sound {
            views.push(DynamicView {
                offset_ticks,
                length_ticks: element.length_ticks,
                mark: *mark,
            });
        }
        offset_ticks += element.length_ticks;
    }
    if let Some(choice) = BarDynamics::of_marks(&views) {
        return choice.words(meter);
    }
    let beat_ticks: u64 = meter.beat_length().ticks();
    let bar_ticks: u64 = meter.bar_length().ticks();
    let last_beat_ticks: u64 = bar_ticks.saturating_sub(beat_ticks);
    // Each mark on its beat; of two on one beat the later is kept.
    let mut placed: Vec<(u64, DynamicMark)> = Vec::new();
    for view in &views {
        let beat_start: u64 = (view.offset_ticks / beat_ticks * beat_ticks).min(last_beat_ticks);
        match placed.last_mut() {
            Some(last) if last.0 == beat_start => last.1 = view.mark,
            _ => placed.push((beat_start, view.mark)),
        }
    }
    let length_word = |ticks: u64| -> Result<String, String> {
        NoteValue::from_ticks(ticks)
            .map(value_text)
            .ok_or_else(|| format!("{ticks} ticks is no note value"))
    };
    let mut words: Vec<String> = Vec::new();
    let first_start: u64 = placed.first().map_or(bar_ticks, |first| first.0);
    for piece in rests_in_bar(meter, 0, first_start)? {
        words.push(format!("r:{}", length_word(piece)?));
    }
    for (index, (start, mark)) in placed.iter().enumerate() {
        let end: u64 = placed.get(index + 1).map_or(bar_ticks, |next| next.0);
        for (piece_index, piece) in rests_in_bar(meter, *start, end)?.into_iter().enumerate() {
            let word: String = if piece_index == 0 {
                mark.to_string()
            } else {
                String::from("r")
            };
            words.push(format!("{word}:{}", length_word(piece)?));
        }
    }
    Ok(words.join(" "))
}

/// The role a written line has.
fn role_of(written: &LineSource, track: &Track) -> Result<LineRole, String> {
    let layer: VoiceLayerNumber =
        VoiceLayerNumber::new(written.layer()).map_err(|error| error.to_string())?;
    Ok(if written.dynamics {
        LineRole::Dynamics
    } else if matches!(track.kind(), TrackKind::CueControl { .. }) {
        LineRole::CuePlacement
    } else {
        LineRole::VoiceLayer(layer)
    })
}

/// One bar's elements fitted to `meter` (Meter Change Heuristic, section
/// 2): a longer bar takes rests on the beat, or on the lead the last chord
/// held; a shorter bar drops what starts past its end and shortens what
/// crosses it, the rest of its time on the beat.
///
/// # Errors
///
/// When the new time cannot be filled on the beat.
fn fit_bar(
    elements: &[WrittenElement],
    meter: TimeSignature,
    fit: LineFit,
) -> Result<Vec<WrittenElement>, String> {
    let new_ticks: u64 = meter.bar_length().ticks();
    let old_ticks: u64 = elements.iter().map(|element| element.length_ticks).sum();
    if new_ticks >= old_ticks {
        return longer(elements, meter, (old_ticks, new_ticks), fit);
    }
    if fit == LineFit::Marks {
        // A mark that would fall past the new end moves to the bar's last
        // beat; the rest of the bar is fitted before it.
        let beat_ticks: u64 = meter.beat_length().ticks();
        let last_beat_ticks: u64 = new_ticks.saturating_sub(beat_ticks);
        let mut start_ticks: u64 = 0;
        let mut moved: Option<WrittenElement> = None;
        for element in elements {
            if start_ticks >= last_beat_ticks && element.sound != WrittenSound::Rest {
                moved = Some(element.clone());
            }
            start_ticks += element.length_ticks;
        }
        if let Some(mut mark) = moved {
            let mut fitted: Vec<WrittenElement> = shorter(elements, meter, last_beat_ticks, false)?;
            mark.length_ticks = beat_ticks;
            mark.tied_to_next = false;
            fitted.push(mark);
            return Ok(fitted);
        }
    }
    shorter(elements, meter, new_ticks, fit == LineFit::Lead)
}

/// A bar that gets longer: rests on the beat after its elements, or on the
/// lead its last chord held, tied, into the new beats.
fn longer(
    elements: &[WrittenElement],
    meter: TimeSignature,
    (old_ticks, new_ticks): (u64, u64),
    fit: LineFit,
) -> Result<Vec<WrittenElement>, String> {
    let mut fitted: Vec<WrittenElement> = elements.to_vec();
    let pieces: Vec<u64> = rests_in_bar(meter, old_ticks, new_ticks)?;
    let held_chord: bool = fit == LineFit::Lead
        && fitted.last().is_some_and(|last| {
            matches!(
                &last.sound,
                WrittenSound::Plays(
                    ElementContents::Chord(_) | ElementContents::ChordWithNotes { .. }
                )
            )
        });
    let Some(last) = fitted.last().cloned() else {
        return Ok(fitted);
    };
    if held_chord {
        let lengthened: u64 = last.length_ticks + (new_ticks - old_ticks);
        let last_index: usize = fitted.len() - 1;
        if NoteValue::from_ticks(lengthened).is_some() {
            fitted[last_index].length_ticks = lengthened;
        } else {
            fitted[last_index].tied_to_next = true;
            let count: usize = pieces.len();
            for (index, piece) in pieces.into_iter().enumerate() {
                fitted.push(WrittenElement {
                    length_ticks: piece,
                    tied_to_next: if index + 1 == count {
                        last.tied_to_next
                    } else {
                        true
                    },
                    ..last.clone()
                });
            }
        }
        return Ok(fitted);
    }
    for piece in pieces {
        fitted.push(rest(piece, last.octave_shift_octaves));
    }
    Ok(fitted)
}

/// A bar cut to `end_ticks`: elements starting at or after the end are
/// dropped; one that crosses it is shortened to the first length on the
/// beat, and the time left is filled with rests on the beat, or, with
/// `hold`, with the shortened element tied on.
fn shorter(
    elements: &[WrittenElement],
    meter: TimeSignature,
    end_ticks: u64,
    hold: bool,
) -> Result<Vec<WrittenElement>, String> {
    let mut fitted: Vec<WrittenElement> = Vec::new();
    let mut start_ticks: u64 = 0;
    let mut cut: bool = false;
    for element in elements {
        if start_ticks >= end_ticks {
            cut = true;
            break;
        }
        let element_end: u64 = start_ticks + element.length_ticks;
        if element_end <= end_ticks {
            fitted.push(element.clone());
            start_ticks = element_end;
            continue;
        }
        cut = true;
        let pieces: Vec<u64> = rests_in_bar(meter, start_ticks, end_ticks)?;
        let count: usize = pieces.len();
        for (index, piece) in pieces.into_iter().enumerate() {
            let sounds: bool = index == 0 || (hold && element.sound != WrittenSound::Rest);
            fitted.push(if sounds {
                WrittenElement {
                    length_ticks: piece,
                    tied_to_next: hold && index + 1 < count,
                    ..element.clone()
                }
            } else {
                rest(piece, element.octave_shift_octaves)
            });
        }
        start_ticks = end_ticks;
        break;
    }
    // A tie into what was dropped has nothing left to tie to.
    if cut && let Some(last) = fitted.last_mut() {
        last.tied_to_next = false;
    }
    // Time left before the end (a bar that was short already).
    if start_ticks < end_ticks {
        let octave: i8 = fitted.last().map_or(0, |last| last.octave_shift_octaves);
        for piece in rests_in_bar(meter, start_ticks, end_ticks)? {
            fitted.push(rest(piece, octave));
        }
    }
    Ok(fitted)
}

fn rest(length_ticks: u64, octave_shift_octaves: i8) -> WrittenElement {
    WrittenElement {
        sound: WrittenSound::Rest,
        length_ticks,
        marks: vocabulary::rhythm_pattern::ElementMarks::NONE,
        tied_to_next: false,
        octave_shift_octaves,
    }
}

/// The meter as the dialog shows it: `5/4`, `C`, `¢`.
#[must_use]
pub fn meter_label(meter: WrittenMeter) -> String {
    match meter.sign {
        MeterSign::Common => String::from("C"),
        // The text font has no ¢: cut time is named.
        MeterSign::Cut => String::from("cut time"),
        MeterSign::Numbers => format!(
            "{}/{}",
            meter.meter.pulses_per_bar(),
            meter.meter.pulses_per_whole_note()
        ),
    }
}
