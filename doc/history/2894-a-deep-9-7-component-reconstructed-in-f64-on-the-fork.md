# 2894 — A deep 9-7 JPEG 2000 component reconstructed in `f64`, on the fork

2026-12-14, `pdf-viewer-lane7`, branch `round-2894` (082c5610e). A2357's next refusal (ADRs 7357, 7358; Q2395).

- **Five components: none refused.** `a_deep_five_component_raw_codestream_is_written_back_raw` and
  `a_32_and_a_38_bit_jpx_component_are_cleared_exactly_and_written_back` pass on the base (ADRs 7069,
  7053, 6581): A2357's starting point was already built.
- **Where it refuses.** `pdf-sandbox`'s `jpx_own_integers`: past 24 bits it calls
  `hayro-jpeg2000`'s `decode_exact`, which answers `NotReversible` for a 9-7 component.
- **The reading (ADR 7357 §2).** ISO/IEC 15444-1 states no integers for a 9-7 component at any depth:
  E.1.1.2's `r` "can be arbitrarily chosen by the decoder", F.3.8.2 has "no rounding operation".
  Exactness is the wrong test; the one a reader can meet is a reconstruction whose own arithmetic is
  under a unit off Formula E-6. `f32` misses it past 2^24 (measured in the patch's tests).
- **Built, outside the tree.** `doc/patches/hayro-jpeg2000-irreversible-f64-reconstruction.patch`,
  one commit on the pinned `5184ea7b`: `Image::decode_reconstructed` (E-6 with `r` ½ exact in
  `f64`, F.3.8.2 with Table F-4, G.3, G.1.2, rounded and held to the range; `decode_exact` unchanged;
  `ExactComponent::is_reconstructed`). A context reused across kinds now empties its stores. Tests:
  25/32/38-bit 9-7 fixtures with no level equal E-6/E-3/G.1.2 in integers sample for sample; two
  `OpenJPEG` files (8-bit RGB under G.3, five levels; 16-bit tiled, offset) within rounding of the
  float path; the lifting against its forward steps; the float path off by more than a unit at 32
  bits. 18/18 library tests; `asset_suite` needs an absent corpus, as on `5184ea7b`.
- **The owner's (Q2395):** push it to `close2/hayro`. The pin, the tree's call, a redaction test and
  `redaction_is_removal.rs` wait on it (ADR 7357 §4); nothing in `crates/` changed.
- **The calculator plan (ADR 7358, proposed):** a Type 4 guard in the function's own `(x, y)` around
  the producer's program body verbatim, constant inside the region's quadrilaterals; a clip alone and
  a lattice of sub-domains priced and rejected; whether a verbatim copy behind a test is on the near
  side of the authoring line is Q2395's second item.
- **Ledger.** §12.5.6.23 departed → departed; the note's four JPX sentences give E.1.1.2's reason,
  name ADR 7357 and Q2395, and replace "whether … is Q2357" with A2357's answer.

No owner audit file edited; manifest unchanged; no teaching stage touched.

**Gates.** `final.sh` over `pdf-sandbox` (no crate changed), one run, stamps equal: fmt, clippy, bins,
windows, nextest (136 passed), doc 0; audit-diff failed 0, expected 0; conf 100 — this record's
placeholder, and ADR 7358 `proposed` to no question (folded into Q2395 as item 2). Conformance
rerun alone on the final docs and record: exit 0.

**Left, in order.** (1) Q2395, then the pin round (ADR 7357 §4). (2) ADR 7358's question, then the
guard. (3) The 38-bit 0 stays (A2246). Trap: a "cannot read exactly" refusal is a claim about the
standard — for a 9-7 component E.1.1.2 makes exactness undefined, so name the test a reader can meet.
