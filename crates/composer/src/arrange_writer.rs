//! What each F1 edit writes into the song's text, and the words that say
//! it was done. The session keeps the new text only when the song file's
//! reader accepts it.

use vocabulary::key::Key;
use vocabulary::song::Song;

use crate::arrange_editor::{ArrangeEdit, EntryKeyWrite, SectionTempoWrite, TempoChoice};
use crate::composition_edits::{
    add_change_after, add_entry_after, add_new_section, copy_section, delete_section, meter_words,
    move_row, move_section, remove_change, rename_section, set_change, set_section_meter,
    set_section_settings, set_section_tempo_words, set_start_setting,
};
use crate::edits::{
    duplicate_entry, remove_entry, set_entry_key, set_entry_repeat, set_entry_section_tempo,
    set_entry_tempo,
};
use crate::key_signature::key_text;
use crate::section_transpose::set_section_key_moving_notes;
use crate::song_document::read_song;
use crate::song_source::{CompositionRowSource, EntryKeyChoice, SongSource};

/// The change line at `line_index`, as written.
fn change_at(source: &SongSource, line_index: usize) -> Option<(Option<String>, Option<String>)> {
    source
        .composition
        .as_ref()?
        .rows
        .iter()
        .find_map(|row: &CompositionRowSource| match row {
            CompositionRowSource::Change(change) if change.index == line_index => {
                Some((change.key_words.clone(), change.tempo_words.clone()))
            }
            _ => None,
        })
}

/// What an entry's tempo dialog accepted, written as one step: the
/// section's tempo first (it rewrites only the section's lines, so the
/// entry is found again in the text it leaves), then what the entry writes.
fn write_entry_tempos(
    (text, source): (&str, &SongSource),
    entry: usize,
    section_name: &str,
    section_tempo: Option<&SectionTempoWrite>,
    entry_tempo: Option<&TempoChoice>,
) -> Result<(String, String), String> {
    let name: String = entry_name(source, entry);
    let mut said: Vec<String> = Vec::new();
    let (text, source): (String, SongSource) = match section_tempo {
        Some(write) => {
            let words: Option<&str> = match write {
                SectionTempoWrite::Set(words) => {
                    said.push(format!("section {section_name} at {words}"));
                    Some(words.as_str())
                }
                SectionTempoWrite::Remove => {
                    said.push(format!("section {section_name} has no tempo of its own"));
                    None
                }
            };
            let written: String = set_section_tempo_words(text, source, section_name, words)?;
            let written_source: SongSource = SongSource::read(&written);
            (written, written_source)
        }
        None => (text.to_string(), source.clone()),
    };
    let text: String = match entry_tempo {
        Some(TempoChoice::Own(words)) => {
            said.push(format!("entry {name} plays at {words}"));
            set_entry_tempo(&text, &source, entry, Some(words.clone()))?
        }
        Some(TempoChoice::Section) => {
            said.push(format!("entry {name} plays its section's tempo"));
            set_entry_section_tempo(&text, &source, entry)?
        }
        Some(TempoChoice::CurrentSongTempo) => {
            said.push(format!("entry {name} plays the current song tempo"));
            set_entry_tempo(&text, &source, entry, None)?
        }
        None => text,
    };
    Ok((text, capitalized(&said.join("; "))))
}

/// What an entry's key dialog accepted, written as one step: the section's
/// new key first, its notes moved with it, then what the entry writes, or
/// a section of its own in the other mode, made from the section as it now
/// stands.
fn write_entry_keys(
    (text, source, song): (&str, &SongSource, &Song),
    entry: usize,
    section_name: &str,
    section_key: Option<Key>,
    entry_write: Option<&EntryKeyWrite>,
) -> Result<(String, String), String> {
    let name: String = entry_name(source, entry);
    let mut said: Vec<String> = Vec::new();
    // The section's key rewrites only the section's lines, so the entry is
    // found again in the text it leaves; the song is read again for the
    // copy in the other mode, which is made from the moved notes.
    let (text, source, moved_song): (String, SongSource, Option<Song>) = match section_key {
        Some(key) => {
            said.push(format!(
                "section \"{section_name}\" now in {key}, its notes moved with it"
            ));
            let moved: String =
                set_section_key_moving_notes(text, source, song, section_name, key)?;
            let moved_song: Option<Song> = match entry_write {
                Some(EntryKeyWrite::SectionInOtherMode { .. }) => Some(
                    read_song("the song", &moved).map_err(|problems: Vec<String>| {
                        format!(
                            "section \"{section_name}\" in {key} could not be read again: {}",
                            problems.join(" ")
                        )
                    })?,
                ),
                _ => None,
            };
            let moved_source: SongSource = SongSource::read(&moved);
            (moved, moved_source, moved_song)
        }
        None => (text.to_string(), source.clone(), None),
    };
    let text: String = match entry_write {
        Some(EntryKeyWrite::Choice(choice)) => {
            said.push(match choice {
                EntryKeyChoice::SectionKeyOverride(words) => {
                    format!("entry \"{name}\" plays {words}")
                }
                EntryKeyChoice::UseSectionKeyDefault => {
                    format!("entry \"{name}\" plays its section's key")
                }
                EntryKeyChoice::Inherited => {
                    format!("entry \"{name}\" writes no key; it plays its section's")
                }
                EntryKeyChoice::UseSongKey => {
                    format!("entry \"{name}\" plays the current song key")
                }
            });
            set_entry_key(&text, &source, entry, choice.clone())?
        }
        Some(EntryKeyWrite::SectionInOtherMode {
            new_name,
            key,
            then,
        }) => {
            said.push(format!("{new_name} created in {key} with notes transposed"));
            let made: String = crate::mode_section::section_in_other_mode(
                &text,
                &source,
                // Read again only when the section's key moved; else the
                // song as it was is the song as it stands.
                moved_song.as_ref().unwrap_or(song),
                entry,
                new_name,
                *key,
            )?;
            // The new section's entry writes nothing about its key; Plays
            // may ask for its own key or its section's.
            match then {
                Some(choice) => {
                    let made_source: SongSource = SongSource::read(&made);
                    set_entry_key(&made, &made_source, entry, choice.clone())?
                }
                None => made,
            }
        }
        None => text,
    };
    Ok((text, capitalized(&said.join("; "))))
}

/// `text` with its first letter a capital, to open a message.
fn capitalized(text: &str) -> String {
    let mut letters: std::str::Chars<'_> = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

fn entry_name(source: &SongSource, entry: usize) -> String {
    source
        .composition
        .as_ref()
        .and_then(|composition| composition.entries.get(entry))
        .map_or_else(|| String::from("?"), |written| written.section_name.clone())
}

/// The new text for `edit`, and what was done in words.
///
/// # Errors
///
/// When the edit cannot be written (the message says why).
// One arm per kind of edit, each a call and its words; split up, the list
// of what F1 can write would be scattered.
#[allow(clippy::too_many_lines)]
pub fn write_arrange_edit(
    edit: &ArrangeEdit,
    text: &str,
    source: &SongSource,
    song: &Song,
) -> Result<(String, String), String> {
    match edit {
        ArrangeEdit::StartKey(key) => Ok((
            set_start_setting(text, source, "key", &key_text(*key))?,
            format!("The song starts in {key}"),
        )),
        ArrangeEdit::StartMeter(meter) => Ok((
            set_start_setting(text, source, "meter", &meter_words(*meter))?,
            format!(
                "The song's tempo counts the beats of {}",
                meter_words(*meter)
            ),
        )),
        ArrangeEdit::StartTempo(words) => Ok((
            set_start_setting(text, source, "tempo", words)?,
            format!("The song starts at {words}"),
        )),
        ArrangeEdit::ChangeKey { line_index, key } => {
            let (_, tempo) = change_at(source, *line_index)
                .ok_or_else(|| String::from("that row is not a key or tempo change"))?;
            let key_words: Option<String> = key.map(key_text);
            let what: String = match (&key_words, &tempo) {
                (Some(key), _) => format!("From here on the song is in {key}"),
                (None, Some(_)) => String::from("The change line no longer changes the key"),
                (None, None) => String::from("Change line removed"),
            };
            Ok((
                set_change(
                    text,
                    source,
                    *line_index,
                    key_words.as_deref(),
                    tempo.as_deref(),
                )?,
                what,
            ))
        }
        ArrangeEdit::ChangeTempo {
            line_index,
            tempo_words,
        } => {
            let (key, _) = change_at(source, *line_index)
                .ok_or_else(|| String::from("that row is not a key or tempo change"))?;
            let what: String = match (tempo_words, &key) {
                (Some(words), _) => format!("From here on the song plays at {words}"),
                (None, Some(_)) => String::from("The change line no longer changes the tempo"),
                (None, None) => String::from("Change line removed"),
            };
            Ok((
                set_change(
                    text,
                    source,
                    *line_index,
                    key.as_deref(),
                    tempo_words.as_deref(),
                )?,
                what,
            ))
        }
        ArrangeEdit::EntryKey { entry, key } => {
            let name: String = entry_name(source, *entry);
            let what: String = match key {
                Some(key) => format!("Entry \"{name}\" plays in {key}"),
                None => format!("Entry \"{name}\" plays in the key it inherits"),
            };
            Ok((
                set_entry_key(
                    text,
                    source,
                    *entry,
                    key.map_or(EntryKeyChoice::Inherited, |key: Key| {
                        EntryKeyChoice::SectionKeyOverride(key_text(key))
                    }),
                )?,
                what,
            ))
        }
        ArrangeEdit::EntryKeys {
            entry,
            section_name,
            section_key,
            entry_write,
        } => write_entry_keys(
            (text, source, song),
            *entry,
            section_name,
            *section_key,
            entry_write.as_ref(),
        ),
        ArrangeEdit::EntryTempos {
            entry,
            section_name,
            section_tempo,
            entry_tempo,
        } => write_entry_tempos(
            (text, source),
            *entry,
            section_name,
            section_tempo.as_ref(),
            entry_tempo.as_ref(),
        ),
        ArrangeEdit::EntryTempo { entry, tempo_words } => {
            let name: String = entry_name(source, *entry);
            let what: String = match tempo_words {
                Some(words) => format!("Entry \"{name}\" plays at {words}"),
                None => format!("Entry \"{name}\" plays at the current song tempo"),
            };
            Ok((
                set_entry_tempo(text, source, *entry, tempo_words.clone())?,
                what,
            ))
        }
        ArrangeEdit::EntryRepeat {
            entry,
            repeat_count,
        } => {
            let name: String = entry_name(source, *entry);
            let what: String = match repeat_count {
                0 => format!("Entry \"{name}\" left out (repeat 0)"),
                1 => format!("Entry \"{name}\" plays once"),
                count => format!("Entry \"{name}\" plays {count} times"),
            };
            Ok((set_entry_repeat(text, source, *entry, *repeat_count)?, what))
        }
        ArrangeEdit::SectionMeter {
            section_name,
            meter,
        } => Ok((
            set_section_meter(text, source, song, section_name, *meter)?,
            format!("Section \"{section_name}\" is in {}", meter_words(*meter)),
        )),
        ArrangeEdit::Rename { old_name, new_name } => Ok((
            rename_section(text, source, old_name, new_name)?,
            format!("Section \"{old_name}\" is now \"{new_name}\", in every entry"),
        )),
        ArrangeEdit::RemoveEntry(entry) => {
            let name: String = entry_name(source, *entry);
            Ok((
                remove_entry(text, source, *entry)?,
                format!("Entry \"{name}\" removed (the section is kept)"),
            ))
        }
        ArrangeEdit::RemoveChange(line_index) => Ok((
            remove_change(text, source, *line_index)?,
            String::from("Change line removed"),
        )),
        ArrangeEdit::MoveRow { row, delta } => {
            let direction: &str = if *delta < 0 { "up" } else { "down" };
            Ok((
                move_row(text, source, *row, *delta)?,
                format!("Row moved {direction}"),
            ))
        }
        ArrangeEdit::Duplicate(entry) => {
            let name: String = entry_name(source, *entry);
            Ok((
                duplicate_entry(text, source, *entry)?,
                format!("Entry \"{name}\" written again after itself"),
            ))
        }
        ArrangeEdit::CopySection {
            section_name,
            new_name,
        } => Ok((
            copy_section(text, source, section_name, new_name)?,
            format!("{new_name} made as a copy of {section_name}. Compose it in F3"),
        )),
        ArrangeEdit::MoveSection {
            section_name,
            delta,
        } => Ok((
            move_section(text, source, section_name, *delta)?,
            format!(
                "{section_name} moved {}",
                if *delta < 0 { "up" } else { "down" }
            ),
        )),
        ArrangeEdit::AddEntry {
            after_row,
            section_name,
        } => Ok((
            add_entry_after(text, source, *after_row, section_name)?,
            format!("Entry \"{section_name}\" added"),
        )),
        ArrangeEdit::AddChange {
            after_row,
            key,
            tempo_words,
        } => {
            let key_words: Option<String> = key.map(key_text);
            let what: String = match (&key_words, tempo_words) {
                (Some(key), Some(tempo)) => format!("Change line added: {key}, {tempo}"),
                (Some(key), None) => format!("Change line added: {key}"),
                (None, Some(tempo)) => format!("Change line added: {tempo}"),
                (None, None) => String::from("Change line added"),
            };
            Ok((
                add_change_after(
                    text,
                    source,
                    *after_row,
                    key_words.as_deref(),
                    tempo_words.as_deref(),
                )?,
                what,
            ))
        }
        ArrangeEdit::NewSection {
            after_row,
            section,
            bar_count,
        } => Ok((
            add_new_section(text, source, song, *after_row, section, *bar_count)?,
            format!(
                "{} made, with {bar_count} empty {}. Compose it in the Section Editor (F3)",
                section.name,
                if *bar_count == 1 { "bar" } else { "bars" }
            ),
        )),
        ArrangeEdit::SectionSettings {
            section_name,
            section,
        } => Ok((
            set_section_settings(text, source, song, section_name, section)?,
            format!("Section \"{}\" settings changed", section.name),
        )),
        ArrangeEdit::DeleteSection { section_name } => Ok((
            delete_section(text, source, section_name)?,
            format!("Section \"{section_name}\" and its entries deleted"),
        )),
    }
}
