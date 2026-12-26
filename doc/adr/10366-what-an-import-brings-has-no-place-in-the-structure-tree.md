# 10366 — What an import brings has no place in the structure tree yet

Status: accepted, 2026-12-26. ISO 32000-2 §12.7.8.3.3, §14.7.5.4 (Table 359); ISO 14289-1 section 7.1. Code: `write_appended_pages` in
`crates/pdf-model/src/view/writing.rs`, `read_annotation` in `crates/pdf-model/src/forms_data.rs`, `fdf_annotation` in
`crates/pdf-model/src/submission.rs`. Test: `crates/pdf-model/tests/claim_beside_an_import.rs`.

## Context

Form data can add a page made of a template, and annotations. Two things went wrong where the document is tagged:

- **The page.** Its content is in no structure element of the document. The save kept the document's PDF/UA claim, which says all content is tagged. The
  transform that inserts the same page has always taken the claim out.
- **An annotation.** It may state `/StructParent`, "The integer key of this object's entry in the structural parent tree." That tree is its own file's. Kept, the
  key named a stranger in the target: a paragraph, for the lowest numbers.

## Decision

**A page that was added takes the claim with it**, for the reason `Unshown::PagesCarriedUntagged`, which the person is told.

**`/StructParent` crosses in neither direction.** An imported annotation is read without it, and is given a key and an element as one a person draws is. An
annotation written into form data leaves it out beside `/P`, for the same reason: it speaks of a file the data is not part of.

## Rejected

Tagging the added page. What its content means is its producer's to say, and an element invented for it would be a claim nobody checked.
