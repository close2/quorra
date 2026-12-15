# 7797 — Chapter 27's reader moves into `xfa-form`, one parser for both forms

Session 2949. Status: **accepted**. Context: ADR 4277 (`xfa-form` names no PDF type), ADRs 1634 and
3621 (the subset and its repairs), `doc/todo/78` section 4b. It moves no ledger row.

- **What moved.** `pdf_model::rich_text`'s `markup` (XFA 3.3 chapter 27's XHTML subset walked into
  paragraphs of styled runs) and `style` (its CSS2 declarations and what each computes to) are now
  `xfa_form::rich_text::{markup, style}`, unchanged but for their visibility and their repairs. Both
  were already written against XFA's chapter and held no PDF type; the template's `exData` of
  `text/html` (page 708) is the same grammar a field's `/RV` and an annotation's `/RC` name, and the
  layout that sets it lives in `xfa-form`, which may not depend on `pdf-model` (A1607). A second
  parser in `xfa-form` would have been two readings of one chapter.
- **`pdf-model`'s paths stay.** `pdf_model::rich_text` re-exports the two modules
  (`pub(crate) use xfa_form::rich_text::{markup, style}`), so every reader inside `pdf-model` —
  the appearance layout, `span`, the popup, XFDF, the scripts' queries, PDF/UA — and every public
  item `pdf_model::rich_text` already had keeps its path; a fuzz target written against
  `pdf_model`'s rich text compiles unchanged.
- **Repairs are named by the caller.** `markup::parse_noting` returned `pdf_syntax::RepairClass`es,
  which `xfa_form_boundary.rs` forbids in this crate. It now returns `markup::ReadPast`
  (`Malformed`, `AttributeUnusable`), and `pdf_model::rich_text::repair_class` maps them to
  `model/rich-text-malformed` and `model/rich-text-attribute-unusable` where a document is held —
  the classes, their sites and their counts are as before. XFA's layout, which holds no document,
  declines what is malformed by name (ADR 7798).
- **XML references** go through `xfa_form::xml::unescape_noting`, the one function every XML
  reader of the workspace already called through `pdf_model::xmp` (ADR 3795).
- **The ledger** row §12.7.4.3 names the two files at their new paths.
