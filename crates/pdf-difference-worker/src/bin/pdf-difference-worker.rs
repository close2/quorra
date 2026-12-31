//! The locked process that compares a signed file with what was signed.
//!
//! Not meant to be run by hand: `pdf_difference_worker::Comparison` starts it, it locks itself up
//! before it reads anything, and answers over its standard input and output. Run without a parent it
//! waits for a document that never arrives.

#![forbid(unsafe_code)]

fn main() -> std::process::ExitCode {
    if let Err(error) = inherited_descriptors::keep_only_the_standard_descriptors() {
        return failed(&error);
    }
    match pdf_difference_worker::serve() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => failed(&error),
    }
}

/// Says why on standard error, which is a pipe the host reads and the one channel left.
#[expect(
    clippy::print_stderr,
    reason = "a locked worker's own failure, outside any answer"
)]
fn failed(error: &std::io::Error) -> std::process::ExitCode {
    eprintln!("{}: {error}", pdf_difference_worker::WORKER_PROGRAM);
    std::process::ExitCode::FAILURE
}
