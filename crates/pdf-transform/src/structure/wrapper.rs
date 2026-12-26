//! The one `Document` Annex L's Table L.2 puts under the structure tree root, planned where the
//! sources' top-level elements include a PDF 2.0 `Document` and come from more than one source.

use std::collections::BTreeSet;

use pdf_model::structure::{STANDARD_NAMESPACE_2_0, StandardType, Tree};
use pdf_syntax::object::{Dictionary, Name, Object};

use super::{Carry, Host, Wrapper, structure_root};
use crate::Refusal;

impl Carry {
    /// Plans the one `Document` Annex L requires, where the sources' top-level elements include a
    /// PDF 2.0 `Document` and come from more than one source; it holds **every** top-level
    /// element, in the order the sources contributed them.
    ///
    /// The population that calls for it is Annex L's: an element whose type, after §14.8.6.2's
    /// role mapping, is `Document` in the standard structure namespace for PDF 2.0 —
    /// [`Tree::in_pdf_2_0_namespace`] — including one role mapped into it, which the annex binds
    /// in as many words. One such element beside anything another source contributes is already a
    /// second child of the root, so one is enough.
    ///
    /// Everything goes inside, because the root may hold nothing beside its `Document`, and
    /// because §14.8.2.5.1 makes the logical content order the order of a depth-first traversal:
    /// a wrapper holding only the sources' `Document`s, with another source's elements after it,
    /// would read a merge of A, B and C as A, C, B. Table L.2 lists `Document`, `Part`, `Sect`,
    /// `Div` and the rest among a `Document`'s children at `0..n`, and an element in PDF 1.7's
    /// namespace is outside the annex, whose rules bind parents and children "in the standard
    /// structure namespace for PDF 2.0" (ADR 9095).
    ///
    /// # Errors
    ///
    /// [`Refusal::Assembly`] where the numbering is spent.
    pub(super) fn wrap_documents(&mut self, host: &mut dyn Host) -> Result<(), Refusal> {
        let sources: BTreeSet<usize> = self.tops.iter().map(|(at, _)| *at).collect();
        if sources.len() < 2 {
            return Ok(());
        }
        let mut holding: BTreeSet<usize> = BTreeSet::new();
        let mut documents = 0_usize;
        for &(at, id) in &self.tops {
            let Some(document) = host.source(at) else {
                continue;
            };
            let Some(tree) = Tree::of(document) else {
                continue;
            };
            let Object::Dictionary(element) = document.value_of(id) else {
                continue;
            };
            if tree.standard_role(document, &element) == Some(StandardType::Document)
                && tree.in_pdf_2_0_namespace(document, &element)
            {
                holding.insert(at);
                documents = documents.saturating_add(1);
            }
        }
        if holding.is_empty() {
            return self.wrap_for_part_1(host, &sources);
        }
        let namespace = Some(self.pdf_2_0_namespace(host, &holding)?);
        let id = host
            .reserve_slot()
            .map_err(|why| Refusal::Assembly(why.to_string()))?;
        self.wrapper = Some(Wrapper {
            id,
            namespace,
            documents,
        });
        Ok(())
    }

    /// Plans one `Document` stating no namespace, PDF 1.7's, around every top-level element, where
    /// those elements come from more than one source, none is a PDF 2.0 `Document`, and a source
    /// claims ISO 14289-1.
    ///
    /// Part 1 section 7.1 asks that content be "tagged as defined in ISO 32000-1:2008, 14.8", whose
    /// 14.8.4.2 says the structure tree root "shall have only one child in its K (kids) array".
    /// ISO 32000-2 has no such sentence for PDF 1.7 elements (ADR 1474 leaves them unwrapped),
    /// so the wrapper is written only where the output may keep a part 1 claim (ADR 4888). A
    /// source whose own root held several crosses as written, which is ADR 0821 section 2's
    /// distinction again: the clause binds the file that held them.
    fn wrap_for_part_1(
        &mut self,
        host: &mut dyn Host,
        sources: &BTreeSet<usize>,
    ) -> Result<(), Refusal> {
        let part_1 = sources.iter().any(|at| {
            host.source(*at)
                .and_then(pdf_model::pdfua::Claim::of)
                .is_some_and(|claim| claim.part_number() == Some(1))
        });
        if !part_1 {
            return Ok(());
        }
        let id = host
            .reserve_slot()
            .map_err(|why| Refusal::Assembly(why.to_string()))?;
        self.wrapper = Some(Wrapper {
            id,
            namespace: None,
            documents: 0,
        });
        Ok(())
    }

    /// A reference to a PDF 2.0 namespace dictionary the output's root lists.
    ///
    /// Table 355 makes an element's `/NS` "\[a]n indirect reference to a namespace dictionary", and
    /// §14.8.6.2 that an element in an explicit namespace has "that namespace ... identified in
    /// the structure tree root dictionary's Namespaces array entry". A source that holds a PDF 2.0
    /// element in conformance with that already lists one, carried into the output's array by
    /// [`Carry::read_root`], so the first such entry is reused; only where no source lists one —
    /// every element reaching the namespace by a role map whose target dictionary the root does
    /// not list — is a dictionary written and added to the array.
    ///
    /// # Errors
    ///
    /// [`Refusal::Assembly`] where the numbering is spent.
    fn pdf_2_0_namespace(
        &mut self,
        host: &mut dyn Host,
        sources: &BTreeSet<usize>,
    ) -> Result<Object, Refusal> {
        for &at in sources {
            let listed = {
                let Some(document) = host.source(at) else {
                    continue;
                };
                let Some(root) = structure_root(Some(document)) else {
                    continue;
                };
                let Object::Array(items) = document.get_key(&root, "Namespaces") else {
                    continue;
                };
                items
                    .iter()
                    .find(|item| {
                        item.as_reference().is_some()
                            && document.resolve(item).as_dict().is_some_and(|space| {
                                pdf_model::structure::Namespace::read(document, space)
                                    .is_some_and(|space| space.name == STANDARD_NAMESPACE_2_0)
                            })
                    })
                    .cloned()
            };
            if let Some(item) = listed {
                return Ok(host.carry_value(at, &item));
            }
        }
        let id = host
            .reserve_slot()
            .map_err(|why| Refusal::Assembly(why.to_string()))?;
        let mut space = Dictionary::new();
        space.insert(
            Name::new(&b"Type"[..]),
            Object::Name(Name::new(&b"Namespace"[..])),
        );
        space.insert(
            Name::new(&b"NS"[..]),
            Object::String(STANDARD_NAMESPACE_2_0.as_bytes().to_vec().into()),
        );
        host.place_object(id, Object::Dictionary(space));
        self.lists
            .entry("Namespaces")
            .or_default()
            .push(Object::Reference(id));
        Ok(Object::Reference(id))
    }
}
