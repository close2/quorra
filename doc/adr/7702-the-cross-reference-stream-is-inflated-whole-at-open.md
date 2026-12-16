# 7702 — The cross-reference stream is inflated whole at open, by measurement

> **Amended by ADR 7829 (session 2953): weighed again on ITU-T H.264, where page one asks for the stream's fifth record, and still not built: the bound on a stream's decode cannot be kept exact by a partial inflate.**

Session 2937, a measure round. Status: **accepted; nothing built**. Rows: §7.4.4 and §7.5.8
(`implemented`, unchanged). Context: ADR 7485, whose lookup reads one record and whose decode stays
whole; ADR 7414 item 3; ADR 7701, the predictor's loop measured beside this; `doc/todo/42` item 1.

## The question

The open of ISO 32000-2 is now its cross-reference stream's decode: 9.39 M instructions of inflate and
about 6.2 M of predictor in a 16.19 M open (ADR 7701). A lookup reads one record, and an inflate and a
PNG `Up` predictor are both sequential, so a record can be had by decoding the stream *up to it*. Could
the open inflate a stream only as far as the records it asks for, and the rest on the first question
about every number?

What that could save is exactly the part of the stream past the furthest record the open and page
one ask for. So the measurement is where that record sits.

## The measurement

`an_open_reads_only_the_records_page_one_needs`'s walk (the catalogue, the page tree down to page one,
page one's resources and contents) over every document in `doc/` with a cross-reference stream, 34
of them, with the position of each record read printed against its stream's record count (a probe,
removed). PDF 32000-2008 reads no stream record. In 28 of the other 33, **the furthest record page
one asks for is at 96 % or more of the largest stream**:

| document | furthest record / records in the stream |
|---|---|
| ISO 32000-2 | 109 149 / 110 219 (99 %) |
| XFA 3.3 | 30 384 / 30 561 (99 %) |
| XFDF 3.0 | 27 501 / 27 518 (100 %) |
| IOGP 373-07-02 | 35 478 / 35 526 (100 %) |
| 24 more | 96 % to 100 % |
| ISO TS 32001, 32003, 32004 | 21 / 628, 22 / 610, 22 / 1762 (1 % to 4 %) |
| ITU-T H.264, X.690 | 4 / 114 669, 4 / 3 605 |

The reason is the producers': the catalogue and the page tree are written last and numbered last,
and a cross-reference stream's records are in object-number order, so page one's first question is
about the stream's end. On ISO 32000-2 stopping after record 109 149 saves at most 1 % of the decode,
about 0.15 M. Of the five where it would pay, ISO TS 32004's whole open is 0.89 M, and H.264 and
X.690 are hybrid files whose stream is the `/XRefStm` beside a classic table. H.264's open is
**222.8 M**, of which the stream's inflate is 42.9 M and about 174 M is the rest of `read_section`,
which reads the classic table of 114 685 entries (the lexer's own lines are 88.4 M of it, not
attributed further here); X.690's open is 5.13 M, of which its stream's decode is 0.61 M.

## The decision

**Not built.** On the common shape it saves nothing measurable, and what it would cost is not small:

- **The section's repairs would move off the open.** A stream cut short ends a run at open today, and a
  record a `/W` gives no second field refuses the section at open (ADR 7485 item 4). Both are read
  from the whole decode; a partial decode does not have it, so the runs, the stream's damage and the
  `MAX_XREF_ENTRIES` charge (its runs' carried counts) would each become a later answer, and the open's
  repair log would depend on which numbers were asked.
- **The decompression budget would be held across calls.** A paused decoder keeps its window and its
  place in the stream, behind interior mutability in an immutable `Document`, and `Limits` would be
  charged a stage at a time instead of once.

For the hybrid file, the measurement points elsewhere: the rest of H.264's section reading costs four
times its stream's inflate, and that is `doc/todo/42` item 1's next measurement, not this one.

## The rest of the inflate

Of the 9.39 M, `zlib-rs`'s `decompress` is 7.37 M. The rest is around it: 1.19 M of `memset` is the
library zeroing each decoder's state and window as it is made (`allocate_zeroed_buffer`), and about
0.7 M is the two `memcpy` calls the decode's buffer takes (the `shrink_to_fit` ADR 0354 measured, and
the copy into the `Arc<[u8]>` a `Decoded` holds). None of the three is a per-row or per-byte cost of
ours, and none was changed.
