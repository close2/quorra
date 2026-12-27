//! What a confined worker says on its standard error: read to its end on a thread of its own,
//! shown escaped, and its tail kept for the sentence that reports how the worker ended.
//!
//! Here rather than in `confined-transport`, which starts every worker but this crate's own,
//! because that crate is built on this one: both starters listen through this, so there is one
//! escape for every worker's words (ADR 4040) and one bound on what is kept of them (ADR 9736).
//!
//! # Why the host keeps them at all
//!
//! **A worker that is killed cannot report why**, and the two ways it is killed are the two that
//! most have to be explained: the seccomp filter, which is a signal number the host can name, and
//! the address-space ceiling, which is not. `RLIMIT_AS` makes an allocation fail; the standard
//! library prints one line and aborts; the host sees `SIGABRT` and has no way to tell that from
//! any other abort. The line is the diagnosis.
//!
//! # Why a pipe and never the inherited descriptor
//!
//! - `RLIMIT_FSIZE` is 0 in the confinement, so where the host's own standard error is a *file* —
//!   every logged deployment — a worker's first write to it raises `SIGXFSZ` and kills it before a
//!   character is printed. Measured (ADR 0597): the same document and the same worker give `killed
//!   by signal 6` and the allocation message through a pipe, and `killed by signal 25` and silence
//!   into a file.
//! - Where it is a terminal, the descriptor is open for reading as well: a confined worker that may
//!   call `read` could read what the person types there.
//! - And whatever the worker writes would reach the terminal as it was written, escape sequences
//!   among it.
//!
//! Everything read here is still written on to this process's own standard error, so an operator
//! watching a terminal sees what the worker said, up to `MOST_SHOWN`: a worker may write for as
//! long as it lives, and this process's standard error may be a log on somebody's disk.

use std::io::Read;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

/// How much of what one worker says is written on, in bytes as they are shown.
///
/// A choice: a mebibyte is hours of an honest worker's diagnostics, and no log is lost to it.
const MOST_SHOWN: usize = 1 << 20;

/// A worker's standard error being read, and what is kept of it.
#[derive(Debug)]
pub struct LastWords {
    said: Arc<Tail>,
    listener: JoinHandle<()>,
}

impl LastWords {
    /// Starts reading `stderr`, the pipe `program` was started with, on a thread of its own.
    ///
    /// A thread because the alternative is a deadlock: a host that read the worker's words only
    /// once it had stopped would leave them in the pipe, and a worker blocked writing to a full
    /// pipe never answers what the host is blocked reading.
    ///
    /// `None` where no thread could be started, which is said on this process's standard error: the
    /// host keeps its worker, and what it loses is the worker's own words.
    #[must_use]
    pub fn listen(program: &str, stderr: impl Read + Send + 'static) -> Option<Self> {
        let said = Arc::new(Tail::default());
        let heard = Arc::clone(&said);
        let named = program.to_owned();
        match std::thread::Builder::new()
            .name(format!("{program} diagnostics"))
            .spawn(move || read_to_the_end(&named, stderr, &heard, &mut std::io::stderr()))
        {
            Ok(listener) => Some(Self { said, listener }),
            Err(error) => {
                eprintln!("{program}: its diagnostics will not be collected: {error}");
                None
            }
        }
    }

    /// The tail of what the worker said, as one line, or `None` where it said nothing.
    ///
    /// **Called once the worker has been waited for.** Its end of the pipe closes with it, so the
    /// thread has ended or is about to, and joining it is what makes the tail whole: a word written
    /// on the way out is still in the pipe while the process is dying.
    #[must_use]
    pub fn take(self) -> Option<String> {
        // The thread's own panic would have been printed by the panic hook; what it had kept by
        // then is still what the worker said.
        let _ = self.listener.join();
        self.said.take()
    }
}

/// The end of what was said, bounded so that a chatty worker cannot cost the host memory.
#[derive(Debug, Default)]
struct Tail(Mutex<String>);

impl Tail {
    /// How much is kept, in bytes.
    ///
    /// The interesting message is one line and libstd's allocation failure is two. Four kilobytes
    /// is far past both and is a bound rather than a budget: what a host prints to a person is a
    /// sentence, not a log.
    const KEPT: usize = 4096;

    /// Adds what the worker just said, keeping the end of it.
    fn push(&self, said: &str) {
        let mut tail = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        tail.push_str(said);
        if tail.len() > Self::KEPT {
            // On a character boundary, because the tail is a `String` and half a code point is
            // not one. `drain` on a range that splits one would panic.
            let wanted = tail.len().saturating_sub(Self::KEPT);
            let cut = tail
                .char_indices()
                .find(|(index, _)| *index >= wanted)
                .map_or(tail.len(), |(index, _)| index);
            drop(tail.drain(..cut));
        }
    }

    /// What was said, as one line, or `None` where the worker said nothing.
    ///
    /// Newlines become `; ` because this is appended to a sentence a host prints, and a diagnosis
    /// that arrives as three lines in the middle of one is harder to read than the same words in
    /// a row.
    fn take(&self) -> Option<String> {
        let mut tail = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let said = std::mem::take(&mut *tail);
        let joined = said
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("; ");
        (!joined.is_empty()).then_some(joined)
    }
}

/// Reads the standard error of `program` to its end, writing the first [`MOST_SHOWN`] bytes of it on
/// to `shown_on` and keeping the tail.
///
/// Past them it is still read, because a worker blocked writing to a full pipe never answers, and
/// because what a worker says last is why it ended.
fn read_to_the_end(
    program: &str,
    mut stderr: impl Read,
    said: &Tail,
    shown_on: &mut impl std::io::Write,
) {
    let mut buffer = [0u8; 4096];
    let mut left = Some(MOST_SHOWN);
    loop {
        match stderr.read(&mut buffer) {
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Ok(0) | Err(_) => break,
            Ok(read) => {
                let Some(chunk) = buffer.get(..read) else {
                    break;
                };
                // The operator's, but escaped, because the worker chose these bytes and a terminal
                // obeys an escape sequence (ADR 4040). A failed write to this process's own
                // standard error has nowhere better to be said.
                let shown = crate::untrusted::lines(chunk);
                if let Some(room) = left {
                    left = room.checked_sub(shown.len());
                    let _ = if left.is_some() {
                        shown_on.write_all(shown.as_bytes())
                    } else {
                        writeln!(
                            shown_on,
                            "\n{program}: it has said {MOST_SHOWN} bytes, and nothing more of \
                             what it says is shown"
                        )
                    };
                }
                said.push(&shown);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Tail;

    /// A worker that writes an OSC 52 (the clipboard) and a right-to-left override to its standard
    /// error leaves last words with neither in them, only their escapes. A real child, so that what
    /// is tested is what is read from a pipe.
    #[cfg(unix)]
    #[test]
    fn a_dying_worker_s_escape_sequences_reach_its_last_words_escaped() {
        let mut child = std::process::Command::new("sh")
            .args([
                "-c",
                r"printf '\033]52;c;aGk=\007dying \342\200\256here\n' >&2",
            ])
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("sh runs");
        let stderr = child.stderr.take().expect("piped");
        let words = super::LastWords::listen("sh", stderr).expect("a thread starts");
        child.wait().expect("sh ends");
        let kept = words.take().expect("the worker said something");
        assert!(
            !kept.chars().any(crate::untrusted::escaped),
            "no control or bidi character in {kept:?}"
        );
        assert_eq!(kept, r"\u{1b}]52;c;aGk=\u{7}dying \u{202e}here");
    }

    /// Review 3208's B08. A worker writes without end, a line at a time, and then why it stops. What
    /// is written on is bounded and says that it is, once; all of it is read; and its last words are
    /// still its last.
    #[test]
    fn a_worker_that_never_stops_talking_is_shown_so_much_of_it() {
        use std::io::Read as _;

        let lines = b"a line that says nothing new\n".iter().copied().cycle();
        let talk: Vec<u8> = lines.take(8 * super::MOST_SHOWN).collect();
        let mut pipe = talk.chain(&b"\nmemory allocation failed\n"[..]);
        let words = Tail::default();
        let mut shown = Vec::new();
        super::read_to_the_end("a worker", &mut pipe, &words, &mut shown);
        assert!(shown.len() > super::MOST_SHOWN / 2, "{}", shown.len());
        assert!(shown.len() < super::MOST_SHOWN + 200, "{}", shown.len());
        let shown = String::from_utf8(shown).expect("text");
        assert_eq!(shown.matches("nothing more of what it says").count(), 1);
        let mut left = Vec::new();
        pipe.read_to_end(&mut left).expect("a buffer reads");
        assert!(left.is_empty(), "the pipe is drained");
        let last = words.take().expect("said");
        assert!(last.ends_with("memory allocation failed"), "{last}");
    }

    #[test]
    fn a_tail_is_kept_and_joined_into_one_sentence() {
        let words = Tail::default();
        words.push("first line\n");
        words.push("second line\n");
        assert_eq!(words.take().as_deref(), Some("first line; second line"));
        assert_eq!(words.take(), None);
    }

    /// A chatty worker cannot cost the host memory, and the cut lands on a character boundary.
    #[test]
    fn a_chatty_worker_costs_a_bounded_tail() {
        let words = Tail::default();
        for _ in 0..100 {
            words.push(&"é".repeat(100));
        }
        let kept = words.take().expect("something was said");
        assert!(kept.len() <= Tail::KEPT + 200, "{}", kept.len());
        assert!(kept.chars().all(|character| character == 'é'));
    }
}
