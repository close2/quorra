//! The resources the reader used, and the empty resources for names it found nothing for, written
//! into the objects that hold them (`super::super::reader_resources` decides which, `doc/adr/2500`).
use std::collections::BTreeMap;

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};

use super::super::page_colours::Copy;
use super::super::reader_resources::{Addition, Edit, FormCopy, Place};
use super::{Rewrite, Rewriter, Rewritten, count};

impl Rewriter<'_> {
    /// A form, pattern or appearance that states no `/Resources` is given the dictionary the
    /// reader read it against.
    ///
    /// ISO 19005-2 section 6.2.2 and ISO 19005-4 section 6.2.2 ask for an explicit association;
    /// ISO 32000-2 §7.8.3 ends the reader's search at the page's resources, so the value written
    /// is the one every name already resolved through. **Never over an entry that is there.**
    pub(super) fn give_reader_resources(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::PageResources) {
            return false;
        }
        let Some(edits) = self.form_resources.and_then(|found| found.at.get(&id)) else {
            return false;
        };
        let mut changed = false;
        for edit in edits {
            match edit {
                Edit::Assign(value) if out.get("Resources").is_none() => {
                    out.insert(Name::new(&b"Resources"[..]), value.clone());
                    count(applied, Rewrite::PageResources);
                    changed = true;
                }
                Edit::Retarget {
                    place,
                    name,
                    from,
                    to,
                } if retarget_at(place, out, name, *from, *to) => {
                    count(applied, Rewrite::PageResources);
                    changed = true;
                }
                Edit::Assign(_) | Edit::Retarget { .. } | Edit::Define(..) => {}
            }
        }
        changed
    }

    /// A form written again for the pages whose resources it states: the form's own rewrites,
    /// then the resources of those pages in place of the ones it was assigned.
    ///
    /// The copy is built from the source form, not from a rewritten value, because the rewrites
    /// are decided per object and this object has no number of its own in the source.
    pub(super) fn form_copy(
        &self,
        copy: &FormCopy,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> Object {
        let source = self.document.get(copy.of);
        let rewritten = match self.rewrite(copy.of, &source, applied) {
            Rewritten::Changed(changed) => changed,
            Rewritten::Carried => source,
        };
        let Object::Stream(stream) = rewritten else {
            return rewritten;
        };
        let mut dict = stream.dict.clone();
        dict.insert(
            Name::new(&b"Resources"[..]),
            Object::Reference(copy.resources),
        );
        Object::Stream(std::sync::Arc::new(Stream {
            dict,
            data: stream.data.clone(),
            decryption_failed: stream.decryption_failed,
        }))
    }

    /// An object this conversion added is the dictionary `assign` wrote for a page's direct
    /// resources, and the names the forms that share it used and nothing defined are defined in it.
    ///
    /// An added object does not pass through [`Rewriter::rewrite`], so what is planned against it is
    /// done here.
    pub(super) fn define_in_added(
        &self,
        id: ObjectId,
        added: Object,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> Object {
        if let Some(copy) = self.page_colours.and_then(|found| found.copies.get(&id)) {
            return self.copy_in_colours(copy, applied);
        }
        let value = if let Some(copy) = self.form_resources.and_then(|found| found.copies.get(&id))
        {
            self.form_copy(copy, applied)
        } else if let Object::Dictionary(mut dict) = added {
            self.give_reader_resources(id, &mut dict, applied);
            self.define_empty_resources(id, &mut dict, applied);
            Object::Dictionary(dict)
        } else {
            return added;
        };
        self.with_the_copies(id, &value).unwrap_or(value)
    }

    /// An object written again for the pages of one set of default colour spaces: the object's own
    /// rewrites, those colours where it is a form that states no resources, and the copies in place
    /// of what it names (`super::super::page_colours`, ADR 10509).
    fn copy_in_colours(&self, copy: &Copy, applied: &mut BTreeMap<Rewrite, usize>) -> Object {
        let source = self.document.get(copy.of);
        let rewritten = match self.rewrite(copy.of, &source, applied) {
            Rewritten::Changed(changed) => changed,
            Rewritten::Carried => source,
        };
        let rewritten = match (&rewritten, self.page_colours) {
            (Object::Stream(stream), Some(colours)) if copy.coloured => {
                let mut dict = stream.dict.clone();
                dict.insert(
                    Name::new(&b"Resources"[..]),
                    Object::Dictionary(self.with_the_defaults(colours.of_set(copy.set))),
                );
                Object::Stream(std::sync::Arc::new(Stream {
                    dict,
                    data: stream.data.clone(),
                    decryption_failed: stream.decryption_failed,
                }))
            }
            _ => rewritten,
        };
        self.named_as_in(copy.set, &rewritten).unwrap_or(rewritten)
    }

    /// `rewritten` with the copies of its set in place of what it names, where the object is one
    /// set of colours' alone.
    pub(super) fn naming_the_copies(
        &self,
        id: ObjectId,
        source: &Object,
        rewritten: Rewritten,
    ) -> Rewritten {
        let value = match &rewritten {
            Rewritten::Changed(changed) => changed,
            Rewritten::Carried => source,
        };
        let changed = self
            .with_the_copies(id, value)
            .or_else(|| self.content_item_on_its_page(id, value));
        match changed {
            Some(changed) => Rewritten::Changed(changed),
            None => rewritten,
        }
    }

    /// `value`, a structure element or one of its content items held as an object, naming the copy
    /// of a form that the page of the item reaches, or `None` where it names none.
    ///
    /// ISO 32000-2 §14.7.5.3, Table 358: an object reference's `/Pg` is "\[t]he page object of the
    /// page on which the object shall be rendered", and its NOTE 2 gives each page a reference of
    /// its own. A page that reaches a copy renders the source's object no more, so its reference
    /// names the copy, and so does a marked-content reference's `/Stm` (Table 357). An item that
    /// states no `/Pg` is on that of the element around it, also where the item, or the array of
    /// them, is an object `id` of its own ([`Self::pages_of_held_items`]).
    fn content_item_on_its_page(&self, id: ObjectId, value: &Object) -> Option<Object> {
        if !self.copies_forms() || value.as_stream().is_some() {
            return None;
        }
        let around = self.held_items.get(&id).copied();
        let Some(dict) = value.as_dict() else {
            return self.content_items(value, around?, 0);
        };
        let page = around.flatten().filter(|_| is_a_content_item(dict));
        self.content_item(dict, page, 0).map(Object::Dictionary)
    }

    /// Whether this conversion writes a form again for some of the pages that draw it.
    fn copies_forms(&self) -> bool {
        self.form_resources
            .is_some_and(|found| !found.on_page.is_empty())
            || self
                .page_colours
                .is_some_and(|found| !found.copies.is_empty())
    }

    /// For each object the structure tree's `/K` entries name, the `/Pg` of the element around it,
    /// or `None` where that element states none or two elements around it differ. Empty where no
    /// form is written again, since only a content item's page asks.
    ///
    /// An object is read again only where its answer became `None`, so each is read twice at most.
    pub(super) fn pages_of_held_items(&self) -> BTreeMap<ObjectId, Option<ObjectId>> {
        let mut found: BTreeMap<ObjectId, Option<ObjectId>> = BTreeMap::new();
        // not a repair: a document whose catalog cannot be read has no structure tree to answer by,
        //   and the walk that writes the file has already refused it.
        let Some(catalog) = self.document.catalog().ok().filter(|_| self.copies_forms()) else {
            return found;
        };
        let root = self.document.get_key(&catalog, "StructTreeRoot");
        let mut pending: Vec<(Object, Option<ObjectId>)> = root
            .as_dict()
            .and_then(|root| root.get("K"))
            .map(|kids| (kids.clone(), None))
            .into_iter()
            .collect();
        while let Some((value, page)) = pending.pop() {
            match value {
                Object::Reference(id) => {
                    let page = match found.get(&id) {
                        None => page,
                        Some(Some(before)) if Some(*before) != page => None,
                        Some(_) => continue,
                    };
                    found.insert(id, page);
                    pending.push((self.document.get(id), page));
                }
                Object::Array(items) => {
                    pending.extend(items.iter().map(|item| (item.clone(), page)));
                }
                Object::Dictionary(dict) if !is_a_content_item(&dict) => {
                    if let Some(kids) = dict.get("K") {
                        pending.push((kids.clone(), dict.get("Pg").and_then(Object::as_reference)));
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// [`Self::content_item_on_its_page`] of one dictionary; `page` is the `/Pg` of the element
    /// around it, which an item that states none is rendered on.
    fn content_item(
        &self,
        dict: &Dictionary,
        page: Option<ObjectId>,
        depth: usize,
    ) -> Option<Dictionary> {
        if depth >= super::MAX_WALK_DEPTH {
            return None;
        }
        let page = dict.get("Pg").and_then(Object::as_reference).or(page);
        let kind = dict.get("Type").and_then(Object::as_name);
        let entry = match kind.map(Name::as_bytes) {
            Some(b"OBJR") => "Obj",
            Some(b"MCR") => "Stm",
            _ => {
                dict.get("S")?;
                let kids = self.content_items(dict.get("K")?, page, depth.saturating_add(1))?;
                let mut out = dict.clone();
                out.insert(Name::new(&b"K"[..]), kids);
                return Some(out);
            }
        };
        let copy = self.copy_reached(page?, dict.get(entry)?.as_reference()?)?;
        let mut out = dict.clone();
        out.insert(Name::new(entry.as_bytes()), Object::Reference(copy));
        Some(out)
    }

    /// [`Self::content_item`] of an element's `/K`, where it is written in the element itself.
    fn content_items(&self, kids: &Object, page: Option<ObjectId>, depth: usize) -> Option<Object> {
        match kids {
            Object::Dictionary(item) => {
                self.content_item(item, page, depth).map(Object::Dictionary)
            }
            Object::Array(items) => {
                let mut changed = false;
                let items: Vec<Object> = items
                    .iter()
                    .map(|item| {
                        let named = item
                            .as_dict()
                            .and_then(|item| self.content_item(item, page, depth));
                        changed |= named.is_some();
                        named.map_or_else(|| item.clone(), Object::Dictionary)
                    })
                    .collect();
                changed.then(|| Object::Array(items.into()))
            }
            _ => None,
        }
    }

    /// The copy of `form` that `page` reaches in its place.
    fn copy_reached(&self, page: ObjectId, form: ObjectId) -> Option<ObjectId> {
        let by_name = self
            .form_resources
            .and_then(|found| found.on_page.get(&(page, form)).copied());
        by_name.or_else(|| {
            self.defaults_written().iter().flatten().next()?;
            let colours = self.page_colours?;
            colours
                .renamed
                .get(colours.holders.get(&page)?)?
                .get(&form)
                .copied()
        })
    }

    /// `value`, the object `id`, naming the copies of its set, or `None` where that changes nothing.
    fn with_the_copies(&self, id: ObjectId, value: &Object) -> Option<Object> {
        // A document no default is written into is left naming what it names.
        self.defaults_written().iter().flatten().next()?;
        self.named_as_in(*self.page_colours?.holders.get(&id)?, value)
    }

    /// `value` with every reference to an object that `set` has a copy of naming the copy, or
    /// `None` where it holds none.
    fn named_as_in(&self, set: usize, value: &Object) -> Option<Object> {
        renamed(value, self.page_colours?.renamed.get(&set)?, 0)
    }

    /// A name no dictionary defined is defined as an empty resource of its category.
    ///
    /// **Never over an entry that is there**, so a shared dictionary reached by two edits is
    /// written once. An entry whose value resolves to null is not there: ISO 32000-2 §7.3.9 makes
    /// it equivalent to omitting the entry, and a reference to an object the file does not define
    /// the same as null, so the reader drew nothing for the name and the survey reports it
    /// undefined (`doc/adr/2550`).
    pub(super) fn define_empty_resources(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::EmptyResourceDefined) {
            return false;
        }
        let Some(edits) = self.defined_resources.and_then(|found| found.at.get(&id)) else {
            return false;
        };
        let mut changed = false;
        for edit in edits {
            match edit {
                // A page that inherits a dictionary written in an ancestor is given its own copy
                // first, so that the name is defined in the page's and in no other page's.
                Edit::Assign(value) if out.get("Resources").is_none() => {
                    out.insert(Name::new(&b"Resources"[..]), value.clone());
                    changed = true;
                }
                Edit::Define(place, addition) if define(self.document, place, addition, out) => {
                    count(applied, Rewrite::EmptyResourceDefined);
                    changed = true;
                }
                Edit::Assign(_) | Edit::Define(..) | Edit::Retarget { .. } => {}
            }
        }
        changed
    }
}

/// `value` with each reference `names` has another object for made to name that object, or `None`
/// where there is none within [`super::MAX_WALK_DEPTH`].
fn renamed(value: &Object, names: &BTreeMap<ObjectId, ObjectId>, depth: usize) -> Option<Object> {
    if depth >= super::MAX_WALK_DEPTH {
        return None;
    }
    let deeper = depth.saturating_add(1);
    match value {
        Object::Reference(id) => names.get(id).copied().map(Object::Reference),
        Object::Array(items) => {
            let changed: Vec<Option<Object>> = items
                .iter()
                .map(|item| renamed(item, names, deeper))
                .collect();
            changed.iter().any(Option::is_some).then(|| {
                Object::Array(
                    items
                        .iter()
                        .zip(changed)
                        .map(|(item, changed)| changed.unwrap_or_else(|| item.clone()))
                        .collect(),
                )
            })
        }
        Object::Dictionary(dict) => renamed_in(dict, names, deeper).map(Object::Dictionary),
        Object::Stream(stream) => renamed_in(&stream.dict, names, deeper).map(|dict| {
            Object::Stream(std::sync::Arc::new(Stream {
                dict,
                data: stream.data.clone(),
                decryption_failed: stream.decryption_failed,
            }))
        }),
        _ => None,
    }
}

/// [`renamed`] of a dictionary's entries.
fn renamed_in(
    dict: &Dictionary,
    names: &BTreeMap<ObjectId, ObjectId>,
    depth: usize,
) -> Option<Dictionary> {
    let mut out: Option<Dictionary> = None;
    for (key, value) in dict.iter() {
        if let Some(changed) = renamed(value, names, depth) {
            out.get_or_insert_with(|| dict.clone())
                .insert(key.clone(), changed);
        }
    }
    out
}

/// [`retarget`] in the table the place names: the object's own, or the one in its direct
/// `/Resources` (a page writing its resources in its own dictionary, `doc/adr/8310`).
fn retarget_at(
    place: &Place,
    out: &mut Dictionary,
    name: &[u8],
    from: ObjectId,
    to: ObjectId,
) -> bool {
    match place {
        Place::Itself => retarget(out, name, from, to),
        Place::OwnResources => match out.remove("Resources") {
            Some(Object::Dictionary(mut resources)) => {
                let changed = retarget(&mut resources, name, from, to);
                out.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
                changed
            }
            Some(other) => {
                out.insert(Name::new(&b"Resources"[..]), other);
                false
            }
            None => false,
        },
        Place::Table => false,
    }
}

/// Makes the entries of the object's own `XObject` table that are named `name` and name `from`
/// name `to`, and says whether one was.
fn retarget(resources: &mut Dictionary, name: &[u8], from: ObjectId, to: ObjectId) -> bool {
    let Some(Object::Dictionary(table)) = resources.get("XObject") else {
        return false;
    };
    let name = Name::new(name.to_vec());
    if table.get_by_name(&name).and_then(Object::as_reference) != Some(from) {
        return false;
    }
    let mut table = table.clone();
    table.insert(name, Object::Reference(to));
    resources.insert(Name::new(&b"XObject"[..]), Object::Dictionary(table));
    true
}

/// Defines one name in the place the plan chose, and says whether anything was written.
///
/// The tables are taken out of their holder and put back rather than copied, because a stream that
/// names tens of thousands of missing resources reaches this once for each, and a copy of the
/// table per name would make the rewrite quadratic.
fn define(document: &Document, place: &Place, addition: &Addition, out: &mut Dictionary) -> bool {
    match place {
        Place::OwnResources => match out.remove("Resources") {
            Some(Object::Dictionary(mut resources)) => {
                let written = define_in(document, &mut resources, addition);
                out.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
                written
            }
            Some(other) => {
                out.insert(Name::new(&b"Resources"[..]), other);
                false
            }
            None => false,
        },
        Place::Itself => define_in(document, out, addition),
        Place::Table => insert_name(document, out, addition),
    }
}

/// Defines the name in the category table of a resources dictionary.
///
/// A table that is not a direct dictionary was planned as a [`Place::Table`] edit on its own
/// object, so any other value here is left as it is.
fn define_in(document: &Document, resources: &mut Dictionary, addition: &Addition) -> bool {
    let key = Name::new(addition.category.as_bytes());
    match resources.remove(addition.category) {
        Some(Object::Dictionary(mut table)) => {
            let written = insert_name(document, &mut table, addition);
            resources.insert(key, Object::Dictionary(table));
            written
        }
        None => {
            let mut table = Dictionary::new();
            insert_name(document, &mut table, addition);
            resources.insert(key, Object::Dictionary(table));
            true
        }
        Some(other) => {
            resources.insert(key, other);
            false
        }
    }
}

/// Adds the name to a table that does not hold it, or holds it with a value that resolves to null.
///
/// The value this conversion writes is a reference to an object of its own, which the source does
/// not define either, so an entry already holding it is the one a second edit of a shared table
/// finds, and is left as it is.
fn insert_name(document: &Document, table: &mut Dictionary, addition: &Addition) -> bool {
    let name = Name::new(addition.name.clone());
    if let Some(entry) = table.get_by_name(&name)
        && (*entry == addition.value || !document.resolve(entry).is_null())
    {
        return false;
    }
    table.insert(name, addition.value.clone());
    true
}

/// Whether a dictionary of the structure tree is a content item and not an element: ISO 32000-2
/// §14.7.5's object reference or marked-content reference, whose `/Type` is required.
fn is_a_content_item(dict: &Dictionary) -> bool {
    dict.get("Type")
        .and_then(Object::as_name)
        .is_some_and(|kind| matches!(kind.as_bytes(), b"OBJR" | b"MCR"))
}
