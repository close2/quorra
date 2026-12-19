# 8902 — The attachment count bound is the page budget

Status: accepted. Session 3088. Amends ADR 2536's third decision (the bound "past the sixteenth"). Built in
`crates/pdf-archive-convert/src/prepare/appended_pages.rs` (`MOST_ATTACHMENTS_AS_PAGES`), read again by
`crates/pdf-archive-convert/src/remedies.rs` (`Remedies::draw`). Clauses: ISO 19005-2 section 6.8 and ISO 19005-4
section 6.9 (paraphrased: an embedded file is admitted only where it is itself a file conforming to a part of ISO
19005, and at part 4 only in the 4f flavour otherwise).

## Context

ADR 2536 lays out on appended pages each attachment the target does not admit where this reader can set it as text or
draw it, and gives every file past the sixteenth the row's `on-failure` before any file is decoded. The appended pages
themselves are bounded by `preserve::MOST_PAGES`, 64 a conversion. ADR 8862 named the two corpus files refused by the
count alone: `bug1997343` (pdf.js, 19 small UTF-8 MathML and HTML files) and `064034` (`doc/corpora`, 18 copies of one
29 KiB Distiller settings file), and left raising the count as its own decision.

## Decision

**`MOST_ATTACHMENTS_AS_PAGES` is `preserve::MOST_PAGES`, 64, stated as that constant.** Every file laid out spends at
least one appended page: a text file at least one page of lines, a drawn PDF at least one imported page, an image
exactly one. So a 65th file could never be carried by the page budget anyway, and a count of 64 refuses no file the
page budget would admit, where 16 refused some the budget had room for. The count keeps its own job: it is checked
before any file is decoded, so a document naming ten thousand files still costs ten thousand outcomes and no layouts
(`CLAUDE.md` principle 3). Writing it as the page budget rather than a second literal keeps the argument true if the
budget moves.

## Consequences

- **The cost.** `Remedies::draw` converts each embedded PDF up to the same count before any page is composed, because
  the colours a drawn file paints in decide the output intent. A document may now have up to 64 inner conversions run
  where 16 were, each under the same per-conversion `pdf_transform::Budget` the derivations share, and their bytes
  held until layout. The page budget still bounds the output; the work is bounded at four times what it was. A file
  whose pages then cross the budget meets `TOO_MANY_PAGES` by name, as before.
- **No verdict changes.** Under `no-data-loss` at 2b and 4 (the CLI, each arm its own binaries and worker), the two
  files the count alone refused now meet the next cause, and both still refuse. `064034` meets the page budget
  (`TOO_MANY_PAGES`): 18 files of about 29 KiB of text need more than 64 pages between them. `bug1997343` meets the
  face its pages are set in: no font of the document can set every character its MathML and HTML hold, and no
  shipped face has a glyph for each one WinAnsiEncoding or a Differences array can reach (ADR 1014,
  `doc/questions/A47`). The other eleven of ADR 8862's files, and both corpus sweeps, are unchanged.
- The tests: the file past the count is now the 65th (`the_sixty_fifth_file_takes_on_failure_rather_than_a_layout`,
  and the count cause in `each_cause_stops_the_conversion_with_its_own_sentence`), and 64 files are all laid out under
  `stop` (`sixty_four_files_are_each_laid_out_under_stop`).
- The corpus verdicts before and after are `doc/history/3088`'s.
