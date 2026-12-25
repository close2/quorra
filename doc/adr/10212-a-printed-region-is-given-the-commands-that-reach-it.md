# 10212 — A printed region is given the commands that reach it

Status: accepted. Session 3327. Builds 3200-P09.
Code: `crates/print-job/src/xps/near.rs`; `region`, `shown` and `raster_mask` in `crates/print-job/src/xps/write.rs`.
Clauses: ISO 32000-2 §11.3.5, §11.4.7, §11.7.5.2, §10.8.3.

## What was counted

What XPS markup cannot state is drawn by the oracle, a region at a time, and a region shows every command up to its
last. The page's list was copied for each region, cut there and given to the rasteriser, which measured every command to
leave most of them out. On a page of plain squares, each with a `Multiply` one over half of it:

| regions | commands given, before | after | time, before | after |
|---|---|---|---|---|
| 100 | 10 100 | 698 | 0.39 s | 0.17 s |
| 1 000 | 1 001 000 | 5 535 | 5.4 s | 1.3 s |
| 10 000 | 100 010 000 | 57 205 | 136 s | 11.8 s |

The times are of one busy machine and are there for their shape. Half of what is left of the last one is
the rasteriser's threads woken for each region: with one thread the same page takes 5.8 s.

## Decision

**The page's commands are filed once by where they can mark.** The raster is a grid with about a cell for each
command, between 8 and 256 a side. A command is filed in each cell its bound touches. One that spans more than 64
cells, or that cannot say where it marks, is in a list answered for every region. A region is given the commands of
its cells up to its last, in the page's order.

**The pixels are the same by the rasteriser's own rule.** It leaves out a command whose bound, grown, misses what it
draws (ADR 1841). The bounds here are the same ones, grown by more, so nothing it would have drawn is left out. 2 408
regions of this crate's tests were drawn both ways in one run, whole and in windows of the page, and each was the same
to the byte. The packages of the three pages above are the same files.

**The tables are not copied.** The list a region is drawn from keeps the page's clips, masks and images, and is
lent from region to region with its commands taken out. A soft mask's raster uses the same one.

**What is drawn whole still is.** A whole page as one raster takes every command. So does a list with a plane beside
it: the black of a page blended in four components, the transfers, the spot colorants. Those planes are drawn from
lists of their own that fewer commands would put out of step.

## What stays

A page-wide mark is drawn again in every region over it, because it shows there. Many of them under many regions still
multiply.
