# Q2596 — Should `as-if-printed` keep a tagged document's forbidden-annotation marks on an appended page, outside its structure tree?

Source: round 3096; ADRs 1942, 3509, 8942; `doc/profiles/as-if-printed.toml`.
Status: **open** — answered when `A2596-should-as-if-printed-keep-a-tagged-documents-forbidden-annotation-marks-outside-its-tree.md` exists beside this file.

## What the round found

ADR 8942 made `as-if-printed` answer the four forbidden-annotation rows (ISO 19005-2 and ISO 19005-4 section 6.3.1)
with `preserve`, `placement = "append"`, `on-failure = "discard"`: the marks an annotation drew are kept, back on the
producer's page or on an appended one, and only an annotation whose marks no page can carry goes. In a **tagged**
document no page carries them unless the profile takes the loss `tagging-of-preserved-marks` (ADR 3509: the marks stand
on an appended page, enclosed as an artifact under ISO 32000-2 §14.8.2.2.2, never on the producer's tagged page), and
`as-if-printed` does not take it. So at PDF/A-2b and part 4, each forbidden annotation of a tagged document goes, marks
and all. Level A and Level U refuse the loss whatever a profile says (A1011, Q1023), so only 2b and part 4 are asked.

ADR 1942's rule (a profile is a lower bound; where the standard leaves a lossless answer and a lossy one, a shipped
profile picks the lossless one) does not settle it alone, because neither answer loses strictly less:

- **Taking the loss** keeps the marks, as a print does, and loses their place in the structure tree, which paper never
  carried; the annotation and its structure element go under either answer. But the marks then stand on an **appended
  page**, not where a print had them, and the document's PDF/UA claim is cut, because the conversion names an appended
  page's content as untagged (`accessibility::bearing`, `preserved-as-page`).
- **Discarding**, as now, loses the marks, keeps the page count, and keeps a PDF/UA claim the document met
  (`forbidden-annotation-removed` is neutral to the part).

## What the tree does meanwhile

`as-if-printed` discards each forbidden annotation of a tagged document at 2b and part 4, naming its marks as not kept
(ADR 8942); an untagged document's marks are kept.

## The ask

At PDF/A-2b and part 4, should `as-if-printed` state `tagging-of-preserved-marks = "discard"`?

1. **Yes** (recommended): the profile's yardstick is a print scanned back in. A print carries the marks and no structure
   tree, and the profile already accepts an appended page for an untagged document's marks (ADR 8942), so the tree is the
   only new loss, and it is one paper never had. The PDF/UA claim goes on such a document, named in the report.
2. No, as now: a tagged document keeps its claim and its pages, and loses the marks of an annotation the target
   forbids. `as-shown` remains the profile that keeps them.
3. Yes, except where the document claims PDF/UA: the profile cannot say this today (the loss is a profile key with no
   condition), so it would be a build of its own.
