# 8635 — Every host says why a page had no print page, in one sentence

Session 3053. Status: **accepted**. Finding 2473-W08. Context: ISO 32000-2 §7.6.4.2 (bit 3, print); trap 5; `crates/viewer-core/src/viewer/printing.rs` ("silent in this crate and loud in the host"); `crates/viewer-host/src/printing.rs`, `spool.rs`; `crates/viewer-gtk/src/host/printing.rs`; `crates/viewer-qt/src/host/printing.rs`.

## What was wrong

Where the core answered no print page for an index — a page the document has not got, or one whose marks will not fit a raster at the job's resolution — Qt's `print_page_wait` reported the sheet with no sentence, so the status line and the job's last word said only "page N did not print". GTK said "page N is not this document's to print", and the spool wrote the same words itself: two copies, and a third host without one.

## Decision

`viewer_host::printing::not_to_print(page)` is the one sentence, and it names both cases the core's `None` covers: "page N did not print: the document has no such page to print, or its marks will not fit a raster at this job's resolution". GTK re-exports it, the spool calls it, and Qt hands it to `sheet_reported` as the page's report, which keeps a sentence naming its page as it was said and carries it into `print_finish`'s last word. The old GTK wording was also narrower than the case: a page too large for the job's raster is the document's to print.

## Tests

viewer-qt `a_page_with_no_print_page_is_said_with_its_reason`: during a granted job, page index 9 999 of a short document answers `[0, 0]`, the status line is the sentence, and the job's last word holds it. Before: "page 10000 did not print".
