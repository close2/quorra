//! What takes a field from view without touching it: its page leaving the document, and its layer
//! switched off.
//!
//! ISO 32000-2 §12.8.2.4 has a lock's fields validated much as a certification is, and a field nobody is shown any more is a changed one (ADR 9959). Neither its own object nor the
//! `/Annots` that names it need be written again for that.

use std::collections::BTreeSet;

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use super::{Bucket, allowance::Allowance, defaults::Effect, same_value, steps};

/// The pages `signed`'s tree holds and `current`'s does not, by object number; `None` where the
/// two trees are more than the comparison reads.
///
/// Neither tree is walked where nothing `touched` is a node of one, an array one names its kids
/// in, or the catalog that names it.
pub(super) fn pages_lost(
    signed: &Document,
    current: &Document,
    touched: &[(u32, Bucket)],
    allowance: &Allowance,
) -> Option<BTreeSet<u32>> {
    let root = signed
        .trailer()
        .get("Root")
        .and_then(Object::as_reference)
        .map(|id| id.number);
    let is_of_the_tree = touched.iter().any(|&(number, bucket)| {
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

/// The object numbers of the leaves of `document`'s page tree.
fn pages(document: &Document, allowance: &Allowance) -> Option<BTreeSet<u32>> {
    let mut found = BTreeSet::new();
    let mut entered: BTreeSet<ObjectId> = BTreeSet::new();
    let catalog = document.catalog().ok()?;
    let mut waiting: Vec<ObjectId> = catalog
        .get("Pages")
        .and_then(Object::as_reference)
        .into_iter()
        .collect();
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
            waiting.extend(kids.iter().filter_map(Object::as_reference));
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

/// The two states' default configurations.
pub(super) struct Layers {
    was: Configuration,
    now: Configuration,
    /// Whether [`Configuration::rest`] is one in both.
    is_alike: bool,
    /// The object of the current state the configuration is written in, or is named by.
    pub(super) holder: u32,
}

impl Layers {
    /// The configurations of `signed` and `current`.
    pub(super) fn of(signed: &Document, current: &Document) -> Self {
        let (was, now) = (Configuration::of(signed), Configuration::of(current));
        let holder = current
            .catalog()
            .ok()
            .and_then(|catalog| catalog.get("OCProperties")?.as_reference())
            .or_else(|| current.trailer().get("Root")?.as_reference())
            .map_or(0, |id| id.number);
        Self {
            is_alike: was
                .rest
                .iter()
                .zip(&now.rest)
                .all(|(was, now)| same_value(Some(was), Some(now))),
            was,
            now,
            holder,
        }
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
            .any(|id| changed.contains(&id.number));
        let lists_moved = self.was.on != self.now.on
            || self.was.off != self.now.off
            || self.was.is_on != self.now.is_on;
        (moved || is_itself_changed || !self.is_alike || (is_expression && lists_moved))
            .then_some(Effect::Unknown)
    }
}
