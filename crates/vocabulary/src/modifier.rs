//! What a song composition entry changes between a section as composed and
//! the section as it plays: its modifiers. An entry passes parameters to the
//! player and to the editor's views; the section is composed once, and every
//! entry that names it plays it through its own modifiers (Song Notation,
//! section 5).
//!
//! Today an entry has two: the key it plays the section in, a transposition
//! from the section's own key, and the tempo it plays at. The editor writes
//! every edit into the section as composed, so an edit made where an entry's
//! modifiers show is taken back through them; a modifier that cannot be
//! taken back exactly (a key of the other mode, where two notes can come from
//! one composed note) leaves that view to look at and listen to only (Q42).

use std::fmt;

use crate::key::Key;
use crate::tempo::Tempo;
use crate::transposition::Transposition;

/// One parameter an entry passes to the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    /// The entry plays the section in another key than its own.
    Key(Transposition),
    /// The entry plays the section at another tempo than its own.
    Tempo(Tempo),
}

impl Modifier {
    /// Whether an edit made where this modifier shows can be written back
    /// into the section as composed exactly as it was made. A tempo moves no
    /// note; a key moves each note one way, and back, within one mode only.
    #[must_use]
    pub fn can_take_back_an_edit(self) -> bool {
        match self {
            Modifier::Key(transposition) => !transposition.changes_mode(),
            Modifier::Tempo(_) => true,
        }
    }
}

/// The modifiers an entry applies to its section; none for the section as
/// composed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modifiers {
    modifiers: Vec<Modifier>,
}

impl Modifiers {
    /// None: the section as composed.
    #[must_use]
    pub fn none() -> Modifiers {
        Modifiers {
            modifiers: Vec::new(),
        }
    }

    #[must_use]
    pub fn new(modifiers: Vec<Modifier>) -> Modifiers {
        Modifiers { modifiers }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.modifiers.is_empty()
    }

    /// Each modifier, in the order the entry applies them.
    #[must_use]
    pub fn list(&self) -> &[Modifier] {
        &self.modifiers
    }

    /// The key move, if the entry plays another key than the section's own.
    #[must_use]
    pub fn transposition(&self) -> Option<Transposition> {
        self.modifiers
            .iter()
            .find_map(|modifier: &Modifier| match modifier {
                Modifier::Key(transposition) => Some(*transposition),
                Modifier::Tempo(_) => None,
            })
    }

    /// Whether an edit made in this view can be written back into the
    /// section as composed.
    ///
    /// # Errors
    ///
    /// The first modifier that cannot take an edit back, which says why.
    pub fn check_edit_written_back(&self) -> Result<(), ModifierError> {
        match self
            .modifiers
            .iter()
            .find(|modifier: &&Modifier| !modifier.can_take_back_an_edit())
        {
            Some(Modifier::Key(transposition)) => Err(ModifierError::KeyOfTheOtherMode {
                own_key: transposition.own_key(),
                entry_key: transposition.entry_key(),
            }),
            // A tempo always takes an edit back, so it is never found here.
            None | Some(Modifier::Tempo(_)) => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierError {
    /// The entry plays the section in the other mode from its own.
    KeyOfTheOtherMode { own_key: Key, entry_key: Key },
}

impl fmt::Display for ModifierError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModifierError::KeyOfTheOtherMode { own_key, entry_key } => write!(
                f,
                "this entry plays it in {entry_key}, and it is composed in {own_key}"
            ),
        }
    }
}

impl std::error::Error for ModifierError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::Mode;
    use crate::pitch::{Accidental, NoteLetter, NoteName};

    fn c(mode: Mode) -> Key {
        Key::new(NoteName::new(NoteLetter::C, Accidental::Natural), mode)
    }

    fn e_major() -> Key {
        Key::new(
            NoteName::new(NoteLetter::E, Accidental::Natural),
            Mode::Major,
        )
    }

    #[test]
    fn a_key_of_the_same_mode_takes_an_edit_back_and_the_other_mode_does_not() {
        let same: Modifiers = Modifiers::new(vec![Modifier::Key(Transposition::between(
            c(Mode::Major),
            e_major(),
        ))]);
        assert_eq!(same.check_edit_written_back(), Ok(()));
        let other: Modifiers = Modifiers::new(vec![Modifier::Key(Transposition::between(
            c(Mode::Major),
            c(Mode::Minor),
        ))]);
        assert_eq!(
            other.check_edit_written_back(),
            Err(ModifierError::KeyOfTheOtherMode {
                own_key: c(Mode::Major),
                entry_key: c(Mode::Minor),
            })
        );
        assert!(other.transposition().is_some());
    }

    #[test]
    fn the_section_as_composed_has_no_modifiers() {
        let composed: Modifiers = Modifiers::none();
        assert!(composed.is_empty());
        assert_eq!(composed.transposition(), None);
        assert_eq!(composed.check_edit_written_back(), Ok(()));
    }
}
