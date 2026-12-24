//! The song file: `song "Name"`, its `track` blocks, and its `section`
//! blocks with a `line` for each track, or for each voice layer of a track
//! (Song Notation, section 5).
//!
//! A file with any mistake does not load, not even partly (EFS-6.3): the
//! result is the song or all the mistakes found, in line order.

use vocabulary::bar_meters::BarMeters;
use vocabulary::cue::CueDefinition;
use vocabulary::key::Key;
use vocabulary::modifier::{Modifier, Modifiers};
use vocabulary::numeral_standard::NumeralStandard;
use vocabulary::score_length::ScoreLength;
use vocabulary::song::{
    ChordPlace, Clef, CueLineNumber, Line, LineRole, Section, Song, SongError, Track, TrackKind,
    TrackNotes, VoiceKind, VoiceLayerName, VoiceLayerNumber,
};
use vocabulary::tempo::{Tempo, TempoError};
use vocabulary::ticks::TICKS_PER_QUARTER_NOTE;
use vocabulary::time_signature::{MeterSign, TimeSignature};
use vocabulary::transposition::Transposition;

use crate::contents_text::{NoteReading, parse_key};
use crate::cue_text::parse_cue_definition;
use crate::meter_mark_text::lead_bar_meters;
use crate::parse_error::ParseError;
use crate::song_line::{BarsText, build_line};
use crate::text_line::{
    Word, is_meter_figures, keyword_rest, parse_meter, parse_meter_with_sign, quoted_prefix,
    without_comment, words,
};

/// A track block while it is being read.
struct OpenTrack {
    name: String,
    line_number: usize,
    type_name: Option<String>,
    /// `notes pitched` or `notes midi_note`.
    notes: Option<TrackNotes>,
    clef: Option<Clef>,
    lead: bool,
    voice_layer_names: Vec<VoiceLayerName>,
    /// How many mistakes were reported when the block began; more by its
    /// end means it was reported on and is not checked again.
    errors_at_start: usize,
}

/// A line of a section as written, built once the section's meter is known.
/// Its bars may be on the `line` line and on the text lines after it that
/// start with `|`.
struct RawLine {
    track_name: String,
    /// `voice_layer n` when written after the track's name.
    voice_layer: Option<VoiceLayerNumber>,
    /// `sample_source` written after the track's name (and voice layer).
    sample_source: bool,
    /// `dynamics` written after the track's name: the line holds levels.
    dynamics: bool,
    /// `cue_line n` (or `cue_line`, line 1) written after the track's name:
    /// the line places cues.
    cue_line: Option<CueLineNumber>,
    line_number: usize,
    parts: Vec<RawBarsText>,
}

/// One text line of a line's bars, as written.
struct RawBarsText {
    line_number: usize,
    text: String,
}

/// The entry commands that choose what an entry plays (Song Notation,
/// section 5): `use_section_key_default` and `use_section_tempo_default`
/// play the section's own settings; `use_song_key` plays the current song
/// key.
#[derive(Debug, Clone, Copy, Default)]
struct SectionDefaults {
    key: bool,
    tempo: bool,
    /// `use_song_key`: the current song key, the key line above the entry,
    /// else the song's starting key.
    song_key: bool,
}

/// A section block while it is being read.
struct OpenSection {
    name: String,
    line_number: usize,
    count_in: bool,
    repeat_count: Option<u32>,
    key: Option<Key>,
    /// `use_section_key_default` and `use_section_tempo_default`: on a song
    /// composition entry, play the section's own key or tempo. Refused
    /// anywhere else.
    section_defaults: SectionDefaults,
    time_signature: Option<TimeSignature>,
    /// The meters after the first of a pattern (`meter 4/4 3/4`): the bars
    /// take the first, then these, in turn. Empty for one meter.
    meter_pattern_rest: Vec<TimeSignature>,
    /// `meter C` or `meter CC`: the meter drawn as C or ¢.
    meter_sign: MeterSign,
    /// `grouping 2+2+3` written after the meter, as written: the pulses of
    /// each group.
    beat_grouping: Option<Vec<u8>>,
    tempo: Option<WrittenTempo>,
    lines: Vec<RawLine>,
    /// True right after a `line` or its continuation: a text line starting
    /// with `|` then adds bars to that line.
    continuing_line: bool,
    errors_at_start: usize,
}

impl OpenSection {
    /// A block with nothing written yet.
    fn new(name: &str, line_number: usize, errors_at_start: usize) -> OpenSection {
        OpenSection {
            name: name.to_string(),
            line_number,
            count_in: false,
            repeat_count: None,
            key: None,
            section_defaults: SectionDefaults::default(),
            time_signature: None,
            meter_pattern_rest: Vec::new(),
            meter_sign: MeterSign::Numbers,
            beat_grouping: None,
            tempo: None,
            lines: Vec::new(),
            continuing_line: false,
            errors_at_start,
        }
    }
}

/// What an entry, or a key line, writes about its key (Song Notation,
/// section 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WrittenKey {
    /// Nothing written: the key line above, else the section's own key.
    Unwritten,
    /// `key D major`: an override on an entry, or a key line's key.
    Own(Key),
    /// `use_section_key_default`: the Section Key, whatever key line is
    /// above.
    SectionKey,
    /// `use_song_key`: the current song key, the key line above, else the
    /// song's starting key.
    SongKey,
}

impl WrittenKey {
    fn of(key: Option<Key>, commands: SectionDefaults) -> WrittenKey {
        match (key, commands.key, commands.song_key) {
            (Some(key), _, _) => WrittenKey::Own(key),
            (None, true, _) => WrittenKey::SectionKey,
            (None, false, true) => WrittenKey::SongKey,
            (None, false, false) => WrittenKey::Unwritten,
        }
    }

    /// The key that overrides the section's own under `base`; `None`: the
    /// section plays its own key.
    fn override_under(self, base: &CompositionBase) -> Option<Key> {
        match self {
            WrittenKey::Own(key) => Some(key),
            WrittenKey::SectionKey => None,
            WrittenKey::SongKey => Some(base.key_line.unwrap_or(base.key)),
            WrittenKey::Unwritten => base.key_line,
        }
    }
}

/// One entry of the `song_composition` block: a section to play, how many
/// times, and the key or tempo it plays in if the entry changes them.
struct CompositionEntry {
    name: String,
    line_number: usize,
    repeat_count: u32,
    key: WrittenKey,
    tempo: Option<WrittenTempo>,
    /// `use_section_tempo_default`: the section's own tempo.
    uses_section_tempo_default: bool,
    /// True for a `key` or `tempo` line standing between entries: it plays
    /// nothing, and every entry after it takes its values as the base.
    rebase: bool,
}

/// The `song_composition` block while it is being read: the key, meter and
/// tempo the song starts in (read like a section's settings), then the
/// entries in play order.
struct OpenComposition {
    line_number: usize,
    start: OpenSection,
    entries: Vec<CompositionEntry>,
    closed: bool,
}

/// What an entry of the composition changes in the section it plays: the
/// key, which wins over the section's own, and the tempo, which is the
/// entry's own, the section's when the entry asks for it, else the current
/// song tempo (Song Notation, section 5).
#[derive(Default)]
struct EntryOverrides {
    key: Option<Key>,
    tempo: Option<WrittenTempo>,
    /// `use_section_tempo_default`: play the section's own tempo.
    uses_section_tempo: bool,
}

/// A tempo as the song file writes it. How long a beat is comes from the
/// section's meter, which may be written after the tempo, so the conversion
/// waits until the section closes.
#[derive(Debug, Clone)]
enum WrittenTempo {
    BeatsPerMinute(MilliBeats),
}

/// The number of a written tempo: whole milli-beats (1000 mbeats = 1 beat)
/// for exactness, with the text as typed for messages.
#[derive(Debug, Clone)]
struct MilliBeats {
    milli_beats: u64,
    text: String,
}

impl WrittenTempo {
    fn to_tempo(&self, time_signature: TimeSignature) -> Result<Tempo, String> {
        let beat_length: ScoreLength = time_signature.beat_length();
        let (result, written): (Result<Tempo, TempoError>, String) = match self {
            WrittenTempo::BeatsPerMinute(number) => (
                Tempo::from_milli_beats_per_minute(number.milli_beats, beat_length),
                format!("{} beats/min", number.text),
            ),
        };
        result.map_err(|error| match error {
            TempoError::Zero => format!("a tempo of {written} never plays. Use more than 0"),
            TempoError::TooFast { .. } | TempoError::BeatsTooFast { .. } => {
                format!("{written} is too fast")
            }
            TempoError::BeatNotWholeMilliQuarters { .. } => {
                format!(
                    "{written} in {}/{}: {error}",
                    time_signature.pulses_per_bar(),
                    time_signature.pulses_per_whole_note()
                )
            }
        })
    }
}

/// The key and tempo the composition is in at an entry: its starting values,
/// then those of each `key` or `tempo` line above the entry. A section with
/// no key or tempo of its own plays in these. The tempo is kept with the
/// meter whose beat it counts, so it can be given the beat of a section's
/// meter and stay the same beats per minute.
#[derive(Clone)]
struct CompositionBase {
    /// The key a section with no key of its own plays in.
    key: Key,
    /// The key of the last key line between entries: an override for every
    /// entry below it (Song Notation, section 5). The starting key is not.
    key_line: Option<Key>,
    tempo: Tempo,
    /// The meter whose beat `tempo` counts: the composition's own meter.
    beat_meter: TimeSignature,
}

/// A tempo kept as beats per minute and given the beat of another meter. In
/// the same meter this is the same tempo.
///
/// ticks/beat of the old meter: `mbeats/min = mq/min × 5040 ticks/q ÷ L_beat
/// ticks/beat` (exact: the old tempo was a whole number of mq/min made from
/// whole mbeats/min).
fn tempo_in_meter(
    base_tempo: Tempo,
    base_time_signature: TimeSignature,
    time_signature: TimeSignature,
) -> Result<Tempo, String> {
    let old_beat_ticks: u64 = base_time_signature.beat_length().ticks();
    let milli_beats_per_minute: u64 = base_tempo
        .milli_quarters_per_minute()
        .saturating_mul(TICKS_PER_QUARTER_NOTE)
        / old_beat_ticks;
    let text: String = milli_beats_text(milli_beats_per_minute);
    WrittenTempo::BeatsPerMinute(MilliBeats {
        milli_beats: milli_beats_per_minute,
        text,
    })
    .to_tempo(time_signature)
}

/// 120000 → "120", 112500 → "112.5": a tempo's number as the song writes it.
fn milli_beats_text(milli_beats: u64) -> String {
    let whole: u64 = milli_beats / 1000;
    let thousandths: u64 = milli_beats % 1000;
    if thousandths == 0 {
        whole.to_string()
    } else {
        let decimals: String = format!("{thousandths:03}");
        format!("{whole}.{}", decimals.trim_end_matches('0'))
    }
}

/// `use_section_key_default` is only for a song composition entry.
const SECTION_KEY_DEFAULT_ON_ENTRY_ONLY: &str = "use_section_key_default belongs on a song \
     composition entry, where it plays the section's own key. Here write a key, e.g. key C major";

/// The entry command that plays the Section Key (Song Notation, section 5).
const USE_SECTION_KEY_DEFAULT: &str = "use_section_key_default";

/// The entry command that plays the current song key: the key line above
/// the entry, else the song's starting key.
const USE_SONG_KEY: &str = "use_song_key";

/// `use_song_key` is only for a song composition entry.
const SONG_KEY_ON_ENTRY_ONLY: &str = "use_song_key belongs on a song composition entry, where \
     it plays the current song key. Here write a key, e.g. key C major";

/// The entry command that plays the section's own tempo (Song Notation,
/// section 5).
const USE_SECTION_TEMPO_DEFAULT: &str = "use_section_tempo_default";

/// `use_section_tempo_default` is only for a song composition entry.
const SECTION_TEMPO_DEFAULT_ON_ENTRY_ONLY: &str = "use_section_tempo_default belongs on a \
     song composition entry, where it plays the section's own tempo. Here write a tempo, e.g. \
     tempo 120 beats/min";

/// An entry plays either its own tempo or its section's, not both.
const TEMPO_AND_SECTION_TEMPO_DEFAULT: &str = "an entry writes either a tempo or \
     use_section_tempo_default, not both. Keep the one it should play";

/// An entry plays one key: its own, its Section Key, or the song key.
const KEY_AND_SECTION_KEY_DEFAULT: &str = "an entry writes one of key, \
     use_section_key_default or use_song_key, not two. Keep the one it should play";

struct SongReader<'a> {
    file_name: &'a str,
    errors: Vec<ParseError>,
    song_name: Option<(String, usize)>,
    /// The `chord_numeral_standard` line, once read.
    numeral_standard: Option<NumeralStandard>,
    /// True once a `chord_numeral_standard` line is written, even one that
    /// was refused, so its absence is not reported as well.
    numeral_standard_written: bool,
    tracks: Vec<Track>,
    /// Tracks that were written but are not usable, so their lines are not
    /// also reported.
    failed_track_names: Vec<String>,
    track: Option<OpenTrack>,
    /// The `cue_definitions` block's cues, in the order written.
    cue_definitions: Vec<CueDefinition>,
    /// The line of the `cue_definitions` block, once written; a song has
    /// one.
    cue_definitions_line: Option<usize>,
    /// True while the lines of the `cue_definitions` block are read.
    in_cue_definitions: bool,
    /// The `cue_notes` block being read: its cue's name, its line, and its
    /// lines as written.
    notes: Option<(String, usize, Vec<String>)>,
    /// Each cue's notes read, with the line its block starts on.
    cue_notes: Vec<(String, usize, String)>,
    /// The sections that play, in play order: built from the definitions
    /// when the file has been read, as the composition names them.
    sections: Vec<Section>,
    /// Every section as composed, in the order written.
    composed_sections: Vec<Section>,
    /// Every section as written. A section is built when the composition
    /// plays it, since its key, meter and tempo may come from what plays
    /// before it or from the entry.
    definitions: Vec<OpenSection>,
    section: Option<OpenSection>,
    /// Sections that were written but are not usable, so an entry naming one
    /// is not also reported.
    failed_section_names: Vec<String>,
    /// The `song_composition` block, once started.
    composition: Option<OpenComposition>,
    /// True while the lines of a refused second `song_composition` are being
    /// skipped, so they are not reported one by one.
    skipping_second_composition: bool,
}

/// Reads a song file.
///
/// # Errors
///
/// Every mistake found, in line order, each naming the file and line.
pub fn parse_song(file_name: &str, text: &str) -> Result<Song, Vec<ParseError>> {
    let mut reader: SongReader = SongReader {
        file_name,
        errors: Vec::new(),
        song_name: None,
        numeral_standard: None,
        numeral_standard_written: false,
        tracks: Vec::new(),
        failed_track_names: Vec::new(),
        track: None,
        cue_definitions: Vec::new(),
        cue_definitions_line: None,
        in_cue_definitions: false,
        notes: None,
        cue_notes: Vec::new(),
        sections: Vec::new(),
        composed_sections: Vec::new(),
        definitions: Vec::new(),
        section: None,
        failed_section_names: Vec::new(),
        composition: None,
        skipping_second_composition: false,
    };
    for (index, raw_line) in text.lines().enumerate() {
        // A `cue_notes` block's lines are text, kept as written: nothing in
        // them is a comment or notation.
        if reader.notes.is_some() {
            reader.read_notes_line(raw_line);
            continue;
        }
        let line: &str = without_comment(raw_line).trim();
        if !line.is_empty() {
            reader.read_line(index + 1, line);
        }
    }
    reader.finish()
}

/// The keyword that ends a `cue_notes` block, alone on its line.
pub const CUE_NOTES_CLOSE: &str = "cue_notes_close";

/// A `cue_notes` block's lines as the cue's notes: less their common
/// indent, without the blank lines at the start and end.
#[must_use]
pub fn notes_text(lines: &[String]) -> String {
    let indent: usize = lines
        .iter()
        .filter(|line: &&String| !line.trim().is_empty())
        .map(|line: &String| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    let kept: Vec<&str> = lines
        .iter()
        .map(|line: &String| {
            if line.trim().is_empty() {
                ""
            } else {
                line.get(indent..).unwrap_or(line.trim_start()).trim_end()
            }
        })
        .collect();
    let first: usize = kept
        .iter()
        .position(|line| !line.is_empty())
        .unwrap_or(kept.len());
    let last: usize = kept
        .iter()
        .rposition(|line| !line.is_empty())
        .map_or(first, |at| at + 1);
    kept[first..last.max(first)].join("\n")
}

impl SongReader<'_> {
    fn report(&mut self, line_number: usize, message: String) {
        self.errors
            .push(ParseError::new(self.file_name, line_number, message));
    }

    fn read_line(&mut self, line_number: usize, line: &str) {
        if self.skipping_second_composition {
            if keyword_rest(line, "song_composition_close").is_some() {
                self.skipping_second_composition = false;
            }
            return;
        }
        let result: Result<(), String> = if keyword_rest(line, "song_composition_close").is_some() {
            self.close_composition(line_number)
        } else if let Some(rest) = keyword_rest(line, "song_composition") {
            self.start_composition(line_number, rest)
        } else if self
            .composition
            .as_ref()
            .is_some_and(|c: &OpenComposition| !c.closed)
        {
            self.read_composition_line(line_number, line)
        } else if let Some(rest) = keyword_rest(line, "song") {
            self.start_song(line_number, rest)
        } else if let Some(rest) = keyword_rest(line, "chord_numeral_standard") {
            self.read_numeral_standard(rest)
        } else if let Some(rest) = keyword_rest(line, "cue_notes") {
            self.start_cue_notes(line_number, rest)
        } else if keyword_rest(line, CUE_NOTES_CLOSE).is_some() {
            Err(String::from(
                "cue_notes_close with no cue_notes block open. Open one with cue_notes \"Name\"",
            ))
        } else if let Some(rest) = keyword_rest(line, "cue_definitions") {
            self.start_cue_definitions(line_number, rest)
        } else if let Some(rest) = keyword_rest(line, "track") {
            self.start_track(line_number, rest)
        } else if let Some(rest) = keyword_rest(line, "section") {
            self.start_section(line_number, rest)
        } else if self.section.is_some() {
            self.read_section_line(line_number, line)
        } else if self.track.is_some() {
            self.read_track_line(line_number, line)
        } else if self.in_cue_definitions {
            self.read_cue_definition(line)
        } else {
            Err(format!(
                "\"{line}\" is outside a block. Start one with song \"Name\", cue_definitions, \
                 track \"Name\" or section \"Name\""
            ))
        };
        if let Err(message) = result {
            self.report(line_number, message);
        }
    }

    /// `chord_numeral_standard key_dependent`, on the line after `song`.
    fn read_numeral_standard(&mut self, rest: &str) -> Result<(), String> {
        self.numeral_standard_written = true;
        if self.song_name.is_none() || self.track.is_some() || !self.tracks.is_empty() {
            return Err(String::from(
                "write chord_numeral_standard on the line after song, before the first track",
            ));
        }
        if self.numeral_standard.is_some() {
            return Err(String::from(
                "a second chord_numeral_standard line. A song has one",
            ));
        }
        let standard: NumeralStandard = NumeralStandard::from_text(rest).ok_or_else(|| {
            format!(
                "\"{rest}\" is not a chord numeral standard. Write chord_numeral_standard \
                 key_dependent or chord_numeral_standard major_referential"
            )
        })?;
        self.numeral_standard = Some(standard);
        Ok(())
    }

    fn start_song(&mut self, line_number: usize, rest: &str) -> Result<(), String> {
        if self.song_name.is_some() {
            return Err(String::from("a second song line. A file holds one song"));
        }
        match quoted_prefix(rest) {
            Some((name, "")) => {
                self.song_name = Some((name.to_string(), line_number));
                Ok(())
            }
            _ => Err(String::from(
                "write the song's name in quotes, e.g. song \"Demo\"",
            )),
        }
    }

    /// `cue_definitions`: the song's cues follow, one `cue` line each, until
    /// the next block. Written once, before the sections.
    fn start_cue_definitions(&mut self, line_number: usize, rest: &str) -> Result<(), String> {
        self.finish_track();
        self.finish_section();
        if !rest.is_empty() {
            return Err(String::from(
                "write cue_definitions alone on its line, and each cue on a line below it, e.g. \
                 cue \"LPF\" cc 74",
            ));
        }
        if !self.definitions.is_empty() || self.composition.is_some() {
            return Err(String::from(
                "cue_definitions after the first section. Write it before the sections",
            ));
        }
        if let Some(first_line) = self.cue_definitions_line {
            return Err(format!(
                "a second cue_definitions block; the first is on line {first_line}. A song has \
                 one: move these cues into it"
            ));
        }
        self.cue_definitions_line = Some(line_number);
        self.in_cue_definitions = true;
        Ok(())
    }

    /// `cue_notes "ArpDiv"`: the notes of a defined cue follow, as text,
    /// until `cue_notes_close` (`Cue_Spec.md`, section 1).
    fn start_cue_notes(&mut self, line_number: usize, rest: &str) -> Result<(), String> {
        self.in_cue_definitions = false;
        self.finish_track();
        self.finish_section();
        let Some((name, "")) = quoted_prefix(rest) else {
            // Its lines are still taken as text, so they are not reported
            // one by one.
            self.notes = Some((String::new(), line_number, Vec::new()));
            return Err(String::from(
                "write the cue's name in quotes after cue_notes, e.g. cue_notes \"ArpDiv\"",
            ));
        };
        self.notes = Some((name.to_string(), line_number, Vec::new()));
        Ok(())
    }

    /// A line inside a `cue_notes` block: text, or the line that ends it.
    fn read_notes_line(&mut self, raw_line: &str) {
        if raw_line.trim() == CUE_NOTES_CLOSE {
            if let Some((name, line_number, lines)) = self.notes.take()
                && !name.is_empty()
            {
                self.cue_notes.push((name, line_number, notes_text(&lines)));
            }
            return;
        }
        if let Some((_, _, lines)) = self.notes.as_mut() {
            lines.push(raw_line.to_string());
        }
    }

    /// Each `cue_notes` block given to its cue: refused for a cue that is
    /// not defined, a second block for one cue, and a block not closed.
    fn attach_cue_notes(&mut self) {
        if let Some((name, line_number, _)) = self.notes.take() {
            self.report(
                line_number,
                format!(
                    "cue_notes \"{name}\" is not closed. End the notes with cue_notes_close on a \
                     line of its own"
                ),
            );
        }
        let mut seen: Vec<String> = Vec::new();
        for (name, line_number, text) in std::mem::take(&mut self.cue_notes) {
            if seen.contains(&name) {
                self.report(
                    line_number,
                    format!(
                        "a second cue_notes \"{name}\" block. A cue has one: put these notes into \
                         the first"
                    ),
                );
                continue;
            }
            seen.push(name.clone());
            match self
                .cue_definitions
                .iter_mut()
                .find(|definition: &&mut CueDefinition| definition.name() == name)
            {
                Some(definition) => {
                    *definition = definition.clone().with_notes(Some(text));
                }
                None => self.report(
                    line_number,
                    format!(
                        "cue_notes \"{name}\": there is no cue \"{name}\" under cue_definitions. \
                         Notes belong to a defined cue"
                    ),
                ),
            }
        }
    }

    /// A line of the `cue_definitions` block: `cue "LPF"  cc 74`.
    fn read_cue_definition(&mut self, line: &str) -> Result<(), String> {
        let Some(rest) = keyword_rest(line, "cue") else {
            return Err(format!(
                "\"{line}\" is not a cue. In cue_definitions each line is a cue, e.g. \
                 cue \"LPF\" cc 74"
            ));
        };
        let cue: CueDefinition = parse_cue_definition(rest)?;
        if self
            .cue_definitions
            .iter()
            .any(|earlier: &CueDefinition| earlier.name() == cue.name())
        {
            return Err(format!(
                "the cue \"{}\" is already defined. Give each cue its own name",
                cue.name()
            ));
        }
        self.cue_definitions.push(cue);
        Ok(())
    }

    fn start_track(&mut self, line_number: usize, rest: &str) -> Result<(), String> {
        self.in_cue_definitions = false;
        self.finish_track();
        self.finish_section();
        if !self.definitions.is_empty() || self.composition.is_some() {
            return Err(String::from(
                "a track after the first section. Declare all tracks before the sections",
            ));
        }
        let Some((name, "")) = quoted_prefix(rest) else {
            return Err(String::from(
                "write the track's name in quotes, e.g. track \"Keys\"",
            ));
        };
        self.track = Some(OpenTrack {
            name: name.to_string(),
            line_number,
            type_name: None,
            notes: None,
            clef: None,
            lead: false,
            voice_layer_names: Vec::new(),
            errors_at_start: self.errors.len(),
        });
        Ok(())
    }

    fn read_track_line(&mut self, line_number: usize, line: &str) -> Result<(), String> {
        let Some(track) = self.track.as_mut() else {
            return Ok(());
        };
        if let Some(rest) = keyword_rest(line, "type") {
            track.type_name = Some(rest.to_string());
        } else if let Some(rest) = keyword_rest(line, "notes") {
            track.notes = Some(match rest {
                "pitched" => TrackNotes::Pitched,
                "midi_note" => TrackNotes::MidiNote,
                other => {
                    return Err(format!(
                        "\"{other}\" is not what a track's notes can be. Write notes pitched \
                         for music, or notes midi_note for notes a device uses to pick a gate \
                         or a sample"
                    ));
                }
            });
        } else if let Some(rest) = keyword_rest(line, "clef") {
            track.clef = Some(parse_clef(rest)?);
        } else if line == "lead" {
            track.lead = true;
        } else if keyword_rest(line, "home_octave").is_some() {
            return Err(String::from(
                "home_octave no longer exists: the clef sets the octave. Move a passage with +8va \
                 or -8va at the start of a bar, and return with loco",
            ));
        } else if keyword_rest(line, "cue").is_some() {
            return Err(String::from(
                "cues are no longer defined in a track. Move this line under cue_definitions, \
                 before the tracks, and drop its destination: a cue goes to the port and channel \
                 of the voice track whose cue line places it",
            ));
        } else if let Some(rest) = keyword_rest(line, "voice_layer") {
            track.voice_layer_names.push(parse_voice_layer_name(rest)?);
        } else {
            let _ = line_number;
            return Err(format!(
                "\"{line}\" is not understood in a track. Expected type, notes, clef, lead or \
                 voice_layer"
            ));
        }
        Ok(())
    }

    /// Turns the open track into a `Track`, or reports why not.
    fn finish_track(&mut self) {
        let Some(open) = self.track.take() else {
            return;
        };
        if self.errors.len() > open.errors_at_start {
            self.failed_track_names.push(open.name);
            return;
        }
        match build_track(&open) {
            Ok(track) => {
                if self
                    .tracks
                    .iter()
                    .any(|earlier| earlier.name() == track.name())
                {
                    self.report(
                        open.line_number,
                        format!(
                            "two tracks are named \"{}\". Give each track its own name",
                            open.name
                        ),
                    );
                } else {
                    self.tracks.push(track);
                }
            }
            Err(message) => {
                self.report(open.line_number, message);
                self.failed_track_names.push(open.name);
            }
        }
    }

    fn start_section(&mut self, line_number: usize, rest: &str) -> Result<(), String> {
        self.in_cue_definitions = false;
        self.finish_track();
        self.finish_section();
        let Some((name, settings)) = quoted_prefix(rest) else {
            return Err(String::from(
                "write the section's name in quotes, e.g. section \"Verse\"",
            ));
        };
        let mut section: OpenSection = OpenSection::new(name, line_number, self.errors.len());
        let result: Result<(), String> = read_settings(&mut section, settings);
        self.section = Some(section);
        result
    }

    fn read_section_line(&mut self, line_number: usize, line: &str) -> Result<(), String> {
        let Some(section) = self.section.as_mut() else {
            return Ok(());
        };
        if let Some(rest) = keyword_rest(line, "line") {
            let Some((track_name, bars_text)) = quoted_prefix(rest) else {
                section.continuing_line = false;
                return Err(String::from(
                    "write the track's name in quotes, then the bars, e.g. line \"Keys\" | I:q / / / |",
                ));
            };
            let (voice_layer, bars_text): (Option<VoiceLayerNumber>, &str) =
                match read_voice_layer(bars_text) {
                    Ok(read) => read,
                    Err(message) => {
                        section.continuing_line = false;
                        return Err(message);
                    }
                };
            let (sample_source, bars_text): (bool, &str) = read_sample_source(bars_text);
            if let Err(message) = refuse_tonic_octave(bars_text) {
                section.continuing_line = false;
                return Err(message);
            }
            let (dynamics, bars_text): (bool, &str) = read_dynamics(bars_text);
            let (cue_line, bars_text): (Option<CueLineNumber>, &str) =
                match read_cue_line(bars_text) {
                    Ok(read) => read,
                    Err(message) => {
                        section.continuing_line = false;
                        return Err(message);
                    }
                };
            if cue_line.is_some() && (voice_layer.is_some() || sample_source || dynamics) {
                section.continuing_line = false;
                return Err(String::from(
                    "cue_line stands alone after the track's name, e.g. line \"Keys\" cue_line 2 \
                     | \"start\":w |",
                ));
            }
            // The bars may all be on the lines below, so a bare name is fine.
            let parts: Vec<RawBarsText> = if bars_text.trim().is_empty() {
                Vec::new()
            } else {
                vec![RawBarsText {
                    line_number,
                    text: bars_text.to_string(),
                }]
            };
            section.lines.push(RawLine {
                track_name: track_name.to_string(),
                voice_layer,
                sample_source,
                dynamics,
                cue_line,
                line_number,
                parts,
            });
            section.continuing_line = true;
            Ok(())
        } else if line.starts_with('|') {
            match section.lines.last_mut() {
                Some(raw) if section.continuing_line => {
                    raw.parts.push(RawBarsText {
                        line_number,
                        text: line.to_string(),
                    });
                    Ok(())
                }
                _ => Err(String::from(
                    "bars with no line above them. Put them right under the line they continue, \
                     or start them with line \"Name\"",
                )),
            }
        } else {
            section.continuing_line = false;
            read_settings(section, line)
        }
    }

    /// Keeps the open section as a definition, once its settings and lines
    /// have been read. It is built when the composition plays it, or checked
    /// when no entry does.
    fn finish_section(&mut self) {
        let Some(open) = self.section.take() else {
            return;
        };
        if self.errors.len() > open.errors_at_start {
            self.failed_section_names.push(open.name);
            return;
        }
        if open.section_defaults.key {
            self.failed_section_names.push(open.name.clone());
            self.report(
                open.line_number,
                String::from(SECTION_KEY_DEFAULT_ON_ENTRY_ONLY),
            );
            return;
        }
        if open.section_defaults.song_key {
            self.failed_section_names.push(open.name.clone());
            self.report(open.line_number, String::from(SONG_KEY_ON_ENTRY_ONLY));
            return;
        }
        if open.section_defaults.tempo {
            self.failed_section_names.push(open.name.clone());
            self.report(
                open.line_number,
                String::from(SECTION_TEMPO_DEFAULT_ON_ENTRY_ONLY),
            );
            return;
        }
        if open.repeat_count.is_some() {
            self.failed_section_names.push(open.name.clone());
            self.report(
                open.line_number,
                format!(
                    "section \"{0}\" has a repeat. A section is a definition: write repeat n on \
                     its entry in song_composition, e.g. \"{0}\" repeat 2",
                    open.name
                ),
            );
            return;
        }
        if open.lines.is_empty() {
            self.failed_section_names.push(open.name.clone());
            self.report(
                open.line_number,
                format!(
                    "section \"{0}\" has no lines. Write its lines. To play a section again, \
                     name it in song_composition, e.g. \"{0}\" repeat 2",
                    open.name
                ),
            );
            return;
        }
        if self
            .definitions
            .iter()
            .any(|defined: &OpenSection| defined.name == open.name)
        {
            self.report(
                open.line_number,
                format!(
                    "two sections are named \"{0}\". Give each section its own name; to play \
                     \"{0}\" again, name it twice in song_composition",
                    open.name
                ),
            );
            return;
        }
        self.definitions.push(open);
    }

    /// Builds a section as the composition plays it: with the key and tempo
    /// the entry gives, else the section's own, else the composition's
    /// current ones. Answers the section, or `None` after reporting why not.
    // One pass over a section's settings, lines and the composition's values; split
    // apart it would pass the same state between several helpers.
    #[allow(clippy::too_many_lines)]
    fn build_section(
        &mut self,
        open: &OpenSection,
        repeat_count: u32,
        overrides: &EntryOverrides,
        base: &CompositionBase,
        numeral_standard: NumeralStandard,
    ) -> Option<Section> {
        let errors_before: usize = self.errors.len();
        // The entry's own tempo; else the section's, when the entry asks for
        // it; else (None) the current song tempo.
        let written_tempo: Option<&WrittenTempo> =
            overrides
                .tempo
                .as_ref()
                .or(if overrides.uses_section_tempo {
                    open.tempo.as_ref()
                } else {
                    None
                });
        let Some(section_meter) = open.time_signature else {
            // A section never takes its meter from what plays before it, so
            // it can be edited without knowing the order of play.
            self.report(
                open.line_number,
                format!(
                    "section \"{}\" has no meter. Add meter 4/4 (or the meter you want)",
                    open.name
                ),
            );
            return None;
        };
        let Ok(bar_meters) = self.bar_meters_of(open, section_meter) else {
            return None;
        };
        // The section's tempo counts the beat of its first meter in every
        // bar, whatever meter marks follow.
        let time_signature: TimeSignature = bar_meters.first();
        let tempo: Tempo = match written_tempo {
            Some(written) => match written.to_tempo(time_signature) {
                Ok(tempo) => tempo,
                Err(message) => {
                    self.report(
                        open.line_number,
                        format!("section \"{}\": {message}", open.name),
                    );
                    return None;
                }
            },
            None => match tempo_in_meter(base.tempo, base.beat_meter, time_signature) {
                Ok(tempo) => tempo,
                Err(message) => {
                    self.report(
                        open.line_number,
                        format!(
                            "section \"{}\": the composition's tempo does not fit this \
                             meter: {message}. Write a tempo for this section",
                            open.name
                        ),
                    );
                    return None;
                }
            },
        };
        // Every section but the count-in is composed in a key of its own;
        // the count-in takes the song's (Song Notation, section 5).
        if open.key.is_none() && !open.count_in {
            self.report(
                open.line_number,
                format!(
                    "section \"{}\" has no key. Add its key, e.g. key C major: every section \
                     but the count-in has one",
                    open.name
                ),
            );
            return None;
        }
        if open.key.is_some() && open.count_in {
            self.report(
                open.line_number,
                format!(
                    "section \"{}\" is the count-in, which takes the song's key. Remove its key",
                    open.name
                ),
            );
            return None;
        }
        // The count-in has no key of its own and takes the song's. An
        // override may be major or minor, whatever the section's own mode
        // (Song Notation, section 5).
        let key: Key = overrides.key.or(open.key).unwrap_or(base.key);
        let own_key: Key = open.key.unwrap_or(key);
        let lines: Vec<Line> =
            self.build_lines(open, &bar_meters, (key, own_key), numeral_standard);
        if self.errors.len() > errors_before {
            return None;
        }
        // A grouping goes with the meter it is written with.
        let beat_grouping: Option<Vec<u8>> = open.beat_grouping.clone();
        let built: Result<Section, SongError> = Section::new(
            &open.name,
            open.count_in,
            repeat_count,
            Some(key),
            bar_meters.clone(),
            tempo,
            lines,
        )
        .and_then(|section: Section| match beat_grouping {
            Some(group_pulses) => section.with_beat_grouping(group_pulses),
            None => Ok(section),
        })
        .map(|section: Section| {
            section
                .with_own_key(open.key)
                .with_meter_sign(open.meter_sign)
        });
        match built {
            Ok(section) => Some(section),
            Err(error) => {
                self.report(open.line_number, error.to_string());
                None
            }
        }
    }

    /// `song_composition`, with the song's starting key, meter and tempo on
    /// the line or the lines below it.
    fn start_composition(&mut self, line_number: usize, rest: &str) -> Result<(), String> {
        self.in_cue_definitions = false;
        self.finish_track();
        self.finish_section();
        if self.composition.is_some() {
            self.skipping_second_composition = true;
            return Err(String::from(
                "a second song_composition. A song has only one song_composition",
            ));
        }
        let mut composition: OpenComposition = OpenComposition {
            line_number,
            start: OpenSection::new("song_composition", line_number, self.errors.len()),
            entries: Vec::new(),
            closed: false,
        };
        let result: Result<(), String> = if rest.is_empty() {
            Ok(())
        } else {
            read_composition_start(&mut composition.start, rest)
        };
        self.composition = Some(composition);
        result
    }

    /// A line inside the `song_composition` block: an entry (a section's name
    /// in quotes, then `repeat n`, `key` or `tempo` if it changes them), or
    /// the starting key, meter and tempo.
    fn read_composition_line(&mut self, line_number: usize, line: &str) -> Result<(), String> {
        if keyword_rest(line, "section").is_some() || keyword_rest(line, "track").is_some() {
            return Err(String::from(
                "end song_composition with song_composition_close before a track or a section",
            ));
        }
        let Some(composition) = self.composition.as_mut() else {
            return Ok(());
        };
        if !line.starts_with('"') {
            if composition.entries.is_empty() {
                read_composition_start(&mut composition.start, line)?;
                if composition.start.section_defaults.key {
                    return Err(String::from(SECTION_KEY_DEFAULT_ON_ENTRY_ONLY));
                }
                if composition.start.section_defaults.song_key {
                    return Err(String::from(SONG_KEY_ON_ENTRY_ONLY));
                }
                if composition.start.section_defaults.tempo {
                    return Err(String::from(SECTION_TEMPO_DEFAULT_ON_ENTRY_ONLY));
                }
                return Ok(());
            }
            // After the first entry, a key or tempo line sets a new base for
            // the entries below it.
            let mut written: OpenSection = OpenSection::new("", line_number, 0);
            read_composition_start(&mut written, line)?;
            if written.time_signature.is_some() {
                return Err(String::from(
                    "the meter cannot change in song_composition. Write the meter on a section",
                ));
            }
            if written.section_defaults.key {
                return Err(String::from(SECTION_KEY_DEFAULT_ON_ENTRY_ONLY));
            }
            if written.section_defaults.song_key {
                return Err(String::from(SONG_KEY_ON_ENTRY_ONLY));
            }
            if written.section_defaults.tempo {
                return Err(String::from(SECTION_TEMPO_DEFAULT_ON_ENTRY_ONLY));
            }
            composition.entries.push(CompositionEntry {
                name: String::new(),
                line_number,
                repeat_count: 1,
                // A key line: its key, or nothing (the commands are refused
                // above).
                key: written.key.map_or(WrittenKey::Unwritten, WrittenKey::Own),
                tempo: written.tempo,
                uses_section_tempo_default: false,
                rebase: true,
            });
            return Ok(());
        }
        let Some((name, settings)) = quoted_prefix(line) else {
            return Err(String::from(
                "write the section's name in quotes, e.g. \"Verse\" repeat 2",
            ));
        };
        let mut written: OpenSection = OpenSection::new(name, line_number, 0);
        read_settings(&mut written, settings)?;
        if written.time_signature.is_some() {
            return Err(format!(
                "\"{name}\": an entry may change the key and the tempo, not the meter. \
                 Write the meter on the section"
            ));
        }
        if written.count_in {
            return Err(format!(
                "\"{name}\": count-in belongs on the section, not on its entry"
            ));
        }
        composition.entries.push(CompositionEntry {
            name: name.to_string(),
            line_number,
            repeat_count: written.repeat_count.unwrap_or(1),
            key: WrittenKey::of(written.key, written.section_defaults),
            tempo: written.tempo,
            uses_section_tempo_default: written.section_defaults.tempo,
            rebase: false,
        });
        Ok(())
    }

    fn close_composition(&mut self, line_number: usize) -> Result<(), String> {
        match self.composition.as_mut() {
            Some(composition) if !composition.closed => {
                composition.closed = true;
                Ok(())
            }
            _ => {
                let _ = line_number;
                Err(String::from(
                    "song_composition_close with no song_composition above it",
                ))
            }
        }
    }

    /// The key, meter and tempo the composition starts in, or `None` after
    /// reporting what is missing or wrong.
    fn starting_values_of(&mut self, composition: &OpenComposition) -> Option<CompositionBase> {
        let start: &OpenSection = &composition.start;
        if !start.meter_pattern_rest.is_empty() {
            self.report(
                composition.line_number,
                String::from(
                    "song_composition starts in one meter, e.g. meter 4/4. Write a meter pattern \
                     on a section",
                ),
            );
            return None;
        }
        let (Some(key), Some(time_signature), Some(written_tempo)) =
            (start.key, start.time_signature, start.tempo.clone())
        else {
            self.report(
                composition.line_number,
                String::from(
                    "song_composition needs the key, meter and tempo the song starts in, e.g. \
                     key C major  meter 4/4  tempo 100 beats/min",
                ),
            );
            return None;
        };
        let tempo: Tempo = match written_tempo.to_tempo(time_signature) {
            Ok(tempo) => tempo,
            Err(message) => {
                self.report(
                    composition.line_number,
                    format!("song_composition: {message}"),
                );
                return None;
            }
        };
        Some(CompositionBase {
            key,
            key_line: None,
            tempo,
            beat_meter: time_signature,
        })
    }

    /// Plays the composition's entries in order: each is built from its
    /// definition with the key and tempo the entry gives, else its own, else
    /// the composition's current ones. A definition no entry plays is checked once, as
    /// written, against the composition's starting key, meter and tempo.
    fn build_composition(&mut self, song_line: usize, numeral_standard: NumeralStandard) {
        let Some(composition) = self.composition.take() else {
            self.report(
                song_line,
                String::from(
                    "the song has no song_composition. List the sections that play between \
                     song_composition and song_composition_close",
                ),
            );
            return;
        };
        if !composition.closed {
            self.report(
                composition.line_number,
                String::from("song_composition is not closed. End it with song_composition_close"),
            );
            return;
        }
        let Some(starting) = self.starting_values_of(&composition) else {
            return;
        };
        let definitions: Vec<OpenSection> = std::mem::take(&mut self.definitions);
        let mut base: CompositionBase = starting.clone();
        let mut failed_names: Vec<String> = Vec::new();
        for entry in &composition.entries {
            if entry.rebase {
                self.rebase(&mut base, entry);
                continue;
            }
            let Some(definition) = definitions
                .iter()
                .find(|defined: &&OpenSection| defined.name == entry.name)
            else {
                if self.failed_section_names.contains(&entry.name) {
                    continue; // already reported where it is written
                }
                self.report(
                    entry.line_number,
                    format!(
                        "\"{0}\" is not a section of this song. Define it with section \"{0}\" \
                         and its lines, or fix the name",
                        entry.name
                    ),
                );
                continue;
            };
            if failed_names.contains(&entry.name) {
                continue;
            }
            let overrides: EntryOverrides = EntryOverrides {
                key: entry.key.override_under(&base),
                tempo: entry.tempo.clone(),
                uses_section_tempo: entry.uses_section_tempo_default,
            };
            // repeat 0 leaves the entry out, as if commented out: it is
            // checked where it stands, but does not play or change anything.
            if entry.repeat_count == 0 {
                if self
                    .build_section(definition, 1, &overrides, &base, numeral_standard)
                    .is_none()
                {
                    failed_names.push(entry.name.clone());
                }
                continue;
            }
            match self.build_section(
                definition,
                entry.repeat_count,
                &overrides,
                &base,
                numeral_standard,
            ) {
                Some(section) => self.sections.push(section),
                None => failed_names.push(entry.name.clone()),
            }
        }
        self.keep_composed_sections(&definitions, &failed_names, &starting, numeral_standard);
        if self.errors.is_empty() && self.sections.is_empty() {
            let message: &str = if composition.entries.is_empty() {
                "song_composition lists no sections. Name the sections that play, e.g. \"Verse\""
            } else {
                "every entry in song_composition has repeat 0, so nothing plays. Give one of \
                 them repeat 1 or more"
            };
            self.report(composition.line_number, String::from(message));
        }
    }

    /// Keeps every section as composed: its own key, its own tempo if it
    /// writes one (else the composition's first), as the editor shows it. A
    /// section no entry plays is checked here, so a mistake in it is found
    /// when written. Then each section that plays is given what its entry
    /// changed from the section as composed: its modifiers.
    fn keep_composed_sections(
        &mut self,
        definitions: &[OpenSection],
        failed_names: &[String],
        starting: &CompositionBase,
        numeral_standard: NumeralStandard,
    ) {
        let composed_overrides: EntryOverrides = EntryOverrides {
            uses_section_tempo: true,
            ..EntryOverrides::default()
        };
        for definition in definitions {
            if failed_names.contains(&definition.name) {
                continue;
            }
            if let Some(composed) = self.build_section(
                definition,
                1,
                &composed_overrides,
                starting,
                numeral_standard,
            ) {
                self.composed_sections.push(composed);
            }
        }
        let played: Vec<Section> = std::mem::take(&mut self.sections);
        self.sections = played
            .into_iter()
            .map(|section: Section| {
                let modifiers: Modifiers = self.modifiers_of(&section);
                section.with_modifiers(modifiers)
            })
            .collect();
    }

    /// A `key` or `tempo` line between entries: the new base for the entries
    /// below it.
    fn rebase(&mut self, base: &mut CompositionBase, entry: &CompositionEntry) {
        if let WrittenKey::Own(key) = entry.key {
            base.key = key;
            base.key_line = Some(key);
        }
        let Some(written) = entry.tempo.clone() else {
            return;
        };
        match written.to_tempo(base.beat_meter) {
            Ok(tempo) => base.tempo = tempo,
            Err(message) => self.report(entry.line_number, format!("song_composition: {message}")),
        }
    }

    /// The meter of each bar of the section: its `meter`, changed from a
    /// bar on by the meter marks of its lead line (the lead track's first
    /// voice layer). A mistake is reported and answered with `Err`.
    fn bar_meters_of(
        &mut self,
        open: &OpenSection,
        section_meter: TimeSignature,
    ) -> Result<BarMeters, ()> {
        let lead_name: Option<String> = self
            .tracks
            .iter()
            .find(|track: &&Track| matches!(track.kind(), TrackKind::Voice { lead: true, .. }))
            .map(|track: &Track| track.name().to_string());
        let lead_line: Option<&RawLine> = open.lines.iter().find(|raw: &&RawLine| {
            Some(&raw.track_name) == lead_name.as_ref()
                && raw
                    .voice_layer
                    .is_none_or(|number| number == VoiceLayerNumber::FIRST)
                && !raw.sample_source
                && !raw.dynamics
                && raw.cue_line.is_none()
        });
        let section_meters: Vec<TimeSignature> = std::iter::once(section_meter)
            .chain(open.meter_pattern_rest.iter().copied())
            .collect();
        let Some(raw) = lead_line else {
            if section_meters.len() > 1 {
                // The bars of a pattern are counted on the lead line.
                self.report(
                    open.line_number,
                    format!(
                        "section \"{}\" has a meter pattern and no lead line. Add the lead's \
                         line, or write one meter",
                        open.name
                    ),
                );
                return Err(());
            }
            return Ok(BarMeters::uniform(section_meter));
        };
        let parts: Vec<BarsText> = raw
            .parts
            .iter()
            .map(|part: &RawBarsText| BarsText {
                line_number: part.line_number,
                text: &part.text,
            })
            .collect();
        match lead_bar_meters(&parts, &section_meters) {
            Ok(bar_meters) => Ok(bar_meters),
            Err(error) => {
                self.report(
                    error.line_number,
                    format!("line \"{}\": {}", raw.track_name, error.message),
                );
                Err(())
            }
        }
    }

    /// How `raw`'s notes are read, and where its chord numerals sound: a
    /// pitched line's notes and numerals moved from `own_key`, the key the
    /// section is composed in, to `key`, the key the entry plays it in, of
    /// either mode; a MIDI note track's as written.
    fn note_reading(
        track: &Track,
        (key, own_key): (Key, Key),
        numeral_standard: NumeralStandard,
    ) -> (NoteReading, Option<ChordPlace>) {
        match track.kind() {
            TrackKind::Voice {
                notes: TrackNotes::Pitched,
                clef,
                ..
            } => {
                let place: ChordPlace = ChordPlace::new(*clef, own_key, key);
                (
                    NoteReading::Pitched {
                        transposition: place.transposition,
                        numeral_standard,
                    },
                    Some(place),
                )
            }
            _ => (NoteReading::MidiNotes, None),
        }
    }

    /// What the entry that plays `section` changed from the section as
    /// composed: the key it plays in, when not the section's own, and the
    /// tempo, when not the composed section's.
    fn modifiers_of(&self, section: &Section) -> Modifiers {
        let mut modifiers: Vec<Modifier> = Vec::new();
        if let (Some(own_key), Some(key)) = (section.own_key(), section.key())
            && own_key != key
        {
            modifiers.push(Modifier::Key(Transposition::between(own_key, key)));
        }
        let composed_tempo: Option<Tempo> = self
            .composed_sections
            .iter()
            .find(|composed: &&Section| composed.name() == section.name())
            .map(Section::tempo);
        if composed_tempo != Some(section.tempo()) {
            modifiers.push(Modifier::Tempo(section.tempo()));
        }
        Modifiers::new(modifiers)
    }

    /// The lines of a section as an entry plays it: a pitched line's notes
    /// moved from `own_key` to `key`, the key the entry plays in.
    fn build_lines(
        &mut self,
        open: &OpenSection,
        bar_meters: &BarMeters,
        (key, own_key): (Key, Key),
        numeral_standard: NumeralStandard,
    ) -> Vec<Line> {
        let mut lines: Vec<Line> = Vec::new();
        for raw in &open.lines {
            if self.failed_track_names.contains(&raw.track_name) {
                continue;
            }
            let Some(track) = self
                .tracks
                .iter()
                .find(|track| track.name() == raw.track_name)
            else {
                self.report(
                    raw.line_number,
                    format!(
                        "\"{}\" is not a track of the song. Declare it with track \"{}\" \
                         before the sections, or fix the name",
                        raw.track_name, raw.track_name
                    ),
                );
                continue;
            };
            let parts: Vec<BarsText> = raw
                .parts
                .iter()
                .map(|part: &RawBarsText| BarsText {
                    line_number: part.line_number,
                    text: &part.text,
                })
                .collect();
            // A line names its role after the track's name, or is voice
            // layer 1. A role that does not suit the track is refused by the
            // line, with a message.
            let role: LineRole = match (raw.voice_layer, raw.cue_line) {
                (_, Some(number)) => LineRole::CueLine(number),
                (None, None) if raw.dynamics => LineRole::Dynamics,
                (number, None) if raw.sample_source => {
                    LineRole::SampleSource(number.unwrap_or(VoiceLayerNumber::FIRST))
                }
                (Some(number), None) => LineRole::VoiceLayer(number),
                (None, None) => LineRole::VoiceLayer(VoiceLayerNumber::FIRST),
            };
            let (reading, chord_place): (NoteReading, Option<ChordPlace>) =
                Self::note_reading(track, (key, own_key), numeral_standard);
            match build_line(
                track,
                role,
                raw.line_number,
                &parts,
                bar_meters.clone(),
                reading,
                &self.cue_definitions,
            ) {
                Ok(line) => lines.push(line.with_chord_place(chord_place)),
                Err(error) => {
                    self.report(
                        error.line_number,
                        format!("line \"{}\": {}", raw.track_name, error.message),
                    );
                }
            }
        }
        lines
    }

    fn finish(mut self) -> Result<Song, Vec<ParseError>> {
        self.finish_track();
        self.finish_section();
        self.attach_cue_notes();
        let Some((name, name_line)) = self.song_name.clone() else {
            self.report(
                1,
                String::from("the file has no song. Start it with song \"Name\""),
            );
            return Err(self.errors);
        };
        // Every song says how its numerals count; the sections are built with
        // it, since a key of the other mode rewrites them (Song Notation,
        // section 5).
        let Some(numeral_standard) = self.numeral_standard else {
            // A standard line that was refused has said what to change.
            if !self.numeral_standard_written {
                self.report(
                    name_line,
                    String::from(
                        "the song does not say how its chord numerals count. Add \
                         chord_numeral_standard key_dependent (or major_referential) on the \
                         line after song",
                    ),
                );
            }
            self.errors.sort_by_key(ParseError::line_number);
            return Err(self.errors);
        };
        self.build_composition(name_line, numeral_standard);
        if !self.errors.is_empty() {
            // The sections are built at the end, so put the mistakes in line order.
            self.errors.sort_by_key(ParseError::line_number);
            return Err(self.errors);
        }
        match Song::new(
            &name,
            numeral_standard,
            self.tracks,
            self.cue_definitions,
            (self.sections, self.composed_sections),
        ) {
            Ok(song) => Ok(song),
            Err(error) => {
                self.errors.push(ParseError::new(
                    self.file_name,
                    name_line,
                    error.to_string(),
                ));
                Err(self.errors)
            }
        }
    }
}

fn parse_clef(text: &str) -> Result<Clef, String> {
    match text {
        "treble" => Ok(Clef::Treble),
        "bass" => Ok(Clef::Bass),
        "alto" => Ok(Clef::Alto),
        "tenor" => Ok(Clef::Tenor),
        "percussion" => Ok(Clef::Percussion),
        "grand" => Ok(Clef::Grand),
        other => Err(format!(
            "\"{other}\" is not a clef. Use treble, bass, alto, tenor, percussion or grand"
        )),
    }
}

/// Builds a track from what its block said.
fn build_track(open: &OpenTrack) -> Result<Track, String> {
    let Some(type_name) = open.type_name.as_deref() else {
        return Err(format!(
            "track \"{}\" has no type. Add a line such as type poly_voice",
            open.name
        ));
    };
    let voice_only = |what: &str| {
        format!(
            "track \"{}\": {what} belongs to a voice track (poly_voice or mono_voice), not {type_name}",
            open.name
        )
    };
    let kind: TrackKind = match type_name {
        "poly_voice" | "mono_voice" => {
            let Some(clef) = open.clef else {
                return Err(format!(
                    "track \"{}\" has no clef. Add a line such as clef treble",
                    open.name
                ));
            };
            let Some(notes) = open.notes else {
                return Err(format!(
                    "track \"{}\" does not say what its notes are. Add notes pitched for music, \
                     or notes midi_note for notes a device uses to pick a gate or a sample",
                    open.name
                ));
            };
            let voice: VoiceKind = if type_name == "poly_voice" {
                VoiceKind::Poly
            } else {
                VoiceKind::Mono
            };
            TrackKind::Voice {
                voice,
                notes,
                clef,
                lead: open.lead,
                voice_layer_names: open.voice_layer_names.clone(),
            }
        }
        _ if open.clef.is_some() => return Err(voice_only("clef")),
        _ if open.notes.is_some() => return Err(voice_only("notes")),
        _ if !open.voice_layer_names.is_empty() => return Err(voice_only("voice_layer")),
        _ if open.lead => return Err(voice_only("lead")),
        "clock_and_transport" => TrackKind::ClockAndTransport,
        "cue_control" => {
            return Err(format!(
                "track \"{}\": cue_control no longer exists. Place cues on a cue line of the voice \
                 track they go to, e.g. line \"Keys\" cue_line | \"start\":w |",
                open.name
            ));
        }
        "meter_control" => {
            return Err(format!(
                "track \"{}\": meter_control no longer exists. Write a meter mark at the start of \
                 a bar of the lead track's line, e.g. | meter 5/4 I:w I:q |",
                open.name
            ));
        }
        "tempo_control" => {
            return Err(format!(
                "track \"{}\": tempo_control no longer exists. Write a tempo mark at the start of a \
                 bar of the lead track's line, e.g. | tempo 130 beats/min I:q / / / |",
                open.name
            ));
        }
        "musician_voice" | "automation_control" => {
            return Err(format!(
                "track \"{}\": {type_name} is planned but not in V1",
                open.name
            ));
        }
        other => {
            return Err(format!(
                "track \"{}\": \"{other}\" is not a track type. Use poly_voice, mono_voice or \
                 clock_and_transport",
                open.name
            ));
        }
    };
    Track::new(&open.name, kind).map_err(|error| error.to_string())
}

/// After a line's track name: `voice_layer 2` and what follows it, or the
/// text as it is when no voice layer is written.
fn read_voice_layer(after_name: &str) -> Result<(Option<VoiceLayerNumber>, &str), String> {
    refuse_tonic_octave(after_name)?;
    let Some(rest) = keyword_rest(after_name.trim(), "voice_layer") else {
        if after_name.trim().is_empty()
            || after_name.trim_start().starts_with('|')
            || keyword_rest(after_name.trim(), "sample_source").is_some()
            || keyword_rest(after_name.trim(), "dynamics").is_some()
            || keyword_rest(after_name.trim(), "cue_line").is_some()
        {
            return Ok((None, after_name));
        }
        return Err(format!(
            "\"{}\" after the track's name is not understood. Write voice_layer and its \
             number, sample_source, dynamics, cue_line, or the bars, e.g. line \"Keys\" \
             voice_layer 2 | C4:q D4 E4 F4 |",
            after_name.trim()
        ));
    };
    // Nothing after voice_layer reads as an empty number, which the next
    // step reports as not a number: no value is invented.
    let number_text: &str = rest.split_whitespace().next().unwrap_or("");
    let number: VoiceLayerNumber = voice_layer_number(number_text)?;
    Ok((Some(number), rest[number_text.len()..].trim_start()))
}

/// A line that still writes `tonic_octave`, from before notes were named
/// (Song Notation, section 4), is refused with what to do.
fn refuse_tonic_octave(after: &str) -> Result<(), String> {
    if keyword_rest(after.trim(), "tonic_octave").is_some() {
        return Err(String::from(
            "tonic_octave is no longer written: notes are named (D3) and the clef places \
             chords. Remove it",
        ));
    }
    Ok(())
}

/// `sample_source` right after the track's name or its voice layer, and the
/// text after it; the text as it is when the word is not there.
fn read_sample_source(after: &str) -> (bool, &str) {
    match keyword_rest(after.trim(), "sample_source") {
        Some(rest) => (true, rest),
        None => (false, after),
    }
}

/// `dynamics` right after the track's name, and the text after it; the text
/// as it is when the word is not there.
fn read_dynamics(after: &str) -> (bool, &str) {
    match keyword_rest(after.trim(), "dynamics") {
        Some(rest) => (true, rest),
        None => (false, after),
    }
}

/// `cue_line` or `cue_line 2` right after the track's name, and the text
/// after it; the text as it is when the word is not there. `cue_line` with
/// no number is cue line 1 (`Cue_Spec.md`, section 2).
fn read_cue_line(after: &str) -> Result<(Option<CueLineNumber>, &str), String> {
    let Some(rest) = keyword_rest(after.trim(), "cue_line") else {
        return Ok((None, after));
    };
    let number_text: &str = rest.split_whitespace().next().unwrap_or("");
    if number_text.is_empty() || number_text.starts_with('|') {
        return Ok((Some(CueLineNumber::FIRST), rest));
    }
    let number: u8 = number_text.parse::<u8>().map_err(|_| {
        format!("\"{number_text}\" is not a cue line number. Write e.g. cue_line 2")
    })?;
    let number: CueLineNumber = CueLineNumber::new(number).map_err(|error| error.to_string())?;
    Ok((Some(number), rest[number_text.len()..].trim_start()))
}

/// `2` → voice layer 2.
fn voice_layer_number(text: &str) -> Result<VoiceLayerNumber, String> {
    let number: u8 = text
        .parse::<u8>()
        .map_err(|_| format!("\"{text}\" is not a voice layer number. Write e.g. voice_layer 2"))?;
    VoiceLayerNumber::new(number).map_err(|error| error.to_string())
}

/// In a track block, `voice_layer 2 "Inner"`: a name for layer 2.
fn parse_voice_layer_name(rest: &str) -> Result<VoiceLayerName, String> {
    let usage = || {
        String::from(
            "in a track, voice_layer gives a layer a name: write its number and the name in \
             quotes, e.g. voice_layer 2 \"Inner\"",
        )
    };
    let (number_text, after_number): (&str, &str) =
        rest.split_once(char::is_whitespace).ok_or_else(usage)?;
    let number: VoiceLayerNumber = voice_layer_number(number_text)?;
    match quoted_prefix(after_number) {
        Some((name, "")) => VoiceLayerName::new(number, name).map_err(|error| error.to_string()),
        _ => Err(usage()),
    }
}

/// The key, meter and tempo of the `song_composition` block, read like a
/// section's settings. `repeat` and `count-in` belong to entries and
/// sections.
fn read_composition_start(start: &mut OpenSection, text: &str) -> Result<(), String> {
    read_settings(start, text)?;
    if start.repeat_count.is_some() {
        return Err(String::from(
            "repeat belongs on an entry, e.g. \"Verse\" repeat 2",
        ));
    }
    if start.count_in {
        return Err(String::from("count-in belongs on a section"));
    }
    Ok(())
}

/// Reads `count-in`, `repeat n`, `key C major`, `meter 4/4`, `tempo 120
/// beats/min` in any order, on the section line or lines after it.
fn read_settings(section: &mut OpenSection, text: &str) -> Result<(), String> {
    let all: Vec<Word> = words(text)?;
    let mut remaining: &[Word] = &all;
    while let Some((first, after)) = remaining.split_first() {
        if first.quoted {
            return Err(format!(
                "\"{}\" in quotes is not a setting. Expected count-in, repeat, key, meter, \
                 tempo or line",
                first.text
            ));
        }
        remaining = match first.text.as_str() {
            "count-in" => {
                section.count_in = true;
                after
            }
            "repeat" => read_repeat(section, after)?,
            "key" => read_key(section, after)?,
            USE_SECTION_KEY_DEFAULT => {
                if section.key.is_some()
                    || section.section_defaults.key
                    || section.section_defaults.song_key
                {
                    return Err(String::from(KEY_AND_SECTION_KEY_DEFAULT));
                }
                section.section_defaults.key = true;
                after
            }
            USE_SONG_KEY => {
                if section.key.is_some()
                    || section.section_defaults.key
                    || section.section_defaults.song_key
                {
                    return Err(String::from(KEY_AND_SECTION_KEY_DEFAULT));
                }
                section.section_defaults.song_key = true;
                after
            }
            USE_SECTION_TEMPO_DEFAULT => {
                if section.tempo.is_some() || section.section_defaults.tempo {
                    return Err(String::from(TEMPO_AND_SECTION_TEMPO_DEFAULT));
                }
                section.section_defaults.tempo = true;
                after
            }
            "meter" => read_meter(section, after)?,
            "tempo" => read_tempo(section, after)?,
            other => {
                return Err(format!(
                    "\"{other}\" is not understood in a section. Expected count-in, repeat n, \
                     key C major, meter 4/4, tempo 120 beats/min, or line \"Track\" | ... |"
                ));
            }
        };
    }
    Ok(())
}

fn read_repeat<'a>(section: &mut OpenSection, after: &'a [Word]) -> Result<&'a [Word], String> {
    let Some((count, rest)) = after.split_first() else {
        return Err(String::from("repeat needs a number, e.g. repeat 2"));
    };
    let repeat_count: u32 = count.text.parse::<u32>().map_err(|_| {
        format!(
            "\"{}\" is not a repeat count. Write e.g. repeat 2",
            count.text
        )
    })?;
    if section.repeat_count.replace(repeat_count).is_some() {
        return Err(String::from("repeat is written twice in this section"));
    }
    Ok(rest)
}

fn read_key<'a>(section: &mut OpenSection, after: &'a [Word]) -> Result<&'a [Word], String> {
    // The spelling before `use_section_key_default`, refused with the new one.
    if let [word, ..] = after
        && word.text == "section"
    {
        return Err(String::from(
            "key section is now written use_section_key_default, e.g. \"Bridge\"  \
             use_section_key_default",
        ));
    }
    let [tonic, mode, rest @ ..] = after else {
        return Err(String::from(
            "key needs a note and a mode, e.g. key C major",
        ));
    };
    let key: Key = parse_key(&tonic.text, &mode.text)?;
    if section.section_defaults.key || section.section_defaults.song_key {
        return Err(String::from(KEY_AND_SECTION_KEY_DEFAULT));
    }
    if section.key.replace(key).is_some() {
        return Err(String::from("key is written twice in this section"));
    }
    Ok(rest)
}

fn read_meter<'a>(section: &mut OpenSection, after: &'a [Word]) -> Result<&'a [Word], String> {
    let Some((meter, mut rest)) = after.split_first() else {
        return Err(String::from("meter needs two numbers, e.g. meter 4/4"));
    };
    let (time_signature, meter_sign): (TimeSignature, MeterSign) =
        parse_meter_with_sign(&meter.text)?;
    if section.time_signature.replace(time_signature).is_some() {
        return Err(String::from("meter is written twice in this section"));
    }
    section.meter_sign = meter_sign;
    // `meter 4/4 3/4`: a pattern of meters the bars take in turn.
    while let Some((word, after_word)) = rest.split_first()
        && !word.quoted
        && is_meter_figures(&word.text)
    {
        section.meter_pattern_rest.push(parse_meter(&word.text)?);
        rest = after_word;
    }
    if !section.meter_pattern_rest.is_empty() && meter_sign != MeterSign::Numbers {
        return Err(String::from(
            "a meter pattern is written in numbers, e.g. meter 4/4 3/4",
        ));
    }
    // `grouping 2+2+3` belongs to the meter it follows.
    if let Some((word, after_grouping)) = rest.split_first()
        && word.text == "grouping"
        && !word.quoted
    {
        let Some((groups, after_groups)) = after_grouping.split_first() else {
            return Err(String::from(
                "grouping needs the sizes of the groups, e.g. meter 7/8 grouping 2+2+3",
            ));
        };
        section.beat_grouping = Some(parse_grouping(&groups.text)?);
        rest = after_groups;
    }
    Ok(rest)
}

/// `2+2+3` → the pulses of each group. Whether they fill the bar is checked
/// when the section is built, against its meter.
fn parse_grouping(text: &str) -> Result<Vec<u8>, String> {
    let wrong = || {
        format!(
            "\"{text}\" is not a grouping. Write the pulses of each group with a plus between, \
             e.g. grouping 2+2+3"
        )
    };
    text.split('+')
        .map(|group: &str| group.parse::<u8>().map_err(|_| wrong()))
        .collect()
}

/// A tempo's number as whole milli-beats: digits, then optionally a point
/// and one to three decimals (`120`, `112.5`, `0.125`). `None` for anything
/// else, including a fourth decimal, which would not be held exactly.
pub(crate) fn parse_milli_beats(text: &str) -> Option<u64> {
    let (whole, decimals): (&str, &str) = text.split_once('.').unwrap_or((text, ""));
    let digits_only = |part: &str| part.bytes().all(|byte: u8| byte.is_ascii_digit());
    // A point must be followed by a decimal: "112." is a typing slip.
    let point_without_decimals: bool = text.contains('.') && decimals.is_empty();
    if whole.is_empty()
        || !digits_only(whole)
        || !digits_only(decimals)
        || decimals.len() > 3
        || point_without_decimals
    {
        return None;
    }
    // Pad the decimals to three digits: "5" is 500 mbeats, "125" is 125.
    let milli_part: u64 = format!("{decimals:0<3}").parse::<u64>().ok()?;
    whole
        .parse::<u64>()
        .ok()?
        .checked_mul(1000)?
        .checked_add(milli_part)
}

/// Why `n beats/s` is refused, with the same tempo in beats per minute to
/// type instead: milli-beats/s × 60 s/min = milli-beats/min.
pub(crate) fn beats_per_second_refused(written: &str, milli_beats_per_second: u64) -> String {
    /// Seconds in a minute, to turn beats per second into beats per minute.
    const SECONDS_PER_MINUTE: u64 = 60;
    let instead: String = milli_beats_per_second
        .checked_mul(SECONDS_PER_MINUTE)
        .map_or_else(
            || String::from("its number × 60"),
            |milli_beats_per_minute: u64| {
                let whole: u64 = milli_beats_per_minute / 1000;
                let thousandths: u64 = milli_beats_per_minute % 1000;
                if thousandths == 0 {
                    whole.to_string()
                } else {
                    format!(
                        "{whole}.{}",
                        format!("{thousandths:03}").trim_end_matches('0')
                    )
                }
            },
        );
    format!(
        "{written} beats/s is no longer read. Write the tempo in beats per minute: \
         {instead} beats/min"
    )
}

/// `tempo 120 beats/min` or `tempo 112.5 beats/min`: a number of beats per
/// minute with up to three decimals, the beat being the one the meter
/// defines.
fn read_tempo<'a>(section: &mut OpenSection, after: &'a [Word]) -> Result<&'a [Word], String> {
    let wrong = || {
        String::from(
            "write the tempo in beats per minute, e.g. tempo 120 beats/min or \
             tempo 112.5 beats/min (up to 3 decimals)",
        )
    };
    let [number, unit, rest @ ..] = after else {
        return Err(wrong());
    };
    let milli_beats: u64 = parse_milli_beats(&number.text).ok_or_else(wrong)?;
    let number_written = || MilliBeats {
        milli_beats,
        text: number.text.clone(),
    };
    let written: WrittenTempo = match unit.text.as_str() {
        "beats/min" => WrittenTempo::BeatsPerMinute(number_written()),
        "beats/s" => return Err(beats_per_second_refused(&number.text, milli_beats)),
        // The note-value units of earlier song files (q/min, e/min, ...).
        old if old.ends_with("/min") || old.ends_with("/s") => {
            return Err(format!(
                "{old} is no longer read. Write the tempo in beats, e.g. tempo {} \
                 beats/min. The meter says what a beat is (in 6/8, a dotted quarter)",
                number.text
            ));
        }
        _ => return Err(wrong()),
    };
    if milli_beats == 0 {
        return Err(String::from(
            "a tempo of 0 beats never plays. Use more than 0",
        ));
    }
    if section.section_defaults.tempo {
        return Err(String::from(TEMPO_AND_SECTION_TEMPO_DEFAULT));
    }
    if section.tempo.replace(written).is_some() {
        return Err(String::from("tempo is written twice in this section"));
    }
    Ok(rest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vocabulary::song::ElementContents;

    const DEMO: &str = include_str!(
        "../../../songs_canonical/count_in_and_verse/song_test_count_in_and_verse.song"
    );

    fn errors_of(text: &str) -> Vec<String> {
        parse_song("test.song", text)
            .unwrap_err()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn the_demo_song_loads() {
        let song: Song = parse_song("song_test_count_in_and_verse.song", DEMO).unwrap();
        assert_eq!(song.name(), "Song test count-in and verse");
        assert_eq!(song.tracks().len(), 5);
        assert_eq!(song.sections().len(), 2);
        let verse: &Section = &song.sections()[1];
        assert_eq!(verse.repeat_count(), 2);
        assert_eq!(verse.bar_count(), 2);
        assert_eq!(verse.lines().len(), 4);
        // The count-in takes the song's key; the verse names its own.
        assert_eq!(
            song.sections()[0].key().map(|key| key.to_string()),
            Some(String::from("C major"))
        );
        assert!(song.sections()[0].count_in());
    }

    #[test]
    fn the_second_chord_carries_to_the_rest_of_its_bar() {
        let song: Song = parse_song("song_test_count_in_and_verse.song", DEMO).unwrap();
        let keys: &Line = song.sections()[1]
            .lines()
            .iter()
            .find(|line| line.track_name() == "Keys")
            .unwrap();
        // I:q / / /: four elements, all the I chord.
        let first_four: Vec<String> = keys.elements()[..4]
            .iter()
            .map(|element| match element.contents() {
                Some(ElementContents::Chord(chord)) => chord.to_string(),
                _ => String::from("?"),
            })
            .collect();
        assert_eq!(first_four, vec!["I"; 4]);
    }

    // Every song below is a file in songs_canonical/song_file/. Each file
    // starts with two comment lines, so a line number in a message is the
    // number the file shows.

    #[test]
    fn a_line_for_an_undeclared_track_names_the_track() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/undeclared_track.song"
        ));
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("test.song line 18:"));
        assert!(errors[0].contains("\"Drums\" is not a track of the song"));
    }

    #[test]
    fn a_chord_on_the_bass_is_refused_with_the_place() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/chord_on_bass.song"
        ));
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("bar 1 beat 4:"), "{}", errors[0]);
    }

    #[test]
    fn lines_of_different_length_are_reported_at_the_section() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/lines_of_different_length.song"
        ));
        assert!(errors[0].contains("same number of bars"), "{}", errors[0]);
    }

    #[test]
    fn a_song_without_a_lead_or_clock_is_refused() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/no_lead_or_clock.song"
        ));
        assert!(errors[0].contains("clock and transport"), "{}", errors[0]);
    }

    #[test]
    fn a_composition_without_meter_and_tempo_is_refused() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/missing_meter_and_tempo.song"
        ));
        assert!(
            errors[0].contains("song_composition needs the key, meter and tempo"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn mistakes_in_a_track_block_are_all_reported() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/track_block_mistakes.song"
        ));
        // A third error follows (section "S" has no usable line, as track "A"
        // failed): the two track mistakes come first.
        assert!(errors.len() >= 2, "{errors:?}");
        assert!(errors[0].contains("test.song line 9:"));
        assert!(errors[1].contains("\"bass_synth\" is not a track type"));
    }

    #[test]
    fn a_cue_not_defined_is_refused() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/cue_not_defined.song"
        ));
        assert!(errors[0].contains("no cue named \"Stop\""), "{}", errors[0]);
    }

    /// The one message of a song that must not load, checked to name its
    /// line and say why.
    fn one_cue_error(text: &str, line: usize, why: &str) {
        let errors: Vec<String> = errors_of(text);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains(&format!("test.song line {line}:")),
            "{}",
            errors[0]
        );
        assert!(errors[0].contains(why), "{}", errors[0]);
    }

    #[test]
    fn a_cue_whose_definition_gives_no_value_needs_one_at_its_use() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_value_missing.song"),
            16,
            "defined as cc 74 with no value, so the use gives it",
        );
    }

    #[test]
    fn start_stop_and_continue_take_no_value() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_value_on_transport.song"),
            16,
            "\"start\" sends start, which takes no value here",
        );
    }

    #[test]
    fn a_cue_value_out_of_range_is_refused() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_value_out_of_range.song"),
            16,
            "controller value 130 is out of range",
        );
    }

    #[test]
    fn a_message_written_directly_is_refused() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_message_written_directly.song"),
            14,
            "\"cc 74\" is a message, and a cue is used only through its definition",
        );
    }

    #[test]
    fn a_cue_may_not_take_a_message_as_its_name() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_named_as_message.song"),
            6,
            "\"cc 74\" reads as a message, not a name",
        );
    }

    #[test]
    fn a_definition_without_a_symbol_is_refused() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_without_symbol.song"),
            6,
            "cue \"LPF\" names no symbol",
        );
    }

    #[test]
    fn a_symbol_fontaudio_does_not_publish_is_refused() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_symbol_not_a_glyph.song"),
            6,
            "symbol \"fad-plya\" is not a fontaudio glyph name. Use a name listed in \
             assets/fonts/fontaudio/fontaudio.json",
        );
    }

    #[test]
    fn a_cues_hint_and_notes_are_read() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/cue_hint_and_notes.song"),
        )
        .unwrap();
        let arp: &CueDefinition = &song.cue_definitions()[0];
        assert_eq!(
            arp.hint().map(vocabulary::cue::CueHint::text),
            Some("Arp division")
        );
        // Kept as written, less the common indent; #, | and --- are text.
        assert_eq!(
            arp.notes(),
            Some(
                "Volca FM arp division, CC 50 # 0x32 --- not a comment\n\nDivision | Decimal CC \
                 Range\n  1/12   | 0 – 11"
            )
        );
        let start: &CueDefinition = &song.cue_definitions()[1];
        assert_eq!(start.hint(), None);
        assert_eq!(start.notes(), None);
    }

    #[test]
    fn a_hint_longer_than_20_characters_is_refused() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_hint_too_long.song"),
            6,
            "hint \"Arpeggiator division 1\" has 22 characters; a hint is at most 20",
        );
    }

    #[test]
    fn notes_of_a_cue_not_defined_are_refused() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_notes_undefined.song"),
            7,
            "cue_notes \"ArpDvi\": there is no cue \"ArpDvi\" under cue_definitions",
        );
    }

    #[test]
    fn a_second_notes_block_for_one_cue_is_refused() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_notes_twice.song"),
            10,
            "a second cue_notes \"ArpDiv\" block",
        );
    }

    #[test]
    fn a_notes_block_not_closed_is_refused() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/cue_notes_not_closed.song"
        ));
        assert!(
            errors.iter().any(|error: &String| {
                error.contains("test.song line 7:")
                    && error.contains("cue_notes \"ArpDiv\" is not closed")
            }),
            "{errors:?}"
        );
    }

    #[test]
    fn a_named_cue_sends_cc_only() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_named_program.song"),
            6,
            "a named cue sends cc only. Use the fixed name for it: cue \"program\" program 3",
        );
    }

    #[test]
    fn a_fixed_name_sends_its_own_message() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_fixed_name_other_message.song"),
            6,
            "\"start\" is a fixed name and sends its own message, not stop",
        );
    }

    #[test]
    fn only_the_two_options_follow_a_cue_name() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_option_not_known.song"),
            16,
            "the options after a cue's name are \"1st repeat only\" and delay_cue:<n>ms",
        );
    }

    #[test]
    fn a_cue_name_defined_twice_is_refused() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_defined_twice.song"),
            7,
            "the cue \"LPF\" is already defined",
        );
    }

    #[test]
    fn a_cue_defined_in_a_track_block_is_refused() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/cue_in_track_block.song"
        ));
        assert!(errors[0].contains("test.song line 12:"), "{}", errors[0]);
        assert!(
            errors[0].contains("Move this line under cue_definitions"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn cue_lines_belong_to_a_voice_track_by_number() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/cue_lines.song"),
        )
        .unwrap();
        let roles: Vec<(&str, LineRole)> = song.sections()[0]
            .lines()
            .iter()
            .map(|line: &Line| (line.track_name(), line.role()))
            .collect();
        let cue_line = |number: u8| LineRole::CueLine(CueLineNumber::new(number).unwrap());
        assert_eq!(
            roles,
            vec![
                ("Keys", LineRole::VoiceLayer(VoiceLayerNumber::FIRST)),
                ("Keys", cue_line(1)),
                ("Keys", cue_line(2)),
                ("Bass", LineRole::VoiceLayer(VoiceLayerNumber::FIRST)),
                ("Bass", cue_line(1)),
            ]
        );
    }

    #[test]
    fn a_cue_control_track_is_refused() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_control_track.song"),
            14,
            "cue_control no longer exists. Place cues on a cue line",
        );
    }

    #[test]
    fn cue_lines_count_from_one() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_line_zero.song"),
            17,
            "cue lines are counted from 1",
        );
    }

    #[test]
    fn a_cue_line_holds_cues_only() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_line_with_a_note.song"),
            17,
            "a cue is placed by its name in quotes",
        );
    }

    #[test]
    fn a_cue_on_a_voice_layer_is_refused() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_on_voice_layer.song"),
            16,
            "cues belong on a cue line",
        );
    }

    #[test]
    fn cue_line_stands_alone_after_the_track_name() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_line_with_dynamics.song"),
            17,
            "cue_line stands alone after the track's name",
        );
    }

    #[test]
    fn first_repeat_only_belongs_inside_repeat_signs() {
        one_cue_error(
            include_str!("../../../songs_canonical/song_file/cue_first_repeat_outside_repeat.song"),
            16,
            "is written in a bar outside repeat signs",
        );
    }

    /// (name, repeat count, tempo in milli-quarters/min) of each section that plays.
    fn plays_of(text: &str) -> Vec<(String, u32, u64)> {
        parse_song("test.song", text)
            .unwrap()
            .sections()
            .iter()
            .map(|section: &Section| {
                (
                    section.name().to_string(),
                    section.repeat_count(),
                    section.tempo().milli_quarters_per_minute(),
                )
            })
            .collect()
    }

    fn named_plays(plays: &[(&str, u32, u64)]) -> Vec<(String, u32, u64)> {
        plays
            .iter()
            .map(|&(name, repeats, tempo)| (name.to_string(), repeats, tempo))
            .collect()
    }

    #[test]
    fn an_entry_plays_its_own_tempo_its_sections_or_the_current_song_tempo() {
        // milli-beats/min = beats/min × 1000; every meter here is 4/4.
        assert_eq!(
            plays_of(include_str!(
                "../../../songs_canonical/song_file/entry_tempo_choices.song"
            )),
            named_plays(&[
                // The count-in plays the current song tempo, not its 140.
                ("Count-in", 1, 100_000),
                ("A", 1, 100_000),
                ("A", 1, 120_000),
                ("A", 1, 150_000),
                // After the tempo line, the current song tempo is 90.
                ("A", 1, 90_000),
                ("A", 1, 120_000),
            ])
        );
    }

    #[test]
    fn use_section_tempo_default_is_only_for_an_entry() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/section_tempo_default_on_a_section.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 15:"), "{errors:?}");
        assert!(
            errors[0].contains("use_section_tempo_default belongs on a song composition entry"),
            "{errors:?}"
        );
    }

    #[test]
    fn an_entry_writes_a_tempo_or_the_section_tempo_default_not_both() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/entry_tempo_and_section_tempo_default.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 20:"), "{errors:?}");
        assert!(
            errors[0].contains("an entry writes either a tempo or use_section_tempo_default"),
            "{errors:?}"
        );
    }

    #[test]
    fn a_section_with_repeat_0_is_left_out_as_if_commented_out() {
        // B (140 beats/min) is not played and does not change the tempo for the entries after it:
        // C plays at A's 100 beats/min = 100000 milli-quarters/min.
        assert_eq!(
            plays_of(include_str!(
                "../../../songs_canonical/song_file/section_repeat_0.song"
            )),
            named_plays(&[("A", 2, 100_000), ("C", 1, 100_000)])
        );
    }

    #[test]
    fn a_section_named_twice_in_the_composition_plays_twice() {
        assert_eq!(
            plays_of(include_str!(
                "../../../songs_canonical/song_file/section_played_again.song"
            )),
            named_plays(&[
                ("A", 1, 100_000),
                ("B", 1, 100_000),
                // B writes its own tempo, and its entry plays the current song tempo.
                ("A", 3, 100_000),
                ("D", 1, 100_000),
            ])
        );
    }

    #[test]
    fn a_section_with_repeat_0_can_be_played_by_name_later() {
        assert_eq!(
            plays_of(include_str!(
                "../../../songs_canonical/song_file/section_repeat_0_then_again.song"
            )),
            named_plays(&[("A", 2, 100_000)])
        );
    }

    #[test]
    fn a_composition_entry_must_name_a_defined_section() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/composition_names_unknown_section.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("\"B\" is not a section of this song"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn a_section_with_a_repeat_is_refused() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/section_with_repeat.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("section \"A\" has a repeat"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn two_sections_with_lines_may_not_share_a_name() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/section_two_with_one_name.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("two sections are named \"A\""),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn a_song_whose_sections_all_have_repeat_0_is_refused() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/section_all_repeat_0.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("every entry in song_composition has repeat 0"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn a_composition_entry_may_change_key_and_tempo() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/composition_entry_overrides.song"),
        )
        .unwrap();
        let played: Vec<(String, u64)> = song
            .sections()
            .iter()
            .map(|section: &Section| {
                (
                    format!("{:?}", section.key()),
                    section.tempo().milli_quarters_per_minute(),
                )
            })
            .collect();
        assert_eq!(played.len(), 3);
        assert!(
            played[0].0.contains('C') && played[0].1 == 100_000,
            "{played:?}"
        );
        assert!(
            played[1].0.contains('D') && played[1].1 == 120_000,
            "{played:?}"
        );
        assert_eq!(
            played[2], played[0],
            "an entry's override holds for that entry only"
        );
    }

    #[test]
    fn a_key_and_tempo_line_between_entries_sets_the_base_for_those_below() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/composition_rebase.song"),
        )
        .unwrap();
        let played: Vec<(String, u64)> = song
            .sections()
            .iter()
            .map(|section: &Section| {
                (
                    format!("{:?}", section.key()),
                    section.tempo().milli_quarters_per_minute(),
                )
            })
            .collect();
        assert_eq!(played.len(), 3);
        assert!(
            played[0].0.contains('C') && played[0].1 == 100_000,
            "{played:?}"
        );
        assert_eq!(played[1], played[2], "both follow the new base");
        // The key line overrides "Riff"'s own C major, and the tempo line
        // sets the tempo.
        assert!(
            played[1].0.contains('D') && played[1].1 == 190_000,
            "{played:?}"
        );
    }

    /// Each pitch a track's line plays, entry by entry.
    fn pitches_of_track(song: &Song, track: &str) -> Vec<Vec<String>> {
        song.sections()
            .iter()
            .map(|section: &Section| {
                section
                    .lines()
                    .iter()
                    .find(|line: &&Line| line.track_name() == track)
                    .unwrap()
                    .elements()
                    .iter()
                    .filter_map(|line_element: &vocabulary::song::LineElement| {
                        match line_element.contents() {
                            Some(ElementContents::Notes(notes)) => Some(notes[0].to_string()),
                            _ => None,
                        }
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_key_override_keeps_the_sections_intervals() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/key_override_keeps_intervals.song"),
        )
        .unwrap();
        // One section, composed once: the override plays it on the new
        // tonic, the chromatic A1 included (C#2 becomes E2, not Fb2).
        assert_eq!(
            pitches_of_track(&song, "Bass"),
            vec![
                vec!["C2", "C#2", "G2", "B1"],
                vec!["Eb2", "E2", "Bb2", "D2"]
            ]
        );
    }

    #[test]
    fn a_midi_note_track_is_never_transposed() {
        let song: Song = parse_song(
            "test.song",
            include_str!(
                "../../../songs_canonical/song_file/midi_note_track_with_several_notes.song"
            ),
        )
        .unwrap();
        assert_eq!(
            pitches_of_track(&song, "Beat"),
            vec![vec!["C4", "D4", "A4", "A4"], vec!["C4", "D4", "A4", "A4"]]
        );
        assert_eq!(
            pitches_of_track(&song, "Keys"),
            vec![vec!["C4", "E4"], vec!["Eb4", "G4"]]
        );
    }

    #[test]
    fn a_key_line_overrides_the_entries_below_it() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/key_line_overrides.song"),
        )
        .unwrap();
        let keys: Vec<String> = song
            .sections()
            .iter()
            .map(|section: &Section| {
                section
                    .key()
                    .map_or_else(String::new, |key| key.to_string())
            })
            .collect();
        assert_eq!(keys, ["C major", "F major", "E major", "C major"]);
        assert_eq!(
            pitches_of_track(&song, "Bass"),
            vec![vec!["C2"], vec!["F2"], vec!["E2"], vec!["C2"]]
        );
    }

    #[test]
    fn an_override_moves_to_the_nearest_tonic() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/key_override_nearest_tonic.song"),
        )
        .unwrap();
        assert_eq!(
            pitches_of_track(&song, "Bass"),
            vec![vec!["C2"], vec!["B1"], vec!["F#1"], vec!["E2"]]
        );
    }

    #[test]
    fn each_section_is_kept_as_composed_and_each_entry_names_its_modifiers() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/composed_and_played.song"),
        )
        .unwrap();
        // Every section as composed, played or not, in the order written.
        let composed: Vec<(&str, String, u64)> = song
            .composed_sections()
            .iter()
            .map(|section: &Section| {
                (
                    section.name(),
                    section
                        .key()
                        .map_or_else(String::new, |key| key.to_string()),
                    section.tempo().milli_quarters_per_minute(),
                )
            })
            .collect();
        assert_eq!(
            composed,
            [
                ("Riff", String::from("C major"), 90_000),
                ("Sketch", String::from("D major"), 100_000)
            ]
        );
        assert!(
            song.composed_sections()
                .iter()
                .all(|section: &Section| section.modifiers().is_empty())
        );
        // The first entry plays the Riff in its own key at the song tempo:
        // a tempo modifier only.
        let first: &[Modifier] = song.sections()[0].modifiers().list();
        assert!(
            matches!(first, [Modifier::Tempo(tempo)] if tempo.milli_quarters_per_minute() == 100_000),
            "{first:?}"
        );
        // The second plays it in A minor at 120: a key of the other mode,
        // which an edit cannot be written back through, and a tempo.
        let second = song.sections()[1].modifiers();
        assert!(
            second
                .transposition()
                .is_some_and(Transposition::changes_mode)
        );
        assert!(second.check_edit_written_back().is_err());
        assert!(second.list().iter().any(|modifier: &Modifier| matches!(
            modifier,
            Modifier::Tempo(tempo) if tempo.milli_quarters_per_minute() == 120_000
        )));
    }

    #[test]
    fn a_key_line_of_the_other_mode_plays_a_minor_section_in_major() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/key_line_other_mode.song"),
        )
        .unwrap();
        let keys: Vec<String> = song
            .sections()
            .iter()
            .map(|section: &Section| {
                section
                    .key()
                    .map_or_else(String::new, |key| key.to_string())
            })
            .collect();
        assert_eq!(keys, ["A minor", "C major"]);
        // The raised seventh G♯ already sounds C major's seventh step: B.
        assert_eq!(
            contents_of_track(&song, "Bass"),
            vec![vec!["A1", "G#1", "F2", "G2"], vec!["C2", "B1", "A2", "B2"]]
        );
        // V7 (E7) is outside A natural minor and keeps its kind and root;
        // the leading-tone chord (G♯ diminished) is C major's vii°.
        assert_eq!(
            contents_of_track(&song, "Keys"),
            vec![vec!["i", "V7", "VI", "vii°"], vec!["I", "V7", "vi", "vii°"]]
        );
    }

    #[test]
    fn use_section_key_default_is_only_for_an_entry() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/section_key_default_on_a_section.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 15:"), "{errors:?}");
        assert!(
            errors[0].contains("use_section_key_default belongs on a song composition entry"),
            "{errors:?}"
        );
    }

    #[test]
    fn tonic_octave_is_refused_and_says_what_replaced_it() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/tonic_octave_removed.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 18:"), "{errors:?}");
        assert!(
            errors[0].contains("tonic_octave is no longer written"),
            "{errors:?}"
        );
    }

    #[test]
    fn key_section_is_refused_with_the_new_spelling() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/key_section_old_spelling.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 20:"), "{errors:?}");
        assert!(
            errors[0].contains("key section is now written use_section_key_default"),
            "{errors:?}"
        );
    }

    #[test]
    fn an_entry_writes_a_key_or_the_section_key_default_not_both() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/section_key_override_and_default.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 20:"), "{errors:?}");
        assert!(
            errors[0].contains(
                "an entry writes one of key, use_section_key_default or use_song_key, not two"
            ),
            "{errors:?}"
        );
    }

    #[test]
    fn a_key_override_of_the_other_mode_moves_each_note_and_chord_to_its_step() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/key_override_other_mode.song"),
        )
        .unwrap();
        // C major to A minor: the tonic down a minor third, then each note
        // on its step of A natural minor.
        assert_eq!(
            contents_of_track(&song, "Bass"),
            vec![vec!["C2", "E2", "G2", "B2"], vec!["A1", "C2", "E2", "G2"]]
        );
        assert_eq!(
            contents_of_track(&song, "Keys"),
            vec![
                vec!["I", "ii7", "V7", "vii°"],
                vec!["i", "iiø7", "v7", "VII"]
            ]
        );
    }

    #[test]
    fn a_voice_track_must_say_what_its_notes_are() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/track_without_notes.song"
        ));
        assert!(errors[0].starts_with("test.song line 9:"), "{errors:?}");
        assert!(errors[0].contains("Add notes pitched"), "{errors:?}");
    }

    #[test]
    fn every_section_but_the_count_in_needs_its_own_key() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/section_without_key.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 15:"), "{errors:?}");
        assert!(errors[0].contains("has no key. Add its key"), "{errors:?}");
    }

    #[test]
    fn the_count_in_takes_the_songs_key() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/count_in_with_key.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 20:"), "{errors:?}");
        assert!(errors[0].contains("takes the song's key"), "{errors:?}");
    }

    #[test]
    fn an_interval_is_refused_and_says_notes_are_named() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/interval_written.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].starts_with("test.song line 16:")
                && errors[0].contains("\"P5\" is an interval. Notes are named now"),
            "{errors:?}"
        );
    }

    #[test]
    fn a_section_without_a_meter_is_refused() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/section_without_meter.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("section \"B\" has no meter"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn a_composition_entry_may_not_change_the_meter() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/composition_entry_meter.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("an entry may change the key and the tempo, not the meter"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn a_section_defined_after_the_composition_plays() {
        assert_eq!(
            plays_of(include_str!(
                "../../../songs_canonical/song_file/composition_forward_references.song"
            )),
            named_plays(&[
                ("Verse", 1, 100_000),
                ("Chorus", 1, 100_000),
                ("Verse", 1, 100_000),
            ])
        );
    }

    #[test]
    fn a_song_has_exactly_one_composition() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/composition_two_blocks.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("only one song_composition"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn a_song_without_a_composition_is_refused() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/composition_missing.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("has no song_composition"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn a_composition_must_be_closed() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/composition_unclosed.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("End it with song_composition_close"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn a_count_in_is_only_allowed_on_the_first_section_played() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/composition_late_count_in.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("count-in"), "{}", errors[0]);
    }

    fn tempos_of(text: &str) -> Vec<u64> {
        parse_song("test.song", text)
            .unwrap()
            .sections()
            .iter()
            .map(|section: &Section| section.tempo().milli_quarters_per_minute())
            .collect()
    }

    #[test]
    fn a_tempo_counts_the_beats_of_its_meter() {
        // 4/4: quarter-note beats. 120 beats/min = 120 q/min.
        // 6/8: dotted-quarter beats. 60 beats/min × 1.5 q/beat = 90 q/min.
        assert_eq!(
            tempos_of(include_str!(
                "../../../songs_canonical/song_file/tempo_4_4_and_6_8.song"
            )),
            vec![120_000, 90_000]
        );
        // 3/8: eighth-note beats. 30 beats/min × 0.5 q/beat = 15 q/min.
        assert_eq!(
            tempos_of(include_str!(
                "../../../songs_canonical/song_file/tempo_3_8_and_9_8.song"
            )),
            vec![15_000, 90_000]
        );
    }

    #[test]
    fn a_tempo_may_come_before_its_meter() {
        // 120 dotted quarters/min × 1.5 q = 180 q/min.
        assert_eq!(
            tempos_of(include_str!(
                "../../../songs_canonical/song_file/tempo_before_meter.song"
            )),
            vec![120_000, 180_000]
        );
    }

    #[test]
    fn a_tempo_in_beats_per_second_is_refused() {
        // 0.5 beats/s × 60 s/min = 30 beats/min, the tempo to write instead.
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/tempo_per_second_refused.song"
        ));
        assert_eq!(
            errors,
            vec![String::from(
                "test.song line 17: 0.5 beats/s is no longer read. Write the tempo in beats \
                 per minute: 30 beats/min"
            )]
        );
    }

    #[test]
    fn home_octave_is_refused_and_says_what_replaced_it() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/home_octave_removed.song"
        ));
        // The refused track leaves its section without a line: a second
        // message follows from the first, so only the first is checked.
        assert!(errors[0].starts_with("test.song line 13:"), "{}", errors[0]);
        assert!(errors[0].contains("+8va"), "{}", errors[0]);
    }

    #[test]
    fn the_composition_tempo_keeps_its_beats_per_minute_across_meters() {
        // 120 beats/min in 4/4 stays 120 beats/min in 3/4 (a quarter note
        // beat both times: 120 q/min) and in 6/8 (a dotted quarter beat:
        // 120 beats/min × 1.5 q/beat = 180 q/min), and back in 4/4.
        assert_eq!(
            tempos_of(include_str!(
                "../../../songs_canonical/song_file/tempo_across_meter_change.song"
            )),
            vec![120_000, 120_000, 180_000, 120_000]
        );
    }

    #[test]
    fn a_note_value_tempo_says_to_write_beats() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/tempo_in_note_values.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains(
                "e/min is no longer read. Write the tempo in beats, e.g. tempo 30 beats/min"
            ),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn a_tempo_without_a_beat_number_and_a_unit_is_refused() {
        // "tempo 120", "tempo 112.1234 beats/min", "tempo .5 beats/min",
        // "tempo 112. beats/min", "tempo 120 bpm" and "tempo 0 beats/min".
        for (written, text) in [
            (
                "tempo 120",
                include_str!("../../../songs_canonical/song_file/tempo_refused_1.song"),
            ),
            (
                "tempo 112.1234 beats/min",
                include_str!("../../../songs_canonical/song_file/tempo_refused_2.song"),
            ),
            (
                "tempo .5 beats/min",
                include_str!("../../../songs_canonical/song_file/tempo_refused_3.song"),
            ),
            (
                "tempo 112. beats/min",
                include_str!("../../../songs_canonical/song_file/tempo_refused_4.song"),
            ),
            (
                "tempo 120 bpm",
                include_str!("../../../songs_canonical/song_file/tempo_refused_5.song"),
            ),
            (
                "tempo 0 beats/min",
                include_str!("../../../songs_canonical/song_file/tempo_refused_6.song"),
            ),
        ] {
            let errors: Vec<String> = errors_of(text);
            assert_eq!(errors.len(), 1, "{written}: {errors:?}");
            assert!(errors[0].starts_with("test.song line 17:"), "{}", errors[0]);
        }
    }

    #[test]
    fn a_fractional_tempo_is_held_exactly() {
        // 4/4: 112.5 beats/min × 1 q/beat = 112500 mq/min. 6/8: 100.5
        // beats/min × 1.5 q/beat = 150.75 q/min = 150750 mq/min.
        for (text, expected_milli_quarters_per_minute) in [
            (
                include_str!("../../../songs_canonical/song_file/fractional_tempo_4_4_112_5.song"),
                112_500_u64,
            ),
            (
                include_str!(
                    "../../../songs_canonical/song_file/fractional_tempo_4_4_112_125.song"
                ),
                112_125,
            ),
            (
                include_str!("../../../songs_canonical/song_file/fractional_tempo_6_8_100_5.song"),
                150_750,
            ),
        ] {
            let song: Song = parse_song("test.song", text).unwrap();
            assert_eq!(
                song.sections()[0].tempo().milli_quarters_per_minute(),
                expected_milli_quarters_per_minute,
                "{text}"
            );
        }
    }

    #[test]
    fn a_fractional_tempo_that_is_not_whole_milli_quarters_is_refused() {
        // 16th-note beats (x/16 meters): 0.001 beats/min × 0.25 q/beat is
        // 0.25 mq/min, not whole.
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/fractional_tempo_not_whole.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        // Reported at the section's line, where the meter and tempo meet.
        assert!(errors[0].starts_with("test.song line 16:"), "{}", errors[0]);
    }

    #[test]
    fn a_compound_meter_above_twelve_is_refused_at_its_line() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/meter_15_8.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 17:"), "{}", errors[0]);
        assert!(errors[0].contains("15/8 is not read yet"), "{}", errors[0]);
    }

    #[test]
    fn common_and_cut_time_are_read_with_their_signs() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/common_and_cut_time.song"),
        )
        .unwrap();
        let meters: Vec<(String, MeterSign)> = song
            .sections()
            .iter()
            .map(|section: &Section| (section.time_signature().to_string(), section.meter_sign()))
            .collect();
        assert_eq!(
            meters,
            vec![
                (String::from("4/4"), MeterSign::Common),
                (String::from("2/2"), MeterSign::Cut),
                (String::from("4/4"), MeterSign::Numbers),
            ]
        );
    }

    #[test]
    fn beat_grouping_is_kept_with_its_meter() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/grouping_kept.song"),
        )
        .unwrap();
        let groupings: Vec<Option<String>> = song
            .sections()
            .iter()
            .map(|section: &Section| section.beat_grouping().map(ToString::to_string))
            .collect();
        // B writes 7/8 and the same grouping; C writes its own; D has a new
        // meter and so no grouping.
        assert_eq!(
            groupings,
            vec![
                Some(String::from("2+2+3")),
                Some(String::from("2+2+3")),
                Some(String::from("3+2")),
                None
            ]
        );
    }

    #[test]
    fn a_grouping_that_does_not_fill_the_bar_is_refused_at_its_section() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/grouping_not_filling_the_bar.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 12:"), "{}", errors[0]);
        assert!(
            errors[0].contains("the grouping 2+2+2 adds up to 6 pulses, but a bar of 7/8 has 7"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn a_grouping_that_is_not_numbers_says_how_to_write_one() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/grouping_not_numbers.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 13:"), "{}", errors[0]);
        assert!(
            errors[0].contains("\"2+x\" is not a grouping"),
            "{}",
            errors[0]
        );
    }

    /// The chords or notes of the `track`'s line in each section, as text.
    fn contents_of_track(song: &Song, track: &str) -> Vec<Vec<String>> {
        song.sections()
            .iter()
            .map(|section: &Section| {
                section
                    .lines()
                    .iter()
                    .find(|line: &&Line| line.track_name() == track)
                    .unwrap()
                    .elements()
                    .iter()
                    .map(|line_element: &vocabulary::song::LineElement| {
                        match line_element.contents() {
                            Some(ElementContents::Chord(chord)) => chord.to_string(),
                            Some(ElementContents::Notes(notes)) => notes[0].to_string(),
                            other => format!("{other:?}"),
                        }
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn repeat_signs_are_written_out() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/repeat_signs.song"),
        )
        .unwrap();
        let bar_counts: Vec<u32> = song.sections().iter().map(Section::bar_count).collect();
        assert_eq!(bar_counts, vec![6, 3, 3]);
        let keys: Vec<Vec<String>> = contents_of_track(&song, "Keys");
        assert_eq!(keys[0], vec!["I", "ii7", "V", "ii7", "V", "IV"]);
        assert_eq!(keys[1], vec!["I", "I", "I"]);
        // A `/` at the start of a group plays what came before the sign.
        assert_eq!(keys[2], vec!["I", "I", "I"]);
        let bass: Vec<Vec<String>> = contents_of_track(&song, "Bass");
        assert_eq!(bass[0], vec!["C2", "G2", "D2", "C2", "G2", "D2"]);
        assert_eq!(bass[2], vec!["C2", "C2", "C2"]);
    }

    #[test]
    fn a_bar_again_plays_the_bar_before() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/bar_again.song"),
        )
        .unwrap();
        let bar_counts: Vec<u32> = song.sections().iter().map(Section::bar_count).collect();
        assert_eq!(bar_counts, vec![4, 7, 2]);
        let keys: Vec<Vec<String>> = contents_of_track(&song, "Keys");
        assert_eq!(keys[0], vec!["I", "I", "V", "V"]);
        assert_eq!(keys[1], vec!["I", "IV", "IV", "IV", "IV", "V", "V"]);
        assert_eq!(keys[2], vec!["I", "I", "I", "I"]);
        let bass: Vec<Vec<String>> = contents_of_track(&song, "Bass");
        assert_eq!(bass[0], vec!["C2", "G2", "C2", "G2", "C2", "G2", "D2"]);
        assert_eq!(bass[1], vec!["C2", "F2", "F2", "F2", "F2", "G2", "G2"]);
        assert_eq!(bass[2], vec!["C2", "C2"]);
    }

    #[test]
    fn a_bar_again_with_no_bar_before_is_refused() {
        for (text, bar_number) in [
            (
                include_str!("../../../songs_canonical/song_file/bar_again_first.song"),
                1,
            ),
            (
                include_str!("../../../songs_canonical/song_file/bar_again_in_group.song"),
                2,
            ),
            (
                include_str!("../../../songs_canonical/song_file/bar_again_after_group.song"),
                4,
            ),
        ] {
            let message: String = repeat_sign_error(text);
            assert!(
                message.contains(&format!(
                    "bar {bar_number}: % has no bar before it here. Write the bar out"
                )),
                "{message}"
            );
        }
    }

    #[test]
    fn adjacent_repeat_signs_share_a_bar_line() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/repeat_signs_adjacent.song"),
        )
        .unwrap();
        let keys: Vec<Vec<String>> = contents_of_track(&song, "Keys");
        assert_eq!(keys[0], vec!["I", "V", "I", "V", "ii", "V", "ii", "V"]);
    }

    fn repeat_sign_error(text: &str) -> String {
        let errors: Vec<String> = errors_of(text);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 14:"), "{}", errors[0]);
        errors[0].clone()
    }

    #[test]
    fn a_repeat_sign_inside_another_is_refused() {
        let message: String = repeat_sign_error(include_str!(
            "../../../songs_canonical/song_file/repeat_sign_nested.song"
        ));
        assert!(message.contains("Repeat signs do not nest"), "{message}");
    }

    #[test]
    fn a_repeat_sign_not_closed_is_refused() {
        let message: String = repeat_sign_error(include_str!(
            "../../../songs_canonical/song_file/repeat_sign_not_closed.song"
        ));
        assert!(message.contains("opened and not closed"), "{message}");
    }

    #[test]
    fn a_repeat_sign_not_opened_is_refused() {
        let message: String = repeat_sign_error(include_str!(
            "../../../songs_canonical/song_file/repeat_sign_not_opened.song"
        ));
        assert!(
            message.contains("closes a group that was not opened"),
            "{message}"
        );
    }

    #[test]
    fn a_repeat_sign_with_zero_plays_is_refused() {
        let message: String = repeat_sign_error(include_str!(
            "../../../songs_canonical/song_file/repeat_sign_zero.song"
        ));
        assert!(
            message.contains("bar 2: |%0 plays the bars no times. Write |% to play them twice"),
            "{message}"
        );
    }

    #[test]
    fn a_repeat_sign_with_one_play_is_refused() {
        let message: String = repeat_sign_error(include_str!(
            "../../../songs_canonical/song_file/repeat_sign_once.song"
        ));
        assert!(
            message.contains(
                "bar 3: |%1 plays the bars only once. Write |% to play them twice, or take the \
                 repeat signs off to play them once"
            ),
            "{message}"
        );
    }

    #[test]
    fn a_repeat_sign_with_no_bars_is_refused() {
        let message: String = repeat_sign_error(include_str!(
            "../../../songs_canonical/song_file/repeat_sign_empty.song"
        ));
        assert!(message.contains("no bars between"), "{message}");
    }

    /// (start ticks, length ticks, sounding, accented) of each element of
    /// the `track`'s first line in the first section.
    fn places_of_track(
        song: &Song,
        track: &str,
        rhythm_line_only: bool,
    ) -> Vec<(u64, u64, bool, bool)> {
        let lines: Vec<&Line> = song.sections()[0]
            .lines()
            .iter()
            .filter(|line: &&Line| line.track_name() == track)
            .collect();
        let line: &Line = if rhythm_line_only { lines[1] } else { lines[0] };
        line.elements()
            .iter()
            .map(|line_element: &vocabulary::song::LineElement| {
                let element = line_element.element();
                (
                    element.start().ticks(),
                    element.length().ticks(),
                    element.kind() == vocabulary::rhythm_pattern::ElementKind::Sounding,
                    element.marks().accent() == vocabulary::rhythm_pattern::AccentLevel::Accent,
                )
            })
            .collect()
    }

    #[test]
    fn euclid_spreads_hits_over_the_bar() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/euclid.song"),
        )
        .unwrap();
        // euclid(3,8) is x..x..x. in steps of an eighth; euclid(2,5) is
        // x.x.. in steps of a fifth of the bar, in the second bar.
        let bar_ticks: u64 = vocabulary::ticks::TICKS_PER_WHOLE_NOTE;
        let eighth_ticks: u64 = vocabulary::ticks::TICKS_PER_EIGHTH_NOTE;
        let fifth_ticks: u64 = bar_ticks / 5;
        let expected: Vec<(u64, u64, bool, bool)> = vec![
            (0, eighth_ticks, true, false),
            (eighth_ticks, 2 * eighth_ticks, false, false),
            (3 * eighth_ticks, eighth_ticks, true, false),
            (4 * eighth_ticks, 2 * eighth_ticks, false, false),
            (6 * eighth_ticks, eighth_ticks, true, false),
            (7 * eighth_ticks, eighth_ticks, false, false),
            (bar_ticks, fifth_ticks, true, true),
            (bar_ticks + fifth_ticks, fifth_ticks, false, false),
            (bar_ticks + 2 * fifth_ticks, fifth_ticks, true, true),
            (bar_ticks + 3 * fifth_ticks, 2 * fifth_ticks, false, false),
        ];
        let bass: Vec<(u64, u64, bool, bool)> = places_of_track(&song, "Bass", false);
        // The first bar's hits carry no accent; the second bar's carry it.
        assert_eq!(bass, expected);
        // A hit on a rhythm line with nothing before the colon takes its contents from the source.
        let keys: Vec<(u64, u64, bool, bool)> = places_of_track(&song, "Keys", true);
        assert_eq!(keys[..6], expected[..6]);
    }

    fn euclid_error(text: &str) -> String {
        let errors: Vec<String> = errors_of(text);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("test.song line 18:"), "{}", errors[0]);
        errors[0].clone()
    }

    #[test]
    fn euclid_with_no_hits_is_refused() {
        let message: String = euclid_error(include_str!(
            "../../../songs_canonical/song_file/euclid_no_hits.song"
        ));
        assert!(
            message.contains("euclid(0,8) needs at least 1 hit and no more hits than steps"),
            "{message}"
        );
    }

    #[test]
    fn euclid_with_more_hits_than_steps_is_refused() {
        let message: String = euclid_error(include_str!(
            "../../../songs_canonical/song_file/euclid_more_hits_than_steps.song"
        ));
        assert!(
            message.contains("euclid(9,8) needs at least 1 hit"),
            "{message}"
        );
    }

    #[test]
    fn euclid_beside_another_element_is_refused() {
        let message: String = euclid_error(include_str!(
            "../../../songs_canonical/song_file/euclid_not_alone.song"
        ));
        assert!(message.contains("euclid fills the whole bar"), "{message}");
    }

    fn bar_counts_of(text: &str) -> Vec<u32> {
        parse_song("test.song", text)
            .unwrap()
            .sections()
            .iter()
            .map(Section::bar_count)
            .collect()
    }

    #[test]
    fn a_line_goes_on_over_the_text_lines_below_it() {
        // The Keys line over two text lines with a comment between, the Bass
        // line written under its bare name.
        assert_eq!(
            bar_counts_of(include_str!(
                "../../../songs_canonical/song_file/line_continues_below.song"
            )),
            vec![4]
        );
    }

    #[test]
    fn a_mistake_in_a_continuation_names_its_own_text_line() {
        // Bar 3, on line 19, is short; the message counts bars along the line.
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/continuation_bar_short.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].starts_with("test.song line 19: line \"Keys\": bar 3 is 4/4 and short"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn bars_not_under_a_line_are_refused() {
        // Before any line in the section (line 18).
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/bars_before_any_line.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].starts_with("test.song line 18: bars with no line above them"),
            "{}",
            errors[0]
        );
        // After a setting (line 20), which ends the line above it.
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/bars_after_a_setting.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].starts_with("test.song line 20: bars with no line above them"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn joined_lines_of_different_lengths_are_reported() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/joined_lines_different_lengths.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
    }

    #[test]
    fn voice_layers_are_lines_of_their_own_on_one_track() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/voice_layers.song"),
        )
        .unwrap();
        let roles: Vec<String> = song.sections()[0]
            .lines()
            .iter()
            .map(|line: &Line| format!("{} {}", line.track_name(), line.role()))
            .collect();
        assert_eq!(
            roles,
            vec![
                "Keys voice layer 1",
                "Keys voice layer 2",
                "Keys voice layer 3",
                "Bass voice layer 1",
            ]
        );
    }

    #[test]
    fn a_line_without_voice_layer_is_layer_one_and_two_such_lines_are_refused() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/voice_layer_1_twice.song"
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("two lines for \"Keys\" voice layer 1"),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn voice_layer_mistakes_say_what_to_write() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/voice_layer_not_a_number.song"
        ));
        assert!(
            errors[0].contains("\"two\" is not a voice layer number"),
            "{}",
            errors[0]
        );
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/voice_layer_misspelt.song"
        ));
        assert!(
            errors[0].contains("after the track's name is not understood"),
            "{}",
            errors[0]
        );
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/voice_layer_on_bass.song"
        ));
        assert!(errors[0].contains("only voice layer 1"), "{}", errors[0]);
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/voice_layer_zero.song"
        ));
        assert!(errors[0].contains("counted from 1"), "{}", errors[0]);
    }

    #[test]
    fn a_voice_layer_may_be_named_in_its_track() {
        let song: Song = parse_song(
            "test.song",
            include_str!("../../../songs_canonical/song_file/voice_layer_named.song"),
        )
        .unwrap();
        let keys: &Track = &song.tracks()[1];
        let two: VoiceLayerNumber = VoiceLayerNumber::new(2).unwrap();
        let three: VoiceLayerNumber = VoiceLayerNumber::new(3).unwrap();
        assert_eq!(keys.voice_layer_display_name(two), "Inner");
        assert_eq!(keys.voice_layer_display_name(three), "3");
        let unnamed: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/song_file/voice_layer_used_but_not_named.song"
        ));
        assert!(
            unnamed[0].contains("voice_layer 2 \"Inner\""),
            "{}",
            unnamed[0]
        );
    }
}
