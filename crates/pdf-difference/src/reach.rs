//! Which pages a changed object can be seen on.
//!
//! From every page the objects it is drawn from are followed, each object once however many pages
//! share it, and then the way back is walked from the changed ones. So the work is the size of the
//! part of the document that is drawn, whatever the number of its pages.
//!
//! **What is followed is what can change how a page looks.** A page's tree node, the page a link
//! leads to and the page an annotation says it is on are pages of their own; what a click does
//! draws nothing. An object reached only that way is not seen on the page, and is told by
//! [`crate::Elsewhere`]. Where it is not certain that an entry draws nothing it is followed: a page
//! looked at for nothing costs time, and one passed over is a change nobody is told of.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use pdf_model::Page;
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::budget::Budget;

/// The entries of a page object that decide how it looks (ISO 32000-2 §7.7.3.3, Table 31).
///
/// Its boxes, its rotation and its unit are compared as the page tree gives them, inherited or not
/// ([`crate::plan`]).
const OF_A_PAGE: [&str; 5] = ["Annots", "Contents", "Group", "OutputIntents", "Resources"];

/// The entries of an annotation, or of the field it belongs to, that lead away from what it looks
/// like: to another page, to what a click or a script does, or to data about it.
///
/// Of these two alone. Anywhere else a key may be a name the producer chose — a font called `/B` —
/// and passing one over would hide what it names.
const NOT_DRAWN: [&str; 21] = [
    "A",
    "AA",
    "AF",
    "B",
    "3DD",
    "Dest",
    "FS",
    "IRT",
    "Kids",
    "Metadata",
    "P",
    "PA",
    "Parent",
    "PieceInfo",
    "Popup",
    "PZ",
    "RichMediaContent",
    "RichMediaSettings",
    "Sound",
    "StructParent",
    "StructParents",
];

/// How deep arrays and dictionaries written inside one another are followed.
const DEEPEST: usize = 64;

/// What the pages of one version are drawn from, of the objects that changed.
#[derive(Debug, Default)]
pub(crate) struct Reach {
    /// The pages a changed object is seen on, counted from nought.
    pub(crate) pages: BTreeSet<usize>,
    /// The changed objects seen on some page.
    pub(crate) seen: BTreeSet<u32>,
    /// The page each annotation is on.
    pub(crate) annotations: BTreeMap<u32, usize>,
    /// Whether any page shows content that belongs to a layer.
    pub(crate) has_layers: bool,
    /// Whether everything was followed. Where it was not, [`Self::pages`] is short.
    pub(crate) complete: bool,
}

/// What changed besides objects, for every page that rests on it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Wide {
    /// Which layers are shown (§8.11.4's configuration).
    pub(crate) layers: bool,
    /// What the form gives every field without one of its own (§12.7.3's `/DR`, `/DA`, `/Q`).
    pub(crate) form: bool,
}

/// How an object was come to, which decides what of it is followed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum As {
    AnAnnotation,
    AField,
    Anything,
}

struct Walk<'a> {
    document: &'a Document,
    pages: BTreeSet<ObjectId>,
    /// Every object met, and what names it: `Err` a page, `Ok` another object.
    named_by: HashMap<u32, Vec<Result<u32, usize>>>,
    /// The objects that show a layer or are a field's box, seen on a page.
    layers: BTreeSet<u32>,
    boxes: BTreeSet<u32>,
    pages_with_layers: BTreeSet<usize>,
    waiting: Vec<(u32, ObjectId, As)>,
    annotations: BTreeMap<u32, usize>,
    budget: &'a Budget,
    complete: bool,
}

impl Reach {
    pub(crate) fn of(
        document: &Document,
        pages: &[Option<Page>],
        changed: &BTreeSet<u32>,
        wide: Wide,
        budget: &Budget,
    ) -> Self {
        let mut walk = Walk {
            document,
            pages: pages.iter().flatten().filter_map(|page| page.id).collect(),
            named_by: HashMap::new(),
            layers: BTreeSet::new(),
            boxes: BTreeSet::new(),
            pages_with_layers: BTreeSet::new(),
            waiting: Vec::new(),
            annotations: BTreeMap::new(),
            budget,
            complete: true,
        };
        for (at, page) in pages.iter().enumerate() {
            if let Some(page) = page {
                walk.page(at, page);
            }
            walk.follow();
        }
        let mut sources: Vec<u32> = changed
            .iter()
            .copied()
            .filter(|number| walk.named_by.contains_key(number))
            .collect();
        let seen: BTreeSet<u32> = sources.iter().copied().collect();
        let mut reached: BTreeSet<usize> = pages
            .iter()
            .enumerate()
            .filter(|(_, page)| {
                page.as_ref()
                    .and_then(|page| page.id)
                    .is_some_and(|id| changed.contains(&id.number))
            })
            .map(|(at, _)| at)
            .collect();
        let has_layers = !(walk.layers.is_empty() && walk.pages_with_layers.is_empty());
        if wide.layers {
            sources.extend(&walk.layers);
            reached.extend(&walk.pages_with_layers);
        }
        if wide.form {
            sources.extend(&walk.boxes);
        }
        let mut met: BTreeSet<u32> = sources.iter().copied().collect();
        while let Some(number) = sources.pop() {
            for &by in walk.named_by.get(&number).into_iter().flatten() {
                match by {
                    Ok(object) => {
                        if met.insert(object) {
                            sources.push(object);
                        }
                    }
                    Err(page) => {
                        reached.insert(page);
                    }
                }
            }
        }
        Self {
            pages: reached,
            seen,
            annotations: walk.annotations,
            has_layers,
            complete: walk.complete,
        }
    }
}

impl Walk<'_> {
    fn page(&mut self, at: usize, page: &Page) {
        for key in OF_A_PAGE {
            // Resources may stand on a node above (§7.7.3.4), and it is that object which is named.
            let value = if key == "Resources" {
                self.inherited(&page.dict, key)
            } else {
                page.dict.get(key).cloned()
            };
            let Some(value) = value else { continue };
            if key == "Annots" {
                self.annotations_of(at, &value);
            } else {
                self.names(Err(at), &value, As::Anything, DEEPEST);
            }
        }
    }

    /// The entry `key` as this dictionary or the nearest above it that states it does.
    fn inherited(&self, dict: &Dictionary, key: &str) -> Option<Object> {
        let mut dict = dict.clone();
        for _ in 0..DEEPEST {
            if let Some(value) = dict.get(key) {
                return Some(value.clone());
            }
            dict = self.document.get_key(&dict, "Parent").as_dict()?.clone();
        }
        None
    }

    fn annotations_of(&mut self, at: usize, value: &Object) {
        self.names(Err(at), value, As::AnAnnotation, 0);
        let list = self.document.resolve(value);
        for one in list.as_array().unwrap_or_default() {
            if let Some(id) = one.as_reference() {
                self.annotations.entry(id.number).or_insert(at);
            }
            self.names(Err(at), one, As::AnAnnotation, DEEPEST);
        }
    }

    /// Files what `value` names as named by `by`, going into what is written in place.
    fn names(&mut self, by: Result<u32, usize>, value: &Object, role: As, depth: usize) {
        if !self.budget.step() {
            self.complete = false;
            return;
        }
        match value {
            Object::Reference(id) => {
                if self.pages.contains(id) {
                    return;
                }
                let met = self.named_by.entry(id.number).or_default();
                if met.is_empty() {
                    self.waiting.push((id.number, *id, role));
                }
                // Objects are followed one at a time, so one that names another twice does so in
                // a row.
                if met.last() != Some(&by) {
                    met.push(by);
                }
            }
            Object::Array(values) => {
                for value in values.iter().filter(|_| depth > 0) {
                    self.names(by, value, role, depth.saturating_sub(1));
                }
            }
            Object::Dictionary(dict) if depth > 0 => self.entries(by, dict, role, depth),
            Object::Stream(stream) if depth > 0 => self.entries(by, &stream.dict, role, depth),
            _ => {}
        }
    }

    fn entries(&mut self, by: Result<u32, usize>, dict: &Dictionary, role: As, depth: usize) {
        if is_a_layer(dict) {
            match by {
                Ok(number) => {
                    self.layers.insert(number);
                }
                Err(page) => {
                    self.pages_with_layers.insert(page);
                }
            }
        }
        for (key, value) in dict.iter() {
            let key = key.as_bytes();
            // A field's box is drawn from what the fields above it state (§12.7.4.1), and from
            // nothing beside it.
            if key == b"Parent" && role != As::Anything {
                self.names(by, value, As::AField, 1);
                continue;
            }
            if role != As::Anything && NOT_DRAWN.iter().any(|not| not.as_bytes() == key) {
                continue;
            }
            self.names(by, value, As::Anything, depth.saturating_sub(1));
        }
    }

    fn follow(&mut self) {
        while let Some((number, id, role)) = self.waiting.pop() {
            let object = self.document.get(id);
            if role == As::AnAnnotation
                && object
                    .as_dict()
                    .is_some_and(|dict| is_named(dict, "Subtype", "Widget"))
            {
                self.boxes.insert(number);
            }
            // The list of a page's annotations may be an object, and is followed by its page.
            if role == As::AnAnnotation && object.as_array().is_some() {
                continue;
            }
            self.names(Ok(number), &object, role, DEEPEST);
        }
    }
}

fn is_named(dict: &Dictionary, key: &str, name: &str) -> bool {
    dict.get(key)
        .and_then(Object::as_name)
        .is_some_and(|value| value.as_bytes() == name.as_bytes())
}

/// Whether `dict` is a layer or a rule over layers (§8.11.2).
fn is_a_layer(dict: &Dictionary) -> bool {
    is_named(dict, "Type", "OCG") || is_named(dict, "Type", "OCMD")
}
