# 9586 — An identifier inside a form is looked up in the form's own parent tree entry

Status: accepted. Session 3182. Review 3171 finding T03. Clauses: ISO 32000-2 §14.7.5.4; ISO 19005-2 section
6.2.11.7.3.

§14.7.5.4 makes a marked-content identifier an index into the parent tree entry of the content stream it stands
in: the page's `StructParents`, or a form `XObject`'s own. The survey kept the page and the identifier, and the
private-use row read the page's entry for both, so a form's identifier 0 was answered by whatever element owns the
page's. **The stream now travels with the identifier** (`MarkedIdentifier`). A form stating no `StructParents`
gives its identifiers no element, and an identifier opened on the page still encloses what a form shows.

Test: `an_identifier_inside_a_form_is_the_forms_own`.
