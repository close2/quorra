# 3207 — A tapered patch's gradient is measured and held, and thin marks keep their paint

2026-12-22, `pdf-viewer-lane4`, `round-3207`. Findings 3198-R01 to R09. ADRs 9685 to 9691; Q2708 (9692 unused).

- **From a draft.** The nine items were drafted without a compiler. It had one compile error, one test of its own that no
  longer asked anything, and four lints. All but one of the tests that name a finding were red on the old code; the other,
  a translucent sampled shading over a collapsed subpath, guards R04 and R06 together and is red without R04.
- **Landed.** R02, R03, R04: a stroke's rest and dots, and a fill's area and marks, meet the backdrop once on all three
  backends (ADR 9686). R06: every sampled shading fills the marks and the bands (ADR 9687). R09: a draw of the transfer
  channel answers for all the runs it can tell apart, 2 000 runs in at most four draws (ADR 9688). R05: a mark is
  suspected over its own columns (ADR 9689). R07: chords carry the curve's own degree (ADR 9690); ADR 6285's three
  witnesses are still refused and no other of 56.
- **Held in Q2708**, because `raster_golden` is red for each: R01 (six pages, pixels) and R08 (eight, the display list's
  digest alone). Their ADRs, 9685 and 9691, are proposed.
- **What R01's draft had wrong.** Counting colour gave neighbouring patches different finenesses, and white pixels showed
  through between them on three pages. The patch in Q2708 divides a side as the side alone asks, and is nearer the
  surface on every page at fewer triangles than the draft: 271 730 against 299 732, and 94 920 today.
- **R08's doubt settled.** The processor's stroker, raster's and Vello's make one join at a repeated closing point:
  `every_backend_makes_one_join_where_a_path_closes_at_its_own_start`.
- **R05's cost counted**: about thirteen instructions for each cell of a cut mark's box, once a surface, up to 2^22 cells.
- **Seen, not fixed.** The XPS writer states a translucent fill's area and marks as two elements, so R04's fault is on that
  route still. A stroke painted with a cone's radial takes the library's gradient. A stack of runs that all show past one
  another still costs a draw each.
- **Teaching.** Stages 4 and 5 of how a page lands on the screen and stage 5 of how a glyph reaches it, re-read whole and stamped.

**Gates.** One run on the final source, stamp `779b32e9342af918`: fmt 0, clippy 0, bins 0, windows
0, nextest 0 (14 358 of 14 358; the audit's list of expected failures is empty), doc 0, gates-build 0,
raster_golden 0, corpus 0, drawn_while_read 0, programs 0, turn_path 0, fuzz 0. Two are red.
conformance 100: 571 of 572, `stamps::every_stamped_stage_was_read_after_its_files_last_changed`, for
29 stages stale on the base, none naming a file this round changed. launch_path 101: five counted
figures of three documents' opens and one first frame; rounds 3220, 3222 and 3228 print the same
five from their own trees, within 0.1%. cb70fc6b9, on `main` since, takes up the XFA document's two.
An earlier corpus run at load 200 was red for two documents past the 30 s bound; this one is not.
