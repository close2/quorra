# 3399 — What a redaction leaves is said

2026-12-27, `pdf-viewer-audit3399`, `round-3399` at `23f5c5695`. A reading-and-fixing round on review 3398, for a build round to gate.

- **C01, C02, C03, C06, held.** What the file keeps of the marked content is named in the report unless one closed list holds
  ([ADR 10538](../adr/10538-what-a-redaction-keeps-is-named-unless-it-is-certain-to-be-seen.md)). A form kept for another placement is always
  named, which C06 did not ask: a reader of every operator would be needed to be silent about one.
- **C04, C05, held.** The report says that an original stays only where it does, and names a copy that holds what another copy lost.
- **C07, C08, held.** Pictures read and glyphs measured are charged to the walk's bound, and equal placements are cut once
  ([ADR 10539](../adr/10539-what-a-redaction-decodes-and-measures-is-charged.md)).
- **C09, held as a missing test.** No reader of `pdf-model` could be lent without touching files in flight. Tests hold the two readings
  together through what the page draws before and after, and found them alike.
- **C10, held for `/SD`.** A go-to action comes without it where the structure tree does not
  ([ADR 10452](../adr/10452-an-insertion-stops-at-a-page-nobody-chose.md)). **Declined**: keeping an action whose `/D` is lost for its `/SD`.
  Table 202 requires `/D`.
- **The attack found two more**: a tiling cell kept for tiles that nobody sees, and the description of a Type 3 glyph that only the removed
  text drew. Both stayed in the file without a word, and are named.
- **Corrected in place**: ADRs 10450, 10452, 10454 and 10456, which had not landed.
- **Question.** None; Q2894 and ADRs 10540 to 10545 are unused.

**Gates.** None ran: a build round gates this draft. In the shared compile slot every `pdf-transform` redaction test passed. Six of the
37 in `update` could not open `PDF20_AN001-BPC.pdf`, which the slot does not hold. Clippy is clean on the library and the four test files
changed, but for one expectation of the base in `redact/traces.rs`. Each finding with a fault had a test that failed on the base first.
