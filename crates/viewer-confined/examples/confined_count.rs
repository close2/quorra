//! The confined worker's serving loop in a process that is not confined, so that callgrind can count
//! what each answer executes: the worker's half of the confined path's gate
//! (`crates/viewer-ui/tests/confined_path.rs`, ADR 10427).
//!
//! ```text
//! valgrind --tool=callgrind --separate-threads=yes --dump-before='*an_answer_is_written*' \
//!     target/release/examples/confined_count
//! ```
//!
//! Not run by hand: a host starts it as its worker (`PDF_VIEW_WORKER`) and speaks to it over the
//! pipe it speaks to [`viewer_confined::WORKER_PROGRAM`] over, so what is counted is the answers to a
//! real host's frames.
//!
//! **Why not the worker itself.** The worker confines itself before it reads anything, and under
//! valgrind that fails: valgrind answers none of Landlock's system calls, and it keeps descriptors
//! of its own past the `RLIMIT_NOFILE` the worker lowers to. A shipped worker that could be told to
//! skip its confinement would be a worse program, so this is another one, whose greeting says that it
//! is not confined.
//!
//! **What the count leaves out** is therefore the confinement — applying it, and what the kernel's
//! filter costs each system call — and what the C library does. It holds the decoding of each frame,
//! the document, the interpreter, the encoding of each answer and the threads beside them. Every
//! thread's cost is in a profile of its own, and each answer ends a part of it.

#![forbid(unsafe_code)]

use std::io::Write;

/// The worker's output, which marks the end of every answer for callgrind.
struct Marked<W>(W);

impl<W: Write> Write for Marked<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.write(bytes)
    }

    /// The loop flushes once an answer, and once for its greeting.
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()?;
        an_answer_is_written();
        Ok(())
    }
}

/// Where callgrind writes down what it has counted so far and begins again.
///
/// **Never inlined and never empty**, because callgrind finds it by its name, and a call to a
/// function that does nothing is a call the optimiser removes.
#[inline(never)]
fn an_answer_is_written() {
    std::hint::black_box(());
}

fn main() -> std::process::ExitCode {
    match viewer_confined::serve_unconfined(&mut Marked(std::io::stdout().lock())) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("confined_count: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
