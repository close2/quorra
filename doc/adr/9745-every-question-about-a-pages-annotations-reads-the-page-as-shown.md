# 9745 — Every question about a page's annotations reads the page as shown

Session 3222. Status: **accepted**, built in `crates/pdf-model/src/view/{annotations,comments,markup}.rs`,
`crates/pdf-model/src/tab_order.rs` and `crates/viewer-core/src/viewer/{answers,geometry,pointer}.rs`. Context: an audit of the
windows; ADRs 8125, 8126 and 8165; ISO 32000-2 §12.5.1, §12.5.6.2, §12.5.6.6, §12.5.6.15.

ADR 8165 sent the readers of a page's annotations through `ViewState::shown_on`: less what a person deleted, moved where they
moved it, and what they added. Readers that look an annotation up **by its object**, or walk `/Annots` for one, were left on the
file:

- the free text editor opened where an annotation had been, and on one that was gone;
- the files panel listed the file of a deleted attachment annotation;
- Tab passed over a note added this session, and the focus ring stayed where a moved annotation had been;
- a reply was placed by the old rectangle of what it answers, and an imported reply was joined to an annotation the same save
  frees.

**`ViewState::dictionary_shown` is `as_shown` for a reader that holds an object and no dictionary**, and
`pdf_model::view::rectangle_on` is where one page shows one annotation. The gates `annotation_present` and
`annotation_interacts` ask the first, so what a person deleted is not present to anything that asks them.

**A focused annotation on no page now placed has no ring.** The rectangle was drawn against the current page's origin where the
annotation was on none; `rectangle_on` answers for the page that shows it or not at all.

**The files panel leaves out what was deleted and adds nothing.** A file attached to a page this session is listed by
`ViewState::attachments` already.
