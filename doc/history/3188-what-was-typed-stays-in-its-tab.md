# 3188 — What was typed stays in its tab, and one command has one byte budget

2026-12-22, `pdf-viewer-lane3`, branch `round-3188` on `337fe5b30`. Findings of reviews 3185 and 3186 and the
siblings round 3187 queued. ADRs 9603 to 9608. With the defects put back in one tree, each fix's test failed.

- **3186-M02, medium (ADR 9603).** `quorra` held typing and a password's characters per window, so a second copy
  of a form took them by name. They are the tab's now. The same fault stood in three siblings, fixed: the
  uncommitted file-select path (GTK, Qt, the C ABI), GTK's and the C ABI's placed controls, which matched a twin
  form by name and object number, and the free text editor of Qt and the C ABI.
- **3187-S1, S2, S3 (ADR 9604).** Associated files of one click, posters of one page and clips of one action
  chain each had a budget a file. The events of one command now share one `Allowance` of `max_stream_len` a
  document, and what is kept back is counted and said once.
- **3185-L03, medium (ADR 9605).** GTK fits a page inside the printer's hard margins.
- **3185-L02, medium (ADR 9606).** A Tab past a page's last stop read the page tree from the root for each page:
  6 009 000 nodes over 2 000 pages with the defect back. It is read once; the test counts nodes, not time.
- **3185-L01, medium (ADR 9607).** A halftone's `/HalftoneName` stated by reference was kept as the reference's
  text; the entry is now kept with what it reaches, and so is a removed graphics entry's statement.
- **3186-M05, low (ADR 9608).** A small line under a large title ran on from it; a step that also goes back is a
  line break at half the string's own size.
- **3185-L04, low.** A `NoToggleToOff` radio set took any name no button answers to, which left none selected.
- **Left.** 3185-L05 (`pdf-transform`'s redaction, lane 4's now) and 3187-S4 (its fix changes a type the
  owner's audit test reads). Queued: 3188-S1 to S4, the confined GTK window's replaced file, Qt's and
  `print-windows`' hard margins, a chain's submissions, and `logical_selection`'s walk a page.
- **Ledger.** 7.11.4.2, 10.6.5.1, 12.5.1, 12.5.6.22, 12.6.2, 12.7.5.2.4, 12.7.5.3, 13.4, 14.8.2.6.2 and 14.13.9
  gain tests or a sentence; no status moves.
- **Teaching.** Sixteen stages re-read whole and stamped; `how-a-form-field-is-filled` Stages 2 and 3 and
  `how-text-is-selected-and-copied` Stage 1 say the new rules.

**Gates.** One run over 32 packages, stamp equal at both ends: fmt, clippy, bins, Windows lint, nextest (9843 of
9843 passed, 87 skipped), rustdoc, fuzz, `corpus`, `raster_golden`, `drawn_while_read` and `archive_corpus` all 0;
audit difference failed 0, expected 0. Conformance without `records` 100: 571 of 572, the failure being fifteen
teaching stages not re-read here. `launch_path`'s counted rows 101. One of three was over its band,
`xfa_filled_imm1344e`'s first frame at 3260.5 against 3260; the budget's renewal now returns at once where nothing
was carried, and the row reads 3259.5. The other two are the ISO 32000-2 row's open, under its band, as rounds 3144
and 3157 read them. After that one edit to `allowance.rs`: clippy, bins and nextest over the nine viewer packages
(2611 of 2611), rustdoc 0, conformance the same one failure. Then `records` alone: 0.
