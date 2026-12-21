# Review 3172 — the PDF/A validator's structure, metadata and interaction rows against ISO 19005

2026-12-21. A read-only audit of `pdf-archive`'s rows for file structure, metadata, interaction and the
document level, and of the converter's remedies behind them that review 3166 did not read. It audits
`9a33122af`, the converter's stack before it was brought to main, and was worked in the worktree
`pdf-viewer-audit3172`. Nothing was built or run. Each finding is evidence from reading the code against
the clause, and names the failing test a fix round writes first. ISO 19005 is paraphrased, never quoted.

Findings: [`findings.json`](3172-validator-structure-metadata-and-interaction-audit/findings.json),
`3172-V01` to `V26`: **26 findings: 1 high, 11 medium, 14 low.**

## The questions, answered

- **Does a breaking file pass, or a conforming one fail?** Both, in the places below. Seven findings fail a
  conforming file (V01, V03, V09, V10, V12, V13, V23). The worst is V01: a signature with much room
  reserved can fail on its own valid hexadecimal string.
- **Is each row asked of the right edition and level?** Yes, for every row read. No row is asked where its
  clause does not stand, and none was found missing at a level where it does. V04 is one sentence of ISO 32000-2
  that part 4 takes in and the row does not ask.
- **What does a row do with an object it cannot read?** Most report it or leave it to the row whose subject
  it is. Six take a value of the wrong type for an absent one or skip it (V05, V07, V15, V16, V18, V19).
- **Does a walk stop at a bound without saying so?** Yes, in five findings (V06, V17, V20, V21, V25), and V09
  stops and fails the file. The crate has the means, a cut that prints as "not fully read", and these places
  do not use it.
- **Do the coverage table's claims match the checks?** The entries read do. Four comments beside the rows do
  not (V24).
- **Do the remedies meet the clause and say the loss?** Those read do. Each reads its own output back, and
  the whole output is validated again. V12 makes one remove a property that conforms, V15 leaves one
  entry unwritten, and V11 makes one refuse a file it could convert.

## The findings

| id | severity | what |
|---|---|---|
| V01 | high | A hexadecimal string longer than 64 KiB is judged on its first part. |
| V02 | medium | No row about values reads the trailer. |
| V03 | medium | A file identifier written as a reference fails. |
| V04 | low | PDF 2.0's 16-byte identifier floor is not asked at part 4. |
| V05 | low | A catalog `/Version` that is no name passes. |
| V06 | medium | The last `endobj` before a long cross-reference table is never judged. |
| V07 | low | The UTF-8 row misses structure types and namespace role maps. |
| V08 | low | The CID limit misses fonts written in place. |
| V09 | low | A page tree deeper than 64 levels fails on a right `/Count`. |
| V10 | low | A null or dangling `/Parent` in the root fails. |
| V11 | low | The repairs' stream walk ignores inherited resources. |
| V12 | medium | A stream's own schema description loses to the catalog's, and the converter cuts the property. |
| V13 | medium | Two schemas' types of one name are taken for one. |
| V14 | medium | A described Integer, Date or Boolean may state anything. |
| V15 | low | A metadata stream may leave out `/Subtype`. |
| V16 | low | A schema's lists may be text or a bag. |
| V17 | medium | Action chains and deep outlines stop in silence. |
| V18 | medium | A signature widget on no page needs no appearance. |
| V19 | low | A 3D stream behind a reference dictionary is not judged. |
| V20 | medium | Two level A rows ignore that the structure walk was cut. |
| V21 | medium | What the embedded file row could not decide passes without a word. |
| V22 | low | Files embedded through `/RF` are not judged. |
| V23 | low | A dangling reference in `/OCGs` counts as a group. |
| V24 | low | Four comments say what is not so. |
| V25 | medium | Five bounds of the reader are logged and never printed. |
| V26 | low | The version survey calls itself complete over an object it skipped. |

## Looked wrong, and holds

- The PKCS#7 row tolerates zero bytes after the object. They are the room a producer reserved, not a value.
- The annotation flag rows treat `Popup` as each part does, and a button's appearance may be a dictionary
  of states.
- The end-of-file, header and cross-reference keyword rows read the bytes their clauses name. 2341-A01
  and A02 are fixed.
- A `Crypt` filter with no name is `Identity` by the base standard's default, and passes.
- The document scripts' name tree and the `/Order` walk both record their cut.
- An embedded file that states its part and no conformance level is held to the weakest level, and
  still fails for the missing level.
- A packet that cannot be read fails the identification rows as well as its own. That is two rows for one
  fault, and no silence.
- A type with no fields fixes no form (ADR 6559), and a type nothing defines is another row's finding.
- Part 4's revision year is 2020 alone.
- The parent tree row reports its own bounds as findings.
- Restating UTF-16 as UTF-8, a NUL `begin`, a bag of one item as an ordered array and an array of one as its
  item lose nothing the packet said. Each is read back and dropped if it does not answer the row.
- The rebuilt parent tree starts its keys past every key any object states, and changes no entry that was
  right. The role map remedy refuses where the walk was cut.
- Writing the final digit of an odd hexadecimal string changes no value (ISO 32000-2 7.3.4.3).
- A week date that mixes the basic and the extended form passes the date reader. No producer writes one, so
  it is not filed.

## What was read

Whole, but for their test modules, in `pdf-archive`: `table/file_structure.rs`,
`file_structure/parent_tree.rs`, `table/metadata.rs`, `table/interaction.rs`, `interaction/pkcs7.rs`,
`table/document_level.rs`, `iso_8601.rs`, `withdrawal.rs`, `editions.rs`, `version_survey.rs`,
`clarification.rs`, `repairs.rs`, `whole_read.rs`, `examination.rs`, `finding.rs`, `lib.rs`, `table.rs` and
`target.rs`; and `report.rs` to 412.

Whole, but for their test modules, in `pdf-archive-convert`: `decision/metadata.rs`,
`decision/files_and_structure.rs`, `decision/annotations_and_attachments.rs`, `prepare/metadata.rs`,
`rewrite/attachments.rs`, `rewrite/catalogue.rs`, `tagged.rs`, `roles.rs`, `parent_tree.rs`,
`hexadecimal.rs`, and `languages.rs` from 195 (3166 read its start).

In part: `pdf-archive`'s `requirement.rs`, `coverage.rs` (its subclause entries and the heads of its
sentence tables), `unjudged.rs`; `pdf-model`'s `outline.rs` (`level` and `read_item`), `structure.rs` (the
walk and its answer) and `page.rs`, and `pdf-syntax`'s `lexer.rs` (the hexadecimal reader), where findings
led.

Not read: the test modules, so a test may already hold a reading a finding questions; the sentence tables
of `coverage.rs` line by line; `prepare/metadata/named_types.rs` and `extension_container.rs`; the graphics
and font rows; and the history of the audited files since 2026-12-04, which was listed and not read change
by change.

Not re-filed: 3166-A13 (the field walks at 32 levels), which V17 extends to actions and outlines, and
2320-L04, 2370-T10, 2384-C04, 2384-C05 and 2500-W13.

## Fix groups, in order

1. **F1-the-file-structure-rows**: V01 to V11. Owns `pdf-archive`'s `table/file_structure.rs`, and
   `pdf-archive-convert`'s `hexadecimal.rs` and `languages.rs`.
2. **F2-the-metadata-rows**: V12 to V16. Owns `table/metadata.rs`, `prepare/metadata.rs`, and
   `Rewrite::MetadataStreamType` in `rewrite.rs`.
3. **F3-the-interaction-and-document-rows**: V17 to V23, and V24's three comments in `interaction.rs`. Owns
   `table/interaction.rs`, `table/document_level.rs`, `decision/annotations_and_attachments.rs`, and
   `pdf-model`'s `outline.rs` and `structure.rs`. It shares `table/interaction.rs` with 3166's F4, so one
   round takes both.
4. **F4-the-reader-s-bounds**: V25, V26, and V24's entry in `withdrawal.rs`. Owns `repairs.rs`,
   `version_survey.rs`, `withdrawal.rs`, `pdf-model`'s `repair.rs`, `page.rs` and `content/reader.rs`,
   `pdf-font`'s `repair.rs` and `loading.rs`, and `pdf-syntax`'s `repair.rs` and its two sites.

The groups own different files and can run beside each other. F1 and F3 each add a cut class to the reader's
bounds; where they need one in a `repair.rs`, F4 goes first or they add the line in their own crate.

## Questions

None. Every finding follows from a clause or from a decision already recorded.
