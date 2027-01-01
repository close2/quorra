# 11625 — The command line lists the files of every part of a document

Status: accepted. Session 3551. Finding 3223-T12. ISO 32000-2 §14.13.4 to §14.13.7 and §14.13.9.

Code: `crates/pdf-model/src/attachment/linked.rs`, `crates/pdf-transform/src/attachments.rs`.

## Context

§14.13 lets a page, an annotation, a form or image `XObject`, a run of marked content and a structure element carry files. Most of the
associated files of the corpora are on structure elements: the MathML of a formula. The readers for all of them exist, and nothing asked
them, so `quorra-transform attachments` said of such a document that it holds no file.

## Decision

**A reading of the whole document, in `pdf-model`, for a caller that was asked for one.** It enters every page and every structure element.
A window asks for its files as a document opens, and that path may not do this (`CLAUDE.md` principle 2), so the windows are as they were.

**A file is listed where its object is stated, drawn or not.** §14.13.7 speaks of the whole object. For marked content §14.13.5 asks for
the tag `AF` in the content stream, and the stream is not run: the property list is read from the resources. Its `MCAF` has no other use,
so the one thing listed too much is the file of a list no sequence selects, and that file is in the document.

**Each file once, under the first part that carries it**, in this order: the name tree, the catalog and the document parts, then page by
page the file attachments, the page, its annotations, and what its resources name; then the structure tree. The list gives the page. For a
structure element it is the page of its `/Pg`, and none where it states none.

**A form many pages share is read for the first of them**, so a long document costs its objects once.

**Only the name tree's files are removed**, as before. A removal by number of any other says which part carries the file.

## What it costs

The list of a document can be longer than it was, and a library caller's number in that list can mean another file than it did. 4096 files
beyond the catalog's are listed and no more, which a warning says. A soft mask's group is not looked through. The mounted folder shows the same list,
because it asks the same verb. A file outside the document (§14.13.2's other form) is still not listed here, since there is nothing to
save.
