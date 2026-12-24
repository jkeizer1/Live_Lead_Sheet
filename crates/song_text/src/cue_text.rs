//! Cues as the song writes them (`docs/Architecture/Cue_Spec.md`, sections
//! 1 and 3): a line of `cue_definitions`
//! (`cue "ArpDiv"  cc 50 value 82  delay_cue 20 ms  symbol "fad-arpplayorder"`),
//! and a cue placed on a cue line, before its colon (`"LPF" 30`,
//! `"ArpDiv"(delay_cue:20ms) 82`, `"LPF"("1st repeat only", delay_cue:20ms) 30`).

use vocabulary::cue::{
    CueDefinition, CueHint, CueMessage, CueSend, CueSymbol, CueTiming, FIXED_CUE_NAMES, PlacedCue,
    reads_as_message,
};
use vocabulary::duration::{Duration, NANOSECONDS_PER_MILLISECOND};
use vocabulary::midi_values::{ControllerNumber, ControllerValue, ProgramNumber};
use vocabulary::phrase_cue::TransportMessage;

use crate::fontaudio_glyphs::{FONTAUDIO_GLYPH_LIST, is_fontaudio_glyph};
use crate::text_line::{Word, words};

/// The option, inside the parentheses after a cue's name, that sends the
/// cue on the first pass through its repeat signs only.
pub const FIRST_REPEAT_ONLY: &str = "\"1st repeat only\"";

/// The option, inside the parentheses after a cue's name, that gives the
/// use its own delay: `delay_cue:20ms`.
const DELAY_CUE_OPTION: &str = "delay_cue:";

/// What a definition is written as.
const DEFINITION_USAGE: &str = "write a cue as: cue \"Name\", its message (start, stop, \
     continue, program 3, program, cc 74 value 64 or cc 74) and its symbol, e.g. cue \"LPF\" cc \
     74 symbol \"fad-filter-lowpass\"";

/// `"LPF open"  cc 74 value 100  delay_cue 20 ms  symbol "fad-filter-lowpass"`:
/// one line of `cue_definitions`, after the word `cue`. `delay_cue` and
/// `symbol` follow the message, in either order.
///
/// # Errors
///
/// When the name is not in quotes; the message is not one of the forms or
/// a number is out of range; `delay_cue` is not a whole number of ms; the
/// symbol is missing; or the name does not suit the message (a fixed name
/// with another message, a named cue that is not `cc`, a name that reads as
/// a message).
pub fn parse_cue_definition(rest: &str) -> Result<CueDefinition, String> {
    let all: Vec<Word> = words(rest)?;
    let [name, after_name @ ..] = all.as_slice() else {
        return Err(String::from(DEFINITION_USAGE));
    };
    if !name.quoted {
        return Err(String::from(DEFINITION_USAGE));
    }
    let message_length: usize = after_name
        .iter()
        .position(|word: &Word| {
            !word.quoted && matches!(word.text.as_str(), "delay_cue" | "symbol" | "hint")
        })
        .unwrap_or(after_name.len());
    let (message_words, mut options): (&[Word], &[Word]) = after_name.split_at(message_length);
    if message_words.iter().any(|word: &Word| word.quoted) {
        return Err(String::from(DEFINITION_USAGE));
    }
    let texts: Vec<&str> = message_words
        .iter()
        .map(|word: &Word| word.text.as_str())
        .collect();
    let message: CueMessage =
        parse_definition_message(&texts).ok_or_else(|| String::from(DEFINITION_USAGE))??;
    let mut delay: Option<Duration> = None;
    let mut symbol: Option<CueSymbol> = None;
    let mut hint: Option<CueHint> = None;
    while let Some((keyword, after)) = options.split_first() {
        options = match (keyword.text.as_str(), after) {
            ("hint", [text, rest @ ..]) if hint.is_none() && text.quoted => {
                hint = Some(CueHint::new(&text.text).map_err(|error| error.to_string())?);
                rest
            }
            ("hint", _) => {
                return Err(String::from(
                    "write hint once, with its text in quotes, e.g. hint \"Arp division\"",
                ));
            }
            ("delay_cue", [number, unit, rest @ ..]) if delay.is_none() && unit.text == "ms" => {
                delay = Some(Duration::from_ms(delay_ms(&number.text)?));
                rest
            }
            ("symbol", [glyph, rest @ ..]) if symbol.is_none() && glyph.quoted => {
                // A name fontaudio does not publish has no glyph to draw.
                if !is_fontaudio_glyph(&glyph.text) {
                    return Err(format!(
                        "symbol \"{}\" is not a fontaudio glyph name. Use a name listed in \
                         {FONTAUDIO_GLYPH_LIST}, e.g. symbol \"fad-play\"",
                        glyph.text
                    ));
                }
                symbol = Some(CueSymbol::new(&glyph.text).map_err(|error| error.to_string())?);
                rest
            }
            ("delay_cue", _) => {
                return Err(String::from(
                    "write delay_cue once, with its unit, e.g. delay_cue 20 ms",
                ));
            }
            ("symbol", _) => {
                return Err(String::from(
                    "write symbol once, with the fontaudio glyph name in quotes, e.g. symbol \
                     \"fad-play\"",
                ));
            }
            (other, _) => {
                return Err(format!(
                    "\"{other}\" is not understood in a cue definition. After the message write \
                     delay_cue (e.g. delay_cue 20 ms), symbol (e.g. symbol \"fad-play\") and \
                     hint (e.g. hint \"Arp division\")"
                ));
            }
        };
    }
    let Some(symbol) = symbol else {
        return Err(format!(
            "cue \"{}\" names no symbol. Add the fontaudio glyph name of the symbol it is drawn \
             with, e.g. symbol \"fad-filter-lowpass\"",
            name.text
        ));
    };
    CueDefinition::new(&name.text, message, delay.unwrap_or(Duration::ZERO), symbol)
        .map(|definition: CueDefinition| definition.with_hint(hint))
        .map_err(|error| error.to_string())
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
/// is looked up: `"LPF"("1st repeat only", delay_cue:20ms) 30`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenCue {
    /// What is between the quotes: the definition's name.
    pub name: String,
    pub first_repeat_only: bool,
    /// The use's own `delay_cue`, when written.
    pub delay: Option<Duration>,
    /// The values written after the name, in order.
    pub values: Vec<u8>,
}

impl WrittenCue {
    /// As the song writes it before the colon: `"LPF" 30`,
    /// `"Organ"("1st repeat only")`, `"ArpDiv"("1st repeat only", delay_cue:20ms) 82`.
    #[must_use]
    pub fn text(&self) -> String {
        let mut text: String = format!("\"{}\"", self.name);
        let mut options: Vec<String> = Vec::new();
        if self.first_repeat_only {
            options.push(String::from(FIRST_REPEAT_ONLY));
        }
        if let Some(delay) = self.delay {
            // ns ÷ (ns/ms) = ms
            options.push(format!(
                "{DELAY_CUE_OPTION}{}ms",
                delay.ns() / NANOSECONDS_PER_MILLISECOND
            ));
        }
        if !options.is_empty() {
            text.push('(');
            text.push_str(&options.join(", "));
            text.push(')');
        }
        for value in &self.values {
            text.push(' ');
            text.push_str(&value.to_string());
        }
        text
    }
}

/// Where the options after a cue's name end, in `after_name` (the text
/// just after the name's closing quote): just after the closing `)` when
/// the options' parentheses open there, or 0. A `)` or `:` inside the
/// options (`delay_cue:20ms`) is part of them; the colon of the element's
/// length comes after. `None` when the parentheses are not closed.
#[must_use]
pub fn options_end(after_name: &str) -> Option<usize> {
    if !after_name.starts_with('(') {
        return Some(0);
    }
    let mut inside_quotes: bool = false;
    for (at, character) in after_name.char_indices() {
        match character {
            '"' => inside_quotes = !inside_quotes,
            ')' if !inside_quotes => return Some(at + 1),
            _ => {}
        }
    }
    None
}

/// Whether `after_name` (the text just after a cue's closing quote) opens
/// options that send the cue on the first repeat only.
#[must_use]
pub fn options_say_first_repeat_only(after_name: &str) -> bool {
    options_end(after_name).is_some_and(|end: usize| after_name[..end].contains(FIRST_REPEAT_ONLY))
}

/// The parts of a placed cue as written before its colon.
///
/// # Errors
///
/// When the name is not in quotes; the parentheses after it hold anything
/// but `"1st repeat only"` and `delay_cue:<n>ms`, each at most once; or a
/// value is not a whole number from 0 to 255.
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
    let end: usize = options_end(after_name).ok_or_else(|| {
        format!("\"{name}\"{after_name}: the parentheses after the cue's name are not closed")
    })?;
    let (options_text, values_text): (&str, &str) = after_name.split_at(end);
    let mut first_repeat_only: bool = false;
    let mut delay: Option<Duration> = None;
    if let Some(inside) = options_text
        .strip_prefix('(')
        .and_then(|text: &str| text.strip_suffix(')'))
    {
        for option in inside.split(',').map(str::trim) {
            if option == FIRST_REPEAT_ONLY && !first_repeat_only {
                first_repeat_only = true;
            } else if let Some(milliseconds) = option
                .strip_prefix(DELAY_CUE_OPTION)
                .and_then(|text: &str| text.strip_suffix("ms"))
                .filter(|_| delay.is_none())
            {
                delay = Some(Duration::from_ms(delay_ms(milliseconds)?));
            } else {
                return Err(format!(
                    "\"{name}\"{options_text}: the options after a cue's name are \
                     {FIRST_REPEAT_ONLY} and delay_cue:<n>ms, each at most once, e.g. \
                     \"{name}\"({FIRST_REPEAT_ONLY}, delay_cue:20ms)"
                ));
            }
        }
    }
    let values: Vec<u8> = values_text
        .split_whitespace()
        .map(|text: &str| value_number(name, text))
        .collect::<Result<Vec<u8>, String>>()?;
    Ok(WrittenCue {
        name: name.to_string(),
        first_repeat_only,
        delay,
        values,
    })
}

/// A placed cue as written before its colon: the name in quotes, then its
/// options in parentheses if written, then any value (`"LPF" 30`). The
/// name is looked up in `definitions`: a cue is used only through its
/// definition.
///
/// # Errors
///
/// When the name is not defined, a value is missing or not taken, or a
/// number is out of range.
pub fn parse_placed_cue(written: &str, definitions: &[CueDefinition]) -> Result<PlacedCue, String> {
    let WrittenCue {
        name,
        first_repeat_only,
        delay,
        values,
    } = written_cue(written)?;
    let Some(definition) = definitions
        .iter()
        .find(|definition: &&CueDefinition| definition.name() == name)
    else {
        return Err(undefined(&name));
    };
    let send: CueSend = defined_send(&name, definition.message(), &values)?;
    Ok(PlacedCue::new(
        &name,
        send,
        CueTiming {
            first_repeat_only,
            delay: delay.unwrap_or(definition.delay()),
        },
        written.to_string(),
    ))
}

/// Why a name with no definition is refused, and what to write.
fn undefined(name: &str) -> String {
    if FIXED_CUE_NAMES.contains(&name) {
        let example: &str = if name == "program" { "program 3" } else { name };
        return format!(
            "there is no cue named \"{name}\". Define it under cue_definitions, e.g. cue \
             \"{name}\" {example} symbol \"fad-play\""
        );
    }
    if reads_as_message(name) {
        return format!(
            "\"{name}\" is a message, and a cue is used only through its definition. Define a \
             cue under cue_definitions, e.g. cue \"LPF\" cc 74 symbol \"fad-filter-lowpass\", \
             and place it by its name"
        );
    }
    format!(
        "there is no cue named \"{name}\". Define it under cue_definitions, e.g. cue \"{name}\" \
         cc 74 symbol \"fad-filter-lowpass\""
    )
}

/// What a defined cue sends with the values written at its use: a value
/// at the use replaces the definition's; a program or controller value the
/// definition does not give must be written there.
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
        (CueMessage::ProgramChange { program }, values) => {
            let program: ProgramNumber = match (program, values) {
                (_, [written]) => {
                    ProgramNumber::new(*written).map_err(|error| error.to_string())?
                }
                (Some(defined), []) => defined,
                (None, []) => {
                    return Err(format!(
                        "\"{name}\" is defined as program with no number, so the use gives it, \
                         e.g. \"{name}\" 3:q"
                    ));
                }
                (_, _) => return Err(too_many()),
            };
            Ok(CueSend::ProgramChange { program })
        }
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
    }
}

fn delay_ms(text: &str) -> Result<u64, String> {
    text.parse::<u64>().map_err(|_| {
        format!("\"{text}\" is not a delay. Write a whole number of ms, e.g. delay_cue 20 ms")
    })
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
