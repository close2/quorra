# 11590 — The bookmarks, labels and links of a pictured document are written anew

Status: accepted, 2026-12-31; built in `as_pictures/ways.rs`. Supersedes, in ADR 11577, the statement that its
third option is not built. Clauses: ISO 32000-2 §§12.3.2, 12.3.3, 12.4.2, 12.5.6.5 and 12.6.4; ISO 19005-2 sections
6.3 and 6.5.1, ISO 19005-4 sections 6.3 and 6.6.1. Tests: `tests/archive/a_document_as_pictures.rs`.

## The problem

A document written as pictures lost its bookmarks, its page labels and its links, so an archived book of 400 pages could
only be leafed through. Those say where a page is, and the page is still there.

## What can be done, by what each costs

1. **Copy the objects.** They name the old pages, and may be the very thing that defeated the conversion.
2. **Read each with this viewer's own reader and write it again** for the new pages. What cannot be read is
   what the window did not offer either.
3. **Write every entry, dead ones too.** A bookmark that does nothing says a place exists that does not.
4. Leave them out.

## Decision

The second.

- **What is kept leads somewhere**: a page of this file, a web address, a place in another file, or one of the
  four page turns §12.6.4.12 names, which are the actions both parts permit of those a link had. Of a chain of actions the first such
  one is kept.
- **What leads nowhere is left out and counted** in the report, the history and the statement page. A
  bookmark that leads nowhere and heads others that do stays as their heading: its text is how they are read.
- **A link the window did not offer**, hidden or in a layer that is off, is not one of the ways and is not counted.
- **Places are carried into the new page's space**, which is upright and starts at the lower left corner. A
  line across a page that was turned is a line down the new one, so `FitH` becomes `FitV`.
- **A link draws no border**: the picture holds the one the window drew.
- **Labels are written from what each page was called**, so a page left out does not shift the others.
- **The ways come after the information in the order of what is given up**: a file that does not stand with the
  packet is tried with the information, then with the ways alone, then with nothing.

## Cost

An action is written once however many links share it (ADR 10606). At most 262,144 links are written, and the
rest are counted as left out.

A link's text for a person who cannot see it (`/Contents`) is not carried; neither target of these pictures
asks one.
