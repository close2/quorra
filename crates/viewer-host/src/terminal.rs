//! What a window's program prints: every line through one function that makes it harmless.
//!
//! A line may carry a document's words — a title, a field's name, a URI, a script's console — or a
//! confined worker's, and the terminal it reaches obeys what it is sent: OSC 52 writes the clipboard,
//! and a bidirectional override reorders the words around it. No program can be sure which of its
//! lines carry such words, since an error's text or a file's name does, so **none is printed
//! another way**: [`say!`](crate::say), [`trace_line!`](crate::trace_line) and [`tell!`](crate::tell) are
//! the programs' `eprintln!` and `println!`, and `tests/every_line_is_escaped.rs` reads their sources for one that is not (ADR
//! 10443). A program's own words pass through unchanged, because they hold nothing that is escaped.

use std::fmt::{Arguments, Write as _};

use crate::untrusted::{SENTENCE_BYTES, said};

/// `line` as a terminal, a title or a status line is given it: on one line, with every
/// [`escaped`](crate::untrusted::escaped) character written as its escape, and at most
/// [`SENTENCE_BYTES`] long.
#[must_use]
pub fn line(line: Arguments<'_>) -> String {
    let mut text = String::new();
    // Writing to a `String` cannot fail, and a `Display` that says it failed has written what it had.
    let _ = text.write_fmt(line);
    said(&text, SENTENCE_BYTES)
}

/// [`line()`] for a title, in the words of a window ([`crate::plain`]).
#[must_use]
pub fn title(line: Arguments<'_>) -> String {
    said(&crate::plain::plain(&line.to_string()), SENTENCE_BYTES)
}

/// [`line()`], kept for *Notices* on its way to the terminal ([`message_line::kept`](crate::message_line::kept)),
/// where it stands in the words of a window ([`crate::plain`]).
#[must_use]
pub fn kept_line(line: Arguments<'_>) -> String {
    let text = line.to_string();
    crate::message_line::kept::printed(&text);
    said(&text, SENTENCE_BYTES)
}

/// Prints one line on standard output and keeps it nowhere: a line of a trace, which is about the program
/// and tells a person who reads nothing of it, or a sentence *Notices* has in a shape of its own
/// ([`message_line::told`](crate::message_line::told)).
#[macro_export]
macro_rules! trace_line {
    ($($line:tt)*) => {
        ::std::println!("{}", $crate::terminal::line(::std::format_args!($($line)*)))
    };
}

/// Prints one line on standard error, as [`terminal::line`](crate::terminal::line) gives it, and keeps
/// it for *Notices* ([`message_line::kept`](crate::message_line::kept)).
#[macro_export]
macro_rules! say {
    ($($line:tt)*) => {
        ::std::eprintln!(
            "{}",
            $crate::terminal::kept_line(::std::format_args!($($line)*))
        )
    };
}

/// Prints one line on standard output, as [`terminal::line`](crate::terminal::line) gives it, and keeps
/// it for *Notices* ([`message_line::kept`](crate::message_line::kept)).
#[macro_export]
macro_rules! tell {
    ($($line:tt)*) => {
        ::std::println!(
            "{}",
            $crate::terminal::kept_line(::std::format_args!($($line)*))
        )
    };
}

#[cfg(test)]
mod tests {
    use super::line;

    /// What a hostile title would do to a terminal is written out, and the rest is as it was.
    #[test]
    fn a_line_holds_nothing_a_terminal_obeys() {
        let title = "\u{1b}]52;c;aGk=\u{7}\u{202e}x\ny";
        assert_eq!(
            line(format_args!("note: {title} — page 1")),
            r"note: \u{1b}]52;c;aGk=\u{7}\u{202e}x\ny — page 1"
        );
    }
}
