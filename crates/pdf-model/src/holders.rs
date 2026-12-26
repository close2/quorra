//! What in a document still names an object: the question an act that takes a file out asks before it
//! marks anything free (ADR 10396).
//!
//! ISO 32000-2 §7.5.6 has an update mark a deleted object free in its cross-reference entry, and
//! §7.3.10 says what that makes of every reference to it that is left:
//!
//! > An indirect reference to an undefined object shall not be considered an error by a PDF
//! > processor; it shall be treated as a reference to the null object.
//!
//! So an object something else still names is not the act's to free: the other loses its value and
//! nothing in the file says so. An embedded file has many such others. §14.13 lets the catalog, a page,
//! marked content, a structure element, an `XObject`, a document part and an annotation each name
//! one, §12.5.6.15's annotation names one, an action does, and §7.9.6's tree may file one under two
//! keys.
//!
//! **No list of those places is kept here.** The document is walked from its trailer, each object once,
//! as [`Holders::of`] is told each object reads now, and what the walk does not reach is what nothing
//! names. An object the walk does not reach holds nothing: a file an earlier writer left behind with
//! an annotation nothing lists any more is no reason to keep a stream in use. Where the page tree is
//! unusable and the pages are found by a scan, the pages found are walked from as well, since they are
//! what a person is shown.
//!
//! The walk reads every object of the document once, which is the price of not keeping a list. It is
//! paid by a person's own act of taking a file out, once for all the files taken out together, and by
//! nothing else.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use pdf_syntax::{Dictionary, Document, Object, ObjectId, place_of};

/// How deep one object's value is walked for references: one more than the parser's own nesting
/// bound, `pdf_syntax::Limits::DEFAULT`'s, so that every value it admits is walked whole.
const MAX_DEPTH: usize = 257;

/// How many objects are climbed from a reference to something a person knows by name.
const MAX_CLIMB: usize = 64;

/// How many holders of one object are kept to be named; any past it add nothing a person can use.
const MAX_NAMED: usize = 16;

/// How the object that holds it names a file, where that is no name of its own: Table 43's `/EF` with
/// its five keys and `/RF`, and a name tree's own two. The entry worth saying is the one above.
const INSIDE_A_FILE: [&[u8]; 9] = [
    b"EF", b"RF", b"F", b"UF", b"DOS", b"Mac", b"Unix", b"Names", b"Kids",
];

/// What of a document names each of the objects asked about.
pub(crate) struct Holders<'a> {
    document: &'a Document,
    /// What an object says now, one that is only a reference as that reference.
    stated: &'a dyn Fn(ObjectId) -> Object,
    /// Every object reached, with the one it was first reached from; none for the trailer's.
    reached: BTreeMap<ObjectId, Option<ObjectId>>,
    /// For each object asked about, the objects that name it.
    naming: BTreeMap<ObjectId, Vec<ObjectId>>,
    /// Each page's index by the objects that lead to it, read when a holder is first put in words.
    pages: OnceCell<BTreeMap<ObjectId, usize>>,
}

impl<'a> Holders<'a> {
    /// Walks `document` for what names any of `sought`, each the object that holds its value
    /// ([`pdf_syntax::place_of`]).
    ///
    /// `stated` answers what an object says once the act is done: the update's own copy, null for what it
    /// has already marked free, and otherwise the file's.
    pub(crate) fn of(
        document: &'a Document,
        stated: &'a dyn Fn(ObjectId) -> Object,
        sought: &BTreeSet<ObjectId>,
    ) -> Self {
        let mut found = Self {
            document,
            stated,
            reached: BTreeMap::new(),
            naming: BTreeMap::new(),
            pages: OnceCell::new(),
        };
        let mut queue = VecDeque::new();
        for (_, value) in document.trailer().iter() {
            found.enter(value, None, sought, &mut queue);
        }
        let pages = crate::Pages::new(document);
        if pages.found_by_scanning().is_some() {
            for page in (0..pages.len()).filter_map(|index| pages.get(index)?.id) {
                found.enter(&Object::Reference(page), None, sought, &mut queue);
            }
        }
        while let Some(id) = queue.pop_front() {
            found.enter(&stated(id), Some(id), sought, &mut queue);
        }
        found
    }

    /// Notes every reference in `value`, which `from` holds, and queues each object met first here.
    fn enter(
        &mut self,
        value: &Object,
        from: Option<ObjectId>,
        sought: &BTreeSet<ObjectId>,
        queue: &mut VecDeque<ObjectId>,
    ) {
        for named in references(value) {
            let (place, _) = place_of(named, self.stated);
            if let Some(from) = from
                && sought.contains(&place)
            {
                let naming = self.naming.entry(place).or_default();
                if naming.len() < MAX_NAMED && !naming.contains(&from) {
                    naming.push(from);
                }
            }
            self.reached.entry(place).or_insert_with(|| {
                queue.push_back(place);
                from
            });
        }
    }

    /// Whether anything the document leads to names `object`.
    pub(crate) fn reach(&self, object: ObjectId) -> bool {
        self.reached.contains_key(&object)
    }

    /// What names any of `objects`, each as a person knows it and once; `objects` that name one
    /// another are not among them, and neither is the document's own list of its files, whose
    /// names the caller has.
    pub(crate) fn said_of(&self, objects: &[ObjectId]) -> Vec<String> {
        let mut said = Vec::new();
        for object in objects {
            let naming = self.naming.get(object).map_or(&[][..], Vec::as_slice);
            for holder in naming.iter().filter(|holder| !objects.contains(holder)) {
                if let Some(one) = self.said(*object, *holder)
                    && !said.contains(&one)
                {
                    said.push(one);
                }
            }
        }
        said
    }

    /// The entry by which `holder` leads to `object`, in the nearest thing above it that a person
    /// knows: a page by its number, an element by its type.
    fn said(&self, object: ObjectId, holder: ObjectId) -> Option<String> {
        let (mut object, mut holder) = (object, holder);
        let mut entry: Option<String> = None;
        for _ in 0..MAX_CLIMB {
            let value = (self.stated)(holder);
            // not a repair: how a holder is named; one with no path to the object is passed by and
            // the one above it asked.
            let path = self.path_to(&value, object).unwrap_or_default();
            for (at, (dict, key)) in path.iter().enumerate().rev() {
                if *key == b"EmbeddedFiles" {
                    return None;
                }
                if entry.is_none() && !INSIDE_A_FILE.contains(key) {
                    entry = Some(String::from_utf8_lossy(key).into_owned());
                }
                if let (Some(entry), Some(kind)) = (&entry, self.kind(dict, holder, at == 0)) {
                    return Some(match kind {
                        Kind::Annotation(whose) => whose,
                        Kind::Other(whose, on) => format!("{whose}'s /{entry}{on}"),
                    });
                }
            }
            let Some(above) = self.reached.get(&holder).copied().flatten() else {
                break;
            };
            (object, holder) = (holder, above);
        }
        Some(format!("object {} {}", holder.number, holder.generation))
    }

    /// The dictionaries entered from `value` to its first reference to `object`, outermost first,
    /// with the key taken in each.
    fn path_to<'v>(
        &self,
        value: &'v Object,
        object: ObjectId,
    ) -> Option<Vec<(&'v Dictionary, &'v [u8])>> {
        fn within<'v>(
            value: &'v Object,
            is: &dyn Fn(ObjectId) -> bool,
            path: &mut Vec<(&'v Dictionary, &'v [u8])>,
            depth: usize,
        ) -> bool {
            if depth > MAX_DEPTH {
                return false;
            }
            let below = depth.saturating_add(1);
            let dict = match value {
                Object::Reference(id) => return is(*id),
                Object::Array(items) => {
                    return items.iter().any(|item| within(item, is, path, below));
                }
                Object::Dictionary(dict) => dict,
                Object::Stream(stream) => &stream.dict,
                _ => return false,
            };
            dict.iter().any(|(key, value)| {
                path.push((dict, key.as_bytes()));
                let found = within(value, is, path, below);
                if !found {
                    path.pop();
                }
                found
            })
        }
        let mut path = Vec::new();
        let is = |id| place_of(id, self.stated).0 == object;
        within(value, &is, &mut path, 0).then_some(path)
    }

    /// What `dict` is, where a person knows it: the value of the object `holder` where it is
    /// all of it, and otherwise written inside it.
    fn kind(&self, dict: &Dictionary, holder: ObjectId, is_all: bool) -> Option<Kind> {
        let name = |key: &str| {
            let value = match dict.get(key)? {
                Object::Reference(id) => place_of(*id, self.stated).1,
                direct => direct.clone(),
            };
            value.as_name().map(|name| name.as_bytes().to_vec())
        };
        let page_of = |key: &str| {
            let page = dict.get(key).and_then(Object::as_reference)?;
            self.page_number(page)
        };
        if let Some(page) = is_all.then(|| self.page_number(holder)).flatten() {
            return Some(Kind::Other(format!("page {page}"), String::new()));
        }
        let root = self.document.trailer().get("Root");
        let root = root
            .and_then(Object::as_reference)
            .map(|root| place_of(root, self.stated).0);
        if is_all && root == Some(holder) {
            return Some(Kind::Other("the catalog".to_owned(), String::new()));
        }
        let subtype = name("Subtype");
        if dict.get("Rect").is_some() && subtype.is_some() {
            let page = page_of("P").or_else(|| self.page_listing(holder));
            return Some(Kind::Annotation(page.map_or_else(
                || "an annotation".to_owned(),
                |page| format!("page {page}'s annotation"),
            )));
        }
        let (named, kind) = (name("Type"), name("S"));
        let whose = match (named.as_deref(), subtype.as_deref(), kind) {
            (Some(b"DPart"), ..) => "a document part".to_owned(),
            (Some(b"StructElem"), _, Some(kind)) => element(&kind),
            // Table 355 makes an element's `/Type` optional, and requires its `/S` and `/P`.
            (None, None, Some(kind)) if dict.get("P").is_some() => element(&kind),
            (_, Some(b"Form"), _) => "a form XObject".to_owned(),
            (_, Some(b"Image"), _) => "an image XObject".to_owned(),
            _ => return None,
        };
        let on = page_of("Pg").map_or_else(String::new, |page| format!(" on page {page}"));
        Some(Kind::Other(whose, on))
    }

    /// The number of the page the object `id` leads to, counted from one.
    fn page_number(&self, id: ObjectId) -> Option<usize> {
        let pages = self
            .pages
            .get_or_init(|| crate::Pages::new(self.document).indices());
        crate::page::index_in(self.document, pages, id).map(|index| index.saturating_add(1))
    }

    /// The number of the page that lists the annotation `holder` is or holds, which Table 166 does
    /// not require to name its page itself: the page is `holder`, or its `/Annots` is, or that
    /// array names it.
    fn page_listing(&self, holder: ObjectId) -> Option<usize> {
        if let Some(page) = self.page_number(holder) {
            return Some(page);
        }
        let is_it = |id: ObjectId| place_of(id, self.stated).0 == holder;
        let lists = |page: ObjectId| {
            let (_, page) = place_of(page, self.stated);
            let annots = page.as_dict().and_then(|page| page.get("Annots")).cloned();
            match annots {
                Some(Object::Reference(array)) => {
                    is_it(array)
                        || place_of(array, self.stated)
                            .1
                            .as_array()
                            .is_some_and(|entries| {
                                entries.iter().filter_map(Object::as_reference).any(is_it)
                            })
                }
                Some(Object::Array(entries)) => {
                    entries.iter().filter_map(Object::as_reference).any(is_it)
                }
                _ => false,
            }
        };
        // `page_number` filled the map this reads.
        let pages = self.pages.get()?;
        let (_, index) = pages.iter().find(|(page, _)| lists(**page))?;
        Some(index.saturating_add(1))
    }
}

/// What a dictionary that names an object is.
enum Kind {
    /// An annotation, which a person knows as the file's icon and not by the entry it uses.
    Annotation(String),
    /// Anything else, and where it is: said with the entry between the two.
    Other(String, String),
}

/// A structure element by its type.
fn element(kind: &[u8]) -> String {
    let kind = String::from_utf8_lossy(kind);
    format!("a {kind} element")
}

/// Every reference in `value`, no object of its own entered.
fn references(value: &Object) -> Vec<ObjectId> {
    let mut found = Vec::new();
    let mut left = vec![(value, 0_usize)];
    while let Some((value, depth)) = left.pop() {
        if depth > MAX_DEPTH {
            continue;
        }
        let below = depth.saturating_add(1);
        match value {
            Object::Reference(id) => found.push(*id),
            Object::Array(items) => left.extend(items.iter().map(|item| (item, below))),
            Object::Dictionary(dict) => {
                left.extend(dict.iter().map(|(_, value)| (value, below)));
            }
            Object::Stream(stream) => {
                left.extend(stream.dict.iter().map(|(_, value)| (value, below)));
            }
            _ => {}
        }
    }
    found
}
