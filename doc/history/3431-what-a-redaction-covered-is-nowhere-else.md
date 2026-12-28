# 3431 — What a redaction covered is nowhere else, or a line says where

2026-12-27, `pdf-viewer-audit3431`, `round-3431` at `28d775d66`. A reading-and-fixing round on review 3428, for a build round to gate.

- **C01, held.** A form with `/Ref` or `/OPI` is cut wherever its box meets a region and written without the entry; the report says what
  became of the other file ([ADR 10678](../adr/10678-what-a-form-stands-in-for-goes-with-it.md)).
- **C02 and 3420-N02, held.** Comments and strings that no operator takes go from the streams the removal writes, and other content streams
  are searched for them ([ADR 10679](../adr/10679-what-no-operator-shows-goes-from-a-stream-the-removal-writes.md)). The walk took the first array
  before `TJ`; it takes the last.
- **C03, held.** A large sample is written as several before the region takes its part
  ([ADR 10680](../adr/10680-a-large-sample-is-cut-where-the-region-ends.md)).
- **C04, held.** One list has every annotation taken, and what it holds is asked whatever its kind
  ([ADR 10681](../adr/10681-an-annotations-payload-is-asked-by-what-holds-it.md)).
- **C05 and C07, held.** Attachments that do not read as text are named, and the names of destinations are searched
  ([ADR 10682](../adr/10682-an-attachment-that-cannot-be-searched-is-named.md)).
- **C06, held.** The point data of forms and viewports go ([ADR 10683](../adr/10683-point-data-go-with-the-region.md)).
- **C08 and C09, held.** An empty look, tables and pictures that show something of their own give no line
  ([ADR 10538](../adr/10538-what-a-redaction-keeps-is-named-unless-it-is-certain-to-be-seen.md) and
  [ADR 10636](../adr/10636-many-rectangles-are-a-drawing.md), corrected in place).
- **C10, held.** Each version is read once for the comparison, and the search for a covered sample stops at the first.
- **C11.** The rules without a test have one.
- **Question.** None; Q2925 and ADRs 10684 and 10685 are unused.
- **The attack.** Once over the change: a picture blended with its mask by `/Matte` has to keep one size with it, so the two are cut alike
  and a JPEG 2000 picture cuts neither. The test helper that looked for words now reads hexadecimal strings too, which the writer spells.
  `tests/redact.rs` asked two pictures in tiling cells for their old grid; it now asks by place on the page.
- **Left.** `/SeparationInfo` and the names of tags and resources are not searched. A JPEG 2000 picture, or one that would grow past
  the bound, is not cut finer and its line says that more went.
- **Stale for a reader.** Stage 1 of *How text is selected and copied* reads `redact.rs`.

**Gates.** In the shared slot, on `28d775d66` with the draft. `pdf-transform`: 129 library tests passed; `redact` 197, `redaction_says_what_stays`
48, `redaction_walk_state` 43, `redaction_leaves_no_trace` 21, and twelve other files of tests passed, 0 failed. Before the mend 12 tests of
`redaction_says_what_stays` failed. Clippy over the library and the two changed files of tests, warnings refused: exit 0. The static tests of
`conformance` passed but for what the base has itself (`encryption.rs` in the repair census, eight older records without gates) and the
clause and quotation tests, which found no standard in the slot. Not run: those, the raster gate, the full suite.
