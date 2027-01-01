//! The flags of the strip: what was changed after a signature, each beside its place (ADRs 11102, 11105
//! and 11463).
//!
//! What changed, and how loud it is, is [`pdf_difference::Report`]'s, and the sentences are
//! [`crate::signed_changes::words`]'. Here is which flag stands for which change: a loud one and one that
//! is told have one at their place; the quiet ones share one at the foot, whose places are framed while
//! its card is up, so that a form filled in by leave stays a calm page.
//!
//! A change keeps its number while more of them are found, so that a card stays the card of its change.

use std::collections::BTreeSet;

use pdf_difference::{Change, Grade, Kind, What};
use viewer_core::{PlaceInTheFile, SignedBy};
use viewer_seat::Seat;

use super::shapes::Shape;
use super::{Frame, Of, Said, card, on_page};
use crate::signed_changes::{Compared, words};

/// A change with its number.
#[derive(Debug, Clone, PartialEq)]
struct Flag {
    number: usize,
    change: Change,
    said: Said,
}

/// The changes of the document in front.
#[derive(Debug, Default)]
pub(super) struct Flags {
    /// The comparison's own count, and the signers named: what the rest was made from.
    from: Option<(u64, Vec<SignedBy>)>,
    each: Vec<Flag>,
    /// The next number.
    next: usize,
    /// One for each page that has flags, from the first; what stands at the foot while the page is not on
    /// the screen.
    pages: Vec<Said>,
    /// Those on no page, the loudest first.
    nowhere: Vec<Said>,
    /// All the quiet ones.
    quiet: Option<Said>,
    /// Why there are none, while the window's pages are not those of the file.
    hidden: Option<Said>,
    /// The numbers a screen reader was told of.
    told: BTreeSet<usize>,
}

/// The flags for one frame.
#[derive(Debug, Default, Clone, PartialEq)]
pub(super) struct Here {
    /// Those of the pages on the screen, each with its corners.
    pub(super) on_the_screen: Vec<Said>,
    /// Those at the foot.
    pub(super) foot: Vec<Said>,
}

/// Where a change stands in the file, and whether a frame round it is drawn: a page that only looks the
/// same is not framed.
fn place(change: &Change) -> Option<PlaceInTheFile> {
    match &change.what {
        What::Place { page, place, .. } => Some(PlaceInTheFile::Area(*page, place.area)),
        What::PictureStoredAgain { page, area } => Some(PlaceInTheFile::Area(*page, *area)),
        What::FieldUnlikeItsBox { at, .. } => at.map(|(_, object)| PlaceInTheFile::Box(object)),
        What::PageAdded(page) | What::PageReshaped(page) => Some(PlaceInTheFile::Page(*page)),
        What::PageWrittenAnew(_)
        | What::PageTakenOut(_)
        | What::PagesReordered
        | What::Elsewhere(_) => None,
    }
}

/// Whether a press on the page at the change's place opens its card. A field and a comment have a press of
/// their own, and a whole page is one's to read.
const fn is_pressed(change: &Change) -> bool {
    matches!(
        change.what,
        What::Place {
            kind: Kind::Text | Kind::Picture | Kind::Drawing | Kind::Unknown,
            ..
        }
    )
}

/// Whether nobody can see the change at its place.
fn is_unseen(change: &Change) -> bool {
    change.is_hidden() || matches!(change.what, What::FieldUnlikeItsBox { .. })
}

/// One change as a flag.
fn said(number: usize, change: &Change, signed: &[SignedBy]) -> Said {
    let (shape, tone) = Shape::of_a_change(change.grade);
    let heading = words::grade(change.grade);
    let under = words::in_short(change);
    Said {
        of: Of::Change(number),
        shape,
        tone,
        heading: heading.to_owned(),
        under: if change.page().is_none() && matches!(change.what, What::Elsewhere(_)) {
            format!("{}: {under}", words::NOT_ON_THE_PAGE)
        } else {
            under
        },
        sentence: format!("{heading}. {}", words::entry(change, signed)),
        page: change.page(),
        quad: None,
        frames: Vec::new(),
        dashed: is_unseen(change),
        looks: None,
        members: vec![number],
        grade: Some(change.grade),
        pressed: is_pressed(change),
    }
}

/// Several flags as one: as loud as the loudest of them.
pub(super) fn gathered(all: &[Said]) -> Option<Said> {
    let (first, rest) = all.split_first()?;
    if rest.is_empty() {
        return Some(first.clone());
    }
    let grade = all.iter().filter_map(|said| said.grade).max()?;
    let (shape, tone) = Shape::of_a_change(grade);
    let members: Vec<usize> = all.iter().flat_map(|said| said.members.clone()).collect();
    let many = members.len();
    let one_page = all.iter().all(|said| said.page == first.page);
    let on = first
        .page
        .filter(|_| one_page)
        .map_or_else(String::new, |page| format!(" on {}", on_page(page)));
    let corners: Vec<[f32; 8]> = all.iter().filter_map(|said| said.quad).collect();
    let heading = words::grade(grade).to_owned();
    // The loudest first, for one hears the beginning.
    let says = all
        .iter()
        .find(|said| said.grade == Some(grade))
        .map_or("", |said| said.sentence.as_str());
    let says = says.strip_prefix(&format!("{heading}. ")).unwrap_or(says);
    Some(Said {
        of: Of::Gathered(first.members.first().copied()?),
        shape,
        tone,
        sentence: format!(
            "{heading}. {many} changes{on} stand together here. One of them: {says} Press to read all of \
             them."
        ),
        heading,
        under: format!("{many} changes"),
        page: first.page.filter(|_| one_page),
        quad: super::layout::round_all(&corners),
        frames: all.iter().flat_map(|said| said.frames.clone()).collect(),
        dashed: false,
        looks: None,
        members,
        grade: Some(grade),
        pressed: false,
    })
}

/// What stands at the foot while the places cannot be shown.
fn no_places() -> Said {
    let (shape, tone) = Shape::of_a_change(Grade::Told);
    Said {
        of: Of::Hidden,
        shape,
        tone,
        heading: "Changes are hidden".to_owned(),
        under: "until you save".to_owned(),
        sentence: card::HIDDEN.to_owned(),
        page: None,
        quad: None,
        frames: Vec::new(),
        dashed: false,
        looks: None,
        members: Vec::new(),
        grade: None,
        pressed: false,
    }
}

impl Flags {
    /// Another document is in front: nothing is known of it.
    pub(super) fn forget(&mut self) {
        *self = Self::default();
    }

    /// Brought up to what is known of the document in front. What a screen reader is to be told, once.
    pub(super) fn follow(
        &mut self,
        compared: Option<Compared<'_>>,
        signed: &[SignedBy],
    ) -> Option<String> {
        let Some(compared) = compared else {
            if self.from.is_some() {
                self.forget();
            }
            return None;
        };
        self.hidden = (!compared.stands).then(no_places);
        let is_the_same = self
            .from
            .as_ref()
            .is_some_and(|(came, by)| *came == compared.came && by == signed);
        if is_the_same {
            return None;
        }
        self.from = Some((compared.came, signed.to_vec()));
        let mut before = std::mem::take(&mut self.each);
        for change in compared.report.changes() {
            // A signature has its plate, and says itself when it was made.
            if change.grade == Grade::Quiet
                && matches!(
                    change.what,
                    What::Place {
                        kind: Kind::Signature,
                        ..
                    }
                )
            {
                continue;
            }
            let known = before
                .iter()
                .position(|flag| flag.change.what == change.what);
            let number = known.map_or_else(
                || {
                    let number = self.next;
                    self.next = self.next.saturating_add(1);
                    number
                },
                |at| before.swap_remove(at).number,
            );
            let said = said(number, &change, signed);
            self.each.push(Flag {
                number,
                change,
                said,
            });
        }
        self.gather();
        if compared.report.is_coming() {
            None
        } else {
            self.news(compared.report.at_least())
        }
    }

    /// What stands at the foot, made of [`Self::each`].
    fn gather(&mut self) {
        let of = |quiet: bool| {
            self.each
                .iter()
                .filter(move |flag| (flag.change.grade == Grade::Quiet) == quiet)
                .map(|flag| flag.said.clone())
        };
        let quiet: Vec<Said> = of(true).collect();
        self.quiet = gathered(&quiet).map(|said| Said {
            of: Of::Quiet,
            quad: None,
            page: None,
            ..said
        });
        let (mut nowhere, on_pages): (Vec<Said>, Vec<Said>) =
            of(false).partition(|said| said.page.is_none());
        nowhere.sort_by_key(|said| std::cmp::Reverse(said.grade));
        self.nowhere = nowhere;
        self.pages = on_pages
            .chunk_by(|one, other| one.page == other.page)
            .filter_map(gathered)
            .collect();
    }

    /// One sentence on the flags nobody was told of, for a screen reader to say.
    fn news(&mut self, at_least: bool) -> Option<String> {
        let new: Vec<&Flag> = self
            .each
            .iter()
            .filter(|flag| flag.change.grade != Grade::Quiet && !self.told.contains(&flag.number))
            .collect();
        let says = match new.as_slice() {
            [] => return None,
            [one] => one.said.sentence.clone(),
            many => format!(
                "{}{} changes after signing are marked beside the page.",
                if at_least { "At least " } else { "" },
                many.len()
            ),
        };
        let numbers: Vec<usize> = new.iter().map(|flag| flag.number).collect();
        self.told.extend(numbers);
        Some(says)
    }

    /// The flags for this frame of `viewer`.
    pub(super) fn here(&self, viewer: &Seat) -> Here {
        if let Some(hidden) = &self.hidden {
            return Here {
                on_the_screen: Vec::new(),
                foot: vec![hidden.clone()],
            };
        }
        if self.each.is_empty() {
            return Here::default();
        }
        let pages = viewer.pages_in_sight();
        let on_the_screen: Vec<Said> = self
            .each
            .iter()
            .filter(|flag| flag.change.grade != Grade::Quiet)
            .filter(|flag| flag.change.page().is_some_and(|page| pages.contains(&page)))
            .map(|flag| {
                let quad = place(&flag.change).and_then(|place| viewer.shown_at(place));
                Said {
                    quad,
                    frames: quad
                        .into_iter()
                        .map(|quad| Frame {
                            quad,
                            dashed: flag.said.dashed,
                        })
                        .collect(),
                    ..flag.said.clone()
                }
            })
            .collect();
        let foot = self
            .nowhere
            .iter()
            .chain(
                self.pages
                    .iter()
                    .filter(|said| said.page.is_none_or(|page| !pages.contains(&page))),
            )
            .chain(&self.quiet)
            .cloned()
            .collect();
        Here {
            on_the_screen,
            foot,
        }
    }

    /// The frames of the quiet changes on the screen: drawn while their card is up.
    pub(super) fn quiet_frames(&self, viewer: &Seat) -> Vec<Frame> {
        self.each
            .iter()
            .filter(|flag| flag.change.grade == Grade::Quiet)
            .filter_map(|flag| {
                Some(Frame {
                    quad: viewer.shown_at(place(&flag.change)?)?,
                    dashed: flag.said.dashed,
                })
            })
            .collect()
    }

    /// Every change.
    pub(super) fn all(&self) -> impl Iterator<Item = &Change> {
        self.each.iter().map(|flag| &flag.change)
    }

    /// The changes with these numbers.
    pub(super) fn changes<'a>(&'a self, numbers: &'a [usize]) -> impl Iterator<Item = &'a Change> {
        self.each
            .iter()
            .filter(|flag| numbers.contains(&flag.number))
            .map(|flag| &flag.change)
    }

    /// What a person goes through from one to the next, each with its page: the flags page by page from the
    /// top, then those on no page, and last all the changes nobody is warned of as one.
    pub(super) fn in_order(&self) -> Vec<(Of, Option<usize>)> {
        if let Some(hidden) = &self.hidden {
            return vec![(hidden.of, None)];
        }
        let loud = self
            .each
            .iter()
            .filter(|flag| flag.change.grade != Grade::Quiet)
            .map(|flag| (Of::Change(flag.number), flag.change.page()));
        loud.chain(self.quiet.iter().map(|said| (said.of, None)))
            .collect()
    }

    /// The numbers of the quiet ones.
    pub(super) fn quiet(&self) -> Vec<usize> {
        self.quiet
            .as_ref()
            .map_or_else(Vec::new, |said| said.members.clone())
    }

    /// The page of the change with this number.
    pub(super) fn page(&self, number: usize) -> Option<usize> {
        self.each
            .iter()
            .find(|flag| flag.number == number)
            .and_then(|flag| flag.change.page())
    }

    /// Whether the change with this number is still there.
    pub(super) fn is_there(&self, number: usize) -> bool {
        self.hidden.is_none() && self.each.iter().any(|flag| flag.number == number)
    }
}

#[cfg(test)]
mod tests;
