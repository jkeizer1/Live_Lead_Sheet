//! Cues (`docs/Architecture/Cue_Spec.md`): the song's cue definitions, each
//! a name, the message it sends, its default delay and its symbol, and the
//! cue a voice track's cue line places, with what it sends there. A cue goes
//! to the port and channel the studio gives its voice track.

use std::fmt;

use crate::duration::{Duration, NANOSECONDS_PER_MILLISECOND};
use crate::midi_values::{ControllerNumber, ControllerValue, ProgramNumber};
use crate::phrase_cue::TransportMessage;

/// The four fixed names (`Cue_Spec.md`, section 1): each is defined under
/// its own name, with its own message.
pub const FIXED_CUE_NAMES: [&str; 4] = ["start", "stop", "continue", "program"];

/// The words that name a message. A name made of one of them and then only
/// numbers or `value` reads as a message, so no definition may take it.
const MESSAGE_WORDS: [&str; 5] = ["start", "stop", "continue", "program", "cc"];

/// Whether `name` reads as a message (`start`, `program 3`, `cc 74`): a
/// message word, then only numbers or `value`.
#[must_use]
pub fn reads_as_message(name: &str) -> bool {
    let mut parts = name.split_whitespace();
    let Some(first) = parts.next() else {
        return false;
    };
    MESSAGE_WORDS.contains(&first)
        && parts.all(|part: &str| part == "value" || part.parse::<u32>().is_ok())
}

/// The message a cue definition names. A program or controller value is
/// optional here: when the definition gives none, every use gives one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueMessage {
    Start,
    Stop,
    Continue,
    ProgramChange {
        program: Option<ProgramNumber>,
    },
    ControlChange {
        controller: ControllerNumber,
        value: Option<ControllerValue>,
    },
}

impl CueMessage {
    /// The word the message starts with in the song: `start`, `program`,
    /// `cc`. A fixed name is the word of its own message.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            CueMessage::Start => "start",
            CueMessage::Stop => "stop",
            CueMessage::Continue => "continue",
            CueMessage::ProgramChange { .. } => "program",
            CueMessage::ControlChange { .. } => "cc",
        }
    }
}

impl fmt::Display for CueMessage {
    /// As the song writes it: `start`, `program 3`, `program`,
    /// `cc 74 value 64`, `cc 74`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CueMessage::Start => write!(f, "start"),
            CueMessage::Stop => write!(f, "stop"),
            CueMessage::Continue => write!(f, "continue"),
            CueMessage::ProgramChange { program: None } => write!(f, "program"),
            CueMessage::ProgramChange {
                program: Some(program),
            } => write!(f, "program {}", program.value()),
            CueMessage::ControlChange {
                controller,
                value: None,
            } => write!(f, "cc {}", controller.value()),
            CueMessage::ControlChange {
                controller,
                value: Some(value),
            } => write!(f, "cc {} value {}", controller.value(), value.value()),
        }
    }
}

/// The symbol a cue is drawn with: a glyph of the fontaudio font, by the
/// glyph name fontaudio publishes (`fad-play`), which stays valid as more
/// glyphs are added (`Cue_Spec.md`, section 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSymbol(String);

impl CueSymbol {
    /// # Errors
    ///
    /// When the name is empty or holds a double quote, which the song
    /// cannot write between quotes.
    pub fn new(glyph_name: &str) -> Result<CueSymbol, CueError> {
        if glyph_name.trim().is_empty() || glyph_name.contains('"') {
            return Err(CueError::SymbolNotAName {
                written: glyph_name.to_string(),
            });
        }
        Ok(CueSymbol(glyph_name.to_string()))
    }

    #[must_use]
    pub fn glyph_name(&self) -> &str {
        &self.0
    }
}

/// The most characters a cue's hint holds (`Cue_Spec.md`, section 1).
pub const MOST_HINT_CHARACTERS: usize = 20;

/// A cue's hint: a few words on what it does or what its values mean,
/// shown while the cue is selected (`hint "Arp division"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueHint(String);

impl CueHint {
    /// # Errors
    ///
    /// When the hint is longer than `MOST_HINT_CHARACTERS`, or holds a
    /// double quote, which would end it in the song text.
    pub fn new(text: &str) -> Result<CueHint, CueError> {
        let characters: usize = text.chars().count();
        if characters > MOST_HINT_CHARACTERS {
            return Err(CueError::HintTooLong {
                written: text.to_string(),
                characters,
            });
        }
        if text.contains('"') {
            return Err(CueError::HintWithQuote {
                written: text.to_string(),
            });
        }
        Ok(CueHint(text.to_string()))
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }
}

/// One line of `cue_definitions`:
/// `cue "ArpDiv"  cc 50 value 82  delay_cue 20 ms  symbol "fad-arpplayorder"`,
/// with its notes from a `cue_notes` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueDefinition {
    name: String,
    message: CueMessage,
    /// Sent this long after the cue's instant, unless a use writes its own
    /// `delay_cue`; zero when the definition writes none.
    delay: Duration,
    symbol: CueSymbol,
    hint: Option<CueHint>,
    /// The notes' lines, as written less their common indent.
    notes: Option<String>,
}

impl CueDefinition {
    /// # Errors
    ///
    /// When the name is empty; a fixed name is given another message
    /// (`cue "start"  stop`); a name reads as a message (`"cc 74"`); or a
    /// name that is not fixed is given anything but a `cc` message.
    pub fn new(
        name: &str,
        message: CueMessage,
        delay: Duration,
        symbol: CueSymbol,
    ) -> Result<CueDefinition, CueError> {
        if name.trim().is_empty() {
            return Err(CueError::EmptyName);
        }
        if FIXED_CUE_NAMES.contains(&name) {
            if message.word() != name {
                return Err(CueError::FixedNameOtherMessage {
                    name: name.to_string(),
                    message,
                });
            }
        } else if name == "cc" || reads_as_message(name) {
            return Err(CueError::NameReadsAsMessage {
                name: name.to_string(),
            });
        } else if !matches!(message, CueMessage::ControlChange { .. }) {
            return Err(CueError::NamedCueNotCc {
                name: name.to_string(),
                message,
            });
        }
        Ok(CueDefinition {
            name: name.to_string(),
            message,
            delay,
            symbol,
            hint: None,
            notes: None,
        })
    }

    /// The definition with its hint.
    #[must_use]
    pub fn with_hint(mut self, hint: Option<CueHint>) -> CueDefinition {
        self.hint = hint;
        self
    }

    /// The definition with its notes; empty notes are none.
    #[must_use]
    pub fn with_notes(mut self, notes: Option<String>) -> CueDefinition {
        self.notes = notes.filter(|text: &String| !text.trim().is_empty());
        self
    }

    #[must_use]
    pub fn hint(&self) -> Option<&CueHint> {
        self.hint.as_ref()
    }

    /// The notes, their lines joined by `\n`.
    #[must_use]
    pub fn notes(&self) -> Option<&str> {
        self.notes.as_deref()
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn message(&self) -> CueMessage {
        self.message
    }

    /// The default delay, used where a placed cue writes no `delay_cue`.
    #[must_use]
    pub fn delay(&self) -> Duration {
        self.delay
    }

    #[must_use]
    pub fn symbol(&self) -> &CueSymbol {
        &self.symbol
    }

    /// Whether the name is one of the four fixed names, which cannot be
    /// renamed or deleted.
    #[must_use]
    pub fn is_fixed(&self) -> bool {
        FIXED_CUE_NAMES.contains(&self.name.as_str())
    }
}

impl fmt::Display for CueDefinition {
    /// As the song writes it after `cue`:
    /// `"ArpDiv"  cc 50 value 82  delay_cue 20 ms  symbol "fad-arpplayorder"`.
    /// A delay of 0 ms, the default, is not written; nor is a hint the
    /// definition does not give. The notes are a block of their own.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\"  {}", self.name, self.message)?;
        if self.delay != Duration::ZERO {
            // ns ÷ (ns/ms) = ms
            write!(
                f,
                "  delay_cue {} ms",
                self.delay.ns() / NANOSECONDS_PER_MILLISECOND
            )?;
        }
        write!(f, "  symbol \"{}\"", self.symbol.glyph_name())?;
        if let Some(hint) = &self.hint {
            write!(f, "  hint \"{}\"", hint.text())?;
        }
        Ok(())
    }
}

/// What a placed cue sends, complete: every number it carries is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueSend {
    Transport(TransportMessage),
    ProgramChange {
        program: ProgramNumber,
    },
    ControlChange {
        controller: ControllerNumber,
        value: ControllerValue,
    },
}

impl CueSend {
    /// Program and controller changes go on the track's channel; Start,
    /// Stop and Continue carry none.
    #[must_use]
    pub const fn needs_channel(self) -> bool {
        !matches!(self, CueSend::Transport(_))
    }
}

impl fmt::Display for CueSend {
    /// The message in words: `start`, `program 3`, `cc 74 value 64`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CueSend::Transport(TransportMessage::Start) => write!(f, "start"),
            CueSend::Transport(TransportMessage::Stop) => write!(f, "stop"),
            CueSend::Transport(TransportMessage::Continue) => write!(f, "continue"),
            CueSend::ProgramChange { program } => write!(f, "program {}", program.value()),
            CueSend::ControlChange { controller, value } => {
                write!(f, "cc {} value {}", controller.value(), value.value())
            }
        }
    }
}

/// How a placed cue is sent besides its message: on every pass or the first
/// repeat only, and how long after its instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CueTiming {
    /// `("1st repeat only")`: sent on the first pass through its repeat
    /// signs only. The later passes hold a rest in its place.
    pub first_repeat_only: bool,
    /// The use's own `delay_cue`, or else its definition's default delay.
    pub delay: Duration,
}

/// A cue placed on a voice track's cue line: a defined cue by its name,
/// with what it sends there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedCue {
    /// The definition's name.
    name: String,
    send: CueSend,
    timing: CueTiming,
    /// The element as the song writes it before the colon, quotes
    /// included (`"LPF" 30`), so an edit writes it back unchanged.
    written: String,
}

impl PlacedCue {
    #[must_use]
    pub fn new(name: &str, send: CueSend, timing: CueTiming, written: String) -> PlacedCue {
        PlacedCue {
            name: name.to_string(),
            send,
            timing,
            written,
        }
    }

    /// The definition's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn send(&self) -> CueSend {
        self.send
    }

    #[must_use]
    pub fn first_repeat_only(&self) -> bool {
        self.timing.first_repeat_only
    }

    /// How long after its instant the cue is sent: the use's `delay_cue`,
    /// or else its definition's default.
    #[must_use]
    pub fn delay(&self) -> Duration {
        self.timing.delay
    }

    /// As written before the colon, quotes included.
    #[must_use]
    pub fn written(&self) -> &str {
        &self.written
    }

    /// What to call it on screen and in messages: the definition's name.
    #[must_use]
    pub fn label(&self) -> String {
        self.name.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueError {
    EmptyName,
    FixedNameOtherMessage { name: String, message: CueMessage },
    NameReadsAsMessage { name: String },
    NamedCueNotCc { name: String, message: CueMessage },
    SymbolNotAName { written: String },
    HintTooLong { written: String, characters: usize },
    HintWithQuote { written: String },
}

impl fmt::Display for CueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CueError::EmptyName => write!(f, "a cue has no name. Give it one, e.g. cue \"LPF\""),
            CueError::FixedNameOtherMessage { name, message } => write!(
                f,
                "\"{name}\" is a fixed name and sends its own message, not {message}. Write \
                 cue \"{name}\" {name}"
            ),
            CueError::NameReadsAsMessage { name } => write!(
                f,
                "\"{name}\" reads as a message, not a name. Give the cue a name of its own, \
                 e.g. cue \"LPF\" cc 74"
            ),
            CueError::NamedCueNotCc { name, message } => {
                let fixed: &str = message.word();
                write!(
                    f,
                    "cue \"{name}\" sends {message}, and a named cue sends cc only. Use the \
                     fixed name for it: cue \"{fixed}\" {message}"
                )
            }
            CueError::SymbolNotAName { written } => write!(
                f,
                "symbol \"{written}\" is not a glyph name. Write the fontaudio glyph's name, \
                 e.g. symbol \"fad-play\""
            ),
            CueError::HintTooLong {
                written,
                characters,
            } => write!(
                f,
                "hint \"{written}\" has {characters} characters; a hint is at most \
                 {MOST_HINT_CHARACTERS}. Shorten it, and put the rest in the cue's notes"
            ),
            CueError::HintWithQuote { written } => write!(
                f,
                "hint \"{written}\" holds a double quote, which would end it. Take the quote out"
            ),
        }
    }
}

impl std::error::Error for CueError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn play() -> CueSymbol {
        CueSymbol::new("fad-play").unwrap()
    }

    fn cc_74() -> CueMessage {
        CueMessage::ControlChange {
            controller: ControllerNumber::new(74).unwrap(),
            value: None,
        }
    }

    #[test]
    fn a_message_is_written_as_the_song_writes_it() {
        let controller: ControllerNumber = ControllerNumber::new(74).unwrap();
        assert_eq!(cc_74().to_string(), "cc 74");
        assert_eq!(
            CueSend::ControlChange {
                controller,
                value: ControllerValue::new(64).unwrap()
            }
            .to_string(),
            "cc 74 value 64"
        );
    }

    #[test]
    fn a_definition_is_written_with_its_delay_and_symbol() {
        let definition: CueDefinition = CueDefinition::new(
            "LPF",
            cc_74(),
            Duration::from_ms(20),
            CueSymbol::new("fad-filter-lowpass").unwrap(),
        )
        .unwrap();
        assert_eq!(
            definition.to_string(),
            "\"LPF\"  cc 74  delay_cue 20 ms  symbol \"fad-filter-lowpass\""
        );
        let start: CueDefinition =
            CueDefinition::new("start", CueMessage::Start, Duration::ZERO, play()).unwrap();
        assert_eq!(start.to_string(), "\"start\"  start  symbol \"fad-play\"");
        assert!(start.is_fixed());
    }

    #[test]
    fn a_cue_without_a_name_is_refused() {
        assert_eq!(
            CueDefinition::new(" ", CueMessage::Start, Duration::ZERO, play()),
            Err(CueError::EmptyName)
        );
    }

    #[test]
    fn a_fixed_name_sends_its_own_message() {
        assert!(matches!(
            CueDefinition::new("start", CueMessage::Stop, Duration::ZERO, play()),
            Err(CueError::FixedNameOtherMessage { .. })
        ));
        assert!(
            CueDefinition::new(
                "program",
                CueMessage::ProgramChange { program: None },
                Duration::ZERO,
                play()
            )
            .is_ok()
        );
    }

    #[test]
    fn a_named_cue_sends_cc_only_and_does_not_read_as_a_message() {
        assert!(matches!(
            CueDefinition::new(
                "Organ",
                CueMessage::ProgramChange { program: None },
                Duration::ZERO,
                play()
            ),
            Err(CueError::NamedCueNotCc { .. })
        ));
        for name in ["cc", "cc 74", "start 2"] {
            assert!(
                matches!(
                    CueDefinition::new(name, cc_74(), Duration::ZERO, play()),
                    Err(CueError::NameReadsAsMessage { .. })
                ),
                "{name}"
            );
        }
        for name in ["Start", "start pad", "LPF"] {
            assert!(
                CueDefinition::new(name, cc_74(), Duration::ZERO, play()).is_ok(),
                "{name}"
            );
        }
    }

    #[test]
    fn a_symbol_is_a_glyph_name() {
        assert!(CueSymbol::new("").is_err());
        assert!(CueSymbol::new("a\"b").is_err());
        assert_eq!(play().glyph_name(), "fad-play");
    }
}
