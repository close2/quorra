# 11465 — The line says nothing unasked of a drawn signature

Status: accepted, 2026-12-31. Settles ADR 11107, points 1 and 8. Clauses: ISO 32000-2 §12.7.5.5, §12.8.1. Code: `crates/viewer-core/examples/looks_signed_census.rs`.

## The question

ADR 11107 lets the line above the page say, without being asked, that a file holds no digital signature though a page looks signed. It is on only if at most one in a hundred of the files told is told wrongly, read by eye on
real files.

## What was measured

The first twenty pages of the documents under `doc/` and of 12000 drawn at random from the cache of files of others; 15830 opened. Eight were told, and all eight were read by eye.

| | files |
|---|---|
| a drawn signature, or a picture of one | 6 |
| a sentence of running text, broken so that a line begins with *digitally signed by* | 2 |

## Decision

1. **The line stays silent.** One in four was wrong, and the bound is one in a hundred. As ADR 11107, point 8, has it: the unasked line goes, and *Is This Signed?* stays.
2. **The dashed plate stays**, beside its frame. It stands at the place, says what it means there, and takes nothing over the page. It is wrong on the same two pages.

## What this does not settle

- Both wrong ones begin with a small letter, as the middle of a sentence does and as no program of the six prints it. A rule on that would have told none of the two. It was found on these files, so it has to be measured on others before
  anything rests on it.
- About one file in two thousand is told. To show a rate of one in a hundred takes some hundreds of files told, which is more than the whole cache is likely to hold. The bound may have to be put another way before it can be met.

## Not chosen

*Sharpening the rule and turning the line on in one step*: the eight files that led to the rule cannot also prove it.
