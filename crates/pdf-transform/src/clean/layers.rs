//! *Without hidden layers*: what the document's own configuration hides is not in the copy (ISO
//! 32000-2 §8.11, ADR 11521).
//!
//! A layer that is off is in the file whole, and one click brings it back. Out go the marks of its
//! sections ([`content`]), the forms and pictures that name it, its annotations with their fields, the
//! parts of the structure that spoke of them, and its name.
//!
//! **What is hidden** is what no reader is shown at the opening, on the screen or on paper: a layer that
//! only a print shows is a stamp somebody means to be printed, and one that depends on the
//! magnification (Table 100's `/Zoom`) is there for whoever goes nearer. Both stay.
//!
//! **What stays can still be switched.** A membership dictionary (§8.11.2.2) that names a layer that
//! went is written as it answers with that layer off for good.

mod content;
mod structure;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_model::Pages;
use pdf_model::optional_content::{OptionalContent, Purpose, Visibility};
use pdf_model::view::ViewState;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::{MAX_CLOSURE_DEPTH, flate_encode};

use super::{Changed, traces, with};
use crate::Refusal;

/// How far a form is followed into the forms it draws.
const MAX_FORMS: usize = 64;

/// How hard a stream written again is packed, as the writer packs one.
const LEVEL: u32 = 6;

/// The categories whose entries a content stream names (§7.8.3, Table 34).
const NAMED: [&str; 7] = [
    "ExtGState",
    "ColorSpace",
    "Pattern",
    "Shading",
    "XObject",
    "Font",
    "Properties",
];

/// What the document hides from everybody.
#[derive(Debug)]
pub(super) struct Hidden {
    /// The layers that go.
    groups: BTreeSet<ObjectId>,
    /// The configuration on the screen and on paper.
    seen: [OptionalContent; 2],
}

impl Hidden {
    /// Reads `document`'s, or `None` where it has no layers.
    fn of(document: &Document) -> Option<Self> {
        let mut view = ViewState::of(document);
        let screen = view.optional_content()?.clone();
        view.set_purpose(Purpose::Print);
        let paper = view.optional_content()?.clone();
        let mut hidden = Self {
            groups: BTreeSet::new(),
            seen: [screen, paper],
        };
        let catalog = document.catalog().ok()?;
        let properties = document.get_key(&catalog, "OCProperties");
        let every = document.get_key(properties.as_dict()?, "OCGs");
        hidden.groups = every
            .as_array()?
            .iter()
            .filter(|group| hidden.hides(document, group))
            .filter_map(Object::as_reference)
            .collect();
        Some(hidden)
    }

    /// Whether `oc`, a group or a membership dictionary as it is referred to, hides what names it.
    fn hides(&self, document: &Document, oc: &Object) -> bool {
        let by_nearness = document.resolve(oc).as_dict().is_some_and(|group| {
            document
                .get_key(group, "Usage")
                .as_dict()
                .is_some_and(|usage| usage.get("Zoom").is_some())
        });
        !by_nearness
            && self
                .seen
                .iter()
                .all(|seen| seen.visibility(document, oc) == Visibility::Hidden)
    }

    /// Whether the form, picture or annotation `object` names something hidden.
    fn object(&self, document: &Document, object: &Object) -> bool {
        match document.resolve(object) {
            Object::Stream(stream) => self.dictionary(document, &stream.dict),
            Object::Dictionary(dict) => self.dictionary(document, &dict),
            _ => false,
        }
    }

    fn dictionary(&self, document: &Document, dict: &Dictionary) -> bool {
        dict.get("OC").is_some_and(|oc| self.hides(document, oc))
    }

    /// [`Self::dictionary`] of an annotation, for whose window and answers it stands as well.
    fn annotation(&self, document: &Document, annotation: &Dictionary) -> bool {
        let mut at = annotation.clone();
        for _ in 0..MAX_FORMS {
            if self.dictionary(document, &at) {
                return true;
            }
            let popup = document
                .get_key(&at, "Subtype")
                .as_name()
                .is_some_and(|kind| *kind == "Popup");
            let above = document.get_key(&at, if popup { "Parent" } else { "IRT" });
            let Object::Dictionary(above) = above else {
                return false;
            };
            at = above;
        }
        false
    }
}

/// `document` without what its configuration hides, and how many layers that was. A thing hidden by a
/// layer that is shown, as a membership dictionary can have it, counts as one.
///
/// # Errors
///
/// [`Refusal::Assembly`] where a hidden part cannot go without moving what is seen.
pub(super) fn without(document: Document, root: ObjectId) -> Result<(Document, usize), Refusal> {
    let Some(hidden) = Hidden::of(&document) else {
        return Ok((document, 0));
    };
    let mut cutting = Cutting::of(&document, &hidden);
    cutting.pages()?;
    let cut = cutting.cut;
    cutting.resources();
    let Cutting {
        changed,
        sequences,
        blank,
        ..
    } = cutting;

    let mut standing = with(&document, changed);
    if cut {
        let released = structure::without(&standing, &sequences, &blank);
        standing = with(&standing, released);
    }
    let mut boxes = false;
    for page in Pages::new(&standing).every().iter().flatten() {
        boxes |= super::notes::listed(&standing, &page.dict)
            .iter()
            .filter_map(|entry| standing.resolve(entry).as_dict().cloned())
            .any(|annotation| hidden.annotation(&standing, &annotation));
    }
    if boxes {
        // Read from the document as it came, whose groups are the ones the configuration names.
        standing = crate::unsigned::without_those(standing, root, &|_, annotation| {
            hidden.annotation(&document, annotation)
        });
    }
    if hidden.groups.is_empty() && !cut && !boxes {
        return Ok((standing, 0));
    }
    let names = Names {
        document: &standing,
        gone: &hidden.groups,
    }
    .without(root);
    let standing = with(&standing, names);
    Ok((standing, hidden.groups.len().max(1)))
}

/// How many layers `copy` still hides from everybody, or one where only a part of a page is hidden.
pub(super) fn still(copy: &Document) -> usize {
    let Some(hidden) = Hidden::of(copy) else {
        return 0;
    };
    let mut cutting = Cutting::of(copy, &hidden);
    let unread = cutting.pages().is_err();
    let boxes = Pages::new(copy).every().iter().flatten().any(|page| {
        super::notes::listed(copy, &page.dict)
            .iter()
            .filter_map(|entry| copy.resolve(entry).as_dict().cloned())
            .any(|annotation| hidden.annotation(copy, &annotation))
    });
    let parts = usize::from(unread || cutting.cut || boxes);
    hidden.groups.len().max(parts)
}

/// The sequences that lost something, by the page or the form they stand in.
type Sequences = BTreeMap<ObjectId, content::Written>;

/// What draws, as far as its resources are concerned: a page, a form, a pattern or a font.
#[derive(Debug, Default)]
struct Drawn {
    /// Its own resources; `None` for one that looks its names up in those of what draws it.
    own: Option<Dictionary>,
    /// The names it states, after the cut.
    names: BTreeSet<Vec<u8>>,
    /// What it can draw.
    draws: BTreeSet<ObjectId>,
}

/// The content streams of a document being written without their hidden marks.
struct Cutting<'a> {
    document: &'a Document,
    hidden: &'a Hidden,
    changed: Changed,
    drawn: BTreeMap<ObjectId, Drawn>,
    sequences: Sequences,
    /// The forms and pictures that are hidden as a whole.
    blank: BTreeSet<ObjectId>,
    /// What only hidden marks may have named.
    suspects: BTreeSet<ObjectId>,
    next: u32,
    cut: bool,
}

impl<'a> Cutting<'a> {
    fn of(document: &'a Document, hidden: &'a Hidden) -> Self {
        Self {
            document,
            hidden,
            changed: Changed::new(),
            drawn: BTreeMap::new(),
            sequences: Sequences::new(),
            blank: BTreeSet::new(),
            suspects: BTreeSet::new(),
            next: document.next_object_number(),
            cut: false,
        }
    }

    fn place(&self, named: &Object) -> Option<ObjectId> {
        named.as_reference().map(|id| self.document.place_of(id).0)
    }

    fn pages(&mut self) -> Result<(), Refusal> {
        let document = self.document;
        for (index, page) in Pages::new(document).every().iter().enumerate() {
            let Some((page, id)) = page.as_ref().and_then(|page| Some((page, page.id?))) else {
                continue;
            };
            let place = document.place_of(id).0;
            let on = |why: String| {
                Refusal::Assembly(format!(
                    "a hidden layer cannot be left out of page {}: {why}",
                    index.saturating_add(1)
                ))
            };
            let mut draws = self.below(&page.resources, 0).map_err(on)?;
            for entry in super::notes::listed(document, &page.dict) {
                let annotation = document.resolve(&entry);
                let appearances = annotation
                    .as_dict()
                    .map(|annotation| document.get_key(annotation, "AP"));
                if let Some(Object::Dictionary(appearances)) = appearances {
                    self.appearances(&appearances, &page.resources, &mut draws, 0)
                        .map_err(on)?;
                }
            }
            let (content, issues) = page.content_with_report(document);
            if !issues.is_empty() {
                return Err(on("part of it cannot be read".to_owned()));
            }
            let written = self.write(place, &content, &page.resources).map_err(on)?;
            let names = content::names(
                document,
                &page.resources,
                written.as_deref().unwrap_or(&content),
            );
            if let Some(written) = written {
                let Object::Dictionary(mut dict) = document.get(place) else {
                    continue;
                };
                let id = ObjectId::new(self.next, 0);
                self.next = self.next.saturating_add(1);
                self.changed.insert(id, packed(Dictionary::new(), written));
                dict.insert(Name::new(&b"Contents"[..]), Object::Reference(id));
                self.changed.insert(place, Object::Dictionary(dict));
            }
            self.drawn.insert(
                place,
                Drawn {
                    own: Some(Dictionary::clone(&page.resources)),
                    names,
                    draws,
                },
            );
        }
        Ok(())
    }

    /// The streams of an annotation's `/AP`, whose entries are streams or a dictionary of them
    /// (Table 170).
    fn appearances(
        &mut self,
        appearances: &Dictionary,
        resources: &Dictionary,
        draws: &mut BTreeSet<ObjectId>,
        depth: usize,
    ) -> Result<(), String> {
        for (_, entry) in appearances.iter() {
            match self.document.resolve(entry) {
                Object::Stream(_) => {
                    let Some(place) = self.place(entry) else {
                        continue;
                    };
                    self.stream(place, resources, depth)?;
                    draws.insert(place);
                }
                Object::Dictionary(states) if depth == 0 => {
                    self.appearances(&states, resources, draws, 1)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Cuts everything `resources` can draw, and names it.
    fn below(
        &mut self,
        resources: &Dictionary,
        depth: usize,
    ) -> Result<BTreeSet<ObjectId>, String> {
        if depth >= MAX_FORMS {
            return Err("its forms draw each other too deep".to_owned());
        }
        let document = self.document;
        let mut draws = BTreeSet::new();
        for category in ["XObject", "Pattern"] {
            let entries = document.get_key(resources, category);
            for (_, entry) in entries.as_dict().into_iter().flat_map(Dictionary::iter) {
                if let Some(place) = self.place(entry) {
                    self.stream(place, resources, depth)?;
                    draws.insert(place);
                }
            }
        }
        let states = document.get_key(resources, "ExtGState");
        for (_, entry) in states.as_dict().into_iter().flat_map(Dictionary::iter) {
            let state = document.resolve(entry);
            let mask = state
                .as_dict()
                .map(|state| document.get_key(state, "SMask"));
            if let Some(Object::Dictionary(mask)) = mask
                && let Some(place) = mask.get("G").and_then(|group| self.place(group))
            {
                self.stream(place, resources, depth)?;
                draws.insert(place);
            }
        }
        let fonts = document.get_key(resources, "Font");
        for (_, entry) in fonts.as_dict().into_iter().flat_map(Dictionary::iter) {
            if let Some(place) = self.place(entry) {
                self.font(place, resources, depth)?;
                draws.insert(place);
            }
        }
        Ok(draws)
    }

    /// The glyphs of a Type 3 font, which are content streams (§9.6.4).
    fn font(
        &mut self,
        place: ObjectId,
        resources: &Dictionary,
        depth: usize,
    ) -> Result<(), String> {
        let document = self.document;
        let Object::Dictionary(font) = document.get(place) else {
            return Ok(());
        };
        let Object::Dictionary(glyphs) = document.get_key(&font, "CharProcs") else {
            return Ok(());
        };
        if self.drawn.contains_key(&place) {
            return Ok(());
        }
        self.drawn.insert(place, Drawn::default());
        let own = document.get_key(&font, "Resources").as_dict().cloned();
        let mut drawn = Drawn::default();
        if let Some(own) = &own {
            drawn.draws = self.below(own, depth.saturating_add(1))?;
        }
        let looked_up = own.as_ref().unwrap_or(resources);
        for (_, glyph) in glyphs.iter() {
            let Some(at) = self.place(glyph) else {
                continue;
            };
            let Object::Stream(stream) = document.get(at) else {
                continue;
            };
            let names = self.rewritten(at, &stream, looked_up)?;
            drawn.names.extend(names);
        }
        drawn.own = own;
        self.drawn.insert(place, drawn);
        Ok(())
    }

    /// Cuts the form or the tiling pattern at `place`; a picture that is hidden is only remembered.
    fn stream(
        &mut self,
        place: ObjectId,
        resources: &Dictionary,
        depth: usize,
    ) -> Result<(), String> {
        let document = self.document;
        let Object::Stream(stream) = document.get(place) else {
            return Ok(());
        };
        if self.drawn.contains_key(&place) {
            return Ok(());
        }
        let picture = document
            .get_key(&stream.dict, "Subtype")
            .as_name()
            .is_some_and(|kind| *kind == "Image");
        if self.hidden.dictionary(document, &stream.dict) {
            self.cut = true;
            self.blank.insert(place);
            self.suspects.insert(place);
            // What draws it no longer does; as an appearance it still has to be there, and empty.
            let instead = if picture {
                Object::Null
            } else {
                let mut dict = without_filters(&stream.dict);
                dict.remove("OC");
                dict.remove("Resources");
                packed(dict, Vec::new())
            };
            self.changed.insert(place, instead);
            self.drawn.insert(place, Drawn::default());
            return Ok(());
        }
        if picture {
            return Ok(());
        }
        self.drawn.insert(place, Drawn::default());
        let own = document
            .get_key(&stream.dict, "Resources")
            .as_dict()
            .cloned();
        let mut drawn = Drawn::default();
        if let Some(own) = &own {
            drawn.draws = self.below(own, depth.saturating_add(1))?;
        }
        // not a repair: a form without resources of its own has those of what draws it (Table 93).
        drawn.names = self.rewritten(place, &stream, own.as_ref().unwrap_or(resources))?;
        drawn.own = own;
        self.drawn.insert(place, drawn);
        Ok(())
    }

    /// Writes the stream at `place` again where it has something hidden, and says which names it
    /// states then.
    fn rewritten(
        &mut self,
        place: ObjectId,
        stream: &Stream,
        resources: &Dictionary,
    ) -> Result<BTreeSet<Vec<u8>>, String> {
        let document = self.document;
        let content = document
            .decoded_stream_data(stream)
            .ok_or_else(|| "part of it cannot be read".to_owned())?;
        let written = self.write(place, &content, resources)?;
        let names = content::names(document, resources, written.as_deref().unwrap_or(&content));
        if let Some(written) = written {
            let shorter = packed(without_filters(&stream.dict), written);
            self.changed.insert(place, shorter);
        }
        Ok(names)
    }

    /// `content`, of what stands at `place`, without its hidden marks, or `None` where it has none.
    fn write(
        &mut self,
        place: ObjectId,
        content: &[u8],
        resources: &Dictionary,
    ) -> Result<Option<Vec<u8>>, String> {
        let document = self.document;
        let shorter = |named: &Object| {
            self.place(named)
                .is_some_and(|place| self.sequences.contains_key(&place))
        };
        let mut written = content::Writer {
            document,
            resources,
            hidden: self.hidden,
            shorter: &shorter,
        }
        .write(content)?;
        let again = written.content.take();
        if let Some(again) = &again {
            self.cut = true;
            self.sequences.insert(place, written);
            let before = content::names(document, resources, content);
            let after = content::names(document, resources, again);
            for name in before.difference(&after) {
                let name = Name::new(name.as_slice());
                for category in NAMED {
                    let entries = document.get_key(resources, category);
                    let entry = entries
                        .as_dict()
                        .and_then(|entries| entries.get_by_name(&name));
                    self.suspects
                        .extend(entry.and_then(|entry| self.place(entry)));
                }
            }
        }
        Ok(again)
    }

    /// The names `place` looks up in the resources of what draws it.
    fn borrowed(&self, place: ObjectId, seen: &mut BTreeSet<ObjectId>) -> BTreeSet<Vec<u8>> {
        let Some(drawn) = self
            .drawn
            .get(&place)
            .filter(|drawn| drawn.own.is_none() && seen.insert(place))
        else {
            return BTreeSet::new();
        };
        drawn.names.clone()
    }

    /// Takes out of every dictionary of resources what only hidden marks named.
    fn resources(&mut self) {
        if self.suspects.is_empty() {
            return;
        }
        let mut shorter = Vec::new();
        for (place, drawn) in &self.drawn {
            let Some(own) = &drawn.own else {
                continue;
            };
            let mut names = drawn.names.clone();
            let mut seen = BTreeSet::new();
            for below in &drawn.draws {
                names.extend(self.borrowed(*below, &mut seen));
            }
            if let Some(own) = self.naming(own, &names) {
                shorter.push((*place, own));
            }
        }
        let mut shared = false;
        for (place, own) in shorter {
            let key = Name::new(&b"Resources"[..]);
            // not a repair: what was not written again stands as it was.
            let stands = self.changed.get(&place).cloned();
            let changed = match stands.unwrap_or_else(|| self.document.get(place)) {
                Object::Dictionary(mut dict) => {
                    shared |= dict.insert(key, Object::Dictionary(own)).is_none();
                    Object::Dictionary(dict)
                }
                Object::Stream(stream) => {
                    let mut stream = Stream::clone(&stream);
                    stream.dict.insert(key, Object::Dictionary(own));
                    Object::Stream(Arc::new(stream))
                }
                _ => continue,
            };
            self.changed.insert(place, changed);
        }
        if shared {
            self.none_inherited();
        }
    }

    /// Gives every page resources of its own, and the nodes above them none: what a node states for
    /// all its pages (§7.7.3.4) would hold what each page has lost.
    fn none_inherited(&mut self) {
        let document = self.document;
        let key = Name::new(&b"Resources"[..]);
        for page in Pages::new(document).every().iter().flatten() {
            let Some(place) = page.id.map(|id| document.place_of(id).0) else {
                continue;
            };
            // not a repair: what was not written again stands as it was.
            let stands = self.changed.get(&place).cloned();
            let Object::Dictionary(mut dict) = stands.unwrap_or_else(|| document.get(place)) else {
                continue;
            };
            let mut above = dict.get("Parent").and_then(|parent| self.place(parent));
            if dict.get("Resources").is_none() {
                dict.insert(
                    key.clone(),
                    Object::Dictionary(Dictionary::clone(&page.resources)),
                );
                self.changed.insert(place, Object::Dictionary(dict));
            }
            for _ in 0..MAX_FORMS {
                let Some(node) = above else {
                    break;
                };
                let Object::Dictionary(mut dict) = document.get(node) else {
                    break;
                };
                above = dict.get("Parent").and_then(|parent| self.place(parent));
                if dict.remove("Resources").is_some() {
                    self.changed.insert(node, Object::Dictionary(dict));
                }
            }
        }
    }

    /// `resources` without the suspects that `names` does not name, or `None` where there is none.
    fn naming(&self, resources: &Dictionary, names: &BTreeSet<Vec<u8>>) -> Option<Dictionary> {
        let mut out = resources.clone();
        let mut less = false;
        for category in NAMED {
            let entries = self.document.get_key(resources, category);
            let Some(entries) = entries.as_dict() else {
                continue;
            };
            let mut kept = Dictionary::new();
            for (name, entry) in entries.iter() {
                let suspect = self
                    .place(entry)
                    .is_some_and(|place| self.suspects.contains(&place));
                if suspect && !names.contains(name.as_bytes()) {
                    less = true;
                } else {
                    kept.insert(name.clone(), entry.clone());
                }
            }
            if kept.len() < entries.len() {
                out.insert(Name::new(category.as_bytes()), Object::Dictionary(kept));
            }
        }
        less.then_some(out)
    }
}

/// `dict` without what says how its data was packed.
fn without_filters(dict: &Dictionary) -> Dictionary {
    let mut dict = dict.clone();
    for key in ["Filter", "DecodeParms", "Length", "DL"] {
        dict.remove(key);
    }
    dict
}

/// A stream of `dict` that holds `data`.
fn packed(mut dict: Dictionary, data: Vec<u8>) -> Object {
    let data = match flate_encode(&data, LEVEL).filter(|packed| packed.len() < data.len()) {
        Some(packed) => {
            dict.insert(
                Name::new(&b"Filter"[..]),
                Object::Name(Name::new(&b"FlateDecode"[..])),
            );
            packed
        }
        None => data,
    };
    Object::Stream(Arc::new(Stream {
        dict,
        data: data.into(),
        decryption_failed: false,
    }))
}

/// Everything that names a layer, being written without those that went.
struct Names<'a> {
    document: &'a Document,
    gone: &'a BTreeSet<ObjectId>,
}

impl Names<'_> {
    fn without(&self, root: ObjectId) -> Changed {
        let mut changed: Changed = self
            .gone
            .iter()
            .map(|group| (*group, Object::Null))
            .collect();
        traces::reached(
            self.document,
            vec![Object::Reference(root)],
            |id, object| {
                if self.gone.contains(&id) {
                    return Some(Object::Null);
                }
                let new = self.value(object, 0).filter(|new| new != object)?;
                changed.insert(id, new.clone());
                Some(new)
            },
        );
        changed
    }

    fn is_gone(&self, value: &Object) -> bool {
        value
            .as_reference()
            .is_some_and(|id| self.gone.contains(&id))
    }

    /// `value` as it stands without the layers, or `None` for one that is left as it is.
    fn value(&self, value: &Object, depth: usize) -> Option<Object> {
        if depth >= MAX_CLOSURE_DEPTH {
            return None;
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Array(items) => Some(Object::Array(
                items
                    .iter()
                    .filter(|item| !self.is_gone(item))
                    .map(|item| self.value(item, deeper).unwrap_or_else(|| item.clone()))
                    .collect::<Vec<_>>()
                    .into(),
            )),
            Object::Dictionary(dict) => Some(Object::Dictionary(self.dictionary(dict, deeper))),
            Object::Stream(stream) => {
                let mut stream = Stream::clone(stream);
                stream.dict = self.dictionary(&stream.dict, deeper);
                Some(Object::Stream(Arc::new(stream)))
            }
            _ => None,
        }
    }

    fn dictionary(&self, dict: &Dictionary, depth: usize) -> Dictionary {
        let membership = self
            .document
            .get_key(dict, "Type")
            .as_name()
            .is_some_and(|kind| *kind == "OCMD");
        let folded = if membership { self.folded(dict) } else { None };
        let mut out = Dictionary::new();
        for (key, item) in folded.as_ref().unwrap_or(dict).iter() {
            if self.is_gone(item) {
                continue;
            }
            let new = match self.document.resolve(item) {
                Object::Array(items) if *key == "Order" => {
                    Some(Object::Array(self.order(&items, depth).into()))
                }
                _ => self.value(item, depth),
            };
            // not a repair: what names no layer stands as it was.
            out.insert(key.clone(), new.unwrap_or_else(|| item.clone()));
        }
        out
    }

    /// Table 99's `/Order` without them: what stood beneath one that went stands in its place, and a
    /// heading with nothing beneath it goes.
    fn order(&self, items: &[Object], depth: usize) -> Vec<Object> {
        if depth >= MAX_CLOSURE_DEPTH {
            return items.to_vec();
        }
        let mut kept = Vec::new();
        let mut above_went = false;
        for item in items {
            if self.is_gone(item) {
                above_went = true;
                continue;
            }
            let Object::Array(beneath) = self.document.resolve(item) else {
                above_went = false;
                kept.push(item.clone());
                continue;
            };
            let beneath = self.order(&beneath, depth.saturating_add(1));
            let headed = beneath
                .first()
                .is_some_and(|first| first.as_string().is_some());
            if beneath.len() <= usize::from(headed) {
                continue;
            }
            if above_went && !headed {
                kept.extend(beneath);
            } else {
                kept.push(Object::Array(beneath.into()));
            }
        }
        kept
    }

    /// A membership dictionary (Table 97) that names a layer that went, as it answers with that layer
    /// off; `None` for one that names none.
    fn folded(&self, dict: &Dictionary) -> Option<Dictionary> {
        let document = self.document;
        let mut out = dict.clone();
        let expression = document.get_key(dict, "VE");
        if let Some(expression) = expression.as_array() {
            if !self.names_one(&expression_of(expression), 0) {
                return None;
            }
            out.remove("OCGs");
            out.remove("P");
            match self.answer(expression, 0) {
                Answer::Always(_) => out.remove("VE"),
                Answer::Depends(rest) => out.insert(Name::new(&b"VE"[..]), rest),
            };
            return Some(out);
        }
        let stated = dict.get("OCGs")?;
        let groups = match document.resolve(stated) {
            Object::Array(groups) => groups.to_vec(),
            _ => vec![stated.clone()],
        };
        let rest: Vec<Object> = groups
            .iter()
            .filter(|group| !self.is_gone(group))
            .cloned()
            .collect();
        if rest.len() == groups.len() {
            return None;
        }
        let policy = document.get_key(dict, "P");
        // One layer off for good settles two of the four policies, and drops out of the others.
        let settled = policy
            .as_name()
            .is_some_and(|policy| *policy == "AnyOff" || *policy == "AllOn");
        if settled || rest.is_empty() {
            out.remove("OCGs");
            out.remove("P");
        } else {
            out.insert(Name::new(&b"OCGs"[..]), Object::Array(rest.into()));
        }
        Some(out)
    }

    fn names_one(&self, expression: &Object, depth: usize) -> bool {
        self.is_gone(expression)
            || depth < MAX_CLOSURE_DEPTH
                && self
                    .document
                    .resolve(expression)
                    .as_array()
                    .is_some_and(|items| {
                        items
                            .iter()
                            .any(|item| self.names_one(item, depth.saturating_add(1)))
                    })
    }

    /// Table 97's visibility expression with the layers that went off for good.
    fn answer(&self, expression: &[Object], depth: usize) -> Answer {
        let whole = || Answer::Depends(expression_of(expression));
        let Some((operator, operands)) = expression.split_first() else {
            return whole();
        };
        let Some(operator) = operator.as_name().cloned() else {
            return whole();
        };
        if depth >= MAX_CLOSURE_DEPTH {
            return whole();
        }
        let mut rest = vec![Object::Name(operator.clone())];
        for operand in operands {
            let answer = if self.is_gone(operand) {
                Answer::Always(false)
            } else {
                match self.document.resolve(operand) {
                    Object::Array(inner) => self.answer(&inner, depth.saturating_add(1)),
                    _ => Answer::Depends(operand.clone()),
                }
            };
            match answer {
                Answer::Always(on) if operator == "Not" => return Answer::Always(!on),
                Answer::Always(true) if operator == "Or" => return Answer::Always(true),
                Answer::Always(false) if operator == "And" => return Answer::Always(false),
                Answer::Always(_) => {}
                Answer::Depends(operand) => rest.push(operand),
            }
        }
        if rest.len() == 1 {
            return Answer::Always(operator == "And");
        }
        Answer::Depends(Object::Array(rest.into()))
    }
}

/// What a visibility expression answers.
enum Answer {
    /// The same, whatever is switched.
    Always(bool),
    /// By this.
    Depends(Object),
}

fn expression_of(items: &[Object]) -> Object {
    Object::Array(items.to_vec().into())
}
