# 11614 — A pictured document keeps its attached files

Status: accepted, 2027-01-01. Built in `as_pictures/files.rs`. Supersedes, in ADR 11577, the statement that
they are not carried and that PDF/A-4f is not offered. Clauses: ISO 32000-2 §§7.6.7, 7.9.6, 7.11.3, 7.11.4 and 14.13; ISO 19005-2 section 6.8; ISO 19005-4
section 6.9 and Annexes A and B. Tests: `tests/archive/a_document_as_pictures.rs`.

## The problem

A document written as pictures lost every file it held. Nothing about an invoice's XML stopped its page from being archived.

## What can be done, by what each costs

1. Judge each file here against the target. A second reading of rules that have one.
2. **File them in the new file and convert it**, which already happens to it, so the rows for attached files
   answer them: kept, set on appended pages, attached, or removed and named, as the profile says.
3. Leave them out.

## Decision

The second.

- **Every file the document reaches**: its name tree's, its catalog's and document parts', then an annotation's, a page's and a structure
  element's, each once. One a later version of the document no longer names is not brought back.
- **The bytes are the producer's**, with the name, the description, the relationship, the media type and the two dates. The stream around them is written anew, since its filters
  or its encryption may be what stopped the document.
- **Left out, each named**: data no filter decodes, the encrypted payload of an unencrypted wrapper, the other files of a set, and
  what is past a GiB of files.
- **PDF/A-4f is offered** where the document holds a file, since Annex A.2 asks one.
- **If no file with them stands**, the document is tried without them after it was tried without its information: a
  file somebody attached is worth more than the title. Then with nothing.
