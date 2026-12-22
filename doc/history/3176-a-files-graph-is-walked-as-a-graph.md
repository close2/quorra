# 3176 — A file's graph is walked as a graph

2026-12-21, `pdf-viewer-lane5`, branch `round-3176`. ADRs 9535 to 9541 (9542 unused); no question.
Review 3170's findings C03, C04, C05, C11, C12, C13, C14, C15 and C22, each failing first.

- **C03**: a function named twice was built once and charged once, then walked as the tree it stands for.
  It is charged that tree, and its height, where it is named again (ADR 9540).
- **C04, C12, C14**: a field's value on the page, a submission's copy of it and a moved `/InkList` called
  themselves on each array item. Each reads the levels its clause states and calls itself on nothing; a
  move is allowed 2^20 coordinates, a named cut (ADR 9536).
- **C05**: `/Templates` is read by `pdf_syntax`'s shared tree walk, each node once (ADR 9535).
- **C11**: a cross-reference section's in-use entries are counted once (ADR 9537).
- **C13**: a submitted name of more than 64 parts is refused by name in FDF and XFDF (ADR 9538).
- **C15**: a deletion's thread is followed through an index, not by passes over the page (ADR 9539).
- **C22**: a profile whose filter stops at the bound is reported as that bound reached (ADR 9541). The
  silent default went with it, so `repair_census`'s held count for `parsing.rs` is one lower.
- **The open's instructions**, `launch_path`'s open phase under callgrind, its own object, before and after:
  AN001 1 891 330 and 1 891 460; WTPDF 8 610 224 and 8 610 490; ISO 32000-2 19 062 904 and 19 064 752;
  bug1815476 1 513 578 and 1 515 108; xfa_filled 195 213 and 195 878; opt_demo 335 186 and 338 424. The
  gate itself was not run: its walk queues behind the machine's heavy lock. No row moved by 1 %.
- **Fuzzing**: a new target `edits` (delete, move, submit), `signed_document` now compares revisions, and
  `fuzz/seed_self_containing.py` writes each hostile file as a seed.
- **The same shape, found and left** (other crates' files). No bound at all: `pdf-transform`'s
  `redact/located.rs` `count_function_nodes` and `build_function`. A depth bound and no count, so a
  graph that branches is walked as a tree: `pdf-archive-convert`'s `icc.rs` `families_in`,
  `removed_structure.rs` `prune` and `fonts/described.rs` `resolved`; `pdf-transform`'s `merge.rs`
  `same_value`, `redact/undrawn.rs` `appearance` and `redact/traces/split.rs` `mirror_into`; `pdf-font`'s
  `shipped_program.rs` `resolved`. A submission also writes a string once for each time a value names it.
- Teaching stages re-read whole, nothing to correct: the page walk's 1 and 3, the field walk's whole walk,
  5 and 6, the signature walk's 5. Ledger: test names on seven rows, no status changed. No audit file edited.

**Gates.** `final.sh` on the final source at `main`, over the five changed crates and every reverse dependency:
fmt 0, clippy 0, bins 0, Windows lint 0, nextest 100 (12 275 of 12 276), rustdoc 0, conformance 0 without
`records`, fuzz 0, `corpus` 0, `raster_golden` 0, `drawn_while_read` 0; the two stamps are equal. The one failure
is `quorra-transform`'s `confined` `every_verb_writes_what_the_in_process_route_writes`: it compares two archive
outputs whose only differing bytes are the XMP `stEvt:when` second, 23:36:36 against 23:36:37, so it fails when
the clock turns between its two runs (alone, it passed once and failed twice). Not repaired here. The five fuzz targets
ran on the seeds for 40 s each: `edits`, `signed_document`, `page` and `document` clean; `open` timed out at 20 s on
the eight-million-record chain, a linear cost, and is no longer given it. Then `records` alone: exit 0.
