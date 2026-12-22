# Review 3186 — trains M and N read as changes, before they land

2026-12-22. A read-only audit of `git diff cf40bc312..a7fe62cdd`: rounds 3161, 3160, 3162, 3163, 3164 and
3165 (train M) and 3177, 3175, 3176 and 3178 (train N), as they stand together at `a7fe62cdd`. It was worked
in the worktree `pdf-viewer-audit3186`. Nothing was built or run. Each finding is evidence from reading the
code, and each names the failing test a fix round writes first.

Findings:
[`3186-trains-m-and-n-read-as-changes-audit/findings.json`](3186-trains-m-and-n-read-as-changes-audit/findings.json),
`3186-M01` to `M05`: **5 findings: 1 high, 2 medium, 2 low.**

## The question

Each round was gated alone. What no gate had read is the ten together, and each repair as a change: whether
two of them met in one function, list, numbering or report; what a repair broke or made unreachable; what is
said when a new bound cuts; whether a new test would have failed on the old code; whether a person's work is
still kept; and whether a record says something the merged code does not do.

## The findings

| id | severity | what |
|---|---|---|
| M01 | high | ADR 9558 took the depth bound off the validator's and the converter's walks of `/Kids` and `/Next`. Only references are remembered, so a direct dictionary in an array that it names itself is entered for ever: a file of a few hundred bytes hangs a validation, a conversion and a window's archiving. |
| M02 | medium | The password typed into one document's field is held by the window under the field's name alone. In a second tab with the same form, the next key writes it into that document. |
| M03 | medium | In an XFA form a line no longer ends at a soft hyphen where the letter after it is wider than the hyphenation mark; a word can be broken there with no mark at all. |
| M04 | low | Undoing everything leaves a document marked unsaved where its scripts set a field as it opened, against ADR 9527. |
| M05 | low | A small line close under a large title is joined to it in a copy and a search (`Titleby`), against ADR 9482's own consequence. |

Each is one round's repair with a defect of its own. No two rounds were found to have met badly: the
interpreter's and the grammar's repair classes, the converter's profiles and decisions, the save's numbering
and the unsaved mark each read as their records say in the merged text, but for M04.

## Alarms that did not stand

- **A stopped page said to leave a `q` open.** `run_from` answers nothing where a budget or a cancel ends it,
  so `report_leftover` is reached only at the stream's own end.
- **The unsaved mark's cost over a large attachment.** The bytes are shared, and the comparison is in
  proportion to the work, as ADR 9527 says.
- **XFA's `matchTemplate` search for data bound elsewhere**, a pass over the form's nodes for each container.
  It runs once where a container's data is spent, and the resolution of the reference before it costs as much.
- **A button group whose data value is empty turns a default button off.** Page 196 has the fields rely on the
  group's value, and an empty value is one.
- **A blank last page of a duplex form.** Page 306's Example 8.27 lays it down.
- **`xmp:ModifyDate` where `/ModDate` is written as null.** The refusal is older than the range and is said.
- **The pour's end.** Each way round `bands` was followed: a band that takes nothing is followed by one that
  takes something, a break is taken where the pour stands, and every page is charged.
- **The winding bound.** A sample's running total cannot pass the count of triangles drawn, and both sites
  that hold a count ask it.

## What was read

- The ten records and the ADRs they name (9479 to 9558 in the range), some only as far as their decision.
- Whole or nearly so: `xfa-form`'s `layout/paginate.rs`, `layout/cuts.rs`; `viewer-ui`'s `typing/obscured.rs`;
  `pdf-model`'s `view/work.rs`; the relevant parts of `viewer-core`'s `open/{edits,destinations}.rs`,
  `viewer/{editing,navigation,outcomes,scripts}.rs`, `layout.rs` and `select.rs`.
- As changes, with the functions around them: the rest of `xfa-form`'s, `pdf-model`'s, `pdf-colour`'s,
  `pdf-syntax`'s, `pdf-signature`'s, `pdf-transform`'s, `pdf-archive`'s and `pdf-archive-convert`'s sources and
  the nine profiles; `viewer-host`; `pdf-render`'s `collapsed.rs`; `raster-gpu`'s `winding.rs` and `encode/`.
- Tests: the new files of `pdf-archive-convert` and `viewer-core` in the range and most of `pdf-model`'s; of
  `xfa-form`'s, `sets.rs`, most of `displayed.rs` and `progress.rs`; the two new fuzz inputs.

**Not read**, and no claim is made of it: most of `one_numbering_per_save.rs`; the ends of `progress.rs`
and `displayed.rs`; the tests changed by a line; the comment changes of `pdf-font`; and the six audit
records of the range, which change no code. The ledger was read as its changed words, not row by row. No subagent was used.

What rounds 3180, 3181, 3182, 3184 and 3185 hold was not filed again. No question is filed.

## Fix groups, in order

1. **G1-the-field-and-action-walks** (M01): `pdf-archive/src/table/interaction.rs`,
   `pdf-archive-convert/src/signatures.rs`, `tests/archive/deep_field_trees.rs`. Before train N lands.
2. **G2-the-password-and-the-tabs** (M02): `viewer-ui/src/bin/quorra/app.rs`,
   `typing/{obscured,aiming}.rs`, `window/headless.rs`.
3. **G3-the-soft-hyphen** (M03): `xfa-form/src/layout/text.rs`.
4. **G4-the-replay-after-an-opening** (M04): `viewer-core/src/open/edits.rs`,
   `pdf-model/src/view/work.rs`, `viewer-core/tests/unsaved_mark.rs`.
5. **G5-the-line-break** (M05): `pdf-model/src/content/text/readback.rs` and its tests.

No two groups share a file, so all five can run beside each other.
