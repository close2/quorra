# 11482 — What could not be searched is said

Status: accepted, 2026-12-31. Builds point 4 of ADR 10982 for one document. Clause: ISO 32000-2 §9.10.2. Code: `crates/viewer-core/src/words.rs`, `crates/viewer-host/src/find_list/said.rs`, `crates/viewer-host/src/finding.rs`.

## The question

A person looks for a name in a scanned contract and reads *not found*. They take it for an answer, and it is none: nobody looked. What does this program say, and how does it know?

## Decision

1. **Two kinds of page are told apart.** One has a picture and not one letter or digit that can be read: a scan. The other shows letters whose font does not say which they are; §9.10.2 names the ways to
   find out, and ends with none left.
2. **The last line under the list names them**: how many of each and the first by its name.
3. **Beside the words stands *Not found, but 12 pages cannot be searched*** and never *Not in this document* where there is such a page.
4. **The windows that do not know of such pages say less**: the sentence of the status line is *not in this document's text*, which is true of a scan too.

## What is not caught

- **A page with a picture of words and a little text beside it**, a scan with a page number. Its text is searched and its picture is not, and to say it of every page with a photograph would make the line worthless.
- **A font that names its letters wrongly.** The search believes the file.
- **Letters drawn as shapes.** They are a drawing to every reader.
