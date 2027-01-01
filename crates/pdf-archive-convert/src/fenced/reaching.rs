//! Which pages reach an object, answered for every object asked by one walk of the file.
//!
//! A row can name thousands of objects and a file thousands of pages, and the pages often share
//! one resource dictionary. So the walk visits each object once whichever page it was reached
//! from, keeps what named it, and answers a question by following those names back to the pages
//! (`doc/adr/9774`).

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_model::Pages;
use pdf_syntax::Document;
use pdf_syntax::object::{Object, ObjectId};

use super::{followed, font_parts, reached_from_annotations, resource_entries};

/// How many names of objects one walk keeps before it stops. A walk cut here says of every object
/// that no page is known to reach it, so a caller that refuses what it cannot place keeps its
/// refusal, and one that would state the absence asks [`Reaching::cut`] first.
const MOST_NAMES: usize = 1 << 22;

/// What a walk starts from on each page, and what it follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum From {
    /// The page's `/Resources`, which is what a photograph takes away with the page.
    Resources,
    /// The same, with each font's descendant `CIDFont` and descriptor.
    ResourcesAndFontParts,
    /// The same as [`From::Resources`], with the page's own `/Contents` and its annotations'
    /// appearances: every stream this reader draws the page from.
    Drawn,
    /// The page's `/Resources`, `/Contents` and `/Group`, with every reference written anywhere
    /// below them: everything a picture takes away with the page, whatever kind of object it is.
    Everything,
}

/// What named an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Holder {
    /// A place on one or more pages, by its position in [`Reaching::pages`].
    Page(usize),
    /// Another object.
    Object(ObjectId),
}

/// Every object a document's pages reach, with what named it.
#[derive(Debug, Default)]
pub(in super::super) struct Reaching {
    /// What names each object reached.
    named_by: BTreeMap<ObjectId, Vec<Holder>>,
    /// The pages (zero-based) each starting place is on: one resource dictionary shared by many
    /// pages is one place.
    pages: Vec<Vec<usize>>,
    /// Whether the walk stopped at its bound, so that no answer of it is an absence.
    pub(in super::super) cut: bool,
}

impl Reaching {
    /// Walks `document` once, from every page.
    pub(in super::super) fn of(document: &Document, from: From) -> Self {
        Self::with(document, from, &super::TakenAlong::default())
    }

    /// The same walk, with the appearances of the annotations `along` read as their page's content.
    pub(super) fn with(document: &Document, from: From, along: &super::TakenAlong) -> Self {
        Self::within(document, from, along, MOST_NAMES)
    }

    /// [`Self::with`], stopping past `most` names.
    pub(in super::super) fn within(
        document: &Document,
        from: From,
        along: &super::TakenAlong,
        most: usize,
    ) -> Self {
        let mut out = Self::default();
        let mut queue: Vec<(Holder, Object)> = Vec::new();
        let mut leaves: Vec<(Holder, ObjectId)> = Vec::new();
        let every = Pages::new(document).every();
        // The pages are alive for the whole walk, so two pages whose dictionaries are at one
        // address share one dictionary.
        let mut dictionaries: BTreeMap<usize, usize> = BTreeMap::new();
        for (index, page) in every.iter().enumerate() {
            let Some(page) = page else {
                continue;
            };
            let address = Arc::as_ptr(&page.resources).addr();
            if let Some(on) = dictionaries
                .get(&address)
                .and_then(|&place| out.pages.get_mut(place))
            {
                on.push(index);
            } else {
                let place = out.place(index);
                dictionaries.insert(address, place);
                let mut entries = Vec::new();
                if from == From::Everything {
                    let resources = Object::Dictionary((*page.resources).clone());
                    entries.extend(super::references_of(&resources));
                } else {
                    resource_entries(document, &page.resources, &mut entries);
                }
                queue.extend(entries.into_iter().map(|one| (Holder::Page(place), one)));
            }
            if along.shown.contains_key(&index) && from != From::Drawn {
                let place = Holder::Page(out.place(index));
                let taken = along.page_with(document, (index, &page.dict), true);
                let appearances = super::super::rewrite::appearance_streams(document, &taken);
                queue.extend(appearances.into_iter().map(|one| (place, one)));
            }
            if from == From::Everything {
                let place = Holder::Page(out.place(index));
                let group = page.dict.get("Group");
                let group = group.into_iter().flat_map(super::references_of);
                queue.extend(group.map(|one| (place, one)));
                let contents = super::super::hexadecimal::contents_of(document, &page.dict);
                queue.extend(
                    contents
                        .into_iter()
                        .map(|id| (place, Object::Reference(id))),
                );
                continue;
            }
            if from == From::Drawn {
                let place = Holder::Page(out.place(index));
                let appearances = super::super::rewrite::appearance_streams(document, &page.dict);
                queue.extend(appearances.into_iter().map(|one| (place, one)));
                // A page's content draws through the page's resources and never its own, so
                // nothing is followed below it.
                let contents = super::super::hexadecimal::contents_of(document, &page.dict);
                leaves.extend(contents.into_iter().map(|id| (place, id)));
            }
        }
        let mut visited: BTreeSet<ObjectId> = BTreeSet::new();
        let mut names = 0_usize;
        while let Some((holder, next)) = queue.pop() {
            let Some(id) = next.as_reference() else {
                continue;
            };
            names = names.saturating_add(1);
            if names > most {
                return Self {
                    cut: true,
                    ..Self::default()
                };
            }
            out.named_by.entry(id).or_default().push(holder);
            if !visited.insert(id) {
                continue;
            }
            if from == From::Everything {
                let below = super::references_of(&document.get(id));
                queue.extend(below.into_iter().map(|one| (Holder::Object(id), one)));
                continue;
            }
            let mut below = followed(document, id);
            if from == From::ResourcesAndFontParts {
                below.extend(font_parts(document, id));
            }
            queue.extend(below.into_iter().map(|one| (Holder::Object(id), one)));
        }
        for (holder, id) in leaves {
            out.named_by.entry(id).or_default().push(holder);
        }
        out
    }

    /// A new starting place on the page at `index`.
    fn place(&mut self, index: usize) -> usize {
        self.pages.push(vec![index]);
        self.pages.len().saturating_sub(1)
    }

    /// `objects` and every object that names one of them, at any distance.
    pub(super) fn above(&self, objects: &BTreeSet<ObjectId>) -> BTreeSet<ObjectId> {
        let mut above = BTreeSet::new();
        let mut queue: Vec<ObjectId> = objects.iter().copied().collect();
        while let Some(object) = queue.pop() {
            if !above.insert(object) {
                continue;
            }
            let holders = self.named_by.get(&object).into_iter().flatten();
            queue.extend(holders.filter_map(|holder| match holder {
                Holder::Object(named_by) => Some(*named_by),
                Holder::Page(_) => None,
            }));
        }
        above
    }

    /// Whether any page reaches `object`.
    pub(super) fn reached(&self, object: ObjectId) -> bool {
        self.named_by.contains_key(&object)
    }

    /// The pages (zero-based) that reach any of `objects`.
    pub(in super::super) fn pages(
        &self,
        objects: impl IntoIterator<Item = ObjectId>,
    ) -> BTreeSet<usize> {
        let mut queue: Vec<ObjectId> = objects.into_iter().collect();
        let mut asked: BTreeSet<ObjectId> = BTreeSet::new();
        let mut places: BTreeSet<usize> = BTreeSet::new();
        while let Some(object) = queue.pop() {
            if !asked.insert(object) {
                continue;
            }
            for holder in self.named_by.get(&object).into_iter().flatten() {
                match holder {
                    Holder::Page(place) => {
                        places.insert(*place);
                    }
                    Holder::Object(above) => queue.push(*above),
                }
            }
        }
        places
            .into_iter()
            .filter_map(|place| self.pages.get(place))
            .flatten()
            .copied()
            .collect()
    }

    /// Every object any of `pages` (zero-based) reaches, each name followed once.
    fn reached_from(&self, pages: &BTreeSet<usize>) -> BTreeSet<ObjectId> {
        let mut names: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
        let mut queue: Vec<ObjectId> = Vec::new();
        for (object, holders) in &self.named_by {
            for holder in holders {
                match holder {
                    Holder::Object(above) => names.entry(*above).or_default().push(*object),
                    Holder::Page(place) => {
                        let on = self.pages.get(*place).into_iter().flatten();
                        if on.into_iter().any(|page| pages.contains(page)) {
                            queue.push(*object);
                        }
                    }
                }
            }
        }
        let mut reached = BTreeSet::new();
        while let Some(object) = queue.pop() {
            if reached.insert(object) {
                queue.extend(names.get(&object).into_iter().flatten());
            }
        }
        reached
    }

    /// The pages that reach any of `objects`, or `None` where one of them is reached from no page
    /// or from an annotation's appearance, which a photograph leaves in the output.
    pub(super) fn pages_taking(
        &self,
        objects: &BTreeSet<ObjectId>,
        annotations_reach: &BTreeSet<ObjectId>,
    ) -> Option<BTreeSet<usize>> {
        objects
            .iter()
            .all(|object| self.reached(*object) && !annotations_reach.contains(object))
            .then(|| self.pages(objects.iter().copied()))
    }
}

/// The photographed pages, asked which content streams leave the output with them.
pub(in super::super) struct Photographs<'a> {
    /// The document converted.
    document: &'a Document,
    /// The page objects photographed.
    pages: &'a BTreeSet<ObjectId>,
    /// What decides a stream that is not a page's own, found at the first such question.
    below: OnceCell<Below>,
}

/// What the photographs leave behind.
struct Below {
    /// Every object an annotation's appearance reaches.
    annotations_reach: BTreeSet<ObjectId>,
    /// Every object a page's resources reach.
    reaching: Reaching,
    /// The ones a page not photographed reaches.
    kept: BTreeSet<ObjectId>,
}

impl<'a> Photographs<'a> {
    /// The photographs of `pages`.
    pub(in super::super) fn of(document: &'a Document, pages: &'a BTreeSet<ObjectId>) -> Self {
        Self {
            document,
            pages,
            below: OnceCell::new(),
        }
    }

    /// Whether the stream a content repair was made in leaves the output with the pages
    /// photographed: a photographed page's own, or a form, pattern or glyph procedure that only
    /// photographed pages' resources reach and no annotation's appearance does (`doc/adr/3557`).
    pub(in super::super) fn take(&self, holder: ObjectId) -> bool {
        if self.pages.contains(&holder) {
            return true;
        }
        if self.pages.is_empty() {
            return false;
        }
        let below = self.below.get_or_init(|| {
            let reaching = Reaching::of(self.document, From::Resources);
            let kept: BTreeSet<usize> = Pages::new(self.document)
                .every()
                .iter()
                .enumerate()
                .filter(|(_, page)| {
                    page.as_ref()
                        .and_then(|page| page.id)
                        .is_none_or(|id| !self.pages.contains(&id))
                })
                .map(|(index, _)| index)
                .collect();
            Below {
                annotations_reach: reached_from_annotations(
                    self.document,
                    &super::TakenAlong::default(),
                ),
                kept: reaching.reached_from(&kept),
                reaching,
            }
        });
        !below.annotations_reach.contains(&holder)
            && below.reaching.reached(holder)
            && !below.kept.contains(&holder)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fmt::Write as _;

    use pdf_syntax::Document;
    use pdf_syntax::object::ObjectId;

    use super::{From, Reaching};
    use crate::counted::{Work, during};

    /// The first font's object number in [`sharing`].
    const FIRST_FONT: u32 = 3;

    /// The object numbers of [`sharing`]'s fonts.
    fn fonts_of(fonts: u32) -> impl Iterator<Item = u32> {
        (FIRST_FONT..).zip(0..fonts).map(|(id, _)| id)
    }

    /// A document of `pages` pages that all take `fonts` Type 3 fonts from one resource dictionary
    /// their `/Pages` node states.
    fn sharing(pages: u32, fonts: u32) -> Document {
        let mut names = String::new();
        let mut kids = String::new();
        let mut body = String::new();
        for id in fonts_of(fonts) {
            write!(names, "/F{id} {id} 0 R ").expect("a string takes text");
            write!(body, "{id} 0 obj\n<</Type/Font/Subtype/Type3>>\nendobj\n")
                .expect("a string takes text");
        }
        let past_the_fonts = fonts_of(fonts).max().unwrap_or(FIRST_FONT);
        for (id, _) in (past_the_fonts..).skip(1).zip(0..pages) {
            write!(kids, "{id} 0 R ").expect("a string takes text");
            write!(
                body,
                "{id} 0 obj\n<</Type/Page/Parent 2 0 R/MediaBox[0 0 9 9]>>\nendobj\n"
            )
            .expect("a string takes text");
        }
        let file = format!(
            "%PDF-1.7\n1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n\
             2 0 obj\n<</Type/Pages/Count {pages}/Kids[{kids}]/Resources<</Font<<{names}>>>>>>\n\
             endobj\n{body}trailer\n<</Root 1 0 R>>\n"
        );
        Document::open(file.into_bytes()).expect("the fixture opens")
    }

    /// Every page reaching every one of the fonts, and how many objects the answer visited.
    fn visited(pages: u32, fonts: u32) -> usize {
        let document = sharing(pages, fonts);
        let asked: BTreeSet<ObjectId> = fonts_of(fonts).map(|id| ObjectId::new(id, 0)).collect();
        let (found, visited) = during(Work::ObjectReached, || {
            Reaching::of(&document, From::Resources).pages_taking(&asked, &BTreeSet::new())
        });
        let every: BTreeSet<usize> = (0..pages as usize).collect();
        assert_eq!(found, Some(every), "every page reaches the fonts");
        visited
    }

    /// Doubling the pages and the fonts together doubles the objects visited, where the pages
    /// share one resource dictionary: each font is read once whatever page it is reached from.
    #[test]
    fn pages_sharing_a_resource_dictionary_are_walked_once() {
        let (small, large) = (visited(20, 20), visited(40, 40));
        assert_eq!(small, 20, "each font is visited once");
        assert!(large <= 40, "{small} objects became {large}");
    }

    /// An object no page reaches answers for no page, and so does one an annotation's appearance
    /// reaches too.
    #[test]
    fn an_object_left_behind_has_no_pages() {
        let document = sharing(2, 1);
        let reaching = Reaching::of(&document, From::Resources);
        let font = BTreeSet::from([ObjectId::new(FIRST_FONT, 0)]);
        assert_eq!(reaching.pages_taking(&font, &font), None);
        let catalog = BTreeSet::from([ObjectId::new(1, 0)]);
        assert_eq!(reaching.pages_taking(&catalog, &BTreeSet::new()), None);
    }
}
