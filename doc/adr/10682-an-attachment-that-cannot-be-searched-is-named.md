# 10682 — An attachment that cannot be searched is named

Status: accepted. Session 3431. Review 3428's C05 and C07. Clauses: ISO 32000-2 §12.5.6.23, §7.11.4, §12.3.2.4. Amends ADR 3725. Amended by ADR 10700 (text that spells its words otherwise). Code:
`redact/traces.rs` (`survivors`, `searched`), `redact.rs` (`unsearched_line`).

## Context

The search for the removed words reads each embedded file as text. The document a PDF was made from is often attached to it, as a
compressed package in which no word can be read. The search found nothing there and the report was silent, as if it had looked.

## Decision

1. **An embedded file is named where its data do not decode or do not read as text**, all such files in one line, by their names, at most
   eight. Text is data with no control characters but those of lines and columns, UTF-16's zeros aside. A PDF is not text.
2. **It is named also where no words were removed.** What was marked may be a picture, and the attachment may be where it came from.
3. **Other data that the search would read and that do not decode** share the line, where there are words to look for.
4. **The name of a destination is words.** The keys of the catalog's `/Dests`, and a name under `/Dest` or `/D`, are searched.

## Not chosen

Opening packages and attached PDFs to search them. Each is a format of its own, with its own bounds, and what it holds can be a picture.

Taking attachments out. ADR 3725 leaves what stands outside the region to the reader.

## What it costs

Every redaction of a document with such an attachment has one line more.
