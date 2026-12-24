//! Every way a signed revision reaches an object an update changed.
//!
//! An update states what kind of object it writes, and it can state anything: a page's content
//! stream rewritten with `/Type /Annot` in its dictionary is still what the page draws. ISO
//! 32000-2 §12.8.2.2.2 asks for the signed and current versions of the document to be compared,
//! so what a changed object *is* comes from the signed revision, and that is a question about the
//! references leading to it: the page tree and its content, an annotation's `/AP`, the document
//! security store, or anything else.
//!
//! The walk also hears references to object numbers the signed revision does not define. §7.3.10
//! makes such a reference the null object, so a signed page may name an object that an update
//! supplies later, and an object added under that number is drawn by a page the update never
//! touched.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use super::steps;

/// The bytes of stream data one reader of the walk may hold before the next takes over.
///
/// [`Document`] keeps every object it has read, and a stream read from a file on disk is held
/// with it, so a walk through one reader would end holding the whole file. A reader is a
/// cross-reference table and an empty cache; opening another costs the table's parse.
const HELD_BY_ONE_READER: usize = 64 * 1024 * 1024;

/// The ways one object is reached in the signed revision.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one independent way of being reached, and an object may be reached by all of them"
)]
pub(super) struct Ways {
    /// As the catalog, a page tree node, a page, or what a page's `/Contents` and `/Resources`
    /// lead to: what the document draws, or the tree that says so.
    pub(super) drawn: bool,
    /// Through the catalog's `/DSS` (§12.8.4.3).
    pub(super) store: bool,
    /// Through anything that is none of the other ways.
    pub(super) elsewhere: bool,
    /// Through an entry, among those, that is not one the standard has an annotation or a field
    /// named by ([`names_an_annotation`]): something besides an annotation's place uses it.
    pub(super) otherwise: bool,
    /// As an appearance, or an appearance dictionary (§12.5.5).
    pub(super) appearance: bool,
    /// As a member of a page's `/Annots` or of a form's `/Fields`, or as a kid of one: a place
    /// where an annotation or a field stands and nothing else does.
    pub(super) listed: bool,
    /// As the `/V` of such a member: a field's value.
    pub(super) value: bool,
    /// As the value of a page's `/Annots` (Table 31).
    pub(super) annots: bool,
    /// As the value of a form's `/Fields` (Table 224).
    pub(super) fields: bool,
}

impl Ways {
    /// Whether nothing but `/AP` entries reaches the object.
    pub(super) fn only_appearances(&self) -> bool {
        !self.drawn && !self.store && !self.elsewhere && !self.listed && !self.value
    }

    /// Whether nothing but the document security store reaches the object.
    pub(super) fn only_the_store(&self) -> bool {
        !self.drawn && !self.elsewhere && !self.appearance && !self.listed && !self.value
    }

    /// Whether the revision names the object for anything but the place of an annotation or a
    /// field, a field's value, or the store.
    pub(super) fn for_another_use(&self) -> bool {
        self.drawn || self.elsewhere || self.appearance || self.annots || self.fields
    }
}

/// An appearance, or an appearance dictionary, at the level of an `/AP` entry it was read at.
type Shown = (u32, u8);

/// How one state's annotations lead to their appearances.
///
/// Many annotations may name one appearance dictionary of many states, so a dictionary that is an
/// object of its own is read once and the annotations showing it are kept beside it, rather than
/// beside every state it holds.
#[derive(Debug, Default)]
struct Appearances {
    /// What each object names in an `/AP` of its own, and which objects do.
    shown_by: BTreeMap<Shown, BTreeSet<u32>>,
    /// What each appearance dictionary that is an object of its own names.
    holds: BTreeMap<Shown, Vec<Shown>>,
}

/// What the walk of the signed revision heard.
#[derive(Debug, Default)]
pub(super) struct Reached {
    /// The ways each watched object is reached; one that is not has no entry.
    pub(super) ways: BTreeMap<u32, Ways>,
    /// What its annotations show.
    appearances: Appearances,
}

impl Reached {
    /// The objects that the `/AP` of an object not among `owners` leads to.
    pub(super) fn shown_by_others(&self, owners: &BTreeSet<u32>) -> BTreeSet<u32> {
        let mut entered: BTreeSet<Shown> = self
            .appearances
            .shown_by
            .iter()
            .filter(|(_, by)| !by.is_subset(owners))
            .map(|(&shown, _)| shown)
            .collect();
        let mut waiting: Vec<Shown> = entered.iter().copied().collect();
        while let Some(shown) = waiting.pop() {
            for &held in self.appearances.holds.get(&shown).into_iter().flatten() {
                steps::step();
                if entered.insert(held) {
                    waiting.push(held);
                }
            }
        }
        entered.into_iter().map(|(number, _)| number).collect()
    }
}

/// What the walk came through to the object it is in, which decides what its entries are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Through {
    /// The page tree: a `/Pages` node or a page.
    PageTree,
    /// A page's content or its resources, and what those lead to.
    Content,
    /// The document security store.
    Store,
    /// A stream outside the page tree, or resources there, and what those lead to. Their keys
    /// are names the file chose, so none of them means what it means in an annotation.
    Shown,
    /// A page's `/Annots`, a form's `/Fields` and a field's `/Kids`: annotations and fields.
    Listed,
    /// An entry that names an annotation or a field and is no place for one, and what stands there.
    Beside,
    /// Everything else.
    Elsewhere,
}

/// Whether an entry `key` outside the page tree is one by which the standard has an annotation or
/// a field named, by reference, beside the place it stands in.
///
/// ISO 32000-2: an annotation's `/Popup` and `/IRT` (Table 172), an object reference's `/Obj`
/// (Table 358), a movie action's `/Annotation` (Table 213), a hide action's `/T` (Table 214), a
/// rendition action's `/AN` (Table 218), the `/TA` of a go-to-3D-view and of a rich-media-execute
/// action (Tables 220 and 222), the interactive form's `/CO` (Table 224), a signature reference's
/// `/Data` (Table 256), and the `/Annots` of a page something outside the page tree names.
fn names_an_annotation(key: &[u8]) -> bool {
    matches!(
        key,
        b"Popup"
            | b"IRT"
            | b"Obj"
            | b"AN"
            | b"Annotation"
            | b"T"
            | b"TA"
            | b"CO"
            | b"Data"
            | b"Annots"
    )
}

/// How `signed` reaches each object of `watched`; one it does not reach has no entry.
///
/// An object only an update defines is watched with the generation the update gave it: §7.3.10
/// identifies an object by both numbers, so a reference that states another generation is to an
/// object nobody defined, before the update and after it.
///
/// Each object is entered at most once per [`Through`], so the walk is linear in the signed
/// revision, whose every byte the digest has read already. It has no bound of its own: one that
/// stopped short would answer that an object is reached no other way without having looked.
pub(super) fn ways(signed: &Document, watched: &BTreeMap<u32, Option<u16>>) -> Reached {
    let mut walk = Walk {
        watched,
        found: Reached::default(),
        entered: HashSet::new(),
        waiting: Vec::new(),
    };
    let root = match signed.trailer().get("Root") {
        Some(&Object::Reference(id)) => id,
        _ => ObjectId::new(0, 0),
    };
    if let Some(ways) = walk.ways_of(root) {
        ways.drawn = true;
    }
    for (key, value) in signed.trailer().iter() {
        if key.as_bytes() != b"Root" {
            walk.object(signed, value, Through::Elsewhere, 0);
        }
    }
    if let Ok(catalog) = signed.catalog() {
        for (key, value) in catalog.iter() {
            let root = root.number;
            match key.as_bytes() {
                b"Pages" => walk.object(signed, value, Through::PageTree, root),
                b"DSS" => walk.object(signed, value, Through::Store, root),
                _ => walk.object(signed, value, Through::Elsewhere, root),
            }
        }
    }

    let reopened = || Document::open_with_limits(signed.bytes().clone(), signed.limits());
    let mut reader = reopened();
    let mut held = 0_usize;
    while let Some((number, through)) = walk.waiting.pop() {
        if held > HELD_BY_ONE_READER {
            reader = reopened();
            held = 0;
        }
        // The signed revision was opened from these bytes under these limits already; were a
        // second opening to fail, the first reads the same objects and only holds more of them.
        let document = reader.as_ref().unwrap_or(signed);
        let object = document.get(document.defined_id(number));
        if let Object::Stream(stream) = &object {
            held = held.saturating_add(stream.data.len());
        }
        walk.object(document, &object, through, number);
    }
    walk.found
}

/// What the walk has found and has still to enter.
struct Walk<'a> {
    /// The object numbers whose ways are wanted, one the signed revision does not define with the
    /// generation it was defined at since.
    watched: &'a BTreeMap<u32, Option<u16>>,
    /// Their ways, as far as they have been heard.
    found: Reached,
    /// What has been entered, once per way of entering it.
    entered: HashSet<(u32, Through)>,
    /// What is still to be entered.
    waiting: Vec<(u32, Through)>,
}

impl Walk<'_> {
    /// The ways of the object `id` names, where they are wanted.
    fn ways_of(&mut self, id: ObjectId) -> Option<&mut Ways> {
        let defined_since = self.watched.get(&id.number)?;
        defined_since
            .is_none_or(|generation| generation == id.generation)
            .then(|| self.found.ways.entry(id.number).or_default())
    }

    /// Puts `number` among what is still to be entered, once per `through`.
    fn enter(&mut self, number: u32, through: Through) {
        if self.entered.insert((number, through)) {
            self.waiting.push((number, through));
        }
    }

    /// Everything `object` refers to, `holder` being the indirect object it stands in.
    fn object(&mut self, document: &Document, object: &Object, through: Through, holder: u32) {
        match object {
            Object::Reference(id) => {
                if let Some(ways) = self.ways_of(*id) {
                    match through {
                        Through::PageTree | Through::Content => ways.drawn = true,
                        Through::Store => ways.store = true,
                        Through::Listed => ways.listed = true,
                        Through::Beside => ways.elsewhere = true,
                        Through::Shown | Through::Elsewhere => {
                            ways.elsewhere = true;
                            ways.otherwise = true;
                        }
                    }
                }
                self.enter(id.number, through);
            }
            Object::Array(items) => {
                for item in items.iter() {
                    self.object(document, item, through, holder);
                }
            }
            Object::Dictionary(dict) => self.dictionary(document, dict, through, holder),
            Object::Stream(stream) => {
                let through = match through {
                    Through::Elsewhere | Through::Beside | Through::Listed => Through::Shown,
                    through => through,
                };
                self.dictionary(document, &stream.dict, through, holder);
            }
            _ => {}
        }
    }

    /// [`Self::object`] for a dictionary, whose keys say what each entry is reached as.
    fn dictionary(
        &mut self,
        document: &Document,
        dict: &Dictionary,
        through: Through,
        holder: u32,
    ) {
        for (key, value) in dict.iter() {
            let key = key.as_bytes();
            let next = match (through, key) {
                // Back to the page or the field above, which the walk came from — unless nothing
                // is there: what an update puts there gives the page or field below it entries.
                (
                    Through::PageTree | Through::Elsewhere | Through::Beside | Through::Listed,
                    b"Parent",
                ) => {
                    if let Object::Reference(id) = value
                        && self.watched.get(&id.number).is_some_and(Option::is_some)
                        && let Some(ways) = self.ways_of(*id)
                    {
                        ways.elsewhere = true;
                    }
                    continue;
                }
                // The annotation's page; and Table 357's `/Stm`, which says which stream a
                // marked-content identifier is counted in.
                (Through::Elsewhere | Through::Beside | Through::Listed, b"P" | b"Stm") => continue,
                (Through::Elsewhere | Through::Beside | Through::Listed, b"AP") => {
                    self.appearance(document, value, holder);
                    continue;
                }
                (Through::Elsewhere | Through::Beside | Through::Listed, b"Resources" | b"DR") => {
                    Through::Shown
                }
                (Through::PageTree, b"Kids") => Through::PageTree,
                (Through::PageTree, b"Contents" | b"Resources") => Through::Content,
                (Through::PageTree, b"Annots")
                | (Through::Elsewhere | Through::Beside, b"Fields")
                | (Through::Listed, b"Kids") => Through::Listed,
                (Through::Beside, b"Kids") => Through::Beside,
                (Through::Elsewhere | Through::Beside | Through::Listed, key)
                    if names_an_annotation(key) =>
                {
                    Through::Beside
                }
                (Through::PageTree | Through::Beside | Through::Listed, _) => Through::Elsewhere,
                (through, _) => through,
            };
            if let Object::Reference(id) = value
                && let Some(ways) = self.ways_of(*id)
            {
                match (through, key) {
                    (Through::PageTree, b"Annots") => ways.annots = true,
                    (Through::Elsewhere | Through::Beside, b"Fields") => ways.fields = true,
                    (Through::Listed, b"V") => {
                        ways.value = true;
                        self.enter(id.number, Through::Elsewhere);
                        continue;
                    }
                    _ => {}
                }
            }
            self.object(document, value, next, holder);
        }
    }

    /// An `/AP` entry of an annotation in `holder`.
    ///
    /// §12.5.5: "Each entry in the appearance dictionary may contain either a single appearance
    /// stream or an appearance subdictionary . In the latter case, the subdictionary shall define
    /// multiple appearance streams corresponding to different appearance states of the
    /// annotation." What a stream found so leads to in its turn — its fonts, its images — is
    /// shared by whatever else names it, and is reached [`Through::Shown`].
    ///
    /// A dictionary that is an object of its own is read once for each level it is named at, and
    /// what it holds is kept under its own number ([`Appearances`]).
    fn appearance(&mut self, document: &Document, value: &Object, holder: u32) {
        // Each entry with what names it: the dictionary object it stands in, or else the holder.
        let mut level: Vec<(Option<Shown>, Object)> = vec![(None, value.clone())];
        for depth in 0..3_u8 {
            let mut beneath = Vec::new();
            for (within, entry) in level {
                steps::step();
                let mut within = within;
                if let Object::Reference(id) = entry {
                    if let Some(ways) = self.ways_of(id) {
                        ways.appearance = true;
                    }
                    let shown = (id.number, depth);
                    let appearances = &mut self.found.appearances;
                    let is_new = !appearances.shown_by.contains_key(&shown);
                    // The entry of the map says the object was read at this level, whoever named it.
                    let by = appearances.shown_by.entry(shown).or_default();
                    match within {
                        None => {
                            by.insert(holder);
                        }
                        Some(dictionary) => {
                            appearances.holds.entry(dictionary).or_default().push(shown);
                        }
                    }
                    if !is_new {
                        continue;
                    }
                    within = Some(shown);
                }
                match (document.resolve(&entry), entry) {
                    (Object::Dictionary(states), _) => {
                        beneath.extend(states.iter().map(|(_, state)| (within, state.clone())));
                    }
                    (_, Object::Reference(id)) => self.enter(id.number, Through::Elsewhere),
                    (other, _) => self.object(document, &other, Through::Elsewhere, holder),
                }
            }
            level = beneath;
        }
        // An `/AP` that is no appearance dictionary — §7.7.4's name dictionary spells a name tree
        // so — is what any other entry is.
        for (_, deeper) in level {
            self.object(document, &deeper, Through::Elsewhere, holder);
        }
    }
}
