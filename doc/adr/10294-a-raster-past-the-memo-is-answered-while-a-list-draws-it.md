# 10294 — A raster past the memo's budget is answered while a list draws it

Session 3343. Status: **accepted, built**. Finding 3303-P18, the memo's half; ADR 10297 is the decode's. Amends ADR 3999. Context: ADRs
0374, 0798, 4171, 4228, 6941; `doc/questions/A1283`.
Code: `crates/pdf-model/src/content/document_memo/lent.rs`, `document_memo.rs` (`keep`, `lend`, `borrowed`).
Tests: `crates/pdf-model/tests/document_memo.rs`, `visible_frame.rs`.

## What was wrong

An open document keeps up to 64 MiB of decoded pictures. A photograph of more than 16.7 million samples is past that alone and was
decoded again at every reading of its page: a field filled, a layer switched, a comment written. A page whose pictures pass it
together did no better, since each was dropped just before the next reading asked for it. All the while the page on the screen held those very
samples.

## The decision

**A raster the memo has no room for is remembered by a handle that does not keep it alive** (`Weak`). A reading made while a list
still draws the raster gets the same allocation, so nothing is decoded and nothing is uploaded again. When the last list goes, so do the
samples.

- **The budget is where the owner left it** (A1283). It bounds what stays alive after the pages have gone, and no sample does here.
  The memory a second reading takes goes down, because it no longer makes a second copy.
- **What an entry holds is bounded**: at most 32 of them, each key at most 32 KiB, so 1 MiB at the worst (ADR 0798 is the reason a key is
  asked its size). A raster under 1 MiB is not worth a place.
- **A photograph shown in part is known by what was shown.** Past the budget a page keeps only the window of a picture it shows
  (ADR 6941), and such a window was kept nowhere, because every key names the whole picture. Here the entry also holds the
  placement and the page's boundary, compared exactly. A page that shows any other part decodes its own. A window has no smallest
  size, because its decode walked the whole picture.
- **A raster found this way is kept again where the budget admits it**, so it counts as recently used.
- **A read ahead takes nobody's place**, as ADR 4228 has it for the memo itself.
- **A memo turned off knows none.**
- **A picture with its mask at device scale is not remembered so.** The mask's bytes are in the allocation the handle would keep.

## Measured

The first page read again with its previous list alive, release build, on a shared machine. The instructions are this process's; the
decoder's own run in the worker and are not in them, but a page answered from the list asks the worker for nothing.

| | before | after |
|---|---|---|
| `issue12841_reduced.pdf`, one 5 280 × 3 792 photograph shown in part | | |
| second and third read | 87 to 169 ms | 1.1 to 1.5 ms |
| instructions the second read adds | 6.1 M | 2.1 M |
| most memory held, three reads | 115.6 MB | 108.6 MB |
| `22060_A1_01_Plans.pdf`, pictures that together pass the budget | | |
| second and third read | 399 to 812 ms | 7 to 13 ms |
| instructions the second read adds | 568.9 M | 45.8 M |
| most memory held, three reads | 471 to 479 MB | 305 to 316 MB |

The first read is unmoved: 10.05 M instructions before and after on the first file, 566 M and 569 M on the second.

## What was considered

**Keeping the one most recent raster past the budget**, which the review proposed. It would hold any size of photograph after its page had
gone: 80 MB for a frame of the first file's size, and up to a gigabyte by `MAX_SAMPLES`. That is a new figure for the owner's bound, and it buys only the case where
the page's list has gone, a turn away and back.

**What is left**: that turn, on a photograph past the budget, decodes again, as A1283's figure has it. A host may set a larger one.

**What it costs in readability**: a second place to look, in a file of its own, which only `Held` knows.
