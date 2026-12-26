//! What takes a field from view without touching it: its page leaving the document, and its layer
//! switched off.
//!
//! ISO 32000-2 §12.8.2.4 has a lock's fields validated much as a certification is, and a field nobody is shown any more is a changed one (ADR 9959). Neither its own object nor the
//! `/Annots` that names it need be written again for that.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Lexer, Object, ObjectId, Stream, Token};

use super::{
    Bucket,
    allowance::Allowance,
    defaults::{Effect, inherited},
    same_value, steps,
};

/// The pages `signed`'s tree holds and `current`'s does not, by object number; `None` where the
/// two trees are more than the comparison reads.
///
/// Neither tree is walked where the trailer names the catalog it named and nothing `touched` is a
/// node of the signed tree, an array one names its kids in, or that catalog.
pub(super) fn pages_lost(
    signed: &Document,
    current: &Document,
    touched: &[(u32, Bucket)],
    allowance: &Allowance,
) -> Option<BTreeSet<u32>> {
    let names_another = !same_value(signed.trailer().get("Root"), current.trailer().get("Root"));
    let root = signed
        .trailer()
        .get("Root")
        .and_then(Object::as_reference)
        .map(|id| id.number);
    let is_of_the_tree = names_another
        || touched.iter().any(|&(number, bucket)| {
            bucket != Bucket::Added
                && match signed.get(signed.defined_id(number)) {
                    Object::Dictionary(dict) => is_node(signed, &dict) || Some(number) == root,
                    Object::Array(items) => items.first().is_some_and(|first| {
                        signed
                            .resolve(first)
                            .as_dict()
                            .is_some_and(|first| is_node(signed, first) || is_page(signed, first))
                    }),
                    _ => false,
                }
        });
    if !is_of_the_tree {
        return Some(BTreeSet::new());
    }
    let held = pages(current, allowance)?;
    let mut lost = pages(signed, allowance)?;
    lost.retain(|page| !held.contains(page));
    Some(lost)
}

/// Whether `dict` is a node of the page tree (§7.7.3.2, Table 30).
fn is_node(document: &Document, dict: &Dictionary) -> bool {
    is_of_type(document, dict, b"Pages")
}

/// Whether `dict` is a page object (§7.7.3.3, Table 31).
fn is_page(document: &Document, dict: &Dictionary) -> bool {
    is_of_type(document, dict, b"Page")
}

fn is_of_type(document: &Document, dict: &Dictionary, wanted: &[u8]) -> bool {
    document
        .get_key(dict, "Type")
        .as_name()
        .is_some_and(|kind| kind.as_bytes() == wanted)
}

/// The object numbers of the leaves of `document`'s page tree; `None` where the tree is more than
/// the comparison reads, or holds a page no number says.
pub(super) fn pages(document: &Document, allowance: &Allowance) -> Option<BTreeSet<u32>> {
    let mut found = BTreeSet::new();
    let mut entered: BTreeSet<ObjectId> = BTreeSet::new();
    let catalog = document.catalog().ok()?;
    let mut waiting: Vec<ObjectId> = vec![catalog.get("Pages")?.as_reference()?];
    while let Some(id) = waiting.pop() {
        steps::step();
        if !entered.insert(id) {
            continue;
        }
        let node = document.get(id);
        let Some(node) = node.as_dict() else {
            continue;
        };
        if let Object::Array(kids) = document.get_key(node, "Kids") {
            if !allowance.members(kids.len()) {
                return None;
            }
            for kid in kids.iter() {
                waiting.push(kid.as_reference()?);
            }
        } else {
            found.insert(id.number);
        }
    }
    Some(found)
}

/// One state's default configuration of its layers (§8.11.4.3, Table 99).
struct Configuration {
    /// Whether a group neither list names is on.
    is_on: bool,
    /// The groups `/ON` names.
    on: BTreeSet<ObjectId>,
    /// The groups `/OFF` names.
    off: BTreeSet<ObjectId>,
    /// `/Intent` and `/AS`, which may say otherwise of a group than the lists.
    rest: [Object; 2],
}

impl Configuration {
    /// What a document that states none comes to: every group is on.
    const fn unstated() -> Self {
        Self {
            is_on: true,
            on: BTreeSet::new(),
            off: BTreeSet::new(),
            rest: [Object::Null, Object::Null],
        }
    }

    fn of(document: &Document) -> Self {
        let Ok(catalog) = document.catalog() else {
            return Self::unstated();
        };
        let properties = document.get_key(&catalog, "OCProperties");
        let stated = properties
            .as_dict()
            .map_or(Object::Null, |dict| document.get_key(dict, "D"));
        let Some(stated) = stated.as_dict() else {
            return Self::unstated();
        };
        let listed = |key: &str| {
            document
                .get_key(stated, key)
                .as_array()
                .unwrap_or_default()
                .iter()
                .inspect(|_| steps::step())
                .filter_map(Object::as_reference)
                .collect()
        };
        Self {
            is_on: document
                .get_key(stated, "BaseState")
                .as_name()
                .is_none_or(|state| state.as_bytes() != b"OFF"),
            on: listed("ON"),
            off: listed("OFF"),
            rest: [
                document.get_key(stated, "Intent"),
                document.get_key(stated, "AS"),
            ],
        }
    }

    /// Whether the lists have `group` on.
    fn has_on(&self, group: ObjectId) -> bool {
        if self.is_on {
            !self.off.contains(&group)
        } else {
            self.on.contains(&group)
        }
    }
}

/// The groups the catalog of `document` registers (Table 98's `/OCGs`).
fn registered_groups(document: &Document) -> Vec<u32> {
    let mut found = Vec::new();
    if let Ok(catalog) = document.catalog()
        && let Some(properties) = document.get_key(&catalog, "OCProperties").as_dict()
    {
        super::all_named(&document.get_key(properties, "OCGs"), &mut found);
    }
    found
}

/// The objects among `roots`, and among what those lead to, that are one of `changed` or lead to
/// one. A group is entered as itself alone: one that another names is another layer.
fn led_to_a_change(document: &Document, roots: Vec<u32>, changed: &BTreeSet<u32>) -> BTreeSet<u32> {
    if changed.is_empty() {
        return BTreeSet::new();
    }
    let mut led = Led::default();
    let mut waiting = roots;
    while let Some(number) = waiting.pop() {
        steps::step();
        if !led.entered.insert(number) {
            continue;
        }
        let mut names = Vec::new();
        super::all_named(&document.get(document.defined_id(number)), &mut names);
        for name in names {
            steps::step();
            if is_group(document, name) {
                continue;
            }
            led.named_by.entry(name).or_default().push(number);
            waiting.push(name);
        }
    }
    let changed: Vec<u32> = led.entered.intersection(changed).copied().collect();
    led.leading_to(&changed)
}

/// The two states' default configurations.
pub(super) struct Layers {
    was: Configuration,
    now: Configuration,
    /// Whether [`Configuration::rest`] is one in both, and so is what it names.
    is_alike: bool,
    /// The objects of the layers' own that lead to a changed one ([`led_to_a_change`]): a group whose
    /// `/Usage` is an object of its own is one where that was rewritten.
    changed_beneath: BTreeSet<u32>,
    /// The object of the current state the configuration is written in, or is named by.
    pub(super) holder: u32,
}

/// A widget's appearance, and where the file says it is shown.
pub(super) struct Drawn {
    /// The appearance stream.
    pub(super) appearance: u32,
    /// The widget, where it is an object of its own.
    pub(super) widget: Option<u32>,
    /// The page its `/P` names (Table 166).
    pub(super) page: Option<ObjectId>,
}

/// A page that lends its resources to the appearances that state none.
struct Page {
    /// What its `/Resources` names.
    resources: Vec<u32>,
    /// What its `/Annots` names: a widget's `/P` is its own word, and this is the page's.
    annotations: BTreeSet<u32>,
}

impl Page {
    fn of(document: &Document, id: ObjectId) -> Self {
        let page = document.get(id);
        // not a repair: what is no page names no widget and lends nothing, which is asked below.
        let page = page.as_dict().cloned().unwrap_or_default();
        let mut resources = Vec::new();
        super::all_named(&inherited(document, &page, "Resources"), &mut resources);
        let mut annotations = Vec::new();
        super::all_named(&document.get_key(&page, "Annots"), &mut annotations);
        steps::steps(annotations.len());
        Self {
            resources,
            annotations: annotations.into_iter().collect(),
        }
    }

    fn leads_to_one(&self, of: &BTreeSet<u32>) -> bool {
        self.resources.iter().any(|name| of.contains(name))
    }
}

/// What the appearances, and the pages they are shown on, lead to.
#[derive(Default)]
struct Led {
    /// Every object come to.
    entered: BTreeSet<u32>,
    /// Each object with those that name it.
    named_by: BTreeMap<u32, Vec<u32>>,
    /// The groups among them that moved.
    moved: Vec<u32>,
    /// The forms among them that state no `/Resources` and ask for one ([`asks_for_a_resource`]).
    without_resources: Vec<u32>,
}

impl Led {
    /// Enters `waiting` and all they lead to, `appearances` among them being forms whatever their
    /// `/Subtype` says (§12.5.5).
    fn enter(
        &mut self,
        layers: &Layers,
        current: &Document,
        changed: &BTreeSet<u32>,
        appearances: &BTreeSet<u32>,
        mut waiting: Vec<u32>,
    ) {
        while let Some(number) = waiting.pop() {
            steps::step();
            if !self.entered.insert(number) {
                continue;
            }
            if is_group(current, number) {
                if layers.has_moved(current, number, changed) {
                    self.moved.push(number);
                }
                continue;
            }
            let object = current.get(current.defined_id(number));
            let mut names = Vec::new();
            if let Object::Stream(stream) = &object
                && (appearances.contains(&number) || is_form(current, &stream.dict))
            {
                // Of a form, what it is drawn with: its `/StructParent` or `/PieceInfo` is no mark.
                for key in ["Resources", "OC"] {
                    if let Some(stated) = stream.dict.get(key) {
                        super::all_named(stated, &mut names);
                    }
                }
                if current
                    .get_key(&stream.dict, "Resources")
                    .as_dict()
                    .is_none()
                    && asks_for_a_resource(current, stream)
                {
                    self.without_resources.push(number);
                }
            } else {
                super::all_named(&object, &mut names);
            }
            for &name in &names {
                self.named_by.entry(name).or_default().push(number);
            }
            waiting.extend(names);
        }
    }

    /// `these`, and everything entered that leads to one of them.
    fn leading_to(&self, these: &[u32]) -> BTreeSet<u32> {
        let mut found = BTreeSet::new();
        let mut waiting = these.to_vec();
        while let Some(number) = waiting.pop() {
            steps::step();
            if found.insert(number) {
                waiting.extend(self.named_by.get(&number).into_iter().flatten());
            }
        }
        found
    }
}

/// Whether object `number` is an optional content group (§8.11.2.1, Table 96).
fn is_group(document: &Document, number: u32) -> bool {
    document
        .get(document.defined_id(number))
        .as_dict()
        .is_some_and(|dict| is_of_type(document, dict, b"OCG"))
}

/// Whether the content of `stream` runs an operator that names a resource through which a layer may
/// hide a mark: marked content (§8.11.3.2), an `XObject`, a pattern, a graphics state's soft mask, or
/// a font, whose glyphs may be content of their own (§9.6.4).
///
/// An inline image's data is not tokens and may hide what follows it from this reading, so one is
/// taken for such an operator.
fn asks_for_a_resource(document: &Document, stream: &Stream) -> bool {
    // not a repair: a form that does not decode is not drawn, and names nothing.
    let Some(content) = document.decoded_stream_data(stream) else {
        return false;
    };
    steps::steps(content.len());
    let mut lexer = Lexer::new(&content);
    while let Some(token) = lexer.next_token() {
        if let Token::Keyword(b"BDC" | b"Do" | b"gs" | b"scn" | b"SCN" | b"Tf" | b"BI") = token {
            return true;
        }
    }
    false
}

/// Whether the stream dictionary `dict` is a form `XObject`'s (§8.10.2, Table 93).
fn is_form(document: &Document, dict: &Dictionary) -> bool {
    document
        .get_key(dict, "Subtype")
        .as_name()
        .is_some_and(|kind| kind.as_bytes() == b"Form")
}

impl Layers {
    /// The configurations of `signed` and `current`, `changed` being the objects that changed.
    pub(super) fn of(signed: &Document, current: &Document, changed: &BTreeSet<u32>) -> Self {
        let (was, now) = (Configuration::of(signed), Configuration::of(current));
        let holder = current
            .catalog()
            .ok()
            .and_then(|catalog| catalog.get("OCProperties")?.as_reference())
            .or_else(|| current.trailer().get("Root")?.as_reference())
            .map_or(0, |id| id.number);
        let mut named = Vec::new();
        now.rest
            .iter()
            .for_each(|stated| super::all_named(stated, &mut named));
        let applied = named.clone();
        named.extend(registered_groups(current));
        let changed_beneath = led_to_a_change(current, named, changed);
        Self {
            is_alike: was
                .rest
                .iter()
                .zip(&now.rest)
                .all(|(was, now)| same_value(Some(was), Some(now)))
                // What `/AS` names a group by is which layer it is about, and not a rule of its own.
                && !applied.iter().any(|number| {
                    changed_beneath.contains(number) && !is_group(current, *number)
                }),
            changed_beneath,
            was,
            now,
            holder,
        }
    }

    /// Whether the two configurations have every group in one state, whatever is asked of them.
    fn are_one(&self) -> bool {
        self.is_alike && !self.lists_moved()
    }

    /// Whether a list of one configuration is not the other's.
    fn lists_moved(&self) -> bool {
        self.was.on != self.now.on
            || self.was.off != self.now.off
            || self.was.is_on != self.now.is_on
    }

    /// Whether a widget whose `/OC` is `membership` is shown under both configurations, as far as
    /// the lists say of the one group it names. Of a membership dictionary's rule nothing is
    /// worked out, so the answer there is no.
    pub(super) fn shows_in_both(&self, current: &Document, membership: &Object) -> bool {
        let resolved = current.resolve(membership);
        let Some(dict) = resolved.as_dict() else {
            return true;
        };
        !is_of_type(current, dict, b"OCMD")
            && membership
                .as_reference()
                .is_none_or(|group| self.was.has_on(group) && self.now.has_on(group))
    }

    /// Those of the widgets `shown` whose appearance is drawn otherwise for the change of
    /// configuration, and what that does to each.
    ///
    /// ISO 32000-2 §12.5.5 makes an appearance stream a form `XObject`, and Table 93 has a form
    /// whose `/OC` is hidden skipped whole, "as if there were no Do operator to invoke it"; so an
    /// appearance moves with the layer it names as the widget does with its own. What it draws may
    /// name layers too: marked content through `/Properties` (§8.11.3.2), a form or an image
    /// through an `/OC` of its own. Which of them a page is shown is not worked out here, and one
    /// that moved leaves the appearance undecided (ADR 10093).
    ///
    /// A form that states no `/Resources` takes the page's (§7.8.3), and which names of those it
    /// uses is not worked out either: where it uses any, one that leads to a group that moved
    /// leaves it undecided, and so does a page that cannot be told.
    ///
    /// Each object the appearances lead to is read once, however many of them do.
    pub(super) fn drawn_otherwise(
        &self,
        current: &Document,
        shown: &BTreeMap<usize, Drawn>,
        changed: &BTreeSet<u32>,
    ) -> BTreeMap<usize, Effect> {
        let mut found = BTreeMap::new();
        if self.are_one()
            && self.changed_beneath.is_empty()
            && !changed.iter().any(|&number| is_group(current, number))
        {
            return found;
        }
        let mut skipped: BTreeMap<u32, Effect> = BTreeMap::new();
        let mut led = Led::default();
        let appearances: BTreeSet<u32> = shown.values().map(|drawn| drawn.appearance).collect();
        for &number in &appearances {
            steps::step();
            let effect = current
                .get(current.defined_id(number))
                .as_dict()
                .and_then(|dict| self.effect(current, dict.get("OC")?, changed));
            match effect {
                Some(effect) => {
                    skipped.insert(number, effect);
                }
                None => led.enter(self, current, changed, &appearances, vec![number]),
            }
        }
        let moved = led.leading_to(&led.moved);
        let without = led.leading_to(&led.without_resources);
        let mut pages: BTreeMap<ObjectId, Page> = BTreeMap::new();
        for drawn in shown.values() {
            if let Some(id) = drawn.page
                && without.contains(&drawn.appearance)
                && !pages.contains_key(&id)
            {
                let page = Page::of(current, id);
                led.enter(self, current, changed, &appearances, page.resources.clone());
                pages.insert(id, page);
            }
        }
        let moved_on_a_page = led.leading_to(&led.moved);
        for (&index, drawn) in shown {
            steps::step();
            let is_undecided = || {
                let page = drawn.page.and_then(|id| pages.get(&id));
                moved.contains(&drawn.appearance)
                    || without.contains(&drawn.appearance)
                        && page.is_none_or(|page| {
                            !drawn
                                .widget
                                .is_some_and(|widget| page.annotations.contains(&widget))
                                || page.leads_to_one(&moved_on_a_page)
                        })
            };
            if let Some(&effect) = skipped.get(&drawn.appearance) {
                found.insert(index, effect);
            } else if is_undecided() {
                found.insert(index, Effect::Unknown);
            }
        }
        found
    }

    /// Whether the group `number` is, for all the two configurations say, in another state.
    fn has_moved(&self, current: &Document, number: u32, changed: &BTreeSet<u32>) -> bool {
        let id = current.defined_id(number);
        // `/AS` and `/Intent` may say otherwise of any group than the lists do.
        !self.is_alike
            || changed.contains(&number)
            || self.changed_beneath.contains(&number)
            || self.was.has_on(id) != self.now.has_on(id)
    }

    /// What a widget whose `/OC` is `membership` shows otherwise for the change of configuration,
    /// `None` where it shows as it did.
    ///
    /// A membership dictionary shows what its groups' states come to by its own rule (§8.11.2.2),
    /// and states that are the same come to the same.
    pub(super) fn effect(
        &self,
        current: &Document,
        membership: &Object,
        changed: &BTreeSet<u32>,
    ) -> Option<Effect> {
        let resolved = current.resolve(membership);
        let dict = resolved.as_dict()?;
        let is_membership = is_of_type(current, dict, b"OCMD");
        let mut is_expression = false;
        let groups: Vec<ObjectId> = if is_membership {
            is_expression = !current.get_key(dict, "VE").is_null();
            match dict.get("OCGs") {
                Some(Object::Reference(id)) => match current.get(*id) {
                    Object::Array(groups) => {
                        groups.iter().filter_map(Object::as_reference).collect()
                    }
                    _ => vec![*id],
                },
                Some(Object::Array(groups)) => {
                    groups.iter().filter_map(Object::as_reference).collect()
                }
                _ => Vec::new(),
            }
        } else {
            membership.as_reference().into_iter().collect()
        };
        let moved = groups.iter().any(|&group| {
            steps::step();
            self.was.has_on(group) != self.now.has_on(group)
        });
        if moved && !is_membership {
            return Some(Effect::Moved);
        }
        let is_itself_changed = groups
            .iter()
            .chain(membership.as_reference().iter())
            .any(|id| changed.contains(&id.number) || self.changed_beneath.contains(&id.number));
        (moved || is_itself_changed || !self.is_alike || (is_expression && self.lists_moved()))
            .then_some(Effect::Unknown)
    }
}
