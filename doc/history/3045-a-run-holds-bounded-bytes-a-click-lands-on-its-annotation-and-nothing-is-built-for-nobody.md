# 3045 — A run holds bounded bytes, a click lands on its annotation, and nothing is built for nobody

2026-12-18, `pdf-viewer-lane6`, branch `round-3045` on `main` `c05ea676f`. ADRs 8565 to 8570 (8571 and
8572 unused); no question. Lane 6, audit queue Q050 from the front: all six findings held on `main`.

- **2480-F01** (ADR 8566): XFA 3.3 page 1057 — "any intermediate expression that evaluates to NaN,
  +Inf, or -Inf results in an error exception". A literal past the largest double and the `for` step's
  sum now pass `finite`; `x = 1e999` assigns nothing.
- **2480-F02** (ADR 8565): `Budget::held_bytes` (16 MiB in `CALCULATION`) bounds the string bytes every
  open scope's variables hold at once, released when a variable is replaced or its block ends;
  `Stop::Exceeded("held string bytes")`. F03 (a step's time) stays open.
- **2481-A03** (ADR 8567): `AccessibilityNode::annotation_place`, the named annotation's shown `/Rect`
  narrowed to a link's first `/QuadPoints` quadrilateral where unmoved, crosses the confined wire;
  `tree::click_places` keys it by node and the bridge clicks its middle. Off-viewport clicks not traced.
- **2481-A07** (ADR 8568, correcting ADR 0214's sentence): the bridge builds and holds nothing while
  unattended, all four windows gather no reading until `attended()`, and a client's first arrival
  wakes the host, which publishes the full tree the pending adapter takes (the toolkit windows at their
  next drain, ≤ 2 s). **Measured**, `viewer-core --example accessibility_cost`, release, page 100, best
  of 5 — the query alone, the smaller part of what an unattended turn paid: tagged ISO 32000-2 10.5 ms
  (one page) and 48.9 ms (column of three); untagged ICC.1:2022 11.3 and 37.9 ms. **After**: an
  unattended turn makes no query and builds no tree; it pays one atomic load.
- **2482-I01** (ADR 8569): `quorra-draw` says each `unsupported` entry as `warning: page N:` and exits 3,
  `quorra-transform`'s "written with warnings"; the PNG is still written.
- **2482-I02** (ADR 8570): the device test no longer returns on "no graphics device".
- **Planted**: F01's two tests and F02's ceiling test fail with the old literal, step and check; I02's
  test fails under `VK_ICD_FILENAMES=/nonexistent.json WGPU_BACKEND=vulkan`; I01's fails with the
  warnings dropped. The confined reading test now stands in for an arrival (`listening`).
- **Ledger**: §§6.3.2.2, 12.5.1, 12.5.6.5, 14.7.5.3 stay `implemented`. **Teaching**: re-read whole, nothing false, stamped: `how-a-page-lands-on-the-screen.md` Stage 7 and `how-text-is-selected-and-copied.md` Stage 3.
- **Left of Q050**: none. Owner audit files: none edited.

**Gates.** `final.sh` on the final source over pdf-formcalc, viewer-core, viewer-accessibility,
viewer-confined, viewer-gtk, viewer-qt, viewer-ui, viewer-host, viewer-ffi, viewer-device, print-windows
and quorra-draw, stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (2728 of 2728;
audit-diff failed 0, expected 0), rustdoc 0, fuzz 0, conformance 100 (only this paragraph's
placeholder). Conformance alone was rerun on the record after this paragraph.
