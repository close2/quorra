# 8862 — An attachment no page carries names its own cause, whatever the row's on-failure

Status: accepted. Session 3083. Refines ADR 2536's third decision. Built in
`crates/pdf-archive-convert/src/prepare/appended_pages.rs` (`NoPage`, `attachments_to_lay_out`). Clauses: ISO 19005-2
section 6.8 and ISO 19005-4 section 6.9 (paraphrased: an embedded file is admitted only where it is itself a file
conforming to a part of ISO 19005, and at part 4 only in the 4f flavour otherwise).

## Context

ADR 2536 lays out, on appended pages, an attachment the target does not admit where this reader can set it as text or
draw it, and gives every other file the row's `on-failure`. Under `discard` each removed file was named with the cause
that held. Under `stop` all of them collapsed into one sentence listing five causes at once — not text, PDF, PNG or
JPEG; does not decode; text past 256 KiB; past the sixteenth; and `stop` itself — so a person refused by
`no-data-loss` could not tell a bound from a file this reader does not read. Thirteen files across pdf.js and
`doc/corpora` were refused that way.

## Decision

1. **One sentence per cause.** The cause is a value (`NoPage`: not text, not decoded, too long, past the count, not
   drawn). Under `discard` its reason is the removal's, as before; under `stop` it is a refusal sentence of its own,
   each ending with the row's `on-failure` and what `discard` would do instead. The fifth item of the old list, `stop`,
   is not a cause of its own: it is the row's answer to every cause, so every sentence names it.
2. **UTF-8 XML is text, and was already.** MathML, XHTML and the like are UTF-8 text free of control characters, so
   `reads_as_text` sets them as written under `MOST_BYTES_AS_TEXT` (ADR 2536's second decision). A test now holds it
   under `stop`. Where an XML file is refused, the cause names what held: in the corpora it is the count.
3. **Office and spreadsheet formats stay the profile's `stop`.** A docx, a Quattro Pro or Lotus 1-2-3 sheet and a
   Distiller `.joboptions` past the count are not text this reader sets nor a file it draws. Turning them into pages
   is a program's work, and RFC 0014's `derive` is the row that names one; this converter runs none of its own.
4. **The bounds stay where ADR 2536 set them.** Two of the thirteen files (`bug1997343`, 19 file specifications of
   small UTF-8 XML and HTML; `064034`, 18 of one Distiller settings file) are refused only by the sixteen-file bound.
   Raising it to `preserve::MOST_PAGES`, the page budget every laid-out file spends at least one page of, is its own
   argued decision (`doc/todo/72` section 4).

## Consequences

The 13 files refuse as before, and each now says which cause held (`doc/history/3083`). A refusal under `stop` from a
drawing carries the drawing's own refusal (ADR 8863).
