# 3154 — A transfer function is kept as a file of its own objects at 4f and 4e

2026-12-21, `pdf-viewer-lane4`, `round-3154` off `round-3151` (aa9046b0b). ADR 9431 (9432 to 9438 unused); Q2654.

- **What the held texts say.** None defines a file format for a function: ISO 32000-2 §7.10 states the four
  types only as PDF objects, §10.5 only where one stands, §14.13.2 asks only a valid MIME type. ISO 19005-4 is
  not held as text. Erratum #314 takes the halftone row off part 4, so at 4f and 4e only `TR` and `TR2` fail.
- **The choice, written down as one (ADR 9431).** The file is the function's objects in clause 7's syntax, as
  ADR 1964's `xmpMM:History` statement: a line per graphics state, stream data decoded in hexadecimal; not a PDF
  composed around them, nor a stream's raw bytes without their dictionary. `transfer-functions.txt` (`TR`),
  `second-transfer-functions.txt` (`TR2`); `application/octet-stream` (ADR 9407's reasoning); `Source`.
- **Built.** `config.rs` reads `keep` and `evidence` at the three transfer rows only. `transfer.rs::file_for`
  writes each row's file and `RemovedTransferFunction` names its requirement; `the_attached_files` files it;
  `lib.rs::transfer_functions_kept` makes the row `Configured` with `TransferFunctionRemoved` and
  `PRESERVED_TRANSFER_FUNCTION`, which states that the colours are no longer adjusted. Where every function is
  `Identity` the table's statement stands; a filing refusal (Table 45's `/ModDate`) refuses by its own reason.
- **`evidence` is read and not carried out.** It asks for the limits document's section 4.8 comparison, the
  page drawn with and without the function, which nothing draws. A row naming it stays unbuilt and the loss
  unauthorised. The three shipped profiles name it, so they still refuse: Q2654 asks the owner whether to build
  the comparison, drop the key, or answer `stop`.
- **Test first.** `a_transfer_function_goes_and_is_kept_as_a_file_at_four_f` failed (`Unauthorised`, not
  `Configured`) and passes at 4f and 4e, conforming, file, type and relationship checked; two more beside it.
- **The witness** (`quorra-transform archive --in-process --to 4f`, dev binary). `issue6931_reduced.pdf`, the
  one corpus document with a non-identity `/TR`: before, refused at the row (unbuilt `preserve`, the loss
  unauthorised) and at Annex A.2. Now with `keep-everything`: the same refusal, the note naming the row unbuilt
  (its `evidence`). With that profile less `evidence`: refused by Table 45, since it states no `/ModDate`, and
  at Annex A.2. The halftone rows' `keep = "attach"` now count as built; they bind no part 4 target.
- **Both archive corpora** against round 3151's run: the validator's tables the same; `archive_corpus`'s 506
  count and refusal lines the same set, in another print order.
- Code: `pdf-archive-convert`'s `transfer.rs`, `config.rs`, `lib.rs`, `attach.rs` (docs), `prepare.rs`,
  `prepare/annotations_and_attachments.rs`, `tests/archive.rs`. Docs: ADR 9431, Q2654, `doc/pdf-a-mitigations.md`,
  `doc/todo/66`, `doc/profiles/keep-everything.toml`. Ledger: §7.10.1, §7.11.3, §7.11.4, §10.5, §14.13.2 stay
  `implemented`. Audit files: none. Teaching: the PDF/A walk's five stages and The whole walk re-read whole;
  Stages 1, 2, 3 and 5 gained the file and ADR 9431; all stamped.
- Left, in order: Q2654's answer (the section 4.8 comparison, or the key dropped); then the ranking's next site.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies on `round-3151` (stacked, not
brought to main), both stamps `c4c3687945e67161`: fmt, clippy, bins, windows 0; nextest 0 (3 832 of 3 832, 45
skipped); audit-diff 0 (failed 0, expected 0); doc, conformance (records left out), fuzz, gates bins 0; the
validator's corpus 0 and archive_corpus 0. Then `records` alone, after this paragraph: 0.
