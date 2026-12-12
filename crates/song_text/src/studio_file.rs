//! The studio file: `studio "Name"`, its `port` declarations, a `track`
//! block for each song track it serves and a `destination` block for each
//! cue destination (Song Notation, section 6).
//!
//! A file with any mistake does not load, not even partly (EFS-6.3). That
//! the studio covers a particular song is a separate check
//! (`StudioConfiguration::unmet_needs`), made when both are loaded.

use player::studio_configuration::{
    DestinationOutput, MarkVelocities, StudioConfiguration, TrackOutput, VelocityLevels,
};
use vocabulary::duration::Duration;
use vocabulary::midi_values::{MidiChannel, Velocity};
use vocabulary::velocity_range::VelocityRange;

use crate::parse_error::ParseError;
use crate::text_line::{Word, keyword_rest, quoted_prefix, without_comment, words};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    Track,
    Destination,
}

/// A track or destination block while it is being read.
struct OpenBlock {
    kind: BlockKind,
    name: String,
    line_number: usize,
    port_name: Option<String>,
    channel: Option<MidiChannel>,
    minimum: Option<Velocity>,
    still_softer: Option<Velocity>,
    softer: Option<Velocity>,
    mezzo_forte: Option<Velocity>,
    accent: Option<Velocity>,
    marcato: Option<Velocity>,
    maximum: Option<Velocity>,
    octave_offset_octaves: Option<i8>,
    retrigger_gap: Option<Duration>,
    delay_trigger: Option<Duration>,
    errors_at_start: usize,
}

struct StudioReader<'a> {
    file_name: &'a str,
    errors: Vec<ParseError>,
    studio_name: Option<(String, usize)>,
    port_names: Vec<String>,
    tracks: Vec<TrackOutput>,
    destinations: Vec<DestinationOutput>,
    block: Option<OpenBlock>,
}

/// Reads a studio file.
///
/// # Errors
///
/// Every mistake found, in line order, each naming the file and line.
pub fn parse_studio(file_name: &str, text: &str) -> Result<StudioConfiguration, Vec<ParseError>> {
    let mut reader: StudioReader = StudioReader {
        file_name,
        errors: Vec::new(),
        studio_name: None,
        port_names: Vec::new(),
        tracks: Vec::new(),
        destinations: Vec::new(),
        block: None,
    };
    for (index, raw_line) in text.lines().enumerate() {
        let line: &str = without_comment(raw_line).trim();
        if !line.is_empty() {
            reader.read_line(index + 1, line);
        }
    }
    reader.finish()
}

impl StudioReader<'_> {
    fn report(&mut self, line_number: usize, message: String) {
        self.errors
            .push(ParseError::new(self.file_name, line_number, message));
    }

    fn read_line(&mut self, line_number: usize, line: &str) {
        let result: Result<(), String> = if let Some(rest) = keyword_rest(line, "studio") {
            self.start_studio(line_number, rest)
        } else if let Some(rest) = keyword_rest(line, "track") {
            self.start_block(BlockKind::Track, line_number, rest)
        } else if let Some(rest) = keyword_rest(line, "destination") {
            self.start_block(BlockKind::Destination, line_number, rest)
        } else if let Some(block) = self.block.as_mut() {
            read_settings(block, line)
        } else if let Some(rest) = keyword_rest(line, "port") {
            self.declare_port(rest)
        } else {
            Err(format!(
                "\"{line}\" is outside a block. Start one with studio \"Name\", port \"Name\", \
                 track \"Name\" or destination \"Name\""
            ))
        };
        if let Err(message) = result {
            self.report(line_number, message);
        }
    }

    fn start_studio(&mut self, line_number: usize, rest: &str) -> Result<(), String> {
        if self.studio_name.is_some() {
            return Err(String::from(
                "a second studio line. A file holds one studio",
            ));
        }
        match quoted_prefix(rest) {
            Some((name, "")) => {
                self.studio_name = Some((name.to_string(), line_number));
                Ok(())
            }
            _ => Err(String::from(
                "write the studio's name in quotes, e.g. studio \"Jim's studio\"",
            )),
        }
    }

    fn declare_port(&mut self, rest: &str) -> Result<(), String> {
        match quoted_prefix(rest) {
            Some((name, "")) => {
                self.port_names.push(name.to_string());
                Ok(())
            }
            _ => Err(String::from(
                "write the port's name in quotes, e.g. port \"Harmony\"",
            )),
        }
    }

    fn start_block(
        &mut self,
        kind: BlockKind,
        line_number: usize,
        rest: &str,
    ) -> Result<(), String> {
        self.finish_block();
        let Some((name, "")) = quoted_prefix(rest) else {
            return Err(String::from(
                "write the name in quotes, e.g. track \"Keys\" or destination \"SQ-1\"",
            ));
        };
        self.block = Some(OpenBlock {
            kind,
            name: name.to_string(),
            line_number,
            port_name: None,
            channel: None,
            minimum: None,
            still_softer: None,
            softer: None,
            mezzo_forte: None,
            accent: None,
            marcato: None,
            maximum: None,
            octave_offset_octaves: None,
            retrigger_gap: None,
            delay_trigger: None,
            errors_at_start: self.errors.len(),
        });
        Ok(())
    }

    /// Turns the open block into an output, or reports why not.
    fn finish_block(&mut self) {
        let Some(block) = self.block.take() else {
            return;
        };
        if self.errors.len() > block.errors_at_start {
            return;
        }
        let Some(port_name) = block.port_name.clone() else {
            self.report(
                block.line_number,
                format!(
                    "\"{}\" has no port. Add a line such as port \"Harmony\"",
                    block.name
                ),
            );
            return;
        };
        match block.kind {
            BlockKind::Destination => {
                if let Err(message) = destination_takes_only_port_and_channel(&block) {
                    self.report(block.line_number, message);
                    return;
                }
                self.destinations.push(DestinationOutput {
                    destination_name: block.name,
                    port_name,
                    channel: block.channel,
                });
            }
            BlockKind::Track => match build_track_output(&block, port_name) {
                Ok(output) => self.tracks.push(output),
                Err(message) => self.report(block.line_number, message),
            },
        }
    }

    fn finish(mut self) -> Result<StudioConfiguration, Vec<ParseError>> {
        self.finish_block();
        let Some((name, name_line)) = self.studio_name.clone() else {
            self.report(
                1,
                String::from("the file has no studio. Start it with studio \"Name\""),
            );
            return Err(self.errors);
        };
        if !self.errors.is_empty() {
            return Err(self.errors);
        }
        match StudioConfiguration::new(&name, self.port_names, self.tracks, self.destinations) {
            Ok(studio) => Ok(studio),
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

fn destination_takes_only_port_and_channel(block: &OpenBlock) -> Result<(), String> {
    if block.minimum.is_some()
        || block.still_softer.is_some()
        || block.softer.is_some()
        || block.mezzo_forte.is_some()
        || block.accent.is_some()
        || block.marcato.is_some()
        || block.maximum.is_some()
        || block.octave_offset_octaves.is_some()
        || block.retrigger_gap.is_some()
        || block.delay_trigger.is_some()
    {
        return Err(format!(
            "destination \"{}\" takes only a port and a channel",
            block.name
        ));
    }
    Ok(())
}

/// The track's output, or what to change in its `velocity` line, naming the
/// track.
fn build_track_output(block: &OpenBlock, port_name: String) -> Result<TrackOutput, String> {
    let velocity: VelocityLevels = track_velocities(block)
        .map_err(|message: String| format!("track \"{}\": {message}", block.name))?;
    Ok(TrackOutput {
        track_name: block.name.clone(),
        port_name,
        channel: block.channel,
        velocity,
        // Omitted: 0 octaves sends the note as written, and 0 ms changes no
        // timing; both are harmless (Song Notation, section 6).
        octave_offset_octaves: block.octave_offset_octaves.unwrap_or(0),
        retrigger_gap: block.retrigger_gap.unwrap_or(Duration::ZERO),
        delay_trigger: block.delay_trigger.unwrap_or(Duration::ZERO),
    })
}

/// The track's velocities from its `velocity` line (Song Notation, section
/// 6), checked: the range, `mezzo_forte` and the mark velocities.
fn track_velocities(block: &OpenBlock) -> Result<VelocityLevels, String> {
    // Omitted ends are 6 and 121, the range less a safety gap of about 5% at
    // each end (Song Notation, section 6).
    let range: VelocityRange = VelocityRange::new(
        block.minimum.unwrap_or(Velocity::DEFAULT_MINIMUM),
        block.maximum.unwrap_or(Velocity::DEFAULT_MAXIMUM),
    )
    .map_err(|e| e.to_string())?;
    // Omitted: mezzo-forte is sent at 64, the MIDI 1.0 specification's
    // mezzo-forte (Song Notation, section 6). A range that leaves 64 out
    // needs the musician to choose one.
    let normal: Velocity = match block.mezzo_forte {
        Some(normal) => normal,
        None if range.contains(Velocity::MEZZO_FORTE) => Velocity::MEZZO_FORTE,
        None => {
            return Err(format!(
                "the normal velocity 64 is outside minimum {} to maximum {}. Write \
                 mezzo_forte inside the range, e.g. velocity mezzo_forte {}",
                range.minimum().value(),
                range.maximum().value(),
                range.minimum().value()
            ));
        }
    };
    let marks: MarkVelocities = MarkVelocities {
        still_softer: block.still_softer,
        softer: block.softer,
        accent: block.accent,
        marcato: block.marcato,
    };
    VelocityLevels::new(range, normal, marks).map_err(|e| e.to_string())
}

/// Reads `port "X"  channel 1`, `velocity mezzo_forte 90  accent 105`,
/// `octave_offset -1 octaves`, `retrigger_gap 2 ms`, `delay_trigger 20 ms`,
/// in any order, on one line or several.
fn read_settings(block: &mut OpenBlock, text: &str) -> Result<(), String> {
    let all: Vec<Word> = words(text)?;
    let mut remaining: &[Word] = &all;
    while let Some((first, after)) = remaining.split_first() {
        if first.quoted {
            return Err(format!(
                "\"{}\" in quotes is not a setting. Expected port, channel, velocity, \
                 octave_offset, retrigger_gap or delay_trigger",
                first.text
            ));
        }
        remaining = match first.text.as_str() {
            "port" => read_port(block, after)?,
            "channel" => read_channel(block, after)?,
            "velocity" => read_velocity(block, after)?,
            "octave_offset" => read_octave_offset(block, after)?,
            "retrigger_gap" => {
                let (gap, rest) = read_milliseconds("retrigger_gap", after)?;
                set_once(&mut block.retrigger_gap, gap, "retrigger_gap")?;
                rest
            }
            "delay_trigger" => {
                let (delay, rest) = read_milliseconds("delay_trigger", after)?;
                set_once(&mut block.delay_trigger, delay, "delay_trigger")?;
                rest
            }
            other => {
                return Err(format!(
                    "\"{other}\" is not understood in a block. Expected port, channel, \
                     velocity, octave_offset, retrigger_gap or delay_trigger"
                ));
            }
        };
    }
    Ok(())
}

fn set_once<T>(slot: &mut Option<T>, value: T, what: &str) -> Result<(), String> {
    if slot.replace(value).is_some() {
        return Err(format!("{what} is written twice in this block"));
    }
    Ok(())
}

fn read_port<'a>(block: &mut OpenBlock, after: &'a [Word]) -> Result<&'a [Word], String> {
    match after.split_first() {
        Some((name, rest)) if name.quoted => {
            set_once(&mut block.port_name, name.text.clone(), "port")?;
            Ok(rest)
        }
        _ => Err(String::from(
            "write the port's name in quotes, e.g. port \"Harmony\"",
        )),
    }
}

fn read_channel<'a>(block: &mut OpenBlock, after: &'a [Word]) -> Result<&'a [Word], String> {
    let Some((number, rest)) = after.split_first() else {
        return Err(String::from("channel needs a number, e.g. channel 1"));
    };
    let channel_number: u8 = number
        .text
        .parse::<u8>()
        .map_err(|_| format!("\"{}\" is not a channel. Use 1 to 16", number.text))?;
    let channel: MidiChannel = MidiChannel::new(channel_number).map_err(|e| e.to_string())?;
    set_once(&mut block.channel, channel, "channel")?;
    Ok(rest)
}

/// `velocity minimum 20  softer 50  mezzo_forte 90  accent 105  maximum 121`:
/// words and numbers follow one another, in any order, until a word that is
/// not a velocity word.
fn read_velocity<'a>(block: &mut OpenBlock, after: &'a [Word]) -> Result<&'a [Word], String> {
    let mut remaining: &[Word] = after;
    let mut read_any: bool = false;
    while let [level, number, rest @ ..] = remaining {
        let slot: &mut Option<Velocity> = match level.text.as_str() {
            "minimum" => &mut block.minimum,
            "still_softer" => &mut block.still_softer,
            "softer" => &mut block.softer,
            "mezzo_forte" => &mut block.mezzo_forte,
            "accent" => &mut block.accent,
            "marcato" => &mut block.marcato,
            "maximum" => &mut block.maximum,
            "strong" => {
                return Err(String::from(
                    "\"strong\" is now written marcato, e.g. velocity mezzo_forte 90  marcato 120",
                ));
            }
            "normal" => {
                return Err(String::from(
                    "\"normal\" is now written mezzo_forte, e.g. velocity mezzo_forte 90",
                ));
            }
            _ => break,
        };
        let value: u8 = number.text.parse::<u8>().map_err(|_| {
            format!(
                "\"{}\" is not a velocity. Use 1 to 127, e.g. velocity mezzo_forte 90",
                number.text
            )
        })?;
        let velocity: Velocity = Velocity::new(value).map_err(|e| e.to_string())?;
        set_once(slot, velocity, &format!("velocity {}", level.text))?;
        remaining = rest;
        read_any = true;
    }
    if !read_any {
        return Err(String::from(
            "velocity needs a level and a number, e.g. velocity mezzo_forte 90  accent 105",
        ));
    }
    Ok(remaining)
}

fn read_octave_offset<'a>(block: &mut OpenBlock, after: &'a [Word]) -> Result<&'a [Word], String> {
    let wrong = || String::from("write the shift with its unit, e.g. octave_offset -1 octaves");
    let [number, unit, rest @ ..] = after else {
        return Err(wrong());
    };
    if unit.text != "octaves" && unit.text != "octave" {
        return Err(wrong());
    }
    let octaves: i8 = number.text.parse::<i8>().map_err(|_| wrong())?;
    set_once(&mut block.octave_offset_octaves, octaves, "octave_offset")?;
    Ok(rest)
}

fn read_milliseconds<'a>(
    keyword: &str,
    after: &'a [Word],
) -> Result<(Duration, &'a [Word]), String> {
    let wrong = || format!("write {keyword} with its unit, e.g. {keyword} 2 ms");
    let [number, unit, rest @ ..] = after else {
        return Err(wrong());
    };
    if unit.text != "ms" {
        return Err(wrong());
    }
    let milliseconds: u64 = number.text.parse::<u64>().map_err(|_| wrong())?;
    Ok((Duration::from_ms(milliseconds), rest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use vocabulary::rhythm_pattern::AccentLevel;

    const DEMO: &str = include_str!(
        "../../../songs_canonical/count_in_and_verse/song_test_count_in_and_verse.studio"
    );

    fn errors_of(text: &str) -> Vec<String> {
        parse_studio("test.studio", text)
            .unwrap_err()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn the_demo_studio_loads() {
        let studio: StudioConfiguration =
            parse_studio("song_test_count_in_and_verse.studio", DEMO).unwrap();
        assert_eq!(studio.name(), "Song test studio");
        assert_eq!(studio.port_names().len(), 5);
        let bass: &TrackOutput = studio.output_of("Bass").unwrap();
        assert_eq!(bass.channel.unwrap().number(), 2);
        assert_eq!(bass.octave_offset_octaves, -1);
        assert_eq!(bass.retrigger_gap, Duration::from_ms(2));
        assert_eq!(bass.velocity.for_level(AccentLevel::Accent).value(), 115);
        assert!(studio.output_of("Clock").unwrap().channel.is_none());
        assert_eq!(
            studio
                .destination("SQ-1")
                .unwrap()
                .channel
                .unwrap()
                .number(),
            1
        );
    }

    // The studios and songs below are files in songs_canonical/studio_file/.
    // Each starts with two comment lines, so a line number in a message is
    // the number the file shows.

    #[test]
    fn a_block_without_a_port_is_reported_at_its_name() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/studio_file/block_without_port.studio"
        ));
        assert_eq!(errors.len(), 1);
        assert!(errors[0].starts_with("test.studio line 4:"));
        assert!(errors[0].contains("has no port"));
    }

    #[test]
    fn units_and_ranges_are_checked() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/studio_file/units_and_ranges.studio"
        ));
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(errors[0].contains("channel 17"));
        assert!(errors[1].contains("retrigger_gap 2 ms"));
        assert!(errors[2].contains("velocity 0"));
    }

    #[test]
    fn a_delay_trigger_is_read_and_omitted_means_none() {
        let studio: StudioConfiguration = parse_studio(
            "s.studio",
            include_str!("../../../songs_canonical/studio_file/delay_trigger.studio"),
        )
        .unwrap();
        assert_eq!(
            studio.output_of("A").unwrap().delay_trigger,
            Duration::from_ms(20)
        );
        assert_eq!(studio.output_of("B").unwrap().delay_trigger, Duration::ZERO);
    }

    #[test]
    fn a_track_without_a_mezzo_forte_velocity_plays_at_64() {
        let studio: StudioConfiguration = parse_studio(
            "s.studio",
            include_str!("../../../songs_canonical/studio_file/no_mezzo_forte_velocity.studio"),
        )
        .unwrap();
        for track_name in ["A", "B"] {
            let normal: Velocity = studio.output_of(track_name).unwrap().velocity.normal();
            assert_eq!(normal.value(), 64, "track {track_name}");
        }
    }

    #[test]
    fn normal_is_now_written_mezzo_forte() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/studio_file/normal_instead_of_mezzo_forte.studio"
        ));
        assert!(errors[0].contains("written mezzo_forte"), "{}", errors[0]);
    }

    #[test]
    fn strong_is_now_written_marcato() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/studio_file/strong_instead_of_marcato.studio"
        ));
        assert!(errors[0].contains("written marcato"), "{}", errors[0]);
    }

    #[test]
    fn every_velocity_word_is_read_in_any_order() {
        let studio: StudioConfiguration = parse_studio(
            "s.studio",
            include_str!("../../../songs_canonical/studio_file/all_velocity_words.studio"),
        )
        .unwrap();
        let levels: VelocityLevels = studio.output_of("A").unwrap().velocity;
        assert_eq!(levels.range().minimum().value(), 20);
        assert_eq!(levels.range().maximum().value(), 127);
        assert_eq!(levels.normal().value(), 90);
        let marks: MarkVelocities = levels.marks();
        let given: [Option<u8>; 4] = [
            marks.still_softer,
            marks.softer,
            marks.accent,
            marks.marcato,
        ]
        .map(|velocity: Option<Velocity>| velocity.map(Velocity::value));
        assert_eq!(given, [Some(30), Some(50), Some(105), Some(115)]);
    }

    /// The one message for a studio file that holds one mistake.
    fn only_error(text: &str) -> String {
        let errors: Vec<String> = errors_of(text);
        assert_eq!(errors.len(), 1, "{errors:?}");
        errors[0].clone()
    }

    #[test]
    fn a_minimum_not_below_the_maximum_is_refused() {
        assert_eq!(
            only_error(include_str!(
                "../../../songs_canonical/studio_file/velocity_minimum_not_below_maximum.studio"
            )),
            "test.studio line 5: track \"A\": minimum 100 is not below maximum 90. \
             Lower minimum or raise maximum"
        );
    }

    #[test]
    fn a_velocity_above_the_maximum_is_refused() {
        assert_eq!(
            only_error(include_str!(
                "../../../songs_canonical/studio_file/velocity_above_maximum.studio"
            )),
            "test.studio line 5: track \"A\": accent 127 is above maximum 121. \
             Lower accent or raise maximum"
        );
    }

    #[test]
    fn a_velocity_below_the_minimum_is_refused() {
        assert_eq!(
            only_error(include_str!(
                "../../../songs_canonical/studio_file/velocity_below_minimum.studio"
            )),
            "test.studio line 5: track \"A\": softer 10 is below minimum 20. \
             Raise softer or lower minimum"
        );
    }

    #[test]
    fn velocities_out_of_order_are_refused() {
        assert_eq!(
            only_error(include_str!(
                "../../../songs_canonical/studio_file/velocities_out_of_order.studio"
            )),
            "test.studio line 5: track \"A\": accent 115 is louder than marcato 110. \
             Lower accent or raise marcato"
        );
    }

    #[test]
    fn an_unwritten_mezzo_forte_outside_the_range_is_refused() {
        assert_eq!(
            only_error(include_str!(
                "../../../songs_canonical/studio_file/mezzo_forte_default_outside_range.studio"
            )),
            "test.studio line 5: track \"A\": the normal velocity 64 is outside minimum 70 \
             to maximum 127. Write mezzo_forte inside the range, e.g. velocity mezzo_forte 70"
        );
    }

    #[test]
    fn an_undeclared_port_is_reported() {
        let errors: Vec<String> = errors_of(include_str!(
            "../../../songs_canonical/studio_file/undeclared_port.studio"
        ));
        assert!(errors[0].contains("does not declare"), "{}", errors[0]);
    }

    #[test]
    fn the_demo_studio_covers_the_demo_song() {
        let song = crate::song_file::parse_song(
            "song_test_count_in_and_verse.song",
            include_str!(
                "../../../songs_canonical/count_in_and_verse/song_test_count_in_and_verse.song"
            ),
        )
        .unwrap();
        let studio: StudioConfiguration =
            parse_studio("song_test_count_in_and_verse.studio", DEMO).unwrap();
        assert_eq!(studio.unmet_needs(&song), vec![]);
    }

    #[test]
    fn a_song_track_without_a_studio_entry_is_named() {
        let song = crate::song_file::parse_song(
            "song_test_count_in_and_verse.song",
            include_str!(
                "../../../songs_canonical/count_in_and_verse/song_test_count_in_and_verse.song"
            ),
        )
        .unwrap();
        let studio: StudioConfiguration = parse_studio(
            "count_in_and_verse_without_bass_entry.studio",
            include_str!(
                "../../../songs_canonical/studio_file/count_in_and_verse_without_bass_entry.studio"
            ),
        )
        .unwrap();
        let unmet: Vec<String> = studio
            .unmet_needs(&song)
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(unmet.len(), 1);
        assert!(unmet[0].contains("no entry for the song's track \"Bass\""));
    }

    #[test]
    fn a_mark_the_song_uses_needs_no_studio_velocity() {
        let song = crate::song_file::parse_song(
            "count_in_and_verse_with_marcato_bass.song",
            include_str!(
                "../../../songs_canonical/studio_file/count_in_and_verse_with_marcato_bass.song"
            ),
        )
        .unwrap();
        let studio: StudioConfiguration =
            parse_studio("song_test_count_in_and_verse.studio", DEMO).unwrap();
        let unmet: Vec<String> = studio
            .unmet_needs(&song)
            .iter()
            .map(ToString::to_string)
            .collect();
        // The marcato is relative to the track's normal velocity when the
        // studio gives no marcato velocity.
        assert!(unmet.is_empty(), "{unmet:?}");
    }
}
