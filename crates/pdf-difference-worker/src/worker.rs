//! The worker's half: lock this process up, take one document or two, and answer about them.

use std::io::Write as _;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use confined_transport::ceiling;
use confined_transport::frame;
use confined_transport::link::{Link, ReceivedDescriptor, Source as _};
use pdf_difference::{Baselines, Budget, Survey};
use pdf_model::Pages;
use pdf_render::Interrupt;
use pdf_sandbox::lockdown::{Confinement, Profile};
use pdf_syntax::{Document, FileBytes, Limits};

use crate::wire::{self, Held, Opening};
use crate::{IDENTITY, WORKER_PROGRAM};

/// How long one answer may be worked on before it is given as far as it got.
///
/// A dense page of a map takes some seconds in both versions; a page that takes longer than this is
/// one a person has long scrolled past. What was not reached is said to be unseen. The host's own
/// bound is past this one and is for a worker that does not come back to look.
const AN_ANSWER: Duration = Duration::from_secs(20);

/// The most threads a page is drawn on.
///
/// The comparison runs beside the drawing of the page a person looks at, which has the machine first.
const MOST_THREADS: usize = 2;

/// The stack of each of those threads, stated rather than defaulted, as the other drawing workers do.
const DRAWING_STACK: usize = 2 << 20;

/// What the comparison itself may claim beside the document: two versions of a page, each drawn with
/// what lies over it and without, at a sheet of A0's 32 million dots and four bytes for each.
const DRAWN: u64 = 4 * (32 << 20) * 4;

/// How many copies of the frame that holds the document live at once: the frame's and the document's.
const COPIES: std::num::NonZeroU64 = std::num::NonZeroU64::MIN.saturating_add(1);

/// Locks this process up, says so, and answers until the input ends.
///
/// # Errors
///
/// Where the process could not be locked up, in which case it has read nothing, or where the pipe
/// failed.
pub fn serve() -> Result<(), std::io::Error> {
    let (confinement, most) = confine()?;
    let mut out = std::io::stdout();
    out.write_all(&confined_transport::greeting::encode(
        &IDENTITY,
        confinement,
    ))?;
    out.flush()?;
    let mut input = Link::stdin(WORKER_PROGRAM);
    let mut compared = Opened::Nothing;
    while let Some(asked) = read(&mut input, most)? {
        let (kind, payload) = match answer(&mut compared, asked) {
            Ok(answer) => answer,
            Err(why) => (wire::FRAME_REFUSED, why.into_bytes()),
        };
        out.write_all(&frame::header(kind, payload.len()))?;
        out.write_all(&payload)?;
        out.flush()?;
    }
    Ok(())
}

/// What this process was given to compare.
enum Opened {
    /// Nothing yet.
    Nothing,
    /// One document, and the versions of it that somebody signed.
    Signed(Box<(Document, Baselines)>),
    /// Two documents, the earlier first.
    Two(Box<(Document, Document)>),
}

/// One frame of the host's.
struct Question {
    kind: u8,
    /// `None` where it is longer than this process has room for.
    payload: Option<Vec<u8>>,
    descriptors: Vec<ReceivedDescriptor>,
}

fn read(input: &mut Link, most: u64) -> Result<Option<Question>, std::io::Error> {
    let mut header = [0; frame::HEADER_LEN];
    let mut descriptors = Vec::new();
    match input.fill(&mut header, &mut descriptors) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let (kind, length) = frame::parse_header(header)
        .ok_or_else(|| std::io::Error::other("a frame this build does not define"))?;
    let mut payload = Vec::new();
    let fits = u64::try_from(length).is_ok_and(|length| length <= most)
        && payload.try_reserve_exact(length).is_ok();
    if !fits {
        input.skip(length)?;
        return Ok(Some(Question {
            kind,
            payload: None,
            descriptors: Vec::new(),
        }));
    }
    payload.resize(length, 0);
    input.fill(&mut payload, &mut descriptors)?;
    Ok(Some(Question {
        kind,
        payload: Some(payload),
        descriptors,
    }))
}

/// The answer to one question, as a frame's kind and payload, or the sentence that says why there is
/// none.
fn answer(compared: &mut Opened, asked: Question) -> Result<(u8, Vec<u8>), String> {
    let payload = asked
        .payload
        .ok_or("the document is larger than there is room for here")?;
    match asked.kind {
        wire::FRAME_OPEN => {
            let opening = wire::decode_open(&payload).ok_or("a frame that holds no document")?;
            let document = opened(&opening, asked.descriptors)?;
            // What is compared is held once from here on.
            drop(payload);
            let (baselines, survey) = in_time(|budget| {
                let baselines = Baselines::of(&document, budget);
                let survey = Survey::of(&baselines);
                (baselines, survey)
            })?;
            *compared = Opened::Signed(Box::new((document, baselines)));
            Ok((wire::FRAME_SURVEY, pdf_difference::wire::survey(&survey)))
        }
        wire::FRAME_LOOK => {
            let page = wire::decode_look(&payload).ok_or("a question that names no page")?;
            let Opened::Signed(signed) = compared else {
                return Err("a page was asked for before any document".to_owned());
            };
            let (document, baselines) = &**signed;
            let seen = in_time(|budget| baselines.look(document, page, budget))?;
            Ok((wire::FRAME_SEEN, pdf_difference::wire::seen(&seen)))
        }
        wire::FRAME_OPEN_TWO => {
            let (was, is) =
                wire::decode_two(&payload).ok_or("a frame that does not hold two documents")?;
            let two = (opened(&was, asked.descriptors)?, opened(&is, Vec::new())?);
            drop(payload);
            let pages = (Pages::new(&two.0).len(), Pages::new(&two.1).len());
            *compared = Opened::Two(Box::new(two));
            Ok((wire::FRAME_PAGES, wire::encode_pages(pages)))
        }
        wire::FRAME_BESIDE => {
            let (page, expected) =
                wire::decode_beside(&payload).ok_or("a question that names no page")?;
            let found = of_both(compared, page, |was, is, budget| {
                pdf_difference::beside(was, is, expected, budget)
            })?;
            Ok((wire::FRAME_FOUND, pdf_difference::wire::beside(&found)))
        }
        wire::FRAME_DRAW => {
            let page = wire::decode_look(&payload).ok_or("a question that names no page")?;
            let drawn = of_both(compared, page, pdf_difference::drawn)?;
            let drawn = drawn.map_or_else(Vec::new, |drawn| pdf_difference::wire::drawn(&drawn));
            Ok((wire::FRAME_DRAWN, drawn))
        }
        kind => Err(format!("a question of kind {kind}, which there is not")),
    }
}

/// One page of two documents, each with the page itself.
type Side<'a> = (&'a Document, &'a pdf_model::Page);

/// What `of` finds on page `page` of both documents.
fn of_both<T: Send>(
    compared: &Opened,
    page: usize,
    of: impl FnOnce(Side<'_>, Side<'_>, &Budget) -> Option<T> + Send,
) -> Result<Option<T>, String> {
    let Opened::Two(two) = compared else {
        return Err("a page was asked for before any document".to_owned());
    };
    let (was, is) = &**two;
    in_time(|budget| {
        let (then, now) = (Pages::new(was).get(page)?, Pages::new(is).get(page)?);
        of((was, &then), (is, &now), budget)
    })
}

/// Opens the document a frame holds or came beside.
fn opened(opening: &Opening<'_>, descriptors: Vec<ReceivedDescriptor>) -> Result<Document, String> {
    let bytes = match opening.document {
        Held::Bytes(bytes) => FileBytes::from(bytes.to_vec()),
        Held::OnDisk(length) => from_disk(descriptors, length)?,
    };
    Document::open_with_password(bytes, Limits::DEFAULT, opening.password)
        .map_err(|error| error.to_string())
}

#[cfg(unix)]
fn from_disk(descriptors: Vec<ReceivedDescriptor>, length: u64) -> Result<FileBytes, String> {
    // The first: a frame carries one document. Anything after it is closed with the list.
    let descriptor = descriptors
        .into_iter()
        .next()
        .ok_or("the document was said to be on disk, and no file came with it")?;
    FileBytes::from_handle(std::fs::File::from(descriptor), length)
        .map_err(|_| "the document is longer than this process can address".to_owned())
}

/// Off Unix no open file crosses the pipe, and the host sends the bytes.
#[cfg(not(unix))]
fn from_disk(_: Vec<ReceivedDescriptor>, _: u64) -> Result<FileBytes, String> {
    Err("the document was said to be on disk, and no file crosses this pipe".to_owned())
}

/// Does `work` on a thread with the stack a page is interpreted on, and ends it after [`AN_ANSWER`]:
/// the clock is looked at between two steps, and the interrupt raised from here inside a drawing.
fn in_time<T: Send>(work: impl FnOnce(&Budget) -> T + Send) -> Result<T, String> {
    let interrupt = Interrupt::default();
    let raised = interrupt.clone();
    std::thread::scope(|scope| {
        let (done, waiting) = channel::<()>();
        // Without a name: giving one is a system call the lock does not let through.
        let working = std::thread::Builder::new()
            .stack_size(pdf_model::own_threads::STACK)
            .spawn_scoped(scope, move || {
                let until = std::time::Instant::now().checked_add(AN_ANSWER);
                let budget = Budget::new(Budget::STEPS, until).interruptible(interrupt);
                let found = work(&budget);
                drop(done);
                found
            })
            .map_err(|error| format!("no thread could be had: {error}"))?;
        if waiting.recv_timeout(AN_ANSWER) == Err(RecvTimeoutError::Timeout) {
            raised.raise();
        }
        working
            .join()
            .map_err(|_| "the comparison stopped at a fault of its own".to_owned())
    })
}

/// Locks this process up, and says what that settled and the longest question there is room for.
///
/// The order is the drawing workers' (`viewer_confined::worker::confine`), for its reasons: what can
/// only be asked while there is a file system is asked first, and the pool is built behind the lock so
/// that every thread of it is behind it too. **The picture decoders are in this process**, so a scan
/// is read here and not refused.
fn confine() -> Result<(Confinement, u64), std::io::Error> {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    pdf_font::substitute::no_machine_fonts();
    pdf_font::provider::faces_come_from(confined_transport::link::ask_the_host);
    confined_transport::link::requests_go_to_the_host(WORKER_PROGRAM);
    // One thread where the spawner did not limit the allocator's arenas, which `glibc` would size from
    // a file nobody can open here (ADR 1804). Windows has neither.
    let arenas_limited = cfg!(windows)
        || std::env::var("MALLOC_ARENA_MAX")
            .ok()
            .and_then(|limit| limit.parse::<u32>().ok())
            .is_some_and(|limit| limit > 0);
    let threads = if arenas_limited {
        std::thread::available_parallelism()
            .map_or(1, std::num::NonZero::get)
            .min(MOST_THREADS)
    } else {
        1
    };
    let already = ceiling::address_space_in_use();
    let confinement =
        pdf_sandbox::lockdown::apply_for(Profile::Interpreter).map_err(std::io::Error::other)?;
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .stack_size(DRAWING_STACK)
        .build_global()
        .map_err(std::io::Error::other)?;
    let stacks = threads
        .saturating_mul(DRAWING_STACK)
        .saturating_add(pdf_model::own_threads::STACK);
    let beside = DRAWN.saturating_add(u64::try_from(stacks).unwrap_or(u64::MAX));
    let most = ceiling::message_budget(confinement.address_space_limit, already, beside, COPIES);
    Ok((confinement, most))
}
