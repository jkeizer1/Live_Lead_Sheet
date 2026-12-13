//! A section's bars as composed: each bar once, with its repeat signs, as
//! the section editor renders them (EFS-5.12). The song as read writes a
//! repeat group out, once for each time it plays, and every view of it
//! counts bars that way; this says which composed bar each of those bars
//! is. It is read from the song text with the reader the editor uses for
//! repeat signs (`song_text::line_places`).

use song_text::line_places::{LinePlaces, RepeatGroup, bar_layout};
use vocabulary::song::{Song, Track, TrackKind};

use crate::line_edit::{PartInText, bars_texts, parts_of};
use crate::message_log::SaidMessage;
use crate::session::MessageKind;
use crate::song_source::{LineSource, SectionSource};

/// A repeat group as composed: `|%3 … %|`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComposedRepeat {
    /// The group's first and last composed bars (0 the section's first).
    pub first_bar: usize,
    pub last_bar: usize,
    /// How many times the group plays, counted as for `repeat n`: 2 when
    /// the opening sign writes no number.
    pub plays: u32,
}

/// The bars of one pass of a section, as composed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ComposedBars {
    /// For each bar as played (an index into `EntryView::bars`), the
    /// composed bar it is.
    pub composed_bar_of_played: Vec<usize>,
    /// In the order they are composed.
    pub repeats: Vec<ComposedRepeat>,
}

impl ComposedBars {
    /// Bars as composed: each bar of a repeat group once.
    #[must_use]
    pub fn bar_count(&self) -> usize {
        self.composed_bar_of_played
            .iter()
            .max()
            .map_or(0, |last: &usize| last + 1)
    }

    /// The first bar as played that is composed bar `composed_bar`: the one
    /// the section editor renders for it.
    #[must_use]
    pub fn first_played_bar(&self, composed_bar: usize) -> Option<usize> {
        self.composed_bar_of_played
            .iter()
            .position(|composed: &usize| *composed == composed_bar)
    }

    /// The repeat group that bar `played_bar` (as played) is in, and which
    /// time through the group it is (1 the first): the `2` of `2 of 4`.
    #[must_use]
    pub fn repeat_at(&self, played_bar: usize) -> Option<(ComposedRepeat, u32)> {
        let composed_bar: usize = *self.composed_bar_of_played.get(played_bar)?;
        let repeat: ComposedRepeat = *self.repeats.iter().find(|repeat: &&ComposedRepeat| {
            (repeat.first_bar..=repeat.last_bar).contains(&composed_bar)
        })?;
        // Each time through, the group's first bar comes round again.
        let times_through: usize = self.composed_bar_of_played[..=played_bar]
            .iter()
            .filter(|composed: &&usize| **composed == repeat.first_bar)
            .count();
        Some((repeat, u32::try_from(times_through).ok()?))
    }
}

/// A section's bars as composed, or why they cannot be rendered once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BarsAsComposed {
    /// Every line of the section has the same bars and repeat signs.
    Agreed(ComposedBars),
    /// Two lines' repeat signs differ (one composes the bars out that the
    /// other repeats), so their bars would not line up rendered once.
    LinesDiffer {
        first_track: String,
        other_track: String,
        /// For each bar each line plays, which of its bars as composed it
        /// is (0 the first): how each line's repeat signs play it.
        first_composed_bar_of_played: Vec<usize>,
        other_composed_bar_of_played: Vec<usize>,
    },
    /// The song text could not be read for its bars. A song that loads
    /// always can be; the reason is kept so the screen can say it.
    Unreadable { reason: String },
}

impl BarsAsComposed {
    /// Why the section editor writes the section's bars out, when it
    /// cannot draw them once, with how each line plays its bars as hints.
    #[must_use]
    pub fn written_out_note(&self) -> Option<SaidMessage> {
        match self {
            BarsAsComposed::Agreed(_) => None,
            BarsAsComposed::LinesDiffer {
                first_track,
                other_track,
                first_composed_bar_of_played,
                other_composed_bar_of_played,
            } => Some(SaidMessage {
                kind: MessageKind::Problem,
                text: format!(
                    "\"{first_track}\" and \"{other_track}\" have different repeat signs: bars \
                     written out. Make them the same."
                ),
                hints: vec![
                    played_bars_words(first_track, first_composed_bar_of_played),
                    played_bars_words(other_track, other_composed_bar_of_played),
                ],
            }),
            BarsAsComposed::Unreadable { reason } => Some(SaidMessage::new(
                MessageKind::Problem,
                format!("Bars written out: {reason}."),
            )),
        }
    }
}

/// `"Keys" plays its 4 bars as 1 2 3 2 3 4`, bars counted from 1.
fn played_bars_words(track_name: &str, composed_bar_of_played: &[usize]) -> String {
    let composed_bar_count: usize = composed_bar_of_played
        .iter()
        .max()
        .map_or(0, |last: &usize| last + 1);
    let played: Vec<String> = composed_bar_of_played
        .iter()
        .map(|composed_bar: &usize| (composed_bar + 1).to_string())
        .collect();
    let bars_word: &str = if composed_bar_count == 1 {
        "bar"
    } else {
        "bars"
    };
    format!(
        "\"{track_name}\" plays its {composed_bar_count} {bars_word} as {}",
        played.join(" ")
    )
}

/// The bars of `written`, one of the sections of the song `text`, which
/// the song as read plays as `played_bar_count` bars in one pass.
#[must_use]
pub fn bars_as_composed(
    song: &Song,
    text: &str,
    written: &SectionSource,
    played_bar_count: usize,
) -> BarsAsComposed {
    let mut agreed: Option<(&str, LinePlaces)> = None;
    for line in &written.lines {
        let Some(track) = song
            .tracks()
            .iter()
            .find(|track: &&Track| track.name() == line.track_name)
        else {
            return BarsAsComposed::Unreadable {
                reason: format!(
                    "section \"{}\" has a line for \"{}\", which is not a track",
                    written.name, line.track_name
                ),
            };
        };
        // A meter_control line's one bar holds the meter pattern of the
        // whole section, not a bar of music.
        if matches!(track.kind(), TrackKind::MeterControl) {
            continue;
        }
        let layout: LinePlaces = match line_layout(text, line) {
            Ok(layout) => layout,
            Err(reason) => {
                return BarsAsComposed::Unreadable {
                    reason: format!(
                        "the line of \"{}\" in section \"{}\": {reason}",
                        line.track_name, written.name
                    ),
                };
            }
        };
        match &agreed {
            None => agreed = Some((&line.track_name, layout)),
            Some((first_track, first)) => {
                if !same_bars(first, &layout) {
                    return BarsAsComposed::LinesDiffer {
                        first_track: (*first_track).to_string(),
                        other_track: line.track_name.clone(),
                        first_composed_bar_of_played: first.played_bars.clone(),
                        other_composed_bar_of_played: layout.played_bars,
                    };
                }
            }
        }
    }
    let Some((_, layout)) = agreed else {
        // No line writes bars, so none repeat: each bar is composed once.
        return BarsAsComposed::Agreed(ComposedBars {
            composed_bar_of_played: (0..played_bar_count).collect(),
            repeats: Vec::new(),
        });
    };
    if layout.played_bars.len() != played_bar_count {
        return BarsAsComposed::Unreadable {
            reason: format!(
                "section \"{}\" is written with {} bars as played, but was read with {}",
                written.name,
                layout.played_bars.len(),
                played_bar_count
            ),
        };
    }
    BarsAsComposed::Agreed(ComposedBars {
        composed_bar_of_played: layout.played_bars,
        repeats: layout
            .groups
            .iter()
            .map(|group: &RepeatGroup| ComposedRepeat {
                first_bar: group.first_bar,
                last_bar: group.last_bar,
                plays: group.plays,
            })
            .collect(),
    })
}

fn line_layout(text: &str, line: &LineSource) -> Result<LinePlaces, String> {
    let parts: Vec<PartInText> = parts_of(text, line);
    bar_layout(&bars_texts(&parts))
}

/// The same bars as composed and the same repeat groups; where the signs
/// stand in each line's text does not matter.
pub(crate) fn same_bars(first: &LinePlaces, other: &LinePlaces) -> bool {
    let groups = |layout: &LinePlaces| -> Vec<(usize, usize, u32)> {
        layout
            .groups
            .iter()
            .map(|group: &RepeatGroup| (group.first_bar, group.last_bar, group.plays))
            .collect()
    };
    first.played_bars == other.played_bars && groups(first) == groups(other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_document::read_song;
    use crate::song_source::SongSource;
    use crate::timeline::{EntryView, Timeline};

    const SONG: &str = include_str!("../../../songs_canonical/composed_bars/composed_bars.song");

    fn timeline() -> Timeline {
        let song: Song = read_song("composed_bars.song", SONG).unwrap();
        Timeline::build(&song, &SongSource::read(SONG), SONG)
    }

    fn entry<'a>(timeline: &'a Timeline, section_name: &str) -> &'a EntryView {
        timeline
            .entries
            .iter()
            .find(|entry: &&EntryView| entry.section_name == section_name)
            .unwrap()
    }

    fn agreed(entry: &EntryView) -> &ComposedBars {
        match &entry.bars_as_composed {
            BarsAsComposed::Agreed(bars) => bars,
            other => panic!("{}: {other:?}", entry.section_name),
        }
    }

    #[test]
    fn each_bar_as_played_names_its_composed_bar() {
        let timeline: Timeline = timeline();

        let plain: &ComposedBars = agreed(entry(&timeline, "Plain"));
        assert_eq!(plain.composed_bar_of_played, vec![0, 1]);
        assert_eq!(plain.repeats, Vec::<ComposedRepeat>::new());
        assert_eq!(plain.repeat_at(1), None);

        // |% I | V %| IV plays I V I V IV.
        let one_group: &EntryView = entry(&timeline, "One group");
        assert_eq!(one_group.bars.len(), 5);
        let bars: &ComposedBars = agreed(one_group);
        assert_eq!(bars.composed_bar_of_played, vec![0, 1, 0, 1, 2]);
        assert_eq!(bars.bar_count(), 3);
        let group: ComposedRepeat = ComposedRepeat {
            first_bar: 0,
            last_bar: 1,
            plays: 2,
        };
        assert_eq!(bars.repeats, vec![group]);
        assert_eq!(bars.first_played_bar(2), Some(4));
        assert_eq!(bars.repeat_at(3), Some((group, 2)));
        assert_eq!(bars.repeat_at(4), None);

        // | I |%3 IV %| V plays I IV IV IV V.
        let bars: &ComposedBars = agreed(entry(&timeline, "Three plays"));
        assert_eq!(bars.composed_bar_of_played, vec![0, 1, 1, 1, 2]);
        let group: ComposedRepeat = ComposedRepeat {
            first_bar: 1,
            last_bar: 1,
            plays: 3,
        };
        assert_eq!(bars.repeats, vec![group]);
        assert_eq!(bars.repeat_at(3), Some((group, 3)));
        assert_eq!(bars.first_played_bar(2), Some(4));

        // |% I %|%3 V %| plays I I V V V.
        let bars: &ComposedBars = agreed(entry(&timeline, "Back to back"));
        assert_eq!(bars.composed_bar_of_played, vec![0, 0, 1, 1, 1]);
        let second: ComposedRepeat = ComposedRepeat {
            first_bar: 1,
            last_bar: 1,
            plays: 3,
        };
        assert_eq!(
            bars.repeats,
            vec![
                ComposedRepeat {
                    first_bar: 0,
                    last_bar: 0,
                    plays: 2,
                },
                second
            ]
        );
        assert_eq!(bars.repeat_at(2), Some((second, 1)));
    }

    #[test]
    fn lines_with_different_repeat_signs_are_named() {
        let timeline: Timeline = timeline();
        let bars: &BarsAsComposed = &entry(&timeline, "Lines differ").bars_as_composed;
        // |% I %| plays its one bar twice; the bass writes both out.
        assert_eq!(
            *bars,
            BarsAsComposed::LinesDiffer {
                first_track: String::from("Keys"),
                other_track: String::from("Bass"),
                first_composed_bar_of_played: vec![0, 0],
                other_composed_bar_of_played: vec![0, 1],
            }
        );
        let note: SaidMessage = bars.written_out_note().unwrap();
        assert_eq!(
            note.text,
            "\"Keys\" and \"Bass\" have different repeat signs: bars written out. Make them the \
             same."
        );
        assert_eq!(
            note.hints,
            vec![
                String::from("\"Keys\" plays its 1 bar as 1 1"),
                String::from("\"Bass\" plays its 2 bars as 1 2"),
            ]
        );
    }
}
