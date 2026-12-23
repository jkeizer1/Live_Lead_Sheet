//! Cues (`docs/Architecture/Cue_Spec.md`, section 11, as built before that
//! specification): the song's cue definitions, each a
//! name and the message it sends, and the cue a cue control track's line
//! places, with what it sends there. Which port and channel a cue goes to
//! is the studio's: one port and channel per cue control track.

use std::fmt;

use crate::midi_values::{ControllerNumber, ControllerValue, ProgramNumber};
use crate::phrase_cue::TransportMessage;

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

/// One line of `cue_definitions`: `cue "LPF open"  cc 74 value 100`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueDefinition {
    name: String,
    message: CueMessage,
}

impl CueDefinition {
    /// # Errors
    ///
    /// When the name is empty or only spaces.
    pub fn new(name: &str, message: CueMessage) -> Result<CueDefinition, CueError> {
        if name.trim().is_empty() {
            return Err(CueError::EmptyName);
        }
        Ok(CueDefinition {
            name: name.to_string(),
            message,
        })
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn message(&self) -> CueMessage {
        self.message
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
    /// As a plain cue writes it: `start`, `program 3`, `cc 74 value 64`.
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

/// A cue placed on a cue control track's line: a defined cue by its name,
/// or a plain message (`"cc 74" 64`), with what it sends there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedCue {
    /// The definition's name; `None` for a plain message.
    defined_name: Option<String>,
    send: CueSend,
    /// `("1st repeat only")`: sent on the first pass through its repeat
    /// signs only. The later passes hold a rest in its place.
    first_repeat_only: bool,
    /// The element as the song writes it before the colon, quotes
    /// included (`"LPF" 30`), so an edit writes it back unchanged.
    written: String,
}

impl PlacedCue {
    #[must_use]
    pub fn new(
        defined_name: Option<String>,
        send: CueSend,
        first_repeat_only: bool,
        written: String,
    ) -> PlacedCue {
        PlacedCue {
            defined_name,
            send,
            first_repeat_only,
            written,
        }
    }

    /// The definition's name, or `None` for a plain message.
    #[must_use]
    pub fn defined_name(&self) -> Option<&str> {
        self.defined_name.as_deref()
    }

    #[must_use]
    pub fn send(&self) -> CueSend {
        self.send
    }

    #[must_use]
    pub fn first_repeat_only(&self) -> bool {
        self.first_repeat_only
    }

    /// As written before the colon, quotes included.
    #[must_use]
    pub fn written(&self) -> &str {
        &self.written
    }

    /// What to call it on screen: the definition's name, or the plain
    /// message (`cc 74 value 64`).
    #[must_use]
    pub fn label(&self) -> String {
        self.defined_name
            .clone()
            .unwrap_or_else(|| self.send.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueError {
    EmptyName,
}

impl fmt::Display for CueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CueError::EmptyName => write!(f, "a cue has no name. Give it one, e.g. cue \"LPF\""),
        }
    }
}

impl std::error::Error for CueError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_written_as_the_song_writes_it() {
        let controller: ControllerNumber = ControllerNumber::new(74).unwrap();
        assert_eq!(
            CueMessage::ControlChange {
                controller,
                value: None
            }
            .to_string(),
            "cc 74"
        );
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
    fn a_cue_without_a_name_is_refused() {
        assert_eq!(
            CueDefinition::new(" ", CueMessage::Start),
            Err(CueError::EmptyName)
        );
    }
}
