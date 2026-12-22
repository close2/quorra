# Review 3223 — each requirement traced from the clause to the code: what review 3202 left

2026-12-22. A read-only audit at `4270a794a`, worked in the worktree `pdf-viewer-audit3223`. Nothing was built or run, so
no finding was shown by a run; each states the test a fix round writes first.

Findings: [`findings.json`](3223-requirements-traced-from-the-clause-to-the-code-audit/findings.json), `3223-T01` to
`T28`: **28 findings: 1 high, 9 medium, 18 low.**

## The question

The ledger's checker proves that a row's citations exist, and review 3202 asked whether the changed rows are true. This
asks the other way round: take a clause's `shall`s and its table's keys, find the line that does each, and ask what that
line does with the forms and the absences the clause allows.

## Where the findings gather

- **A document that stops the program** (T01). A shading's `/Coords` with an element that is not a number is measured
  before the element is dropped and indexed after. The release profile aborts on a panic. Every other literal index into
  a collected vector was listed by script and read; this is the only one a document reaches.
- **Two readers of one entry that disagree** (T03, T05, T13, T15, T19, T21, T25, T26). A signed field that inherits `/FT` is seen by the walk that enforces locks and not
  by the one that lists signatures (T15).
- **A legal indirect object not followed** (T06, T10, T18, T19, T27). The store of validation data in the standard's own
  example is the largest: added to a certified document as the example writes it, it makes the certification unrankable
  (T10).
- **A list numbered, or an array read, after what was dropped from it** (T07, T09, T24; T01 is the same fault with a
  worse end). ADR 3416 refused this for `/Rect`, and these readers still do it.
- **A condition of the clause left out** (T11, T20, T22). A rule for types that may be inline is applied to two that may
  not; an entry for JPEG 2000 images is obeyed on others; an unknown entry that must be honoured is passed over.
- **A person told something false, or not told** (T04, T16, T23).

A check could hold two of these. `filter_map` over an array whose length or places matter can be listed by script, and
so can `Object::Reference` or `as_array` asked of `Dictionary::get` where the clause does not demand a direct object. That is
a proposal, not a finding.

## The findings

| id | severity | clause | what |
|---|---|---|---|
| T01 | high | 8.7.4.5.3, 8.7.4.5.4 | a `/Coords` element that is no number aborts the program |
| T02 | medium | 12.5.6.2 | four of fourteen markup subtypes open no window of their own |
| T03 | medium | 12.7.5.2.3 | a button with `/V` and no `/AS` is on, and drawn as nothing |
| T04 | medium | 12.7.8.3.2 | an FDF's parent fields are called missing, and what they state is dropped |
| T05 | low | 12.7.4.2 | an empty `/T` is a level in the document and none in an FDF |
| T06 | low | 12.7.6.2, 12.7.6.3 | a field name that is an indirect string names nothing |
| T07 | low | 12.6.4.7 | a thread's number counts only the threads that were read |
| T08 | low | 12.4.4.2 | a navigation node's `/Prev` is not read |
| T09 | low | 7.9.5 | the row names one route for rectangles; there are four, and two shift |
| T10 | medium | 12.8.2.2, 12.8.4.3 | added validation data makes a certification unrankable |
| T11 | medium | 14.8.4.1 | a table's caption is read as inline |
| T12 | medium | 14.13.5 to 14.13.7 | files of an element, an XObject or marked content cannot be reached |
| T13 | low | 9.10.3 | a range's surplus destinations map codes of their own |
| T14 | low | 14.8.5.5, 8.8.1, 12.7.5.2.3, 12.5.6.15 | four statements that are not true |
| T15 | medium | 12.8.1, 12.7.4.1 | a signature under an inherited `/FT` is not listed |
| T16 | medium | 7.7.3.2 | pages past an understated `/Count` are lost without a word |
| T17 | medium | 9.7.5.3 | a CMap whose dictionary omits `/WMode` loses its vertical text |
| T18 | low | 12.7.8.3.2 | references into the FDF are written into the document |
| T19 | low | 14.4 | an indirect `/ID` loses the permanent identifier on a save |
| T20 | low | 8.9.5.1, 11.6.4.3 | `/SMaskInData` is obeyed on an image that is not JPEG 2000 |
| T21 | low | 7.6.4.1 | a mistyped password ends the attempt |
| T22 | low | 13.2.2 | an unknown entry that must be honoured is played past |
| T23 | low | 12.11.2 | two requirements are called unmet for reasons that have gone |
| T24 | low | 12.5.6.5 | a link's `/QuadPoints` shift past what is no number |
| T25 | low | 11.6.5.2 | a short soft mask is opaque on one route |
| T26 | low | 12.3.5 | a portfolio's order and its column read two lengths |
| T27 | low | 12.8.2.4, 12.5.5 | two readings behind the verdicts stop at a reference |
| T28 | low | 12.7.6.2 | an XFDF's carriage returns and control characters |

## Tried and dropped

- **Held already.** A self-closed `<br/>` (3206-W09), shifted `/GPTS` pairs (3199-D04), a resource category that is a
  reference (3211-I04) and a real where a table types an integer (3202-L05). Each was found again here from its clause.
  3211-I15 holds a soft mask's `/BC` beside an unreadable `/CS`. The same line drops it beside an absent one, where
  the report says the group is composited in device RGB; one fix answers both.
- **`/RI` passed over in an uncoloured cell** (§8.6.8). The table does not list it, and the code argues it from the operator.
- **`/ListNumbering` read without inheritance** by the PDF/UA check. ISO 14289-2 asks that it "be present on the respective
  L structure element", which an inherited one is not.
- **A popup's own entries where its parent states none** (Table 186). "Override" can be read either way, and the module says
  which way it reads it.
- **An import whose file name is neither FDF nor XFDF is declined by its name.** §12.7.6.4's row says so.
- **§12.8.3's prohibitions for a document timestamp's dictionary** are the writer's.
- **A malformed form `/Matrix`** is read as far as it goes and said, which T09 leaves alone but for the shift.

## What was read, and what was not

Nineteen sweeps each took a set of clauses with the files that do them, read the clause text and traced its `shall`s and
table keys. **Every finding filed was then read again here**, in the code and in the clause, and tried against the row, the
ADRs and the open findings. `composite.rs` was read whole here and gave T17. What the sweeps called sound was not
read a second time, so "traced" below is as good as a sweep's reading. The open findings were compared by summary.

**Traced.** 7.2, 7.3, 7.4.1 to 7.4.10, 7.5, 7.6, 7.7.2 to 7.7.4, 7.8 to 7.12; 8.4 to 8.11; 9.2 to 9.10; 10.3 to 10.5 and
10.8; 11; 12.2 to 12.11; 13.2 to 13.4 and 13.7; 14.3, 14.4, 14.6 to 14.9, 14.11.2, 14.11.5, 14.12, 14.13; annexes D, L and O,
and F's reader.

**Not read, and so remaining:**

- **pdf-syntax**: `file.rs`, the pump and the LZW and Flate bodies of `filter.rs`, the lazy sections of `xref.rs`, the
  linearised writer and the hint tables (F.4).
- **pdf-model**: `variable_text.rs` 2550 to 3500, parts of `submission.rs`, most of `xmp.rs`, `content/divide.rs`, `content/markless.rs`, `content/transparency/press.rs`,
  `content/text/word_gaps.rs` and `end_object.rs`, `media/rich_media/`, most of `media/form_clip.rs`,
  the geospatial projections.
- **pdf-font**: `loading/`'s `drawing.rs`, `program.rs`, `substitution.rs` and `findings.rs`, and parts of `loading.rs` and `codes.rs`.
- **pdf-signature and pdf-pki**: `verdict/`, `policy_rules/`, `signature.rs` 2040 to 3380, and all of `pdf-pki`.
- **The codecs' own decoders**, part of `mask_cache.rs`, and `viewer-host`'s sound modules.
- **viewer-accessibility** and most of `viewer-core`'s `accessibility.rs` and `select.rs`.
- Clause 14.8.5.4's layout attributes one by one, 14.10, 13.6, 10.6, 10.7, and annexes E, I, K and Q.

No corpus was searched for witnesses, so no severity rests on how common a file is.

## Fix groups

1. **G1-shading-coords** (T01): `pdf-colour`'s `shading.rs`. First, and small.
2. **G6-signatures** (T10, T15, T27): `pdf-signature`'s `revision.rs` and `signature.rs`.
3. **G3-forms** (T03, T04, T05, T18, T28): `pdf-model`'s `forms_data.rs`, `appearance.rs`, `annotation.rs`, `form.rs`, `xfdf.rs`,
   `submission.rs` and `view/`'s field tables. T03 changes point 1 of ADR 3416, so it needs an ADR of its own. It shares `appearance.rs` with 3211's F6-field-text.
4. **G12-page-tree** (T16): `pdf-model`'s `page.rs`.
5. **G9-fonts** (T13, T17): `pdf-font`'s `tounicode.rs` and `composite.rs`; with 3203's G5-tounicode-ranges.
6. **G7-structure** (T11): `pdf-model`'s `structure.rs`.
7. **G8-associated-files** (T12): `pdf-model`'s `attachment.rs`, `viewer-core`'s `viewer/answers.rs`; after 3218-H02.
8. **G2-annotations** (T02, T24): `pdf-model`'s `popup.rs` and `link.rs`, `viewer-core`'s `interact.rs`.
9. **G4-actions** (T06, T07, T08): `pdf-model`'s `action.rs`, `article.rs` and `navigation.rs`, `viewer-core`'s `presentation.rs`.
10. **G13-identifiers** (T19): `pdf-syntax`'s `write.rs` and `serialize.rs`, `pdf-model`'s `submission.rs`, `forms_data.rs`,
    `file_spec.rs` and `reference.rs`; after G3.
11. **G14-image-masks** (T20, T25): `pdf-model`'s `image/mask.rs`, `device_scale.rs` and `soft_mask.rs`.
12. **Small ones**: G15-encryption (T21, `crypt.rs`), G16-media (T22), G17-requirements (T23), G18-collection (T26).
13. **G5-rectangles** (T09): `page.rs`, `content/xobject.rs`, `content/pattern/tiling.rs`; after G12.
14. **G11-words** (T14): the ledger, `content/xobject.rs` and `form.rs`; last, after G3 and G5.

Groups 1, 2, 4 to 9, 11 and 12 share no source file with each other. Each also corrects its own rows of the ledger.
