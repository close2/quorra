//! A non-standard structure type mapped to a standard one, on the operator's word.
//!
//! ISO 19005-2 section 6.7.3.4 requires every non-standard structure type to map, through the
//! role map and further non-standard types if need be, to a standard one; ISO 32000-2 §14.7.3
//! makes the structure tree root's `/RoleMap` that mapping. Which standard type a producer's
//! `Chapter` or `Sidebar` *means* is not in the file, so it is a `supply`: the operator's
//! `role-map` table names it once for a producer's vocabulary (`doc/pdf-a-mitigations.md`,
//! `doc/adr/1990` section 6).
//!
//! **What is written is one entry per type at the end of a chain**: an element's `/S` is followed
//! through the producer's own map as `pdf_model::structure::Tree::role` follows it, and where the
//! chain stops at a type that is neither standard nor mapped, that type gains the entry. Every
//! entry the producer wrote stays. Refused by name: an element stating a namespace (§14.8.6.2's
//! `/RoleMapNS` is that namespace's map, not the root's), a chain whose last type already has an
//! entry that does not resolve (a cycle, or an array target), a type the operator's table does not
//! name, and a root or map this conversion cannot write as an object.
//!
//! At a part 2 target a type only PDF 2.0 defines is one of those types, because the part names
//! ISO 32000-1's list (ADR 5857).
//!
//! **A preset is the operator's choice too.** Where the operator names `role-map-preset`, a type
//! the table does not name takes the preset's entry where it has one; the table decides first,
//! and with neither the refusal stands (`doc/questions/A2218`, ADR 6199).

use std::collections::BTreeMap;

use pdf_model::structure::{Child, StandardNamespace, Tree};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::config::RoleMapPreset;

/// The requirement this file answers.
pub(super) const SITE: &str = "logical-structure/role-map-terminates-at-a-standard-type";

/// The entries the role map gains, and the object they are written into.
#[derive(Debug)]
pub(super) struct RoleEntries {
    /// The object whose dictionary holds the role map: the structure tree root where the map is
    /// written inside it, or the map itself where the root names it by reference.
    pub(super) at: ObjectId,
    /// Whether `at` is the root, whose `/RoleMap` entry is the dictionary to extend.
    pub(super) in_the_root: bool,
    /// Each non-standard type and the standard type it is mapped to.
    pub(super) entries: BTreeMap<String, String>,
}

/// The entries the operator's table, and after it the preset the operator named, give this
/// document's unmapped types, or `None` where any unmapped type cannot be answered that way.
///
/// At a part 2 target an element ending at a type only PDF 2.0 defines needs an entry as well:
/// ISO 19005-2 section 6.7.3.4 names ISO 32000-1's 14.8.4 for its standard types, which is how
/// `pdf_archive`'s own reading of the requirement holds it (ADR 5857).
pub(super) fn entries(
    document: &Document,
    part_two: bool,
    table: &[(String, String)],
    preset: Option<RoleMapPreset>,
) -> Option<RoleEntries> {
    let tree = Tree::of(document)?;
    let catalog = document.catalog().ok()?;
    let root = catalog.get("StructTreeRoot")?.as_reference()?;
    let root_dict = document.get(root);
    let root_dict = root_dict.as_dict()?;
    let (at, in_the_root) = match root_dict.get("RoleMap") {
        None | Some(Object::Dictionary(_)) => (root, true),
        Some(Object::Reference(map)) => (*map, false),
        Some(_) => return None,
    };
    let map = document.get_key(root_dict, "RoleMap");
    let walk = tree.walk(document);
    if walk.truncated {
        return None;
    }
    let mut entries = BTreeMap::new();
    for (_, child) in walk.items {
        let Child::Element(element) = child else {
            continue;
        };
        let standard = tree
            .standard_role(document, &element)
            .is_some_and(|kind| !part_two || kind.defined_in(StandardNamespace::Pdf1_7));
        if standard {
            continue;
        }
        if element.get("NS").is_some() {
            return None;
        }
        let last = tree.role(document, &element)?;
        let already = map.as_dict().is_some_and(|map| map.get(&last).is_some());
        if already {
            return None;
        }
        let standard = match table.iter().find(|(from, _)| *from == last) {
            Some((_, standard)) => standard.clone(),
            None => preset?.standard_type(&last)?.to_owned(),
        };
        if !pdf_archive::standard_structure_type(&standard) {
            return None;
        }
        entries.insert(last, standard);
    }
    if entries.is_empty() {
        return None;
    }
    Some(RoleEntries {
        at,
        in_the_root,
        entries,
    })
}

/// The role map dictionary with the entries written in, every entry it held kept.
pub(super) fn extended(map: &Dictionary, entries: &BTreeMap<String, String>) -> Dictionary {
    let mut out = map.clone();
    for (from, to) in entries {
        out.insert(
            Name::new(from.as_bytes()),
            Object::Name(Name::new(to.as_bytes())),
        );
    }
    out
}

/// Each type the validator found mapped to no standard type that neither the operator's table nor
/// the preset they named answers, with the elements ending at it, in the order of their names.
///
/// **Read off the judge's own findings**: each place the requirement failed at is named by the
/// type its element's chain ends at (`pdf_archive`'s reading of section 6.7.3.4), so the list is
/// exactly what the refusal waits on, counted over the places the validator kept. A name that is
/// standard in either namespace reached a finding only because the part names ISO 32000-1's list,
/// so it is a type only PDF 2.0 defines (ADR 5857). The report names them so that an operator can
/// write the `role-map` the refusal's sentence asks for (ADR 9367).
pub(super) fn waiting_on(
    judgement: &pdf_archive::Judgement,
    table: &[(String, String)],
    preset: Option<RoleMapPreset>,
) -> Vec<super::UnmappedType> {
    let pdf_archive::Outcome::Failed { places, .. } = &judgement.outcome else {
        return Vec::new();
    };
    let answered = |name: &str| {
        table
            .iter()
            .any(|(from, to)| from == name && pdf_archive::standard_structure_type(to))
            || preset.is_some_and(|preset| preset.standard_type(name).is_some())
    };
    let mut counted: BTreeMap<&str, usize> = BTreeMap::new();
    for name in places
        .iter()
        .filter_map(|finding| finding.place.name.as_deref())
    {
        if !answered(name) {
            let elements = counted.entry(name).or_default();
            *elements = elements.saturating_add(1);
        }
    }
    counted
        .into_iter()
        .map(|(name, elements)| super::UnmappedType {
            name: name.to_owned(),
            elements,
            only_pdf_two: pdf_archive::standard_structure_type(name),
        })
        .collect()
}
