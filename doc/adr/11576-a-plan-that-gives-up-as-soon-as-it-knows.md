# 11576 — A plan gives up as soon as it knows

Status: accepted, 2026-12-31. For the divided read of a content stream. Builds on ADRs 1880, 1894 and 11183.
Code: `sync_point` and `begins_with_text` in `crates/pdf-model/src/content/divide.rs`.

## The question

A long content stream is read in pieces where a plan finds points to cut it. Where there is none the plan's work is lost, and the stream is read as one. ADR 11183 took away the
plan of a stream with no `Q`. Two costs were left:

1. Each piece begins at the first painting operator after its target. Where nothing is painted for long, the search of every target went on to the stream's end: as many lexes of
   the stream as it has pieces.
2. Every text object belongs to the last piece. Where one begins in the first piece there is no cut, and the plan found that out after it had lexed everything.

## Decision

The search of a target ends at the next target, whose own search goes on from there. A piece in which nothing is painted has no beginning of its own and belongs to the piece before.

Where the letters `BT` stand in the first piece, that one piece is lexed, and where a text object begins in it the stream is read through its window with no plan. The letters are
looked for first because most streams of this size have none there. A window also tells how far the reading has got, which a plan does not.

## What it costs and buys

Instructions in user mode of one interpretation, `perf stat`, a made stream of 24 MB, 8 threads:

| stream | read | before | after |
|---|---|---|---|
| `q 0.5 g Q`, nothing painted | after the inflate | 30.82 G | 13.57 G |
| the same | default (as it is inflated) | 12.02 G | 12.03 G |
| one text object, then lines | after the inflate | 10.76 G | 7.96 G |
| the same | default | 14.21 G | 11.43 G |
| a path painted on each line | after the inflate | 11.13 G | 11.13 G |
| the same | default | 11.12 G | 11.11 G |

The first figure before followed the number of pieces: 24.28 G on 4 threads, where there are fewer. The one after is 13.54 G there.

## What is left

A stream whose first `Q` stands near its end is still planned, for 14.36 G against 10.94 G in one piece: that the only cut comes so late is known when it is reached. And no share is
shown while a stream is inflated and planned.
