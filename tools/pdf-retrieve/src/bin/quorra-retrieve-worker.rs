//! The confined half of `quorra-retrieve`: every question's parse, with no filesystem and no network
//! (ADRs 7597, 7629, `CLAUDE.md` principle 3).
//!
//! The whole of the worker's life: close what it inherited, confine itself, say so, read one
//! question, and answer it with the JSON or the sentence that says why there is none. It opens
//! nothing, connects to nothing, and starts nothing; the document is the descriptor or the bytes
//! its broker sent.
//!
//! # Order
//!
//! The descriptors it inherited past the standard three are closed first, then the lockdown,
//! both before a byte of the question is read: a worker that read its question and *then*
//! confined itself would already have done everything a subverted parser needs to do nothing
//! about (`pdf-vfs`'s and `quorra-transform`'s workers state it the same way).
//!
//! # The system calls this worker needs beyond the interpreter's, and there are none
//!
//! [`pdf_sandbox::lockdown::Profile::Interpreter`] unchanged, as `pdf-vfs-worker` and
//! `quorra-transform-worker` run under: this worker parses a document handed to it, decodes the
//! confined codecs in-process (ADR 0218), and writes one frame to its broker.

#![forbid(unsafe_code)]

use std::io::Write as _;

use confined_transport::link::{Link, ReceivedDescriptor, Source as _};
use pdf_retrieve::confined::{IDENTITY, WORKER_PROGRAM, kind};

/// The stack each thread of the pool is given, stated rather than defaulted, as the other workers
/// state it.
const POOL_STACK: usize = 2 << 20;

fn main() -> std::process::ExitCode {
    if let Err(error) = inherited_descriptors::keep_only_the_standard_descriptors() {
        // Before the confinement, which would otherwise hold whatever was leaked to it: the
        // broker's own inheritable descriptors pass through its spawn to this process (ADR 3378).
        failed(&format!(
            "cannot close the descriptors it inherited: {error}"
        ));
        return std::process::ExitCode::from(2);
    }
    match worker() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            failed(&error.to_string());
            std::process::ExitCode::from(2)
        }
    }
}

/// Says why this worker stopped. Before the greeting standard error is the only channel there is,
/// and the broker reads it when it explains a worker that never identified itself.
#[expect(
    clippy::print_stderr,
    reason = "a confined worker's own failure, before or after its broker is gone"
)]
fn failed(why: &str) {
    eprintln!("{WORKER_PROGRAM}: {why}");
}

/// Confines this process, greets the broker, and answers the one question it is asked.
fn worker() -> Result<(), std::io::Error> {
    let (confinement, most) = confine()?;
    let stdout = std::io::stdout();
    let mut output = stdout.lock();
    output.write_all(&confined_transport::greeting::encode(
        &IDENTITY,
        confinement,
    ))?;
    output.flush()?;

    let mut input = Link::stdin(WORKER_PROGRAM);
    let (answered, answer) = match question(&mut input, most)? {
        Some((payload, descriptors)) => answer(&payload, descriptors, most),
        // The broker went away before it asked: nothing to answer, and nobody to answer.
        None => return Ok(()),
    };
    output.write_all(&confined_transport::frame::header(answered, answer.len()))?;
    output.write_all(&answer)?;
    output.flush()
}

/// A question's frame as it arrived: its payload, and what came beside its header.
type Asked = (Vec<u8>, Vec<ReceivedDescriptor>);

/// Reads the question's frame, or `None` where the input ended before one began.
fn question(input: &mut Link, most: usize) -> Result<Option<Asked>, std::io::Error> {
    let mut header = [0u8; confined_transport::frame::HEADER_LEN];
    let mut descriptors = Vec::new();
    match input.fill(&mut header, &mut descriptors) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let Some((kind::ASK, length)) = confined_transport::frame::parse_header(header) else {
        return Err(std::io::Error::other(
            "a frame whose kind or length this protocol does not define",
        ));
    };
    let mut payload = Vec::new();
    if length > most || payload.try_reserve_exact(length).is_err() {
        return Err(std::io::Error::other(format!(
            "a question of {length} bytes is more than this confined worker can hold: the \
             largest it will read is {most} bytes"
        )));
    }
    payload.resize(length, 0);
    input.fill(&mut payload, &mut descriptors)?;
    Ok(Some((payload, descriptors)))
}

/// The answer to one question: its frame kind and payload.
///
/// The question is read from the same words, and answered by the same function, as
/// `--in-process` reads and answers it, so the two routes write the same bytes.
///
/// **A descriptor is claimed by the question that names it and every other is closed**, as
/// `pdf-vfs-worker` closes them: a confined process keeping a descriptor nobody asked it to hold
/// is what the descriptor ceiling exists to notice (ADR 0812).
fn answer(payload: &[u8], mut descriptors: Vec<ReceivedDescriptor>, most: usize) -> (u8, Vec<u8>) {
    let refused = |sentence: String| (kind::REFUSED, sentence.into_bytes());
    let Some(asked) = pdf_retrieve::confined::decode(payload) else {
        return refused("a question this build does not write".to_owned());
    };
    let question = match pdf_retrieve::answer::Question::parse(asked.command, &asked.arguments) {
        Ok(question) => question,
        Err(unasked) => return refused(unasked.to_string()),
    };
    let bytes = match asked.bytes {
        Some(bytes) => {
            drop(descriptors);
            pdf_syntax::FileBytes::from(bytes.to_vec())
        }
        None => match document(&mut descriptors, asked.length) {
            Ok(bytes) => bytes,
            Err(error) => {
                return refused(
                    pdf_retrieve::Error::Unreadable(asked.path.into(), error).to_string(),
                );
            }
        },
    };
    let mut password = pdf_syntax::Secret::new();
    password.push_str(asked.password);
    let document = match pdf_retrieve::opened(bytes, asked.path.as_ref(), Some(&password)) {
        Ok(document) => document,
        Err(locked @ pdf_retrieve::Error::PasswordRequired(_)) => {
            return (kind::LOCKED, locked.to_string().into_bytes());
        }
        Err(error) => return refused(error.to_string()),
    };
    match pdf_retrieve::answer::answer(document, &question) {
        Ok(answer) if answer.len() > most => refused(format!(
            "an answer of {} bytes is more than this confined worker can hold: the largest it \
             will write is {most} bytes",
            answer.len()
        )),
        Ok(answer) => (kind::ANSWER, answer.into_bytes()),
        Err(error) => refused(error.to_string()),
    }
}

/// The document the descriptor beside the question opens.
#[cfg(unix)]
fn document(
    descriptors: &mut Vec<ReceivedDescriptor>,
    length: u64,
) -> Result<pdf_syntax::FileBytes, std::io::Error> {
    if descriptors.is_empty() {
        return Err(std::io::Error::other(
            "the broker said the document was on disk and sent no descriptor with it",
        ));
    }
    let descriptor = descriptors.remove(0);
    descriptors.clear();
    pdf_syntax::FileBytes::from_handle(std::fs::File::from(descriptor), length)
}

/// Off Unix no descriptor crosses, so a question that says one did is not one this build writes.
#[cfg(not(unix))]
fn document(
    _descriptors: &mut Vec<ReceivedDescriptor>,
    _length: u64,
) -> Result<pdf_syntax::FileBytes, std::io::Error> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "document descriptors cannot be received on this platform",
    ))
}

/// Confines this process for reading a document, and says what that settled and the largest
/// message it will hold.
///
/// **`pdf-vfs-worker`'s steps, in its order, for its reasons** (`pdf_vfs::serve::confine`): the
/// codecs move in-process and the machine's fonts are declared unreachable, then given back through
/// the transport's port; the processor count and the address space in use are read while there is
/// a filesystem to read them from; the confinement; and then `rayon`'s pool, so that every thread
/// of it inherits the Landlock domain and the filter, and a parallel reader never
/// asks the machine for its width after the confinement. On Windows the layers were laid on by the
/// broker before this process ran (ADR 5309), and step four reads them back.
fn confine() -> Result<(pdf_sandbox::lockdown::Confinement, usize), std::io::Error> {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    pdf_font::substitute::no_machine_fonts();
    pdf_font::provider::faces_come_from(confined_transport::link::ask_the_host);
    confined_transport::link::requests_go_to_the_host(WORKER_PROGRAM);

    // As wide as the machine where the spawner limited the allocator's arenas, and one thread
    // where it did not: `glibc` sizes its arenas from a file a confined process cannot open (ADR
    // 1804). Windows has no `glibc` and no file to be refused (ADR 5389).
    let arenas_limited = cfg!(windows)
        || std::env::var("MALLOC_ARENA_MAX")
            .ok()
            .and_then(|limit| limit.parse::<u32>().ok())
            .is_some_and(|limit| limit > 0);
    let threads = if arenas_limited {
        std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
    } else {
        1
    };
    let already = confined_transport::ceiling::address_space_in_use();

    let confinement = pdf_sandbox::lockdown::apply_for(pdf_sandbox::lockdown::Profile::Interpreter)
        .map_err(std::io::Error::other)?;

    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .stack_size(POOL_STACK)
        .build_global()
        .map_err(std::io::Error::other)?;

    // Two copies of a message live at once, the frame's and the reader's; the pool's stacks were
    // built after `already` was read, so they are reserved here.
    let stacks = u64::try_from(threads.saturating_mul(POOL_STACK)).unwrap_or(u64::MAX);
    let most = confined_transport::ceiling::message_budget(
        confinement.address_space_limit,
        already,
        stacks,
        std::num::NonZeroU64::MIN.saturating_add(1),
    );
    Ok((confinement, usize::try_from(most).unwrap_or(usize::MAX)))
}
