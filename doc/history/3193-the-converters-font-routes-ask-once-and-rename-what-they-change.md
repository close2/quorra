# 3193 — The converter's font routes ask once and rename what they change

2026-12-22, `pdf-viewer-lane4`, `round-3193` off land-O (3680f3633). ADRs 9637 to 9644. Review 3167's groups G4
and G5, and review 3171's T12 and the converter's half of T13. One crate: `pdf-archive-convert`.

- **F07**: two Type 0 fonts over one descriptor are one program only where each CID stands for one character and one
  width; where they disagree each is given a copy, and one CIDFont read both ways is refused by name (9637). On the
  old code the second font drew `a` for its `b`.
- **F05**, and F18's first loop: a renaming walk asks for the objects the file holds, 4 where it asked 59 999, and
  direct fonts are found by digest (9638). **F06**: one `cmap` body for each distinct subtable, within a budget of
  bytes and of characters (9639).
- **F10**: a font written directly in resources is proved for the codes of every page that shows it (9640). The
  finding's own shape, no descriptor, stays refused: `doc/questions/A550`, ADR 2146.
- **F12, F13**: a widened subset renames every CIDFont over its descriptor, and a machine's CFF face given empty
  glyphs is renamed (9641).
- **F16, F18**: a face is asked once for each code, 26 times where it was asked 2 029, a proof decodes the `loca`
  once, and fonts given a glyph are grouped in one pass (9642). **F14**: pages are looked up in one walk (9643).
- **Siblings fixed**: every loop over shown strings that asks a font; `sites`' and `type3_glyphs`' scans of the survey
  for each font; `as_drawn`, `appended_pages` and `parent_tree` for the page walk.
- **Siblings left**: the string proofs of `cid_notdef_glyph` and `cid_cff_notdef_glyph` compare whole strings, which
  the codes alone do not decide; `as_drawn`'s proof of at most `MOST_PAGES_PROVED` pages looks each up.
- **Flags** (9644): written from the program and the encoding; AllCap, SmallCap and ForceBold are nothing a program
  states. The other entries Table 120 requires stay unwritten: a descriptor holding its `/Type` alone is still
  refused, by the base standard's row.
- **Tests**: 14 of 18 failed on the old code. F13's failed with its one line taken out, its first fixture having
  been wrong; the flags' failed with the writing taken out. Three guards passed before: a face with no empty glyph,
  two fonts of two widths over one descriptor, and the machine CID face. The `/Size` conversion ran on the new code
  alone.
- Ledger: §7.5.5, §7.7.3.4, §7.8.3, §9.2.4, §9.6.5.4, §9.7.4.3, §9.8.1, §9.8.2, §9.9.2, §9.10.3 extended,
  `implemented`. Audit files: none. Teaching: no stage re-read or stamped.
- **`archive_corpus`, before and after**: one file moves. `issue2099-1.pdf` leaves the widths row (ISO 19005-2 section
  6.2.11.2, 19005-4 section 6.2.10.2; §9.8.1's Table 120) and is refused by the base standard's row alone. No other
  line differs; `poppler-395-0-fuzzed.pdf`, whose descriptor states its flags, still fails the widths row for a
  cause of its own.

**Gates.** `final.sh` over 15 crates: fmt, clippy, bins, windows, nextest (4 036 of 4 036, 46 skipped), audit-diff
(failed 0, expected 0), doc, fuzz 0; conformance 100 (571 of 572, `records` left out), the teaching stamps alone, with
the base's own list. `archive_corpus` 0 before and after (8 of 8). Then `records` alone: 0.
