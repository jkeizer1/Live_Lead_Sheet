//! The Section Editor's bar, clipboard, octave, function and repeat keys
//! (Editor Keys Cheat Sheet, F3: "Bars", "Repeats", "Copy", "Marks",
//! "Functions").

use song_text::line_places::LinePlaces;
use vocabulary::pitch::Pitch;
use vocabulary::song::{ChordPlace, ElementContents, TrackKind, VoiceKind};
use vocabulary::transposition::Transposition;

use super::{BarInsertPlace, Command, Operator, Session};
use crate::apply::played;
use crate::bar_again_edit::bars_again_text;
use crate::function_text::{
    CopiedToken, Replacement, copied_tokens, copied_words, cycle_octave_annotation, replace_in_bar,
    selection_text,
};
use crate::line_edit::{WorkElement, WorkLine, line_source};
use crate::line_text::{NoteSpelling, WrittenBar, WrittenElement, WrittenSound, bar_text_in_place};
use crate::note_edits::{NoteRange, clear_broken_ties, fit_bar};
use crate::section_bars::{BarChange, change_section_bars, rest_bar_text};
use crate::section_lines::{CueLine, set_cue_bars};
use crate::session::MessageKind;
use crate::session_music::{
    FIRST_LAYER, Target, chord_place_of, is_sampled, plays_midi_notes, spelling_for, target_for,
};
use crate::work_music::work_line_of;

/// What Ctrl+C or Ctrl+X copied, to paste into another line, section or
/// song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clip {
    /// Notes or bars of a line of notes.
    Notes(NoteClip),
    /// Bars of a cue line, each as written between its barlines
    /// (`"LVL" 40:q r:q r:h`).
    CueBars(Vec<String>),
}

/// Notes or bars copied from a line of notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteClip {
    /// The copied elements, bar by bar; a copy of notes inside one bar has
    /// one bar.
    bars: Vec<Vec<WrittenElement>>,
    /// Whole bars were copied: a paste replaces bars.
    whole_bars: bool,
    /// How the copied elements are written, bar by bar, so a paste writes a
    /// function as copied; `None` for a copy of a bar held over full, which
    /// is not in the text yet.
    tokens: Option<Vec<Vec<CopiedToken>>>,
    /// How the copied line's entry moved its notes, when they are pitched:
    /// a paste first takes the notes back to the copied section's own key.
    transposition: Option<Transposition>,
    /// The copied section's tonic, placed by the copied line's clef, when
    /// the notes are pitched: a paste keeps each note's distance from it,
    /// octaves included (EFS-5.15).
    tonic: Option<Pitch>,
}

/// The bars B I has added since it was pressed: the side they went to, and
/// how many are left to take back with the other arrow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BarInsertRun {
    /// Added after the selected bars (→, End), or before them (←, Home).
    pub(super) after: bool,
    pub(super) inserted_count: usize,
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
            Command::InsertBar(place) => self.insert_bar(place),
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
            Command::BarAgain => {
                let first: usize = self.selection.first_bar;
                let last: usize = self.selection.last_bar;
                self.bars_text_edit("Selected bars play the bar before them again", |target| {
                    bars_again_text(target, first, last)
                });
            }
            Command::CopyNotes => self.copy_notes(false),
            Command::CutNotes => self.copy_notes(true),
            Command::PasteNotes => self.paste_notes(),
            Command::OctaveAnnotation => self.octave_annotation(),
            Command::WrapFunction => self.open_function_chooser(),
            Command::EditAsText => self.edit_as_text(),
            Command::OpenTempoMark => self.open_tempo_mark(),
            Command::OpenDynamics => self.open_dynamics(),
            Command::OpenMeter => self.open_meter(),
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

    /// B I, then a key: a bar of rests before or after the selected bars,
    /// asking first at a repeat's first or last bar whether it goes inside
    /// the repeat, or at the section's start or end. The new bar is
    /// selected. The arrow pointing back, after bars were added, takes the
    /// last one added back instead.
    fn insert_bar(&mut self, place: BarInsertPlace) {
        if let BarInsertPlace::Beside { after } = place
            && let Some(run) = self.bar_insert_run
            && run.after != after
        {
            self.take_back_inserted_bar(run);
            return;
        }
        let (at, after, inside_at_edge): (usize, bool, bool) = match place {
            BarInsertPlace::Beside { after } => {
                let at: usize = self.insert_anchor(after);
                match self.at_repeat_edge(at, after) {
                    Ok(true) => {
                        // The question is the waiting key's menu.
                        self.operator = Some(Operator::RepeatEdge { after });
                        return;
                    }
                    Ok(false) => (at, after, true),
                    Err(why) => {
                        self.say(MessageKind::Problem, format!("Bar not added: {why}."));
                        return;
                    }
                }
            }
            BarInsertPlace::AtRepeatEdge { after, inside } => {
                (self.insert_anchor(after), after, inside)
            }
            BarInsertPlace::SectionEdge { end } => {
                let at: usize = if end {
                    self.bar_count_of_entry().saturating_sub(1)
                } else {
                    0
                };
                (at, end, false)
            }
        };
        // The new bar as written: after the anchor, or where the anchor was.
        let new_written: Result<usize, String> =
            self.selected_layout().and_then(|layout: LinePlaces| {
                layout
                    .played_bars
                    .get(at)
                    .map(|written: &usize| written + usize::from(after))
                    .ok_or_else(|| format!("bar {} is not in the section", at + 1))
            });
        let new_written: usize = match new_written {
            Ok(written) => written,
            Err(why) => {
                self.say(MessageKind::Problem, format!("Bar not added: {why}."));
                return;
            }
        };
        let changed: bool = self.change_bars(
            BarChange::Insert {
                at,
                after,
                inside_at_edge,
            },
            "Bar of rests added",
            at,
        );
        if !changed {
            return;
        }
        self.select_written_bar(new_written);
        let inserted_count: usize = match self.bar_insert_run {
            Some(run) if run.after == after => run.inserted_count + 1,
            _ => 1,
        };
        self.bar_insert_run = Some(BarInsertRun {
            after,
            inserted_count,
        });
    }

    /// The arrow pointing back during B I: the last bar added, which is the
    /// one selected, removed, and the bar beside it toward where the adding
    /// started selected.
    fn take_back_inserted_bar(&mut self, run: BarInsertRun) {
        if run.inserted_count == 0 {
            self.say(
                MessageKind::Problem,
                String::from("No bar added here is left to take back."),
            );
            return;
        }
        let at: usize = self.selection.first_bar;
        let written: Result<usize, String> =
            self.selected_layout().and_then(|layout: LinePlaces| {
                layout
                    .played_bars
                    .get(at)
                    .copied()
                    .ok_or_else(|| format!("bar {} is not in the section", at + 1))
            });
        let written: usize = match written {
            Ok(written) => written,
            Err(why) => {
                self.say(MessageKind::Problem, format!("Bar not taken back: {why}."));
                return;
            }
        };
        let changed: bool = self.change_bars(
            BarChange::Delete {
                first: at,
                last: at,
            },
            "Bar added taken back",
            at,
        );
        if !changed {
            return;
        }
        // Bars added after went rightwards, so the one before is next back;
        // bars added before went leftwards, so the next back now stands
        // where this one stood.
        self.select_written_bar(if run.after {
            written.saturating_sub(1)
        } else {
            written
        });
        self.bar_insert_run = Some(BarInsertRun {
            after: run.after,
            inserted_count: run.inserted_count - 1,
        });
    }

    /// Selects bar `written` (as written) where it is first played: after
    /// a repeat's last bar, outside it, that is after the repeat's last time
    /// through.
    fn select_written_bar(&mut self, written: usize) {
        if let Ok(layout) = self.selected_layout()
            && let Some(played) = layout
                .played_bars
                .iter()
                .position(|bar: &usize| *bar == written)
        {
            let pass_number: u32 = self.selection.pass_number;
            self.select(self.selection.entry, played, None, None);
            self.selection.pass_number = pass_number;
        }
    }

    /// The bar as played that a bar is inserted next to: the first selected
    /// bar for one before, the last for one after.
    fn insert_anchor(&self, after: bool) -> usize {
        if after {
            self.selection.last_bar
        } else {
            self.selection.first_bar
        }
    }

    /// Whether bar `at` (as played) is the first bar of a repeat group, for
    /// a bar inserted before it, or the last, for one inserted `after` it.
    fn at_repeat_edge(&self, at: usize, after: bool) -> Result<bool, String> {
        let layout: LinePlaces = self.selected_layout()?;
        let Some(written) = layout.played_bars.get(at) else {
            return Err(format!("bar {} is not in the section", at + 1));
        };
        Ok(layout.bars[*written]
            .repeat_group
            .and_then(|index: usize| layout.groups.get(index))
            .is_some_and(|group| {
                if after {
                    group.last_bar == *written
                } else {
                    group.first_bar == *written
                }
            }))
    }

    /// The selected line's bars as written and as played, with its repeat
    /// groups, read from the song text. Every line of a section has the same
    /// bars, so this is the section's shape.
    fn selected_layout(&self) -> Result<LinePlaces, String> {
        self.with_target_to_read(|target| {
            let written = line_source(target.source, target.section.name(), target.track.name())
                .ok_or_else(|| {
                    format!(
                        "\"{}\" has no line in \"{}\"",
                        target.track.name(),
                        target.section.name()
                    )
                })?;
            let parts = crate::line_edit::parts_of(target.text, written);
            song_text::line_places::bar_layout(&crate::line_edit::bars_texts(&parts))
        })
    }

    /// Makes `change` to the selected section's bars, then selects bar
    /// `select_bar`. Returns whether the change was made.
    fn change_bars(&mut self, change: BarChange, what: &str, select_bar: usize) -> bool {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from(
                    "A bar is held over full. Make it fit, or press Ctrl+Z, before changing bars.",
                ),
            );
            return false;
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
                true
            }
            Err(why) => {
                self.say(MessageKind::Problem, format!("{what}: not done. {why}."));
                false
            }
        }
    }

    /// An edit of the selected line's bars as text (B /, and R on a bar
    /// written `%`), kept when the song reads it back; the selection stays.
    pub(super) fn bars_text_edit(
        &mut self,
        what: &str,
        edit: impl FnOnce(&Target<'_>) -> Result<String, String>,
    ) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from(
                    "A bar is held over full. Make it fit, or press Ctrl+Z, before changing bars.",
                ),
            );
            return;
        }
        let selection: super::Selection = self.selection;
        match self.with_target(edit) {
            Ok(text) => {
                self.take(text, what);
                self.selection = selection;
                self.clamp_selection();
            }
            Err(why) => self.say(MessageKind::Problem, format!("{what}: not done. {why}.")),
        }
    }

    /// `%`: repeat signs off the group the selection is in, or round the
    /// selected bars.
    fn toggle_repeat_signs(&mut self) {
        let first: usize = self.selection.first_bar;
        let last: usize = self.selection.last_bar;
        let in_group: Result<bool, String> = self.with_target_to_read(|target| {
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
            Ok(true) => {
                self.change_bars(
                    BarChange::RepeatOff { at: first },
                    "Repeat signs taken off",
                    first,
                );
            }
            Ok(false) => {
                self.change_bars(
                    BarChange::RepeatOn { first, last },
                    "Repeat signs put round the selected bars: they play twice",
                    first,
                );
            }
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
        // A function is copied whole, as it is deleted whole (EFS-5.15). A
        // held line is not in the text, and its functions are already
        // written out as notes.
        if self.held.is_none() {
            match self.whole_functions(self.note_range()) {
                Ok(range) => self.select_notes(range),
                Err(why) => {
                    self.say(MessageKind::Problem, format!("Not copied. {why}."));
                    return;
                }
            }
        }
        let range: NoteRange = self.note_range();
        let copied: Result<(NoteClip, String), String> = self.with_target(|target| {
            let work: WorkLine = self.selected_work(target)?;
            let spelling: NoteSpelling = spelling_for(target.section, target.track);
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
            let held_here: bool = self.held.as_ref().is_some_and(|held| {
                held.entry == self.selection.entry && held.track == self.selection.track
            });
            let CopiedText { text, tokens } = copied_text(
                target,
                &work,
                held_here,
                &bars,
                (first_bar, first_place),
                spelling,
            )?;
            let transposition: Option<Transposition> = match spelling {
                NoteSpelling::Transposed { transposition } => Some(transposition),
                NoteSpelling::NoteNames => None,
            };
            let tonic: Option<Pitch> = transposition
                .and(chord_place_of(target.section, target.track))
                .map(|place: ChordPlace| place.clef.placed(place.own_key.tonic()));
            Ok((
                NoteClip {
                    bars,
                    whole_bars,
                    tokens,
                    transposition,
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
                self.clip = Some(Clip::Notes(clip));
                self.clipboard_text = Some(text);
                if cut {
                    // Cut removes, as Delete does (EFS-5.15): the notes
                    // after move earlier.
                    self.edit_notes("Selected notes cut", |_, work, range| {
                        crate::note_edits::delete(work, range, false).map(NoteRange::one)
                    });
                } else {
                    self.say(MessageKind::Done, format!("{what}."));
                }
            }
            Err(why) => self.say(MessageKind::Problem, format!("Not copied. {why}.")),
        }
    }

    fn paste_notes(&mut self) {
        let clip: NoteClip = match self.clip.clone() {
            Some(Clip::Notes(clip)) => clip,
            Some(Clip::CueBars(_)) => {
                self.say(
                    MessageKind::Problem,
                    String::from("The copy is bars of a cue line. Paste them on a cue line."),
                );
                return;
            }
            None => {
                self.say(
                    MessageKind::Problem,
                    String::from("Nothing is copied. Select notes and press Ctrl+C first."),
                );
                return;
            }
        };
        let holds_function: bool = clip.tokens.as_ref().is_some_and(|bars| {
            bars.iter()
                .flatten()
                .any(|token: &CopiedToken| *token != CopiedToken::Element)
        });
        if holds_function {
            self.paste_with_functions(&clip);
            return;
        }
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
                    fit_bar(work, bar_index, Some(place + count))?;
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

    /// Ctrl+V of a copy that holds a function: written as text, each
    /// function as copied, with what its notes play moved for this line, as
    /// any pasted note is (`pasted`). Pasted bars replace as many bars;
    /// pasted notes go in after the selected note, taking their time from
    /// the rests at the end of the bar.
    fn paste_with_functions(&mut self, clip: &NoteClip) {
        if self.held.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A bar is held over full. Make it fit first."),
            );
            return;
        }
        let what: &str = if clip.whole_bars {
            "Copied bars pasted"
        } else {
            "Copied notes pasted after the selected note"
        };
        // After the whole function the selected note is in, if any.
        let range: NoteRange = match self.whole_functions(self.note_range()) {
            Ok(range) => range,
            Err(why) => {
                self.say(MessageKind::Problem, format!("{what}: not done. {why}."));
                return;
            }
        };
        let anchor_first: usize = self
            .whole_functions(NoteRange::one(range.last))
            .map_or(range.last, |anchor: NoteRange| anchor.first);
        let result: Result<String, String> = self.with_target(|target| {
            let tokens: &Vec<Vec<CopiedToken>> = clip
                .tokens
                .as_ref()
                .ok_or_else(|| String::from("internal error: the copy has no text"))?;
            let spelling: NoteSpelling = spelling_for(target.section, target.track);
            let work: WorkLine = work_line_of(target)?;
            let words_of_bars: Vec<String> = clip
                .bars
                .iter()
                .zip(tokens)
                .enumerate()
                .map(|(offset, (bar, bar_tokens))| -> Result<String, String> {
                    let moved: Vec<WrittenElement> = bar
                        .iter()
                        .map(|element| pasted(target, clip, element, offset))
                        .collect::<Result<_, String>>()?;
                    Ok(copied_words(bar_tokens, &moved, spelling)?.join(" "))
                })
                .collect::<Result<_, String>>()?;
            let copied_ticks = |bar: &Vec<WrittenElement>| -> u64 {
                bar.iter().map(|element| element.length_ticks).sum()
            };
            if clip.whole_bars {
                let (first_bar, _) = work
                    .locate(range.first)
                    .ok_or_else(|| String::from("no bar is selected"))?;
                for (offset, bar) in clip.bars.iter().enumerate() {
                    let bar_index: usize = first_bar + offset;
                    if work.bar_lengths_ticks.get(bar_index) != Some(&copied_ticks(bar)) {
                        return Err(format!(
                            "the copied bars are of another meter than bar {}, or run past the \
                             section's end",
                            bar_index + 1
                        ));
                    }
                }
                let written =
                    line_source(target.source, target.section.name(), target.track.name())
                        .ok_or_else(|| {
                            format!(
                                "\"{}\" has no line in \"{}\"",
                                target.track.name(),
                                target.section.name()
                            )
                        })?;
                return crate::section_lines::set_bars_text(
                    target.text,
                    written,
                    first_bar,
                    &words_of_bars,
                );
            }
            let anchor_text: String = selection_text(target, anchor_first, range.last)?;
            let anchor_ticks: u64 = (anchor_first..=range.last)
                .filter_map(|index: usize| work.element(index))
                .map(|element: &WorkElement| element.written.length_ticks)
                .sum();
            let pasted_ticks: u64 = clip.bars.iter().map(copied_ticks).sum();
            replace_in_bar(
                target,
                &Replacement {
                    first: anchor_first,
                    last: range.last,
                    text: format!("{anchor_text} {}", words_of_bars.join(" ")),
                    ticks: anchor_ticks + pasted_ticks,
                    what: "the pasted notes",
                },
            )
        });
        match result {
            Ok(text) => self.take(text, what),
            Err(why) => self.say(MessageKind::Problem, format!("{what}: not done. {why}.")),
        }
    }

    /// Ctrl+C or Ctrl+X on a cue line: the selected bars copied as written.
    /// Cut then writes each of them as rests, since a bar is not removed from
    /// one line alone.
    pub(super) fn copy_cue_bars(&mut self, line: &CueLine, cut: bool) {
        let first: usize = self.selection.first_bar;
        let last: usize = self.selection.last_bar.max(first);
        let copied: Result<Vec<String>, String> =
            self.section_cue_bars(line).and_then(|bars: Vec<String>| {
                bars.get(first..=last)
                    .map(<[String]>::to_vec)
                    .ok_or_else(|| {
                        format!("bars {} to {} are not in the section", first + 1, last + 1)
                    })
            });
        let bars: Vec<String> = match copied {
            Ok(bars) => bars,
            Err(why) => {
                self.say(MessageKind::Problem, format!("Not copied. {why}."));
                return;
            }
        };
        let count: usize = bars.len();
        self.clipboard_text = Some(bars.join(" | "));
        self.clip = Some(Clip::CueBars(bars));
        let what: String = format!("{count} bars of the {} copied", line.label());
        if !cut {
            self.say(MessageKind::Done, format!("{what}."));
            return;
        }
        let rests: Result<Vec<String>, String> = self
            .selected_section()
            .ok_or_else(|| String::from("no section is selected"))
            .and_then(|section| {
                (first..=last)
                    .map(|played: usize| rest_bar_text(section.bar_meters().meter_of_bar(played)))
                    .collect()
            });
        let result: Result<String, String> = rests.and_then(|rests: Vec<String>| {
            let section_name: String = self
                .shown_section_name()
                .ok_or_else(|| String::from("no section is selected"))?;
            set_cue_bars(
                self.document.text(),
                self.document.source(),
                (&section_name, line, first),
                &rests,
            )
        });
        let what: String = format!("{count} bars of the {} cut", line.label());
        match result {
            Ok(text) => self.take(text, &what),
            Err(why) => self.say(MessageKind::Problem, format!("{what}: not done. {why}.")),
        }
    }

    /// Ctrl+V on a cue line: copied cue bars replace as many bars from the
    /// first selected bar on.
    pub(super) fn paste_cue_bars(&mut self, line: &CueLine) {
        let bars: Vec<String> = match self.clip.clone() {
            Some(Clip::CueBars(bars)) => bars,
            Some(Clip::Notes(_)) => {
                self.say(
                    MessageKind::Problem,
                    String::from(
                        "The copy is notes. Copy bars of a cue line first, or paste on a line of \
                         notes.",
                    ),
                );
                return;
            }
            None => {
                self.say(
                    MessageKind::Problem,
                    String::from("Nothing is copied. Select bars and press Ctrl+C first."),
                );
                return;
            }
        };
        let first: usize = self.selection.first_bar;
        let what: String = format!("{} copied bars pasted on the {}", bars.len(), line.label());
        let result: Result<String, String> = self
            .shown_section_name()
            .ok_or_else(|| String::from("no section is selected"))
            .and_then(|section_name: String| {
                set_cue_bars(
                    self.document.text(),
                    self.document.source(),
                    (&section_name, line, first),
                    &bars,
                )
            });
        match result {
            Ok(text) => self.take(text, &what),
            Err(why) => self.say(MessageKind::Problem, format!("{what}: not done. {why}.")),
        }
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

    /// The selection widened to every element of each function it reaches
    /// into: a function is deleted whole, as a note is (EFS-5.15),
    /// and is never taken apart into plain notes.
    pub(super) fn whole_functions(&self, range: NoteRange) -> Result<NoteRange, String> {
        self.with_target(|target| {
            let Some(line) =
                crate::session_music::line_of(target.section, target.track.name(), FIRST_LAYER)
            else {
                return Ok(range);
            };
            let Some(in_text) = crate::line_edit::line_in_text(
                target.text,
                target.source,
                target.section.name(),
                target.track.name(),
                line,
                target.section.bar_meters(),
            )?
            else {
                return Ok(range);
            };
            let places = &in_text.places.elements;
            let same_token = |first: usize, second: usize| -> bool {
                places[first].span.token == places[second].span.token
                    && places[first].part_index == places[second].part_index
                    && places[first].span.form != song_text::rhythm_bar::ElementForm::Single
            };
            let mut first: usize = range.first.min(places.len().saturating_sub(1));
            while first > 0 && same_token(first - 1, first) {
                first -= 1;
            }
            let mut last: usize = range.last.min(places.len().saturating_sub(1));
            while last + 1 < places.len() && same_token(last + 1, last) {
                last += 1;
            }
            Ok(NoteRange { first, last })
        })
    }
}

/// The text of copied `bars` for the system clipboard, and how their
/// elements are written for a paste. The text is as the song writes it,
/// functions whole: a fit's notes play lengths no note value writes. A bar
/// held over full (`held_here`) is not in the text yet, so it is written
/// from its notes, as the line writer writes a bar, triplet notes grouped
/// in `trp(...)`, and has no tokens. `first` is the first copied element's
/// bar and place in `work`.
fn copied_text(
    target: &Target<'_>,
    work: &WorkLine,
    held_here: bool,
    bars: &[Vec<WrittenElement>],
    (first_bar, first_place): (usize, usize),
    spelling: NoteSpelling,
) -> Result<CopiedText, String> {
    let bar_ranges: Vec<(usize, usize)> = (first_bar..)
        .zip(bars)
        .map(|(bar_index, bar)| {
            let from: usize = work.index_of(
                bar_index,
                if bar_index == first_bar {
                    first_place
                } else {
                    0
                },
            );
            (from, from + bar.len() - 1)
        })
        .collect();
    let tokens: Option<Vec<Vec<CopiedToken>>> = if held_here {
        None
    } else {
        Some(
            bar_ranges
                .iter()
                .map(|(from, to)| copied_tokens(target, *from, *to))
                .collect::<Result<_, String>>()?,
        )
    };
    let text: String = (first_bar..)
        .zip(bars)
        .zip(&bar_ranges)
        .map(|((bar_index, bar), (from, to))| {
            if !held_here {
                return selection_text(target, *from, *to);
            }
            let octave: i8 = bar
                .first()
                .map_or(0, |element: &WrittenElement| element.octave_shift_octaves);
            bar_text_in_place(
                bar_index + 1,
                &WrittenBar {
                    elements: bar.clone(),
                },
                octave,
                spelling,
            )
            .map_err(|error| error.to_string())
        })
        .collect::<Result<Vec<String>, String>>()?
        .join(" | ");
    Ok(CopiedText { text, tokens })
}

/// Copied bars as text for the system clipboard, and how their elements are
/// written, bar by bar, for a paste (`None` for a bar held over full).
struct CopiedText {
    text: String,
    tokens: Option<Vec<Vec<CopiedToken>>>,
}

/// What a copied element plays in the target line (EFS-5.15): pitched
/// notes keep their scale steps and octaves from the new section's tonic,
/// each tonic placed by its line's clef; between a pitched and a `midi_note` line notes keep the pitches they
/// sounded at; chords into a single-note line become their roots; into a
/// sampled line only the lengths and marks go.
fn pasted(
    target: &Target<'_>,
    clip: &NoteClip,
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
    let TrackKind::Voice { voice, .. } = target.track.kind() else {
        return Err(String::from("notes are pasted into a voice track"));
    };
    // The notes as composed in the copied line; then at the same distance
    // from the target section's tonic as from the copied section's, each
    // tonic placed by its line's clef; then as the target's entry plays
    // its section.
    let target_place: Option<ChordPlace> = chord_place_of(target.section, target.track);
    let to: Option<Transposition> = target_place.map(|place: ChordPlace| place.transposition);
    let key_move: Option<Transposition> = match (clip.transposition, clip.tonic, target_place) {
        (Some(from), Some(from_tonic), Some(place)) => {
            let to_tonic: Pitch = place.clef.placed(place.own_key.tonic());
            // Semitones above C−1, less semitones above C−1: semitones.
            let semitones: i16 =
                to_tonic.semitones_above_c_minus_1() - from_tonic.semitones_above_c_minus_1();
            Some(
                Transposition::by_semitones(from.own_key(), place.own_key, semitones)
                    .map_err(|error| format!("the notes cannot be pasted here: {error}"))?,
            )
        }
        _ => None,
    };
    let moved = |pitch: &Pitch| -> Result<Pitch, String> {
        let composed: Pitch = match clip.transposition {
            Some(from) => from.undo(*pitch),
            None => Ok(*pitch),
        }
        .map_err(|error| format!("{pitch} cannot be pasted here: {error}"))?;
        let composed: Pitch = match key_move {
            Some(key_move) => key_move.apply(composed),
            None => Ok(composed),
        }
        .map_err(|error| format!("{pitch} cannot be pasted here: {error}"))?;
        match to {
            Some(to) => to.apply(composed),
            None => Ok(composed),
        }
        .map_err(|error| format!("{pitch} cannot be pasted here: {error}"))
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
        chord @ ElementContents::Chord(_) => chord.clone(),
        other => other.clone(),
    };
    let is_chord: bool = matches!(
        new_contents,
        ElementContents::Chord(_) | ElementContents::ChordWithNotes { .. }
    );
    // A chord into a single-note line becomes its root; into a MIDI note
    // track's chord line, which writes no chord numerals, its notes.
    let as_notes: bool = *voice == VoiceKind::Mono || plays_midi_notes(target.track);
    written.sound = WrittenSound::Plays(if as_notes && is_chord {
        played(
            &new_contents,
            target_for(target)?,
            target.song.numeral_standard(),
            bar_offset + 1,
        )
        .map_err(|error| error.to_string())?
    } else {
        new_contents
    });
    Ok(written)
}
