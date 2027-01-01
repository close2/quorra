//! The default colour spaces a page states for the forms that state no resources, kept for each of
//! the pages that draw one.
//!
//! ISO 32000-2 §7.8.3 has a form that states no `/Resources` read against the dictionary of the page
//! it is used on, and §8.6.5.6 finds `DefaultGray`, `DefaultRGB` and `DefaultCMYK` there, so the
//! page colours such a form although the form names nothing. ISO 19005 wants the default in a
//! dictionary of the form's own, and one dictionary states one set of colours (ADR 10509).
//!
//! # What is asked, and of whom
//!
//! **Which pages draw a form is asked of the content-stream survey and of nothing else.** A page
//! that lists a form and never draws it colours nothing with it: ISO 19005 section 6.2.2 exempts a
//! resource whose name no content stream references.
//!
//! **Pages are told apart by the colours they state**, resolved, and not by the objects that hold
//! them: two pages naming equal arrays under two numbers are one set ([`PageColours::colours`]).
//!
//! # A form drawn in two sets of colours
//!
//! It is written once for each *set*, however many pages state it. The first set keeps the source's
//! object. For another set, the form is copied together with every object that stands between its
//! pages and the form — an outer form and its table, a pattern, a graphics state's mask, an
//! appearance dictionary — each copy naming the copies, and the pages and annotations of that set,
//! which are themselves written once, name them too. So a form is reached in the right colours by
//! whichever way a page reaches it, and no page of another set is touched.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use pdf_archive::survey::Survey;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};
use pdf_syntax::write::written_length;
use sha2::{Digest as _, Sha256};

use super::prepare::Spare;
use super::reader_resources::{Edit, GLYPH, GlyphResources, ReaderResources, TILING_PATTERN};
use super::sites::inherited_resources;

/// How many bytes one conversion writes of copies: each as it is written, and [`COPY_COST`].
///
/// The bound is on what the output grows by and not on how many copies there are: a form is small
/// far oftener than it is shared by many sets of colours.
pub(super) const MAX_COPIED_BYTES: usize = 32 << 20;

/// What a copy costs besides what the source writes for it: its place in the cross-reference, and
/// the longer numbers of what it names.
const COPY_COST: usize = 512;

/// How many objects between the pages and their forms the walk visits before it stops.
const MAX_NODES: usize = 1 << 20;

/// How many ways from one object to the next the planning of every set's copies follows together.
/// A set follows only the ways that lead to a form it is to have a copy of.
const MAX_STEPS: usize = 1 << 22;

/// How many values are read to tell the pages' colour spaces apart, each object once however many
/// values name it. The spaces of ten thousand pages, each written in its own page, are fifty
/// thousand.
const MAX_VALUES: usize = 1 << 21;

/// How many bytes of a name or a string count as one value more.
const BYTES_PER_VALUE: usize = 64;

/// How deep a colour space is resolved to be told from another. Past it a reference stands for
/// what it names, so that two spaces may count as two and never two as one.
const COLOUR_DEPTH: usize = 12;

/// An object written again for the pages of one set of colours.
#[derive(Debug, Clone)]
pub(super) struct Copy {
    /// The object it is a copy of, whose own rewrites the copy receives.
    pub(super) of: ObjectId,
    /// The set of colours it is for.
    pub(super) set: usize,
    /// Whether it is a form to be given those colours, and not an object on the way to one.
    pub(super) coloured: bool,
}

/// What every form that states no resources is coloured by, and the copies that takes.
#[derive(Debug, Default)]
pub(super) struct PageColours {
    /// The sets of default colour spaces the document's pages state, each as the first page that
    /// states it writes it: a dictionary of the entries of §8.6.5.6 and nothing else.
    sets: Vec<Dictionary>,
    /// Which set colours each form that no resource is referenced from, by the form.
    own: BTreeMap<ObjectId, usize>,
    /// The sets of the pages each tiling pattern and glyph procedure read against its page's resources
    /// is drawn on. Neither is copied for a set.
    read_on: BTreeMap<ObjectId, BTreeSet<usize>>,
    /// The forms drawn in several sets for which not every page could be given its copy.
    refused: BTreeSet<ObjectId>,
    /// Whether the pages state several sets and which draws what is not known.
    unknown: bool,
    /// The copies, by the number each is written at.
    pub(super) copies: BTreeMap<ObjectId, Copy>,
    /// For each set, the copy that stands for an object there.
    pub(super) renamed: BTreeMap<usize, BTreeMap<ObjectId, ObjectId>>,
    /// The objects of one set alone, which are changed where they are: its pages, their annotations,
    /// and what the conversion gave the forms of its pages to read their names against.
    pub(super) holders: BTreeMap<ObjectId, usize>,
}

impl PageColours {
    /// The sets the pages state, for a conversion that surveyed no content stream: which pages draw
    /// a form is then known only where every page states the same.
    pub(super) fn stated(document: &Document) -> Self {
        let mut found = Self::default();
        found.read_sets(document, &pdf_model::Pages::new(document).every());
        found.unknown = found.sets.len() > 1;
        found
    }

    /// Reads the pages, and plans the copies where several sets of colours meet in one form.
    ///
    /// `resources` is what the forms that do reference a resource are given.
    pub(super) fn of(
        document: &Document,
        survey: &Survey,
        spare: &mut Spare,
        resources: Option<&ReaderResources>,
    ) -> Self {
        let pages = pdf_model::Pages::new(document).every();
        let mut found = Self::default();
        let set_of = found.read_sets(document, &pages);
        for opened in survey.opened_streams() {
            if !opened.own_resources
                && (opened.what == GLYPH || opened.what == TILING_PATTERN)
                && let (Some(stream), Some(set)) = (opened.object, set_of.get(opened.page))
            {
                found.read_on.entry(stream).or_default().insert(*set);
            }
        }
        // A walk that stopped has not met every page that draws a form.
        found.unknown = found.sets.len() > 1 && survey.stopped_short();
        let mut torn: BTreeMap<usize, BTreeSet<ObjectId>> = BTreeMap::new();
        for (form, on) in &drawn_by(survey) {
            let mut sets = on.iter().filter_map(|page| set_of.get(*page)).copied();
            let Some(first) = sets.next() else { continue };
            found.own.insert(*form, first);
            for set in sets.filter(|set| *set != first) {
                torn.entry(set).or_default().insert(*form);
            }
        }
        if !found.unknown && !torn.is_empty() {
            found.split(document, (&pages, &set_of), &torn, spare, resources);
        }
        found
    }

    /// Whether the survey met `form` drawn and referencing no resource.
    pub(super) fn references_nothing(&self, form: ObjectId) -> bool {
        self.own.contains_key(&form)
    }

    /// The default colour spaces `form` is drawn through where the source's object stays, or `None`
    /// where one dictionary would recolour it on some page.
    ///
    /// A form no page draws is drawn through none.
    pub(super) fn colours(&self, form: ObjectId) -> Option<Dictionary> {
        if self.unknown || self.refused.contains(&form) {
            return None;
        }
        let set = match (self.own.get(&form), self.sets.as_slice()) {
            (Some(set), _) => *set,
            // One set for every page is the form's, whichever page draws it.
            (None, [_]) => 0,
            (None, _) => return Some(Dictionary::new()),
        };
        Some(self.of_set(set))
    }

    /// The default colour spaces `streams` are drawn through, the cell of a tiling pattern or every
    /// glyph procedure of one Type 3 font, or `None` where the pages that draw them state several sets,
    /// which one dictionary cannot (ADR 11610).
    pub(super) fn colours_of_all(&self, streams: &[ObjectId]) -> Option<Dictionary> {
        if self.unknown {
            return None;
        }
        let mut sets = streams
            .iter()
            .filter_map(|stream| self.read_on.get(stream))
            .flatten();
        let Some(first) = sets.next() else {
            return match self.sets.as_slice() {
                [_] => Some(self.of_set(0)),
                _ => Some(Dictionary::new()),
            };
        };
        sets.all(|set| set == first).then(|| self.of_set(*first))
    }

    /// The default colour spaces of `set`.
    pub(super) fn of_set(&self, set: usize) -> Dictionary {
        // Every set handed out is an index of the list it was found in.
        self.sets.get(set).cloned().unwrap_or_default()
    }

    /// Finds the sets of colours the pages state, and which each page states.
    fn read_sets(&mut self, document: &Document, pages: &[Option<pdf_model::Page>]) -> Vec<usize> {
        let mut told = Told::new(MAX_VALUES);
        let mut by_value: BTreeMap<Digest, usize> = BTreeMap::new();
        let mut set_of = Vec::with_capacity(pages.len());
        for page in pages {
            let stated = page.as_ref().map_or_else(Default::default, |page| {
                super::rewrite::defaults_of(document, page)
            });
            let next = self.sets.len();
            let set = *by_value
                .entry(told.dictionary(document, &stated, 0))
                .or_insert(next);
            if set == next {
                self.sets.push(stated);
            }
            set_of.push(set);
        }
        set_of
    }

    /// Plans the copies of each form of `torn` for each set it is there under.
    fn split(
        &mut self,
        document: &Document,
        (pages, set_of): (&[Option<pdf_model::Page>], &[usize]),
        torn: &BTreeMap<usize, BTreeSet<ObjectId>>,
        spare: &mut Spare,
        resources: Option<&ReaderResources>,
    ) {
        let mut ways = Ways::default();
        let mut by_set: BTreeMap<usize, Vec<ObjectId>> = BTreeMap::new();
        for (page, set) in pages.iter().zip(set_of) {
            let Some(page) = page else { continue };
            // Of every page, also of the set that keeps the source's objects: an annotation it
            // lists as well is no other set's to change.
            ways.annotations_of(document, page, *set);
            if !torn.contains_key(set) {
                continue;
            }
            let Some(id) = page.id else {
                // A page written inside its parent's `/Kids` has no object to name a copy in.
                self.refused.extend(torn.get(set).into_iter().flatten());
                continue;
            };
            by_set.entry(*set).or_default().push(id);
            ways.page(document, id, page);
        }
        ways.walk(document);
        let leading = ways.leading_to(torn.values().flatten());
        let mut steps = MAX_STEPS;
        let mut lengths: BTreeMap<ObjectId, usize> = BTreeMap::new();
        // One dictionary holds what a Type 3 font's glyphs read on every page that shows it, so a
        // form drawn through one cannot be the copy of any one page.
        let united: BTreeSet<ObjectId> = resources
            .into_iter()
            .flat_map(|resources| resources.glyph_resources.values())
            .filter_map(|given| match given {
                GlyphResources::Written(_, union) => union.get("XObject")?.as_dict(),
                GlyphResources::Object(_) => None,
            })
            .flat_map(|table| table.iter().filter_map(|(_, form)| form.as_reference()))
            .collect();
        let mut bytes = 0usize;
        for (set, forms) in torn {
            // Every key of `torn` with a page that is an object is a key here.
            let roots = by_set.get(set).map_or(&[][..], Vec::as_slice);
            let Some(between) = ways.between(&leading, roots, forms, &united, &mut steps) else {
                self.refused.extend(forms);
                continue;
            };
            // Each form's copy is given the set's colours in a dictionary of its own.
            let colours = written_length(&Object::Dictionary(self.of_set(*set)), MAX_COPIED_BYTES);
            let cost = between
                .iter()
                .map(|id| {
                    let length = *lengths
                        .entry(*id)
                        .or_insert_with(|| written_length(&document.get(*id), MAX_COPIED_BYTES));
                    let given = if forms.contains(id) { colours } else { 0 };
                    length.saturating_add(given).saturating_add(COPY_COST)
                })
                .fold(bytes, usize::saturating_add);
            if cost > MAX_COPIED_BYTES {
                self.refused.extend(forms);
                continue;
            }
            let mut renamed = BTreeMap::new();
            for of in &between {
                let Some(copy) = spare.take(document) else {
                    break;
                };
                renamed.insert(*of, copy);
            }
            if renamed.len() != between.len() {
                self.refused.extend(forms);
                continue;
            }
            bytes = cost;
            for (of, copy) in &renamed {
                self.copies.insert(
                    *copy,
                    Copy {
                        of: *of,
                        set: *set,
                        coloured: forms.contains(of),
                    },
                );
            }
            self.renamed.insert(*set, renamed);
            self.holders.extend(roots.iter().map(|page| (*page, *set)));
            self.holders.extend(
                ways.annotations
                    .iter()
                    .filter(|(_, sets)| sets.contains(set))
                    .map(|(annotation, _)| (*annotation, *set)),
            );
        }
        if let Some(resources) = resources {
            self.hold_what_forms_were_given(document, pages, set_of, resources);
        }
    }

    /// Takes in the forms that reference a resource: each was given the dictionary of the pages it
    /// is drawn on, and that dictionary's copies are the ones it is to name.
    fn hold_what_forms_were_given(
        &mut self,
        document: &Document,
        pages: &[Option<pdf_model::Page>],
        set_of: &[usize],
        resources: &ReaderResources,
    ) {
        let mut given: BTreeMap<ObjectId, usize> = BTreeMap::new();
        for (index, (page, set)) in pages.iter().zip(set_of).enumerate() {
            if !self.renamed.contains_key(set) {
                continue;
            }
            if let Some(shared) = resources.shared_by_page.get(&index) {
                given.insert(*shared, *set);
                self.holders.insert(*shared, *set);
            }
            if let Some(Object::Reference(named)) =
                page.as_ref().map(|page| resources_of(document, page))
            {
                given.insert(named, *set);
            }
        }
        for (holder, edits) in &resources.at {
            for edit in edits {
                if let Edit::Assign(Object::Reference(value)) = edit
                    && let Some(set) = given.get(value)
                {
                    self.holders.insert(*holder, *set);
                }
            }
        }
        for (copy, form) in &resources.copies {
            if let Some(set) = given.get(&form.resources) {
                self.holders.insert(*copy, *set);
            }
        }
    }
}

/// The forms that state no `/Resources` and reference none, each with the pages that draw it, in
/// the order of the pages.
fn drawn_by(survey: &Survey) -> BTreeMap<ObjectId, BTreeSet<usize>> {
    let mut drawn: BTreeMap<ObjectId, BTreeSet<usize>> = BTreeMap::new();
    let mut referencing = BTreeSet::new();
    for opened in survey.opened_streams() {
        let Some(form) = opened.object else { continue };
        if opened.own_resources || opened.what == GLYPH || opened.what == TILING_PATTERN {
            continue;
        }
        if opened.referenced {
            referencing.insert(form);
        }
        drawn.entry(form).or_default().insert(opened.page);
    }
    drawn.retain(|form, _| !referencing.contains(form));
    drawn
}

/// The resource dictionary of `page`, as the page or the node it inherits from names it.
fn resources_of(document: &Document, page: &pdf_model::Page) -> Object {
    match page.dict.get("Resources") {
        Some(stated) if document.resolve(stated).as_dict().is_some() => stated.clone(),
        _ => inherited_resources(document, &page.dict),
    }
}

/// What a value says, as short as two values can be compared by.
type Digest = [u8; 32];

/// Tells values apart by what they come to, every reference followed: two that say the same have
/// one digest. A stream is its dictionary and its stored bytes.
///
/// **An object is read once**, and what it came to stands for it wherever it is named again, so what
/// this costs is the size of what the pages' colour spaces reach and not the number of ways there.
/// Where a value cannot be followed — an object that leads back to itself, one deeper than
/// [`COLOUR_DEPTH`], anything past the budget — its own number stands for it, or for a value that
/// is no object a number no other value has: two spaces that say the same may then count as two,
/// which costs a copy, and two that differ never as one.
struct Told {
    /// The digest of each object read; `None` while it is being read.
    read: BTreeMap<ObjectId, Option<Digest>>,
    /// How many more values are read.
    left: usize,
    /// How many values the budget left unread.
    unread: u64,
}

/// The digest of one part of a value, under a letter that says what the part is of.
fn digest_of(kind: &[u8], parts: impl IntoIterator<Item = Digest>) -> Digest {
    let mut out = Sha256::new();
    out.update(kind);
    for part in parts {
        out.update(part);
    }
    out.finalize().into()
}

impl Told {
    /// With `most` values to read.
    const fn new(most: usize) -> Self {
        Self {
            read: BTreeMap::new(),
            left: most,
            unread: 0,
        }
    }

    /// Whether one more value with `bytes` bytes of text is read.
    fn charge(&mut self, bytes: usize) -> bool {
        let cost = (bytes / BYTES_PER_VALUE).saturating_add(1);
        let left = self.left.checked_sub(cost);
        self.left = left.unwrap_or(0);
        left.is_some()
    }

    /// The digest of what `value` comes to, `depth` references down.
    fn value(&mut self, document: &Document, value: &Object, depth: usize) -> Digest {
        if let Object::Reference(id) = value {
            return self.object(document, *id, depth);
        }
        let bytes = match value {
            Object::Name(name) => name.as_bytes().len(),
            Object::String(string) => string.len(),
            _ => 0,
        };
        if !self.charge(bytes) {
            self.unread = self.unread.saturating_add(1);
            return digest_of(b"unread", [text_digest(&self.unread)]);
        }
        match value {
            Object::Array(items) => {
                let items: Vec<Digest> = items
                    .iter()
                    .map(|item| self.value(document, item, depth))
                    .collect();
                digest_of(b"array", items)
            }
            Object::Dictionary(dict) => self.dictionary(document, dict, depth),
            Object::Stream(stream) => {
                let stated = self.dictionary(document, &stream.dict, depth);
                digest_of(b"stream", [stated, Sha256::digest(&stream.data).into()])
            }
            other => text_digest(other),
        }
    }

    /// The digest of what a dictionary's entries come to.
    fn dictionary(&mut self, document: &Document, dict: &Dictionary, depth: usize) -> Digest {
        let mut parts = Vec::new();
        for (key, value) in dict.iter() {
            parts.push(text_digest(key));
            parts.push(self.value(document, value, depth));
        }
        digest_of(b"dictionary", parts)
    }

    /// The digest of what the object `id` comes to, read where it is met first.
    fn object(&mut self, document: &Document, id: ObjectId, depth: usize) -> Digest {
        match self.read.get(&id).copied() {
            Some(Some(digest)) => return digest,
            Some(None) => return own_number(id),
            None if depth >= COLOUR_DEPTH || !self.charge(0) => return own_number(id),
            None => {}
        }
        self.read.insert(id, None);
        let digest = self.value(document, &document.get(id), depth.saturating_add(1));
        self.read.insert(id, Some(digest));
        digest
    }
}

/// The digest that stands for the object `id` where what it says is not followed.
fn own_number(id: ObjectId) -> Digest {
    digest_of(b"object", [text_digest(&(id.number, id.generation))])
}

/// The digest of a value that holds no other, as it is written for a reader of this program.
fn text_digest(value: &impl std::fmt::Debug) -> Digest {
    Sha256::digest(format!("{value:?}")).into()
}

/// What an object on the way from a page to a form is, which says where in it the way goes on.
#[derive(Debug, Clone, Copy)]
enum Kind {
    /// A resource dictionary (§7.8.3).
    Resources,
    /// A table of forms, patterns or glyph procedures by name.
    Streams,
    /// A content stream's dictionary.
    Stream,
    /// A table of graphics states by name.
    States,
    /// A graphics state parameter dictionary (§8.4.5).
    State,
    /// A soft-mask dictionary (§11.6.5.1).
    Mask,
    /// A table of fonts by name.
    Fonts,
    /// A font: only §9.6.4's Type 3 leads further.
    Font,
    /// A graphics state's `/Font`, whose first element is the font.
    SizedFont,
    /// A page's `/Annots`.
    Annotations,
    /// An annotation (§12.5.2).
    Annotation,
    /// An appearance dictionary (§12.5.5).
    Appearances,
    /// One of its entries: a stream, or a table of them by state.
    Appearance,
}

/// The ways from pages to the content streams they draw, as which object names which.
#[derive(Debug, Default)]
struct Ways {
    /// The objects that name each.
    up: BTreeMap<ObjectId, BTreeSet<ObjectId>>,
    /// The pages the walk began at.
    pages: BTreeSet<ObjectId>,
    /// The annotations met, each with the sets of colours of the pages that list it.
    annotations: BTreeMap<ObjectId, BTreeSet<usize>>,
    /// What is still to be looked into.
    queue: VecDeque<(ObjectId, Kind)>,
    /// What was.
    seen: BTreeSet<ObjectId>,
    /// Whether [`MAX_NODES`] stopped the walk.
    cut: bool,
}

impl Ways {
    /// Begins at the page `id`.
    fn page(&mut self, document: &Document, id: ObjectId, page: &pdf_model::Page) {
        self.pages.insert(id);
        self.meet(&resources_of(document, page), Kind::Resources, id);
        if let Some(listed) = page.dict.get("Annots") {
            self.meet(listed, Kind::Annotations, id);
        }
    }

    /// Notes the annotations `page`, of `set`, lists.
    fn annotations_of(&mut self, document: &Document, page: &pdf_model::Page, set: usize) {
        let listed = page
            .dict
            .get("Annots")
            .map(|listed| document.resolve(listed));
        if let Some(items) = listed.as_ref().and_then(Object::as_array) {
            for annotation in items.iter().filter_map(Object::as_reference) {
                self.annotations.entry(annotation).or_default().insert(set);
            }
        }
    }

    /// The ways that lead to one of `forms`, as the objects each object names on them. What a page
    /// draws besides is most of what it names, and no set's copies need it looked at again.
    fn leading_to<'a>(
        &self,
        forms: impl Iterator<Item = &'a ObjectId>,
    ) -> BTreeMap<ObjectId, Vec<ObjectId>> {
        let mut leading: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
        let mut met: BTreeSet<ObjectId> = BTreeSet::new();
        let mut pending: Vec<ObjectId> = forms.copied().collect();
        while let Some(id) = pending.pop() {
            if !met.insert(id) {
                continue;
            }
            for above in self.up.get(&id).into_iter().flatten() {
                leading.entry(*above).or_default().push(id);
                pending.push(*above);
            }
        }
        leading
    }

    /// Looks into everything queued.
    fn walk(&mut self, document: &Document) {
        while let Some((id, kind)) = self.queue.pop_front() {
            if self.seen.len() > MAX_NODES {
                self.cut = true;
                return;
            }
            self.inside(&document.get(id), kind, id);
        }
    }

    /// `value`, a `kind` that `at` holds.
    fn meet(&mut self, value: &Object, kind: Kind, at: ObjectId) {
        let Object::Reference(id) = value else {
            self.inside(value, kind, at);
            return;
        };
        self.up.entry(*id).or_default().insert(at);
        if self.seen.insert(*id) {
            self.queue.push_back((*id, kind));
        }
    }

    /// Every way onwards from `value`, a `kind` written in the object `at`.
    fn inside(&mut self, value: &Object, kind: Kind, at: ObjectId) {
        let dict = match (value, kind) {
            (Object::Array(items), Kind::Annotations) => {
                for item in items.iter() {
                    self.meet(item, Kind::Annotation, at);
                }
                return;
            }
            (Object::Array(items), Kind::SizedFont) => {
                if let Some(font) = items.first() {
                    self.meet(font, Kind::Font, at);
                }
                return;
            }
            (Object::Stream(stream), _) => &stream.dict,
            (Object::Dictionary(dict), _) => dict,
            _ => return,
        };
        let entries: &[(&str, Kind)] = match kind {
            Kind::Streams | Kind::States | Kind::Fonts => {
                let each = match kind {
                    Kind::Streams => Kind::Stream,
                    Kind::States => Kind::State,
                    _ => Kind::Font,
                };
                for (_, entry) in dict.iter() {
                    self.meet(entry, each, at);
                }
                return;
            }
            Kind::Appearance if value.as_stream().is_none() => {
                for (_, state) in dict.iter() {
                    self.meet(state, Kind::Stream, at);
                }
                return;
            }
            Kind::Resources => &[
                ("XObject", Kind::Streams),
                ("Pattern", Kind::Streams),
                ("ExtGState", Kind::States),
                ("Font", Kind::Fonts),
            ],
            Kind::Stream | Kind::Appearance => &[("Resources", Kind::Resources)],
            Kind::State => &[("SMask", Kind::Mask), ("Font", Kind::SizedFont)],
            Kind::Mask => &[("G", Kind::Stream)],
            Kind::Font => &[("Resources", Kind::Resources), ("CharProcs", Kind::Streams)],
            Kind::Annotation => &[("AP", Kind::Appearances)],
            Kind::Appearances => &[
                ("N", Kind::Appearance),
                ("R", Kind::Appearance),
                ("D", Kind::Appearance),
            ],
            Kind::Annotations | Kind::SizedFont => &[],
        };
        for (key, onwards) in entries {
            if let Some(entry) = dict.get(key) {
                self.meet(entry, *onwards, at);
            }
        }
    }

    /// `forms` and every object between them and the pages `roots`, to be copied for those pages, or
    /// `None` where a copy would not be what every one of those pages reaches.
    ///
    /// A page and an annotation are written once and are no copies: the way ends at them.
    ///
    /// `leading` is [`Self::leading_to`] of every set's forms, and `steps` is what is left of
    /// [`MAX_STEPS`] for all the sets together.
    fn between(
        &self,
        leading: &BTreeMap<ObjectId, Vec<ObjectId>>,
        roots: &[ObjectId],
        forms: &BTreeSet<ObjectId>,
        united: &BTreeSet<ObjectId>,
        steps: &mut usize,
    ) -> Option<BTreeSet<ObjectId>> {
        if self.cut || !forms.is_disjoint(united) {
            return None;
        }
        let mut reached: BTreeSet<ObjectId> = BTreeSet::new();
        let mut pending: Vec<ObjectId> = roots.to_vec();
        while let Some(id) = pending.pop() {
            if reached.insert(id) {
                let onwards = leading.get(&id).map_or(&[][..], Vec::as_slice);
                *steps = steps.checked_sub(onwards.len().saturating_add(1))?;
                pending.extend(onwards);
            }
        }
        if !forms.is_subset(&reached) {
            return None;
        }
        let mut between: BTreeSet<ObjectId> = BTreeSet::new();
        let mut pending: Vec<ObjectId> = forms.iter().copied().collect();
        while let Some(id) = pending.pop() {
            if self.pages.contains(&id) || !reached.contains(&id) {
                continue;
            }
            if let Some(sets) = self.annotations.get(&id) {
                // An annotation two sets of pages list is one object with one appearance.
                if sets.len() > 1 {
                    return None;
                }
                continue;
            }
            if between.insert(id) {
                let above = self.up.get(&id);
                *steps = steps
                    .checked_sub(above.map_or(0, BTreeSet::len))?
                    .checked_sub(1)?;
                pending.extend(above.into_iter().flatten());
            }
        }
        Some(between)
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use pdf_syntax::Limits;

    use super::*;

    /// A document of `objects`, numbered from 1, the first its catalog.
    fn document(objects: &[String]) -> Document {
        let mut out = "%PDF-1.7\n".to_owned();
        let size = objects.len().saturating_add(1);
        let mut table = format!("xref\n0 {size}\n0000000000 65535 f \n");
        for (index, object) in objects.iter().enumerate() {
            let _ = writeln!(table, "{:010} 00000 n ", out.len());
            let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index.saturating_add(1));
        }
        let at = out.len();
        let _ = write!(
            out,
            "{table}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
        );
        Document::open_with_limits(out.into_bytes(), Limits::DEFAULT).expect("it opens")
    }

    /// A catalog and `spaces` from object 2, for the reading of values alone.
    fn holding(spaces: &[&str]) -> Document {
        let mut objects = vec!["<< /Type /Catalog >>".to_owned()];
        objects.extend(spaces.iter().map(|space| (*space).to_owned()));
        document(&objects)
    }

    /// What object `number` comes to, and how many values were read for it.
    fn read(document: &Document, number: u32) -> (Digest, usize) {
        let mut told = Told::new(MAX_VALUES);
        let named = Object::Reference(ObjectId::new(number, 0));
        let digest = told.value(document, &named, 0);
        (digest, MAX_VALUES.saturating_sub(told.left))
    }

    /// 3436-C01. Eleven arrays of ten references to the next have ten thousand million ways to the
    /// last, and are read as the eleven arrays they are.
    #[test]
    fn a_nest_of_many_ways_is_read_once_for_each_object() {
        let mut nest: Vec<String> = (3..14)
            .map(|next| format!("[{}]", format!("{next} 0 R ").repeat(10)))
            .collect();
        nest.push("/DeviceRGB".to_owned());
        let nest: Vec<&str> = nest.iter().map(String::as_str).collect();
        let (_, values) = read(&holding(&nest), 2);
        assert!(
            values <= 24,
            "{values}: an array and its object, twelve times"
        );
    }

    /// The same of a stream that names itself ten times, and of a space that leads to itself: each
    /// ends, and another space that says the same as neither is not taken for it.
    #[test]
    fn a_space_that_leads_to_itself_ends() {
        let itself = format!(
            "<< /N 3 /Many [{}] /Length 3 >>\nstream\nabc\nendstream",
            "3 0 R ".repeat(10)
        );
        let held = holding(&["[/ICCBased 3 0 R]", &itself, "[/DeviceN [/A] 4 0 R]"]);
        let (profile, values) = read(&held, 2);
        assert!(values <= 12, "{values}");
        let (tint, values) = read(&held, 4);
        assert!(values <= 8, "{values}");
        assert_ne!(profile, tint);
    }

    /// Two spaces are alike by what they say and not by the objects they say it in, and past the
    /// budget none is alike another: that costs a copy, and the reverse would recolour a page.
    #[test]
    fn spaces_are_told_apart_by_what_they_say() {
        let held = holding(&[
            "[/CalRGB << /Gamma [1 1 1] >>]",
            "[/CalRGB 4 0 R]",
            "<< /Gamma 5 0 R >>",
            "[1 1 1]",
            "[/CalRGB << /Gamma [1 1 2] >>]",
        ]);
        assert_eq!(read(&held, 2).0, read(&held, 3).0);
        assert_ne!(read(&held, 2).0, read(&held, 6).0);
        let mut spent = Told::new(0);
        let space = held.get(ObjectId::new(2, 0));
        assert_ne!(spent.value(&held, &space, 0), spent.value(&held, &space, 0));
    }

    /// 3436-C03. Each of `pages` pages states colours of its own and shares one table of `names`
    /// names, one of them the form it draws: every set's copy holds the table again.
    fn pages_sharing_a_table(pages: usize, names: usize) -> Document {
        let page = |index: usize| index.saturating_add(6);
        let mut kids = String::new();
        for index in 0..pages {
            let _ = write!(kids, "{} 0 R ", page(index));
        }
        let mut table = "<< /F 5 0 R".to_owned();
        for name in 0..names {
            let _ = write!(table, " /N{name} 5 0 R");
        }
        table.push_str(" >>");
        let form = "0 0 1 rg 0 0 9 9 re f";
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>"),
            "<< /Length 5 >>\nstream\n/F Do\nendstream".to_owned(),
            table,
            format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length {} >>\n\
                 stream\n{form}\nendstream",
                form.len()
            ),
        ];
        for index in 0..pages {
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] /Contents 3 0 R \
                 /Resources << /XObject 4 0 R /ColorSpace << /DefaultRGB [/CalRGB << \
                 /WhitePoint [0.9505 1 1.089] /Gamma [1 1 1.{index:05}] >>] >> >> >>"
            ));
        }
        document(&objects)
    }

    /// The bytes the copies hold as they are written.
    fn written(document: &Document, found: &PageColours) -> usize {
        found
            .copies
            .values()
            .map(|copy| written_length(&document.get(copy.of), usize::MAX))
            .sum()
    }

    #[test]
    fn copies_of_a_large_table_are_counted_as_large() {
        let held = pages_sharing_a_table(120, 40_000);
        let survey = Survey::of(&held);
        let found = PageColours::of(&held, &survey, &mut Spare::of(&held), None);
        assert!(!found.copies.is_empty(), "the first sets have their copies");
        let bytes = written(&held, &found);
        assert!(bytes <= MAX_COPIED_BYTES, "{bytes}");
        assert!(
            found.colours(ObjectId::new(5, 0)).is_none(),
            "a form some page has no copy of is refused"
        );
        let small = pages_sharing_a_table(120, 40);
        let survey = Survey::of(&small);
        let found = PageColours::of(&small, &survey, &mut Spare::of(&small), None);
        assert_eq!(
            found.copies.len(),
            238,
            "a table and a form for all but one"
        );
        assert!(found.colours(ObjectId::new(5, 0)).is_some());
    }
}
