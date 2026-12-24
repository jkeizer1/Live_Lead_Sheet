//! The song being composed: its text, which is what is saved (EFS-6.2),
//! and the song read from it. An edit gives new text; the text is read back
//! by the song file's reader, and only a text that reads cleanly replaces
//! the old one, so the document never holds a song that would not load
//! (EFS-6.3). Each accepted edit can be undone. Every text the document
//! takes is first completed (`voice_lines`): a section that lacks a voice
//! track's line gets one of rests, so every track has a line in every
//! section, and a line of only rests takes its section's repeat signs.

use song_text::parse_error::ParseError;
use song_text::song_file::parse_song;
use vocabulary::song::Song;

use crate::song_source::SongSource;
use crate::voice_lines::{with_rest_lines_repeating_as_section, with_voice_lines};

/// Most edits kept for undo; older ones are let go.
const UNDO_DEPTH: usize = 200;

/// An edit that was refused, with what the reader said about the text it
/// would have made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditRefused {
    pub what: String,
    pub messages: Vec<String>,
}

impl std::fmt::Display for EditRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} refused: {}", self.what, self.messages.join("; "))
    }
}

/// An earlier text, and what the edit that left it did.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Snapshot {
    text: String,
    what: String,
}

pub struct SongDocument {
    file_name: String,
    text: String,
    song: Song,
    source: SongSource,
    /// The text as last saved or loaded, to tell whether there are
    /// unsaved edits.
    saved_text: String,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

/// Reads a song's text, giving each mistake as its line and message.
///
/// # Errors
///
/// Every mistake the reader found.
pub fn read_song(file_name: &str, text: &str) -> Result<Song, Vec<String>> {
    parse_song(file_name, text).map_err(|errors: Vec<ParseError>| {
        errors.iter().map(ParseError::line_and_message).collect()
    })
}

/// Reads `text`, completes it (`voice_lines`), and reads the completed
/// text, giving both. The completed text is the same when nothing was
/// missing.
///
/// # Errors
///
/// Every mistake the reader found in `text`, or why it could not be
/// completed.
fn read_completed(file_name: &str, text: String) -> Result<(String, Song), Vec<String>> {
    let song: Song = read_song(file_name, &text)?;
    let completed: String = with_voice_lines(&song, &text)
        .and_then(|with_lines: String| with_rest_lines_repeating_as_section(&song, &with_lines))
        .map_err(|why: String| vec![why])?;
    if completed == text {
        return Ok((text, song));
    }
    let song: Song = read_song(file_name, &completed).map_err(|messages: Vec<String>| {
        messages
            .into_iter()
            .map(|message: String| format!("after adding the missing voice lines: {message}"))
            .collect::<Vec<String>>()
    })?;
    Ok((completed, song))
}

impl SongDocument {
    /// The document for a song file's text. When the text lacks a voice
    /// track's line, the document holds it with the line added, which
    /// counts as an unsaved edit until it is saved.
    ///
    /// # Errors
    ///
    /// Every mistake in the text.
    pub fn new(file_name: &str, file_text: String) -> Result<SongDocument, Vec<String>> {
        let (text, song): (String, Song) = read_completed(file_name, file_text.clone())?;
        let source: SongSource = SongSource::read(&text);
        Ok(SongDocument {
            file_name: file_name.to_string(),
            saved_text: file_text,
            text,
            song,
            source,
            undo: Vec::new(),
            redo: Vec::new(),
        })
    }

    #[must_use]
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn song(&self) -> &Song {
        &self.song
    }

    #[must_use]
    pub fn source(&self) -> &SongSource {
        &self.source
    }

    #[must_use]
    pub fn has_unsaved_edits(&self) -> bool {
        self.text != self.saved_text
    }

    /// After the text has been written to its file.
    pub fn mark_saved(&mut self) {
        self.saved_text = self.text.clone();
    }

    /// Replaces the text with `new_text`, when it reads cleanly.
    ///
    /// # Errors
    ///
    /// When the reader finds a mistake in the new text; the document is
    /// then unchanged.
    pub fn replace(&mut self, new_text: String, what: &str) -> Result<(), EditRefused> {
        if new_text == self.text {
            return Ok(());
        }
        let (new_text, song): (String, Song) =
            read_completed(&self.file_name, new_text).map_err(|messages| EditRefused {
                what: what.to_string(),
                messages,
            })?;
        if new_text == self.text {
            return Ok(());
        }
        let old_text: String = std::mem::replace(&mut self.text, new_text);
        self.undo.push(Snapshot {
            text: old_text,
            what: what.to_string(),
        });
        if self.undo.len() > UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.song = song;
        self.source = SongSource::read(&self.text);
        Ok(())
    }

    /// The file changed outside the editor: take its text as the new
    /// starting point, which an undo can still go back from. Voice lines
    /// the file lacks are added, and count as unsaved until saved.
    ///
    /// # Errors
    ///
    /// When the new text has mistakes; the document keeps the old text.
    pub fn reload(&mut self, file_text: String) -> Result<(), EditRefused> {
        self.replace(file_text.clone(), "Reload from the file")?;
        self.saved_text = file_text;
        Ok(())
    }

    /// Goes back one edit; says which edit was undone.
    pub fn undo(&mut self) -> Option<String> {
        let snapshot: Snapshot = self.undo.pop()?;
        Some(self.restore(snapshot, true))
    }

    /// Does again the last edit undone.
    pub fn redo(&mut self) -> Option<String> {
        let snapshot: Snapshot = self.redo.pop()?;
        Some(self.restore(snapshot, false))
    }

    fn restore(&mut self, snapshot: Snapshot, undoing: bool) -> String {
        // Every text on the stacks was read cleanly when it was current, so
        // it reads again; a failure here would be a bug, reported as such.
        let song: Song = match read_song(&self.file_name, &snapshot.text) {
            Ok(song) => song,
            Err(messages) => return format!("Cannot go back: {}", messages.join("; ")),
        };
        let current: Snapshot = Snapshot {
            text: std::mem::replace(&mut self.text, snapshot.text),
            what: snapshot.what.clone(),
        };
        if undoing {
            self.redo.push(current);
        } else {
            self.undo.push(current);
        }
        self.song = song;
        self.source = SongSource::read(&self.text);
        snapshot.what
    }
}
