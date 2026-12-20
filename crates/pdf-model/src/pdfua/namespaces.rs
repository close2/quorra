//! Part 2's structure types: the namespaces every element ends in, and the role maps that take
//! one there (ISO 14289-2 section 8.2.4; ADR 4734).
//!
//! The section states three requirements a structure tree decides by itself.
//!
//! ISO 14289-2 section 8.2.4: "All structure elements shall belong to, or be role mapped to, at
//! least one of the following namespaces specified in ISO 32000-2:2020, 14.8.6" — PDF 1.7's, PDF
//! 2.0's and `MathML`'s. An element whose role map ends at a name its namespace does not define, in
//! a namespace that is none of the three, or in a circle holding no standard type ([`Nonstandard`])
//! belongs to none of them.
//!
//! ISO 14289-2 section 8.2.4: "A structure element with no explicit namespace may be present. Such
//! a structure element shall have, after any role mapping, a structure type matching one of the
//! unique PDF 1.7 element types and as restricted by this document." So an element stating no
//! namespace whose map ends at a type only PDF 2.0 defines breaches it, though
//! [`crate::structure::Tree::standard_role`] reads such a type as PDF 2.0's by choice (ADR 2014):
//! the choice is how a reader treats the file, and this is what the part asks of it.
//!
//! ISO 14289-2 section 8.2.4: "Within a given explicitly provided namespace, structure types shall
//! not be role mapped to other structure types in the same namespace." It is read along the whole
//! chain, since the section adds that such role mapping may be transitive: a type in an explicit
//! namespace that the maps take, directly or through another namespace, to a different type of that
//! same namespace. A type mapped to itself is not mapped to *another* type, and §14.7.3's NOTE 2
//! permits circular chains explicitly, so a circle is read by where it ends and by nothing else.

use crate::structure::{
    Child, DEFAULT_STANDARD_NAMESPACE, Nonstandard, RoleStep, StandardNamespace, StandardType, Tree,
};
use pdf_syntax::Document;

use super::Unmet;

/// What section 8.2.4's first requirement finds unmet.
pub(super) const NO_NAMESPACE: &str = "ends, after its role map, in none of the PDF 1.7, PDF 2.0 and MathML \
                            namespaces";
/// What section 8.2.4's second requirement finds unmet.
pub(super) const NOT_PDF_1_7: &str =
    "states no namespace and ends at a type PDF 1.7 does not define";
/// What section 8.2.4's fourth requirement finds unmet.
pub(super) const SAME_NAMESPACE: &str =
    "is role mapped to another type of its own explicit namespace";

/// Every breach of section 8.2.4 in part 2's structure tree, each kind once, named by the first
/// element's type.
pub(super) fn namespaces(document: &Document, unmet: &mut Vec<Unmet>) {
    let Some(tree) = Tree::of(document) else {
        return;
    };
    let mut found: Vec<&'static str> = Vec::new();
    for (_, child) in tree.walk(document).items {
        let Child::Element(element) = child else {
            continue;
        };
        let steps = tree.role_steps(document, &element);
        let mapped = tree.mapped_role(document, &element);
        let breach = match mapped.standard {
            Err(Nonstandard::MathMl) => None,
            Err(_) => Some(NO_NAMESPACE),
            Ok(_) if unstated_past_pdf_1_7(&steps) => Some(NOT_PDF_1_7),
            Ok(_) if mapped_within_a_namespace(&steps) => Some(SAME_NAMESPACE),
            Ok(_) => None,
        };
        let Some(breach) = breach else { continue };
        if found.contains(&breach) {
            continue;
        }
        found.push(breach);
        unmet.push(Unmet::StructureType {
            element: steps
                .first()
                .map_or_else(String::new, |step| step.name.clone()),
            breach,
        });
    }
}

/// Whether an element stating no namespace ends, with no namespace stated along its map, at a type
/// PDF 1.7's namespace does not define.
fn unstated_past_pdf_1_7(steps: &[RoleStep]) -> bool {
    let (Some(first), Some(last)) = (steps.first(), steps.last()) else {
        return false;
    };
    first.namespace.is_none()
        && last.namespace.is_none()
        && StandardType::read_in(&last.name, StandardNamespace::Pdf1_7).is_none()
}

/// Whether a type in an explicit namespace is taken by the maps to a different type of the same
/// namespace. A step stating none is in §14.8.6.1's default, PDF 1.7's.
fn mapped_within_a_namespace(steps: &[RoleStep]) -> bool {
    let space = |step: &RoleStep| {
        // not a repair: §14.8.6.1 places a type stating no namespace in the default standard
        //   structure namespace, so that is the namespace the step is in.
        step.namespace
            .clone()
            .unwrap_or_else(|| DEFAULT_STANDARD_NAMESPACE.to_owned())
    };
    steps.iter().enumerate().any(|(at, from)| {
        from.namespace.is_some()
            && steps
                .iter()
                .skip(at.saturating_add(1))
                .any(|to| space(to) == space(from) && to.name != from.name)
    })
}
