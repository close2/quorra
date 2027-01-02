//! The words of a document's pages, read beside the thread that draws (ADR 11480).
//!
//! A find bar's *3 of 41* and its list of finds ask for every page, and a page costs what reading it
//! costs. So the viewer hands out a [`WordsReader`], as it hands out a [`crate::CommentsReader`]: it holds
//! its own handles on the document and a copy of the view as it stands, and a host reads with it on a
//! thread of its own. The core spawns nothing.
//!
//! **A page read is kept by whoever read it and is searched as often as the person types**:
//! [`PageWords::find`] is the search [`crate::Query::Find`] and [`crate::Command::Find`] make, over the
//! same readback, so a place it answers is one both of them answer, and [`WordsReader::places`] gives the
//! same places as the shapes a mark for removal is made of.

use std::ops::Range;
use std::sync::Arc;

use pdf_model::content::{Placed, Presence};
use pdf_model::progress::Speculation;
use pdf_model::view::{Drawn, Listed};
use pdf_render::Command as Drawing;

use crate::elsewhere::{ReadsElsewhere, unless_stopped};
use crate::redaction::{Place, over_the_words};
use crate::select::{Matching, Order};

/// Reads the words of a document's pages: [`crate::Viewer::words`]'s answer.
#[derive(Debug)]
pub struct WordsReader {
    from: From,
    count: usize,
    stop: Speculation,
}

/// Where a [`WordsReader`] reads.
#[derive(Debug, Clone)]
enum From {
    /// In this process.
    Here(Arc<Here>),
    /// Where the document is, which was in this state ([`crate::Viewer::words_count`]).
    Elsewhere(Arc<dyn ReadsElsewhere>, u64),
}

/// What a reading in this process holds.
#[derive(Debug)]
struct Here {
    document: Arc<pdf_syntax::Document>,
    /// The view as it stood, less what a window draws pale, which says nothing else.
    view: pdf_model::view::ViewState,
    fonts: Arc<pdf_model::FontCache>,
    references: Arc<pdf_model::reference::Supply>,
    tagged: bool,
    drawn: Drawn,
}

/// What one page says.
#[derive(Debug, Clone)]
pub struct PageWords {
    text: Arc<str>,
    order: Arc<Order>,
    unsearched: Option<Unsearched>,
    /// What the page listed as it was read, by which [`WordsReader::has_moved`] knows it again.
    listed: Listed,
}

/// A page as it was just read: what of it is kept, and what only a place needs.
struct Read {
    words: PageWords,
    placed: Vec<Placed>,
    object: pdf_model::Page,
}

/// Why a page, or some of it, cannot be searched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unsearched {
    /// It holds a picture and no letter: a scan, or a page made as a picture.
    OnlyPictures,
    /// It shows letters whose font does not say which they are, and ISO 32000-2 §9.10.2 has no other
    /// way to tell.
    NamelessLetters,
}

/// A place found, with the words round it, as a person reads them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Around {
    /// What stands before it.
    pub before: String,
    /// What was found, as the page writes it.
    pub found: String,
    /// What stands after it.
    pub after: String,
}

/// The most characters an [`Around`] gives before a find.
const BEFORE: usize = 40;

/// The most it gives after one, and of the find itself.
const AFTER: usize = 80;

impl WordsReader {
    pub(crate) fn of(open: &crate::open::Open) -> Self {
        let mut view = open.view.clone();
        view.draw_pale(std::collections::BTreeSet::new());
        Self {
            from: From::Here(Arc::new(Here {
                document: Arc::clone(&open.document),
                drawn: view.drawn(),
                view,
                fonts: Arc::clone(&open.fonts),
                references: Arc::clone(&open.references),
                tagged: pdf_model::structure::MarkInfo::read(&open.document).marked,
            })),
            count: open.page_count,
            stop: Speculation::new(),
        }
    }

    /// The reader of a document of `count` pages that another process has open: it asks `there`, which
    /// has the document in the state `words_count` names.
    #[must_use]
    pub fn elsewhere(there: Arc<dyn ReadsElsewhere>, count: usize, words_count: u64) -> Self {
        Self {
            from: From::Elsewhere(there, words_count),
            count,
            stop: Speculation::new(),
        }
    }

    /// How many pages there are to read.
    #[must_use]
    pub const fn page_count(&self) -> usize {
        self.count
    }

    /// What stops a reading that nobody waits for any more: its thread then ends at the page it is at.
    #[must_use]
    pub fn stop(&self) -> Speculation {
        self.stop.clone()
    }

    /// This reader once more, stopped by nobody.
    #[must_use]
    pub fn again(&self) -> Self {
        Self {
            from: self.from.clone(),
            count: self.count,
            stop: Speculation::new(),
        }
    }

    /// The words of page `page`, or nothing where there is no such page or the reading was stopped.
    #[must_use]
    pub fn read(&self, page: usize) -> Option<PageWords> {
        match &self.from {
            From::Here(here) => here.page(page, &self.stop).map(|read| read.words),
            From::Elsewhere(there, _) => unless_stopped(&self.stop, |stop| there.words(page, stop)),
        }
    }

    /// Where `needle` stands on page `page`, as shapes a mark for removal is made of: the places
    /// [`PageWords::find`] answers, found by it, so that what is listed is what is marked (ADR 11511).
    /// Nothing where there is no such page or the reading was stopped. A word drawn twice on one spot is one
    /// place: the mark over either is the same.
    ///
    /// A page without an object of its own has no places: no save could write a mark on it.
    #[must_use]
    pub fn places(&self, page: usize, needle: &str, matching: Matching) -> Option<Vec<Place>> {
        let here = match &self.from {
            From::Here(here) => here,
            From::Elsewhere(there, _) => {
                return unless_stopped(&self.stop, |stop| {
                    there.places(page, needle, matching, stop)
                });
            }
        };
        let read = here.page(page, &self.stop)?;
        if read.object.id.is_none() {
            return Some(Vec::new());
        }
        let mut places: Vec<Place> = Vec::new();
        for place in read
            .words
            .find(needle, matching)
            .into_iter()
            .filter_map(|range| over_the_words(&read.object, &read.words.text, &read.placed, range))
            .filter(|quads| !quads.is_empty())
            .map(|quads| Place { page, quads })
        {
            // One page has few enough of them to look through.
            if !places.contains(&place) {
                places.push(place);
            }
        }
        Some(places)
    }

    /// Whether `page`, read with an `earlier` reader of the same document, may say something else now:
    /// what an edit changed is read again, and no other page.
    #[must_use]
    pub fn has_moved(&self, earlier: &Self, page: &PageWords) -> bool {
        if self.count != earlier.count {
            return true;
        }
        match (&self.from, &earlier.from) {
            (From::Here(now), From::Here(earlier)) => {
                !Arc::ptr_eq(&now.document, &earlier.document)
                    || !Arc::ptr_eq(&now.references, &earlier.references)
                    || earlier.drawn.moved_to(&now.drawn).reaches(&page.listed)
            }
            // Which page an edit changed is known where the document is, and a page that says the same
            // costs there what finding that out does.
            (From::Elsewhere(_, now), From::Elsewhere(_, earlier)) => now != earlier,
            _ => true,
        }
    }
}

impl Here {
    /// Page `page` interpreted, with what each of the two readings above needs of it.
    fn page(&self, page: usize, stop: &Speculation) -> Option<Read> {
        if stop.is_cancelled() {
            return None;
        }
        let object = self.view.pages_of(&self.document).get(page)?;
        let read = stop.during(|| {
            pdf_model::content::interpret_importing(
                &self.document,
                &object,
                &self.view,
                &self.fonts,
                &self.references,
            )
        });
        // What a stopped reading left is a part of the page.
        if stop.is_cancelled() {
            return None;
        }
        let unnamed = read.codes_without_a_character;
        let unsearched = if unnamed.total() > unnamed.empty_mapping && nameless(&read.text_layer) {
            Some(Unsearched::NamelessLetters)
        } else if !read.text.chars().any(char::is_alphanumeric)
            && has_a_picture(read.display_list.commands())
        {
            Some(Unsearched::OnlyPictures)
        } else {
            None
        };
        Some(Read {
            words: PageWords {
                order: Arc::new(Order::of(&read.text, &read.text_layer, self.tagged)),
                text: Arc::from(read.text),
                unsearched,
                listed: Listed::on(&self.document, &object),
            },
            placed: read.text_layer,
            object,
        })
    }
}

/// Whether two letters side by side, or more, have no names: a word of them hides from every search. A
/// single one, as the mark before a line of a list often is, hides none.
fn nameless(placed: &[Placed]) -> bool {
    let mut together = 0_u8;
    placed
        .iter()
        .filter(|entry| entry.presence == Presence::Shown)
        .any(|entry| {
            together = if entry.span.is_empty() {
                together.saturating_add(1)
            } else {
                0
            };
            together > 1
        })
}

/// Whether a picture is drawn among `commands`.
fn has_a_picture(commands: &[Drawing]) -> bool {
    commands.iter().any(|command| match command {
        Drawing::Image { .. } => true,
        Drawing::Group { commands, .. } => has_a_picture(commands),
        _ => false,
    })
}

/// What a page says, taken apart to be carried to another process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageWordsParts {
    /// The page's readback.
    pub text: Arc<str>,
    /// Each run of it that reads from right to left, and whether the page stored it the way it is
    /// displayed (ISO 32000-2 §14.8.2.5.3).
    pub runs: Vec<(Range<usize>, bool)>,
    /// What of it §8.11 hides.
    pub hidden: Vec<Range<usize>>,
    /// Whether the document claims §14.8.1's conventions.
    pub tagged: bool,
    /// Why the page, or some of it, cannot be searched.
    pub unsearched: Option<Unsearched>,
}

impl PageWords {
    /// This page without its words: what [`WordsReader::has_moved`] asks of it, for whoever gave the
    /// words away.
    #[must_use]
    pub fn emptied(&self) -> Self {
        Self {
            text: Arc::from(""),
            order: Arc::default(),
            unsearched: self.unsearched,
            listed: self.listed.clone(),
        }
    }

    /// What [`Self::from_parts`] makes this page's words of again.
    #[must_use]
    pub fn parts(&self) -> PageWordsParts {
        let (runs, hidden, tagged) = self.order.parts();
        PageWordsParts {
            text: Arc::clone(&self.text),
            runs,
            hidden,
            tagged,
            unsearched: self.unsearched,
        }
    }

    /// The words another process read. `None` where a range is none of the text, or the ranges are not
    /// in order: nothing [`Self::parts`] answers.
    ///
    /// Only the reader that asked for them can say whether they still hold ([`WordsReader::has_moved`]).
    #[must_use]
    pub fn from_parts(parts: PageWordsParts) -> Option<Self> {
        let PageWordsParts {
            text,
            runs,
            hidden,
            tagged,
            unsearched,
        } = parts;
        let in_order = |mut ranges: &mut dyn Iterator<Item = &Range<usize>>| {
            let ranges = &mut ranges;
            let mut last = 0;
            ranges.all(|range| {
                let follows = range.start >= last && text.get(range.clone()).is_some();
                last = range.start;
                follows
            })
        };
        let disjoint = hidden
            .windows(2)
            .all(|two| matches!(two, [one, next] if one.end < next.start));
        if !(in_order(&mut runs.iter().map(|(range, _)| range))
            && in_order(&mut hidden.iter())
            && disjoint)
        {
            return None;
        }
        Some(Self {
            order: Arc::new(Order::from_parts(runs, hidden, tagged)),
            text,
            unsearched,
            listed: Listed::default(),
        })
    }

    /// Every place of `needle` on the page, as ranges of its readback, in their order. Nothing for an
    /// empty needle.
    #[must_use]
    pub fn find(&self, needle: &str, matching: Matching) -> Vec<(usize, usize)> {
        crate::select::find(&self.text, needle, matching, &self.order)
    }

    /// Why the page, or some of it, cannot be searched, where that is so.
    #[must_use]
    pub const fn unsearched(&self) -> Option<Unsearched> {
        self.unsearched
    }

    /// The bytes it holds, for whoever keeps many.
    #[must_use]
    pub fn weight(&self) -> usize {
        self.text
            .len()
            .saturating_add(self.order.heap_bytes())
            .saturating_add(size_of::<Self>())
    }

    /// `range` with the words round it, each run of spaces and line ends as one space and cut between
    /// words where it is too long.
    ///
    /// A line the page stored the way it is displayed, as much Arabic is, has what is read first after
    /// what is read last: there the words are taken from that line alone and the other way round.
    #[must_use]
    pub fn around(&self, range: (usize, usize)) -> Around {
        let (from, to) = range;
        let displayed = self.order.displayed(from);
        let (start, end) = displayed.as_ref().map_or((0, self.text.len()), |run| {
            (run.start.min(from), run.end.max(to))
        });
        // Four bytes are the longest character, and one more character tells that something was cut.
        let far = |characters: usize| characters.saturating_add(1).saturating_mul(4);
        let earlier = self.floor(from.saturating_sub(far(AFTER)).max(start))..from;
        let later = to..self.floor(to.saturating_add(far(AFTER)).min(end));
        let (before, after) = if displayed.is_some() {
            (later, earlier)
        } else {
            (earlier, later)
        };
        Around {
            before: last_of(&self.said(before), BEFORE),
            found: first_of(self.said(from..to).trim(), AFTER),
            after: first_of(&self.said(after), AFTER),
        }
    }

    /// The character boundary at `at` or the last before it.
    fn floor(&self, at: usize) -> usize {
        self.text.floor_char_boundary(at)
    }

    /// `range` as a person reads it.
    fn said(&self, range: Range<usize>) -> String {
        let read = self.order.reading_text(&self.text, &[], range);
        let whole = crate::select::rejoined(&read);
        let mut said = String::with_capacity(whole.len());
        for character in crate::select::ligatures_spelled(&whole).chars() {
            if character.is_whitespace() || character.is_control() {
                if !said.ends_with(' ') {
                    said.push(' ');
                }
            } else if character != '\u{ad}' {
                said.push(character);
            }
        }
        said
    }
}

/// The first `most` characters of `text`, ending at a word's end, and told where something was cut.
fn first_of(text: &str, most: usize) -> String {
    let Some((cut, _)) = text.char_indices().nth(most) else {
        return text.trim_end().to_owned();
    };
    let kept = text.get(..cut).unwrap_or_default();
    // not a repair: a word longer than all of it is cut where it is.
    let ends = kept.rfind(' ').filter(|&at| at > 0).unwrap_or(cut);
    format!("{}\u{2026}", kept.get(..ends).unwrap_or(kept).trim_end())
}

/// The last `most` characters of `text`, the same way.
fn last_of(text: &str, most: usize) -> String {
    let Some(cut) = most
        .checked_sub(1)
        .and_then(|last| text.char_indices().nth_back(last))
        .map(|(at, _)| at)
        .filter(|&at| at > 0)
    else {
        return text.trim_start().to_owned();
    };
    let kept = text.get(cut..).unwrap_or_default();
    let begins = kept
        .find(' ')
        .map(|at| at.saturating_add(1))
        .filter(|&at| at < kept.len())
        // not a repair: a word longer than all of it is cut where it is.
        .unwrap_or(0);
    format!("\u{2026}{}", kept.get(begins..).unwrap_or(kept))
}
