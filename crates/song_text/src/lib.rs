//! The plain-text notation for songs, studio configurations and the two
//! libraries (EFS-6; docs/Architecture/Song Notation.md). An adapter at the
//! edge (A-3): it translates text to and from the vocabulary and uses no
//! external crate.
//!
//! So far: rhythm patterns and the rhythm library file.

pub mod bar_again;
pub mod contents_text;
pub mod cue_text;
pub mod euclid_pattern;
pub mod fontaudio_glyphs;
pub mod length_words;
pub mod line_places;
pub mod meter_mark_text;
pub mod parse_error;
pub mod progression_library;
pub mod repeat_signs;
pub mod rhythm_bar;
pub mod rhythm_library;
pub mod song_file;
pub mod song_line;
pub mod studio_file;
pub mod studio_writer;
pub mod tempo_mark_text;
pub mod text_line;
