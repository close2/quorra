# 10952 — Text in a scan is recognised on the machine and laid under the picture

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3461. Clauses: ISO 32000-2 §9.3.6, §7.5.6. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Foxit offers it as a scan opens, Acrobat when somebody tries to select on one [F-manual p. 129, A-ocr]. A dialogue asks pages and
language; the choice that matters is invisible text under the picture, or editable text instead of it [N-ocr, W-ocr]. It goes wrong with the wrong
language, crooked pages, files that already hold text, and editable results that no longer look like the page. Adobe advises keeping a copy [A-ocr].

**In special tools.** OCRmyPDF keeps the producer's pictures, turns and straightens, leaves pages with text alone and names what its engine cannot do
[Z-ocrmypdf]. It also says to run it only on files one trusts [Z-ocrsec]. SumatraPDF uses the system's engine, recognises while one reads, and writes
nothing until asked [S-ocr].

**In ours.** No engine. The other half is built: invisible text laid under a picture, each character where it stands
(`crates/pdf-archive-convert/src/fonts/photographed/text_layer.rs:1`, ADR 9981).

## Decision

We should have it: a scan that cannot be searched, copied or heard is half a document, and scans are what people are sent.

1. When a person drags over, searches or copies on a page that is only a picture, one line appears: **This page is a picture. Read its text?** Nothing
   starts by itself.
2. It reads the visible page first and then the rest, and says so in the bar, with a stop. The language is the reader's (`preferences.rs`), changed in
   the same line.
3. The text can then be selected, searched, read aloud. **It lives beside the document** until Save puts it into the file as an update that Undo can
   take back before.
4. The picture is never replaced. Text that was recognised is marked as such wherever it is copied from or listed.
5. Pages that already have text are left alone and counted. Straightening crooked scans is ADR 11129.

**By system.** Windows and macOS have an engine of their own, which needs no download but runs outside our sandbox unless a worker of ours calls it.
Linux has Tesseract from the distribution.

**Beneath the window.** Invisible text is §9.3.6's rendering mode 3, written by §7.5.6's update. The engine runs in a worker of its own, locked like
the decoders' (`crates/pdf-sandbox/src/lockdown.rs:54`), is given pixels and gives back characters with boxes. That is what OCRmyPDF cannot promise.

**Scope.** Ratified on 2026-12-28, `doc/scope-ratifications.md`: *Text recognised in a producer's picture*, with principle 3's exception for Tesseract.

**Size.** Six to eight rounds: worker and engine two, the way back to page coordinates one, the window two, writing one, languages and measuring one
or two.

**Answered** (`doc/questions/A2948`). Tesseract in the locked worker, after a look at what there is in Rust (item 8).

## Not chosen

- Editable text instead of the picture: it changes what the producer's page looks like, and that is where the complaints come from.
- Reading by a service on the network: the page would leave the machine.
- Recognising every scan as it opens: work nobody asked for on the way to page one.
