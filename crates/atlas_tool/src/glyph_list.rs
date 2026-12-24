//! Which glyphs go into the atlas, from which font.

/// A font the atlas is built from. Files are in `assets/fonts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtlasFont {
    /// Music symbols (SMuFL), by Steinberg; SIL Open Font Licence.
    Bravura,
    /// Chord symbols, numerals and labels.
    DejaVuSans,
    /// Cue symbols (`Cue_Spec.md`, section 5), by fefanto; SIL Open Font
    /// Licence.
    FontAudio,
}

impl AtlasFont {
    /// The font file, relative to `assets/fonts`.
    #[must_use]
    pub fn file_path(self) -> &'static str {
        match self {
            AtlasFont::Bravura => "bravura/Bravura.otf",
            AtlasFont::DejaVuSans => "dejavu/DejaVuSans.ttf",
            AtlasFont::FontAudio => "fontaudio/fontaudio.ttf",
        }
    }

    /// The font's name in the glyph table.
    #[must_use]
    pub fn table_name(self) -> &'static str {
        match self {
            AtlasFont::Bravura => "bravura",
            AtlasFont::DejaVuSans => "dejavu_sans",
            AtlasFont::FontAudio => "fontaudio",
        }
    }
}

/// A cue symbol, by the glyph name fontaudio publishes, so a song's
/// `symbol "fad-play"` finds it in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CueSymbolGlyph {
    pub glyph_name: &'static str,
    pub codepoint: char,
}

/// fontaudio's glyph map, as published: one `"fad-play": "\\f17a",` pair
/// per line, the codepoint in hexadecimal after `\\`.
const FONTAUDIO_GLYPH_MAP: &str = include_str!("../../../assets/fonts/fontaudio/fontaudio.json");

/// Every glyph fontaudio publishes: the song may name any of them as a cue
/// symbol, so the atlas holds them all.
///
/// # Errors
///
/// When a line of the map names a glyph whose codepoint cannot be read, or
/// the map names none.
pub fn cue_symbol_glyphs() -> Result<Vec<CueSymbolGlyph>, String> {
    let mut glyphs: Vec<CueSymbolGlyph> = Vec::new();
    for line in FONTAUDIO_GLYPH_MAP.lines() {
        let Some((glyph_name, after_name)) = line
            .trim()
            .strip_prefix('"')
            .and_then(|text: &str| text.split_once('"'))
        else {
            continue;
        };
        let Some(value) = after_name
            .trim_start()
            .strip_prefix(':')
            .map(str::trim)
            .and_then(|text: &str| text.strip_prefix('"'))
            .and_then(|text: &str| text.split('"').next())
        else {
            continue;
        };
        let codepoint: char = u32::from_str_radix(value.trim_start_matches('\\'), 16)
            .ok()
            .and_then(char::from_u32)
            .ok_or_else(|| {
                format!(
                    "fontaudio.json: the codepoint \"{value}\" of {glyph_name} is not a \
                     hexadecimal character code"
                )
            })?;
        glyphs.push(CueSymbolGlyph {
            glyph_name,
            codepoint,
        });
    }
    if glyphs.is_empty() {
        return Err(String::from("fontaudio.json names no glyph"));
    }
    Ok(glyphs)
}

/// A music glyph, named as in the SMuFL specification so it can be looked
/// up in `Bravura.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MusicGlyph {
    pub smufl_name: &'static str,
    pub codepoint: char,
}

/// The music glyphs the lead sheet draws: clefs, noteheads (round and
/// slash), rests, flags, accidentals, the augmentation dot,
/// time-signature digits, the repeat dots, the one-bar repeat sign, the
/// accent, staccato and marcato marks, the metronome notes, and the
/// dynamics levels.
pub const MUSIC_GLYPHS: [MusicGlyph; 64] = [
    MusicGlyph {
        smufl_name: "gClef",
        codepoint: '\u{E050}',
    },
    // The alto and tenor clefs.
    MusicGlyph {
        smufl_name: "cClef",
        codepoint: '\u{E05C}',
    },
    MusicGlyph {
        smufl_name: "fClef",
        codepoint: '\u{E062}',
    },
    MusicGlyph {
        smufl_name: "unpitchedPercussionClef1",
        codepoint: '\u{E069}',
    },
    MusicGlyph {
        smufl_name: "noteheadWhole",
        codepoint: '\u{E0A2}',
    },
    MusicGlyph {
        smufl_name: "noteheadHalf",
        codepoint: '\u{E0A3}',
    },
    MusicGlyph {
        smufl_name: "noteheadBlack",
        codepoint: '\u{E0A4}',
    },
    MusicGlyph {
        smufl_name: "noteheadSlashVerticalEnds",
        codepoint: '\u{E100}',
    },
    MusicGlyph {
        smufl_name: "noteheadSlashWhiteWhole",
        codepoint: '\u{E102}',
    },
    MusicGlyph {
        smufl_name: "noteheadSlashWhiteHalf",
        codepoint: '\u{E103}',
    },
    MusicGlyph {
        smufl_name: "restWhole",
        codepoint: '\u{E4E3}',
    },
    MusicGlyph {
        smufl_name: "restHalf",
        codepoint: '\u{E4E4}',
    },
    MusicGlyph {
        smufl_name: "restQuarter",
        codepoint: '\u{E4E5}',
    },
    MusicGlyph {
        smufl_name: "rest8th",
        codepoint: '\u{E4E6}',
    },
    MusicGlyph {
        smufl_name: "rest16th",
        codepoint: '\u{E4E7}',
    },
    MusicGlyph {
        smufl_name: "rest32nd",
        codepoint: '\u{E4E8}',
    },
    MusicGlyph {
        smufl_name: "flag8thUp",
        codepoint: '\u{E240}',
    },
    MusicGlyph {
        smufl_name: "flag8thDown",
        codepoint: '\u{E241}',
    },
    MusicGlyph {
        smufl_name: "flag16thUp",
        codepoint: '\u{E242}',
    },
    MusicGlyph {
        smufl_name: "flag16thDown",
        codepoint: '\u{E243}',
    },
    MusicGlyph {
        smufl_name: "flag32ndUp",
        codepoint: '\u{E244}',
    },
    MusicGlyph {
        smufl_name: "flag32ndDown",
        codepoint: '\u{E245}',
    },
    MusicGlyph {
        smufl_name: "accidentalFlat",
        codepoint: '\u{E260}',
    },
    MusicGlyph {
        smufl_name: "accidentalNatural",
        codepoint: '\u{E261}',
    },
    MusicGlyph {
        smufl_name: "accidentalSharp",
        codepoint: '\u{E262}',
    },
    MusicGlyph {
        smufl_name: "accidentalDoubleSharp",
        codepoint: '\u{E263}',
    },
    MusicGlyph {
        smufl_name: "accidentalDoubleFlat",
        codepoint: '\u{E264}',
    },
    MusicGlyph {
        smufl_name: "augmentationDot",
        codepoint: '\u{E1E7}',
    },
    MusicGlyph {
        smufl_name: "timeSig0",
        codepoint: '\u{E080}',
    },
    MusicGlyph {
        smufl_name: "timeSig1",
        codepoint: '\u{E081}',
    },
    MusicGlyph {
        smufl_name: "timeSig2",
        codepoint: '\u{E082}',
    },
    MusicGlyph {
        smufl_name: "timeSig3",
        codepoint: '\u{E083}',
    },
    MusicGlyph {
        smufl_name: "timeSig4",
        codepoint: '\u{E084}',
    },
    MusicGlyph {
        smufl_name: "timeSig5",
        codepoint: '\u{E085}',
    },
    MusicGlyph {
        smufl_name: "timeSig6",
        codepoint: '\u{E086}',
    },
    MusicGlyph {
        smufl_name: "timeSig7",
        codepoint: '\u{E087}',
    },
    MusicGlyph {
        smufl_name: "timeSig8",
        codepoint: '\u{E088}',
    },
    MusicGlyph {
        smufl_name: "timeSig9",
        codepoint: '\u{E089}',
    },
    MusicGlyph {
        smufl_name: "timeSigCommon",
        codepoint: '\u{E08A}',
    },
    MusicGlyph {
        smufl_name: "timeSigCutCommon",
        codepoint: '\u{E08B}',
    },
    // Repeat signs: SMuFL advises drawing the barlines as lines and the
    // dots as these glyphs.
    MusicGlyph {
        smufl_name: "repeatDots",
        codepoint: '\u{E043}',
    },
    MusicGlyph {
        smufl_name: "repeatDot",
        codepoint: '\u{E044}',
    },
    // The one-bar repeat sign, in a bar written `%`: SMuFL's Bar repeats
    // range, "Repeat last bar".
    MusicGlyph {
        smufl_name: "repeat1Bar",
        codepoint: '\u{E500}',
    },
    // Marks at the note (Song Notation, section 3). An "Above" glyph sits on
    // its baseline, a "Below" glyph hangs from it. Marcato stands above the
    // staff, so it needs no "Below" form here.
    MusicGlyph {
        smufl_name: "articAccentAbove",
        codepoint: '\u{E4A0}',
    },
    MusicGlyph {
        smufl_name: "articAccentBelow",
        codepoint: '\u{E4A1}',
    },
    MusicGlyph {
        smufl_name: "articStaccatoAbove",
        codepoint: '\u{E4A2}',
    },
    MusicGlyph {
        smufl_name: "articStaccatoBelow",
        codepoint: '\u{E4A3}',
    },
    MusicGlyph {
        smufl_name: "articMarcatoAbove",
        codepoint: '\u{E4AC}',
    },
    // Metronome marks above the staff (Song Notation, section 5): the
    // beat's note, made to stand in a line of text, and its dot.
    MusicGlyph {
        smufl_name: "metNoteWhole",
        codepoint: '\u{ECA2}',
    },
    MusicGlyph {
        smufl_name: "metNoteHalfUp",
        codepoint: '\u{ECA3}',
    },
    MusicGlyph {
        smufl_name: "metNoteQuarterUp",
        codepoint: '\u{ECA5}',
    },
    MusicGlyph {
        smufl_name: "metNote8thUp",
        codepoint: '\u{ECA7}',
    },
    MusicGlyph {
        smufl_name: "metNote16thUp",
        codepoint: '\u{ECA9}',
    },
    MusicGlyph {
        smufl_name: "metAugmentationDot",
        codepoint: '\u{ECB7}',
    },
    // The dynamics line's levels, pp to ff (SMuFL, "Dynamics", U+E520 to
    // U+E54F).
    MusicGlyph {
        smufl_name: "dynamicPP",
        codepoint: '\u{E52B}',
    },
    MusicGlyph {
        smufl_name: "dynamicPiano",
        codepoint: '\u{E520}',
    },
    MusicGlyph {
        smufl_name: "dynamicMP",
        codepoint: '\u{E52C}',
    },
    MusicGlyph {
        smufl_name: "dynamicMF",
        codepoint: '\u{E52D}',
    },
    MusicGlyph {
        smufl_name: "dynamicForte",
        codepoint: '\u{E522}',
    },
    MusicGlyph {
        smufl_name: "dynamicFF",
        codepoint: '\u{E52F}',
    },
    // The octave signs' labels (SMuFL, "Octaves", U+E510 to U+E51F): 8va
    // and 15ma above the staff, 8vb and 15mb below it.
    MusicGlyph {
        smufl_name: "ottavaAlta",
        codepoint: '\u{E511}',
    },
    MusicGlyph {
        smufl_name: "ottavaBassaVb",
        codepoint: '\u{E51C}',
    },
    MusicGlyph {
        smufl_name: "quindicesimaAlta",
        codepoint: '\u{E515}',
    },
    MusicGlyph {
        smufl_name: "quindicesimaBassaMb",
        codepoint: '\u{E51D}',
    },
];

/// Text characters beyond printable ASCII: sharp, flat, natural, degree
/// (diminished), o-slash (half-diminished), delta and triangle (major
/// seventh, in lead sheets that use them), and the times sign of a repeat's
/// play count (`×3`).
const TEXT_EXTRA_CHARACTERS: [char; 8] = ['♯', '♭', '♮', '°', 'ø', 'Δ', '△', '×'];

/// Every text character the atlas holds: printable ASCII (space to tilde)
/// and the extras above.
#[must_use]
pub fn text_characters() -> Vec<char> {
    let mut characters: Vec<char> = (' '..='~').collect();
    characters.extend_from_slice(&TEXT_EXTRA_CHARACTERS);
    characters
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_characters_are_printable_ascii_and_the_extras() {
        let characters: Vec<char> = text_characters();
        // 95 printable ASCII characters (0x20 to 0x7E) and 8 extras.
        assert_eq!(characters.len(), 95 + 8);
        assert!(characters.contains(&'C'));
        assert!(characters.contains(&'♭'));
    }

    #[test]
    fn every_fontaudio_glyph_is_read_with_its_codepoint() {
        let glyphs: Vec<CueSymbolGlyph> = cue_symbol_glyphs().unwrap();
        assert_eq!(glyphs.len(), 155);
        assert_eq!(
            glyphs.first(),
            Some(&CueSymbolGlyph {
                glyph_name: "fad-ADR",
                codepoint: '\u{F101}'
            })
        );
        assert_eq!(
            glyphs.last(),
            Some(&CueSymbolGlyph {
                glyph_name: "fad-zoomout",
                codepoint: '\u{F19B}'
            })
        );
    }

    #[test]
    fn music_glyphs_have_distinct_names_and_codepoints() {
        for (index, glyph) in MUSIC_GLYPHS.iter().enumerate() {
            for other in &MUSIC_GLYPHS[index + 1..] {
                assert_ne!(glyph.smufl_name, other.smufl_name);
                assert_ne!(glyph.codepoint, other.codepoint);
            }
        }
    }

    #[test]
    fn the_octave_labels_are_the_glyphs_smufl_names() {
        // Bravura's metadata (Bravura.json, "glyphBBoxes") gives each label's
        // right edge in staff spaces; a staff space is a quarter of an em.
        let font: &[u8] = include_bytes!("../../../assets/fonts/bravura/Bravura.otf");
        let face: ttf_parser::Face<'_> = ttf_parser::Face::parse(font, 0).unwrap();
        let units_per_staff_space: f64 = f64::from(face.units_per_em()) / 4.0;
        for (name, right_staff_spaces) in [
            ("ottavaAlta", 3.54),
            ("ottavaBassaVb", 3.184),
            ("quindicesimaAlta", 5.26),
            ("quindicesimaBassaMb", 4.928),
        ] {
            let glyph: &MusicGlyph = MUSIC_GLYPHS
                .iter()
                .find(|glyph: &&MusicGlyph| glyph.smufl_name == name)
                .unwrap();
            let id: ttf_parser::GlyphId = face.glyph_index(glyph.codepoint).unwrap();
            let right_font_units: f64 = f64::from(face.glyph_bounding_box(id).unwrap().x_max);
            let right: f64 = right_font_units / units_per_staff_space;
            assert!((right - right_staff_spaces).abs() < 0.01, "{name}: {right}");
        }
    }
}
