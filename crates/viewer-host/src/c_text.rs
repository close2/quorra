//! A document's text in a toolkit whose strings end at their first zero byte, and the way back.
//!
//! ISO 32000-2 §7.9.2.2's UTF-16BE and UTF-8 text strings carry U+0000 as a character, and a C
//! string cannot. Handed over as it is, the text is shown cut there or not at all, and the next
//! key then writes what the control shows over all that it does not. So the character crosses as
//! U+001A SUBSTITUTE, one byte for one byte (ADR 9030), which GTK draws as a box with its number;
//! and what a person typed is read against the text the control was given, so that only the
//! characters they changed are changed (ADR 10547).

use std::borrow::Cow;

/// [`SUBSTITUTE`] in UTF-8.
pub const SUBSTITUTE_BYTE: u8 = 0x1A;

/// What stands for U+0000 in a C string: Unicode's character for one that cannot be represented.
pub const SUBSTITUTE: char = SUBSTITUTE_BYTE as char;

/// `text` as a control whose strings end at a zero byte can hold it.
#[must_use]
pub fn shown(text: &str) -> Cow<'_, str> {
    if text.contains('\0') {
        Cow::Owned(
            text.chars()
                .map(|held| if held == '\0' { SUBSTITUTE } else { held })
                .collect(),
        )
    } else {
        Cow::Borrowed(text)
    }
}

/// The text a person made of `held` by typing in a control that was given [`shown`]`(held)` and
/// now shows `typed`: what is the same at both ends is `held`'s own characters, and what lies
/// between is as it was typed.
#[must_use]
pub fn typed_over(held: &str, typed: &str) -> String {
    if !held.contains('\0') {
        return typed.to_owned();
    }
    // A Windows text box ends every line with a carriage return, whichever break it was given.
    let same = |(held, typed): &(char, char)| {
        held == typed
            || (*held == '\0' && *typed == SUBSTITUTE)
            || matches!((held, typed), ('\n', '\r') | ('\r', '\n'))
    };
    // Two characters that are the same here are as long as each other in UTF-8, so one count of
    // bytes is a place in both texts.
    let length = |pairs: &mut dyn Iterator<Item = (char, char)>| -> usize {
        pairs
            .take_while(|pair| same(pair))
            .map(|(held, _)| held.len_utf8())
            .sum()
    };
    let before = length(&mut held.chars().zip(typed.chars()));
    let (held_rest, typed_rest) = (
        held.get(before..).unwrap_or(""),
        typed.get(before..).unwrap_or(""),
    );
    let after = length(&mut held_rest.chars().rev().zip(typed_rest.chars().rev()));
    let end = |text: &str| text.len().saturating_sub(after);
    format!(
        "{}{}{}",
        held.get(..before).unwrap_or(""),
        typed_rest.get(..end(typed_rest)).unwrap_or(""),
        held_rest.get(end(held_rest)..).unwrap_or("")
    )
}

/// The text a person made of `held` by typing in a control that spells every break between two lines as
/// a line feed, and now shows `typed`: a U+2028 or a U+2029 of `held`'s that lies before or behind what
/// they changed is itself again (ADR 10547).
///
/// A carriage return stays the line feed the control makes of it: which of the two ends a line is this
/// program's to choose where it writes the value, and a separator is a character of the text.
#[must_use]
pub fn with_its_breaks(held: &str, typed: &str) -> String {
    let separates = |held: char| matches!(held, '\u{2028}' | '\u{2029}');
    if !held.contains(separates) {
        return typed.to_owned();
    }
    let held: Vec<char> = held
        .replace("\r\n", "\n")
        .chars()
        .map(|held| if held == '\r' { '\n' } else { held })
        .collect();
    let mut made: Vec<char> = typed.chars().collect();
    // Written over as it goes: a separator is given back to a line feed and nothing else moves.
    let give_back = |held: &mut dyn Iterator<Item = &char>,
                     made: &mut dyn Iterator<Item = &mut char>|
     -> usize {
        held.zip(made)
            .take_while(|(held, made)| **held == **made || (separates(**held) && **made == '\n'))
            .map(|(held, made)| *made = *held)
            .count()
    };
    let before = give_back(&mut held.iter(), &mut made.iter_mut());
    give_back(
        &mut held.iter().skip(before).rev(),
        &mut made.iter_mut().skip(before).rev(),
    );
    made.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::{shown, typed_over, with_its_breaks};

    #[test]
    fn a_separator_nobody_touched_is_itself_again() {
        let held = "a\u{2028}b\r\nc\u{2029}";
        for (typed, made) in [
            ("a\nb\nc\n", "a\u{2028}b\nc\u{2029}"),
            ("a\nb\nc\nd", "a\u{2028}b\nc\u{2029}d"),
            ("xa\nb\nc\n", "xa\u{2028}b\nc\u{2029}"),
            ("a\nxb\nc\n", "a\u{2028}xb\nc\u{2029}"),
            // Typed over, taken out, and a line feed typed where none was.
            ("a b\nc\n", "a b\nc\u{2029}"),
            ("ab\nc\n", "ab\nc\u{2029}"),
            ("a\n\nb\nc\n", "a\u{2028}\nb\nc\u{2029}"),
            ("", ""),
        ] {
            assert_eq!(with_its_breaks(held, typed), made, "{typed:?}");
        }
        assert_eq!(with_its_breaks("a\rb", "a\nbc"), "a\nbc");
    }

    #[test]
    fn a_zero_character_is_shown_as_one_that_stands_for_it() {
        assert_eq!(shown("plain"), "plain");
        assert_eq!(shown("a\0é\0"), "a\u{1A}é\u{1A}");
    }

    #[test]
    fn only_what_was_typed_is_written_over_what_was_held() {
        let held = "é\0b\0c";
        for (typed, made) in [
            // Nothing changed, and a character added at the end, the start and the middle.
            ("é\u{1A}b\u{1A}c", "é\0b\0c"),
            ("é\u{1A}b\u{1A}cd", "é\0b\0cd"),
            ("dé\u{1A}b\u{1A}c", "dé\0b\0c"),
            ("é\u{1A}bd\u{1A}c", "é\0bd\0c"),
            // One of the two taken out, everything taken out, and all of it typed over.
            ("é\u{1A}bc", "é\0bc"),
            ("", ""),
            ("new", "new"),
        ] {
            assert_eq!(typed_over(held, typed), made, "{typed:?}");
        }
        assert_eq!(typed_over("\0\0", "\u{1A}"), "\0");
        assert_eq!(typed_over("a\nb\0", "a\rb\u{1A}x"), "a\nb\0x");
        // The file's own U+001A stays what it is, beside a U+0000 and without one.
        assert_eq!(typed_over("\u{1A}\0", "\u{1A}\u{1A}x"), "\u{1A}\0x");
        assert_eq!(typed_over("\u{1A}", "\u{1A}x"), "\u{1A}x");
    }
}
