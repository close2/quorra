# 10963 — Text and tables go to other programs, and a layout does not

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §14.7, §14.8. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Export to Word asks whether the text should flow or keep the look; to Excel whether a sheet holds a table, a page or everything,
and which signs separate thousands [A-word, A-excel, W-convert]. It is in every product's first line. It goes wrong in one of two ways: the look is
kept by boxes that cannot be edited, or the text flows and the page is gone.

**In special tools.** ABBYY sells conversion as its first strength [Z-abbyy]. Okular lets a person draw a frame around a table, move its lines and
copy it, which is little and works [K-book].

**In ours.** Text by section with its structure, as JSON for programs (`crates/pdf-model/src/retrieval.rs:77`, `tools/pdf-retrieve/src/main.rs:1`),
and the clipboard. Not a file a person can open, and no tables.

## Decision

In part, in this order.

1. **Copy as a table**: select, choose it in the context menu, see the columns drawn over the page, move a line, copy. It pastes into any spreadsheet.
   A tagged table needs no lines.
2. **Save the text as…**: plain text, Markdown or HTML with headings, lists, tables and pictures, in the order of the tags, or in the order we read
   where there are none, and the first line says which.
3. **All tables of the document** as CSV, one file each, with a preview list.
4. Word, later and only as flowing text with headings, tables and pictures, for which a small writer of the format is enough. The window says before
   that the look is not kept.
5. No PowerPoint.

Better than theirs for whoever wants the words and the figures; worse for whoever wants the same page in Word, and that wish fails in all of them.

**Beneath the window.** The structure tree where there is one (`crates/pdf-model/src/structure.rs`); otherwise lines and gaps of the text. The writer
runs in a confined worker.

**Scope.** What is written is no PDF, so the authoring line does not speak of it. If the owner reads it otherwise, a sentence there would have to say
that exporting a document's own content is no composing.

**Size.** Table copy two, text and HTML three, CSV one, Word five.

**Left to the owner.** Whether Word is wanted at all, since it is the most asked for and the least satisfying.

## Not chosen

- Keeping the look by text boxes: nobody can edit the result.
- Calling another program such as LibreOffice to convert: a large program that would read untrusted files outside our sandbox.
