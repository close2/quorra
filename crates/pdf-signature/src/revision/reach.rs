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

use pdf_syntax::{Dictionary, Document, Object};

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
    /// As an appearance: the objects whose `/AP` names it (§12.5.5).
    pub(super) appearance_of: BTreeSet<u32>,
    /// As the value of a page's `/Annots` (Table 31).
    pub(super) annots: bool,
    /// As the value of a form's `/Fields` (Table 224).
    pub(super) fields: bool,
}

impl Ways {
    /// Whether nothing but the `/AP` entries of `owners` reaches the object.
    pub(super) fn only_appearances_of(&self, owners: &BTreeSet<u32>) -> bool {
        !self.drawn && !self.store && !self.elsewhere && self.appearance_of.is_subset(owners)
    }

    /// Whether nothing but the document security store reaches the object.
    pub(super) fn only_the_store(&self) -> bool {
        !self.drawn && !self.elsewhere && self.appearance_of.is_empty()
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
    /// Everything else.
    Elsewhere,
}

/// How `signed` reaches each object of `watched`; one it does not reach has no entry.
///
/// Each object is entered at most once per [`Through`], so the walk is linear in the signed
/// revision, whose every byte the digest has read already. It has no bound of its own: one that
/// stopped short would answer that an object is reached no other way without having looked.
pub(super) fn ways(signed: &Document, watched: &BTreeSet<u32>) -> BTreeMap<u32, Ways> {
    let mut walk = Walk {
        watched,
        found: BTreeMap::new(),
        entered: HashSet::new(),
        waiting: Vec::new(),
    };
    let root = match signed.trailer().get("Root") {
        Some(Object::Reference(id)) => id.number,
        _ => 0,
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
    /// The object numbers whose ways are wanted.
    watched: &'a BTreeSet<u32>,
    /// Their ways, as far as they have been heard.
    found: BTreeMap<u32, Ways>,
    /// What has been entered, once per way of entering it.
    entered: HashSet<(u32, Through)>,
    /// What is still to be entered.
    waiting: Vec<(u32, Through)>,
}

impl Walk<'_> {
    /// The ways of `number`, where they are wanted.
    fn ways_of(&mut self, number: u32) -> Option<&mut Ways> {
        self.watched
            .contains(&number)
            .then(|| self.found.entry(number).or_default())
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
                if let Some(ways) = self.ways_of(id.number) {
                    match through {
                        Through::PageTree | Through::Content => ways.drawn = true,
                        Through::Store => ways.store = true,
                        Through::Shown | Through::Elsewhere => ways.elsewhere = true,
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
                    Through::Elsewhere => Through::Shown,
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
                // Back to the page or the field above, which the walk came from; and Table 357's
                // `/Stm`, which says which stream a marked-content identifier is counted in.
                (Through::PageTree, b"Parent")
                | (Through::Elsewhere, b"Parent" | b"P" | b"Stm") => {
                    continue;
                }
                (Through::Elsewhere, b"AP") => {
                    self.appearance(document, value, holder);
                    continue;
                }
                (Through::Elsewhere, b"Resources" | b"DR") => Through::Shown,
                (Through::PageTree, b"Kids") => Through::PageTree,
                (Through::PageTree, b"Contents" | b"Resources") => Through::Content,
                (Through::PageTree, _) => Through::Elsewhere,
                (through, _) => through,
            };
            if let Object::Reference(id) = value
                && let Some(ways) = self.ways_of(id.number)
            {
                match key {
                    b"Annots" if through == Through::PageTree => ways.annots = true,
                    b"Fields" if through == Through::Elsewhere => ways.fields = true,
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
    fn appearance(&mut self, document: &Document, value: &Object, holder: u32) {
        let mut level = vec![value.clone()];
        for _ in 0..3 {
            let mut beneath = Vec::new();
            for entry in level {
                if let Object::Reference(id) = entry
                    && let Some(ways) = self.ways_of(id.number)
                {
                    ways.appearance_of.insert(holder);
                }
                match (document.resolve(&entry), entry) {
                    (Object::Dictionary(states), _) => {
                        beneath.extend(states.iter().map(|(_, state)| state.clone()));
                    }
                    (_, Object::Reference(id)) => self.enter(id.number, Through::Elsewhere),
                    (other, _) => self.object(document, &other, Through::Elsewhere, holder),
                }
            }
            level = beneath;
        }
        // An `/AP` that is no appearance dictionary — §7.7.4's name dictionary spells a name tree
        // so — is what any other entry is.
        for deeper in level {
            self.object(document, &deeper, Through::Elsewhere, holder);
        }
    }
}
