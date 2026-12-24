//! Repeat signs inside a line: `|% I:w | V %|` plays the two bars twice,
//! `|%3 ... %|` three times (Song Notation, section 5, "Sections").
//!
//! The loader writes the bars out, as it does for `repeat`: the text of the
//! group is repeated before the bars are read, so a length carried by `/`
//! or left off, and a tie, continue across the sign as if the bars had been
//! written again.

use crate::cue_text::{FIRST_REPEAT_ONLY, options_end, options_say_first_repeat_only};

/// The most plays a sign may ask for. A typing slip such as `|%2000` would
/// otherwise make a line of thousands of bars; no song needs more.
const MOST_PLAYS: u32 = 99;

/// Plays of a group when the opening sign carries no number: the bars and
/// once again, as a plain repeat sign in print.
pub const PLAYS_WITHOUT_NUMBER: u32 = 2;

/// The fewest plays a sign may ask for: the bars and once again. Bars that
/// play once take no repeat signs.
pub const FEWEST_PLAYS: u32 = 2;

/// The text of a line's bars with every repeat sign written out.
///
/// The `|` of an opening `|%` is the bar line before the group's first bar,
/// and the `|` of a closing `%|` is the bar line after its last bar, so
/// `| A |% B | C %| D |` becomes `| A | B | C | B | C | D |`.
///
/// # Errors
///
/// A message saying what is wrong with the signs and what to write: a group
/// opened and not closed, closed and not opened, opened inside another
/// group, with a number below 2 or above 99, or holding no bars.
pub fn write_out_repeat_signs(text: &str) -> Result<String, String> {
    let mut written: String = String::new();
    let mut rest: &str = text;
    // True right after a closing `%|`: its `|` is also the bar line of an
    // opening that follows at once (`%|%2`), as one bar line ends a bar and
    // starts the next.
    let mut bar_line_shared: bool = false;
    while let Some((open_at, open_length)) = find_opening(rest, bar_line_shared) {
        let (before, from_open): (&str, &str) = rest.split_at(open_at);
        if before.contains("%|") {
            return Err(closing_without_opening());
        }
        // Past "|%", or past "%" when the closing sign's "|" is shared.
        let after_open: &str = &from_open[open_length..];
        // The group's first bar, as written: one bar after each bar line
        // before the opening sign, counting a shared bar line once.
        let barlines_before: usize = text[..text.len() - rest.len() + open_at]
            .matches('|')
            .count();
        let first_bar_number: usize = if open_length == 2 {
            barlines_before + 1
        } else {
            barlines_before
        };
        let (plays, after_number): (u32, &str) = read_plays(after_open, first_bar_number)?;
        let Some(close_at) = after_number.find("%|") else {
            return Err(String::from(
                "a repeat sign |% is opened and not closed. Close the bars to repeat with %|, \
                 e.g. |% I:w | V %|",
            ));
        };
        let group: &str = &after_number[..close_at];
        if find_opening(group, false).is_some() {
            return Err(String::from(
                "a repeat sign |% is opened inside another. Repeat signs do not nest; close the \
                 first with %| before opening the next",
            ));
        }
        if !group.contains(|character: char| !character.is_whitespace() && character != '|') {
            return Err(String::from(
                "there are no bars between |% and %|. Write the bars to repeat, e.g. |% I:w | V %|",
            ));
        }
        refuse_first_repeat_only_outside(before)?;
        written.push_str(before);
        // The bar line before the group, unless a closing sign just wrote it.
        if open_length == 2 {
            written.push('|');
        }
        // A cue sent on the first repeat only is a rest on the later passes.
        let later_passes: String = with_first_repeat_only_cues_resting(group);
        for play in 0..plays {
            if play > 0 {
                written.push('|');
                written.push_str(&later_passes);
            } else {
                written.push_str(group);
            }
        }
        written.push('|');
        rest = &after_number[close_at + 2..];
        bar_line_shared = rest.starts_with('%');
    }
    if rest.contains("%|") {
        return Err(closing_without_opening());
    }
    refuse_first_repeat_only_outside(rest)?;
    written.push_str(rest);
    Ok(written)
}

/// `("1st repeat only")` belongs to a cue in bars inside repeat signs.
fn refuse_first_repeat_only_outside(text: &str) -> Result<(), String> {
    if text.contains(FIRST_REPEAT_ONLY) {
        return Err(format!(
            "{FIRST_REPEAT_ONLY} is written in a bar outside repeat signs. It belongs to a cue \
             inside |% ... %|; take it off here"
        ));
    }
    Ok(())
}

/// The bars of a repeat group as its later passes play them: each cue
/// whose options say `"1st repeat only"` becomes a rest of its length
/// (`"Organ"("1st repeat only"):w` becomes `r:w`,
/// `"LPF"("1st repeat only", delay_cue:20ms) 30:q` becomes `r:q`).
fn with_first_repeat_only_cues_resting(group: &str) -> String {
    let mut written: String = String::new();
    let mut rest: &str = group;
    // Each cue's name in quotes, then its options and values up to the
    // colon of its length.
    while let Some(open_at) = rest.find('"') {
        let after_open: &str = &rest[open_at + 1..];
        let Some(close_at) = after_open.find('"') else {
            break;
        };
        let after_name: &str = &after_open[close_at + 1..];
        // Past the options, whose own quotes are not a cue's name; left for
        // the line to refuse when they are not closed.
        let Some(options_length) = options_end(after_name) else {
            break;
        };
        let colon_at: Option<usize> = after_name[options_length..]
            .find(':')
            .map(|at: usize| options_length + at);
        match colon_at {
            Some(colon_at) if options_say_first_repeat_only(after_name) => {
                written.push_str(&rest[..open_at]);
                written.push('r');
                rest = &after_name[colon_at..];
            }
            _ => {
                let through: usize = rest.len() - after_name.len() + options_length;
                written.push_str(&rest[..through]);
                rest = &rest[through..];
            }
        }
    }
    written.push_str(rest);
    written
}

/// `bars` with `"1st repeat only"` taken off every cue, for bars written
/// out of their repeat signs to keep in the song text: there each bar plays
/// once, so the first pass simply sends the cue and the later passes already
/// rest (`write_out_repeat_signs`). The cue's other options stay; empty
/// parentheses go. `"LPF"("1st repeat only", delay_cue:5ms) 30:w` becomes
/// `"LPF"(delay_cue:5ms) 30:w`, and `"Organ"("1st repeat only"):w`
/// becomes `"Organ":w`.
#[must_use]
pub fn without_first_repeat_only(bars: &str) -> String {
    let mut written: String = String::new();
    let mut rest: &str = bars;
    while let Some(open_at) = rest.find('"') {
        let after_open: &str = &rest[open_at + 1..];
        let Some(close_at) = after_open.find('"') else {
            break;
        };
        // Through the cue's closing quote.
        let name_end: usize = open_at + 1 + close_at + 1;
        written.push_str(&rest[..name_end]);
        let after_name: &str = &rest[name_end..];
        // Left for the line to refuse when the options are not closed.
        let Some(options_length) = options_end(after_name) else {
            rest = after_name;
            break;
        };
        if options_length > 0 {
            let inside: &str = &after_name[1..options_length - 1];
            let kept: Vec<&str> = inside
                .split(',')
                .map(str::trim)
                .filter(|option: &&str| *option != FIRST_REPEAT_ONLY)
                .collect();
            if !kept.is_empty() {
                written.push('(');
                written.push_str(&kept.join(", "));
                written.push(')');
            }
        }
        rest = &after_name[options_length..];
    }
    written.push_str(rest);
    written
}

/// Where the next opening sign starts and how long it is up to its `%`:
/// `|%` (2 characters), or just `%` (1 character) at the very start of
/// `text` when `bar_line_shared` says the bar line before it was written by
/// the closing sign before it (`%|%2`).
fn find_opening(text: &str, bar_line_shared: bool) -> Option<(usize, usize)> {
    if bar_line_shared && text.starts_with('%') && !text.starts_with("%|") {
        return Some((0, 1));
    }
    text.find("|%").map(|open_at: usize| (open_at, 2))
}

/// The number after an opening `|%` (`|%3`), or two plays when there is
/// none; and the text after the number. `first_bar_number` (1 the first
/// bar written) names the group in a message.
fn read_plays(after_open: &str, first_bar_number: usize) -> Result<(u32, &str), String> {
    let digits_end: usize = after_open
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(after_open.len());
    let (digits, after_number): (&str, &str) = after_open.split_at(digits_end);
    if digits.is_empty() {
        return Ok((PLAYS_WITHOUT_NUMBER, after_number));
    }
    let plays: u32 = digits.parse::<u32>().map_err(|_| too_many(digits))?;
    // Repeat signs play the bars again, so at least twice.
    if plays < FEWEST_PLAYS {
        let how_often: &str = if plays == 0 { "no times" } else { "only once" };
        return Err(format!(
            "bar {first_bar_number}: |%{digits} plays the bars {how_often}. Write |% to play them \
             twice, or take the repeat signs off to play them once"
        ));
    }
    if plays > MOST_PLAYS {
        return Err(too_many(digits));
    }
    Ok((plays, after_number))
}

fn closing_without_opening() -> String {
    String::from(
        "a repeat sign %| closes a group that was not opened. Open it with |% before its \
         first bar, e.g. |% I:w | V %|",
    )
}

fn too_many(digits: &str) -> String {
    format!(
        "|%{digits} asks for too many plays. A repeat sign plays the bars at most {MOST_PLAYS} times"
    )
}
