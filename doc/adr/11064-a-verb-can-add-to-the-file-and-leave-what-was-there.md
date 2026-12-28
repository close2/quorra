# 11064 — A verb can add to the file and leave what was there

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3462.
Clauses: ISO 32000-2 §7.5.6, §12.8.1, §12.8.2.2. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** mutool and SumatraPDF's tools can write *incremental* as one option among fifteen [su-tmerge]. qpdf always writes a new file; its option to
replace the input does so after success [qpdf-cli]. pdfcpu writes over the input when no output is named [pdfcpu-start].

**How it goes wrong.** After any tool that writes anew, a signature is gone. After one that adds, what was deleted is still in the file.

**Better in a specialised tool.** None found that tells a person which of the two happened.

**Ours.** Attaching a file is an update, as is everything done in the document as a folder. The `pages` verb always writes a new file, though the writer for
updates knows inserting, deleting and replacing pages (`crates/pdf-transform/src/update.rs:179`) and has no verb (`doc/todo/58` §2).

## Decision

1. **`--keep-history`** on `pages`, `details` and `attachments`: the old bytes stay as they are and the change is added. **Without it a new file is
   written**, except for `attachments`, as today.
2. **On a signed document it is the other way round**: the change is added, unless `--new-file` is given, and the report says what the signature then
   covers and whether its owner allowed such a change (§12.8.2.2).
3. **Said each time**: *added 14 kB; the 3 deleted pages are still in the file* or *written anew; the signature by … no longer holds*.
4. **Window**: *Save* adds, *Save a fresh copy…* writes anew; the second is there today. After pages were deleted, *Save* has a line *The deleted pages
   can still be read out of this file. Save a fresh copy instead*.
5. `--replace-input` holds for both: the new file is written beside and put in place in one step.

**Systems.** None.

**Beneath.** The writer exists; what it does not yet put in order after inserting, fields, bookmarks and layers, is `doc/todo/58`'s list and comes first.

**Scope.** `CLAUDE.md` wants an edit written back by an update; this gives the command line the same.

**Size.** 3 rounds, two of them that list.

**Left to the owner.** Nothing.

## Not chosen

- *Always adding*: a file from which somebody took a page must not hold it unsaid.
- *Undoing the last update by a verb*: ADR 11071 offers the older state as a file, which is safer.
