# 9358 — `as-if-printed` keeps a tagged document's forbidden-annotation marks outside its tree

Status: accepted. Session 3145. A follow-on to ADR 8942; answers `doc/questions/A2596` (Q2596 option 1). Clauses:
ISO 19005-2 and ISO 19005-4 section 6.3.1 (paraphrased: a conforming file holds no annotation of the subtypes they
list); ISO 32000-2 §14.8.2.2.2, §12.5.5.

## Context

ADR 8942 made `as-if-printed` keep the marks a forbidden annotation drew, back on the producer's page or on an
appended one, and take the annotation alone, `on-failure = "discard"`, where no page carries its marks. In a tagged
document no page did: the marks stand on an appended page, as an artifact outside the structure tree, only behind the
loss `tagging-of-preserved-marks` (ADR 3509), which the profile did not take. So at PDF/A-2b and part 4 every
forbidden annotation of a tagged document went with its marks.

## Decision

`doc/profiles/as-if-printed.toml` states `tagging-of-preserved-marks = "discard"` in `[profile]`, as `as-shown` does.
The owner's reading (A2596, adopting Q2596's recommendation): the profile's yardstick is a print scanned back in, which
carries the marks and no structure tree, and the profile already accepts an appended page for an untagged document's
marks, so the tree is the only new loss and it is one paper never had.

- At PDF/A-2b and every PDF/A-4 flavour a tagged document's forbidden annotations go and their marks stand on an
  appended page enclosed as §14.8.2.2.2's generic artifact; the report and `xmpMM:History` name the loss per page.
- The appended page is content the tree does not describe, so a PDF/UA claim the document made is removed and the
  accessibility settlement names `preserved-as-page` as the reason (`accessibility::bearing`). This is Q2596 option
  1's stated consequence; A2596's transcribed reading line, which says the claim is not cut because no page is
  appended, describes the old behaviour and is not what the key does.
- Level A and Level U keep the refusal whatever the profile says (A1011, Q1023): there each such annotation still
  takes the row's second step and is named with its marks not kept.

## Consequences

- An annotation of a tagged document is now named with its marks not kept only at Level A and Level U, or where its
  marks cannot be composed at all (ADR 8942's other cases).
- Tests: `tests/archive/marks_no_page_carries.rs`
  (`as_if_printed_keeps_a_tagged_documents_marks_on_an_appended_page_outside_its_tree`, replacing the test of the
  old discard) and `tests/archive/pdf_ua.rs` (`a_tagged_documents_marks_kept_by_as_if_printed_take_the_claim`).
