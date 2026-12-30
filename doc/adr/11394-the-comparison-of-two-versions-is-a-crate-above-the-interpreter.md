# 11394 — The comparison of two versions is a crate above the interpreter

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §7.5.6, §12.8.1, §12.8.2.2. Part one of three of [11103](11103-objects-tell-that-a-page-changed-and-pictures-words-and-strokes-tell-where.md) and [11104](11104-every-signature-that-holds-is-a-baseline.md).
Code: `crates/pdf-difference`; `pdf_signature::revision::Comparison::changed_objects`.

## Context

Three things ask where two documents differ: what was changed after a signature (ADR 11103), two documents a person opens to compare ([10950](10950-two-documents-are-compared-where-they-are-read.md)), and an archive beside its original
([11054](11054-an-archive-is-seen-beside-the-original-before-it-is-kept.md)). The first needs signatures, all three need a page's marks and words.

## Decision

**A crate of its own, `pdf-difference`**, over `pdf-syntax`, `pdf-signature`, `pdf-render` and `pdf-model`, and under `viewer-core`.

- Not in `pdf-signature`: that one never reads a page, and `pdf-model` stands on it, so the comparison there would close a circle.
- Not in `pdf-model`: nothing a page is drawn from needs it, and the interpreter's crate is the largest already.
- Not in `viewer-core`: the converter and a command at a terminal need the comparison and no window.

**Signatures stop at one module.** `Baselines` knows them. `Plan` follows changed objects between two versions of one file. `look` takes two pages of any two documents and nothing else, which is what ADRs 10950 and 11054 call.

**`Comparison` hands out what changed, with the kind it gave each object.** There is one judgement of what an object is, and the finder adds none of its own.

**The page is not drawn yet.** Part two puts the drawn pictures beside the marks and the words in `look`, and until then a picture stored again is a place marked as a picture, whatever it shows.

**A budget is steps, and a time beside them where the caller has one.** Equal input has to give an equal answer, which a clock alone does not. Spent, it says that not all was compared: every page is then one to look at, or the page is
*cannot say*. The interpreter's own bounds hold for the two drawings; the memory of the process is part three's, with the locked worker.

Nothing calls the crate yet, so nothing of it can run before page one.

## What it costs

A page of each version is interpreted twice where it has annotations, once with and once without them, because what lies over a page has to be told from the page. The second time finds its fonts loaded. The made document with a thousand
pages takes about 0.12 s in all.
