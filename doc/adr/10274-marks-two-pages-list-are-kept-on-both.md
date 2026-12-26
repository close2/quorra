# 10274 — Marks two pages list are kept on both

Status: accepted. Session 3339. Finding 3278-L01. Clauses: ISO 32000-2 §12.5.2; ISO 19005-2 section 6.3.1, ISO 19005-4 section 6.3.1. Amends
ADR 9946. Code: `crates/pdf-archive-convert/src/prepare/appended_pages.rs`, `fenced.rs`, `lib.rs`.

## The problem, for any PDF

§12.5.2 gives an annotation one page. A file may list one on two pages all the same, and the window draws it on both. Where ISO 19005 does not admit
the annotation and no page can be appended for its marks, a profile has the page drawn as a picture with them. What was left to place was filed by the
annotation alone. The second page took the first one's place, one page was asked for, the count of marks without a place did not fall, and the
picture was thrown away: both pages lost the marks.

## The mitigations

| mitigation | what it costs |
|---|---|
| the marks dropped and named | what the window shows |
| **a picture of each page that lists it** | those pages' text as text |
| a picture of the first page alone | the marks on the other |
| the annotation copied, so that each page has its own | nothing here: the copy is as little admitted as the first |
| a refusal | the archive |

## Decision

**What is left to place is filed by the annotation and the page.** Each page that lists it is kept as the picture that holds its marks, under the profiles
that take a picture there already, and the count falls by one for each. No profile's choice changes.
