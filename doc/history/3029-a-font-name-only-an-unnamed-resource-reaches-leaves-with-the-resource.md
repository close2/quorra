# 3029 — A font name only an unnamed resource reaches leaves with the resource

2026-12-18, `pdf-viewer-lane4`, `round-3029` (`main` at 424661839), a normal round (lane 4). ADR 8437.

- **Ranking.** `archive_unbuilt` over pdf.js and `doc/corpora` (1450 of 1477 opened), then the
  veraPDF corpus. Fenced sites by documents: `file-structure/bound-names-are-valid-utf8` 6 and 8
  at every target; `fonts/actual-text-covers-private-use-characters` 14 and 5 at 2a only;
  `file-structure/inline-image-filters` 0 and 7; `…/page-tree-holds-a-page-it-counts` 4 and 0
  (a source holding none of its pages); `graphics/rendering-intent-operator-names-one-of-four` 0
  and 2. Taken: the bound names row. The census counts sources failing a row: under `as-shown` the
  converter refused 2 of the 6 (`issue3521`, `issue5010`) and 8 of the 8.
- **ADR 8437.** `issue3521`'s `/F2`, `/F3` and `/F4` (Type 0 fonts named in GBK bytes) sit in the
  page's `/Font` dictionary and no content stream names them. Section 6.2.2's exemption leaves
  section 6.1.8 binding on them (TechNote 0010 A010: "except for clauses 6.1.2 to 6.1.13"), so ADR
  3410's removal, run only where the exemption withdrew a finding, never took them. It now also
  runs where the row fails at an object the output reaches before the removal and not after;
  where that is every place, the row is `Mechanical(UnreferencedResourceRemoved)`, and ADR 2846's
  walk of the output leaves the removed entries out, so mixed rows count both. A page reaching only
  such a font is not photographed for the row (`fenced::bound_name_pages`).
- **Tests** (`tests/archive/unreferenced_resources.rs`): an unnamed Type 1 font converts at 2b and
  4, its page's content byte for byte; an unnamed Type 3 font failing only its name (nothing
  withdrawn) is removed; a font the page shows keeps the refusal; under `as-if-printed` the page is
  not photographed. veraPDF passes both fixture outputs (2b, 4).
- **After.** `issue3521` converts under `as-shown` at 2b and 4, both outputs veraPDF-compliant; the
  converter's refusals at the row over pdf.js and `doc/corpora` fall from 2 to 1. The census count
  does not move (sources). Fenced, argued in ADR 8437: colourant (4) and structure type (2) names,
  `issue5010`'s CFF Name INDEX (TN 5176 only recommends ASCII), and two TrueType programs with no
  `name` table (§9.6.3 derives the name from the host system).
- Ledger §7.8.3, §9.6.3, §9.7.6.1: implemented → implemented. Teaching: pdfa *The whole walk*,
  *Stages 2, 3, 5* re-read whole; Stage 2's `TheFence` sentence names the removal; stamped. Audit
  files: none. `doc/todo/72` §2 and `pdf-a-mitigations.md` updated.
- Left, in order: `inline-image-filters`' `LZWDecode` data written as `FlateDecode` in its `BI` … `EI`
  (§8.9.7 admits it; owed its argument as a closed exception of the limits document's section 5.2);
  then the actual-text fence, which stays.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies: fmt, clippy, bins,
windows, fuzz, nextest (3661 passed), audit-diff (failed 0, expected 0), doc, gates bins,
raster_golden, the archive validator corpus and `archive_corpus` (its real producers' sweep names
`issue5010` alone at the row): each 0. conformance 100, on this paragraph alone while it was
pending; rerun after it. The stamps are equal (b9ac797150866dbd) at the run's start and end.
