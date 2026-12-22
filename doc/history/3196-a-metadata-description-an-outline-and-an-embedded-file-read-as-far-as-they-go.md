# 3196 — What a row could not read is said, and a description is read as its clause types it

2026-12-22, `pdf-viewer-lane5`, `round-3196` off land-O (d836292e2, which main does not hold). ADRs 9653 to 9659.

- **Review 3172, F2** (V12 to V16), all fixed. A stream's own schema description comes before the catalog's, a custom type
  is the one of the schema naming it, a described value is held to its type, and a description's lists are ordered arrays
  (9654); every metadata stream states `/Subtype /XML` beside its `/Type` (9653). The converter restates a bag as the
  array it should be and writes both entries.
- **F3** (V17 to V23), all fixed. An outline (9655) and a structure walk (9656) that stop at a bound are cuts; an embedded
  file's own cuts, a third level of embedding and a declaration of part 1 are said, and a related file is judged (9657);
  a signature widget on no page, a 3D reference dictionary and an `/OCGs` entry naming nothing are read (9655).
- **3171-R01**, fixed otherwise than proposed: an owner whose content did not decode names every entry of its dictionary,
  because leaving it out would exempt what it shares with another owner (9658). **3194-O06**, fixed (9659).
- **Reproduced**: fourteen tests, written first, each failed on the base's own source for the reason its finding gives.
  V17's `/Next` half was already fixed on the base (ADR 9598).
- **The validator over 4 385 files at 2a and 4.** No verdict moves. Newly failed: `498264.pdf`, 6.2.11.6 and 6.2.10.6, a
  font a stream that stops short had exempted (R01); `6-9-t01-fail-b.pdf` and `7.18.1-t03-pass-f.pdf`, 6.4.3 and 6.5.1,
  a signature widget with no appearance (V18); `5-t05-fail-a.pdf`, 6.6.2.3.1, `pdfuaid:rev` of `2024a` described as an
  `Integer` (V14). No longer failed: `issue19484_1.pdf` and `issue19484_2.pdf`, 6.9 and 6.10, an `/OCGs` entry naming
  no object (V23).
- **The converter's corpus.** No count of converted or refused moves. Two files already refused give one more reason:
  `498264.pdf` under every profile at 2b and 4, 6.2.11.6 (R01), and `poppler-395-0-fuzzed.pdf` under `as-shown` and
  `no-data-loss`, 6.4.3 (6.5.1 at 4): its signature row now waits on the stand-in face its appearance row needs (V18).
- **Read**: ISO 19005-2 section 6.6.2.3 and its tables whole. The project's ISO 16684-1 is a preview that ends in its
  contents, before section 8's value types; the types are read from the 2005 XMP Specification the code already cites.
- **Left**: `optional_content_groups` still hands the converter an `/OCGs` entry naming no object, and the metadata
  type's sentence in the report names `/Type` alone; both sit in files round 3193 changed. A conforming file leaves with
  its failing related one. A custom type's fields are held to names, not types (ADR 2295). Four walks still stop in
  silence: the group census's and the in-place specifications' depth, `metadata_entries` at 32 levels, and a
  description's types nested past eight.
- Code: `pdf-model`'s `outline.rs`, `repair.rs`, `structure/logical.rs`, `xmp.rs`; `pdf-archive`'s `reach.rs`,
  `repairs.rs`, `errata.rs`, `json.rs`, `report.rs`, `survey.rs`, `survey/`, `table/metadata.rs`, `interaction.rs`,
  `document_level.rs`; `pdf-archive-convert`'s `extension_container.rs`, `prepare/metadata.rs`, `report.rs`,
  `rewrite/catalogue.rs`, `decision/annotations_and_attachments.rs`. Ledger: §7.11.4.2, §8.11.2.1, §12.3.3, §14.3.2,
  §14.7.2 notes extended, `implemented`. Audit files and teaching: none.

**Gates.** `final.sh` on stamp `5e0b9e24fdcca1d2`: fmt, clippy, bins, windows 0; nextest 0 (12 569 of 12 569, 102
skipped); audit-diff 0 (failed 0, expected 0); doc 0; conformance 100, on the teaching stamps alone (571 of 572), naming
stages the base left stale; fuzz, gates bins 0; `pdf-model`'s corpus, raster_golden, drawn_while_read 0; the validator's
corpus and archive_corpus 0. Then `records` alone: 0.
