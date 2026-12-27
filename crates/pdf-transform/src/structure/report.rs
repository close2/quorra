//! The warnings a carry owes the person who asked for it.

use super::{Carry, MAX_DEPTH, Wrapper};
use crate::Warning;

impl Carry {
    /// Why the elements the sources hold at their roots are written inside `wrapper`.
    fn one_root(&self, wrapper: &Wrapper) -> String {
        let elements = self
            .tops
            .iter()
            .filter(|key| self.placed.contains_key(key))
            .count();
        if wrapper.namespace.is_some() {
            format!(
                "Annex L: Table L.2 gives the structure tree root one Document child, so the \
                     {elements} element(s) the sources hold at their roots, {} of them PDF 2.0 \
                     Document elements and the rest written beside them by another source, are \
                     written inside one Document of that namespace, in the order of the sources",
                wrapper.documents
            )
        } else {
            format!(
                "ISO 32000-1:2008 14.8.4.2: a source claims ISO 14289-1, whose structure tree \
                     root has only one child, so the {elements} element(s) the sources hold at \
                     their roots are written inside one Document in the default namespace, in \
                     the order of the sources"
            )
        }
    }

    /// What the carry wrote and what it lost, by reason, so that a tagged document's reader is
    /// told rather than left to find out.
    pub(super) fn report(&self, warnings: &mut Vec<Warning>) {
        let mut said = |detail: String| {
            warnings.push(Warning {
                source: self.speaks_for,
                page: None,
                detail,
            });
        };
        said(format!(
            "§14.7: the structure tree is carried — {} element(s) written, {} dropped for \
             reaching no page the output holds",
            self.placed.len(),
            self.dropped
        ));
        if let Some(wrapper) = &self.wrapper {
            said(self.one_root(wrapper));
        }
        if self.dangling_headers > 0 {
            said(format!(
                "§14.8.5.7: {} /Headers string(s) named a TH element the output does not hold, \
                 whose identifier is therefore not in its /IDTree, and were taken out of their \
                 cell's attributes",
                self.dangling_headers
            ));
        }
        if self.dropped_references > 0 {
            said(format!(
                "Table 355: {} /Ref reference(s) named a structure element the output does not \
                 hold, and were taken out of the element that stated them",
                self.dropped_references
            ));
        }
        if self.dropped_items > 0 {
            said(format!(
                "§14.7.5: {} content item(s) name a page the output does not hold and were \
                 dropped from their element's /K",
                self.dropped_items
            ));
        }
        if self.orphaned_items > 0 {
            // §14.7.2 makes the structure hierarchy what `/StructTreeRoot`'s `/K` reaches and
            // Table 355 makes `/P` required, so an element a source's parent tree names but its
            // own hierarchy does not reach is in the file and not in the tree. This carry keeps
            // the hierarchy, so the array position goes to null — which is a marked-content
            // sequence an assistive reader will now find nothing for, and two corpus documents
            // do it (ADR 0839).
            said(format!(
                "§14.7.5.4: {} parent-tree entr{} name a structure element the source's own \
                 hierarchy does not reach (§14.7.2, Table 355's required /P), so the output \
                 states §7.3.9's null there and that marked content has no structure",
                self.orphaned_items,
                if self.orphaned_items == 1 { "y" } else { "ies" }
            ));
        }
        if self.unplaceable > 0 {
            said(format!(
                "§14.7.5.2: {} marked-content item(s) could not be placed on any page — Table \
                 355 makes /Pg required where /K is an integer, and the element states none — \
                 and were dropped",
                self.unplaceable
            ));
        }
        if self.inline_elements > 0 {
            said(format!(
                "Table 355: {} structure element(s) are written directly in their parent's /K \
                 rather than as objects of their own, and are not carried, with what they hold — \
                 /P \"shall be an indirect reference\", and this carry rebuilds the hierarchy by \
                 reference; their content keeps no structure in the output",
                self.inline_elements
            ));
        }
        if self.too_deep > 0 {
            said(format!(
                "§14.7.2: {} structure element(s) stand {MAX_DEPTH} levels below the root, which \
                 is as deep as this carry reads, and are not carried, with what they hold; their \
                 content keeps no structure in the output",
                self.too_deep
            ));
        }
        if self.keyless_pages > 0 {
            said(format!(
                "§14.7.5.4: {} page(s) state a /StructParents key the source's parent tree has no \
                 entry for, and are written with none — a key naming nothing would claim \
                 structure for content the tree does not give",
                self.keyless_pages
            ));
        }
        if self.duplicated_pages > 0 {
            said(format!(
                "§14.7.5.4: {} page(s) are in the output twice and the second placement states \
                 no /StructParents — Table 355 gives a structure element one /Pg, so its content \
                 items can name only one of the two page objects",
                self.duplicated_pages
            ));
        }
    }
}
