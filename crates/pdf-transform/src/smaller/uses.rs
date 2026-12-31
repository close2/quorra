//! What names each content stream of a document, so that a stream is changed only where every place
//! it is drawn in is known (ADR 11562).
//!
//! The pages are read for how large they draw what they place. A form may stand in other things
//! too: an annotation's appearance (ISO 32000-2 §12.5.5), a pattern's cell (§8.7.3), a glyph of a
//! Type 3 font (§9.6.4), a soft mask's group (§11.6.5.1), a page that is only a template (§12.7.7).
//! How large it stands there is not asked, and such a form is not known.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use crate::optimize::MAX_WALK_DEPTH;

/// As what something is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum As {
    /// The content of a page (Table 31), one stream or an array.
    Content,
    /// Resources (§7.8.3).
    Resources,
    /// The category `/XObject` of resources.
    Category,
    /// An entry of that category.
    External,
    /// Anything else.
    Other,
}

/// What names the streams of a document.
#[derive(Debug, Default)]
pub(super) struct Uses {
    /// For each stream, the objects that name it as content or in their resources.
    by: BTreeMap<ObjectId, BTreeSet<ObjectId>>,
    /// The streams something else names.
    elsewhere: BTreeSet<ObjectId>,
    /// Whether something without resources of its own places an external object, whose name is then
    /// looked up in those of whatever page it is on (§7.8.3): any form may be meant.
    borrows: bool,
}

impl Uses {
    /// Reads every object the trailer reaches.
    pub(super) fn of(document: &Document) -> Self {
        let mut uses = Self::default();
        let mut waiting = Vec::new();
        let mut seen = BTreeSet::new();
        for (_, value) in document.trailer().iter() {
            uses.look(document, value, As::Other, None, 0, &mut waiting);
        }
        while let Some((id, named)) = waiting.pop() {
            let id = document.place_of(id).0;
            if !seen.insert((id, named)) {
                continue;
            }
            let object = document.get(id);
            if let Object::Stream(stream) = &object {
                if !matches!(named, As::Content | As::External) {
                    uses.elsewhere.insert(id);
                }
                uses.borrows |= borrows(document, &object, &stream.dict);
                uses.entries(document, &stream.dict, Some(id), 0, &mut waiting);
            } else {
                uses.look(document, &object, named, Some(id), 0, &mut waiting);
            }
        }
        uses
    }

    /// Whether only `walked` draws this stream, in the ways a page does.
    pub(super) fn is_known(&self, id: ObjectId, walked: &BTreeSet<ObjectId>) -> bool {
        !self.borrows
            && !self.elsewhere.contains(&id)
            && self.by.get(&id).is_none_or(|by| by.is_subset(walked))
    }

    /// Reads one value that is named so. `object` is the object it is all of.
    fn look(
        &mut self,
        document: &Document,
        value: &Object,
        named: As,
        object: Option<ObjectId>,
        depth: usize,
        waiting: &mut Vec<(ObjectId, As)>,
    ) {
        if depth >= MAX_WALK_DEPTH {
            return;
        }
        let next = depth.saturating_add(1);
        match value {
            Object::Reference(id) => waiting.push((*id, named)),
            Object::Array(items) => {
                for item in items.iter() {
                    self.look(document, item, named, None, next, waiting);
                }
            }
            Object::Dictionary(dict) => match named {
                As::Resources => {
                    for (key, value) in dict.iter() {
                        let named = if key.as_bytes() == b"XObject" {
                            As::Category
                        } else {
                            As::Other
                        };
                        self.look(document, value, named, None, next, waiting);
                    }
                }
                As::Category => {
                    for (_, value) in dict.iter() {
                        self.look(document, value, As::External, None, next, waiting);
                    }
                }
                As::Content | As::External | As::Other => {
                    self.borrows |= borrows(document, value, dict);
                    self.entries(document, dict, object, next, waiting);
                }
            },
            _ => {}
        }
    }

    /// Reads the entries of a dictionary that is no resources. `object` is the object it is all of.
    fn entries(
        &mut self,
        document: &Document,
        dict: &Dictionary,
        object: Option<ObjectId>,
        depth: usize,
        waiting: &mut Vec<(ObjectId, As)>,
    ) {
        let is = |key: &str, name: &[u8]| {
            document.get_key(dict, key).as_name().map(Name::as_bytes) == Some(name)
        };
        let mut named = Vec::new();
        // What a node of the page tree hands down is named by the pages, which are all read.
        if !is("Type", b"Pages") {
            let resources = document.get_key(dict, "Resources");
            let entries = resources
                .as_dict()
                .map_or(Object::Null, |held| document.get_key(held, "XObject"));
            for (_, value) in entries.as_dict().into_iter().flat_map(Dictionary::iter) {
                named.extend(value.as_reference());
            }
        }
        if let Some(contents) = dict.get("Contents") {
            named.extend(contents.as_reference());
            if let Some(parts) = document.resolve(contents).as_array() {
                named.extend(parts.iter().filter_map(Object::as_reference));
            }
        }
        // §9.6.4: a Type 3 font's resources are those of its glyphs, each a stream of its own.
        let by = object.filter(|_| !is("Subtype", b"Type3"));
        for id in named {
            let id = document.place_of(id).0;
            match by {
                Some(by) => {
                    self.by.entry(id).or_default().insert(by);
                }
                None => {
                    self.elsewhere.insert(id);
                }
            }
        }
        for (key, value) in dict.iter() {
            let named = match key.as_bytes() {
                b"Contents" => As::Content,
                b"Resources" => As::Resources,
                // Tables 357 and 358: a tag names what it is the tag of, and draws nothing.
                b"Stm" | b"Obj" => continue,
                _ => As::Other,
            };
            self.look(document, value, named, None, depth, waiting);
        }
    }
}

/// Whether something that draws has no resources of its own and places an external object.
fn borrows(document: &Document, object: &Object, dict: &Dictionary) -> bool {
    if document.get_key(dict, "Resources").as_dict().is_some() {
        return false;
    }
    let is = |key: &str, name: &[u8]| {
        document.get_key(dict, key).as_name().map(Name::as_bytes) == Some(name)
    };
    let places = |object: &Object| {
        object.as_stream().is_some_and(|stream| {
            document
                .decoded_stream_data(stream)
                .is_some_and(|content| content.windows(2).any(|two| two == b"Do"))
        })
    };
    if is("Subtype", b"Type3") {
        let glyphs = document.get_key(dict, "CharProcs");
        return glyphs
            .as_dict()
            .into_iter()
            .flat_map(Dictionary::iter)
            .any(|(_, glyph)| places(&document.resolve(glyph)));
    }
    (is("Subtype", b"Form") || dict.get("PatternType").is_some()) && places(object)
}
