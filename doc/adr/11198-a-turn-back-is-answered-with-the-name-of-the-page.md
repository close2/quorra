# 11198 — A turn back is answered with the name of the page

Status: accepted. Session 3480. Closes 3377-N03 for pages that cross as marks; extends ADR 10210.
Code: `crates/viewer-confined/src/protocol/{last_sent,payload,query}.rs`; the wire is `PDFVCF46`.

## What was counted

A turn back sent the whole page again, 988 KiB on `ISO_32000-2_sponsored_EC3.pdf` and 525 on the WTPDF. The name is 0.35 KiB. The host held it: it keeps the marks
of the spread just left, by their bytes, so that a device finds its uploads again (ADR 4269). It had to be sent the bytes to find that out.

## Decision

**The question of a frame says whether the host still holds the marks of the pages just left.** The worker remembers them too, by a weak reference to each page's marks, and names a page that is still the same marks. The host finds it in its store or
refuses the answer, as it does for a page of the last answer.

- **The store is the one that was there**: the last spread left, inside the budget the host set for the document's memo.
- **What changes a page drops it by itself.** An edit, a layer or a field makes other marks, and other marks are not the ones referred to.
- **One byte is enough**, because both sides keep the same pages: those carried as marks by one answer and not by the next, until another such answer. What
  only the host knows, its budget and an answer it lost, is what the byte says; after either a page crosses whole.

## What it does not do

A page that crosses as pixels is not kept once it is left. The worker lets its raster go and draws it again, so it has nothing to compare,
and a store of rasters would cost some megabytes a page on both sides.

## Rejected

- **The question naming each page left and the number of its answer.** It says the same in 24 bytes more a question. What it would save is the end of the
  session where the two rules came apart: the host refuses a name it holds nothing for. A test holds each side to the rule.
- **The worker guessing the host's budget and what it lost.** It cannot know either.
