# 11060 — Every change to pages in the window is a verb too

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3462.
Clauses: ISO 32000-2 §7.7.3.3, §12.4.2, §7.5.6. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** SumatraPDF has for each: keep, delete, order, rotate, crop, resize, margins, replace pages, page labels [su-cli]. pdfcpu crops, resizes
and cuts [pdfcpu-start]; cpdf scales, moves and crops [cpdf]; pdftk's ranges have *even*, *odd*, from the end and subtraction [pdftk-man].

**How it goes wrong.** cpdf and pdfcpu scale the page and it is not said what becomes of the notes on it. SumatraPDF's replacement compares by page label
and shows with `--dry-run` what will be matched, which is the good example.

**Ours.** `pages` deletes, turns, moves and inserts a second copy (`crates/quorra-transform/src/bin/quorra-transform.rs:3251`), by ranges with *even*,
*odd* and *last*. Replacing a page is in the library and has no verb (`crates/pdf-transform/src/update.rs:179`). Nothing for the crop, the size, the labels.

## Decision

The windows' page work is ADRs 10822 to 10827. Each gets its form here, and both call one plan:

| In the window | Command line, `pages in.pdf … -o out.pdf` |
|---|---|
| Order, delete, turn, duplicate (10822) | `--order 3,1,2`, `--delete`, `--rotate`, `--insert`; there today but for the first |
| In from another file (10823) | `--insert 'b.pdf:2-4@7'` |
| Crop (10824) | `--crop 'x y w h'`, `--crop white`, `--crop none`, with `--only odd` |
| Same size (10825) | `--size A4 --fit content\|paper` |
| Replace (10826) | `--replace '7=b.pdf:1'`, `--replace-by-label b.pdf`, `--list` to look first |
| Numbers shown (10827) | `--labels '1=i,9=1,120=A-1'` |

1. A page with fields inserted twice is not refused but has its fields renamed, as ADR 11058 does for two files.
2. What a deletion breaks, links and bookmarks, is counted in the report, the same sentence the window shows.
3. The change is written as an update, or as a whole new file, by one switch (ADR 11064).

**Systems.** None.

**Beneath.** `crates/pdf-transform/src/pages.rs` and `update.rs`; the labels' tree as `split` writes it.

**Scope.** Crop, order and labels are integers and names a reader already honours. *Same size* puts a matrix before a producer's content, and 10825 asks
for the word *resizing* in the list of what assembling is.

**Size.** 2 rounds, beside the windows' ones.

**Left to the owner.** What 10825 and 10827 ask.

## Not chosen

- *A verb for each*, as SumatraPDF has: with one verb several changes are one pass and one new file.
