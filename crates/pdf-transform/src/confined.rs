//! The suite's process split: a confined worker runs the program, and the broker that started it
//! is the program's whole world (ADR 2140, `doc/questions/A02`).
//!
//! # What crosses, and why it is the command line
//!
//! A [`Plan`](crate::Plan) is data, but it is not *small* data: `archive`'s carries a
//! configuration's derivations, supplies and preservations, its fonts, its profile and its tool
//! outputs, and a [`Report`](crate::Report) carries a conversion report. Writing a second encoding
//! of both for the wire would be a second statement of every verb's vocabulary. **The plan's wire
//! form is the command line that states it**: `quorra-transform`'s `plan` is a pure function of
//! the arguments and of the bytes of the files they name, so the worker is sent the arguments and
//! builds the very plan the in-process program builds, and asks for each file the moment the
//! program would have opened it. The report never crosses at all: the worker prints it, and what it
//! prints crosses as bytes.
//!
//! # The world, as a trait
//!
//! [`World`] is everything the program reaches outside its arguments: the files the command line
//! names, the documents, a password descriptor, the terminal, standard output and error, the
//! outputs, the one external program a configuration may name, and a file beside a document. The
//! in-process route hands the program a world that is this machine. The confined route hands it
//! [`Forwarded`], which asks the broker for each of those, and the broker answers each request
//! from *its* world — through [`Fences`], which is the reason the split is worth having: a worker
//! that was subverted by the document it parsed can ask, and the broker gives it only what the
//! person's command line already named.
//!
//! # Frames
//!
//! On `confined-transport`'s wire (ADR 0812): a nine-byte header, a payload, and a descriptor
//! beside a document's answer. The worker leads; the broker answers the requests that want an
//! answer and carries out the rest. Fonts a drawing thread asks for go through the transport's
//! own resource port, which takes the same lock as everything here.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::Sinks;
use crate::images::ImageFile;
use crate::pattern::Pattern;
use crate::tool::{Bounds, Delivery, Tool, ToolOutcome, ToolRequest, ToolResult};

/// The name of the worker program, **without the platform's executable suffix**.
///
/// A separate executable rather than this one re-invoked with a flag, for the reason
/// `pdf_sandbox::WORKER_PROGRAM` gives: what it links is reachable only from a `main` whose first
/// statements give away the ability to do anything but read and derive from a document.
pub const WORKER_PROGRAM: &str = "quorra-transform-worker";

/// Environment variable naming the worker program explicitly, for a binary not installed beside
/// it.
pub const WORKER_PATH_VARIABLE: &str = "QUORRA_TRANSFORM_WORKER";

/// The greeting's eight bytes, which say the program on the other end is this one.
pub const MAGIC: &[u8; 8] = b"QTRANSF1";

/// This protocol as its greeting names it: [`MAGIC`], and the build stamp of the sources on both
/// ends, which refuses a worker built from another tree (ADR 4123).
pub const IDENTITY: confined_transport::greeting::Identity =
    confined_transport::greeting::Identity::new(MAGIC, env!("CONFINED_BUILD"));

/// How a file the command line names is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// `std::fs::read`: a font program, an ICC profile, a configuration's text.
    Bytes,
    /// `pdf_syntax::read_file`: the room asked for first, for a payload written into a document.
    Whole,
}

/// Everything the transform program reaches beyond its arguments.
///
/// Two implementations: this machine, in `quorra-transform`, and [`Forwarded`], in the worker.
/// The program is written once against this, which is what makes the two routes one program.
pub trait World {
    /// Reads a file the command line names.
    ///
    /// # Errors
    ///
    /// The reading's own.
    fn read(&mut self, path: &Path, how: Reading) -> std::io::Result<Vec<u8>>;

    /// Opens a document the command line names, on disk where it can be.
    ///
    /// # Errors
    ///
    /// The opening's own.
    fn document(&mut self, path: &Path) -> std::io::Result<pdf_syntax::FileBytes>;

    /// When the file system says the document at `path` was last written, or `None` where it says
    /// nothing: a file of the document's own bytes is dated by it where the document states no date.
    ///
    /// A world that reads its files itself answers from [`Self::document`]; the confined worker's
    /// asks, since its filter admits no question of a file's metadata.
    fn modified(&mut self, path: &Path) -> Option<std::time::SystemTime> {
        self.document(path).ok()?.metadata().ok()??.modified().ok()
    }

    /// The password on an open descriptor, its one line without the ending, as `--password-fd` reads it.
    ///
    /// # Errors
    ///
    /// The reading's own.
    fn password(&mut self, descriptor: u32) -> std::io::Result<String>;

    /// A list of passwords' bytes, from the file `--password-list` names or, for `-`, from standard
    /// input ([`crate::passwords`]).
    ///
    /// # Errors
    ///
    /// The reading's own, and [`std::io::ErrorKind::FileTooLarge`] past
    /// [`crate::passwords::MOST_LIST_BYTES`], of which no more is read.
    fn password_list(&mut self, named: &Path) -> std::io::Result<Vec<u8>>;

    /// Asks a person for a password without showing what they type, where one is at a terminal;
    /// `None` where nobody is, or where they would not say (ADR 11374).
    ///
    /// The broker words the question, so that a worker a document has taken over cannot ask for
    /// anything else.
    ///
    /// # Errors
    ///
    /// The terminal's own.
    fn ask_for_password(&mut self, which: &AskedFor) -> std::io::Result<Option<String>>;

    /// Whether standard input is a terminal, which is whether there is anybody to ask.
    fn is_terminal(&mut self) -> bool;

    /// One line from standard input: the answer to a question just put on standard error.
    ///
    /// # Errors
    ///
    /// The reading's own.
    fn answer(&mut self) -> std::io::Result<String>;

    /// Writes to standard output.
    fn print(&mut self, text: &str);

    /// Writes to standard error.
    fn say(&mut self, text: &str);

    /// The outputs of one pass: files at the names the plan expands, or standard output.
    fn sinks(&self, to_stdout: bool) -> Box<dyn Sinks>;

    /// Runs the external program a configuration names, through `executor::execute`.
    ///
    /// # Errors
    ///
    /// The executor's refusal, in its own words.
    fn execute(&mut self, request: &ToolRequest) -> Result<ToolResult, String>;

    /// Reads the file a document's stream names beside the document (ADR 1155's rule).
    ///
    /// # Errors
    ///
    /// The reading's own.
    fn read_beside(&mut self, path: &Path) -> std::io::Result<Vec<u8>>;

    /// What `archive --show-changes` has to know beside the two files: the password that opened the
    /// document, and each loss as a line of `--report=facts` (ADR 11694). It is told where a file was
    /// written, and by whoever asked for nothing it is not heard.
    fn to_compare(&mut self, password: &str, lost: &[String]) {
        let _ = (password, lost);
    }
}

/// Which password a person is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AskedFor {
    /// The one that opens this document, which the command line names.
    ToOpen(PathBuf),
    /// The one a copy is to have.
    New,
    /// The same, typed again.
    NewAgain,
    /// The second one a copy is to have, which gives whoever has it everything.
    Second,
    /// The same, typed again.
    SecondAgain,
}

impl AskedFor {
    /// The question, as it stands before what is typed.
    #[must_use]
    pub fn question(&self) -> String {
        match self {
            Self::ToOpen(path) => format!(
                "Password for {}: ",
                confined_transport::untrusted::said(
                    &path.display().to_string(),
                    confined_transport::untrusted::SENTENCE_BYTES
                )
            ),
            Self::New => "New password: ".to_owned(),
            Self::Second => "Second password: ".to_owned(),
            Self::NewAgain | Self::SecondAgain => "The same again: ".to_owned(),
        }
    }
}

/// The frame kinds, worker to broker.
mod ask {
    /// Bytes for standard output; no answer.
    pub(super) const OUT: u8 = 0x10;
    /// Bytes for standard error; no answer.
    pub(super) const ERR: u8 = 0x11;
    /// A named file, by [`super::Reading`] and path.
    pub(super) const READ: u8 = 0x12;
    /// A document, by path, and whether a descriptor may answer it.
    pub(super) const DOCUMENT: u8 = 0x13;
    /// A password descriptor's line.
    pub(super) const PASSWORD: u8 = 0x14;
    /// Whether standard input is a terminal.
    pub(super) const TERMINAL: u8 = 0x15;
    /// A line from standard input.
    pub(super) const ANSWER: u8 = 0x16;
    /// A tool request.
    pub(super) const EXECUTE: u8 = 0x17;
    /// A file beside the document.
    pub(super) const BESIDE: u8 = 0x18;
    /// When a document was last written, by path.
    pub(super) const MODIFIED: u8 = 0x19;
    /// A list of passwords, by the name the command line gives it.
    pub(super) const PASSWORD_LIST: u8 = 0x1A;
    /// A password a person types, by which one it is.
    pub(super) const TYPED: u8 = 0x1B;
    /// What a comparison with the output needs; no answer.
    pub(super) const TO_COMPARE: u8 = 0x1C;
    /// A pass's outputs begin; no answer.
    pub(super) const PASS: u8 = 0x20;
    /// A pass's outputs end; no answer.
    pub(super) const PASS_END: u8 = 0x21;
    /// An output opened by name.
    pub(super) const SINK_OPEN: u8 = 0x22;
    /// Bytes written to an output.
    pub(super) const SINK_WRITE: u8 = 0x23;
    /// An output flushed.
    pub(super) const SINK_FLUSH: u8 = 0x24;
    /// An output closed; no answer.
    pub(super) const SINK_CLOSE: u8 = 0x25;
    /// The pass answered, and its outputs are put in place (`Sinks::commit`).
    pub(super) const SINKS_COMMIT: u8 = 0x26;
    /// An output the verb declined after writing part of it is taken back (`Sinks::discard`).
    pub(super) const SINK_DISCARD: u8 = 0x27;
    /// The run is over, with its exit status; no answer.
    pub(super) const EXIT: u8 = 0x2F;
}

/// The frame kinds, broker to worker.
mod answer {
    /// The arguments, once, first.
    pub(super) const BEGIN: u8 = 0x01;
    /// Done, nothing to carry.
    pub(super) const OK: u8 = 0x80;
    /// Bytes.
    pub(super) const BYTES: u8 = 0x81;
    /// An `std::io::Error`, as [`super::encode_error`] wrote it.
    pub(super) const ERROR: u8 = 0x82;
    /// A document's length, its descriptor beside the header.
    pub(super) const DESCRIPTOR: u8 = 0x83;
    /// An output's number.
    pub(super) const SINK: u8 = 0x84;
    /// A tool's result.
    pub(super) const RESULT: u8 = 0x85;
    /// A refusal, in words.
    pub(super) const REFUSED: u8 = 0x86;
}

/// A payload being written.
#[derive(Debug, Default)]
struct Encoder(Vec<u8>);

impl Encoder {
    fn byte(mut self, value: u8) -> Self {
        self.0.push(value);
        self
    }

    fn number(mut self, value: u64) -> Self {
        self.0.extend_from_slice(&value.to_be_bytes());
        self
    }

    fn bytes(self, value: &[u8]) -> Self {
        let mut out = self.number(u64::try_from(value.len()).unwrap_or(u64::MAX));
        out.0.extend_from_slice(value);
        out
    }

    fn text(self, value: &str) -> Self {
        self.bytes(value.as_bytes())
    }

    fn path(self, value: &Path) -> Self {
        self.bytes(value.as_os_str().as_encoded_bytes())
    }

    fn texts(self, values: &[String]) -> Self {
        values.iter().fold(
            self.number(u64::try_from(values.len()).unwrap_or(u64::MAX)),
            |out, value| out.text(value),
        )
    }
}

/// A payload being read. Every read is checked, because the bytes are the other process's.
#[derive(Debug)]
struct Decoder<'a>(&'a [u8]);

impl<'a> Decoder<'a> {
    fn byte(&mut self) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    fn number(&mut self) -> Option<u64> {
        let (head, rest) = self.0.split_first_chunk::<8>()?;
        self.0 = rest;
        Some(u64::from_be_bytes(*head))
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        let length = usize::try_from(self.number()?).ok()?;
        let (head, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(head)
    }

    fn text(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?.to_vec()).ok()
    }

    fn path(&mut self) -> Option<PathBuf> {
        // The bytes are what `as_encoded_bytes` wrote on this same platform, in a process built
        // from the same tree; text is all a command line on it holds, so a path that is not text
        // is refused rather than reinterpreted.
        self.text().map(PathBuf::from)
    }

    fn texts(&mut self) -> Option<Vec<String>> {
        let count = usize::try_from(self.number()?).ok()?;
        // Bounded by what is left: every text costs at least its eight length bytes.
        if count > self.0.len() / 8 {
            return None;
        }
        (0..count).map(|_| self.text()).collect()
    }

    fn finished(&self) -> bool {
        self.0.is_empty()
    }
}

/// Reads a whole payload with `read`, and refuses one with bytes left after it: no encoder of
/// this build writes a tail, so a request that carries one is not a request this build sent
/// (review 2385's W08).
fn whole<'a, T>(payload: &'a [u8], read: impl FnOnce(&mut Decoder<'a>) -> Option<T>) -> Option<T> {
    let mut decoder = Decoder(payload);
    let value = read(&mut decoder)?;
    decoder.finished().then_some(value)
}

/// The broker's reading of each request the worker writes with [`Encoder`] outside
/// [`encode_request`]: what [`Forwarded`] and [`ForwardedWriter`] put in, and nothing after it.
mod request {
    use super::{AskedFor, Decoder, Reading, ask, whole};
    use std::path::PathBuf;

    /// A request that carries nothing: `TERMINAL`, `ANSWER`, `SINKS_COMMIT`, `PASS_END`.
    pub(super) fn empty(payload: &[u8]) -> Option<()> {
        payload.is_empty().then_some(())
    }

    /// `READ`: how, and which file.
    pub(super) fn read(payload: &[u8]) -> Option<(Reading, PathBuf)> {
        whole(payload, |decoder| {
            let how = match decoder.byte()? {
                0 => Reading::Bytes,
                1 => Reading::Whole,
                _ => return None,
            };
            Some((how, decoder.path()?))
        })
    }

    /// `DOCUMENT`: whether the worker has room for a descriptor, and which document.
    pub(super) fn document(payload: &[u8]) -> Option<(bool, PathBuf)> {
        whole(payload, |decoder| {
            let may = match decoder.byte()? {
                0 => false,
                1 => true,
                _ => return None,
            };
            Some((may, decoder.path()?))
        })
    }

    /// `TYPED`: which password is asked for.
    pub(super) fn typed(payload: &[u8]) -> Option<AskedFor> {
        whole(payload, |decoder| {
            Some(match decoder.byte()? {
                0 => AskedFor::ToOpen(decoder.path()?),
                1 => AskedFor::New,
                2 => AskedFor::NewAgain,
                3 => AskedFor::Second,
                4 => AskedFor::SecondAgain,
                _ => return None,
            })
        })
    }

    /// `PASSWORD`: the descriptor a password is read from.
    pub(super) fn password(payload: &[u8]) -> Option<u32> {
        whole(payload, |decoder| u32::try_from(decoder.number()?).ok())
    }

    /// `PASSWORD_LIST`: the list's name, a path or `-`.
    pub(super) fn password_list(payload: &[u8]) -> Option<PathBuf> {
        whole(payload, Decoder::path)
    }

    /// `BESIDE`: the file beside the document.
    pub(super) fn beside(payload: &[u8]) -> Option<PathBuf> {
        whole(payload, Decoder::path)
    }

    /// `MODIFIED`: the document whose time is asked.
    pub(super) fn modified(payload: &[u8]) -> Option<PathBuf> {
        whole(payload, Decoder::path)
    }

    /// `TO_COMPARE`: the password that opened the document, and the losses.
    pub(super) fn to_compare(payload: &[u8]) -> Option<(String, Vec<String>)> {
        whole(payload, |decoder| Some((decoder.text()?, decoder.texts()?)))
    }

    /// `SINK_OPEN` and `SINK_DISCARD`: the output's name.
    pub(super) fn sink_open(payload: &[u8]) -> Option<String> {
        whole(payload, Decoder::text)
    }

    /// `SINK_WRITE`, `SINK_FLUSH` and `SINK_CLOSE`: the output, and the bytes a write carries.
    pub(super) fn sink(kind: u8, payload: &[u8]) -> Option<(usize, Option<&[u8]>)> {
        whole(payload, |decoder| {
            let id = usize::try_from(decoder.number()?).ok()?;
            let data = if kind == ask::SINK_WRITE {
                Some(decoder.bytes()?)
            } else {
                None
            };
            Some((id, data))
        })
    }
}

/// The `ErrorKind`s a reading can come back with, as a byte each.
const KINDS: &[std::io::ErrorKind] = &[
    std::io::ErrorKind::Other,
    std::io::ErrorKind::NotFound,
    std::io::ErrorKind::PermissionDenied,
    std::io::ErrorKind::AlreadyExists,
    std::io::ErrorKind::InvalidInput,
    std::io::ErrorKind::InvalidData,
    std::io::ErrorKind::UnexpectedEof,
    std::io::ErrorKind::OutOfMemory,
    std::io::ErrorKind::IsADirectory,
    std::io::ErrorKind::Unsupported,
    std::io::ErrorKind::WriteZero,
    std::io::ErrorKind::BrokenPipe,
];

/// An error, so that the other side's `Display` of it is this side's, byte for byte: an operating
/// system's error by its number, which `from_raw_os_error` turns back into the same sentence, and
/// any other by its kind and its words.
fn encode_error(error: &std::io::Error) -> Vec<u8> {
    let kind = KINDS
        .iter()
        .position(|kind| *kind == error.kind())
        .and_then(|at| u8::try_from(at).ok())
        .unwrap_or(0);
    let encoder = Encoder::default().byte(kind);
    match error.raw_os_error() {
        Some(code) => encoder.byte(1).number(u64::from(code.cast_unsigned())),
        None => encoder.byte(0).text(&error.to_string()),
    }
    .0
}

/// The error [`encode_error`] wrote.
fn decode_error(payload: &[u8]) -> std::io::Error {
    let mut decoder = Decoder(payload);
    let kind = decoder
        .byte()
        .and_then(|at| KINDS.get(usize::from(at)))
        .copied()
        .unwrap_or(std::io::ErrorKind::Other);
    match decoder.byte() {
        Some(1) => decoder
            .number()
            .and_then(|code| u32::try_from(code).ok())
            .map_or_else(
                || std::io::Error::other("the broker sent an error this build cannot read"),
                |code| std::io::Error::from_raw_os_error(code.cast_signed()),
            ),
        _ => std::io::Error::new(
            kind,
            decoder
                .text()
                .unwrap_or_else(|| String::from("the broker sent an error this build cannot read")),
        ),
    }
}

/// A tool request, worker to broker.
fn encode_request(request: &ToolRequest) -> Vec<u8> {
    Encoder::default()
        .text(&request.id)
        .text(&request.site)
        .text(&request.tool)
        .path(&request.program)
        .texts(&request.args)
        .bytes(&request.input)
        .text(&request.expects)
        .number(request.bounds.timeout.as_secs())
        .number(u64::from(request.bounds.timeout.subsec_nanos()))
        .number(request.bounds.output_limit)
        .byte(match request.delivery {
            Delivery::Stdout => 0,
            Delivery::OutputDirectory => 1,
        })
        .text(&request.subject)
        .0
}

/// The request [`encode_request`] wrote.
fn decode_request(payload: &[u8]) -> Option<ToolRequest> {
    let mut decoder = Decoder(payload);
    let request = ToolRequest {
        id: decoder.text()?,
        site: decoder.text()?,
        tool: decoder.text()?,
        program: decoder.path()?,
        args: decoder.texts()?,
        input: Arc::from(decoder.bytes()?),
        expects: decoder.text()?,
        bounds: Bounds {
            timeout: Duration::new(decoder.number()?, u32::try_from(decoder.number()?).ok()?),
            output_limit: decoder.number()?,
        },
        delivery: match decoder.byte()? {
            0 => Delivery::Stdout,
            1 => Delivery::OutputDirectory,
            _ => return None,
        },
        subject: decoder.text()?,
    };
    decoder.finished().then_some(request)
}

/// A tool's result, broker to worker.
fn encode_result(result: &ToolResult) -> Vec<u8> {
    let encoder = Encoder::default().text(&result.id);
    let encoder = match &result.outcome {
        ToolOutcome::Produced => encoder.byte(0),
        ToolOutcome::Declined => encoder.byte(1),
        ToolOutcome::Failed(why) => encoder.byte(2).text(why),
    };
    encoder
        .bytes(&result.output)
        .text(&result.stderr)
        .path(&result.program)
        .text(&result.digest)
        .0
}

/// The result [`encode_result`] wrote.
fn decode_result(payload: &[u8]) -> Option<ToolResult> {
    let mut decoder = Decoder(payload);
    let id = decoder.text()?;
    let outcome = match decoder.byte()? {
        0 => ToolOutcome::Produced,
        1 => ToolOutcome::Declined,
        2 => ToolOutcome::Failed(decoder.text()?),
        _ => return None,
    };
    let result = ToolResult {
        id,
        outcome,
        output: Arc::from(decoder.bytes()?),
        stderr: decoder.text()?,
        program: decoder.path()?,
        digest: decoder.text()?,
    };
    decoder.finished().then_some(result)
}

/// The worker's world: every request is a frame to the broker, under the transport's one lock.
///
/// **Only after `confined_transport::link::requests_go_to_the_host` was called**, which the
/// worker does before its lockdown; until then every request is refused by the transport.
#[derive(Debug)]
pub struct Forwarded {
    /// The largest answer this process will hold, in bytes.
    most: usize,
    /// How many documents arrived as descriptors, which the confinement's `RLIMIT_NOFILE` bounds.
    descriptors: usize,
}

/// How many documents may arrive as descriptors.
///
/// `RLIMIT_NOFILE` is eight in the confinement (ADR 0812): three standard streams, the socket's
/// own end, and room for four documents. A fifth arrives as its bytes, which is the same document
/// to every reader of it — `pdf_syntax::FileBytes` is one type for both.
const DOCUMENT_DESCRIPTORS: usize = 4;

impl Forwarded {
    /// A world over the armed link, holding no answer longer than `most` bytes.
    #[must_use]
    pub fn new(most: usize) -> Self {
        Self {
            most,
            descriptors: 0,
        }
    }

    /// The program's arguments: the broker's first frame, read off the worker's standard input,
    /// and no longer than `most` bytes — a command line is the person's, but its length is still a
    /// number this process allocates from.
    ///
    /// # Errors
    ///
    /// Where the frame is not the first frame this build defines.
    pub fn arguments(
        input: &mut impl confined_transport::link::Source,
        most: usize,
    ) -> std::io::Result<Vec<String>> {
        let mut header = [0u8; confined_transport::frame::HEADER_LEN];
        let mut unclaimed = Vec::new();
        input.fill(&mut header, &mut unclaimed)?;
        let refused = || std::io::Error::other("the broker's first frame is not its arguments");
        let (kind, length) = confined_transport::frame::parse_header(header).ok_or_else(refused)?;
        if kind != answer::BEGIN || length > most {
            return Err(refused());
        }
        let mut payload = vec![0u8; length];
        input.fill(&mut payload, &mut unclaimed)?;
        // A descriptor nobody asked for is leaked rather than dropped: closing one asks `fcntl`
        // first in a debug build, and `fcntl` is off the allow-list (trap 32, ADR 0880).
        forget(unclaimed);
        let mut decoder = Decoder(&payload);
        decoder
            .texts()
            .filter(|_| decoder.finished())
            .ok_or_else(refused)
    }

    /// Asks the broker, and reads its answer.
    fn ask(
        &self,
        kind: u8,
        payload: &[u8],
    ) -> std::io::Result<(
        u8,
        Vec<u8>,
        Vec<confined_transport::link::ReceivedDescriptor>,
    )> {
        confined_transport::link::exchange_with_the_host(kind, payload, self.most)
    }

    /// Asks for bytes, or the error that stood in for them.
    fn bytes(&self, kind: u8, payload: &[u8]) -> std::io::Result<Vec<u8>> {
        let (answered, bytes, descriptors) = self.ask(kind, payload)?;
        forget(descriptors);
        match answered {
            answer::BYTES => Ok(bytes),
            answer::ERROR => Err(decode_error(&bytes)),
            _ => Err(unexpected()),
        }
    }

    /// Tells the broker something that wants no answer.
    fn tell(kind: u8, payload: &[u8]) -> std::io::Result<()> {
        confined_transport::link::send_to_the_host(kind, payload)
    }
}

/// A descriptor nobody asked for, leaked for [`Forwarded::arguments`]'s reason.
#[cfg(unix)]
fn forget(descriptors: Vec<confined_transport::link::ReceivedDescriptor>) {
    for arrived in descriptors {
        std::mem::forget(arrived);
    }
}

/// Off Unix no descriptor can arrive — `ReceivedDescriptor` is a type nothing constructs there —
/// so there is nothing to leak, and the vector, empty by construction, is simply dropped.
#[cfg(not(unix))]
fn forget(descriptors: Vec<confined_transport::link::ReceivedDescriptor>) {
    drop(descriptors);
}

/// The error for an answer of a kind the request does not take.
fn unexpected() -> std::io::Error {
    std::io::Error::other("the broker answered with a frame this request does not take")
}

/// The answer to [`ask::MODIFIED`]: the whole seconds since 1970, or nothing where no such time is
/// known. A time before 1970 is no time a file of this document was written.
fn seconds_of(modified: Option<std::time::SystemTime>) -> Vec<u8> {
    modified
        .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or_else(Vec::new, |since| {
            Encoder::default().number(since.as_secs()).0
        })
}

/// The time [`seconds_of`] answered with.
fn written_at(answered: &[u8]) -> Option<std::time::SystemTime> {
    let seconds = whole(answered, Decoder::number)?;
    std::time::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
}

impl World for Forwarded {
    fn read(&mut self, path: &Path, how: Reading) -> std::io::Result<Vec<u8>> {
        let how = match how {
            Reading::Bytes => 0,
            Reading::Whole => 1,
        };
        self.bytes(ask::READ, &Encoder::default().byte(how).path(path).0)
    }

    fn document(&mut self, path: &Path) -> std::io::Result<pdf_syntax::FileBytes> {
        let may = u8::from(self.descriptors < DOCUMENT_DESCRIPTORS);
        let (answered, payload, descriptors) =
            self.ask(ask::DOCUMENT, &Encoder::default().byte(may).path(path).0)?;
        match answered {
            #[cfg(unix)]
            answer::DESCRIPTOR => {
                let mut descriptors = descriptors;
                let length = Decoder(&payload).number().ok_or_else(unexpected)?;
                if descriptors.is_empty() {
                    return Err(std::io::Error::other(
                        "the broker said the document was on disk and sent no descriptor with it",
                    ));
                }
                let descriptor = descriptors.remove(0);
                forget(descriptors);
                self.descriptors = self.descriptors.saturating_add(1);
                pdf_syntax::FileBytes::from_handle(std::fs::File::from(descriptor), length)
            }
            #[cfg(not(unix))]
            answer::DESCRIPTOR => {
                forget(descriptors);
                Err(std::io::Error::new(
                    std::io::ErrorKind::Unsupported,
                    "document descriptors cannot be received on this platform",
                ))
            }
            answer::BYTES => {
                forget(descriptors);
                Ok(pdf_syntax::FileBytes::from(payload))
            }
            answer::ERROR => {
                forget(descriptors);
                Err(decode_error(&payload))
            }
            _ => {
                forget(descriptors);
                Err(unexpected())
            }
        }
    }

    fn modified(&mut self, path: &Path) -> Option<std::time::SystemTime> {
        let answered = self
            .bytes(ask::MODIFIED, &Encoder::default().path(path).0)
            .ok()?;
        written_at(&answered)
    }

    fn password(&mut self, descriptor: u32) -> std::io::Result<String> {
        let bytes = self.bytes(
            ask::PASSWORD,
            &Encoder::default().number(u64::from(descriptor)).0,
        )?;
        // Uniform: where a password's bytes stop being UTF-8 is a fact about the secret.
        String::from_utf8(bytes).map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "stream did not contain valid UTF-8",
            )
        })
    }

    fn password_list(&mut self, named: &Path) -> std::io::Result<Vec<u8>> {
        self.bytes(ask::PASSWORD_LIST, &Encoder::default().path(named).0)
    }

    fn ask_for_password(&mut self, which: &AskedFor) -> std::io::Result<Option<String>> {
        let payload = Encoder::default();
        let payload = match which {
            AskedFor::ToOpen(path) => payload.byte(0).path(path),
            AskedFor::New => payload.byte(1),
            AskedFor::NewAgain => payload.byte(2),
            AskedFor::Second => payload.byte(3),
            AskedFor::SecondAgain => payload.byte(4),
        };
        let mut answered = self.bytes(ask::TYPED, &payload.0)?;
        match answered.first() {
            Some(0) if answered.len() == 1 => Ok(None),
            Some(1) => {
                answered.remove(0);
                String::from_utf8(answered)
                    .map(Some)
                    .map_err(|_| unexpected())
            }
            _ => Err(unexpected()),
        }
    }

    fn is_terminal(&mut self) -> bool {
        // A broker that cannot be asked has nobody to ask either.
        self.bytes(ask::TERMINAL, &[])
            .is_ok_and(|answered| answered == [1])
    }

    fn answer(&mut self) -> std::io::Result<String> {
        let bytes = self.bytes(ask::ANSWER, &[])?;
        String::from_utf8(bytes).map_err(|error| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, error.utf8_error())
        })
    }

    fn print(&mut self, text: &str) {
        // **The one failure here with nowhere to go**: the broker that would print it is the
        // party that has gone, and the next request the program makes fails by name. The worker
        // still exits, because the broker's end of the socket closing ends every later exchange.
        let _ = Self::tell(ask::OUT, text.as_bytes());
    }

    fn to_compare(&mut self, password: &str, lost: &[String]) {
        // As [`Forwarded::print`]: whoever would compare is gone.
        let payload = Encoder::default().text(password).texts(lost).0;
        let _ = Self::tell(ask::TO_COMPARE, &payload);
    }

    fn say(&mut self, text: &str) {
        // As [`Forwarded::print`]: the broker is where this would be reported, and it is gone.
        let _ = Self::tell(ask::ERR, text.as_bytes());
    }

    fn sinks(&self, to_stdout: bool) -> Box<dyn Sinks> {
        Box::new(ForwardedSinks::begin(self.most, to_stdout))
    }

    fn execute(&mut self, request: &ToolRequest) -> Result<ToolResult, String> {
        let (answered, payload, descriptors) = self
            .ask(ask::EXECUTE, &encode_request(request))
            .map_err(|error| error.to_string())?;
        forget(descriptors);
        match answered {
            answer::RESULT => decode_result(&payload).ok_or_else(|| {
                String::from("the broker sent a tool result this build cannot read")
            }),
            answer::REFUSED => Err(Decoder(&payload).text().unwrap_or_else(|| {
                String::from("the broker refused the tool, in words this build cannot read")
            })),
            _ => Err(unexpected().to_string()),
        }
    }

    fn read_beside(&mut self, path: &Path) -> std::io::Result<Vec<u8>> {
        self.bytes(ask::BESIDE, &Encoder::default().path(path).0)
    }
}

/// One pass's outputs, opened by the broker.
#[derive(Debug)]
struct ForwardedSinks {
    /// The largest answer this process will hold.
    most: usize,
}

impl ForwardedSinks {
    /// Tells the broker a pass begins, which is when it makes the pass's own sinks.
    fn begin(most: usize, to_stdout: bool) -> Self {
        // A pass the broker was not told of is refused at its first output, by name.
        let _ = Forwarded::tell(ask::PASS, &[u8::from(to_stdout)]);
        Self { most }
    }
}

impl Drop for ForwardedSinks {
    fn drop(&mut self) {
        // Every writer borrowed these sinks, so every writer has been dropped — closed — first.
        let _ = Forwarded::tell(ask::PASS_END, &[]);
    }
}

/// How much one output gathers before it crosses: a frame per write would be a round trip per
/// PNG chunk, and the bytes are the same however they are cut.
const CROSSING: usize = 64 << 10;

impl Sinks for ForwardedSinks {
    fn open(&self, name: &str) -> std::io::Result<Box<dyn Write + Send + '_>> {
        let (answered, payload, descriptors) = confined_transport::link::exchange_with_the_host(
            ask::SINK_OPEN,
            &Encoder::default().text(name).0,
            self.most,
        )?;
        forget(descriptors);
        match answered {
            answer::SINK => {
                let id = Decoder(&payload).number().ok_or_else(unexpected)?;
                Ok(Box::new(std::io::BufWriter::with_capacity(
                    CROSSING,
                    ForwardedWriter {
                        id,
                        most: self.most,
                    },
                )))
            }
            answer::ERROR => Err(decode_error(&payload)),
            _ => Err(unexpected()),
        }
    }

    fn discard(&self, name: &str) -> std::io::Result<()> {
        // The writer was dropped first, so its `SINK_CLOSE` reached the broker before this.
        let (answered, payload, descriptors) = confined_transport::link::exchange_with_the_host(
            ask::SINK_DISCARD,
            &Encoder::default().text(name).0,
            self.most,
        )?;
        forget(descriptors);
        match answered {
            answer::OK => Ok(()),
            answer::ERROR => Err(decode_error(&payload)),
            _ => Err(unexpected()),
        }
    }

    fn commit(&self) -> std::io::Result<()> {
        // The broker's sinks hold the files; it puts them in place on this word and on no other,
        // so a worker that fails or dies mid-pass leaves nothing under a name (ADR 3812).
        let (answered, payload, descriptors) =
            confined_transport::link::exchange_with_the_host(ask::SINKS_COMMIT, &[], self.most)?;
        forget(descriptors);
        match answered {
            answer::OK => Ok(()),
            answer::ERROR => Err(decode_error(&payload)),
            _ => Err(unexpected()),
        }
    }
}

/// One output, written by the broker.
#[derive(Debug)]
struct ForwardedWriter {
    /// The broker's number for it.
    id: u64,
    /// The largest answer this process will hold.
    most: usize,
}

impl ForwardedWriter {
    /// One request about this output, answered by nothing but an error.
    fn exchange(&self, kind: u8, payload: &[u8]) -> std::io::Result<()> {
        let (answered, bytes, descriptors) =
            confined_transport::link::exchange_with_the_host(kind, payload, self.most)?;
        forget(descriptors);
        match answered {
            answer::OK => Ok(()),
            answer::ERROR => Err(decode_error(&bytes)),
            _ => Err(unexpected()),
        }
    }
}

impl Write for ForwardedWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.exchange(
            ask::SINK_WRITE,
            &Encoder::default().number(self.id).bytes(data).0,
        )?;
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.exchange(ask::SINK_FLUSH, &Encoder::default().number(self.id).0)
    }
}

impl Drop for ForwardedWriter {
    fn drop(&mut self) {
        // As a file's own `drop`: a close has nobody to report to. The broker drops its writer,
        // which is what the in-process route's `BufWriter` does at the same moment.
        let _ = Forwarded::tell(ask::SINK_CLOSE, &Encoder::default().number(self.id).0);
    }
}

/// What a broker gives a worker, decided from the person's command line before the worker runs.
///
/// **Every request a worker makes is answered through one of these, and each is a fence**: a
/// worker the document subverted can still ask, and what it is given is only what the person
/// already named. The binary builds them from its own reading of the arguments, the same grammar
/// the worker reads them by.
#[derive(Debug, Default)]
pub struct Fences {
    /// The files the command line names for reading: the documents, `--attach`, `--font`,
    /// `--config` and `--output-intent-profile`.
    pub named: Vec<PathBuf>,
    /// The descriptors the command line names: `--password-fd` and the two encryption ones.
    pub descriptors: Vec<u32>,
    /// What `--password-list` names: a file, or `-` for standard input.
    pub password_list: Option<PathBuf>,
    /// Whether the run chooses a password for a copy, so that a person may be asked for a new one.
    pub chooses_a_password: bool,
    /// What `-o` admits as an output name.
    pub outputs: Vec<Pattern>,
    /// Whether `-o -` sends the one output to standard output.
    pub to_stdout: bool,
    /// The directory of the document a `--resolve-external-data` run reads beside, where it
    /// asked to.
    pub beside: Option<PathBuf>,
    /// Each remedy the configuration names that runs a program — `derive`, and the `preserve`
    /// that fetches what a stream keeps outside the file: its site and its tool.
    pub tools: Vec<(String, Tool)>,
    /// The target a configuration's `{target}` is filled with.
    pub target: String,
}

impl Fences {
    /// Whether `path` is a file the command line names.
    fn names(&self, path: &Path) -> bool {
        self.named.iter().any(|named| named == path)
    }

    /// Whether `name` is an output name `-o` admits, as the verbs derive one from it.
    ///
    /// **Three shapes, and `images` writes the two beyond the first**: an expansion of the pattern;
    /// under `--native`, an expansion with the codec's extension appended, because the caller cannot
    /// know which file form an image will take; and a mask beside an image, `images::mask_name`'s
    /// image name with its extension replaced by the mask's.
    fn admits(&self, name: &str) -> bool {
        let expansion =
            |candidate: &str| self.outputs.iter().any(|pattern| pattern.admits(candidate));
        if self.to_stdout || expansion(name) {
            return true;
        }
        let extensions = every_image_file().map(ImageFile::extension);
        extensions.iter().any(|extension| {
            let Some(stem) = name.strip_suffix(extension) else {
                return false;
            };
            let Some(stem) = stem.strip_suffix('.') else {
                return false;
            };
            expansion(stem)
                || (extension.starts_with("mask.")
                    && self.outputs.iter().any(|pattern| pattern.admits_stem(stem)))
        })
    }

    /// Whether `path` is one plain file name in the document's own directory — ADR 1155's rule,
    /// checked again on this side of the boundary.
    fn beside(&self, path: &Path) -> bool {
        let Some(directory) = &self.beside else {
            return false;
        };
        let Some(name) = path.file_name() else {
            return false;
        };
        path.parent() == Some(directory.as_path()) && directory.join(name) == path
    }

    /// Whether `request` is, field for field, what the configuration's tool at its site asks for.
    ///
    /// The arguments are filled as `pdf_archive_convert`'s `remedies::request_for` fills them, `{site}` and
    /// `{target}`; nothing else in a request may differ from the operator's own declaration, so a
    /// worker can run only the programs the operator named, with the arguments the operator wrote.
    fn admits_tool(&self, request: &ToolRequest) -> bool {
        self.tools.iter().any(|(site, tool)| {
            *site == request.site
                && tool.name == request.tool
                && tool.program == request.program
                && tool.expects == request.expects
                && tool.bounds == request.bounds
                && tool.delivery() == request.delivery
                && tool
                    .args
                    .iter()
                    .map(|argument| {
                        argument
                            .replace("{site}", site)
                            .replace("{target}", &self.target)
                    })
                    .eq(request.args.iter().cloned())
        })
    }
}

/// Every file form an image is written in, so that a form added to [`ImageFile`] is a compile error
/// here until the fence admits its extension.
fn every_image_file() -> [ImageFile; 8] {
    let every = [
        ImageFile::Png,
        ImageFile::Ppm,
        ImageFile::Pgm,
        ImageFile::Jpeg,
        ImageFile::JpegEncoded,
        ImageFile::Jp2,
        ImageFile::Mask,
        ImageFile::MaskPgm,
    ];
    for file in every {
        match file {
            ImageFile::Png
            | ImageFile::Ppm
            | ImageFile::Pgm
            | ImageFile::Jpeg
            | ImageFile::JpegEncoded
            | ImageFile::Jp2
            | ImageFile::Mask
            | ImageFile::MaskPgm => {}
        }
    }
    every
}

/// Why a broker stopped serving before its worker said how the run ended.
#[derive(Debug, thiserror::Error)]
pub enum Stopped {
    /// The transport failed: the worker died, or the socket did.
    #[error(transparent)]
    Transport(#[from] confined_transport::TransportError),
    /// The worker sent a frame this build does not define.
    #[error("the confined worker sent a frame of kind {0:#04x}, which this build does not define")]
    Unrecognised(u8),
    /// The worker sent a frame of a kind this build defines, holding what no encoder of this
    /// build writes under it: too little, or bytes after its end (review 2385's W08).
    #[error("the confined worker sent a frame of kind {0:#04x} that this build did not write")]
    Malformed(u8),
    /// The worker sent more lines than a run is given (ADR 10414).
    #[error(
        "the confined worker said more than the {} bytes a run may print",
        Said::MOST
    )]
    SaidTooMuch,
}

/// The bytes of lines one run has printed, which the broker counts itself: every line reaches a
/// terminal, a log, or a window's memory in this process, and none of the three holds a worker
/// that never stops talking (ADR 10414).
#[derive(Debug, Default)]
struct Said {
    bytes: usize,
}

impl Said {
    /// The most bytes of lines a run prints. The longest honest run is a report as JSON with a
    /// few entries for each page, and this leaves a document of a million pages 256 bytes a page.
    const MOST: usize = 256 << 20;

    /// Counts `payload`, or ends the run at the bound.
    fn admit(&mut self, payload: &[u8]) -> Result<(), Stopped> {
        self.bytes = self.bytes.saturating_add(payload.len());
        if self.bytes > Self::MOST {
            return Err(Stopped::SaidTooMuch);
        }
        Ok(())
    }
}

/// Serves a worker the program `arguments` describes, from `world`, through `fences`, until it
/// says how the run ended; and answers with its exit status.
///
/// # Errors
///
/// [`Stopped`] where the worker ended without saying.
pub fn serve(
    host: &mut confined_transport::Host,
    world: &mut dyn World,
    fences: &Fences,
    arguments: &[String],
) -> Result<u8, Stopped> {
    host.send(answer::BEGIN, &Encoder::default().texts(arguments).0, None)?;
    let mut broker = Broker {
        host,
        world,
        fences,
        said: Said::default(),
        typed: Vec::new(),
    };
    loop {
        let (kind, payload) = broker.host.receive()?;
        match kind {
            ask::EXIT => {
                return match payload.as_slice() {
                    [code] => Ok(*code),
                    _ => Err(Stopped::Malformed(kind)),
                };
            }
            ask::PASS if !matches!(payload.as_slice(), [0 | 1]) => {
                return Err(Stopped::Malformed(kind));
            }
            ask::PASS => broker.pass()?,
            other => broker.common(other, &payload)?,
        }
    }
}

/// The outputs one pass opened, which the broker counts and names itself rather than take the
/// worker's requests as they come (review 2385's W06, ADR 4041).
///
/// Four rules. **No name is opened twice in a pass**: each open stages a hidden file of its own,
/// and the commit renames each onto the name, so a second open would silently replace the first.
/// **No more than [`Self::MOST_OPEN`] are open at once**: every open writer holds a descriptor
/// in this process, which is unconfined, and a worker that opened without closing would exhaust
/// them. **No more than [`Self::MOST_NAMED`] are opened in all**, each under a name of at most
/// [`Self::LONGEST_NAME`] bytes, because this process keeps every name until the pass ends. And
/// **no more than [`Self::MOST_WRITTEN`] bytes are written in all**, because the disk they go to is
/// the person's (ADR 10414).
#[derive(Debug, Default)]
struct OpenedSinks {
    /// Every name this pass opened.
    names: std::collections::HashSet<String>,
    /// How many of them are open now.
    open: usize,
    /// How many bytes were written to them together.
    written: u64,
}

impl OpenedSinks {
    /// The most outputs open at once. The verbs that write many (`split`, `images`, `render`)
    /// write one output per worker thread at a time, so a pass holds about as many open as the
    /// machine has hardware threads; this leaves room for 256 of them and stays a quarter below
    /// the 1 024 descriptors a process is usually allowed.
    const MOST_OPEN: usize = 256;

    /// The most outputs one pass opens: two for each page of the largest document this program
    /// reads. A chosen number, for the verb that writes a file for each image as well.
    const MOST_NAMED: usize = 2 * pdf_model::page::MOST_PAGES;

    /// The longest name an output has, in bytes: Linux's `PATH_MAX`, past which no file opens.
    const LONGEST_NAME: usize = 4096;

    /// The most bytes one pass writes: sixty-four gigabytes. No clause bounds an output; this is
    /// chosen far past what a document makes and short of a disk.
    const MOST_WRITTEN: u64 = 64 << 30;

    /// Counts `length` bytes about to be written, or refuses them.
    fn write(&mut self, length: usize) -> std::io::Result<()> {
        let written = self
            .written
            .saturating_add(u64::try_from(length).unwrap_or(u64::MAX));
        if written > Self::MOST_WRITTEN {
            return Err(std::io::Error::new(
                std::io::ErrorKind::QuotaExceeded,
                format!(
                    "the confined worker asked to write more than {} bytes in one pass",
                    Self::MOST_WRITTEN
                ),
            ));
        }
        self.written = written;
        Ok(())
    }

    /// Whether `name` may be opened now.
    fn admit(&self, name: &str) -> std::io::Result<()> {
        if name.len() > Self::LONGEST_NAME {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidFilename,
                format!(
                    "the confined worker asked to write a name of {} bytes, and a name has at \
                     most {}",
                    name.len(),
                    Self::LONGEST_NAME
                ),
            ));
        }
        if self.names.len() >= Self::MOST_NAMED {
            return Err(std::io::Error::new(
                std::io::ErrorKind::QuotaExceeded,
                format!(
                    "the confined worker asked to write more than {} outputs in one pass",
                    Self::MOST_NAMED
                ),
            ));
        }
        if self.names.contains(name) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!(
                    "the confined worker asked to write {name:?} a second time in one pass, which \
                     would replace the first silently"
                ),
            ));
        }
        if self.open >= Self::MOST_OPEN {
            return Err(std::io::Error::new(
                std::io::ErrorKind::QuotaExceeded,
                format!(
                    "the confined worker asked to hold more than {} outputs open at once",
                    Self::MOST_OPEN
                ),
            ));
        }
        Ok(())
    }

    /// Records that `name` was opened.
    fn opened(&mut self, name: String) {
        self.names.insert(name);
        self.open = self.open.saturating_add(1);
    }
}

/// The broker's half of one run.
struct Broker<'a> {
    /// The worker.
    host: &'a mut confined_transport::Host,
    /// This machine.
    world: &'a mut dyn World,
    /// What the command line named.
    fences: &'a Fences,
    /// What the worker has printed so far.
    said: Said,
    /// The passwords a person was asked for so far.
    typed: Vec<AskedFor>,
}

impl Broker<'_> {
    /// The most times one password is asked for in a run: three tries and no more (ADR 11374).
    const MOST_TRIES: usize = 3;

    /// Whether the command line gives a reason to ask for this password, and not too often.
    fn may_ask(&mut self, which: &AskedFor) -> std::io::Result<()> {
        let named = match which {
            AskedFor::ToOpen(path) => self.fences.names(path),
            AskedFor::New | AskedFor::NewAgain | AskedFor::Second | AskedFor::SecondAgain => {
                self.fences.chooses_a_password
            }
        };
        let before = self.typed.iter().filter(|asked| *asked == which).count();
        if !named || before >= Self::MOST_TRIES {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "the confined worker asked for a password the command line gives no reason to ask \
                 for, or too often",
            ));
        }
        self.typed.push(which.clone());
        Ok(())
    }

    /// One pass: the outputs it opens, until it ends.
    fn pass(&mut self) -> Result<(), Stopped> {
        // The broker's own reading of `-o -`, not the worker's word for it.
        let sinks = self.world.sinks(self.fences.to_stdout);
        let mut writers: Vec<Option<Box<dyn Write + Send + '_>>> = Vec::new();
        let mut opened = OpenedSinks::default();
        loop {
            let (kind, payload) = self.host.receive()?;
            match kind {
                ask::PASS_END | ask::SINKS_COMMIT if request::empty(&payload).is_none() => {
                    return Err(Stopped::Malformed(kind));
                }
                ask::PASS_END => return Ok(()),
                ask::SINKS_COMMIT => {
                    // Every writer the worker opened is closed before it commits — its pass
                    // dropped them when the verb returned — and a writer still open here is
                    // closed first, as a `BufWriter` flushes on the way out.
                    writers.clear();
                    opened.open = 0;
                    match sinks.commit() {
                        Ok(()) => self.host.send(answer::OK, &[], None)?,
                        Err(error) => self.host.send(answer::ERROR, &encode_error(&error), None)?,
                    }
                }
                ask::SINK_OPEN => {
                    let answer = match request::sink_open(&payload) {
                        Some(name) if self.fences.admits(&name) => opened
                            .admit(&name)
                            .and_then(|()| sinks.open(&name))
                            .map(|writer| {
                                opened.opened(name);
                                writers.push(Some(writer));
                                writers.len().saturating_sub(1)
                            }),
                        Some(name) => Err(std::io::Error::new(
                            std::io::ErrorKind::PermissionDenied,
                            format!(
                                "the confined worker asked to write {name:?}, which -o does not \
                                 name"
                            ),
                        )),
                        None => Err(unexpected()),
                    };
                    match answer {
                        Ok(id) => self.host.send(
                            answer::SINK,
                            &Encoder::default()
                                .number(u64::try_from(id).unwrap_or(u64::MAX))
                                .0,
                            None,
                        )?,
                        Err(error) => self.host.send(answer::ERROR, &encode_error(&error), None)?,
                    }
                }
                ask::SINK_DISCARD => {
                    // Only a name this pass opened, so a worker cannot have the broker remove a
                    // file it did not stage; the sinks themselves refuse any other.
                    let answer = match request::sink_open(&payload) {
                        Some(name) if opened.names.contains(&name) => sinks.discard(&name),
                        Some(name) => Err(std::io::Error::new(
                            std::io::ErrorKind::PermissionDenied,
                            format!(
                                "the confined worker asked to take back {name:?}, which this pass \
                                 did not open"
                            ),
                        )),
                        None => return Err(Stopped::Malformed(kind)),
                    };
                    match answer {
                        Ok(()) => self.host.send(answer::OK, &[], None)?,
                        Err(error) => self.host.send(answer::ERROR, &encode_error(&error), None)?,
                    }
                }
                ask::SINK_WRITE | ask::SINK_FLUSH | ask::SINK_CLOSE => {
                    let Some((id, data)) = request::sink(kind, &payload) else {
                        return Err(Stopped::Malformed(kind));
                    };
                    let Some(writer) = writers.get_mut(id) else {
                        return Err(Stopped::Unrecognised(kind));
                    };
                    if kind == ask::SINK_CLOSE {
                        // Dropped, as the in-process route drops its writer: a `BufWriter` flushes
                        // on the way out and has nobody to tell if that fails.
                        if writer.take().is_some() {
                            opened.open = opened.open.saturating_sub(1);
                        }
                        continue;
                    }
                    let done = match (writer.as_mut(), data) {
                        (None, _) => Err(std::io::Error::other("this output was closed")),
                        (Some(writer), Some(data)) => opened
                            .write(data.len())
                            .and_then(|()| writer.write_all(data)),
                        (Some(writer), None) => writer.flush(),
                    };
                    match done {
                        Ok(()) => self.host.send(answer::OK, &[], None)?,
                        Err(error) => self.host.send(answer::ERROR, &encode_error(&error), None)?,
                    }
                }
                other => self.common(other, &payload)?,
            }
        }
    }

    /// What the worker says and waits for no answer to. Its bytes are counted over the run (ADR 10414).
    fn hear(&mut self, kind: u8, payload: &[u8]) -> Result<(), Stopped> {
        self.said.admit(payload)?;
        // The worker's words reach the person's terminal, so they arrive escaped: a document the
        // worker read must not write an escape sequence there (review 2385's W02, ADR 4040).
        let words = || confined_transport::untrusted::lines(payload);
        if kind == ask::OUT {
            self.world.print(&words());
        } else if kind == ask::ERR {
            self.world.say(&words());
        } else if let Some((password, lost)) = request::to_compare(payload) {
            self.world.to_compare(&password, &lost);
        }
        Ok(())
    }

    /// Every request that is not about one pass's outputs.
    fn common(&mut self, kind: u8, payload: &[u8]) -> Result<(), Stopped> {
        let refused = |path: &Path, what: &str| {
            std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!(
                    "the confined worker asked for {}, which is not {what}",
                    path.display()
                ),
            )
        };
        let reply = match kind {
            ask::OUT | ask::ERR | ask::TO_COMPARE => return self.hear(kind, payload),
            ask::READ => match request::read(payload) {
                Some((how, path)) if self.fences.names(&path) => self.world.read(&path, how),
                Some((_, path)) => Err(refused(&path, "a file the command line names")),
                None => Err(unexpected()),
            },
            ask::DOCUMENT => {
                return match request::document(payload) {
                    Some((may, path)) if self.fences.names(&path) => self.document(&path, may),
                    Some((_, path)) => {
                        self.error(&refused(&path, "a document the command line names"))
                    }
                    None => self.error(&unexpected()),
                };
            }
            ask::TERMINAL | ask::ANSWER if request::empty(payload).is_none() => Err(unexpected()),
            ask::PASSWORD => match request::password(payload) {
                Some(fd) if self.fences.descriptors.contains(&fd) => {
                    self.world.password(fd).map(String::into_bytes)
                }
                Some(fd) => Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    format!(
                        "the confined worker asked for descriptor {fd}, which the command line \
                         does not name"
                    ),
                )),
                None => Err(unexpected()),
            },
            ask::MODIFIED => match request::modified(payload) {
                Some(path) if self.fences.names(&path) => {
                    Ok(seconds_of(self.world.modified(&path)))
                }
                Some(path) => Err(refused(&path, "a document the command line names")),
                None => Err(unexpected()),
            },
            ask::PASSWORD_LIST => match request::password_list(payload) {
                Some(path) if self.fences.password_list.as_ref() == Some(&path) => {
                    self.world.password_list(&path)
                }
                Some(path) => Err(refused(
                    &path,
                    "the list of passwords the command line names",
                )),
                None => Err(unexpected()),
            },
            ask::TYPED => match request::typed(payload) {
                Some(which) => self
                    .may_ask(&which)
                    .and_then(|()| self.world.ask_for_password(&which))
                    .map(|typed| match typed {
                        None => vec![0],
                        Some(typed) => [&[1], typed.as_bytes()].concat(),
                    }),
                None => Err(unexpected()),
            },
            ask::TERMINAL => Ok(vec![u8::from(self.world.is_terminal())]),
            ask::ANSWER => self.world.answer().map(String::into_bytes),
            ask::BESIDE => match request::beside(payload) {
                Some(path) if self.fences.beside(&path) => self.world.read_beside(&path),
                Some(path) => Err(refused(
                    &path,
                    "a plain file name beside the document, read under --resolve-external-data",
                )),
                None => Err(unexpected()),
            },
            ask::EXECUTE => return self.execute(payload),
            other => return Err(Stopped::Unrecognised(other)),
        };
        match reply {
            Ok(bytes) => self.host.send(answer::BYTES, &bytes, None)?,
            Err(error) => self.error(&error)?,
        }
        Ok(())
    }

    /// A tool run, where the configuration declares it (ADR 2141).
    fn execute(&mut self, payload: &[u8]) -> Result<(), Stopped> {
        let (kind, reply) = match decode_request(payload) {
            Some(request) if self.fences.admits_tool(&request) => {
                match self.world.execute(&request) {
                    Ok(result) => (answer::RESULT, encode_result(&result)),
                    Err(why) => (answer::REFUSED, Encoder::default().text(&why).0),
                }
            }
            Some(request) => (
                answer::REFUSED,
                Encoder::default()
                    .text(&format!(
                        "the confined worker asked to run {} as the tool {:?} at {:?}, \
                             which is not what the configuration declares for that site",
                        request.program.display(),
                        request.tool,
                        request.site
                    ))
                    .0,
            ),
            None => (
                answer::REFUSED,
                Encoder::default()
                    .text("the confined worker sent a tool request this build cannot read")
                    .0,
            ),
        };
        self.host.send(kind, &reply, None)?;
        Ok(())
    }

    /// A document: its descriptor where it is on disk and the worker has room for one, else its
    /// bytes.
    fn document(&mut self, path: &Path, may: bool) -> Result<(), Stopped> {
        let bytes = match self.world.document(path) {
            Ok(bytes) => bytes,
            Err(error) => return self.error(&error),
        };
        // Descriptor passing is Unix-only. The Windows CLI announces its in-process route;
        // a broker on a platform without descriptors can answer only with bytes.
        #[cfg(not(unix))]
        let _ = may;
        #[cfg(unix)]
        if may && let Some(descriptor) = bytes.descriptor() {
            let length = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            self.host.send(
                answer::DESCRIPTOR,
                &Encoder::default().number(length).0,
                Some(descriptor),
            )?;
            return Ok(());
        }
        let whole = bytes.read(0..bytes.len());
        self.host.send(answer::BYTES, &whole, None)?;
        Ok(())
    }

    /// An error, as the answer to the request just read.
    fn error(&mut self, error: &std::io::Error) -> Result<(), Stopped> {
        self.host.send(answer::ERROR, &encode_error(error), None)?;
        Ok(())
    }
}

/// Tells the broker how the run ended, which is the worker's last frame.
///
/// # Errors
///
/// Where the broker is gone.
pub fn exit(code: u8) -> std::io::Result<()> {
    Forwarded::tell(ask::EXIT, &[code])
}

#[cfg(test)]
mod tests {
    use super::{Encoder, Reading, ask, request};
    use super::{
        Fences, OpenedSinks, Said, Stopped, decode_error, decode_request, decode_result,
        encode_error,
    };
    use super::{encode_request, encode_result, seconds_of, written_at};
    use crate::tool::{Bounds, Delivery, Tool, ToolOutcome, ToolRequest, ToolResult};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::Duration;

    /// Review 2385's W08: every request the worker writes outside [`super::encode_request`] is
    /// read back as it was written, and refused with one byte more after it.
    #[test]
    fn a_request_with_a_byte_past_its_end_is_refused() {
        let path = Path::new("in.pdf");
        let tail = |mut bytes: Vec<u8>| {
            bytes.push(0);
            bytes
        };
        let read = Encoder::default().byte(1).path(path).0;
        assert_eq!(
            request::read(&read),
            Some((Reading::Whole, path.to_path_buf()))
        );
        assert_eq!(request::read(&tail(read)), None);
        let document = Encoder::default().byte(1).path(path).0;
        assert_eq!(
            request::document(&document),
            Some((true, path.to_path_buf()))
        );
        assert_eq!(request::document(&tail(document)), None);
        let password = Encoder::default().number(3).0;
        assert_eq!(request::password(&password), Some(3));
        assert_eq!(request::password(&tail(password)), None);
        let beside = Encoder::default().path(path).0;
        assert_eq!(request::beside(&beside), Some(path.to_path_buf()));
        assert_eq!(request::beside(&tail(beside)), None);

        let (password, lost) = ("secret", vec!["lost\tpress-assumed\t1\t".to_owned()]);
        let to_compare = Encoder::default().text(password).texts(&lost).0;
        assert_eq!(
            request::to_compare(&to_compare),
            Some((password.to_owned(), lost))
        );
        assert_eq!(request::to_compare(&tail(to_compare)), None);
        let modified = Encoder::default().path(path).0;
        assert_eq!(request::modified(&modified), Some(path.to_path_buf()));
        assert_eq!(request::modified(&tail(modified)), None);
        let open = Encoder::default().text("out.pdf").0;
        assert_eq!(request::sink_open(&open).as_deref(), Some("out.pdf"));
        assert_eq!(request::sink_open(&tail(open)), None);
        let write = Encoder::default().number(2).bytes(b"abc").0;
        assert_eq!(
            request::sink(ask::SINK_WRITE, &write),
            Some((2, Some(&b"abc"[..])))
        );
        assert_eq!(request::sink(ask::SINK_WRITE, &tail(write)), None);
        let flush = Encoder::default().number(2).0;
        assert_eq!(request::sink(ask::SINK_FLUSH, &flush), Some((2, None)));
        assert_eq!(request::sink(ask::SINK_FLUSH, &tail(flush)), None);
        assert_eq!(request::empty(&[]), Some(()));
        assert_eq!(request::empty(&[0]), None);
    }

    /// Review 2385's W06: a name the worker opened once in a pass is refused the second time,
    /// rather than staged twice and renamed twice.
    #[test]
    fn a_sink_opened_twice_in_a_pass_is_refused() {
        let mut opened = OpenedSinks::default();
        opened.admit("out.pdf").expect("the first open");
        opened.opened("out.pdf".to_owned());
        let refused = opened.admit("out.pdf").expect_err("the second open");
        assert_eq!(refused.kind(), std::io::ErrorKind::AlreadyExists);
        assert!(refused.to_string().contains("second time"), "{refused}");
    }

    /// Review 2385's W06: a worker that opens without closing is refused at a stated bound, below
    /// the descriptors a process is usually allowed.
    #[test]
    fn a_worker_cannot_hold_more_than_the_bound_open() {
        let mut opened = OpenedSinks::default();
        let mut admitted = 0;
        for page in 0..100_000 {
            let name = format!("page-{page}.pdf");
            if opened.admit(&name).is_err() {
                break;
            }
            opened.opened(name);
            admitted += 1;
        }
        assert_eq!(admitted, OpenedSinks::MOST_OPEN);
        const { assert!(OpenedSinks::MOST_OPEN < 1024) };
    }

    /// Review 3208's B14: what a pass opens and writes, and what a run prints, end at bounds this
    /// side holds, however small each request is.
    #[test]
    fn a_worker_s_requests_are_bounded_in_all_as_well_as_each() {
        let mut opened = OpenedSinks::default();
        let long = "x".repeat(OpenedSinks::LONGEST_NAME + 1);
        assert!(opened.admit(&long).is_err());
        let mut admitted = 0;
        for page in 0..=OpenedSinks::MOST_NAMED {
            let name = format!("{page}");
            if opened.admit(&name).is_err() {
                break;
            }
            opened.opened(name);
            opened.open = 0;
            admitted += 1;
        }
        assert_eq!(admitted, OpenedSinks::MOST_NAMED);

        let piece = 1 << 30;
        let whole = (0..1000)
            .take_while(|_| opened.write(piece).is_ok())
            .count();
        assert_eq!(whole, 64);

        let mut said = Said::default();
        let line = vec![b'x'; 1 << 20];
        let lines = (0..1000).take_while(|_| said.admit(&line).is_ok()).count();
        assert_eq!(lines, 256);
        assert!(matches!(said.admit(&line), Err(Stopped::SaidTooMuch)));
    }

    /// Review 2385's W02: what the worker prints reaches the broker's terminal escaped, its lines
    /// and tabs kept.
    #[test]
    fn a_worker_s_output_is_escaped_before_it_is_printed() {
        let shown = confined_transport::untrusted::lines(b"\x1b]0;t\x07title\tvalue\n");
        assert_eq!(shown, "\\u{1b}]0;t\\u{7}title\tvalue\n");
    }

    /// An error crosses as the sentence the other side would have printed (ADR 2140).
    #[test]
    fn an_error_crosses_as_its_own_sentence() {
        for error in [
            std::io::Error::from_raw_os_error(2),
            std::io::Error::new(std::io::ErrorKind::OutOfMemory, "no room for 9 bytes"),
            std::io::Error::from(std::io::ErrorKind::IsADirectory),
        ] {
            let crossed = decode_error(&encode_error(&error));
            assert_eq!(crossed.to_string(), error.to_string());
            assert_eq!(crossed.kind(), error.kind());
        }
    }

    fn tool() -> Tool {
        Tool {
            name: String::from("convert"),
            program: PathBuf::from("/usr/bin/convert"),
            args: vec![String::from("--site={site}"), String::from("--to={target}")],
            expects: String::from("application/pdf"),
            bounds: Bounds {
                timeout: Duration::from_millis(1500),
                output_limit: 1 << 20,
            },
        }
    }

    fn request(program: &str) -> ToolRequest {
        ToolRequest {
            id: String::from("embedded-file/12/0"),
            site: String::from("embedded-file"),
            tool: String::from("convert"),
            program: PathBuf::from(program),
            args: vec![
                String::from("--site=embedded-file"),
                String::from("--to=3b"),
            ],
            input: Arc::from(&b"%PDF-1.7"[..]),
            expects: String::from("application/pdf"),
            bounds: tool().bounds,
            delivery: Delivery::Stdout,
            subject: String::from("a.xml"),
        }
    }

    /// A request and a result cross whole, and a worker can run only what the operator declared.
    #[test]
    fn a_tool_crosses_whole_and_only_the_declared_one_is_admitted() {
        let asked = request("/usr/bin/convert");
        assert_eq!(decode_request(&encode_request(&asked)), Some(asked.clone()));
        let result = ToolResult {
            id: asked.id.clone(),
            outcome: ToolOutcome::Failed(String::from("exit 3")),
            output: Arc::from(&b"out"[..]),
            stderr: String::from("warning"),
            program: asked.program.clone(),
            digest: String::from("ab"),
        };
        assert_eq!(decode_result(&encode_result(&result)), Some(result));

        let fences = Fences {
            tools: vec![(String::from("embedded-file"), tool())],
            target: String::from("3b"),
            ..Fences::default()
        };
        assert!(fences.admits_tool(&asked));
        assert!(!fences.admits_tool(&request("/bin/sh")));
        let mut other_site = asked.clone();
        other_site.site = String::from("elsewhere");
        assert!(!fences.admits_tool(&other_site));
        let mut other_args = asked;
        other_args.args.push(String::from("-rf"));
        assert!(!fences.admits_tool(&other_args));
    }

    /// An output is a name `-o` expands to, or one `images` derives from such a name, and nothing
    /// else.
    #[test]
    fn an_output_is_a_name_the_pattern_or_the_image_verb_derives() {
        let fences = Fences {
            outputs: vec!["out/img-%d.png".parse().expect("a pattern")],
            ..Fences::default()
        };
        for admitted in ["out/img-3.png", "out/img-3.png.jpg", "out/img-3.mask.png"] {
            assert!(fences.admits(admitted), "{admitted}");
        }
        for refused in [
            "out/img-3.sh",
            "img-3.png",
            "out/img-3.mask.sh",
            "out/../img-3.png",
        ] {
            assert!(!fences.admits(refused), "{refused}");
        }
        let native = Fences {
            outputs: vec!["img-%d".parse().expect("a pattern")],
            ..Fences::default()
        };
        for admitted in ["img-1", "img-1.jp2", "img-1.mask.pgm"] {
            assert!(native.admits(admitted), "{admitted}");
        }
        assert!(!native.admits("img-1.exe"));
    }

    /// A document's time crosses in whole seconds, and an unknown one crosses as nothing.
    #[test]
    fn the_time_a_document_was_written_crosses_in_whole_seconds() {
        let at = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let finer = at + Duration::from_millis(250);
        assert_eq!(written_at(&seconds_of(Some(finer))), Some(at));
        assert_eq!(written_at(&seconds_of(None)), None);
        let before = std::time::UNIX_EPOCH - Duration::from_secs(1);
        assert_eq!(written_at(&seconds_of(Some(before))), None);
        assert_eq!(written_at(&[1, 2, 3]), None);
    }

    /// A file beside the document is one name in its directory and nothing further.
    #[test]
    fn beside_the_document_is_one_name_in_its_directory() {
        let fences = Fences {
            beside: Some(PathBuf::from("docs")),
            named: vec![PathBuf::from("docs/in.pdf")],
            ..Fences::default()
        };
        assert!(fences.beside(Path::new("docs/data.bin")));
        assert!(!fences.beside(Path::new("docs/sub/data.bin")));
        assert!(!fences.beside(Path::new("/etc/passwd")));
        assert!(!fences.beside(Path::new("docs/../secret")));
        assert!(fences.names(Path::new("docs/in.pdf")));
        assert!(!fences.names(Path::new("docs/other.pdf")));
    }
}
