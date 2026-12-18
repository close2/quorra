# 3035 — A CIDFont is restated as the collection its own program states

2026-12-18, `pdf-viewer-lane4`, `round-3035` (`main` at 391814013), a normal round (lane 4). ADRs 8485–8487.

- **ToUnicode (ADR 8485).** The eight veraPDF 6.2.11.7.2 witnesses at 2u were read for anything
  that states a character for a shown code: `t01-fail-a` `integraldisplay`, `-b` `sym00C`, `-c` a
  Type 3 `square`/`triangle` (none in the Adobe Glyph List); `-d` an `Identity-H` CIDFontType2
  whose program has no `cmap` and no `post`; `-e` and `t02-fail-a`–`c` symbolic TrueType with a
  `(1,0)` subtable and `post` format 3 (`t02`'s own map states U+0000, U+FFFE, U+FEFF). Nothing to
  build: §9.10.2 ends "there is no way to determine what the character code represents". Such a
  refusal is now `not-this-target` (2b remains, as `pdf-a-conversion-limits.md` §4.3 said); where
  the program carries a Unicode `cmap` subtable it is `not-built-yet`, under a sentence naming that
  reverse reading as owed. Before/after (`archive --profile as-shown`): 8 refused `not-built-yet` →
  8 refused `not-this-target`.
- **Collection (ADR 8486), built.** §9.7.4.2: the program's collection "should be copied into the
  PDF CIDFont dictionary". `collections::program_states` restates a read collection where the
  embedded CID-keyed CFF's `ROS` names the CMap's. `6-2-11-3-1-t01-fail-a`, `-b` (2b): refused →
  converted, veraPDF compliant. The part 4 pair keep the refusal: CMap Japan1, program Korea1.
- **Write mode (ADR 8487), fenced.** `6-2-1x-3-3-t02-fail-a`/`-b` state `/WMode` 1 against program 0
  and the reverse. Table 118 makes the entry the program's copy and §9.7.4.3 has the entry select
  vertical writing; no third statement. ADR 1286's `supply` stays; the sentence cites both.
- **Tests.** `tests/archive/collection_from_program.rs` (restated at 2b and 4, outputs veraPDF
  compliant; the control whose program states the CIDFont's collection keeps the refusal). Five
  `archive.rs` tests follow the new kind; the composite one now names the program's `(3,1)`
  subtable.
- Ledger §9.7.4.2, §9.10.2, §9.7.5.3: implemented → implemented. Teaching: pdfa *The whole walk*,
  *Stages 1, 2, 3, 5* re-read whole; Stage 2's `NotThisTarget` names ADR 8485; stamped. Audit
  files: none. `doc/todo/72` §4, `pdf-a-mitigations.md`, `pdfa-remedies.md` updated.
- Left, in order: the reverse reading of a program's Unicode `cmap` for a code with no name (no
  witness yet); the part 4 collection pair (three collections named).

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies: fmt, clippy, bins,
windows, fuzz, nextest (3690 passed), audit-diff (failed 0, expected 0), doc, gates bins,
raster_golden, the archive validator corpus and `archive_corpus`: each 0. conformance 100, on this
paragraph alone while it was pending; rerun on the filled record, 0. The stamps are equal
(e4e47efbad0aee46) at the run's start and end.
