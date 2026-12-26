# 10296 — A search takes no page's place in the readback cache

Session 3343. Status: **accepted, built** for the cache; the read on the event thread is left. Finding 3303-P13. Amends ADR 0256.
Code: `crates/viewer-core/src/readback.rs` (`put_where_it_fits`), `viewer/search.rs`.

## What was wrong

The cache holds 4 MiB of page text and dropped the page least recently used. A search reads the pages in a ring. Of a document past
the budget, the page used longest ago is the one the next search reaches first, so each page was dropped shortly before it was
wanted, and no search after the first was any cheaper.

## The decision

A page a search has read is kept only where there is room for it. It drops nothing. A page put on the screen still takes the place of the
least recently used one, because a find bar starts there.

For a ring this is the best a cache of this size can do: whatever it holds is a hit once a round, and it holds as much as fits.

Two searches for one phrase through ISO 32000-2 twice over, 2 046 pages whose text passes the 4 MiB:

| | before | after |
|---|---|---|
| pages answered from the cache | 4 | 1 581 |
| pages asked for and not held | 4 090 | 2 513 |
| pages dropped | 2 459 | 0 |
| the first search | 16.3 s | 12.3 s |
| the second search | 16.5 s | 2.9 s |

The counts are the figure; the times were taken on a shared machine, and the first search does the same work in both. The second reads 467
pages where it read them all.

**What it costs**: the pages held are the first a search read, not the last. Someone who searches backwards from the end finds as many
held, only others.

`a_second_search_past_the_budget_reads_fewer_pages_than_the_first` holds it, forwards, backwards and from the middle.

## What is left

A search's page is still read inside the window's command, 5.4 ms on average and longer on a heavy page, with the window's events
waiting. Moving that read to the thread a turn's read uses changes `viewer-core`'s commands and its deferred reads, which rounds 3333 and
3338 are changing. It is reported for the round after them.
