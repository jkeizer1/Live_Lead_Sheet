//! The Section Editor's bar, clipboard, octave, function and repeat keys
//! (Editor Cheat Sheet, "Bars", "Copy, cut and paste", "Marks",
//! "Functions", "Repeats").

use vocabulary::interval::Interval;
use vocabulary::pitch::Pitch;
use vocabulary::song::{ElementContents, TrackKind, TrackNotes, VoiceKind};

use super::text_entry::TextEntry;
use super::{Command, Session};
use crate::apply::{ApplyTarget, played};
use crate::function_text::cycle_octave_annotation;
use crate::line_edit::{WorkElement, WorkLine, element_text, line_source};
use crate::line_text::{NoteSpelling, WrittenElement, WrittenSound};
use crate::note_edits::{NoteRange, clear_broken_ties, fit_bar};
use crate::section_bars::{BarChange, change_section_bars};
use crate::session::MessageKind;
use crate::session_music::{
    FIRST_LAYER, Target, is_sampled, line_tonic, spelling_for, written_tonic,
};
use crate::work_music::work_line_of;

/// Notes or bars copied with Ctrl+C or Ctrl+X, to paste into another line,
/// section or song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    /// The copied elements, bar by bar; a copy of notes inside one bar has
    /// one bar.
    bars: Vec<Vec<WrittenElement>>,
    /// Whole bars were copied: a paste replaces bars.
    whole_bars: bool,
    /// The tonic the copied line's notes were measured from, when they are
    /// pitched: a paste into a pitched line keeps their scale steps from
    /// its own tonic (Editor Cheat Sheet, Q5).
    tonic: Option<Pitch>,
}

impl Session {
    /// The notes or bars copied last, to carry to another song.
    #[must_use]
    pub fn clip(&self) -> Option<&Clip> {
        self.clip.as_ref()
    }

    /// Notes or bars copied in another song.
    pub fn set_clip(&mut self, clip: Option<Clip>) {
        self.clip = clip;
    }

    pub(super) fn bar_command(&mut self, command: Command) {
        match command {
            Command::InsertBar { before } => {
                let at: usize = if before {
                    self.selection.first_bar
                } else {
                    self.selection.last_bar + 1
                };
                self.change_bars(BarChange::Insert { before: at }, "Bar of rests added", at);
            }
            Command::DeleteBars => {
                let first: usize = self.selection.first_bar;
                let last: usize = self.selection.last_bar;
                self.change_bars(
                    BarChange::Delete { first, last },
                    "Selected bars removed",
                    first,
                );
            }
            Command::DuplicateBars => {
                let first: usize = self.selection.first_bar;
                let last: usize = self.selection.last_bar;
                self.change_bars(
                    BarChange::Duplicate { first, last },
                    "Selected bars written again after themselves",
                    last + 1,
                );
            }
            Command::MoveBars(delta) => {
                let first: usize = self.selection.first_bar;
                let last: usize = self.selection.last_bar;
                let later: bool = delta > 0;
                let new_first: usize = if later {
                    first + 1
                } else {
                    first.saturating_sub(1)
                };
                self.change_bars(
                    BarChange::Move { first, last, later },
                    if later {
                        "Selected bars moved one bar later"
                    } else {
                        "Selected bars moved one bar earlier"
                    },
                    new_first,
                );
                // The selection moves with the bars.
                let span: usize = last - first;
                self.selection.last_bar = (self.selection.first_bar + span)
                    .min(self.bar_count_of_entry().saturating_sub(1));
            }
            Command::RepeatSigns => self.toggle_repeat_signs(),
            Command::RepeatGroupPlays(delta) => {
                let at: usize = self.selection.first_bar;
                self.change_bars(
                    BarChange::RepeatPlays { at, delta },
                    if delta > 0 {
                        "One play more of the repeat group"
                    } else {
                        "One play fewer of the repeat group"
                    },
                    at,
                );
            }
            Command::CopyNotes => self.copy_notes(false),
            Command::CutNotes => self.copy_notes(true),
            Command::PasteNotes => self.paste_notes(),
            Command::OctaveAnnotation => self.octave_annotation(),
            Command::UnwrapFunction => self.unwrap_function(),
            Command::WrapFunction => self.open_entry(TextEntry::function_chooser()),
            Command::EditAsText => self.edit_as_text(),
            _ => {}
        }
    }

    /// Bars in the selected entry.
    fn bar_count_of_entry(&self) -> usize {
        self.timeline
            .entries
            .get(self.selection.entry)
            .map_or(0, crate::timeline::EntryView::bar_count)
    }

    /// Makes `change` to the selected section's bars, then selects bar
    /// `select_bar`.
    fn change_bars(&mut self, change: BarChange, what: &str, select_bar: usize) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from(
                    "A bar is held over full. Make it fit, or press Ctrl+Z, before changing bars.",
                ),
            );
            return;
        }
        let result: Result<String, String> = self.with_target(|target| {
            change_section_bars(
                target.song,
                target.text,
                target.source,
                target.section,
                change,
            )
        });
        match result {
            Ok(text) => {
                self.take(text, what);
                let bar: usize = select_bar.min(self.bar_count_of_entry().saturating_sub(1));
                let pass_number: u32 = self.selection.pass_number;
                self.select(self.selection.entry, bar, None, None);
                self.selection.pass_number = pass_number;
            }
            Err(why) => self.say(MessageKind::Problem, format!("{what}: not done. {why}.")),
        }
    }

    /// `%`: repeat signs off the group the selection is in, or round the
    /// selected bars.
    fn toggle_repeat_signs(&mut self) {
        let first: usize = self.selection.first_bar;
        let last: usize = self.selection.last_bar;
        let in_group: Result<bool, String> = self.with_target(|target| {
            let Some(written) =
                line_source(target.source, target.section.name(), target.track.name())
            else {
                return Ok(false);
            };
            let parts = crate::line_edit::parts_of(target.text, written);
            let layout = song_text::line_places::bar_layout(&crate::line_edit::bars_texts(&parts))?;
            Ok(layout
                .played_bars
                .get(first)
                .is_some_and(|written_bar| layout.bars[*written_bar].repeat_group.is_some()))
        });
        match in_group {
            Ok(true) => self.change_bars(
                BarChange::RepeatOff { at: first },
                "Repeat signs taken off",
                first,
            ),
            Ok(false) => self.change_bars(
                BarChange::RepeatOn { first, last },
                "Repeat signs put round the selected bars: they play twice",
                first,
            ),
            Err(why) => self.say(MessageKind::Problem, format!("{why}.")),
        }
    }

    // ---- Copy, cut and paste ---------------------------------------------

    /// The work copy of the selected line: the held one, or as read.
    fn selected_work(&self, target: &Target<'_>) -> Result<WorkLine, String> {
        match &self.held {
            Some(held)
                if held.entry == self.selection.entry && held.track == self.selection.track =>
            {
                Ok(held.work.clone())
            }
            _ => work_line_of(target),
        }
    }

    fn copy_notes(&mut self, cut: bool) {
        let range: NoteRange = self.note_range();
        let copied: Result<(Clip, String), String> = self.with_target(|target| {
            let work: WorkLine = self.selected_work(target)?;
            let written = written_tonic(target.section, target.track.name(), FIRST_LAYER);
            let (spelling, _) = spelling_for(
                target.track,
                target.section.key(),
                target.section.own_key(),
                written,
                written.is_some(),
            )?;
            let (first_bar, first_place) = work
                .locate(range.first)
                .ok_or_else(|| String::from("no note is selected"))?;
            let (last_bar, last_place) = work
                .locate(range.last)
                .ok_or_else(|| String::from("no note is selected"))?;
            let whole_bars: bool = first_place == 0 && last_place + 1 == work.bars[last_bar].len();
            let mut bars: Vec<Vec<WrittenElement>> = Vec::new();
            for bar_index in first_bar..=last_bar {
                let bar = &work.bars[bar_index];
                let from: usize = if bar_index == first_bar {
                    first_place
                } else {
                    0
                };
                let to: usize = if bar_index == last_bar {
                    last_place
                } else {
                    bar.len() - 1
                };
                bars.push(
                    bar[from..=to]
                        .iter()
                        .map(|element| element.written.clone())
                        .collect(),
                );
            }
            if !whole_bars && bars.len() > 1 {
                return Err(String::from(
                    "copy notes of one bar, or whole bars (Alt+Shift+Right)",
                ));
            }
            let text: String = bars
                .iter()
                .map(|bar| {
                    bar.iter()
                        .map(|element| element_text(element, spelling))
                        .collect::<Result<Vec<String>, String>>()
                        .map(|words| words.join(" "))
                })
                .collect::<Result<Vec<String>, String>>()?
                .join(" | ");
            let tonic: Option<Pitch> = match spelling {
                NoteSpelling::Intervals { tonic } => Some(tonic),
                NoteSpelling::NoteNames => None,
            };
            Ok((
                Clip {
                    bars,
                    whole_bars,
                    tonic,
                },
                text,
            ))
        });
        match copied {
            Ok((clip, text)) => {
                let what: String = if clip.whole_bars {
                    format!("{} bars copied", clip.bars.len())
                } else {
                    format!("{} notes copied", clip.bars.first().map_or(0, Vec::len))
                };
                self.clip = Some(clip);
                self.clipboard_text = Some(text);
                if cut {
                    self.edit_notes(
                        "Selected notes cut: rests in their place",
                        |_, work, range| {
                            for index in range.first..=range.last {
                                if let Some((bar_index, place)) = work.locate(index) {
                                    let written: &mut WrittenElement =
                                        &mut work.bars[bar_index][place].written;
                                    written.sound = WrittenSound::Rest;
                                    written.marks = vocabulary::rhythm_pattern::ElementMarks::NONE;
                                    written.tied_to_next = false;
                                }
                            }
                            clear_broken_ties(work);
                            Ok(range)
                        },
                    );
                } else {
                    self.say(MessageKind::Done, format!("{what}."));
                }
            }
            Err(why) => self.say(MessageKind::Problem, format!("Not copied. {why}.")),
        }
    }

    fn paste_notes(&mut self) {
        let Some(clip) = self.clip.clone() else {
            self.say(
                MessageKind::Problem,
                String::from("Nothing is copied. Select notes and press Ctrl+C first."),
            );
            return;
        };
        let whole_bars: bool = clip.whole_bars;
        self.edit_notes(
            if whole_bars {
                "Copied bars pasted"
            } else {
                "Copied notes pasted after the selected note"
            },
            |target, work, range| {
                let bars: Vec<Vec<WrittenElement>> = clip
                    .bars
                    .iter()
                    .enumerate()
                    .map(|(offset, bar)| {
                        bar.iter()
                            .map(|element| pasted(target, &clip, element, offset))
                            .collect::<Result<Vec<WrittenElement>, String>>()
                    })
                    .collect::<Result<_, String>>()?;
                let as_new = |elements: Vec<WrittenElement>| -> Vec<WorkElement> {
                    elements
                        .into_iter()
                        .map(|written| WorkElement {
                            written,
                            origin: None,
                        })
                        .collect()
                };
                if whole_bars {
                    let (first_bar, _) = work
                        .locate(range.first)
                        .ok_or_else(|| String::from("no bar is selected"))?;
                    if first_bar + bars.len() > work.bars.len() {
                        return Err(format!(
                            "{} bars do not fit from bar {} to the section's end",
                            bars.len(),
                            first_bar + 1
                        ));
                    }
                    for (offset, bar) in bars.into_iter().enumerate() {
                        let bar_index: usize = first_bar + offset;
                        let ticks: u64 = bar.iter().map(|element| element.length_ticks).sum();
                        if ticks != work.bar_lengths_ticks[bar_index] {
                            return Err(format!(
                                "the copied bars are of another meter than bar {}",
                                bar_index + 1
                            ));
                        }
                        work.bars[bar_index] = as_new(bar);
                    }
                    clear_broken_ties(work);
                    let first: usize = work.index_of(first_bar, 0);
                    Ok(NoteRange::one(first))
                } else {
                    let (bar_index, place) = work
                        .locate(range.last)
                        .ok_or_else(|| String::from("no note is selected"))?;
                    let notes: Vec<WorkElement> = as_new(bars.into_iter().flatten().collect());
                    let count: usize = notes.len();
                    let after: usize = place + 1;
                    work.bars[bar_index].splice(after..after, notes);
                    fit_bar(work, bar_index, place + count)?;
                    clear_broken_ties(work);
                    let first: usize = work.index_of(bar_index, place + 1);
                    Ok(NoteRange {
                        first,
                        last: first + count - 1,
                    })
                }
            },
        );
    }

    // ---- Octave annotation and functions --------------------------------

    fn octave_annotation(&mut self) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        let element: usize = self.selection.element;
        let result: Result<(String, String), String> =
            self.with_target(|target| cycle_octave_annotation(target, element));
        match result {
            Ok((text, word)) => self.take(text, &format!("Octave annotation at the note: {word}")),
            Err(why) => self.say(MessageKind::Problem, format!("{why}.")),
        }
    }

    /// `)`: the function the selected note is in comes apart into plain
    /// notes, each as long as it now plays (a triplet's notes as long as
    /// written, so the bar may grow and be held).
    fn unwrap_function(&mut self) {
        let element: usize = self.selection.element;
        let token: Result<(usize, usize), String> = self.with_target(|target| {
            let Some(line) =
                crate::session_music::line_of(target.section, target.track.name(), FIRST_LAYER)
            else {
                return Err(String::from("the line has no notes yet"));
            };
            let in_text = crate::line_edit::line_in_text(
                target.text,
                target.source,
                target.section.name(),
                target.track.name(),
                line,
                target.section.bar_meters(),
            )?
            .ok_or_else(|| String::from("the line is not in the text"))?;
            let places = &in_text.places.elements;
            let place = places
                .get(element)
                .ok_or_else(|| String::from("no note is selected"))?;
            if place.span.form == song_text::rhythm_bar::ElementForm::Single {
                return Err(String::from("the selected note is not in a function"));
            }
            let same = |index: &usize| {
                places[*index].span.token == place.span.token
                    && places[*index].part_index == place.part_index
            };
            let mut first: usize = element;
            while first > 0 && same(&(first - 1)) {
                first -= 1;
            }
            let mut last: usize = element;
            while last + 1 < places.len() && same(&(last + 1)) {
                last += 1;
            }
            Ok((first, last))
        });
        let (first, last) = match token {
            Ok(span) => span,
            Err(why) => {
                self.say(MessageKind::Problem, format!("{why}."));
                return;
            }
        };
        self.select_notes(NoteRange { first, last });
        self.edit_notes("Function unwrapped into plain notes", |_, work, range| {
            let (bar_index, first_place) = work
                .locate(range.first)
                .ok_or_else(|| String::from("no note is selected"))?;
            let (_, last_place) = work
                .locate(range.last)
                .ok_or_else(|| String::from("no note is selected"))?;
            let mut plain: Vec<WorkElement> = Vec::new();
            for element in &work.bars[bar_index][first_place..=last_place] {
                let mut written: WrittenElement = element.written.clone();
                let length_ticks: u64 = written.length_ticks;
                // A triplet note plays 2/3 of its value: value = played × 3/2.
                written.length_ticks =
                    if note_spelling::note_value::NoteValue::from_ticks(length_ticks).is_some() {
                        length_ticks
                    } else if (length_ticks * 3).is_multiple_of(2)
                        && note_spelling::note_value::NoteValue::from_ticks(length_ticks * 3 / 2)
                            .is_some()
                    {
                        length_ticks * 3 / 2
                    } else {
                        return Err(String::from(
                            "a note of this function is no plain or dotted value, even written \
                             out. Edit it as text (E)",
                        ));
                    };
                plain.push(WorkElement {
                    written,
                    origin: None,
                });
            }
            let count: usize = plain.len();
            work.bars[bar_index].splice(first_place..=last_place, plain);
            fit_bar(work, bar_index, first_place + count - 1)?;
            Ok(range)
        });
    }
}

/// What a copied element plays in the target line (Editor Cheat Sheet,
/// Q5): pitched notes keep their scale steps from the new line's tonic;
/// between a pitched and a `midi_note` line notes keep the pitches they
/// sounded at; chords into a single-note line become their roots; into a
/// sampled line only the lengths and marks go.
fn pasted(
    target: &Target<'_>,
    clip: &Clip,
    element: &WrittenElement,
    bar_offset: usize,
) -> Result<WrittenElement, String> {
    let mut written: WrittenElement = element.clone();
    if written.sound == WrittenSound::Rest {
        return Ok(written);
    }
    if is_sampled(target.section, target.track.name()) {
        written.sound = WrittenSound::FromSource;
        return Ok(written);
    }
    let WrittenSound::Plays(contents) = &element.sound else {
        return Err(String::from(
            "the copied notes take what they play from a sample source. Paste them into a \
             sampled line",
        ));
    };
    let TrackKind::Voice { voice, notes, .. } = target.track.kind() else {
        return Err(String::from("notes are pasted into a voice track"));
    };
    let to_tonic: Option<Pitch> = match notes {
        TrackNotes::Pitched => Some(line_tonic(target, FIRST_LAYER)?),
        TrackNotes::MidiNote => None,
    };
    // Notes measured from the copied line's tonic, measured again from the
    // target's.
    let moved = |pitch: &Pitch| -> Result<Pitch, String> {
        match (clip.tonic, to_tonic) {
            (Some(from), Some(to)) => Interval::between(from, *pitch)
                .and_then(|interval: Interval| interval.from_tonic(to))
                .map_err(|error| format!("{pitch} cannot be pasted here: {error}")),
            _ => Ok(*pitch),
        }
    };
    let new_contents: ElementContents = match contents {
        ElementContents::Notes(pitches) => {
            let mut moved_pitches: Vec<Pitch> =
                pitches.iter().map(moved).collect::<Result<_, String>>()?;
            if *voice == VoiceKind::Mono && moved_pitches.len() > 1 {
                // Notes as a chord into a single-note line: the lowest.
                moved_pitches.sort_by_key(|pitch: &Pitch| pitch.semitones_above_c_minus_1());
                moved_pitches.truncate(1);
            }
            ElementContents::Notes(moved_pitches)
        }
        ElementContents::ChordWithNotes { chord, notes } => ElementContents::ChordWithNotes {
            chord: *chord,
            notes: notes.iter().map(moved).collect::<Result<_, String>>()?,
        },
        chord @ (ElementContents::Chord(_) | ElementContents::InvertedChord { .. }) => {
            chord.clone()
        }
        other => other.clone(),
    };
    let is_chord: bool = matches!(
        new_contents,
        ElementContents::Chord(_)
            | ElementContents::InvertedChord { .. }
            | ElementContents::ChordWithNotes { .. }
    );
    written.sound = WrittenSound::Plays(if *voice == VoiceKind::Mono && is_chord {
        let tonic: Pitch = line_tonic(target, FIRST_LAYER)?;
        played(
            &new_contents,
            ApplyTarget::Roots { tonic },
            target.section.key(),
            target.song.numeral_standard(),
            bar_offset + 1,
        )
        .map_err(|error| error.to_string())?
    } else {
        new_contents
    });
    Ok(written)
}
