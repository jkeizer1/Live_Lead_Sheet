//! The edits F1 (Arrange Song Sections) makes: the `song_composition`
//! block's start, its change lines and its entries, and the few section
//! facts that belong to arranging (a section's name, a new section, the
//! meter of a section that holds only rests). Each takes the text and its
//! outline and gives the new text; the document reads it back with the song
//! file's reader before keeping it, so what is kept is exactly what the
//! text player plays.

use vocabulary::key::Key;
use vocabulary::rhythm_pattern::ElementKind;
use vocabulary::song::{Line, LineElement, Section, Song, Track, TrackKind};
use vocabulary::time_signature::{MeterSign, TimeSignature};

use crate::edits::TextLines;
use crate::line_bars::rest_bar;
use crate::line_text::{NoteSpelling, WrittenBar, line_text};
use crate::section_transpose::set_section_key_moving_notes;
use crate::song_source::{
    CompositionRowSource, CompositionSource, SectionSource, SongSource, indentation,
    replace_setting,
};

fn composition(source: &SongSource) -> Result<&CompositionSource, String> {
    source
        .composition
        .as_ref()
        .ok_or_else(|| String::from("the song has no song_composition block"))
}

/// The indentation the block's lines take: that of its first entry, else
/// two spaces.
fn block_indent(lines: &TextLines, composition: &CompositionSource) -> String {
    composition
        .entries
        .first()
        .and_then(|entry| lines.lines.get(entry.index))
        .or_else(|| {
            composition
                .start_indices
                .iter()
                .find(|index: &&usize| **index != composition.open_index)
                .and_then(|index: &usize| lines.lines.get(*index))
        })
        .map_or_else(
            || String::from("  "),
            |line: &String| indentation(line).to_string(),
        )
}

/// How many words a setting's value has: `C major` 2, `4/4` 1,
/// `120 beats/min` 2.
fn value_word_count(keyword: &str) -> usize {
    if keyword == "meter" { 1 } else { 2 }
}

/// The meter as two numbers: `3/4`.
#[must_use]
pub fn meter_words(meter: TimeSignature) -> String {
    format!(
        "{}/{}",
        meter.pulses_per_bar(),
        meter.pulses_per_whole_note()
    )
}

/// A meter as the song writes it: its figures, and whether it is drawn as
/// numbers or as C (`meter C`, 4/4) or ¢ (`meter CC`, 2/2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrittenMeter {
    pub meter: TimeSignature,
    pub sign: MeterSign,
}

impl WrittenMeter {
    /// The meter written as two numbers.
    #[must_use]
    pub fn numbers(meter: TimeSignature) -> WrittenMeter {
        WrittenMeter {
            meter,
            sign: MeterSign::Numbers,
        }
    }

    /// As written after `meter`: `3/4`, `C` or `CC`.
    #[must_use]
    pub fn words(self) -> String {
        self.sign
            .word()
            .map_or_else(|| meter_words(self.meter), str::to_string)
    }
}

/// A typed tempo made into what the song writes: `112.5` gives
/// `112.5 beats/min`. The number is held exactly by the reader, so only
/// whole thousandths of a beat are taken.
///
/// # Errors
///
/// When the text is not a number above 0 with at most three decimals.
pub fn tempo_words_from_typed(typed: &str) -> Result<String, String> {
    let number: &str = typed.trim();
    let wrong = || format!("\"{number}\" is not a tempo. Type beats per minute, e.g. 120 or 112.5");
    let (whole, decimals): (&str, &str) = number.split_once('.').unwrap_or((number, ""));
    let digits_only = |text: &str| {
        text.chars()
            .all(|character: char| character.is_ascii_digit())
    };
    if whole.is_empty() || !digits_only(whole) || !digits_only(decimals) {
        return Err(wrong());
    }
    if decimals.len() > 3 {
        return Err(format!(
            "\"{number}\" has more than three decimals. A tempo is held to a thousandth of a beat"
        ));
    }
    if whole.trim_start_matches('0').is_empty() && decimals.trim_matches('0').is_empty() {
        return Err(String::from("a tempo of 0 never plays. Use more than 0"));
    }
    Ok(format!("{number} beats/min"))
}

/// milli-beats/min → the number the song writes: 120000 → `120`,
/// 112500 → `112.5`.
#[must_use]
pub fn beats_per_minute_text(milli_beats_per_minute: u64) -> String {
    let whole: u64 = milli_beats_per_minute / 1000;
    let thousandths: u64 = milli_beats_per_minute % 1000;
    if thousandths == 0 {
        whole.to_string()
    } else {
        let decimals: String = format!("{thousandths:03}");
        format!("{whole}.{}", decimals.trim_end_matches('0'))
    }
}

/// The milli-beats per minute of tempo words written in beats/min, `None`
/// for any other unit.
#[must_use]
pub fn milli_beats_per_minute_of(tempo_words: &str) -> Option<u64> {
    let number: &str = tempo_words.strip_suffix(" beats/min")?;
    let (whole, decimals): (&str, &str) = number.split_once('.').unwrap_or((number, ""));
    if decimals.len() > 3 {
        return None;
    }
    let whole_beats: u64 = whole.parse().ok()?;
    // Decimals padded to thousandths: "5" is 500 thousandths.
    let thousandths: u64 = if decimals.is_empty() {
        0
    } else {
        format!("{decimals:0<3}").parse().ok()?
    };
    Some(whole_beats * 1000 + thousandths)
}

/// The song's starting `key`, `meter` or `tempo`, written in place.
///
/// # Errors
///
/// When the song has no composition or the start lacks the setting.
pub fn set_start_setting(
    text: &str,
    source: &SongSource,
    keyword: &str,
    value: &str,
) -> Result<String, String> {
    let composition: &CompositionSource = composition(source)?;
    let mut lines: TextLines = TextLines::of(text);
    for index in &composition.start_indices {
        let Some(line) = lines.lines.get(*index) else {
            continue;
        };
        if let Some(changed) = replace_setting(line, keyword, value_word_count(keyword), value) {
            lines.lines[*index] = changed;
            return Ok(lines.joined());
        }
    }
    Err(format!(
        "the composition's first line has no {keyword} to change. Write key, meter and tempo there"
    ))
}

/// A change line written from its values: `key E minor  tempo 120 beats/min`.
fn change_text(indent: &str, key_words: Option<&str>, tempo_words: Option<&str>) -> String {
    let mut words: Vec<String> = Vec::new();
    if let Some(key) = key_words {
        words.push(format!("key {key}"));
    }
    if let Some(tempo) = tempo_words {
        words.push(format!("tempo {tempo}"));
    }
    format!("{indent}{}", words.join("  "))
}

/// The change line at text line `line_index` with new values; with neither
/// a key nor a tempo the line goes, since it would change nothing.
///
/// # Errors
///
/// When there is no change line there.
pub fn set_change(
    text: &str,
    source: &SongSource,
    line_index: usize,
    key_words: Option<&str>,
    tempo_words: Option<&str>,
) -> Result<String, String> {
    let composition: &CompositionSource = composition(source)?;
    let is_change: bool = composition.rows.iter().any(|row: &CompositionRowSource| {
        matches!(row, CompositionRowSource::Change(change) if change.index == line_index)
    });
    if !is_change {
        return Err(String::from("that row is not a key or tempo change"));
    }
    let mut lines: TextLines = TextLines::of(text);
    if key_words.is_none() && tempo_words.is_none() {
        lines.lines.remove(line_index);
        return Ok(lines.joined());
    }
    let indent: String = indentation(&lines.lines[line_index]).to_string();
    lines.lines[line_index] = change_text(&indent, key_words, tempo_words);
    Ok(lines.joined())
}

/// The composition's rows other than the start: a new line may go after
/// the start only if it is an entry, since a settings line before the
/// first entry belongs to the start.
fn insertion_line(composition: &CompositionSource, row: usize) -> Result<usize, String> {
    let written: &CompositionRowSource = composition
        .rows
        .get(row)
        .ok_or_else(|| format!("the composition has no row {}", row + 1))?;
    Ok(composition.row_line_index(written) + 1)
}

/// A change line after row `row`, giving a key, a tempo or both to every
/// entry below it.
///
/// # Errors
///
/// When the row is the start (a change goes after an entry), or the line
/// would give neither a key nor a tempo.
pub fn add_change_after(
    text: &str,
    source: &SongSource,
    row: usize,
    key_words: Option<&str>,
    tempo_words: Option<&str>,
) -> Result<String, String> {
    if key_words.is_none() && tempo_words.is_none() {
        return Err(String::from("a change line needs a key or a tempo"));
    }
    let composition: &CompositionSource = composition(source)?;
    if matches!(composition.rows.get(row), Some(CompositionRowSource::Start)) {
        return Err(String::from(
            "a key or tempo change goes after an entry. Select an entry, then add the change",
        ));
    }
    let at: usize = insertion_line(composition, row)?;
    let mut lines: TextLines = TextLines::of(text);
    let indent: String = block_indent(&lines, composition);
    lines
        .lines
        .insert(at, change_text(&indent, key_words, tempo_words));
    Ok(lines.joined())
}

/// An entry playing `section_name` once, after row `row`.
///
/// # Errors
///
/// When the song has no such section.
pub fn add_entry_after(
    text: &str,
    source: &SongSource,
    row: usize,
    section_name: &str,
) -> Result<String, String> {
    if source.section(section_name).is_none() {
        return Err(format!("the song has no section \"{section_name}\""));
    }
    let composition: &CompositionSource = composition(source)?;
    let at: usize = insertion_line(composition, row)?;
    let mut lines: TextLines = TextLines::of(text);
    let indent: String = block_indent(&lines, composition);
    lines
        .lines
        .insert(at, format!("{indent}\"{section_name}\""));
    Ok(lines.joined())
}

/// Takes the change line at text line `line_index` out.
///
/// # Errors
///
/// When there is no change line there.
pub fn remove_change(text: &str, source: &SongSource, line_index: usize) -> Result<String, String> {
    set_change(text, source, line_index, None, None)
}

/// Moves row `row` `delta` rows later (earlier when negative), past the
/// row next to it. The start stays first, and the row after the start must
/// be an entry, since a settings line there would belong to the start.
///
/// # Errors
///
/// When the move would leave either rule broken or pass either end.
pub fn move_row(
    text: &str,
    source: &SongSource,
    row: usize,
    delta: isize,
) -> Result<String, String> {
    let composition: &CompositionSource = composition(source)?;
    let rows: &[CompositionRowSource] = &composition.rows;
    if matches!(rows.get(row), Some(CompositionRowSource::Start) | None) {
        return Err(String::from(
            "the song's starting key, meter and tempo stay first",
        ));
    }
    let target: usize = row
        .checked_add_signed(delta)
        .filter(|target: &usize| *target >= 1 && *target < rows.len())
        .ok_or_else(|| String::from("the row is already at that end of the composition"))?;
    let mut order: Vec<&CompositionRowSource> = rows.iter().collect();
    order.swap(row, target);
    if matches!(order.get(1), Some(CompositionRowSource::Change(_))) {
        return Err(String::from(
            "a key or tempo change cannot come before the first entry. Change the song's start instead",
        ));
    }
    let from: usize = composition.row_line_index(&rows[row]);
    let to: usize = composition.row_line_index(&rows[target]);
    let mut lines: TextLines = TextLines::of(text);
    lines.lines.swap(from, to);
    Ok(lines.joined())
}

/// Why a section name cannot be used, if it cannot.
#[must_use]
pub fn section_name_problem(source: &SongSource, name: &str) -> Option<String> {
    if name.trim().is_empty() {
        return Some(String::from("Type a name for the section."));
    }
    if name != name.trim() {
        return Some(String::from(
            "A section name cannot start or end with a space.",
        ));
    }
    if name.contains('"') {
        return Some(String::from("A section name cannot hold a \" sign."));
    }
    if source.section(name).is_some() {
        return Some(format!(
            "The song already has a section \"{name}\". Choose another name."
        ));
    }
    None
}

/// The section called `old_name` is called `new_name`: its definition and
/// every entry that plays it.
///
/// # Errors
///
/// When there is no such section, or the new name cannot be used.
pub fn rename_section(
    text: &str,
    source: &SongSource,
    old_name: &str,
    new_name: &str,
) -> Result<String, String> {
    let section = source
        .section(old_name)
        .ok_or_else(|| format!("the song has no section \"{old_name}\""))?;
    if old_name == new_name {
        return Ok(text.to_string());
    }
    if let Some(problem) = section_name_problem(source, new_name) {
        return Err(problem.trim_end_matches('.').to_string());
    }
    let old_quoted: String = format!("\"{old_name}\"");
    let new_quoted: String = format!("\"{new_name}\"");
    let mut lines: TextLines = TextLines::of(text);
    let mut indices: Vec<usize> = vec![section.header_index];
    if let Some(composition) = source.composition.as_ref() {
        indices.extend(
            composition
                .entries
                .iter()
                .filter(|entry| entry.section_name == old_name)
                .map(|entry| entry.index),
        );
    }
    // The name is the first quoted word on each of these lines.
    for index in indices {
        if let Some(line) = lines.lines.get_mut(index) {
            *line = line.replacen(&old_quoted, &new_quoted, 1);
        }
    }
    Ok(lines.joined())
}

/// What the new-section dialog gives: the section's own facts. Its bars
/// are not among them; the Section Editor sets them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSection {
    pub name: String,
    pub meter: WrittenMeter,
    /// The meters after the first of a pattern the bars take in turn
    /// (`meter 4/4 3/4`); empty for one meter.
    pub meter_more: Vec<TimeSignature>,
    /// `None`: the section plays in the composition's key.
    pub key: Option<Key>,
    /// `None`: the section plays at the composition's tempo.
    pub tempo_words: Option<String>,
    pub count_in: bool,
}

impl NewSection {
    /// As written after `meter`: `3/4`, `C`, `4/4 3/4`.
    #[must_use]
    pub fn meter_words(&self) -> String {
        pattern_words(self.meter, &self.meter_more)
    }

    /// The meter of bar `bar_index` (from 0) of the section's rests: the
    /// meters in turn.
    #[must_use]
    pub fn meter_of_bar(&self, bar_index: usize) -> TimeSignature {
        pattern_meter_of_bar(self.meter, &self.meter_more, bar_index)
    }
}

/// A meter and the meters after it of a pattern, as written after
/// `meter`: `3/4`, `C`, `4/4 3/4`.
fn pattern_words(first: WrittenMeter, more: &[TimeSignature]) -> String {
    std::iter::once(first.words())
        .chain(more.iter().map(|meter: &TimeSignature| meter_words(*meter)))
        .collect::<Vec<String>>()
        .join(" ")
}

/// The meter of bar `bar_index` (from 0) when the bars take `first` and
/// then `more` in turn.
fn pattern_meter_of_bar(
    first: WrittenMeter,
    more: &[TimeSignature],
    bar_index: usize,
) -> TimeSignature {
    match bar_index % (1 + more.len()) {
        0 => first.meter,
        place => more[place - 1],
    }
}

/// The track a new section's bar of rest goes on: the lead, else the first
/// voice track.
fn first_bar_track(song: &Song) -> Option<&Track> {
    let voices = || {
        song.tracks()
            .iter()
            .filter(|track: &&Track| matches!(track.kind(), TrackKind::Voice { .. }))
    };
    voices()
        .find(|track: &&Track| matches!(track.kind(), TrackKind::Voice { lead: true, .. }))
        .or_else(|| voices().next())
}

/// A new section at the end of the file, with `bar_count` bars of rest on
/// the lead track (the song file needs a section to have a line), and an
/// entry that plays it once after row `row`.
///
/// # Errors
///
/// When the name cannot be used, or the song has no voice track.
pub fn add_new_section(
    text: &str,
    source: &SongSource,
    song: &Song,
    row: usize,
    new: &NewSection,
    bar_count: u32,
) -> Result<String, String> {
    if let Some(problem) = section_name_problem(source, &new.name) {
        return Err(problem.trim_end_matches('.').to_string());
    }
    let track: &Track = first_bar_track(song).ok_or_else(|| {
        String::from(
            "the song has no voice track for the section's bar. Add one in Song Settings (F6)",
        )
    })?;
    let composition: &CompositionSource = composition(source)?;
    let at: usize = insertion_line(composition, row)?;
    let mut lines: TextLines = TextLines::of(text);
    let indent: String = block_indent(&lines, composition);
    let mut header: String = format!("section \"{}\"", new.name);
    if new.count_in {
        header.push_str("  count-in");
    }
    let mut settings: Vec<String> = vec![format!("meter {}", new.meter_words())];
    if let Some(key) = new.key {
        settings.push(format!("key {key}"));
    }
    if let Some(tempo) = &new.tempo_words {
        settings.push(format!("tempo {tempo}"));
    }
    // Empty bars of rest, as many as asked for.
    let rest: Vec<WrittenBar> = (0..bar_count.max(1) as usize)
        .map(|bar_index: usize| rest_bar(new.meter_of_bar(bar_index)))
        .collect::<Result<Vec<WrittenBar>, String>>()?;
    // A bar of rest: no notes, so the spelling is not used.
    let bar_lines: Vec<String> = line_text(
        "  ",
        &format!("line \"{}\"", track.name()),
        &rest,
        NoteSpelling::NoteNames,
    )
    .map_err(|error| error.to_string())?;
    lines.lines.insert(at, format!("{indent}\"{}\"", new.name));
    if lines
        .lines
        .last()
        .is_some_and(|last: &String| !last.trim().is_empty())
    {
        lines.lines.push(String::new());
    }
    lines.lines.push(header);
    lines.lines.push(format!("  {}", settings.join("  ")));
    lines.lines.extend(bar_lines);
    Ok(lines.joined())
}

/// The text line without `keyword` and the `word_count` words after it,
/// and the space before them; the rest of the line stays as written.
/// `None` when the keyword is not on the line.
fn without_setting(line: &str, keyword: &str, word_count: usize) -> Option<String> {
    // Each word with its byte offset.
    let mut spans: Vec<(usize, &str)> = Vec::new();
    let mut start: Option<usize> = None;
    for (offset, character) in line.char_indices() {
        match (character.is_whitespace(), start) {
            (true, Some(begin)) => {
                spans.push((begin, &line[begin..offset]));
                start = None;
            }
            (false, None) => start = Some(offset),
            _ => {}
        }
    }
    if let Some(begin) = start {
        spans.push((begin, &line[begin..]));
    }
    let position: usize = spans.iter().position(|(_, word)| *word == keyword)?;
    let (last_start, last_word): (usize, &str) = *spans.get(position + word_count)?;
    let cut_end: usize = last_start + last_word.len();
    let cut_start: usize = match position.checked_sub(1) {
        // From the end of the word before, so its spaces go too.
        Some(before) => spans[before].0 + spans[before].1.len(),
        None => spans[position].0,
    };
    let rest: &str = if position == 0 {
        line[cut_end..].trim_start()
    } else {
        &line[cut_end..]
    };
    Some(format!("{}{rest}", &line[..cut_start]))
}

/// Takes `keyword` and its words off the section's setting lines; a setting
/// line left with nothing on it goes.
pub(crate) fn remove_section_setting(
    text: &str,
    source: &SongSource,
    section_name: &str,
    keyword: &str,
    word_count: usize,
) -> Result<String, String> {
    let section: &SectionSource = source
        .section(section_name)
        .ok_or_else(|| format!("the song has no section \"{section_name}\""))?;
    let mut lines: TextLines = TextLines::of(text);
    for index in &section.setting_indices {
        let Some(line) = lines.lines.get(*index) else {
            continue;
        };
        if let Some(changed) = without_setting(line, keyword, word_count) {
            if changed.trim().is_empty() && *index != section.header_index {
                lines.lines.remove(*index);
            } else {
                lines.lines[*index] = changed;
            }
            return Ok(lines.joined());
        }
    }
    Err(format!(
        "could not find the {keyword} of \"{section_name}\" in the text"
    ))
}

/// A section's own tempo, as written (`110 beats/min`); `None` takes it off,
/// so the section has no tempo of its own.
///
/// # Errors
///
/// When the section is not in the text, or has no tempo to take off.
pub fn set_section_tempo_words(
    text: &str,
    source: &SongSource,
    section_name: &str,
    tempo_words: Option<&str>,
) -> Result<String, String> {
    match tempo_words {
        // A tempo is two words: the number and its unit.
        Some(words) => {
            crate::edits::set_section_setting(text, source, section_name, "tempo", 2, words)
        }
        None => remove_section_setting(text, source, section_name, "tempo", 2),
    }
}

/// Writes `count-in` after the section's name on its header line.
fn add_count_in(text: &str, source: &SongSource, section_name: &str) -> Result<String, String> {
    let section: &SectionSource = source
        .section(section_name)
        .ok_or_else(|| format!("the song has no section \"{section_name}\""))?;
    let mut lines: TextLines = TextLines::of(text);
    let header: &str = lines
        .lines
        .get(section.header_index)
        .ok_or_else(|| format!("the song's text has no line {}", section.header_index + 1))?;
    let name_words: String = format!("section \"{section_name}\"");
    let at: usize = header
        .find(&name_words)
        .map(|start: usize| start + name_words.len())
        .ok_or_else(|| format!("could not find the header of \"{section_name}\" in the text"))?;
    let changed: String = format!("{}  count-in{}", &header[..at], &header[at..]);
    lines.lines[section.header_index] = changed;
    Ok(lines.joined())
}

/// Sets an existing section's own settings to `new`, as the section
/// settings form gives them (F1): each value that differs is written, taken
/// off, or changed where it stands, and the rest of the section is left as
/// composed. The name is changed last, with every entry that plays it. The
/// meter changes only while the section holds nothing but rests.
///
/// # Errors
///
/// When the section does not exist, a value cannot be found in the text,
/// the meter cannot change, or the new name cannot be used.
pub fn set_section_settings(
    text: &str,
    source: &SongSource,
    song: &Song,
    section_name: &str,
    new: &NewSection,
) -> Result<String, String> {
    let now: &SectionSource = source
        .section(section_name)
        .ok_or_else(|| format!("the song has no section \"{section_name}\""))?;
    let (count_in, key_words, tempo_words, meter_words_now): (
        bool,
        Option<String>,
        Option<String>,
        Option<String>,
    ) = (
        now.count_in,
        now.key_words.clone(),
        now.tempo_words.clone(),
        now.meter_words.clone(),
    );
    let mut text: String = text.to_string();
    // Each step reads the outline again: the one before moved the lines.
    if new.count_in != count_in {
        text = if new.count_in {
            add_count_in(&text, &SongSource::read(&text), section_name)?
        } else {
            remove_section_setting(&text, &SongSource::read(&text), section_name, "count-in", 0)?
        };
    }
    let new_key_words: Option<String> = new.key.map(|key: Key| key.to_string());
    if new_key_words != key_words {
        text = match (new.key, &key_words) {
            // A new key for a section that has one: its notes and numerals
            // move with it, in either mode, as the key dialog moves them.
            (Some(key), Some(_)) => set_section_key_moving_notes(
                &text,
                &SongSource::read(&text),
                song,
                section_name,
                key,
            )?,
            // A key where there was none (the count-in had the song's):
            // there is no own key for its notes to move from.
            (Some(key), None) => crate::edits::set_section_setting(
                &text,
                &SongSource::read(&text),
                section_name,
                "key",
                2,
                &key.to_string(),
            )?,
            (None, _) => {
                remove_section_setting(&text, &SongSource::read(&text), section_name, "key", 2)?
            }
        };
    }
    if new.tempo_words != tempo_words {
        text = set_section_tempo_words(
            &text,
            &SongSource::read(&text),
            section_name,
            new.tempo_words.as_deref(),
        )?;
    }
    if meter_words_now.as_deref() != Some(new.meter_words().as_str()) {
        text = set_section_meter(
            &text,
            &SongSource::read(&text),
            song,
            section_name,
            (new.meter, &new.meter_more),
        )?;
    }
    if new.name != section_name {
        text = rename_section(&text, &SongSource::read(&text), section_name, &new.name)?;
    }
    Ok(text)
}

/// Removes a section: its block, and every entry of the composition that
/// plays it. The reader refuses the result when no entry is left to play.
///
/// # Errors
///
/// When the section does not exist.
pub fn delete_section(
    text: &str,
    source: &SongSource,
    section_name: &str,
) -> Result<String, String> {
    let section: &SectionSource = source
        .section(section_name)
        .ok_or_else(|| format!("the song has no section \"{section_name}\""))?;
    let mut doomed: Vec<usize> = (section.header_index..=section.last_index).collect();
    if let Some(composition) = source.composition.as_ref() {
        doomed.extend(
            composition
                .entries
                .iter()
                .filter(|entry| entry.section_name == section_name)
                .map(|entry| entry.index),
        );
    }
    let mut lines: TextLines = TextLines::of(text);
    // A blank line after the block goes with it, so no gap of two is left.
    if lines
        .lines
        .get(section.last_index + 1)
        .is_some_and(|line: &String| line.trim().is_empty())
    {
        doomed.push(section.last_index + 1);
    }
    doomed.sort_unstable();
    doomed.dedup();
    for index in doomed.into_iter().rev() {
        if index < lines.lines.len() {
            lines.lines.remove(index);
        }
    }
    Ok(lines.joined())
}

/// A copy of section `section_name`, named `new_name`, written just after
/// it: every setting and line as written, to be composed on its own. No
/// entry plays it yet.
///
/// # Errors
///
/// When the song has no such section, or the new name cannot be used.
pub fn copy_section(
    text: &str,
    source: &SongSource,
    section_name: &str,
    new_name: &str,
) -> Result<String, String> {
    if let Some(problem) = section_name_problem(source, new_name) {
        return Err(problem.trim_end_matches('.').to_string());
    }
    let section: &SectionSource = source
        .section(section_name)
        .ok_or_else(|| format!("the song has no section \"{section_name}\""))?;
    let mut lines: TextLines = TextLines::of(text);
    let mut block: Vec<String> = lines
        .lines
        .get(section.header_index..=section.last_index)
        .ok_or_else(|| format!("section \"{section_name}\" runs past the text"))?
        .to_vec();
    block[0] = block[0].replacen(
        &format!("section \"{section_name}\""),
        &format!("section \"{new_name}\""),
        1,
    );
    let after: usize = section.last_index + 1;
    let mut inserted: Vec<String> = vec![String::new()];
    inserted.extend(block);
    lines.lines.splice(after..after, inserted);
    Ok(lines.joined())
}

/// Section `section_name` moved one place earlier (`delta` −1) or later
/// (+1) among the sections, in the text: its block and its neighbour's
/// change places; what stands between them (blank lines, comments) stays.
///
/// # Errors
///
/// When the song has no such section, or it is already first or last.
pub fn move_section(
    text: &str,
    source: &SongSource,
    section_name: &str,
    delta: isize,
) -> Result<String, String> {
    let place: usize = source
        .sections
        .iter()
        .position(|section: &SectionSource| section.name == section_name)
        .ok_or_else(|| format!("the song has no section \"{section_name}\""))?;
    let other: usize = place
        .checked_add_signed(delta)
        .filter(|other: &usize| *other < source.sections.len())
        .ok_or_else(|| {
            format!(
                "\"{section_name}\" is already the {} section",
                if delta < 0 { "first" } else { "last" }
            )
        })?;
    let (earlier, later): (&SectionSource, &SectionSource) = if place < other {
        (&source.sections[place], &source.sections[other])
    } else {
        (&source.sections[other], &source.sections[place])
    };
    let mut lines: TextLines = TextLines::of(text);
    let line_count: usize = lines.lines.len();
    let part = |from: usize, to: usize| -> Result<Vec<String>, String> {
        lines
            .lines
            .get(from..to)
            .map(<[String]>::to_vec)
            .ok_or_else(|| String::from("the sections run past the text"))
    };
    let mut moved: Vec<String> = part(0, earlier.header_index)?;
    moved.extend(part(later.header_index, later.last_index + 1)?);
    moved.extend(part(earlier.last_index + 1, later.header_index)?);
    moved.extend(part(earlier.header_index, earlier.last_index + 1)?);
    moved.extend(part(later.last_index + 1, line_count)?);
    lines.lines = moved;
    Ok(lines.joined())
}

/// Whether a section's lines hold only rests: nothing composed yet, so its
/// meter can change without changing music.
#[must_use]
pub fn holds_only_rests(section: &Section) -> bool {
    section.lines().iter().all(|line: &Line| {
        line.elements()
            .iter()
            .all(|element: &LineElement| element.element().kind() == ElementKind::Rest)
    })
}

/// The section's meter, or pattern of meters (`meter`, then `more` in
/// turn), for a section that holds only rests: the meter is rewritten and
/// every line is rewritten as the same number of bars of rest in the new
/// meters. A section with music keeps its meter here; its bars are changed
/// in the Section Editor (B M).
///
/// # Errors
///
/// When the section has music, writes no meter of its own, has meter
/// marks, or is not played by any entry.
pub fn set_section_meter(
    text: &str,
    source: &SongSource,
    song: &Song,
    section_name: &str,
    (meter, more): (WrittenMeter, &[TimeSignature]),
) -> Result<String, String> {
    let section_source = source
        .section(section_name)
        .ok_or_else(|| format!("the song has no section \"{section_name}\""))?;
    let Some(words_now) = section_source.meter_words.clone() else {
        return Err(format!(
            "\"{section_name}\" writes no meter. Add one, e.g. meter 4/4"
        ));
    };
    let section: &Section = song
        .sections()
        .iter()
        .find(|section: &&Section| section.name() == section_name)
        .ok_or_else(|| {
            format!("\"{section_name}\" plays in no entry, so its bars are not read. Give an entry repeat 1 first")
        })?;
    // 4/4 to C, or 2/2 to ¢, changes only how the meter is drawn.
    let only_the_sign: bool = more.is_empty()
        && section.bar_meters().is_uniform()
        && section.time_signature() == meter.meter;
    // Its lines are rewritten as bars of the new meters, which would lose
    // the meter marks of its lead line.
    if !only_the_sign && section.bar_meters().pattern_starts().len() > 1 {
        return Err(format!(
            "\"{section_name}\" changes meter inside. Change its meters with B M in the Section Editor (F3)"
        ));
    }
    if !only_the_sign && !holds_only_rests(section) {
        return Err(format!(
            "\"{section_name}\" has music written for its meter. Change its bars in the Section Editor (F3)"
        ));
    }
    let bar_count: usize = usize::try_from(section.bar_count())
        .map_err(|_| format!("\"{section_name}\" has more bars than can be counted"))?;
    let new_words: String = pattern_words(meter, more);
    // The old meter's words (`3/4`, or `4/4 3/4`) give way to the new.
    let words_now_count: usize = words_now.split_whitespace().count();
    let mut lines: TextLines = TextLines::of(text);
    let mut meter_written: bool = false;
    for index in &section_source.setting_indices {
        if let Some(line) = lines.lines.get(*index)
            && let Some(changed) = replace_setting(line, "meter", words_now_count, &new_words)
        {
            lines.lines[*index] = changed;
            meter_written = true;
            break;
        }
    }
    if !meter_written {
        return Err(format!(
            "could not find the meter of \"{section_name}\" in the text"
        ));
    }
    if only_the_sign {
        // The bars are the same length: they stay as composed.
        return Ok(lines.joined());
    }
    let rests: Vec<WrittenBar> = (0..bar_count)
        .map(|bar_index: usize| rest_bar(pattern_meter_of_bar(meter, more, bar_index)))
        .collect::<Result<_, String>>()?;
    // Last line first, so the text lines of the lines above keep their
    // places when a rewritten line takes more or fewer text lines.
    for line in section_source.lines.iter().rev() {
        let first: &str = &lines.lines[line.first_index];
        let indent: String = indentation(first).to_string();
        let header: String = first
            .split('|')
            .next()
            .map_or_else(String::new, |words: &str| words.trim().to_string());
        // Rests only: no notes, so the spelling is not used.
        let rewritten: Vec<String> = line_text(&indent, &header, &rests, NoteSpelling::NoteNames)
            .map_err(|error| error.to_string())?;
        lines
            .lines
            .splice(line.first_index..=line.last_index, rewritten);
    }
    Ok(lines.joined())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_document::read_song;
    use vocabulary::key::Mode;
    use vocabulary::pitch::{Accidental, NoteLetter, NoteName};

    const ARRANGE: &str = include_str!("../../../songs_canonical/composer/arrange_song.song");

    fn reads(text: &str) -> Song {
        match read_song("arrange_song.song", text) {
            Ok(song) => song,
            Err(messages) => panic!("{}\n\n{text}", messages.join("\n")),
        }
    }

    fn key(letter: NoteLetter, accidental: Accidental, mode: Mode) -> Key {
        Key::new(NoteName::new(letter, accidental), mode)
    }

    #[test]
    fn typed_tempos_are_checked_and_written_in_beats_per_minute() {
        assert_eq!(tempo_words_from_typed("112.5").unwrap(), "112.5 beats/min");
        assert_eq!(tempo_words_from_typed(" 90 ").unwrap(), "90 beats/min");
        assert!(tempo_words_from_typed("0").is_err());
        assert!(tempo_words_from_typed("1.2345").is_err());
        assert!(tempo_words_from_typed("fast").is_err());
        assert_eq!(milli_beats_per_minute_of("112.5 beats/min"), Some(112_500));
        assert_eq!(milli_beats_per_minute_of("2 beats/s"), None);
        assert_eq!(beats_per_minute_text(112_500), "112.5");
    }

    /// The Bridge's settings as the form opens on them, changed by `change`.
    fn bridge_settings(change: impl FnOnce(&mut NewSection)) -> NewSection {
        let mut settings: NewSection = NewSection {
            name: String::from("Bridge"),
            meter: WrittenMeter::numbers(TimeSignature::new(3, 4).unwrap()),
            meter_more: Vec::new(),
            key: Some(key(NoteLetter::C, Accidental::Natural, Mode::Major)),
            tempo_words: Some(String::from("90 beats/min")),
            count_in: false,
        };
        change(&mut settings);
        settings
    }

    #[test]
    fn a_sections_settings_are_changed_where_they_stand() {
        let source: SongSource = SongSource::read(ARRANGE);
        let song: Song = reads(ARRANGE);
        // Key, tempo and name together; the entry follows the name.
        let changed: String = set_section_settings(
            ARRANGE,
            &source,
            &song,
            "Bridge",
            &bridge_settings(|settings| {
                settings.name = String::from("Middle");
                settings.key = Some(key(NoteLetter::D, Accidental::Natural, Mode::Major));
                settings.tempo_words = Some(String::from("72.5 beats/min"));
            }),
        )
        .unwrap();
        assert!(
            changed
                .contains("section \"Middle\"\n  meter 3/4  key D major  tempo 72.5 beats/min\n"),
            "{changed}"
        );
        assert!(
            changed.contains("  \"Middle\"\nsong_composition_close"),
            "{changed}"
        );
        reads(&changed);
        // No tempo of its own: the composition's.
        let inherits: String = set_section_settings(
            ARRANGE,
            &source,
            &song,
            "Bridge",
            &bridge_settings(|settings| settings.tempo_words = None),
        )
        .unwrap();
        assert!(
            inherits.contains("section \"Bridge\"\n  meter 3/4  key C major\n"),
            "{inherits}"
        );
        reads(&inherits);
        // Nothing changed: the text is as it was.
        assert_eq!(
            set_section_settings(ARRANGE, &source, &song, "Bridge", &bridge_settings(|_| {}))
                .unwrap(),
            ARRANGE
        );
        // A section with music keeps its meter.
        let refused: String = set_section_settings(
            ARRANGE,
            &source,
            &song,
            "Bridge",
            &bridge_settings(|settings| {
                settings.meter = WrittenMeter::numbers(TimeSignature::new(4, 4).unwrap());
            }),
        )
        .unwrap_err();
        assert!(refused.contains("Section Editor"), "{refused}");
    }

    #[test]
    fn a_new_key_in_the_settings_form_moves_the_notes_in_either_mode() {
        let source: SongSource = SongSource::read(ARRANGE);
        let song: Song = reads(ARRANGE);
        // The Bridge, C major, to A minor: as the key dialog moves it, each
        // chord becomes A minor's chord on its degree. iiø7's B would sit at
        // B4 on the treble staff, an octave above where it moved, so it
        // takes -P8.
        let moved: String = set_section_settings(
            ARRANGE,
            &source,
            &song,
            "Bridge",
            &bridge_settings(|settings| {
                settings.key = Some(key(NoteLetter::A, Accidental::Natural, Mode::Minor));
            }),
        )
        .unwrap();
        assert!(
            moved.contains("section \"Bridge\"\n  meter 3/4  key A minor  tempo 90 beats/min\n"),
            "{moved}"
        );
        assert!(
            moved.contains("line \"Keys\"  | iiø7[-P8]:h. | v7:h. |"),
            "{moved}"
        );
        reads(&moved);
    }

    #[test]
    fn count_in_is_set_and_taken_off_the_header() {
        let source: SongSource = SongSource::read(ARRANGE);
        let song: Song = reads(ARRANGE);
        // The count-in takes the song's key, so it is set with the key off.
        let intro = |count_in: bool| NewSection {
            name: String::from("Intro"),
            meter: WrittenMeter::numbers(TimeSignature::new(4, 4).unwrap()),
            meter_more: Vec::new(),
            key: (!count_in).then(|| key(NoteLetter::G, Accidental::Natural, Mode::Major)),
            tempo_words: None,
            count_in,
        };
        let counted: String =
            set_section_settings(ARRANGE, &source, &song, "Intro", &intro(true)).unwrap();
        assert!(
            counted.contains("section \"Intro\"  count-in\n"),
            "{counted}"
        );
        // With its key kept, the song read back refuses the count-in and
        // says to remove the key; the session keeps no such edit.
        let keyed: NewSection = NewSection {
            key: Some(key(NoteLetter::G, Accidental::Natural, Mode::Major)),
            ..intro(true)
        };
        let keyed_text: String =
            set_section_settings(ARRANGE, &source, &song, "Intro", &keyed).unwrap();
        let refused: Vec<String> = read_song("arrange_song.song", &keyed_text).unwrap_err();
        assert!(refused[0].contains("takes the song's key"), "{refused:?}");
        let counted_song: Song = reads(&counted);
        let back: String = set_section_settings(
            &counted,
            &SongSource::read(&counted),
            &counted_song,
            "Intro",
            &intro(false),
        )
        .unwrap();
        // The key comes back on the section's setting line, which reads the
        // same as on its header.
        assert!(
            back.contains("section \"Intro\"\n  meter 4/4  key G major\n"),
            "{back}"
        );
        let back_song: Song = reads(&back);
        assert!(
            back_song
                .sections()
                .iter()
                .any(|section| section.name() == "Intro"
                    && !section.count_in()
                    && section.own_key()
                        == Some(key(NoteLetter::G, Accidental::Natural, Mode::Major)))
        );
    }

    #[test]
    fn a_section_is_deleted_with_its_entries() {
        let source: SongSource = SongSource::read(ARRANGE);
        let deleted: String = delete_section(ARRANGE, &source, "Riff").unwrap();
        assert!(!deleted.contains("Riff"), "{deleted}");
        assert!(
            deleted.contains("  key E major  tempo 120 beats/min\n  \"Bridge\"\n"),
            "{deleted}"
        );
        reads(&deleted);
    }

    #[test]
    fn the_start_and_change_lines_are_rewritten() {
        let source: SongSource = SongSource::read(ARRANGE);
        let started: String = set_start_setting(ARRANGE, &source, "meter", "3/4").unwrap();
        assert!(started.contains("  key G major  meter 3/4  tempo 100 beats/min\n"));
        reads(&started);
        let changed: String =
            set_change(ARRANGE, &source, 23, Some("D major"), Some("120 beats/min")).unwrap();
        assert!(changed.contains("\n  key D major  tempo 120 beats/min\n"));
        reads(&changed);
        let removed: String = remove_change(ARRANGE, &source, 23).unwrap();
        assert!(!removed.contains("key E major"));
        reads(&removed);
        assert!(set_change(ARRANGE, &source, 22, None, None).is_err());
    }

    #[test]
    fn rows_are_added_and_moved_within_the_rules() {
        let source: SongSource = SongSource::read(ARRANGE);
        let added: String = add_change_after(ARRANGE, &source, 1, Some("Bb major"), None).unwrap();
        assert!(added.contains("  \"Intro\"  repeat 2\n  key Bb major\n  \"Riff\""));
        reads(&added);
        let tempo_only: String =
            add_change_after(ARRANGE, &source, 1, None, Some("132 beats/min")).unwrap();
        assert!(tempo_only.contains("  \"Intro\"  repeat 2\n  tempo 132 beats/min\n  \"Riff\""));
        reads(&tempo_only);
        assert!(add_change_after(ARRANGE, &source, 1, None, None).is_err());
        assert!(add_change_after(ARRANGE, &source, 0, Some("C major"), None).is_err());
        let entry: String = add_entry_after(ARRANGE, &source, 0, "Bridge").unwrap();
        assert!(entry.contains("100 beats/min\n  \"Bridge\"\n  \"Intro\""));
        reads(&entry);
        let moved: String = move_row(ARRANGE, &source, 3, -1).unwrap();
        assert!(moved.contains(
            "  \"Intro\"  repeat 2\n  key E major  tempo 120 beats/min\n  \"Riff\"  key A major\n"
        ));
        reads(&moved);
        // The Intro cannot leave the change line first after the start.
        let source_moved: SongSource = SongSource::read(&moved);
        assert!(move_row(&moved, &source_moved, 1, 1).is_err());
        assert!(move_row(ARRANGE, &source, 1, -1).is_err());
    }

    #[test]
    fn a_section_is_renamed_with_every_entry_that_plays_it() {
        let source: SongSource = SongSource::read(ARRANGE);
        let renamed: String = rename_section(ARRANGE, &source, "Riff", "Chainsaw").unwrap();
        assert!(renamed.contains("  \"Chainsaw\"  key A major\n"));
        assert!(renamed.contains("120 beats/min\n  \"Chainsaw\"\n"));
        assert!(renamed.contains("section \"Chainsaw\"  key G major\n"));
        assert!(!renamed.contains("Riff"));
        reads(&renamed);
        assert!(rename_section(ARRANGE, &source, "Riff", "Bridge").is_err());
        assert!(rename_section(ARRANGE, &source, "Riff", "").is_err());
    }

    #[test]
    fn a_new_section_has_a_bar_of_rest_and_its_meter_follows_while_it_rests() {
        let source: SongSource = SongSource::read(ARRANGE);
        let song: Song = reads(ARRANGE);
        let new: NewSection = NewSection {
            name: String::from("Outro"),
            meter: WrittenMeter::numbers(TimeSignature::new(6, 8).unwrap()),
            meter_more: Vec::new(),
            // Major, as the key line above the new entry (E major) is.
            key: Some(key(NoteLetter::E, Accidental::Natural, Mode::Major)),
            tempo_words: Some(String::from("72.5 beats/min")),
            count_in: false,
        };
        let added: String = add_new_section(ARRANGE, &source, &song, 5, &new, 1).unwrap();
        assert!(added.contains("  \"Bridge\"\n  \"Outro\"\nsong_composition_close"));
        assert!(added.ends_with(
            "section \"Outro\"\n  meter 6/8  key E major  tempo 72.5 beats/min\n  line \"Keys\"  | r:h. |\n"
        ));
        let added_song: Song = reads(&added);
        let added_source: SongSource = SongSource::read(&added);
        let remetered: String = set_section_meter(
            &added,
            &added_source,
            &added_song,
            "Outro",
            (
                WrittenMeter::numbers(TimeSignature::new(5, 4).unwrap()),
                &[],
            ),
        )
        .unwrap();
        assert!(remetered.contains("  meter 5/4  key E major"));
        assert!(
            remetered.contains("  line \"Keys\"  | r:w r:q |"),
            "{remetered}"
        );
        reads(&remetered);
        // A pattern while it rests: 4/4 then 3/4 in turn, the old words
        // replaced, each bar's rest in its own meter.
        let patterned: String = set_section_meter(
            &remetered,
            &SongSource::read(&remetered),
            &reads(&remetered),
            "Outro",
            (
                WrittenMeter::numbers(TimeSignature::new(4, 4).unwrap()),
                &[TimeSignature::new(3, 4).unwrap()],
            ),
        )
        .unwrap();
        assert!(
            patterned.contains("  meter 4/4 3/4  key E major"),
            "{patterned}"
        );
        let patterned_song: Song = reads(&patterned);
        let outro: &Section = patterned_song
            .sections()
            .iter()
            .find(|section: &&Section| section.name() == "Outro")
            .unwrap();
        assert_eq!(outro.time_signature(), TimeSignature::new(4, 4).unwrap());
        // The Riff has music, so its meter stays.
        assert!(
            set_section_meter(
                ARRANGE,
                &source,
                &song,
                "Riff",
                (
                    WrittenMeter::numbers(TimeSignature::new(3, 4).unwrap()),
                    &[]
                )
            )
            .is_err()
        );
        assert!(
            add_new_section(
                ARRANGE,
                &source,
                &song,
                5,
                &NewSection {
                    name: String::from("Riff"),
                    ..new
                },
                1,
            )
            .is_err()
        );
    }
}
