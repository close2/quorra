//! A template page of a second file made objects of this document, with its annotations and the
//! fields they belong to (ISO 32000-2 §12.7.8.3.3, Table 253's `/F`; ADR 10082).
//!
//! What comes out is a [`Supplement`]: the objects §7.5.6's update will write, under the numbers it
//! will write them under, which the document is read with from now on. So a field that came with
//! the page is a field of this document to everything that reads one, and the save writes what is
//! already there.
//!
//! **An identity of the other file never crosses.** A reference is either to an object that was
//! copied, and becomes a reference to the copy, or it is to something that did not come — another
//! page, a structure element, a field with no widget here — and becomes the null object, and is
//! said. §7.3.7 makes an entry whose value is null the same as an absent one, so an entry that
//! named such a thing is left out.
//!
//! **Two scopes.** What draws — streams, resources, fonts — is copied once for the whole supply,
//! whichever pages name it. An annotation, a field and what they state is copied for each page the
//! template is added as, because Table 166's `/P` names one page and a field's `/Kids` its own
//! widgets.
//!
//! **What the other file states is not trusted**: every object and every element is charged to one
//! allowance ([`Copies`]) before it is copied, a direct structure is followed no deeper than any
//! other entry that crosses, and objects are copied from a list rather than by recursion, so a
//! chain of references costs its length and no stack. What a save will write for each object is
//! charged as the object is filed ([`Supplying::keep`]): a string or a name stated by reference is
//! written out in every place that names it, though the places share its bytes here (ADR 10226). A
//! template that does not fit is refused whole, and takes what it had copied with it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Stream, Supplement};

use super::{carry_own_geometry, supplied_content};
use crate::forms_data::{Copies, MAX_CARRY_DEPTH};
use crate::variable_text::{Resolution, SubsetNames, resolve_font};
use crate::view::ServedTemplate;
use crate::view::writing::template_widgets::{
    Carried, Chains, Placed, chain_of, is_field, is_widget, name_roots, partial_name, root_names,
};

/// What one object costs beside its elements: the entry it takes in the tables that hold it.
///
/// A choice, and what makes the allowance a bound on the number of objects as well as on their
/// size: some sixty thousand, where a form of a thousand fields brings a few thousand.
const OBJECT_COST: usize = 1024;

/// A form resource by its category and name, as Table 34 files it.
type ResourceName = (&'static str, Name);

/// The pages of one second file being made objects of this document.
pub(super) struct Supplying<'a> {
    source: &'a Document,
    target: &'a Document,
    /// The number the next object takes.
    next: u32,
    objects: BTreeMap<ObjectId, Object>,
    /// Each object of the second file that every page shares, and its copy.
    shared: BTreeMap<ObjectId, ObjectId>,
    /// Objects given a number and not yet copied, with whether the copy is a shared one.
    pending: Vec<(ObjectId, ObjectId, bool)>,
    /// Each page without its annotations, by the page of the second file.
    pages: BTreeMap<ObjectId, Dictionary>,
    /// The pages already refused, so that naming one again costs a lookup.
    refused: BTreeSet<ObjectId>,
    copies: Copies,
    subsets: SubsetNames,
    source_form: Dictionary,
    /// Each category of either form's `/DR` that a `/DA` has named, read once.
    source_resources: BTreeMap<&'static str, Dictionary>,
    target_resources: BTreeMap<&'static str, Dictionary>,
    target_form: Option<Dictionary>,
    /// What the brought default appearances add to this form's `/DR`, each a reference.
    resources: BTreeMap<ResourceName, ObjectId>,
    /// The name each resource a brought `/DA` states goes by here, with [`Self::next`] when it
    /// was decided, so that a template taken back takes the decision with it.
    renamed: BTreeMap<ResourceName, (Name, u32)>,
    root_names: Carried,
    roots: Vec<ObjectId>,
    order: Vec<ObjectId>,
    needs_appearances: bool,
    placed: bool,
}

/// One template placed as a page.
pub(super) struct PlacedPage {
    /// The page, an object of this document once the supply stands.
    pub(super) id: ObjectId,
    /// Each annotation and field that came, by the object of the second file it is a copy of.
    pub(super) copies: BTreeMap<ObjectId, ObjectId>,
    /// What the page came without, one clause each.
    pub(super) without: BTreeSet<&'static str>,
}

/// What one page's annotations are copied with.
#[derive(Default)]
struct Placement {
    /// The page in the second file.
    page: Option<ObjectId>,
    /// Each object of the second file copied for this page alone, and its copy.
    own: BTreeMap<ObjectId, ObjectId>,
    /// The root-level name of each brought field, and what it is called here.
    names: BTreeMap<String, String>,
    without: BTreeSet<&'static str>,
}

/// A dictionary of the page being placed: an annotation, a field, or both merged.
struct Node {
    dict: Dictionary,
    id: ObjectId,
    on_page: bool,
    /// Whether it is the top of a field hierarchy.
    root: bool,
    signature: bool,
    renamed: Option<String>,
}

fn name(bytes: &str) -> Name {
    Name::new(bytes.as_bytes())
}

fn says(document: &Document, dict: &Dictionary, key: &str, value: &str) -> bool {
    document
        .get_key(dict, key)
        .as_name()
        .is_some_and(|stated| stated.as_bytes() == value.as_bytes())
}

impl<'a> Supplying<'a> {
    /// A supply of pages of `source` into `target`, whose new objects are numbered from `next`
    /// and may hold what is left of `copies`.
    pub(super) fn new(
        source: &'a Document,
        target: &'a Document,
        next: u32,
        copies: Copies,
    ) -> Self {
        Self {
            source,
            target,
            next,
            objects: BTreeMap::new(),
            shared: BTreeMap::new(),
            pending: Vec::new(),
            pages: BTreeMap::new(),
            refused: BTreeSet::new(),
            copies,
            subsets: SubsetNames::default(),
            // not a repair: a file with no form brings no default for its widgets.
            source_form: crate::appearance::interactive_form(source).unwrap_or_default(),
            target_form: crate::appearance::interactive_form(target),
            source_resources: BTreeMap::new(),
            target_resources: BTreeMap::new(),
            resources: BTreeMap::new(),
            renamed: BTreeMap::new(),
            root_names: Carried::of(target),
            roots: Vec::new(),
            order: Vec::new(),
            needs_appearances: false,
            placed: false,
        }
    }

    /// Page `id` of the second file, which `template` describes, as page `index` of this document;
    /// `None` where it cannot be copied whole, and then nothing of it stays.
    pub(super) fn place(
        &mut self,
        pages: &crate::page::Pages<'_>,
        template: &ServedTemplate,
        index: usize,
    ) -> Option<PlacedPage> {
        let id = template.page;
        if self.refused.contains(&id) {
            return None;
        }
        let mark = self.next;
        let (roots, order) = (self.roots.len(), self.order.len());
        let placed = self.try_place(pages, template, index);
        if placed.is_some() {
            self.placed = true;
            return placed;
        }
        self.refused.insert(id);
        self.pages.remove(&id);
        self.pending.clear();
        self.objects.retain(|id, _| id.number < mark);
        self.shared.retain(|_, copy| copy.number < mark);
        self.resources.retain(|_, copy| copy.number < mark);
        self.renamed.retain(|_, (_, decided)| *decided < mark);
        self.roots.truncate(roots);
        self.order.truncate(order);
        None
    }

    fn try_place(
        &mut self,
        pages: &crate::page::Pages<'_>,
        template: &ServedTemplate,
        index: usize,
    ) -> Option<PlacedPage> {
        let source = self.source;
        let id = template.page;
        let object = source.value_of(id);
        let stated = object.as_dict()?;
        let mut page = self.page(pages, id, stated)?;
        let new = self.allocate()?;
        let mut placement = Placement {
            page: Some(id),
            own: BTreeMap::from([(id, new)]),
            ..Placement::default()
        };
        if stated.get("AA").is_some() {
            placement
                .without
                .insert("the page's own additional actions");
        }
        let (nodes, listed) = self.nodes(template, index, stated, &mut placement)?;
        // What this page brings, before the objects its annotations name join the same map.
        let copies = placement.own.clone();
        for node in nodes {
            let id = node.id;
            let dict = self.node(node, &mut placement)?;
            self.keep(id, Object::Dictionary(dict))?;
        }
        self.drain(&mut placement)?;
        if !listed.is_empty() {
            page.insert(name("Annots"), Object::Array(listed.into()));
        }
        self.keep(new, Object::Dictionary(page))?;
        let order = source.get_key(&self.source_form, "CO");
        // not a repair: a form with no `/CO` calculates nothing (Table 224).
        let order = order.as_array().unwrap_or_default();
        self.charge_items(order.len())?;
        self.order.extend(
            order
                .iter()
                .filter_map(Object::as_reference)
                .filter_map(|field| copies.get(&field)),
        );
        Some(PlacedPage {
            id: new,
            copies,
            without: placement.without,
        })
    }

    /// The annotations of the page and the fields above its widgets, each with the number its copy
    /// takes, and the new page's `/Annots`.
    fn nodes(
        &mut self,
        template: &ServedTemplate,
        index: usize,
        page: &Dictionary,
        placement: &mut Placement,
    ) -> Option<(Vec<Node>, Vec<Object>)> {
        let source = self.source;
        let annotations = crate::annotation::page_annots(source, page);
        let mut listed = Vec::new();
        let mut on_page = BTreeSet::new();
        let mut originals = Vec::new();
        let mut direct = Vec::new();
        let mut roots: Vec<(ObjectId, Option<&ServedTemplate>)> = Vec::new();
        let mut chains = Chains::default();
        let mut signatures: BTreeMap<ObjectId, bool> = BTreeMap::new();
        // not a repair: a page with no `/Annots` lists nothing (Table 31).
        let annotations = annotations.as_array().unwrap_or_default();
        self.charge_items(annotations.len())?;
        for annotation in annotations {
            let id = match annotation {
                Object::Reference(id) => *id,
                Object::Dictionary(dict) => {
                    let new = self.allocate()?;
                    listed.push(Object::Reference(new));
                    direct.push((dict.clone(), new));
                    continue;
                }
                _ => continue,
            };
            if source.value_of(id).as_dict().is_none() || !on_page.insert(id) {
                continue;
            }
            listed.push(Object::Reference(self.own(
                id,
                placement,
                &mut originals,
            )?));
            if !is_widget(source, id) {
                continue;
            }
            let chain = chain_of(source, id);
            for field in &chain {
                self.own(*field, placement, &mut originals)?;
            }
            // The chain is kept, and many widgets may share one long one.
            self.charge_items(chain.len())?;
            note_signatures(source, id, &chain, &mut signatures);
            if let Some(root) = chains.file(id, chain) {
                roots.push((root, Some(template)));
            }
        }
        let page_at = Placed {
            id: ObjectId::new(0, 0),
            index,
            served: std::slice::from_ref(template),
        };
        // Each renamed root is given the template's name in front of its own.
        self.copies
            .hold(source, roots.len().saturating_mul(template.name.len()))?;
        let mut renamed = name_roots(source, &page_at, &roots, &chains, &mut self.root_names);
        for (root, _) in &roots {
            let partial = partial_name(source, *root);
            for top in root_names(source, *root, partial.as_ref(), &chains) {
                let here = match (renamed.get(root), &partial) {
                    (None, _) => top.clone(),
                    (Some(fresh), Some(_)) => fresh.clone(),
                    // The root had no name of its own, so its new one stands before what did.
                    (Some(fresh), None) => format!("{fresh}.{top}"),
                };
                placement.names.insert(top, here);
            }
        }
        let fields: BTreeSet<ObjectId> = roots
            .iter()
            .map(|(root, _)| *root)
            .filter(|root| is_field(source, *root, &chains))
            .collect();
        let mut nodes = Vec::with_capacity(originals.len().saturating_add(direct.len()));
        for id in originals {
            let new = *placement.own.get(&id)?;
            if fields.contains(&id) {
                self.roots.push(new);
            }
            nodes.push(Node {
                dict: source.value_of(id).as_dict()?.clone(),
                id: new,
                on_page: on_page.contains(&id),
                root: fields.contains(&id),
                // not a repair: a dictionary that is no signature field's carries neither mark.
                signature: signatures.get(&id).copied().unwrap_or_default(),
                renamed: renamed.remove(&id),
            });
        }
        nodes.extend(direct.into_iter().map(|(dict, id)| Node {
            signature: says(source, &dict, "FT", "Sig"),
            dict,
            id,
            on_page: true,
            root: false,
            renamed: None,
        }));
        Some((nodes, listed))
    }

    /// The number the copy of `id` takes on this page, given now where it had none.
    fn own(
        &mut self,
        id: ObjectId,
        placement: &mut Placement,
        originals: &mut Vec<ObjectId>,
    ) -> Option<ObjectId> {
        if let Some(new) = placement.own.get(&id) {
            return Some(*new);
        }
        // Its name is decoded, and any number of fields may state one string.
        if let Some(Object::String(name)) = self
            .source
            .value_of(id)
            .as_dict()
            .map(|dict| self.source.get_key(dict, "T"))
        {
            self.copies.hold(self.source, name.len())?;
        }
        let new = self.allocate()?;
        placement.own.insert(id, new);
        originals.push(id);
        Some(new)
    }

    /// One annotation or field as an object of this document.
    fn node(&mut self, node: Node, placement: &mut Placement) -> Option<Dictionary> {
        let source = self.source;
        let mut out = Dictionary::new();
        self.charge_entries(&node.dict)?;
        for (key, value) in node.dict.iter() {
            let copied = match key.as_bytes() {
                // Table 166's `/P` is the new page, stated below.
                b"P" if node.on_page => continue,
                b"StructParent" => {
                    placement
                        .without
                        .insert("its annotations' places in that file's structure");
                    continue;
                }
                // A signature signs the bytes of the file it is in (§12.8.1).
                b"V" if node.signature => {
                    placement
                        .without
                        .insert("the signature of a signed field, which signs that file's bytes");
                    continue;
                }
                b"Parent" => match value.as_reference().and_then(|id| placement.own.get(&id)) {
                    Some(parent) => Object::Reference(*parent),
                    None => continue,
                },
                // §12.7.4.1's kids, those that are on this page.
                b"Kids" => Object::Array(
                    source
                        .resolve(value)
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Object::as_reference)
                        .filter_map(|kid| placement.own.get(&kid))
                        .map(|kid| Object::Reference(*kid))
                        .collect(),
                ),
                b"Dest" => {
                    if !self.goes_to_the_page(value, placement) {
                        placement.without.insert(ELSEWHERE);
                        continue;
                    }
                    self.copy(value, placement, false, 0)?
                }
                b"DA" => match source.resolve(value) {
                    Object::String(stated) => {
                        Object::String(self.default_appearance(&stated, placement)?.into())
                    }
                    other => other,
                },
                b"AP" | b"MK" => self.copy(value, placement, true, 0)?,
                _ => self.copy(value, placement, false, 0)?,
            };
            if !copied.is_null() {
                out.insert(key.clone(), copied);
            }
        }
        if node.on_page {
            let page = placement.page.and_then(|page| placement.own.get(&page))?;
            out.insert(name("P"), Object::Reference(*page));
            self.needs_appearances |= says(source, &node.dict, "Subtype", "Widget")
                && source.get_key(&self.source_form, "NeedAppearances") == Object::Boolean(true);
        }
        if let Some(renamed) = node.renamed {
            out.insert(
                name("T"),
                Object::String(pdf_syntax::text_string::encode_text_string(&renamed).into()),
            );
        }
        if node.root {
            self.state_form_defaults(&mut out, placement)?;
        }
        Some(out)
    }

    /// Table 224's `/DA` and `/Q`, which a field inherits from its *form*, stated on the top of a
    /// hierarchy that leaves that form.
    fn state_form_defaults(
        &mut self,
        root: &mut Dictionary,
        placement: &mut Placement,
    ) -> Option<()> {
        if root.get("DA").is_none()
            && let Object::String(stated) = self.source.get_key(&self.source_form, "DA")
        {
            let stated = self.default_appearance(&stated, placement)?;
            root.insert(name("DA"), Object::String(stated.into()));
        }
        // not a repair: Table 224's `/Q` defaults to 0, left-justified.
        let theirs = self.source.integer_key(&self.source_form, "Q").unwrap_or(0);
        let ours = self
            .target_form
            .as_ref()
            .and_then(|form| self.target.integer_key(form, "Q"))
            .unwrap_or(0);
        if root.get("Q").is_none() && theirs != ours {
            root.insert(name("Q"), Object::Integer(theirs));
        }
        Some(())
    }

    /// A brought `/DA` naming its resources as this document's form does (§12.7.4.3: the font is
    /// "a resource name in the Font resource dictionary" of the form's `/DR`).
    fn default_appearance(&mut self, stated: &[u8], placement: &mut Placement) -> Option<Vec<u8>> {
        self.copies.hold(self.source, stated.len())?;
        let mut whole = true;
        let renamed = crate::variable_text::with_resources_renamed(stated, |category, resource| {
            let named = self.resource(category, resource, placement);
            whole &= named.is_some();
            // not a repair: a name that could not be decided refuses the template, below.
            named.unwrap_or_else(|| resource.clone())
        });
        whole.then_some(renamed)
    }

    /// What the resource a brought `/DA` calls `stated` is called in this document's form, its
    /// value added to the form's `/DR` where the second file's defines one.
    ///
    /// It keeps its name only where that changes nothing already here: this form defines no such
    /// name, and has no field that might name it all the same.
    fn resource(
        &mut self,
        category: &'static str,
        stated: &Name,
        placement: &mut Placement,
    ) -> Option<Name> {
        let key = (category, stated.clone());
        if let Some((named, _)) = self.renamed.get(&key) {
            return Some(named.clone());
        }
        let decided = self.next;
        let source = self.source;
        let theirs = self
            .source_resources
            .entry(category)
            .or_insert_with(|| default_resources(source, Some(&self.source_form), category))
            .get_by_name(stated)
            .filter(|entry| !self.source.resolve(entry).is_null())
            .cloned();
        let ours = self.defines(category, stated);
        let fresh = |this: &mut Self| {
            // One more candidate than there are names, and each is another name.
            (1_u32..).find_map(|ordinal| {
                let mut candidate = stated.as_bytes().to_vec();
                candidate.extend_from_slice(format!("_{ordinal}").as_bytes());
                let candidate = Name::new(candidate);
                (!this.defines(category, &candidate)).then_some(candidate)
            })
        };
        let (named, value) = match theirs {
            Some(value) => {
                let stands_alone = self.target_form.as_ref().is_none_or(|form| {
                    self.target
                        .get_key(form, "Fields")
                        .as_array()
                        .is_none_or(<[Object]>::is_empty)
                });
                let named = if ours || !stands_alone {
                    fresh(self)?
                } else {
                    stated.clone()
                };
                (named, Some(value))
            }
            None if ours && category == "Font" => {
                // Nothing defines the name, so it is resolved against nothing.
                match resolve_font(self.source, &Dictionary::new(), stated) {
                    // The name means one of §9.6.2.2's fourteen where nothing defines it, and
                    // here something does.
                    (font, Resolution::Abbreviated) => {
                        (fresh(self)?, Some(Object::Dictionary(font)))
                    }
                    // Undefined there, and so undefined here.
                    _ => (fresh(self)?, None),
                }
            }
            None if ours => (fresh(self)?, None),
            None => (stated.clone(), None),
        };
        if let Some(value) = value {
            let id = self.allocate()?;
            let copied = if category == "Font" {
                self.font(&value)?
            } else {
                self.copy(&value, placement, true, 0)?
            };
            self.keep(id, copied)?;
            self.resources.insert((category, named.clone()), id);
        }
        self.renamed.insert(key, (named.clone(), decided));
        Some(named)
    }

    /// Whether this document's form, with what was added to it, defines the resource.
    fn defines(&mut self, category: &'static str, resource: &Name) -> bool {
        self.resources.contains_key(&(category, resource.clone()))
            || self
                .target_resources
                .entry(category)
                .or_insert_with(|| {
                    default_resources(self.target, self.target_form.as_ref(), category)
                })
                .get_by_name(resource)
                .is_some()
    }

    /// Page `id` without its annotations: §7.8.2's concatenation of its `/Contents`, decoded; the
    /// resources and the boxes §7.7.3.4's inheritance puts in effect; and what no page inherits.
    ///
    /// Its `/Parent` is the tree of the other file, which has been applied here.
    fn page(
        &mut self,
        pages: &crate::page::Pages<'_>,
        id: ObjectId,
        dict: &Dictionary,
    ) -> Option<Dictionary> {
        if let Some(page) = self.pages.get(&id) {
            return Some(page.clone());
        }
        let source = self.source;
        let page = crate::named_page::page_under(pages, id, dict);
        let content = supplied_content(source, &page, &mut self.copies)?;
        let rectangle = |edges: [f32; 4]| {
            Object::Array(
                edges
                    .iter()
                    .map(|edge| Object::Real(f64::from(*edge)))
                    .collect(),
            )
        };
        let mut out = Dictionary::new();
        out.insert(name("Type"), Object::Name(name("Page")));
        out.insert(name("MediaBox"), rectangle(page.media_box));
        out.insert(name("CropBox"), rectangle(page.crop_box));
        if page.rotate != 0 {
            out.insert(name("Rotate"), Object::Integer(i64::from(page.rotate)));
        }
        carry_own_geometry(source, dict, &mut self.copies, &mut out)?;
        // §12.5.1's tab order is of the annotations, which come.
        if let tabs @ Object::Name(_) = source.get_key(dict, "Tabs") {
            out.insert(name("Tabs"), tabs);
        }
        let mut drawing = Placement::default();
        let resources = Object::Dictionary((*page.resources).clone());
        out.insert(
            name("Resources"),
            self.copy(&resources, &mut drawing, true, 0)?,
        );
        // §11.4.7's page group: marks composited inside a group composite differently without it.
        if let Some(group) = dict.get("Group") {
            out.insert(name("Group"), self.copy(group, &mut drawing, true, 0)?);
        }
        self.drain(&mut drawing)?;
        // The bytes are as they came out of the filters, so the stream states no `/Filter` and
        // §7.3.8.2's `/Length` is their own count.
        let mut stream = Dictionary::new();
        stream.insert(
            name("Length"),
            // not a repair: the length of content this program holds, not a value the file states.
            Object::Integer(i64::try_from(content.len()).ok()?),
        );
        let contents = self.allocate()?;
        self.keep(
            contents,
            Object::Stream(Arc::new(Stream {
                dict: stream,
                data: content.into(),
                decryption_failed: false,
            })),
        )?;
        out.insert(name("Contents"), Object::Reference(contents));
        self.pages.insert(id, out.clone());
        Some(out)
    }

    /// The next number, charged.
    fn allocate(&mut self) -> Option<ObjectId> {
        self.copies.hold(self.source, OBJECT_COST)?;
        let id = ObjectId::new(self.next, 0);
        self.next = self.next.checked_add(1)?;
        Some(id)
    }

    /// Files `object` under `id`, once what a save writes for it is charged: the one way an object
    /// of the second file becomes one of this document, so that none is written that was not
    /// counted.
    fn keep(&mut self, id: ObjectId, object: Object) -> Option<()> {
        self.copies.write(self.source, &object)?;
        self.objects.insert(id, object);
        Some(())
    }

    fn charge_items(&mut self, count: usize) -> Option<()> {
        self.copies
            .hold(self.source, count.saturating_mul(size_of::<Object>()))
    }

    fn charge_entries(&mut self, dict: &Dictionary) -> Option<()> {
        let entry = size_of::<Name>().saturating_add(size_of::<Object>());
        self.copies
            .hold(self.source, dict.len().saturating_mul(entry))
    }

    /// `value` with each reference in it made one to the copy of what it names, which is put on
    /// [`Self::pending`] the first time it is met.
    fn copy(
        &mut self,
        value: &Object,
        placement: &mut Placement,
        shared: bool,
        depth: usize,
    ) -> Option<Object> {
        if depth >= MAX_CARRY_DEPTH {
            return None;
        }
        match value {
            Object::Reference(id) => self.reference(*id, placement, shared),
            Object::Array(items) => {
                self.charge_items(items.len())?;
                items
                    .iter()
                    .map(|item| self.copy(item, placement, shared, depth.saturating_add(1)))
                    .collect::<Option<Arc<[Object]>>>()
                    .map(Object::Array)
            }
            Object::Dictionary(dict) => self.dictionary(dict, placement, shared, depth),
            // §7.3.8.1 makes every stream an indirect object, so a file states none here.
            Object::Stream(_) => None,
            other => Some(other.clone()),
        }
    }

    fn reference(
        &mut self,
        id: ObjectId,
        placement: &mut Placement,
        shared: bool,
    ) -> Option<Object> {
        let known = if shared {
            self.shared.get(&id)
        } else {
            placement.own.get(&id)
        };
        if let Some(copy) = known {
            return Some(Object::Reference(*copy));
        }
        let object = self.source.resolve(&Object::Reference(id));
        let shared = match &object {
            // Half an appearance is one drawn wrong: a stream that did not decrypt refuses the
            // template.
            Object::Stream(stream) if stream.decryption_failed => return None,
            Object::Stream(_) => true,
            Object::Dictionary(dict) if says(self.source, dict, "Type", "Font") => true,
            Object::Dictionary(_) | Object::Array(_) => shared,
            // A number, a name or a string is stated where it is used, and counted there by
            // [`Self::keep`].
            other => return Some(other.clone()),
        };
        if shared && let Some(copy) = self.shared.get(&id) {
            return Some(Object::Reference(*copy));
        }
        if object.as_stream().is_none()
            && let Some(what) = left_behind(self.source, &object)
        {
            placement.without.insert(what);
            return Some(Object::Null);
        }
        let copy = self.allocate()?;
        if shared {
            self.shared.insert(id, copy);
        } else {
            placement.own.insert(id, copy);
        }
        self.pending.push((id, copy, shared));
        Some(Object::Reference(copy))
    }

    /// Copies every object that was given a number, and those their copies name.
    fn drain(&mut self, placement: &mut Placement) -> Option<()> {
        while let Some((id, copy, shared)) = self.pending.pop() {
            let object = self.source.resolve(&Object::Reference(id));
            let copied = match &object {
                Object::Stream(stream) => self.stream(stream, placement)?,
                Object::Dictionary(dict) if says(self.source, dict, "Type", "Font") => {
                    self.font(&object)?
                }
                other => self.copy(other, placement, shared, 0)?,
            };
            self.keep(copy, copied)?;
        }
        Some(())
    }

    fn stream(&mut self, stream: &Stream, placement: &mut Placement) -> Option<Object> {
        let dict = pdf_syntax::serialize::carried_stream_dictionary(self.source, &stream.dict);
        let Object::Dictionary(dict) = self.dictionary(&dict, placement, true, 0)? else {
            return None;
        };
        Some(Object::Stream(Arc::new(Stream {
            dict,
            data: stream.data.clone(),
            decryption_failed: false,
        })))
    }

    fn dictionary(
        &mut self,
        dict: &Dictionary,
        placement: &mut Placement,
        shared: bool,
        depth: usize,
    ) -> Option<Object> {
        self.charge_entries(dict)?;
        let source = self.source;
        let action = |kind: &str| !shared && says(source, dict, "S", kind);
        let goes = action("GoTo");
        if goes
            && !dict
                .get("D")
                .is_some_and(|to| self.goes_to_the_page(to, placement))
        {
            placement.without.insert(ELSEWHERE);
            return Some(Object::Null);
        }
        let names_fields = if action("ResetForm") || action("SubmitForm") {
            Some("Fields")
        } else if action("Hide") {
            Some("T")
        } else {
            None
        };
        let deeper = depth.saturating_add(1);
        let mut out = Dictionary::new();
        for (key, value) in dict.iter() {
            let copied = match key.as_bytes() {
                // Each names a place in the other file's structure tree.
                b"StructParent" | b"StructParents" => continue,
                b"SD" if goes => continue,
                b"Font" => match self.source.resolve(value) {
                    Object::Dictionary(fonts) => self.fonts(&fonts, placement)?,
                    // Table 57's `/Font` is an array of a font and a size.
                    _ => self.copy(value, placement, shared, deeper)?,
                },
                stated if names_fields.is_some_and(|key| key.as_bytes() == stated) => {
                    let fields = self.fields_named(value, placement)?;
                    if fields.is_null() && !source.resolve(value).is_null() {
                        // With no field left the action would be about every field, or about none.
                        return Some(Object::Null);
                    }
                    fields
                }
                _ => self.copy(value, placement, shared, deeper)?,
            };
            if !copied.is_null() {
                out.insert(key.clone(), copied);
            }
        }
        Some(Object::Dictionary(out))
    }

    /// What an action's Table 239, 241 or 213 list of fields names here; the null object where
    /// it named none, or none of those it named came.
    fn fields_named(&mut self, value: &Object, placement: &mut Placement) -> Option<Object> {
        let stated = self.source.resolve(value);
        let items = match &stated {
            Object::Array(items) => items.to_vec(),
            Object::Null => return Some(Object::Null),
            _ => vec![value.clone()],
        };
        self.charge_items(items.len())?;
        let mut named = Vec::with_capacity(items.len());
        for item in &items {
            let here = match item.as_reference().and_then(|id| placement.own.get(&id)) {
                Some(copy) => Some(Object::Reference(*copy)),
                None => match self.source.resolve(item) {
                    Object::String(field) => {
                        self.copies.hold(self.source, field.len())?;
                        let field = pdf_syntax::text_string(&field);
                        let (root, below) = match field.split_once('.') {
                            Some((root, below)) => (root, Some(below)),
                            None => (field.as_str(), None),
                        };
                        placement.names.get(root).map(|here| {
                            let here = below
                                .map_or_else(|| here.clone(), |below| format!("{here}.{below}"));
                            Object::String(
                                pdf_syntax::text_string::encode_text_string(&here).into(),
                            )
                        })
                    }
                    _ => None,
                },
            };
            match here {
                Some(here) => named.push(here),
                None => {
                    placement
                        .without
                        .insert("its actions on fields that are not on the page");
                }
            }
        }
        if named.is_empty() && !items.is_empty() {
            return Some(Object::Null);
        }
        Some(Object::Array(named.into()))
    }

    /// Whether a destination is this page's own (§12.3.2.2's array, or an action's dictionary of
    /// one). A named one is looked up in the other file's names, which do not come.
    fn goes_to_the_page(&self, destination: &Object, placement: &Placement) -> bool {
        let array = match self.source.resolve(destination) {
            Object::Dictionary(dict) => self.source.get_key(&dict, "D"),
            other => other,
        };
        array
            .as_array()
            .and_then(<[Object]>::first)
            .and_then(Object::as_reference)
            .is_some_and(|page| Some(page) == placement.page)
    }

    /// A resource dictionary's `/Font`, each font named as §9.9.2 has subsets of one file named.
    fn fonts(&mut self, fonts: &Dictionary, placement: &mut Placement) -> Option<Object> {
        self.charge_entries(fonts)?;
        let mut out = Dictionary::new();
        for (key, font) in fonts.iter() {
            let copied = match font {
                Object::Reference(id) => match self.shared.get(id) {
                    Some(copy) => Object::Reference(*copy),
                    None if self.source.resolve(font).as_dict().is_some() => {
                        let copy = self.allocate()?;
                        self.shared.insert(*id, copy);
                        let font = self.font(font)?;
                        self.keep(copy, font)?;
                        Object::Reference(copy)
                    }
                    None => continue,
                },
                Object::Dictionary(_) => self.font(font)?,
                other => self.copy(other, placement, true, 0)?,
            };
            out.insert(key.clone(), copied);
        }
        Some(Object::Dictionary(out))
    }

    /// One font whole, its dictionaries direct and its streams objects of this document.
    ///
    /// Whole, because §9.9.2's "different subsets of the same font in the same PDF file shall have
    /// different tags" is about a name the font, its descendant, its descriptor and its program
    /// all state ([`SubsetNames::name_imported`]).
    fn font(&mut self, font: &Object) -> Option<Object> {
        let font = crate::forms_data::carried(self.source, font, &mut self.copies)?;
        let mut fonts = Dictionary::new();
        fonts.insert(name("F"), font);
        let mut resources = Dictionary::new();
        resources.insert(name("Font"), Object::Dictionary(fonts));
        let named = self
            .subsets
            .name_imported(self.target, Object::Dictionary(resources));
        let font = named.as_dict()?.get("Font")?.as_dict()?.get("F")?.clone();
        self.promoted(&font)
    }

    /// `value` with every stream in it an object of its own (§7.3.8.1), its depth bounded by the
    /// copy it is.
    fn promoted(&mut self, value: &Object) -> Option<Object> {
        let dictionary = |this: &mut Self, dict: &Dictionary| {
            let mut out = Dictionary::new();
            for (key, value) in dict.iter() {
                out.insert(key.clone(), this.promoted(value)?);
            }
            Some(out)
        };
        match value {
            Object::Dictionary(dict) => dictionary(self, dict).map(Object::Dictionary),
            Object::Array(items) => items
                .iter()
                .map(|item| self.promoted(item))
                .collect::<Option<Arc<[Object]>>>()
                .map(Object::Array),
            Object::Stream(stream) => {
                let id = self.allocate()?;
                let dict = dictionary(self, &stream.dict)?;
                let dict = pdf_syntax::serialize::carried_stream_dictionary(self.source, &dict);
                self.keep(
                    id,
                    Object::Stream(Arc::new(Stream {
                        dict,
                        data: stream.data.clone(),
                        decryption_failed: false,
                    })),
                )?;
                Some(Object::Reference(id))
            }
            other => Some(other.clone()),
        }
    }

    /// Everything supplied, with this document's form holding the fields that came; `None` where
    /// no page was placed.
    pub(super) fn finish(mut self) -> Option<Arc<Supplement>> {
        if !self.placed {
            return None;
        }
        if !self.roots.is_empty() || !self.resources.is_empty() {
            self.join_form()?;
        }
        Some(Arc::new(Supplement::over(
            self.target.supplement().map(Arc::as_ref),
            self.objects,
        )))
    }

    /// Table 224's dictionary with the brought root fields in `/Fields`, their calculation order
    /// after this document's own, and the resources their default appearances name in `/DR`.
    fn join_form(&mut self) -> Option<()> {
        let target = self.target;
        let root = target
            .trailer()
            .get("Root")
            .and_then(Object::as_reference)?;
        let (root, held) = target.place_of(root);
        let mut catalog = held.as_dict()?.clone();
        // not a repair: a document with no form is given Table 224's dictionary.
        let mut form = self.target_form.clone().unwrap_or_default();
        let joined = |key: &str, more: &[ObjectId]| {
            let mut items = target
                .get_key(&form, key)
                .as_array()
                .map_or_else(Vec::new, <[Object]>::to_vec);
            items.extend(more.iter().copied().map(Object::Reference));
            Object::Array(items.into())
        };
        let fields = joined("Fields", &self.roots);
        let order = joined("CO", &self.order);
        form.insert(name("Fields"), fields);
        if !self.order.is_empty() {
            form.insert(name("CO"), order);
        }
        if !self.resources.is_empty() {
            // not a repair: a form with no `/DR` is given one.
            let mut defaults = target
                .get_key(&form, "DR")
                .as_dict()
                .cloned()
                .unwrap_or_default();
            for ((category, resource), id) in &self.resources {
                // not a repair: a category the form's `/DR` does not hold is given its first entry.
                let mut entries = target
                    .get_key(&defaults, category)
                    .as_dict()
                    .cloned()
                    .unwrap_or_default();
                entries.insert(resource.clone(), Object::Reference(*id));
                defaults.insert(name(category), Object::Dictionary(entries));
            }
            form.insert(name("DR"), Object::Dictionary(defaults));
        }
        if self.needs_appearances {
            form.insert(name("NeedAppearances"), Object::Boolean(true));
        }
        if let Some(Object::Reference(id)) = catalog.get("AcroForm") {
            self.objects.insert(*id, Object::Dictionary(form));
        } else {
            catalog.insert(name("AcroForm"), Object::Dictionary(form));
            self.objects.insert(root, Object::Dictionary(catalog));
        }
        Some(())
    }
}

/// Notes of each field of `chain` above `widget`, and of the widget, whether it is a signature's.
///
/// Table 226's `/FT` is inheritable, so a field's type is the nearest one stated.
fn note_signatures(
    source: &Document,
    widget: ObjectId,
    chain: &[ObjectId],
    noted: &mut BTreeMap<ObjectId, bool>,
) {
    let mut above = false;
    for field in chain.iter().rev().chain(std::iter::once(&widget)) {
        above = *noted.entry(*field).or_insert_with(|| {
            source.value_of(*field).as_dict().map_or(above, |dict| {
                if dict.get("FT").is_some() {
                    says(source, dict, "FT", "Sig")
                } else {
                    above
                }
            })
        });
    }
}

/// The resources `form`'s `/DR` files under `category`, none where it states none.
fn default_resources(document: &Document, form: Option<&Dictionary>, category: &str) -> Dictionary {
    form.map(|form| document.get_key(form, "DR"))
        .and_then(|defaults| Some(document.get_key(defaults.as_dict()?, category)))
        .and_then(|entries| entries.as_dict().cloned())
        // not a repair: a form with no `/DR` defines no resource (§12.7.4.3).
        .unwrap_or_default()
}

/// Said of a link or an action whose destination is not the page that came.
const ELSEWHERE: &str = "its links to other places of that file";

/// What an object is that belongs to the other file's own structure and so is not copied where a
/// reference meets it; `None` for one that is copied.
///
/// An annotation or a field that came is known by its copy before this is asked.
fn left_behind(source: &Document, object: &Object) -> Option<&'static str> {
    let dict = object.as_dict()?;
    let kind = source.get_key(dict, "Type");
    match kind.as_name().map(Name::as_bytes) {
        Some(b"Page" | b"Pages" | b"Template" | b"Catalog") => return Some(ELSEWHERE),
        Some(b"StructTreeRoot" | b"StructElem") => {
            return Some("its annotations' places in that file's structure");
        }
        _ => {}
    }
    let annotation = dict.get("Subtype").is_some() && dict.get("Rect").is_some();
    let field = dict.get("T").is_some() && dict.get("FT").is_some();
    if annotation || field || dict.get("Parent").is_some() {
        return Some("what its annotations say of annotations or fields that are not on the page");
    }
    None
}
