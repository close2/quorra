# 8936 — One object number answers one allocation

Session 3092. Status: **accepted**. Amends ADR 0260 (the document readable from several threads at once).

## What was measured

`drawn_while_read`'s `every_tracked_first_page_read_in_pieces_is_the_page_read_whole` failed on `bug1771477.pdf`
in some runs and passed in others, with nothing else changed: the whole reading's `resident.rasters` was
4 182 320 where the reading in pieces said 4 029 976. The page draws one 274 × 139 image twice and two 612 × 792
images once each. 4 029 976 is 152 344 + 2 × 1 938 816, so the difference is the small image charged a second time.

The account was not wrong. It charges each raster once by the address of its samples (ADR 4486), and in the runs
that differed the page really held two rasters of that image. A test that read the page whole 300 times under
`tools/bounded.sh` (four rayon threads) gave 4 182 320 in 41 readings. Tracing those readings found the cause.
The page's two `Do`s of the image reached **two different `Arc<Stream>`s for one object number**. The first `Do`
missed the raster cache and decoded the image. The second `Do` found a stream at another address, missed again,
took the decode started ahead for that address, and the account charged a second raster.

The cause is in `pdf_syntax::Document::get`. The interpreter's thread and the pool thread walking the page's
resources for decodes to start ahead (ADR 1321) both missed the object cache for the image's number, and both
parsed it. Each then **inserted its own copy over whatever was there**. The interpreter kept its copy, and the
cache gave out the pool thread's from then on. The race is as old as the cache's lock (ADR 0260). It has nothing
to do with this round's change: one reading of this page differs about one time in seven, so the gate's one whole
reading of the file per run passes or fails by chance.

## Decision

The first copy kept is the object. `Document::keep` stores a loaded object only where the cache holds none under
its number, and returns what the cache then holds. A thread that loaded the object while another did gets the
other thread's copy and drops its own. Every caller of `get` for one number receives one allocation for the life of
the document.

It is fixed here, not in the account or the test, because the address is what everything above `pdf-syntax`
takes as a stream's identity: the raster cache, the table of decodes started ahead, the document's memo and the
resident account all key by it. An account that charged by some other identity would still leave a second decode
of the same image behind, and that decode costs time a page turn pays for.

## Cost

One `entry` instead of one `insert` under the same write lock. The losing thread's parse is still done and then
dropped, as before. Making the load single-flight would save that work, but it would mean waiting on another
thread inside `get`, which has its own recursion guard per thread (ADR 0260), and nothing here measured the
wasted parse as costing anything.

## Checked

- `pdf-syntax`'s `a_second_load_of_an_object_is_answered_by_the_first` replays the race's order on one thread.
- The 300-reading repeat test (not kept, since it costs a decode per reading): 41 of 300 readings odd before the
  change, 0 of 300 after.
- `drawn_while_read` under `tools/bounded.sh`, three runs, all 0.
