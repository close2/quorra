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

use super::part::{Part, STREAM_ENTRIES, TRIGGERS};
use super::reading::{has_one_answer, has_read_too_much};
use super::{WIDGET_ENTRIES, all_named, is_annotation, name, named_in, steps};

/// The bytes of stream data one reader of the walk may hold before the next takes over.
///
/// [`Document`] keeps every object it has read, and a stream read from a file on disk is held
/// with it, so a walk through one reader would end holding the whole file. A reader is a
/// cross-reference table and an empty cache; opening another costs the table's parse.
const HELD_BY_ONE_READER: usize = 64 * 1024 * 1024;

/// The ways of [`Through`]. The walk enters a stream once for each way at the most, and streams that
/// do not lie inside one another hold no more than the file between them.
const WAYS_THROUGH: usize = 8;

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
    /// As a node of the page tree, or a page of it.
    pub(super) in_the_tree: bool,
    /// From a page's content or resources, or from an appearance's: something is drawn with it.
    pub(super) drawn_with: bool,
    /// Through the catalog's `/DSS` (§12.8.4.3).
    pub(super) store: bool,
    /// As what the document says of itself: the trailer's `/Info` (Table 15) or the catalog's
    /// `/Metadata` (Table 29).
    pub(super) properties: bool,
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
    /// As the `/V` of an annotation or a field, a field's value, or as [`Self::says_the_value`] has it.
    pub(super) value: bool,
    /// As the `/I` or the `/TI` of a choice field, which say again what is chosen and what of it is seen
    /// (Table 234).
    pub(super) says_the_value: bool,
    /// As the value of a page's `/Annots` (Table 31).
    pub(super) annots: bool,
    /// As the value of a form's `/Fields` (Table 224).
    pub(super) fields: bool,
    /// As the page an annotation or a structure element says it is on, where the revision defines
    /// no such object ([`names_its_page`]).
    pub(super) no_page: bool,
    /// The [`Part`] of an annotation it is named as, or of another part of one: the first heard.
    part: Option<Part>,
    /// As anything but that one part.
    besides: bool,
    /// As an action or a part of one.
    pub(super) acts: bool,
    /// As the form's `/XFA`, or as a packet its array names (§K.2).
    xfa: bool,
    /// As anything else.
    beside_xfa: bool,
}

impl Ways {
    /// Whether nothing but `/AP` entries reaches the object.
    pub(super) fn only_appearances(&self) -> bool {
        !self.drawn
            && !self.store
            && !self.properties
            && !self.elsewhere
            && !self.listed
            && !self.value
    }

    /// Whether nothing but the trailer's `/Info` and the catalog's `/Metadata` reaches the object.
    pub(super) fn only_the_properties(&self) -> bool {
        !self.store && !self.listed && !self.otherwise && !self.value && !self.serves_the_document()
    }

    /// Whether nothing but the document security store, if that, reaches the object: what an update
    /// adds to a store has no way here at all. [`Self::was_the_stores`] asks that the store does.
    pub(super) fn only_the_store(&self) -> bool {
        !self.drawn
            && !self.properties
            && !self.elsewhere
            && !self.otherwise
            && !self.appearance
            && !self.listed
            && !self.value
    }

    /// Whether the revision had the object in its document security store and nowhere else.
    ///
    /// An entry that says which page something is on names an object too ([`Self::no_page`]). It is no
    /// other use of an object the store holds, and it does not put one there.
    pub(super) fn was_the_stores(&self) -> bool {
        self.store && !self.no_page && self.only_the_store()
    }

    /// Whether every entry that reaches the object is one that reaches an annotation or a field:
    /// a place where one stands, or an entry the standard has one named by.
    pub(super) fn only_an_annotation_or_a_field(&self) -> bool {
        !self.annots && !self.fields && self.only_listed()
    }

    /// Whether nothing reaches the object but the page and form arrays that list annotations and
    /// fields, as a member of one or as the array itself, and the entries that name a member.
    pub(super) fn only_listed(&self) -> bool {
        !self.drawn
            && !self.store
            && !self.properties
            && !self.otherwise
            && !self.appearance
            && !self.value
    }

    /// Whether nothing draws with the object, so that its entries are what the standard gives a
    /// page, a form or a catalog, and none is a name a resource dictionary chose.
    pub(super) fn is_no_resource(&self) -> bool {
        !self.drawn_with && !self.appearance && !self.store
    }

    /// Whether nothing but a field's `/V` reaches the object, or a choice field's `/I` or `/TI`.
    pub(super) fn only_a_value(&self) -> bool {
        !self.store && !self.listed && !self.otherwise && !self.for_another_use()
    }

    /// The part of an annotation that every entry reaching the object has it be.
    pub(super) fn only_as_a_part(&self) -> Option<Part> {
        self.part.filter(|_| !self.besides)
    }

    /// Whether nothing but the form's `/XFA` reaches the object.
    pub(super) fn only_the_xfa(&self) -> bool {
        self.xfa && !self.beside_xfa
    }

    /// Whether the revision names the object for anything but the place of an annotation or a
    /// field, a field's value, or the store.
    pub(super) fn for_another_use(&self) -> bool {
        self.properties || self.serves_the_document()
    }

    /// [`Self::for_another_use`], but for what the document says of itself.
    fn serves_the_document(&self) -> bool {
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
    /// Every object the revision's trailer leads to.
    entered: BTreeSet<u32>,
    /// Those of them that its document security store leads to.
    of_the_store: BTreeSet<u32>,
    /// What its annotations show.
    appearances: Appearances,
    /// The objects that name each watched object as a field's value or as a [`Part`].
    named_by: BTreeMap<u32, BTreeSet<u32>>,
    /// The objects standing in a place for an annotation or a field that state a field's `/FT` or
    /// the `/Parent` a widget has.
    pub(super) of_the_form: BTreeSet<u32>,
    /// Whether a page writes such a dictionary in its `/Annots` array itself, where Table 31 asks
    /// for references: one with no number to follow a change back from.
    pub(super) written_in_a_page: bool,
    /// Whether a reader of the walk met what no reader has one answer to
    /// ([`super::reading::has_one_answer`]).
    pub(super) is_doubtful: bool,
}

impl Reached {
    /// The objects of the signed revision that name object `number` as a field's value or as a part
    /// of an annotation.
    pub(super) fn named_by(&self, number: u32) -> impl Iterator<Item = u32> + '_ {
        self.named_by.get(&number).into_iter().flatten().copied()
    }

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
    /// The interactive form dictionary, the catalog's `/AcroForm`.
    Form,
    /// The form's `/XFA`, and the array of packets there.
    Xfa,
    /// An entry that names an annotation or a field and is no place for one, and what stands there.
    Beside,
    /// An entry of an annotation, or of a part of one, that holds this part; and whether an action
    /// is it or holds it.
    As(Part, bool),
    /// Everything else.
    Elsewhere,
}

/// Whether the entry `key` of `dict`, a dictionary outside the page tree, is one by which the
/// standard has an annotation or a field named, by reference, beside the place it stands in.
///
/// ISO 32000-2: an annotation's `/Popup` and `/IRT` (Table 172), a marked-content reference's
/// `/StmOwn` (Table 357), an object reference's `/Obj` (Table 358), a movie action's `/Annotation`
/// (Table 213), a hide action's `/T` (Table 214), a rendition action's `/AN` (Table 218), the
/// `/TA` of a go-to-3D-view and of a rich-media-execute action (Tables 220 and 222), the
/// interactive form's `/CO` (Table 224), a signature reference's `/Data` (Table 256), the
/// `/Fields` of the actions that send and reset fields (Tables 239 and 241), the `/3DA` of a
/// comment on a 3D view (Table 324), the `/S` of a 3D measurement (§13.6.7.4), and the `/Annots`
/// of a page something outside the page tree names.
///
/// Where the standard spells another table's entry with the same key, the dictionary decides: a
/// target dictionary's `/T` (Table 205) is another target and a bead's (Table 163) is its thread,
/// a 3D stream's `/AN` is an animation style and a 3D annotation's `/3DA` an activation (ADR 9949).
pub(super) fn names_an_annotation(dict: &Dictionary, key: &[u8]) -> bool {
    let states = |entry: &str, value: &str| name(dict, entry).as_deref() == Some(value);
    match key {
        b"Popup" | b"IRT" | b"StmOwn" | b"Obj" | b"Annotation" | b"TA" | b"CO" | b"Data"
        | b"Annots" | b"Fields" => true,
        // Table 205 requires `/R` of a target dictionary and Table 163 `/R`, `/N` and `/V` of a
        // bead; Table 214 states none of them.
        b"T" => {
            states("S", "Hide")
                && ["R", "N", "V"]
                    .iter()
                    .all(|other| dict.get(other).is_none())
        }
        b"AN" => states("S", "Rendition"),
        b"3DA" => states("Subtype", "Markup3D"),
        b"S" => ["LD3", "PD3", "AD3", "RD3", "3DC"]
            .iter()
            .any(|measured| states("Subtype", measured)),
        _ => false,
    }
}

/// Whether the entry `key` of `dict` says which page `dict` is on: an annotation's `/P`
/// (ISO 32000-2 §12.5.2, Table 166), and the `/Pg` of a structure element, a marked-content reference and
/// an object reference (§14.7, Tables 355, 357 and 358).
///
/// Each of them is stated to be a page object, so one that names an object that is no page says
/// what one that names nothing says. A producer that takes pages out leaves such references, and
/// the next signer's program gives their numbers to its field and its signature (ADR 9957).
fn names_its_page(dict: &Dictionary, key: &[u8]) -> bool {
    match key {
        b"P" => is_annotation(dict),
        b"Pg" => true,
        _ => false,
    }
}

/// How `signed` reaches each object of `watched`; one it does not reach has no entry. `None` where
/// the walk ended before it had entered everything.
///
/// An object only an update defines is watched with the generation the update gave it: §7.3.10
/// identifies an object by both numbers, so a reference that states another generation is to an
/// object nobody defined, before the update and after it.
///
/// Each object is entered at most once per [`Through`], so the walk is linear in the signed
/// revision, whose every byte the digest has read already, unless its objects lie inside one
/// another. Where they do, it ends at [`has_read_too_much`], or once the streams it entered came to
/// [`WAYS_THROUGH`] times the file, each reader's share of which costs opening the next. It then has
/// no answer: what it had not entered may reach any object another way (ADR 10160).
pub(super) fn ways(signed: &Document, watched: &BTreeMap<u32, Option<u16>>) -> Option<Reached> {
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
    walk.heard(root, |ways| ways.drawn = true);
    for (key, value) in signed.trailer().iter() {
        match key.as_bytes() {
            b"Root" => {}
            b"Info" => walk.properties(signed, value, 0),
            _ => walk.object(signed, value, Through::Elsewhere, 0),
        }
    }
    if let Ok(catalog) = signed.catalog() {
        for (key, value) in catalog.iter() {
            let root = root.number;
            match key.as_bytes() {
                b"Pages" => walk.object(signed, value, Through::PageTree, root),
                b"DSS" => walk.object(signed, value, Through::Store, root),
                b"AcroForm" => walk.object(signed, value, Through::Form, root),
                b"Metadata" => walk.properties(signed, value, root),
                _ => walk.object(signed, value, Through::Elsewhere, root),
            }
        }
    }

    let reopened = || signed.open_revision(signed.bytes().clone());
    let mut reader = reopened();
    let mut held = 0_usize;
    let mut left = signed.bytes().len().saturating_mul(WAYS_THROUGH);
    let since = signed.bytes_parsed();
    while let Some((number, through)) = walk.waiting.pop() {
        if held > HELD_BY_ONE_READER {
            walk.found.is_doubtful |= reader.as_ref().is_ok_and(|reader| !has_one_answer(reader));
            reader = reopened();
            held = 0;
        }
        // The signed revision was opened from these bytes under these limits already; were a
        // second opening to fail, the first reads the same objects and only holds more of them.
        let (document, since) = reader
            .as_ref()
            .map_or((signed, since), |reader| (reader, 0));
        let object = document.get(document.defined_id(number));
        let data = object.as_stream().map_or(0, |stream| stream.data.len());
        held = held.saturating_add(data);
        left = left.checked_sub(data)?;
        if has_read_too_much(document, since) {
            return None;
        }
        if through == Through::Listed
            && let Object::Dictionary(dict) = &object
            && is_of_a_form(dict)
        {
            walk.found.of_the_form.insert(number);
        }
        // A signature's `/Data` names the catalog (Table 256), and its metadata is no more reached
        // another way by that than its form is.
        if number == root.number
            && matches!(through, Through::Elsewhere | Through::Beside)
            && let Object::Dictionary(mut catalog) = object
        {
            if let Some(metadata) = catalog.remove("Metadata") {
                walk.properties(document, &metadata, number);
            }
            walk.dictionary(document, &catalog, through, number);
        } else {
            walk.object(document, &object, through, number);
        }
    }
    // Where it did not open, the walk read the revision itself, which is asked in its own place.
    walk.found.is_doubtful |= reader.as_ref().is_ok_and(|reader| !has_one_answer(reader));
    walk.found.entered = walk.entered.iter().map(|&(number, _)| number).collect();
    walk.found.entered.insert(root.number);
    walk.found.of_the_store = walk
        .entered
        .iter()
        .filter(|(_, through)| *through == Through::Store)
        .map(|&(number, _)| number)
        .collect();
    Some(walk.found)
}

/// The objects among those an update changed that the current state's trailer leads to, `reached`
/// being what the signed revision's leads to. `besides` are entered as those are: the objects an
/// update wrote over one of the signed revision's, and the streams it is written in.
///
/// ISO 32000-2 §7.7.1: "A PDF document can be regarded as a hierarchy of objects contained in the
/// body section of a PDF file." An object outside it is in the file and not in the document, and
/// so is what it names. The commonest is the store of an update that a later one replaced.
///
/// What the signed revision reached is taken to be reached still, whether or not the update left
/// it so: such an object was the document's, and its change is judged as one. An object the update
/// left alone is entered only where the signed revision did not reach it, so the walk costs what
/// was changed. `None` where those lie inside one another and `current` [`has_read_too_much`].
///
/// What the signed revision had in its document security store alone is the exception: a store is
/// written again with more in it, and may be left for another, and what no reader is led to any more
/// is no longer the document's (ADR 10471). So where such an object changed, the store is entered
/// from the catalog as it now stands, whatever of it the update left alone.
pub(super) fn still_reached(
    current: &Document,
    reached: &Reached,
    changed: impl Fn(u32) -> bool,
    besides: impl Iterator<Item = u32>,
) -> Option<BTreeSet<u32>> {
    let since = current.bytes_parsed();
    let is_the_stores = |number: &u32| reached.ways.get(number).is_some_and(Ways::was_the_stores);
    let mut found: BTreeSet<u32> = reached.ways.keys().copied().collect();
    let all = found.len();
    found.retain(|number| !is_the_stores(number));
    let asks_the_store = found.len() < all;
    let mut entered = BTreeSet::new();
    let besides = besides.filter(|number| !is_the_stores(number));
    let mut waiting: Vec<u32> = found.iter().copied().chain(besides).collect();
    let mut named = Vec::new();
    if asks_the_store
        && let Some(store) = current.catalog().ok().and_then(|it| it.get("DSS").cloned())
    {
        all_named(&store, &mut named);
    }
    for (_, value) in current.trailer().iter() {
        all_named(value, &mut named);
    }
    loop {
        for number in named.drain(..) {
            steps::step();
            let is_new = if changed(number) {
                found.insert(number)
            } else {
                let was_entered = reached.entered.contains(&number)
                    && !(asks_the_store && reached.of_the_store.contains(&number));
                !was_entered && entered.insert(number)
            };
            if is_new {
                waiting.push(number);
            }
        }
        let Some(number) = waiting.pop() else {
            return Some(found);
        };
        if has_read_too_much(current, since) {
            return None;
        }
        all_named(&current.get(current.defined_id(number)), &mut named);
    }
}

/// Whether an annotation's or a field's dictionary says it is part of a form: a field's `/FT`, or
/// the `/Parent` a widget names its field in (Tables 191 and 226).
fn is_of_a_form(dict: &Dictionary) -> bool {
    ["FT", "Parent"].iter().any(|key| dict.get(key).is_some())
}

/// What the entry `key` of `dict`, reached `through`, holds a part as, where it is an annotation or
/// a part of one and the entry has one.
fn part_at(dict: &Dictionary, through: Through, key: &[u8]) -> Option<Through> {
    let (part, acts) = match through {
        Through::Listed | Through::Beside if is_annotation(dict) => {
            let is_a_fields = is_of_a_form(dict);
            // Of a widget that is its field's too, only what is no entry of the field.
            let part = Part::of_an_annotation(key)
                .filter(|_| !is_a_fields || named_in(&WIDGET_ENTRIES, key))?;
            (part, false)
        }
        Through::As(Part::Triggers, _) if !named_in(&TRIGGERS, key) => return None,
        Through::As(part, acts) => (part.holds(key)?, acts),
        _ => return None,
    };
    let acts = acts || matches!(part, Part::Action | Part::Triggers);
    Some(Through::As(part, acts))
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

    /// Marks how the object `id` names is reached, where it is wanted and as anything but a part of
    /// an annotation.
    fn heard(&mut self, id: ObjectId, mark: impl FnOnce(&mut Ways)) {
        if let Some(ways) = self.ways_of(id) {
            let was_xfa = std::mem::take(&mut ways.xfa);
            mark(ways);
            // A way that marks itself as this one is no other use of the object.
            ways.beside_xfa |= !ways.xfa;
            ways.xfa |= was_xfa;
            ways.besides = true;
        }
    }

    /// Whether `value`, the page an object says it is on, names an object only an update defines.
    /// It is recorded, since the object may turn out to be a page.
    fn names_nothing(&mut self, value: &Object) -> bool {
        let Object::Reference(id) = value else {
            return false;
        };
        if !matches!(self.watched.get(&id.number), Some(Some(_))) {
            return false;
        }
        self.heard(*id, |ways| ways.no_page = true);
        true
    }

    /// Puts `number` among what is still to be entered, once per `through`.
    fn enter(&mut self, number: u32, through: Through) {
        if self.entered.insert((number, through)) {
            self.waiting.push((number, through));
        }
    }

    /// Enters what the trailer's `/Info` or the catalog's `/Metadata` names, `holder` being the
    /// object the entry stands in.
    fn properties(&mut self, document: &Document, value: &Object, holder: u32) {
        let Object::Reference(id) = value else {
            return self.object(document, value, Through::Elsewhere, holder);
        };
        self.heard(*id, |ways| ways.properties = true);
        self.enter(id.number, Through::Elsewhere);
    }

    /// Everything `object` refers to, `holder` being the indirect object it stands in.
    fn object(&mut self, document: &Document, object: &Object, through: Through, holder: u32) {
        match object {
            Object::Reference(id) => {
                if let Through::As(part, acts) = through {
                    self.part(*id, part, acts, holder);
                } else {
                    self.heard(*id, |ways| match through {
                        Through::PageTree => {
                            ways.drawn = true;
                            ways.in_the_tree = true;
                        }
                        Through::Content => {
                            ways.drawn = true;
                            ways.drawn_with = true;
                        }
                        Through::Store => ways.store = true,
                        Through::Listed => ways.listed = true,
                        Through::Beside => ways.elsewhere = true,
                        Through::Shown
                        | Through::Form
                        | Through::Xfa
                        | Through::Elsewhere
                        | Through::As(..) => {
                            ways.elsewhere = true;
                            ways.otherwise = true;
                            ways.drawn_with |= through == Through::Shown;
                            ways.xfa |= through == Through::Xfa;
                        }
                    });
                }
                self.enter(id.number, through);
            }
            Object::Array(items) => {
                for item in items.iter() {
                    self.object(document, item, through, holder);
                }
            }
            // An embedded file is a stream, so a dictionary there is one of several files, by the
            // keys that name them (Table 43's `/EF`).
            Object::Dictionary(files) if matches!(through, Through::As(Part::FileData, _)) => {
                for (_, file) in files.iter() {
                    self.object(document, file, through, holder);
                }
            }
            // §K.2 has the entry be a stream or an array, so a dictionary there is anything else.
            Object::Dictionary(dict) if through == Through::Xfa => {
                self.dictionary(document, dict, Through::Elsewhere, holder);
            }
            Object::Dictionary(dict) => self.dictionary(document, dict, through, holder),
            Object::Stream(stream) => {
                if let Through::As(_, acts) = through {
                    for (key, value) in stream.dict.iter() {
                        let next = if named_in(&STREAM_ENTRIES, key.as_bytes()) {
                            Through::As(Part::Plain, acts)
                        } else {
                            Through::Shown
                        };
                        self.object(document, value, next, holder);
                    }
                    return;
                }
                let through = match through {
                    Through::Elsewhere
                    | Through::Form
                    | Through::Xfa
                    | Through::Beside
                    | Through::Listed => Through::Shown,
                    through => through,
                };
                self.dictionary(document, &stream.dict, through, holder);
            }
            _ => {}
        }
    }

    /// Marks that `holder` names the object `id` as `part`, within an action or not.
    fn part(&mut self, id: ObjectId, part: Part, acts: bool, holder: u32) {
        let Some(ways) = self.ways_of(id) else {
            return;
        };
        ways.elsewhere = true;
        ways.otherwise = true;
        ways.acts |= acts;
        ways.beside_xfa = true;
        ways.besides |= *ways.part.get_or_insert(part) != part;
        self.is_named_by(id.number, holder);
    }

    /// Records that `holder` names `number`, a changed object.
    fn is_named_by(&mut self, number: u32, holder: u32) {
        self.found
            .named_by
            .entry(number)
            .or_default()
            .insert(holder);
    }

    /// [`Self::object`] for a dictionary, whose keys say what each entry is reached as.
    fn dictionary(
        &mut self,
        document: &Document,
        dict: &Dictionary,
        through: Through,
        holder: u32,
    ) {
        if through == Through::PageTree
            && let Some(annotations) = document.get_key(dict, "Annots").as_array()
        {
            self.found.written_in_a_page |= annotations
                .iter()
                .any(|member| matches!(member, Object::Dictionary(dict) if is_of_a_form(dict)));
        }
        for (key, value) in dict.iter() {
            let key = key.as_bytes();
            let part = part_at(dict, through, key);
            // What a part holds beside its own parts is reached as anything else is.
            let through = match through {
                Through::As(..) => Through::Elsewhere,
                through => through,
            };
            if matches!(
                through,
                Through::Elsewhere | Through::Form | Through::Beside | Through::Listed
            ) && names_its_page(dict, key)
                && self.names_nothing(value)
            {
                continue;
            }
            let next = match (through, key) {
                // A page takes the entries it does not state from the node above it (Table 31),
                // whether or not that node's `/Kids` lead back to it.
                (Through::PageTree, b"Kids" | b"Parent") => Through::PageTree,
                // The field above, or the annotation a pop-up belongs to (Table 186); and the
                // fields and widgets below one reached so.
                (Through::Beside | Through::Listed, b"Parent") | (Through::Beside, b"Kids") => {
                    Through::Beside
                }
                // Table 357's `/Stm` says which stream a marked-content identifier is counted in.
                // It shows nothing of the stream, and its target is no annotation and no field.
                (
                    Through::Elsewhere | Through::Form | Through::Beside | Through::Listed,
                    b"Stm",
                ) => {
                    if let Object::Reference(id) = value {
                        self.heard(*id, |ways| ways.otherwise = true);
                    }
                    continue;
                }
                (Through::Elsewhere | Through::Form | Through::Beside | Through::Listed, b"AP") => {
                    self.appearance(document, value, holder);
                    continue;
                }
                (
                    Through::Elsewhere | Through::Form | Through::Beside | Through::Listed,
                    b"Resources" | b"DR",
                ) => Through::Shown,
                // The form, wherever the catalog is entered from: a signature's `/Data` names
                // the catalog or the form itself (Table 256).
                (Through::Elsewhere | Through::Beside, b"AcroForm") => Through::Form,
                (Through::Form, b"XFA") => Through::Xfa,
                (Through::PageTree, b"Contents" | b"Resources") => Through::Content,
                (Through::PageTree, b"Annots")
                | (Through::Form | Through::Beside, b"Fields")
                | (Through::Listed, b"Kids") => Through::Listed,
                (Through::Elsewhere | Through::Form | Through::Beside | Through::Listed, key)
                    if names_an_annotation(dict, key) =>
                {
                    Through::Beside
                }
                (Through::PageTree | Through::Form | Through::Beside | Through::Listed, _) => {
                    Through::Elsewhere
                }
                (through, _) => through,
            };
            let next = match (next, part) {
                (Through::Elsewhere, Some(part)) => part,
                (next, _) => next,
            };
            if let Object::Reference(id) = value
                && self.watched.contains_key(&id.number)
            {
                match (through, key) {
                    (Through::PageTree, b"Annots") => self.heard(*id, |ways| ways.annots = true),
                    (Through::Form | Through::Beside, b"Fields") => {
                        self.heard(*id, |ways| ways.fields = true);
                    }
                    (Through::Listed | Through::Beside, b"V") => {
                        self.heard(*id, |ways| ways.value = true);
                        self.is_named_by(id.number, holder);
                        self.enter(id.number, Through::Elsewhere);
                        continue;
                    }
                    (Through::Listed | Through::Beside, b"I" | b"TI")
                        if super::field_type(document, dict).as_deref() == Some("Ch") =>
                    {
                        self.heard(*id, |ways| {
                            ways.value = true;
                            ways.says_the_value = true;
                        });
                        self.is_named_by(id.number, holder);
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
                    self.heard(id, |ways| ways.appearance = true);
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
