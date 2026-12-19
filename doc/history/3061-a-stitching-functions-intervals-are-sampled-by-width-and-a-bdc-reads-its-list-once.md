# 3061 — a stitching function's intervals are sampled by width, and a `BDC` reads its list once

2026-12-19, `pdf-viewer-lane3`, branch `round-3061` on `main` `42e4f204e`. ADR 8685 (8686 to 8692
unused); ADR 8237 accepted; no question. Lane 3.

- **A2505 taken** (the owner: "agreed"): Q2505's patch, applied cleanly to `pdf-render`'s
  `shading.rs` — `Ramp::sample_across_at` gives each interval of a type 3 function's `/Bounds`
  (ISO 32000-2 §7.10.4) `samples_across` its width, three at least, so §10.7.3's 1/256 holds in a
  wide interval beside narrow ones. Its test fails on the old sampling (12.9 levels off) and passes.
  `raster_golden`: 10 lines moved, each to Q2505's digests (eight raster and list, issue14297 and
  issue17069 list only), 964 held. ADR 8237 is accepted.
- **Taken** (`doc/todo/74` item 16): `begin_marked_properties` looked its property list up two to
  four times; it now resolves §14.6.2's two forms once and hands the dictionary to
  `hides_optional_content` (§8.11.3.2, the one lookup wanting the group's reference) and
  `read_property_list` (§14.9's four, the artifact, §14.13.5's files, the `/MCID`); `accessibility`
  and `associated_files` take the resolved list (ADR 8685). The resource ledger keeps a selection's
  first occurrence, so fewer repeats record nothing different.
- **Measured**: callgrind, `interpret` of ISO 32000-2's pages 101 to 110 three times, five runs an
  arm: median 913 967 684 to 913 701 163 (−0.03%; identical runs move 0.2%). A first form built the
  section over `..Marked::default()`, a `drop_glue::<Marked>` per `BDC`, +82 000 in
  `run_marked_content_op`; every field is now written once, at the base's cost.
- **Proof**: the code tokens removed are three `property_list` calls and the artifact's
  `map_or_default`; and a probe hashing the whole `Interpretation` of the first twenty pages, both
  arms from `git archive` with A2505 and one `PDF_SANDBOX_WORKER`: 3 438 documents (in-tree,
  openpreserve, every fortieth SafeDocs file), 16 628 pages, 28 400 957 commands identical but two
  lines the gate run's load moved in the change's arm — `bug1771477.pdf` p1, the base's hash in three
  runs of each arm alone, and SafeDocs `4974648.pdf`, past 120 s, identical in both arms alone.
- **Left**: an `AF` section in §14.13.10's EXAMPLE 2 form (a `/Properties` array) is also told
  `model/property-list-unresolved`; kept by the move, written in ADR 8685.
- **Ledger**: §7.10.4, §10.7.3, §8.11.3.2, §14.8.2.3, §14.9, §14.9.2.3, §14.9.5, §14.13.5 stay
  `implemented`. **Teaching**: re-read whole and stamped: the selection walk's whole walk and
  stages 1 and 2 (stage 2 names the two functions and the one lookup), the page walk's stage 3.

**Gates.** `final.sh` over `pdf-render`, `pdf-model` and their 40 reverse dependencies: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 100 (12 721 of 12 724; viewer-gtk's two `stand_in` tests
and viewer-ffi's movie poster failed under the run's load and passed alone, 3 of 3; audit-diff 0,
failed 3, expected 0, those three), rustdoc 0, conformance 100 (this paragraph's placeholder, and
three teaching stages the `BDC`'s final form changed under, re-read whole and stamped after), fuzz 0,
`pdf-model` corpus 0, raster_golden 0 (the ten lines held), drawn_while_read 0; the two stamps are
equal. Then conformance alone, rerun on the record, ADR and stamps after this paragraph: exit 0.
