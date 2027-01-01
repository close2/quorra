//! Every comment of a document in one list that reads along (ADRs 11378 to 11380).
//!
//! Three windows draw it and none of them holds an opinion about it. A window that has the list on the
//! screen calls [`CommentList::attend`] as it places anything and, while
//! [`CommentList::wants_a_look`], every [`LOOK`]; then it carries [`CommentList::take_changes`] into its
//! own list, brings [`CommentList::take_top`] to the top, and shows [`CommentList::status`].
//!
//! **Nothing is read before the list is seen.** A thread then reads page by page, the page in view
//! first; what arrived stays when a person turns to another panel, and the rest is read when they come
//! back. After an edit the pages it moved are read again and no other.
//!
//! **It reads along** with the page until a person scrolls it, which presses the pin in.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, CommentsOfPage, CommentsReader, DocumentId, Holding, Query};
use viewer_seat::Seat;

use crate::answering::Answering;

mod acts;
mod entry;
pub mod in_a_window;
mod search;
#[cfg(test)]
mod tests;
mod walk;

pub use acts::{Act, Came, ShownAct, State, Swatch};
pub use entry::Entry;
pub use search::Offer;

use search::Sought;
use walk::{Read, Walk};

/// How often a window looks at a list that waits for something.
///
/// Ten times a second: pages arrive in handfuls, so the rows move ten times a second at most, and a
/// person sees the first of them as soon as they have turned to the list.
pub const LOOK: Duration = Duration::from_millis(100);

/// How long the place gone to is ringed.
const FLASH: Duration = Duration::from_millis(700);

/// How long the ring waits for a page that is still being read.
const FLASH_WAITS: Duration = Duration::from_secs(10);

/// The most comments the list holds.
pub const MOST_COMMENTS: usize = 100_000;

/// The most bytes of words it holds.
const MOST_WORDS: usize = 64 << 20;

/// What the line over the list says while nothing is typed in it.
pub const SEARCH_HINT: &str = "Search comments, or by:, kind:, is:open";

/// What the switch that holds the list still is called.
pub const PIN: &str = "Hold still";

/// What it does.
pub const PIN_TIP: &str = "The list stays where it is instead of following the page. Scrolling it \
                           switches this on.";

/// What the switch for the page is called.
pub const PALE: &str = "Pale on the page";

/// What it does.
pub const PALE_TIP: &str = "Comments the search leaves out are drawn pale on the page. Nothing in the \
                            document changes.";

/// What the list says in a window whose viewer runs confined, which has no reading of the comments on
/// its wire.
pub const CONFINED: &str = "The list of comments is not available in a confined window.";

/// A row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowId {
    /// The name of a page, over its comments.
    Heading(usize),
    /// A comment: its page, and its place among all of that page's.
    Comment(usize, usize),
}

impl RowId {
    /// The page it is of.
    #[must_use]
    pub const fn page(self) -> usize {
        match self {
            Self::Heading(page) | Self::Comment(page, _) => page,
        }
    }
}

/// What a row shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    /// The page the comments below are on, as a person calls it.
    Heading(String),
    /// A comment.
    Comment(Arc<Entry>),
}

/// Rows of a window's list to be replaced: at `at`, `removed` go and `added` come. Carried out in their
/// order, they bring a list to [`CommentList::rows`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    /// Where.
    pub at: usize,
    /// How many rows go.
    pub removed: usize,
    /// How many come.
    pub added: usize,
}

/// A page that was read.
#[derive(Debug)]
struct Held {
    entries: Vec<Arc<Entry>>,
    more: usize,
    of: CommentsOfPage,
    /// An edit may have changed it since: it is shown as it was until it is read again.
    stale: bool,
}

/// The ring round a comment gone to.
#[derive(Debug, Clone, Copy)]
struct Flash {
    comment: ObjectId,
    asked: Instant,
    /// Since when its place is in sight.
    since: Option<Instant>,
}

/// The list of one document in one window. See the [module](self).
#[derive(Debug, Default)]
pub struct CommentList {
    pages: BTreeMap<usize, Held>,
    reader: Option<Arc<CommentsReader>>,
    walk: Option<Walk>,
    /// [`Seat::past_count`] as the reader found it.
    past: u64,
    rows: Vec<RowId>,
    changes: Vec<Change>,
    held: usize,
    weight: usize,
    /// One of the two bounds was met, and nothing more is read.
    full: bool,
    text: String,
    sought: Sought,
    pale: bool,
    /// What the page was last told to draw pale.
    paled: Vec<ObjectId>,
    pinned: bool,
    /// The row a window is to bring to its top.
    top: Option<usize>,
    /// The page last seen in view.
    page: Option<usize>,
    /// The page the list itself brought into view, which it does not then run after.
    went_to: Option<usize>,
    current: Option<ObjectId>,
    chosen: BTreeSet<ObjectId>,
    /// Where a run of rows chosen together begins.
    anchor: Option<ObjectId>,
    flash: Option<Flash>,
    /// A step that waits for the pages between here and there to be read: whether it goes onward.
    step: Option<bool>,
}

/// Where a step from comment to comment ended ([`CommentList::take_step`]).
#[derive(Debug)]
pub enum Stepped {
    /// At a comment: what brings the page there.
    To(Command),
    /// Nowhere: the sentence that says so.
    Nowhere(&'static str),
}

impl CommentList {
    /// The list brought up to the document in front, the first time by beginning to read it. Whether
    /// anything a window shows of it may have changed.
    pub fn attend(&mut self, viewer: &Seat, document: DocumentId) -> bool {
        let mut changed = self.flash_moves(viewer);
        let Answer::Page { index: page, .. } = Answering::query(viewer, Query::CurrentPage) else {
            return changed;
        };
        let past = viewer.past_count(document);
        if self.reader.is_none() || past != self.past {
            self.read_anew(viewer);
            self.past = past;
            changed = true;
        }
        if self.walk.is_none() && !self.full {
            self.go_on(page);
        }
        if let Some(walk) = &self.walk {
            walk.nearer(page);
        }
        changed |= self.take_in();
        if self.page != Some(page) {
            self.page = Some(page);
            if self.went_to != Some(page) {
                self.went_to = None;
                if !self.pinned {
                    self.follow_the_page();
                }
            }
            changed = true;
        }
        changed
    }

    /// Whether the window is to look again after [`LOOK`], though nothing else happens.
    #[must_use]
    pub const fn wants_a_look(&self) -> bool {
        self.walk.is_some() || self.flash.is_some() || self.step.is_some()
    }

    /// The person turned to another panel, or another document came to the front: the reading stops.
    pub fn leave(&mut self) {
        self.walk = None;
        self.step = None;
    }

    /// A new reader, and which of the pages held an edit may have moved.
    fn read_anew(&mut self, viewer: &Seat) {
        self.walk = None;
        let Some(reader) = viewer.comments() else {
            return;
        };
        if let Some(earlier) = &self.reader {
            for held in self.pages.values_mut() {
                held.stale |= reader.has_moved(earlier, &held.of);
            }
        }
        let count = reader.page_count();
        while let Some((&last, _)) = self.pages.last_key_value()
            && last >= count
        {
            self.put(last, None);
        }
        self.reader = Some(Arc::new(reader));
    }

    /// A thread at what is not read yet, where anything is not.
    fn go_on(&mut self, near: usize) {
        let Some(reader) = &self.reader else {
            return;
        };
        let unread: BTreeSet<usize> = (0..reader.page_count())
            .filter(|page| self.pages.get(page).is_none_or(|held| held.stale))
            .collect();
        if unread.is_empty() {
            return;
        }
        // A stopped reader reads no more, so each thread has one of its own.
        let reader = Arc::new(reader.again());
        self.reader = Some(Arc::clone(&reader));
        match Walk::over(reader, unread, near) {
            Ok(walk) => self.walk = Some(walk),
            Err(error) => {
                self.full = true;
                crate::say!("note: the comments cannot be listed: {error}");
            }
        }
    }

    /// The pages read since the last look, as rows.
    fn take_in(&mut self) -> bool {
        let mut any = false;
        while let Some(walk) = &self.walk {
            match walk.arrived() {
                Ok(read) => {
                    any = true;
                    self.arrives(read);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    any = true;
                    self.walk = None;
                }
            }
        }
        if any && !self.pinned && self.current.is_none() && !self.changes.is_empty() {
            self.follow_the_page();
        }
        any
    }

    fn arrives(&mut self, read: Read) {
        let weight = read
            .entries
            .iter()
            .map(|entry| entry.weight())
            .fold(0, usize::saturating_add);
        let gone = self.pages.get(&read.page).map_or((0, 0), weigh);
        let held = self
            .held
            .saturating_sub(gone.0)
            .saturating_add(read.entries.len());
        let words = self.weight.saturating_sub(gone.1).saturating_add(weight);
        if held > MOST_COMMENTS || words > MOST_WORDS {
            self.full = true;
            self.walk = None;
            return;
        }
        let page = Held {
            entries: read.entries,
            more: read.more,
            of: read.of,
            stale: false,
        };
        self.put(read.page, Some(page));
    }

    /// Page `page` as it was read, or gone; and its rows.
    fn put(&mut self, page: usize, held: Option<Held>) {
        if let Some(gone) = self.pages.remove(&page) {
            let (many, weight) = weigh(&gone);
            self.held = self.held.saturating_sub(many);
            self.weight = self.weight.saturating_sub(weight);
        }
        if let Some(held) = held {
            let (many, weight) = weigh(&held);
            self.held = self.held.saturating_add(many);
            self.weight = self.weight.saturating_add(weight);
            self.pages.insert(page, held);
        }
        let from = self.rows.partition_point(|row| row.page() < page);
        let to = self.rows.partition_point(|row| row.page() <= page);
        let rows = self.rows_of(page);
        self.replace(from, to, rows);
    }

    /// The rows from `from` up to `to` replaced by `rows`, and a window told of what differs.
    fn replace(&mut self, from: usize, to: usize, rows: Vec<RowId>) {
        let change = Change {
            at: from,
            removed: to.saturating_sub(from),
            added: rows.len(),
        };
        if change.removed == 0 && change.added == 0 {
            return;
        }
        self.rows.splice(from..to, rows);
        self.changes.push(change);
    }

    /// The rows of `page` under the search: none where nothing of it is found.
    fn rows_of(&self, page: usize) -> Vec<RowId> {
        let Some(held) = self.pages.get(&page) else {
            return Vec::new();
        };
        let mut rows: Vec<RowId> = held
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| self.sought.finds(entry))
            .map(|(at, _)| RowId::Comment(page, at))
            .collect();
        if !rows.is_empty() {
            rows.insert(0, RowId::Heading(page));
        }
        rows
    }

    /// The rows as they stand.
    #[must_use]
    pub fn rows(&self) -> &[RowId] {
        &self.rows
    }

    /// The row at `at`.
    #[must_use]
    pub fn row(&self, viewer: &dyn Answering, at: usize) -> Option<Row> {
        match *self.rows.get(at)? {
            RowId::Heading(page) => {
                Some(Row::Heading(match viewer.query(Query::PageLabel(page)) {
                    Answer::Label(label) => crate::noting::reading::name(Some(&label)),
                    _ => format!("Page {}", page.saturating_add(1)),
                }))
            }
            RowId::Comment(..) => self.entry(at).map(|entry| Row::Comment(Arc::clone(entry))),
        }
    }

    /// The comment at row `at`, where one is.
    #[must_use]
    pub fn entry(&self, at: usize) -> Option<&Arc<Entry>> {
        match *self.rows.get(at)? {
            RowId::Heading(_) => None,
            RowId::Comment(page, nth) => self.pages.get(&page)?.entries.get(nth),
        }
    }

    /// Where `comment` stands, if it is shown.
    #[must_use]
    pub fn place_of(&self, comment: ObjectId) -> Option<usize> {
        (0..self.rows.len()).find(|&at| {
            self.entry(at)
                .is_some_and(|entry| entry.annotation == comment)
        })
    }

    /// What a window's own list has to change, in its order; after it, that list is [`Self::rows`].
    pub fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    /// The row to bring to the top now, because the page did.
    pub const fn take_top(&mut self) -> Option<usize> {
        self.top.take()
    }

    /// The first row of the page in view, or of the next that has any, goes to the top.
    fn follow_the_page(&mut self) {
        let Some(page) = self.page else {
            return;
        };
        let at = self.rows.partition_point(|row| row.page() < page);
        self.top = (!self.rows.is_empty()).then(|| at.min(self.rows.len().saturating_sub(1)));
    }

    /// Whether the list holds still.
    #[must_use]
    pub const fn is_pinned(&self) -> bool {
        self.pinned
    }

    /// The pin pressed in or let go, by its switch or by a person's scrolling. Let go, the list is at
    /// the page again.
    pub fn pin(&mut self, pinned: bool) {
        self.pinned = pinned;
        if !pinned {
            self.follow_the_page();
        }
    }

    /// How many of what is listed are places to be blacked out.
    fn black_out_marks(&self) -> usize {
        self.pages
            .values()
            .flat_map(|held| &held.entries)
            .filter(|entry| entry.to_black_out)
            .count()
    }

    /// The line under the search: how many there are, how far the reading is, and which bound was met.
    #[must_use]
    pub fn status(&self) -> String {
        let shown = self
            .rows
            .iter()
            .filter(|row| matches!(row, RowId::Comment(..)))
            .count();
        let marks = self.black_out_marks();
        let all = [
            (self.held.saturating_sub(marks), "comment", "comments"),
            (marks, "black-out mark", "black-out marks"),
        ]
        .into_iter()
        .filter(|(many, what, _)| *many > 0 || (marks == 0 && *what == "comment"))
        .map(|(many, one, more)| crate::message_line::about::counted(many, one, more))
        .collect::<Vec<_>>()
        .join(" and ");
        let pages = self.reader.as_ref().map_or(0, |reader| reader.page_count());
        let read = self.pages.len();
        let left_out = self
            .pages
            .values()
            .map(|held| held.more)
            .fold(0, usize::saturating_add);
        if self.sought.is_empty() && self.held == 0 && self.walk.is_none() && !self.full {
            return crate::panel::NO_COMMENTS.to_owned();
        }
        let mut said = vec![if self.sought.is_empty() {
            all
        } else {
            format!("{shown} of {all}")
        }];
        if self.walk.is_some() && read < pages {
            said.push(format!("{read} of {pages} pages read"));
        }
        if self.full {
            let unread = pages.saturating_sub(read);
            said.push(format!("the list is full and {unread} pages are not read"));
        }
        if left_out > 0 {
            said.push(format!("{left_out} more on pages that hold too many"));
        }
        said.join(", ")
    }

    /// Whether the document has no comments, as far as is known: `None` while that is not.
    #[must_use]
    pub fn is_empty(&self) -> Option<bool> {
        if self.held > 0 {
            return Some(false);
        }
        (self.reader.is_some() && self.walk.is_none() && !self.full).then_some(true)
    }

    /// What is typed in the line over the list.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// `text` typed there: the rows are what it finds.
    pub fn seek(&mut self, text: &str) {
        if self.text == text {
            return;
        }
        text.clone_into(&mut self.text);
        let sought = Sought::of(text);
        if sought == self.sought {
            return;
        }
        self.sought = sought;
        let rows: Vec<RowId> = self
            .pages
            .keys()
            .flat_map(|&page| self.rows_of(page))
            .collect();
        self.replace(0, self.rows.len(), rows);
        // What is no longer seen is not acted on.
        let shown: BTreeSet<ObjectId> = (0..self.rows.len())
            .filter_map(|at| self.entry(at).map(|entry| entry.annotation))
            .collect();
        self.chosen.retain(|chosen| shown.contains(chosen));
        self.current = self.current.filter(|current| shown.contains(current));
        match self.current.and_then(|current| self.place_of(current)) {
            Some(at) => self.top = Some(at),
            None => self.follow_the_page(),
        }
    }

    /// The ways to go on with what is typed.
    #[must_use]
    pub fn offers(&self) -> Vec<Offer> {
        search::offers(
            &self.text,
            self.pages
                .values()
                .flat_map(|held| held.entries.iter().map(Arc::as_ref)),
        )
    }

    /// Whether what the search leaves out is pale on the page.
    #[must_use]
    pub const fn pales(&self) -> bool {
        self.pale
    }

    /// The switch for that.
    pub const fn pale(&mut self, on: bool) {
        self.pale = on;
    }

    /// What the page is told where what it draws pale is other than it was: the comments near the page
    /// in view that the search leaves out, each with its answers.
    pub fn paling(&mut self) -> Option<Command> {
        let mut pale: Vec<ObjectId> = Vec::new();
        if self.pale
            && !self.sought.is_empty()
            && let Some(page) = self.page
        {
            pale.extend(
                self.pages
                    .range(page.saturating_sub(3)..=page.saturating_add(3))
                    .flat_map(|(_, held)| &held.entries)
                    .filter(|entry| !self.sought.finds(entry))
                    .flat_map(|entry| {
                        std::iter::once(entry.annotation).chain(entry.answering.iter().copied())
                    }),
            );
        }
        if pale == self.paled {
            return None;
        }
        self.paled.clone_from(&pale);
        Some(Command::DrawPale(pale))
    }

    /// The rows a person chose, `current` the one the keyboard is on. Where that is another comment than
    /// before, the page is told to go there.
    pub fn choose(&mut self, rows: &[usize], current: Option<usize>) -> Option<Command> {
        self.chosen = rows
            .iter()
            .filter_map(|&at| self.entry(at).map(|entry| entry.annotation))
            .collect();
        let (annotation, page) = current
            .and_then(|at| self.entry(at))
            .map(|entry| (entry.annotation, entry.page))?;
        if self.current == Some(annotation) {
            return None;
        }
        self.current = Some(annotation);
        Some(self.goes_to(annotation, page))
    }

    fn goes_to(&mut self, annotation: ObjectId, page: usize) -> Command {
        self.went_to = Some(page);
        self.flash = Some(Flash {
            comment: annotation,
            asked: Instant::now(),
            since: None,
        });
        Command::ShowComment { annotation, page }
    }

    /// The row the keyboard is on.
    #[must_use]
    pub fn current(&self) -> Option<usize> {
        self.place_of(self.current?)
    }

    /// Whether row `at` is among the chosen.
    #[must_use]
    pub fn is_chosen(&self, at: usize) -> bool {
        self.entry(at)
            .is_some_and(|entry| self.chosen.contains(&entry.annotation))
    }

    /// A press on row `at` in a window that keeps no selection of its own: with `extends` everything
    /// from where the last plain press was to it is chosen, and with `adds` it alone is chosen besides
    /// or let go.
    pub fn press(&mut self, at: usize, extends: bool, adds: bool) -> Option<Command> {
        let pressed = self.entry(at).map(|entry| entry.annotation)?;
        let mut rows: Vec<usize> = (0..self.rows.len())
            .filter(|&row| adds && self.is_chosen(row))
            .collect();
        match self.anchor.and_then(|anchor| self.place_of(anchor)) {
            Some(from) if extends => rows.extend(from.min(at)..=from.max(at)),
            _ => {
                self.anchor = Some(pressed);
                if let Some(among) = rows.iter().position(|&row| row == at) {
                    rows.remove(among);
                } else {
                    rows.push(at);
                }
            }
        }
        self.choose(&rows, Some(at))
    }

    /// The comment `by` comments further than the current one, or the first of the page in view.
    #[must_use]
    pub fn stepped(&self, by: isize) -> Option<usize> {
        let comments: Vec<usize> = (0..self.rows.len())
            .filter(|&at| matches!(self.rows.get(at), Some(RowId::Comment(..))))
            .collect();
        let last = comments.len().checked_sub(1)?;
        let nth = if let Some(current) = self.current() {
            comments
                .partition_point(|&at| at < current)
                .saturating_add_signed(by)
        } else {
            let from = self
                .rows
                .partition_point(|row| Some(row.page()) < self.page);
            comments.partition_point(|&at| at < from)
        };
        comments.get(nth.min(last)).copied()
    }

    /// *Next Comment*, or *Previous Comment* where not `onward`: gone to from where the person is, once
    /// [`Self::take_step`] finds it read.
    pub fn step(&mut self, onward: bool) {
        self.step = Some(onward);
    }

    /// Whether a step is under way. The list is shown for it, and the keyboard stays where it was: whoever
    /// goes through the comments goes on.
    #[must_use]
    pub const fn is_stepping(&self) -> bool {
        self.step.is_some()
    }

    /// Where the step that was asked for ends; `None` while there is none, or while a page it may end on is
    /// not read yet. A window asks after [`Self::attend`].
    ///
    /// It begins at the comment gone to last, unless the person has left its page since, and else at the
    /// page in view. It goes past what a search leaves out, and does not begin again at the other end.
    pub fn take_step(&mut self) -> Option<Stepped> {
        let onward = self.step?;
        let page = self.page?;
        let from = self
            .current()
            .filter(|_| self.went_to.is_some())
            .and_then(|at| Some((at, self.rows.get(at)?.page())));
        let is_beyond = |at: usize, of: usize| match (from, onward) {
            (Some((from, _)), true) => at > from,
            (Some((from, _)), false) => at < from,
            (None, true) => of >= page,
            (None, false) => of < page,
        };
        let mut beyond = self.rows.iter().enumerate().filter_map(|(at, row)| {
            // A place to be blacked out stands in the list too, and is nobody's comment (ADR 11413).
            let comment = self.entry(at).is_some_and(|entry| !entry.to_black_out);
            (comment && is_beyond(at, row.page())).then_some((at, row.page()))
        });
        let found = if onward {
            beyond.next()
        } else {
            beyond.next_back()
        };
        let begins = from.map_or(page, |(_, page)| page);
        let count = self.reader.as_ref().map_or(0, |reader| reader.page_count());
        let ends = found.map_or(if onward { count } else { 0 }, |(_, page)| page);
        let mut between = begins.min(ends)..begins.max(ends);
        if !self.full && !between.all(|page| self.pages.contains_key(&page)) {
            return None;
        }
        self.step = None;
        let Some((at, _)) = found else {
            return Some(Stepped::Nowhere(if self.held == self.black_out_marks() {
                crate::panel::NO_COMMENTS
            } else if onward {
                "There is no comment after this one."
            } else {
                "There is no comment before this one."
            }));
        };
        self.anchor = self.entry(at).map(|entry| entry.annotation);
        // Its row is brought into sight even where the list is held still: the person asked for it.
        self.top = Some(at);
        self.choose(&[at], Some(at)).map(Stepped::To)
    }

    /// Whether the ring round the place gone to comes or goes now.
    fn flash_moves(&mut self, viewer: &dyn Answering) -> bool {
        let Some(flash) = &mut self.flash else {
            return false;
        };
        if let Some(since) = flash.since {
            let over = since.elapsed() >= FLASH;
            if over {
                self.flash = None;
            }
            return over;
        }
        // It is ringed from when it is seen, however long its page takes to come.
        let seen = matches!(
            viewer.query(Query::Annotation(Holding::Object(flash.comment))),
            Answer::Annotation { .. }
        );
        if seen {
            flash.since = Some(Instant::now());
        } else if flash.asked.elapsed() >= FLASH_WAITS {
            self.flash = None;
        }
        seen
    }

    /// The box round the comment just gone to, for as long as it is ringed.
    #[must_use]
    pub fn ring(&self, viewer: &dyn Answering) -> Option<[f32; 8]> {
        let Flash { comment, since, .. } = self.flash?;
        since?;
        match viewer.query(Query::Annotation(Holding::Object(comment))) {
            Answer::Annotation { quad, .. } => Some(quad),
            _ => None,
        }
    }
}

/// How many comments a page holds, and how many bytes of words.
fn weigh(held: &Held) -> (usize, usize) {
    (
        held.entries.len(),
        held.entries
            .iter()
            .map(|entry| entry.weight())
            .fold(0, usize::saturating_add),
    )
}
