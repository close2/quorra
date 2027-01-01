//! What a page holds, and which pages have to be kept as pictures for an object to leave the file.
//!
//! **The one place that is asked**, whatever the object is: a function a shading names, a shading, a
//! pattern, a form, a colour space, a profile, a font. A page holds an object where any run of
//! references leads to it from the page's `/Contents`, `/Resources` or `/Group`, which are the three
//! entries a picture takes. An object a page's annotation draws with is held by the annotation and
//! not by the page, unless the picture is drawn with that annotation ([`TakenAlong`]).
//!
//! # An object more than one page holds
//!
//! It is one object, so it leaves the file only when no page names it any more. Each page that
//! draws with it is kept as a picture, and each holds in its own picture what the object drew there.
//!
//! A page can also hold an object that it never draws with: ISO 32000-2 §7.8.3 lets pages share
//! one resource dictionary, and many files give every page the same one. Such a page keeps its
//! content, and the entry that named the object leaves the dictionary ([`Taken::unnamed`], ADR
//! 11609). Whether a page draws with an entry is asked of the names in its content streams and in
//! those of the streams that draw with the page's resources for want of their own. Where one of
//! them does not read to its end the page is taken to draw with it, and so it is for a font, whose
//! name a field's default appearance can state too.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_archive::Entry;
use pdf_model::{Page, Pages};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::super::rewrite::appearance_streams;
use super::super::unreferenced::Removal;
use super::{
    From, MOST_REACHED, Reaching, TakenAlong, reached_from, references_of, resource_entries,
};

/// What has to go for some objects to leave the file.
#[derive(Debug, Default)]
pub(super) struct Taken {
    /// The pages (zero-based) to keep as pictures.
    pub(super) pages: BTreeSet<usize>,
    /// The entries of the other pages' resource dictionaries that name one of the objects and that no
    /// page keeping its content draws with.
    pub(super) unnamed: Removal,
}

impl Taken {
    /// These pages, and no entry of another's resources.
    pub(super) const fn pages(pages: BTreeSet<usize>) -> Self {
        Self {
            pages,
            unnamed: Removal {
                at: BTreeMap::new(),
                answers_bound_names: false,
                answers: BTreeSet::new(),
            },
        }
    }
}

/// Every object each page of a document holds, and every one an annotation that stays does.
pub(super) struct Holding<'d> {
    /// The document.
    document: &'d Document,
    /// Every object a page holds, with what named it.
    reaching: Reaching,
    /// Every object an annotation's appearance reaches the same way, which a picture leaves.
    annotations_reach: BTreeSet<ObjectId>,
    /// The pages, in order.
    pages: Vec<Option<Page>>,
    /// Each page object's index.
    pub(super) index_of: BTreeMap<ObjectId, usize>,
}

/// The names the streams that draw with one resource dictionary for want of their own state, by the
/// dictionary's address; `None` where they are not all known.
type Lent = BTreeMap<usize, Option<BTreeSet<Vec<u8>>>>;

/// Where a dictionary is written: the object, and the entries within it that lead to it.
type Place = (ObjectId, Vec<Entry>);

impl<'d> Holding<'d> {
    /// Both walks, and the page objects.
    pub(super) fn of(document: &'d Document, along: &TakenAlong) -> Self {
        let pages = Pages::new(document).every();
        let mut queue: Vec<Object> = Vec::new();
        let mut index_of = BTreeMap::new();
        for (index, page) in pages.iter().enumerate() {
            let Some(page) = page else {
                continue;
            };
            let staying = along.page_with(document, (index, &page.dict), false);
            queue.extend(appearance_streams(document, &staying));
            if let Some(id) = page.id {
                index_of.insert(id, index);
            }
        }
        queue.extend(
            along
                .staying
                .iter()
                .flat_map(|(&annotation, unshown)| unshown.streams_kept(document, annotation)),
        );
        Self {
            document,
            reaching: Reaching::with(document, From::Everything, along),
            annotations_reach: everything_from(document, queue),
            pages,
            index_of,
        }
    }

    /// What has to go for `objects` to leave the file, or `None` where one of them is held by no page or
    /// by an annotation that stays, so that no picture takes it.
    pub(super) fn taking(&self, objects: &BTreeSet<ObjectId>) -> Option<Taken> {
        let holding = self
            .reaching
            .pages_taking(objects, &self.annotations_reach)?;
        let above = self.reaching.above(objects);
        let mut taken = Taken::default();
        let mut lent = Lent::new();
        for index in holding {
            match self.named_and_not_drawn((index, objects, &above), &mut lent) {
                Some(entries) => taken.unnamed.take_in(entries),
                None => {
                    taken.pages.insert(index);
                }
            }
        }
        Some(taken)
    }

    /// The entries of the page's resources that lead to one of `objects`, where the page holds them
    /// through nothing else and draws with none of those entries; `None` otherwise. `above` is every
    /// object that leads to one.
    fn named_and_not_drawn(
        &self,
        (index, objects, above): (usize, &BTreeSet<ObjectId>, &BTreeSet<ObjectId>),
        lent: &mut Lent,
    ) -> Option<Removal> {
        let page = self.pages.get(index)?.as_ref()?;
        let leads = |value: &Object| {
            references_of(value)
                .iter()
                .filter_map(Object::as_reference)
                .any(|id| above.contains(&id))
        };
        let contents = super::super::hexadecimal::contents_of(self.document, &page.dict);
        if contents.iter().any(|id| above.contains(id)) || page.dict.get("Group").is_some_and(leads)
        {
            return None;
        }
        let (place, resources) = self.resources_of(page)?;
        let mut entries: Vec<(Place, Name)> = Vec::new();
        if objects.contains(&place.0) {
            return None;
        }
        for (category, value) in resources.iter() {
            let (at, through) = placed(self.document, &place, category, value);
            if objects.contains(&at) {
                return None;
            }
            let Object::Dictionary(named) = self.document.resolve(value) else {
                if leads(value) {
                    return None;
                }
                continue;
            };
            for (name, _) in named.iter().filter(|(_, value)| leads(value)) {
                if category.as_bytes() == b"Font" {
                    return None;
                }
                entries.push(((at, through.clone()), name.clone()));
            }
        }
        if entries.is_empty() {
            return None;
        }
        let own = page.dict.get("Contents").map_or_else(
            || Some(BTreeSet::new()),
            |contents| pdf_archive::names_stated_in(self.document, contents),
        )?;
        let below = lent
            .entry(Arc::as_ptr(&page.resources).addr())
            .or_insert_with(|| self.names_lent_to(page))
            .as_ref()?;
        let mut unnamed = Removal::default();
        for ((at, through), name) in entries {
            if pdf_archive::stands_in_unnamed(name.as_bytes())
                || own.contains(name.as_bytes())
                || below.contains(name.as_bytes())
            {
                return None;
            }
            unnamed.at.entry(at).or_default().push((through, name));
        }
        Some(unnamed)
    }

    /// The names stated by every stream `page` reaches that has no `/Resources` of its own and so
    /// draws with its page's: a form or a pattern, a Type 3 font's glyph procedures, an annotation's
    /// appearance.
    fn names_lent_to(&self, page: &Page) -> Option<BTreeSet<Vec<u8>>> {
        let mut queue = Vec::new();
        resource_entries(self.document, &page.resources, &mut queue);
        queue.extend(appearance_streams(self.document, &page.dict));
        let reached = reached_from(self.document, queue);
        if reached.len() >= MOST_REACHED {
            return None;
        }
        let mut names = BTreeSet::new();
        for id in reached {
            let object = self.document.get(id);
            let Some(dict) = object.as_dict() else {
                continue;
            };
            if self.document.get_key(dict, "Resources").as_dict().is_some() {
                continue;
            }
            let form =
                self.document.get_key(dict, "Subtype").as_name() == Some(&Name::new(&b"Form"[..]));
            let pattern = self.document.get_key(dict, "PatternType").as_integer() == Some(1);
            if form || pattern {
                let stated = pdf_archive::names_stated_in(self.document, &Object::Reference(id))?;
                names.extend(stated);
            }
            if let Some(procedures) = self.document.get_key(dict, "CharProcs").as_dict() {
                for (_, procedure) in procedures.iter() {
                    names.extend(pdf_archive::names_stated_in(self.document, procedure)?);
                }
            }
        }
        Some(names)
    }

    /// The resource dictionary `page` draws with and where it is written: its own, or the one of the
    /// nearest page tree node above it (ISO 32000-2 §7.7.3.4).
    fn resources_of(&self, page: &Page) -> Option<(Place, Dictionary)> {
        let key = Name::new(&b"Resources"[..]);
        let mut at = page.id?;
        let mut climbed = BTreeSet::new();
        while climbed.insert(at) {
            let object = self.document.get(at);
            let dict = object.as_dict()?;
            if let Some(stated) = dict.get("Resources") {
                let place = placed(self.document, &(at, Vec::new()), &key, stated);
                let resources = self.document.resolve(stated).as_dict()?.clone();
                return (resources == *page.resources).then_some((place, resources));
            }
            at = dict.get("Parent")?.as_reference()?;
        }
        None
    }
}

/// Where `value` is written, which the dictionary at `holder` states under `key`.
fn placed(document: &Document, holder: &Place, key: &Name, value: &Object) -> Place {
    let Some(mut at) = value.as_reference() else {
        let mut through = holder.1.clone();
        through.push(Entry::Key(key.clone()));
        return (holder.0, through);
    };
    // A reference to a reference is followed to the object that holds the value.
    let mut followed = BTreeSet::new();
    while followed.insert(at)
        && let Some(next) = document.get(at).as_reference()
    {
        at = next;
    }
    (at, Vec::new())
}

/// Every object the references of `queue` lead to, through every reference below them, bounded at
/// [`MOST_REACHED`].
pub(super) fn everything_from(document: &Document, mut queue: Vec<Object>) -> BTreeSet<ObjectId> {
    let mut reached = BTreeSet::new();
    while let Some(next) = queue.pop() {
        if reached.len() >= MOST_REACHED {
            break;
        }
        if let Some(id) = next.as_reference()
            && reached.insert(id)
        {
            queue.extend(references_of(&document.get(id)));
        }
    }
    reached
}
