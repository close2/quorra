# 3493 — A piece keeps the map of its types

2026-12-29, `pdf-viewer-lane4`, branch `round-3493`, on `cce53c9a3`. A fault of round 3469 that the walk over the PDF/UA corpus found before the train landed.

- **The fault.** A split that dropped elements kept, of the source's `/RoleMap`, only the types that carry the name of a class in use: the filter written for
  `/ClassMap` stood in both readers. Seventeen pieces claimed PDF/UA-1 with a type nothing maps to a standard one.
- **The mend.** The role map crosses whole ([ADR 11140](../adr/11140-a-page-s-file-holds-what-its-content-names.md), point 1). Its entries are names and weigh nothing.
- **The test.** `a_piece_maps_the_types_of_its_elements` splits a document whose type reaches `/H1` through a type no element states.

**Gates.** On `cce53c9a3` with this round's changes: format, clippy of `pdf-transform` with warnings as errors, its `split` and unit tests, the walk
`pdf_ua_claim` of `pdf-transform` and conformance, exit 0 each. No other walk ran.
