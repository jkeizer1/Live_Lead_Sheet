//! One line of a song section: `line "Keys"  | I:q / / / | r ii7:h V7:q |`
//! becomes a vocabulary `Line` for its track, in its role (Song Notation,
//! sections 3, 4 and 5). A line may go on over several text lines: a text line starting
//! with `|` adds its bars to the line above.

use vocabulary::bar_meters::BarMeters;
use vocabulary::cue::CueDefinition;
use vocabulary::dynamics::DynamicMark;
use vocabulary::rhythm_pattern::{ElementKind, RhythmElement, RhythmPatternError};
use vocabulary::score_length::ScoreLength;
use vocabulary::song::{
    ElementContents, Line, LineElement, LineRole, SongError, Track, TrackKind, VoiceKind,
    VoiceLayerNumber,
};
use vocabulary::tempo_mark::TempoMark;

use crate::bar_again::{BarAgainCarry, check_bars_again, write_out_bars_again};
use crate::contents_text::{NoteReading, parse_voice_contents};
use crate::cue_text::parse_placed_cue;
use crate::length_words::describe_place_in_bars;
use crate::meter_mark_text::take_meter_marks;
use crate::repeat_signs::write_out_repeat_signs;
use crate::rhythm_bar::{
    BarElement, BarNotation, LineCarry, parse_bars, parse_song_fragment, parse_source_bars,
};
use crate::tempo_mark_text::take_tempo_marks;
use vocabulary::time_signature::TimeSignature;

/// One text line holding bars of a song line: the `line "Keys" | … |` line
/// itself, or a line that continues it, `| … |`.
#[derive(Debug, Clone, Copy)]
pub struct BarsText<'a> {
    pub line_number: usize,
    pub text: &'a str,
}

/// A mistake in a song line, at the file line where it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineError {
    pub line_number: usize,
    pub message: String,
}

/// Reads the bars of one line, from all its text lines in order, and checks
/// them against the track and the line's role. Bars are numbered along the
/// whole line, and a length left off carries along it.
///
/// # Errors
///
/// A message saying what is wrong and what to type instead, with the file
/// line of the bar it is in; the caller adds the file name. A mistake about
/// the whole line is placed at `line_number`, where the line starts. A cue
/// line's cues are read against `cue_definitions`.
pub fn build_line(
    track: &Track,
    role: LineRole,
    line_number: usize,
    parts: &[BarsText],
    bar_meters: impl Into<BarMeters>,
    reading: NoteReading,
    cue_definitions: &[CueDefinition],
) -> Result<Line, LineError> {
    let bar_meters: BarMeters = bar_meters.into();
    let mut bars: Vec<Vec<BarElement>> = Vec::new();
    // The file line each bar is written on, by bar index.
    let mut bar_line_numbers: Vec<usize> = Vec::new();
    let mut carry: LineCarry = LineCarry::start_of_line();
    let takes_tempo_marks: bool = takes_tempo_marks(track, role);
    let mut tempo_marks: Vec<TempoMark> = Vec::new();
    let mut bar_again: BarAgainCarry = BarAgainCarry::default();
    for part in parts {
        let at_part = |message: String| LineError {
            line_number: part.line_number,
            message,
        };
        // Repeat signs are written out first, so every bar below is a bar of the line.
        let written_out: String = write_out_repeat_signs(part.text).map_err(at_part)?;
        // A `%` bar needs a bar before it, which the signs decide.
        check_bars_again(part.text, bars.len(), &mut bar_again).map_err(at_part)?;
        // A bar may start with a meter mark, then a tempo mark; the meters
        // were read before the lines, and the bar parser reads what is left.
        let written_out: String =
            take_meter_marks(&written_out, bars.len(), takes_tempo_marks).map_err(at_part)?;
        let (written_out, part_marks): (String, Vec<TempoMark>) = take_tempo_marks(
            &written_out,
            bars.len(),
            bar_meters.first().beat_length(),
            takes_tempo_marks,
        )
        .map_err(at_part)?;
        tempo_marks.extend(part_marks);
        // A `%` bar is written out as the bar before it; its tempo mark, if
        // any, was taken above and stays its own.
        let written_out: String =
            write_out_bars_again(&written_out, &mut bar_again).map_err(at_part)?;
        let read: Result<Vec<Vec<BarElement>>, String> =
            read_bars(&written_out, bars.len(), &bar_meters, role, &mut carry);
        let part_bars: Vec<Vec<BarElement>> = read.map_err(at_part)?;
        bar_line_numbers.extend(std::iter::repeat_n(part.line_number, part_bars.len()));
        bars.extend(part_bars);
    }
    if bars.is_empty() {
        return Err(LineError {
            line_number,
            message: String::from(
                "this line has no bars. Write them after the name or on the lines below, \
                 e.g. | I:q / / / |",
            ),
        });
    }
    // The file line of the bar holding `start_ticks`. A place past the last
    // bar (an error about the line's end) is on the last bar's line; only a
    // line number for a message, so no value is invented.
    let line_at = |start_ticks: u64| -> usize {
        let bar_index: usize = bar_meters.bar_at(start_ticks).0;
        bar_line_numbers
            .get(bar_index)
            .or(bar_line_numbers.last())
            .copied()
            .unwrap_or(line_number)
    };
    let mut elements: Vec<LineElement> = Vec::new();
    // The contents of the last sounding element, for a `/` (Song Notation,
    // section 4). Voices only.
    let mut carried: Option<Carried> = None;
    for (bar_index, bar) in bars.iter().enumerate() {
        // Ticks from the start of the line to the start of this bar; a line
        // is at most a section's bars, so this cannot overflow.
        let bar_start_ticks: u64 = bar_meters.bar_start_ticks(bar_index);
        for placed in bar {
            let start_ticks: u64 = bar_start_ticks + placed.start_ticks;
            let at = |message: String| LineError {
                line_number: line_at(start_ticks),
                message,
            };
            let place: String = describe_place_in_bars(start_ticks, &bar_meters, 0);
            let contents: Option<ElementContents> = contents_of(
                track,
                role,
                placed,
                (reading, cue_definitions),
                &mut carried,
            )
            .map_err(|why| at(format!("{place}: {why}")))?;
            let element: RhythmElement = RhythmElement::new(
                ScoreLength::from_ticks(start_ticks),
                ScoreLength::from_ticks(placed.length_ticks),
                placed.kind,
                placed.marks,
                placed.tied_to_next,
            )
            .map_err(|error| at(format!("{place}: {error}")))?;
            elements.push(
                LineElement::new(element, contents)
                    .map(|line_element: LineElement| {
                        line_element
                            .with_octave_shift_octaves(placed.octave_shift_octaves)
                            .with_octave_sign_written(placed.octave_sign_written)
                    })
                    .map_err(|error| at(describe_song_error(&error, &bar_meters)))?,
            );
        }
    }
    let bar_count: u32 = u32::try_from(bars.len()).map_err(|_| LineError {
        line_number,
        message: String::from("this line has too many bars. Split the section"),
    })?;
    Line::new(track, role, bar_meters.clone(), bar_count, elements)
        .and_then(|line: Line| line.with_tempo_marks(tempo_marks))
        .map_err(|error| LineError {
            line_number: error_start_ticks(&error).map_or(line_number, line_at),
            message: describe_song_error(&error, &bar_meters),
        })
}

/// The elements typed for part of a bar of a line of `track` in `role` (E
/// in the Section Editor), read as the line reads them, each starting from
/// the start of what was typed. The bar's length is not checked: the
/// editor fills the bar with rests or holds it over full.
///
/// # Errors
///
/// A message saying what is wrong and what to type instead.
pub fn fragment_elements(
    track: &Track,
    role: LineRole,
    text: &str,
    bar_meter: TimeSignature,
    (reading, cue_definitions): (NoteReading, &[CueDefinition]),
    octave_shift_octaves: i8,
) -> Result<Vec<LineElement>, String> {
    let mut carry: LineCarry = LineCarry::with_octave_shift(octave_shift_octaves);
    let placed: Vec<BarElement> = parse_song_fragment(text, bar_meter, &mut carry)?;
    let mut carried: Option<Carried> = None;
    placed
        .iter()
        .map(|placed: &BarElement| {
            let contents: Option<ElementContents> = contents_of(
                track,
                role,
                placed,
                (reading, cue_definitions),
                &mut carried,
            )?;
            let element: RhythmElement = RhythmElement::new(
                ScoreLength::from_ticks(placed.start_ticks),
                ScoreLength::from_ticks(placed.length_ticks),
                placed.kind,
                placed.marks,
                placed.tied_to_next,
            )
            .map_err(|error| error.to_string())?;
            LineElement::new(element, contents)
                .map(|line_element: LineElement| {
                    line_element
                        .with_octave_shift_octaves(placed.octave_shift_octaves)
                        .with_octave_sign_written(placed.octave_sign_written)
                })
                .map_err(|error| error.to_string())
        })
        .collect()
}

/// Reads the bars of `text`, which starts at bar `first_bar_index`.
fn read_bars(
    text: &str,
    first_bar_index: usize,
    bar_meters: &BarMeters,
    role: LineRole,
    carry: &mut LineCarry,
) -> Result<Vec<Vec<BarElement>>, String> {
    // A sample source writes contents and no lengths: its elements share
    // each bar evenly. Every other line writes both.
    if matches!(role, LineRole::SampleSource(_)) {
        return parse_source_bars(text, first_bar_index, bar_meters);
    }
    let notation: BarNotation = if role == LineRole::Dynamics {
        BarNotation::Dynamics
    } else {
        BarNotation::SongLine
    };
    parse_bars(text, first_bar_index, bar_meters, notation, carry)
}

/// Only the lead track's first voice layer takes tempo marks.
fn takes_tempo_marks(track: &Track, role: LineRole) -> bool {
    matches!(track.kind(), TrackKind::Voice { lead: true, .. })
        && role == LineRole::VoiceLayer(VoiceLayerNumber::FIRST)
}

/// Where in the line a whole-line error points, if it names a place.
fn error_start_ticks(error: &SongError) -> Option<u64> {
    match error {
        SongError::ElementWithoutContents { start_ticks, .. }
        | SongError::ContentsNotAllowed { start_ticks, .. }
        | SongError::ContentsOnRest { start_ticks }
        | SongError::DynamicsNeedsAMark { start_ticks, .. }
        | SongError::DynamicRampWithoutTarget { start_ticks, .. }
        | SongError::Rhythm(RhythmPatternError::TieWithoutNote { start_ticks, .. }) => {
            Some(*start_ticks)
        }
        _ => None,
    }
}

/// What a `/` plays again: what the sounding element before it wrote, or,
/// when that element took its notes from the sample source (`:q`), the
/// source again, sampled at the `/`'s own place.
#[derive(Debug, Clone)]
enum Carried {
    Written(ElementContents),
    FromSource,
}

/// What one element carries, by the kind of track; `carried` is updated.
/// A sounding element with no contents is a `/`.
fn contents_of(
    track: &Track,
    role: LineRole,
    placed: &BarElement,
    (reading, cue_definitions): (NoteReading, &[CueDefinition]),
    carried: &mut Option<Carried>,
) -> Result<Option<ElementContents>, String> {
    if placed.kind == ElementKind::Rest {
        // The bar parser gives a rest no contents: `r` is all it writes.
        return Ok(None);
    }
    if role == LineRole::Dynamics {
        // The bar parser has already checked the word.
        return placed
            .contents_text
            .as_deref()
            .and_then(DynamicMark::from_text)
            .map(|mark: DynamicMark| Some(ElementContents::Dynamic(mark)))
            .ok_or_else(|| String::from("a dynamics line holds pp, p, mp, mf, f, ff, <, > or r"));
    }
    if let LineRole::CueLine(_) = role {
        // A cue line holds cues by name, read against `cue_definitions`.
        return match (&placed.contents_text, placed.from_source) {
            (Some(text), false) => {
                parse_placed_cue(text, cue_definitions).map(|cue| Some(ElementContents::Cue(cue)))
            }
            _ => Err(String::from(
                "a cue line holds cues by their names in quotes, and r for a rest, e.g. \
                 \"start\":w",
            )),
        };
    }
    if placed.from_source {
        // `:q` plays what the sample source holds when it starts. A later
        // `/` plays again what this element did: it samples the source.
        return match track.kind() {
            TrackKind::Voice { .. } => {
                *carried = Some(Carried::FromSource);
                Ok(None)
            }
            TrackKind::ClockAndTransport => {
                Err(String::from("only a voice track has a sample_source"))
            }
        };
    }
    match (track.kind(), &placed.contents_text) {
        (TrackKind::Voice { voice, .. }, Some(text)) => {
            let contents: ElementContents = parse_voice_contents(text, *voice, reading)?;
            *carried = Some(Carried::Written(contents.clone()));
            Ok(Some(contents))
        }
        // `/` repeats a chord only, as slash notation does in a lead sheet
        // (Song Notation, section 4).
        (TrackKind::Voice { voice, .. }, None) => match carried {
            Some(Carried::Written(
                contents @ (ElementContents::Chord(_) | ElementContents::ChordWithNotes { .. }),
            )) => Ok(Some(contents.clone())),
            Some(Carried::Written(_)) => Err(String::from(
                "a / repeats a chord only. Write the note again, e.g. C2:q",
            )),
            Some(Carried::FromSource) => Err(String::from(
                "a / repeats a chord only, not a rhythm element. Write ?:q again",
            )),
            None => Err(match voice {
                VoiceKind::Poly => {
                    "a / repeats the chord before it, and none comes before it in this line. \
                    Write the chord, e.g. I:q"
                }
                VoiceKind::Mono => "a / repeats a chord only. Write the note, e.g. C2:q",
            }
            .to_string()),
        },
        // A clock track with anything is refused later, for the whole line.
        (TrackKind::ClockAndTransport, _) => Ok(None),
    }
}

/// A song error in the musician's words: where in the line, in bars and
/// beats, rather than ticks.
fn describe_song_error(error: &SongError, bar_meters: &BarMeters) -> String {
    match error {
        SongError::ElementWithoutContents {
            track_name,
            start_ticks,
        } => format!(
            "{}: track \"{track_name}\" needs this note to say what it plays. Write it \
             before the length, e.g. C2:q",
            describe_place_in_bars(*start_ticks, bar_meters, 0)
        ),
        SongError::ContentsNotAllowed {
            track_name,
            start_ticks,
            why,
        } => format!(
            "{}: track \"{track_name}\" cannot play that: {why}",
            describe_place_in_bars(*start_ticks, bar_meters, 0)
        ),
        SongError::RestInSampleSource { start_ticks, .. } => format!(
            "{}: a sample_source line holds chords or notes, not rests. Put the rests on the \
             rhythm line below it, e.g. r:q",
            describe_place_in_bars(*start_ticks, bar_meters, 0)
        ),
        SongError::ContentsOnRest { start_ticks } => format!(
            "{}: a rest plays nothing. Write r, or a note instead of the rest",
            describe_place_in_bars(*start_ticks, bar_meters, 0)
        ),
        SongError::Rhythm(RhythmPatternError::TieWithoutNote { start_ticks, .. }) => format!(
            "the tie at {} has no note after it to join. Remove the ~ or put a note after it",
            describe_place_in_bars(*start_ticks, bar_meters, 0)
        ),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vocabulary::song::{Clef, TrackNotes};
    use vocabulary::time_signature::TimeSignature;

    fn four_four() -> TimeSignature {
        TimeSignature::new(4, 4).unwrap()
    }

    fn first_layer() -> LineRole {
        LineRole::VoiceLayer(vocabulary::song::VoiceLayerNumber::FIRST)
    }

    /// The bars all on the `line` line itself, line 1 of the file.
    fn one(text: &str) -> Vec<BarsText<'_>> {
        vec![BarsText {
            line_number: 1,
            text,
        }]
    }

    /// A pitched line in a C major section, played as composed; a MIDI
    /// note track as written.
    fn reading_of(track: &Track) -> NoteReading {
        match track.kind() {
            TrackKind::Voice {
                notes: TrackNotes::Pitched,
                ..
            } => {
                let c_major: vocabulary::key::Key = vocabulary::key::Key::new(
                    vocabulary::pitch::NoteName::new(
                        vocabulary::pitch::NoteLetter::C,
                        vocabulary::pitch::Accidental::Natural,
                    ),
                    vocabulary::key::Mode::Major,
                );
                NoteReading::Pitched {
                    transposition: vocabulary::transposition::Transposition::none(c_major),
                    numeral_standard: vocabulary::numeral_standard::NumeralStandard::KeyDependent,
                }
            }
            _ => NoteReading::MidiNotes,
        }
    }

    fn keys() -> Track {
        Track::new(
            "Keys",
            TrackKind::Voice {
                voice: VoiceKind::Poly,
                notes: TrackNotes::Pitched,
                clef: Clef::Grand,
                lead: true,
                voice_layer_names: Vec::new(),
            },
        )
        .unwrap()
    }

    fn bass() -> Track {
        Track::new(
            "Bass",
            TrackKind::Voice {
                voice: VoiceKind::Mono,
                notes: TrackNotes::MidiNote,
                clef: Clef::Bass,
                lead: false,
                voice_layer_names: Vec::new(),
            },
        )
        .unwrap()
    }

    #[test]
    fn a_slash_repeats_a_chord_and_not_a_note() {
        let line: Line = build_line(
            &keys(),
            first_layer(),
            1,
            &one("| I:q /:q /:q /:q | r:q ii7:h V7:q |"),
            four_four(),
            reading_of(&keys()),
            &[],
        )
        .unwrap();
        assert_eq!(line.bar_count(), 2);
        // Six sounding elements carry the chord; the rest carries nothing.
        let carrying: usize = line
            .elements()
            .iter()
            .filter(|element| element.contents().is_some())
            .count();
        assert_eq!(carrying, 6);
        let error: String = build_line(
            &bass(),
            first_layer(),
            1,
            &one("| C2:q /:q C2:h |"),
            four_four(),
            reading_of(&bass()),
            &[],
        )
        .unwrap_err()
        .message;
        assert!(error.contains("a / repeats a chord only"), "{error}");
    }

    #[test]
    fn a_slash_with_nothing_before_it_is_refused() {
        let error: String = build_line(
            &keys(),
            first_layer(),
            1,
            &one("| /:q /:q /:q /:q |"),
            four_four(),
            reading_of(&keys()),
            &[],
        )
        .unwrap_err()
        .message;
        assert!(
            error.starts_with("bar 1 beat 1: a / repeats the chord before it"),
            "{error}"
        );
    }

    #[test]
    fn a_chord_on_a_mono_voice_is_explained_at_its_place() {
        let error: String = build_line(
            &bass(),
            first_layer(),
            1,
            &one("| C2:q C2:q C2:q ii7:q |"),
            four_four(),
            reading_of(&bass()),
            &[],
        )
        .unwrap_err()
        .message;
        assert!(error.starts_with("bar 1 beat 4:"));
        assert!(error.contains("one note"));
    }

    #[test]
    fn a_short_bar_is_explained_in_note_values() {
        let error: String = build_line(
            &keys(),
            first_layer(),
            1,
            &one("| I:q /:q /:q |"),
            four_four(),
            reading_of(&keys()),
            &[],
        )
        .unwrap_err()
        .message;
        assert!(error.contains("bar 1 is 4/4 and short by a quarter note"));
    }

    #[test]
    fn a_line_goes_on_over_several_text_lines_numbering_bars_along_it() {
        let parts: [BarsText; 2] = [
            BarsText {
                line_number: 20,
                text: "| C2:q C2:q C2:q C2:q | G2:h G2:h |",
            },
            BarsText {
                line_number: 21,
                text: "| A2:w | A2:w |",
            },
        ];
        let line: Line = build_line(
            &bass(),
            first_layer(),
            20,
            &parts,
            four_four(),
            reading_of(&bass()),
            &[],
        )
        .unwrap();
        assert_eq!(line.bar_count(), 4);
        assert!(line.elements().last().unwrap().contents().is_some());
    }

    #[test]
    fn a_mistake_is_placed_at_the_text_line_of_its_bar() {
        // Bar 3 is short: on line 21, named bar 3 of the whole line.
        let short: [BarsText; 2] = [
            BarsText {
                line_number: 20,
                text: "| C2:q C2:q C2:q C2:q | C2:w |",
            },
            BarsText {
                line_number: 21,
                text: "| C2:q C2:q C2:q |",
            },
        ];
        let error: LineError = build_line(
            &bass(),
            first_layer(),
            20,
            &short,
            four_four(),
            reading_of(&bass()),
            &[],
        )
        .unwrap_err();
        assert_eq!(error.line_number, 21);
        assert!(
            error.message.starts_with("bar 3 is 4/4 and short"),
            "{}",
            error.message
        );
        // A chord on the bass in bar 3: on line 21 too.
        let chord: [BarsText; 2] = [
            BarsText {
                line_number: 20,
                text: "| C2:q C2:q C2:q C2:q | C2:w |",
            },
            BarsText {
                line_number: 21,
                text: "| C2:q ii7:q C2:h |",
            },
        ];
        let error: LineError = build_line(
            &bass(),
            first_layer(),
            20,
            &chord,
            four_four(),
            reading_of(&bass()),
            &[],
        )
        .unwrap_err();
        assert_eq!(error.line_number, 21);
        assert!(
            error.message.starts_with("bar 3 beat 2:"),
            "{}",
            error.message
        );
    }

    #[test]
    fn a_tie_across_the_join_of_two_text_lines_is_one_note() {
        let parts: [BarsText; 2] = [
            BarsText {
                line_number: 5,
                text: "| C2:h C2:h~ |",
            },
            BarsText {
                line_number: 6,
                text: "| C2:h C2:h |",
            },
        ];
        let line: Line = build_line(
            &bass(),
            first_layer(),
            5,
            &parts,
            four_four(),
            reading_of(&bass()),
            &[],
        )
        .unwrap();
        assert_eq!(line.bar_count(), 2);
    }

    #[test]
    fn a_line_with_no_bars_says_where_to_write_them() {
        let error: LineError = build_line(
            &bass(),
            first_layer(),
            7,
            &[],
            four_four(),
            reading_of(&bass()),
            &[],
        )
        .unwrap_err();
        assert_eq!(error.line_number, 7);
        assert!(error.message.starts_with("this line has no bars"));
    }

    #[test]
    fn a_chord_with_its_length_run_on_is_told_to_add_the_colon() {
        let error: String = build_line(
            &keys(),
            first_layer(),
            1,
            &one("| Iq / / / |"),
            four_four(),
            reading_of(&keys()),
            &[],
        )
        .unwrap_err()
        .message;
        assert!(
            error.contains(
                "\"Iq\" is not a chord. A chord needs a colon before its length: write I:q"
            ),
            "{error}"
        );
        let dotted: String = build_line(
            &keys(),
            first_layer(),
            1,
            &one("| ii7h. V7:q |"),
            four_four(),
            reading_of(&keys()),
            &[],
        )
        .unwrap_err()
        .message;
        assert!(dotted.contains("write ii7:h."), "{dotted}");
    }

    #[test]
    fn every_text_line_of_a_line_writes_its_lengths() {
        let parts: [BarsText; 2] = [
            BarsText {
                line_number: 3,
                text: "| C2:h G2:h |",
            },
            BarsText {
                line_number: 4,
                text: "| A2:h F2:h |",
            },
        ];
        let line: Line = build_line(
            &bass(),
            first_layer(),
            3,
            &parts,
            four_four(),
            reading_of(&bass()),
            &[],
        )
        .unwrap();
        assert_eq!(
            line.elements()[3].element().length().ticks(),
            vocabulary::ticks::TICKS_PER_HALF_NOTE
        );
    }

    #[test]
    fn a_second_voice_layer_is_a_line_of_its_own() {
        let second: LineRole =
            LineRole::VoiceLayer(vocabulary::song::VoiceLayerNumber::new(2).unwrap());
        let line: Line = build_line(
            &keys(),
            second,
            1,
            &one("| r:h A4:h |"),
            four_four(),
            reading_of(&keys()),
            &[],
        )
        .unwrap();
        assert_eq!(line.role(), second);
        let error: String = build_line(
            &bass(),
            second,
            1,
            &one("| C2:w |"),
            four_four(),
            reading_of(&bass()),
            &[],
        )
        .unwrap_err()
        .message;
        assert!(error.contains("only voice layer 1"), "{error}");
    }
}
