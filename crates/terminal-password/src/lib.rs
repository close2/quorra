//! How a command of this suite is given a password (ADRs 11063, 11374).
//!
//! Three ways, the same in each: a person at a terminal is asked ([`ask`]), a script hands over a
//! descriptor ([`from_descriptor`]) or a file ([`from_file`]). There is no fourth: an argument and a
//! variable of the environment can be read by others on the machine, and a shell keeps what was typed.
//!
//! What a person types is not shown, not even as dots, whose number is a help to whoever looks on. It
//! goes from the terminal into a [`Secret`] a byte at a time; on Unix no buffer of the standard library
//! is between, and on Windows its own one is, which holds the last key.
//!
//! # A terminal is given back as it was
//!
//! While the question stands the terminal shows nothing and hands over every key, Ctrl+C too, which
//! would otherwise end the program and leave a terminal that shows nothing. The program reads it as
//! what it is, *no*, and [`ask`] answers `None`.

#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::io::{IsTerminal as _, Read as _, Write as _};
use std::path::Path;

use pdf_syntax::Secret;

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix::Quiet;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::Quiet;

/// How often somebody is asked for one password before the program gives up.
///
/// ISO 32000-2 §7.6.4.1 says that an interactive processor should ask and no number; three is what the
/// windows ask (`viewer_host::password::ATTEMPTS`) and what a login does.
pub const ATTEMPTS: u8 = 3;

/// The most bytes that are read of a password handed over. The standard reads 127 of a prepared one,
/// and the preparation drops some characters, so a longer line can still be a password.
const MOST_BYTES: usize = 4096;

/// Whether there is a person to ask: both what they type and what they read is a terminal.
#[must_use]
pub fn somebody_is_there() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

/// Asks `question` on standard error and answers what was typed; `None` where the person pressed
/// Ctrl+C or Ctrl+D instead.
///
/// # Errors
///
/// The terminal's own; where standard input is none, that it cannot be made quiet, and nothing is read.
pub fn ask(question: &str) -> std::io::Result<Option<Secret>> {
    let mut quiet = Quiet::new()?;
    let mut out = std::io::stderr();
    write!(out, "{question}")?;
    out.flush()?;
    let typed = typed(|| quiet.next());
    drop(quiet);
    // The Enter that was not shown.
    writeln!(out)?;
    typed
}

/// Reads one line, key by key, from a terminal that hands over every one.
fn typed(mut next: impl FnMut() -> std::io::Result<Option<u8>>) -> std::io::Result<Option<Secret>> {
    let mut secret = Secret::new();
    let (mut held, mut length) = ([0_u8; 4], 0_usize);
    while let Some(byte) = next()? {
        match byte {
            b'\r' | b'\n' => return Ok(Some(secret)),
            // Ctrl+C and Ctrl+D.
            0x03 | 0x04 => return Ok(None),
            // Backspace, by the two bytes terminals send for it.
            0x08 | 0x7F => {
                secret.backspace();
            }
            // Ctrl+U, which clears a line at every other prompt.
            0x15 => secret = Secret::new(),
            // An arrow or another key that is no sign, which sends a run: its bytes are no password.
            0x1B => skip_a_key(&mut next)?,
            0x00..=0x1F => {}
            _ => {
                if byte.is_ascii() || byte >= 0xC0 {
                    length = 0;
                }
                if let Some(place) = held.get_mut(length) {
                    *place = byte;
                    length = length.saturating_add(1);
                }
                if let Some(sign) = held
                    .get(..length)
                    .and_then(|bytes| std::str::from_utf8(bytes).ok())
                {
                    secret.push_str(sign);
                    length = 0;
                }
            }
        }
    }
    // The input ended in the middle of the question.
    Ok(None)
}

/// Reads the rest of a run that Escape began: `[` or `O`, figures, and the letter that ends it.
fn skip_a_key(next: &mut impl FnMut() -> std::io::Result<Option<u8>>) -> std::io::Result<()> {
    if !matches!(next()?, Some(b'[' | b'O')) {
        return Ok(());
    }
    while let Some(byte) = next()? {
        if (0x40..=0x7E).contains(&byte) {
            break;
        }
    }
    Ok(())
}

/// The first line of `reader`, without its ending.
///
/// # Errors
///
/// The reading's own; a line that is no UTF-8, whose place is not named, since it is a fact about the
/// secret; and one longer than any password is.
fn first_line(reader: impl std::io::Read) -> std::io::Result<Secret> {
    let invalid = |why: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, why.to_owned());
    // Whole from the start, so that growing leaves no copy behind.
    let mut bytes = Vec::with_capacity(MOST_BYTES + 1);
    let mut limited = reader.take((MOST_BYTES as u64).saturating_add(1));
    let mut byte = [0_u8; 1];
    let read = loop {
        match limited.read(&mut byte) {
            Ok(0) => break Ok(()),
            Ok(_) if byte == *b"\n" => break Ok(()),
            Ok(_) => bytes.extend_from_slice(&byte),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => break Err(error),
        }
    };
    let line = bytes.strip_suffix(b"\r").unwrap_or(&bytes);
    // The mark some editors put before a text, which they show nobody.
    let line = line.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(line);
    let secret = if line.len() > MOST_BYTES {
        Err(invalid("its first line is longer than any password"))
    } else {
        std::str::from_utf8(line)
            .map(|text| {
                let mut secret = Secret::new();
                secret.push_str(text);
                secret
            })
            .map_err(|_| invalid("its first line is no text in UTF-8"))
    };
    bytes.fill(0);
    std::hint::black_box(&bytes);
    read?;
    secret
}

/// The first line of the descriptor `number`, which a script left open for this program.
///
/// # Errors
///
/// The opening's and the reading's own. A system that names no descriptors as files has none.
pub fn from_descriptor(number: u32) -> std::io::Result<Secret> {
    first_line(std::fs::File::open(format!("/dev/fd/{number}"))?)
}

/// The first line of `bytes`, which are a file's that somebody else read. They are wiped.
///
/// # Errors
///
/// That the line is no password.
pub fn from_bytes(mut bytes: Vec<u8>) -> std::io::Result<Secret> {
    let secret = first_line(&bytes[..]);
    bytes.fill(0);
    std::hint::black_box(&bytes);
    secret
}

/// The first line of the file at `path`.
///
/// # Errors
///
/// The opening's and the reading's own, and that the line is no password.
pub fn from_file(path: &Path) -> std::io::Result<Secret> {
    first_line(std::fs::File::open(path)?)
}

/// The flags that hand a password over, taken out of `arguments`: the password they name, `None` where
/// there is neither. `--password-fd 3` and `--password-fd=3` are the same, as in every command of the
/// suite.
///
/// # Errors
///
/// A sentence for the person who wrote them: both at once, a flag without its value, a descriptor or a
/// file that cannot be read, and `--password` itself, which there is none of.
pub fn taken_from(arguments: &mut Vec<OsString>) -> Result<Option<Secret>, String> {
    let mut found: Option<Secret> = None;
    let mut kept = Vec::with_capacity(arguments.len());
    let mut left = std::mem::take(arguments).into_iter();
    while let Some(argument) = left.next() {
        let written = argument.to_str().unwrap_or_default();
        let (flag, value) = written
            .split_once('=')
            .map_or((written, None), |(flag, value)| (flag, Some(value)));
        match flag {
            "--password" => {
                return Err(
                    "there is no --password, because others on this machine can read a \
                            command's words; use --password-file <file> or --password-fd <n>"
                        .to_owned(),
                );
            }
            "--password-fd" | "--password-file" => {}
            _ => {
                kept.push(argument);
                continue;
            }
        }
        if found.is_some() {
            return Err(
                "--password-fd and --password-file are given once, and not both".to_owned(),
            );
        }
        let flag = flag.to_owned();
        let value = value
            .map(OsString::from)
            .or_else(|| left.next())
            .ok_or_else(|| format!("{flag} needs a value"))?;
        let read = if flag == "--password-file" {
            from_file(Path::new(&value))
        } else {
            let number = value
                .to_str()
                .and_then(|number| number.parse().ok())
                .ok_or_else(|| format!("{flag} wants the number of a descriptor"))?;
            from_descriptor(number)
        };
        found = Some(read.map_err(|error| {
            format!(
                "{flag} {}: cannot be read ({error})",
                value.to_string_lossy()
            )
        })?);
    }
    *arguments = kept;
    Ok(found)
}

/// What `open` makes of a document, with the password that opened it: the one `given`, or none, or the
/// one a person at the terminal types. They are asked only where `open` says that one is `needed` and
/// none was given, [`ATTEMPTS`] times at most.
///
/// # Errors
///
/// What `open` answered last.
pub fn that_opens<T, E>(
    given: Option<Secret>,
    question: &str,
    needed: impl Fn(&E) -> bool,
    mut open: impl FnMut(Option<&Secret>) -> Result<T, E>,
) -> Result<(T, Option<Secret>), E> {
    let mut last = match open(given.as_ref()) {
        Ok(opened) => return Ok((opened, given)),
        Err(error) => error,
    };
    if given.is_some() || !needed(&last) || !somebody_is_there() {
        return Err(last);
    }
    for attempt in 0..ATTEMPTS {
        if attempt > 0 {
            // A terminal that takes no sentence takes no question either, and that ends the loop.
            let _unsaid = writeln!(std::io::stderr(), "This password does not open it.");
        }
        let Ok(Some(typed)) = ask(question) else {
            break;
        };
        match open(Some(&typed)) {
            Ok(opened) => return Ok((opened, Some(typed))),
            Err(error) => last = error,
        }
        if !needed(&last) {
            break;
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(keys: &[u8]) -> Option<String> {
        let mut keys = keys.iter().copied();
        typed(|| Ok(keys.next()))
            .expect("read")
            .map(|secret| secret.reveal().to_owned())
    }

    /// Enter ends it, and the keys that correct a line do what they do at every other prompt.
    #[test]
    fn a_line_is_typed_and_corrected() {
        assert_eq!(keys(b"lantern\rmore").as_deref(), Some("lantern"));
        assert_eq!(
            keys("Stra\u{df}x\x7Fe\n".as_bytes()).as_deref(),
            Some("Stra\u{df}e")
        );
        assert_eq!(keys(b"wrong\x15right\r").as_deref(), Some("right"));
        assert_eq!(
            keys(b"a\x1B[D\x1B[1;5Cb\x1BOA\x01c\r").as_deref(),
            Some("abc")
        );
        assert_eq!(keys(b"\r").as_deref(), Some(""));
    }

    /// Ctrl+C, Ctrl+D and the end of the input are no password, and not an empty one.
    #[test]
    fn going_away_is_no_password() {
        for gone in [&b"lant\x03ern\r"[..], b"\x04", b"lantern"] {
            assert_eq!(keys(gone), None);
        }
    }

    /// One line, whatever system ended it; the rest of the file is not read, and what is no password
    /// is refused without a word of it.
    #[test]
    fn a_file_holds_one_line() {
        let line = |bytes: &[u8]| first_line(bytes).map(|secret| secret.reveal().to_owned());
        for bytes in [
            &b"lantern"[..],
            b"lantern\nmore",
            b"lantern\r\n",
            b"\xEF\xBB\xBFlantern\n",
        ] {
            assert_eq!(line(bytes).expect("read"), "lantern");
        }
        assert_eq!(line(b" # a b \n").expect("read"), " # a b ");
        for refused in [&b"lant\xFFern\n"[..], &[b'a'; MOST_BYTES + 1]] {
            let error = line(refused).expect_err("no password").to_string();
            assert!(!error.contains("lant") && !error.contains("aaa"), "{error}");
        }
        assert!(line(&[b'a'; MOST_BYTES]).is_ok());
    }
}
