# Review 3166 — the PDF/A converter's decisions, profiles and statements against ISO 19005

2026-12-21. A read-only audit of `pdf-archive-convert`'s decisions, remedies, configuration, statement
page and report, and of the nine shipped profiles, with the emphasis on what was written since
2026-12-04. It audits `9a33122af`, the converter's stack before it was brought to main, and was worked in
the worktree `pdf-viewer-audit3166`. Nothing was built or run. Each finding is evidence from reading the
code against the clause, and names the failing test a fix round writes first.

Findings: [`3166-converter-decisions-and-statements-audit/findings.json`](3166-converter-decisions-and-statements-audit/findings.json),
`3166-A01` to `A14`: **14 findings: 1 high, 8 medium, 5 low.**

The audited commit does not hold main's round 3135 (ADR 9278, the losses named in `xmpMM:History` by one
rule). That question was therefore answered from main's copy. The differences between the two in the
files the findings name were read, and none removes a finding.

## The questions, answered

- **Does each remedy leave a file that meets its clause, with no other broken?** For the rows read, yes.
  Every output is validated again at the same target before it is written, so a remedy that fell short is a
  refusal and not a false claim. The exception is what the validator itself does not reach (A13).
- **Is every loss said, and nothing said that did not happen?** No, in both directions. The appended page
  states losses the decision says did not happen (A03). A second pass's loss can be hidden (A09), a
  relocated mark's blend mode goes unsaid (A02), and the printed report leaves out lists its own sentences
  promise (A10, A11). The exit status tells no loss at all (A14, Q2666).
- **Does each profile do what it says?** Three rows do not: only-metadata-loss's `stop` is overridden at
  PDF/A-2a (A06), as-shown recolours marks on the screen (A07), and no-data-loss removes hidden annotations
  with their text (A08).
- **Does a remedy invent marks?** None composes new content past the ratified amendments. One relocates a
  producer's marks that the page never showed (A01), which breaks the amendment's own ground: a hidden
  annotation becomes visible page content.
- **Is conformance claimed only after validation?** Yes. The claim is written into the packet before the
  check, and the bytes are handed on only if the check of those bytes stands. A departure narrows that check
  to the named rows and does not turn it off.

## The findings

| id | severity | what |
|---|---|---|
| A01 | high | A hidden annotation of a forbidden subtype has its marks drawn on the page. |
| A02 | medium | A relocated annotation's `/BM` is dropped, so its marks cover what showed through. |
| A03 | medium | The appended page states removals and losses that did not happen. |
| A04 | low | A packet that was only respelled is laid out on appended pages. |
| A05 | low | Two promises of the relocation's construction are not kept. |
| A06 | medium | A profile's `stop` is overridden by another row's `discard` of the same loss. |
| A07 | medium | as-shown picks one of an ink's two definitions, and marks change colour on the screen. |
| A08 | medium | no-data-loss removes hidden annotations and the text they hold. |
| A09 | medium | A loss only the second pass took is hidden by the first pass's row. |
| A10 | medium | The printed report omits thirteen lists the JSON carries and the sentences promise. |
| A11 | low | Five sentences promise names that no record holds. |
| A12 | low | Runs of spaces in sentences people read, and misplaced or stale comments. |
| A13 | medium | Field walks stop at 32 levels and say nothing, in the converter and the validator. |
| A14 | low | A lossy conversion exits 0, where the other verbs exit 3. |

## Looked wrong, and holds

- `metadata/provenance-recorded-action-fields-four`'s stop is not overridden as A06's is: the row that
  shares its loss binds part 2 alone, and a test holds it.
- The default relocation (ADR 6149) does check the flags, `/OC` and `/BM`. Only an operator's or a shipped
  profile's `preserve` does not.
- `language = ""` in keep-everything, no-data-loss and state-every-loss stops the row. It does not blank the
  producer's tag.
- A removed transfer function is recorded before it goes and refuses on a shortened list, and a halftone's
  replacement refuses where it would take one nobody authorised.
- The XFDF attachment states what it leaves out, invents no value and refuses cycles and depth by name.
- The history cut reads back what it wrote. The lowering refuses where its survey is incomplete.
- A source is copied through unchanged only where it already conforms.
- A media-type table that names some attachments and not others refuses as a whole.
- A derived PDF is converted itself before it is attached, and the losses of that conversion are recorded.
- A kept file's date is the document's own or the row refuses; no clock is read.
- Signature losses granted at every target are ADR 2542's decision.
- state-every-loss and no-data-loss leave `associated-file-relationship` out by ADR 7029.

## What was read

Whole: `lib.rs`, `settle.rs`, `statement/requirements.rs`, `statement/fonts.rs`, `hidden_for_good.rs`,
`relocated_by_default.rs`, `in_place.rs`, `transfer.rs`, `halftones.rs`, `xfdf.rs`,
`prepare/history_entries.rs`, `decision/metadata.rs`, `decision/files_and_structure.rs`, and the nine
profiles. Main's `prepare/named_rewrites.rs` too.

In part: `attach.rs` from 120; `remedies.rs` 175 to 1040 and 1100 to 1290; `base_standard.rs` but for its
comments past 420; `signatures.rs` 1 to 850; `lowering.rs` 1 to 700; `config.rs`; `config/steps.rs` 1 to 456;
`decision.rs`; `decision/annotations_and_attachments.rs` and `decision/colour_and_graphics.rs`, their
tables; `report.rs`'s rendering; `statement.rs` 1 to 520; `preserve.rs` 1 to 330 and 775 to 1030;
`actions.rs` 285 to 520; `languages.rs` 1 to 330; `prepare.rs`, `prepare/appended_pages.rs`,
`prepare/metadata.rs` and `prepare/annotations_and_attachments.rs`, at the paths the findings follow; and
the field walks of `pdf-archive`'s `table/interaction.rs`.

Not read: the rest of `pdf-archive`'s table rows, `decision/fonts.rs`, `decision/cause.rs`,
`decision/content_stream_fences.rs`, the font remedies, `doc/pdf-a-mitigations.md` as a whole, and
`doc/todo/72`. So the first question is answered for the rows read, not for every row at every target.

Not re-filed: 2370-T10, 2384-C04, 2384-C05, 2320-L04 and 2500-W13, all open. 2388-Y05 is answered by ADR 6973
for conditional rows; A03 is about the others.

## Fix groups, in order

1. **F1-the-relocated-marks-and-the-stated-losses**: A01, A02, A03, A04, A05. Owns
   `prepare/appended_pages.rs`, `prepare/annotations_and_attachments.rs`, `preserve.rs`, `lib.rs`.
2. **F2-what-a-profile-answers**: A06, A07, A08. Owns `config.rs`, `only-metadata-loss.toml`,
   `no-data-loss.toml`, as-shown's separation row and `doc/pdfa-remedies.md`. A07's new loss word is in
   `decision.rs`, so that half follows group 3.
3. **F3-what-the-report-says**: A09, A10, A11, A12. Owns `report.rs`, `settle.rs`, `decision.rs`, `decision/`,
   `remedies.rs`, `fonts.rs`, `base_standard.rs`.
4. **F4-the-field-walks**: A13. Owns `signatures.rs` and `pdf-archive`'s `table/interaction.rs`.
5. **F5-the-exit-status**: A14, after Q2666 and after group 1, whose `lib.rs` it edits.

Groups 1 to 4 own different files and can run beside each other, with two lines of A12 (in `lib.rs` and
`config.rs`) left to groups 1 and 2.

## Questions

- **Q2666**: should a conversion that took a loss exit 3, as the other verbs do?
