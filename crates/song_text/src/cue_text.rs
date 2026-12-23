//! Cues as the song writes them (`docs/Architecture/Cue_Spec.md`, section
//! 11, as built before that specification): a line of
//! `cue_definitions` (`cue "LPF"  cc 74`), and a cue placed on a cue
//! control track's line, before its colon (`"LPF" 30`, `"cc 74" 64`,
//! `"Organ"("1st repeat only")`).

use vocabulary::cue::{CueDefinition, CueMessage, CueSend, PlacedCue};
use vocabulary::midi_values::{ControllerNumber, ControllerValue, ProgramNumber};
use vocabulary::phrase_cue::TransportMessage;

use crate::text_line::{Word, words};

/// Written right after a cue's name: the cue is sent on the first pass
/// through its repeat signs only.
pub const FIRST_REPEAT_ONLY: &str = "(\"1st repeat only\")";

/// The words that name a message. A cue written with one of them first is
/// a plain message, so no definition may take such a name.
const MESSAGE_WORDS: [&str; 5] = ["start", "stop", "continue", "program", "cc"];

/// What to write, for a message.
const MESSAGE_USAGE: &str = "start, stop, continue, program 3, program, cc 74 value 64 or cc 74";

/// `"LPF open"  cc 74 value 100`: one line of `cue_definitions`, after the
/// word `cue`.
///
/// # Errors
///
/// When the name is not in quotes, reads as a plain message, or the message
/// is not one of the forms, or a number is out of range.
pub fn parse_cue_definition(rest: &str) -> Result<CueDefinition, String> {
    let all: Vec<Word> = words(rest)?;
    let usage = || format!("write a cue as: cue \"Name\" and its message: {MESSAGE_USAGE}");
    let [name, message_words @ ..] = all.as_slice() else {
        return Err(usage());
    };
    if !name.quoted || message_words.iter().any(|word: &Word| word.quoted) {
        return Err(usage());
    }
    if reads_as_plain_message(&name.text) {
        return Err(format!(
            "\"{}\" is a message, not a name: a cue line may write it directly. Give the cue \
             a name of its own, e.g. cue \"Pad\" {}",
            name.text, name.text
        ));
    }
    let texts: Vec<&str> = message_words
        .iter()
        .map(|word: &Word| word.text.as_str())
        .collect();
    let message: CueMessage = parse_definition_message(&texts).ok_or_else(usage)??;
    CueDefinition::new(&name.text, message).map_err(|error| error.to_string())
}

/// Whether `name` reads as a plain message or the start of one (`start`,
/// `program`, `cc 74`): a message word, then only numbers or `value`.
#[must_use]
pub fn reads_as_plain_message(name: &str) -> bool {
    let mut parts = name.split_whitespace();
    let Some(first) = parts.next() else {
        return false;
    };
    MESSAGE_WORDS.contains(&first)
        && parts.all(|part: &str| part == "value" || part.parse::<u32>().is_ok())
}

/// A definition's message. `None` when the words are not a message at all;
/// `Some(Err)` when they are one with a number that does not fit.
fn parse_definition_message(texts: &[&str]) -> Option<Result<CueMessage, String>> {
    match texts {
        ["start"] => Some(Ok(CueMessage::Start)),
        ["stop"] => Some(Ok(CueMessage::Stop)),
        ["continue"] => Some(Ok(CueMessage::Continue)),
        ["program"] => Some(Ok(CueMessage::ProgramChange { program: None })),
        ["program", program] => {
            Some(
                program_number(program).map(|program| CueMessage::ProgramChange {
                    program: Some(program),
                }),
            )
        }
        ["cc", controller] => {
            Some(
                controller_number(controller).map(|controller| CueMessage::ControlChange {
                    controller,
                    value: None,
                }),
            )
        }
        ["cc", controller, "value", value] => {
            Some(controller_number(controller).and_then(|controller| {
                controller_value(value).map(|value| CueMessage::ControlChange {
                    controller,
                    value: Some(value),
                })
            }))
        }
        _ => None,
    }
}

/// The parts of a placed cue as written before its colon, before the name
/// is looked up: `"LPF"("1st repeat only") 30`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenCue {
    /// What is between the quotes: a defined name or a plain message.
    pub name: String,
    pub first_repeat_only: bool,
    /// The values written after the name, in order.
    pub values: Vec<u8>,
}

impl WrittenCue {
    /// As the song writes it before the colon: `"LPF" 30`,
    /// `"Organ"("1st repeat only")`.
    #[must_use]
    pub fn text(&self) -> String {
        let mut text: String = format!("\"{}\"", self.name);
        if self.first_repeat_only {
            text.push_str(FIRST_REPEAT_ONLY);
        }
        for value in &self.values {
            text.push(' ');
            text.push_str(&value.to_string());
        }
        text
    }
}

/// The parts of a placed cue as written before its colon.
///
/// # Errors
///
/// When the name is not in quotes, something other than
/// `("1st repeat only")` follows it in parentheses, or a value is not a
/// whole number from 0 to 255.
pub fn written_cue(written: &str) -> Result<WrittenCue, String> {
    let Some(after_open) = written.strip_prefix('"') else {
        return Err(format!(
            "a cue is placed by its name in quotes. Write \"{written}\":q if that is the cue's \
             name"
        ));
    };
    let Some((name, after_name)) = after_open.split_once('"') else {
        return Err(String::from("a cue's name is missing its closing \""));
    };
    let (first_repeat_only, values_text): (bool, &str) =
        match after_name.strip_prefix(FIRST_REPEAT_ONLY) {
            Some(rest) => (true, rest),
            None if after_name.starts_with('(') => {
                return Err(format!(
                    "\"{name}\"{after_name}: only {FIRST_REPEAT_ONLY} may follow a cue's name in \
                     parentheses"
                ));
            }
            None => (false, after_name),
        };
    let values: Vec<u8> = values_text
        .split_whitespace()
        .map(|text: &str| value_number(name, text))
        .collect::<Result<Vec<u8>, String>>()?;
    Ok(WrittenCue {
        name: name.to_string(),
        first_repeat_only,
        values,
    })
}

/// A placed cue as written before its colon: the name in quotes, then
/// `("1st repeat only")` if written, then any values (`"LPF" 30`,
/// `"cc" 74 64`). A defined name is looked up in `definitions`; a name
/// that starts with a message word is a plain message.
///
/// # Errors
///
/// When the name is neither defined nor a message, a value is missing or
/// not taken, or a number is out of range.
pub fn parse_placed_cue(written: &str, definitions: &[CueDefinition]) -> Result<PlacedCue, String> {
    let WrittenCue {
        name,
        first_repeat_only,
        values,
    } = written_cue(written)?;
    let name: &str = &name;
    let defined: Option<&CueDefinition> = definitions
        .iter()
        .find(|definition: &&CueDefinition| definition.name() == name);
    let (defined_name, send): (Option<String>, CueSend) = match defined {
        Some(definition) => (
            Some(name.to_string()),
            defined_send(name, definition.message(), &values)?,
        ),
        None if name
            .split_whitespace()
            .next()
            .is_some_and(|first: &str| MESSAGE_WORDS.contains(&first)) =>
        {
            (None, plain_send(name, &values)?)
        }
        None => {
            return Err(format!(
                "there is no cue named \"{name}\". Define it under cue_definitions, e.g. \
                 cue \"{name}\" start, or write a message: {MESSAGE_USAGE}"
            ));
        }
    };
    Ok(PlacedCue::new(
        defined_name,
        send,
        first_repeat_only,
        written.to_string(),
    ))
}

/// What a defined cue sends with the values written at its use: a value
/// at the use replaces the definition's controller value; a program or
/// controller value the definition does not give must be written there.
fn defined_send(name: &str, message: CueMessage, values: &[u8]) -> Result<CueSend, String> {
    let no_value = |what: &str| {
        format!("\"{name}\" sends {what}, which takes no value here. Write \"{name}\":q")
    };
    let too_many = || format!("\"{name}\" takes one value. Write e.g. \"{name}\" 64:q");
    match (message, values) {
        (CueMessage::Start, []) => Ok(CueSend::Transport(TransportMessage::Start)),
        (CueMessage::Stop, []) => Ok(CueSend::Transport(TransportMessage::Stop)),
        (CueMessage::Continue, []) => Ok(CueSend::Transport(TransportMessage::Continue)),
        (CueMessage::Start | CueMessage::Stop | CueMessage::Continue, _) => {
            Err(no_value(&message.to_string()))
        }
        (
            CueMessage::ProgramChange {
                program: Some(program),
            },
            [],
        ) => Ok(CueSend::ProgramChange { program }),
        (CueMessage::ProgramChange { program: Some(_) }, _) => Err(format!(
            "\"{name}\" gives its program in its definition ({message}), so the use writes no \
             value. Write \"{name}\":q"
        )),
        (CueMessage::ProgramChange { program: None }, [program]) => Ok(CueSend::ProgramChange {
            program: ProgramNumber::new(*program).map_err(|error| error.to_string())?,
        }),
        (CueMessage::ProgramChange { program: None }, []) => Err(format!(
            "\"{name}\" is defined as program with no number, so the use gives it, e.g. \
             \"{name}\" 3:q"
        )),
        (CueMessage::ControlChange { controller, value }, values) => {
            let value: ControllerValue = match (value, values) {
                (_, [written]) => {
                    ControllerValue::new(*written).map_err(|error| error.to_string())?
                }
                (Some(defined), []) => defined,
                (None, []) => {
                    return Err(format!(
                        "\"{name}\" is defined as cc {} with no value, so the use gives it, \
                         e.g. \"{name}\" 64:q",
                        controller.value()
                    ));
                }
                (_, _) => return Err(too_many()),
            };
            Ok(CueSend::ControlChange { controller, value })
        }
        (CueMessage::ProgramChange { program: None }, _) => Err(too_many()),
    }
}

/// A plain message: its words in the quotes, then the values after them,
/// read as one message (`"cc" 74 64`, `"cc 74" 64`, `"cc 74 value 64"`).
fn plain_send(name: &str, values: &[u8]) -> Result<CueSend, String> {
    let mut parts: Vec<String> = name.split_whitespace().map(str::to_string).collect();
    parts.extend(values.iter().map(u8::to_string));
    let texts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let incomplete = |example: &str| {
        format!("\"{name}\" is not complete. Write the whole message, e.g. {example}")
    };
    match texts.as_slice() {
        ["start"] => Ok(CueSend::Transport(TransportMessage::Start)),
        ["stop"] => Ok(CueSend::Transport(TransportMessage::Stop)),
        ["continue"] => Ok(CueSend::Transport(TransportMessage::Continue)),
        ["start" | "stop" | "continue", ..] => Err(format!(
            "\"{name}\" carries no value. Write \"{name}\":q",
            name = texts[0]
        )),
        ["program", program] => Ok(CueSend::ProgramChange {
            program: program_number(program)?,
        }),
        ["program"] => Err(incomplete("\"program\" 3:q")),
        ["cc", controller, value] | ["cc", controller, "value", value] => {
            Ok(CueSend::ControlChange {
                controller: controller_number(controller)?,
                value: controller_value(value)?,
            })
        }
        ["cc"] | ["cc", _] => Err(incomplete("\"cc 74\" 64:q")),
        _ => Err(format!(
            "\"{name}\" with {} is not a message. Write {MESSAGE_USAGE}",
            if values.is_empty() {
                String::from("no value")
            } else {
                format!("values {values:?}")
            }
        )),
    }
}

fn value_number(name: &str, text: &str) -> Result<u8, String> {
    text.parse::<u8>().map_err(|_| {
        format!(
            "\"{name}\" {text}: \"{text}\" is not a value. After a cue's name write a whole \
             number from 0 to 127, e.g. \"{name}\" 64:q"
        )
    })
}

fn whole_number(what: &str, text: &str) -> Result<u8, String> {
    text.parse::<u8>()
        .map_err(|_| format!("\"{text}\" is not a {what}. Write a whole number from 0 to 127"))
}

fn program_number(text: &str) -> Result<ProgramNumber, String> {
    ProgramNumber::new(whole_number("program number", text)?).map_err(|error| error.to_string())
}

fn controller_number(text: &str) -> Result<ControllerNumber, String> {
    ControllerNumber::new(whole_number("controller number", text)?)
        .map_err(|error| error.to_string())
}

fn controller_value(text: &str) -> Result<ControllerValue, String> {
    ControllerValue::new(whole_number("controller value", text)?).map_err(|error| error.to_string())
}
