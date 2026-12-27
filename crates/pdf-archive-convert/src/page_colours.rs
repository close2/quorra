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
use std::fmt::Write as _;

use pdf_archive::survey::Survey;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};
use sha2::{Digest as _, Sha256};

use super::prepare::Spare;
use super::reader_resources::{Edit, GLYPH, GlyphResources, ReaderResources, TILING_PATTERN};
use super::sites::inherited_resources;

/// How many bytes one conversion writes of copies: their stored streams, and [`COPY_COST`] each.
///
/// The bound is on what the output grows by and not on how many copies there are: a form is small
/// far oftener than it is shared by many sets of colours.
const MAX_COPIED_BYTES: usize = 32 << 20;

/// What a copy costs besides its stream: its dictionary and its place in the cross-reference.
const COPY_COST: usize = 512;

/// How many objects between the pages and their forms the walk visits before it stops.
const MAX_NODES: usize = 1 << 20;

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

    /// The default colour spaces of `set`.
    pub(super) fn of_set(&self, set: usize) -> Dictionary {
        // Every set handed out is an index of the list it was found in.
        self.sets.get(set).cloned().unwrap_or_default()
    }

    /// Finds the sets of colours the pages state, and which each page states.
    fn read_sets(&mut self, document: &Document, pages: &[Option<pdf_model::Page>]) -> Vec<usize> {
        let mut by_text: BTreeMap<String, usize> = BTreeMap::new();
        let mut by_value: BTreeMap<String, usize> = BTreeMap::new();
        let mut set_of = Vec::with_capacity(pages.len());
        for page in pages {
            let stated = page.as_ref().map_or_else(Default::default, |page| {
                super::rewrite::defaults_of(document, page)
            });
            // As written first, so that a profile a thousand pages name is digested once.
            let text = format!("{stated:?}");
            let set = if let Some(set) = by_text.get(&text) {
                *set
            } else {
                let mut value = String::new();
                resolved(document, &Object::Dictionary(stated.clone()), 0, &mut value);
                let next = self.sets.len();
                let set = *by_value.entry(value).or_insert(next);
                if set == next {
                    self.sets.push(stated);
                }
                by_text.insert(text, set);
                set
            };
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
            if !torn.contains_key(set) {
                continue;
            }
            let Some(page) = page else { continue };
            let Some(id) = page.id else {
                // A page written inside its parent's `/Kids` has no object to name a copy in.
                self.refused.extend(torn.get(set).into_iter().flatten());
                continue;
            };
            by_set.entry(*set).or_default().push(id);
            ways.page(document, id, page, *set);
        }
        ways.walk(document);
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
            let Some(between) = ways.between(roots, forms, &united) else {
                self.refused.extend(forms);
                continue;
            };
            let cost = between
                .iter()
                .map(|id| match document.get(*id) {
                    Object::Stream(stream) => stream.data.len().saturating_add(COPY_COST),
                    _ => COPY_COST,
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

/// Writes what `value` comes to, every reference followed, so that two values that say the same are
/// the same text. A stream is its dictionary and the digest of its stored bytes.
fn resolved(document: &Document, value: &Object, depth: usize, out: &mut String) {
    // Writing to a string does not fail.
    let _ = match value {
        Object::Reference(id) if depth < COLOUR_DEPTH => {
            resolved(document, &document.get(*id), depth.saturating_add(1), out);
            Ok(())
        }
        Object::Array(items) => {
            out.push('[');
            for item in items.iter() {
                resolved(document, item, depth, out);
                out.push(' ');
            }
            out.push(']');
            Ok(())
        }
        Object::Dictionary(dict) => {
            resolved_dictionary(document, dict, depth, out);
            Ok(())
        }
        Object::Stream(stream) => {
            resolved_dictionary(document, &stream.dict, depth, out);
            write!(out, "{:x?}", Sha256::digest(&stream.data))
        }
        other => write!(out, "{other:?}"),
    };
}

/// [`resolved`] of a dictionary's entries.
fn resolved_dictionary(document: &Document, dict: &Dictionary, depth: usize, out: &mut String) {
    out.push('<');
    for (key, value) in dict.iter() {
        // Writing to a string does not fail.
        let _ = write!(out, "{key:?} ");
        resolved(document, value, depth, out);
        out.push(' ');
    }
    out.push('>');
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
    /// The objects each object names on the way.
    down: BTreeMap<ObjectId, BTreeSet<ObjectId>>,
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
    /// Begins at the page `id`, of `set`.
    fn page(&mut self, document: &Document, id: ObjectId, page: &pdf_model::Page, set: usize) {
        self.pages.insert(id);
        self.meet(&resources_of(document, page), Kind::Resources, id);
        let Some(listed) = page.dict.get("Annots") else {
            return;
        };
        self.meet(listed, Kind::Annotations, id);
        if let Some(items) = document.resolve(listed).as_array() {
            for annotation in items.iter().filter_map(Object::as_reference) {
                self.annotations.entry(annotation).or_default().insert(set);
            }
        }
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
        self.down.entry(at).or_default().insert(*id);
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
    fn between(
        &self,
        roots: &[ObjectId],
        forms: &BTreeSet<ObjectId>,
        united: &BTreeSet<ObjectId>,
    ) -> Option<BTreeSet<ObjectId>> {
        if self.cut || !forms.is_disjoint(united) {
            return None;
        }
        let mut reached: BTreeSet<ObjectId> = BTreeSet::new();
        let mut pending: Vec<ObjectId> = roots.to_vec();
        while let Some(id) = pending.pop() {
            if reached.insert(id) {
                pending.extend(self.down.get(&id).into_iter().flatten());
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
                pending.extend(self.up.get(&id).into_iter().flatten());
            }
        }
        Some(between)
    }
}
