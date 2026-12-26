# 10396 — A file goes when nothing names it

Status: accepted, 2026-12-26. ISO 32000-2 §7.5.6, §7.11.4.1, §14.13. Finding 3361-C01. Code: `crates/pdf-model/src/holders.rs`,
`attachment::filing::let_go`, `let_go_of` in `crates/pdf-model/src/view/writing.rs`, `remove` in `crates/pdf-transform/src/attachments.rs`.
Tests: `crates/pdf-model/tests/attachments_filed.rs`, `crates/pdf-transform/tests/writer.rs`.

## Context

A person takes a file out of the document, and the save marks its objects free. That is right only if nothing else names them: §7.3.10 makes a
reference to a freed object null, so whatever still named the file loses it, and nothing says so. The code asked two places, the catalog's `/AF` and
the page's attachment annotations. §14.13 gives `/AF` to a page, marked content, a structure element, an `XObject`, a document part and an annotation
as well, and a name tree may file one specification under two keys.

## Decision

**The document is asked, and no list of places is kept.** `Holders::of` walks from the trailer through every object, each once, as it reads after the
save. An object the walk reaches is named by something and stays in use. One it does not reach is marked free. A list would be wrong again with the next
clause that can name a file.

**One function decides for both writers.** The window's save and `pdf-transform attachments --remove` call `filing::let_go`. The save asks after its
other writers, so a file goes together with the deleted annotation that also named it.

**Each object is decided alone.** A specification nothing names is freed even where its stream is still used through another specification.

**A holder nothing leads to holds nothing.** An annotation an earlier writer left behind, on no page's list, is not a reason to keep a file.

**The person is told what names it**, in words they can find it by: "a Formula element's /AF on page 1", `the name "copy.xml" in the same tree`. The
transform says "unreferenced" only where it is.

**A PDF/UA claim stands.** Everything an element or a page names is there as it was, so nothing the claim rests on changes.

## Cost

One read of every object in the document, once for a save that takes a file out, and never otherwise.

## Rejected

- **Asking more places by name.** That was the fault, with a longer list.
- **The same question for a deleted annotation or page.** The standard gives each one place that lists it, `/Annots` and `/Kids`, and a person who
  deletes it means it to go though a link still points there. Those acts mend or count what names them (ADRs 8165, 7469).
