//! What a person does to the pages of the document: taken out, moved, turned and duplicated, each
//! over the order the file states and none of it in the file until it is saved (ADR 11675).

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Supplement};

use super::work::Work;
use super::{AppendedPage, ViewState};
use crate::outline::Outline;
use crate::page::{Page, Pages};
use crate::page_label::PageLabels;
use crate::page_order::{PageDeed, PageOrder, PageRefusal, PageSource};

/// How deep an annotation's own entries are followed when it is copied: the parser's own bound.
const MAX_DEPTH: usize = 256;

/// What led to pages that are taken out and leads nowhere after it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LedThere {
    /// Links on the pages that stay. They stay with them.
    pub links: usize,
    /// The pages those are on.
    pub from: Vec<PageSource>,
    /// Bookmarks. They go with the pages.
    pub bookmarks: usize,
}

impl ViewState {
    /// Does `deed` to `pages`, those of them that are open. Answers whether that changed anything.
    ///
    /// # Errors
    ///
    /// [`PageRefusal`], and nothing is changed.
    pub fn do_to_pages(
        &mut self,
        document: &Document,
        pages: &[PageSource],
        deed: PageDeed,
    ) -> Result<bool, PageRefusal> {
        let standing = self.document_with_supplement(document);
        // not a repair: with nothing supplied, the document is the file as it was opened.
        let document = standing.as_ref().unwrap_or(document);
        let (before, own) = self.standing_order(document);
        let pages: Vec<PageSource> = before
            .places()
            .iter()
            .map(|place| place.source)
            .filter(|source| pages.contains(source))
            .collect();
        if pages.is_empty() {
            return Err(PageRefusal::NoSuchPage);
        }
        if !matches!(deed, PageDeed::Turn(_)) && has_parts(document) {
            return Err(PageRefusal::DocumentParts);
        }
        let mut order = before.clone();
        match deed {
            PageDeed::Delete if pages.len() == order.len() => {
                return Err(PageRefusal::TheLastPage);
            }
            PageDeed::Delete => order.delete(&pages),
            PageDeed::Turn(quarters) => order.turn(&pages, quarters),
            PageDeed::Before(at) => order.put_before(&pages, at),
            PageDeed::Duplicate => {
                self.duplicate_pages(document, &pages, &mut order)?;
            }
            PageDeed::CopyBefore(at) => {
                let copies = self.duplicate_pages(document, &pages, &mut order)?;
                order.put_before(&copies, at);
            }
        }
        if order == before {
            return Ok(false);
        }
        self.pages.stand_in(order, own);
        self.scripting.forget_order();
        Ok(true)
    }

    /// The order the pages are in now, and how many of them are the file's.
    fn standing_order(&self, document: &Document) -> (PageOrder, usize) {
        let own = self.pages_of(document).of_the_file();
        let order = self.pages.order.as_deref().cloned();
        (
            // not a repair: until somebody changes it, the order is the file's.
            order.unwrap_or_else(|| PageOrder::of(own, self.pages.appended.len())),
            own,
        )
    }

    /// Whether a person has changed the order of the pages, or turned one.
    #[must_use]
    pub fn has_page_order(&self) -> bool {
        self.pages.order.is_some()
    }

    /// A number that is another one once pages were added, or were put in another order: what is known by
    /// a page's place is of the pages it was found with only while this stays. Nought as the file opens.
    #[must_use]
    pub fn pages_stand_as(&self) -> usize {
        use std::hash::{Hash as _, Hasher as _};
        let added = self.pages.appended.len();
        let Some(order) = self.pages.order.as_ref() else {
            return added;
        };
        let mut hasher = std::hash::DefaultHasher::new();
        for place in order.places() {
            place.source.hash(&mut hasher);
        }
        // not a repair: any part of the number tells one order from another.
        usize::try_from(hasher.finish() | (1 << 31)).unwrap_or(usize::MAX)
    }

    /// The labels of the pages that are open, from `file`'s own (ISO 32000-2 §12.4.2); `None` where
    /// they are the file's as they stand.
    #[must_use]
    pub fn labels_in_order(&self, file: &PageLabels) -> Option<PageLabels> {
        let order = self.pages.order.as_ref()?;
        (!file.only_count()).then(|| order.labels(file))
    }

    /// `outline`, the file's, without the items that lead to pages taken out (ISO 32000-2 §12.3.3);
    /// `None` where it is the file's as it stands. An item with others under it that stay is a heading
    /// that leads nowhere.
    ///
    /// `of_the_file` is where each page stands in the file ([`Pages::indices`] of [`Pages::new`]).
    #[must_use]
    pub fn outline_in_order(
        &self,
        document: &Document,
        outline: &Outline,
        of_the_file: &BTreeMap<ObjectId, usize>,
    ) -> Option<Outline> {
        let order = self.pages.order.as_ref()?;
        let own = self.pages_of(document).of_the_file();
        let gone: BTreeSet<usize> = (0..own)
            .filter(|index| {
                !order.holds(PageSource::File(crate::page_order::PageOfFile::new(*index)))
            })
            .collect();
        (!gone.is_empty()).then(|| outline.without(document, of_the_file, &gone))
    }

    /// What leads to `pages` from those that stay and from the outline, counted before they go.
    ///
    /// Reads the annotations of every page that stays, once.
    #[must_use]
    pub fn leads_to(&self, document: &Document, pages: &[PageSource]) -> LedThere {
        let standing = self.document_with_supplement(document);
        // not a repair: with nothing supplied, the document is the file as it was opened.
        let document = standing.as_ref().unwrap_or(document);
        let open = self.pages_of(document);
        let gone: BTreeSet<usize> = pages
            .iter()
            .filter_map(|page| open.place_of(*page))
            .collect();
        let indices = open.indices();
        let leads = |destination: Option<crate::destination::Destination>| {
            destination
                .and_then(|destination| destination.page_index_with(document, &indices))
                .is_some_and(|index| gone.contains(&index))
        };
        let mut led = LedThere::default();
        for (index, page) in open.every().into_iter().enumerate() {
            let Some(page) = page.filter(|_| !gone.contains(&index)) else {
                continue;
            };
            let listed = crate::annotation::page_annots(document, &page.dict);
            // not a repair: a page that lists no annotations has no link.
            for entry in listed.as_array().unwrap_or_default() {
                let value = document.resolve(entry);
                let Some(annotation) = value.as_dict() else {
                    continue;
                };
                if leads(crate::outline::destination(document, annotation)) {
                    led.links = led.links.saturating_add(1);
                    let on = open.source(index).filter(|on| led.from.last() != Some(on));
                    led.from.extend(on);
                }
            }
        }
        let outline = Outline::read(document, &Pages::new(document));
        let outline = self
            .outline_in_order(document, &outline, &Pages::new(document).indices())
            // not a repair: with no page taken out, the outline is the file's.
            .unwrap_or(outline);
        let mut items: Vec<&crate::outline::Item> = outline.items.iter().collect();
        while let Some(item) = items.pop() {
            if leads(item.destination) {
                led.bookmarks = led.bookmarks.saturating_add(1);
            }
            items.extend(&item.children);
        }
        led
    }

    /// Makes one more page of each of `pages` and puts it behind it in `order`: the new ones.
    fn duplicate_pages(
        &mut self,
        document: &Document,
        pages: &[PageSource],
        order: &mut PageOrder,
    ) -> Result<Vec<PageSource>, PageRefusal> {
        let open = self.pages_of(document);
        let mut originals = Vec::with_capacity(pages.len());
        for source in pages {
            // not a repair: each was taken from the order just now.
            let index = open.place_of(*source).unwrap_or_default();
            let page = open.get(index).ok_or(PageRefusal::Uncopied(index))?;
            originals.push((*source, index, page));
        }
        // What a person did on the page is a page's as well, and the writer of a save is what says how
        // it is stated.
        let changed = if self.work() == Work::default() {
            BTreeMap::new()
        } else {
            let first = originals.first().map_or(0, |(_, index, _)| *index);
            self.changed_objects(document)
                .map_err(|_| PageRefusal::Uncopied(first))?
                .0
        };
        let mut copying = Copying {
            document,
            changed: &changed,
            pages: open.indices().into_keys().collect(),
            copies: BTreeMap::new(),
            objects: BTreeMap::new(),
            next: self.next_number(document),
        };
        let first = copying.next;
        let mut made = Vec::with_capacity(originals.len());
        for (source, index, page) in originals {
            let id = copying
                .page(&page)
                .map_err(|()| PageRefusal::HoldsFields(index))?;
            made.push((source, id));
        }
        let Copying { objects, next, .. } = copying;
        self.allocated = self.allocated.saturating_add(next.saturating_sub(first));
        let held = Supplement::over(self.supplement().map(AsRef::as_ref), objects);
        let mut copies = Vec::with_capacity(made.len());
        for (source, id) in made {
            let offset = self.pages.appended.len();
            self.pages.add(
                AppendedPage::Named(id),
                Vec::new(),
                Some(id),
                self.allocated,
            );
            order.duplicate(source, offset);
            copies.push(PageSource::Added(offset));
        }
        self.pages.supply(std::sync::Arc::new(held));
        Ok(copies)
    }
}

/// Whether the document is divided into parts (ISO 32000-2 §14.12).
fn has_parts(document: &Document) -> bool {
    document
        .catalog()
        .is_ok_and(|catalog| catalog.get("DPartRoot").is_some())
}

/// One copying of pages: the objects made so far, by the numbers the supplement holds them under.
struct Copying<'a> {
    document: &'a Document,
    /// What a save would write now: what a person did on the pages.
    changed: &'a BTreeMap<ObjectId, Object>,
    /// The pages that are open, which a copy names and never copies.
    pages: BTreeSet<ObjectId>,
    /// The copy of each object copied for the page in hand.
    copies: BTreeMap<ObjectId, ObjectId>,
    objects: BTreeMap<ObjectId, Object>,
    next: u32,
}

impl Copying<'_> {
    fn allocate(&mut self) -> ObjectId {
        let number = self.next;
        self.next = self.next.saturating_add(1);
        ObjectId {
            number,
            generation: 0,
        }
    }

    /// The object `id` as it stands with what a person did.
    fn stated(&self, id: ObjectId) -> Object {
        let (_, object) = pdf_syntax::place_of(id, |id| {
            self.changed
                .get(&id)
                .cloned()
                // not a repair: an object no edit reached is as the document states it.
                .unwrap_or_else(|| self.document.get(id))
        });
        object
    }

    /// A page like `page`, with a copy of each annotation on it, since an annotation belongs to one
    /// page (ISO 32000-2 §12.5.2). `Err` where a field's widget is among them.
    ///
    /// `/StructParents` and `/B` are left out: each names a place in something that names the page it
    /// came from.
    fn page(&mut self, page: &Page) -> Result<ObjectId, ()> {
        let written = page
            .id
            .filter(|id| self.changed.contains_key(&self.document.place_of(*id).0))
            .and_then(|id| self.stated(id).as_dict().cloned());
        // not a repair: a page no edit reached is written by no save, and is what it reads as.
        let mut dict = written.unwrap_or_else(|| page.dict.clone());
        for (key, value) in crate::page_tree_edit::inheritance(self.document, &dict).taken {
            dict.insert(Name::new(key.as_bytes()), value);
        }
        for gone in ["Parent", "StructParents", "B"] {
            dict.remove(gone);
        }
        dict.insert(
            Name::new(&b"Type"[..]),
            Object::Name(Name::new(&b"Page"[..])),
        );
        let listed = match dict.get("Annots") {
            Some(Object::Reference(id)) => self.stated(*id),
            Some(direct) => direct.clone(),
            None => Object::Null,
        };
        // not a repair: a page that lists no annotations has none to copy.
        let listed = listed.as_array().unwrap_or_default().to_vec();
        self.copies.clear();
        let id = self.allocate();
        // Each gets its number before any is copied, since one may name another: an answer, a popup.
        for entry in &listed {
            let value = match entry {
                Object::Reference(id) => self.stated(*id),
                direct => direct.clone(),
            };
            let widget = value
                .as_dict()
                .and_then(|dict| dict.get("Subtype"))
                .and_then(Object::as_name)
                .is_some_and(|subtype| subtype.as_bytes() == b"Widget");
            if widget {
                return Err(());
            }
            if let Some(annotation) = entry.as_reference() {
                let copy = self.allocate();
                self.copies.insert(annotation, copy);
            }
        }
        let mut entries = Vec::with_capacity(listed.len());
        for entry in listed {
            let stated = match &entry {
                Object::Reference(id) => self.stated(*id),
                direct => direct.clone(),
            };
            let mut copied = self.copied(&stated, 0);
            if let Object::Dictionary(annotation) = &mut copied {
                annotation.remove("StructParent");
                annotation.insert(Name::new(&b"P"[..]), Object::Reference(id));
            }
            match entry.as_reference().and_then(|id| self.copies.get(&id)) {
                Some(copy) => {
                    let copy = *copy;
                    self.objects.insert(copy, copied);
                    entries.push(Object::Reference(copy));
                }
                None => entries.push(copied),
            }
        }
        if entries.is_empty() {
            dict.remove("Annots");
        } else {
            dict.insert(Name::new(&b"Annots"[..]), Object::Array(entries.into()));
        }
        // The content a person changed is written under numbers no file has yet, so it is copied too.
        let dict = self.copied_entries(&dict, 0);
        self.objects.insert(id, Object::Dictionary(dict));
        Ok(id)
    }

    /// `object` with every reference in it to something copied, or to something a save has yet to
    /// write, led to a copy.
    fn copied(&mut self, object: &Object, depth: usize) -> Object {
        if depth > MAX_DEPTH {
            return object.clone();
        }
        let deeper = depth.saturating_add(1);
        match object {
            Object::Reference(id) => {
                if let Some(copy) = self.copies.get(id) {
                    return Object::Reference(*copy);
                }
                let changed = self.changed.get(id).filter(|_| !self.pages.contains(id));
                let Some(changed) = changed.filter(|object| !object.is_null()) else {
                    return object.clone();
                };
                let copy = self.allocate();
                self.copies.insert(*id, copy);
                let copied = self.copied(changed, deeper);
                self.objects.insert(copy, copied);
                Object::Reference(copy)
            }
            Object::Array(items) => Object::Array(
                items
                    .iter()
                    .map(|item| self.copied(item, deeper))
                    .collect::<Vec<_>>()
                    .into(),
            ),
            Object::Dictionary(dict) => Object::Dictionary(self.copied_entries(dict, deeper)),
            Object::Stream(stream) => {
                let mut stream = pdf_syntax::Stream::clone(stream);
                stream.dict = self.copied_entries(&stream.dict, deeper);
                Object::Stream(stream.into())
            }
            other => other.clone(),
        }
    }

    fn copied_entries(&mut self, dict: &Dictionary, depth: usize) -> Dictionary {
        let entries: Vec<(Name, Object)> = dict
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let mut out = Dictionary::new();
        for (key, value) in entries {
            out.insert(key, self.copied(&value, depth));
        }
        out
    }
}
