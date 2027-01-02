//! What a window asks by a method ([`Method`]), answered; and the pages that are read for a list beside the
//! page, each on a thread of its own while the window goes on.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pdf_model::progress::Speculation;
use viewer_core::{
    CommentsOfPage, CommentsReader, Holding, PageWords, PictureOf, StepPlace, Viewer, WordsReader,
};

use super::BESIDE_STACK;
use crate::by_method::name_of;
use crate::protocol;
use crate::{About, Answered, Method, Past, ProtocolError, Standing, Under};

/// How long a page is read on that nobody asks for any more. A host asks again every few milliseconds.
const NOBODY_WAITS_AFTER: Duration = Duration::from_millis(500);

/// How many pages that were read wait for whoever asked: one for each list a window has.
const MOST_READ: usize = 4;

/// The pages read for the lists beside the page.
#[derive(Debug, Default)]
pub(super) struct Readings {
    words: Option<Known<WordsReader, PageWords>>,
    comments: Option<Known<CommentsReader, CommentsOfPage>>,
    /// The one being read.
    running: Option<Running>,
    /// Those that were and wait to be asked for again, the oldest first.
    read: Vec<(Method, Answered)>,
}

/// What the host was told of one kind of a document's pages, so that after an edit only the page it
/// changed is read again.
#[derive(Debug)]
struct Known<R, P> {
    reader: R,
    /// The count that names the state the reader is of.
    count: u64,
    /// What each page's answer is called, and what it listed.
    pages: BTreeMap<usize, (u64, P)>,
}

/// A page on its thread.
#[derive(Debug)]
struct Running {
    method: Method,
    arrives: Receiver<Answered>,
    thread: JoinHandle<()>,
    stop: Speculation,
    asked: Instant,
}

impl Readings {
    /// Answers the question `bytes` are, as the payload of its frame.
    pub(super) fn asked(
        &mut self,
        viewer: &mut Viewer,
        bytes: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        let (method, known) = protocol::decode_method(bytes)?;
        let answer = match at_once(viewer, &method) {
            Some(answer) => answer,
            None if self.stands(viewer, &method, known) => return Ok(protocol::still_stands()),
            None => self.beside(viewer, method.clone()),
        };
        let written = protocol::encode_answered(&answer, known);
        let name = if written == protocol::still_stands() {
            known
        } else {
            name_of(protocol::body_of_answered(&written))
        };
        self.told(&method, &answer, name);
        Ok(written)
    }

    /// Whether the page `method` asks for reads as it did when the host was given the answer it calls
    /// `known`.
    fn stands(&mut self, viewer: &Viewer, method: &Method, known: u64) -> bool {
        match method {
            Method::Words(page) => {
                let count = front(viewer, Viewer::words_count);
                let moved = |now: &WordsReader, then: &WordsReader, page: &PageWords| {
                    now.has_moved(then, page)
                };
                is_now(&mut self.words, count, || viewer.words(), moved);
                names(self.words.as_ref(), *page) == Some(known)
            }
            Method::Comments(page) => {
                let count = front(viewer, Viewer::past_count);
                let moved = |now: &CommentsReader, then: &CommentsReader, page: &CommentsOfPage| {
                    now.has_moved(then, page)
                };
                is_now(&mut self.comments, count, || viewer.comments(), moved);
                names(self.comments.as_ref(), *page) == Some(known)
            }
            _ => false,
        }
    }

    /// Notes what the host is told of a page, in the answer called `name`.
    fn told(&mut self, method: &Method, answer: &Answered, name: u64) {
        match (method, answer) {
            (Method::Words(page), Answered::Words(Some(words))) => {
                if let Some(known) = &mut self.words {
                    known.pages.insert(*page, (name, words.emptied()));
                }
            }
            (Method::Comments(page), Answered::Comments(Some(comments))) => {
                if let Some(known) = &mut self.comments {
                    known.pages.insert(*page, (name, comments.emptied()));
                }
            }
            _ => {}
        }
    }

    /// The answer that is read beside the page that shows, or that it is not read yet.
    fn beside(&mut self, viewer: &mut Viewer, method: Method) -> Answered {
        self.take_in();
        if let Some(at) = self.read.iter().position(|(read, _)| *read == method) {
            return self.read.remove(at).1;
        }
        if let Some(running) = &mut self.running {
            if running.method == method {
                running.asked = Instant::now();
            } else if running.asked.elapsed() > NOBODY_WAITS_AFTER {
                running.stop.cancel();
            }
            return Answered::Later;
        }
        let Some((stop, read)) = self.reading(viewer, &method) else {
            return nothing(&method);
        };
        let (sends, arrives) = std::sync::mpsc::sync_channel(1);
        // Unnamed: naming a thread is a `prctl` the confinement forbids, and the worker dies of it.
        let started = std::thread::Builder::new()
            .stack_size(BESIDE_STACK)
            .spawn(move || {
                // A worker whose loop has ended has nobody to give the answer to.
                let _ = sends.send(read());
            });
        match started {
            Ok(thread) => {
                self.running = Some(Running {
                    method,
                    arrives,
                    thread,
                    stop,
                    asked: Instant::now(),
                });
                Answered::Later
            }
            // not a repair: this process is refused a thread, and the list goes without the page.
            Err(_refused) => nothing(&method),
        }
    }

    /// Takes in the page that was being read, where it is.
    fn take_in(&mut self) {
        let Some(running) = &self.running else {
            return;
        };
        let answer = match running.arrives.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return,
            // Its thread ended without a word, which a page may do to it.
            Err(TryRecvError::Disconnected) => nothing(&running.method),
        };
        let Some(running) = self.running.take() else {
            return;
        };
        // It has said all it had to say. Waited for, so that its stack is free before the next one's.
        let _ = running.thread.join();
        if running.stop.is_cancelled() {
            return;
        }
        if self.read.len() >= MOST_READ {
            self.read.remove(0);
        }
        self.read.push((running.method, answer));
    }

    /// How `method`'s page is read, and what stops that.
    fn reading(
        &self,
        viewer: &mut Viewer,
        method: &Method,
    ) -> Option<(Speculation, Box<dyn FnOnce() -> Answered + Send>)> {
        match method {
            Method::Words(page) => {
                let (reader, page) = (self.words.as_ref()?.reader.again(), *page);
                Some((
                    reader.stop(),
                    Box::new(move || Answered::Words(reader.read(page))),
                ))
            }
            Method::Comments(page) => {
                let (reader, page) = (self.comments.as_ref()?.reader.again(), *page);
                Some((
                    reader.stop(),
                    Box::new(move || Answered::Comments(reader.read(page))),
                ))
            }
            Method::Places {
                page,
                needle,
                matching,
            } => {
                let (reader, needle) = (viewer.words()?, Arc::clone(needle));
                let (page, matching) = (*page, *matching);
                Some((
                    reader.stop(),
                    Box::new(move || Answered::Places(reader.places(page, &needle, matching))),
                ))
            }
            Method::Picture(what) => {
                let reader = match what {
                    PictureOf::Page(document, page) => {
                        let (reader, page) = (viewer.pages_reader(*document)?, *page);
                        return Some((
                            reader.stop(),
                            Box::new(move || Answered::Picture(reader.read(page).map(Arc::new))),
                        ));
                    }
                    PictureOf::Step(document, at) => match viewer.step_place(*document, *at) {
                        StepPlace::At(reader) => *reader,
                        StepPlace::Nowhere | StepPlace::Gone => return None,
                    },
                    PictureOf::FirstPage(document) => viewer.first_page_of(*document)?,
                };
                Some((
                    reader.stop(),
                    Box::new(move || Answered::Picture(reader.read().map(Arc::new))),
                ))
            }
            _ => None,
        }
    }
}

/// What `count` says of the document in front.
fn front(viewer: &Viewer, count: fn(&Viewer, viewer_core::DocumentId) -> u64) -> u64 {
    viewer
        .in_front()
        .map_or(0, |front| count(viewer, front.document()))
}

/// Brings `known` to the state `count` names, without the pages that have `moved` since.
fn is_now<R, P>(
    known: &mut Option<Known<R, P>>,
    count: u64,
    reader: impl FnOnce() -> Option<R>,
    moved: impl Fn(&R, &R, &P) -> bool,
) {
    if known.as_ref().is_some_and(|known| known.count == count) {
        return;
    }
    let Some(reader) = reader() else {
        *known = None;
        return;
    };
    let mut pages = BTreeMap::new();
    if let Some(mut earlier) = known.take() {
        earlier
            .pages
            .retain(|_, (_, page)| !moved(&reader, &earlier.reader, page));
        pages = earlier.pages;
    }
    *known = Some(Known {
        reader,
        count,
        pages,
    });
}

/// What the answer of page `page` was called.
fn names<R, P>(known: Option<&Known<R, P>>, page: usize) -> Option<u64> {
    known?.pages.get(&page).map(|(name, _)| *name)
}

/// The answer that there is no such page.
fn nothing(method: &Method) -> Answered {
    match method {
        Method::Words(_) => Answered::Words(None),
        Method::Places { .. } => Answered::Places(None),
        Method::Comments(_) => Answered::Comments(None),
        _ => Answered::Picture(None),
    }
}

/// What the viewer answers without reading a page, or `None` where one is read for it.
fn at_once(viewer: &mut Viewer, method: &Method) -> Option<Answered> {
    Some(match method {
        Method::Standing(document) => {
            let document = *document;
            Answered::Standing(Arc::new(Standing {
                past_count: viewer.past_count(document),
                words_count: viewer.words_count(document),
                information_count: viewer.information_count(document),
                pages_put_in: viewer.pages_put_in(document),
                states: viewer.states_of(document),
                report_is_made: viewer.report_is_made(document),
                report_waits: viewer.report_waits(),
                checks_signatures: viewer.checks_signatures(),
                may_have_something_to_say: viewer.may_have_something_to_say(document),
                holds_a_signature: viewer.holds_a_signature(document),
                was_signed: viewer.was_signed(document),
                is_comparable: viewer.file_to_compare(document).is_some(),
                went_on_over_a_certification: viewer.went_on_over_a_certification(document),
                selected_words: viewer.selected_words(document),
                undrawn: viewer.undrawn(),
                marks: viewer.marks(document),
            }))
        }
        Method::About(document) => Answered::About(Arc::new(About {
            facts: viewer.facts(*document),
            report: viewer.report(*document),
            signed: viewer.signed().to_vec(),
            revocation_wanted: viewer.revocation_wanted(*document).to_vec(),
            own_certificate: viewer.own_certificate().map(<[u8]>::to_vec),
            identifier: viewer.identifier_of(*document),
            reference_refusals: viewer.reference_refusals().to_vec(),
        })),
        Method::Past(document) => Answered::Past(Arc::new(Past {
            count: viewer.past_count(*document),
            entries: viewer.past(*document),
        })),
        Method::EarlierStates(document) => {
            Answered::EarlierStates(Arc::new(viewer.earlier_states(*document)))
        }
        Method::PageNames(document) => Answered::PageNames(viewer.page_names(*document).into()),
        Method::ShownAt(place) => Answered::ShownAt(viewer.shown_at(*place)),
        Method::SignatureMarks => Answered::SignatureMarks(viewer.signature_marks().into()),
        Method::Refuses(operation, annotation) => {
            Answered::Refuses(viewer.refuses(*operation, *annotation))
        }
        Method::Under(holding) => {
            let link = viewer.link(*holding);
            let leads = match holding {
                Holding::Object(object) => Some(*object),
                Holding::At(_) => link,
            };
            Answered::Under(Under {
                link,
                address: leads.and_then(|link| viewer.address_of(link)),
                signature: viewer.signature(*holding),
            })
        }
        Method::NoteSays(note) => Answered::NoteSays(viewer.note_says(*note)),
        Method::MatchAs(matching) => {
            viewer.match_as(*matching);
            Answered::MatchesSo
        }
        // Each has a frame of its own, and no question of this frame is read as one.
        Method::UndoAndRedo(_) | Method::Allowed(_) | Method::MarkedPages(_) => Answered::MatchesSo,
        Method::Words(_) | Method::Places { .. } | Method::Comments(_) | Method::Picture(_) => {
            return None;
        }
    })
}
