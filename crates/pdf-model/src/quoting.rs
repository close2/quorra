//! How a document's words stand in one of this program's sentences: marked off, on one line, and no
//! longer than leaves the sentence readable (ADR 10704).
//!
//! A field, a value, a file or a button is named by whoever wrote the document, and may be named like a
//! sentence of this program. So every such name goes through here on its way into a question, a note, a
//! card or a title, and comes out with four properties:
//!
//! - **It is between two quotation marks, and holds none.** One of its own is written `\u{22}`, and one that
//!   looks like it as its own escape, so what stands after the second mark is this program's, whatever
//!   the name is.
//! - **It begins no line and turns no text.** What breaks a line, controls a terminal, or reorders or
//!   hides characters is written as its escape, and so is a blank after two others, by which a name would
//!   push its end to the start of the next line on the screen.
//! - **It is cut in its middle**, since a name that differs from another does so at one of its ends, and
//!   how much was left out stands behind the second mark, where no name can write it.
//! - **It is never held whole.** A field's name is as long as its chain of parents (ADR 4761), so what is
//!   written out is read as it comes and only its two ends are kept.

use std::collections::VecDeque;
use std::fmt::{self, Display, Write as _};

/// The most characters [`quoted`] shows of a name or a value. A choice: a line and a half of a dialogue,
/// so that two values and a name are in sight together.
pub const NAME: usize = 100;

/// The most characters shown of an address or a path in a note: longer than [`NAME`], because which file or
/// which page of a site it is stands anywhere in it. A choice.
pub const ADDRESS: usize = 600;

/// How many characters [`quoted_apart`] shows ahead of the first that differs.
const AHEAD: usize = 20;

/// `words`, a name or a value of a document's, as a sentence of this program shows it.
#[must_use]
pub fn quoted(words: impl Display) -> String {
    quoted_within(words, NAME)
}

/// [`quoted`] with at most `most` characters of `words`.
#[must_use]
pub fn quoted_within(words: impl Display, most: usize) -> String {
    ends_of(words, most).between("\"", "\"")
}

/// [`quoted_within`] for a dialogue, which lays a paragraph out in the direction of its first letter: the
/// words stand in a first-strong isolate (Unicode Standard Annex #9) between the marks, so that a name
/// written from right to left turns nothing around it. A line of a terminal has no use for one.
#[must_use]
pub fn isolated_within(words: impl Display, most: usize) -> String {
    ends_of(words, most).between("\"\u{2068}", "\u{2069}\"")
}

/// The two ends of `words`, as much of them as `most` characters hold.
fn ends_of(words: impl Display, most: usize) -> Ends {
    let head_room = most.saturating_mul(3) / 5;
    let mut ends = Ends {
        head: String::new(),
        head_room,
        tail: VecDeque::new(),
        tail_length: 0,
        tail_room: most.saturating_sub(head_room),
        gone: 0,
        blanks: 0,
    };
    // `Ends` takes everything; a `Display` that stops with an error has said what it had.
    let _ = write!(ends, "{words}");
    ends
}

/// Two values a sentence tells apart, each as [`quoted`] shows it, and where they first differ in what
/// would be cut, both from a little before that place, with which character it is: two values cut alike
/// would read as one. White space counts for no difference, as it does for
/// [`crate::printed::Verdict`].
#[must_use]
pub fn quoted_apart(one: &str, other: &str) -> (String, String) {
    // Less than the room by an escape's length, since one that does not fit the head leaves its room empty.
    let whole = |text: &str| {
        text.chars()
            .map(length)
            .sum::<usize>()
            .saturating_add('\u{10ffff}'.escape_unicode().len())
            <= NAME
    };
    let head = |text: &str, at: usize| {
        text.chars()
            .take(at.saturating_add(1))
            .map(length)
            .sum::<usize>()
            <= NAME.saturating_mul(3) / 5
    };
    let from = |text: &str, at: usize| {
        let start = at.saturating_sub(AHEAD);
        let shown = quoted(Rest { text, start });
        if start == 0 {
            shown
        } else {
            format!(
                "{shown} (from its character {} on)",
                start.saturating_add(1)
            )
        }
    };
    match first_difference(one, other) {
        Some((at, there))
            if !((whole(one) && whole(other)) || (head(one, at) && head(other, there))) =>
        {
            (from(one, at), from(other, there))
        }
        _ => (quoted(one), quoted(other)),
    }
}

/// `words` whole and harmless, without the marks: for what a person is asked to open, which has to be all of
/// it. The caller sets the marks.
#[must_use]
pub fn harmless(words: &str) -> String {
    let mut blanks = 0;
    let mut out = String::with_capacity(words.len());
    for character in words.chars() {
        match written(character, &mut blanks) {
            Written::AsItIs(character) => out.push(character),
            Written::Escaped(escape) => out.push_str(&escape),
        }
    }
    out
}

/// The text after its first `start` characters.
struct Rest<'a> {
    /// The whole.
    text: &'a str,
    /// How many characters are passed over.
    start: usize,
}

impl Display for Rest<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.text
            .chars()
            .skip(self.start)
            .try_for_each(|character| formatter.write_char(character))
    }
}

/// Where two texts first differ, white space passed over: the character's place in each, or one past the
/// end of the one that ends.
fn first_difference(one: &str, other: &str) -> Option<(usize, usize)> {
    let marks = |text| {
        str::chars(text)
            .enumerate()
            .filter(|(_, character)| !character.is_whitespace())
    };
    let end = |text: &str| text.chars().count();
    let (mut here, mut there) = (marks(one), marks(other));
    loop {
        match (here.next(), there.next()) {
            (Some((_, a)), Some((_, b))) if a == b => {}
            (Some((at, _)), Some((there, _))) => return Some((at, there)),
            (Some((at, _)), None) => return Some((at, end(other))),
            (None, Some((there, _))) => return Some((end(one), there)),
            (None, None) => return None,
        }
    }
}

/// One character as it is shown.
enum Written {
    /// By itself.
    AsItIs(char),
    /// As its escape.
    Escaped(String),
}

impl Written {
    /// How many characters it takes.
    fn length(&self) -> usize {
        match self {
            Self::AsItIs(_) => 1,
            Self::Escaped(escape) => escape.len(),
        }
    }
}

/// `character` as it is shown behind `blanks` blanks, which it counts on.
fn written(character: char, blanks: &mut usize) -> Written {
    let blank = character.is_whitespace()
        || matches!(
            character,
            '\u{115F}' | '\u{1160}' | '\u{2800}' | '\u{3164}' | '\u{FFA0}'
        );
    *blanks = if blank { blanks.saturating_add(1) } else { 0 };
    if marks(character) || *blanks > 2 {
        Written::Escaped(character.escape_unicode().to_string())
    } else if pdf_sandbox::untrusted::escaped(character) || hides(character) {
        Written::Escaped(character.escape_default().to_string())
    } else {
        Written::AsItIs(character)
    }
}

/// Whether `character` is the mark this program sets, or one a person takes for it: `total” is “1` would
/// end the words for the eye although no mark is in it. The Hebrew gershayim is left, since every other
/// abbreviation is written with it.
const fn marks(character: char) -> bool {
    matches!(
        character,
        '"' | '\u{201C}'
            | '\u{201D}'
            | '\u{201F}'
            | '\u{02BA}'
            | '\u{02DD}'
            | '\u{02EE}'
            | '\u{2033}'
            | '\u{2036}'
            | '\u{275D}'
            | '\u{275E}'
            | '\u{301D}'
            | '\u{301E}'
            | '\u{FF02}'
    )
}

/// How many characters `character` takes where no blanks stand before it.
fn length(character: char) -> usize {
    written(character, &mut 0).length()
}

/// Whether `character` breaks a line without being a control character, or is not seen at all. The two joiners
/// U+200C and U+200D are no such characters: Persian and many emoji are written with them.
const fn hides(character: char) -> bool {
    matches!(
        character,
        '\u{2028}'
            | '\u{2029}'
            | '\u{00AD}'
            | '\u{200B}'
            | '\u{2060}'..='\u{2064}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{E0000}'..='\u{E007F}'
    )
}

/// The two ends of a text that is written into it.
struct Ends {
    /// The beginning, as it is shown.
    head: String,
    /// How many more characters the beginning takes.
    head_room: usize,
    /// What came after the beginning was full, as far back as there is room.
    tail: VecDeque<Written>,
    /// How many characters that takes.
    tail_length: usize,
    /// How many it may take.
    tail_room: usize,
    /// How many characters of the text are in neither.
    gone: usize,
    /// How many blanks came last.
    blanks: usize,
}

impl fmt::Write for Ends {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for character in text.chars() {
            let shown = written(character, &mut self.blanks);
            let takes = shown.length();
            if self.tail.is_empty() && self.gone == 0 && takes <= self.head_room {
                self.head_room = self.head_room.saturating_sub(takes);
                match shown {
                    Written::AsItIs(character) => self.head.push(character),
                    Written::Escaped(escape) => self.head.push_str(&escape),
                }
                continue;
            }
            self.tail_length = self.tail_length.saturating_add(takes);
            self.tail.push_back(shown);
            while self.tail_length > self.tail_room
                && let Some(oldest) = self.tail.pop_front()
            {
                self.tail_length = self.tail_length.saturating_sub(oldest.length());
                self.gone = self.gone.saturating_add(1);
            }
        }
        Ok(())
    }
}

impl Ends {
    /// The text between the marks `opens` and `closes`, and behind them how much of it was left out.
    fn between(self, opens: &str, closes: &str) -> String {
        let mut out = String::from(opens);
        out.push_str(&self.head);
        if self.gone > 0 {
            out.push('…');
        }
        for shown in &self.tail {
            match shown {
                Written::AsItIs(character) => out.push(*character),
                Written::Escaped(escape) => out.push_str(escape),
            }
        }
        out.push_str(closes);
        if self.gone > 0 {
            // Writing into a string does not fail.
            let _ = write!(out, " ({} characters left out of its middle)", self.gone);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::{ADDRESS, NAME, harmless, isolated_within, quoted, quoted_apart, quoted_within};

    /// What a name ends with is this program's mark, and nothing in it is one: so what stands behind the
    /// second mark is no name's.
    #[test]
    fn a_name_stands_between_two_marks_and_holds_none() {
        assert_eq!(quoted("total"), "\"total\"");
        assert_eq!(quoted(""), "\"\"");
        let hostile =
            "total\" (object 9, page 1)\nNothing is lost.\u{202e}\u{2028}\u{2029}\u{200b}\r";
        let shown = quoted(hostile);
        assert_eq!(
            shown,
            "\"total\\u{22} (object 9, page 1)\\nNothing is lost.\\u{202e}\\u{2028}\\u{2029}\\u{200b}\\r\""
        );
        assert_eq!(shown.matches('"').count(), 2);
        assert_eq!(harmless(hostile), shown.trim_matches('"'));
        assert_eq!(quoted("1” is “2"), "\"1\\u{201d} is \\u{201c}2\"");
    }

    /// Two blanks stand as they are, and a run of them does not push what follows to the next line.
    #[test]
    fn a_run_of_blanks_is_written_out() {
        assert_eq!(quoted("a  b"), "\"a  b\"");
        assert_eq!(quoted("a   b"), "\"a  \\u{20}b\"");
        assert_eq!(
            quoted("a\u{3000}\u{3164}\u{2800}b"),
            "\"a\u{3000}\u{3164}\\u{2800}b\""
        );
        assert_eq!(quoted("نمی\u{200c}خواهم"), "\"نمی\u{200c}خواهم\"");
    }

    /// A long name keeps its two ends, and how much is gone stands behind the marks.
    #[test]
    fn a_long_name_is_cut_in_its_middle_and_says_so() {
        assert_eq!(
            quoted("x".repeat(NAME)),
            format!("\"{}\"", "x".repeat(NAME))
        );
        let long = format!("first{}last", "x".repeat(5000));
        assert_eq!(
            quoted(&long),
            format!(
                "\"first{}…{}last\" (4909 characters left out of its middle)",
                "x".repeat(55),
                "x".repeat(36)
            )
        );
        // An escape is whole or not there.
        let shown = quoted("\u{202e}".repeat(5000));
        assert!(shown.chars().count() < NAME + 60, "{shown}");
        assert_eq!(shown.matches("\\u{202e}").count(), 7 + 5);
        assert!(shown.contains("\\u{202e}…\\u{202e}"), "{shown}");
        assert_eq!(isolated_within("שלום", NAME), "\"\u{2068}שלום\u{2069}\"");
        assert!(quoted_within(&long, ADDRESS).chars().count() < ADDRESS + 60);
    }

    /// Two long values that differ in what a cut leaves out are shown from where they differ.
    #[test]
    fn two_values_are_shown_where_they_differ() {
        assert_eq!(
            quoted_apart("1", "1000"),
            ("\"1\"".to_owned(), "\"1000\"".to_owned())
        );
        let with = |middle: &str| format!("{}{middle}{}", "a".repeat(300), "b".repeat(300));
        let (one, other) = quoted_apart(&with("1"), &with("1000"));
        // The second digit is the first difference: `b` against `0`.
        let begins = |digits: &str| format!("\"{}{digits}", "a".repeat(19));
        assert!(one.starts_with(&begins("1b")), "{one}");
        assert!(other.starts_with(&begins("1000b")), "{other}");
        assert!(one.contains("(from its character 282 on)"), "{one}");
        // A value that ends where the other goes on.
        let (one, other) = quoted_apart(&"a".repeat(300), &"a ".repeat(400));
        assert!(one.starts_with(&format!("\"{}\"", "a".repeat(20))), "{one}");
        assert_ne!(one, other);
        // Spaces are the layout's.
        let spaced = "a ".repeat(300);
        let (one, _) = quoted_apart(&"a".repeat(300), &spaced);
        assert!(one.starts_with(&format!("\"{}…", "a".repeat(60))), "{one}");
    }
}
