//! F1 (Arrange Song Sections) as rows: one per line of the
//! `song_composition` block, in the order written: the song's start, its
//! key and tempo changes, and its entries. Each row says which cells it
//! has and, for an entry, where the key and tempo it plays come from. What
//! an entry plays (its key, tempo, bars and chords) is read from the
//! timeline, which is built from the song as the song file's reader made
//! it, so the rows show exactly what plays.

use vocabulary::song::{Section, Song};

use crate::composition_edits::holds_only_rests;
use crate::song_source::{
    CompositionRowSource, EntryKeyChoice, LineSource, SectionSource, SongSource,
};
use crate::timeline::Timeline;

/// A cell of a row, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrangeColumn {
    Name,
    Plays,
    Key,
    Meter,
    Tempo,
}

/// Where the key or tempo an entry plays comes from: the entry's own line,
/// the section's own setting (for the tempo, only when the entry asks for it
/// with `use_section_tempo_default`), else the composition: the current song
/// key or tempo, from its start or the last change line above the entry. The
/// song file's reader takes them in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Entry,
    Section,
    Composition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartRow {
    pub key_words: Option<String>,
    pub meter_words: Option<String>,
    pub tempo_words: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeRow {
    /// The change's text line.
    pub line_index: usize,
    pub key_words: Option<String>,
    pub tempo_words: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryRow {
    /// The entry's place in the composition, and in `Timeline::entries`.
    pub entry_index: usize,
    pub section_name: String,
    pub key_origin: Origin,
    /// What the entry writes about its key: its own key,
    /// `use_section_key_default`, or nothing. With nothing written and no
    /// key line above, `key_origin` is the section, yet nothing is written.
    pub key_choice: EntryKeyChoice,
    pub tempo_origin: Origin,
    /// The entry's own tempo as written, when it has one.
    pub entry_tempo_words: Option<String>,
    /// Whether F1 may change the section's meter: only while the section
    /// writes a meter of its own and holds nothing but rests.
    pub meter_editable: bool,
}

/// A section of the song, in the sections list below the composition: its
/// own settings as written, and what follows from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionRow {
    pub section_name: String,
    pub key_words: Option<String>,
    /// `None`: the section takes its meters from a meter control line.
    pub meter_words: Option<String>,
    /// `None`: the section has no tempo of its own.
    pub tempo_words: Option<String>,
    pub count_in: bool,
    /// `None` when the song as read has no such section built.
    pub bar_count: Option<u32>,
    /// How many entries of the composition play it.
    pub entry_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrangeRow {
    Start(StartRow),
    Change(ChangeRow),
    Entry(EntryRow),
    /// The sections list, after every row of the composition.
    Section(SectionRow),
}

impl ArrangeRow {
    /// The cells the row has. The start has no name and no repeat; a
    /// change line has no meter (the meter belongs to each section).
    #[must_use]
    pub const fn columns(&self) -> &'static [ArrangeColumn] {
        match self {
            ArrangeRow::Start(_) => &[
                ArrangeColumn::Key,
                ArrangeColumn::Meter,
                ArrangeColumn::Tempo,
            ],
            ArrangeRow::Change(_) => &[
                ArrangeColumn::Name,
                ArrangeColumn::Key,
                ArrangeColumn::Tempo,
            ],
            ArrangeRow::Entry(_) => &[
                ArrangeColumn::Name,
                ArrangeColumn::Plays,
                ArrangeColumn::Key,
                ArrangeColumn::Meter,
                ArrangeColumn::Tempo,
            ],
            ArrangeRow::Section(_) => &[
                ArrangeColumn::Name,
                ArrangeColumn::Key,
                ArrangeColumn::Meter,
                ArrangeColumn::Tempo,
            ],
        }
    }

    /// Whether the row is one of the composition's (its start, a change
    /// line or an entry), not of the sections list.
    #[must_use]
    pub const fn in_composition(&self) -> bool {
        !matches!(self, ArrangeRow::Section(_))
    }
}

/// The bars of a section as written: on its first line, the barlines
/// (`|`, `|:`, `:|`, each one word) less one for each text line the line
/// takes, since each of its text lines starts with a barline. `None` when
/// the section has no line.
fn written_bar_count(text: &str, section: &SectionSource) -> Option<u32> {
    let line: &LineSource = section.lines.first()?;
    let written: Vec<&str> = text
        .split('\n')
        .skip(line.first_index)
        .take(line.last_index + 1 - line.first_index)
        .collect();
    let barlines: usize = written
        .iter()
        .flat_map(|text_line: &&str| text_line.split_whitespace())
        .filter(|word: &&str| word.contains('|'))
        .count();
    u32::try_from(barlines.checked_sub(written.len())?).ok()
}

/// The sections list: one row per section, in the order written.
fn section_rows(text: &str, source: &SongSource, song: &Song) -> Vec<ArrangeRow> {
    source
        .sections
        .iter()
        .map(|section: &SectionSource| {
            ArrangeRow::Section(SectionRow {
                section_name: section.name.clone(),
                key_words: section.key_words.clone(),
                meter_words: section.meter_words.clone(),
                tempo_words: section.tempo_words.clone(),
                count_in: section.count_in,
                // As the song built it as composed, played or not; when it
                // could not be built, its bars counted in the text.
                bar_count: song
                    .composed_section(&section.name)
                    .map(Section::bar_count)
                    .or_else(|| written_bar_count(text, section)),
                entry_count: source.composition.as_ref().map_or(0, |composition| {
                    composition
                        .entries
                        .iter()
                        .filter(|entry| entry.section_name == section.name)
                        .count()
                }),
            })
        })
        .collect()
}

/// The rows of the composition as written in `source`, for `song` (as
/// read from the same text) and its `timeline`, then the sections list.
#[must_use]
pub fn arrangement_rows(
    text: &str,
    source: &SongSource,
    song: &Song,
    timeline: &Timeline,
) -> Vec<ArrangeRow> {
    let mut rows: Vec<ArrangeRow> = composition_rows(source, song, timeline);
    rows.extend(section_rows(text, source, song));
    rows
}

/// The rows of the `song_composition` block, in the order written.
fn composition_rows(source: &SongSource, song: &Song, timeline: &Timeline) -> Vec<ArrangeRow> {
    let Some(composition) = source.composition.as_ref() else {
        return Vec::new();
    };
    // A key line between entries overrides the entries below it (Song
    // Notation, section 5).
    let mut key_line_above: bool = false;
    composition
        .rows
        .iter()
        .filter_map(|row: &CompositionRowSource| match row {
            CompositionRowSource::Start => Some(ArrangeRow::Start(StartRow {
                key_words: composition.start_key_words.clone(),
                meter_words: composition.start_meter_words.clone(),
                tempo_words: composition.start_tempo_words.clone(),
            })),
            CompositionRowSource::Change(change) => {
                key_line_above |= change.key_words.is_some();
                Some(ArrangeRow::Change(ChangeRow {
                    line_index: change.index,
                    key_words: change.key_words.clone(),
                    tempo_words: change.tempo_words.clone(),
                }))
            }
            CompositionRowSource::Entry(entry_index) => {
                let written = composition.entries.get(*entry_index)?;
                let section = source.section(&written.section_name);
                let origin = |on_entry: bool, on_section: bool| {
                    if on_entry {
                        Origin::Entry
                    } else if on_section {
                        Origin::Section
                    } else {
                        Origin::Composition
                    }
                };
                let built: Option<&Section> = song
                    .sections()
                    .iter()
                    .find(|built: &&Section| built.name() == written.section_name);
                let _ = timeline.entries.get(*entry_index)?;
                Some(ArrangeRow::Entry(EntryRow {
                    entry_index: *entry_index,
                    section_name: written.section_name.clone(),
                    // The entry's Section Key Override; else, with
                    // `use_section_key_default`, the Section Key; else a key
                    // line above, else the Section Key.
                    key_origin: match &written.key_choice {
                        EntryKeyChoice::SectionKeyOverride(_) => Origin::Entry,
                        EntryKeyChoice::UseSectionKeyDefault => Origin::Section,
                        // `use_song_key`: the key line above, else the start's.
                        EntryKeyChoice::UseSongKey => Origin::Composition,
                        EntryKeyChoice::Inherited if key_line_above => Origin::Composition,
                        EntryKeyChoice::Inherited => origin(
                            false,
                            section.is_some_and(|section| section.key_words.is_some()),
                        ),
                    },
                    // The entry's own tempo; else, with
                    // `use_section_tempo_default`, its section's; else the
                    // current song tempo.
                    tempo_origin: origin(
                        written.tempo_words.is_some(),
                        written.uses_section_tempo_default,
                    ),
                    key_choice: written.key_choice.clone(),
                    entry_tempo_words: written.tempo_words.clone(),
                    // A section with music keeps its meter, but 4/4 and 2/2
                    // may still change to C and ¢, which play the same.
                    meter_editable: section.is_some_and(|section| section.meter_words.is_some())
                        && built.is_some_and(|built| {
                            holds_only_rests(built) || has_a_sign(built.time_signature())
                        }),
                }))
            }
        })
        .collect()
}

/// Whether a meter may be drawn as a sign: 4/4 as C, 2/2 as ¢.
fn has_a_sign(meter: vocabulary::time_signature::TimeSignature) -> bool {
    matches!(
        (meter.pulses_per_bar(), meter.pulses_per_whole_note()),
        (4, 4) | (2, 2)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_document::read_song;
    use crate::timeline::EntryView;

    const ARRANGE: &str = include_str!("../../../songs_canonical/composer/arrange_song.song");

    /// The key and tempo each entry plays follow the song file's reader,
    /// the same one the text player uses: the entry's own, else the
    /// section's own, else the composition's current (its start, or the
    /// last change line above).
    #[test]
    fn each_entry_plays_the_key_and_tempo_the_song_file_gives_it() {
        let song: Song = read_song("arrange_song.song", ARRANGE).unwrap();
        let source: SongSource = SongSource::read(ARRANGE);
        let timeline: Timeline = Timeline::build(&song, &source, ARRANGE);
        let played: Vec<(String, String, u64)> = timeline
            .entries
            .iter()
            .map(|entry: &EntryView| {
                (
                    entry.section_name.clone(),
                    entry.key.map_or_else(String::new, |key| key.to_string()),
                    entry.milli_beats_per_minute,
                )
            })
            .collect();
        assert_eq!(
            played,
            vec![
                // From the start.
                (String::from("Intro"), String::from("G major"), 100_000),
                // The entry's own key; the start's tempo.
                (String::from("Riff"), String::from("A major"), 100_000),
                // The change line's key, an override of the section's own,
                // and its tempo.
                (String::from("Riff"), String::from("E major"), 120_000),
                // The change line's key; the section's own tempo wins.
                (String::from("Bridge"), String::from("E major"), 120_000),
            ]
        );
        let origins: Vec<(Origin, Origin)> = arrangement_rows(ARRANGE, &source, &song, &timeline)
            .iter()
            .filter_map(|row: &ArrangeRow| match row {
                ArrangeRow::Entry(entry) => Some((entry.key_origin, entry.tempo_origin)),
                _ => None,
            })
            .collect();
        assert_eq!(
            origins,
            vec![
                (Origin::Section, Origin::Composition),
                (Origin::Entry, Origin::Composition),
                (Origin::Composition, Origin::Composition),
                // The Bridge writes 90 beats/min, which its entry does not
                // ask for: it plays the current song tempo.
                (Origin::Composition, Origin::Composition),
            ]
        );
    }
}
