//! The one-bar repeat sign: a bar written `| % |` plays the bar before it
//! again (Song Notation, section 5, "The bar again"). After another `%` it
//! plays the last bar written out.
//!
//! The loader writes the bar out, as it does for repeat signs: the text of
//! the bar before stands in its place before the bars are read, so a `/`, a
//! tie or an octave in force carries on as if the bar had been written
//! again. It is refused where it has no bar before it: in a line's first
//! bar, and in the first bar inside or after repeat signs.

use crate::repeat_signs::PLAYS_WITHOUT_NUMBER;

/// A bar holding only this plays the bar before it again.
pub const BAR_AGAIN: &str = "%";

/// What one text line of a song line leaves for the next.
#[derive(Debug, Clone, Default)]
pub struct BarAgainCarry {
    /// The last bar written out, as text between its barlines: what a `%`
    /// plays.
    last_bar: Option<String>,
    /// The bar before closed a repeat group.
    after_closing_sign: bool,
}

/// The bars of `text` between its barlines, outside quoted names, as byte
/// ranges.
fn bar_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut barlines: Vec<usize> = Vec::new();
    let mut inside_quotes: bool = false;
    for (position, character) in text.char_indices() {
        match character {
            '"' => inside_quotes = !inside_quotes,
            '|' if !inside_quotes => barlines.push(position),
            _ => {}
        }
    }
    barlines
        .windows(2)
        .map(|pair: &[usize]| pair[0] + 1..pair[1])
        .collect()
}

/// Whether the words of a bar, its repeat signs taken off, are `%` alone,
/// or a tempo mark and `%`.
fn is_bar_again(words: &str) -> bool {
    let words: Vec<&str> = words.split_whitespace().collect();
    words.last() == Some(&BAR_AGAIN) && (words.len() == 1 || words.first() == Some(&"tempo"))
}

/// Refuses a `%` bar with no bar before it here: the line's first bar, or
/// the first bar inside or after repeat signs. `text` is one text line of
/// the line as written, its repeat signs not yet written out, and
/// `bars_before` the bars of the line read before it, as played; bars are
/// named as played, as the loader's other messages name them.
///
/// # Errors
///
/// `bar 5: % has no bar before it here. Write the bar out`.
pub fn check_bars_again(
    text: &str,
    bars_before: usize,
    carry: &mut BarAgainCarry,
) -> Result<(), String> {
    let mut played_before: usize = bars_before;
    // The open group: where it starts among the played bars, and its plays.
    let mut open_group: Option<(usize, usize)> = None;
    for range in bar_ranges(text) {
        let mut words: &str = &text[range];
        let mut opens: bool = false;
        if let Some(after_sign) = words.strip_prefix('%') {
            let digits_end: usize = after_sign
                .find(|character: char| !character.is_ascii_digit())
                .unwrap_or(after_sign.len());
            // The signs are checked before this (`write_out_repeat_signs`),
            // and the plays only number the bars in a message, so a plain
            // sign's two plays stand for a number not written.
            let plays: usize = after_sign[..digits_end]
                .parse::<usize>()
                .unwrap_or(PLAYS_WITHOUT_NUMBER as usize);
            open_group = Some((played_before, plays));
            words = &after_sign[digits_end..];
            opens = true;
        }
        let closes: bool = words.ends_with('%');
        if closes {
            words = &words[..words.len() - 1];
        }
        if is_bar_again(words) && (played_before == 0 || opens || carry.after_closing_sign) {
            return Err(format!(
                "bar {}: % has no bar before it here. Write the bar out",
                played_before + 1
            ));
        }
        played_before += 1;
        carry.after_closing_sign = closes;
        if closes && let Some((group_start, plays)) = open_group.take() {
            // The group's bars are played again for each play after the first.
            played_before += (played_before - group_start) * plays.saturating_sub(1);
        }
    }
    Ok(())
}

/// `text` with each bar written `%` replaced by the last bar written out.
/// `text` is one text line of the line with its repeat signs written out
/// and its tempo marks taken away.
///
/// # Errors
///
/// When a `%` has no bar before it, which `check_bars_again` refuses first.
pub fn write_out_bars_again(text: &str, carry: &mut BarAgainCarry) -> Result<String, String> {
    let mut written: String = String::with_capacity(text.len());
    let mut copied_up_to: usize = 0;
    for range in bar_ranges(text) {
        let bar: &str = &text[range.clone()];
        if bar.trim() == BAR_AGAIN {
            let before: &str = carry
                .last_bar
                .as_deref()
                .ok_or_else(|| String::from("% has no bar before it here. Write the bar out"))?;
            written.push_str(&text[copied_up_to..range.start]);
            written.push_str(before);
            copied_up_to = range.end;
        } else if !bar.trim().is_empty() {
            carry.last_bar = Some(bar.to_string());
        }
    }
    written.push_str(&text[copied_up_to..]);
    Ok(written)
}
