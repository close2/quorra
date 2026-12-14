# 2869 — An absent `/CIDToGIDMap` in a PDF 2.0 file written as this reader read it

Lane 4, `round-2869` on `main` (`d23b004f6`); ADR 7157; `Q2370`.

**The census** (`archive_corpus … the_shipped_profiles`, veraPDF corpus). Leaving out `the-fence`
and `not-this-target`, the largest groups at the lower bounds were as-shown 2b
`annotations/subtype-defined-in-iso-32000-1` (4) and as-shown 2b `appearance-dictionary-present`
`unauthorised` (4). Both are the same four files, and `as-shown`'s own yardstick stops them at the
second row. Next was `fonts/cid-to-gid-map-present`: 3 at part 4 and 2 at 2b, under both profiles.
That is the largest group a remedy can answer, so this round took it.

**Two cases in one row.** `6-2-10-3-2-t01-fail-a` is labelled 2.0 and leaves the entry out. ISO
32000-2's Table 115 requires the entry and gives it no default. This reader draws the font through
the identity anyway (`pdf_font::composite`), so `Identity` is now written at the new loss
`cid-to-gid-map-as-read` (ADR 7157). `as-shown`, `as-if-printed` and `state-every-loss` grant it.
The other four witnesses state a name that is not `Identity` (`/NoIdentity`, `/`, `/identity`).
This reader refuses that font and draws it as nothing (ADR 1094; the heading of `6-2-11-3-2-t01-fail-a`
is blank). Writing `Identity` would show glyphs the window never drew, so they stay refused, and
`Q2370` asks the owner (recommendation (b): write the nothing, by ADR 2830's route).

**Witnesses.** Part 4 `fail-a` converts under both profiles; veraPDF passes both outputs, `--passed`
lists the 6.2.10.3.2 check on each, and the raster is unchanged. The four stated-name files stay refused.

**Tests.** `tests/archive/cid_to_gid_as_read.rs` (three tests; Table 115 cited verbatim). The pixel
test asserts that the source is not blank. Two controls in `tests/archive.rs` that asserted the
2.0 refusal now assert `Unauthorised` with the loss.
**Ledger.** None `unreviewed` before or after. §9.7.4.1 gained `sites.rs` and the two tests.
**Docs.** `pdf-a-mitigations.md`, `pdf-a-conversion-limits.md` §4.9, `pdfa-remedies.md` (option and loss
row), todo 72 §4 item 6. **Teaching.** `how-a-document-becomes-pdfa.md`: the whole walk and Stages 1–3
were re-read whole and stamped. Stage 3 now says the two font restatements (ADRs 2246/7157, 3570) are
named in the report and not yet in `xmpMM:History`. The rest was still true.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies, on the final source:
fmt, clippy, bins, windows, doc, fuzz, audit_diff, gates_bins, archive_validator_corpus and
archive_corpus all 0; nextest 0 (3 532/3 532); conformance 100 on the placeholder record alone, then
rerun on this one. A first run, before fixing an `outright_classes` sentence and a §9.7.4.1 citation,
also hit a GTK init and a `hostile_shapes` timing flake, each passing alone.

**Left, in order.** Q2370's four witnesses. A history entry for the font restatements. A second
census group: the next ones are fenced, stopped by a profile, or not at a lower bound.
