//! A list of passwords, tried on a document that asks for one (`doc/questions/A2797`, ADR 10238).
//!
//! A person converting many files holds a few passwords and not which file each belongs to. The list
//! is text, one password a line, read from a file or from standard input: a password on a command
//! line stands in every process listing and shell history.
//!
//! **What a line is.** UTF-8, ended by a line feed or by a carriage return and a line feed, the last
//! one's ending optional; a byte order mark before the first line is dropped, since the text editors
//! that write one show none. Nothing else is taken off or read into it: a space at either end and a
//! `#` in front are characters of the password. Each revision prepares the text its own way (ISO
//! 32000-2 §7.6.4.3.2 step (a) and §7.6.4.1), which is `pdf-syntax`'s.
//!
//! **A password is named by its line's number**, from 1, which is where a person finds it. An empty
//! line is counted and holds the empty password, which §7.6.4.1 has tried before any other, so it
//! is not tried again. The report says the number and never the password.

use pdf_syntax::Secret;

/// The most lines a list may hold.
///
/// **The bound is on time.** At revision 6 one try is two runs of §7.6.4.3.4's Algorithm 2.B, four
/// milliseconds for a short password and ten for one of 127 bytes, so a file that a full list does
/// not open costs four to ten seconds, once (ADR 10238 has the measurement). A list past this is
/// refused before a file is opened.
pub const MOST_PASSWORDS: usize = 1000;

/// The longest password read, in bytes of UTF-8.
///
/// ISO 32000-2 §7.6.4.1 reads no more than 127 bytes of a password `SASLprep` has prepared, and
/// that profile maps some characters to nothing, so a longer line can be a password; one past this
/// is a list that is not one.
pub const MOST_PASSWORD_BYTES: usize = 1024;

/// The most bytes a list may be: every line at its longest, with its ending, and the mark.
pub const MOST_LIST_BYTES: usize =
    MOST_PASSWORDS * (MOST_PASSWORD_BYTES + 2) + BYTE_ORDER_MARK.len();

/// U+FEFF in UTF-8.
const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";

/// The passwords of one list, each at its line's place.
///
/// Its [`std::fmt::Debug`] is [`Secret`]'s, which says no character of any of them.
#[derive(Debug)]
pub struct PasswordList {
    /// Line 1 first; an empty line is an empty secret.
    lines: Vec<Secret>,
}

/// Why a list was not read. No sentence holds a character of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BadPasswordList {
    /// More lines than are tried.
    #[error("it holds more than {MOST_PASSWORDS} lines, which is the most that are tried")]
    TooManyLines,
    /// A line longer than a password is read.
    #[error("line {line} is longer than {MOST_PASSWORD_BYTES} bytes, the longest password read")]
    LineTooLong {
        /// Its number, from 1.
        line: usize,
    },
    /// A line that is not UTF-8.
    #[error("line {line} is not UTF-8 text")]
    NotUtf8 {
        /// Its number, from 1.
        line: usize,
    },
    /// No line holds a password.
    #[error("it holds no password")]
    Empty,
}

impl PasswordList {
    /// Reads a list from the bytes of its file, which are overwritten before they are let go.
    ///
    /// # Errors
    ///
    /// [`BadPasswordList`]: the whole list is refused, since a password left out in silence is a file
    /// that stays shut for no reason anybody is told.
    pub fn read(mut bytes: Vec<u8>) -> Result<Self, BadPasswordList> {
        let read = Self::lines_of(&bytes);
        bytes.fill(0);
        // As `Secret`'s own drop: opaque to the optimiser, so the write is made.
        std::hint::black_box(&bytes);
        read
    }

    fn lines_of(bytes: &[u8]) -> Result<Self, BadPasswordList> {
        let text = bytes.strip_prefix(BYTE_ORDER_MARK).unwrap_or(bytes);
        let text = text.strip_suffix(b"\n").unwrap_or(text);
        let mut lines = Vec::new();
        for (at, line) in text.split(|byte| *byte == b'\n').enumerate() {
            if at >= MOST_PASSWORDS {
                return Err(BadPasswordList::TooManyLines);
            }
            let number = at.saturating_add(1);
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.len() > MOST_PASSWORD_BYTES {
                return Err(BadPasswordList::LineTooLong { line: number });
            }
            let line =
                std::str::from_utf8(line).map_err(|_| BadPasswordList::NotUtf8 { line: number })?;
            lines.push(Secret::from(line.to_owned()));
        }
        if lines.iter().all(Secret::is_empty) {
            return Err(BadPasswordList::Empty);
        }
        Ok(Self { lines })
    }

    /// How many passwords it holds, which its empty lines do not.
    #[must_use]
    pub fn passwords(&self) -> usize {
        self.lines.iter().filter(|line| !line.is_empty()).count()
    }

    /// Every line, for the one call that tries them.
    pub(crate) fn lines(&self) -> &[Secret] {
        &self.lines
    }
}

#[cfg(test)]
mod tests {
    use super::{BadPasswordList, MOST_LIST_BYTES, MOST_PASSWORD_BYTES, MOST_PASSWORDS};
    use super::{PasswordList, Secret};

    /// The lines read, revealed.
    fn lines(bytes: &[u8]) -> Result<Vec<String>, BadPasswordList> {
        PasswordList::read(bytes.to_vec()).map(|list| {
            list.lines()
                .iter()
                .map(Secret::reveal)
                .map(str::to_owned)
                .collect()
        })
    }

    #[test]
    fn a_line_is_a_password_whole_and_keeps_its_number() {
        assert_eq!(
            lines("\u{feff}first\r\n\n# not a comment\n spaced \nöffne".as_bytes()),
            Ok(vec![
                "first".to_owned(),
                String::new(),
                "# not a comment".to_owned(),
                " spaced ".to_owned(),
                "öffne".to_owned(),
            ])
        );
        let list = PasswordList::read(b"one\n\ntwo\n".to_vec()).expect("a list");
        assert_eq!(
            list.lines().len(),
            3,
            "the last line's ending opens no line"
        );
        assert_eq!(list.passwords(), 2, "an empty line holds no password");
    }

    #[test]
    fn a_list_over_a_bound_is_refused_whole_and_by_its_line() {
        let full = "p\n".repeat(MOST_PASSWORDS);
        assert_eq!(
            lines(full.as_bytes()).map(|lines| lines.len()),
            Ok(MOST_PASSWORDS)
        );
        assert_eq!(
            lines(format!("{full}p").as_bytes()),
            Err(BadPasswordList::TooManyLines)
        );
        let longest = "p".repeat(MOST_PASSWORD_BYTES);
        assert!(lines(longest.as_bytes()).is_ok());
        assert_eq!(
            lines(format!("a\n{longest}p\n").as_bytes()),
            Err(BadPasswordList::LineTooLong { line: 2 })
        );
        assert_eq!(
            lines(b"a\nb\n\xff\n"),
            Err(BadPasswordList::NotUtf8 { line: 3 })
        );
        for nothing in [&b""[..], b"\n", b"\r\n\r\n", b"\xEF\xBB\xBF"] {
            assert_eq!(lines(nothing), Err(BadPasswordList::Empty));
        }
        let largest = format!(
            "\u{feff}{}",
            format!("{longest}\r\n").repeat(MOST_PASSWORDS)
        );
        assert_eq!(largest.len(), MOST_LIST_BYTES);
        assert!(lines(largest.as_bytes()).is_ok());
    }

    #[test]
    fn neither_a_list_nor_its_refusal_says_a_password() {
        let list = PasswordList::read(b"open sesame\n".to_vec()).expect("a list");
        assert!(!format!("{list:?}").contains("sesame"));
        let refused = PasswordList::read(b"open sesame \xff\n".to_vec()).expect_err("not UTF-8");
        assert!(!format!("{refused} {refused:?}").contains("sesame"));
    }
}
