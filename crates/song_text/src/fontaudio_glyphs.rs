//! The glyph names fontaudio publishes (`assets/fonts/fontaudio/fontaudio.json`),
//! against which a cue definition's `symbol` is checked (`Cue_Spec.md`,
//! section 1).
//!
//! The file is fontaudio's own glyph map: one JSON object, one
//! `"glyph name": "codepoint"` pair per line. Only the names are read, so
//! a line-by-line reading is enough and no JSON crate is needed.

/// Where the list is, for messages.
pub const FONTAUDIO_GLYPH_LIST: &str = "assets/fonts/fontaudio/fontaudio.json";

/// fontaudio's glyph map, as published.
const GLYPH_MAP: &str = include_str!("../../../assets/fonts/fontaudio/fontaudio.json");

/// The glyph names in the map, in the order written: the quoted text that
/// starts each `"name": "codepoint"` line.
#[must_use]
pub fn fontaudio_glyph_names() -> Vec<&'static str> {
    GLYPH_MAP
        .lines()
        .filter_map(|line: &str| {
            let after_quote: &str = line.trim().strip_prefix('"')?;
            let (name, rest): (&str, &str) = after_quote.split_once('"')?;
            rest.trim_start().starts_with(':').then_some(name)
        })
        .collect()
}

/// Whether `name` is one of fontaudio's glyph names.
#[must_use]
pub fn is_fontaudio_glyph(name: &str) -> bool {
    fontaudio_glyph_names().contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_lists_every_glyph_by_name() {
        let names: Vec<&str> = fontaudio_glyph_names();
        assert_eq!(names.len(), 155);
        assert_eq!(names.first(), Some(&"fad-ADR"));
        assert_eq!(names.last(), Some(&"fad-zoomout"));
        assert!(is_fontaudio_glyph("fad-play"));
        assert!(!is_fontaudio_glyph("fad-plya"));
    }
}
