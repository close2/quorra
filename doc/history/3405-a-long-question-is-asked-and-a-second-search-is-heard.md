# 3405 — A long question is still asked, a second search is still heard, and an address says its host first

2026-12-27, a reading-and-fixing round over `aa9792cfe`: a draft, gated by a build round. Mends review 3404 (C01 to C07). ADRs 10445, 10459,
10554, 10555 and 10556 were corrected in place, since none had landed; 10443 and 10458 stood. No new ADR, and Q2900 was not used.

- **Length answers nothing (C01, ADR 10555).** Words too long to read are cut, the cut is said and the person is asked. A print's losses are
  asked about by kind, with a count and the pages, and both GTK windows add the whole list, which they scroll.
- **A search is known by its command and its word (C02, ADR 10556).** Enter twice, or a new word during the first search, goes on; a step nobody
  asked for still does not.
- **At `ask` no runner is started before a yes (C03, ADR 10554).** Events need the yes of the document they name. A run needs one for some
  document of the worker's, because the worker makes up the number it names a run by.
- **A document that keeps asking is stopped by the person (C04, ADR 10445).** After three dialogues in a row the window asks whether it may go on.
- **An address stands under its host (C05, ADR 10555)**, in every question that shows one, and a user name before an `@` is called that. An
  address two readers would read two ways names no host.
- **A print and a copy wait for what has not been heard (C06, ADR 10459)**, at the level `print` too.
- **The count of an honest list is tested against the list (C07).** The comparison of two constants is gone.
- **Found, not mended.** `pdf_model` charges a glyph's outline to no budget: a page of text in a font it takes from the machine held six times
  what `Interpretation::list_bytes` says, each shown glyph with an outline of its own.
- **Left.** `quorra-qt` does not scroll a question. `quorra-confined` has no limit on a chain of alerts. A double click may reach the dialogue
  that follows the one it was meant for.

**Gates.** The round's own runs were named ones in the shared slot. On the tree that joins the waiting trains (round 3456): clippy over the workspace with warnings as errors exit 0, the Windows
lint exit 0, the fuzz targets exit 0; the tests of eighteen crates, 13 956 run, three red ones mended there and green, and the 226 of GTK that want a
display green under one. No walk ran there.
